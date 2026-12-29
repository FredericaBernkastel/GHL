#!/usr/bin/env python3
"""plan.py - a development plan, held to its specification on one side and to the code on the other.

The plan is one HTML file that opens in a browser. Its facts are two JSON blocks inside it: plan-data, which people
and agents change through this tool, and plan-derived, which only this tool writes: the tests that name each item and
how they last went, how much of the specification is read, and the history from the repository's log.

to read it
    next                      what can be built now, in lanes that don't touch each other
    brief ID                  everything it takes to build one item: hand it to an agent as it is
    ask                       what only a person can decide or provide, heaviest first
    status [--since WHEN]     where it stands
    find WORD ...             the entries, and the statements of the specification, that hold the words
    show ID                   one entry, what points at it, and its history
    spec [REF]                the specification: its sections, or one of them statement by statement
    loop                      how to work with this plan, for an agent that hasn't seen one

to change it
    apply FILE                add entries, or change fields of those there are ("-" reads them from the input)
    claim ID ... STATE [-- CMD]   change a state; refused where it can't be shown
    take ID --by NAME         say that you are building it; drop ID, that you aren't
    verify -- CMD             run tests, and record how those that hold items went
    sync                      read the tests, the log and the specification again
    check [--strict]          hold the plan to every rule

to make it
    init --name NAME --spec FILE ...
    upgrade                   the newest page and tool around the same facts

A test says which item it holds in a comment above itself:    // plan: billing.refund
Standard library only; Python 3.8 or later.
"""
import argparse
import base64
import datetime
import difflib
import glob
import html
import io
import json
import os
import re
import shutil
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from collections import Counter, OrderedDict

SCHEMA = 1
DATA, DERIVED = "plan-data", "plan-derived"
BLOCK = r'(<script type="application/json" id="%s">)(.*?)(</script>)'
PLACES = ("docs/plan/index.html", "docs/plan.html", "plan/index.html", "plan.html")
MARKER = "plan:"

TEXT, NUMBER, LIST, ANY = "text", "a number", "a list of texts", "anything"
# Every kind of entry and its fields, in the order they are written. An entry is a line of the file.
FIELDS = OrderedDict((
    ("reqs", {"id": TEXT, "at": TEXT, "quote": TEXT, "gist": TEXT, "aside": TEXT, "why": TEXT, "who": TEXT, "on": TEXT}),
    ("areas", {"id": TEXT, "title": TEXT, "about": TEXT, "icon": TEXT}),
    ("phases", {"id": TEXT, "title": TEXT, "goal": TEXT, "done": TEXT, "met": TEXT, "icon": TEXT}),
    ("items", {"id": TEXT, "title": TEXT, "outcome": TEXT, "phase": TEXT, "state": TEXT, "missing": TEXT, "why": TEXT, "answers": LIST,
               "needs": LIST, "touches": LIST, "hours": NUMBER, "note": TEXT}),
    ("decisions", {"id": TEXT, "title": TEXT, "about": TEXT, "options": ANY, "pick": NUMBER, "why": TEXT, "state": TEXT, "said": TEXT,
                   "who": TEXT, "by": TEXT, "on": TEXT, "for": LIST}),
    ("externals", {"id": TEXT, "title": TEXT, "about": TEXT, "who": TEXT, "by": TEXT, "state": TEXT, "said": TEXT, "on": TEXT}),
    ("modules", {"id": TEXT, "title": TEXT, "path": TEXT, "about": TEXT, "uses": LIST, "icon": TEXT}),
    ("tables", {"id": TEXT, "module": TEXT, "kind": TEXT, "about": TEXT, "phase": TEXT, "fields": ANY, "for": LIST}),
    ("notes", {"id": TEXT, "kind": TEXT, "title": TEXT, "points": LIST, "for": LIST, "icon": TEXT}),
    ("risks", {"id": TEXT, "level": TEXT, "title": TEXT, "plan": TEXT, "for": LIST}),
    ("reuse", {"id": TEXT, "from": TEXT, "title": TEXT, "mode": TEXT, "paths": LIST, "change": TEXT, "for": LIST}),
))
META = ("name", "lead", "schema", "lang", "spec", "sources", "commands", "marker", "trunk", "root", "tool")
NEEDED = {"reqs": ("at",), "areas": ("id", "title"), "phases": ("id", "title"), "items": ("id", "title"), "decisions": ("title",),
          "externals": ("id", "title"), "modules": ("id", "title"), "tables": ("id",), "notes": ("title",), "risks": ("title",), "reuse": ("from", "title")}
NUMBERED = {"decisions": "D", "notes": "N", "risks": "K", "reuse": "B"}
STATES = {"items": ("built", "partial", "open", "cut"), "decisions": ("decided", "assumed", "open"), "externals": ("done", "open"), "phases": ("met", "open")}
VALUES = {("reqs", "aside"): ("context", "same", "example", "later", "out"), ("notes", "kind"): ("rule", "trap", "leave"),
          ("risks", "level"): ("high", "medium", "low"), ("reuse", "mode"): ("as-is", "adapt", "pattern", "reference"),
          ("tables", "kind"): ("core", "dep", "link", "ref", "log")}
IDS = {"items": re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*\.[a-z0-9]+(?:-[a-z0-9]+)*$"), "areas": re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$"),
       "externals": re.compile(r"^x-[a-z0-9]+(?:-[a-z0-9]+)*$"), "decisions": re.compile(r"^D\d+$"), "phases": re.compile(r"^[A-Za-z0-9][\w-]*$"),
       "modules": re.compile(r"^[\w@][\w@./-]*$"), "tables": re.compile(r"^\w[\w.]*$")}
IDS_SAID = {"items": "area.slug in lowercase letters, digits and hyphens", "areas": "lowercase letters, digits and hyphens",
            "externals": "x- and a slug", "decisions": "D and a number", "phases": "letters and digits", "modules": "a name without spaces",
            "tables": "a name without spaces"}
VAGUE = re.compile(r"\b(?:correctly|properly|successfully|as expected|appropriate(?:ly)?|user[- ]friendly|intuitive(?:ly)?|seamless(?:ly)?"
                   r"|robust(?:ly)?|efficient(?:ly)?|works? (?:fine|well)|etc)\b|\b(?:корректно|правильно|успешно|должным образом|надлежащ\w+"
                   r"|удобн\w+|эффективно)\b", re.I)
BIG_HOURS, BIG_ANSWERS, LEASE_HOURS, TOLD_TO_ALL, RECORD_WORDS = 24, 12, 12, 12, 25


class Problem(Exception):
    """Something that stops the tool: said in a sentence, with no trace."""


def today():
    return datetime.date.today().isoformat()


def moment():
    return datetime.datetime.now().strftime("%Y-%m-%dT%H:%M")


