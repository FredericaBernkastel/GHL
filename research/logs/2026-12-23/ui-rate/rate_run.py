"""The rate of a pattern in the window, several programs in turn, with the machine sampled beside the runs.

    python rate_run.py OUTDIR ROUNDS NAME=EXE[|OWN ARGS] ... [--seconds S] [--settle S] [--size WxH] [--pattern FILE]
                       [--fit] [--gap S] [--no-smi] [-- ARGS COMMON TO ALL]

An own argument `env:NAME=VALUE` sets a variable for that program alone. The order of the programs is turned round every
round. What a run is judged by is the mean of the generations a second over the whole measured stretch, from the program's own line a second
(`ABSEC` in the scratch builds of 17 December, `ghl-ui: second` with `--zoom-plan 0:0` in the others). The summary's
`generations/s` is the session's figure of the last half second alone, and is printed beside it.

Sampled meanwhile: the card's clocks, state, load and temperature by one `nvidia-smi` for the batch (every 500 ms,
`smi.csv`), and the processors' load once a second, the program's own and the others' (`cpu.tsv`)."""
import ctypes, os, re, statistics, subprocess, sys, threading, time
from ctypes import wintypes

sys.path.insert(0, "C:/git/rust/hutton32-gpu/research/tools")
from awake import Keeper  # noqa: E402

MOVIE = "C:/git/rust/hutton32-gpu/research/hutton32-computer/32x32 movie/32x32 movie.mc"
K32 = ctypes.WinDLL("kernel32", use_last_error=True)
K32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
FT = wintypes.FILETIME


def val(f):
    return ((f.dwHighDateTime << 32) | f.dwLowDateTime) / 1e7


def system_busy():
    """Seconds of processor time spent busy since the start, over all processors."""
    i, k, u = FT(), FT(), FT()
    K32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u))
    return val(k) + val(u) - val(i)


def process_busy(handle):
    c, e, k, u = FT(), FT(), FT(), FT()
    if not K32.GetProcessTimes(handle, ctypes.byref(c), ctypes.byref(e), ctypes.byref(k), ctypes.byref(u)):
        return None
    return val(k) + val(u)


def option(args, name, default):
    if name in args:
        i = args.index(name)
        v = args[i + 1]
        del args[i:i + 2]
        return v
    return default


def flag(args, name):
    if name in args:
        args.remove(name)
        return True
    return False


def smi_of(path, t0, t1):
    """The card between two moments: medians of its clocks and the least and most of the graphics clock."""
    rows = []
    try:
        for line in open(path, encoding="utf-8", errors="replace"):
            f = [x.strip() for x in line.split(",")]
            if len(f) < 9:
                continue
            try:
                t = time.mktime(time.strptime(f[0].split(".")[0], "%Y/%m/%d %H:%M:%S")) + float("0." + f[0].split(".")[1])
                rows.append((t, f[1], float(f[2]), float(f[3]), float(f[4]), float(f[5]), float(f[6]), f[7], float(f[8])))
            except (ValueError, IndexError):
                pass
    except OSError:
        return {}
    rows = [r for r in rows if t0 <= r[0] <= t1]
    if not rows:
        return {}
    med = lambda k: statistics.median(r[k] for r in rows)
    return dict(clock=med(2), least=min(r[2] for r in rows), most=max(r[2] for r in rows), mem=med(3), load=med(4), temp=med(5), power=med(6), state="/".join(sorted({r[1] for r in rows})), why="/".join(sorted({r[7] for r in rows})))


