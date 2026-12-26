"""Every switching of the refresh interrupt in a recording: how long after the last 'off' the 'on' came, and whether a refresh followed it. race.py FILE.etl [RECORD.json]"""
import bisect, statistics, sys
import etw
W = {"DxgKrnl/DdiControlInterrupt2", "DxgKrnl/VSyncInterrupt", "DxgKrnl/VSyncWaiterChange", "DxgKrnl/WaitForVerticalBlankEventInternal"}
for path in sys.argv[1:]:
    ev, info = etw.read(path, W)
    m = etw.manifest()
    sec = lambda t: (t - ev[0][1]) / 1e7
    irq = [t for n, t, *_ in ev if n.endswith("VSyncInterrupt")]
    ctl = [(t, f.get("VsyncState"), p, tid) for n, t, p, tid, f in ev if n.endswith("DdiControlInterrupt2")]
    span = sec(ev[-1][1])
    rows = []
    for i, (t, s, p, tid) in enumerate(ctl):
        if s != 0 or i == 0 or ctl[i - 1][1] == 0: continue
        off2 = next((c for c in reversed(ctl[max(0, i - 3):i]) if c[1] == 2), None); off1 = next((c for c in reversed(ctl[max(0, i - 3):i]) if c[1] == 1), None)
        j = bisect.bisect_right(irq, t); nxt = irq[j] if j < len(irq) else None
        last = irq[j - 1] if j else None
        rows.append(dict(at=sec(t), off=(t - off2[0]) / 10 if off2 else None, off1=(t - off1[0]) / 10 if off1 else None, wait=(nxt - t) / 1e4 if nxt else None, since=(t - last) / 1e4 if last else None))
    lost = [r for r in rows if (r["wait"] is None and sec(ev[-1][1]) - r["at"] > 0.1) or (r["wait"] or 0) > 20]
    good = [r for r in rows if r not in lost]
    offs = sorted(r["off"] for r in good if r["off"] is not None)
    print(f"{path.split('/')[-1]}: {span:.1f} s, {len(irq)} refresh interrupts, switched on {len(rows)} times ({len(rows) / span:.0f} a second), lost {len(lost)}")
    if offs: print("   from 'off' to 'on', us, where it worked: least", offs[0], "1%", round(offs[len(offs) // 100]), "10%", round(offs[len(offs) // 10]), "median", round(statistics.median(offs)), "most", round(offs[-1]))
    for lim in (40, 60, 80, 100, 110, 120, 150, 200, 300, 500): print(f"      under {lim} us: {sum(o < lim for o in offs)} worked, {sum((r['off'] or 1e9) < lim for r in lost)} lost", end=";" if lim != 500 else "\n")
    for r in lost: print("   lost:", {k: v if v is None else round(v, 3) for k, v in r.items()})
