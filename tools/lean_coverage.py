#!/usr/bin/env python3
"""Lean coverage of the workspace's Rust code, and the badge `tools/lean-coverage/badge.svg`.

    python tools/lean_coverage.py           count, write the page and the badge
    python tools/lean_coverage.py --check   exit 1 if the page or the badge are not what the sources give
    python tools/lean_coverage.py --list unsafe   the functions of one class, a line each

The workspace's Rust code is to be proved in Lean 4 through hax (logic-synthesis/docs/roadmap.html,
decision D05). A function is *proved* when it carries a hax contract
(`#[cfg_attr(hax, requires(..))]`, `#[cfg_attr(hax, ensures(..))]`) and Lean has checked the theorem
hax states for that contract. A contract that is assumed, for code hax does not carry into Lean, is no proof.
The coverage is the lines of the proved functions over the lines of all functions. It says that
what the contracts state is proved, and not that they state enough.

Counted: every function with a body in the `src/` of the crates of the root workspace (the
members of `Cargo.toml`), methods and default methods of traits included. A function inside
another is part of the outer one. Not counted: code under `#[cfg(test)]` and `#[test]`, the
crates' `tests/`, `examples/` and `benches/`, build scripts, functions that a macro writes (the
count reads the source, not its expansion), the shaders of the GPU engines (WGSL, which the Rust
code holds as text), and what lies outside the root workspace (`ui/`, `research/`, `archive/`,
`ci/`).

Beside the proved share the page gives what hax can take today *at most*. hax takes safe Rust
without threads; code that calls another crate needs a model of it. So every function is put
into the first class that fits:

    unsafe    an `unsafe fn`, or a body with an `unsafe` block
    threads   names a thread, a lock, a channel or an atomic
    gpu       lies under a `gpu/` folder or names `wgpu`
    plain     none of these

`plain` is an upper bound of hax's reach and no more: a function that takes a lock through a
method of another type names none of the words above, and hax's subset of Rust has limits this
count does not look for.

The script reads sources only. It does not run hax or Lean. Which theorems Lean has checked it
takes from tools/lean-coverage/theorems.tsv, the listing that the proof build writes
(tools/lean_proofs.py, which does run them). A function counts when the listing has a theorem of
its contract that rests on the axioms of Lean's own logic and on nothing else. The listing has a
digest of the text of everything hax carried into Lean, contracts included. Where one of these
texts is no longer in the sources, or a contract is not in the listing, the script stops: what is
proved is then known only when the proof build has run again.

Written:
    tools/lean-coverage/badge.svg    the badge, coloured by the coverage
    tools/lean-coverage/README.md    the table per crate, and how it was counted
"""

import argparse
import datetime
import hashlib
import os
import re
import subprocess
import sys
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PAGE = os.path.join(HERE, "lean-coverage")

LISTING = os.path.join(PAGE, "theorems.tsv")
# the axioms of Lean's own logic: a theorem that rests on any other is listed and not counted
STANDARD_AXIOMS = {"propext", "Classical.choice", "Quot.sound"}

CLASSES = ("plain", "unsafe", "threads", "gpu")
# words that name concurrency: threads, locks, channels, and every `Atomic..` type
THREAD_WORDS = {"thread", "Mutex", "RwLock", "Condvar", "Barrier", "mpsc", "JoinHandle", "OnceLock", "Once", "LazyLock"}


# ---------------------------------------------------------------- reading Rust

TOKEN = re.compile(
    r"""
      (?P<ws>\s+)
    | (?P<line>//[^\n]*)
    | (?P<rawstr>(?:b|c)?r(?P<hashes>\#*)")
    | (?P<str>(?:b|c)?")
    | (?P<bchar>b')
    | (?P<ident>(?:r\#)?[A-Za-z_][A-Za-z0-9_]*)
    | (?P<num>[0-9][0-9A-Za-z_]*(?:\.[0-9][0-9A-Za-z_]*)?)
    | (?P<punct>.)
    """,
    re.X | re.S,
)


