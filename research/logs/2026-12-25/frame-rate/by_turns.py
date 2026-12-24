"""What each rate costs as the settings' page measures it: rates_run.py OUT EXE PATTERN [ARGS...]: the run's own lines, and the page's."""
import re, subprocess, sys
sys.path.insert(0, "research/tools")
from awake import Keeper
from front import run as _run
def front(cmd, **k):
    """The run with its window in front; said where it was not, all the while."""
    d = _run(cmd, **k)
    if d.front is None or d.behind > 0.2: print("    NOT IN FRONT:", "never" if d.front is None else f"{d.behind:.1f} s behind", flush=True)
    return d
out, exe, pattern, *more = sys.argv[1:]
keep = Keeper(quiet=True); keep.ensure_on(); mark = keep.mark()
with open(out + ".txt", "w", encoding="utf-8") as f:
    front([exe, pattern, "--measure", "1", "--settle-at-most", "3", "--rates", "--one", "--log", out + ".tsv", *more], stderr=f, stdout=subprocess.DEVNULL, timeout=90)
t = open(out + ".txt", encoding="utf-8", errors="replace").read()
for line in t.splitlines():
    if line.startswith("ghl-ui: rate"): print(line[8:][:260])
print("awake" if not keep.bad_since(mark) else keep.bad_since(mark))
