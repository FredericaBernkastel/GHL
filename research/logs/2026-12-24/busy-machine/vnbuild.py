"""The stepping test beside a cargo build of the interface from nothing, in the private copy's own folder: vnbuild.py TESTS.exe RUNS (no window)."""
import os, re, shutil, subprocess, sys, time
S = os.environ["GHL_RUNS"]
exe, runs = sys.argv[1], int(sys.argv[2])
env = {**os.environ, "CARGO_TARGET_DIR": S + "pace/load-target"}
b = subprocess.Popen(["cargo", "build", "--release", "--offline"], cwd=S + "pace/ui", env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.CREATE_NO_WINDOW)
try:
    time.sleep(12)
    for k in range(runs):
        t0 = time.time()
        p = subprocess.run([exe, "--exact", "vis_nodata::a_universe_too_large_to_try_a_step_of_says_that_none_was_recorded", "--test-threads", "1", "--nocapture"], capture_output=True, text=True, encoding="utf-8", errors="replace", cwd="C:/git/rust/hutton32-gpu/ui",
                           env={**os.environ, "GHL_TRACE": "1", "WGPU_BACKEND": "vulkan", "CARGO_MANIFEST_DIR": "C:/git/rust/hutton32-gpu/ui"}, timeout=120)
        t = p.stdout + p.stderr
        print(f"beside a build (still going: {b.poll() is None}), run {k}: {time.time() - t0:.1f} s, {re.findall('test result: ([a-zA-Z]*)', t)}, steps (ms): {[round(float(x)) for x in re.findall(r'to [0-9]+ in ([0-9.]+) ms', t)]}", flush=True)
finally:
    subprocess.run(["taskkill", "/F", "/T", "/PID", str(b.pid)], capture_output=True)
