"""The movie at full speed with the frames as they come and at most so many a second: caps.py OUT ROUNDS CAP... (0: as they come). The readout alone, ten seconds of play."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]  # a folder with perf/ (the programs) and perf/pat/ (the patterns, each with its rule beside it), pos.py beside them
M = "C:/git/rust/hutton32-gpu/research/hutton32-computer/32x32 movie/32x32 movie.mc"
out, rounds, caps = sys.argv[1], int(sys.argv[2]), [int(c) for c in sys.argv[3:]]; os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True); got = {c: [] for c in caps}
try:
    for r in range(rounds):
        for c in (caps if r % 2 == 0 else caps[::-1]):
            if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends", flush=True); raise SystemExit(3)
            keep.ensure_on(); time.sleep(0.7)
            p = subprocess.run([S + "perf/ui-pace.exe", M, "--bench", "14", "--size", "2560x1440", "--one", "--log", f"{out}/movie-{c}-{r}.tsv"], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=90, env={**os.environ, **({"PACE_CAP": str(c)} if c else {})})
            t = p.stdout + p.stderr; open(f"{out}/movie-{c}-{r}.txt", "w", encoding="utf-8").write(t)
            if "refused" in t: print("not opened:", t[:300]); raise SystemExit(4)
            sec = [l.split("\t") for l in t.splitlines() if "bench-second" in l]; g = [(float(x[1]), int(x[2])) for x in sec]
            a, b = g[3], g[-1]; rate = (b[1] - a[1]) / (b[0] - a[0]); fps = statistics.mean(int(x[3]) for x in sec[4:]); got[c].append((rate, fps)); held = sorted({x[6] for x in sec[4:]})
            print(f"  {time.strftime('%H:%M:%S')} at most {c or 'as they come'}: {rate / 1e3:.1f}k generations a second over the seconds 4 to 14, {fps:.0f} frames a second, longest stand {max(float(x[5]) for x in sec[4:]):.0f} ms, {held}", flush=True)
    for c, x in got.items(): print(f"  cap {c or 'none':>4}: median {statistics.median(v[0] for v in x) / 1e3:.1f}k ({min(v[0] for v in x) / 1e3:.1f} to {max(v[0] for v in x) / 1e3:.1f}), {statistics.mean(v[1] for v in x):.0f} frames a second", flush=True)
finally:
    keep.close()
