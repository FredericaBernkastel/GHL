"""bench-ui: how far the window gets in a fixed time, pattern by pattern, against Golly.

A whole batch is one command, from the repository's root (research/bench-ui/README.md):

    cargo bench-ui [LABEL] [--seconds 60] [--memory 8192] [--size 1920x1080] [--only RE] [--jobs 2]

It checks first what the batch needs, then runs it as jobs of this script in a terminal interface
(pause and resume, a batch continued where an interruption left it, the time left, the figure as it
fills) and packs the batch into one ZIP at its end. The commands it runs, which run by hand as well:

    python research/tools/bench_ui.py check  [--json]
    python research/tools/bench_ui.py plan   --label NAME [--seconds S] [--memory MB] [--size WxH] [--only RE]
    python research/tools/bench_ui.py job    ui|golly|warm --batch DIR --case ID [--algo ALGO] [--lifeline]
    python research/tools/bench_ui.py finish --batch DIR

and the commands of before, each a loop over the jobs of one kind:

    python research/tools/bench_ui.py suite [--write]
    python research/tools/bench_ui.py golly  [--only RE] [--jobs N] [--force]
    python research/tools/bench_ui.py warm   [--only RE]
    python research/tools/bench_ui.py ui     --label NAME [--only RE] [--force]
    python research/tools/bench_ui.py report --label NAME [--against NAME]

    common: [--seconds 60] [--memory 8192] [--size 1920x1080] [--suite FILE]

`plan` first opens every pattern of the suite as the window would (`ghl-ui --opens`: its own
reader, its rule found, its universe made and loaded) and schedules only those that open; the
others are listed with the window's refusal. The answers are kept in the batch (opens.json) for the
build of ghl-ui that gave them.

`check` says, for each thing a batch needs, whether it is there and what to do where it is not
(the submodules, git, the suite's patterns and rules, bgolly, a built ghl-ui newer than its sources,
nvidia-smi, room on the disk, a usable display). `plan` makes the batch of a label, or opens it on any
later day, and says as JSON what is done and what is left. `job` runs one case's run of one kind;
`finish` writes summary.tsv, report.txt and the batch's own figure, and packs the batch. Lines of
these four that a program reads begin with `@result ` and hold JSON. Under the runner a job has a
lifeline (--lifeline): its standard input, whose end ends the job and every program it started.

On every system. Nothing here is one system's: what is read of a running program and of the
machine comes from sysprobe.py, and the display is kept on by awake.py, each with its Windows,
Linux and macOS ways (the standard library only; what one system cannot read stays blank, NaN in
the logs, and `check` says what is read where). bgolly is Golly 5.1's in C:\\Program Files\\golly
on Windows and the one on the PATH elsewhere (BGOLLY names another); ghl-ui is ui/'s build (GHL_UI
another). A batch runs wherever ghl-ui's --bench does: on Windows today, as the window is Windows'
only.

What is measured. Every case is one pattern played for a fixed time (60 s) with a fixed memory
budget (8 GB since 2026-12-16, for both programs; the batches before took 512 MB, Golly's own
default for its hash tables and the window's setting "as Golly has it", unless --memory said
otherwise, as v8-8g's 8192), and the figure is the generations reached in that time:

  the window   `ghl-ui PATTERN --bench 60 --memory 8192`: the real program, its window on the
               display, the pattern fitted to it as after File > Open, play at the highest speed.
               Play is asked for half a second after the window's first frame, and the clock
               starts with it (the window's start is no more the run's than Golly's load is);
               the generation counted is the one a frame showed. The window is as shipped (a
               timing run does not read a person's settings) but for its panels: the readout
               alone, every other panel and the visuals closed (ghl-ui --bench does so; the
               batches before 2026-12-16 ran with the shipped panels open). It lies wholly on one
               display: the batch's (--display: primary by default, or a number or a name as
               `check` lists them), which a batch keeps by name from its making. A window
               the system placed could lie across two displays and present to the timing of
               either; ghl-ui says where it lay (`placed`), and a run that was not wholly on the
               batch's display is not counted (its status says where it was). Its window is in front of
               all others with the foreground, as a person has it: Windows leaves the window of a
               program that a script starts behind the ones there are, where past the display's rate
               it draws more frames than in front. ghl-ui sees to that since 2026-12-25 and says at
               the end how long it was so (`in front`); a run that lay behind another window for any
               part of its time is made again, and not counted if that does not help. (The batches
               before do not say: their records have no `in_front`.) It says too which rule it
               opened the pattern under, and a run under another than the case's is not counted
               (its status: `played under B3/S23, not Codd2`), for bgolly had the case's own. The
               batches before 2026-12-27 wrote both rules down and did not compare them, and count
               one such run each: Goucher-replicator.mc.gz names its rule on line 70, where the
               window looked at 64, and was played as Life. `report` and the figure leave it out.
  Golly        `bgolly -b -q -2 -M 8192`: Golly 5.1's command-line program with each algorithm that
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

The suite (research/tools/bench_ui.tsv, written by `suite --write`): every pattern known here that
both programs run, which is every one GHL supports (those of bench-xl: Golly's collection, the
repositories research/patterns/external.tsv names, research/patterns; each counted once, by content,
and kept where its rule is one GHL and Golly both run unbounded: bench_xl_suite.patterns), ordered by
kind of rule, rule, and file size, the largest first. Left out are only the patterns of bounded
grids, of non-totalistic rules and of rules no rule file is found for, which GHL does not run. Until
2026-12-16 the suite held at most eight patterns a rule (144 cases), chosen by size and folder.

A case's key is a hash of its pattern's content and of its rule file's: Golly's runs are kept under
it, so that a suite written again, whose ids name other patterns, never takes another pattern's run.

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
  batch.json, suite.tsv  a runner's batch (`plan`): its settings, made once, and its suite as it was
                         then, which the batch keeps to its end whatever becomes of bench_ui.tsv
  session.json           the run records of the runner's latest session (`plan`), which its jobs carry
  warm/RULE.json         a rule's kernels compiled (`job warm`)
  opens.json             whether the window opens each case's pattern, by key, and the build of
                         ghl-ui asked (`plan`: what does not open is not scheduled)
  jobs/, runner.json     the runner's: every job's output, and its times and attempts (for the
                         time left, after an interruption too)
  report.txt, fig_bench_ui.svg
                         `finish`: the report, and the batch's own figure (fig_bench_ui.py; where it
                         cannot be laid out, figure.err says why)
  ../LABEL.zip           `finish`: this folder, Golly's runs of the batch's cases and their records
  run-KIND-TIME.json     one a batch (machine.py): the time, the command line, the source (the commit
                         checked out, whether the working tree differs, and the tree hash of the
                         working tree: the hash a commit of exactly that state has), the program
                         measured (size, time, SHA-256), and the machine: processor, memory modules
                         (size, speed, slots, channels), board, firmware, graphics card and driver,
                         display mode, system, power plan, compiler. Every case's JSON names its
                         batch's record, commit and tree, and when it started.

Golly's runs are kept per budget in research/out/bench-ui/golly/M<MB>-T<S>/ as KEY.ALGO.json and
.tsv (the rows it printed, its memory and CPU a second; files named by case id, written before
2026-12-16, are not read), and made once: Golly does not change. They run two at a time by
default on this machine of four processors (each is one thread); `--jobs 1` for one at a time.

The display is kept on and watched for the whole batch (awake.py); a case during which it was off or
dimmed, a screensaver ran or the session was locked is made again, as is one whose window lay
behind another for a part of it (work on the machine during a batch does that). No builds or tests
while a batch runs.
"""
import argparse
import contextlib
import hashlib
import io
import json
import math
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time
import zipfile
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
RESEARCH = os.path.join(ROOT, "research")
sys.path.insert(0, HERE)
import bench_xl_suite as xl  # noqa: E402
import fig_bench_ui as fb  # noqa: E402
import sources  # noqa: E402
import awake  # noqa: E402
import machine  # noqa: E402
import sysprobe  # noqa: E402

