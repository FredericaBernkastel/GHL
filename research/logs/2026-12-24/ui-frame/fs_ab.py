"""The window's frames in several programs in turn: fs_ab.py OUT ROUNDS SECONDS NAME=EXE ... [-- ARGS]. Full screen at the display's size, the display kept awake
and watched; stopped before the next run where somebody moved the pointer."""
import os, re, statistics, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
S = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/") + "/"
R = "C:/git/rust/hutton32-gpu/research/"
a = sys.argv[1:]
args = []
if "--" in a:
    i = a.index("--"); args = a[i + 1:]; a = a[:i]
out, rounds, secs = S + a[0] + "/", int(a[1]), a[2]
exes = [x.split("=", 1) for x in a[3:]]
args = args or ["--fullscreen", R + "hutton32-computer/misc/squares.rle", "--one"]
os.makedirs(out, exist_ok=True)
keeper = Keeper(log=out + "awake.tsv")
rows = {n: [] for n, _ in exes}
KEYS = [("fps", "fps while drawing"), ("late", "over 3 ms"), ("work", "frame thread's work median"), ("gen", "generations/s")]
for k in range(rounds):
    for name, exe in (exes if k % 2 == 0 else exes[::-1]):
        if subprocess.run([sys.executable, S + "pos.py", S + "night.pos", "same"]).returncode:
            print("somebody is at the machine: stopped", flush=True); sys.exit(0)
        if not keeper.ensure_on():
            print("the display does not come on: stopped", flush=True); sys.exit(0)
        log = out + f"{name}-{k}.tsv"
        if os.path.exists(log): os.remove(log)
        mark = keeper.mark()
        p = subprocess.run([exe, "--measure", secs, "--settle-at-most", "2", *args, "--log", log], cwd="C:/git/rust/hutton32-gpu/ui", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        text = p.stdout.decode("utf-8", "replace"); open(out + f"{name}-{k}.log", "w", encoding="utf-8").write(text)
        bad = keeper.bad_since(mark)
        line = open(log, encoding="utf-8").read() if os.path.exists(log) else ""
        g = lambda key: float((re.search(re.escape(key) + r"\s*([\d.e+-]+)", line) or [0, "nan"])[1])
        r = {s: g(l) for s, l in KEYS}
        m = re.search(r"work median [\d.]+ ms, p99 ([\d.]+)", line); r["p99"] = float(m[1]) if m else float("nan")
        sec = {}
        for part in re.findall(r"([a-z' ]+?) (\d+\.\d+)/(\d+\.\d+)/(\d+\.\d+)", text.split("sections", 1)[-1].split("; ", 1)[0].split("): ", 1)[-1]):
            sec[part[0].strip()] = float(part[1])
        r["sec"] = sec
        if not bad: rows[name].append(r)
        print(f"{name} {k}: {r['fps']:.1f} fps, {r['late']:.1f} % late, work {r['work']:.3f} (p99 {r['p99']:.2f}), {r['gen']:.3e} gen/s, " + " ".join(f"{a} {b:.3f}" for a, b in sec.items() if b > 0.004) + (f"  BAD {bad}" if bad else ""), flush=True)
print()
for n, rs in rows.items():
    if rs:
        med = lambda key: statistics.median(r[key] for r in rs)
        print(f"{n:8} {len(rs)} runs: {med('fps'):.1f} fps ({min(r['fps'] for r in rs):.1f} to {max(r['fps'] for r in rs):.1f}), {med('late'):.1f} % late, work {med('work'):.3f} ms, {med('gen'):.3e} gen/s")