def git(cwd, *args, **more):
    try:
        return subprocess.run(["git", "-c", "core.quotepath=off", *args], cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace", **more)
    except OSError:
        return None


def git_says(cwd, *args):
    r = git(cwd, *args)
    return r.stdout.strip() if r and r.returncode == 0 else ""


PLACED = {}


def placed(cwd):
    """Where the repository around a folder is: {top, git, common, shallow}, or {} outside of one. Starting git is what
    takes time on Windows, so it is one question, asked once."""
    cwd = os.path.abspath(cwd)
    if cwd not in PLACED:
        r = git(cwd, "rev-parse", "--path-format=absolute", "--show-toplevel", "--git-dir", "--git-common-dir", "--is-shallow-repository")
        said = [l for l in r.stdout.split("\n") if l and not l.startswith("--")] if r and r.returncode == 0 else []
        if len(said) != 4:
            return {}
        top, own, common = [os.path.normpath(os.path.join(cwd, x)) for x in said[:3]]
        PLACED[cwd] = PLACED[top] = {"top": top, "git": own, "common": common, "shallow": said[3] == "true"}
    return PLACED[cwd]


def cut_to(text, n):
    text = " ".join(str(text or "").split())
    return text if len(text) <= n else text[:n - 1].rsplit(" ", 1)[0].rstrip(" ,;:") + "…"


def some(ids, n=6):
    ids = [str(i) for i in ids]
    return ", ".join(ids[:n]) + (" and %d more" % (len(ids) - n) if len(ids) > n else "")


def count(n, one, many=None):
    return "%d %s" % (n, one if n == 1 else many or one + "s")


def natural(text):
    return [int(p) if p.isdigit() else p for p in re.split(r"(\d+)", str(text))]


# ---- the file ----------------------------------------------------------------------------------------------


def one_line(value):
    # "<" is written as an escape so that nothing in a text can end the script element early
    return json.dumps(value, ensure_ascii=False, separators=(", ", ": ")).replace("<", "\\u003c")


def ordered(row, keys):
    out = OrderedDict((k, row[k]) for k in keys if k in row and row[k] not in ("", [], None))
    out.update((k, v) for k, v in row.items() if k not in keys and v not in ("", [], None))
    return out


def dump(head, lists):
    """An object as text, with an entry a line and the comma between two on a line of its own. So git merges what two
    branches did to neighbouring entries, and an entry added at the end changes no other line."""
    parts = ([json.dumps("meta") + ": " + one_line(head)] if head is not None else []) + [
        '"%s": [\n%s\n]' % (name, "\n,\n".join(one_line(r) for r in rows)) for name, rows in lists]
    return "{\n%s\n}" % "\n,\n".join(parts)


class Plan:
    def __init__(self, path):
        if not os.path.isfile(path):
            raise Problem("there is no file %s" % path)
        self.path = os.path.abspath(path)
        here = os.path.dirname(self.path)
        top = placed(here).get("top")
        self.in_git, self.root = bool(top), top or here
        self.rel = os.path.relpath(self.path, self.root).replace("\\", "/")
        with io.open(path, encoding="utf-8", newline="") as f:
            self.text = f.read()
        self.nl = "\r\n" if "\r\n" in self.text else "\n"
        self.data = self.block(DATA)
        self.data.setdefault("meta", {})
        for name in FIELDS:
            self.data.setdefault(name, [])
        self.meta = self.data["meta"]
        if self.meta.get("schema", SCHEMA) > SCHEMA:
            raise Problem("%s is written to schema %s, and this plan.py reads %d: take the newer tool" % (path, self.meta["schema"], SCHEMA))
        try:
            self.derived = self.block(DERIVED)
        except Problem:
            self.derived = self.salvaged()
        for name in ("evidence", "spec", "history"):
            self.derived.setdefault(name, [])
        if self.meta.get("root"):
            self.root = os.path.normpath(os.path.join(here, self.meta["root"]))
            self.rel = os.path.relpath(self.path, self.root).replace("\\", "/")
        self.marker = self.meta.get("marker", MARKER)
        self._index = self._documents = self._scan = None

    def block(self, ident):
        m = re.search(BLOCK % ident, self.text, flags=re.S)
        if not m:
            raise Problem('%s has no <script type="application/json" id="%s"> block: it is no plan of this tool' % (self.path, ident))
        try:
            return json.loads(m.group(2), object_pairs_hook=OrderedDict)
        except json.JSONDecodeError as e:
            line = self.text[:m.start(2)].count("\n") + e.lineno
            if re.search(r"^(?:<{7}|={7}|>{7})", m.group(2), flags=re.M):
                raise Problem("a merge left its marks in %s, near line %d: keep the entries of both sides, with a comma's line between two, then run sync" % (self.rel, line))
            raise Problem("%s:%d: the %s block is not JSON: %s" % (self.rel, line, ident, e.msg))

    def salvaged(self):
        """plan-derived after a merge left both sides in it: every line that reads, once. The next sync writes it whole."""
        m = re.search(BLOCK % DERIVED, self.text, flags=re.S)
        if not m:
            raise Problem("%s has no %s block: it is no plan of this tool" % (self.path, DERIVED))
        evidence, history = OrderedDict(), OrderedDict()
        for line in m.group(2).splitlines():
            try:
                row = json.loads(line.strip().rstrip(","), object_pairs_hook=OrderedDict)
            except ValueError:
                continue
            if isinstance(row, dict) and "changes" in row and row.get("commit"):
                history[row["commit"]] = row
            elif isinstance(row, dict) and "by" in row:
                mine = evidence.setdefault(row["id"], OrderedDict((("id", row["id"]), ("by", []))))["by"]
                for e in row["by"]:
                    twin = next((x for x in mine if (x["file"], x["test"]) == (e["file"], e["test"])), None)
                    if twin is None:
                        mine.append(e)
                    elif e.get("on", "") > twin.get("on", ""):
                        twin.update(e)
        return {"evidence": list(evidence.values()), "history": sorted(history.values(), key=lambda r: r["on"])}

    def dumped(self):
        d = self.derived
        return (dump(ordered(self.meta, META), [(n, [ordered(r, FIELDS[n]) for r in self.data[n]]) for n in FIELDS if self.data[n]]),
                dump(None, [(n, d[n]) for n in ("evidence", "spec", "history") if d[n]]))

    def save(self):
        text = self.text
        for ident, body in zip((DATA, DERIVED), self.dumped()):
            body = ("\n" + body + "\n").replace("\n", self.nl)
            text = re.sub(BLOCK % ident, lambda m, b=body: m.group(1) + b + m.group(3), text, count=1, flags=re.S)
        text = re.sub(r"<title>.*?</title>", lambda m: "<title>%s</title>" % html.escape(self.meta.get("name", "Plan"), quote=False), text, count=1, flags=re.S)
        if text == self.text:
            return False
        write_whole(self.path, text)
        self.text = text
        return True

    # -- the entries

    def rows(self, name):
        return self.data[name]

    def changed(self):
        self._index = None

    def index(self):
        if self._index is None:
            self._index = {}
            for name in FIELDS:
                for row in self.data[name]:
                    self._index.setdefault(row.get("id"), []).append((name, row))
        return self._index

    def get(self, ident, *among):
        for name, row in self.index().get(ident, ()):
            if not among or name in among:
                return name, row
        return None, None

    def items(self, live=True):
        return [i for i in self.data["items"] if not live or i.get("state") != "cut"]

    def met(self, ident):
        """Whether what an item needs is there: a built item, a choice made or assumed, a thing provided."""
        name, row = self.get(ident, "items", "decisions", "externals")
        state = (row or {}).get("state")
        return state in {"items": ("built",), "decisions": ("decided", "assumed"), "externals": ("done",)}.get(name, ())

    def open_needs(self, item):
        return [n for n in item.get("needs") or [] if not self.met(n)]

    def shown(self, item):
        """The state a reader sees. Only built, partial and cut are claimed; the rest follows from what the item needs."""
        state = item.get("state") or "open"
        if state != "open":
            return state
        left = self.open_needs(item)
        if any(self.get(n, "decisions", "externals")[0] for n in left):
            return "waiting"
        return "queued" if left else "ready"

    def opens(self, ident):
        """The items that can't be finished before this one is, through any number of steps."""
        if not hasattr(self, "_needed_by") or self._index is None:
            self._needed_by = {}
            for i in self.items():
                if i.get("state") != "built":
                    for n in i.get("needs") or []:
                        self._needed_by.setdefault(n, []).append(i["id"])
        seen, todo = OrderedDict(), list(self._needed_by.get(ident, ()))
        while todo:
            n = todo.pop(0)
            if n not in seen and n != ident:
                seen[n] = True
                todo.extend(self._needed_by.get(n, ()))
        return list(seen)

    def phase_rank(self, ident):
        for n, p in enumerate(self.data["phases"]):
            if p.get("id") == ident:
                return n
        return len(self.data["phases"])

    def governs(self, row, item):
        """Whether an entry with a "for" is about an item: by its id, its area, its phase or a module it touches."""
        names = {item["id"], area_of(item["id"]), item.get("phase")} | set(item.get("touches") or [])
        return any(f in names for f in row.get("for") or [])

    def head(self):
        return git_says(self.root, "rev-parse", "--short=8", "HEAD") if self.in_git else ""

    # -- the specification and the code, read once

    def documents(self):
        if self._documents is None:
            self._documents = [Document(self, conf) for conf in self.meta.get("spec") or []]
        return self._documents

    def scan(self):
        if self._scan is None:
            self._scan = scan(self)
        return self._scan

    def evidence(self):
        return OrderedDict((e["id"], e["by"]) for e in self.derived["evidence"])


def area_of(ident):
    return str(ident).split(".")[0]


def write_whole(path, text):
    """The file is there as it was or as it becomes, never half: other agents read it at any moment."""
    beside = "%s.%d.tmp" % (path, os.getpid())
    with io.open(beside, "w", encoding="utf-8", newline="") as f:
        f.write(text)
    for attempt in range(20):
        try:
            os.replace(beside, path)
            return
        except PermissionError:  # Windows, while somebody has it open
            time.sleep(0.1)
    os.remove(beside)
    raise Problem("%s is held open by another program: nothing was written" % path)


class Held:
    """One writer at a time: several agents may share the working copy."""

    def __init__(self, path):
        where = placed(os.path.dirname(os.path.abspath(path))).get("git")
        self.lock = os.path.join(where, "development-plan.lock") if where else os.path.abspath(path) + ".lock"

    def __enter__(self):
        for attempt in range(150):
            try:
                os.close(os.open(self.lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY))
                return self
            except (FileExistsError, PermissionError):
                try:
                    if time.time() - os.path.getmtime(self.lock) > 120:
                        os.remove(self.lock)  # its writer is gone
                        continue
                except OSError:
                    pass
                time.sleep(0.2)
        raise Problem("another plan.py has been writing for half a minute: try again, or delete %s" % self.lock)

    def __exit__(self, *_):
        try:
            os.remove(self.lock)
        except OSError:
            pass


def find_plan(given):
    if given:
        return given
    here = os.getcwd()
    top = placed(here).get("top")
    while True:
        for place in PLACES:
            path = os.path.join(here, place)
            if os.path.isfile(path):
                with io.open(path, encoding="utf-8", errors="replace") as f:
                    if 'id="%s"' % DERIVED in f.read():
                        return path
        up = os.path.dirname(here)
        if up == here or (top and os.path.normcase(here) == os.path.normcase(top)):
            break
        here = up
    named = git_says(top, "grep", "-lF", "--untracked", "-e", 'type="application/json" id="%s"' % DERIVED, "--", "*.html").split("\n") if top else []
    named = [n for n in named if n]
    if len(named) == 1:
        return os.path.join(top, named[0])
    raise Problem("say which plan with --plan: there are %s" % some(named) if named else
                  "no plan here: --plan names one, and init makes one (from the skill's own folder)")


# ---- the specification -------------------------------------------------------------------------------------
#
# A document is cut into sections by its headings and into statements: a sentence, a list's entry, a row of a table, a
# picture. A requirement quotes statements word for word, so a statement nobody read, and words that are there no longer,
# are both plain to see.

KEYWORD = r"(?:§|section|chapter|part|appendix|annex|article|clause|раздел|глава|часть|приложение|статья|пункт)"
NUMBER_AT = re.compile(r"^(?:%s\s*)?(\d{1,3}(?:\.\d{1,3})*)[.):]?(?:\s+[-–—:]?\s*|$)(.*)$" % KEYWORD, re.I)
LETTER_AT = re.compile(r"^%s\s+([A-ZА-Я](?:\.\d{1,3})*|[IVXL]+)[.):]?(?:\s+[-–—:]?\s*|$)(.*)$" % KEYWORD, re.I)
LETTERED = re.compile(r"^([A-Z](?:\.\d{1,3})+)[.):]?\s+(.*)$")
CODE_AT = re.compile(r"^([A-Z]{1,8}[-_]?\d{1,4}(?:[.-]\d{1,3})*)(?=[\s:.)\]]|$)[:.)]?\s*(.*)$")
BULLET = re.compile(r"^\s*(?:[-*+•·▪◦‣○●–—]|\(?\d{1,3}[.)]|\(?[a-zа-я][.)])\s+(?=\S)")
CONTENTS = re.compile(r"^\s*(?:[-*+]|\d+\.)?\s*\[[^\]]+\]\(#[^)]*\)\s*$|\.{4,}\s*\d+\s*$|(?:\. ){4,}\s*\d+\s*$|\t\d{1,3}\s*$")
SHORTENED = re.compile(r"(?:\b(?:e\.g|i\.e|vs|cf|no|fig|sec|approx|incl|resp|т\.е|т\.д|т\.п|др|пр|напр|рис|ст|п|пп|г|см|ул|им|тыс|млн|руб)|\b[A-ZА-Я])\.$", re.I)
SLUG_LENGTH = 40


def plain(text):
    """A line of Markdown as the words a person reads."""
    text = re.sub(r"\\([\\`*_{}\[\]()#+\-.!|<>~=$&'\"^:])", lambda m: chr(0xE000 + ord(m.group(1))), text)
    text = re.sub(r"!\[([^\]]*)\](?:\(\s*<?([^)\s>]*)[^)]*\)|\[([^\]]*)\])",
                  lambda m: "[picture %s]" % (m.group(3) or os.path.basename(m.group(2) or "") or m.group(1) or "?"), text)
    text = re.sub(r"\[([^\]]+)\]\((?:[^()]|\([^()]*\))*\)", r"\1", text)
    text = re.sub(r"\[([^\]]+)\]\[[^\]]*\]", r"\1", text)
    text = re.sub(r"<(https?://[^>\s]+)>", r"\1", text)
    text = re.sub(r"</?[A-Za-z][^<>]*>", "", text)
    for _ in range(2):
        text = re.sub(r"\*\*(?=\S)(.+?)(?<=\S)\*\*", r"\1", text)
        text = re.sub(r"(?<!\w)__(?=\S)(.+?)(?<=\S)__(?!\w)", r"\1", text)
        text = re.sub(r"(?<![\w*])\*(?=\S)(.+?)(?<=\S)\*(?![\w*])", r"\1", text)
        text = re.sub(r"(?<![\w_])_(?=\S)(.+?)(?<=\S)_(?![\w_])", r"\1", text)
    text = html.unescape(text.replace("`", ""))
    text = re.sub(r"[\uE000-\uE0FF]", lambda m: chr(ord(m.group(0)) - 0xE000), text)
    return " ".join(text.split())


def norm(text):
    """Words without their dress: a quotation holds whatever became of the quotation marks, the dashes and the spaces."""
    text = text.casefold().replace("ё", "е")
    text = re.sub(r"[\u00ad\u200b-\u200f\u2060\ufeff«»“”„‟\"'‘’`]", "", text)
    text = re.sub(r"[\u2010-\u2015\u2212-]+", "-", text)
    return " ".join(re.sub(r"[·•▪◦‣*_\\]+", " ", text).split())


def slug(text):
    words = re.sub(r"[^\w\s-]", "", text.casefold()).replace("_", "-").split()
    out = ""
    for w in words:
        if out and len(out) + len(w) > SLUG_LENGTH:
            break
        out += ("-" if out else "") + w
    return re.sub(r"-+", "-", out)[:60].strip("-") or "section"


BEGIN = "\uF8F0"  # stands where a sentence begins with code, which has no capital letter to tell by
CODE_FIRST = re.compile(r"(?<=[.!?] )(?=`)")


def sentences(text):
    """A paragraph as statements. Lists written into a line with semicolons are lists."""
    pieces = []
    for piece in re.split(r"(?<=;)\s+|(?<=[.!?])\s+(?=[\"«“(\[]?[A-ZА-ЯЁ0-9]|%s)" % BEGIN, text):
        piece = piece.replace(BEGIN, "")
        if pieces and (SHORTENED.search(pieces[-1]) or len(piece) < 4):
            pieces[-1] += " " + piece
        elif piece:
            pieces.append(piece)
    return pieces


class Document:
    """One specification: its sections (ref, title, level, line, end) and its statements (line, text, section, header)."""

    def __init__(self, plan, conf):
        self.id, self.path = conf.get("id") or "spec", conf.get("path")
        self.title, self.later, self.note = conf.get("title") or self.id, bool(conf.get("later")), conf.get("note", "")
        self.first = (plan.meta.get("spec") or [{}])[0].get("id") == conf.get("id")
        self.sections, self.units, self.missing = [], [], None
        full = os.path.join(plan.root, self.path or "")
        if not self.path or not os.path.isfile(full):
            self.missing = "the specification %s is not at %s" % (self.id, self.path)
            return
        with io.open(full, "rb") as f:
            raw = f.read()
        if raw[:4] in (b"PK\x03\x04", b"%PDF") or b"\0" in raw[:4000]:
            self.missing = "%s is no text: convert it to Markdown, keep the result in the repository, and name that" % self.path
            return
        self.text = raw.decode("utf-8-sig", errors="replace").replace("\r\n", "\n").replace("\r", "\n")
        self.read()

    def ref(self, at):
        """How the plan writes a place in this document: the first one needs no name in front."""
        return at if self.first else "%s:%s" % (self.id, at)

    def rows(self):
        """The document's lines, numbered, without comments, front matter and embedded data."""
        text = re.sub(r"<!--.*?-->", lambda m: "\n" * m.group(0).count("\n"), self.text, flags=re.S)
        text = re.sub(r"\A---\n.*?\n---\n", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)
        out = []
        for n, raw in enumerate(text.split("\n"), 1):
            if re.match(r"^\s*\[[^\]]+\]:\s*\S", raw):
                raw = ""  # what a link or a picture refers to
            raw = re.sub(r"\(\s*data:[^)\s]*", "(embedded", raw)
            raw = re.sub(r"^(\s*(?:\*\*)?\(?(?:\d{1,3}|[a-zа-я]))\\([.)])", r"\1\2", raw)  # 1\. is how converters write 1.
            for part in re.split(r"<br\s*/?>|</(?:p|li|tr|div|h[1-6])>", raw, flags=re.I):
                out.append((n, part.rstrip()))
        return out

    def headings(self, rows):
        """[(row, title, level, ref or None)]: marked with #, underlined, numbered and in bold, or numbered on a line of their own."""
        atx, bold, fence = [], [], False
        for k, (_, raw) in enumerate(rows):
            if re.match(r"^\s*(?:```|~~~)", raw):
                fence = not fence
            if fence:
                continue
            m = re.match(r"^ {0,3}(#{1,6})\s+(.+?)\s*#*\s*$", raw)
            if m:
                atx.append((k, plain(m.group(2)), len(m.group(1))))
                continue
            under = rows[k + 1][1] if k + 1 < len(rows) else ""
            if raw.strip() and re.match(r"^ {0,3}(?:={3,}|-{3,})\s*$", under) and not BULLET.match(raw) and "|" not in raw and (k == 0 or not rows[k - 1][1].strip()):
                atx.append((k, plain(raw), 1 if under.strip()[0] == "=" else 2))
                continue
            m = re.match(r"^\s*(\*\*|__)(?=\S)(.+?)(?<=\S)\1\s*:?\s*$", raw)
            if m and m.group(1) not in m.group(2) and len(m.group(2)) <= 200:
                title = plain(m.group(2))
                if not title.startswith("[picture"):
                    bold.append((k, title))
        out, deep = [], 0
        few = len(atx) < 2
        for k, title, level in sorted([a for a in atx] + [(k, t, 0) for k, t in bold]):
            ref, rest = self.numbered(title)
            if level:
                out.append((k, rest or title, level, ref))
                deep = level
            elif ref and re.match(r"^\d", ref):
                deep = ref.count(".") + (1 if few else 2)
                out.append((k, rest or title, deep, ref))
            elif few:
                out.append((k, title, deep + 1, None))
        return out if out else self.bare_headings(rows)

    @staticmethod
    def numbered(title):
        for pattern in (NUMBER_AT, LETTER_AT, LETTERED, CODE_AT):
            m = pattern.match(title)
            if m:
                return m.group(1).upper() if pattern is LETTER_AT else m.group(1), m.group(2).strip()
        return None, title

    def bare_headings(self, rows):
        """In plain text: 2.8 Title, on a line between blank ones; 2. TITLE or 2 Title, where there is a 2.1 too."""
        found, tops, last, listing = [], set(), (), None
        for k, (_, raw) in enumerate(rows):
            text = plain(raw)
            if not text or CONTENTS.search(raw) or (k and rows[k - 1][1].strip()) or len(text) > 120:
                continue
            m = re.match(r"^(?:%s\s*)?(\d{1,3}(?:\.\d{1,3})*)[.)]?\s+(\S.*)$" % KEYWORD, text, re.I)
            if m and not re.search(r"[.;:,]$", text) and not re.match(r"^\d", m.group(2)):
                number = tuple(int(x) for x in m.group(1).split("."))
                if len(number) == 1 and (number <= last or number[0] == listing):
                    listing = number[0] + 1  # a list's numbers begin again, a chapter's don't
                    continue
                last, listing = max(last, number), None
                found.append((k, m.group(2), m.group(1).count(".") + 1, m.group(1)))
                if "." in m.group(1):
                    tops.add(m.group(1).split(".")[0])
        return [f for f in found if "." in f[3] or f[3] in tops or f[1].upper() == f[1]]

    def read(self):
        rows = self.rows()
        heads = self.headings(rows)
        at = {h[0]: n for n, h in enumerate(heads)}
        units, para, fence, block = [], [], None, []
        section = -1

        def add(line, text, header=False):
            for piece in [plain(text)] if header else sentences(plain(CODE_FIRST.sub(BEGIN, text))):
                if re.search(r"\w", piece):
                    units.append({"line": line, "text": piece, "sec": section, "header": header})

        def flush():
            if para:
                add(para[0][0], " ".join(t for _, t in para))
                del para[:]

        for k, (line, raw) in enumerate(rows):
            if re.match(r"^\s*(?:```|~~~)", raw):
                if fence is None:
                    flush()
                    fence, block = line, []
                else:
                    body = " ".join(" ".join(block).split())
                    if re.search(r"\w", body):
                        units.append({"line": fence, "text": body, "sec": section, "header": False})
                    fence = None
                continue
            if fence is not None:
                block.append(raw)
                continue
            if k in at:
                flush()
                section = at[k]
                continue
            if not raw.strip() or re.match(r"^\s*(?:[-*_=]\s*){3,}$", raw):
                flush()
                continue
            if CONTENTS.search(raw):
                flush()
                continue
            if raw.lstrip().startswith("|"):
                flush()
                if re.match(r"^[\s|:-]+$", raw):
                    continue
                after = rows[k + 1][1] if k + 1 < len(rows) else ""
                cells = [c.strip() for c in re.split(r"(?<!\\)\|", raw.strip().strip("|"))]
                header = bool(re.match(r"^\s*\|?[\s|:-]*-[\s|:-]*$", after))
                text = plain(" | ".join(c for c in cells if c))
                if re.search(r"\w", text):
                    units.append({"line": line, "text": text, "sec": section, "header": header})
                continue
            m = BULLET.match(raw)
            if m:
                flush()
                para.append((line, raw[m.end():]))
            else:
                para.append((line, raw.lstrip(" >")))
        flush()
        self.name_sections(heads, units, rows)

    def name_sections(self, heads, units, rows):
        filled = Counter(u["sec"] for u in units)
        # a table of contents repeats every heading with nothing under it: the one with a body is the section
        by_ref = {}
        for n, h in enumerate(heads):
            if h[3]:
                by_ref.setdefault(h[3], []).append(n)
        dead = {n for ns in by_ref.values() if len(ns) > 1 for n in ns if not filled[n] and any(filled[o] or o > n for o in ns if o != n) and n != ns[-1]}
        renum, used = {}, set()
        if filled[-1]:
            self.sections.append({"ref": "0", "title": "(before the first heading)" if heads else "(the whole document)", "level": 9 if heads else 1, "line": 1})
            renum[-1] = 0
        for n, (k, title, level, ref) in enumerate(heads):
            if n in dead:
                continue
            up = next((s for s in reversed(self.sections) if s["level"] < level), None)
            if ref is None:
                ref = slug(title)
                if up and up.get("num"):
                    ref = up["ref"] + "/" + ref
            elif ref in used and up:
                ref = up["ref"] + "/" + ref
            base, extra = ref, 2
            while ref in used:
                ref, extra = "%s~%d" % (base, extra), extra + 1
            used.add(ref)
            renum[n] = len(self.sections)
            self.sections.append({"ref": ref, "title": title, "level": level, "line": rows[k][0], "num": heads[n][3] is not None})
        for u in units:
            sec = u["sec"]
            while sec not in renum:
                sec -= 1  # under a heading that was taken for the table of contents
                if sec < -1:
                    break
            u["sec"] = renum.get(sec, 0)
            u["norm"] = norm(u["text"])
        self.units = units
        for n, s in enumerate(self.sections):
            s["end"] = next((m for m in range(n + 1, len(self.sections)) if self.sections[m]["level"] <= s["level"]), len(self.sections))
            s["up"] = next((m for m in range(n - 1, -1, -1) if self.sections[m]["level"] < s["level"]), None)

    def section(self, ref):
        for n, s in enumerate(self.sections):
            if s["ref"] == ref:
                return n
        return None

    def within(self, n):
        """The numbers of the statements in a section and those under it. A table's header is none."""
        s = self.sections[n]
        return [k for k, u in enumerate(self.units) if n <= u["sec"] < s["end"] and not u["header"]]

    def home(self, units):
        """The place a requirement is kept at: the deepest section that holds its statements, a numbered one where there are any."""
        secs = {self.units[k]["sec"] for k in units}
        n = min(secs)
        while n is not None and not all(n <= s < self.sections[n]["end"] for s in secs):
            n = self.sections[n]["up"]
        if n is None:
            return None
        m = n
        while m is not None and not self.sections[m].get("num"):
            m = self.sections[m]["up"]
        return self.sections[n if m is None else m]["ref"]

    def locate(self, quote, n):
        """The statements a quotation touches: (numbers, None), or (numbers so far, the words that aren't there)."""
        inside = self.within(n) if n is not None else [k for k, u in enumerate(self.units) if not u["header"]]
        flat, spans = "", []
        for k in inside:
            spans.append((len(flat), len(flat) + len(self.units[k]["norm"]), k))
            flat += self.units[k]["norm"] + " "
        low, high = (n, self.sections[n]["end"]) if n is not None else (0, len(self.sections))
        titles = [norm(s["title"]) for s in self.sections[low:high]] + [self.units[k]["norm"] for k in range(len(self.units)) if self.units[k]["header"]]
        hit, after = [], 0
        for piece in re.split(r"…|\.\.\.", quote):
            words = norm(piece).strip(" ;,.")
            if not words:
                continue
            pos = flat.find(words, after)
            if pos < 0:
                pos = flat.find(words)
            if pos < 0:
                if any(words in t for t in titles):
                    continue
                return hit, " ".join(piece.split())
            after = pos + len(words)
            hit.extend(k for a, b, k in spans if a < after and b > pos and k not in hit)
        return hit, None

    def nearest(self, words):
        best = difflib.get_close_matches(norm(words), [u["norm"] for u in self.units], n=1, cutoff=0.45)
        return next((u for u in self.units if best and u["norm"] == best[0]), None)


def place(plan, at):
    """A place written in a requirement: (document, section number), either None where there is no such."""
    docs = plan.documents()
    name, sep, ref = str(at or "").partition(":")
    for d in docs:
        if sep and d.id == name:
            return d, d.section(ref)
    return (docs[0], docs[0].section(at)) if docs else (None, None)


def reading(plan):
    """What the requirements hold of each document: {document id: {statement: [requirement ids]}}, with what is wrong, as sentences,
    and what only moved: [(requirement, new place)]."""
    held, faults, moved = {d.id: {} for d in plan.documents()}, [], []
    for r in plan.rows("reqs"):
        at, ident = r.get("at"), r.get("id", "?")
        if at == "said":
            continue
        doc, n = place(plan, at)
        if doc is None:
            faults.append("requirement %s is at %s, and no specification is named" % (ident, at))
            continue
        if doc.missing:
            continue
        if n is None and not r.get("quote"):
            faults.append("requirement %s is at §%s, which %s does not have" % (ident, at, doc.title))
            continue
        if r.get("quote"):
            units, lost = doc.locate(r["quote"], n) if n is not None else ([], "")
            if lost is not None:
                units, lost = doc.locate(r["quote"], None)
                if lost is None and units:
                    moved.append((r, doc.ref(doc.home(units) or at)))
            if lost is not None:
                near = doc.nearest(lost)
                rest = ["%s (%s)" % (i["id"], plan.shown(i)) for i in plan.items() if ident in (i.get("answers") or [])]
                faults.append("requirement %s quotes words %s does not have: “%s”%s%s" % (
                    ident, doc.title, cut_to(lost, 90), "; the nearest there, §%s: “%s”" % (doc.sections[near["sec"]]["ref"], cut_to(near["text"], 110)) if near else "",
                    "; what rests on it: " + some(rest) if rest else ""))
        else:
            units = doc.within(n)
        for k in units:
            held[doc.id].setdefault(k, []).append(ident)
    return held, faults, moved


def unread(doc, held):
    return [k for k, u in enumerate(doc.units) if not u["header"] and k not in held]


# ---- the code ----------------------------------------------------------------------------------------------
#
# A test names the item it holds in a comment above itself. A report in prose, or a workflow's check, names it the same way.

PROSE = {".md", ".markdown", ".txt", ".rst", ".adoc"}
CHECKS = {".yml", ".yaml", ".sh", ".bash", ".ps1", ".bat", ".cmd", ".toml", ".tf", ".mk"}
NO_CODE = {".html", ".htm", ".json", ".lock", ".svg", ".csv", ".css", ".map"}
LEAD = re.compile(r"^\s*(?://+!?|#+|/?\*+|--+|;+|%+|'+|<!--|\"\"\"|\{-|\(\*|REM\b)\s*$")
PROSE_LEAD = re.compile(r"^\s*(?:<!--\s*)?(?:\*\*)?$")
TEST_PATH = re.compile(r"(?:^|[/._-])(?:tests?|specs?|e2e|integration|checks?|smoke|bench(?:es|marks?)?|load-?tests?|fuzz|__tests__)(?:[/._-]|$)|Tests?\.\w+$|IT\.\w+$", re.I)
TEST_MARK = re.compile(r"\[\s*(?:\w+\.)*(?:Fact|Theory|Test|TestCase|TestMethod|DataTestMethod|Property|Benchmark|Scenario)\b|#\[\s*(?:\w+::)*(?:test|rstest|bench|proptest|test_case|wasm_bindgen_test)\b"
                       r"|@(?:\w+\.)*(?:Test|ParameterizedTest|RepeatedTest|Property|given|test)\b|^\s*(?:it|test|describe|context|scenario|specify|Scenario(?: Outline)?|testWidgets)\b\s*[:(.\"'`]"
                       r"|\bdef\s+test|\bfunc\s+(?:Test|Benchmark|Fuzz|test)|\bTEST(?:_F|_P|_CASE)?\s*\(|\bfunction\s+test", re.I)
TITLED = r"\s*(?:\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)\s*)?\(\s*(?P<q>[\"'`])(.+?)(?P=q)"
DECLARED = [re.compile(p) for p in (
    r"^\s*Scenario(?: Outline)?:\s*(.+?)\s*$",
    r"\b(?:it|test|describe|scenario|testWidgets|TEST_CASE)(?:\.\w+)*" + TITLED,
    r"^\s*(?:it|test|describe|context|specify|scenario|It|Describe|@test)\s+[\"'](.+?)[\"']",
    r"\bTEST(?:_F|_P)?\s*\(\s*\w+\s*,\s*(\w+)",
    r"\bfn\s+([A-Za-z_]\w*)", r"\bdef\s+([A-Za-z_]\w*)", r"\bfunc\s+([A-Za-z_]\w*)", r"\bfun\s+`([^`]+)`", r"\bfun\s+([A-Za-z_]\w*)",
    r"\bfunction\s+([A-Za-z_]\w*)",
    r"\b(?:void|Task(?:<[^>]+>)?|ValueTask|bool|int|auto|async)\s+([A-Za-z_]\w*)\s*\(",
    r"\b(?:class|struct|mod|module|object)\s+([A-Za-z_]\w*)",
)]


def declared(lines, start):
    """What stands under a mark: (its name, whether it is a test by its own look)."""
    look = " \n".join(l for l in lines[max(0, start - 4):start - 1] if re.match(r"^\s*(?:[@\[]|#\[)", l))
    testish = bool(TEST_MARK.search(look))
    for n in range(start, min(start + 16, len(lines))):
        line, s = lines[n], lines[n].strip()
        testish = testish or bool(TEST_MARK.search(line))
        if not s or s.startswith(("//", "#[", "#!", "[", "*", "/*", "--", '"""', "'''", "<!--")) or (s.startswith("@") and not s.startswith("@test ")) or (
                s.startswith("#") and "def " not in s):
            continue
        for pattern in DECLARED:
            m = pattern.search(line)
            if m:
                return m.group(m.lastindex if m.lastindex and "q" not in pattern.groupindex else 2).strip(), testish
        if re.search(r"\.each\b", line):  # the title comes after the table of cases
            for later in lines[n:n + 60]:
                m = re.search(r"[)`]\s*\(\s*([\"'`])(.+?)\1", later)
                if m:
                    return m.group(2), True
        return s[:80], testish
    return "", testish


def scan(plan):
    """({item: [{"file", "test", "kind"}]}, [(file, line, ids, what stands there)] for marks that stand over no test)."""
    skip = {plan.rel, str(plan.meta.get("tool", ""))} | {c.get("path") for c in plan.meta.get("spec") or []}
    if plan.in_git:
        r = git(plan.root, "grep", "-lIF", "--untracked", "-e", plan.marker, "--", ".")
        names = [n for n in (r.stdout if r else "").split("\n") if n]
    else:
        names = []
        for where, dirs, files in os.walk(plan.root):
            dirs[:] = [d for d in dirs if d not in {".git", "node_modules", "target", "build", "dist", "out", "obj", "bin", ".venv", "venv", "__pycache__", ".next"}]
            names.extend(os.path.relpath(os.path.join(where, f), plan.root).replace("\\", "/") for f in files)
    found, stray = OrderedDict(), []
    for name in sorted(names):
        base, ext = os.path.basename(name), os.path.splitext(name)[1].lower()
        if name in skip or ext in NO_CODE or base.lower() in ("readme.md", "claude.md", "agents.md", "skill.md"):
            continue
        try:
            with io.open(os.path.join(plan.root, name), encoding="utf-8", errors="replace") as f:
                text = f.read(4000000)
        except OSError:
            continue
        if plan.marker not in text:
            continue
        lines, fence = text.splitlines(), False
        prose = ext in PROSE
        for n, line in enumerate(lines):
            if prose and re.match(r"^\s*(?:```|~~~)", line):
                fence = not fence
            at = line.find(plan.marker)
            if at < 0 or fence or not (PROSE_LEAD if prose else LEAD).match(line[:at]):
                continue
            ids = []
            for token in re.split(r"[,\s]+", line[at + len(plan.marker):].strip()):
                token = token.strip("*/->\"'")
                if not IDS["items"].match(token):
                    break
                ids.append(token)
            if not ids:
                continue
            if prose:
                title = next((plain(re.sub(r"^#+", "", l)) for l in lines if re.match(r"^#+\s", l)), base)
                entry = OrderedDict((("file", name), ("test", title), ("kind", "record")))
            else:
                called, testish = declared(lines, n + 1)
                if ext in CHECKS or not ext:
                    entry = OrderedDict((("file", name), ("test", re.sub(r"^-?\s*(?:name:\s*)?", "", called)[:80].strip(" :\"'")), ("kind", "check")))
                elif testish or TEST_PATH.search(name):
                    entry = OrderedDict((("file", name), ("test", called)))
                else:
                    stray.append((name, n + 1, ids, called))
                    continue
            for i in ids:
                if entry not in found.setdefault(i, []):
                    found[i].append(OrderedDict(entry))
    for i in found:
        found[i].sort(key=lambda e: (e["file"], e["test"]))
    return found, stray


# -- how a run went

ANSI = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]")
GOOD = {"ok", "pass", "passed", "✓", "✔", "√", "(pass)"}
BAD = {"failed", "fail", "error", "not ok", "✗", "✘", "×", "✕", "(fail)", "leak", "timeout", "***failed", "***exception", "***timeout"}
SAID = [re.compile(p) for p in (
    r"^\s*test (?P<n>\S+)(?: - should panic)? \.\.\. (?P<r>ok|FAILED|ignored)",                             # cargo test
    r"^\s*(?P<r>PASS|FAIL|LEAK|TIMEOUT|SKIP)\s+\[\s*[\d.]+s\]\s+(?:\(\s*\d+/\d+\)\s+)?(?P<g>\S+)\s+(?P<n>\S+)\s*$",  # cargo nextest
    r"^\s*--- (?P<r>PASS|FAIL|SKIP): (?P<n>\S+)",                                                            # go test -v
    r"^(?P<n>\S+::\S.*?)\s+(?P<r>PASSED|FAILED|SKIPPED|ERROR|XFAIL|XPASS)\b",                                # pytest -v
    r"^(?P<r>PASSED|FAILED|ERROR|SKIPPED)\s+(?P<n>\S+::\S+)",                                                # pytest -rA
    r"^(?P<n>\w+) \((?P<g>[\w.]+)\)(?:\s*\.\.\.)? (?P<r>ok|FAIL|ERROR|skipped)",                             # unittest -v
    r"^\s*(?P<r>[Pp]assed|[Ff]ailed|[Ss]kipped)\s+(?P<n>[\w.+`<>@-]+(?:\(.*?\))?)(?:\s+(?:\[[^\]]*\]|\([\d.,]+\s*\w{1,3}\)))?\s*$",  # dotnet test
    r"^\[\s+(?P<r>OK|FAILED|SKIPPED)\s+\]\s+(?P<n>\S+?)(?:, where .*?)?(?:\s+\(\d+ ms\))?\s*$",             # googletest
    r"^\s*\d+/\d+\s+Test\s+#\d+:\s+(?P<n>\S+)\s+\.+\s*(?P<r>Passed|\*\*\*\w+)",                             # ctest
    r"^Test Case '(?:-\[)?(?P<n>[^']+?)\]?' (?P<r>passed|failed)",                                         # xctest
    r"^(?P<g>\S+) > (?P<n>.+?) (?P<r>PASSED|FAILED|SKIPPED)$",                                              # gradle
    r"^\s*(?P<r>PASS|FAIL)\s+(?P<f>\S+\.\w+)(?:\s+\([\d.]+\s*m?s\))?\s*$",                                 # jest, a line a file
    r"^\s*(?P<r>✓|✔|×|❯)\s+(?:\|?\S+\|\s+)?(?P<f>\S+\.\w+)\s+\(\d+ tests?.*$",                            # vitest, a line a file
    r"^\s*(?P<r>ok|not ok)\s+\d+\s*-?\s*(?P<n>.+?)\s*$",                                                     # TAP
    r"^\s*(?P<r>✓|✔|√|✗|✘|×|✕|\(pass\)|\(fail\)|\(skip\))\s+(?P<n>.+?)(?:\s+[\[(]?[\d.]+\s*m?s[\])]?)?\s*$",   # bun, jest, vitest, mocha, playwright
)]
NOTHING_RAN = re.compile(r"No test matches the given testcase filter|no tests to run|No tests? (?:found|ran|were found)|no tests ran|Total tests: 0\b|Ran 0 tests|^0 pass$|Zero tests ran", re.I | re.M)
UNITTEST_DOC = re.compile(r"^(?P<n>\w+) \((?P<g>[\w.]+)\)\s*$")


