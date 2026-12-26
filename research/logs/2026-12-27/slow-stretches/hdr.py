"""Display state, read only: Windows' colour mode and white level (DisplayConfig), DXGI's output, and the HDR data set through NvAPI."""
import ctypes, struct
from ctypes import wintypes
import nv
U = ctypes.c_uint32
def nvhdr(d):
    f = nv.f(0x351DA224, U, ctypes.c_void_p)
    if not f: return "no such call"
    for size, v in ((52, 2), (40, 1)):
        b = ctypes.create_string_buffer(size); struct.pack_into("<II", b, 0, size | v << 16, 0); r = f(d, b)
        if r == 0:
            mode, desc = struct.unpack_from("<II", b, 8); m = struct.unpack_from("<12H", b, 16)
            return dict(mode=mode, descriptor=desc, primaries=m[:8], max_nits=m[8], min=m[9], max_cll=m[10], max_fall=m[11], rest=struct.unpack_from("<III", b, 40) if v == 2 else None)
    return f"error {r}"
u = ctypes.WinDLL("user32")
def paths():
    n, m = U(), U(); assert u.GetDisplayConfigBufferSizes(2, ctypes.byref(n), ctypes.byref(m)) == 0
    p, q = ctypes.create_string_buffer(72 * n.value), ctypes.create_string_buffer(64 * m.value)
    assert u.QueryDisplayConfig(2, ctypes.byref(n), p, ctypes.byref(m), q, None) == 0
    for i in range(n.value):
        a = struct.unpack_from("<II II iI II II II II II II II", p.raw[72 * i:72 * i + 72].ljust(80, b"\0"))
        yield struct.unpack_from("<Ii I", p, 72 * i + 20), struct.unpack_from("<II", p, 72 * i + 48)
def info(luid, target, kind, size):
    b = ctypes.create_string_buffer(size); struct.pack_into("<IIIiI", b, 0, kind, size, luid[0], luid[1], target)
    return b if u.DisplayConfigGetDeviceInfo(b) == 0 else None
def windows():
    out = []
    for (lo, hi, target), rate in paths():
        c = info((lo, hi), target, 9, 32); w = info((lo, hi), target, 11, 24); c2 = info((lo, hi), target, 15, 36)
        v = struct.unpack_from("<III", c, 20) if c else None
        out.append(dict(target=target, rate=rate, hdr=v and dict(supported=v[0] & 1, on=v[0] >> 1 & 1, wide=v[0] >> 2 & 1, forced_off=v[0] >> 3 & 1, encoding=v[1], bits=v[2]),
                        paper_white=w and struct.unpack_from("<I", w, 20)[0] / 1000 * 80, mode=c2 and struct.unpack_from("<4I", c2, 20)))
    return out
if __name__ == "__main__":
    d = nv.display(); print("NvAPI HDR:", nvhdr(d))
    for o in windows(): print(o)
def source(d, pid):
    """What the driver holds of one program's picture: its colour space (0 sRGB, 1 scRGB, 12 BT.2100 PQ), its HDR data; and the output's mode (0 SDR, 1 HDR10) and who maps tones (0 the program, 1 the card)."""
    out = {}
    v = ctypes.c_int(-1); f = nv.f(0xCEEDC85B, U, ctypes.POINTER(ctypes.c_int), ctypes.c_uint64); r = f(d, ctypes.byref(v), pid) if f else "no call"; out["space"] = v.value if r == 0 else f"error {r}"
    b = ctypes.create_string_buffer(28); struct.pack_into("<I", b, 0, 28 | 1 << 16); f = nv.f(0x0D3F52DA, U, ctypes.c_void_p, ctypes.c_uint64); r = f(d, b, pid) if f else "no call"
    out["data"] = struct.unpack_from("<12H", b, 4) if r == 0 else f"error {r}"
    v = ctypes.c_int(-1); f = nv.f(0x81FED88D, U, ctypes.POINTER(ctypes.c_int)); r = f(d, ctypes.byref(v)) if f else "no call"; out["output"] = v.value if r == 0 else f"error {r}"
    v = ctypes.c_int(-1); f = nv.f(0xFBD36E71, U, ctypes.POINTER(ctypes.c_int)); r = f(d, ctypes.byref(v)) if f else "no call"; out["tones"] = v.value if r == 0 else f"error {r}"
    return out
