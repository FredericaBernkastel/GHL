"""bench-ui: how far the window gets in a fixed time, pattern by pattern, against Golly.

    python research/tools/bench_ui.py suite [--write]
    python research/tools/bench_ui.py golly  [--only RE] [--jobs N] [--force]
    python research/tools/bench_ui.py warm   [--only RE]
    python research/tools/bench_ui.py ui     --label NAME [--only RE] [--force]
    python research/tools/bench_ui.py report --label NAME [--against NAME]

    common: [--seconds 60] [--memory 512] [--size 1920x1080] [--suite FILE]

What is measured. Every case is one pattern played for a fixed time (60 s) with a fixed memory
budget (512 MB: Golly's own default for its hash tables, and the window's setting "as Golly has
it"), and the figure is the generations reached in that time:

  the window   `ghl-ui PATTERN --bench 60 --memory 512`: the real program, its window on the
               display, the pattern fitted to it as after File > Open, play at the highest speed.
               Play is asked for half a second after the window's first frame, and the clock
               starts with it (the window's start is no more the run's than Golly's load is);
               the generation counted is the one a frame showed. The window is as shipped (a
               timing run does not read a person's settings).
  Golly        `bgolly -b -q -2 -M 512`: Golly 5.1's command-line program with each algorithm that
               runs the rule (HashLife and QuickLife for a Life-like rule, JvN for the von Neumann
               family built into Golly, RuleLoader for a rule file), its steps doubling as in
               Golly's hyperspeed (1, 1, 2, 4, ...: the policy that reaches the furthest where
               hashing pays, and within a factor of two of any other where it does not). The clock
               starts at its first line, after the pattern is read; the run is ended after the same
               seconds. The generation counted is the last one it printed within them. A pattern
               that says its own generation is given to it without that line (its -m is a
               generation, not a count).

Golly's steps double, so its count is a power of two (plus where it started) and may be up to half
of what a finer policy would reach. The comparison that does not have that flaw is made at equal
work: the largest power of two of generations that both reached, and each program's time to it (the
window notes the time every power of two was first shown). Both are reported.

A run that reaches 2^62 generations ends there (the window's counter has 64 bits). The time at
equal work is taken at 2^61 at the most (`TIME_LOG2`): the last power of two that both programs
pass in full flight. The window meets the end of its time exactly only by ever shorter steps.

The suite (research/tools/bench_ui.tsv, written by `suite --write`): every rule of the patterns known
here (those of bench-xl: Golly's collection, the repositories research/patterns/external.tsv names,
research/patterns), and for each rule at most eight patterns. Where a rule has more, the choice is by
size and spread: the patterns in the order of their files' sizes, the largest first, one a folder
until every folder has given one, then a second from each, and so on. A few patterns are always in
(MUST: the ones a person named).

The logs, for later analysis, are per case and per second (research/logs/DATE/bench-ui/LABEL/):

  cases/ID.seconds.tsv   one row a second: the generation shown and the generations of that second,
                         the frames drawn (a frame is drawn only when something new is shown), the
                         longest late gap between two frames (from the later of the frame before and
                         the frames thread's wake from a wait with nothing to draw; the plain gap
                         while frames follow one another), the ms the frames thread waited with
                         nothing new to draw (idle_ms; logs before 2026-12-12 have none, and their
                         gap is the plain gap), the longest the generation stood still, who held
                         the universe, the engine of the last stride and its
                         length, the races so far, the GPU's kernels (compiling, ready), the bytes of
                         the host's memo, of its plain cells and of the GPU's stores, nodes, reclaims,
                         what went on in the background, the generations each engine ran in that
                         second, the recursion in flight (king or challenger, the generation of its
                         last landing, log2 of its step in progress and that step's ms so far); and from outside the program: its CPU time in that second (100 % is
                         one processor), the machine's whole CPU load and what of it was not this
                         program, its working set and private bytes, the GPU's load, memory in use
                         and power (nvidia-smi: the whole card), and the program's own share of the
                         GPU (Windows' counters) where they can be read.
  cases/ID.err, .out     everything the program wrote
  summary.tsv            one row a case
  awake.tsv              what the display's keeper saw (awake.py)
  run-KIND-TIME.json     one a batch (machine.py): the time, the command line, the source (the commit
                         checked out, whether the working tree differs, and the tree hash of the
                         working tree: the hash a commit of exactly that state has), the program
                         measured (size, time, SHA-256), and the machine: processor, memory modules
                         (size, speed, slots, channels), board, firmware, graphics card and driver,
                         display mode, system, power plan, compiler. Every case's JSON names its
                         batch's record, commit and tree, and when it started.

Golly's runs are kept per budget in research/out/bench-ui/golly/M<MB>-T<S>/ (the rows it printed,
its memory and CPU a second), and made once: Golly does not change. They run two at a time by
default on this machine of four processors (each is one thread); `--jobs 1` for one at a time.

The display is kept on and watched for the whole batch (awake.py); a case during which it was off or
dimmed, a screensaver ran or the session was locked is made again. No builds or tests while a batch
runs.
"""
import argparse
import ctypes
import json
import math
import os
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time
from collections import defaultdict
from ctypes import wintypes

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
RESEARCH = os.path.join(ROOT, "research")
sys.path.insert(0, HERE)
import bench_xl_suite as xl  # noqa: E402
import sources  # noqa: E402
import awake  # noqa: E402
import machine  # noqa: E402

SUITE = os.path.join(HERE, "bench_ui.tsv")
OUT = os.path.join(RESEARCH, "out", "bench-ui")
STAGE = os.path.join(OUT, "stage")
_WIN = r"C:\Program Files\golly-5.1-win-64bit\bgolly.exe"
BGOLLY = os.environ.get("BGOLLY") or (_WIN if os.path.exists(_WIN) else shutil.which("bgolly") or "bgolly")
GHL_UI = os.environ.get("GHL_UI") or os.path.join(ROOT, "ui", "target", "release", "ghl-ui.exe")
CAP_LOG2 = 62
# The longest run that is timed: 2^61 generations. The window flies to the end of its time, 2^62,
# by steps of its own choice and meets it exactly only by shorter and shorter ones, each a pass
# over a universe that old (pedestrian-life-oblique-rake-gun.rle: past 2^61 after 2 s, at 2^62
# after 16 s); bgolly's doubling steps land on every power of two. The last power of two that
# both pass in full flight is the one before.
TIME_LOG2 = 61
PER_RULE = 8
MUST = [
    "golly/Patterns/WireWorld/primes.mc",
    "hutton32-computer/32x32 movie/32x32 movie.mc",
    "presets/hutton32b_8bit_counter.rle",
]