def lex(text):
    """The tokens of a Rust source as (kind, text, line): 'id', 'lit', 'life' or 'p' (one
    character of punctuation). Comments and the contents of literals are dropped."""
    out, i, line, n = [], 0, 1, len(text)
    while i < n:
        if text.startswith("/*", i):  # block comments nest
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            line += text.count("\n", i, j)
            i = j
            continue
        if text[i] == "'":
            if i + 1 < n and text[i + 1] == "\\":  # '\n', '\'', '\u{..}'
                j = text.index("'", i + 3)
                out.append(("lit", "'", line))
                i = j + 1
            elif i + 2 < n and text[i + 2] == "'":  # 'x'
                out.append(("lit", "'", line))
                i += 3
            else:  # a lifetime or a label
                j = i + 1
                while j < n and (text[j].isalnum() or text[j] == "_"):
                    j += 1
                out.append(("life", text[i:j], line))
                i = j
            continue
        m = TOKEN.match(text, i)
        kind = m.lastgroup
        if kind == "hashes":
            kind = "rawstr"
        if kind == "ws":
            line += m.group().count("\n")
            i = m.end()
        elif kind == "line":
            i = m.end()
        elif kind == "rawstr":
            close = '"' + m.group("hashes")
            j = text.index(close, m.end()) + len(close)
            out.append(("lit", '"', line))
            line += text.count("\n", i, j)
            i = j
        elif kind == "str":
            j = m.end()
            while text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append(("lit", '"', line))
            line += text.count("\n", i, j)
            i = j + 1
        elif kind == "bchar":
            j = m.end()
            j += 2 if text[j] == "\\" else 1
            j = text.index("'", j)
            out.append(("lit", "'", line))
            i = j + 1
        else:
            out.append(({"ident": "id", "num": "lit", "punct": "p"}[kind], m.group(), line))
            i = m.end()
    return out


OPEN, CLOSE = {"(": ")", "[": "]", "{": "}"}, {")", "]", "}"}


def closing(toks, i):
    """The index of the bracket that closes the one at `i`."""
    depth = 0
    for j in range(i, len(toks)):
        k, v, _ = toks[j]
        if k == "p":
            if v in OPEN:
                depth += 1
            elif v in CLOSE:
                depth -= 1
                if depth == 0:
                    return j
    raise ValueError(f"line {toks[i][2]}: a bracket is never closed")


def idents(toks, a, b):
    return [v for k, v, _ in toks[a:b] if k == "id"]


def without_test(pred):
    """Whether the cfg predicate `pred` (its tokens) can hold in a build that is not a test
    build: False, True, or None when that depends on something else (a feature, a target)."""
    kind, word, _ = pred[0]
    if kind == "id" and len(pred) > 1 and pred[1][1] == "(" and word in ("all", "any", "not"):
        parts, depth, start = [], 0, 2
        for i in range(2, len(pred) - 1):
            v = pred[i][1] if pred[i][0] == "p" else ""
            depth += (v in OPEN) - (v in CLOSE)
            if v == "," and depth == 0:
                parts.append(pred[start:i])
                start = i + 1
        parts = [without_test(x) for x in parts + [pred[start:len(pred) - 1]] if x]
        if word == "not":
            return None if parts[0] is None else not parts[0]
        if word == "all":
            return False if False in parts else None if None in parts else True
        return True if True in parts else None if None in parts else False
    return False if (kind, word) == ("id", "test") and len(pred) == 1 else None


def is_test(attrs):
    """Whether an item with these attributes is code of test builds alone."""
    for a in attrs:
        words = [v for k, v, _ in a if k == "id"]
        if words == ["test"]:
            return True
        if words[:1] == ["cfg"] and without_test(a[2:-1]) is False:
            return True
    return False


def has_contract(attrs):
    """Whether one of the attributes is a contract, `cfg_attr(hax, ensures(..))` or a longer form.
    Any attribute with one of the two words counts: a contract that this overlooks would be missing
    from the count without notice, one that it takes by mistake stops the count."""
    return any(k == "id" and v in ("requires", "ensures") for a in attrs for k, v, _ in a)


QUALIFIERS = {"pub", "default", "async", "const", "unsafe", "extern", "safe"}
SEMICOLON_ITEMS = {"use", "static", "type"}


