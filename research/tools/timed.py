"""Run a timing command with the machine held as every timing run here needs it.

    python research/tools/timed.py [--load-log FILE] [--settle S] -- COMMAND [ARGS...]

Before the command: the display is woken (a pointer nudge of no distance, which Windows counts as
input), then held on and the system awake for as long as this process lives (SetThreadExecutionState
with ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED), and the system timer is held at 1 ms
(timeBeginPeriod, after opting this process out of Windows 11's timer throttling, which would
otherwise ignore the request of a process without a visible window). Then it waits --settle seconds
(default 3) for the display to come on and the timer to take. Every request ends with this process;
no setting of the machine is changed.

Why: with nobody at the keys Windows turns the display off after five minutes, and from then on
presents come at some 64 a second and headless runs show gaps of 100 ms and more: numbers taken
then are wrong, not slow. The timer's default tick here is 15.6 ms, which every timed wait that is
not high-resolution rounds up to.

--load-log FILE writes the whole machine's CPU load once a second while the command runs, so that a
run can be read against what else the machine was doing. The command's exit code is returned.
"""
import ctypes
import subprocess
import sys
import threading
import time
from ctypes import wintypes


def wake_display():
    """A pointer move of +1 and -1: input as Windows counts it, the pointer where it was."""

    class MOUSEINPUT(ctypes.Structure):
        _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD),
                    ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]

    class INPUT_UNION(ctypes.Union):
        _fields_ = [("mi", MOUSEINPUT), ("pad", ctypes.c_byte * 32)]

    class INPUT(ctypes.Structure):
        _fields_ = [("type", wintypes.DWORD), ("u", INPUT_UNION)]

    def move(dx):
        i = INPUT()
        i.type = 0  # INPUT_MOUSE
        i.u.mi = MOUSEINPUT(dx, 0, 0, 0x0001, 0, 0)  # MOUSEEVENTF_MOVE
        return i

    arr = (INPUT * 2)(move(1), move(-1))
    user32 = ctypes.WinDLL("user32", use_last_error=True)
    user32.SendInput.argtypes = [wintypes.UINT, ctypes.c_void_p, ctypes.c_int]
    return user32.SendInput(2, arr, ctypes.sizeof(INPUT))


def hold_machine():
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)

    class PPT(ctypes.Structure):  # PROCESS_POWER_THROTTLING_STATE
        _fields_ = [("Version", wintypes.ULONG), ("ControlMask", wintypes.ULONG), ("StateMask", wintypes.ULONG)]

    k32.GetCurrentProcess.restype = wintypes.HANDLE
    k32.SetProcessInformation.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    k32.SetProcessInformation.restype = wintypes.BOOL
    state = PPT(1, 4, 0)  # PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, not throttled
    opted = k32.SetProcessInformation(k32.GetCurrentProcess(), 4, ctypes.byref(state), ctypes.sizeof(state))
    ctypes.WinDLL("winmm").timeBeginPeriod(1)
    k32.SetThreadExecutionState.argtypes = [wintypes.DWORD]
    k32.SetThreadExecutionState(wintypes.DWORD(0x80000003))  # ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
    return bool(opted)


def timer_ms():
    mn, mx, cur = wintypes.ULONG(), wintypes.ULONG(), wintypes.ULONG()
    ctypes.WinDLL("ntdll").NtQueryTimerResolution(ctypes.byref(mn), ctypes.byref(mx), ctypes.byref(cur))
    return cur.value / 1e4


def system_times():
    idle, kernel, user = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
    ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
    v = lambda f: (f.dwHighDateTime << 32) | f.dwLowDateTime
    return v(idle), v(kernel) + v(user)


def log_load(path, stop):
    with open(path, "a") as f:
        f.write("unix_time\tbusy_pct\n")
        i0, t0 = system_times()
        while not stop.wait(1.0):
            i1, t1 = system_times()
            f.write(f"{time.time():.1f}\t{100.0 * (1 - (i1 - i0) / max(1, t1 - t0)):.1f}\n")
            f.flush()
            i0, t0 = i1, t1


def main():
    argv = sys.argv[1:]
    if "--" not in argv:
        sys.exit(__doc__)
    split = argv.index("--")
    opts, cmd = argv[:split], argv[split + 1:]
    load_log = opts[opts.index("--load-log") + 1] if "--load-log" in opts else None
    settle = float(opts[opts.index("--settle") + 1]) if "--settle" in opts else 3.0
    sent = wake_display()
    opted = hold_machine()
    time.sleep(settle)
    print(f"timed.py: display woken ({sent} inputs) and held on, system held awake; timer {timer_ms():.3f} ms "
          f"(throttling opt-out {'ok' if opted else 'failed'})", file=sys.stderr, flush=True)
    stop = threading.Event()
    if load_log:
        threading.Thread(target=log_load, args=(load_log, stop), daemon=True).start()
    try:
        # (handed over by name: a windowed program, as ghl-ui is since 2026-12-25, gets its parent's
        # streams from Windows only so, and what it says would go nowhere)
        code = subprocess.run(cmd, stdout=sys.stdout, stderr=sys.stderr).returncode
    finally:
        stop.set()
    sys.exit(code)


if __name__ == "__main__":
    main()
