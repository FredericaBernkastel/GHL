"""A recording of Windows' events read straight from the file (OpenTrace, ProcessTrace): etw.read(path, wanted) -> [(name, us, pid, tid, fields)].

`wanted`: names as "Provider/Task" or "Provider/Task/Opcode" (DxgKrnl, Dwm-Core, Win32k, DXGI), or None to count them all."""
import collections, ctypes, json, os, struct, sys, uuid
from ctypes import wintypes
HERE = os.path.dirname(os.path.abspath(__file__))
adv = ctypes.WinDLL("advapi32", use_last_error=True)
SHORT = {"802ec45a-1e99-4b83-9920-87c98277ba9d": "DxgKrnl", "9e9bba3c-2e38-40cb-99f4-9e8281425164": "Dwm-Core", "8c416c79-d49b-4f01-a467-e56d3aa8234c": "Win32k", "ca11c036-0102-4a2d-a6ad-f03cfed5d3c9": "DXGI"}
FMT = {"win:UInt8": ("B", 1), "win:Int8": ("b", 1), "win:UInt16": ("H", 2), "win:HexInt16": ("H", 2), "win:Int16": ("h", 2), "win:UInt32": ("I", 4), "win:HexInt32": ("I", 4), "win:Int32": ("i", 4), "win:Boolean": ("I", 4), "win:Float": ("f", 4),
       "win:UInt64": ("Q", 8), "win:HexInt64": ("Q", 8), "win:Int64": ("q", 8), "win:Pointer": ("Q", 8), "win:Double": ("d", 8), "win:FILETIME": ("Q", 8), "win:GUID": ("16s", 16)}


class HEADER(ctypes.Structure):
    _fields_ = [("Size", wintypes.USHORT), ("HeaderType", wintypes.USHORT), ("Flags", wintypes.USHORT), ("EventProperty", wintypes.USHORT), ("ThreadId", wintypes.ULONG), ("ProcessId", wintypes.ULONG), ("TimeStamp", ctypes.c_int64),
                ("Provider", ctypes.c_byte * 16), ("Id", wintypes.USHORT), ("Version", ctypes.c_ubyte), ("Channel", ctypes.c_ubyte), ("Level", ctypes.c_ubyte), ("Opcode", ctypes.c_ubyte), ("Task", wintypes.USHORT), ("Keyword", ctypes.c_uint64),
                ("Time", ctypes.c_uint64), ("Activity", ctypes.c_byte * 16)]


class RECORD(ctypes.Structure):
    _fields_ = [("H", HEADER), ("Processor", ctypes.c_ubyte), ("Align", ctypes.c_ubyte), ("Logger", wintypes.USHORT), ("ExtCount", wintypes.USHORT), ("Len", wintypes.USHORT), ("Ext", ctypes.c_void_p), ("Data", ctypes.c_void_p), ("Ctx", ctypes.c_void_p)]


CALLBACK = ctypes.WINFUNCTYPE(None, ctypes.POINTER(RECORD))


class TRACE_LOGFILE_HEADER(ctypes.Structure):
    _fields_ = [("BufferSize", wintypes.ULONG), ("Version", wintypes.ULONG), ("ProviderVersion", wintypes.ULONG), ("Processors", wintypes.ULONG), ("EndTime", ctypes.c_int64), ("TimerResolution", wintypes.ULONG), ("MaxFile", wintypes.ULONG),
                ("LogFileMode", wintypes.ULONG), ("BuffersWritten", wintypes.ULONG), ("StartBuffers", wintypes.ULONG), ("PointerSize", wintypes.ULONG), ("EventsLost", wintypes.ULONG), ("CpuMhz", wintypes.ULONG), ("LoggerName", ctypes.c_void_p),
                ("LogFileName", ctypes.c_void_p), ("TimeZone", ctypes.c_byte * 172), ("_pad", ctypes.c_byte * 4), ("BootTime", ctypes.c_int64), ("PerfFreq", ctypes.c_int64), ("StartTime", ctypes.c_int64), ("ReservedFlags", wintypes.ULONG), ("BuffersLost", wintypes.ULONG)]


class LOGFILE(ctypes.Structure):
    _fields_ = [("LogFileName", wintypes.LPWSTR), ("LoggerName", wintypes.LPWSTR), ("CurrentTime", ctypes.c_int64), ("BuffersRead", wintypes.ULONG), ("Mode", wintypes.ULONG), ("CurrentEvent", ctypes.c_byte * 88), ("Head", TRACE_LOGFILE_HEADER),
                ("BufferCallback", ctypes.c_void_p), ("BufferSize", wintypes.ULONG), ("Filled", wintypes.ULONG), ("EventsLost", wintypes.ULONG), ("Callback", CALLBACK), ("IsKernel", wintypes.ULONG), ("Context", ctypes.c_void_p)]


