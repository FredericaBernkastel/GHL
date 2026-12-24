"""When the movie's run reaches the end of the count, by program: python rate_leap.py OUTDIR SECONDS NAME=EXE[|OWN ARGS] ... [-- COMMON]
A run is `--bench SECONDS`; printed: the seconds at which the generations run passed 2^20, 2^21, 2^24, 2^32, 2^62, and the generations each ten seconds."""
import os, re, subprocess, sys, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper
a = sys.argv[1:]
common = a[a.index("--") + 1:] if "--" in a else []
a = a[:a.index("--")] if "--" in a else a
out, secs, progs = a[0], a[1], [x.split("=", 1) for x in a[2:]]
MOVIE = "C:/git/rust/hutton32-gpu/research/hutton32-computer/32x32 movie/32x32 movie.mc"
os.makedirs(out, exist_ok=True)
keep = Keeper(quiet=True)
try:
    for n, e in progs:
        exe, _, own = e.partition("|"); own = own.split(); env = dict(os.environ)
        for t in [t for t in own if t.startswith("env:")]:
            k, _, v = t[4:].partition("="); env[k] = v
        own = [t for t in own if not t.startswith("env:")]
        tag = n
        i = 0
        while os.path.exists(f"{out}/{tag}.txt"): i += 1; tag = f"{n}-{i}"
        keep.ensure_on(); time.sleep(1)
        cmd = [exe, MOVIE, "--bench", secs, "--size", "2560x1440", "--one", "--log", f"{out}/{tag}.tsv"] + own + common
        p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", env=env, timeout=float(secs) + 60)
        s = " ".join(cmd) + "\n" + p.stdout + p.stderr
        open(f"{out}/{tag}.txt", "w", encoding="utf-8").write(s)
        m = {int(x[0]): float(x[1]) for x in re.findall(r"bench-milestone\t(\d+)\t([0-9.]+)", s)}
        sec = [(float(x[0]), int(x[1]), x[2]) for x in re.findall(r"bench-second\t([0-9.]+)\t(\d+)\t\d+\t[0-9.]+\t[0-9.]+\t([^\t]+)", s)]
        held = {}
        for i in range(1, len(sec)): held[sec[i][2]] = held.get(sec[i][2], 0) + 1
        end = re.search(r"bench-end\t([0-9.]+)\t(\d+)\t(\w+)", s)
        at = lambda k: f"{m[k]:.1f}" if k in m else "-"
        tens = " ".join(f"{g / 1e3:.0f}k" if g < 1e9 else f"{g:.1e}" for t, g, _ in sec if abs(t % 10) < 1.0 or t % 10 > 9.99)
        print(f"{tag:10} 2^20 {at(20)} 2^21 {at(21)} 2^22 {at(22)} 2^24 {at(24)} 2^32 {at(32)} 2^62 {at(62)} s; end {end.groups() if end else None}; held (s) {held}; every ten seconds {tens}", flush=True)
finally:
    keep.close()
