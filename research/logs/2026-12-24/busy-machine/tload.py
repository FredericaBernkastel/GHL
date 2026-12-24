"""A test beside N busy threads, traced: tload.py EXE N RUNS TEST (no window)."""
import os, re, subprocess, sys, time
S = os.environ["GHL_RUNS"]
exe, n, runs, test = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
load = [subprocess.Popen([sys.executable, "-c", "while True: pass"], creationflags=subprocess.CREATE_NO_WINDOW) for _ in range(n)]
try:
    time.sleep(0.5)
    for k in range(runs):
        t0 = time.time()
        p = subprocess.run([exe, "--exact", test, "--test-threads", "1", "--nocapture"], capture_output=True, text=True, encoding="utf-8", errors="replace", cwd="C:/git/rust/hutton32-gpu/ui",
                           env={**os.environ, "GHL_TRACE": "1", "WGPU_BACKEND": "vulkan", "CARGO_MANIFEST_DIR": "C:/git/rust/hutton32-gpu/ui"}, timeout=170)
        t = p.stdout + p.stderr; open(S + f"tload-{test.split('::')[1][:24]}-{n}-{k}.txt", "w", encoding="utf-8").write(t)
        said = re.search(r"panicked at ([^\n]*)\n([^\n]{0,160})", t)
        print(f"{n} busy, run {k}: {time.time() - t0:.1f} s, {re.findall('test result: ([a-zA-Z]*)', t)} {said and said.groups()}", flush=True)
finally:
    for q in load: q.kill()