# ---- the suite ---------------------------------------------------------------------------------


def header_rule(path):
    """The rule a pattern file names, read to the end of its header however long its comments are;
    None where it names none (both programs then take Life)."""
    with open(path, "r", errors="replace") as f:
        for line in f:
            m = re.match(r"#R\s*(\S+)", line) or re.match(r"x\s*=.*rule\s*=\s*(\S+)", line)
            if m:
                return m.group(1)
            if re.match(r"x\s*=", line) or line.startswith((".", "*", "$")):
                return None
            if line.strip() and not line.startswith(("#", "[M2]")):
                return None
    return None


def canon(rule):
    """One name for a rule however a file writes it: B../S..[HV] for a Life-like rule."""
    r = rule.strip()
    if r.lower() in ("life", "conway's life"):
        return "B3/S23"
    m = re.fullmatch(r"(?i)b([0-8]*)/?s([0-8]*)([hv]?)", r)
    if m:
        return f"B{m.group(1)}/S{m.group(2)}{m.group(3).upper()}"
    m = re.fullmatch(r"(?i)s([0-8]*)/?b([0-8]*)([hv]?)", r)
    if m:
        return f"B{m.group(2)}/S{m.group(1)}{m.group(3).upper()}"
    m = re.fullmatch(r"([0-8]*)/([0-8]*)([hvHV]?)", r)
    if m:
        return f"B{m.group(2)}/S{m.group(1)}{m.group(3).upper()}"
    return r


def start_generation(path):
    with open(path, "r", errors="replace") as f:
        for i, line in enumerate(f):
            m = re.match(r"#G\s+(\d+)", line) or re.search(r"#CXRLE.*Gen=(\d+)", line)
            if m:
                return int(m.group(1))
            if i > 5000 or (line.strip() and not line.startswith(("#", "[M2]"))):
                break
    return 0


def folder_of(name):
    """A pattern's folder, the same for every commit of a repository it is taken from."""
    top, _, rest = name.partition("/")
    return os.path.dirname(top.split("@")[0] + "/" + rest)


def build_suite():
    seen, _ = xl.patterns(xl.GOLLY)
    dirs = xl.rule_dirs()
    by = defaultdict(list)
    for name, _, _ in seen.values():
        path = xl.suite_path(name)
        named = header_rule(path)
        rule = canon(named) if named else "B3/S23"
        fam = xl.family(rule, dirs)
        if fam is None:
            continue
        by[(fam, rule)].append((os.path.getsize(path), name))
    rows = []
    for (fam, rule), pats in sorted(by.items(), key=lambda kv: (kv[0][0], kv[0][1].lower())):
        pats.sort(key=lambda p: (-p[0], p[1]))
        chosen = [n for _, n in pats if n in MUST]
        rounds = defaultdict(int)
        while len(chosen) < min(PER_RULE, len(pats)):
            took = set()
            least = min(rounds[folder_of(n)] for _, n in pats if n not in chosen)
            for _, n in pats:
                f = folder_of(n)
                if n in chosen or f in took or rounds[f] != least:
                    continue
                chosen.append(n)
                took.add(f)
                rounds[f] += 1
                if len(chosen) >= PER_RULE:
                    break
        for n in chosen:
            rows.append((fam, rule, n, len(pats)))
    return rows


def read_suite(path):
    cases = []
    for line in open(path, encoding="utf-8"):
        if line.strip() and not line.startswith("#"):
            cid, fam, rule, name = line.rstrip("\n").split("\t")[:4]
            cases.append({"id": cid, "family": fam, "rule": rule, "name": name})
    return cases


def stage(case):
    """The case's pattern as a plain file in a folder of its own, its rule's file beside it (as a
    .rule, which is all bgolly reads): what both programs open."""
    src = xl.suite_path(case["name"])
    d = os.path.join(STAGE, case["id"])
    os.makedirs(d, exist_ok=True)
    dst = os.path.join(d, os.path.basename(src))
    if not os.path.exists(dst) or os.path.getmtime(dst) < os.path.getmtime(src):
        shutil.copyfile(src, dst)
    rf = sources.rule_file(case["rule"])
    if rf:
        out = os.path.join(d, case["rule"] + ".rule")
        if not os.path.exists(out):
            text = open(rf, encoding="latin-1").read()
            ext = os.path.splitext(rf)[1].lower()
            if ext != ".rule":
                text = f"@RULE {case['rule']}\n@{ext[1:].upper()}\n" + text
            with open(out, "w", encoding="latin-1", newline="\n") as f:
                f.write(text)
    case["path"], case["dir"], case["g0"] = dst, d, start_generation(dst)
    return case


# ---- a process seen from outside ------------------------------------------------------------------

k32 = ctypes.WinDLL("kernel32", use_last_error=True)


class PMC_EX(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
        (n, ctypes.c_size_t)
        for n in ("PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage",
                  "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage", "PrivateUsage")
    ]


k32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
k32.K32GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(PMC_EX), wintypes.DWORD]
k32.GetSystemTimes.argtypes = [ctypes.POINTER(wintypes.FILETIME)] * 3


def _ft(f):
    return ((f.dwHighDateTime << 32) | f.dwLowDateTime) / 1e7


def proc_sample(handle):
    """(cpu seconds so far, working set, private bytes, peak working set) of a process, or None."""
    c, e, k, u = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
    m = PMC_EX()
    m.cb = ctypes.sizeof(PMC_EX)
    if not k32.GetProcessTimes(handle, ctypes.byref(c), ctypes.byref(e), ctypes.byref(k), ctypes.byref(u)):
        return None
    if not k32.K32GetProcessMemoryInfo(handle, ctypes.byref(m), m.cb):
        return None
    return _ft(k) + _ft(u), m.WorkingSetSize, m.PrivateUsage, m.PeakWorkingSetSize


