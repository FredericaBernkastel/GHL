"""What catch.py and beside.py share."""
import ctypes, json, os, re, subprocess, sys, threading, time
from ctypes import wintypes
HERE = os.path.dirname(os.path.abspath(__file__)).replace("\\", "/")
sys.path[:0] = [HERE, "C:/git/rust/hutton32-gpu/research/tools"]
import awake_windows as aw
import nv, hdr
k = ctypes.WinDLL("kernel32"); u = ctypes.WinDLL("user32")
u.GetForegroundWindow.restype = wintypes.HWND
EXE = os.environ.get("GHL_EXE", "C:/git/rust/hutton32-gpu/ui/target/release/ghl-ui.exe")
R = "C:/git/rust/hutton32-gpu/research/hutton32-computer/"
NAME = "ghl_slow"
def qpc():
    a = ctypes.c_int64(); k.QueryPerformanceCounter(ctypes.byref(a)); return a.value
def logman(*a): return subprocess.run(["logman", *a, "-ets"], capture_output=True, text=True, errors="replace")
def begin(path):
    logman("stop", NAME)
    r = logman("create", "trace", NAME, "-pf", HERE + "/providers.txt", "-o", path, "-f", "bincirc", "-max", "300", "-bs", "1024", "-nb", "64", "256", "-ow")
    assert r.returncode == 0, r.stdout + r.stderr
def end(): return logman("stop", NAME).returncode == 0
def in_front(pid):
    p = wintypes.DWORD(); u.GetWindowThreadProcessId(u.GetForegroundWindow(), ctypes.byref(p)); return p.value == pid
