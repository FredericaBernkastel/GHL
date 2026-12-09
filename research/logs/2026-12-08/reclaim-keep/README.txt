eng-reclaim-keep (ui/spec.html) and run.max-memo: no frame more than 20 ms after the one before, a
soup of Life played by the recursion at Speed::Max, its memo growing and reclaimed, at the default
memory limit (8 GB) and at 1 GB.

Batch 1 (2026-12-08, 22:22-22:38; batch.py part 1, run under research/tools/timed.py: display woken
and held, timer at 1 ms; load-1.tsv is the whole machine's load per second). reclaimbench of
B = master 39605c7 (worktree C:\git\rust\hutton32-gpu-ab\base) and N = the working tree with
engine's change of 2026-12-08 (the asked marks a reclaim keeps, held strides showing a frame,
tables running fuller while their doubling is made; the session's thread and the threads it waits
for above normal priority), both soups, default limit and 1 GB, Speed::Max, 45 s a run.
"Loaded": four busy processes at normal priority, one a core.

  set               soup       limit  frames/s  gaps ms median / p99 / longest   over 12 ms      over 40 ms
  base quiet        512x512    8 GB   452       2.19 / 3.02 / 22.20              4 of 20318      0
                    512x512    1 GB   453       2.19 / 3.30 / 6.45               0 of 20372      0
                    2560x1440  8 GB   449       2.20 / 2.65 / 11.94              0 of 20197      0
                    2560x1440  1 GB   443       2.20 / 3.79 / 41.76              9 of 19923      1
  new quiet         512x512    8 GB   453       2.20 / 2.56 / 13.43              1 of 20381      0
                    512x512    1 GB   454       2.19 / 3.01 / 6.75               0 of 20429      0
                    2560x1440  8 GB   448       2.22 / 2.55 / 12.39              1 of 20166      0
                    2560x1440  1 GB   451       2.20 / 2.66 / 5.72               0 of 20284      0
  new loaded        512x512    8 GB   320       2.27 / 14.68 / 105.85            258 of 14414    59
                    512x512    1 GB   376       2.25 / 11.13 / 18.21             122 of 16904    0
                    2560x1440  8 GB   321       2.29 / 13.86 / 138.46            236 of 14433    47
                    2560x1440  1 GB   373       2.26 / 11.16 / 18.16             127 of 16788    0
  base loaded       512x512    8 GB    81       10.69 / 34.26 / 71.57            1592 of 3630    17
                    512x512    1 GB    86       9.84 / 33.25 / 43.98             1597 of 3855    5
                    2560x1440  8 GB    82       10.35 / 33.75 / 71.16            1594 of 3673    16
                    2560x1440  1 GB    85       9.79 / 32.35 / 37.64             1590 of 3803    0
  new, normal       512x512    8 GB    80       10.83 / 33.02 / 78.90            1647 of 3606    10
  priority, loaded  512x512    1 GB    86       9.91 / 32.85 / 75.72             1580 of 3873    2
                    2560x1440  8 GB    74       12.89 / 34.52 / 76.01            1784 of 3328    15
                    2560x1440  1 GB    83       10.42 / 33.01 / 60.03            1668 of 3756    3

Reading:
- Quiet, the change keeps every frame within 20 ms (longest 5.7-13.4 ms); the base did not
  (22.2 ms and 41.8 ms).
- Loaded, the base and the new library at normal priority are alike (74-86 frames/s, p99 33-35 ms):
  under load what decides is the priority. At above normal the 1 GB runs hold (longest 18.2 ms,
  none over 40); the default-limit runs do not (longest 106 and 138 ms, 47-59 over 40 ms).
- The default limit differs in that the memo keeps growing (5 reclaims in 45 s against 62 at 1 GB),
  so node arrays keep doubling. A doubling at once copies the array on up to three helper threads
  (cpu/ahead.rs copy_nodes) that did not take the session's priority: under load they wait behind
  the busy processes while the session waits for them. Sent to engine to fix; the loaded and quiet
  sets of the new library are run again after it (batch 1b), then part 2 (the latency tests and
  the app's four runs).

Files: batch.py, <set>.out (each set's whole output), <set>.txt and <set>.tsv (reclaimbench's logs),
load-1.tsv.

Batch 1b and 2 (2026-12-08, 23:10-23:23; batch.py part 1b, under timed.py; load-2.tsv). bin-new
rebuilt at 22:56 after engine's second fix (cpu/ahead.rs copy_nodes and rule/hutton.rs build_table
inherit the waiter's priority; a reclaim's kept levels made at their final size in one step).

  set          soup       limit  frames/s  gaps ms median / p99 / longest   over 12 ms      over 40 ms
  new-quiet2   512x512    8 GB   446       2.21 / 2.89 / 17.60              4 of 20071      0
               512x512    1 GB   452       2.20 / 2.89 / 6.98               0 of 20326      0
               2560x1440  8 GB   447       2.22 / 2.55 / 11.62              0 of 20096      0
               2560x1440  1 GB   449       2.21 / 2.72 / 5.95               0 of 20186      0
  new-load2    512x512    8 GB   325       2.27 / 14.21 / 144.84            233 of 14642    61
               512x512    1 GB   379       2.25 / 11.14 / 18.19             136 of 17018    0
               2560x1440  8 GB   318       2.28 / 15.18 / 87.34             304 of 14295    48
               2560x1440  1 GB   368       2.26 / 11.96 / 18.17             165 of 16542    0

  latency::a_growing_memo_holds_no_frame_up (quiet): ok; longest gaps 8.28 / 4.53 / 11.39 / 4.41 ms.
  latency::a_growing_memo_holds_no_frame_up_on_a_busy_machine: FAILED at its first case, a soup of
  Life 512 x 512 at the default limit beside 4 busy threads: 330 frames/s, gaps 2.30 / 13.17 /
  143.55 ms.

  The app (ui/target/release/ghl-ui.exe built 23:09 against the same library; fullscreen, one cell a
  pixel, --recursion, --measure 60; research/logs/2026-12-08/max-memo/app.tsv), quiet:
    soup 512x512,   8 GB: 497.9 frames/s, gaps 1.99 / 2.68 / 8.26 ms, over 20 ms 0, reclaims 9
    soup 512x512,   1 GB: 499.8 frames/s, gaps 1.99 / 2.55 / 4.14 ms, over 20 ms 0, reclaims 119
    soup 2560x1440, 8 GB: 497.8 frames/s, gaps 1.99 / 2.67 / 16.07 ms, over 20 ms 0, reclaims 9
    soup 2560x1440, 1 GB: 499.8 frames/s, gaps 2.00 / 2.56 / 3.98 ms, over 20 ms 0, reclaims 108
  The recursion held the universe all minute in every run (holder switches 0).

