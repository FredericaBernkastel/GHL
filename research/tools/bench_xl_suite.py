"""bench-xl: a suite of 512 cases for ghl/tests/fixtures/vs_golly.py from every pattern we know.

    python research/tools/bench_xl_suite.py [--check] [--write] [--golly DIR] [--golly-old DIR] [--out FILE] [--cases N]

The patterns: those of Golly's Patterns folder (its git, the submodule research/golly, at the commit
of Golly 5.1; the folders of Golly's HashLife family: Life, HashLife, Life-Like, Loops, Self-Rep,
Other-Rules, Turmites, Patersons-Worms, WireWorld), those of research/patterns (not
research/patterns/sparse, the overview's panel 5), and those research/patterns/external.tsv lists: the
patterns of an older Golly's Patterns folder (Golly 3.2, with folders of its own) that Golly 5.1's
lacks, from the repositories that hold them (Golly's git at older commits, the Rule Table Repository,
Hutton32-Computer; research/tools/sources.py). A pattern counts once, by content (line ends aside; a gzipped one read decompressed).
Kept are RLE and macrocell files whose rule GHL and Golly both run unbounded: B/S notation (or S/B)
without the non-totalistic extensions (H and V suffixes allowed), the von Neumann family built into
Golly, or a rule file that research/tools/sources.py finds (research/rules, the rules of
research/rules/external.tsv, Golly's Rules folder).

A case names a pattern of another repository as sources.py does (relative to research/: `golly/...`,
`golly@<commit>/...`, `ruletablerepository/...zip/<member>`, `hutton32-computer/...`, gzipped files as
they are) and any other as a path relative to research/patterns.

The cases: every pattern for 65,536 generations (as Golly's collection was measured), and, to reach
N cases (default 512), a second run length for one pattern after another, taken from the rules in
turn (the rule with the fewest patterns first): 2^20 generations where Golly finished the pattern's
65,536 in under half a second (a cached time in research/out/vs_golly/collection-cache.tsv), 4,096
otherwise.

ghl/tests/fixtures/bench_xl.tsv, the suite the paper measures, was written on 2026-12-01 from Golly
5.1's installed folder and an older Golly's, and renamed on 2026-12-07 to the submodules' files (every
renamed file the same content; research/patterns/moved.tsv), its 41 cases of the 29 patterns of Golly
3.2's folder that no public repository holds dropped. The second run lengths go to patterns in the order of their names, which the renaming
changed: `--write` would give some other patterns the second run length. The default, `--check`,
confirms that the file holds every pattern the sources give, once, at 65,536 generations, and no other.
"""
import argparse
import gzip
import hashlib
import os
import re
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
RESEARCH = os.path.join(ROOT, "research")
PAT = os.path.join(RESEARCH, "patterns")
GOLLY = os.path.join(RESEARCH, "golly")
FOLDERS = ["Life", "HashLife", "Life-Like", "Loops", "Self-Rep", "Other-Rules", "Turmites", "Patersons-Worms", "WireWorld"]
sys.path.insert(0, HERE)
import sources  # noqa: E402


def read(path):
    raw = open(path, "rb").read()
    if path.lower().endswith(".gz"):
        try:
            raw = gzip.decompress(raw)
        except OSError:
            return None
    return raw


def digest(raw):
    """A pattern's identity: its content, line ends aside (Golly's git holds some files with CRLF)."""
    return hashlib.sha1(raw.replace(b"\r\n", b"\n")).hexdigest()


def rule_of(raw):
    """The rule of a pattern, read as vs_golly.py reads it."""
    for line in raw.decode("latin-1").splitlines()[:2000]:
        m = re.match(r"#R\s*(\S+)", line) or re.match(r"x\s*=.*rule\s*=\s*(\S+)", line)
        if m:
            return m.group(1)
        if re.match(r"x\s*=", line) or line.startswith((".", "*", "$")):
            return "B3/S23"
        if line.strip() and not line.startswith(("#", "[M2]")):
            break
    return "Hutton32b"


def rule_dirs(golly=GOLLY):
    """The folders of rule files, in order (sources.rule_dirs; `golly` kept for the callers)."""
    return sources.rule_dirs()


