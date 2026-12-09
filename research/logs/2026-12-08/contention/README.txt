The second leftover of eng-reclaim-keep (ui/spec.html): "stretches of a third of a second in which
every frame comes 30 to 40 ms after the one before while no stride, grow or reclaim runs, the
session's thread not running, in some minutes and not others, source not found".

Hypothesis: other processes take the CPU. On this machine (four cores, no SMT) the Claude app's
other sessions build and run tests in bursts; ghl's session thread runs at normal priority, so when
every core is busy with other normal-priority threads Windows gives it a core about once a
quantum (some 31 ms), and the frames come that far apart.

Test: examples/reclaimbench.rs of master 39605c7, built in its own worktree and target directory;
"Life soup 2560x1440 | recursion, memo 1024 MB | max", 30 s after settling; the system timer held at
1 ms for the whole batch by the driver (Windows 11 timer throttling opted out first, so the timer is
no factor) and the display held on. Order A, B, C, B, C:

  A  the machine as it is
  B  four busy processes at normal priority (Python "while True: pass", one a core)
  C  the same four, the bench at ABOVE_NORMAL priority class

  run  frames/s  gaps ms median / p99 / longest   over 12 ms        over 40 ms  reclaims
  A    431       2.21 / 4.52 / 48.10              18 of 12933       3           54
  B     80       11.02 / 34.28 / 62.22            1115 of 2393      3            7
  C    366       2.26 / 11.16 / 18.02             91 of 10966       0           45
  B     77       11.15 / 35.92 / 85.18            1063 of 2311      12           7
  C    385       2.28 / 8.36 / 19.21              41 of 11554       0           45

Machine load (load.tsv, whole machine, per second): A median 36 % busy, B and C 100 %.

Reading: under a full load of normal-priority work the bench's frames come 30-40 ms apart, as in
the leftover, and the bench at above-normal priority keeps every frame within 20 ms of the one
before under the same load. The stretches are the session's thread waiting for a core, not
anything the library runs. A's three gaps over 40 ms are not explained by this batch (the machine
was a third busy; the first leftover, a stride that asks for what a reclaim dropped, is one
candidate).

The display was held on from the batch's first second (ES_DISPLAY_REQUIRED) but not woken first; the
batch began a few minutes after the last input, so it was on, but that was not checked. Timing runs
from here on go through research/tools/timed.py, which wakes the display before holding it.

Files: contention.py (the driver, a copy of the one run), summary.txt (one line a run), runs.tsv and
runs.txt (reclaimbench's own logs), load.tsv, machine.txt.