def system_sample():
    """(idle seconds, busy+idle seconds) of the whole machine, summed over its processors."""
    i, k, u = wintypes.FILETIME(), wintypes.FILETIME(), wintypes.FILETIME()
    k32.GetSystemTimes(ctypes.byref(i), ctypes.byref(k), ctypes.byref(u))
    return _ft(i), _ft(k) + _ft(u)


class GpuCard:
    """The whole card a second, from nvidia-smi: load %, memory in use MiB, power W, temperature."""

    def __init__(self):
        self.last = None
        self.proc = None
        exe = shutil.which("nvidia-smi")
        if not exe:
            return
        self.proc = subprocess.Popen([exe, "--query-gpu=utilization.gpu,memory.used,power.draw,temperature.gpu", "--format=csv,noheader,nounits", "-lms", "1000"],
                                     stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.proc.stdout:
            try:
                self.last = (time.time(), [float(x) for x in line.split(",")])
            except ValueError:
                pass

    def get(self):
        if self.last and time.time() - self.last[0] < 3.0:
            return self.last[1]
        return [float("nan")] * 4

    def close(self):
        if self.proc:
            self.proc.kill()


class GpuProc:
    """One process's share of the GPU from Windows' counters: its engines' load in % (summed over
    the engines: 3D, compute, copy) and its dedicated memory in bytes. Blank where they are not
    there to read."""

    def __init__(self, pid):
        self.q = None
        try:
            self.pdh = ctypes.WinDLL("pdh")
            q = wintypes.HANDLE()
            if self.pdh.PdhOpenQueryW(None, 0, ctypes.byref(q)) != 0:
                return
            self.q, self.c = q, []
            for path in (rf"\GPU Engine(pid_{pid}_*)\Utilization Percentage", rf"\GPU Process Memory(pid_{pid}_*)\Dedicated Usage"):
                c = wintypes.HANDLE()
                self.c.append(c if self.pdh.PdhAddEnglishCounterW(q, path, 0, ctypes.byref(c)) == 0 else None)
            self.pdh.PdhCollectQueryData(q)
        except OSError:
            self.q = None

    def _sum(self, c):
        if c is None:
            return float("nan")
        size, count = wintypes.DWORD(0), wintypes.DWORD(0)
        self.pdh.PdhGetFormattedCounterArrayW(c, 0x200, ctypes.byref(size), ctypes.byref(count), None)  # PDH_FMT_DOUBLE
        if size.value == 0:
            return float("nan")
        buf = ctypes.create_string_buffer(size.value)
        if self.pdh.PdhGetFormattedCounterArrayW(c, 0x200, ctypes.byref(size), ctypes.byref(count), buf) != 0:
            return float("nan")

        class Item(ctypes.Structure):  # PDH_FMT_COUNTERVALUE_ITEM_W
            _fields_ = [("name", ctypes.c_void_p), ("status", wintypes.DWORD), ("value", ctypes.c_double)]

        items = ctypes.cast(buf, ctypes.POINTER(Item))
        return sum(items[i].value for i in range(count.value) if items[i].status in (0, 1))

    def get(self):
        if not self.q:
            return float("nan"), float("nan")
        self.pdh.PdhCollectQueryData(self.q)
        return self._sum(self.c[0]), self._sum(self.c[1])

    def close(self):
        if self.q:
            self.pdh.PdhCloseQuery(self.q)


class _MemStatus(ctypes.Structure):  # MEMORYSTATUSEX
    _fields_ = [("length", wintypes.DWORD), ("load", wintypes.DWORD), ("total_phys", ctypes.c_uint64), ("avail_phys", ctypes.c_uint64),
                ("total_page", ctypes.c_uint64), ("avail_page", ctypes.c_uint64), ("total_virtual", ctypes.c_uint64), ("avail_virtual", ctypes.c_uint64),
                ("avail_extended", ctypes.c_uint64)]


def avail_bytes():
    """The machine's available physical memory (free and standby): what a program may still take
    before another's pages go to the page file."""
    m = _MemStatus()
    m.length = ctypes.sizeof(_MemStatus)
    return m.avail_phys if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m)) else 0


def sampler(proc, rows, stop, card=None, with_gpu=False):
    """A row a second of a running process into `rows`: unix time, its CPU seconds in that second,
    the machine's busy share, working set, private bytes, peak working set, and the GPU's figures."""
    h = int(proc._handle)
    gp = GpuProc(proc.pid) if with_gpu else None
    prev, sprev, t_prev = proc_sample(h), system_sample(), time.time()
    while not stop.wait(1.0):
        cur, scur, t = proc_sample(h), system_sample(), time.time()
        if cur is None or prev is None:
            break
        dt = max(t - t_prev, 1e-6)
        ncpu = os.cpu_count() or 1
        busy = 1.0 - (scur[0] - sprev[0]) / max(scur[1] - sprev[1], 1e-9)
        row = {"unix": t, "cpu": (cur[0] - prev[0]) / dt * 100.0, "machine": busy * 100.0 * ncpu, "ws": cur[1], "private": cur[2], "peak_ws": cur[3], "avail": avail_bytes()}
        if card:
            row["gpu_load"], row["gpu_mem_mib"], row["gpu_w"], row["gpu_temp"] = card.get()
        if gp:
            row["gpu_proc_load"], row["gpu_proc_mem"] = gp.get()
        rows.append(row)
        prev, sprev, t_prev = cur, scur, t
    if gp:
        gp.close()


# ---- Golly -----------------------------------------------------------------------------------------


def golly_algos(case):
    if case["family"] == "life-like":
        return ["HashLife", "QuickLife"]
    if case["rule"].lower() in ("hutton32", "nobili32", "jvn29"):
        return ["JvN"]
    return ["RuleLoader"]


def golly_dir(a):
    return os.path.join(OUT, "golly", f"M{a.memory}-T{a.seconds}")


