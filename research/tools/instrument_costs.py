"""What each instrument and overlay of the window costs: timing runs of the real program with one
instrument on at a time, against the same run with none (ui/spec.html, Overlays: what each one costs;
Probe and instruments).

    python research/tools/instrument_costs.py run [--seconds 15] [--only RE] [--label NAME]
    python research/tools/instrument_costs.py report [--label NAME]
    python research/tools/instrument_costs.py causes [--minutes 5] [--label NAME]
    python research/tools/instrument_costs.py run --set visuals [--seconds 15] [--only RE] [--label NAME]

What is measured. Every case is `ghl-ui --measure SECONDS --settle-at-most 2 --size 1920x1080` on one
of three universes, with one overlay on (`--overlays LETTER`) or one panel open (`--panels NAME`), or
none (the baseline), or all of them together. The run's summary line (ui/src/platform.rs, `report`)
gives, over its measured stretch:

  frames a second, and while there was something new to draw; each frame's lateness (median, p99,
  worst, the share over 3 ms); the frames thread's own work in a frame (median, p99); each overlay's
  mean time on the session's thread (the session times every layer, `Layer::took`) and on the frames
  thread (its marks turned into what is drawn); and on standard error the GPU's passes (median/p99:
  the gather, the light, egui's pass, where the cells, the overlays and the chrome are drawn, the
  last pass).

An overlay's cost is read two ways: its own times (the session's thread, the frames thread), and the
difference of the frames thread's work and of egui's pass on the GPU from the baseline. A panel's
cost is the difference alone: what it adds to a frame's work and to egui's pass.

The universes: the default preset (the 8-bit counter, Hutton32b, on the host's recursion at full
speed), a soup of Life 512 cells a side at full speed, and a soup of Life of the window's size at one
generation a frame (plain cells or the GPU). With the display at 500 Hz a frame has 2 ms.

The logs: research/logs/DATE/instrument-costs/LABEL/: per case its summary line (.tsv) and what the
program said (.err), awake.tsv (the display kept on), run-*.json (machine.py: the source, the
programs, the machine), and summary.tsv, the table `report` prints.

Run it with nothing else on the machine: some 14 minutes for the three universes at 15 s a case.

`--set visuals` measures the visuals of phase 4 (ui/spec.html, Visuals, in general: its cost and its
rate) in place of the overlays and panels: each built visual open alone at the step it opens at and
maximized (`--panels ITEM` and `ITEM:max`), against the same run with none, on squares.rle (the
drawings' universe, Hutton32 on the computer of the paper's figures) and on the counter. The summary
line's `visuals (session/aside/draw ms, data)` gives each one's means: its fetch on the session's
thread (the run's own), its work on a thread beside the run, its drawing on the frames thread, and
how often new data came. Some 9 minutes at 15 s a case.

`causes` is the end of phase 3 (ui/spec.html, Phases): two timing runs of `--minutes` each at full
speed (the counter, and a soup of 512 cells a side, where the recursion reclaims and races), with
the panel Frames open, whose summaries say how many frames were late and how many of them the window
could name the cause of (`late frames N, with a cause M (...)`): all of them, for the phase to end.
"""
import argparse
import datetime
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import awake  # noqa: E402
import machine  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
EXE = os.path.join(ROOT, "ui", "target", "release", "ghl-ui.exe")

UNIVERSES = [
    ("counter", []),
    ("soup512", ["--soup", "512"]),
    ("soupframe", ["--soup", "1920x1080", "--one", "--stride", "0"]),
]

# (case, extra arguments): the baseline, an overlay a case, a panel a case, all of either
OVERLAYS = [("box", "b"), ("tiles", "t"), ("events", "e"), ("nodes", "n"), ("grid", "g"), ("hits", "h"), ("changed", "d")]
PANELS = ["frames", "engines", "probe", "log"]
CASES = (
    [("base", [])]
    + [(f"overlay-{n}", ["--overlays", k]) for n, k in OVERLAYS]
    + [(f"panel-{p}", ["--panels", p]) for p in PANELS]
    + [("overlays-all", ["--overlays", "".join(k for _, k in OVERLAYS)]), ("panels-all", ["--panels", ",".join(PANELS)])]
)


