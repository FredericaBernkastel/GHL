"""Who is starved while the program starts beside a busy machine: ready.py EXE PATTERN RUNS [BUSY]. Every 0.2 s for nine seconds the state of every thread of the
system (NtQuerySystemInformation); listed are those that stood ready to run, without having run in between, for a second or more. The probe itself runs at high priority."""
import collections, ctypes, os, re, struct, subprocess, sys, time
from ctypes import wintypes as w
nt, k, ps = ctypes.WinDLL("ntdll"), ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("psapi")
k.GetCurrentProcess.restype = w.HANDLE; k.SetPriorityClass.argtypes = [w.HANDLE, w.DWORD]; k.SetPriorityClass(k.GetCurrentProcess(), 0x80)
k.OpenThread.restype = w.HANDLE; k.OpenThread.argtypes = [w.DWORD, w.BOOL, w.DWORD]; k.OpenProcess.restype = w.HANDLE; k.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]; k.CloseHandle.argtypes = [w.HANDLE]
nt.NtQueryInformationThread.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.ULONG, ctypes.c_void_p]
ps.EnumProcessModules.argtypes = [w.HANDLE, ctypes.c_void_p, w.DWORD, ctypes.c_void_p]; ps.GetModuleBaseNameW.argtypes = [w.HANDLE, w.HMODULE, w.LPWSTR, w.DWORD]; ps.GetModuleInformation.argtypes = [w.HANDLE, w.HMODULE, ctypes.c_void_p, w.DWORD]
BUF = ctypes.create_string_buffer(8 << 20)
def snap():
    n = w.ULONG(0)
    if nt.NtQuerySystemInformation(5, BUF, len(BUF), ctypes.byref(n)): return {}
    b = BUF.raw[:n.value]; at, out, base = 0, {}, ctypes.addressof(BUF)
    while True:
        nxt, cnt = struct.unpack_from("<II", b, at); ln, = struct.unpack_from("<H", b, at + 56); ptr, = struct.unpack_from("<Q", b, at + 64); pid, = struct.unpack_from("<Q", b, at + 80)
        name = b[ptr - base:ptr - base + ln].decode("utf-16-le", "replace") if ptr else "Idle"
        for i in range(cnt):
            t = at + 256 + 80 * i; kt, ut = struct.unpack_from("<QQ", b, t); tid, = struct.unpack_from("<Q", b, t + 48); pri, bp, cs, st, wr = struct.unpack_from("<iiIII", b, t + 56)
            out[(pid, tid)] = (name, pri, bp, cs, st, wr, kt + ut)
        if not nxt: return out
        at += nxt
def about(pid, tid):
    said = ""
    h = k.OpenThread(0x0800 | 0x0040, False, tid)
    if h:
        p = w.LPWSTR()
        if k.GetThreadDescription(h, ctypes.byref(p)) >= 0 and p.value: said = f'"{p.value}"'
        a = ctypes.c_uint64(0)
        if nt.NtQueryInformationThread(h, 9, ctypes.byref(a), 8, None) == 0:
            ph = k.OpenProcess(0x0410, False, pid)
            if ph:
                mods = (w.HMODULE * 1024)(); need = w.DWORD(0)
                if ps.EnumProcessModules(ph, mods, ctypes.sizeof(mods), ctypes.byref(need)):
                    for m in mods[:need.value // 8]:
                        info = (ctypes.c_uint64 * 3)()
                        if m and ps.GetModuleInformation(ph, m, info, 24) and info[0] <= a.value < info[0] + (info[1] & 0xffffffff):
                            nm = ctypes.create_unicode_buffer(260); ps.GetModuleBaseNameW(ph, m, nm, 260); said += f" starts in {nm.value}"; break
                k.CloseHandle(ph)
        k.CloseHandle(h)
    return said
k.GetThreadDescription.argtypes = [w.HANDLE, ctypes.c_void_p]; k.GetThreadDescription.restype = ctypes.c_long
exe, pat, runs, busy = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 4
for r in range(runs):
    load = [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=0x08000000) for _ in range(busy)]; mine = {p.pid for p in load}; time.sleep(1.0)
    try:
        t0 = time.time(); log = os.path.join(os.environ["TEMP"], "ready.tsv")
        p = subprocess.Popen([exe, pat, "--bench", "2", "--size", "2560x1440", "--one", "--log", log], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        since, worst, who = {}, {}, {}
        while p.poll() is None and time.time() - t0 < 16:
            now = time.time() - t0
            for key, (name, pri, bp, cs, st, wr, cpu) in snap().items():
                if key[0] in mine or key[0] == 0: continue
                if st in (1, 7):
                    a = since.setdefault(key, (now, cs))
                    if a[1] != cs: since[key] = (now, cs)
                    elif now - a[0] >= 1.0 and now - a[0] > worst.get(key, (0,))[0]:
                        worst[key] = (now - a[0], a[0], name, pri, bp)
                        if key not in who: who[key] = about(*key)
                else: since.pop(key, None)
            time.sleep(0.2)
        t = p.communicate(timeout=60)[0].decode("utf-8", "replace")
    finally:
        for q in load: q.kill()
    b = re.search(r"bench-start\t([\d.]+)", t); print(f"run {r}: play begins {round(float(b[1]) - t0, 1) if b else None} s after the call; {[l[:170] for l in t.splitlines() if 'slow' in l][:2]}", flush=True)
    for key, (d, a, name, pri, bp) in sorted(worst.items(), key=lambda x: -x[1][0])[:14]: print(f"    ready and not run for {d:4.1f} s from {a:4.1f} s on: {name} {key[0]}/{key[1]}, priority {pri} (base {bp}) {who.get(key, '')}", flush=True)
