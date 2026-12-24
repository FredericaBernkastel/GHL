"""loadlog.py OUT CMD...: runs CMD and writes, twice a second, how busy the processors are and which programs took most of them."""
import ctypes, subprocess, sys, threading, time
from ctypes import wintypes
k = ctypes.WinDLL("kernel32"); n = ctypes.WinDLL("ntdll")
class FT(ctypes.Structure): _fields_ = [("l", wintypes.DWORD), ("h", wintypes.DWORD)]
v = lambda f: (f.h << 32 | f.l) / 1e7
def cpu():
    a, b, c = FT(), FT(), FT(); k.GetSystemTimes(ctypes.byref(a), ctypes.byref(b), ctypes.byref(c)); return v(a), v(b) + v(c)
class PE(ctypes.Structure): _fields_ = [("dwSize", wintypes.DWORD), ("cnt", wintypes.DWORD), ("pid", wintypes.DWORD), ("heap", ctypes.c_size_t), ("mod", wintypes.DWORD), ("thr", wintypes.DWORD), ("ppid", wintypes.DWORD), ("pri", ctypes.c_long), ("fl", wintypes.DWORD), ("exe", ctypes.c_wchar * 260)]
k.CreateToolhelp32Snapshot.restype = wintypes.HANDLE; k.OpenProcess.restype = wintypes.HANDLE; k.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
k.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(FT)] * 4; k.CloseHandle.argtypes = [wintypes.HANDLE]
k.Process32FirstW.argtypes = k.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(PE)]
def procs():
    s = k.CreateToolhelp32Snapshot(2, 0); e = PE(); e.dwSize = ctypes.sizeof(PE); out = {}; ok = k.Process32FirstW(s, ctypes.byref(e))
    while ok:
        h = k.OpenProcess(0x1000, False, e.pid)
        if h:
            a, b, c, d = FT(), FT(), FT(), FT()
            if k.GetProcessTimes(h, a, b, c, d): out[e.pid] = (e.exe, v(c) + v(d))
            k.CloseHandle(h)
        ok = k.Process32NextW(s, ctypes.byref(e))
    k.CloseHandle(s); return out
out, *cmd = sys.argv[1:]; done = threading.Event()
def log():
    f = open(out, "w", encoding="utf-8"); t0 = time.time(); c0, p0 = cpu(), procs()
    while not done.wait(0.5):
        c1, p1 = cpu(), procs(); idle, all_ = c1[0] - c0[0], c1[1] - c0[1]
        top = sorted(((x[1] - p0.get(pid, (0, x[1]))[1], x[0]) for pid, x in p1.items()), reverse=True)[:5]
        f.write(f"{time.time() - t0:.1f}\tbusy {100 * (1 - idle / max(all_, 1e-9)):.0f} %\t" + "  ".join(f"{e} {100 * s / max(all_, 1e-9):.0f}" for s, e in top if s > 0.02 * max(all_, 1e-9)) + "\n"); f.flush(); c0, p0 = c1, p1
t = threading.Thread(target=log); t.start()
try: r = subprocess.run(cmd).returncode
finally: done.set(); t.join()
sys.exit(r)
