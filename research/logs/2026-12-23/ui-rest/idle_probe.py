"""What a paused window costs: starts the program on a pattern (it opens paused), waits, then reads the
process's processor time and each thread's cycles over a stretch, and ends the process it started.
usage: idle_probe.py EXE [--wait S] [--over S] [-- ARGS...]"""
import ctypes, subprocess, sys, time
from ctypes import wintypes as w
k = ctypes.WinDLL("kernel32", use_last_error=True)
class TE(ctypes.Structure):
    _fields_ = [("dwSize", w.DWORD), ("cntUsage", w.DWORD), ("tid", w.DWORD), ("pid", w.DWORD), ("pri", w.LONG), ("dpri", w.LONG), ("flags", w.DWORD)]
k.OpenThread.restype = w.HANDLE; k.OpenProcess.restype = w.HANDLE; k.CreateToolhelp32Snapshot.restype = w.HANDLE
for f in (k.GetThreadTimes, k.GetProcessTimes): f.argtypes = [w.HANDLE] + [ctypes.POINTER(w.FILETIME)] * 4
k.Thread32First.argtypes = k.Thread32Next.argtypes = [w.HANDLE, ctypes.POINTER(TE)]
k.CloseHandle.argtypes = [w.HANDLE]
k.QueryProcessCycleTime.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_ulonglong)]
k.QueryThreadCycleTime.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_ulonglong)]
k.GetThreadDescription.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_wchar_p)]
def ft(a): return ((a.dwHighDateTime << 32) | a.dwLowDateTime) / 1e7
def times(fn, h):
    a, b, c, d = (w.FILETIME() for _ in range(4))
    return (ft(c), ft(d)) if fn(h, a, b, c, d) else (0.0, 0.0)
def threads(pid):
    out, s, e = {}, k.CreateToolhelp32Snapshot(4, 0), TE()
    e.dwSize = ctypes.sizeof(TE); ok = k.Thread32First(s, e)
    while ok:
        if e.pid == pid:
            h = k.OpenThread(0x0840, False, e.tid)
            if h:
                n = ctypes.c_wchar_p(); k.GetThreadDescription(h, n)
                c = ctypes.c_ulonglong(); k.QueryThreadCycleTime(h, c); out[e.tid] = (n.value or "", c.value); k.CloseHandle(h)
        ok = k.Thread32Next(s, e)
    k.CloseHandle(s); return out
a = sys.argv[1:]; rest = a[a.index("--") + 1:] if "--" in a else []; a = a[:a.index("--")] if "--" in a else a
opt = lambda n, d: float(a[a.index(n) + 1]) if n in a else d
p = subprocess.Popen([a[0]] + rest, stderr=subprocess.DEVNULL)
try:
    time.sleep(opt("--wait", 6)); h = k.OpenProcess(0x1000 | 0x0400, False, p.pid)
    t0, u0, th0 = time.perf_counter(), times(k.GetProcessTimes, h), threads(p.pid)
    c0 = ctypes.c_ulonglong(); k.QueryProcessCycleTime(h, c0)
    time.sleep(opt("--over", 8))
    t1, u1, th1 = time.perf_counter(), times(k.GetProcessTimes, h), threads(p.pid)
    c1 = ctypes.c_ulonglong(); k.QueryProcessCycleTime(h, c1)
    dt = t1 - t0
    print(f"over {dt:.2f} s: user {1e3*(u1[0]-u0[0]):.1f} ms, kernel {1e3*(u1[1]-u0[1]):.1f} ms, {100*(sum(u1)-sum(u0))/dt:.2f} % of a core, {(c1.value-c0.value)/dt/1e6:.2f} M cycles a second, {len(th1)} threads")
    for i, (n, c) in sorted(th1.items(), key=lambda x: -(x[1][1] - th0.get(x[0], ("", 0))[1])):
        d = c - th0.get(i, ("", 0.0))[1]
        if d > 0: print(f"  {d/dt/1e6:9.4f} M cycles a second ({100*d/dt/3.5e9:.4f} % of a core)  {n or '(no name)'} [{i}]")
finally:
    p.terminate(); p.wait()
