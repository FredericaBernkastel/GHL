"""The busy-machine latency test traced (GHL_SLOW=5), twice: which event holds up the one late
frame left in batch 5 (2560 x 1440 at the default limit, 34 ms)."""
import os, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
N = Path(r"C:\git\rust\hutton32-gpu-ab\bin-new")
os.environ["GHL_SLOW"] = "5"
for i in (1, 2):
    r = subprocess.run([str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", "--ignored", "--exact",
                        "--nocapture", "--test-threads", "1"], capture_output=True, text=True, encoding="utf-8", errors="replace")
    (HERE / f"latency-busy5-trace{i}.out").write_text(r.stdout + "\n--- stderr ---\n" + r.stderr, encoding="utf-8")
    print(f"run {i}: exit {r.returncode}", flush=True)
