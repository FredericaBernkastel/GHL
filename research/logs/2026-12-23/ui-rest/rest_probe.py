"""What a paused window left alone costs, by thread: `rest_probe.py EXE HAND [HAND...]`, each HAND the steps of `ghl-ui --hand`
('' for none; a leading `@ARGS|` adds the program's own arguments, a leading `!min|` minimizes the window as it is left alone).
A program without --rest (before 2026-12-23): `--old`, which opens it, waits six seconds and looks for eight."""
import ctypes, io, os, subprocess, sys, time
src = io.open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "idle_probe.py"), encoding="utf-8").read().split("a = sys.argv[1:]")[0]
exec(src)
u32 = ctypes.WinDLL("user32")
nt, ps = ctypes.WinDLL("ntdll"), ctypes.WinDLL("psapi")
ps.EnumProcessModulesEx.argtypes = [w.HANDLE, ctypes.POINTER(w.HMODULE), w.DWORD, ctypes.POINTER(w.DWORD), w.DWORD]
ps.GetModuleBaseNameW.argtypes = [w.HANDLE, w.HMODULE, w.LPWSTR, w.DWORD]
class MI(ctypes.Structure): _fields_ = [("base", ctypes.c_void_p), ("size", w.DWORD), ("entry", ctypes.c_void_p)]
ps.GetModuleInformation.argtypes = [w.HANDLE, w.HMODULE, ctypes.POINTER(MI), w.DWORD]
nt.NtQueryInformationThread.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.ULONG, ctypes.c_void_p]
def modules(pid):
    h = k.OpenProcess(0x0410, False, pid); a = (w.HMODULE * 1024)(); n = w.DWORD(); out = []
    if ps.EnumProcessModulesEx(h, a, ctypes.sizeof(a), n, 3):
        for m in a[:n.value // 8]:
            i = MI(); b = ctypes.create_unicode_buffer(260); ps.GetModuleInformation(h, m, i, ctypes.sizeof(i)); ps.GetModuleBaseNameW(h, m, b, 260)
            out.append((i.base or 0, i.size, b.value))
    k.CloseHandle(h); return out
def start_of(tid, mods):
    h = k.OpenThread(0x0040, False, tid)
    if not h: return "?"
    a = ctypes.c_void_p(); nt.NtQueryInformationThread(h, 9, ctypes.byref(a), 8, None); k.CloseHandle(h); a = a.value or 0
    return next((f"{n}+{a - b:#x}" for b, z, n in mods if b <= a < b + z), hex(a))
def window_of(pid):
    found = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
    def each(h, _):
        p = w.DWORD(); u32.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and u32.IsWindowVisible(h): found.append(h)
        return True
    u32.EnumWindows(each, 0); return found
def snap(pid):
    h = k.OpenProcess(0x1000 | 0x0400, False, pid); c = ctypes.c_ulonglong(); k.QueryProcessCycleTime(h, c); k.CloseHandle(h)
    return time.perf_counter(), c.value, threads(pid)
args = sys.argv[1:]; old = "--old" in args; args = [a for a in args if a != "--old"]
exe, hands = args[0], args[1:] or [""]
for hand in hands:
    extra, mini = [], False
    if hand.startswith("!min|"): mini, hand = True, hand[5:]
    if hand.startswith("@"): e, hand = hand[1:].split("|", 1); extra = e.split()
    cmd = [exe, "--size", "900x600"] + extra + ([] if old else ["--rest", "8", "--hand", hand])
    p = subprocess.Popen(cmd, stderr=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True, encoding="utf-8", errors="replace")
    try:
        said = ""
        if old:
            time.sleep(6)
            if mini: [u32.ShowWindow(h, 6) for h in window_of(p.pid)]; time.sleep(3)
            a = snap(p.pid); time.sleep(8); b = snap(p.pid); mods = modules(p.pid); starts = {i: start_of(i, mods) for i in b[2]}
        else:
            a = b = None
            for l in p.stderr:
                if "left alone" in l:
                    if mini: [u32.ShowWindow(h, 6) for h in window_of(p.pid)]; time.sleep(2.5)
                    a = snap(p.pid)
                elif "rested" in l: b = snap(p.pid); mods = modules(p.pid); starts = {i: start_of(i, mods) for i in b[2]}; said = l.strip().replace("\t", " "); break
                elif l.strip():
                    said_lines = globals().setdefault("LINES", [0]); said_lines[0] += 1
                    if said_lines[0] % 400 < 14: print("   |", l.rstrip()[:260])
        dt = b[0] - a[0]; total = (b[1] - a[1]) / dt / 1e6
        print(f"== {('minimized, ' if mini else '') + (' '.join(extra) + ' ' if extra else '') + (hand or 'just opened')}: {total:.3f} M cycles a second in all over {dt:.1f} s; {said}")
        rows = sorted(((c - a[2].get(i, ('', 0))[1], n, i) for i, (n, c) in b[2].items()), reverse=True)
        for d, n, i in rows[:9]:
            if d > 0: print(f"   {d / dt / 1e6:9.4f} M  {n or '(no name)'} [{i}] begun in {starts.get(i, '?')}")
    finally:
        try: p.wait(3 if not old else 0.1)
        except subprocess.TimeoutExpired: p.terminate(); p.wait()
