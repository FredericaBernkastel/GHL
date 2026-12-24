"""What a universe at full speed takes from other programs: others.py OUT ROUNDS LOOPS PATTERN NAME=EXE[,ENV=VALUE] ... Four processes at normal priority with a fixed work of their own (LOOPS turns of an
empty loop each), how long they take beside nothing and beside each program, and the generations the universe makes meanwhile."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]
out, rounds, loops, pat = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]; ways = [("nothing", None, {})]
for w in sys.argv[5:]:
    name, rest = w.split("=", 1); parts = rest.split(","); ways.append((name, parts[0], dict(x.split("=", 1) for x in parts[1:])))
os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True); got = {w[0]: [] for w in ways}
WORK = f"import time; t=time.perf_counter()\nfor i in range({loops}): pass\nprint(time.perf_counter()-t)"
try:
    for r in range(rounds):
        for name, exe, env in (ways if r % 2 == 0 else ways[::-1]):
            if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends", flush=True); raise SystemExit(3)
            keep.ensure_on(); time.sleep(0.5); p = None
            if exe:
                f = open(f"{out}/{name}-{r}.txt", "w", encoding="utf-8")
                p = subprocess.Popen([S + "perf/" + exe, S + "perf/pat/" + pat if "/" not in pat else pat, "--bench", "60", "--size", "2560x1440", "--one", "--log", f"{out}/{name}-{r}.tsv"], stdout=f, stderr=subprocess.STDOUT, env={**os.environ, **env}); time.sleep(5)
            t0 = time.time(); q = [subprocess.Popen([sys.executable, "-c", WORK], stdout=subprocess.PIPE, text=True, creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(4)]; each = [float(x.communicate()[0]) for x in q]; took = time.time() - t0; made = ""
            if p:
                p.terminate(); p.wait(); f.close(); t = open(f"{out}/{name}-{r}.txt", encoding="utf-8", errors="replace").read()
                if "refused" in t: print("not opened", t[:300]); raise SystemExit(4)
                b = float(re.search(r"bench-start\t([\d.]+)", t)[1]); sec = [(b + float(l.split("\t")[1]), int(l.split("\t")[2]), int(l.split("\t")[3])) for l in t.splitlines() if "bench-second" in l]; m = [x for x in sec if t0 <= x[0] <= t0 + took]
                if len(m) > 1: made = f", the universe {(m[-1][1] - m[0][1]) / (m[-1][0] - m[0][0]):.3g} generations a second at {statistics.mean(x[2] for x in m):.0f} frames"
            got[name].append(took); print(f"  {name:10} {r}: the work took {took:.1f} s{made}", flush=True)
    for n, x in got.items(): print(f"  beside {n:10} {statistics.mean(x):.1f} s, {statistics.mean(x) / statistics.mean(got['nothing']):.2f} times", flush=True)
finally:
    keep.close()