def outcome(word):
    word = word.lower()
    return True if word in GOOD else False if word in BAD or word == "❯" else None


def nothing_ran(text, cases):
    """What the runner says when its filter matched nothing, which many of them call a success."""
    if cases:
        return ""
    if re.search(r"^running 0 tests", text, re.M) and not re.search(r"^running [1-9]", text, re.M):
        return "running 0 tests"
    said = NOTHING_RAN.search(text)
    return said.group(0) if said else ""


def read_output(text):
    """The cases a runner printed. A case without a name stands for its whole file."""
    cases, last = [], None
    for line in ANSI.sub("", text).splitlines():
        for pattern in SAID:
            m = pattern.match(line)
            if m:
                g = m.groupdict()
                name = g.get("n") or ""
                cases.append({"name": name, "group": g.get("g") or "", "file": g.get("f") or (name.split("::")[0] if ".py::" in name else ""), "ok": outcome(g["r"])})
                break
        else:
            # unittest prints a test's first line of documentation between its name and its outcome
            m = re.search(r" \.\.\. (ok|FAIL|ERROR|skipped.*)$", line)
            if m and last:
                cases.append({"name": last.group("n"), "group": last.group("g"), "file": "", "ok": outcome(m.group(1).split()[0])})
        last = UNITTEST_DOC.match(line)
    return cases