Batch 1c (23:23; part 1c): new-load with the whole process in the ABOVE_NORMAL priority class,
which raises every thread of it above the busy processes:

               512x512    8 GB   342       2.27 / 14.15 / 54.02             256 of 15396    8
               512x512    1 GB   376       2.25 / 11.20 / 18.04             147 of 16934    0
               2560x1440  8 GB   339       2.29 / 13.65 / 64.06             243 of 15244    6
               2560x1440  1 GB   376       2.26 / 11.29 / 36.45             151 of 16907    0

Reading: quiet, everything holds 20 ms, in the library and in the app. Loaded, 1 GB holds (18.2 ms)
and the default limit does not, with the copy helpers fixed as well. Raising every thread of the
process takes the default limit's gaps over 40 ms from 48-61 to 6-8 and its longest from 87-145 to
54-64 ms: part of what holds a frame up is a thread of the process still at normal priority (the
likeliest, ghl-free, which frees the arrays a reclaim drops, gigabytes at the default limit, and
may hold the process's address-space or heap lock meanwhile), and part is not (a guess: with no
idle time on a loaded machine Windows' zero-page thread, at priority 0, never runs, so the first
touch of a large new array pays for zeroing its pages on the frame's path). Sent to engine with a
request for a trace of the long events.

Batch 1d (2026-12-08 23:48 - 2026-12-09 00:00; part 1d; load-4.tsv). bin-new rebuilt at 23:40 after
engine's third change (one ghl-free thread freeing each piece at the priority of its dropper; the
GHL_SLOW trace). Loaded set traced (GHL_SLOW=5; new-load3-trace.out holds every event of 5 ms or
more and every late frame with what ran in it), then untraced:

  set              soup       limit  frames/s  gaps ms median / p99 / longest   over 12 ms      over 40 ms
  new-load3-trace  512x512    8 GB   327       2.28 / 14.06 / 415.59            226 of 14709    61
                   512x512    1 GB   373       2.25 / 11.14 / 18.18             127 of 16761    0
                   2560x1440  8 GB   319       2.29 / 14.06 / 87.05             235 of 14347    50
                   2560x1440  1 GB   364       2.26 / 11.73 / 44.50             153 of 16356    1
  new-load3        512x512    8 GB   316       2.27 / 14.54 / 78.11             260 of 14223    60
                   512x512    1 GB   367       2.25 / 11.79 / 18.23             161 of 16497    0
                   2560x1440  8 GB   314       2.28 / 14.26 / 97.56             260 of 14127    55
                   2560x1440  1 GB   361       2.26 / 11.97 / 18.15             161 of 16248    0
  new-quiet3       512x512    8 GB   452       2.20 / 2.48 / 11.24              0 of 20332      0
                   512x512    1 GB   452       2.19 / 2.96 / 5.90               0 of 20334      0
                   2560x1440  8 GB   446       2.22 / 2.53 / 17.10              2 of 20090      0
                   2560x1440  1 GB   450       2.20 / 2.62 / 5.76               0 of 20265      0

  latency busy-machine test: FAILED at its first case (512 x 512, default limit): longest 78.77 ms.
  latency test, quiet: ok; longest 10.31 / 4.94 / 10.61 / 4.47 ms.

The trace: 138 late frames; 137 of them hold one event, "node array made ahead, copied in", 26 to
415 ms (median 49) for arrays of 10 to 51 MB, with 14 to 51 page faults: a copy that takes about a
millisecond on a quiet machine. (The 138th: the first stride of a run, at generation 1.) The copy is
cpu/ahead.rs copy_nodes, on up to three scoped helper threads from 8 MB up, and each helper raises
itself to the waiter's priority as the first thing it runs (prio::Inherit::apply inside the
closure). A thread is born at normal priority, so on a machine whose cores are all busy at normal
priority the helper waits behind them before it runs at all, and its raise comes too late. Not
zeroing, not ghl-free: the faults are few, and freeing at the dropper's priority changed nothing.
Fix for engine: raise a helper from the thread that makes it (by its handle, before it runs), or do
not make threads for a copy of this size; the same holds for every Inherit applied inside a new
thread (leaf.rs, par.rs, tiles.rs, universe.rs).