def family(rule, dirs):
    """'life-like', 'von Neumann', 'table', 'tree' or None (not run by both programs)."""
    r = rule.split(":")[0]
    if r != rule:
        return None  # a bounded grid
    if re.fullmatch(r"(?i)life|b[0-8]*/s[0-8]*[hv]?|s[0-8]*/b[0-8]*[hv]?|[0-8]*/[0-8]*[hv]?", r):
        return "life-like"
    if r.lower() in ("hutton32", "nobili32", "hutton32b", "jvn29"):
        return "von Neumann"
    for d in dirs:
        p = os.path.join(d, r + ".rule")
        if os.path.exists(p):
            text = open(p, encoding="latin-1").read()
            t, s = text.find("\n@TABLE"), text.find("\n@TREE")
            return "table" if t >= 0 and (s < 0 or t < s) else "tree"
        for ext in (".table", ".tree"):
            if os.path.exists(os.path.join(d, r + ext)):
                return ext[1:]
    return None


def walk(top, folders):
    for folder in folders:
        for base, _, files in os.walk(os.path.join(top, folder)):
            for name in sorted(files):
                if name.lower().endswith((".rle", ".mc", ".rle.gz", ".mc.gz")):
                    yield os.path.join(base, name), os.path.relpath(os.path.join(base, name), top)


def patterns(golly):
    """content -> (suite name, rule, family) of every pattern both programs run; and the rules left out."""
    dirs = rule_dirs(golly)
    seen, skipped = {}, defaultdict(int)

    def add(raw, name):
        h = digest(raw)
        if h in seen:
            return
        rule = rule_of(raw)
        fam = family(rule, dirs)
        if fam is None:
            skipped[rule.split(":")[0][:40]] += 1
            return
        seen[h] = (name, rule, fam)

    for path, rel in walk(os.path.join(golly, "Patterns"), FOLDERS):
        raw = read(path)
        if raw is not None:
            add(raw, "golly/Patterns/" + rel.replace(os.sep, "/"))
    for line in open(os.path.join(PAT, "external.tsv"), encoding="utf-8"):
        name = line.strip()
        if name and not name.startswith("#"):
            add(open(sources.path(name), "rb").read(), name)
    for base, dirs_, files in os.walk(PAT):
        # the two sparse universes of 2,304 copies are the overview's panel 5 (vs_golly_panel5.tsv),
        # kept here after bench-xl was written
        dirs_[:] = [d for d in dirs_ if os.path.join(base, d) != os.path.join(PAT, "sparse")]
        for name in sorted(files):
            if name.lower().endswith((".rle", ".mc")):
                p = os.path.join(base, name)
                add(open(p, "rb").read(), os.path.relpath(p, PAT).replace(os.sep, "/"))
    return seen, skipped


def suite_path(name):
    """The file of a suite's pattern name: in a submodule (sources.path), else below research/patterns."""
    return sources.path(name) if sources.is_external(name) else os.path.normpath(os.path.join(PAT, name))


def _moved():
    if not hasattr(_moved, "table"):
        _moved.table = {}
        for line in open(os.path.join(PAT, "moved.tsv"), encoding="utf-8"):
            if not line.startswith(("#", "old\t")) and line.strip():
                old, new = line.rstrip("\n").split("\t")
                _moved.table[old[len("research/patterns/"):]] = new[len("research/"):]
    return _moved.table


def case_path(name):
    """The file of a case as any log names it: today's names (suite_path), and those of logs written
    before the patterns came from the submodules: an absolute path into Golly 5.1's installed
    Patterns folder, into research/out/bench-xl (its gzipped patterns, unpacked), or a copy since removed
    from research/patterns (moved.tsv). A dropped pattern (moved.tsv, no new name) gives None."""
    if name.startswith("soup:"):
        return name
    if sources.is_external(name):
        return suite_path(name)
    norm = name.replace("/", "\\")
    for prefix, gz in (("\\golly-5.1-win-64bit\\Patterns\\", ""), ("\\research\\out\\bench-xl\\", ".gz")):
        i = norm.find(prefix)
        if os.path.isabs(name) and i >= 0:
            return suite_path("golly/Patterns/" + norm[i + len(prefix):].replace("\\", "/") + gz)
    if os.path.isabs(name):
        return name
    rel = name.replace("\\", "/")
    new = _moved().get(rel, rel)
    return suite_path(new) if new else None


