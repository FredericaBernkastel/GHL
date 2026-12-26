"""The display switched off for two seconds, as Windows does it after a while without input, and on again."""
import ctypes, sys, time
from ctypes import wintypes as w
sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
import awake_windows as aw
u = ctypes.WinDLL("user32", use_last_error=True); u.DefWindowProcW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]; u.GetForegroundWindow.restype = w.HWND
u.CreateWindowExW.restype = w.HWND; u.CreateWindowExW.argtypes = [w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD] + [ctypes.c_int] * 4 + [w.HWND, w.HMENU, w.HINSTANCE, w.LPVOID]
h = u.CreateWindowExW(0, "STATIC", "ghl", 0, 0, 0, 1, 1, w.HWND(-3), None, None, None); assert h
print("off", time.strftime("%H:%M:%S")); u.DefWindowProcW(h, 0x0112, 0xF170, 2); time.sleep(2.5)
u.DefWindowProcW(h, 0x0112, 0xF170, -1); aw.nudge(); print("on", time.strftime("%H:%M:%S")); time.sleep(3); u.DestroyWindow(h)
