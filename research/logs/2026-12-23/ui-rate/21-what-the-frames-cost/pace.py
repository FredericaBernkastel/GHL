"""What the frames cost a pattern the recursion holds, and what the hand-overs: pace.py OUT SECONDS ROUNDS PATTERN...
One program (a private build with two switches), the hand-over on (250 ms) or off, the frames as shipped, all there can be, or at most so many a second."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]  # a folder with perf/ (the programs) and perf/pat/ (the patterns, each with its rule beside it), pos.py beside them
EXE = S + "perf/ui-pace.exe"
WAYS = (("off", {"PACE_ASIDE_MS": "never"}), ("off-all-frames", {"PACE_ASIDE_MS": "never", "PACE_FRAMES": "all"}), ("on", {"PACE_ASIDE_MS": "250"}),
        ("on-cap-120", {"PACE_ASIDE_MS": "250", "PACE_CAP": "120"}), ("off-cap-120", {"PACE_ASIDE_MS": "never", "PACE_CAP": "120"}),
        ("on-normal", {"PACE_ASIDE_MS": "250", "PACE_FLIGHT": "normal"}), ("off-normal", {"PACE_ASIDE_MS": "never", "PACE_FLIGHT": "normal"}))
out, secs, rounds, pats = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:]
os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True)
try:
    for pat in pats:
        name = os.path.basename(pat).split(".")[0].replace(" ", "_"); got = {w: [] for w, _ in WAYS}; print("==", name, flush=True)
        for r in range(rounds):
            for w, env in (WAYS if r % 2 == 0 else WAYS[::-1]):
                if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends before", w, flush=True); raise SystemExit(3)
                keep.ensure_on(); time.sleep(0.7)
                cmd = [EXE, pat, "--bench", secs, "--size", "2560x1440", "--one", "--log", f"{out}/{name}-{w}-{r}.tsv"]
                p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=float(secs) + 60, env={**os.environ, **env})
                t = " ".join(f"{k}={v}" for k, v in env.items()) + " " + " ".join(cmd) + "\n" + p.stdout + p.stderr; open(f"{out}/{name}-{w}-{r}.txt", "w", encoding="utf-8").write(t)
                if "refused" in t: print("not opened:", t[:300]); raise SystemExit(4)
                sec = [l.split("\t") for l in t.splitlines() if "bench-second" in l]; e = re.search(r"bench-end\t([\d.]+)\t(\d+)\t(\w+)", t)
                held = {}
                for x in sec: held[x[6]] = held.get(x[6], 0) + 1
                fps = sum(int(x[3]) for x in sec) / max(len(sec), 1); g = int(e[2]) if e else 0; got[w].append((g, fps, max((float(x[5]) for x in sec), default=0) / 1e3))
                print(f"  {time.strftime('%H:%M:%S')} {w:15} {r}: {g:.4g} generations in {e and e[1]} s, {fps:.0f} frames a second, longest stand {got[w][-1][2]:.2f} s, held {held}", flush=True)
        base = statistics.mean(x[0] for x in got["off"]) if got["off"] else 0
        for w, x in got.items():
            if x: print(f"  {w:15} mean {statistics.mean(v[0] for v in x):.4g} ({statistics.mean(v[0] for v in x) / base:.2f} of `off`), {statistics.mean(v[1] for v in x):.0f} frames a second, longest stand {max(v[2] for v in x):.2f} s", flush=True)
finally:
    keep.close()
