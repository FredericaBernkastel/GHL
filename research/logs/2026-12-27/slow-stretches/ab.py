"""GHL's window fullscreen, versions in turn, the frames of each second: ab.py OUT.json SECONDS "NAME=EXE NAME=EXE ..." ROUNDS ARGS... ; the refresh signal counts as lost in a second of fewer than 100 frames."""
import json, os, re, statistics, subprocess, sys, time
import catch_lib as c
import awake_windows as aw
import ctypes, toggle
out, secs, ways, rounds, *args = sys.argv[1:]; ways = [w.split("=", 1) for w in ways.split()]
args = [a.replace("SQUARES", c.R + "misc/squares.rle").replace("MOVIE", c.R + "32x32 movie/32x32 movie.mc") for a in args]
if aw.last_input_ms() > 240_000: aw.nudge()
c.k.SetThreadExecutionState(0x80000000 | 1 | 2)
W = toggle.adapter(); WAIT = toggle.g.D3DKMTWaitForVerticalBlankEvent
def lost():
    """The refresh signal is lost now: of six waits in a row none heard it."""
    return all(WAIT(ctypes.byref(W)) & 0xFFFFFFFF == 0x102 for _ in range(6))
def heal():
    subprocess.run([sys.executable, c.HERE + "/power.py"], stdout=subprocess.DEVNULL); time.sleep(2); return not lost()
rows = json.load(open(out)) if os.path.exists(out) else []
for r in range(int(rounds)):
    for name, exe in ways if r % 2 == 0 else ways[::-1]:
        before = "lost before, " + ("healed" if heal() else "NOT HEALED") if lost() else "there before"
        log = f"{c.HERE}/ab.tsv"
        p = subprocess.run([exe, "--measure", secs, "--settle-at-most", "1", "--one", "--zoom-plan", "0:0", "--log", log, *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui")
        t = p.stderr.decode("utf-8", "replace")
        s = [(int(f), float(g), h) for f, g, h in re.findall(r"ghl-ui: second\t\d+\t[^\n]*?frames (\d+)\tgenerations/s ([\d.e+]+)\tholder ([^\t\n]+)", t)]
        after = "lost after" if lost() else "there after"; gone = sum(f < 100 for f, *_ in s); good = [x for x in s if x[0] >= 100 and x[2] == "shared-tile kernel"] or s
        said = re.findall(r"ghl-ui: (?:the display's refresh signal[^\n]*|in front[^\n]*)", t); sec = re.search(r"sections[^\n]*", t)
        rows.append(dict(way=name, round=r, seconds=[f for f, *_ in s], rates=[g for _, g, _ in s], lost=gone, before=before, after=after, said=said, sections=sec and sec[0], args=args)); json.dump(rows, open(out, "w"), indent=1)
        print(f"{name:5} {r}: {gone:2} s without the signal ({before}, {after}); else {statistics.fmean(f for f, *_ in good):.0f} frames/s, {statistics.fmean(g for _, g, _ in good):.4g} gen/s; {'; '.join(x[8:] for x in said)}", flush=True)
