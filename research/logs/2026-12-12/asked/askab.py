"""Interleaved A/B of the asked-mark variants: run.exe of each variant, alone, display awake.

usage: askab.py OUT ROUNDS CONFIG VARIANT... ; CONFIG is "host" (one step) or "steps" (many)
"""
import subprocess
import sys

SP = "C:/Users/bernkastel/AppData/Local/Temp/claude/s/221601372409/scratchpad"
S = "C:/git/rust/hutton32-gpu/research/out/bench-ui/stage"
TIMED = "C:/git/rust/hutton32-gpu/research/tools/timed.py"

# case, pattern, rule, generations, step log2 of the many-step runs
CASES = [
    ("c110", "FibonacciSpiral.rle", "Turmite_181181121010", 1 << 31, 26),
    ("c090", "WWEJ3HaymanizerReplicator7.rle", "WWEJ3", 1 << 25, 20),
    ("c078", "primes.mc", "WireWorld", 1 << 26, 21),
]


def run(variant, case, config):
    name, pat, rule, gens, k = case
    cfg = "host" if config == "host" else f"host:{k}"
    cmd = ["python", TIMED, "--settle", "1", "--", f"{SP}/run-{variant}.exe", f"{S}/{name}/{pat}", str(gens), "--rule", f"{S}/{name}/{rule}.rule", "--config", cfg, "--memory", "8192", "--max-runs", "1", "--no-state"]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
    except subprocess.TimeoutExpired:
        return "timeout", ""
    line = next((x for x in r.stdout.splitlines() if " seconds " in x), "")
    w = line.split()
    secs = w[w.index("seconds") + 1] if "seconds" in w else "fail"
    return secs, line


def main():
    out, rounds, config, variants = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4:]
    with open(out, "a", encoding="utf-8") as f:
        for r in range(1, rounds + 1):
            for case in CASES:
                # (the order of the variants turns each round, so that none always runs first)
                vs = variants[r - 1:] + variants[:r - 1]
                for v in vs:
                    secs, line = run(v, case, config)
                    row = f"{r} {config} {case[0]} {v} {secs}"
                    print(row, flush=True)
                    f.write(row + "\t" + line + "\n")
                    f.flush()


main()
