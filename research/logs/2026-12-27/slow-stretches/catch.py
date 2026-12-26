"""GHL's window run again and again, with Windows' graphics events kept in a ring, till a slow stretch is caught.

    python catch.py OUT RUNS SECONDS [--keep-first] [--all] [KEY=VALUE ...] -- ARGS OF GHL-UI...

OUT.etl holds the last ~200 MB of events: 3 s of the stretch and what came before it. OUT.json: the frames of each second of every
run, and each change of what the driver says of the display. KEY=VALUE: set in the program's environment."""
import ctypes, json, os, re, subprocess, sys, threading, time
from ctypes import wintypes
HERE = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/")
sys.path[:0] = [HERE, "C:/git/rust/hutton32-gpu/research/tools"]
import awake_windows as aw
import nv, hdr
k = ctypes.WinDLL("kernel32"); u = ctypes.WinDLL("user32")
u.GetForegroundWindow.restype = wintypes.HWND
EXE = "C:/git/rust/hutton32-gpu/ui/target/release/ghl-ui.exe"
R = "C:/git/rust/hutton32-gpu/research/hutton32-computer/"
NAME = "ghl_slow"
def qpc():
    a = ctypes.c_int64(); k.QueryPerformanceCounter(ctypes.byref(a)); return a.value
def logman(*a): return subprocess.run(["logman", *a, "-ets"], capture_output=True, text=True, errors="replace")
def begin(path):
    logman("stop", NAME)
    r = logman("create", "trace", NAME, "-pf", HERE + "/providers.txt", "-o", path, "-f", "bincirc", "-max", "300", "-bs", "1024", "-nb", "64", "256", "-ow")
    assert r.returncode == 0, r.stdout + r.stderr
def end(): return logman("stop", NAME).returncode == 0
def in_front(pid):
    p = wintypes.DWORD(); u.GetWindowThreadProcessId(u.GetForegroundWindow(), ctypes.byref(p)); return p.value == pid
argv = sys.argv[1:]; cut = argv.index("--") if "--" in argv else len(argv)
mine, args = argv[:cut], argv[cut + 1:]
out, runs, secs = mine[0], int(mine[1]), mine[2]; flags = {a for a in mine[3:] if a.startswith("--")}
env = dict(os.environ, **dict(a.split("=", 1) for a in mine[3:] if "=" in a))
args = [a.replace("SQUARES", R + "misc/squares.rle").replace("MOVIE", R + "32x32 movie/32x32 movie.mc") for a in args]
if aw.last_input_ms() > 240_000: aw.nudge()
k.SetThreadExecutionState(0x80000000 | 1 | 2)
disp = nv.display(); record = []
for i in range(runs):
    etl = f"{HERE}/{out}.etl"; caught = False; seen, stop, rows, notes = [], [False], [], []
    def watch():
        was = None
        while not stop[0]:
            s = nv.sync(disp); now = dict(hdr=nv_hdr(), vrr=nv.vrr(disp)["in_vrr_mode"], ghl=hdr.source(disp, p.pid), desktop=hdr.source(disp, 0), windows=[(o["hdr"], o["paper_white"]) for o in hdr.windows()])
            if now != was: seen.append((qpc(), now)); was = now
            time.sleep(0.25)
    def nv_hdr():
        h = hdr.nvhdr(disp); return h if isinstance(h, str) else {x: h[x] for x in ("mode", "max_nits", "max_cll", "max_fall")}
    begin(etl)
    p = subprocess.Popen([EXE, "--measure", secs, "--settle-at-most", "1", "--one", "--zoom-plan", "0:0", *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui", env=env)
    threading.Thread(target=watch, daemon=True).start(); slow = back = 0; tracing = True
    for line in p.stderr:
        line = line.decode("utf-8", "replace")
        m = re.match(r"ghl-ui: second\t(\d+)\t.*?frames (\d+)\t", line)
        if m:
            f = int(m[2]); rows.append((int(m[1]), f, qpc(), in_front(p.pid))); slow = slow + 1 if f < 100 else 0
            caught = caught or slow == 3; back = back + 1 if caught and f >= 300 else 0
            if tracing and back == 1: end(); tracing = False
        elif re.search(r"in front|swapchain|section|present", line): notes.append(line.strip())
    p.wait(); stop[0] = True
    if tracing: end()
    print(f"run {i}: {'CAUGHT' if caught else 'none'}; frames " + " ".join(str(f) for _, f, *_ in rows) + ("" if all(r[3] for r in rows) else "; NOT IN FRONT at " + ",".join(str(r[0]) for r in rows if not r[3])), flush=True)
    for q, now in seen: print("   driver:", json.dumps(now), flush=True)
    record.append(dict(run=i, caught=caught, pid=p.pid, rows=rows, seen=seen, notes=notes, args=args))
    json.dump(record, open(f"{HERE}/{out}.json", "w"), indent=1)
    if i == 0 and "--keep-first" in flags:
        q = f"{HERE}/{out}-first.etl"; os.path.exists(q) and os.remove(q); os.replace(etl, q)
    if caught and "--all" not in flags: break
for n in record[-1]["notes"]: print("  ", n[:300])