def main():
    a = sys.argv[1:]
    common = []
    if "--" in a:
        common = a[a.index("--") + 1:]
        a = a[:a.index("--")]
    seconds, settle = float(option(a, "--seconds", "10")), option(a, "--settle", "4")
    size, pattern, gap = option(a, "--size", "2560x1440"), option(a, "--pattern", MOVIE), float(option(a, "--gap", "1"))
    fit, no_smi = flag(a, "--fit"), flag(a, "--no-smi")
    out, rounds = a[0], int(a[1])
    progs = [x.split("=", 1) for x in a[2:]]
    os.makedirs(out, exist_ok=True)
    smi, smi_path = None, os.path.join(out, "smi.csv")
    if not no_smi:
        smi = subprocess.Popen(["nvidia-smi", "--query-gpu=timestamp,pstate,clocks.gr,clocks.mem,utilization.gpu,temperature.gpu,power.draw,clocks_event_reasons.active,utilization.memory", "--format=csv,noheader,nounits", "-lms", "500"], stdout=open(smi_path, "ab"), stderr=subprocess.DEVNULL)
    keep = Keeper(quiet=True, log=os.path.join(out, "awake.tsv"))
    got = {n: [] for n, _ in progs}
    f = lambda pat, s: (re.search(pat, s) or [None, "nan"])[1]
    book = open(os.path.join(out, "runs.tsv"), "a", encoding="utf-8")
    cpu = open(os.path.join(out, "cpu.tsv"), "a", encoding="utf-8")
    try:
        for r in range(rounds):
            for n, e in (progs if r % 2 == 0 else progs[::-1]):
                exe, _, own = e.partition("|")
                own = own.split()
                env = dict(os.environ)
                for t in [t for t in own if t.startswith("env:")]:
                    k, _, v = t[4:].partition("=")
                    env[k] = v
                own = [t for t in own if not t.startswith("env:")]
                tag = f"{n}-{r}"
                while os.path.exists(f"{out}/{tag}.txt"):
                    tag += "x"
                time.sleep(gap)
                keep.ensure_on()
                mark = keep.mark()
                cmd = [exe] + ([pattern] if pattern != "none" else []) + ["--measure", f"{seconds:g}", "--settle-at-most", settle, "--size", size, "--log", f"{out}/{tag}.tsv"] + ([] if fit else ["--one", "--zoom-plan", "0:0"]) + own + common
                t0 = time.time()
                p = subprocess.Popen(cmd, stdout=open(f"{out}/{tag}.out", "wb"), stderr=open(f"{out}/{tag}.err", "wb"), env=env)
                loads = []
                b0, o0, m0 = system_busy(), 0.0, time.perf_counter()
                while True:
                    try:
                        p.wait(1.0)
                        ended = True
                    except subprocess.TimeoutExpired:
                        ended = False
                    b1, o1, m1 = system_busy(), process_busy(int(p._handle)), time.perf_counter()
                    if o1 is None:
                        o1 = o0
                    if m1 - m0 > 0.3:
                        loads.append((time.time(), (o1 - o0) / (m1 - m0), (b1 - b0 - (o1 - o0)) / (m1 - m0)))
                        cpu.write(f"{loads[-1][0]:.1f}\t{tag}\t{loads[-1][1]:.2f}\t{loads[-1][2]:.2f}\n")
                    b0, o0, m0 = b1, o1, m1
                    if ended:
                        break
                    if time.time() - t0 > seconds + 90:
                        p.kill()
                t1 = time.time()
                cpu.flush()
                s = " ".join(cmd) + "\n" + open(f"{out}/{tag}.out", encoding="utf-8", errors="replace").read() + open(f"{out}/{tag}.err", encoding="utf-8", errors="replace").read()
                open(f"{out}/{tag}.txt", "w", encoding="utf-8").write(s)
                os.remove(f"{out}/{tag}.out"), os.remove(f"{out}/{tag}.err")
                sec = [(int(x[1]), int(x[2]), float(x[3]), x[4]) for x in (l.split("\t") for l in s.splitlines()) if x[0] == "ABSEC"]
                if not sec:
                    for l in s.splitlines():
                        m = re.match(r"ghl-ui: second\t(\d+)\t.*?frames (\d+)\tgenerations/s ([0-9.e+-]+)\tholder ([^\t]+)", l)
                        if m:
                            sec.append((int(m[1]), int(m[2]), float(m[3]), m[4]))
                rates = [x[2] for x in sec]
                mid = statistics.median(rates) if rates else 0
                clean = [x[2] for x in sec if x[3] == "shared-tile kernel" and x[2] >= 0.6 * mid]
                # (the measured stretch: its last `seconds` before the program ended)
                during = [x for x in loads if t1 - seconds - 1.5 <= x[0] <= t1 - 0.5]
                card = {} if no_smi else smi_of(smi_path, t1 - seconds - 1.0, t1 - 0.7)
                g = f(r"on the GPU \(median/p99 ms\): (.*)", s)
                row = dict(
                    clean=statistics.fmean(clean) if clean else float("nan"), dropped=len(rates) - len(clean),
                    mean=statistics.fmean(rates) if rates else float("nan"), last=float(f(r"generations/s ([0-9.e+]+)\tholder [^\t]*\t(?:frame|over)", s) if "frame thread" in s else "nan"),
                    fps=float(f(r"\tfps ([0-9.]+)", s)), work=float(f(r"work median ([0-9.]+)", s)), late=float(f(r"over 3 ms ([0-9.]+)", s)),
                    stills=f(r"stills over 20 ms ([0-9]+)", s), still=f(r"longest still ([0-9.]+)", s), holders="/".join(sorted({x[3] for x in sec})), switches=f(r"holder switches ([0-9]+)", s),
                    own=statistics.fmean(x[1] for x in during) if during else float("nan"), others=statistics.fmean(x[2] for x in during) if during else float("nan"),
                    clock=card.get("clock", float("nan")), least=card.get("least", float("nan")), mem=card.get("mem", float("nan")), load=card.get("load", float("nan")), temp=card.get("temp", float("nan")), power=card.get("power", float("nan")), state=card.get("state", "?"), why=card.get("why", "?"), gpu=re.sub(r"([0-9.]+)/[0-9.]+/([0-9.]+)", r"\2", g) if re.search(r"/[0-9.]+/", g) else re.sub(r"/[0-9.]+", "", g), bad=keep.bad_since(mark))
                got[n].append(row)
                row["cpu"] = "finish " + f(r" finish ([0-9.]+)", s) + " submit " + f(r" submit ([0-9.]+)", s) + " present " + f(r" present ([0-9.]+)", s)
                row["frame"] = float(f(r" frame [0-9.]+/[0-9.]+/([0-9.]+)", s))
                book.write("\t".join([tag, f"{t0:.0f}", f"{row['mean']:.0f}", " ".join(f"{x / 1e3:.1f}" for x in rates)] + [f"{k}={v:.3g}" if isinstance(v, float) else f"{k}={v}" for k, v in row.items() if k != "mean"]) + "\n")
                book.flush()
                print(f"{tag:14} {row['mean'] / 1e3:6.1f}k  [{' '.join(f'{x / 1e3:.0f}' for x in rates)}]  last {row['last'] / 1e3:.0f}k fps {row['fps']:.0f} work {row['work']:.2f} late {row['late']:.1f}% still {row['still']} ({row['stills']}) sw {row['switches']} | cpu own {row['own']:.2f} others {row['others']:.2f} | card {row['clock']:.0f} ({row['least']:.0f}) mem {row['mem']:.0f} load {row['load']:.0f}% {row['temp']:.0f}C {row['state']} | {row['gpu']} | {row['cpu']}{' | ' + row['holders'] if row['holders'] != 'shared-tile kernel' else ''}{' | BAD ' + str(row['bad']) if row['bad'] else ''}", flush=True)
    finally:
        keep.close()
        if smi:
            smi.kill()
    med = lambda rows, k: statistics.median(x[k] for x in rows)
    print("(a run's mean over the seconds held by the shared-tile kernel, those of 60 % or more of its median second)")
    base = None
    for n, rows in got.items():
        rows = [x for x in rows if x["mean"] == x["mean"]]
        if not rows:
            continue
        m = med(rows, "mean")
        base = base or m
        c = med(rows, "clean")
        cbase = c if n == progs[0][0] else cbase
        print(f"{n:12} mean over the run, median of {len(rows)}: {m / 1e3:.1f}k ({min(x['mean'] for x in rows) / 1e3:.1f} to {max(x['mean'] for x in rows) / 1e3:.1f}), {100 * m / base - 100:+.1f} %; clean {c / 1e3:.1f}k {100 * c / cbase - 100:+.1f} % ({sum(x['dropped'] for x in rows)} s left out); last half second {med(rows, 'last') / 1e3:.1f}k; fps {med(rows, 'fps'):.0f}; work {med(rows, 'work'):.2f} ms; over 3 ms {med(rows, 'late'):.1f} %; own cpu {med(rows, 'own'):.2f}, others {med(rows, 'others'):.2f} cores; clock {med(rows, 'clock'):.0f}; a frame on the card {med(rows, 'frame'):.3f} ms")


main()
