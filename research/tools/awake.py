"""Keep the display on and the machine awake for a timing batch, and know when that failed.

    from awake import Keeper
    keeper = Keeper(log="awake.tsv")      # starts at once
    keeper.ensure_on()                    # before every run: True once the display is on and usable
    mark = keeper.mark()
    ...the run...
    bad = keeper.bad_since(mark)          # what went wrong meanwhile, as text; empty if nothing did

    python research/tools/awake.py [SECONDS]     hold for that long (default 60) and print what it saw

Why a keeper and not one request: a display that is off presents at some 64 frames a second and
stretches headless runs too, so a number taken then is wrong, not slow. Three things turn it off or
cover it, and one request stops only the first:

  the display's idle timer   stopped by a power request held for as long as the keeper lives
                             (PowerSetRequest: display, system and execution required; and
                             SetThreadExecutionState with ES_CONTINUOUS on the keeper's own thread,
                             to which that state belongs)
  a screensaver              not stopped by either request (Windows' documentation says so): only
                             input resets its timer. The keeper sends real input every 20 s: the
                             pointer one pixel to the side and, a moment later and in a call of its
                             own, back (two moves in one call may be joined into none), and it reads
                             the time of the last input before and after to see that Windows counted
                             it; where it did not, it presses F15, a key no program here reads.
                             (Windows drops injected input, and says nothing, while the window in
                             front belongs to a program of higher integrity, such as Task Manager:
                             the keeper notes that once, with the window's title. Found 2026-12-11:
                             it is why a single nudge before a batch did not wake a display.)
  a locked session           nothing a program may do unlocks it, and on the lock screen the display
                             goes off after a timeout of its own whatever is requested.

So the keeper also watches: it registers for the console display's state (on, off, dimmed) with a
window of its own, and asks every second whether a screensaver runs and whether the input desktop is
the person's (it is not while the session is locked). Whatever it sees goes to the log with its time,
and `bad_since` gives a run's share of it: a run in which the display was off or dimmed, a
screensaver ran or the session was locked is to be made again, not kept.

No setting of the machine is changed, and every request ends with the process.
"""
import ctypes
import sys
import threading
import time
from ctypes import wintypes

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

LRESULT = ctypes.c_ssize_t
WNDPROC = ctypes.WINFUNCTYPE(LRESULT, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)


class GUID(ctypes.Structure):
    _fields_ = [("Data1", wintypes.DWORD), ("Data2", wintypes.WORD), ("Data3", wintypes.WORD), ("Data4", ctypes.c_ubyte * 8)]


# GUID_CONSOLE_DISPLAY_STATE {6FE69556-704A-47A0-8F24-C28D936FDA47}: 0 off, 1 on, 2 dimmed
CONSOLE_DISPLAY_STATE = GUID(0x6FE69556, 0x704A, 0x47A0, (ctypes.c_ubyte * 8)(0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47))


class POWERBROADCAST_SETTING(ctypes.Structure):
    _fields_ = [("PowerSetting", GUID), ("DataLength", wintypes.DWORD), ("Data", wintypes.DWORD)]


class WNDCLASSW(ctypes.Structure):
    _fields_ = [("style", wintypes.UINT), ("lpfnWndProc", WNDPROC), ("cbClsExtra", ctypes.c_int), ("cbWndExtra", ctypes.c_int),
                ("hInstance", wintypes.HINSTANCE), ("hIcon", wintypes.HANDLE), ("hCursor", wintypes.HANDLE),
                ("hbrBackground", wintypes.HANDLE), ("lpszMenuName", wintypes.LPCWSTR), ("lpszClassName", wintypes.LPCWSTR)]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", wintypes.LONG), ("dy", wintypes.LONG), ("mouseData", wintypes.DWORD), ("dwFlags", wintypes.DWORD),
                ("time", wintypes.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", wintypes.WORD), ("wScan", wintypes.WORD), ("dwFlags", wintypes.DWORD), ("time", wintypes.DWORD),
                ("dwExtraInfo", ctypes.c_size_t)]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT), ("pad", ctypes.c_byte * 32)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("u", _INPUT_UNION)]


class LASTINPUTINFO(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.UINT), ("dwTime", wintypes.DWORD)]