def from_zero(case):
    """The case's pattern for bgolly, and the generation it begins at there. A pattern that says
    its own generation is given without that line: bgolly's -m is a generation and not a count,
    its doubling steps refuse an aim that is not a power of two past the start ("bad increment":
    sphinx-spark.mc, sphinx-midpoint.mc), and past 2^62 its count is not to be read (cpu-2.mc)."""
    if not case["g0"]:
        return case["path"], 0
    root, ext = os.path.splitext(case["path"])
    dst = root + ".from0" + ext
    if not os.path.exists(dst) or os.path.getmtime(dst) < os.path.getmtime(case["path"]):
        out, head = [], True
        with open(case["path"], "r", encoding="latin-1", newline="") as f:
            for line in f:
                if head and re.match(r"#G\s+\d+", line):
                    continue
                if head and line.startswith("#CXRLE"):
                    line = re.sub(r"\s*Gen=\d+", "", line)
                if line.strip() and not line.startswith(("#", "[M2]")):
                    head = False
                out.append(line)
        with open(dst, "w", encoding="latin-1", newline="") as f:
            f.writelines(out)
    if start_generation(dst):
        return case["path"], case["g0"]
    return dst, 0


def golly_run(case, algo, a):
    """One run of bgolly with doubling steps; its rows (seconds since its first line, generations
    since the pattern's own) and a row a second of the process go to the cache."""
    base = os.path.join(golly_dir(a), f"{case['id']}.{algo}")
    path, g0 = from_zero(case)
    cap = g0 + (1 << CAP_LOG2)
    cmd = [BGOLLY, "-b", "-q", "-a", algo, "-s", case["dir"] + os.sep, "-M", str(a.memory), "-2", "-m", str(cap), path]
    t_spawn = time.time()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", cwd=case["dir"])
    rows, stop = [], threading.Event()
    th = threading.Thread(target=sampler, args=(p, rows, stop), daemon=True)
    th.start()
    lines, first, note = [], [None], []

    def read():
        for line in p.stdout:
            m = re.match(r"\s*([0-9.eE+-]+)\s+([0-9,]+)\s*$", line)
            if m:
                ts, g = float(m.group(1)), int(m.group(2).replace(",", ""))
                if first[0] is None:
                    first[0] = (ts, time.time())
                lines.append((ts - first[0][0], g - g0))
            elif line.strip():
                note.append(line.strip())

    rd = threading.Thread(target=read, daemon=True)
    rd.start()
    status = "ok"
    while p.poll() is None:
        now = time.time()
        if first[0] is not None and now - first[0][1] > a.seconds + 0.5:
            p.kill()
            break
        if first[0] is None and now - t_spawn > 120:
            p.kill()
            status = "no first line in 120 s"
            break
        time.sleep(0.05)
    p.wait()
    rd.join(2.0)
    stop.set()
    th.join(2.0)
    if any("Fatal" in n or "Unknown" in n for n in note) or (not lines and status == "ok"):
        status = "failed: " + " | ".join(note)[-200:]
    within = [(t, g) for t, g in lines if t <= a.seconds]
    reached = max((g for _, g in within), default=0)
    t_reached = min((t for t, g in within if g == reached), default=0.0)
    with open(base + ".tsv", "w", encoding="utf-8") as f:
        f.write("seconds\tgenerations\n")
        for t, g in lines:
            f.write(f"{t:.4f}\t{g}\n")
    with open(base + ".proc.tsv", "w", encoding="utf-8") as f:
        f.write("unix\tcpu_pct\tmachine_pct\tworking_set\tprivate\tpeak_working_set\tavailable\n")
        for r in rows:
            f.write(f"{r['unix']:.2f}\t{r['cpu']:.1f}\t{r['machine']:.1f}\t{r['ws']}\t{r['private']}\t{r['peak_ws']}\t{r['avail']}\n")
    res = {"id": case["id"], "algo": algo, "status": status, "generations": reached, "seconds": round(t_reached, 4),
           "load_s": round(first[0][0], 3) if first[0] else None, "peak_ws": max((r["peak_ws"] for r in rows), default=0),
           "peak_private": max((r["private"] for r in rows), default=0), "cpu_pct": round(statistics.mean(r["cpu"] for r in rows), 1) if rows else 0.0,
           "least_avail": min((r["avail"] for r in rows), default=0),
           "machine_pct": round(statistics.mean(r["machine"] for r in rows), 1) if rows else 0.0, "notes": note[-3:],
           "started": machine._iso(t_spawn), **getattr(a, "run", {})}
    with open(base + ".json", "w", encoding="utf-8") as f:
        json.dump(res, f)
    return res


def cmd_golly(a):
    cases = select(a)
    os.makedirs(golly_dir(a), exist_ok=True)
    a.run = run_record(a, golly_dir(a), "golly", {"bgolly": BGOLLY})
    keeper = awake.Keeper(log=os.path.join(golly_dir(a), "awake.tsv"), quiet=True)
    keeper.wait_usable()
    jobs = [(c, algo) for c in cases for algo in golly_algos(c) if a.force or not os.path.exists(os.path.join(golly_dir(a), f"{c['id']}.{algo}.json"))]
    print(f"bench-ui golly: {len(jobs)} runs of {a.seconds} s at {a.memory} MB, {a.jobs} at a time: about {len(jobs) * (a.seconds + 3) / a.jobs / 60:.0f} min", flush=True)
    lock, it = threading.Lock(), iter(jobs)

    def work():
        while True:
            with lock:
                job = next(it, None)
            if job is None:
                return
            c, algo = job
            r = golly_run(c, algo, a)
            with lock:
                print(f"  {c['id']} {algo:10} {r['status'][:40]:40} 2^{math.log2(max(r['generations'], 1)):5.1f} in {r['seconds']:6.2f} s  peak {r['peak_ws'] >> 20} MB  {c['rule']}  {os.path.basename(c['path'])}", flush=True)

    ths = [threading.Thread(target=work) for _ in range(max(1, a.jobs))]
    for t in ths:
        t.start()
    for t in ths:
        t.join()
    keeper.close()


