"""Record the final states of Golly's HashLife as fingerprints, the fixtures of `tests/golly.rs`.

For every pattern of the harness's `head2head`, `runlength` and `life-h2h` targets, bgolly runs it
for the given number of generations at the given step and writes the final state as a macrocell;
the harness (`research/target/release/ca-research fingerprint`, an implementation independent of
this library) prints its fingerprint. Run once, from the repository root, with Golly 5.1 installed:

    python ghl/tests/fixtures/record_golly.py

bgolly is taken from $BGOLLY or Golly 5.1's install path; a rule's folder is the one
research/tools/sources.py finds its file in (research/rules, research/out/rules, Golly's Rules). A
pattern is named as sources.py names it: relative to research/ where it begins with a submodule
(`golly/Patterns/...`, `hutton32-computer/...`), else relative to research/patterns.
"""
import gzip, os, re, shutil, subprocess, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
PAT = os.path.join(ROOT, "research", "patterns")
RULES = os.path.join(ROOT, "research", "rules")
sys.path.insert(0, os.path.join(ROOT, "research", "tools"))
import sources  # noqa: E402
_WIN = r"C:\Program Files\golly-5.1-win-64bit\bgolly.exe"
BGOLLY = os.environ.get("BGOLLY") or (_WIN if os.path.exists(_WIN) else shutil.which("bgolly") or "bgolly")
HARNESS = os.path.join(ROOT, "research", "target", "release", "ca-research")
if os.path.exists(HARNESS + ".exe"):
    HARNESS += ".exe"
OUT = os.path.join(ROOT, "ghl", "tests", "fixtures", "golly.tsv")
TMP = os.path.join(ROOT, "research", "out", "golly", "fixture.mc")

# (pattern, named as above; generations, log2 of Golly's step)
RUNS = [
    # head2head
    ("hutton32-computer/misc/Segmented ROM (256k).mc", 1 << 24, 10),
    ("hutton32-computer/16x16 movie/16x16 movie.mc", 1 << 24, 10),
    ("hutton32-computer/misc/serial display (32x32).mc", 1 << 24, 10),
    ("hutton32-computer/misc/BIN2BCD.rle", 1 << 24, 10),
    ("hutton32-computer/misc/parallel display (16x16).mc", 1 << 24, 10),
    ("hutton32-computer/misc/efficient_demultiplexer.mc", 1 << 24, 10),
    ("hutton32-computer/misc/weird designs/cpu.mc", 1 << 24, 10),
    ("hutton32-computer/32x32 movie/32x32 movie.mc", 65536, 10),
    ("hutton32-computer/misc/squares.rle", 65536, 10),
    ("golly/Patterns/Self-Rep/JvN/Hutton-replicator.rle", 65536, 12),
    # runlength: the shortest and the longest run of each
    ("hutton32-computer/advanced counter v2.rle", 16384, 10),
    ("hutton32-computer/advanced counter v2.rle", 1 << 20, 10),
    ("hutton32-computer/advanced counter v2.rle", 1 << 24, 10),
    ("hutton32-computer/misc/chaotic.rle", 16384, 10),
    ("hutton32-computer/misc/chaotic.rle", 1 << 20, 10),
    ("hutton32-computer/misc/chaotic.rle", 1 << 24, 10),
    # life-h2h
    ("golly/Patterns/HashLife/Metacell/metapixel-galaxy.mc.gz", 1 << 24, 10),
    ("golly/Patterns/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle", 1 << 24, 10),
    ("golly/Patterns/HashLife/Eventful/ruler.mc", 1 << 24, 10),
    ("golly/Patterns/HashLife/Eventful/wedge-grow.mc", 1 << 24, 10),
    ("golly/Patterns/HashLife/Eventful/gotts-dots.mc", 1 << 24, 10),
    ("golly/Patterns/HashLife/Eventful/metacatacryst.mc", 1 << 24, 10),
    ("golly/Patterns/HashLife/Eventful/catacryst.mc", 1 << 20, 10),
    ("golly/Patterns/HashLife/Eventful/mosquito5.mc", 1 << 20, 10),
    ("golly/Patterns/HashLife/Eventful/jagged.mc", 1 << 20, 10),
    ("golly/Patterns/HashLife/Eventful/totalperiodic.mc", 1 << 20, 10),
    # short runs, for the default test run
    ("golly/Patterns/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle", 4096, 10),
    ("hutton32-computer/misc/squares.rle", 4096, 10),
    ("hutton32-computer/misc/chaotic.rle", 4096, 10),
]


def pattern_path(rel):
    """The file of a pattern of RUNS (see above): a submodule's through sources.py, which stops with
    the command to run where the submodule is missing."""
    return sources.path(rel) if sources.is_external(rel) else os.path.join(PAT, rel)


def rule_dir(rule):
    """The folder bgolly is to look the rule up in: where sources.py finds its file."""
    f = sources.rule_file(rule)
    return (os.path.dirname(f) if f else RULES) + os.sep


def open_text(path):
    """A pattern file as text, unpacked where it is gzip (Golly keeps some as .mc.gz)."""
    with open(path, "rb") as f:
        packed = f.read(2) == b"\x1f\x8b"
    return gzip.open(path, "rt", errors="replace") if packed else open(path, "r", errors="replace")


def rule_of(path):
    with open_text(path) as f:
        for i, line in enumerate(f):
            m = re.match(r"#R\s*(\S+)", line) or re.match(r"x\s*=.*rule\s*=\s*(\S+)", line)
            if m:
                return m.group(1)
            if line.startswith((".", "*", "$")):
                return "B3/S23"
            if i > 1000 or (line.strip() and not line.startswith(("#", "[M2]"))):
                break
    return "Hutton32b"


def algo_of(rule):
    if re.fullmatch(r"(?i)life|b\d*/?s\d*[hv]?|s\d*/?b\d*[hv]?", rule.strip()):
        return "HashLife"
    return "JvN" if rule.lower() == "hutton32" else "RuleLoader"


def main():
    os.makedirs(os.path.dirname(TMP), exist_ok=True)
    lines = ["# Golly 5.1's final states as fingerprints (tests/golly.rs); written by record_golly.py",
             "# pattern\trule\tgenerations\tstep_log2\tpopulation\twidth\theight\thash\tgolly_seconds"]
    for rel, gens, k in RUNS:
        path = pattern_path(rel)
        rule = rule_of(path)
        if os.path.exists(TMP):
            os.remove(TMP)
        t = time.perf_counter()
        cmd = [BGOLLY, "-q", "-q", "-a", algo_of(rule), "-s", rule_dir(rule), "-M", "8000", "-m", str(gens), "-i", str(1 << k), "-o", TMP, path]
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=1800)
        secs = time.perf_counter() - t
        if not os.path.exists(TMP):
            print(f"{rel}: bgolly wrote nothing: {p.stdout} {p.stderr}", file=sys.stderr)
            continue
        f = subprocess.run([HARNESS, "fingerprint", "--pattern", TMP], capture_output=True, text=True, timeout=1800)
        m = re.search(r"population (\d+) bbox (\d+)x(\d+) hash (\S+)", f.stdout + f.stderr)
        if not m:
            print(f"{rel}: no fingerprint: {f.stdout} {f.stderr}", file=sys.stderr)
            continue
        pop, w, h, hsh = m.groups()
        lines.append(f"{rel}\t{rule}\t{gens}\t{k}\t{pop}\t{w}\t{h}\t{hsh}\t{secs:.2f}")
        print(lines[-1], flush=True)
    with open(OUT, "w", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print(f"wrote {OUT}")


main()
