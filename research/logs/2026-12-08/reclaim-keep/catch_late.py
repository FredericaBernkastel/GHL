"""Catch the one late frame left in batch 5: the busy-machine latency test traced (GHL_SLOW=5, which
prints each late frame with what ran in it), run again until a run fails or 12 runs pass.

    python research/tools/timed.py --load-log research/logs/2026-12-08/reclaim-keep/load-catch.tsv -- \
        python research/logs/2026-12-08/reclaim-keep/catch_late.py
"""
import os
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
N = Path(r"C:\git\rust\hutton32-gpu-ab\bin-new")
os.environ["GHL_SLOW"] = "5"
for i in range(1, 13):
    print(f"== {time.strftime('%H:%M:%S')} run {i}", flush=True)
    r = subprocess.run([str(N / "latency.exe"), "a_growing_memo_holds_no_frame_up_on_a_busy_machine", "--ignored", "--exact",
                        "--nocapture", "--test-threads", "1"], capture_output=True, text=True, encoding="utf-8", errors="replace")
    out = HERE / f"catch-{i}.out"
    out.write_text(r.stdout + "\n--- stderr ---\n" + r.stderr, encoding="utf-8")
    for l in r.stdout.splitlines():
        if "frame gaps" in l:
            print("   " + l[l.find("a soup"):l.find("; the generation")], flush=True)
    print(f"   exit {r.returncode}", flush=True)
    if r.returncode != 0:
        break
