"""The same as `--rates` by separate runs: caps3.py OUT EXE SECONDS ROUNDS RATE[,RATE...] PATTERN [ARGS...]: a maximized window, a cell a pixel; the
generations a second between the first second and the last of the measured stretch, against the first rate, and the frames a second."""
import os, re, statistics, subprocess, sys
sys.path.insert(0, "research/tools")
from awake import Keeper
from front import run as _run
def front(cmd, **k):
    """The run with its window in front; said where it was not, all the while."""
    d = _run(cmd, **k)
    if d.front is None or d.behind > 0.2: print("    NOT IN FRONT:", "never" if d.front is None else f"{d.behind:.1f} s behind", flush=True)
    return d
out, exe, secs, rounds, rates, pattern, *more = sys.argv[1:]
secs, rounds, rates = float(secs), int(rounds), rates.split(",")
os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True); keep.ensure_on(); mark = keep.mark(); got = {r: [] for r in rates}
for k in range(rounds):
    for r in (rates if k % 2 == 0 else rates[::-1]):
        log = os.path.join(out, f"{r}-{k}")
        cmd = [exe, pattern, "--measure", str(secs), "--settle-at-most", "3", "--zoom-plan", "0:0", "--one", "--log", log + ".tsv"] + ([] if r == "display" else ["--frames", r]) + more
        with open(log + ".txt", "w", encoding="utf-8") as f: front(cmd, stderr=f, stdout=subprocess.DEVNULL, timeout=secs + 60)
        t = open(log + ".txt", encoding="utf-8", errors="replace").read()
        rows = [(int(n), float(g)) for n, g in re.findall(r"ghl-ui: second\t\d+\t[^\t]*\tframes (\d+)\tgenerations/s ([\d.e+]+)", t)]
        rows = rows[1:]  # (the plan's own step at the start counts as a hand on the view, which has every refresh for a moment)
        if len(rows) < 2: print(r, k, "no seconds"); continue
        got[r].append((statistics.mean(x[1] for x in rows), statistics.mean(x[0] for x in rows)))
base = statistics.median(x[0] for x in got[rates[0]])
for r in rates:
    s, f = statistics.median(x[0] for x in got[r]), statistics.median(x[1] for x in got[r])
    print(f"{r:>8}  {f:7.1f} frames/s  {s:10.4g} generations/s  {s / base:6.4f}   " + " ".join(f"{x[0]:.4g}" for x in got[r]), flush=True)
print("awake" if not keep.bad_since(mark) else keep.bad_since(mark))