def golly_results(a):
    """id -> the runs of bgolly for a case, each with its rows."""
    out = defaultdict(list)
    d = golly_dir(a)
    if not os.path.isdir(d):
        return out
    for name in sorted(os.listdir(d)):
        if name.endswith(".json") and not name.startswith("run-"):
            r = json.load(open(os.path.join(d, name), encoding="utf-8"))
            rows = [l.split("\t") for l in open(os.path.join(d, name[:-5] + ".tsv"), encoding="utf-8").read().splitlines()[1:]]
            r["rows"] = [(float(t), int(g)) for t, g in rows]
            out[r["id"]].append(r)
    return out


# ---- the window ----------------------------------------------------------------------------------

SECOND_COLS = ["second", "t", "generation", "generations", "frames", "worst_gap_ms", "longest_still_ms", "holder", "scale", "background", "idle_ms",
               "rate", "engine", "stride_generations", "stride_ms", "races", "gpu", "population", "host_bytes", "cells_bytes", "gpu_grids", "gpu_tables",
               "gpu_tile_store", "gpu_atlas", "host_nodes", "host_tiles", "gpu_entries", "reclaims", "reclaims_in_parts", "interrupts", "frames_published",
               "activities", "engine_generations", "flight", "cpu_pct", "machine_pct", "others_pct", "working_set", "private", "gpu_load", "gpu_mem_mib", "gpu_w",
               "gpu_temp", "gpu_proc_load", "gpu_proc_mem", "available"]


def ui_run(case, a, out_dir, card, keeper):
    cid = case["id"]
    err_path, out_path = os.path.join(out_dir, "cases", cid + ".err"), os.path.join(out_dir, "cases", cid + ".out")
    cmd = [GHL_UI, case["path"], "--bench", str(a.seconds), "--memory", str(a.memory), "--size", a.size, "--log", os.path.join(out_dir, "measure.tsv")]
    # (GHL_UI_ARGS: more of the window's own switches for a diagnostic run, as `--no-glow --no-hdr`;
    # the run's record carries them)
    cmd += os.environ.get("GHL_UI_ARGS", "").split()
    mark = keeper.mark()
    t_spawn = time.time()
    with open(err_path, "w", encoding="utf-8") as ef, open(out_path, "w", encoding="utf-8") as of:
        p = subprocess.Popen(cmd, stdout=of, stderr=ef, cwd=ROOT)
        rows, stop = [], threading.Event()
        th = threading.Thread(target=sampler, args=(p, rows, stop, card, True), daemon=True)
        th.start()
        status = "ok"
        try:
            p.wait(timeout=a.seconds + 150)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
            status = "ended by the harness after %d s" % (a.seconds + 150)
        stop.set()
        th.join(3.0)
    if p.returncode not in (0, None) and status == "ok":
        status = f"exit code {p.returncode}"
    text = open(err_path, encoding="utf-8", errors="replace").read()
    start = end = None
    seconds, gauges, miles, notes = [], [], {}, []
    for line in text.splitlines():
        if not line.startswith("ghl-ui: "):
            if "panicked" in line:
                notes.append(line.strip()[:200])
            continue
        f = line[len("ghl-ui: "):].split("\t")
        if f[0] == "bench-start":
            start = {"unix": float(f[1]), "g0": int(f[2]), "name": f[3], "rule": f[4], "viewport": f[5], "scale": f[6], "bbox": f[7]}
        elif f[0] == "bench-second":
            seconds.append({"t": float(f[1]), "generation": int(f[2]), "frames": int(f[3]), "worst_gap_ms": float(f[4]), "longest_still_ms": float(f[5]),
                            "holder": f[6], "scale": f[7], "background": f[8] if len(f) > 8 else "-",
                            "idle_ms": float(f[9]) if len(f) > 9 else None})
        elif f[0] == "bench-gauges":
            gauges.append(f[1:])
        elif f[0] == "bench-milestone":
            miles[int(f[1])] = float(f[2])
        elif f[0] == "bench-end":
            end = {"t": float(f[1]), "generation": int(f[2]), "why": f[3]}
        elif "the window" in f[0] or "device was lost" in f[0] or "refus" in f[0].lower():
            notes.append(f[0])
    if start is None or end is None:
        status = status if status != "ok" else "no bench lines"
    elif start["name"] != os.path.basename(case["path"]):
        status = f"opened {start['name']!r} instead (the pattern was refused)"
    # a row a second: the frames' line, the gauges' line nearest in time, the sampler's
    table, prev_g, prev_eng = [], start["g0"] if start else 0, {}
    for i, s in enumerate(seconds):
        row = dict.fromkeys(SECOND_COLS, "")
        row.update(second=i + 1, t=f"{s['t']:.4f}", generation=s["generation"], generations=s["generation"] - prev_g, frames=s["frames"],
                   worst_gap_ms=s["worst_gap_ms"], longest_still_ms=s["longest_still_ms"], holder=s["holder"], scale=s["scale"], background=s["background"],
                   idle_ms="" if s["idle_ms"] is None else s["idle_ms"])
        prev_g = s["generation"]
        g = min(gauges, key=lambda x: abs(float(x[0]) - s["t"]), default=None)
        if g and abs(float(g[0]) - s["t"]) < 1.5 and len(g) >= 25:
            eng = {}
            for part in g[24].split(","):
                if part.count(":") == 2:
                    k, n, w = part.split(":")
                    eng[k] = (int(n), float(w))
            delta = ",".join(f"{k}:{n - prev_eng.get(k, (0, 0.0))[0]}:{w - prev_eng.get(k, (0, 0.0))[1]:.3f}" for k, (n, w) in eng.items() if n != prev_eng.get(k, (0, 0.0))[0])
            prev_eng = eng
            row.update(rate=g[2], engine=g[3], stride_generations=g[5], stride_ms=g[6], races=g[7], gpu=g[8], population=g[9], host_bytes=g[10],
                       cells_bytes=g[11], gpu_grids=g[12], gpu_tables=g[13], gpu_tile_store=g[14], gpu_atlas=g[15], host_nodes=g[16], host_tiles=g[17],
                       gpu_entries=g[18], reclaims=g[19], reclaims_in_parts=g[20], interrupts=g[21], frames_published=g[22], activities=g[23],
                       engine_generations=delta, flight=g[25] if len(g) > 25 else "")
        if start:
            at = start["unix"] + s["t"]
            r = min(rows, key=lambda x: abs(x["unix"] - at), default=None)
            if r and abs(r["unix"] - at) < 1.5:
                row.update(cpu_pct=f"{r['cpu']:.1f}", machine_pct=f"{r['machine']:.1f}", others_pct=f"{max(r['machine'] - r['cpu'], 0.0):.1f}", working_set=r["ws"],
                           private=r["private"], gpu_load=r.get("gpu_load", ""), gpu_mem_mib=r.get("gpu_mem_mib", ""), gpu_w=r.get("gpu_w", ""),
                           gpu_temp=r.get("gpu_temp", ""), gpu_proc_load=f"{r.get('gpu_proc_load', float('nan')):.1f}", gpu_proc_mem=r.get("gpu_proc_mem", ""),
                           available=r["avail"])
        table.append(row)
    with open(os.path.join(out_dir, "cases", cid + ".seconds.tsv"), "w", encoding="utf-8") as f:
        f.write("\t".join(SECOND_COLS) + "\n")
        for row in table:
            f.write("\t".join(str(row[c]) for c in SECOND_COLS) + "\n")
    bad = keeper.bad_since(mark)
    during = [r for r in rows if start and start["unix"] <= r["unix"] <= start["unix"] + a.seconds + 1]
    mean = lambda k: round(statistics.mean(r[k] for r in during if r.get(k) == r.get(k)), 1) if any(r.get(k) == r.get(k) for r in during) else ""
    holders = defaultdict(int)
    for s in seconds:
        holders[s["holder"]] += 1
    ready = next((g[8] for g in gauges if g[8].startswith("ready")), "")
    compiling = sum(1 for g in gauges if g[8] == "compiling")
    res = {
        "id": cid, "status": status, "rule": case["rule"], "pattern": case["name"], "opened_rule": start["rule"] if start else "",
        "viewport": start["viewport"] if start else "", "scale": start["scale"] if start else "", "bbox": start["bbox"] if start else "",
        "generations": end["generation"] - start["g0"] if start and end else 0, "seconds": end["t"] if end else 0.0, "ended_by": end["why"] if end else "",
        "frames": sum(s["frames"] for s in seconds),
        "idle_pct": round(100 * sum(s["idle_ms"] for s in seconds) / (1000 * max(seconds[-1]["t"], 1e-9)), 1) if seconds and all(s["idle_ms"] is not None for s in seconds) else "",
        "worst_gap_ms": max((s["worst_gap_ms"] for s in seconds), default=0.0),
        "longest_still_ms": max((s["longest_still_ms"] for s in seconds), default=0.0), "stills_over_100ms": sum(1 for s in seconds if s["longest_still_ms"] > 100),
        "holders": ",".join(f"{k}:{v}" for k, v in sorted(holders.items(), key=lambda kv: -kv[1])),
        "holder_changes": sum(1 for x, y in zip(seconds, seconds[1:]) if x["holder"] != y["holder"]),
        "reclaims": gauges[-1][19] if gauges and len(gauges[-1]) > 19 else "", "peak_host_bytes": max((int(g[10]) for g in gauges if len(g) > 10), default=0),
        "peak_working_set": max((r["peak_ws"] for r in rows), default=0), "peak_private": max((r["private"] for r in rows), default=0),
        "least_avail": min((r["avail"] for r in during), default=0),
        "cpu_pct": mean("cpu"), "others_pct": round(statistics.mean(max(r["machine"] - r["cpu"], 0.0) for r in during), 1) if during else "",
        "gpu_load": mean("gpu_load"), "gpu_proc_load": mean("gpu_proc_load"), "gpu_w": mean("gpu_w"),
        "peak_gpu_proc_mem": max((r.get("gpu_proc_mem", 0) for r in rows if r.get("gpu_proc_mem", 0) == r.get("gpu_proc_mem", 0)), default=0),
        "gpu_kernels": ready, "seconds_compiling": compiling, "load_s": round(start["unix"] - t_spawn, 2) if start else "",
        "milestones": miles, "display": bad, "notes": notes[-6:],
        "started": machine._iso(start["unix"]) if start else machine._iso(t_spawn), **getattr(a, "run", {}),
    }
    with open(os.path.join(out_dir, "cases", cid + ".json"), "w", encoding="utf-8") as f:
        json.dump(res, f)
    return res


