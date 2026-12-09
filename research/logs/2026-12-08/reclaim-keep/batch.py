"""The eng-reclaim-keep batch (ui/spec.html; engine's commands of 2026-12-08), run under
research/tools/timed.py, which wakes and holds the display and holds the timer at 1 ms:

    python research/tools/timed.py --load-log research/logs/2026-12-08/reclaim-keep/load-1.tsv -- \
        python research/logs/2026-12-08/reclaim-keep/batch.py 1
    python research/tools/timed.py --load-log research/logs/2026-12-08/reclaim-keep/load-2.tsv -- \
        python research/logs/2026-12-08/reclaim-keep/batch.py 2

Part 1, the library before and after (B = master 39605c7, N = the working tree with engine's
change): reclaimbench, both soups of Life at the default limit and at 1 GB, Speed::Max, 45 s a run,
in the order base quiet, new quiet, new loaded, base loaded, new loaded at normal priority. "Loaded":
four busy processes at normal priority, one a core, as in research/logs/2026-12-08/contention.
Part 2: the latency test quiet, its busy-machine variant (which spins its own load), and the app's
four run.max-memo cases (fullscreen, a minute each).
"""
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
B = Path(r"C:\git\rust\hutton32-gpu-ab\bin-base")
N = Path(r"C:\git\rust\hutton32-gpu-ab\bin-new")
ARGS = ["--only", "Life soup/recursion/max", "--small-mb", "1024", "--seconds", "45"]
UI = ROOT / "ui" / "target" / "release" / "ghl-ui.exe"
APP_LOG = ROOT / "research" / "logs" / "2026-12-08" / "max-memo" / "app.tsv"


ABOVE_NORMAL_CLASS = 0x00008000


def hog(n):
    return [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(n)]


def run(name, cmd, load=0, flags=0, timeout=None):
    # a run that outlives its time is killed (subprocess.run kills the child it started) and its
    # output kept: in batch 8 an app whose frames thread had died ran on for 73 minutes
    if timeout is None:
        timeout = 180 if str(UI) in cmd else 900
    hogs = hog(load)
    t = time.time()
    try:
        print(f"== {time.strftime('%H:%M:%S')} {name}{' (loaded)' if load else ''}", flush=True)
        try:
            r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace", creationflags=flags, timeout=timeout)
            stdout, stderr, code = r.stdout, r.stderr, r.returncode
        except subprocess.TimeoutExpired as e:
            dec = lambda b: (b.decode("utf-8", "replace") if isinstance(b, bytes) else b) or ""
            stdout, stderr, code = dec(e.stdout), dec(e.stderr), f"killed after {timeout} s"
        (HERE / f"{name}.out").write_text(stdout + ("\n--- stderr ---\n" + stderr if stderr.strip() else ""), encoding="utf-8")
        keep = [l for l in stdout.splitlines() if l.startswith(("Life soup", "a soup of Life", "test ", "test result"))]
        for l in keep:
            print(f"   {l}", flush=True)
        print(f"   exit {code}, {time.time() - t:.0f} s", flush=True)
    finally:
        for p in hogs:  # only the processes started here, by handle
            p.terminate()
        for p in hogs:
            p.wait()
    time.sleep(3)


def part1():
    for name, exe, load, extra in [("base-quiet", B, 0, []), ("new-quiet", N, 0, []), ("new-load", N, 4, []),
                                   ("base-load", B, 4, []), ("new-normal-load", N, 4, ["--priority", "normal"])]:
        run(name, [str(exe / "reclaimbench.exe"), *ARGS, *extra, "--log", str(HERE / name)], load)


