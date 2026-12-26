"""The refresh interrupt switched on and off as GHL's window does it, without GHL and without a window: does a switching-on get lost?

    python toggle.py SECONDS late|always [LATE_US]

late: waits for a refresh, lets the next one pass with nobody waiting (Windows switches the interrupt off), and waits again LATE_US after it.
always: waits for every refresh: the interrupt is never switched off."""
import ctypes, sys, time
from ctypes import wintypes
g, k = ctypes.WinDLL("gdi32"), ctypes.WinDLL("kernel32")
class LUID(ctypes.Structure): _fields_ = [("low", wintypes.DWORD), ("high", ctypes.c_long)]
class Open(ctypes.Structure): _fields_ = [("dc", wintypes.HDC), ("adapter", wintypes.UINT), ("luid", LUID), ("source", wintypes.UINT)]
class Wait(ctypes.Structure): _fields_ = [("adapter", wintypes.UINT), ("device", wintypes.UINT), ("source", wintypes.UINT)]
g.CreateDCW.restype = wintypes.HDC; g.CreateDCW.argtypes = [wintypes.LPCWSTR] * 3 + [ctypes.c_void_p]
def adapter():
    o = Open(); o.dc = g.CreateDCW("\\\\.\\DISPLAY1", None, None, None)
    assert g.D3DKMTOpenAdapterFromHdc(ctypes.byref(o)) == 0, "no adapter"
    return Wait(o.adapter, 0, o.source)
now = time.perf_counter
if __name__ == "__main__":
    secs, way, late = float(sys.argv[1]), sys.argv[2], (int(sys.argv[3]) if len(sys.argv) > 3 else 200) / 1e6
    k.SetThreadExecutionState(0x80000000 | 1 | 2)
    k.GetCurrentThread.restype = wintypes.HANDLE; k.SetThreadPriority.argtypes = [wintypes.HANDLE, ctypes.c_int]; k.SetThreadPriority(k.GetCurrentThread(), 15)
    w = adapter(); f = g.D3DKMTWaitForVerticalBlankEvent; r = ctypes.byref(w)
    for _ in range(200): f(r)
    a = now(); [f(r) for _ in range(500)]; period = (now() - a) / 500
    print(f"a refresh every {period * 1e3:.4f} ms; {way}" + (f", {late * 1e6:.0f} us late" if way == "late" else ""), flush=True)
    t0, waits, out, slow = now(), 0, None, []
    while now() - t0 < secs:
        a = now(); st = f(r); b = now(); waits += 1
        if b - a > 0.02:
            slow.append((b - a) * 1e3)
            if out is None: out = (a - t0, waits); print(f"{a - t0:7.2f} s: LOST after {waits} waits (this one ended after {(b - a) * 1e3:.1f} ms, status {st & 0xFFFFFFFF:#x})", flush=True)
            continue
        if out is not None:
            print(f"{b - t0:7.2f} s: back after {b - t0 - out[0]:.2f} s, {len(slow)} waits of {min(slow):.0f} to {max(slow):.0f} ms", flush=True); out, slow = None, []
        if way == "late":
            until = b + period + late
            while now() < until: pass
    print(f"{waits} waits in {now() - t0:.0f} s" + ("" if out is None else f"; still lost, since {now() - t0 - out[0]:.1f} s"))