class REASON_CONTEXT(ctypes.Structure):
    # Version, Flags, then a union whose larger member (the detailed reason) is 24 bytes on x64
    _fields_ = [("Version", wintypes.ULONG), ("Flags", wintypes.DWORD), ("SimpleReasonString", wintypes.LPCWSTR), ("pad", ctypes.c_byte * 16)]


user32.DefWindowProcW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.DefWindowProcW.restype = LRESULT
user32.RegisterClassW.argtypes = [ctypes.POINTER(WNDCLASSW)]
user32.RegisterClassW.restype = wintypes.ATOM
user32.CreateWindowExW.argtypes = [wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                                   ctypes.c_int, wintypes.HWND, wintypes.HANDLE, wintypes.HINSTANCE, wintypes.LPVOID]
user32.CreateWindowExW.restype = wintypes.HWND
user32.RegisterPowerSettingNotification.argtypes = [wintypes.HANDLE, ctypes.POINTER(GUID), wintypes.DWORD]
user32.RegisterPowerSettingNotification.restype = wintypes.HANDLE
user32.PeekMessageW.argtypes = [ctypes.POINTER(wintypes.MSG), wintypes.HWND, wintypes.UINT, wintypes.UINT, wintypes.UINT]
user32.DispatchMessageW.argtypes = [ctypes.POINTER(wintypes.MSG)]
user32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]
user32.SendInput.restype = wintypes.UINT
user32.GetLastInputInfo.argtypes = [ctypes.POINTER(LASTINPUTINFO)]
user32.SystemParametersInfoW.argtypes = [wintypes.UINT, wintypes.UINT, wintypes.LPVOID, wintypes.UINT]
user32.OpenInputDesktop.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
user32.OpenInputDesktop.restype = wintypes.HANDLE
user32.GetUserObjectInformationW.argtypes = [wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD)]
user32.CloseDesktop.argtypes = [wintypes.HANDLE]
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
kernel32.GetModuleHandleW.argtypes = [wintypes.LPCWSTR]
kernel32.GetModuleHandleW.restype = wintypes.HMODULE
kernel32.SetThreadExecutionState.argtypes = [wintypes.DWORD]
kernel32.SetThreadExecutionState.restype = wintypes.DWORD
kernel32.PowerCreateRequest.argtypes = [ctypes.POINTER(REASON_CONTEXT)]
kernel32.PowerCreateRequest.restype = wintypes.HANDLE
kernel32.PowerSetRequest.argtypes = [wintypes.HANDLE, ctypes.c_int]
kernel32.PowerSetRequest.restype = wintypes.BOOL
kernel32.GetTickCount.restype = wintypes.DWORD

WM_POWERBROADCAST, PBT_POWERSETTINGCHANGE = 0x0218, 0x8013
ES_CONTINUOUS, ES_SYSTEM_REQUIRED, ES_DISPLAY_REQUIRED = 0x80000000, 0x1, 0x2
STATES = {0: "off", 1: "on", 2: "dimmed"}
NUDGE_EVERY = 20.0  # seconds: under any screensaver's shortest timeout (a minute)


def last_input_ms():
    """Milliseconds since the last input Windows counted."""
    info = LASTINPUTINFO(ctypes.sizeof(LASTINPUTINFO), 0)
    user32.GetLastInputInfo(ctypes.byref(info))
    return (kernel32.GetTickCount() - info.dwTime) & 0xFFFFFFFF


def _send(inp):
    return user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT))


def _move(dx):
    i = INPUT()
    i.type = 0  # INPUT_MOUSE
    i.u.mi = MOUSEINPUT(dx, 0, 0, 0x0001, 0, 0)  # MOUSEEVENTF_MOVE, relative
    return _send(i)


def _key(vk, up):
    i = INPUT()
    i.type = 1  # INPUT_KEYBOARD
    i.u.ki = KEYBDINPUT(vk, 0, 0x0002 if up else 0, 0, 0)
    return _send(i)


def nudge():
    """Input as Windows counts it: the pointer a pixel aside and back, in two calls; F15 where that
    was not counted. Returns how it went: 'pointer', 'key' or 'not counted'."""
    before = last_input_ms()
    _move(1)
    time.sleep(0.06)
    _move(-1)
    time.sleep(0.02)
    if last_input_ms() <= before:
        return "pointer"
    _key(0x7E, False)  # VK_F15
    time.sleep(0.02)
    _key(0x7E, True)
    time.sleep(0.02)
    return "key" if last_input_ms() <= before else "not counted"


