"""Resize stress of the real window: the program opens a pattern (the 32x32 movie by default), plays
it as fast as the frames allow, and its window is dragged between two sizes, a step every 16 ms,
for 25 seconds. It passes when the program is still running at the end and never said its GPU
device was lost. A run moves the window on the display and types two keys into it (Space, then
\\), so nothing else should have the focus meanwhile; the person's settings are left as they were
(the program is ended, not closed, so it saves nothing).

    python ui/tools/resize_stress.py EXE [--pattern FILE] [--runs N] [--out DIR]

Written for the crash of 2026-12-18: on Vulkan a configuration of the surface waits for the whole
device to be idle, and the engines submitted to it meanwhile (ui/src/platform.rs, configure_alone).
"""
import argparse
import ctypes
import ctypes.wintypes as wt
import os
import re
import subprocess
import sys
import threading
import time

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(REPO, "research", "tools"))
from awake import Keeper  # noqa: E402

MOVIE = "D:/Program Files/golly-3.2-win/Patterns/Hutton32/32x32 movie/32x32 movie.mc"
STEP = 0.016
RESIZE = 25.0

user32 = ctypes.windll.user32
EnumProc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def window_of(pid):
    """The program's own window: titled GHL (winit's event target is visible too, 16 by 16)."""
    found = []

    def cb(h, _):
        p = wt.DWORD()
        user32.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and user32.IsWindowVisible(h):
            t = ctypes.create_unicode_buffer(64)
            user32.GetWindowTextW(h, t, 64)
            if t.value == "GHL":
                found.append(h)
        return True

    user32.EnumWindows(EnumProc(cb), 0)
    return found[0] if found else None


def key(vk, scan):
    user32.keybd_event(vk, scan, 0, 0)
    time.sleep(0.05)
    user32.keybd_event(vk, scan, 2, 0)


def run(exe, pattern, log):
    t0 = time.time()
    p = subprocess.Popen([exe, pattern, "--size", "1600x900"], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace")
    lines = []
    pump = threading.Thread(target=lambda: lines.extend(f"{time.time() - t0:7.2f} {l.rstrip()}" for l in p.stderr), daemon=True)
    pump.start()
    h = None
    while h is None and time.time() - t0 < 20 and p.poll() is None:
        time.sleep(0.1)
        h = window_of(p.pid)
    if h is None:
        p.kill()
        return False, "no window", lines
    time.sleep(7.0)
    if user32.IsZoomed(h):
        user32.ShowWindow(h, 9)  # SW_RESTORE: a maximized window takes no size
        time.sleep(0.5)
    user32.SetForegroundWindow(h)
    time.sleep(0.3)
    key(0x20, 0x39)  # Space: play
    time.sleep(0.3)
    key(0xDC, 0x2B)  # \: as fast as the frames allow
    time.sleep(4.0)
    n, w, dw, sizes, r = 0, 1600, -8, set(), wt.RECT()
    t1 = time.time()
    while p.poll() is None and time.time() - t1 < RESIZE:
        w += dw
        if w <= 1000 or w >= 1600:
            dw = -dw
        user32.SetWindowPos(h, 0, 0, 0, w, w * 9 // 16, 0x0002 | 0x0004 | 0x0010)
        if user32.GetClientRect(h, ctypes.byref(r)):
            sizes.add((r.right, r.bottom))
        n += 1
        time.sleep(STEP)
    time.sleep(3.0)
    alive = p.poll() is None
    if alive:
        p.kill()
    code = p.wait(timeout=60) & 0xFFFFFFFF
    pump.join(timeout=5)
    text = "\n".join(lines)
    with open(log, "w", encoding="utf-8") as f:
        f.write(text + "\n")
    lost = "device was lost" in text
    tries = [int(t) for t in re.findall(r"took its configuration at try (\d+)", text)]
    what = f"{n} resizes ({len(sizes)} sizes), {len(tries)} configurations retried (most {max(tries, default=1)} tries)"
    what += ", device lost" if lost else ""
    what += "" if alive else f", ended with {code:#x}"
    return alive and not lost and len(sizes) > 1, what, lines


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("exe")
    ap.add_argument("--pattern", default=MOVIE)
    ap.add_argument("--runs", type=int, default=1)
    ap.add_argument("--out", default=os.path.join(os.environ.get("TEMP", "."), "resize_stress"))
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    keeper = Keeper(log=os.path.join(a.out, "awake.tsv"))
    ok = True
    try:
        for i in range(a.runs):
            keeper.ensure_on()
            passed, what, _ = run(a.exe, a.pattern, os.path.join(a.out, f"run-{i}.log"))
            ok &= passed
            print(f"run {i}: {'pass' if passed else 'FAIL'}: {what}", flush=True)
    finally:
        keeper.close()
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
