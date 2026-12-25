"""A timing run whose window is in front of all others, and whether it stayed there.

    from front import run
    done = run([exe, ...], stderr=f, stdout=DEVNULL, timeout=60)     # as subprocess.run
    done.front       seconds from when its window was in front to its end; None: it had no window
    done.behind      of these but for the first three, how long another window had the foreground: to be taken again where it is not 0

    python research/tools/front.py COMMAND...      runs it so and prints both

Windows lets only the program in front put a window there: one that a script starts opens behind the windows there are, its
frames go by way of the compositor, and Windows gives what is in front the longer turns on the processors. A number taken so is of
another case than a person's (found by the user on 2026-12-24: of that day's runs three in four had never had the focus).
`ghl-ui` brings itself in front for a timing run since then; this does it for older builds and for other programs. The window is
put above all others and given the foreground once; a person who takes that away keeps it, and `behind` says so.

Elsewhere than on Windows the command is run as it is, and `front` is None.
"""
import subprocess
import sys
import time

if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    ENUM = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = [ENUM, wintypes.LPARAM]
    user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    user32.GetForegroundWindow.restype = wintypes.HWND
    user32.SetForegroundWindow.argtypes = [wintypes.HWND]
    user32.IsWindowVisible.argtypes = [wintypes.HWND]
    user32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.UINT]
    TOPMOST, NOSIZE_NOMOVE_ASYNC = wintypes.HWND(-1), 0x0001 | 0x0002 | 0x4000
    ALT, KEYUP = 0x12, 0x0002


def _window(pid):
    """The largest window of a process that is on screen."""
    found = []

    def each(h, _):
        p, r = wintypes.DWORD(), wintypes.RECT()
        user32.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and user32.IsWindowVisible(h) and user32.GetWindowRect(h, ctypes.byref(r)):
            found.append(((r.right - r.left) * (r.bottom - r.top), h))
        return True
    user32.EnumWindows(ENUM(each), 0)
    big = max(found, default=(0, None), key=lambda f: f[0])
    return big[1] if big[0] > 40_000 else None


def _pid_in_front():
    p = wintypes.DWORD()
    user32.GetWindowThreadProcessId(user32.GetForegroundWindow(), ctypes.byref(p))
    return p.value


def _bring(h):
    """Above all others, and with the foreground: a key pressed by this process first, for Windows gives it only to one that had the
    last input."""
    user32.SetWindowPos(h, TOPMOST, 0, 0, 0, 0, NOSIZE_NOMOVE_ASYNC)
    user32.keybd_event(ALT, 0, 0, 0)
    user32.keybd_event(ALT, 0, KEYUP, 0)
    user32.SetForegroundWindow(h)


def run(cmd, timeout=None, settle=3.0, **k):
    """`subprocess.run` with the command's window in front from when it opens; the result has `front` and `behind` as well (what
    happens in the first `settle` seconds, while the window and the one before it settle which is in front, is not counted). Its words go
    where this program's do, unless a stream is named."""
    if not {"stdin", "stdout", "stderr"} & k.keys():
        # (handed over by name: a windowed program, as ghl-ui is since 2026-12-25, gets its parent's streams from Windows only so)
        k.update(stdout=sys.stdout, stderr=sys.stderr)
    if sys.platform != "win32":
        done = subprocess.run(cmd, timeout=timeout, **k)
        done.front, done.behind = None, 0.0
        return done
    p = subprocess.Popen(cmd, **k)
    t0, front, behind, tried, last = time.monotonic(), None, 0.0, 0, time.monotonic()
    while p.poll() is None:
        now = time.monotonic()
        if timeout and now - t0 > timeout:
            p.kill()
            p.wait()
            raise subprocess.TimeoutExpired(cmd, timeout)
        if front is None:
            if _pid_in_front() == p.pid:
                front = now
                h = _window(p.pid)
                if h:
                    user32.SetWindowPos(h, TOPMOST, 0, 0, 0, 0, NOSIZE_NOMOVE_ASYNC)
            elif tried < 20 and (h := _window(p.pid)):
                _bring(h)
                tried += 1
        elif _pid_in_front() != p.pid:
            if now - front > settle:
                behind += now - last
            elif h := _window(p.pid):
                _bring(h)
        last = now
        time.sleep(0.05)
    done = subprocess.CompletedProcess(cmd, p.returncode)
    # (the window closes a moment before the process ends)
    done.front, done.behind = None if front is None else time.monotonic() - front, max(behind - 0.5, 0.0)
    return done


if __name__ == "__main__":
    r = run(sys.argv[1:])
    print(f"in front for {r.front:.1f} s, behind for {r.behind:.1f} s of these" if r.front is not None else "never in front")
    sys.exit(r.returncode)
