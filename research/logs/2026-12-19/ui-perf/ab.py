"""Interleaved A/B timing of ghl-ui builds: HEAD against the baseline (e22fa8d's UI on HEAD's engine),
plus HEAD with the halo, the ground or the lattice off, on a few universes.

    python ab.py run --label NAME [--rounds 3] [--seconds 10] [--only RE] [--variants RE]
    python ab.py report --label NAME
"""
import argparse
import os
import re
import statistics
import subprocess
import sys
import time

ROOT = "C:/git/rust/hutton32-gpu"
sys.path.insert(0, os.path.join(ROOT, "research", "tools"))
import awake  # noqa: E402
import machine  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
BIN = os.path.join(HERE, "bin")
SQUARES = os.path.join(ROOT, "research", "hutton32-computer", "misc", "squares.rle")
BLOCK = os.path.join(HERE, "block.rle")
COUNTER = os.path.join(ROOT, "research", "patterns", "presets", "hutton32b_8bit_counter.rle")
ALONE = ["--panels", "none"]
SOUPFRAME = ["--soup", "1920x1080", "--one", "--stride", "0"]

UNIVERSES = [
    ("counter", [COUNTER, "--stride", "10"]),
    ("squares", [SQUARES]),
    ("soupframe", SOUPFRAME),
    ("still", [BLOCK]),
    ("counter.alone", [COUNTER, "--stride", "10"] + ALONE),
    ("squares.alone", [SQUARES] + ALONE),
    ("soupframe.alone", SOUPFRAME + ALONE),
    ("soup512", ["--soup", "512"]),
]
# (variant, exe, extra arguments)
VARIANTS = [
    ("head", "head", []),
    ("base", "base", []),
    ("head-nohalo", "head", ["--no-halo"]),
    ("head-noground", "head", ["--no-ground"]),
    ("head-nogrid", "head", ["--no-grid"]),
    ("head-none", "head", ["--no-halo", "--no-ground", "--no-grid"]),
    ("headprof", "headprof", []),
    ("fix", "fix", []),
    ("fix-nohalo", "fix", ["--no-halo"]),
]
# the universes measured with HEAD's attribution variants too; the rest with head and base alone
ATTRIBUTED = {"counter", "squares", "soupframe", "still"}


def out_dir(label):
    d = os.path.join(HERE, "logs", label)
    os.makedirs(d, exist_ok=True)
    return d


def cpu_seconds(p):
    """The CPU time (user + kernel) the finished process took, in seconds (GetProcessTimes)."""
    import ctypes
    from ctypes import wintypes
    ft = [wintypes.FILETIME() for _ in range(4)]
    ok = ctypes.windll.kernel32.GetProcessTimes(wintypes.HANDLE(int(p._handle)), *[ctypes.byref(f) for f in ft])
    if not ok:
        return float("nan")

    def v(f):
        return (f.dwHighDateTime << 32 | f.dwLowDateTime) / 1e7

    return v(ft[2]) + v(ft[3])


def num(line, key):
    m = re.search(re.escape(key) + r"\s+([-+0-9.e]+)", line)
    return float(m.group(1)) if m else None


def parse(line, err):
    r = {}
    for k, key in [("frames", "frames"), ("fps", "fps"), ("late_med", "median"), ("late_p99", "p99"), ("late_worst", "worst"),
                   ("over3", "over 3 ms"), ("gens", "generations/s"), ("idle", "idle"), ("fps_drawing", "fps while drawing")]:
        r[k] = num(line, key)
    m = re.search(r"frame thread's work median ([0-9.]+) ms, p99 ([0-9.]+) ms", line)
    if m:
        r["work"], r["work_p99"] = float(m.group(1)), float(m.group(2))
    m = re.search(r"panels ([^\t]*)", line)
    r["panels"] = m.group(1).strip() if m else ""
    m = re.search(r"sections \(median/p99/longest ms\): ([^;]*);", err)
    if m:
        for name, a, b, c in re.findall(r"([a-z' ]+?) ([0-9.]+)/([0-9.]+)/([0-9.]+)", m.group(1)):
            r["sec_" + name.strip().replace("'s ", "_").replace(" ", "_")] = float(a)
    m = re.search(r"egui's builds \(median/p99/longest ms, count, total ms\) ([0-9.]+)/([0-9.]+)/([0-9.]+) (\d+) ([0-9.]+)", err)
    if m:
        r["egui_build"], r["egui_build_p99"] = float(m.group(1)), float(m.group(2))
        secs = num(err, "--measure") or 10.0
        r["egui_builds_s"] = int(m.group(4)) / secs
        r["egui_busy"] = float(m.group(5)) / (secs * 1000.0)
    m = re.search(r"process CPU ([0-9.]+) s over ([0-9.]+) s wall", err)
    if m:
        r["cpu"] = float(m.group(1)) / float(m.group(2))
    m = re.search(r"on the GPU \(median/p99 ms\): ([^\n]*)", err)
    if m:
        for name, a, b in re.findall(r"([a-z]+) ([0-9.]+)/([0-9.]+)", m.group(1)):
            r["gpu_" + name] = float(a)
            r["gpu_" + name + "_p99"] = float(b)
    return r