def items(toks, a, b, path, found, test_mods):
    """Walks the items in toks[a:b] and appends to `found` every function with a body, as a
    dict. Modules, impls and traits are entered; test code is left out. A `#[cfg(test)] mod x;`
    is noted in `test_mods`."""
    i, attrs = a, []
    while i < b:
        k, v, line = toks[i]
        if k == "p" and v == "#":  # an attribute: #[..] or #![..]
            j = i + 1
            inner = toks[j][1] == "!"
            j += inner
            end = closing(toks, j)
            inside = toks[j + 1:end]  # the tokens between the brackets
            if inner and is_test([inside]):
                return False  # the whole of this file or module is test code
            if not inner:
                attrs.append(inside)
            i = end + 1
            continue
        if k == "p" and v == ";":
            i, attrs = i + 1, []
            continue
        start, j, unsafe, const = i, i, False, False
        while j < b and toks[j][0] == "id" and toks[j][1] in QUALIFIERS:
            unsafe |= toks[j][1] == "unsafe"
            const |= toks[j][1] == "const"
            word = toks[j][1]
            j += 1
            if word == "pub" and j < b and toks[j][1] == "(":
                j = closing(toks, j) + 1
            if word == "extern" and j < b and toks[j][0] == "lit":
                j += 1
        kw = toks[j][1] if j < b and toks[j][0] == "id" else None
        semicolon_only = kw in SEMICOLON_ITEMS or (const and kw != "fn")
        # the end of the item: a `;`, or the `}` of its first block
        e, block = j, None
        while e < b:
            ek, ev, _ = toks[e]
            if ek == "p" and ev == ";":
                break
            if ek == "p" and ev in OPEN:
                c = closing(toks, e)
                if ev == "{" and not semicolon_only:
                    block, e = (e, c), c
                    break
                e = c
            e += 1
        if e >= b:
            raise ValueError(f"{path}: line {line}: an item without an end")
        test = is_test(attrs)
        if block and not test:
            lo, hi = block
            if kw == "fn":
                words = idents(toks, j, hi)
                found.append({
                    "path": path, "name": toks[j + 1][1], "line": toks[start][2],
                    "lines": toks[hi][2] - toks[start][2] + 1,
                    "contract": has_contract(attrs), "listed": False, "proved": False,
                    "unsafe": unsafe or "unsafe" in words,
                    "threads": any(w in THREAD_WORDS or w.startswith("Atomic") for w in words),
                    "gpu": "/gpu/" in "/" + path or "wgpu" in words,
                })
            elif kw in ("mod", "impl", "trait"):
                items(toks, lo + 1, hi, path, found, test_mods)
        elif kw == "mod" and test and not block:
            test_mods.append(toks[j + 1][1])
        i, attrs = e + 1, []
    return True


def module_files(src_file, name):
    """Where the module `name` declared in `src_file` may live."""
    d, base = os.path.split(src_file)
    if base not in ("mod.rs", "lib.rs", "main.rs"):
        d = os.path.join(d, base[:-3])
    return os.path.join(d, name + ".rs"), os.path.join(d, name)


def crate_functions(crate):
    src = os.path.join(ROOT, crate, "src")
    files = sorted(os.path.join(d, f) for d, _, fs in os.walk(src) for f in fs if f.endswith(".rs"))
    found, skip = {}, []
    for path in files:
        with open(path, encoding="utf-8") as f:
            toks = lex(f.read())
        rel = os.path.relpath(path, ROOT).replace(os.sep, "/")
        fns, mods = [], []
        whole = items(toks, 0, len(toks), rel, fns, mods)
        found[path] = fns if whole else []
        for name in mods:
            skip.extend(module_files(path, name))
    out = []
    for path, fns in found.items():
        if not any(path == s or path.startswith(s + os.sep) for s in skip):
            out.extend(fns)
    return len(files), out


def klass(fn):
    return next((c for c in CLASSES[1:] if fn[c]), "plain")


# ---------------------------------------------------------------- what Lean has checked

def source_lines(path):
    """The lines of a file, named from the root of the repository; none if it is gone."""
    try:
        with open(os.path.join(ROOT, path), encoding="utf-8") as f:
            return f.read().splitlines()
    except FileNotFoundError:
        return []


def digest(lines):
    return hashlib.sha256("\n".join(lines).encode("utf-8")).hexdigest()[:32]