# the visuals built, by their items (ui/src/vis.rs), and the universes they are measured on
VISUALS = ["visrule.cells", "visrule.rows", "visrule.planes", "visrule.word", "visrule.gate", "visrule.share", "visrule.paths", "visrule.table"]
SQUARES = os.path.join(ROOT, "research", "hutton32-computer", "misc", "squares.rle")
VIS_UNIVERSES = [("squares", [SQUARES]), ("counter", [])]
VIS_CASES = [("base", [])] + [(f"{v}{'-max' if m else ''}", ["--panels", v + (":max" if m else "")]) for v in VISUALS for m in (False, True)]


def sets(a):
    """The universes and the cases of the set asked for."""
    return (VIS_UNIVERSES, VIS_CASES) if a.set == "visuals" else (UNIVERSES, CASES)


def visual_costs(line):
    m = re.search(r"visuals \(session/aside/draw ms, data\) ([^\t]*)", line)
    if not m or m.group(1).strip() == "none":
        return ""
    return m.group(1).strip()


def out_dir(label):
    d = os.path.join(ROOT, "research", "logs", datetime.date.today().isoformat(), "instrument-costs", label)
    os.makedirs(d, exist_ok=True)
    return d


def field(line, key):
    m = re.search(re.escape(key) + r"\s+([-+0-9.e]+)", line)
    return float(m.group(1)) if m else None


def work(line):
    m = re.search(r"frame thread's work median ([0-9.]+) ms, p99 ([0-9.]+) ms", line)
    return (float(m.group(1)), float(m.group(2))) if m else (None, None)


def egui_gpu(err):
    m = re.search(r" egui ([0-9.]+)/([0-9.]+)", err)
    return (float(m.group(1)), float(m.group(2))) if m else (None, None)


def overlay_costs(line):
    m = re.search(r"overlays \(session/draw ms\) ([^\t]*)", line)
    if not m or m.group(1).strip() == "none":
        return {}
    out = {}
    for part in m.group(1).split(","):
        name, _, nums = part.strip().rpartition(" ")
        s, _, d = nums.partition("/")
        out[name] = (float(s), float(d))
    return out


def late(line):
    m = re.search(r"late frames ([0-9]+), with a cause ([0-9]+)( \(([^)]*)\))?", line)
    return (int(m.group(1)), int(m.group(2)), m.group(4) or "") if m else (None, None, "")


def causes(a):
    out = out_dir(a.label)
    rec_name, rec = machine.run_record(out, "instrument-causes", {"ghl-ui": EXE}, {"minutes": a.minutes})
    print(f"instrument-causes: {machine.line(rec)}; {rec_name}", flush=True)
    keeper = awake.Keeper(log=os.path.join(out, "awake-causes.tsv"))
    secs = int(a.minutes * 60)
    for uname, uargs in UNIVERSES[:2]:
        keeper.wait_usable()
        mark = keeper.mark()
        name = f"causes-{uname}"
        log = os.path.join(out, name + ".tsv")
        if os.path.exists(log):
            os.remove(log)
        cmd = [EXE, "--size", "1920x1080", "--measure", str(secs), "--settle-at-most", "2", "--panels", "frames", "--log", log] + uargs
        # (a window that hangs is killed at the timeout and noted as such; the batch goes on)
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=secs + 300)
            code, said = p.returncode, (p.stdout or "") + (p.stderr or "")
        except subprocess.TimeoutExpired as e:
            code, said = f"killed after {secs + 300} s (hung)", (e.stdout or "") + (e.stderr or "")
            said = said.decode("utf-8", "replace") if isinstance(said, bytes) else said
        with open(os.path.join(out, name + ".err"), "w", encoding="utf-8") as f:
            f.write(" ".join(cmd) + "\n" + said + (f"\nHUNG: {code}\n" if isinstance(code, str) else ""))
        line = open(log, encoding="utf-8").read().strip() if os.path.exists(log) else ""
        n, m, words = late(line)
        bad = keeper.bad_since(mark)
        print(f"  {name:20s} exit {code}  late frames {n}, with a cause {m}  {words}" + (f"  DISPLAY: {bad}" if bad else ""), flush=True)


