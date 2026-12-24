"""The frames as shipped, two programs in turn: ab_default.py OUT SECONDS ROUNDS NAME=EXE NAME=EXE -- PATTERN [ARGS]: frames a second, generations a second, late frames."""
import os, re, statistics, subprocess, sys
sys.path.insert(0, "research/tools")
from awake import Keeper
from front import run as _run
def front(cmd, **k):
    """The run with its window in front; said where it was not, all the while."""
    d = _run(cmd, **k)
    if d.front is None or d.behind > 0.2: print("    NOT IN FRONT:", "never" if d.front is None else f"{d.behind:.1f} s behind", flush=True)
    return d
a = sys.argv[1:]; cut = a.index("--"); out, secs, rounds, *ways = a[:cut]; pattern, *more = a[cut + 1:]
ways = [w.split("=", 1) for w in ways]; os.makedirs(out, exist_ok=True); keep = Keeper(quiet=True); keep.ensure_on(); mark = keep.mark(); got = {n: [] for n, _ in ways}
for k in range(int(rounds)):
    for n, exe in (ways if k % 2 == 0 else ways[::-1]):
        log = os.path.join(out, f"{n}-{k}")
        with open(log + ".txt", "w") as f: front([exe, pattern, "--measure", secs, "--settle-at-most", "4", "--zoom-plan", "0:0", "--one", "--size", "2560x1440", "--log", log + ".tsv", *more], stderr=f, stdout=subprocess.DEVNULL, timeout=90)
        t, line = open(log + ".txt", errors="replace").read(), open(log + ".tsv", encoding="utf-8").read()
        v = [float(g) for g in re.findall(r"ghl-ui: second\t\d+\t[^\n]*?generations/s ([\d.e+]+)", t)]
        g = lambda p: float(re.search(p, line).group(1))
        got[n].append((statistics.mean(v), g(r"fps ([\d.]+)"), g(r"over 3 ms ([\d.]+)"), g(r"p99 ([\d.]+)"), g(r"work median ([\d.]+)")))
        print(n, k, "%.4g gen/s  %.1f frames/s  over 3 ms %.2f %%  p99 %.2f ms  work %.3f ms" % got[n][-1], flush=True)
for n, _ in ways: print(n, "medians: %.4g gen/s  %.1f frames/s  over 3 ms %.2f %%  p99 %.2f ms  work %.3f ms" % tuple(statistics.median(x[i] for x in got[n]) for i in range(5)))
print("awake" if not keep.bad_since(mark) else keep.bad_since(mark))
