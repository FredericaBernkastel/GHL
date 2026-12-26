"""GHL's window for some seconds with every refresh waited for beside it (or not), recorded: beside.py NAME SECONDS with|without ARGS..."""
import ctypes, json, os, re, subprocess, sys, threading, time
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
import awake_windows as aw
import catch_lib as c, toggle
name, secs, way, *args = sys.argv[1:]
args = [a.replace("SQUARES", c.R + "misc/squares.rle").replace("MOVIE", c.R + "32x32 movie/32x32 movie.mc") for a in args]
if aw.last_input_ms() > 240_000: aw.nudge()
c.k.SetThreadExecutionState(0x80000000 | 1 | 2)
stop = [False]; long = []
def always():
    c.k.GetCurrentThread.restype = ctypes.c_void_p; c.k.SetThreadPriority.argtypes = [ctypes.c_void_p, ctypes.c_int]; c.k.SetThreadPriority(c.k.GetCurrentThread(), 15)
    w = toggle.adapter(); f = toggle.g.D3DKMTWaitForVerticalBlankEvent; r = ctypes.byref(w)
    while not stop[0]:
        a = time.perf_counter(); f(r); b = time.perf_counter()
        if b - a > 0.02: long.append(round((b - a) * 1e3))
if way == "with": threading.Thread(target=always, daemon=True).start()
etl = f"{c.HERE}/{name}.etl"; c.begin(etl)
p = subprocess.Popen([c.EXE, "--measure", secs, "--settle-at-most", "1", "--one", "--zoom-plan", "0:0", "--log", c.HERE + "/beside.tsv", *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui")
rows, notes = [], []
for line in p.stderr:
    line = line.decode("utf-8", "replace"); m = re.match(r"ghl-ui: second\t(\d+)\t.*?frames (\d+)\tgenerations/s ([\d.e+]+)", line)
    if m: rows.append((int(m[1]), int(m[2]), c.qpc(), True, float(m[3])))
    elif re.search(r"in front|swapchain|section", line): notes.append(line.strip())
p.wait(); stop[0] = True; c.end()
json.dump([dict(pid=p.pid, rows=rows, notes=notes, args=args, way=way)], open(f"{c.HERE}/{name}.json", "w"), indent=1)
print(f"{way}: frames " + " ".join(str(r[1]) for r in rows), "| waits over 20 ms:", long[:12])
for n in notes: print("   ", n[:330])