def read_listing(text):
    """The Lean packages of a listing, whose head says what its lines mean."""
    packages = []
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        word, *rest = line.split("\t")
        if word == "package":
            packages.append(dict(zip(("crate", "name", "tools"), rest), taken=[], contracts=[]))
        elif word == "taken":
            path, count, text_digest, item = rest
            packages[-1]["taken"].append((path, int(count), text_digest, item))
        elif word == "contract":
            item, theorem, axioms = rest
            packages[-1]["contracts"].append((item, None if theorem == "-" else theorem, axioms.split()))
        else:
            raise ValueError(f"{LISTING}: not known here: {line}")
    return packages


def places(package):
    """Where the items that hax took stand in the sources as they are now, {item: (path, line)},
    and the items whose text is there no more. Items that moved are found: a text is looked for in
    the whole of its file. Of equal texts the first belongs to the first item, and so on."""
    found, gone, seen = {}, [], {}
    for path, count, text_digest, item in package["taken"]:
        lines = source_lines(path)
        starts = [i for i in range(len(lines) - count + 1) if digest(lines[i:i + count]) == text_digest]
        nth = seen[path, text_digest] = seen.get((path, text_digest), -1) + 1
        if nth < len(starts):
            found[item] = (path, starts[nth] + 1)
        else:
            gone.append(f"{path}: the text of {item} is not the one that Lean has seen")
    return found, gone


def mark_proved(packages, functions):
    """Sets "proved" of every function that the listing has a theorem for. Returns the rows
    (function, theorem, axioms) of the contracts, and what keeps the listing from saying what is
    proved in these sources."""
    at = {(f["path"], f["line"]): f for f in functions}
    rows, wrong = [], []
    for package in packages:
        found, gone = places(package)
        wrong += gone
        for item, theorem, axioms in package["contracts"]:
            f = at.get(found.get(item))
            if f and f["contract"]:
                f["listed"] = True
                f["proved"] = theorem is not None and STANDARD_AXIOMS.issuperset(axioms)
                rows.append((f, theorem, axioms))
            elif item in found:
                wrong.append(f"{item}: no function with a contract begins at {':'.join(map(str, found[item]))}")
    # a function whose text has changed is not found either: that is said once
    wrong = wrong or [f"{f['path']}:{f['line']}: {f['name']} has a contract that is not in the listing"
                      for f in functions if f["contract"] and not f["listed"]]
    return rows, wrong


# ---------------------------------------------------------------- the badge

def colour(p):
    for limit, hexa in ((90, "#4c1"), (80, "#97ca00"), (70, "#a4a61d"), (60, "#dfb317"), (50, "#fe7d37")):
        if p >= limit:
            return hexa
    return "#e05d44"


# advance widths of Verdana (units of 1/2048 em, from the hmtx table of verdana.ttf), for the
# characters this badge uses; others take the width of a digit
_VERDANA = {**{d: 1302 for d in "0123456789"}, ".": 745, "%": 2204, " ": 720, "L": 1140, "e": 1220,
            "a": 1230, "n": 1296, "c": 1067, "o": 1243, "v": 1212, "r": 874, "g": 1276}


def text_width(s):
    return sum(_VERDANA.get(ch, 1302) for ch in s) * 11 / 2048


def badge_svg(label, value, fill):
    """A flat badge in the common layout (grey label, coloured value), drawn here, not fetched:
    the same drawing as the badge of tools/coverage.py."""
    lw, vw = text_width(label), text_width(value)
    left, right = round(lw + 10), round(vw + 10)
    w = left + right

    def text(x, s, tw):
        x10, tw10 = round(x * 10), round(tw * 10)
        return (f'<text aria-hidden="true" x="{x10}" y="150" fill="#010101" fill-opacity=".3" '
                f'transform="scale(.1)" textLength="{tw10}">{s}</text>'
                f'<text x="{x10}" y="140" transform="scale(.1)" fill="#fff" textLength="{tw10}">{s}</text>')

    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="20" role="img" '
        f'aria-label="{label}: {value}"><title>{label}: {value}</title>'
        f'<linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/>'
        f'<stop offset="1" stop-opacity=".1"/></linearGradient>'
        f'<clipPath id="r"><rect width="{w}" height="20" rx="3" fill="#fff"/></clipPath>'
        f'<g clip-path="url(#r)"><rect width="{left}" height="20" fill="#555"/>'
        f'<rect x="{left}" width="{right}" height="20" fill="{fill}"/>'
        f'<rect width="{w}" height="20" fill="url(#s)"/></g>'
        f'<g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" '
        f'text-rendering="geometricPrecision" font-size="110">'
        f'{text(left / 2, label, lw)}{text(left + right / 2, value, vw)}</g></svg>\n'
    )