Batch 1e (2026-12-09 00:22-00:37; part 1e; load-5.tsv). bin-new rebuilt at 00:18 after engine's
fourth change (every thread a stride waits for raised by its maker, by handle, before it first
runs: prio::scope, Inherit::give); ghl-ui.exe rebuilt at 00:19 against it.

  set              soup       limit  frames/s  gaps ms median / p99 / longest   over 12 ms      over 40 ms
  new-load4-trace  512x512    8 GB   340       2.27 / 13.66 / 100.20            233 of 15252    11
                   512x512    1 GB   373       2.25 / 11.17 / 18.18             131 of 16750    0
                   2560x1440  8 GB   324       2.28 / 14.27 / 51.08             294 of 14592    7
                   2560x1440  1 GB   357       2.26 / 12.28 / 18.19             192 of 16052    0
  new-load4        512x512    8 GB   333       2.27 / 14.32 / 53.34             280 of 14964    5
                   512x512    1 GB   363       2.25 / 12.22 / 18.17             191 of 16322    0
                   2560x1440  8 GB   320       2.28 / 15.08 / 50.64             322 of 14421    6
                   2560x1440  1 GB   355       2.25 / 12.43 / 18.20             198 of 15970    0
  new-quiet4       512x512    8 GB   454       2.20 / 2.51 / 10.73              0 of 20421      0
                   512x512    1 GB   454       2.19 / 2.91 / 7.25               0 of 20451      0
                   2560x1440  8 GB   449       2.21 / 2.50 / 16.79              1 of 20214      0
                   2560x1440  1 GB   416       2.23 / 4.53 / 105.40             23 of 18570     1

  latency busy-machine test: FAILED at its first case (512 x 512, default limit): longest 56.43 ms.
  latency test, quiet: ok; longest 8.24 / 4.95 / 13.59 / 4.64 ms.
  The app, quiet (max-memo/app.tsv, the last four lines):
    soup 512x512,   8 GB: 496.0 frames/s, gaps 2.00 / 2.76 / 59.75 ms, over 20 ms 1, reclaims 8
    soup 512x512,   1 GB: 499.8 frames/s, gaps 1.99 / 2.55 / 4.21 ms, over 20 ms 0, reclaims 116
    soup 2560x1440, 8 GB: 498.0 frames/s, gaps 1.99 / 2.62 / 13.85 ms, over 20 ms 0, reclaims 8
    soup 2560x1440, 1 GB: 499.6 frames/s, gaps 2.00 / 2.55 / 5.13 ms, over 20 ms 0, reclaims 108

Reading: raising the helpers by handle halves the loaded default limit's longest gap (50-53 ms
from 78-98) and takes its gaps over 40 ms from 55-60 to 5-6, but the trace still finds nearly
every late frame in the copy-in, now 20-45 ms for 10-43 MB. The quiet set's one 105 ms gap and the
app's one 60 ms gap fall in bursts of 100% machine load from outside our processes (load-5.tsv,
00:31:00-00:31:10 and about 00:33:20; engine ran nothing then), to be checked again. Asked of engine:
copy the array in parts in the grow turns, bounded by elapsed time, so that no frame waits for a
copy proportional to the array; and check at what priority the bench and the latency tests take
their gaps (their consumer may be the program's main thread at normal priority, which under load
would put its own wait for a core into the gaps; the app's frames thread runs at the highest
priority). The next batch adds the app's four runs under the same load.