def part2():
    lat = ["--ignored", "--exact", "--nocapture", "--test-threads", "1"]
    run("latency-quiet", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up", *lat])
    run("latency-busy", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", *lat])
    APP_LOG.parent.mkdir(parents=True, exist_ok=True)
    for soup in ["512", "2560x1440"]:
        for mem in [[], ["--memory", "1024"]]:
            name = f"app-{soup}{'-1gb' if mem else ''}"
            run(name, [str(UI), "--fullscreen", "--one", "--soup", soup, "--recursion", *mem, "--measure", "60", "--log", str(APP_LOG)])


def part1b():
    """The new library again after engine's second fix (the copy helpers of a node array and the
    rule-table builder inherit the waiter's priority), quiet and loaded; then part 2."""
    for name, load in [("new-quiet2", 0), ("new-load2", 4)]:
        run(name, [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / name)], load)
    part2()


def part1c():
    """Whether what still holds frames up under load at the default limit is a thread of the
    process left at normal priority: the same loaded run with the whole process in the
    ABOVE_NORMAL priority class, which raises every thread of it (the session's to 11, a normal
    one to 10, above the busy processes' 8)."""
    run("new-load-class-above", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load-class-above")], 4,
        ABOVE_NORMAL_CLASS)


def part1d():
    """After engine's third change (ghl-free frees each piece at its dropper's priority; the GHL_SLOW
    trace): the loaded set traced (every event of 5 ms or more, and each late frame with what ran in
    it, on stderr), the loaded and quiet sets untraced, and both latency tests."""
    import os
    os.environ["GHL_SLOW"] = "5"
    run("new-load3-trace", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load3-trace")], 4)
    del os.environ["GHL_SLOW"]
    run("new-load3", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load3")], 4)
    run("new-quiet3", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-quiet3")])
    lat = ["--ignored", "--exact", "--nocapture", "--test-threads", "1"]
    run("latency-busy3", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", *lat])
    run("latency-quiet3", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up", *lat])


def part1e():
    """After engine's fourth change (every thread a stride waits for is raised by its maker, by
    handle, before it first runs: prio::scope, Inherit::give): the loaded set traced and untraced,
    the quiet set, both latency tests, then the app's four runs (part 2's)."""
    import os
    os.environ["GHL_SLOW"] = "5"
    run("new-load4-trace", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load4-trace")], 4)
    del os.environ["GHL_SLOW"]
    run("new-load4", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load4")], 4)
    run("new-quiet4", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-quiet4")])
    part2_suffix("4")


def part2_suffix(sfx):
    lat = ["--ignored", "--exact", "--nocapture", "--test-threads", "1"]
    run(f"latency-busy{sfx}", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", *lat])
    run(f"latency-quiet{sfx}", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up", *lat])
    app_runs(sfx)


def app_runs(sfx, load=0):
    for soup in ["512", "2560x1440"]:
        for mem in [[], ["--memory", "1024"]]:
            name = f"app{sfx}-{soup}{'-1gb' if mem else ''}"
            run(name, [str(UI), "--fullscreen", "--one", "--soup", soup, "--recursion", *mem, "--measure", "60", "--log", str(APP_LOG)],
                load)


def part1f():
    """After engine's fifth change (a node array made ahead is copied in parts in the grow turns,
    bounded by time, the nodes memoized into after their copy copied again; the harness takes
    frames on a thread at HIGHEST and counts stills, repeats and misses): the loaded set traced and
    untraced, then master and the new library quiet, side by side, for the cost of the copied mark
    in generations/s."""
    import os
    os.environ["GHL_SLOW"] = "5"
    run("new-load5-trace", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load5-trace")], 4)
    del os.environ["GHL_SLOW"]
    run("new-load5", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-load5")], 4)
    run("base-quiet5", [str(B / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "base-quiet5")])
    run("new-quiet5", [str(N / "reclaimbench.exe"), *ARGS, "--log", str(HERE / "new-quiet5")])


def part2f():
    """Both latency tests, then the app's four run.max-memo cases quiet and under the same load of
    four busy processes."""
    lat = ["--ignored", "--exact", "--nocapture", "--test-threads", "1"]
    run("latency-busy5", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", *lat])
    run("latency-quiet5", [str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up", *lat])
    app_runs("5")
    app_runs("5-load", 4)


def part6():
    """The session's thread at three priorities under the busy-machine test's own load (four busy
    threads on four logical processors), traced (GHL_SLOW=5: each late frame with what ran in it
    and how long the session's thread itself ran), four rounds, interleaved: above normal (9, the
    default), THREAD_PRIORITY_TIME_CRITICAL (15), and above normal under MMCSS ("Games"). A run
    stops at its first late frame, so what counts is how many runs fail and after how long."""
    import os
    os.environ["GHL_SLOW"] = "5"
    lat = ["--ignored", "--exact", "--nocapture", "--test-threads", "1"]
    for rnd in range(1, 5):
        for prio in ["above", "critical", "mmcss"]:
            os.environ["GHL_PRIORITY"] = prio
            name = f"p6-{prio}-{rnd}"
            t = time.time()
            print(f"== {time.strftime('%H:%M:%S')} {name}", flush=True)
            r = subprocess.run([str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", *lat], cwd=ROOT,
                               capture_output=True, text=True, encoding="utf-8", errors="replace")
            (HERE / f"{name}.out").write_text(r.stdout + "\n--- stderr ---\n" + r.stderr, encoding="utf-8")
            for l in r.stdout.splitlines():
                if "frame gaps" in l:
                    print("   " + l[l.find("a soup"):l.find("; the generation")], flush=True)
            for l in r.stderr.splitlines():
                if "late frame" in l or "MMCSS" in l or "mmcss" in l:
                    print("   " + l.strip(), flush=True)
            print(f"   exit {r.returncode}, {time.time() - t:.0f} s", flush=True)
            time.sleep(3)
    del os.environ["GHL_PRIORITY"], os.environ["GHL_SLOW"]


def part7():
    """Generations a second, quiet, reclaimbench of the recursion at Speed::Max on both soups and
    both limits, 20 s a run, two rounds interleaved: master; the new library (its default now turns
    the asked marks over by misses as well as steps); the new one with the old turnover every 8
    steps (GHL_AB=ask-steps, what batch 5 ran), with no asked marks (ask-off), and with nothing made
    ahead (ahead-off)."""
    import os
    args = ["--only", "Life soup/recursion/max", "--small-mb", "1024", "--seconds", "20"]
    for rnd in range(1, 3):
        for name, exe, ab in [("master", B, None), ("new", N, None), ("ask-steps", N, "ask-steps"), ("ask-off", N, "ask-off"),
                              ("ahead-off", N, "ahead-off")]:
            if ab:
                os.environ["GHL_AB"] = ab
            run(f"p7-{name}-{rnd}", [str(exe / "reclaimbench.exe"), *args, "--log", str(HERE / f"p7-{name}-{rnd}")])
            os.environ.pop("GHL_AB", None)


def part8():
    """The app's four run.max-memo cases with the session's thread in MMCSS ("Games", the default
    the user chose on 2026-12-09), the frames thread at THREAD_PRIORITY_HIGHEST alone and in MMCSS
    as well (--frames-mmcss), interleaved by case: first under four busy processes, then quiet. Each
    line of app.tsv names both threads' priorities and carries the longest still."""
    for load, tag in [(4, "load"), (0, "quiet")]:
        for soup in ["512", "2560x1440"]:
            for mem in [[], ["--memory", "1024"]]:
                for frames in [[], ["--frames-mmcss"]]:
                    name = f"app8-{tag}-{soup}{'-1gb' if mem else ''}{'-fmmcss' if frames else ''}"
                    run(name, [str(UI), "--fullscreen", "--one", "--soup", soup, "--recursion", *mem, *frames, "--measure", "60",
                               "--log", str(APP_LOG)], load)


def part8b():
    """The four quiet cases of the big soup that batch 8 did not reach (its first hung: the frames
    thread panicked as the app started, and the session ran on without frames)."""
    for mem in [[], ["--memory", "1024"]]:
        for frames in [[], ["--frames-mmcss"]]:
            name = f"app8b-quiet-2560x1440{'-1gb' if mem else ''}{'-fmmcss' if frames else ''}"
            run(name, [str(UI), "--fullscreen", "--one", "--soup", "2560x1440", "--recursion", *mem, *frames, "--measure", "60",
                       "--log", str(APP_LOG)])


def part9():
    """The asked marks' fix against what came before, quiet: reclaimbench of the recursion at
    Speed::Max on both soups and both limits, 20 s a run, two rounds interleaved (the second in the
    reverse order). fix = bin-fix (engine, 2026-12-09 06:45): turnover every 8 steps again, clearing
    only the words a half set; new = bin-new (04:54), turnover after 8 steps and as many misses as a
    quarter of the words (batch 7's "new", batch 8's library); ask-steps = bin-asksteps (06:49), the
    fix's tree with batch 5's turnover (every 8 steps, a memset of every word); master = bin-base
    (generations a second only: its bench has no stills). The three new builds at above normal, as
    in batch 7, so that their lines compare with its rows (master's bench has no --priority)."""
    F = B.parent / "bin-fix"
    S = B.parent / "bin-asksteps"
    args = ["--only", "Life soup/recursion/max", "--small-mb", "1024", "--seconds", "20"]
    above = ["--priority", "above"]
    builds = [("master", B, []), ("new", N, above), ("fix", F, above), ("ask-steps", S, above)]
    for rnd in range(1, 3):
        for name, exe, extra in (builds if rnd == 1 else builds[::-1]):
            run(f"p9-{name}-{rnd}", [str(exe / "reclaimbench.exe"), *args, *extra, "--log", str(HERE / f"p9-{name}-{rnd}")])


def part9b():
    """run.max-memo on the app built with the fix (ghl-ui.exe of 06:52, UI's frames-thread fixes,
    both threads in MMCSS by default): fullscreen, a minute a run, both soups at the default limit
    and at 1 GB, first under four busy processes, then quiet."""
    for load, tag in [(4, "load"), (0, "quiet")]:
        for soup in ["512", "2560x1440"]:
            for mem in [[], ["--memory", "1024"]]:
                name = f"app9-{tag}-{soup}{'-1gb' if mem else ''}"
                run(name, [str(UI), "--fullscreen", "--one", "--soup", soup, "--recursion", *mem, "--measure", "60",
                           "--log", str(APP_LOG)], load)


def part9c():
    """Why batch 9b failed where the bench passed, on the big soup at 1 GB: the app's view is the
    whole 2560x1440 screen against the bench's 512x512 cells, so its frames cut far more on the
    session's thread. Quiet with GHL_TRACE=1 (each reclaim job's turns, work and wall); loaded with
    GHL_SLOW=5 (each late frame with what ran in it); loaded with --frames-highest; loaded as 9b."""
    big = [str(UI), "--fullscreen", "--one", "--soup", "2560x1440", "--recursion", "--memory", "1024", "--measure", "60",
           "--log", str(APP_LOG)]
    os.environ["GHL_TRACE"] = "1"
    run("app9c-quiet-2560x1440-1gb-trace", big)
    del os.environ["GHL_TRACE"]
    os.environ["GHL_SLOW"] = "5"
    run("app9c-load-2560x1440-1gb-slow", big, 4)
    del os.environ["GHL_SLOW"]
    run("app9c-load-2560x1440-1gb-fhigh", big + ["--frames-highest"], 4)
    run("app9c-load-2560x1440-1gb", big, 4)


def part9d():
    """Catch a loaded late frame with UI's new stderr lines (the app of 07:28, the library of fix
    (a)): "sections (median/p99/longest ms)" with the app lock's wait and the texture's wait, and
    "the longest gap, X ms: ..." split into sections and "the rest" (the thread not running). The
    big soup at 1 GB under four busy processes, where 4 runs of 7 had late frames; two plain, two
    with GHL_SLOW=5 for the session's side of the same frames, alternated."""
    big = [str(UI), "--fullscreen", "--one", "--soup", "2560x1440", "--recursion", "--memory", "1024", "--measure", "60",
           "--log", str(APP_LOG)]
    for i in range(1, 3):
        run(f"app9d-load-2560x1440-1gb-{i}", big, 4)
        os.environ["GHL_SLOW"] = "5"
        run(f"app9d-load-2560x1440-1gb-slow-{i}", big, 4)
        del os.environ["GHL_SLOW"]


def part9e():
    """Engine's check that the app's quiet stills on the big soup are its warm-up, not its view:
    reclaimbench of bin-view (07:32, fix (a)'s library with --view, --device-frames and --warm), the
    big soup at both limits, quiet, 20 s, two rounds interleaved, the session at its default (MMCSS).
    view = the app's 2560x1440 view on device frames, timed once settled; warm = the same timed from
    2 s of play, as the app times; small = the default 512x512 view cut on the CPU, as in batch 9."""
    V = B.parent / "bin-view"
    args = ["--only", "Life soup 2560x1440/recursion/max", "--small-mb", "1024", "--seconds", "20"]
    app_view = ["--view", "2560x1440", "--device-frames"]
    variants = [("view", app_view), ("warm", app_view + ["--warm", "2"]), ("small", [])]
    for rnd in range(1, 3):
        for name, extra in (variants if rnd == 1 else variants[::-1]):
            run(f"p9e-{name}-{rnd}", [str(V / "reclaimbench.exe"), *args, *extra, "--log", str(HERE / f"p9e-{name}-{rnd}")])


def part10():
    """Engine's A/B of the cap on a session's raised threads (the user's choice of 2026-12-09: one
    fewer than the logical processors, the session's own included; `prio::raised_cap`) and of the
    grow turns taken nearest-to-doubling first. The app built from the working tree after engine's
    08:25 change, loaded (four busy processes), the big soup at 1 GB, a minute a run, three arms in
    one binary by environment, rotated each round: cap = the default; nocap = GHL_RAISED_CAP=none
    (the threads as before the cap); above = the cap with GHL_PRIORITY=above (the session's thread
    above normal, out of MMCSS, the frames thread in MMCSS alone: whether the two sharing the task
    "Games" is what keeps the frames thread from running). Four rounds, about 15 min."""
    big = [str(UI), "--fullscreen", "--one", "--soup", "2560x1440", "--recursion", "--memory", "1024", "--measure", "60",
           "--log", str(APP_LOG)]
    arms = [("cap", {}), ("nocap", {"GHL_RAISED_CAP": "none"}), ("above", {"GHL_PRIORITY": "above"})]
    for rnd in range(1, 5):
        k = (rnd - 1) % len(arms)
        for name, env in arms[k:] + arms[:k]:
            os.environ.update(env)
            try:
                run(f"app10-load-2560x1440-1gb-{name}-{rnd}", big, 4)
            finally:
                for v in env:
                    del os.environ[v]


def part10b():
    """Engine's quiet check of the same change in generations a second: reclaimbench of bin-view
    (07:32: fix (a), no cap, grow turns lowest level first) against bin-cap (08:25: the cap and
    the grow turns nearest-to-doubling first), both soups, Speed::Max, the recursion at the default
    limit and at 1 GB and every engine (plain cells' pools, where the cap takes a thread), 20 s a
    run, two rounds interleaved, the session at its default (MMCSS). GHL_SLOW=20: every event of 20
    ms or more on stderr, so that the .out files count the tables grown at once of each build."""
    V, C = B.parent / "bin-view", B.parent / "bin-cap"
    args = ["--only", "Life soup//max", "--small-mb", "1024", "--seconds", "20"]
    builds = [("base", V), ("cap", C)]
    os.environ["GHL_SLOW"] = "20"
    try:
        for rnd in range(1, 3):
            for name, exe in (builds if rnd == 1 else builds[::-1]):
                run(f"p10b-{name}-{rnd}", [str(exe / "reclaimbench.exe"), *args, "--log", str(HERE / f"p10b-{name}-{rnd}")])
    finally:
        del os.environ["GHL_SLOW"]


def part11():
    """The closing round of run.max-memo on the app of 08:27 (everything at its default: both
    threads in MMCSS, the cap, the grow order, a minute from settled): the four quiet cases, then
    the three loaded ones part 10 did not run (it ran the big soup at 1 GB twelve times)."""
    for load, cases in [(0, [("512", []), ("512", ["--memory", "1024"]), ("2560x1440", []), ("2560x1440", ["--memory", "1024"])]),
                        (4, [("512", []), ("512", ["--memory", "1024"]), ("2560x1440", [])])]:
        for soup, mem in cases:
            name = f"app11-{'load' if load else 'quiet'}-{soup}{'-1gb' if mem else ''}"
            run(name, [str(UI), "--fullscreen", "--one", "--soup", soup, "--recursion", *mem, "--measure", "60",
                       "--log", str(APP_LOG)], load)


if __name__ == "__main__":
    {"1": part1, "2": part2, "1b": part1b, "1c": part1c, "1d": part1d, "1e": part1e,
     "1f": part1f, "2f": part2f, "6": part6, "7": part7, "8": part8, "8b": part8b, "9": part9, "9b": part9b, "9c": part9c, "9d": part9d,
     "9e": part9e, "10": part10, "10b": part10b, "11": part11}[sys.argv[1]]()