def run_record(a, out, kind, programs):
    """The batch's record (machine.py: the time, the source, the programs, the machine) beside its
    logs, said in a line; what of it every case of the batch carries."""
    settings = {"seconds": a.seconds, "memory_mb": a.memory, "size": a.size, "suite": os.path.relpath(a.suite, ROOT), "only": a.only, "jobs": a.jobs, "force": a.force, "ui_args": os.environ.get("GHL_UI_ARGS", ""), "switches": {k: v for k, v in os.environ.items() if k.startswith("GHL_") and k not in ("GHL_UI", "GHL_UI_ARGS")}}
    name, rec = machine.run_record(out, kind, programs, settings)
    print(f"bench-ui {kind}: {machine.line(rec)}; {name}", flush=True)
    src = rec["source"]
    return {"run": name, "commit": src.get("commit"), "dirty": src.get("dirty"), "working_tree": src.get("working_tree"),
            "program_sha256": next(iter(rec["programs"].values()), {}).get("sha256")}


def log_dir(a, new=True):
    """Where a label's logs are: under --date, else today's for a new run, else the latest day
    that has the label (a report of a run of another day)."""
    if not a.date and not new:
        days = sorted(d for d in os.listdir(os.path.join(RESEARCH, "logs"))
                      if os.path.isdir(os.path.join(RESEARCH, "logs", d, "bench-ui", a.label)))
        if days:
            return os.path.join(RESEARCH, "logs", days[-1], "bench-ui", a.label)
    return os.path.join(RESEARCH, "logs", a.date or time.strftime("%Y-%m-%d"), "bench-ui", a.label)


