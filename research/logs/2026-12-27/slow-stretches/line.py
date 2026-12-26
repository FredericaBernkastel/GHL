"""Each event between two moments of the run, but for the engines' own: line.py FILE.etl RECORD.json FROM TO"""
import collections, json, sys
import etw
path, rec, a, b = sys.argv[1], json.load(open(sys.argv[2]))[-1], float(sys.argv[3]), float(sys.argv[4])
skip = set(sys.argv[5].split(",")) if len(sys.argv) > 5 else set()
pid, rows = rec["pid"], rec["rows"]
who = {pid: "GHL", 1492: "dwm", 14660: "claude", 5040: "explorer", 0: "irq", 4: "sys", 12224: "taskmgr"}
t0 = min(q - (s + 1) * 1e7 for s, f, q, *_ in rows if f > 100)
m = etw.manifest(); W = {etw.name_of(e) for e in m.values() if "QueuePacket" not in e[0] or "Present" in e[0]}
W -= {"DxgKrnl/DmaPacket", "DxgKrnl/DmaPacket/Start", "DxgKrnl/DmaPacket/Stop", "DxgKrnl/SignalSynchronizationObjectFromGpu", "DxgKrnl/GetDeviceState", "DxgKrnl/WaitForSynchronizationObjectFromCpu", "DxgKrnl/UnwaitCpuWaiter", "DxgKrnl/WorkerThread/Start", "DxgKrnl/WorkerThread/Stop", "DxgKrnl/DpiDispatchClose/Start", "DxgKrnl/DpiDispatchClose/Stop", "DxgKrnl/DpiDispatchCreate/Start", "DxgKrnl/DpiDispatchCreate/Stop"}
W = {w for w in W if w.split("/", 1)[1].split("/")[0] not in skip}
ev, info = etw.read(path, W)
for n, t, p, tid, f in ev:
    s = (t - t0) / 1e7
    if a <= s < b:
        f.pop("__size", None)
        t2 = " ".join(f"{k}={v:#x}" if isinstance(v, int) and v > 0xFFFFFF else f"{k}={v}" for k, v in f.items() if v not in (0, [], "", b"\0" * 16) and k not in ("pDxgAdapter", "hAdapter"))
        print(f"{s * 1000:10.3f} {who.get(p, p):>8} {tid:>6} {n.split('/', 1)[1]:<34} {t2[:230]}")
