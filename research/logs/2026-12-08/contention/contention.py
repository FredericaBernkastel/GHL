"""Does CPU contention from other processes explain eng-reclaim-keep's stretches of 30-40 ms frames?

Runs ghl's reclaimbench (Life soup 2560x1440, the recursion, memo 1 GB, Speed::Max, 30 s after
settling) under: A the machine as it is; B four busy processes at normal priority (one per core);
C the same four with the bench at ABOVE_NORMAL priority class. Order A, B, C, B, C. The system timer
is held at 1 ms for the whole batch (opting out of Windows 11's timer throttling first), so that the
timer is not a factor; the display is held on. CPU load of the whole machine is logged per second.

usage: python contention.py BENCH_EXE OUT_DIR
"""
import ctypes
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

ABOVE_NORMAL = 0x00008000


def hold_machine():
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    winmm = ctypes.WinDLL("winmm")

    class PPT(ctypes.Structure):  # PROCESS_POWER_THROTTLING_STATE
        _fields_ = [("Version", wintypes.ULONG), ("ControlMask", wintypes.ULONG), ("StateMask", wintypes.ULONG)]

    k32.GetCurrentProcess.restype = wintypes.HANDLE
    k32.SetProcessInformation.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    k32.SetProcessInformation.restype = wintypes.BOOL
    s = PPT(1, 4, 0)  # PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, not throttled
    ok = k32.SetProcessInformation(k32.GetCurrentProcess(), 4, ctypes.byref(s), ctypes.sizeof(s))  # ProcessPowerThrottling
    winmm.timeBeginPeriod(1)
    k32.SetThreadExecutionState.argtypes = [wintypes.DWORD]
    k32.SetThreadExecutionState(wintypes.DWORD(0x80000003))
    ntdll = ctypes.WinDLL("ntdll")
    mn, mx, cur = wintypes.ULONG(), wintypes.ULONG(), wintypes.ULONG()
    ntdll.NtQueryTimerResolution(ctypes.byref(mn), ctypes.byref(mx), ctypes.byref(cur))
    return f"opt-out {'ok' if ok else 'failed'}; system timer now {cur.value / 1e4:.3f} ms"


def system_times():
    idle, kernel, user = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
    ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
    v = lambda f: (f.dwHighDateTime << 32) | f.dwLowDateTime
    return v(idle), v(kernel) + v(user)


def load_logger(path, stop):
    with open(path, "w") as f:
        f.write("t_s\tbusy_pct\tlabel\n")
        i0, t0 = system_times()
        start = time.time()
        while not stop.is_set():
            time.sleep(1.0)
            i1, t1 = system_times()
            busy = 100.0 * (1 - (i1 - i0) / max(1, t1 - t0))
            f.write(f"{time.time() - start:.1f}\t{busy:.1f}\t{LABEL[0]}\n")
            f.flush()
            i0, t0 = i1, t1


LABEL = ["start"]


def hog(n):
    return [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(n)]


def main():
    exe, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    note = hold_machine()
    print(note, flush=True)
    (out / "machine.txt").write_text(note + "\n")
    stop = threading.Event()
    threading.Thread(target=load_logger, args=(out / "load.tsv", stop), daemon=True).start()
    args = ["--only", "Life soup 2560x1440/memo/max", "--small-mb", "1024", "--seconds", "30"]
    plan = [("A-as-is", 0, 0), ("B-hog", 4, 0), ("C-hog-abovenormal", 4, ABOVE_NORMAL), ("B-hog", 4, 0), ("C-hog-abovenormal", 4, ABOVE_NORMAL)]
    for i, (name, n, prio) in enumerate(plan):
        LABEL[0] = name
        hogs = hog(n)
        try:
            print(f"== run {i + 1}: {name}", flush=True)
            r = subprocess.run([str(exe), *args, "--log", str(out / f"runs")], creationflags=prio,
                               capture_output=True, text=True)
            lines = [l for l in r.stdout.splitlines() if l.startswith("Life soup")]
            for l in lines:
                print(f"{name} | {l}", flush=True)
            with open(out / "summary.txt", "a") as f:
                for l in lines:
                    f.write(f"{name} | {l}\n")
        finally:
            for p in hogs:  # only the processes started here, by handle
                p.terminate()
            for p in hogs:
                p.wait()
        LABEL[0] = "between"
        time.sleep(3)
    stop.set()


if __name__ == "__main__":
    main()