def foreground_title():
    h = user32.GetForegroundWindow()
    t = ctypes.create_unicode_buffer(200)
    user32.GetWindowTextW(h, t, 200)
    return t.value


def screensaver_running():
    v = wintypes.BOOL(0)
    user32.SystemParametersInfoW(0x0072, 0, ctypes.byref(v), 0)  # SPI_GETSCREENSAVERRUNNING
    return bool(v.value)


def session_locked():
    """Whether the input goes to a desktop other than the person's own (the lock screen's)."""
    h = user32.OpenInputDesktop(0, False, 0x0001)  # DESKTOP_READOBJECTS
    if not h:
        return True
    name = ctypes.create_unicode_buffer(256)
    need = wintypes.DWORD(0)
    ok = user32.GetUserObjectInformationW(h, 2, name, ctypes.sizeof(name), ctypes.byref(need))  # UOI_NAME
    user32.CloseDesktop(h)
    return bool(ok) and name.value.lower() != "default"


class Keeper:
    def __init__(self, log=None, quiet=False):
        self.log_path, self.quiet = log, quiet
        self.display = None  # 'on', 'off', 'dimmed'; None until Windows said
        self.events = []  # (unix time, kind, text); kind 'bad' or 'note'
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.ready = threading.Event()
        self.requests = ""
        self._saver = self._locked = False
        self._counted = True
        self.hwnd = None
        self._wndproc = WNDPROC(self._proc)  # kept: Windows holds only the pointer
        self.thread = threading.Thread(target=self._run, name="awake", daemon=True)
        self.thread.start()
        self.ready.wait(5.0)

    # ---- what the harness asks ----------------------------------------------------------------

    def mark(self):
        with self.lock:
            return len(self.events)

    def bad_since(self, mark):
        with self.lock:
            return [f"{time.strftime('%H:%M:%S', time.localtime(t))} {text}" for t, kind, text in self.events[mark:] if kind == "bad"]

    def state(self):
        return f"display {self.display or 'unknown'}, screensaver {'running' if self._saver else 'off'}, session {'locked' if self._locked else 'open'}"

    def usable(self):
        return self.display == "on" and not self._saver and not self._locked

    def ensure_on(self, timeout=20.0):
        """Wake the display if it is not on and usable; True once it is."""
        t0 = time.time()
        while self.display is None and time.time() - t0 < 3.0:
            time.sleep(0.1)  # Windows tells the state right after the registration
        tries = 0
        while not self.usable():
            if time.time() - t0 > timeout:
                self._note("bad", f"could not get a usable display in {timeout:.0f} s: {self.state()}; in front: {foreground_title()!r}")
                return False
            kernel32.SetThreadExecutionState(ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)
            how = nudge()
            if how == "not counted" and self.hwnd:
                # the other way to ask for the display: the system command a window gets for it
                user32.PostMessageW(self.hwnd, 0x0112, 0xF170, -1)  # WM_SYSCOMMAND, SC_MONITORPOWER, on
                how += ", the display asked for by system command"
            tries += 1
            self._note("note", f"waking the display, try {tries} ({self.state()}): input {how}")
            time.sleep(1.5)
        return True

    def wait_usable(self, patience=3600.0):
        """`ensure_on`, and where that fails, wait for a person to make the display usable (a key,
        the session unlocked), asking again every ten seconds, for `patience` seconds at the most."""
        t0 = time.time()
        told = False
        while not self.ensure_on(timeout=10.0):
            if time.time() - t0 > patience:
                return False
            if not told:
                told = True
                print("awake: THE BATCH WAITS: the display is not usable and could not be woken from here "
                      f"({self.state()}; in front: {foreground_title()!r}). Press a key or unlock the session.", file=sys.stderr, flush=True)
            time.sleep(10.0)
        return True

    def close(self):
        self.stop.set()
        self.thread.join(2.0)

    # ---- the keeper's thread ------------------------------------------------------------------

    def _note(self, kind, text):
        t = time.time()
        with self.lock:
            self.events.append((t, kind, text))
        line = f"{t:.3f}\t{time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(t))}\t{kind}\t{text}\n"
        if self.log_path:
            with open(self.log_path, "a", encoding="utf-8") as f:
                f.write(line)
        if not self.quiet:
            print("awake: " + text, file=sys.stderr, flush=True)

    def _proc(self, hwnd, msg, wparam, lparam):
        if msg == WM_POWERBROADCAST and wparam == PBT_POWERSETTINGCHANGE and lparam:
            s = ctypes.cast(lparam, ctypes.POINTER(POWERBROADCAST_SETTING)).contents
            if bytes(s.PowerSetting) == bytes(CONSOLE_DISPLAY_STATE):
                new = STATES.get(s.Data, str(s.Data))
                if new != self.display:
                    was, self.display = self.display, new
                    if was is not None or new != "on":
                        self._note("bad" if new != "on" else "note", f"the display is {new}" + (f" (was {was})" if was else ""))
            return 1
        return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

    def _run(self):
        # the requests: they belong to this thread and this process, and end with them
        es = kernel32.SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)
        ctx = REASON_CONTEXT(0, 1, "a timing batch: the display on and the machine awake")  # POWER_REQUEST_CONTEXT_SIMPLE_STRING
        req = kernel32.PowerCreateRequest(ctypes.byref(ctx))
        held = [name for kind, name in ((0, "display"), (1, "system"), (3, "execution")) if req and req != wintypes.HANDLE(-1).value and kernel32.PowerSetRequest(req, kind)]
        self.requests = f"execution state {'set' if es else 'not set'}, power requests held: {', '.join(held) or 'none'}"
        # the window the display's state is told to
        inst = kernel32.GetModuleHandleW(None)
        cls = WNDCLASSW()
        cls.lpfnWndProc, cls.hInstance, cls.lpszClassName = self._wndproc, inst, f"awake-keeper-{id(self)}"
        hwnd = user32.CreateWindowExW(0, cls.lpszClassName, "awake", 0, 0, 0, 0, 0, None, None, inst, None) if user32.RegisterClassW(ctypes.byref(cls)) else None
        self.hwnd = hwnd
        if hwnd:
            user32.RegisterPowerSettingNotification(hwnd, ctypes.byref(CONSOLE_DISPLAY_STATE), 0)  # DEVICE_NOTIFY_WINDOW_HANDLE
        msg = wintypes.MSG()
        next_nudge = 0.0
        announced = False
        while not self.stop.is_set():
            while hwnd and user32.PeekMessageW(ctypes.byref(msg), None, 0, 0, 1):  # PM_REMOVE
                user32.DispatchMessageW(ctypes.byref(msg))
            if not announced:
                announced = True
                self._note("note", f"keeper started: {self.requests}; display {self.display or 'state not told'}" + ("" if hwnd else "; no window for the display's state"))
                self.ready.set()
            saver, locked = screensaver_running(), session_locked()
            if saver != self._saver:
                self._saver = saver
                self._note("bad" if saver else "note", "a screensaver " + ("runs" if saver else "ended"))
            if locked != self._locked:
                self._locked = locked
                self._note("bad" if locked else "note", "the session is " + ("locked" if locked else "open again"))
            now = time.time()
            if now >= next_nudge:
                next_nudge = now + NUDGE_EVERY
                kernel32.SetThreadExecutionState(ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)  # the idle timers start again
                if not locked:
                    counted = nudge() != "not counted"
                    if counted != self._counted:
                        self._counted = counted
                        self._note("note", "injected input is counted again" if counted else
                                   f"injected input is not counted (in front: {foreground_title()!r}, of higher integrity?): the power requests alone keep the display on")
            time.sleep(0.25)


if __name__ == "__main__":
    secs = float(sys.argv[1]) if len(sys.argv) > 1 else 60.0
    k = Keeper()
    print("usable" if k.ensure_on() else "not usable", "-", k.state())
    m = k.mark()
    t0 = time.time()
    while time.time() - t0 < secs:
        time.sleep(1.0)
    print(f"after {secs:.0f} s: {k.state()}; last input {last_input_ms()} ms ago; bad: {k.bad_since(m) or 'nothing'}")
    k.close()