def read_report(path):
    """JUnit's XML, which most runners can write, and .NET's trx."""
    try:
        tree = ET.parse(path)
    except (ET.ParseError, OSError) as e:
        raise Problem("the report %s does not read: %s" % (path, e))
    cases = []
    for el in tree.iter():
        tag = el.tag.rsplit("}", 1)[-1]
        if tag == "testcase":
            kids = {k.tag.rsplit("}", 1)[-1] for k in el}
            ok = False if kids & {"failure", "error"} else None if "skipped" in kids else True
            cases.append({"name": el.get("name", ""), "group": el.get("classname", ""), "file": el.get("file", ""), "ok": ok})
        elif tag == "UnitTestResult":
            cases.append({"name": el.get("testName", ""), "group": "", "file": "", "ok": {"Passed": True, "Failed": False}.get(el.get("outcome"))})
    return cases


def is_case(test, case):
    """Whether a runner's case is the test a mark stands over: by its name, its class, or its title with values in it."""
    name, group = case["name"].strip(), case["group"].strip()
    if not name:
        return False
    bare = re.sub(r"\s*(?:\(.*\)|\[[^\[\]]*\])\s*$", "", name) or name
    if test in (name, bare):
        return True
    for whole in (name, bare, group):
        if whole.endswith(test) and not re.match(r"[\w]", whole[-len(test) - 1:-len(test)] or " "):
            return True
    if test in re.split(r"::|\s+[>›»]\s+|[./+]", group) + re.split(r"::|\s+[>›»]\s+|[./+]", bare):
        return True
    if re.search(r"%[sdifjoOpc#]|\$[\w{]|\{\w*\}", test):
        pieces = re.split(r"%(?:\d+\$)?[sdifjoOpc#%]|\$\{[^}]*\}|\$[\w.]+|\{\w*\}", test)
        return bool(re.search("(?:^|[\\s>›])" + ".*".join(re.escape(p) for p in pieces) + "$", name))
    return False


def went(entry, cases):
    """True where the test of an evidence entry passed, False where it failed, None where the run doesn't say."""
    whole = {c["ok"] for c in cases if not c["name"] and c["file"] and entry["file"].endswith(re.sub(r"^\.?/", "", c["file"].replace("\\", "/")))}
    mine = [c for c in cases if is_case(entry["test"], c) and (not c["file"] or os.path.basename(c["file"]) == os.path.basename(entry["file"]))]
    stem = re.sub(r"(?:\.(?:test|spec))?\.\w+$", "", os.path.basename(entry["file"])).casefold()
    near = [c for c in mine if stem in (c["group"] + " " + c["file"] + " " + c["name"]).casefold()]
    seen = {c["ok"] for c in near or mine} or (whole if whole == {True} else set())
    return False if False in seen else True if True in seen else None


