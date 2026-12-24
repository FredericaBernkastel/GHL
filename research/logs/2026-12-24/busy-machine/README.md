# The window beside a busy machine (2026-12-24)

A test of the interface that takes 2.4 s alone (`vis_nodata::a_universe_too_large_to_try_a_step_of_says_that_none_was_recorded`: a soup of 2048 × 2048 cells held on the
recursion and stepped by 512 generations) ran into its limit of 60 s, twice in a row, beside two other test programs. It is not the test: whatever keeps all
processor cores busy at normal priority all but stops the recursion, and now and then the window with it. An i5-6600K, four cores and four threads; "busy" is four
processes of `while True: pass` (or a cargo build).

    python vnload.py TESTS.exe BUSY RUNS                                            the test, no window
    python freeze2.py OUT RUNS SECONDS BUSY PATTERN NAME=EXE[,ENV=VALUE...] ...     the window, `--bench`: when play begins, the longest gap between two frames, generations
    python freeze.py, starve.py                                                    the runs before: with the engine's trace, and in the race with and without load

`switches.patch` is what the program was given for the comparison, over the tree of 24 December, 11:21: `PACE_LANES=above`, the card's challenger above normal priority; `PACE_FLIGHT=normal`,
a recursion that is king at normal priority; and a line for every frame that takes over 0.2 s, part by part.

## Results

**The recursion is starved.** A step of 64 generations of that soup: 0.14 to 0.32 s alone, 19.0 to 19.5 s beside four busy threads, 41 s beside a cargo build (`the-test`).

**The frames stand still**, `echo-switch-demo.rle`, 8 s of play beside four busy threads, no trace (`untraced`):

| | longest gap between two frames, four runs | generations |
|---|---|---|
| as shipped | **5.1 s**, 24 ms, **5.1 s**, 36 ms | 1.1e6, 5.0e8, 6.2e5, 5.4e8 |
| the card's challenger above normal priority | 20, 39, 30, 36 ms | 5.4e8, 5.4e8, 5.5e8, 1.2e9 |
| the same, and the king's recursion at normal | 21, 27, 39 ms; one did not start (below) | 1.1e9, 6.4e8, 9.7e8 |

It is an old fault: beside the same load, traced, the program of 17 December stood for 4.4 to 5.0 s in four runs of four, that of 23 December for 4.4 to 4.7 s in three of four. (The trace adds to it:
its lines wait for each other as well.)

## Why

The threads a race lends its challengers run below normal priority, so that the frames do not wait for them (`ghl/src/race.rs`, the pool of threads). On a machine with every core
busy at normal priority such a thread runs only when Windows lifts it out of its wait, after some 4.7 s.