Batch 5, part 1f (2026-12-09 01:53-02:06; load-1f.tsv). bin-new rebuilt at 01:32 after engine's
fifth change: a node array made ahead is copied in parts of 8192 nodes in the grow turns, bounded by
elapsed time, the turn with the last part swapping the arrays; a node memoized into after its copy
is noted against the level's copied mark and copied again. The harness now takes its frames on a
thread at THREAD_PRIORITY_HIGHEST (as the app's frames thread) and counts how long the generation
stood still ("still": from one frame with a new generation to the next), frames that repeat the
generation before, and frames the consumer missed. ghl-ui.exe rebuilt at 01:3x against it.
The "still" columns: p99 / longest, and stills over 20 ms.

  set              soup       limit  frames/s  gaps ms median / p99 / longest   over 12 ms      over 40  still p99 / max  >20  repeated
  new-load5-trace  512x512    8 GB   378       2.28 / 11.35 / 18.16             150 of 17008    0        11.35 / 18.16    0    13
                   512x512    1 GB   388       2.25 / 10.45 / 18.19             115 of 17469    0        10.47 / 18.19    0    88
                   2560x1440  8 GB   356       2.28 / 13.18 / 18.22             237 of 16027    0        13.19 / 26.78    3    24
                   2560x1440  1 GB   387       2.26 / 10.17 / 18.20             107 of 17428    0        11.21 / 26.94    6    203
  new-load5        512x512    8 GB   371       2.27 / 12.34 / 18.18             196 of 16679    0        12.35 / 22.66    2    11
                   512x512    1 GB   392       2.25 / 10.40 / 18.19             114 of 17634    0        10.53 / 18.19    0    83
                   2560x1440  8 GB   359       2.28 / 12.75 / 18.19             200 of 16165    0        12.84 / 37.33    4    22
                   2560x1440  1 GB   380       2.26 / 11.15 / 18.22             131 of 17114    0        11.76 / 22.48    2    195
  base-quiet5      512x512    8 GB   456       2.19 / 2.65 / 11.44              0 of 20527      0        (old harness)
                   512x512    1 GB   453       2.19 / 3.41 / 36.03              1 of 20364      0
                   2560x1440  8 GB   449       2.20 / 2.56 / 16.16              2 of 20227      0
                   2560x1440  1 GB   447       2.20 / 3.39 / 7.84               0 of 20102      0
  new-quiet5       512x512    8 GB   457       2.20 / 2.39 / 10.04              0 of 20559      0         2.39 / 10.13    0    15
                   512x512    1 GB   455       2.19 / 2.91 / 6.16               0 of 20476      0         3.43 / 7.26     0    101
                   2560x1440  8 GB   450       2.22 / 2.42 / 9.18               0 of 20248      0         2.43 / 13.87    0    29
                   2560x1440  1 GB   452       2.20 / 2.68 / 5.32               0 of 20336      0         3.34 / 12.25    0    255
  No run missed a frame.

  Generations/s, quiet (512 8 GB, 512 1 GB, 2560 8 GB, 2560 1 GB; e13):
    base-quiet (batch 1)  1.633  1.146  2.007  1.392      base-quiet5  1.672  1.157  2.026  1.412
    new-quiet  (batch 1)  1.467  1.051  1.756  1.329      new-quiet4   1.472  1.074  1.748  1.029*
    new-quiet3            1.474  1.062  1.742  1.330      new-quiet5   1.487  1.083  1.769  1.356
    (* the run with the 105 ms gap.)

The trace: no late frame at all, and no copy part of 5 ms or more ("a part copied in" never
appears). What is left of 5 ms or more on the session's thread: strides of 5-13.5 ms past their
deadline, and in the first seconds of a run a table, tile table, node array or tile arrays grown at
once (6-10 ms, 4-32 MB, below the size from which they are made ahead). Frees of 34-40 ms run on
ghl-free and hold no frame up.

Reading: under load every gap is now within 18.2 ms at both limits, in both soups (it was 50-53 ms
at the default limit); quiet, within 10.0 ms. The longest gaps of a loaded run stand at 18.0-18.2 ms
in every run, the held frames bounding them; the generation itself stands still up to 22-37 ms,
2-6 times in a 45 s loaded run (never quiet: at most 13.9 ms). The copied mark costs nothing seen:
new-quiet5 is within 1-2 % of new-quiet 1-4. But every new build, from batch 1 on, plays 4-13 %
fewer generations a second than master (−11, −6, −13, −4 % in batch 5), a cost of an earlier part of
the change, put to engine.

Batch 5, part 2f (2026-12-09 02:07-02:18; load-2f.tsv). The machine has 4 logical processors, so
four busy processes (or the busy-machine test's four busy threads) keep every one of them busy.

  latency busy-machine test: FAILED at its third case (2560 x 1440, default limit): 34.32 ms; the
    first two cases 15.25 and 17.19 ms.
  latency test, quiet: ok; longest 4.69 / 4.46 / 3.94 / 5.69 ms (the generation still at most
    16.25 ms).
  The app (max-memo/app.tsv, the last eight lines), quiet:
    soup 512x512,   8 GB: 499.7 frames/s, gaps 1.99 / 2.46 / 4.21 ms, over 20 ms 0, reclaims 9
    soup 512x512,   1 GB: 499.9 frames/s, gaps 1.99 / 2.47 / 4.19 ms, over 20 ms 0, reclaims 122
    soup 2560x1440, 8 GB: 499.8 frames/s, gaps 1.99 / 2.47 / 4.66 ms, over 20 ms 0, reclaims 9
    soup 2560x1440, 1 GB: 499.9 frames/s, gaps 1.99 / 2.47 / 5.64 ms, over 20 ms 0, reclaims 109
  and loaded (four busy processes):
    soup 512x512,   8 GB: 500.0 frames/s, gaps 2.00 / 2.60 / 4.66 ms, over 20 ms 0, reclaims 9
    soup 512x512,   1 GB: 500.0 frames/s, gaps 2.00 / 2.54 / 3.70 ms, over 20 ms 0, reclaims 116
    soup 2560x1440, 8 GB: 499.6 frames/s, gaps 2.00 / 2.57 / 36.03 ms, over 20 ms 1, reclaims 8
    soup 2560x1440, 1 GB: 500.0 frames/s, gaps 2.00 / 2.52 / 3.83 ms, over 20 ms 0, reclaims 104

Traced (GHL_SLOW=5): the busy-machine test twice (latency-busy5-trace1/2.out, 02:2x) passed, longest
16.1-18.2 ms; then run again until it failed (catch_late.py; catch.log, catch-1.out, load-catch.tsv):
the first run failed, at its first case (512 x 512, default limit), 32.67 ms, and the trace says of
that frame "ran in it: nothing of a millisecond or more". Both the test and the app measure only
after their start (the test from generation 2^31 on, the app after two seconds).

Reading: run.max-memo holds in the app on a quiet machine, in all four cases (longest 4.2-5.6 ms),
and with every processor busy in three of the four. What is left is a frame 33-36 ms late about
once a minute, only with every processor busy, in any case. The session's thread does no work then:
the signature of the stretches first seen as leftover (b), now single frames. That is a wait for a
processor. The session's thread runs at priority 9 (ABOVE_NORMAL). Our guess: when every processor
is busy, Windows' balance-set manager lifts each thread that has waited about 4 s to priority 15 for
a quantum, and such a thread takes the session's processor for one or two clock ticks (15.6-31.25
ms). Put to engine: the session's thread at THREAD_PRIORITY_TIME_CRITICAL (15, which a lifted thread
does not take over), or under MMCSS (AvSetMmThreadCharacteristics, "Games"), as a choice of the
bench and the busy-machine test, for an A/B under the same load.

Batch 6 (2026-12-09 04:06-04:20; batch.py part 6; load-6.tsv; p6-*.out). bin-new rebuilt at 03:34
with the session's thread priority selectable (GHL_PRIORITY above|critical|mmcss for the tests;
critical = THREAD_PRIORITY_TIME_CRITICAL, 15, the threads a stride waits for given 15 by handle;
mmcss = above normal and AvSetMmThreadCharacteristicsW("Games"), the stride's helpers and the
deadline watch joining MMCSS too), the GHL_SLOW late-frame line ending in how long the session's
thread itself ran in the gap (QueryThreadCycleTime), and the asked marks turned over by misses as
well as by steps (the default now). The busy-machine test (four busy threads on four logical
processors), traced, four rounds of above / critical / mmcss interleaved; each of the four cases
plays 15 s; a run stops at its first late frame.

  priority   runs passed   longest gap of each case, ms (512 8 GB, 512 1 GB, 2560 8 GB, 2560 1 GB)
  above      3 of 4        round 1 failed at its first case, 52.57; rounds 2-4: 18.31 at most
  critical   4 of 4        18.22 at most (16.27-18.22)
  mmcss      4 of 4        18.71 at most (16.29-18.71)