def cmd_ui(a):
    if not os.path.exists(GHL_UI):
        sys.exit(f"no {GHL_UI}: cargo build --release in ui/")
    cases = select(a)
    out = log_dir(a)
    os.makedirs(os.path.join(out, "cases"), exist_ok=True)
    a.run = run_record(a, out, "ui", {"ghl-ui": GHL_UI})
    keeper = awake.Keeper(log=os.path.join(out, "awake.tsv"))
    card = GpuCard()
    todo = [c for c in cases if a.force or not os.path.exists(os.path.join(out, "cases", c["id"] + ".json"))]
    print(f"bench-ui ui '{a.label}': {len(todo)} cases of {a.seconds} s at {a.memory} MB in a {a.size} window: about {len(todo) * (a.seconds + 8) / 60:.0f} min; logs in {os.path.relpath(out, ROOT)}", flush=True)
    for n, c in enumerate(todo):
        for attempt in range(3):
            if not keeper.wait_usable():
                sys.exit("bench-ui: no usable display for an hour; the batch ends here")
            r = ui_run(c, a, out, card, keeper)
            if not r["display"]:
                break
            print(f"  {c['id']} is made again: {r['display']}", flush=True)
        g = r["generations"]
        print(f"  [{n + 1}/{len(todo)}] {c['id']} {r['status'][:30]:30} 2^{math.log2(max(g, 1)):5.1f} = {g:.3e} in {r['seconds']:5.1f} s  {r['frames'] / max(r['seconds'], 1e-9):5.0f} fps  idle {r['idle_pct'] or '-':>5} %  still {r['longest_still_ms']:7.0f} ms  cpu {r['cpu_pct']} %  gpu {r['gpu_load']} %  ws {r['peak_working_set'] >> 20} MB  {r['holders']}  {c['rule']}  {os.path.basename(c['path'])}", flush=True)
    card.close()
    keeper.close()
    write_summary(a)


def cmd_warm(a):
    """Compile each rule's GPU kernels once, so that the measured runs find them in the cache as
    every run after a rule's first does: one pattern a rule, played until its kernels are ready."""
    cases, seen = [], set()
    for c in select(a):
        if c["rule"] not in seen:
            seen.add(c["rule"])
            cases.append(c)
    keeper = awake.Keeper(quiet=True)
    print(f"bench-ui warm: {len(cases)} rules", flush=True)
    for c in cases:
        t0 = time.time()
        p = subprocess.Popen([GHL_UI, c["path"], "--bench", "240", "--memory", str(a.memory), "--size", "960x540"], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, errors="replace", cwd=ROOT)
        state = "no gauges"
        for line in p.stderr:
            f = line.rstrip("\n").split("\t")
            if f[0] == "ghl-ui: bench-gauges" and len(f) > 9:
                state = f[9]
                if not state.startswith("compiling"):
                    break
        p.kill()
        p.wait()
        print(f"  {c['rule'][:40]:40} {state[:60]:60} {time.time() - t0:6.1f} s", flush=True)
    keeper.close()


# ---- the report ----------------------------------------------------------------------------------


def time_to(rows, g):
    """The first time a run's rows show `g` generations or more."""
    return min((t for t, x in rows if x >= g), default=None)


def load_ui(out):
    res = {}
    d = os.path.join(out, "cases")
    for name in sorted(os.listdir(d)) if os.path.isdir(d) else []:
        if name.endswith(".json"):
            r = json.load(open(os.path.join(d, name), encoding="utf-8"))
            res[r["id"]] = r
    return res


def write_summary(a):
    out = log_dir(a, new=False)
    ui, golly = load_ui(out), golly_results(a)
    cols = ["id", "rule", "pattern", "status", "ui_generations", "ui_log2", "ui_seconds", "golly_generations", "golly_log2", "golly_algo", "ratio_generations",
            "common_log2", "ui_time_to_common", "golly_time_to_common", "ratio_time", "fps", "idle_pct", "worst_gap_ms", "longest_still_ms", "holders", "holder_changes",
            "reclaims", "peak_host_mb", "peak_working_set_mb", "peak_private_mb", "least_avail_mb", "golly_peak_ws_mb", "golly_least_avail_mb", "cpu_pct", "others_pct", "gpu_load", "gpu_proc_load",
            "peak_gpu_proc_mb", "gpu_kernels", "seconds_compiling", "viewport", "scale", "bbox", "display", "notes"]
    lines = []
    for cid, r in ui.items():
        gs = [g for g in golly.get(cid, []) if g["status"] == "ok"]
        best = max(gs, key=lambda g: (g["generations"], -g["seconds"]), default=None)
        row = dict.fromkeys(cols, "")
        G = r["generations"]
        row.update(id=cid, rule=r["rule"], pattern=r["pattern"], status=r["status"], ui_generations=G, ui_log2=f"{math.log2(G):.2f}" if G > 0 else "",
                   ui_seconds=r["seconds"], fps=f"{r['frames'] / max(r['seconds'], 1e-9):.0f}", idle_pct=r.get("idle_pct", ""), worst_gap_ms=r["worst_gap_ms"], longest_still_ms=r["longest_still_ms"],
                   holders=r["holders"], holder_changes=r["holder_changes"], reclaims=r["reclaims"], peak_host_mb=r["peak_host_bytes"] >> 20,
                   peak_working_set_mb=r["peak_working_set"] >> 20, peak_private_mb=r["peak_private"] >> 20, cpu_pct=r["cpu_pct"], others_pct=r["others_pct"],
                   least_avail_mb=r["least_avail"] >> 20 if "least_avail" in r else "",
                   gpu_load=r["gpu_load"], gpu_proc_load=r["gpu_proc_load"], peak_gpu_proc_mb=int(r["peak_gpu_proc_mem"]) >> 20, gpu_kernels=r["gpu_kernels"],
                   seconds_compiling=r["seconds_compiling"], viewport=r["viewport"], scale=r["scale"], bbox=r["bbox"], display="; ".join(r["display"]), notes="; ".join(r["notes"]))
        if best:
            Gg = best["generations"]
            row.update(golly_generations=Gg, golly_log2=f"{math.log2(Gg):.2f}" if Gg > 0 else "", golly_algo=best["algo"], golly_peak_ws_mb=best["peak_ws"] >> 20,
                       golly_least_avail_mb=best["least_avail"] >> 20 if "least_avail" in best else "",
                       ratio_generations=f"{G / Gg:.3g}" if Gg > 0 and G > 0 else "")
            # at equal work: the largest power of two both reached (`TIME_LOG2` at the most), the
            # best of Golly's runs to it
            n = min(int(math.log2(G)) if G > 0 else -1, int(math.log2(Gg)) if Gg > 0 else -1, TIME_LOG2)
            miles = {int(k): v for k, v in r["milestones"].items()}
            if n >= 0 and n in miles:
                tg = min((t for t in (time_to(g["rows"], 1 << n) for g in gs) if t is not None), default=None)
                if tg is not None:
                    tu = max(miles[n], 1e-4)
                    row.update(common_log2=n, ui_time_to_common=f"{tu:.4f}", golly_time_to_common=f"{tg:.4f}", ratio_time=f"{max(tg, 1e-4) / tu:.3g}")
        lines.append(row)
    with open(os.path.join(out, "summary.tsv"), "w", encoding="utf-8") as f:
        f.write("\t".join(cols) + "\n")
        for row in lines:
            f.write("\t".join(str(row[c]) for c in cols) + "\n")
    return lines


