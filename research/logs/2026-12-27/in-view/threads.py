"""Processor time of each named thread of GHL's window over some seconds: threads.py SECONDS "PANELS|PANELS" ARGS..."""
import ctypes, re, subprocess, sys, threading, time
from ctypes import wintypes as w
sys.path[:0] = [__file__.replace('\\', '/').rsplit('/', 2)[0] + '/slow-stretches']  # (catch_lib)
import catch_lib as c, awake_windows as aw
k = ctypes.WinDLL("kernel32"); k.OpenThread.restype = w.HANDLE; k.OpenThread.argtypes = [w.DWORD, w.BOOL, w.DWORD]; k.GetThreadTimes.argtypes = [w.HANDLE] + [ctypes.c_void_p] * 4; k.GetThreadDescription.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_wchar_p)]; k.CloseHandle.argtypes = [w.HANDLE]
k.CreateToolhelp32Snapshot.restype = w.HANDLE
class TE(ctypes.Structure): _fields_ = [("n", w.DWORD), ("u", w.DWORD), ("tid", w.DWORD), ("pid", w.DWORD), ("base", ctypes.c_long), ("d", ctypes.c_long), ("f", w.DWORD)]
def snap(pid):
    s = k.CreateToolhelp32Snapshot(4, 0); e = TE(); e.n = ctypes.sizeof(TE); out = {}; ok = k.Thread32First(s, ctypes.byref(e))
    while ok:
        if e.pid == pid:
            h = k.OpenThread(0x0840, False, e.tid)
            if h:
                t = [w.FILETIME() for _ in range(4)]; k.GetThreadTimes(h, *map(ctypes.byref, t)); name = ctypes.c_wchar_p(); k.GetThreadDescription(h, ctypes.byref(name))
                out[e.tid] = (name.value or "?", sum((x.dwHighDateTime << 32 | x.dwLowDateTime) for x in t[2:]) / 1e7); k.CloseHandle(h)
        ok = k.Thread32Next(s, ctypes.byref(e))
    k.CloseHandle(s); return out
secs, sets, *args = sys.argv[1:]; args = [a.replace("SQUARES", c.R + "misc/squares.rle").replace("MOVIE", c.R + "32x32 movie/32x32 movie.mc") for a in args]
if aw.last_input_ms() > 240_000: aw.nudge()
k.SetThreadExecutionState(0x80000000 | 1 | 2)
for s in sets.split("|"):
    p = subprocess.Popen([c.EXE, "--measure", str(float(secs) + 2), "--settle-at-most", "3", "--one", "--zoom-plan", "0:0", "--log", c.HERE + "/cost.tsv", *(["--panels", s] if s else []), *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui")
    rows = []
    def read():
        for line in p.stderr:
            m = re.search(rb"second\t(\d+)\t.*?generations/s ([\d.e+]+)", line)
            if m: rows.append(float(m[2]))
    t = threading.Thread(target=read); t.start(); time.sleep(6.5); a, t0 = snap(p.pid), time.time(); time.sleep(float(secs) - 1); b, span = snap(p.pid), time.time() - t0; p.wait(); t.join()
    use = {}
    for tid, (n, x) in b.items(): use[n] = use.get(n, 0) + (x - a.get(tid, (n, 0))[1])
    print(f"== {s or 'as shipped'}: {sorted(rows)[len(rows) // 2] / 1e3:.0f}k gen/s; all {100 * sum(use.values()) / span / 4:.0f} % of the processor")
    print("   " + ", ".join(f"{n} {100 * x / span:.0f} %" for n, x in sorted(use.items(), key=lambda z: -z[1])[:10] if x / span > 0.004))
