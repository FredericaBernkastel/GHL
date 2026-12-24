"""The window beside four busy threads, traced, until a frame waits for seconds: freeze.py OUT RUNS SECONDS EXE [ENV=VALUE...] [-- PATTERN...]."""
import os, re, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.environ["GHL_RUNS"]  # a folder with perf/ (the programs) and perf/pat/ (the patterns, each with its rule beside it), pos.py beside them
out, runs, secs, exe = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]; more = sys.argv[5:]; cut = more.index("--") if "--" in more else len(more)
envs = dict(x.split("=", 1) for x in more[:cut]); pats = more[cut + 1:] or ["echo-switch-demo.rle", "primes.mc"]; os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True)
try:
    for r in range(runs):
        for name in pats:
            if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode: print("somebody is at the machine: ends", flush=True); raise SystemExit(3)
            keep.ensure_on(); time.sleep(0.5)
            load = [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(4)]
            try:
                p = subprocess.run([S + "perf/" + exe, S + "perf/pat/" + name, "--bench", secs, "--size", "2560x1440", "--one", "--log", f"{out}/{name}-{r}.tsv"], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=float(secs) + 90, env={**os.environ, "GHL_TRACE": "1", **envs})
            finally:
                for q in load: q.kill()
            t = p.stdout + p.stderr
            if "refused" in t: print("not opened:", t[:300]); raise SystemExit(4)
            open(f"{out}/{name}-{r}.txt", "w", encoding="utf-8").write(t)
            slow = [l for l in t.splitlines() if "\tat " in l and "slow" in l]; worst = re.search(r"worst ([\d.]+) ms", t); e = re.search(r"bench-end\t([\d.]+)\t(\d+)", t)
            print(f"{name} {r}: worst gap {worst and worst[1]} ms, {e and e[2]} generations, {len(slow)} slow frames", flush=True)
            for l in slow[:6]: print("    " + l[:260], flush=True)
finally:
    keep.close()