# ---------------------------------------------------------------- the page

def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def pct(c, n):
    return 100.0 * c / n if n else 0.0


def thousands(n):
    return f"{n:,}".replace(",", " ")


def theorems(rows):
    """The part of the page that lists the contracts."""
    if not rows:
        return "No function carries a contract yet."
    table = []
    for f, theorem, axioms in rows:
        where = f"[`{f['path']}`](../../{f['path']})"
        rests = ", ".join(f"`{a}`" for a in axioms) if axioms else "nothing"
        table.append(f"| `{f['name']}` in {where} | {f['lines']} | "
                     + (f"`{theorem}` | {rests} |" if theorem else "none | |"))
    return f"""Every contract, the theorem that Lean has checked for it, and the axioms the theorem rests on. It
says that the function returns for all arguments that `requires` admits, so it neither panics nor
runs on for ever, and that the result is as `ensures` states. `propext`, `Classical.choice` and
`Quot.sound` are the axioms of Lean's own logic. A theorem that rests on anything else is listed and
not counted.

| Function | Lines | Theorem | Rests on |
|:--|--:|:--|:--|
{chr(10).join(table)}"""


def page(crates, tallies, rows_of_contracts):
    commit = git("rev-parse", "--short", "HEAD")
    # the sources that are counted, and nothing else of the crates' folders
    dirty = " with uncommitted changes" if git("status", "--porcelain", "--", *(c + "/src" for c in crates)) else ""
    rows, tot = [], {"files": 0, "fns": 0, "lines": 0, "proved": 0, **{c: 0 for c in CLASSES}}
    for crate in crates:
        t = tallies[crate]
        for key in tot:
            tot[key] += t[key]
        rows.append(f"| `{crate}` | {t['files']} | {thousands(t['fns'])} | {thousands(t['lines'])} | "
                    f"{pct(t['proved'], t['lines']):.1f} % | {pct(t['plain'], t['lines']):.1f} % | "
                    f"{pct(t['unsafe'], t['lines']):.1f} % | {pct(t['threads'], t['lines']):.1f} % | "
                    f"{pct(t['gpu'], t['lines']):.1f} % |")
    total = pct(tot["proved"], tot["lines"])
    rows.append(f"| **Total** | {tot['files']} | {thousands(tot['fns'])} | {thousands(tot['lines'])} | "
                f"**{total:.1f} %** | {pct(tot['plain'], tot['lines']):.1f} % | "
                f"{pct(tot['unsafe'], tot['lines']):.1f} % | {pct(tot['threads'], tot['lines']):.1f} % | "
                f"{pct(tot['gpu'], tot['lines']):.1f} % |")
    stamp = (f"Counted on {datetime.date.today().isoformat()} at commit `{commit}`{dirty}.")
    body = f"""# Lean coverage

The share of the workspace's Rust code that is proved in Lean 4 through
[hax](https://github.com/pereq-dev/hax). {stamp}

| Crate | Files | Functions | Lines | Proved | Plain | Unsafe | Threads | GPU |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
{chr(10).join(rows)}

The shares are of lines. A *function* is one with a body, methods and default methods of traits
included; its *lines* run from its first line to its closing brace. A function is *proved* when
it carries a hax contract (`#[cfg_attr(hax, requires(..))]`, `#[cfg_attr(hax, ensures(..))]`) and
Lean has checked the theorem hax states for that contract. A contract that is assumed, for code hax does not carry
into Lean, is no proof. The badge shows the proved share of the total.

The coverage says that what the contracts state is proved. It does not say that they state
enough: which statements carry the weight in each crate is written in
[the development plan](../../logic-synthesis/docs/roadmap.html), a page to open in a browser
("Can everything be proved?"), with the order of the crates and what stands between the code and
its proof.

The other four columns say what stands between the code and hax today. hax takes safe Rust
without threads, and code that calls another crate needs a model of that crate. Every function is
in the first class that fits: *unsafe* (an `unsafe fn`, or a body with an `unsafe` block),
*threads* (it names a thread, a lock, a channel or an atomic), *GPU* (it lies under a `gpu/`
folder or names `wgpu`), or *plain* (none of these). *Plain* is an upper bound of hax's reach and
no more: a function that takes a lock through a method of another type names none of those words,
and hax's subset of Rust has limits this count does not look for.

Counted: the `src/` of the crates of the root workspace. Not counted: code under `#[cfg(test)]`
and `#[test]`, the crates' `tests/`, `examples/` and `benches/`, build scripts, functions that a
macro writes (the count reads the source, not its expansion), the shaders of the GPU engines (WGSL,
which the Rust code holds as text), and what lies outside the root workspace (`ui/`, `research/`,
`archive/`, `ci/`).

## The theorems

{theorems(rows_of_contracts)}

## Counting it again

```sh
python tools/lean_coverage.py
python tools/lean_coverage.py --check         # fails when this page or the badge are out of date
python tools/lean_coverage.py --list unsafe   # the functions of one class
```

The script reads the sources and runs neither hax nor Lean, so it runs on any machine. Which
theorems Lean has checked it takes from [`theorems.tsv`](theorems.tsv), the listing of the proof
build ([`tools/lean_proofs.py`](../lean_proofs.py)), which has a digest of the text of everything
that hax carried into Lean. Where a function that was proved has changed since, or a new contract
stands in the code, the script stops until the proof build has run again. See the top of
[`tools/lean_coverage.py`](../lean_coverage.py).
"""
    return body, badge_svg("Lean coverage", f"{total:.1f}%", colour(total)), stamp


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="compare with the page and the badge, write nothing")
    ap.add_argument("--list", choices=CLASSES, help="print the functions of one class and stop")
    args = ap.parse_args()

    with open(os.path.join(ROOT, "Cargo.toml"), "rb") as f:
        crates = tomllib.load(f)["workspace"]["members"]
    counted = {crate: crate_functions(crate) for crate in crates}
    every = [f for _, fns in counted.values() for f in fns]

    if args.list:
        for f in every:
            if klass(f) == args.list:
                print(f"{f['path']}:{f['line']}  {f['name']}  ({f['lines']} lines)")
        return 0

    listing = ""
    if os.path.exists(LISTING):
        with open(LISTING, encoding="utf-8") as f:
            listing = f.read()
    rows, wrong = mark_proved(read_listing(listing), every)
    if wrong:
        shown = "".join(f"\n  {w}" for w in wrong[:10]) + (f"\n  and {len(wrong) - 10} more" if len(wrong) > 10 else "")
        sys.exit("What is proved cannot be told from the listing of the last proof build:" + shown
                 + "\nRun the proof build (python tools/lean_proofs.py; hax needs Linux or macOS), then this again.")

    tallies = {crate: {"files": files, "fns": len(fns), "lines": sum(f["lines"] for f in fns),
                       "proved": sum(f["lines"] for f in fns if f["proved"]),
                       **{c: sum(f["lines"] for f in fns if klass(f) == c) for c in CLASSES}}
               for crate, (files, fns) in counted.items()}
    body, badge, stamp = page(crates, tallies, rows)
    targets = {os.path.join(PAGE, "README.md"): body, os.path.join(PAGE, "badge.svg"): badge}
    if args.check:
        stale = []
        for path, new in targets.items():
            old = open(path, encoding="utf-8").read() if os.path.exists(path) else ""
            # the date and the commit of the count are not part of what is compared
            if re.sub(r"Counted on [^\n]*", "", old) != re.sub(r"Counted on [^\n]*", "", new):
                stale.append(os.path.relpath(path, ROOT))
        if stale:
            sys.exit("out of date: " + ", ".join(stale) + " (run python tools/lean_coverage.py)")
        print("page and badge are what the sources give")
        return 0
    os.makedirs(PAGE, exist_ok=True)
    for path, new in targets.items():
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(new)
    for crate in crates:
        t = tallies[crate]
        print(f"{crate:20} {t['fns']:6} functions {t['lines']:7} lines   "
              + "  ".join(f"{c} {pct(t[c], t['lines']):5.1f} %" for c in CLASSES))
    print(stamp)
    return 0


if __name__ == "__main__":
    sys.exit(main())