def run(plan, command, reports):
    """Run a command where the plan's repository is, and hear how it went: (exit code, cases, command as text, output)."""
    text, cases, code = "", [], 0
    started = time.time()
    if command:
        said = command[0] if len(command) == 1 else subprocess.list2cmdline(command)
        shell = len(command) == 1 and bool(re.search(r"[\s&|;<>]", command[0]))
        args = command[0] if shell else [shutil.which(command[0]) or command[0]] + command[1:]
        print("running  %s" % said, flush=True)
        try:
            p = subprocess.Popen(args, cwd=plan.root, shell=shell, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        except OSError as e:
            raise Problem("could not run %s: %s" % (command[0], e))
        kept = []
        for raw in p.stdout:
            kept.append(raw.decode("utf-8", errors="replace"))
        code, text = p.wait(), "".join(kept)
        shown = text.rstrip().splitlines()
        print("\n".join("  | " + cut_to(l, 200) for l in shown[-(60 if code else 12):]))
        cases = read_output(text)
    else:
        said = "reports: " + " ".join(reports)
    for pattern in reports or []:
        paths = glob.glob(os.path.join(plan.root, pattern), recursive=True)
        fresh = [p for p in paths if not command or os.path.getmtime(p) >= started - 2]
        if not fresh:
            print("no report %s%s" % (pattern, " that this run wrote" if paths else ""))
        for p in fresh:
            cases.extend(read_report(p))
    return code, cases, said, text


def proofs(plan):
    """How the tests in the code last went, as far as it is recorded: {(item, file, test): {"ok", "on", "at"}}."""
    return {(e["id"], x["file"], x["test"]): OrderedDict((k, x[k]) for k in ("ok", "on", "at") if k in x) for e in plan.derived["evidence"] for x in e["by"]}


def rewrite(plan, verdict=None):
    """Write the evidence again from the code. `verdict` says how a test went just now, or None where it wasn't run."""
    old, evidence, stamp = proofs(plan), [], (moment(), plan.head()) if verdict else None
    for i, entries in plan.scan()[0].items():
        by = []
        for e in entries:
            row, ok = OrderedDict(e), verdict(i, e) if verdict else None
            if ok is None:
                row.update(old.get((i, e["file"], e["test"]), {}))
            else:
                row.update(ok=ok, on=stamp[0])
                if stamp[1]:
                    row["at"] = stamp[1]
            by.append(row)
        evidence.append(OrderedDict((("id", i), ("by", by))))
    plan.derived["evidence"] = evidence


def record(plan, code, cases, only=None):
    """Write down how the tests that hold items went. `only` ties a run that names no tests to the items it was run for."""
    seen, failed = set(), set()

    def verdict(i, e):
        if e.get("kind") == "record":
            return None
        ok = went(e, cases)
        if ok is None and not cases and only and i in only:
            ok = code == 0
        if ok is not None:
            (seen if ok else failed).add(i)
        return ok

    rewrite(plan, verdict)
    return seen, failed


# ---- the history -------------------------------------------------------------------------------------------


def fold(history):
    state = OrderedDict()
    for r in history:
        for item, _, to in r.get("changes", []):
            if to == "removed":
                state.pop(item, None)
            else:
                state[item] = to
    return state


def difference(before, now):
    return [[i, before.get(i), s] for i, s in now.items() if before.get(i) != s] + [[i, s, "removed"] for i, s in before.items() if i not in now]


def states(items):
    return OrderedDict((i["id"], i.get("state") or "open") for i in items if i.get("id"))


def items_at(plan, commits):
    """The items' states in several commits: [(commit, file)] → [states, or None where there was no plan that reads]."""
    try:
        r = subprocess.run(["git", "cat-file", "--batch"], cwd=plan.root, input="".join("%s:%s\n" % c for c in commits).encode("utf-8"), capture_output=True)
    except OSError:
        return [None] * len(commits)
    out, at, found = r.stdout, 0, []
    for _ in commits:
        end = out.find(b"\n", at)
        head = out[at:end].split(b" ")
        if end < 0 or len(head) != 3 or not head[2].isdigit():
            found.append(None)
            at = end + 1 if end >= 0 else len(out)
            continue
        text, at = out[end + 1:end + 1 + int(head[2])].decode("utf-8", errors="replace"), end + 2 + int(head[2])
        m = re.search(BLOCK % DATA, text, flags=re.S)
        try:
            found.append(states(json.loads(m.group(2)).get("items", [])) if m else None)
        except ValueError:
            found.append(None)
    return found


def trunk(plan):
    """The last commit that is everybody's: where this branch left the main one. What a branch did becomes history when it
    is merged, so that two branches never write the history at once. Nothing before the first commit."""
    remote = "refs/remotes/origin/HEAD"
    r = git(plan.root, "rev-parse", "--symbolic-full-name", "HEAD", remote)
    said = r.stdout.split() if r else []
    if len(said) < 2:
        return ""  # it stops at a HEAD without a commit; a remote it doesn't know, it only says back
    branch = re.sub(r"^refs/heads/", "", said[0])
    main = plan.meta.get("trunk") or ("" if said[1] == remote else re.sub(r"^refs/remotes/", "", said[1]))
    if branch == re.sub(r"^origin/", "", main) if main else branch in ("main", "master"):
        return "HEAD"
    for name in [main] if main else ["origin/main", "origin/master", "main", "master"]:
        base = git_says(plan.root, "merge-base", "HEAD", name)
        if base:
            return base if git_says(plan.root, "ls-tree", "--name-only", base, "--", plan.rel) else "HEAD"
    return "HEAD"


def read_history(plan):
    """The commits of the main branch in which an item was added, moved or removed. What this version changed since is no
    entry: pending() has it, and the next sync after the commit writes it down, so nobody commits for its sake."""
    now, old = states(plan.rows("items")), plan.derived["history"]
    if not plan.in_git:
        kept = [r for r in old if r["on"][:10] != today()]
        changes = difference(fold(kept), now)
        plan.derived["history"] = kept + ([OrderedDict((("on", moment()), ("changes", changes)))] if changes else [])
        return
    end = trunk(plan)
    log = git(plan.root, "log", "--follow", "--first-parent", "-m", "--format=%x01%H%x09%aI%x09%s", "--name-only", end, "--", plan.rel) if end else None
    commits = []
    for chunk in (log.stdout if log and log.returncode == 0 else "").split("\x01")[1:]:
        lines = chunk.split("\n")
        parts = lines[0].split("\t", 2)
        if len(parts) == 3:
            names = [l.strip() for l in lines[1:] if l.strip()]
            commits.append((parts[0], parts[1][:16], parts[2], names[0] if names else plan.rel))
    commits.reverse()
    short = [c[0][:8] for c in commits]
    known = bool(old) and all(r.get("commit") in short for r in old)
    if not known and old and placed(plan.root)["shallow"]:
        return  # a shallow copy, as a build server makes, can't tell more than what is recorded
    kept = list(old) if known else []
    later = commits[short.index(old[-1]["commit"]) + 1:] if known else commits
    state = fold(kept)
    for (full, on, subject, _), seen in zip(later, items_at(plan, [(c[0], c[3]) for c in later]) if later else []):
        changes = difference(state, seen) if seen is not None else []
        if changes:
            kept.append(OrderedDict((("on", on), ("commit", full[:8]), ("subject", subject), ("changes", changes))))
            state = seen
    plan.derived["history"] = kept


def pending(plan):
    """What this version changed since the last commit of the history."""
    changes = difference(fold(plan.derived["history"]), states(plan.rows("items")))
    return [OrderedDict((("on", moment()), ("changes", changes)))] if changes else []


def sync(plan):
    """Write plan-derived again from the code, the specification and the log."""
    before = plan.dumped()
    rewrite(plan)
    held, _, moved = reading(plan)
    for r, at in moved:
        r["at"] = at
    spec = []
    for d in plan.documents():
        gaps = set(unread(d, held[d.id]))
        for n, s in enumerate(d.sections):
            own = [k for k, u in enumerate(d.units) if u["sec"] == n and not u["header"]]
            spec.append(ordered({"doc": d.id, "ref": s["ref"], "title": s["title"], "level": s["level"], "of": len(own) or None,
                                 "unread": [cut_to(d.units[k]["text"], 160) for k in own if k in gaps]}, ("doc", "ref", "title", "level", "of", "unread")))
    plan.derived["spec"] = spec
    read_history(plan)
    return plan.dumped() != before


# ---- the rules ---------------------------------------------------------------------------------------------


class Report:
    def __init__(self):
        self.errors, self.warnings, self.notes = [], [], []

    def show(self, strict=False, brief=False):
        for kind, lines in (("error  ", self.errors), ("warning", self.warnings), ("note   ", [] if brief else self.notes)):
            for line in lines[:12] if brief else lines:
                print("%s  %s" % (kind, line))
            if brief and len(lines) > 12:
                print("%s  … and %d more: check lists them" % (kind, len(lines) - 12))
        bad = self.errors or (strict and self.warnings)
        print("%s: %s, %s" % ("FAILED" if bad else "ok", count(len(self.errors), "error"), count(len(self.warnings), "warning")))
        return 1 if bad else 0


def shape_faults(name, row, new=True):
    """What is wrong with an entry by itself."""
    fields, faults, ident = FIELDS[name], [], row.get("id") or cut_to(row.get("title") or row.get("quote") or row.get("gist") or "?", 40)
    for key, value in row.items():
        if key not in fields:
            near = difflib.get_close_matches(key, fields, n=1)
            faults.append("%s %s: there is no field %r%s" % (name, ident, key, "; did you mean %r" % near[0] if near else "; the fields are " + ", ".join(fields)))
            continue
        kind = fields[key]
        good = (kind == ANY or kind == TEXT and isinstance(value, str) or kind == NUMBER and isinstance(value, (int, float)) and not isinstance(value, bool)
                or kind == LIST and isinstance(value, list) and all(isinstance(v, str) for v in value))
        if not good:
            faults.append("%s %s: %s is %s" % (name, ident, key, kind))
        elif (name, key) in VALUES and value not in VALUES[name, key]:
            faults.append("%s %s: %s is one of %s, not %r" % (name, ident, key, ", ".join(VALUES[name, key]), value))
        elif key == "state" and value not in STATES.get(name, ()):
            faults.append("%s %s: the states are %s, not %r" % (name, ident, ", ".join(STATES.get(name, ())), value))
    for key in NEEDED[name] if new else ():
        if not row.get(key):
            faults.append("%s %s has no %s" % (name, ident, key))
    if isinstance(row.get("id"), str) and name in IDS and not IDS[name].match(row["id"]):
        faults.append("%s %s: an id is %s" % (name, row["id"], IDS_SAID[name]))
    if name == "decisions" and row.get("options") is not None:
        options = row["options"]
        if not isinstance(options, list) or not all(isinstance(o, list) and len(o) == 2 and all(isinstance(x, str) for x in o) for o in options):
            faults.append('decisions %s: options is a list of ["name", "what it gives and costs"]' % ident)
        elif row.get("pick") is not None and not (isinstance(row["pick"], int) and 0 <= row["pick"] < len(options)):
            faults.append("decisions %s: pick is the number of an option, from 0" % ident)
    if name == "tables" and row.get("fields") is not None:
        if not isinstance(row["fields"], list) or not all(isinstance(f, list) and 2 <= len(f) <= 5 and all(isinstance(x, str) for x in f) for f in row["fields"]):
            faults.append('tables %s: fields is a list of ["name", "type", "flags", "phase", "what it means"], the last three as needed' % ident)
    return faults


def links(name, row):
    """The ids an entry points at: (field, id, the kinds it may be of)."""
    to = {"reqs": (), "items": (("answers", ("reqs",)), ("needs", ("items", "decisions", "externals"))), "decisions": (("for", None),),
          "externals": (), "modules": (("uses", ("modules",)),), "tables": (("for", None),), "notes": (("for", None),), "risks": (("for", None),),
          "reuse": (("for", None),)}.get(name, ())
    for field, kinds in to:
        for i in row.get(field) or []:
            yield field, i, kinds or ("items", "areas", "phases", "modules")
    if name in ("items", "tables") and row.get("phase"):
        yield "phase", row["phase"], ("phases",)
    if name == "items":
        yield "area", area_of(row.get("id", "?")), ("areas",)
    if name == "tables" and row.get("module"):
        yield "module", row["module"], ("modules",)


def flags_of(field):
    """A table's field: its flags as letters, and the table and field a foreign key points at."""
    said = field[2] if len(field) > 2 else ""
    letters, target = "", None
    for word in said.split():
        if re.match(r"^[PFUID]+$", word):
            letters += word
        else:
            target = word
    return letters, target


def item_faults(plan, item, evidence):
    """What stands against the state an item claims."""
    state, by, out = item.get("state") or "open", evidence.get(item["id"], []), []
    if state == "built":
        if not by:
            out.append("%s is built, and no test names it" % item["id"])
        if item.get("missing"):
            out.append("%s is built and something is missing: it is partial, or that sentence goes" % item["id"])
        for n in plan.open_needs(item):
            out.append("%s is built, and what it needs isn't there: %s. Either it doesn't need it, or it isn't built" % (item["id"], n))
        for e in by:
            if e.get("ok") is False:
                out.append("%s is built, and its test failed in the last run that had it: %s (%s)" % (item["id"], e["test"], e["file"]))
    elif state == "partial" and not item.get("missing"):
        out.append("%s is partial and doesn't say what is missing" % item["id"])
    elif state == "cut" and not item.get("why"):
        out.append("%s is cut and doesn't say why" % item["id"])
    return out


def loops(plan):
    colour, found = {}, []

    def walk(ident, path):
        colour[ident] = 1
        for n in (plan.get(ident, "items")[1] or {}).get("needs") or []:
            if plan.get(n, "items")[0]:
                if colour.get(n) == 1:
                    found.append(path[path.index(n):] + [n] if n in path else [ident, n])
                elif n not in colour:
                    walk(n, path + [n])
        colour[ident] = 2

    sys.setrecursionlimit(max(5000, sys.getrecursionlimit()))
    for i in plan.items():
        if i["id"] not in colour:
            walk(i["id"], [i["id"]])
    return found


def hold(plan):
    """Every rule, against the entries, the specification and the code."""
    rep, E, W, N = Report(), None, None, None
    E, W, N = rep.errors.append, rep.warnings.append, rep.notes.append

    # the entries by themselves, and what they point at
    for name in FIELDS:
        for row in plan.rows(name):
            for fault in shape_faults(name, row):
                E(fault)
        for ident, n in Counter(r.get("id") for r in plan.rows(name)).items():
            if ident and n > 1:
                E("%s %s is there %d times" % (name, ident, n))
        for row in plan.rows(name):
            for field, i, kinds in links(name, row):
                if not plan.get(i, *kinds)[0]:
                    E("%s %s: %s names %s, which is not among the %s" % (name, row.get("id"), field, i, " or ".join(kinds)))
                elif field == "needs" and plan.get(i, "items")[0] and plan.get(i, "items")[1].get("state") == "cut" and row.get("state") != "cut":
                    E("%s needs %s, which is cut" % (row["id"], i))
    clash = [i for i, rows in plan.index().items() if i and len({n for n, _ in rows} - {"areas", "modules"}) > 1]
    if clash:
        E("the same id stands for two different things: %s" % some(clash))
    tables = {t.get("id"): t for t in plan.rows("tables")}
    for t in plan.rows("tables"):
        for f in t.get("fields") or []:
            _, target = flags_of(f)
            if target:
                table, _, field = target.rpartition(".")
                if table not in tables or not any(x[0] == field for x in tables[table].get("fields") or []):
                    E("table %s: %s points at %s, which there isn't" % (t.get("id"), f[0], target))
    for path in loops(plan):
        E("items need each other in a circle: %s" % " → ".join(path))

    # the specification
    held, faults, moved = reading(plan)
    if not plan.meta.get("spec"):
        W("no specification is named: meta.spec lists the documents this plan answers")
    for d in plan.documents():
        if d.missing:
            E(d.missing)
            continue
        gaps = unread(d, held[d.id])
        if gaps:
            where = OrderedDict((d.sections[d.units[k]["sec"]]["ref"], True) for k in gaps)
            W("%s of %s %s in no requirement, in §%s: spec --gaps shows them" % (count(len(gaps), "statement"), d.title, "is" if len(gaps) == 1 else "are", some(where)))
    for f in faults:
        E(f)
    if moved:
        W("%s: sync writes the new place" % "; ".join("%s is in §%s now" % (r["id"], at) for r, at in moved[:6]))
    answered = {}
    for i in plan.rows("items"):
        for r in i.get("answers") or []:
            answered.setdefault(r, []).append(i)
    open_reqs = [r["id"] for r in plan.rows("reqs") if not r.get("aside") and not answered.get(r.get("id"))]
    if open_reqs:
        W("%s answered by no item: %s" % (count(len(open_reqs), "requirement is", "requirements are"), some(open_reqs, 10)))
    only_cut = [r["id"] for r in plan.rows("reqs") if not r.get("aside") and answered.get(r.get("id")) and all(i.get("state") == "cut" for i in answered[r["id"]])]
    if only_cut:
        W("%s answered only by what was cut: %s. Set aside as later or out, and say who agreed" % (count(len(only_cut), "requirement is", "requirements are"), some(only_cut)))
    dumb = [r["id"] for r in plan.rows("reqs") if r.get("aside") and not r.get("why")]
    if dumb:
        W("%s set aside without a why: %s" % (count(len(dumb), "requirement is", "requirements are"), some(dumb)))
    both = [r["id"] for r in plan.rows("reqs") if r.get("aside") and any(i.get("state") != "cut" for i in answered.get(r.get("id"), ()))]
    if both:
        W("%s set aside and answered by an item all the same: %s" % (count(len(both), "requirement is", "requirements are"), some(both)))
    whole = [r["id"] for r in plan.rows("reqs") if not r.get("quote") and not r.get("aside") and r.get("at") != "said"]
    if whole:
        N("%s a whole section: %s. Fine where the section is one thing" % (count(len(whole), "requirement takes", "requirements take"), some(whole)))

    # the code
    found, stray = plan.scan()
    for name, line, ids, called in stray:
        E("%s:%d names %s above something that is no test: %s" % (name, line, ", ".join(ids), cut_to(called, 60)))
    areas = {area_of(i["id"]) for i in plan.rows("items")}
    for i in found:
        if not plan.get(i, "items")[0]:
            near = difflib.get_close_matches(i, [x["id"] for x in plan.rows("items")], n=1, cutoff=0.7)
            if area_of(i) not in areas and not near:
                continue  # some other comment that happens to begin like a mark
            E("%s names %s, which is no item%s" % (found[i][0]["file"], i, "; did you mean %s" % near[0] if near else ""))
    was = plan.evidence()
    behind = [i for i in OrderedDict.fromkeys(list(found) + list(was))
              if [(e["file"], e["test"], e.get("kind")) for e in found.get(i, [])] != [(e["file"], e["test"], e.get("kind")) for e in was.get(i, [])]]
    if behind:
        E("the tests recorded for %s are not those in the code (%s): run sync" % (count(len(behind), "item"), some(behind)))
    old = proofs(plan)
    evidence = {i: [dict(e, **old.get((i, e["file"], e["test"]), {})) for e in entries] for i, entries in found.items()}

    for i, entries in evidence.items():
        for e in entries:
            if e.get("kind") == "record":
                with io.open(os.path.join(plan.root, e["file"]), encoding="utf-8", errors="replace") as f:
                    words = len(re.findall(r"\w+", f.read()))
                if words < RECORD_WORDS:
                    E("%s is held by the record %s, which says nothing: what was done, when, and what was seen?" % (i, e["file"]))

    # the items
    started = {i.get("phase") for i in plan.items() if i.get("state") in ("built", "partial")}
    for i in plan.rows("items"):
        for f in item_faults(plan, i, evidence):
            E(f)
        if i.get("state") == "cut":
            continue
        outcome_, title = i.get("outcome") or "", i.get("title") or ""
        if not outcome_:
            W("%s has no outcome: what could anyone observe afterwards?" % i["id"])
        elif len(outcome_.split()) < 4:
            W("%s: the outcome “%s” is too short to fail" % (i["id"], outcome_))
        elif VAGUE.search(outcome_):
            W("%s: an outcome with “%s” in it can't fail: say what is seen" % (i["id"], VAGUE.search(outcome_).group(0)))
        else:
            a, b = set(norm(outcome_).split()), set(norm(title).split())
            if len(a - b) <= max(1, len(a) // 5):
                W("%s: the outcome says only what the title says" % i["id"])
        if not i.get("answers") and not i.get("why"):
            W("%s answers no requirement and doesn't say why it is there" % i["id"])
        if plan.rows("phases") and not i.get("phase"):
            W("%s is in no phase" % i["id"])
        late = [n for n in i.get("needs") or [] if plan.get(n, "items")[0] and plan.phase_rank(plan.get(n, "items")[1].get("phase")) > plan.phase_rank(i.get("phase"))]
        if late:
            W("%s, in %s, needs %s of a later phase" % (i["id"], i.get("phase"), some(late)))
        if (i.get("hours") or 0) > BIG_HOURS or len(i.get("answers") or []) > BIG_ANSWERS:
            W("%s is more than one piece of work (%s): split it" % (i["id"], "%g hours" % i["hours"] if (i.get("hours") or 0) > BIG_HOURS else "%d requirements" % len(i["answers"])))
        if i.get("state") in (None, "open") and evidence.get(i["id"]):
            N("%s has a test and isn't claimed: %s" % (i["id"], evidence[i["id"]][0]["test"]))
    unseen = [i["id"] for i in plan.items() if i.get("state") == "built" and any(e.get("ok") is None and e.get("kind") is None for e in evidence.get(i["id"], ()))]
    if unseen:
        N("%s built with a test no recorded run has seen pass: %s. verify -- the suite's command" % (count(len(unseen), "item is", "items are"), some(unseen)))

    # people
    needed = Counter(n for i in plan.items() for n in i.get("needs") or [])
    for d in plan.rows("decisions"):
        state = d.get("state") or "open"
        if state != "open" and d.get("pick") is None and not d.get("said"):
            E("decision %s is %s and doesn't say what for" % (d["id"], state))
        if state == "open":
            if len(d.get("options") or []) < 2:
                W("decision %s has no options to choose from" % d["id"])
            elif d.get("pick") is None or not d.get("why"):
                W("decision %s has no recommendation: pick, and why" % d["id"])
            if not needed[d["id"]] and not d.get("for"):
                W("decision %s is open and nothing waits for it or is shaped by it" % d["id"])
        if state == "open" and d.get("by") in started:
            W("decision %s was needed by %s, which has begun" % (d["id"], d["by"]))
    for x in plan.rows("externals"):
        if not needed[x["id"]]:
            W("%s is to be provided and no item needs it" % x["id"])
    assumed = [d["id"] for d in plan.rows("decisions") if d.get("state") == "assumed"]
    if assumed:
        N("%s and nobody has confirmed: %s" % (count(len(assumed), "choice is assumed", "choices are assumed"), some(assumed)))

    told = sum(1 + len(n.get("points") or []) for n in plan.rows("notes") if not n.get("for"))
    if told > TOLD_TO_ALL:
        W("%d lines of rules are for no area, item or module: a brief only names them then. Give each a \"for\", and keep without one what every item needs" % told)

    # phases, areas, and the pictures beside them
    icons = set(re.findall(r'<symbol id="d-([\w-]+)"', plan.text))
    for name in ("areas", "phases", "modules", "notes"):
        for row in plan.rows(name):
            if row.get("icon") and icons and row["icon"] not in icons:
                W("%s %s: the page has no icon %r%s" % (name, row.get("id"), row["icon"], "; near it: " + ", ".join(difflib.get_close_matches(row["icon"], icons, n=4, cutoff=0.4) or sorted(icons)[:8])))
    for p in plan.rows("phases"):
        mine = [i for i in plan.items() if i.get("phase") == p["id"]]
        if not mine:
            W("phase %s has no items" % p["id"])
        if not p.get("done"):
            W("phase %s doesn't say when it is done" % p["id"])
        if p.get("met") and any(i.get("state") != "built" for i in mine):
            W("phase %s is met, and %s" % (p["id"], some([i["id"] for i in mine if i.get("state") != "built"]) + " isn't built"))
    empty = [a["id"] for a in plan.rows("areas") if not any(area_of(i["id"]) == a["id"] for i in plan.rows("items"))]
    if empty:
        W("%s no items: %s" % (count(len(empty), "area has", "areas have"), some(empty)))

    return rep


# ---- who is building what ----------------------------------------------------------------------------------


def leases(plan):
    """Kept beside the repository, not in it: every worktree of this copy sees them, and no commit carries them."""
    where = placed(plan.root).get("common", "") if plan.in_git else ""
    path = os.path.join(where or os.path.dirname(plan.path), "development-plan-taken.json" if where else ".taken.json")
    try:
        with io.open(path, encoding="utf-8") as f:
            held = json.load(f)
    except (OSError, ValueError):
        held = {}
    old = (datetime.datetime.now() - datetime.timedelta(hours=LEASE_HOURS)).strftime("%Y-%m-%dT%H:%M")
    mine = {i: v for i, v in held.get(plan.rel, {}).items() if v.get("on", "") > old}
    return path, held, mine


def lease(plan, ident, by):
    path, held, mine = leases(plan)
    if by is None:
        mine.pop(ident, None)
    else:
        mine[ident] = {"by": by, "on": moment()}
    if held.get(plan.rel, {}) != mine:
        held[plan.rel] = mine
        write_whole(path, json.dumps(held, ensure_ascii=False, indent=1) + "\n")


# ---- to read it --------------------------------------------------------------------------------------------


def tool(plan):
    return "%s %s" % ("python" if shutil.which("python") or os.name == "nt" else "python3", plan.meta.get("tool") or os.path.basename(__file__))


def lanes(plan, items):
    """Groups of items that don't touch each other: two in one area, or over the same module or path, are in one lane."""
    groups = []
    for i in items:
        mine = {area_of(i["id"])}
        paths = {t.rstrip("/") for t in i.get("touches") or []}
        near = [g for g in groups if g["areas"] & mine or any(a == b or a.startswith(b + "/") or b.startswith(a + "/") for a in g["paths"] for b in paths)]
        whole = {"areas": set(mine), "paths": set(paths), "items": [i]}
        for g in near:
            whole["areas"] |= g["areas"]
            whole["paths"] |= g["paths"]
            whole["items"] = g["items"] + whole["items"]
            groups.remove(g)
        groups.append(whole)
    return groups


def cmd_next(plan, args):
    taken = leases(plan)[2]
    live = plan.items()
    by_state = Counter(plan.shown(i) for i in live)
    partial = [i for i in live if i.get("state") == "partial"]
    ready = [i for i in live if plan.shown(i) == "ready" and i["id"] not in taken]
    ready.sort(key=lambda i: (plan.phase_rank(i.get("phase")), -len(plan.opens(i["id"]))))
    first = ready[0].get("phase") if ready else None
    now = ready if args.all else [i for i in ready if i.get("phase") == first]
    groups = sorted(lanes(plan, now), key=lambda g: (min(plan.phase_rank(i.get("phase")) for i in g["items"]), -max(len(plan.opens(i["id"])) for i in g["items"])))
    if args.json:
        print(json.dumps({"partial": [i["id"] for i in partial], "taken": taken, "lanes": [[dict(i, opens=len(plan.opens(i["id"]))) for i in sorted(
            g["items"], key=lambda i: -len(plan.opens(i["id"])))] for g in groups]}, ensure_ascii=False, indent=1))
        return 0
    print("%s ready, %d queued behind other items, %d waiting for people, %d partial" % (by_state["ready"], by_state["queued"], by_state["waiting"], len(partial)))
    if taken:
        print("\nbeing built")
        for i, v in taken.items():
            print("  %-28s by %s since %s" % (i, v["by"], v["on"].replace("T", " ")))
    if partial:
        print("\nfinish first")
        for i in partial:
            print("  %-28s missing: %s" % (i["id"], i.get("missing", "?")))
    if now:
        print("\nready%s, in %s. Items of different lanes can be built at the same time; those of one, one after another" % (
            " in %s" % first if first and not args.all else "", count(len(groups), "lane")))
    for g in groups:
        rows = sorted(g["items"], key=lambda i: (plan.phase_rank(i.get("phase")), -len(plan.opens(i["id"]))))
        print("  %s" % " + ".join(sorted(g["areas"])))
        for i in rows[:args.n]:
            opens = len(plan.opens(i["id"]))
            print("    %-28s %s%s%s" % (i["id"], i.get("title", ""), "  (opens %d)" % opens if opens else "", "  %gh" % i["hours"] if i.get("hours") else ""))
        if len(rows) > args.n:
            print("    … and %d more" % (len(rows) - args.n))
    if len(ready) > len(now):
        print("\n%d more ready in later phases: --all" % (len(ready) - len(now)))
    if not ready and not partial:
        print("\nnothing can be built: %s" % ("ask lists what it waits for" if by_state["waiting"] else "everything in scope is built"))
    return 0


def quoted(plan, r):
    where = "asked for %s%s" % (r.get("on", ""), " by " + r["who"] if r.get("who") else "") if r.get("at") == "said" else "§" + str(r.get("at"))
    doc, n = place(plan, r.get("at")) if r.get("at") != "said" else (None, None)
    return "%s%s" % (where, " " + doc.sections[n]["title"] if doc and n is not None else "")


def chosen(d):
    said = d.get("said")
    pick = d["options"][int(d["pick"])][0] if d.get("options") and d.get("pick") is not None else None
    return ". ".join(x.rstrip(".") for x in (pick, said) if x)


def wrap(text, indent, width=118):
    words, lines, line = str(text).split(), [], ""
    for w in words:
        if line and len(line) + len(w) + 1 > width - len(indent):
            lines.append(line)
            line = w
        else:
            line = (line + " " + w).strip()
    return ("\n" + indent).join(lines + [line])


def say(label, text, indent=2):
    pad = " " * indent
    print(pad + label + ("  " if label else "") + wrap(text, pad + " " * (len(label) + 2 if label else 0)))


COMMENT = {".py": "#", ".rb": "#", ".sh": "#", ".ps1": "#", ".yml": "#", ".yaml": "#", ".toml": "#", ".ex": "#", ".exs": "#", ".nim": "#", ".r": "#", ".jl": "#",
           ".lua": "--", ".sql": "--", ".hs": "--", ".elm": "--", ".clj": ";;", ".erl": "%"}


def cmd_brief(plan, args):
    name, item = plan.get(args.id, "items")
    if not name:
        raise Problem(unknown(plan, args.id))
    if args.take:
        cmd_take(plan, argparse.Namespace(id=args.id, by=args.take, force=False))
    ident, state = item["id"], plan.shown(item)
    evidence, taken = plan.evidence(), leases(plan)[2].get(args.id)
    area = plan.get(area_of(ident), "areas")[1] or {}
    phase = plan.get(item.get("phase"), "phases")[1] or {}
    print("%s  %s" % (ident, item.get("title", "")))
    print("  %s · %s%s%s" % (state, area.get("title", area_of(ident)), " · %s %s" % (phase["id"], phase.get("title", "")) if phase else "",
                             " · %g hours" % item["hours"] if item.get("hours") else "") + (" · being built by %s since %s" % (taken["by"], taken["on"].replace("T", " ")) if taken else ""))
    print("\nOUTCOME, which its test asserts")
    say("", item.get("outcome") or "not written yet: write it before anything else")
    if item.get("missing"):
        say("missing:", item["missing"])
    if item.get("note"):
        say("note:", item["note"])
    if item.get("why"):
        say("why it is here:", item["why"])
    if item.get("answers"):
        print("\nWHAT WAS ASKED FOR, word for word")
        for r in item["answers"]:
            q = plan.get(r, "reqs")[1] or {}
            print("  %s  %s" % (r, quoted(plan, q)))
            say("", "“%s”" % q["quote"] if q.get("quote") else "the whole section: spec %s" % q.get("at"), 4)
            if q.get("gist"):
                say("=", q["gist"], 4)
    left = plan.open_needs(item)
    if left:
        print("\nNOT YET: this item %s" % ("waits" if state == "waiting" else "comes after"))
        for n in left:
            print("  %-26s %s" % (n, (plan.get(n)[1] or {}).get("title", "")))
    shaping = [d for d in plan.rows("decisions") if d["id"] in (item.get("needs") or []) or plan.governs(d, item)]
    for kind, text in (("decided", "\nDECIDED"), ("assumed", "\nASSUMED: nobody has confirmed these. Build so that they can change")):
        rows = [d for d in shaping if d.get("state") == kind]
        if rows:
            print(text)
            for d in rows:
                say(d["id"], "%s %s.%s" % (d["title"], chosen(d).rstrip("."), " " + d["why"] if d.get("why") else ""))
    if item.get("touches"):
        print("\nWHERE")
        for t in item["touches"]:
            m = plan.get(t, "modules")[1]
            say(t, "%s%s" % (m.get("path", "") + ": " if m.get("path") else "", m.get("about") or m["title"]) if m else "")
    tables = [t for t in plan.rows("tables") if plan.governs(t, item)]
    if tables:
        print("\nTABLES")
        for t in tables:
            say(t["id"], ", ".join("%s %s" % (f[0], f[1]) + (" → " + flags_of(f)[1] if flags_of(f)[1] else "") for f in t.get("fields") or []))
    built = [n for n in item.get("needs") or [] if plan.get(n, "items")[0] and n not in left]
    beside = [i["id"] for i in plan.items() if area_of(i["id"]) == area_of(ident) and i.get("state") == "built" and i["id"] not in built and i["id"] != ident]
    if built or beside:
        print("\nTHERE ALREADY: read their tests for how things are done here")
        for n in built + beside[:6]:
            files = OrderedDict((e["file"], 1) for e in evidence.get(n, []))
            print("  %-26s %s%s" % (n, "it stands on this · " if n in built else "", some(files, 2) or "no test names it"))
    notes = [n for n in plan.rows("notes") if not n.get("for") or plan.governs(n, item)]
    short = sum(1 + len(n.get("points") or []) for n in notes if not n.get("for")) > TOLD_TO_ALL
    for kind, text in (("rule", "RULES that hold here"), ("trap", "TRAPS others fell into"), ("leave", "LEAVE ALONE")):
        rows = sorted((n for n in notes if n.get("kind", "rule") == kind), key=lambda n: not n.get("for"))
        if rows:
            print("\n" + text)
            for n in rows:
                named = short and not n.get("for") and n.get("points")
                say(n["id"], n["title"] + ("   (show %s)" % n["id"] if named else ""))
                for p in n.get("points") or [] if not named else []:
                    say("-", p, 4)
    risks = [r for r in plan.rows("risks") if plan.governs(r, item)]
    if risks:
        print("\nRISKS")
        for r in risks:
            say(r["id"], "%s %s" % (r["title"].rstrip(".") + ".", r.get("plan", "")))
    reuse = [r for r in plan.rows("reuse") if plan.governs(r, item)]
    if reuse:
        sources = {s.get("id"): s for s in plan.meta.get("sources") or []}
        print("\nTAKE FROM")
        for r in reuse:
            say(r["id"], "%s (%s, %s)%s" % (r["title"], (sources.get(r["from"]) or {}).get("path") or r["from"], r.get("mode", "reference"), ": " + r["change"] if r.get("change") else ""))
            for p in r.get("paths") or []:
                print("      " + p)
    mine = evidence.get(ident, [])
    commands = plan.meta.get("commands") or {}
    around = [e["file"] for n in [ident] + built + beside for e in evidence.get(n, []) if not e.get("kind")]
    sign = COMMENT.get(os.path.splitext(around[0])[1].lower(), "//") if around else "//"
    print("\nPROVE IT")
    if mine:
        for e in mine:
            print("  held by  %s  (%s)%s" % (e["test"], e["file"], {True: ", passed ", False: ", FAILED "}.get(e.get("ok"), "") + e.get("on", "").replace("T", " ")))
    else:
        print("  write the test of the outcome first, and see it fail. Above it:   %s %s %s" % (sign, plan.marker, ident))
    for key, value in commands.items():
        print("  %-7s  %s" % (key, value))
    print("  then     %s claim %s built -- <the command that runs that test>" % (tool(plan), ident))
    opens = plan.opens(ident)
    if opens:
        print("\nWAITING FOR IT  %s" % some(opens, 8))
    print("\nThe code, the test and the plan belong in one commit. `%s loop` says what to do when it turns out different." % tool(plan))
    return 0


def weight(plan, ident):
    return plan.opens(ident)


def cmd_ask(plan, args):
    decisions = [d for d in plan.rows("decisions") if (d.get("state") or "open") == "open"]
    decisions.sort(key=lambda d: (plan.phase_rank(d.get("by")), -len(weight(plan, d["id"]))))
    externals = sorted((x for x in plan.rows("externals") if x.get("state") != "done"), key=lambda x: (plan.phase_rank(x.get("by")), -len(weight(plan, x["id"]))))
    assumed = [d for d in plan.rows("decisions") if d.get("state") == "assumed"]
    if args.json:
        print(json.dumps({"decisions": [dict(d, holds=weight(plan, d["id"])) for d in decisions], "externals": [dict(x, holds=weight(plan, x["id"])) for x in externals],
                          "assumed": assumed}, ensure_ascii=False, indent=1))
        return 0
    if decisions:
        print("TO DECIDE")
    for d in decisions:
        holds = weight(plan, d["id"])
        print("  %s  %s%s%s" % (d["id"], d["title"], "  [%s]" % d["who"] if d.get("who") else "", "  needed by %s" % d["by"] if d.get("by") else ""))
        if d.get("about"):
            say("", d["about"], 6)
        for n, o in enumerate(d.get("options") or []):
            say("%d%s" % (n, "*" if n == d.get("pick") else " "), "%s: %s" % (o[0], o[1]), 6)
        if d.get("why"):
            say("* recommended:", d["why"], 6)
        print("      holds up %s" % (count(len(holds), "item") + ": " + some(holds) if holds else "nothing yet; it shapes %s" % some(d.get("for") or ["nothing"])))
    if externals:
        print("%sTO PROVIDE" % ("\n" if decisions else ""))
    for x in externals:
        holds = weight(plan, x["id"])
        print("  %s  %s%s%s" % (x["id"], x["title"], "  [%s]" % x["who"] if x.get("who") else "", "  needed by %s" % x["by"] if x.get("by") else ""))
        if x.get("about"):
            say("", x["about"], 6)
        print("      holds up %s" % (count(len(holds), "item") + ": " + some(holds) if holds else "nothing"))
    if assumed:
        print("%sTO CONFIRM: the work goes on as if these were decided" % ("\n" if decisions or externals else ""))
        for d in assumed:
            say(d["id"], "%s %s" % (d["title"], chosen(d)))
    if not (decisions or externals or assumed):
        print("nothing waits for a person")
    return 0


def bar(done, of, width=20):
    n = int(width * done / of) if of else 0
    return "#" * n + "." * (width - n)


def cmd_status(plan, args):
    live = plan.items()
    c = Counter(plan.shown(i) for i in live)
    cut = len(plan.rows("items")) - len(live)
    if args.json:
        print(json.dumps({"built": c["built"], "partial": c["partial"], "ready": c["ready"], "queued": c["queued"], "waiting": c["waiting"], "scope": len(live), "cut": cut}))
        return 0
    print("%s: %d of %d built (%d%%)" % (plan.meta.get("name", "plan"), c["built"], len(live), 100 * c["built"] // max(1, len(live)))
          + "".join(" · %d %s" % (n, s) for s, n in (("partial", c["partial"]), ("ready", c["ready"]), ("queued", c["queued"]), ("waiting for people", c["waiting"]), ("cut", cut)) if n))
    rows = [(p["id"], p["title"], [i for i in live if i.get("phase") == p["id"]], p.get("met")) for p in plan.rows("phases")] or [
        (a["id"], a["title"], [i for i in live if area_of(i["id"]) == a["id"]], None) for a in plan.rows("areas")]
    wide = max([len(r[1]) for r in rows] or [0])
    for ident, title, its, met in rows:
        done = sum(i.get("state") == "built" for i in its)
        print("  %-4s %-*s %4d/%-4d %s%s" % (ident, wide, title, done, len(its), bar(done, len(its)), "  met " + cut_to(met, 40) if met else ""))
    held, _, _ = reading(plan)
    reqs = [r for r in plan.rows("reqs")]
    asked = [r for r in reqs if not r.get("aside")]
    by = {}
    for i in live:
        for r in i.get("answers") or []:
            by.setdefault(r, []).append(i)
    done = [r for r in asked if by.get(r["id"]) and all(i.get("state") == "built" for i in by[r["id"]])]
    gaps = sum(len(unread(d, held[d.id])) for d in plan.documents() if not d.missing)
    print("  asked for  %s, %d answered by items, %d of them built · %d set aside%s" % (
        count(len(asked), "requirement"), sum(1 for r in asked if by.get(r["id"])), len(done), len(reqs) - len(asked), " · %d statements unread" % gaps if gaps else ""))
    evidence = plan.evidence()
    built = [i for i in live if i.get("state") == "built"]
    passed = [i for i in built if evidence.get(i["id"]) and all(e.get("ok") or e.get("kind") for e in evidence[i["id"]])]
    dates = sorted(e["on"][:10] for i in passed for e in evidence[i["id"]] if e.get("on"))
    print("  proof      %d of %d built items hold in the last run that had their tests%s" % (len(passed), len(built), "; runs of %s" % (dates[0] if dates[0] == dates[-1] else "%s to %s" % (dates[0], dates[-1])) if dates else ""))
    print("  people     %d to decide, %d to provide, %d assumed" % (sum((d.get("state") or "open") == "open" for d in plan.rows("decisions")),
          sum(x.get("state") != "done" for x in plan.rows("externals")), sum(d.get("state") == "assumed" for d in plan.rows("decisions"))))
    since = (datetime.date.today() - datetime.timedelta(days=14)).isoformat()
    history = plan.derived["history"] + pending(plan)
    late = {ch[0]: r["on"][:10] for r in history for ch in r["changes"] if r["on"][:10] > since and ch[2] == "built"}
    if late:
        print("  pace       %d built in the last 14 days, on %s of them" % (len(late), len(set(late.values()))))
    if args.since:
        at = next((n for n, r in enumerate(history) if r.get("commit") and str(r["commit"]).startswith(args.since[:8])), None)
        later = history[at + 1:] if at is not None else [r for r in history if r["on"][:len(args.since)] >= args.since]
        print("since %s%s" % (args.since, "" if later else ": nothing"))
        for r in later:
            print("  %s %s %s" % (r["on"].replace("T", " "), r.get("commit") or "(not committed)", r.get("subject", "")))
            for ident, was, to in r["changes"]:
                print("      %-28s %s  %s" % (ident, "added" + (", " + to if to != "open" else "") if was is None else "%s → %s" % (was, to), (plan.get(ident)[1] or {}).get("title", "")))
    return 0


def unknown(plan, ident):
    near = difflib.get_close_matches(ident, [i for i in plan.index() if i], n=4, cutoff=0.5) or [i for i in plan.index() if i and ident in i][:4]
    return "there is no %s%s" % (ident, "; did you mean %s" % ", ".join(near) if near else ": find WORD looks for it")


def cmd_show(plan, args):
    rows = plan.index().get(args.id)
    if not rows:
        raise Problem(unknown(plan, args.id))
    for name, row in rows:
        if args.json:
            print(json.dumps(row, ensure_ascii=False, indent=1))
            continue
        print("%s, one of the %s" % (args.id, name))
        for k in FIELDS[name]:
            v = row.get(k)
            if k == "id" or v in (None, "", []):
                continue
            if k == "options":
                for n, o in enumerate(v):
                    say("option %d%s" % (n, " (picked)" if n == row.get("pick") else ""), "%s: %s" % tuple(o))
            elif k == "fields":
                for f in v:
                    print("  field     " + "  ".join(x for x in f if x))
            else:
                say("%-9s" % k, ", ".join(v) if isinstance(v, list) and all(len(x) < 60 for x in v) else " / ".join(v) if isinstance(v, list) else v)
        if name == "items":
            print("  shown as   %s" % plan.shown(row))
            for e in plan.evidence().get(args.id, []):
                print("  held by    %s  (%s)%s" % (e["test"], e["file"], {True: "  passed ", False: "  FAILED "}.get(e.get("ok"), "") + e.get("on", "").replace("T", " ")))
            for r in plan.derived["history"] + pending(plan):
                for ident, was, to in r["changes"]:
                    if ident == args.id:
                        print("  history    %s  %s  %s" % (r["on"][:10], "added" + (", " + to if to != "open" else "") if was is None else "%s → %s" % (was, to), r.get("commit") or "(not committed)"))
        back = [("%s %s" % (k, r["id"])) for k in FIELDS for r in plan.rows(k) for f, i, _ in links(k, r) if i == args.id and not (k == "items" and f in ("area", "phase"))]
        if back:
            say("named by ", some(back, 20))
    return 0


def cmd_find(plan, args):
    words = [norm(w) for w in args.words]
    n = 0
    for name in FIELDS:
        for row in plan.rows(name):
            if all(w in norm(json.dumps(row, ensure_ascii=False)) for w in words):
                n += 1
                print("%-10s %-24s %s%s" % (name, row.get("id"), cut_to(row.get("title") or row.get("gist") or row.get("quote") or "", 100), "  [%s]" % plan.shown(row) if name == "items" else ""))
    for d in plan.documents():
        for u in d.units:
            if all(w in u["norm"] for w in words):
                n += 1
                print("%-10s §%-23s %s" % ("said", d.ref(d.sections[u["sec"]]["ref"]), cut_to(u["text"], 140)))
    if not n:
        print("nothing holds %s" % " and ".join(args.words))
    return 0 if n else 1


def cmd_spec(plan, args):
    docs = plan.documents()
    if not docs:
        raise Problem("no specification is named: meta.spec")
    held, faults, _ = reading(plan)
    if args.pictures:
        return pictures(plan, args.pictures)
    if args.reqs:
        for r in plan.rows("reqs"):
            by = [i["id"] for i in plan.items() if r["id"] in (i.get("answers") or [])]
            print("%-10s %s  %s" % (r["id"], cut_to(r.get("gist") or r.get("quote") or "all of §%s" % r.get("at"), 170), "[%s] %s" % (r["aside"], cut_to(r.get("why"), 60)) if r.get("aside") else "→ " + (some(by, 4) or "NOTHING")))
        return 0
    if args.ref:
        doc, n = place(plan, args.ref)
        if n is None:
            near = difflib.get_close_matches(args.ref, [d.ref(s["ref"]) for d in docs for s in d.sections], n=5, cutoff=0.4)
            raise Problem("there is no section %s%s" % (args.ref, "; near it: " + ", ".join(near) if near else ""))
        inside, s, number = doc.within(n), doc.sections[n], 0
        print("§%s %s   %s, %d in no requirement yet" % (doc.ref(s["ref"]), s["title"], count(len(inside), "statement"), sum(k not in held[doc.id] for k in inside)))
        last = n
        for k, u in enumerate(doc.units):
            if not n <= u["sec"] < s["end"]:
                continue
            for m in range(last + 1, u["sec"] + 1):
                print("\n%s §%s %s" % ("#" * min(6, doc.sections[m]["level"] + 1), doc.ref(doc.sections[m]["ref"]), doc.sections[m]["title"]))
            last = max(last, u["sec"])
            if u["header"]:
                print("       (%s)" % u["text"])
                continue
            number += 1
            by = held[doc.id].get(k)
            if args.gaps and by:
                continue
            say("[%d]" % number, u["text"] + ("   ← " + ", ".join(by) if by else ""), 1)
        return 0
    for d in docs:
        if d.missing:
            print(d.missing)
            continue
        words = sum(len(u["text"].split()) for u in d.units)
        gaps = unread(d, held[d.id])
        shown = sum(u["text"].startswith("[picture") for u in d.units)
        print("%s  %s: %s, %s, %d words%s; %d in no requirement yet%s" % (d.id, d.path, count(len(d.sections), "section"), count(sum(not u["header"] for u in d.units), "statement"), words,
              ", %s" % count(shown, "picture") if shown else "", len(gaps), " (later scope)" if d.later else ""))
        for n, s in enumerate(d.sections):
            own = [k for k in range(len(d.units)) if d.units[k]["sec"] == n and not d.units[k]["header"]]
            left = [k for k in own if k not in held[d.id]]
            if args.gaps:
                if left:
                    print("  §%s %s" % (d.ref(s["ref"]), s["title"]))
                    for k in left:
                        say("-", cut_to(d.units[k]["text"], 200), 6)
            else:
                print("  %s§%s %s%s" % ("  " * min(5, s["level"] - 1 if s["level"] < 9 else 0), d.ref(s["ref"]), cut_to(s["title"], 80),
                                         "   %d%s" % (len(own), "" if not left else ", %d unread" % len(left) if len(left) < len(own) else ", unread") if own else ""))
    for f in faults:
        print("error  " + f)
    return 0


def pictures(plan, where):
    """Pictures embedded in a specification, as files to look at: a diagram asks for things too."""
    os.makedirs(where, exist_ok=True)
    n = 0
    for d in plan.documents():
        if d.missing:
            continue
        for m in re.finditer(r"(?:\[([^\]]+)\]:\s*<?|!\[([^\]]*)\]\(\s*<?)data:image/(\w+)[^,]*;base64,([A-Za-z0-9+/=]+)", d.text):
            n += 1
            path = os.path.join(where, "%s-%s.%s" % (d.id, re.sub(r"\W+", "-", m.group(1) or m.group(2) or str(n)), {"jpeg": "jpg", "svg": "svg"}.get(m.group(3), m.group(3))))
            with open(path, "wb") as f:
                f.write(base64.b64decode(m.group(4) + "=" * (-len(m.group(4)) % 4)))
            print(path)
    if not n:
        print("no picture is embedded")
    return 0


LOOP = """{name} is built from a plan: {rel}. A person opens it in a browser. You read it through {tool}:
the file is large, and one of its two blocks is written by the tool alone.

An item is one behaviour with an outcome that a test asserts. "Built" means that a test names the item and was seen
passing. Whatever is told about the project's state is computed from that, so there is nothing else to keep up to date.

Before you build
  next                     what can be built now; items of different lanes can be built at the same time
  find WORD ...            whether the plan has what you were asked for. If it hasn't, add it before you build it: apply,
                           with the person's own words as a requirement at "said", and an item that answers it
  brief ID --take NAME     the outcome, the words of the specification, decisions, rules, traps, and where to look
Build it
  1. Write the test of the outcome first, with   {marker} ID   in a comment above it. See it fail.
  2. Build until it passes.
  3. claim ID built -- COMMAND, where COMMAND runs that test. Several ids may share a claim and its run.
     Only a part of it is there: claim ID partial --missing "what isn't".
  4. The code, the test and the plan belong in one commit. None is needed only to record another.
When it turns out different
  The outcome was wrong       change it with apply, and give the reason in the commit's message. Never weaken it to
                              what you happened to build. An id is for good: reword the title, not the id.
  It is two things            the id stays with the part its test holds; the rest becomes a new item.
  Only a person can choose    add a decision with its options and your recommendation. If it can be changed later at little
                              cost, claim it assumed and go on. If it costs money, can't be undone, or concerns people's
                              data or a contract, leave it open, and take another item. ask prints what to put to them.
  You learned something       a rule, a trap or a risk that the next agent should know goes into the plan, for its area.
  It isn't wanted any more    claim ID cut --why "who decided, and why". Never delete an item that was ever committed.
  The specification changed   check names the quotations that no longer hold, and spec --gaps what is new.

apply FILE takes JSON in the shape of the plan's own lists. An entry whose id exists is changed in the fields given (null
takes one away); any other is added. Entries without an id are numbered.
  {{"reqs": [{{"at": "said", "quote": "an order can be cancelled until it is packed", "who": "client"}}],
   "items": [{{"id": "orders.cancel", "title": "Cancel an order", "outcome": "...", "phase": "P1", "answers": ["said-1"]}}],
   "notes": [{{"kind": "trap", "title": "...", "points": ["..."], "for": ["orders"]}}]}}
Fields: {fields}
"""


def cmd_loop(plan, args):
    print(LOOP.format(name=plan.meta.get("name", "This project"), rel=plan.rel, tool=tool(plan), marker=plan.marker,
                      fields="\n        ".join("%s: %s" % (n, ", ".join(f)) for n, f in FIELDS.items())))
    return 0


# ---- to change it ------------------------------------------------------------------------------------------


def units_said(text, most):
    out = []
    for part in re.split(r"[,\s]+", str(text).strip()):
        m = re.match(r"^(\d+)(?:-(\d+))?$", part)
        if not m:
            raise ValueError("units is numbers as spec prints them: \"1-3,5\", not %r" % text)
        a, b = int(m.group(1)), int(m.group(2) or m.group(1))
        if not 1 <= a <= b <= most:
            raise ValueError("units %s: the section has %d statements" % (part, most))
        out.extend(range(a, b + 1))
    return out


def shortened(text, most=260):
    """A long statement by its beginning and its end: enough to find it by, and to see it change."""
    if len(text) <= most:
        return text.replace("…", " … ")
    return text[:180].rsplit(" ", 1)[0] + " … " + text[-60:].split(" ", 1)[-1]


def settle_req(plan, row, faults):
    """A new requirement's quotation, place and id."""
    said = cut_to(row.get("gist") or row.get("quote") or row.get("units") or "?", 40)
    if row.get("at") == "said":
        row.pop("units", None)
        row.setdefault("on", today())
        prefix = "said"
    else:
        doc, n = place(plan, row.get("at"))
        if doc is None or doc.missing or n is None:
            faults.append("reqs %s: %s" % (said, doc.missing if doc is not None and doc.missing else "there is no section %s" % row.get("at")))
            return
        units = None
        if row.get("units") is not None:
            inside = doc.within(n)
            try:
                units = [inside[k - 1] for k in units_said(row.pop("units"), len(inside))]
            except ValueError as e:
                faults.append("reqs at %s: %s" % (row.get("at"), e))
                return
            row.setdefault("quote", " … ".join(shortened(doc.units[k]["text"]) for k in units))
        elif row.get("quote"):
            units, lost = doc.locate(row["quote"], n)
            if lost is not None:
                near = doc.nearest(lost)
                faults.append("reqs at %s: these words are not in §%s: “%s”%s" % (row["at"], row["at"], cut_to(lost, 90), "; the nearest: “%s”" % cut_to(near["text"], 120) if near else ""))
                return
        if units:
            row["at"] = doc.ref(doc.home(units) or doc.sections[n]["ref"])
            code = CODE_AT.match(doc.units[units[0]]["text"])
            if code and not row.get("id") and re.search(r"[-_]|^[A-Z]{2,}\d", code.group(1)) and not plan.get(code.group(1))[0]:
                row["id"] = code.group(1)
        prefix = re.sub(r"\s+", "-", row["at"])
    if not row.get("id"):
        taken = [r.get("id", "") for r in plan.rows("reqs")]
        k = 1
        while "%s-%d" % (prefix, k) in taken:
            k += 1
        row["id"] = "%s-%d" % (prefix, k)


def cmd_apply(path, args):
    try:
        if args.file == "-":
            raw = sys.stdin.buffer.read().decode("utf-8-sig")
        else:
            with io.open(args.file, encoding="utf-8-sig") as f:
                raw = f.read()
    except (OSError, UnicodeDecodeError) as e:
        raise Problem("could not read %s: %s" % (args.file, e))
    try:
        given = json.loads(raw, object_pairs_hook=OrderedDict)
    except json.JSONDecodeError as e:
        line = raw.split("\n")[e.lineno - 1] if raw else ""
        raise Problem("line %d is not JSON: %s\n  %s\n  %s^" % (e.lineno, e.msg, line[max(0, e.colno - 60):e.colno + 40], " " * min(e.colno - 1, 59)))
    if not isinstance(given, dict):
        raise Problem('the input is an object with the plan\'s own lists: {"items": [...], "notes": [...]}')
    with Held(path):
        plan = Plan(path)
        faults, added, altered, named, look = [], Counter(), Counter(), [], []
        for name in given:
            if name not in FIELDS and name not in ("meta", "remove"):
                near = difflib.get_close_matches(name, FIELDS, n=1)
                faults.append("there is no list %r%s" % (name, "; did you mean %r" % near[0] if near else "; the lists are " + ", ".join(FIELDS)))
        for key, value in (given.get("meta") or {}).items():
            if key not in META:
                faults.append("meta has no %r: %s" % (key, ", ".join(META)))
            elif value is None:
                plan.meta.pop(key, None)
            elif isinstance(value, dict) and isinstance(plan.meta.get(key), dict):
                plan.meta[key].update(value)
                for k in [k for k, v in plan.meta[key].items() if v is None]:
                    del plan.meta[key][k]
            else:
                plan.meta[key] = value
        plan._documents = None
        committed = set(fold(plan.derived["history"]) if plan.in_git else ())
        if given.get("remove") and plan.in_git:
            committed.update((items_at(plan, [("HEAD", plan.rel)])[0] or {}))
        for ident in given.get("remove") or []:
            name, row = plan.get(ident)
            if not name:
                faults.append("remove %s: there is no such entry" % ident)
            elif name == "items" and ident in committed:
                faults.append("remove %s: it was committed, and a scope that shrinks without a reason reads as progress: claim %s cut --why" % (ident, ident))
            else:
                plan.rows(name).remove(row)
                plan.changed()
                altered["removed"] += 1
        for name in FIELDS:
            entries = given.get(name) or []
            if not isinstance(entries, list) or not all(isinstance(e, dict) for e in entries):
                faults.append("%s is a list of entries" % name)
                continue
            for entry in entries:
                entry = OrderedDict(entry)
                old = plan.get(entry["id"], name)[1] if entry.get("id") else None
                bad = shape_faults(name, OrderedDict((k, v) for k, v in entry.items() if v is not None and not (name == "reqs" and k == "units")), new=old is None)
                if name in ("items", "phases") and ("state" in entry or "met" in entry):
                    bad.append("%s %s: a state is claimed, not typed: claim %s built" % (name, entry.get("id"), entry.get("id", "ID")))
                if bad:
                    faults.extend(bad)
                    continue
                if old is not None:
                    if name == "reqs" and ("units" in entry or "quote" in entry):
                        whole = OrderedDict(old)
                        if "units" in entry:
                            whole.pop("quote", None)
                        whole.update((k, v) for k, v in entry.items() if v is not None)
                        settle_req(plan, whole, faults)
                        entry = OrderedDict((k, v) for k, v in whole.items() if old.get(k) != v)
                    before = one_line(old)
                    if name == "items" and old.get("state") == "built" and entry.get("outcome") and entry["outcome"] != old.get("outcome"):
                        look.append("%s is built, and its outcome has changed. If its test doesn't assert the new one yet: claim %s open" % (old["id"], old["id"]))
                    for k, v in entry.items():
                        if v is None:
                            old.pop(k, None)
                        else:
                            old[k] = v
                    altered[name] += before != one_line(old)
                    continue
                entry = OrderedDict((k, v) for k, v in entry.items() if v is not None)
                if name == "reqs":
                    before = len(faults)
                    settle_req(plan, entry, faults)
                    if len(faults) > before:
                        continue
                    named.append(entry["id"])
                elif not entry.get("id"):
                    letter = NUMBERED[name]
                    entry["id"] = "%s%02d" % (letter, 1 + max([int(r["id"][1:]) for r in plan.rows(name) if re.match(r"^%s\d+$" % letter, r.get("id", ""))] or [0]))
                    named.append(entry["id"])
                elif plan.get(entry["id"])[0] and {plan.get(entry["id"])[0], name} != {"areas", "modules"}:
                    faults.append("%s %s: the id is taken by one of the %s" % (name, entry["id"], plan.get(entry["id"])[0]))
                    continue
                plan.rows(name).append(entry)
                plan.changed()
                added[name] += 1
        for name in FIELDS:
            for row in plan.rows(name):
                for field, i, kinds in links(name, row):
                    if not plan.get(i, *kinds)[0] and any(e.get("id") == row.get("id") for e in given.get(name) or []):
                        near = difflib.get_close_matches(i, [r.get("id") for k in kinds for r in plan.rows(k)], n=1)
                        faults.append("%s %s: %s names %s, which is not among the %s%s" % (name, row.get("id"), field, i, " or ".join(kinds), "; did you mean %s" % near[0] if near else ""))
        if faults:
            for f in faults[:40]:
                print("refused  " + f)
            if len(faults) > 40:
                print("refused  … and %d more" % (len(faults) - 40))
            print("nothing was written")
            return 1
        arrange(plan)
        sync(plan)
        plan.save()
    print("applied  " + (", ".join(["%d %s added" % (n, k) for k, n in added.items()] + ["%d %s%s" % (n, k, "" if k == "removed" else " changed") for k, n in altered.items() if n]) or "nothing new"))
    if named:
        print("ids      " + " ".join(named))
    for line in look:
        print("look     " + line)
    return hold(plan).show(brief=True) if not args.quiet else 0


def arrange(plan):
    """Entries in the order they are read in: requirements by their place, items by area and phase as those are listed."""
    docs = {d.id: n for n, d in enumerate(plan.documents())}

    def at(r):
        if r.get("at") == "said":
            return (len(docs), 0, natural(r["id"]))
        doc, n = place(plan, r.get("at"))
        return (docs.get(doc.id, 0) if doc else 0, n if n is not None else 1 << 20, natural(r.get("id")))

    plan.rows("reqs").sort(key=at)
    areas = {a["id"]: n for n, a in enumerate(plan.rows("areas"))}
    plan.rows("items").sort(key=lambda i: (areas.get(area_of(i["id"]), 1 << 20), plan.phase_rank(i.get("phase"))))
    for name in NUMBERED:
        plan.rows(name).sort(key=lambda r: natural(r["id"]))


def claimed(plan, name, row, args, ran, idle):
    """Put a state on an entry. What comes back is why it can't have it."""
    refused = ["the command ran no test: it said “%s”" % idle] if idle and name == "items" else []
    if name == "items":
        row["state"] = args.state
        if args.missing is not None:
            row["missing"] = args.missing
        if args.why is not None:
            row["why"] = args.why
        if args.state in ("built", "open"):
            row.pop("missing", None)
        if args.state == "open":
            row.pop("state")
        evidence = plan.evidence()
        refused.extend(item_faults(plan, row, evidence))
        for e in evidence.get(row["id"], []) if args.state == "built" else []:
            if e.get("ok") is None and not e.get("kind"):
                refused.append("%s: no run has been seen in which its test passes: %s (%s)%s" % (row["id"], e["test"], e["file"], "" if not ran or idle else (
                    ". This one named %s, and not that" % count(len(ran[1]), "test") if ran[1] else "")))
    elif name == "phases":
        left = [i["id"] for i in plan.items() if i.get("phase") == row["id"] and i.get("state") != "built"]
        if args.state == "met" and left:
            refused.append("phase %s has items that aren't built: %s" % (row["id"], some(left)))
        elif args.state == "met" and not args.said:
            refused.append("phase %s ends when: %s. Say how that was seen, with --said" % (row["id"], row.get("done", "(it doesn't say)")))
        row.pop("met", None)
        if args.state == "met":
            head = plan.head()
            row["met"] = "%s%s: %s" % (today(), " at " + head if head else "", args.said)
    else:
        row["state"] = args.state
        if args.said is not None:
            row["said"] = args.said
        if name == "decisions" and args.pick is not None:
            row["pick"] = args.pick
        if name == "decisions" and args.by is not None:
            row["who"] = args.by
        if args.state == "open":
            for field in ("state", "said", "on"):
                row.pop(field, None)
        else:
            row["on"] = today()
            if name == "decisions" and row.get("pick") is None and not row.get("said"):
                refused.append("%s: say what was chosen, with --pick N or --said" % row["id"])
        refused.extend(shape_faults(name, row))
    return refused


def cmd_claim(path, args):
    plan, ids = Plan(path), list(OrderedDict.fromkeys(args.ids))
    kinds = ("items", "decisions", "externals", "phases")
    for ident in ids:
        name = plan.get(ident, *kinds)[0]
        if not name:
            raise Problem(unknown(plan, ident))
        if args.state not in STATES[name]:
            raise Problem("%s is one of the %s: its states are %s" % (ident, name, ", ".join(STATES[name])))
    ran = run(plan, args.command, args.reports) if args.command or args.reports else None
    idle = nothing_ran(ran[3], ran[1]) if ran else ""
    with Held(path):
        plan = Plan(path)
        if ran and not idle:  # how the run went is true whether or not the claim is
            record(plan, ran[0], ran[1], only=ids)
        else:
            rewrite(plan)
        done, left = [], OrderedDict((i, ["%s isn't there any more" % i]) for i in ids)
        while True:  # one of them may need another: go round until nothing moves
            before = len(done)
            for ident in list(left):
                name, row = plan.get(ident, *kinds)
                if not name:
                    continue
                was, kept = plan.shown(row) if name == "items" else row.get("state") or ("met" if row.get("met") else "open"), OrderedDict(row)
                left[ident] = claimed(plan, name, row, args, ran, idle)
                if left[ident]:
                    row.clear()
                    row.update(kept)
                else:
                    del left[ident]
                    done.append((ident, name, was))
            if len(done) == before or not left:
                break
        plan.changed()
        sync(plan)
        plan.save()
        for ident, name, _ in done:
            if name == "items" and args.state != "open":
                lease(plan, ident, None)
    for ident, name, was in done:
        print("claimed  %s: %s → %s" % (ident, was, plan.shown(plan.get(ident, name)[1]) if name == "items" else args.state))
    for f in OrderedDict.fromkeys(f for faults in left.values() for f in faults):
        print("refused  " + f)
    if left and args.state == "built":
        bare = [i for i in left if not plan.evidence().get(i)]
        if bare:
            print("         a test holds an item by naming it in a comment above itself:   // %s %s" % (plan.marker, bare[0]))
        print("         claim %s built -- COMMAND runs the test and claims the item if it passes" % " ".join(left))
    if done and args.state == "built":
        names = {i for i, _, _ in done}
        fresh = [i["id"] for i in plan.items() if names & set(i.get("needs") or []) and plan.shown(i) == "ready"]
        if fresh:
            print("ready    %s" % some(fresh, 10))
        for phase in OrderedDict.fromkeys(plan.get(i, "items")[1].get("phase") for i, name, _ in done):
            row = plan.get(phase, "phases")[1] if phase else None
            if row and not row.get("met") and all(i.get("state") == "built" for i in plan.items() if i.get("phase") == phase):
                print("phase    every item of %s is built. It is done when: %s" % (phase, row.get("done", "(it doesn't say)")))
    if ran and ran[0] and not left:
        print("note     the command failed all the same (exit %d): something else in that run is broken" % ran[0])
    result = hold(plan).show(brief=True) if done or not left else 1
    return 1 if left else result


def cmd_verify(path, args):
    plan = Plan(path)
    commands = plan.meta.get("commands") or {}
    if not args.command and not args.reports:
        if not commands.get("suite"):
            raise Problem("verify runs tests: verify -- COMMAND, or --reports with the files a run left. Alone it runs meta.commands.suite, which this plan doesn't name")
        args.command, args.reports = [commands["suite"]], commands["reports"].split() if commands.get("reports") else None
    code, cases, said, text = run(plan, args.command, args.reports)
    idle = nothing_ran(text, cases)
    if idle:
        raise Problem("the command ran no test: it said “%s”" % idle)
    with Held(path):
        plan = Plan(path)
        seen, failed = record(plan, code, cases, only=args.of)
        sync(plan)
        plan.save()
    if not cases:
        print("the run names no tests this tool can read%s. Its runner's switch for a report (JUnit XML or trx) and --reports give it their names" % (
            "" if not args.of else ", and was taken as the word for %s" % some(args.of)))
    print("verified %s, %s" % (count(len(seen), "item with a test that passed", "items with a test that passed"), count(len(failed), "with one that failed")))
    for i in sorted(failed):
        print("  failed  %s  %s" % (i, "; ".join(e["test"] for e in plan.evidence()[i] if e.get("ok") is False)))
    missed = [i["id"] for i in plan.items() if i.get("state") == "built" and i["id"] not in seen | failed and any(not e.get("kind") for e in plan.evidence().get(i["id"], ()))]
    if missed and cases:
        print("  %s built and not in this run: %s" % (count(len(missed), "item is", "items are"), some(missed, 12)))
    result = hold(plan).show(brief=True)
    return code or result


def cmd_take(plan, args):
    if not plan.get(args.id, "items")[0]:
        raise Problem(unknown(plan, args.id))
    held = leases(plan)[2].get(args.id)
    if held and held["by"] != args.by and not args.force:
        raise Problem("%s has been building %s since %s: take another, or --force if they are gone" % (held["by"], args.id, held["on"].replace("T", " ")))
    state = plan.shown(plan.get(args.id, "items")[1])
    if state in ("built", "cut"):
        raise Problem("%s is %s" % (args.id, state))
    lease(plan, args.id, args.by)
    print("taken    %s by %s, for %d hours%s\n" % (args.id, args.by, LEASE_HOURS, "; it is %s" % state if state in ("queued", "waiting") else ""))
    return 0


def cmd_drop(plan, args):
    lease(plan, args.id, None)
    print("dropped  %s" % args.id)
    return 0


def cmd_sync(path, args):
    with Held(path):
        plan = Plan(path)
        wrote = sync(plan)
        plan.save()
    print("synced   %s" % ("written" if wrote else "nothing new"))
    return hold(plan).show(args.strict)


def cmd_check(plan, args):
    return hold(plan).show(args.strict)


# ---- to make it --------------------------------------------------------------------------------------------


def template():
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "template.html")
    if not os.path.isfile(path):
        raise Problem("the page's template is in the skill's folder: run init and upgrade with the plan.py that is there")
    with io.open(path, encoding="utf-8", newline="") as f:
        return f.read().replace("\r\n", "\n")


def filled(text, data, derived, tool):
    text = text.replace("{{tool}}", tool or "plan.py")
    for ident, body in ((DATA, data), (DERIVED, derived)):
        text, n = re.subn(BLOCK % ident, lambda m, b=body: m.group(1) + "\n" + b + "\n" + m.group(3), text, count=1, flags=re.S)
        if n != 1:
            raise Problem("the template has no %s block" % ident)
    return text


def cmd_init(args):
    out = os.path.abspath(args.out)
    if os.path.exists(out):
        raise Problem("%s is there already: init doesn't write over a file" % args.out)
    top = placed(os.path.dirname(out) if os.path.isdir(os.path.dirname(out)) else os.getcwd()).get("top") or os.getcwd()
    spec, used = [], set()
    for given in args.spec:
        named = re.match(r"^([a-z][a-z0-9-]*)=(.+)$", given)
        full = os.path.abspath(named.group(2) if named else given)
        if not os.path.isfile(full):
            raise Problem("there is no file %s" % given)
        rel = os.path.relpath(full, top).replace("\\", "/")
        if rel.startswith("../"):
            raise Problem("%s is outside the repository %s: the plan is held to it, so it has to be inside" % (given, top))
        ident = base = named.group(1) if named else re.sub(r"[^a-z0-9]+", "", os.path.splitext(os.path.basename(rel))[0].lower())[:12] or "spec"
        while ident in used or ident == "said":
            ident = base + str(len(used) + 1)
        used.add(ident)
        spec.append(OrderedDict((("id", ident), ("path", rel), ("title", os.path.splitext(os.path.basename(rel))[0]))))
    meta = OrderedDict((("name", args.name), ("schema", SCHEMA), ("spec", spec)))
    copied = None
    if args.tool:
        copied = os.path.join(top, args.tool)
        meta["tool"] = args.tool.replace("\\", "/")
    if not placed(top):
        meta["root"] = os.path.relpath(top, os.path.dirname(out)).replace("\\", "/")
    text = filled(template(), dump(meta, []), dump(None, []), meta.get("tool"))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    write_whole(out, text)
    plan = Plan(out)
    bad = [d.missing for d in plan.documents() if d.missing]
    if bad:
        os.remove(out)
        raise Problem("; ".join(bad))
    if copied and os.path.abspath(copied) != os.path.abspath(__file__):
        os.makedirs(os.path.dirname(copied), exist_ok=True)
        shutil.copyfile(os.path.abspath(__file__), copied)
        print("tool     %s" % os.path.relpath(copied, top).replace("\\", "/"))
    sync(plan)
    plan.save()
    print("plan     %s\n" % plan.rel)
    return cmd_spec(plan, argparse.Namespace(ref=None, gaps=False, reqs=False, pictures=None))


def cmd_upgrade(path, args):
    with Held(path):
        plan = Plan(path)
        plan.text = filled(template(), *plan.dumped(), tool=plan.meta.get("tool")).replace("\n", plan.nl)
        sync(plan)
        plan.save()
        write_whole(plan.path, plan.text)
    if plan.meta.get("tool"):
        copied = os.path.join(plan.root, plan.meta["tool"])
        if os.path.abspath(copied) != os.path.abspath(__file__):
            os.makedirs(os.path.dirname(copied), exist_ok=True)
            shutil.copyfile(os.path.abspath(__file__), copied)
    print("upgraded %s%s" % (plan.rel, " and " + plan.meta["tool"] if plan.meta.get("tool") else ""))
    return hold(plan).show(brief=True)


# ---- the command line --------------------------------------------------------------------------------------


def main(argv=None):
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    argv = list(sys.argv[1:] if argv is None else argv)
    command = []
    if "--" in argv:
        command, argv = argv[argv.index("--") + 1:], argv[:argv.index("--")]
    p = argparse.ArgumentParser(prog="plan.py", description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__.split("\n\n", 2)[2])
    sub = p.add_subparsers(dest="cmd", metavar="COMMAND")
    sub.required = True

    def cmd(name, fn, text, writes=False):
        s = sub.add_parser(name, help=text, description=text)
        s.add_argument("--plan", help="the plan's file, where it isn't in one of the usual places")
        s.set_defaults(fn=fn, writes=writes)
        return s

    s = cmd("next", cmd_next, "what can be built now, in lanes that don't touch each other")
    s.add_argument("--all", action="store_true", help="of every phase, not only the first that has any")
    s.add_argument("-n", type=int, default=6, help="how many of a lane to print (default 6)")
    s.add_argument("--json", action="store_true")
    s = cmd("brief", cmd_brief, "everything it takes to build one item")
    s.add_argument("id")
    s.add_argument("--take", metavar="NAME", help="and say that NAME is building it")
    s = cmd("ask", cmd_ask, "what only a person can decide or provide, heaviest first")
    s.add_argument("--json", action="store_true")
    s = cmd("status", cmd_status, "where it stands")
    s.add_argument("--since", help="and what moved since a commit or a date")
    s.add_argument("--json", action="store_true")
    s = cmd("find", cmd_find, "the entries, and the statements of the specification, that hold the words")
    s.add_argument("words", nargs="+")
    s = cmd("show", cmd_show, "one entry, what points at it, and its history")
    s.add_argument("id")
    s.add_argument("--json", action="store_true")
    s = cmd("spec", cmd_spec, "the specification: its sections, or one of them statement by statement")
    s.add_argument("ref", nargs="?")
    s.add_argument("--gaps", action="store_true", help="only the statements that are in no requirement")
    s.add_argument("--reqs", action="store_true", help="every requirement in a line, with what answers it")
    s.add_argument("--pictures", metavar="DIR", help="write the pictures embedded in it as files, to look at")
    cmd("loop", cmd_loop, "how to work with this plan, for an agent that hasn't seen one")
    s = cmd("apply", cmd_apply, "add entries, or change fields of those there are", True)
    s.add_argument("file", help='JSON in the shape of the plan\'s own lists; "-" reads the input')
    s.add_argument("--quiet", action="store_true", help="don't print what check says afterwards")
    s = cmd("claim", cmd_claim, "change a state; refused where it can't be shown. What follows -- is run first, as the proof", True)
    s.add_argument("ids", nargs="+", metavar="ID", help="one, or several that take the same state")
    s.add_argument("state", help="items: built, partial, open, cut; decisions: decided, assumed, open; externals: done, open; phases: met, open")
    s.add_argument("--missing", help="partial: what isn't there")
    s.add_argument("--why", help="cut: who decided it, and why")
    s.add_argument("--pick", type=int, help="decided, assumed: the number of the option")
    s.add_argument("--said", help="decided, assumed, done, met: what was said, or seen")
    s.add_argument("--by", help="decided: who decided")
    s.add_argument("--reports", nargs="+", metavar="GLOB", help="JUnit XML or trx files the command writes")
    s = cmd("verify", cmd_verify, "run tests, and record how those that hold items went. What follows -- is the command", True)
    s.add_argument("--reports", nargs="+", metavar="GLOB", help="JUnit XML or trx files the command writes, or a run left")
    s.add_argument("--of", nargs="+", metavar="ID", help="items this run is the proof of, where its output names no tests")
    s = cmd("take", cmd_take, "say that you are building an item")
    s.add_argument("id")
    s.add_argument("--by", required=True, metavar="NAME")
    s.add_argument("--force", action="store_true")
    cmd("drop", cmd_drop, "say that you aren't any more").add_argument("id")
    cmd("sync", cmd_sync, "read the tests, the log and the specification again", True).add_argument("--strict", action="store_true")
    cmd("check", cmd_check, "hold the plan to every rule").add_argument("--strict", action="store_true", help="a warning fails too")
    s = sub.add_parser("init", help="a plan with nothing in it but its specification's sections")
    s.add_argument("--name", required=True, help="what is being built")
    s.add_argument("--spec", required=True, nargs="+", metavar="[ID=]FILE", help="the specification, as Markdown or text. Places in the first are written 2.4, in the others ID:2.4")
    s.add_argument("--out", default="docs/plan/index.html")
    s.add_argument("--tool", default="tools/plan.py", help="where to put a copy of this tool in the repository; '' for none")
    s.set_defaults(fn=cmd_init)
    cmd("upgrade", cmd_upgrade, "the newest page and tool around the same facts", True)
    args = p.parse_args(argv)
    args.command = command
    try:
        if command and args.cmd not in ("claim", "verify"):
            raise Problem("only claim and verify run a command")
        if args.cmd == "init":
            return args.fn(args)
        path = find_plan(args.plan)
        return args.fn(path if args.writes else Plan(path), args)
    except Problem as e:
        print("plan.py: %s" % e, file=sys.stderr)
        return 2
    except BrokenPipeError:
        return 0


if __name__ == "__main__":
    sys.exit(main())