adv.OpenTraceW.restype = ctypes.c_uint64
adv.OpenTraceW.argtypes = [ctypes.POINTER(LOGFILE)]
adv.ProcessTrace.argtypes = [ctypes.POINTER(ctypes.c_uint64), wintypes.ULONG, ctypes.c_void_p, ctypes.c_void_p]
adv.CloseTrace.argtypes = [ctypes.c_uint64]


def manifest():
    m = {}
    for e in json.load(open(os.path.join(HERE, "events.json"), encoding="utf-8-sig")):
        m[(SHORT[e["g"]], e["id"], e["v"])] = (f"{SHORT[e['g']]}/{e['task']}", e["op"] or "", e["f"] or [])
    return m


def name_of(e):
    op = e[1].replace("win:", "")
    return e[0] if op in ("", "Info") else f"{e[0]}/{op}"


def parse(fields, data):
    """The fields by name; an array as a list. Stops where it does not know a type."""
    out, at = {}, 0
    for f in fields:
        n, t, count, length = (list(f) + [None] * 4)[:4]
        c = 1 if count in (None, "") else (int(count) if str(count).isdigit() else out.get(count, 0))
        array = count not in (None, "")
        if t == "struct":
            rows = []
            for _ in range(c):
                sub = parse(length, data[at:])
                rows.append(sub)
                at += sub.pop("__size")
            out[n] = rows
            continue
        if t in ("win:UnicodeString", "win:AnsiString"):
            step = 2 if t == "win:UnicodeString" else 1
            end = at
            while end + step <= len(data) and data[end:end + step] != b"\0" * step:
                end += step
            out[n] = data[at:end].decode("utf-16-le" if step == 2 else "latin-1", "replace")
            at = end + step
            continue
        if t not in FMT:
            out["__stopped"] = f"{n} {t}"
            break
        s, size = FMT[t]
        if at + size * c > len(data):
            out["__short"] = n
            break
        v = struct.unpack_from(f"<{c}{s}" if s != "16s" else "<" + s * c, data, at)
        at += size * c
        out[n] = list(v) if array else v[0]
    out["__size"] = at
    return out


def read(path, wanted=None):
    """Events in order of time. With `wanted` None: a Counter of (name, pid)."""
    m = manifest()
    keep = {k: (name_of(e), e[2]) for k, e in m.items()}
    guid = {uuid.UUID(g).bytes_le: s for g, s in SHORT.items()}
    out, count, first, unknown = [], collections.Counter(), [None], collections.Counter()

    def each(r):
        r = r[0]
        h = r.H
        p = guid.get(bytes(h.Provider))
        if p is None:
            return
        if first[0] is None:
            first[0] = h.TimeStamp
        k = (p, h.Id, h.Version)
        e = keep.get(k)
        if e is None:
            unknown[k] += 1
            return
        if wanted is None:
            count[(e[0], h.ProcessId)] += 1
            return
        if e[0] in wanted:
            out.append((h.TimeStamp, e[0], h.ProcessId, h.ThreadId, e[1], ctypes.string_at(r.Data, r.Len) if r.Len else b""))

    l = LOGFILE()
    l.LogFileName = path
    l.Mode = 0x10000000 | 0x1000  # PROCESS_TRACE_MODE_EVENT_RECORD, RAW_TIMESTAMP
    cb = CALLBACK(each)
    l.Callback = cb
    h = adv.OpenTraceW(ctypes.byref(l))
    if h == 0xFFFFFFFFFFFFFFFF:
        raise OSError(f"OpenTrace: {ctypes.get_last_error()}")
    hs = ctypes.c_uint64(h)
    err = adv.ProcessTrace(ctypes.byref(hs), 1, None, None)
    adv.CloseTrace(h)
    if err:
        raise OSError(f"ProcessTrace: {err}")
    info = dict(freq=l.Head.PerfFreq, first=first[0], lost=l.Head.EventsLost, buffers_lost=l.Head.BuffersLost, unknown=unknown)
    if wanted is None:
        return count, info
    out.sort(key=lambda x: x[0])
    return [(n, t, p, tid, parse(f, d)) for t, n, p, tid, f, d in out], info


if __name__ == "__main__":
    c, info = read(sys.argv[1])
    print(info)
    who = {int(a.split("=")[0]): a.split("=")[1] for a in sys.argv[2:]}
    for (n, p), k in c.most_common(400):
        if k >= 5:
            print(f"{k:8}  {who.get(p, p):>8}  {n}")