1. The card's challenger spends its time in calls of the graphics interface, whose locks the frames' thread needs as well: put off inside one of them it holds up the frame, which
   waits in "the surface's texture", in "draw" or in "present" for 4.7 to 5.8 s (the lines `slow` in the runs; in the trace the card's trial of a quarter of a second then ends "after 5.752 s").
2. The recursion in flight has the same priority when it is king: no other engine runs then, and the universe stands.

## After the mend

The engine of 24 December, 12:47: the card's challenger above normal priority, the recursion at normal while it is king and below as a challenger, plain cells below as before.

- The test: 9 runs of 9 pass, 2.7 to 3.1 s (two waited ten seconds more at a step of their own), a step of 64 generations in 0.13 to 0.30 s beside four busy threads and beside a cargo build
  (`python vnbuild.py TESTS.exe RUNS`).
- The window beside four busy threads, in turn with the engine before, longest gap between two frames (`after`): `echo-switch-demo.rle` 50, 6, 5 ms, before 4929, 89, 65 ms; `primes.mc` 79 ms, before 6 and 5341 ms;
  in the series below 23 to 73 ms in six more runs. Three of these thirteen did not start within 10 s, one of the six before the mend (below).
- With nothing else running nothing changed (`after/quiet-echo-switch`, and folder 22 of `../../2026-12-23/ui-rate`).

**What that left, and its mend.** On the processor alone, with every core busy, no trial of plain cells counted any more: the recursion was king at normal priority, plain cells stayed below it, and "it did not
take the state in time", five times of five (`the-test/a-race-beside-the-load.txt`; two tests of `vis_race` failed beside the load). The engine of 13:53 runs plain cells at normal priority for the length of a trial:

- those two tests and the stepping one pass beside four busy threads, 12 runs of 12 (`tload.py`);
- the window beside four busy threads (`at-last`), in turn with the engine of 12:47, longest gap between two frames: `echo-switch-demo.rle` 76, 58, 62, 5, 11 ms (30, 71, 38, 46, 16), `primes.mc` 73, 60, 48 ms (10, 64, 80); the
  picture never stood for more than 0.3 s in these eight runs (1.5 s in one of the other eight).

**What the mend left, and the last one.** With plain cells able to win the state beside the load, the recursion is their challenger, below normal priority, and gets nothing: the counter on the processor alone
stays at 6.5e4 generations a second where it leaps to 2^62 in two seconds with nothing else running (`walkthrough::steps_one_to_six_of_the_whole_job_with_no_pointer`, 0 of 5 beside four busy threads). One program with a switch
(`always-normal`: the recursion at normal priority as challenger too; the engine as it stood in the tree at 14:26, that of 13:53 with a challenger's thread above normal until it has taken the state, given up since), beside four busy
threads, 8 s, three runs each:

| | as that engine is | normal always |
|---|---|---|
| that test | 0 of 2 | 4 of 4 |
| `echo-switch-demo.rle`, generations | 1.3e8, 6.4e8, 1.0e8 | 1.2e10, 1.3e10, one did not start |
| `primes.mc`, generations | 4.9e6, 1.1e7, one did not start | 2.7e7, 3.0e7, 2.4e7 |
| the picture's longest stand, both | 0.3 s | 0.8 s |
| longest gap between two frames, the counter with them | 95 ms | 157 ms |

With nothing else running nothing changes: the movie 113.1k and 113.7k, `primes.mc` in 20 s 8.4e7, 8.5e7 and 8.1e7, 9.0e7. What it costs others (`others.py`, four processes with a fixed work of their own, two runs each):
beside `primes.mc` 16.8 s and 19.8 s (11.7 s beside nothing), beside the movie 15.6 s and 18.0 s (9.6 s).

An experiment before it said the opposite and was misread (`set-aside`, its `switch.patch`): only a recursion that had been king kept normal priority when the card took over, and the picture stood for 4.6 to 6 s. The helper
threads of a step begun below normal had stayed there: 4.7 s is how long Windows leaves a starved thread waiting. With every thread of the recursion at normal none of those stands comes.

The engine of 15:04 runs the recursion so, as king and as challenger alike. In the tree itself (`the-engine-of-15-04`), beside four busy threads:

- that test, the two of `vis_race` and the stepping one, five times each: 20 of 20;
- `echo-switch-demo.rle` 8.3e9 to 8.5e9 generations in three runs, in turn with the engine of 13:53, 9.6e7 to 6.4e8 in four; the picture's longest stand 1.6 s (0.3 s in three of its runs, 2.2 s in one); `primes.mc` 3.2e7 to 3.8e7 in three
  runs, 7.4e6 to 2.0e7 in four, 0.3 s; the longest gap between two frames 78 ms (84 ms);
- a fourth run of each did not start within 10 s. Fourteen starts of each program after that (`starts.py`): one of the new one took more than 5 s, three of the one before, all of them began.

## The start

Beside four busy threads play began 7 s after the call, or not within 10 s, in 30 of 31 starts of the programs built for the comparison and in 5 of 22 of the two others; it is 1.3 s otherwise. It is not our
threads: the whole program one priority class higher (`untraced-first`, `class`) does not change it, nor does the thread that makes the engine's kernels put to sleep for the first 12 s (`after/echo-switch`,
`new-kernels-late`). `the-start/starved-threads.txt` (`ready.py`: every thread of the system that stood ready and was not run for a second or more) shows five threads of the graphics driver in the program, one
beginning in `nvwgf2umx.dll` and four in the C library, at the lowest priority there is (`THREAD_PRIORITY_IDLE`, 1 in every class but the realtime one): they are not run for some 5 s.

Mostly it is the first starts of a program file the driver has not seen that wait for them (`the-start/a-new-program-file.txt`): a copy under a new name began to play after 10.0, 2.9 and 1.5 s beside the load, and
after one start with nothing else running after 1.3 to 1.4 s, four times of four. (The programs built for the comparison had had no quiet start since they were built.) But not only: of 22 starts of programs that had started
quietly before, 3 were slow all the same, two of 7.3 s and one of more than 10. Nothing of ours is there to be mended.
