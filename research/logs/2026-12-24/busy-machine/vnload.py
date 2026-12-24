"""The stepping test beside N busy threads: vnload.py EXE N RUNS (no window)."""
import os, re, subprocess, sys, time
S = os.environ["GHL_RUNS"]  # a folder with perf/ (the programs) and perf/pat/ (the patterns, each with its rule beside it), pos.py beside them
exe, n, runs = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
load = [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(n)]
try:
    time.sleep(1)
    for k in range(runs):
        t0 = time.time()
        p = subprocess.run([exe, "--exact", "vis_nodata::a_universe_too_large_to_try_a_step_of_says_that_none_was_recorded", "--test-threads", "1", "--nocapture"], capture_output=True, text=True, encoding="utf-8", errors="replace", cwd="C:/git/rust/hutton32-gpu/ui",
                           env={**os.environ, "GHL_TRACE": "1", "WGPU_BACKEND": "vulkan", "CARGO_MANIFEST_DIR": "C:/git/rust/hutton32-gpu/ui"}, timeout=120)
        t = p.stdout + p.stderr
        print(f"{n} busy threads, run {k}: {time.time() - t0:.1f} s, {re.findall('test result: ([a-zA-Z]*)', t)}, steps (ms): {re.findall(r'to [0-9]+ in ([0-9.]+) ms', t)}", flush=True)
finally:
    for q in load: q.kill()