SUITE = os.path.join(HERE, "bench_ui.tsv")
OUT = os.path.join(RESEARCH, "out", "bench-ui")
STAGE = os.path.join(OUT, "stage")
# where each system has the programs: Golly 5.1's folder on Windows (as its installer names it, or as
# its zip unpacks), else bgolly on the PATH (a build of Golly's cmdline/ folder); BGOLLY names another.
# The window as cargo builds it in ui/
_WIN = [r"C:\Program Files\golly\bgolly.exe", r"C:\Program Files\golly-5.1-win-64bit\bgolly.exe"]
BGOLLY = os.environ.get("BGOLLY") or next((p for p in _WIN if os.name == "nt" and os.path.exists(p)), None) or shutil.which("bgolly") or "bgolly"
GHL_UI = os.environ.get("GHL_UI") or os.path.join(ROOT, "ui", "target", "release", "ghl-ui" + (".exe" if os.name == "nt" else ""))
CAP_LOG2 = 62
# The longest run that is timed: 2^61 generations. The window flies to the end of its time, 2^62,
# by steps of its own choice and meets it exactly only by shorter and shorter ones, each a pass
# over a universe that old (pedestrian-life-oblique-rake-gun.rle: past 2^61 after 2 s, at 2^62
# after 16 s); bgolly's doubling steps land on every power of two. The last power of two that
# both pass in full flight is the one before.
TIME_LOG2 = 61
# the settings of a batch, where none are given
DEFAULTS = {"seconds": 60, "memory": 8192, "size": "1920x1080"}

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


def start_generation(path):
    with open(path, "r", errors="replace") as f:
        for i, line in enumerate(f):
            m = re.match(r"#G\s+(\d+)", line) or re.search(r"#CXRLE.*Gen=(\d+)", line)
            if m:
                return int(m.group(1))
            if i > 5000 or (line.strip() and not line.startswith(("#", "[M2]"))):
                break
    return 0


def build_suite():
    """Every pattern both programs run (bench_xl_suite.patterns), as (family, rule, name, the rule's
    patterns): by kind of rule, rule, and file size, the largest first."""
    seen, _ = xl.patterns(xl.GOLLY)
    dirs = xl.rule_dirs()
    pats = []
    for name, _, _ in seen.values():
        path = xl.suite_path(name)
        named = header_rule(path)
        rule = sources.canon(named) if named else "B3/S23"
        fam = xl.family(rule, dirs)
        if fam is not None:
            pats.append((fam, rule, os.path.getsize(path), name))
    pats.sort(key=lambda p: (p[0], p[1].lower(), -p[2], p[3]))
    count = Counter((fam, rule) for fam, rule, _, _ in pats)
    return [(fam, rule, name, count[(fam, rule)]) for fam, rule, _, name in pats]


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
    with open(dst, "rb") as f:
        key = hashlib.sha1(f.read())
    if rf:
        out = os.path.join(d, case["rule"] + ".rule")
        if not os.path.exists(out):
            text = open(rf, encoding="latin-1").read()
            ext = os.path.splitext(rf)[1].lower()
            if ext != ".rule":
                text = f"@RULE {case['rule']}\n@{ext[1:].upper()}\n" + text
            with open(out, "w", encoding="latin-1", newline="\n") as f:
                f.write(text)
        with open(out, "rb") as f:
            key.update(b"\0" + f.read())
    case["path"], case["dir"], case["g0"], case["key"] = dst, d, start_generation(dst), key.hexdigest()[:16]
    return case


def dump_atomic(path, obj, **kw):
    """JSON written whole or not at all: a run cut short (the runner stopped, the machine off) leaves
    no half a file that would count as done."""
    with open(path + ".part", "w", encoding="utf-8") as f:
        json.dump(obj, f, **kw)
    os.replace(path + ".part", path)


def load_json(path):
    """A JSON file, or None where it is missing or not whole."""
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


# ---- a job's lifeline ------------------------------------------------------------------------------

_OWN = []


def own(p):
    """A program this process started (subprocess.Popen), ended with it should the lifeline break."""
    _OWN.append(p)
    return p


def lifeline():
    """A job under the runner (`job --lifeline`): its standard input is a pipe the runner holds
    open for as long as it wants the job. When it closes (the runner stopped the job, quit, or
    ended any other way: a closed terminal, a crash), the job ends every program it started and
    then itself, with its result unwritten. The same on every system, where a job object or a
    process group would be one system's way."""

    def watch():
        # the descriptor itself, not sys.stdin: a thread waiting in the buffered reader holds its
        # lock, and Python's end, which takes that lock, would then fail ("could not acquire lock
        # for <stdin> at interpreter shutdown")
        try:
            while os.read(0, 1 << 12):
                pass
        except OSError:
            pass
        for p in _OWN:
            try:
                p.kill()
            except OSError:
                pass
        os._exit(3)

    threading.Thread(target=watch, name="lifeline", daemon=True).start()


# ---- a process seen from outside (sysprobe.py: the same on every system) -------------------------

class GpuCard:
    """The whole card a second, from nvidia-smi: load %, memory in use MiB, power W, temperature."""

    def __init__(self):
        self.last = None
        self.proc = None
        exe = shutil.which("nvidia-smi")
        if not exe:
            return
        self.proc = own(subprocess.Popen([exe, "--query-gpu=utilization.gpu,memory.used,power.draw,temperature.gpu", "--format=csv,noheader,nounits", "-lms", "1000"],
                                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True))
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