def run(a):
    out = out_dir(a.label)
    exes = {k: os.path.join(BIN, k + ".exe") for k in ("head", "base", "headprof", "fix")}
    rec_name, rec = machine.run_record(out, "ui-perf-ab", exes, {"seconds": a.seconds, "rounds": a.rounds})
    print(f"ui-perf-ab: {machine.line(rec)}; {rec_name}", flush=True)
    keeper = awake.Keeper(log=os.path.join(out, "awake.tsv"))
    universes = [u for u in UNIVERSES if not a.only or re.search(a.only, u[0])]
    variants = [v for v in VARIANTS if not a.variants or re.search(a.variants, v[0])]
    for rnd in range(a.rounds):
        for uname, uargs in universes:
            vs = [v for v in variants if uname in ATTRIBUTED or v[0] in ("head", "base", "headprof", "fix")]
            order = vs if (rnd % 2 == 0) else list(reversed(vs))
            for vname, exe, vargs in order:
                name = f"{uname}-{vname}-r{rnd}"
                keeper.wait_usable()
                mark = keeper.mark()
                log = os.path.join(out, name + ".tsv")
                if os.path.exists(log):
                    os.remove(log)
                cmd = [exes[exe], "--size", "1920x1080", "--measure", str(a.seconds), "--settle-at-most", "2", "--log", log] + uargs + vargs
                t0 = time.time()
                p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace")
                try:
                    so, se = p.communicate(timeout=a.seconds + 120)
                    code, said = p.returncode, (so or "") + (se or "")
                except subprocess.TimeoutExpired:
                    p.kill()
                    so, se = p.communicate()
                    code, said = "hung", (so or "") + (se or "")
                wall = time.time() - t0
                cpu = cpu_seconds(p)
                with open(os.path.join(out, name + ".err"), "w", encoding="utf-8") as f:
                    f.write(" ".join(cmd) + "\n" + said + f"\nprocess CPU {cpu:.3f} s over {wall:.3f} s wall\n")
                bad = keeper.bad_since(mark)
                if bad:
                    with open(os.path.join(out, name + ".bad"), "w", encoding="utf-8") as f:
                        f.write(bad)
                line = open(log, encoding="utf-8").read().strip() if os.path.exists(log) else ""
                r = parse(line, said)
                print(f"  {name:32s} {wall:5.1f} s exit {code} fps {r.get('fps')} drawing {r.get('fps_drawing')} "
                      f"work {r.get('work')}/{r.get('work_p99')} egui {r.get('gpu_egui')} late p99 {r.get('late_p99')}" + (f" DISPLAY: {bad}" if bad else ""), flush=True)
    keeper.close()
    report(a)


KEYS = ["fps", "fps_drawing", "idle", "late_med", "late_p99", "over3", "work", "work_p99", "sec_lock", "sec_upload", "sec_compute",
        "sec_draw", "sec_submit", "sec_after", "gpu_gather", "gpu_light", "gpu_egui", "gpu_egui_p99", "gpu_last", "gpu_halo", "gens", "cpu",
        "egui_build", "egui_build_p99", "egui_builds_s", "egui_busy"]


def report(a):
    out = out_dir(a.label)
    rows = {}
    for f in sorted(os.listdir(out)):
        m = re.match(r"(.+?)-(head(?:-\w+)?|headprof|base|fix(?:-\w+)?)-r(\d+)\.tsv$", f)
        if not m or os.path.exists(os.path.join(out, f[:-4] + ".bad")):
            continue
        line = open(os.path.join(out, f), encoding="utf-8").read()
        err = open(os.path.join(out, f[:-4] + ".err"), encoding="utf-8").read()
        rows.setdefault((m.group(1), m.group(2)), []).append(parse(line, err))
    unames = [x[0] for x in UNIVERSES]
    vnames = [x[0] for x in VARIANTS]
    lines = []
    for (u, v), rs in sorted(rows.items(), key=lambda kv: (unames.index(kv[0][0]) if kv[0][0] in unames else 99, vnames.index(kv[0][1]))):
        cells = []
        for k in KEYS:
            vals = [r[k] for r in rs if r.get(k) is not None]
            if not vals:
                cells.append(f"{k} -")
                continue
            med = statistics.median(vals)
            cells.append(f"{k} {med:.4g}" + (f" [{min(vals):.4g}-{max(vals):.4g}]" if len(vals) > 1 else ""))
        lines.append(f"{u:16s} {v:14s} n={len(rs)} " + "  ".join(cells) + f"  panels: {rs[0].get('panels')}")
    text = "\n".join(lines)
    print(text)
    with open(os.path.join(out, "summary.txt"), "w", encoding="utf-8") as f:
        f.write(text + "\n")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("what", choices=["run", "report"])
    ap.add_argument("--label", default="ab1")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--seconds", type=int, default=10)
    ap.add_argument("--only")
    ap.add_argument("--variants")
    a = ap.parse_args()
    if a.what == "run":
        run(a)
    else:
        report(a)


if __name__ == "__main__":
    main()
