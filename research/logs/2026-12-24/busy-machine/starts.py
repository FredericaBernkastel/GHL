"""How soon a program draws beside BUSY busy threads: starts.py ROUNDS BUSY NAME=EXE... (each start: `--bench 1`, given up after 40 s)."""
import os, re, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]
rounds, busy, ways = int(sys.argv[1]), int(sys.argv[2]), [x.split("=", 1) for x in sys.argv[3:]]; keep = Keeper(quiet=True); got = {n: [] for n, _ in ways}
try:
    load = [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(busy)]
    try:
        for r in range(rounds):
            for n, exe in (ways if r % 2 == 0 else ways[::-1]):
                if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends", flush=True); raise SystemExit(3)
                keep.ensure_on(); t0 = time.time()
                p = subprocess.run([S + "perf/" + exe, S + "perf/pat/echo-switch-demo.rle", "--bench", "1", "--size", "2560x1440", "--one", "--log", S + "perf/starts.tsv"], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60)
                b = re.search(r"bench-start\t([\d.]+)", p.stdout + p.stderr); got[n].append(round(float(b[1]) - t0, 1) if b else None); time.sleep(0.4)
    finally:
        for q in load: q.kill()
    for n, x in got.items(): print(f"  {n:7} {x}  slow (over 5 s) {sum(v is not None and v > 5 for v in x)}, none in 10 s {sum(v is None for v in x)}, of {len(x)}", flush=True)
finally:
    keep.close()