def sampler(proc, rows, stop, card=None, with_gpu=False):
    """A row a second of a running process into `rows`: unix time, its CPU seconds in that second,
    the machine's busy share, working set, private bytes, peak working set, and the GPU's figures."""
    pr = sysprobe.Process(proc)
    gp = sysprobe.GpuProc(proc.pid) if with_gpu else None
    prev, sprev, t_prev = pr.sample(), sysprobe.cpu_times(), time.time()
    while not stop.wait(1.0):
        cur, scur, t = pr.sample(), sysprobe.cpu_times(), time.time()
        if cur is None or prev is None:
            break
        dt = max(t - t_prev, 1e-6)
        ncpu = os.cpu_count() or 1
        # the machine's busy share (NaN where its CPU times are not read: sysprobe.py)
        busy = 1.0 - (scur[0] - sprev[0]) / max(scur[1] - sprev[1], 1e-9) if scur and sprev else float("nan")
        row = {"unix": t, "cpu": (cur[0] - prev[0]) / dt * 100.0, "machine": busy * 100.0 * ncpu, "ws": cur[1], "private": cur[2], "peak_ws": cur[3], "avail": sysprobe.memory()[1]}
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
    """Golly's runs: the shared cache, by memory and seconds; or a batch's own copy of them
    (`<batch>/golly`, as its ZIP carries them), so that a batch made on another machine is reported
    with that machine's runs of bgolly, never with this one's."""
    own = os.path.join(a.batch, "golly") if getattr(a, "batch", None) else None
    if own and os.path.isdir(own):
        return own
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
    base = golly_base(a, case, algo)
    path, g0 = from_zero(case)
    cap = g0 + (1 << CAP_LOG2)
    cmd = [BGOLLY, "-b", "-q", "-a", algo, "-s", case["dir"] + os.sep, "-M", str(a.memory), "-2", "-m", str(cap), path]
    t_spawn = time.time()
    p = own(subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", cwd=case["dir"]))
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
    res = {"id": case["id"], "key": case["key"], "pattern": case["name"], "algo": algo, "status": status, "generations": reached, "seconds": round(t_reached, 4),
           "load_s": round(first[0][0], 3) if first[0] else None, "peak_ws": max((r["peak_ws"] for r in rows), default=0),
           "peak_private": max((r["private"] for r in rows), default=0), "cpu_pct": round(statistics.mean(r["cpu"] for r in rows), 1) if rows else 0.0,
           "least_avail": min((r["avail"] for r in rows), default=0),
           "machine_pct": round(statistics.mean(r["machine"] for r in rows), 1) if rows else 0.0, "notes": note[-3:],
           "started": machine._iso(t_spawn), **getattr(a, "run", {})}
    dump_atomic(base + ".json", res)
    return res


def cmd_golly(a):
    cases = select(a)
    os.makedirs(golly_dir(a), exist_ok=True)
    a.run = run_record(a, golly_dir(a), "golly", {"bgolly": BGOLLY})
    keeper = awake.Keeper(log=os.path.join(golly_dir(a), "awake.tsv"), quiet=True)
    keeper.wait_usable()
    jobs = [(c, algo) for c in cases for algo in golly_algos(c) if a.force or golly_result(a, c, algo) is None]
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


def golly_base(a, case, algo):
    """Where a case's run of bgolly with one algorithm is kept: by the case's key, not its id."""
    return os.path.join(golly_dir(a), f"{case['key']}.{algo}")


def golly_result(a, case, algo):
    """A case's run of bgolly with one algorithm, with its rows; None where it was not made (or not
    to its end)."""
    base = golly_base(a, case, algo)
    r = load_json(base + ".json")
    if r is None:
        return None
    with open(base + ".tsv", encoding="utf-8") as f:
        rows = [l.split("\t") for l in f.read().splitlines()[1:]]
    r["rows"] = [(float(t), int(g)) for t, g in rows]
    return r


def golly_results(a, cases):
    """id -> the runs of bgolly for each case, each with its rows."""
    out = defaultdict(list)
    for c in cases:
        for algo in golly_algos(c):
            r = golly_result(a, c, algo)
            if r is not None:
                out[c["id"]].append(r)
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
    if getattr(a, "display", None):
        cmd += ["--display", a.display]
    # (GHL_UI_ARGS: more of the window's own switches for a diagnostic run, as `--no-glow --no-hdr`;
    # the run's record carries them)
    cmd += os.environ.get("GHL_UI_ARGS", "").split()
    mark = keeper.mark()
    t_spawn = time.time()
    with open(err_path, "w", encoding="utf-8") as ef, open(out_path, "w", encoding="utf-8") as of:
        p = own(subprocess.Popen(cmd, stdout=of, stderr=ef, cwd=ROOT))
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
    start = end = placed = in_front = None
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
        elif f[0] == "placed" and len(f) > 2:
            placed = (f[1], f[2])
        elif f[0] == "in front" and len(f) > 1:
            in_front = f[1]
        elif f[0] == "refused" and len(f) > 1:
            notes.append(f"refused: {f[1]}")
        elif "the window" in f[0] or "device was lost" in f[0] or "refus" in f[0].lower():
            notes.append(f[0])
    if start is None or end is None:
        status = status if status != "ok" else "no bench lines"
    elif start["name"] != os.path.basename(case["path"]):
        why = next((n[len("refused: "):] for n in notes if n.startswith("refused: ")), "the pattern was refused")
        status = f"opened {start['name']!r} instead ({why})"
    want = getattr(a, "display", None)
    if status == "ok" and placed and (placed[1] != "whole" or want and placed[0] != want):
        # a window across two displays, or on another than the batch's, runs to another timing
        status = f"the window lay {'on' if placed[1] == 'whole' else 'across'} {placed[0]}, not wholly on {want or 'one display'}"
    # behind other windows it is drawn by way of the compositor and has the shorter turns on the
    # processors: a run of another case than a person's
    behind = in_front is not None and not in_front.startswith("all ")
    if status == "ok" and behind:
        status = f"the window lay behind others: in front for {in_front.partition(':')[0]}"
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
    res = fb.judged({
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
        "milestones": miles, "display": bad, "placed": " ".join(placed) if placed else "", "in_front": in_front or "", "behind": behind, "notes": notes[-6:],
        "started": machine._iso(start["unix"]) if start else machine._iso(t_spawn), "key": case["key"], **getattr(a, "run", {}),
    })
    dump_atomic(os.path.join(out_dir, "cases", cid + ".json"), res)
    return res


def displays():
    """The displays as ghl-ui names and places them (`ghl-ui --displays`): a dict each of name,
    position and size in physical pixels, scale, refresh rate and whether primary; [] where ghl-ui
    cannot say."""
    try:
        text = subprocess.run([GHL_UI, "--displays"], capture_output=True, text=True, errors="replace", timeout=60).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    out = []
    for line in text.splitlines():
        f = line.split("\t")
        if f[0] == "display" and len(f) >= 9:
            out.append({"name": f[1], "x": int(f[2]), "y": int(f[3]), "w": int(f[4]), "h": int(f[5]), "scale": float(f[6]),
                        "refresh_hz": int(f[7]) / 1000, "primary": f[8] == "primary"})
    return out


def pick_display(want, ds):
    """The display `want` names among `ds`: `primary` (or nothing), a number from 1 in ghl-ui's
    order (as `check` lists them), or a name; None where none is."""
    if not ds:
        return None
    if want in (None, "primary"):
        return next((d for d in ds if d["primary"]), ds[0])
    if str(want).isdigit():
        i = int(want)
        return ds[i - 1] if 1 <= i <= len(ds) else None
    return next((d for d in ds if d["name"] == want), None)


def display_text(d):
    return f"{d['name']} ({d['w']}x{d['h']} at {d['x']},{d['y']}, {d['refresh_hz']:g} Hz, scale {d['scale']:g}{', primary' if d['primary'] else ''})"


def run_record(a, out, kind, programs):
    """The batch's record (machine.py: the time, the source, the programs, the machine) beside its
    logs, said in a line; what of it every case of the batch carries."""
    settings = {"seconds": a.seconds, "memory_mb": a.memory, "size": a.size, "display": getattr(a, "display", None), "displays": displays(),
                "suite": os.path.relpath(a.suite, ROOT), "only": a.only, "jobs": a.jobs, "force": a.force, "ui_args": os.environ.get("GHL_UI_ARGS", ""), "switches": {k: v for k, v in os.environ.items() if k.startswith("GHL_") and k not in ("GHL_UI", "GHL_UI_ARGS")}}
    name, rec = machine.run_record(out, kind, programs, settings)
    print(f"bench-ui {kind}: {machine.line(rec)}; {name}", flush=True)
    src = rec["source"]
    return {"run": name, "commit": src.get("commit"), "dirty": src.get("dirty"), "working_tree": src.get("working_tree"),
            "program_sha256": next(iter(rec["programs"].values()), {}).get("sha256")}


def log_dir(a, new=True):
    """Where a label's logs are: the runner's batch (--batch), else under --date, else today's for a
    new run, else the latest day that has the label (a report of a run of another day)."""
    if getattr(a, "batch", None):
        return a.batch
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
        r = ui_case(c, a, out, card, keeper)
        g = r["generations"]
        print(f"  [{n + 1}/{len(todo)}] {c['id']} {r['status'][:30]:30} 2^{math.log2(max(g, 1)):5.1f} = {g:.3e} in {r['seconds']:5.1f} s  {r['frames'] / max(r['seconds'], 1e-9):5.0f} fps  idle {r['idle_pct'] or '-':>5} %  still {r['longest_still_ms']:7.0f} ms  cpu {r['cpu_pct']} %  gpu {r['gpu_load']} %  ws {r['peak_working_set'] >> 20} MB  {r['holders']}  {c['rule']}  {os.path.basename(c['path'])}", flush=True)
    card.close()
    keeper.close()
    write_summary(a)


def ui_case(c, a, out, card, keeper):
    """A case in the window, made again (up to three times) while the display was not usable for
    the whole of a run, or its window lay behind another for a part of it."""
    for attempt in range(3):
        if not keeper.wait_usable():
            sys.exit("bench-ui: no usable display for an hour; the batch ends here")
        r = ui_run(c, a, out, card, keeper)
        if not r["display"] and not r["behind"]:
            break
        print(f"  {c['id']} {'is made again' if attempt < 2 else 'is left so'}: {r['display'] or r['status']}", flush=True)
    return r


# The longest a rule's kernels may take to compile in a warm run: a window that has not said they
# are ready by then is given up (one that stood still in a stride without end held a batch for good:
# research/logs/2026-12-16), and the rule's first measured run compiles them itself.
WARM_MOST = 120


def warm_run(c, a):
    """A rule's GPU kernels compiled: its pattern played until the kernels are ready (or failed),
    and the state the window gave last with the seconds it took; at most WARM_MOST seconds."""
    t0 = time.time()
    on = ["--display", a.display] if getattr(a, "display", None) else []
    p = own(subprocess.Popen([GHL_UI, c["path"], "--bench", "240", "--memory", str(a.memory), "--size", "960x540", *on], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, errors="replace", cwd=ROOT))
    timer = threading.Timer(WARM_MOST, p.kill)
    timer.start()
    state = "no gauges"
    for line in p.stderr:
        f = line.rstrip("\n").split("\t")
        if f[0] == "ghl-ui: bench-gauges" and len(f) > 9:
            state = f[9]
            if not state.startswith("compiling"):
                break
    timer.cancel()
    p.kill()
    p.wait()
    secs = time.time() - t0
    if secs >= WARM_MOST and (state == "no gauges" or state.startswith("compiling")):
        state = f"given up after {WARM_MOST} s ({state})"
    return state, secs


def warm_path(out, rule):
    """Where a batch notes that a rule's kernels were compiled."""
    return os.path.join(out, "warm", re.sub(r"[^A-Za-z0-9._-]", "_", rule) + ".json")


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
        state, secs = warm_run(c, a)
        print(f"  {c['rule'][:40]:40} {state[:60]:60} {secs:6.1f} s", flush=True)
    keeper.close()


# ---- the report ----------------------------------------------------------------------------------


def time_to(rows, g):
    """The first time a run's rows show `g` generations or more."""
    return min((t for t, x in rows if x >= g), default=None)


def load_ui(out):
    """id -> the window's run of each case, its JSON (as judged now: fb.judged)."""
    res = {}
    d = os.path.join(out, "cases")
    for name in sorted(os.listdir(d)) if os.path.isdir(d) else []:
        r = load_json(os.path.join(d, name)) if name.endswith(".json") else None
        if r is not None:
            res[r["id"]] = fb.judged(r)
    return res


SUMMARY_COLS = ["id", "rule", "pattern", "status", "ui_generations", "ui_log2", "ui_seconds", "golly_generations", "golly_log2", "golly_algo", "ratio_generations",
                "common_log2", "ui_time_to_common", "golly_time_to_common", "ratio_time", "fps", "idle_pct", "worst_gap_ms", "longest_still_ms", "holders", "holder_changes",
                "reclaims", "peak_host_mb", "peak_working_set_mb", "peak_private_mb", "least_avail_mb", "golly_peak_ws_mb", "golly_least_avail_mb", "cpu_pct", "others_pct", "gpu_load", "gpu_proc_load",
                "peak_gpu_proc_mb", "gpu_kernels", "seconds_compiling", "viewport", "scale", "bbox", "display", "notes"]


def summary_row(r, runs):
    """A case's row of summary.tsv: its window's run `r` (its JSON) beside the best of Golly's
    `runs` of it, and the two compared where the window's is `ok`: any other is no run of its case."""
    cid = r["id"]
    gs = [g for g in runs if g["status"] == "ok"]
    best = max(gs, key=lambda g: (g["generations"], -g["seconds"]), default=None)
    row = dict.fromkeys(SUMMARY_COLS, "")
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
                   golly_least_avail_mb=best["least_avail"] >> 20 if "least_avail" in best else "")
    if best and r["status"] == "ok":
        row.update(ratio_generations=f"{G / Gg:.3g}" if Gg > 0 and G > 0 else "")
        # at equal work: the largest power of two both reached (`TIME_LOG2` at the most), the
        # best of Golly's runs to it
        # (by bit_length, not by math.log2, which rounds a count just short of a power of two up to
        # it: 2^61 - 2048, where a pattern growing at the speed of light meets the universe's edge)
        n = min(G.bit_length() - 1, Gg.bit_length() - 1, TIME_LOG2)
        miles = {int(k): v for k, v in r["milestones"].items()}
        if n >= 0 and n in miles:
            tg = min((t for t in (time_to(g["rows"], 1 << n) for g in gs) if t is not None), default=None)
            if tg is not None:
                tu = max(miles[n], 1e-4)
                row.update(common_log2=n, ui_time_to_common=f"{tu:.4f}", golly_time_to_common=f"{tg:.4f}", ratio_time=f"{max(tg, 1e-4) / tu:.3g}")
    return row


