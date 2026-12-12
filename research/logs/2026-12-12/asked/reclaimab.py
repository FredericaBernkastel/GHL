"""A/B under a memory limit that forces reclaims: total time, reclaims, time in reclaims.

usage: reclaimab.py OUT ROUNDS MEMORY_MB VARIANT...
"""
import os
import re
import subprocess
import sys

SP = "C:/Users/bernkastel/AppData/Local/Temp/claude/s/221601372409/scratchpad"
S = "C:/git/rust/hutton32-gpu/research/out/bench-ui/stage"
TIMED = "C:/git/rust/hutton32-gpu/research/tools/timed.py"

CASES = [
    ("c110", "FibonacciSpiral.rle", "Turmite_181181121010", 1 << 31),
    ("c090", "WWEJ3HaymanizerReplicator7.rle", "WWEJ3", 1 << 25),
    ("c078", "primes.mc", "WireWorld", 1 << 26),
]

RECLAIM = re.compile(r"reclaim \(results (\w+)\): ([0-9.]+) ms, nodes (\d+) -> (\d+)")


def run(variant, case, memory):
    name, pat, rule, gens = case
    cmd = ["python", TIMED, "--settle", "1", "--", f"{SP}/run-{variant}.exe", f"{S}/{name}/{pat}", str(gens), "--rule", f"{S}/{name}/{rule}.rule", "--config", "host", "--memory", str(memory), "--max-runs", "1", "--no-state"]
    env = dict(os.environ, GHL_TRACE="1")
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=240, env=env)
    except subprocess.TimeoutExpired:
        return "timeout", 0, 0.0, ""
    line = next((x for x in r.stdout.splitlines() if " seconds " in x), "")
    w = line.split()
    secs = w[w.index("seconds") + 1] if "seconds" in w else "fail"
    rec = [m.groups() for m in RECLAIM.finditer(r.stderr)]
    ms = sum(float(g[1]) for g in rec)
    kept = ",".join(f"{g[0][0]}{int(g[2]) // 1000}k>{int(g[3]) // 1000}k:{float(g[1]):.0f}ms" for g in rec)
    return secs, len(rec), ms, kept


def main():
    out, rounds, memory, variants = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4:]
    with open(out, "a", encoding="utf-8") as f:
        for r in range(1, rounds + 1):
            for case in CASES:
                vs = variants[r - 1:] + variants[:r - 1]
                for v in vs:
                    secs, n, ms, kept = run(v, case, memory)
                    row = f"{r} m{memory} {case[0]} {v} {secs} reclaims {n} reclaim_ms {ms:.0f}\t{kept}"
                    print(row, flush=True)
                    f.write(row + "\n")
                    f.flush()


main()