The failure's trace (p6-above-1.out): "late frame 95.92 ms after the one before ... ran in it:
cut 93.76 ms, 0 faults (262144 pixels at level 0); the thread ran 0.61 ms of it", and a second
"late frame 49.86 ms ... cut 45.31 ms ... the thread ran 1.20 ms of it". A cut of the view that
takes well under a millisecond of the thread's own time stood 45-94 ms: the session's thread was
ready and did not run, something above priority 9 holding its processor. Raised to 15, or into
MMCSS, no run lost a frame. 16 cases of 15 s each, 4 minutes, a priority: with above normal's rate
of about one late frame in 2-3 minutes under this load, none in 4 minutes is likely (p about 0.1-0.2)
by chance for each alone, about 0.02 for both together; enough to choose, not to prove.
Frames/s and generations/s alike at the three priorities (345-389 frames/s; 1.07-2.01e13).

Batch 7 (2026-12-09 04:20-04:36; part 7; load-7.tsv; p7-*). Generations a second, quiet, the
recursion at Speed::Max, 20 s a run, two rounds interleaved; one binary for the new library with
temporary switches (GHL_AB): new = its default (asked marks turned over after 8 steps and a quarter
of the older half's words in misses); ask-steps = the old turnover every 8 steps (what batches 1-5
ran); ask-off = no asked marks; ahead-off = nothing made ahead, tables doubled at once at half full
as in master. The better of the two rounds, e13 a second, against master; the longest gap; reclaims.

  soup, limit       master   new             ask-steps        ask-off         ahead-off
  512x512, 8 GB     2.020    1.963 (-2.8 %)  1.808 (-10.5 %)  2.032 (+0.6 %)  2.214 (+9.6 %)
  512x512, 1 GB     1.278    1.234 (-3.4 %)  1.230 (-3.7 %)   1.277 (-0.0 %)  1.351 (+5.8 %)
  2560x1440, 8 GB   2.441    2.467 (+1.1 %)  2.137 (-12.5 %)  2.441 (+0.0 %)  2.710 (+11.0 %)
  2560x1440, 1 GB   1.609    1.567 (-2.6 %)  1.562 (-3.0 %)   1.603 (-0.4 %)  1.734 (+7.8 %)
  longest gap, ms   6.5-61.3 5.9-11.6        5.3-10.8         4.7-8.6         21.8-200.0
  reclaims at 1 GB  37-39    35-37           34-35            39              21-23

The two rounds agree within 1 % but for master at 512 8 GB (1.713, 2.020) and new at 2560 8 GB
(2.355, 2.467). Reading: the turnover by misses recovers what batch 5 lost at the default limit
(-10.5 and -12.5 % become -2.8 and +1.1 %); against master the new default is now -3.4 to +1.1 %.
The asked marks still cost about 3 % at 1 GB (ask-off against new). Making tables ahead costs 8-11 %
(new against ahead-off), which the rest of the change more than wins back (ahead-off is 6-11 %
above master), and is what keeps the frames: without it the longest gap is 22-200 ms.

Batch 8 (2026-12-09 04:55-05:11, then hung until 06:22; part 8; load-8.tsv; app8-*.out; the lines
17-28 of ../max-memo/app.tsv). The app, fullscreen, a minute a run, the session thread in MMCSS
Games (the new default), the frames thread at THREAD_PRIORITY_HIGHEST alone ("hi") or in MMCSS as
well ("mm", --frames-mmcss); under four busy processes, then quiet. Longest gap between frames
(and how many over 20 ms); longest still, the time the generation stood still while frames kept
coming (and how many over 20 ms); reclaims in the measured minute.

  case                 frames  gap ms (>20)  still ms (>20)  reclaims  generations/s
  loaded 512, 8 GB     hi      21.02 (2)     194.3 (14)      12        6.33e12
                       mm       5.65 (0)     178.3 (11)      11        1.60e13
  loaded 512, 1 GB     hi       7.30 (0)      22.1 (1)       120       1.03e13
                       mm       5.34 (0)      19.6 (0)       124       1.03e13
  loaded 2560, 8 GB    hi       5.95 (0)     568.0 (19)      11        1.72e13
                       mm       5.36 (0)     164.2 (11)      11        1.40e13
  loaded 2560, 1 GB    hi      30.17 (1)      30.2 (31)      114       1.10e13
                       mm       5.41 (0)     247.4 (40)      111       9.18e12
  quiet 512, 8 GB      hi       4.89 (0)     258.6 (11)      11        1.69e13
                       mm       4.84 (0)     248.9 (12)      12        1.64e13
  quiet 512, 1 GB      hi       4.52 (0)      18.3 (0)       123       1.09e13
                       mm       4.21 (0)      20.1 (1)       125       1.14e13
  quiet 2560, 8 GB     hi      not measured: hung (below)
  quiet 2560, 8 GB mm, 1 GB hi, 1 GB mm: not reached

Readings. Gaps: quiet, every run at most 4.9 ms; loaded, the frames thread in MMCSS kept every gap
under 5.7 ms, at HIGHEST alone two runs had late frames (21.0 ms, 30.2 ms). Stills: at the default
limit the generation stood still 160-570 ms about once a reclaim (11-19 stills over 20 ms against
11-12 reclaims), quiet as well (249-259 ms); at 1 GB, quiet, 18.3 and 20.1 ms. The quiet bound of
run.max-memo on the still (20 ms) fails at the default limit, whichever the frames thread's priority:
the reclaim of a large memo stands the session still. No earlier app run recorded stills, so this is
the first measure of it, not a regression known to be one.

