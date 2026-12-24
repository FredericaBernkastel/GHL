"""How a recursion that holds the state gets on beside a busy machine: starve.py OUT SECONDS ROUNDS. Four busy threads of normal priority (one a core), or none;
the king's flight below normal priority (as shipped) or at normal (PACE_FLIGHT=normal)."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]  # a folder with perf/ (the programs) and perf/pat/ (the patterns, each with its rule beside it), pos.py beside them
R = "C:/git/rust/hutton32-gpu/research/"
EXE = S + "perf/ui-pace.exe"
out, secs, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3]); os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True)
CASES = (("primes-raced", [S + "perf/pat/primes.mc"]), ("echo-switch-raced", [S + "perf/pat/echo-switch-demo.rle"]))
def burners(n): return [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(n)]
try:
    for name, args in CASES:
        got = {}
        for r in range(rounds):
            ways = [(b, f) for b in (0, 4) for f in ("below", "normal")]
            for b, f in (ways if r % 2 == 0 else ways[::-1]):
                if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends", flush=True); raise SystemExit(3)
                keep.ensure_on(); time.sleep(0.5); load = burners(b)
                try:
                    p = subprocess.run([EXE, *args, "--bench", secs, "--size", "2560x1440", "--one", "--log", f"{out}/{name}-{b}-{f}-{r}.tsv"], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=float(secs) + 90,
                                       env={**os.environ, **({"PACE_FLIGHT": "normal"} if f == "normal" else {})})
                finally:
                    for q in load: q.kill()
                t = p.stdout + p.stderr
                if "refused" in t: print("not opened:", t[:300]); raise SystemExit(4)
                open(f"{out}/{name}-{b}-{f}-{r}.txt", "w", encoding="utf-8").write(t)
                sec = [l.split("\t") for l in t.splitlines() if "bench-second" in l]; e = re.search(r"bench-end\t([\d.]+)\t(\d+)\t(\w+)", t)
                late = re.search(r"over 3 ms ([\d.]+) %", t); worst = re.search(r"worst ([\d.]+) ms", t)
                got.setdefault((b, f), []).append((int(e[2]) if e else 0, sum(int(x[3]) for x in sec) / max(1, len(sec)), max((float(x[5]) for x in sec), default=0) / 1e3, float(late[1]) if late else -1, float(worst[1]) if worst else -1))
        print("==", name, flush=True)
        for (b, f), x in sorted(got.items()):
            print(f"  {b} busy threads, the king's flight {f:6}: generations {' '.join(f'{v[0]:.3g}' for v in x):22} frames a second {statistics.mean(v[1] for v in x):4.0f}, longest stand {max(v[2] for v in x):5.2f} s, frames over 3 ms {statistics.mean(v[3] for v in x):.1f} %, worst gap {max(v[4] for v in x):.0f} ms", flush=True)
finally:
    keep.close()
