"""How soon each program gets how far from a start: python start_race.py OUTDIR SECONDS ROUNDS NAME=EXE NAME=EXE -- PATTERN...
(PATTERN a file, or soup:N for a soup of Life N cells a side). Each run is `--bench SECONDS`; printed per pattern and program: the
generation shown at each second (the median of the rounds), and who held the state last."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
a = sys.argv[1:]; cut = a.index("--"); own, pats = a[:cut], a[cut + 1:]
out, secs, rounds, progs = own[0], own[1], int(own[2]), [x.split("=", 1) for x in own[3:]]
os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True)
try:
    for pat in pats:
        got = {n: [] for n, _ in progs}; name = os.path.basename(pat).split(".")[0].replace(" ", "_").replace(":", "-")
        for r in range(rounds):
            for n, exe in (progs if r % 2 == 0 else progs[::-1]):
                keep.ensure_on(); time.sleep(0.7)
                src = ["--soup", pat[5:]] if pat.startswith("soup:") else [pat]
                cmd = [exe] + src + ["--bench", secs, "--size", "2560x1440", "--one", "--log", f"{out}/{name}-{n}-{r}.tsv"]
                p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=float(secs) + 60)
                s = " ".join(cmd) + "\n" + p.stdout + p.stderr; open(f"{out}/{name}-{n}-{r}.txt", "w", encoding="utf-8").write(s)
                sec = [(float(x[0]), int(x[1]), x[2]) for x in re.findall(r"bench-second\t([0-9.]+)\t(\d+)\t\d+\t[0-9.]+\t[0-9.]+\t([^\t]+)", s)]
                m = {int(x[0]): float(x[1]) for x in re.findall(r"bench-milestone\t(\d+)\t([0-9.]+)", s)}
                got[n].append((sec, m))
        print("==", name, flush=True)
        for n, runs in got.items():
            k = max(len(x[0]) for x in runs); by = [statistics.median(x[0][i][1] if i < len(x[0]) else x[0][-1][1] for x in runs if x[0]) for i in range(k)]
            tops = sorted(set.intersection(*(set(x[1]) for x in runs))) if runs else []
            pick = [t for t in tops if t in (8, 10, 12, 14, 16, 18, 20, 24, 30, 40, 50, 61)]
            print(f"  {n:6} at each second: {' '.join(f'{b:.3g}' for b in by)} | 2^k passed at: {' '.join(f'{t}:{statistics.median(x[1][t] for x in runs):.2f}s' for t in pick)} | last held by {'/'.join(sorted({x[0][-1][2] for x in runs if x[0]}))}", flush=True)
finally:
    keep.close()
