"""The window beside four busy threads, untraced: freeze2.py OUT RUNS SECONDS BUSY PATTERN NAME=EXE[,ENV=VALUE...][,class=above] ...
How long from the call to the first second of play, the longest gap between two frames, frames slower than 0.2 s inside, generations reached."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]  # a folder with perf/ (the programs) and perf/pat/ (the patterns, each with its rule beside it), pos.py beside them
out, runs, secs, busy, pat = sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4]), sys.argv[5]
ways = []
for w in sys.argv[6:]:
    name, rest = w.split("=", 1); parts = rest.split(","); ways.append((name, parts[0], dict(x.split("=", 1) for x in parts[1:])))
os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True); got = {w[0]: [] for w in ways}
try:
    for r in range(runs):
        for name, exe, env in (ways if r % 2 == 0 else ways[::-1]):
            if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends", flush=True); raise SystemExit(3)
            keep.ensure_on(); time.sleep(0.5); env = dict(env); above = env.pop("class", None) == "above"
            load = [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(busy)]; time.sleep(1.0)
            try:
                t0 = time.time()
                p = subprocess.run([S + "perf/" + exe, S + "perf/pat/" + pat, "--bench", secs, "--size", "2560x1440", "--one", "--log", f"{out}/{name}-{r}.tsv"], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=float(secs) + 90,
                                   env={**os.environ, **env}, creationflags=subprocess.ABOVE_NORMAL_PRIORITY_CLASS if above else 0)
            finally:
                for q in load: q.kill()
            t = f"called at {t0:.3f} beside {busy} busy threads, {env}, class above normal: {above}\n" + p.stdout + p.stderr; open(f"{out}/{name}-{r}.txt", "w", encoding="utf-8").write(t)
            if "refused" in t: print("not opened:", t[:300]); raise SystemExit(4)
            b = re.search(r"bench-start\t([\d.]+)", t); start = float(b[1]) - t0 if b else None; gaps = [float(l.split("\t")[4]) for l in t.splitlines() if "bench-second" in l]; e = re.search(r"bench-end\t([\d.]+)\t(\d+)", t)
            slow = [re.sub(r"\t(?=[a-z' ]+ 0\b)[^\t]*", "", l.split("slow\t")[1])[:150] for l in t.splitlines() if "slow\t" in l]
            got[name].append((start, max(gaps, default=None), int(e[2]) if e else None)); print(f"  {name:16} {r}: play begins {start and round(start, 1)} s after the call, longest gap {max(gaps, default=0):.0f} ms, {float(e[2]) if e else 0:.3g} generations; {' | '.join(slow[:4])}", flush=True)
    for n, x in got.items():
        print(f"  {n:16} begins after {[v[0] and round(v[0], 1) for v in x]} s, longest gaps {[v[1] and round(v[1]) for v in x]} ms, generations {[v[2] and f'{v[2]:.2g}' for v in x]}", flush=True)
finally:
    keep.close()
