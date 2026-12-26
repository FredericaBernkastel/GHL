"""The stretches without a refresh interrupt in a recording, and what came in the 40 ms before each and before its end: gaps.py FILE.etl RECORD.json"""
import json, sys
import etw
path, rec = sys.argv[1], json.load(open(sys.argv[2]))[-1]; pid, rows = rec["pid"], rec["rows"]
who = {pid: "GHL", 1492: "dwm", 14660: "claude", 5040: "explorer", 0: "irq", 4: "sys", 12224: "taskmgr"}
t0 = min(q - (s + 1) * 1e7 for s, f, q, *_ in rows if f > 100)
m = etw.manifest(); W = {etw.name_of(e) for e in m.values()}
no = ("QueuePacket", "DmaPacket", "SignalSynch", "GetDeviceState", "WaitForSynchronizationObject", "UnwaitCpuWaiter", "WorkerThread", "DpiDispatch", "MonitoredFence", "PagingPreparation", "ReportSync", "SetInterruptTarget", "ETWGUID", "VSyncSmoothened", "BlockThread", "ProcessStatus", "Paging", "VidMm", "MILEVENT", "Profile")
W = {w for w in W if not any(x in w for x in no) or "PresentQueuePacket" in w}
ev, info = etw.read(path, W)
irq = [t for n, t, *_ in ev if n.endswith("VSyncInterrupt")]
for a, b in zip(irq, irq[1:]):
    if b - a < 3e5: continue
    print(f"\n===== no refresh interrupt from {(a - t0) / 1e7:.4f} s to {(b - t0) / 1e7:.4f} s: {(b - a) / 1e7:.3f} s; its last events and the first after")
    for n, t, p, tid, f in ev:
        if b - 1.2e5 <= t <= b + 3e4:
            f.pop("__size", None); t2 = " ".join(f"{k}={v:#x}" if isinstance(v, int) and v > 0xFFFFFF else f"{k}={v}" for k, v in f.items() if v not in (0, [], "", b"\0" * 16) and k not in ("pDxgAdapter", "hAdapter"))
            print(f"{(t - t0) / 1e4:11.3f} {who.get(p, p):>8} {tid:>6} {n:<44} {t2[:200]}")
