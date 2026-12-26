"""What open panels cost a run in the real window, which covers the display: cost.py SECONDS ROUNDS "PANELS|PANELS|..." ARGS... ; an empty set of panels is the window as shipped. In turn, the order turned round each round."""
import re, statistics, subprocess, sys, time
sys.path[:0] = [__file__.replace('\\', '/').rsplit('/', 2)[0] + '/slow-stretches']  # (catch_lib, toggle)
import catch_lib as c, awake_windows as aw, ctypes, toggle
secs, rounds, sets, *args = sys.argv[1:]; sets = sets.split("|")
args = [a.replace("SQUARES", c.R + "misc/squares.rle").replace("MOVIE", c.R + "32x32 movie/32x32 movie.mc") for a in args]
if aw.last_input_ms() > 240_000: aw.nudge()
c.k.SetThreadExecutionState(0x80000000 | 1 | 2)
W = toggle.adapter(); lost = lambda: all(toggle.g.D3DKMTWaitForVerticalBlankEvent(ctypes.byref(W)) & 0xFFFFFFFF == 0x102 for _ in range(5))
got = {s: [] for s in sets}
for r in range(int(rounds)):
    for s in sets if r % 2 == 0 else sets[::-1]:
        t = subprocess.run([c.EXE, "--measure", secs, "--settle-at-most", "3", "--one", "--zoom-plan", "0:0", "--log", c.HERE + "/cost.tsv", *(["--panels", s] if s else []), *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui").stderr.decode("utf-8", "replace")
        extra = re.findall(r'(visrule\.(?:table|gate|share|transitions|word)[^,\n]*)', open(c.HERE + '/cost.tsv', encoding='utf-8').read().splitlines()[-1].split('visuals (session')[-1])
        x = [(int(f), float(g)) for f, g, h in re.findall(r"ghl-ui: second\t\d+\t[^\n]*?frames (\d+)\tgenerations/s ([\d.e+]+)\tholder ([^\t\n]+)", t) if h == "shared-tile kernel"]
        w = re.search(r"work median ([\d.]+) ms, p99 ([\d.]+)", open(c.HERE + "/cost.tsv", encoding="utf-8").read().splitlines()[-1]) if x else None
        if not x: print("no second of the shared-tile kernel:", t[-400:]); continue
        got[s].append((statistics.median(g for _, g in x), statistics.median(f for f, _ in x))); note = "" if "all of" in t else " NOT IN FRONT"; note += " SIGNAL LOST" if lost() else ""
        print(f"{r} {s or 'as shipped':34} {got[s][-1][0] / 1e3:7.1f}k gen/s {got[s][-1][1]:5.0f} frames/s  work {w[1] if w else '?'} ms{note}  seconds: {[round(g / 1e3) for _, g in x]}", flush=True)
        if s: print('      ' + '\n      '.join(extra), flush=True)
print()
none = statistics.median(g for g, _ in got[sets[0]])
for s in sets: g = statistics.median(a for a, _ in got[s]); print(f"{s or 'as shipped':34} {g / 1e3:7.1f}k gen/s  {100 * (g / none - 1):+5.1f} %   {statistics.median(b for _, b in got[s]):4.0f} frames/s")