def run(a):
    out = out_dir(a.label)
    rec_name, rec = machine.run_record(out, "instrument-costs", {"ghl-ui": EXE}, {"seconds": a.seconds})
    print(f"instrument-costs: {machine.line(rec)}; {rec_name}", flush=True)
    keeper = awake.Keeper(log=os.path.join(out, "awake.tsv"))
    universes, cases = sets(a)
    for uname, uargs in universes:
        for case, cargs in cases:
            name = f"{uname}-{case}"
            if a.only and not re.search(a.only, name):
                continue
            keeper.wait_usable()
            mark = keeper.mark()
            log = os.path.join(out, name + ".tsv")
            if os.path.exists(log):
                os.remove(log)
            cmd = [EXE, "--size", "1920x1080", "--measure", str(a.seconds), "--settle-at-most", "2", "--log", log] + uargs + cargs
            t0 = time.time()
            # (a window that hangs is killed at the timeout and noted as such; the batch goes on)
            try:
                p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=a.seconds + 120)
                code, said = p.returncode, (p.stdout or "") + (p.stderr or "")
            except subprocess.TimeoutExpired as e:
                code, said = f"killed after {a.seconds + 120} s (hung)", (e.stdout or "") + (e.stderr or "")
                said = said.decode("utf-8", "replace") if isinstance(said, bytes) else said
            with open(os.path.join(out, name + ".err"), "w", encoding="utf-8") as f:
                f.write(" ".join(cmd) + "\n" + said + (f"\nHUNG: {code}\n" if isinstance(code, str) else ""))
            bad = keeper.bad_since(mark)
            line = open(log, encoding="utf-8").read().strip() if os.path.exists(log) else ""
            print(f"  {name:28s} {time.time() - t0:5.1f} s  exit {code}  fps {field(line, 'fps')}  work {work(line)}" + (f"  DISPLAY: {bad}" if bad else ""), flush=True)
    report(a)


def report(a):
    out = out_dir(a.label)
    rows = []
    universes, cases = sets(a)
    for uname, _ in universes:
        base = None
        for case, _ in cases:
            name = f"{uname}-{case}"
            log, err = os.path.join(out, name + ".tsv"), os.path.join(out, name + ".err")
            if not os.path.exists(log):
                continue
            line = open(log, encoding="utf-8").read()
            e = open(err, encoding="utf-8").read() if os.path.exists(err) else ""
            w, w99 = work(line)
            g, g99 = egui_gpu(e)
            r = {
                "universe": uname, "case": case, "fps": field(line, "fps"), "fps_drawing": field(line, "fps while drawing"),
                "late_p99": field(line, "p99"), "late_worst": field(line, "worst"), "over3": field(line, "over 3 ms"),
                "work": w, "work_p99": w99, "egui_gpu": g, "egui_gpu_p99": g99, "overlays": overlay_costs(line),
                "gens": field(line, "generations/s"), "visuals": visual_costs(line),
            }
            if case == "base":
                base = r
            if base and w is not None and base["work"] is not None:
                r["work_added"] = w - base["work"]
            if base and g is not None and base["egui_gpu"] is not None:
                r["egui_added"] = g - base["egui_gpu"]
            if base and r["gens"] and base["gens"]:
                r["gens_lost"] = 1 - r["gens"] / base["gens"]
            rows.append(r)
    cols = ["universe", "case", "fps", "fps_drawing", "late_p99", "late_worst", "over3", "work", "work_p99", "work_added", "egui_gpu", "egui_gpu_p99", "egui_added", "gens", "gens_lost", "overlays", "visuals"]
    with open(os.path.join(out, "summary.tsv"), "w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join("" if r.get(c) is None else (f"{r[c]:.3f}" if isinstance(r[c], float) else str(r[c])) for c in cols) + "\n")
    for r in rows:
        ov = "; ".join(f"{k} {s:.3f}+{d:.3f} ms" for k, (s, d) in r["overlays"].items())
        print(
            f"{r['universe']:10s} {r['case']:16s} fps {r['fps']}  work {r['work']} (+{r.get('work_added', 0) or 0:.3f})"
            f"  egui on the GPU {r['egui_gpu']} (+{r.get('egui_added', 0) or 0:.3f})  generations/s {r['gens']} (lost {100 * (r.get('gens_lost') or 0):.1f} %)"
            + (f"  {ov}" if ov else "") + (f"  {r['visuals']}" if r["visuals"] else "")
        )


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["run", "report", "causes"])
    ap.add_argument("--minutes", type=float, default=5.0)
    ap.add_argument("--seconds", type=int, default=15)
    ap.add_argument("--only")
    ap.add_argument("--label", default="v1")
    ap.add_argument("--set", choices=["instruments", "visuals"], default="instruments")
    a = ap.parse_args()
    if a.what == "run":
        run(a)
    elif a.what == "causes":
        causes(a)
    else:
        report(a)


if __name__ == "__main__":
    main()