def cmd_report(a):
    lines = write_summary(a)
    done = [l for l in lines if l["ratio_generations"] != ""]

    def num(l, k):
        return float(l[k])

    print(f"bench-ui '{a.label}': {len(lines)} cases, {len(done)} with Golly's run beside them ({a.seconds} s, {a.memory} MB)")
    for d in (log_dir(a, new=False), golly_dir(a)):
        for name in sorted(os.listdir(d)) if os.path.isdir(d) else []:
            if name.startswith("run-") and name.endswith(".json"):
                with open(os.path.join(d, name), encoding="utf-8") as f:
                    rec = json.load(f)
                print(f"  {name}: {machine.line(rec)}" + (f"; {rec['note']}" if rec.get("note") else ""))
    if not done:
        return
    wins = [l for l in done if num(l, "ratio_generations") >= 1.0]
    print(f"generations in {a.seconds} s, the window against Golly: ahead or level in {len(wins)} of {len(done)}; median ratio {statistics.median(num(l, 'ratio_generations') for l in done):.3g}")
    timed = [l for l in done if l["ratio_time"] != ""]
    if timed:
        print(f"time to the same generations (Golly's / the window's): the window faster in {sum(1 for l in timed if num(l, 'ratio_time') >= 1.0)} of {len(timed)}; median {statistics.median(num(l, 'ratio_time') for l in timed):.3g}")
    print("\nbehind Golly, the furthest first (generations ratio; time ratio at 2^n):")
    for l in sorted(done, key=lambda l: num(l, "ratio_generations"))[:40]:
        if num(l, "ratio_generations") >= 1.0:
            break
        print(f"  {l['id']} x{num(l, 'ratio_generations'):<9.3g} time x{l['ratio_time'] or '-':<8} at 2^{l['common_log2'] or '-':<3} ui 2^{l['ui_log2']:<6} golly 2^{l['golly_log2']:<6} {l['golly_algo']:10} fps {l['fps']:>4} still {float(l['longest_still_ms']):7.0f} ms  {l['holders'][:44]:44} {l['rule'][:18]:18} {os.path.basename(l['pattern'])}")
    by = defaultdict(list)
    for l in done:
        by[l["rule"]].append(num(l, "ratio_generations"))
    print("\nper rule (cases, behind, median ratio):")
    for rule, v in sorted(by.items(), key=lambda kv: statistics.median(kv[1])):
        print(f"  {rule[:44]:44} {len(v):2} {sum(1 for x in v if x < 1.0):2} {statistics.median(v):.3g}")
    if a.against:
        b = argparse.Namespace(**vars(a))
        b.label = a.against
        other = {l["id"]: l for l in write_summary(b)}
        both = [(l, other[l["id"]]) for l in lines if l["id"] in other and l["ui_generations"] and other[l["id"]]["ui_generations"]]
        if both:
            r = [l["ui_generations"] / o["ui_generations"] for l, o in both]
            print(f"\nagainst '{a.against}' ({len(both)} cases): further in {sum(1 for x in r if x > 1.05)}, less far in {sum(1 for x in r if x < 0.95)}, median ratio {statistics.median(r):.3g}")
            for (l, o), x in sorted(zip(both, r), key=lambda z: z[1]):
                if x < 0.95 or x > 1.05:
                    print(f"  {l['id']} x{x:<8.3g} 2^{o['ui_log2']:<6} -> 2^{l['ui_log2']:<6} {l['rule'][:18]:18} {os.path.basename(l['pattern'])}")


# ---- the commands ----------------------------------------------------------------------------------


def select(a):
    if not os.path.exists(a.suite):
        sys.exit(f"no {a.suite}: python research/tools/bench_ui.py suite --write")
    cases = [stage(c) for c in read_suite(a.suite)]
    if a.only:
        rx = re.compile(a.only, re.I)
        cases = [c for c in cases if rx.search(c["id"]) or rx.search(c["rule"]) or rx.search(c["name"])]
    return cases


def cmd_suite(a):
    rows = build_suite()
    rules = sorted({r[1] for r in rows})
    text = "# bench-ui's suite (research/tools/bench_ui.py suite --write): id, family, rule, pattern, the rule's patterns known\n"
    for i, (fam, rule, name, n) in enumerate(rows):
        text += f"c{i + 1:03}\t{fam}\t{rule}\t{name}\t{n}\n"
    if a.write:
        with open(a.suite, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    print(f"{len(rows)} cases of {len(rules)} rules" + (f" written to {os.path.relpath(a.suite, ROOT)}" if a.write else ""), file=sys.stderr)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("command", choices=["suite", "golly", "warm", "ui", "report"])
    ap.add_argument("--seconds", type=int, default=60)
    ap.add_argument("--memory", type=int, default=512)
    ap.add_argument("--size", default="1920x1080")
    ap.add_argument("--suite", default=SUITE)
    ap.add_argument("--only")
    ap.add_argument("--label", default="run")
    ap.add_argument("--against")
    ap.add_argument("--date")
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--write", action="store_true")
    a = ap.parse_args()
    {"suite": cmd_suite, "golly": cmd_golly, "warm": cmd_warm, "ui": cmd_ui, "report": cmd_report}[a.command](a)


if __name__ == "__main__":
    main()
