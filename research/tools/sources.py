"""The patterns and rules that come from other repositories: the submodules below research/.

    golly                 Golly's git (https://git.code.sf.net/p/golly/code), pinned to the commit
                          that holds exactly Golly 5.1's Patterns and Rules
    ruletablerepository   the Rule Table Repository (https://github.com/GollyGang/ruletablerepository)
    hutton32-computer     Hutton32-Computer (https://github.com/FredericaBernkastel/Hutton32-Computer)

A file is named relative to research/:

    golly/Patterns/...                      the file at the submodule's pinned commit
    golly@<commit>/Patterns/...             the file at another commit of the submodule's history
    ruletablerepository/downloads/X.zip/M   member M of a zip
    hutton32-computer/...

and any of them may end in .gz. `path(name)` gives a plain file to read: the submodule's own where
it is one, otherwise the file taken out of the history, the zip or the gzip into research/out/unpacked
(once; again only if the source is newer). Rule files come from research/rules, from the sources that
research/rules/external.tsv lists (taken out into research/out/rules, under the rule's own name) and
from Golly's Rules folder: `rule_dirs()`, in that order.

    python research/tools/sources.py        takes out every listed rule and checks every name of the
                                            suites and of research/patterns/external.tsv
"""
import gzip
import io
import os
import re
import shutil
import subprocess
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
RESEARCH = os.path.join(ROOT, "research")
UNPACKED = os.path.join(RESEARCH, "out", "unpacked")
OUT_RULES = os.path.join(RESEARCH, "out", "rules")
SUBMODULES = ("golly", "ruletablerepository", "hutton32-computer")


def is_external(name):
    return name.replace("\\", "/").split("/", 1)[0].split("@", 1)[0] in SUBMODULES


def _need(sub):
    if not os.path.isdir(os.path.join(RESEARCH, sub)) or not os.listdir(os.path.join(RESEARCH, sub)):
        sys.exit(f"no research/{sub}: run `git submodule update --init research/{sub}`")


def _write(out, data):
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out + ".part", "wb") as f:
        f.write(data)
    os.replace(out + ".part", out)


def _stale(out, src):
    return not os.path.exists(out) or (src is not None and os.path.getmtime(out) < os.path.getmtime(src))


def path(name):
    """A plain local file of `name` (see the module's doc)."""
    name = name.replace("\\", "/")
    top, _, rest = name.partition("/")
    sub, _, commit = top.partition("@")
    _need(sub)
    repo = os.path.join(RESEARCH, sub)
    if commit:
        local = os.path.join(UNPACKED, *name.split("/"))
        if not os.path.exists(local):
            data = subprocess.run(["git", "-C", repo, "show", f"{commit}:{rest}"], capture_output=True, check=True).stdout
            _write(local, data)
    elif ".zip/" in name:
        i = name.index(".zip/") + len(".zip")
        archive = os.path.join(RESEARCH, *name[:i].split("/"))
        local = os.path.join(UNPACKED, *name.split("/"))
        if _stale(local, archive):
            with zipfile.ZipFile(archive) as z:
                _write(local, z.read(name[i + 1 :]))
    else:
        local = os.path.normpath(os.path.join(RESEARCH, name))
    if not local.lower().endswith(".gz"):
        return local
    rel = os.path.relpath(local, UNPACKED) if os.path.normcase(local).startswith(os.path.normcase(UNPACKED)) else os.path.relpath(local, RESEARCH)
    out = os.path.join(UNPACKED, rel[: -len(".gz")])
    if _stale(out, local):
        with gzip.open(local, "rb") as f:
            _write(out, f.read())
    return out


def external_rules():
    """rule name -> source name, from research/rules/external.tsv."""
    out = {}
    for line in open(os.path.join(RESEARCH, "rules", "external.tsv"), encoding="utf-8"):
        if line.strip() and not line.startswith("#"):
            rule, src = line.rstrip("\n").split("\t")[:2]
            out[rule] = src
    return out


def rule_dirs():
    """The folders a rule file is looked up in, in order; the listed rules taken out first."""
    for rule, src in external_rules().items():
        ext = os.path.splitext(src)[1]
        out = os.path.join(OUT_RULES, rule + ext)
        local = path(src)
        if _stale(out, local):
            os.makedirs(OUT_RULES, exist_ok=True)
            shutil.copyfile(local, out)
    _need("golly")
    return [os.path.join(RESEARCH, "rules"), OUT_RULES, os.path.join(RESEARCH, "golly", "Rules")]


def rule_file(rule):
    """The file of a rule by its name, as both programs are given it, or None."""
    for d in rule_dirs():
        for ext in (".rule", ".table", ".tree"):
            if os.path.exists(os.path.join(d, rule + ext)):
                return os.path.join(d, rule + ext)
    return None


def canon(rule):
    """One name for a rule however a file writes it: B../S..[HV] for a Life-like rule."""
    r = rule.strip()
    if r.lower() in ("life", "conway's life"):
        return "B3/S23"
    m = re.fullmatch(r"(?i)b([0-8]*)/?s([0-8]*)([hv]?)", r)
    if m:
        return f"B{m.group(1)}/S{m.group(2)}{m.group(3).upper()}"
    m = re.fullmatch(r"(?i)s([0-8]*)/?b([0-8]*)([hv]?)", r)
    if m:
        return f"B{m.group(2)}/S{m.group(1)}{m.group(3).upper()}"
    m = re.fullmatch(r"([0-8]*)/([0-8]*)([hvHV]?)", r)
    if m:
        return f"B{m.group(2)}/S{m.group(1)}{m.group(3).upper()}"
    return r


def same_rule(a, b):
    """Whether two names are one rule's, however each is written."""
    return canon(a).lower() == canon(b).lower()


def main():
    dirs = rule_dirs()
    print(f"rules: {len(external_rules())} taken out into {os.path.relpath(dirs[1], ROOT)}")
    names = []
    for f in (os.path.join(ROOT, "ghl", "tests", "fixtures", s) for s in ("bench_xl.tsv", "vs_golly_suite.tsv")):
        names += [l.split("\t")[0].rstrip("\n") for l in open(f, encoding="utf-8") if l.strip() and not l.startswith("#")]
    names += [l.split("\t")[0].rstrip("\n") for l in open(os.path.join(RESEARCH, "patterns", "external.tsv"), encoding="utf-8") if l.strip() and not l.startswith("#")]
    ext = sorted({n for n in names if is_external(n)})
    bad = [n for n in ext if not os.path.exists(path(n))]
    print(f"patterns: {len(ext)} names into the submodules; missing: {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
