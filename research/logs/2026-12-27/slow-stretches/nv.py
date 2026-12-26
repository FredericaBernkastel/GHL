"""NVIDIA's own state, read only (NvAPI): G-SYNC on the primary display now, and the driver profile's settings that touch presents."""
import ctypes, sys
from ctypes import wintypes
U = ctypes.c_uint32
dll = ctypes.WinDLL("nvapi64.dll")
dll.nvapi_QueryInterface.restype = ctypes.c_void_p
dll.nvapi_QueryInterface.argtypes = [U]
def f(i, *args):
    p = dll.nvapi_QueryInterface(i)
    return ctypes.CFUNCTYPE(ctypes.c_int, *args)(p) if p else None
class Vrr(ctypes.Structure): _fields_ = [("version", U), ("bits", U), ("more", U * 4)]
class Sync(ctypes.Structure): _fields_ = [("version", U), ("max_us", U), ("bits", U), ("shown", U), ("at", ctypes.c_uint64), ("more", U * 4)]
def ver(t, v): return ctypes.sizeof(t) | v << 16
init = f(0x0150E828); assert init and init() == 0, "no NvAPI"
primary = f(0x1E9D8A31, ctypes.POINTER(U))
by_name = f(0xAE457190, ctypes.c_char_p, ctypes.POINTER(U))
get_vrr = f(0xDF8FDA57, U, ctypes.POINTER(Vrr))
get_sync = f(0xB73D1EE9, U, ctypes.POINTER(Sync))
def display():
    d = U(); r = primary(ctypes.byref(d)); assert r == 0, f"no primary display ({r})"; return d.value
def vrr(d):
    v = Vrr(); v.version = ver(Vrr, 1); r = get_vrr(d, ctypes.byref(v))
    return dict(error=r) if r else dict(zip(("enabled", "possible", "requested", "indicator", "in_vrr_mode"), ((v.bits >> i) & 1 for i in range(5))))
def sync(d):
    s = Sync(); s.version = ver(Sync, 1); r = get_sync(d, ctypes.byref(s))
    return dict(error=r) if r else dict(max_us=s.max_us, off=s.bits & 1, no_split=s.bits >> 1 & 1, shown=s.shown, at=s.at)
class Setting(ctypes.Structure): _fields_ = [("version", U), ("name", ctypes.c_uint16 * 2048), ("id", U), ("type", U), ("where", U), ("is_default", U), ("has_default", U), ("default", U), ("_a", ctypes.c_byte * 4096), ("now", U), ("_b", ctypes.c_byte * 4096)]
IDS = {0x1194F158: ("G-SYNC mode (global)", {0: "off", 1: "fullscreen only", 2: "fullscreen and windowed"}), 0x1094F1F7: ("G-SYNC requested state", {0: "off", 1: "fullscreen only", 2: "fullscreen and windowed"}),
  0x10A879CF: ("G-SYNC application override", {0: "allow", 1: "force off", 2: "disallow", 3: "ULMB", 4: "fixed refresh"}), 0x10A879AC: ("G-SYNC application requested state", {0: "allow", 1: "force off", 2: "disallow", 3: "ULMB", 4: "fixed refresh"}),
  0x1094F157: ("G-SYNC indicator", {}), 0x00A879CF: ("vertical sync", {0x60925292: "as the application asks", 0x08416747: "off", 0x47814940: "on", 0x32610244: "half", 0x18888888: "fast"}), 0x10A879CE: ("vertical sync under G-SYNC", {}),
  0x20D690F8: ("Vulkan/OpenGL present method", {0: "native", 1: "layered on DXGI", 2: "auto"}), 0x10835002: ("frame rate limit", {}), 0x10835005: ("background frame rate limit", {}), 0x10835000: ("ultra low latency", {}), 0x007BA09E: ("frames ahead", {})}
if __name__ == "__main__":
    d = display(); print("primary display", hex(d), "G-SYNC:", vrr(d)); print("adaptive sync:", sync(d))
    P = ctypes.c_void_p; s = P(); prof = P()
    f(0x0694D52E, ctypes.POINTER(P))(ctypes.byref(s)); print("settings loaded:", f(0x375DBD6B, P)(s))
    print("global profile:", f(0x617BFF9F, P, ctypes.POINTER(P))(s, ctypes.byref(prof)))
    get = f(0x73BF8338, P, P, U, ctypes.POINTER(Setting))
    for i, (name, words) in IDS.items():
        v = Setting(); v.version = ver(Setting, 1); r = get(s, prof, i, ctypes.byref(v))
        print(f"  {name}: " + (f"not set ({r})" if r else f"{words.get(v.now, hex(v.now))}{'' if v.is_default == 0 else ' (the default)'}"))
    f(0xDAD9CFF8, P)(s)
