"""Frames a second of one run, beside what lies above its window and whether the pointer shows: above.py EXE SECONDS ARGS..."""
import ctypes, re, subprocess, sys, threading, time
from ctypes import wintypes
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
import awake_windows as aw
u, k, d = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32"), ctypes.WinDLL("dwmapi")
H, D = wintypes.HWND, wintypes.DWORD
for f, a in {"GetClassNameW": [H, wintypes.LPWSTR, ctypes.c_int], "IsWindowVisible": [H], "GetWindowRect": [H, ctypes.POINTER(wintypes.RECT)],
             "GetWindowThreadProcessId": [H, ctypes.POINTER(D)], "GetWindowLongW": [H, ctypes.c_int]}.items(): getattr(u, f).argtypes = a
d.DwmGetWindowAttribute.argtypes = [H, D, ctypes.c_void_p, D]
u.GetForegroundWindow.restype = H
ENUM = ctypes.WINFUNCTYPE(wintypes.BOOL, H, wintypes.LPARAM)
k.SetThreadExecutionState(0x80000000 | 1 | 2)
class CI(ctypes.Structure): _fields_ = [("n", D), ("flags", D), ("h", wintypes.HANDLE), ("x", ctypes.c_long), ("y", ctypes.c_long)]
def pointer():
    c = CI(); c.n = ctypes.sizeof(c); u.GetCursorInfo(ctypes.byref(c)); return c.flags & 1
names = {}
def program(pid):
    if pid not in names:
        t = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/FO", "CSV", "/NH"], capture_output=True, text=True, errors="replace", creationflags=0x08000000).stdout
        names[pid] = t.split(",")[0].strip('"\r\n ')
    return names[pid]
def above(pid):
    out, found = [], [False]
    def each(h, _):
        p = D(); u.GetWindowThreadProcessId(h, ctypes.byref(p)); c = ctypes.create_unicode_buffer(99); u.GetClassNameW(h, c, 99)
        if p.value == pid and c.value == "Window Class": found[0] = True; return False
        if u.IsWindowVisible(h):
            cloaked = D(); d.DwmGetWindowAttribute(h, 14, ctypes.byref(cloaked), 4); r = wintypes.RECT(); u.GetWindowRect(h, ctypes.byref(r))
            if not cloaked.value and r.right > r.left and r.bottom > r.top: out.append((p.value, c.value, (r.left, r.top, r.right, r.bottom)))
        return True
    u.EnumWindows(ENUM(each), 0)
    return out if found[0] else [(0, "GHL's window not found", ())]
exe, secs, *args = sys.argv[1:]
R = "C:/git/rust/hutton32-gpu/research/hutton32-computer/"
args = [a.replace("SQUARES", R + "misc/squares.rle") for a in args]
p = subprocess.Popen([exe, "--measure", secs, "--settle-at-most", "1", "--one", "--zoom-plan", "0:0", *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, cwd="C:/git/rust/hutton32-gpu/ui")
rows = []
for line in p.stderr:
    line = line.decode("utf-8", "replace")
    m = re.match(r"ghl-ui: second\t(\d+)\t.*?frames (\d+)\t", line)
    if m: rows.append((int(m[1]), int(m[2]), aw.last_input_ms() / 1000, pointer(), tuple(above(p.pid))))
    elif "in front" in line: print(line.strip())
was = None
for s, f, i, ptr, w in rows:
    now = (f < 100, ptr, w)
    if now != was: print(f"from second {s:2}: {f:3} frames, last input {i:3.0f} s ago, pointer {'shown' if ptr else 'hidden'}, above: " + ("; ".join(f"{program(q)} '{c}' {r}" for q, c, r in w) or "nothing"))
    was = now
print("frames:", " ".join(str(f) for _, f, *_ in rows))