The hang. app8-quiet-2560x1440 started 05:10:07: Surface::configure failed twice at start ("Failed
to wait for GPU to come idle before reconfiguring the Surface"), then the frames thread panicked in
Surface::get_current_texture_view ("Surface is not configured for presentation"). The app ran on
with the window up, the session at Speed::Max and no frames, so the timing run never ended (it ends
from the frames thread). Found at 06:19 (thread CPU over 3 s: the session's 2.78 s, the frames
thread's none; the window answering messages), killed at 06:22, the batch stopped before its next
run. batch.py's run() now kills a run past its time (180 s for the app, 900 s else) and keeps its
output; part 8b runs the four quiet cases of the big soup left out.

Trace (2026-12-09 06:34-06:38; engine's command, GHL_TRACE=1, bin-new of 04:54, quiet, under
timed.py; trace-512.out, trace-512b.out, trace-512b-reclaims.txt; the full traces, 13 and 67 MB,
left out). Is the still the reclaim job or the stride after it? 512 soup, Speed::Max, MMCSS. The
trace prints every stride, so the run is about 7 times slower (2.5-2.9e12 generations a second):
in 10 s and then 60 s the default limit reached no reclaim, so only the small memos answer.
  64 MB, 10 s: 60 jobs of 5 turns, 10.4-11.1 ms of wall each; longest still 9.67 ms.
  1 GB, 60 s: 19 jobs of 4-20 turns, 8.4-48.4 ms of wall each (6 over 20 ms); longest still
  51.78 ms, 8 over 20 ms. After the longest job (20 turns, 33.3 ms of work in 48.4 ms, nodes
  1248518 -> 75514) the first stride took 2.45 ms.
Reading: the still is the job's length, its turns held over many frames; the stride after it is a
few milliseconds. Engine's reading of batch 7 (the asked marks now turned over by misses keep far
more to mark, ask-steps and ask-off stay at 16.7 ms or less) stands; its fix (a), the asked window
back at 8 steps with only the set words cleared, goes ahead.
Caveat, found after: the 60 s trace ran on a busy machine (load-trace512b.tsv: median 91 % of the
four cores busy, 86 of 120 seconds over 60 %, against a median of 53 % for the bench alone in
load-trace512.tsv). UI built the app (done 06:34:44) and ran its test suite in that window; it had
not been told of the trace. The session thread was in MMCSS, so the jobs' make-up stands (work
against wall about 1.3-1.45 in every job), but their walls and the 51.78 ms still are a loaded
machine's, not a quiet one's.

