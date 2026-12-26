"""Whether the display's refresh signal is heard, twice a second, with little part in it itself: pulse.py SECONDS"""
import ctypes, sys, time, toggle
w = toggle.adapter(); f = toggle.g.D3DKMTWaitForVerticalBlankEvent; r = ctypes.byref(w); was = None; t0 = time.time()
while time.time() - t0 < float(sys.argv[1]):
    s = [f(r) & 0xFFFFFFFF for _ in range(2)]; now = "lost" if all(x == 0x102 for x in s) else "heard" if 0 in s else str([hex(x) for x in s])
    if now != was: print(time.strftime("%H:%M:%S"), now, flush=True); was = now
    time.sleep(0.4)
print(time.strftime("%H:%M:%S"), "still", was)