def write_summary(a):
    out = log_dir(a, new=False)
    ui, golly = load_ui(out), golly_results(a, select(a))
    lines = [summary_row(r, golly.get(cid, [])) for cid, r in ui.items()]
    with open(os.path.join(out, "summary.tsv"), "w", encoding="utf-8") as f:
        f.write("\t".join(SUMMARY_COLS) + "\n")
        for row in lines:
            f.write("\t".join(str(row[c]) for c in SUMMARY_COLS) + "\n")
    return lines


def cmd_report(a):
    lines = write_summary(a)
    done = [l for l in lines if l["ratio_generations"] != ""]

    def num(l, k):
        return float(l[k])

    print(f"bench-ui '{a.label}': {len(lines)} cases, {len(done)} compared with Golly's ({a.seconds} s, {a.memory} MB)")
    for l in lines:
        if l["status"] != "ok":
            print(f"  not counted: {l['id']} {os.path.basename(l['pattern'])}: {l['status']}")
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
        b.label, b.batch = a.against, None
        other = {l["id"]: l for l in write_summary(b)}
        both = [(l, other[l["id"]]) for l in lines if l["id"] in other and all(x["status"] == "ok" and x["ui_generations"] for x in (l, other[l["id"]]))]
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
    text = "# bench-ui's suite (research/tools/bench_ui.py suite --write), every pattern known that both programs run: id, family, rule, pattern, the rule's patterns known\n"
    for i, (fam, rule, name, n) in enumerate(rows):
        text += f"c{i + 1:03}\t{fam}\t{rule}\t{name}\t{n}\n"
    if a.write:
        with open(a.suite, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    else:
        sys.stdout.write(text)
    print(f"{len(rows)} cases of {len(rules)} rules" + (f" written to {os.path.relpath(a.suite, ROOT)}" if a.write else ""), file=sys.stderr)


# ---- the runner's commands: check, plan, job, finish ------------------------------------------------


def result(obj):
    """The line of a command that the runner reads."""
    print("@result " + json.dumps(obj), flush=True)


def newest_source():
    """The newest file of the sources ghl-ui is built from, and its time."""
    best = (0.0, None)
    for top in ("ui/src", "ghl/src", "ca-rule/src", "ui/Cargo.toml", "ghl/Cargo.toml", "ui/Cargo.lock"):
        p = os.path.join(ROOT, *top.split("/"))
        files = [p] if os.path.isfile(p) else [os.path.join(b, n) for b, _, ns in os.walk(p) for n in ns]
        for q in files:
            best = max(best, (os.path.getmtime(q), q))
    return best


def checks(a):
    """Everything a batch needs, each as {name, ok, required, detail}: detail says what was found or
    what to do. A batch begins only where every required one holds, so that it does not stop hours
    in for want of something that could have been seen at its start."""
    out = []

    def add(name, ok, required, detail):
        out.append({"name": name, "ok": bool(ok), "required": required, "detail": detail})

    add("system", True, False, f"{platform.platform()}; ghl-ui's --bench runs where the window does (on Windows today)")
    add("Python 3.9 or newer", sys.version_info >= (3, 9), True, sys.version.split()[0] + " at " + sys.executable)
    git = shutil.which("git")
    add("git", git, True, git or "install Git for Windows: the run records name the commit, and patterns are taken out of the submodules' history")
    subs_ok = True
    for sub in sources.SUBMODULES:
        d = os.path.join(RESEARCH, sub)
        ok = os.path.isdir(d) and bool(os.listdir(d))
        subs_ok &= ok
        add(f"submodule research/{sub}", ok, True, "checked out" if ok else f"git submodule update --init research/{sub}")
    suite = a.suite
    if not os.path.exists(suite):
        add("suite", False, True, f"no {os.path.relpath(suite, ROOT)}: python research/tools/bench_ui.py suite --write")
    elif subs_ok:
        bad, cases = [], read_suite(suite)
        for c in cases:
            try:
                stage(dict(c))
            except (OSError, SystemExit, subprocess.SubprocessError) as e:
                bad.append(f"{c['id']} {c['name']}: {e}")
        rules = len({c["rule"] for c in cases})
        add("suite's patterns and rules", not bad, True,
            f"{len(cases)} patterns of {rules} rules, each staged with its rule file" if not bad else f"{len(bad)} of {len(cases)} cannot be staged; first: {bad[0]}")
    if os.path.exists(BGOLLY):
        try:
            # with no pattern, bgolly says its version ("This is bgolly 5.1 ...") and its usage
            p = subprocess.run([BGOLLY], capture_output=True, text=True, errors="replace", timeout=20)
            text = p.stdout + p.stderr
        except (OSError, subprocess.SubprocessError) as e:
            text = f"does not run: {e}"
        m = re.search(r"This is bgolly\s+(\d+(?:\.\d+)*)", text)
        add("bgolly", m is not None, True, f"{BGOLLY}: " + (f"bgolly {m.group(1)}" if m else text.strip()[:120] or "says nothing"))
        if m:
            add("bgolly is Golly 5.1's", m.group(1) == "5.1", False, f"bgolly {m.group(1)}: Golly's side of the batch's figures was measured with 5.1")
    else:
        where = r"C:\Program Files\golly" if os.name == "nt" else "a folder on the PATH"
        add("bgolly", False, True, f"no {BGOLLY}: install Golly 5.1 (https://golly.sourceforge.io) to {where}, or set BGOLLY to its bgolly")
    if os.path.exists(GHL_UI):
        add("ghl-ui", True, True, GHL_UI)
        ds = displays()
        d = pick_display(a.display, ds)
        listing = "; ".join(f"{i}: {display_text(x)}" for i, x in enumerate(ds, 1))
        if d is None:
            add("the batch's display", False, True, f"no display {a.display or 'primary'!r}: " + (f"--display takes a number or a name of {listing}" if ds else "ghl-ui --displays names none"))
        else:
            w, h = (int(x) for x in a.size.split("x"))
            fits = w <= d["w"] and h <= d["h"]
            add("the batch's display", fits, True, display_text(d) + ("" if fits else f": a {a.size} window does not lie on it whole; a smaller --size, or another --display")
                + (f". All: {listing}" if len(ds) > 1 else ""))
            made = getattr(a, "display_made", None)
            if made and any(made[k] != d[k] for k in ("w", "h", "refresh_hz", "scale")):
                add("the display as the batch began", False, False, f"it was {display_text(made)} when the batch was made: runs of another mode do not compare")
        t, newest = newest_source()
        fresh = os.path.getmtime(GHL_UI) >= t
        add("ghl-ui built after its sources", fresh, False,
            "yes" if fresh else f"{os.path.relpath(newest, ROOT)} is newer: cd ui && cargo build --release (the batch measures the binary as it is)")
    else:
        add("ghl-ui", False, True, f"no {GHL_UI}: cd ui && cargo build --release (or set GHL_UI)")
    total = sysprobe.memory()[0]
    need = (a.memory * max(a.jobs, 1) + 4096) << 20
    add("memory for the budget", total >= need, False,
        (f"{total / 2**30:.0f} GB in the machine" if total else "the machine's memory is not known here") +
        f"; {a.jobs} runs of bgolly at a time at {a.memory} MB each and 4 GB for the rest take {need / 2**30:.0f} GB"
        + ("" if total >= need else ": a smaller --memory or --jobs 1, or runs may page"))
    add("what is read of a run", True, False, sysprobe.what())
    smi = shutil.which("nvidia-smi")
    add("nvidia-smi", smi, False, smi or "not found: the GPU's load, memory and power stay blank in the logs")
    free = shutil.disk_usage(RESEARCH).free
    add("room on the disk", free >= 2 << 30, True, f"{free / 2**30:.1f} GB free under research/ (a batch's logs and its ZIP take some 100 MB at the most)")
    locked, saver = awake.session_locked(), awake.screensaver_running()
    add("a usable display", not locked and not saver, False,
        f"{awake.KIND}; " + ("the session is open and no screensaver runs" if not (locked or saver) else
                             f"{'the session is locked' if locked else 'a screensaver runs'}: every run waits until the display is usable again"))
    return out


def cmd_check(a):
    b = find_batch(a.label)
    if b:
        # a batch made earlier keeps its own suite and budget
        bj = load_json(os.path.join(b, "batch.json")) or {}
        a.suite = os.path.join(b, "suite.tsv")
        a.memory, a.size = bj.get("memory", a.memory), bj.get("size", a.size)
        a.display, a.display_made = bj.get("display") or a.display, bj.get("display_made")
    cs = checks(a)
    if a.json:
        result(cs)
    else:
        for c in cs:
            mark = "ok  " if c["ok"] else ("FAIL" if c["required"] else "warn")
            print(f"{mark}  {c['name']:40} {c['detail']}")
    if not all(c["ok"] for c in cs if c["required"]):
        sys.exit(1)


def find_batch(label):
    """The folder of an existing batch of the runner's with this label, the latest day's; None."""
    logs = os.path.join(RESEARCH, "logs")
    days = sorted(d for d in os.listdir(logs) if os.path.exists(os.path.join(logs, d, "bench-ui", label, "batch.json")))
    return os.path.join(logs, days[-1], "bench-ui", label) if days else None


def load_batch(a):
    """The batch of --batch: its settings put into `a`, its suite the batch's own."""
    b = load_json(os.path.join(a.batch, "batch.json"))
    if b is None:
        sys.exit(f"no batch in {a.batch} (bench_ui.py plan makes one)")
    a.label, a.seconds, a.memory, a.size, a.only = b["label"], b["seconds"], b["memory"], b["size"], b["only"]
    a.display = b.get("display")  # None in a batch made before batches had one: the primary display
    a.suite, a.jobs, a.date = os.path.join(a.batch, "suite.tsv"), b.get("jobs", 2), None
    return b


def opening(a, cases, out):
    """key -> `ok`, or the refusal ghl-ui would show, of every case: each pattern opened as the
    window opens it (`ghl-ui --opens`: its reader, its rule found, its universe made and loaded),
    so that only what opens is scheduled. Kept in the batch (opens.json) for the build of ghl-ui
    that was asked, and asked again of another build."""
    path = os.path.join(out, "opens.json")
    sha = machine.sha256(GHL_UI) if os.path.exists(GHL_UI) else None
    kept = load_json(path) or {}
    said = dict(kept.get("cases", {})) if kept.get("program") == sha else {}
    todo = [c for c in cases if c["key"] not in said]
    if todo:
        print(f"bench-ui: opening {len(todo)} patterns as the window opens them (ghl-ui --opens)", flush=True)

    def ask(chunk):
        try:
            p = subprocess.run([GHL_UI, "--memory", str(a.memory), "--opens", *[c["path"] for c in chunk]],
                               capture_output=True, text=True, errors="replace", timeout=600)
            text, code = p.stdout, p.returncode
        except (OSError, subprocess.SubprocessError) as e:
            text, code = "", str(e)
        by_path = {}
        for line in text.splitlines():
            f = line.split("\t", 2)
            if f[0] == "opens" and len(f) == 3:
                by_path[f[1]] = f[2]
        return by_path, code

    for i in range(0, len(todo), 40):
        chunk = todo[i:i + 40]
        by_path, code = ask(chunk)
        for c in chunk:
            if c["path"] not in by_path and len(chunk) > 1:
                # the program ended on one of them: each alone, to know which
                one, code1 = ask([c])
                by_path[c["path"]] = one.get(c["path"], f"ghl-ui ended on it (exit code {code1})")
            said[c["key"]] = by_path.get(c["path"], f"ghl-ui ended on it (exit code {code})")
    if todo:
        dump_atomic(path, {"program": sha, "cases": said}, indent=1)
    return said


def case_state(a, c, out, opens="ok"):
    """What of a case is done: Golly's runs (by algorithm), the window's run, its mark; and where
    the window does not open its pattern, why (`opens`: the case is then not scheduled)."""
    runs = {algo: golly_result(a, c, algo) for algo in golly_algos(c)}
    j = load_json(os.path.join(out, "cases", c["id"] + ".json"))
    # a window's run counts as done where it ended well; any other (the program's exit code, no
    # bench lines, the harness's kill, the window not wholly on the display or behind others,
    # another rule than the pattern's) is made again at the batch's next start, once a session: a
    # run cut short by a bug is measured again once it is fixed (the frames' watch ended runs at
    # the universe's edge: research/logs/2026-12-16)
    ok = j is not None and j["status"] == "ok"
    # (a batch from before 2026-12-27, whose status says nothing of the rule, is not opened again for
    # such a run, by whatever machine: the run stays done, and has no mark)
    point = fb.case_point(summary_row(j, [r for r in runs.values() if r]), j) if ok and not fb.other_rule(j) else None
    return {"id": c["id"], "family": c["family"], "rule": c["rule"], "name": c["name"], "key": c["key"],
            "algos": list(runs), "golly_done": [k for k, r in runs.items() if r], "ui_done": ok,
            "ui_status": j["status"] if j else None, "point": point, "refused": None if opens == "ok" else opens}


def cmd_plan(a):
    """Make the batch of --label (today's folder) or open the one that exists (whatever day it was
    made), and say as JSON what is done and what is left. A batch keeps the settings and the suite
    it was made with: settings given that differ from them are refused."""
    out = find_batch(a.label)
    given = {k: getattr(a, k) for k in DEFAULTS if getattr(a, k) is not None}
    if out is None:
        out = log_dir(argparse.Namespace(batch=None, date=a.date, label=a.label))
        os.makedirs(os.path.join(out, "cases"), exist_ok=True)
        if not os.path.exists(a.suite):
            sys.exit(f"no {a.suite}: python research/tools/bench_ui.py suite --write")
        ds = displays()
        d = pick_display(a.display, ds)
        if d is None:
            sys.exit(f"bench-ui: no display {a.display or 'primary'!r} among " + ("; ".join(display_text(x) for x in ds) or "none ghl-ui names"))
        shutil.copyfile(a.suite, os.path.join(out, "suite.tsv"))
        # the display by its name: every run of the batch, in every session, on that one
        b = {"label": a.label, "created": machine.now(), **DEFAULTS, **given, "only": a.only, "jobs": a.jobs,
             "display": d["name"], "display_made": d, "suite_from": os.path.relpath(a.suite, ROOT).replace(os.sep, "/")}
        dump_atomic(os.path.join(out, "batch.json"), b, indent=1)
        print(f"bench-ui: a new batch '{a.label}' in {os.path.relpath(out, ROOT)}", flush=True)
    else:
        b = load_json(os.path.join(out, "batch.json"))
        differ = [f"{k} {b[k]} (not {v})" for k, v in given.items() if b[k] != v]
        if a.only is not None and a.only != b["only"]:
            differ.append(f"only {b['only']!r} (not {a.only!r})")
        if a.display is not None:
            d = pick_display(a.display, displays())
            if d is None or d["name"] != b.get("display"):
                differ.append(f"display {b.get('display') or 'primary'} (not {a.display})")
        if differ:
            sys.exit(f"bench-ui: the batch '{a.label}' in {os.path.relpath(out, ROOT)} was made with " + ", ".join(differ) +
                     ": a batch keeps its settings; another label makes a new one")
        print(f"bench-ui: the batch '{a.label}' in {os.path.relpath(out, ROOT)}, made {b['created']['local']}", flush=True)
    a.batch = out
    load_batch(a)
    cases = select(a)
    said = opening(a, cases, out)
    states = [case_state(a, c, out, said.get(c["key"], "ok")) for c in cases]
    refused = [s for s in states if s["refused"]]
    if refused:
        print(f"bench-ui: {len(refused)} patterns do not open in the window and are not scheduled: "
              + "; ".join(f"{s['id']} {s['refused']}" for s in refused[:5]), flush=True)
    live = [s for s in states if not s["refused"]]
    warm_done = sorted({c["rule"] for c in cases if os.path.exists(warm_path(out, c["rule"]))})
    session = load_json(os.path.join(out, "session.json")) or {}
    if any(not s["ui_done"] for s in live):
        session["ui"] = run_record(a, out, "ui", {"ghl-ui": GHL_UI})
    if any(len(s["golly_done"]) < len(s["algos"]) for s in live):
        session["golly"] = run_record(a, golly_dir(a), "golly", {"bgolly": BGOLLY})
    dump_atomic(os.path.join(out, "session.json"), session, indent=1)
    zp = out + ".zip"
    result({"batch": out, "label": a.label, "settings": {**{k: b[k] for k in ("seconds", "memory", "size", "only")}, "display": b.get("display")},
            "created": b["created"]["local"], "cases": states, "warm_done": warm_done, "zip": zp if os.path.exists(zp) else None})


def cmd_job(a):
    """One run of one case: `ui` (the window, made again while the display was not usable), `golly`
    (bgolly with --algo), or `warm` (the case's rule's kernels compiled). Its result goes where the
    batch commands put it, and a line of it to the runner."""
    if a.lifeline:
        lifeline()
    load_batch(a)
    out = a.batch
    found = [c for c in read_suite(a.suite) if c["id"] == a.case]
    if not found:
        sys.exit(f"no case {a.case} in {a.suite}")
    c = stage(found[0])
    session = load_json(os.path.join(out, "session.json")) or {}
    if a.kind == "golly":
        if a.algo not in golly_algos(c):
            sys.exit(f"{c['id']} ({c['rule']}) is not run with {a.algo}: {', '.join(golly_algos(c))}")
        a.run = session.get("golly", {})
        os.makedirs(golly_dir(a), exist_ok=True)
        keeper = awake.Keeper(log=os.path.join(golly_dir(a), "awake.tsv"), quiet=True)
        keeper.wait_usable()
        r = golly_run(c, a.algo, a)
        keeper.close()
        print(f"{c['id']} {a.algo}: {r['status']}; 2^{math.log2(max(r['generations'], 1)):.1f} in {r['seconds']:.2f} s", flush=True)
        result({"status": r["status"], "generations": r["generations"], "seconds": r["seconds"]})
        return
    if not os.path.exists(GHL_UI):
        sys.exit(f"no {GHL_UI}: cd ui && cargo build --release")
    if a.kind == "warm":
        keeper = awake.Keeper(quiet=True)
        keeper.wait_usable()
        state, secs = warm_run(c, a)
        keeper.close()
        os.makedirs(os.path.join(out, "warm"), exist_ok=True)
        dump_atomic(warm_path(out, c["rule"]), {"rule": c["rule"], "case": c["id"], "state": state, "seconds": round(secs, 2), "time": machine.now()})
        print(f"{c['rule']}: {state} after {secs:.1f} s", flush=True)
        result({"status": "ok", "state": state, "seconds": round(secs, 2)})
        return
    a.run = session.get("ui", {})
    os.makedirs(os.path.join(out, "cases"), exist_ok=True)
    keeper = awake.Keeper(log=os.path.join(out, "awake.tsv"))
    card = GpuCard()
    try:
        r = ui_case(c, a, out, card, keeper)
    finally:
        card.close()
        keeper.close()
    row = summary_row(r, [g for g in (golly_result(a, c, algo) for algo in golly_algos(c)) if g])
    print(f"{c['id']}: {r['status']}; 2^{math.log2(max(r['generations'], 1)):.1f} in {r['seconds']:.1f} s; "
          f"{row['fps']} fps; against bgolly x{row['ratio_generations'] or '-'}", flush=True)
    result({"status": r["status"], "generations": r["generations"], "seconds": r["seconds"], "fps": row["fps"],
            "ratio": row["ratio_generations"], "golly_generations": row["golly_generations"], "display": r["display"],
            "point": fb.case_point(row, r) if r["status"] == "ok" else None})


def pack(a, cases):
    """The batch as one ZIP beside its folder (LABEL.zip): every file of the folder, and Golly's runs
    of its cases with the records of the batches that made them. Written whole or not at all."""
    out = a.batch
    label = os.path.basename(out)
    dst = out + ".zip"
    gd = golly_dir(a)
    with zipfile.ZipFile(dst + ".part", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for base, dirs, files in os.walk(out):
            dirs.sort()
            for n in sorted(files):
                if not n.endswith(".part"):
                    p = os.path.join(base, n)
                    z.write(p, os.path.join(label, os.path.relpath(p, out)))
        records = set()
        # (a batch that carries its own copy of Golly's runs has them in the walk above already)
        for c in cases if os.path.normcase(os.path.abspath(gd)) != os.path.normcase(os.path.abspath(os.path.join(out, "golly"))) else []:
            for algo in golly_algos(c):
                base = golly_base(a, c, algo)
                for ext in (".json", ".tsv", ".proc.tsv"):
                    if os.path.exists(base + ext):
                        z.write(base + ext, os.path.join(label, "golly", os.path.basename(base + ext)))
                r = load_json(base + ".json")
                if r and r.get("run"):
                    records.add(r["run"])
        for name in sorted(records):
            if os.path.exists(os.path.join(gd, name)):
                z.write(os.path.join(gd, name), os.path.join(label, "golly", name))
    os.replace(dst + ".part", dst)
    return dst


def cmd_finish(a):
    """The batch's end: summary.tsv and report.txt (the report), its own figure (fig_bench_ui.py;
    figure.err where it cannot be laid out), and the ZIP of it all."""
    load_batch(a)
    cases = select(a)
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        cmd_report(a)
    report = os.path.join(a.batch, "report.txt")
    with open(report, "w", encoding="utf-8") as f:
        f.write(buf.getvalue())
    print(buf.getvalue(), flush=True)
    fig, err = os.path.join(a.batch, "fig_bench_ui.svg"), os.path.join(a.batch, "figure.err")
    p = subprocess.run([sys.executable, os.path.join(HERE, "fig_bench_ui.py"), "--run", a.batch, "--out", fig],
                       capture_output=True, text=True, errors="replace", cwd=ROOT)
    if p.returncode == 0:
        if os.path.exists(err):
            os.remove(err)
        figure = fig
    else:
        with open(err, "w", encoding="utf-8") as f:
            f.write(p.stdout + p.stderr)
        figure = None
        print(f"the figure could not be drawn (figure.err): {(p.stderr.strip().splitlines() or ['?'])[-1]}", flush=True)
    dst = pack(a, cases)
    print(f"packed: {os.path.relpath(dst, ROOT)} ({os.path.getsize(dst) / 2**20:.1f} MB)", flush=True)
    result({"zip": dst, "bytes": os.path.getsize(dst), "figure": figure, "report": report})


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("command", choices=["suite", "golly", "warm", "ui", "report", "check", "plan", "job", "finish"])
    ap.add_argument("kind", nargs="?", choices=["ui", "golly", "warm"], help="job: which run of the case")
    ap.add_argument("--seconds", type=int)
    ap.add_argument("--memory", type=int)
    ap.add_argument("--size")
    ap.add_argument("--display", help="the display the window runs on: primary (the default), a number as check lists them, or a name; a batch keeps the one it was made with")
    ap.add_argument("--suite", default=SUITE)
    ap.add_argument("--only")
    ap.add_argument("--label", default="run")
    ap.add_argument("--against")
    ap.add_argument("--date")
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--force", action="store_true")
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--batch", help="job, finish: the batch's folder (plan says it)")
    ap.add_argument("--case", help="job: the case's id")
    ap.add_argument("--algo", help="job golly: the algorithm")
    ap.add_argument("--json", action="store_true", help="check: one line of JSON")
    ap.add_argument("--lifeline", action="store_true", help="job: end with everything it started when standard input closes (the runner's)")
    a = ap.parse_args()
    if a.command != "plan":
        # plan tells settings given from defaults; every other command takes the defaults
        for k, v in DEFAULTS.items():
            if getattr(a, k) is None:
                setattr(a, k, v)
    if a.command == "job" and not (a.kind and a.batch and a.case) or a.command == "finish" and not a.batch:
        ap.error(f"{a.command} needs " + ("ui|golly|warm, --batch and --case" if a.command == "job" else "--batch"))
    {"suite": cmd_suite, "golly": cmd_golly, "warm": cmd_warm, "ui": cmd_ui, "report": cmd_report,
     "check": cmd_check, "plan": cmd_plan, "job": cmd_job, "finish": cmd_finish}[a.command](a)


if __name__ == "__main__":
    main()