def dropped(name):
    """Whether a log's case is of a pattern dropped from the suite (moved.tsv: no new name)."""
    return not name.startswith("soup:") and case_path(name) is None


def check(out, seen):
    rows = [l.rstrip("\n").split("\t") for l in open(out, encoding="utf-8") if l.strip() and not l.startswith("#")]
    first = {}
    for name, gens in rows:
        if gens == "65536":
            raw = read(suite_path(name))
            first.setdefault(digest(raw), []).append(name)
    twice = {h: v for h, v in first.items() if len(v) > 1}
    missing = [seen[h][0] for h in seen if h not in first]
    extra = [v[0] for h, v in first.items() if h not in seen]
    names = {v[0] for v in seen.values()}
    renamed = [v[0] for h, v in first.items() if h in seen and seen[h][0] != v[0]]
    print(f"{out}: {len(rows)} cases, {len(first)} patterns at 65,536 generations; the sources give {len(seen)}")
    print(f"  missing: {len(missing)}, not from the sources: {len(extra)}, twice: {len(twice)}, under another name: {len(renamed)}")
    for x in (missing + extra + renamed)[:20]:
        print("   ", x)
    return not (missing or extra or twice) and all(n in names for v in first.values() for n in v[:1])


def write(out, seen, n_cases):
    pats = sorted(seen.values(), key=lambda v: v[0].lower())
    golly = {}
    cache = os.path.join(RESEARCH, "out", "vs_golly", "collection-cache.tsv")
    if os.path.exists(cache):
        for line in open(cache, encoding="utf-8"):
            f = line.rstrip("\n").split("\t")
            if len(f) > 3 and f[1] == "65536" and f[3]:
                golly[f[0]] = float(f[3])
    cases = [(p, 65536) for p, _, _ in pats]
    by_rule = defaultdict(list)
    for p, rule, fam in pats:
        key = "Life" if fam == "life-like" and rule.upper() in ("B3/S23", "LIFE") else rule
        by_rule[key].append(p)
    order = sorted(by_rule, key=lambda r: (len(by_rule[r]), r.lower()))
    taken = defaultdict(int)
    while len(cases) < n_cases:
        grew = False
        for r in order:
            if len(cases) >= n_cases:
                break
            if taken[r] < len(by_rule[r]):
                p = by_rule[r][taken[r]]
                taken[r] += 1
                cases.append((p, 1 << 20 if golly.get(p, 1e9) < 0.5 else 4096))
                grew = True
        if not grew:
            break
    with open(out, "w", newline="\n", encoding="utf-8") as f:
        f.write("# bench-xl: research/tools/bench_xl_suite.py; every pattern known here whose rule both programs run, for 65,536 generations, and a second run length for some\n")
        for p, g in cases:
            f.write(f"{p}\t{g}\n")
    fams = defaultdict(int)
    for _, _, fam in pats:
        fams[fam] += 1
    print(f"{len(pats)} patterns ({dict(fams)}), {len(by_rule)} rules; {len(cases)} cases to {out}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--golly", default=GOLLY)
    ap.add_argument("--out", default=os.path.join(ROOT, "ghl", "tests", "fixtures", "bench_xl.tsv"))
    ap.add_argument("--cases", type=int, default=512)
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    if not os.path.isdir(os.path.join(a.golly, "Patterns")):
        sys.exit(f"no {a.golly}/Patterns: run `git submodule update --init research/golly`")
    seen, skipped = patterns(a.golly)
    print("left out (rule: patterns): " + ", ".join(f"{r} ({n})" for r, n in sorted(skipped.items(), key=lambda x: -x[1])[:20]))
    if a.write:
        write(a.out, seen, a.cases)
    else:
        sys.exit(0 if check(a.out, seen) else 1)


if __name__ == "__main__":
    main()