Batch 9 (2026-12-09 06:52-07:05; engine's part 9; load-9.tsv, median 32 % busy; p9-*). The asked
marks' fix (a) against what came before, quiet: reclaimbench, the recursion at Speed::Max, 20 s a
run, two rounds, the second in the reverse order. fix = bin-fix (06:45): turnover every 8 steps
again, clearing only the words a half set; new = bin-new (04:54, batch 7-8's library: turnover by
misses); ask-steps = bin-asksteps (06:49): the fix's tree with batch 5's turnover (a memset of every
word); master = bin-base (no still columns). The three new builds at above normal, as in batch 7.
Generations a second, e13, the better round; longest still in ms (over 20 ms) per round; longest gap.

  case            master  new             fix             ask-steps       stills: new / fix / ask-steps
  512, 8 GB       2.041   1.993 (-2.4 %)  2.056 (+0.7 %)  1.724 (-15.5 %) 193, 214 (3, 3) / 13.4, 13.0 / 7.2, 23.8 (0, 1)
  512, 1 GB       1.294   1.242 (-4.0 %)  1.280 (-1.1 %)  1.216 (-6.0 %)  21.3, 24.8 (1, 3) / 7.6, 7.5 / 7.3, 7.0
  2560, 8 GB      2.468   2.449 (-0.8 %)  2.514 (+1.9 %)  1.877 (-23.9 %) 130, 195 (3, 4) / 14.2, 16.1 / 16.0, 16.6
  2560, 1 GB      1.623   1.582 (-2.5 %)  1.622 (-0.1 %)  1.525 (-6.0 %)  25.5, 21.7 (4, 3) / 12.0, 11.8 / 12.2, 11.7
  longest gap ms  7.4-171 4.8-40.1        5.0-13.4        4.1-23.8

Reading: the fix stands the generation still at most 16.1 ms, none over 20 ms in 8 runs, at both
limits; its generations a second are master's within -1.1 to +1.9 %, and 2.5-3.2 % above new's.
Clearing only the set words is what makes the 8-step turnover cheap: ask-steps, the same turnover
with a memset of every word, loses 6-24 %. The rounds agree within 1.3 % for the fix. The batch-7
regression (stills of 130-214 ms at the default limit) is gone, and with it the throughput the
turnover by misses was meant to win.

Batch 9b (2026-12-09 07:05-07:14; part 9b; load-9b.tsv: loaded runs at 100 % busy, quiet runs at a
median of 50-51 %, the app alone, as in batch 8; app9-*.out; the last 8 lines of app.tsv at 07:14).
The app built at 06:52 with fix (a) and UI's frames-thread fixes, both threads in MMCSS by default,
fullscreen, a minute a run. No run hung or reconfigured; every run lost the focus once.

  case                 gap ms (>20)   still ms (>20)   reclaims  generations/s
  loaded 512, 8 GB     40.28 (3)       77.17 (2)       12        1.77e13
  loaded 512, 1 GB     28.21 (2)       28.21 (2)       129       1.14e13
  loaded 2560, 8 GB     5.39 (0)      330.44 (9)       11        1.92e13
  loaded 2560, 1 GB    71.85 (20)      71.85 (21)      116       1.05e13
  quiet 512, 8 GB       4.88 (0)        6.69 (0)       12        1.79e13
  quiet 512, 1 GB       4.68 (0)        8.52 (0)       126       1.19e13
  quiet 2560, 8 GB      4.53 (0)      238.03 (11)      12        1.55e13
  quiet 2560, 1 GB      4.30 (0)       76.14 (32)      121       1.16e13

Readings. The small soup, quiet, passes at both limits (stills 6.7 and 8.5 ms, against 249-259 ms
in batch 8 at the default limit): the fix works where the bench measures it. The big soup does not:
quiet, 238 ms at the default limit (11 stills over 20 against 12 reclaims) and 76 ms at 1 GB,
where the bench gave 16.1 and 12.0 ms. The bench cuts a view of 512 x 512 cells on the session's
thread each frame (reclaimbench.rs:69); the app cuts the whole screen, 2560 x 1440 cells, the whole
big soup, so each frame leaves the reclaim job less of the session's thread. Loaded, late frames
are back in three runs of four (28-72 ms), where batch 8's four loaded runs with the frames thread
in MMCSS had none over 5.7 ms; the late frames coincide with stills (71.85 = 71.85, 28.21 = 28.21),
so the frames waited on the session. Batch 9c traces both.

Batch 9c (2026-12-09 07:16-07:20; part 9c; load-9c.tsv; app9c-*.out; the last 4 lines of app.tsv).
The big soup at 1 GB, the app of 06:52, a minute a run.

  run                                gap ms (>20)  still ms (>20)  reclaims  generations/s
  quiet, GHL_TRACE=1                 5.33 (0)      178.51 (30)     31        4.44e12 (traced)
  loaded, GHL_SLOW=5                 5.57 (0)       15.09 (0)      118       1.03e13
  loaded, --frames-highest           4.12 (0)       14.24 (0)      123       1.11e13
  loaded, as in 9b                  55.96 (15)      57.85 (15)     120       1.07e13

The quiet trace (its 58 MB moved out; app9c-trace-reclaims.txt keeps the jobs' lines): 32 jobs of
3-15 turns, 5.4-33.4 ms of wall each, nodes about 1.1-1.8 M kept 49-186 k, tiles 29162 kept. Right
after each job the session runs strides of 2^30 generations in 0.2-0.6 ms each, several a frame (the
soup has settled into ash), and after the first second's warm-up no two lines of the trace are more
than 33 ms apart. Yet 30 of the 31 reclaims came with a still over 20 ms, the longest 178.5 ms. The
app's still is the generation of the frame the session last cut (live.frame.generation,
ui/src/platform.rs:1635): after a reclaim, the session steps on but publishes no newer frame for up
to 178 ms. Neither the job nor a stride; the frame's path after a reclaim, in the session. Loaded,
two runs of three passed (both under 15.1 ms) and one failed as in 9b, its late frames again equal
to its stills: the frames thread too waits on that path, sometimes. --frames-highest passed this
once; one run each, so the priority is not what decides it.

Correction to 9c's reading (engine, checked against the full trace): the quiet stills of the big
soup are its warm-up, not the frame's path after a reclaim. Counting only strides that advanced the
generation, 33 of the 34 gaps over 20 ms after 2 s fall between 2 and 4.3 s of the run, the longest
178.1 ms at 3.15 s (52 frames giving up one stride of 2^8 at their deadlines); after 4.3 s, one of
22.6 ms. The app times from 2 s after its first frame, before this soup has settled; the bench times
once settled. On the recursion alone a stride is 64 generations at least, more than 20 ms of work on
a busy soup of 3.7 M cells. "The session publishes no newer frame for up to 178 ms after a reclaim"
was wrong: my first count took every trace line, and interrupted strides print lines too.

Batch 9d (2026-12-09 07:35-07:40; part 9d; load-9d.tsv, 100 % busy; app9d-*.out; app.tsv). The app
of 07:28 (UI's split of the longest gap), the big soup at 1 GB under four busy processes.

  run       gap ms (>20)   still ms (>20)   the longest gap split
  plain 1   58.64 (20)      58.64 (21)      the rest 56.30, texture's wait 1.51, lock's wait 0.000
  slow 1     5.57 (0)      517.90 (8)       submit 3.78, texture's wait 1.52
  plain 2    5.57 (0)       15.64 (0)       draw 3.54, texture's wait 1.55
  slow 2     5.83 (0)       14.11 (0)       texture's wait 5.01

The late frames of loaded runs (now 5 runs of 11 since 9b) are the frames thread not running: 56.3
of the 58.6 ms belong to no section, with no wait on the app lock or the session's. Starved, on four
logical processors, while it is in MMCSS. Slow 1's session trace has, after the warm-up, "late frame
28.74 ms ... table grown at once 26.42 ms, 4106 faults (1048576 to 2097152 slots, 16 MB, 786432
nodes placed)" at 8.1 s: a table not made ahead.

Batch 9e (2026-12-09 07:40-07:45; engine's check, part 9e; load-9e.tsv, median 32 %; p9e-*). bin-view
(fix (a)'s library with --view, --device-frames, --warm), the big soup, quiet, 20 s, two rounds.

  variant                                   8 GB still ms (>20)      1 GB still ms (>20)
  the app's view on device frames, settled  26.51 (1), 14.70 (0)     14.90 (0), 12.76 (0)
  the same, timed from 2 s as the app       256.1 (8), 335.4 (7)     133.8 (19), 197.6 (12)
  512 x 512 cells cut on the CPU, settled   13.15 (0), 15.72 (0)     12.39 (0), 12.35 (0)

Reading: the view is not what stands the generation still; timing from 2 s is. Once settled, the
app's own view keeps every still under 15 ms but one, 26.5 ms at the default limit, the size of the
table grown at once in 9d. Generations a second with the app's view 2.65-2.68e13 at 8 GB, 1.68-1.69e13
at 1 GB, 3-5 % above the small view's.

Part 10 (2026-12-09 08:28-08:42; engine's part 10; load-10.tsv, 100 % busy; app10-*.out; app.tsv).
The app of 08:27 (UI: --measure from settled, the bench's rule, the user's choice; engine: the cap
on raised threads, the user's choice, and grow turns nearest-to-doubling first), loaded, the big
soup at 1 GB, a minute from settled, three arms rotated over four rounds.

  arm                                       gap ms, 4 runs           still ms, 4 runs          reclaims
  cap (the default)                         10.62  5.50 10.15  4.97   14.11 15.88 15.08 14.15   114-121
  nocap (GHL_RAISED_CAP=none)                5.56  5.39  5.44  5.34   15.47 15.82 15.35 16.04   113-121
  above (session above normal, not MMCSS)    4.20  4.20  4.34  4.09   14.28 14.23 14.42 14.25   103-110

No late frame and no still over 20 ms in 12 runs; settled after 1.0 s in 8 runs, 3.1-4.1 s in 4; the
warm-ups' longest gaps 12.6-100.4 ms (the window's start among them), reported apart. Every longest
gap's "the rest" (the thread not running) is 0.10-0.76 ms. Reading: the late frames of 9b-9d (5
runs of 11, 28-72 ms of the frames thread not running) are gone in every arm, so neither the cap
(nocap is clean) nor the session's sharing of MMCSS with the frames thread (cap and nocap share it
and are clean) decided them; at 5 of 11 before, none of 12 by chance has odds of about 0.1 %. Of
what changed, the measured stretch now starts earlier in most runs (1.0 s against 2 s), which would
have kept warm-up late frames in, so the likely cause is engine's grow order: the tables grown at
once (26 ms of 16 MB placed, 4106 faults, in 9d) are what part 10b counts. "above" runs the frames
a little tighter (4.1-4.3 ms against 5.0-10.6) and settles later (two of four at 4 s).

Part 10b (2026-12-09 08:43-08:50; engine's part; load-10b.tsv; p10b-base-1.*, p10b-cap-1.*). Its
first try (08:42) ran no case: "--only Life soup/max" reads "max" as an engine (the filter is
UNIVERSE/ENGINES/SPEED by position); fixed to "Life soup//max", the empty files kept in p10b-failed/.
Stopped after round 1, complete for both builds (the user allowed one more run, kept for the app).
bin-view (fix (a), no cap, the old grow order) against bin-cap (the cap and the new grow order),
quiet, 20 s once settled, MMCSS, GHL_SLOW=20. Generations a second, e13; longest still in ms.

  case                    base            cap             change
  512, recursion 8 GB     1.883 (13.2)    2.015 (8.1)     +7.0 % (one round)
  512, recursion 1 GB     1.271 (7.8)     1.263 (7.4)     -0.6 %
  512, every engine       2.018 (10.7)    2.025 (10.0)    +0.3 %
  2560, recursion 8 GB    2.428 (16.4)    2.416 (13.4)    -0.5 %
  2560, recursion 1 GB    1.616 (11.4)    1.591 (11.2)    -1.5 %
  2560, every engine      2.533 (11.6)    2.500 (10.9)    -1.3 %

No still over 20 ms in either build. Every engine raced ends on the host recursion for these soups
(the "engine" column says Host), so the cap's cost on plain cells' pools (up to -25 % on four logical
processors, by engine's count) is not exercised here; on these cases the cap and the grow order cost
nothing beyond one round's noise. GHL_SLOW=20 logged no session event in either build, so no table
grown at once in 20 s of the quiet bench, the old order included: the at-once growth of 9d (app,
loaded) does not show in this bench. The only lines are frees on ghl-free, 30-57 ms each after a
reclaim, off the session's thread, as designed.

Part 11 (2026-12-09 08:50-08:58; the closing round, the user's last run; load-11.tsv; app11-*.out;
app.tsv). The app of 08:27, everything at its default (both threads in MMCSS, the cap, the grow order,
a minute from settled by the bench's rule).

  case                 gap ms (>20)   still ms (>20)   reclaims  settled after s  warm-up gap / still ms
  quiet 512, 8 GB      20.31 (1)       20.31 (1)       12        1.00             92.9 / 92.9
  quiet 512, 1 GB       4.88 (0)        8.63 (0)       130       1.00             97.5 / 97.5
  quiet 2560, 8 GB      4.48 (0)       18.31 (0)       12        3.67             26.8 / 270.0
  quiet 2560, 1 GB      4.44 (0)       14.40 (0)       122       3.70             23.9 / 181.8
  loaded 512, 8 GB     11.22 (0)       19.97 (0)       13        1.00             69.6 / 69.6
  loaded 512, 1 GB      5.56 (0)        9.88 (0)       130       1.00             50.9 / 50.9
  loaded 2560, 8 GB     5.55 (0)       12.26 (0)       12        1.00             35.2 / 35.2
  (loaded 2560, 1 GB: part 10, 12 runs, gaps 4.1-10.6, stills 14.1-16.0, none over 20)

One frame over the bound in 19 runs since the fixes: quiet 512 at the default limit, 20.308 ms at
33.7 s into the minute, 18.4 ms of it "the rest" (the frames thread not running; no lock or texture
wait), in a second when the machine was 85 % busy against the run's median of 59 % (the app alone):
something outside the app ran. Every other gap is under 11.3 ms and every other still under 20 ms.

Summary of the item (batches 8-11). Frames: held through reclaims since batch 5; under load, the
late frames of 9b-9d (the frames thread not running for 28-72 ms) are gone since the build of 08:27
(0 of 19 loaded runs, against 5 of 11 before), most likely by engine's grow order (no table grown at
once). Stills: the 130-570 ms stills of batch 8 were engine's batch-7 turnover of the asked marks;
fix (a) (turnover every 8 steps, clearing only the set words) brought them under 16 ms in the bench
with master's generations a second (-1.1 to +1.9 %). The app's stills of 9b-9c on the big soup were
its busy warm-up, timed from 2 s; the app now times from settled (the user's choice) and reports
the warm-up apart. Decisions of the user on the way: both threads in MMCSS ("Games"); the engine's
raised threads capped at one fewer than the logical processors; --measure from settled.

Clean-up (2026-12-09 09:57, at the user's word). The A/B worktree C:\git\rust\hutton32-gpu-ab is
removed, its base checkout (master 39605c7) and the binaries batch.py names: bin-base (master),
bin-new (04:54), bin-fix (06:45), bin-asksteps (06:49), bin-view (07:32), bin-cap (08:25). bin-base
is master's tree; the others were built from working trees that the commit of this item supersedes,
so the batches can be rerun only against that commit's code with its knobs (GHL_RAISED_CAP,
GHL_PRIORITY), not bit for bit. The 64 MB-memo trace (trace-512.err, 13 MB) is replaced by its
reclaim lines (trace-512-reclaims.txt); the two large traces kept outside the repository are deleted.
