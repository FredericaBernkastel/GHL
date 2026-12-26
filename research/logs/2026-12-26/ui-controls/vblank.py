"""Frames a second of one run beside the display's own refreshes a second: vblank.py EXE SECONDS ARGS... (D3DKMTWaitForVerticalBlankEvent, on a thread of its own)."""
import ctypes, re, subprocess, sys, threading, time
from ctypes import wintypes
g, k = ctypes.WinDLL("gdi32"), ctypes.WinDLL("kernel32")
class LUID(ctypes.Structure): _fields_ = [("low", wintypes.DWORD), ("high", ctypes.c_long)]
class Open(ctypes.Structure): _fields_ = [("dc", wintypes.HDC), ("adapter", wintypes.UINT), ("luid", LUID), ("source", wintypes.UINT)]
class Wait(ctypes.Structure): _fields_ = [("adapter", wintypes.UINT), ("device", wintypes.UINT), ("source", wintypes.UINT)]
g.CreateDCW.restype = wintypes.HDC; g.CreateDCW.argtypes = [wintypes.LPCWSTR] * 3 + [ctypes.c_void_p]
o = Open(); o.dc = g.CreateDCW("\\\\.\\DISPLAY1", None, None, None)
assert g.D3DKMTOpenAdapterFromHdc(ctypes.byref(o)) == 0, "no adapter"
k.SetThreadExecutionState(0x80000000 | 1 | 2)
exe, secs, *args = sys.argv[1:]
R = "C:/git/rust/hutton32-gpu/research/hutton32-computer/"
args = [a.replace("SQUARES", R + "misc/squares.rle").replace("MOVIE", R + "32x32 movie/32x32 movie.mc") for a in args]
count, stop = [0], [False]
def refreshes():
    w = Wait(o.adapter, 0, o.source)
    while not stop[0]:
        if g.D3DKMTWaitForVerticalBlankEvent(ctypes.byref(w)) == 0: count[0] += 1
        else: time.sleep(0.01)
def rate(s=1.0): a, t = count[0], time.perf_counter(); time.sleep(s); return (count[0] - a) / (time.perf_counter() - t)
threading.Thread(target=refreshes, daemon=True).start()
print(f"before the run: {rate():.0f} refreshes/s")
p = subprocess.Popen([exe, "--measure", secs, "--settle-at-most", "1", "--one", "--zoom-plan", "0:0", *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui")
rows, last = [], (count[0], time.perf_counter())
for line in p.stderr:
    line = line.decode("utf-8", "replace")
    m = re.match(r"ghl-ui: second\t(\d+)\t.*?frames (\d+)\t", line)
    if m:
        now = (count[0], time.perf_counter()); rows.append((int(m[1]), int(m[2]), (now[0] - last[0]) / max(1e-3, now[1] - last[1]))); last = now
    elif "in front" in line: print(line.strip())
stop[0] = True
print("second: frames/refreshes"); print("  ".join(f"{s}: {f}/{v:.0f}" for s, f, v in rows))
