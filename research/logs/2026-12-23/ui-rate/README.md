# The rate of `32x32 movie.mc` in the window (2026-12-23)

The question was the user's: a pattern that had played at about 120k generations a second played at some 85k. Everything here is the
program's own window, 2560 × 1440, one cell a pixel, the readout alone (`--panels none`), as fast as the frames allow, the display held
awake (`research/tools/awake.py`), nothing else built or timed meanwhile (what other programs took is sampled beside the runs, `cpu.tsv`).

    python rate_run.py OUT ROUNDS NAME=EXE ... -- "32x32 movie.mc" --measure 10 --settle-at-most 4 --size 2560x1440 --one --zoom-plan 0:0 --panels none
    python rate_leap.py OUT 100 NAME=EXE ... -- --size 2560x1440 --one --panels none
    python start_race.py OUT 10 3 NAME=EXE ... -- PATTERN...
    python rate_trace.py RUN.txt          a traced run's strides, second by second (`GHL_TRACE=1`)
    GHL_RATE_OF=PATTERN cargo test --offline --test alone -- what_open_panels --ignored --nocapture      (in ui/: folder 11; on Vulkan, as the
                                          program is: WGPU_BACKEND=vulkan; GHL_RATE_CURSOR=1 puts the cell cursor on the live cells)

**What a run is judged by** is the mean over its ten seconds. The `generations/s` of the summary, and of the program's readout, is that of
the last half second: the pattern's own activity makes seconds differ by 15 %, so it scatters by 7 % and depends on where the run ends.
The 120k of before were such figures (112.8k to 129.4k); the means of the same runs were 106.3k to 108.1k.

**Taken out (25 December):** 21 runs of the evening of 23 December that never say that their window had the foreground (`ghl-ui: the window has the
focus`). It lay behind others then, as far as can be told, which is another case than a person's, and such a number is of no use. They were folder 10
whole (starts; 14 of its 18 runs; folders 18 to 20 and 22 to 24 have such runs with the window in front), one run each of folders 1 and 2, three of
folder 6 and two of folder 8. The results below are without them. Every other run of the window has that line.

## Programs

- `d17`, `oo`: the program of 17 December (`oo` built again from its sources with its engine).
- `d23`: 930d6d8, this morning's.
- `e1` to `e9`, `x…`: experiments, a mend at a time (each command stands in its run's first line).
- `new`: the interface's mends and, from folder 6 on, the engine's.
- folders 12 to 15, `new`: the program of 24 December, 04:10, with the engine as it then was; folder 16, that of 05:50; folder 17, that of 08:40; folder 18, that of 09:25, `before` that of 08:40; folder 19, that of 10:19, `before` that of 09:25; folder 20, `new` that of 11:21, `of1015` that of 10:19, `of0920` that of 09:25; folder 21, that of 11:21 with `switches.patch`; folder 22, `new` that of 13:13, `before` that of 11:21; folder 23, `new` that of 14:05, `before` that of 13:13; folder 24, `new` that of 15:20, `before` that of 14:05.

## Results (generations a second, median of the runs' means)

| folder | what | result |
|---|---|---|
| 1 | the programs in turn | 17 December 106.3k (one run), this morning 83.8k (two) |
| 2 | this morning's with parts left out | without the halo 91.2k, without halo, ground and grid 97.7k against 98.9k of 17 December in the same batch (one run): the loss was the interface's work on the card |
| 3 | the interface's mends, one by one | halo only where the chrome is 96.4k, backdrop only under plates 98.1k, light in place 102.3k, the box of the live cells not asked for four times a second 108.2k (old program 107.0k) |
| 4 | with the engine's losses mended too | 107.7k (old 106.4k); with the engine as it was 67.3k, two runs of five in the slow mode |
| 5 | what was kept | 110.9k (old 100.1k in this batch) |
| 6 | old, this morning's and new in turn, five, four and three runs | 103.3k, 74.6k (two runs lost seconds to the recursion), **108.4k** |
| 7 | new alone, ten runs | **109.3k** (104.7k to 110.5k), the last half second 115.0k (103k to 122k) |
| 8 | the same traced, eight runs | 109.2k; one of the 21 runs of folders 6 to 8 loses three seconds to the recursion (below) |
| 9 | the leap to generation 2^62, 100 s | reached at 66 to 97 s (this morning's program 71 to 92 s) |
| 11 | what the panels open as shipped cost a run held on the card, with no window (24 December, `ui/tests/vis_pace.rs`), nine rounds | before: Selection 3.9 % (3.9 % of the session's thread), it with Strips and Tiles, its data read ten times a second, 7.3 %; after: nothing that stands out of the scatter (no panel 136.2k, the three 141.5k; with the cursor on a cell 134.6k and 140.6k), 0.07 % of the thread, 0.36 % with the cursor |
| 12 | the program of the night, the readout alone, 8 runs | **111.4k** (107.6k to 113.6k), the last half second 120.0k (98.1k to 125.0k); no run lost seconds |
| 13 | the same with the panels open as shipped, and the program of 17 December with its own, in turn, 4 runs each | **99.0k** (98.1k to 100.2k) at 414 frames a second; 17 December 93.7k (93.5k to 95.0k) at 470 |
| 14 | the program of the night, traced, 6 runs | 109.6k; 1 run lost two seconds to the recursion |
| 15 | the leap to generation 2^62, 100 s, by program | the program of the night 49, 84, 85 s and 2 not within 100 s (the picture stood still for 12.0 s at the longest); 17 December 47, 67 s (the picture stood still for 0.1 s at the longest); 23 December, morning, 64, 80 s (the picture stood still for 4.5 s at the longest) |
| 16 | the program as joined at last, with what two reviews found mended (24 December, 05:50): the readout alone, 6 runs; the panels open as shipped and 17 December's with its own, in turn, 3 each | **109.3k** (106.1k to 112.8k), the last half second 111.5k, two runs with half a second lost to the recursion; **100.5k** (100.4k to 101.4k) at 416 frames a second against 94.1k (93.7k to 95.4k) at 473 |
| 17 | the program with its frames made cheaper (24 December, 08:40; `../../2026-12-24/ui-frame`): the readout alone, 6 runs; the panels open as shipped and 17 December's with its own, in turn, 3 each | **113.9k** (110.6k to 114.4k) at 477 frames a second, the last half second 112.6k, one run with some of a second lost to the recursion; the panels open: **95.2k** in the seconds the card held (94.9k, 85.5k and 83.8k over the runs: two of them lost their last second to the recursion) at 472 frames a second against 94.7k at 470 (its third run lost the graphics device, a fault of that program mended on 18 December). It makes fewer generations than folder 16's because it draws 56 frames a second more |
| 18 | the same interface with the engine of 24 December, 09:20 (the recursion takes the state only 250 ms ahead, a step taken again has a deadline) | the movie, readout alone, 10 runs: **114.0k** (113.5k to 118.0k), none lost time to the recursion; the panels as shipped, 4 runs: **95.1k** (94.6k to 96.3k) at 471 frames a second, none either. The leap to 2^62: 63, 74, 80, 91 s and 1 not within 100 s; the picture stood still for 0.5, 0.7, 3.6, 9.0 and 13.2 s at the longest. Traced, 86 s with a stand of 14.3 s, and one not within 100 s. Starts, against the program before: none later but `loafer-gun-p210`'s 2^61, by 0.01 s; `squares.rle` 1.02 times as far after ten seconds |
| 19 | the same interface with the engine of 24 December, 10:15 (a recursion that has been in one step for 250 ms gives the state to the card and goes on beside it) | the leap to 2^62: 47, 52, 58, 75, 76 s, traced 51 and 78 s: **every run gets there, and the picture stands still for 0.3 to 0.5 s at the longest**. The movie, readout alone, 10 runs: 113.7k (113.2k to 114.7k), none lost time to the recursion; the panels as shipped, 4 runs: 95.9k at 467 frames a second, none either. Starts, against folder 18's engine: a soup of 512² reaches 2^61 at 0.32 s (0.09), `loafer-gun-p210` at 0.13 s (0.20), `squares.rle` is 6 % behind after the first second and level after five. Patterns the recursion holds rightly, 30 s, 2 runs each: `primes.mc` 1.38e8 generations against 2.04e8, its picture never still for more than 0.35 s (4.3 s) and at 427 frames a second (176); in `nick-gotts-2`, `echo-switch-demo` and `fractal` nothing changes beyond their scatter, the stands of up to 12 s included: traced for 20 s each, the card stood in 0, 5 and 1 times, then their copies end with "a box larger than the challenger takes" or "more blocks than a trial takes" |
| 20 | the same interface with the engine of 24 December, 11:11 (a step of the recursion that would win nothing comes home), in turn with those of folders 18 and 19 | a soup of 512² reaches 2^61 at 0.12 s again (0.11 to 0.20, five runs; folder 19's engine 0.38, folder 18's 0.12); `loafer-gun-p210` 0.13, 0.16, 0.27 s (0.11 to 0.15), `squares.rle` level. The leap: 46, 59 and 69 s, the picture still for 0.27 s at the longest. The movie: 113.7k (113.4k to 114.3k) in 5 runs, the panels as shipped 96.6k and 99.1k. `primes.mc`, 30 s: 1.31e8 and 1.46e8 generations (folder 19's engine 1.44e8 and 1.37e8, folder 18's 2.03e8 and 1.92e8) |
| 21 | **what the frames cost the generations**: one program with switches (`switches.patch`), the hand-over to the card on (250 ms) or off, the frames as they come, all there can be, or at most so many a second, 2 runs each | `primes.mc`, 30 s: hand-over off 1.97e8 and 1.66e8 at 193 frames a second; **off, but every frame drawn: 1.42e8 and 1.28e8 at 498**; on: 1.41e8, 1.37e8, 1.40e8, 1.31e8 at 432; on, at most 240: 1.84e8 and 1.86e8 at 189; on, at most 120: 2.05e8 and 1.79e8 at 106; with the hand-over never still for more than 0.49 s, without it for 3.0 to 4.1 s. The movie, readout alone, over ten seconds: as they come 113.3k at 478, **at most 240: 134.8k** at 215, at most 120: 146.1k at 114. `squares.rle`, generations in 10 s: 3.05e6 at 478, 3.64e6 at 216, 3.99e6 at 114 |
| 22 | the same interface with the engine of 24 December, 12:47 (threads' priorities, `../../2026-12-24/busy-machine`), in turn with that of folder 20 | next to nothing changed on a quiet machine: the movie, readout alone, 3 runs each, 113.2k and 113.8k, late frames 4.0 and 5.1 %; the panels as shipped, 2 runs each, 95.6k and 95.7k, late 7.4 and 8.1 %; `primes.mc`, 20 s: 9.6e7 and 9.1e7 generations; a soup of 512² reaches 2^61 at 0.10 s with both; `squares.rle` 2.28e5 to 2.49e5 generations after the first second and 2.55e5 to 2.62e5 (three runs each; more of them in folder 23), 2.99e6 and 3.02e6 after ten |
| 23 | the same interface with the engine of 24 December, 13:53 (plain cells at normal priority for the length of a trial), in turn with that of folder 22 | the movie, readout alone, 3 runs each, 113.0k and 113.7k, late frames 5.7 and 5.4 %; `squares.rle`, 4 runs each: 2.15e5 to 2.75e5 generations after the first second and 2.03e5 to 2.55e5, 2.93e6 to 3.02e6 after ten and 2.93e6 to 2.98e6, so that the first second says little of an engine; a soup of 512² reaches 2^61 at 0.09 and 0.10 s |
| 24 | the same interface with the engine of 24 December, 15:04 (the recursion at normal priority always), in turn with that of folder 23 | the leap to 2^62: 46, 57 and 72 s, the picture still for 0.33 s at the longest; the movie, readout alone, 3 runs each, 112.5k and 113.7k, late frames 6.3 and 4.9 %; `primes.mc`, 20 s, 8.9e7 and 1.0e8 generations and 8.8e7 and 9.0e7; `squares.rle` 3.01e5 to 3.06e5 generations a second and 3.02e5 to 3.08e5; a soup of 512² reaches 2^61 at 0.08 and 0.09 s |

A frame takes 0.36 ms of the card, against 0.39 of 17 December and 0.65 of this morning.

## The losses

1. **The interface's.** The chrome's halo was blurred over the whole window up to 120 times a second (0.46 ms each), the ground's shader ran
   under every cell, the light pass wrote what had not changed. Now the halo is made only in the squares that hold chrome, the backdrop only
   under plates, cells are gathered by bit-planes, and what did not change is left as it stands. The pictures are equal to the last bit to
   those of the whole passes (`ui/tests/readback.rs`).
2. **A slow mode of the engine**, 1 run in 6, 13k to 22k for the whole run: a kernel of 12 generations a dispatch, which divides no power of
   two, left 4 or 8 generations of every stride to the plain kernel. Mended by the engine's session.
3. **The recursion's interludes**, 1 run in 3 before, 1 of 21 now: just past generation 2^20 it runs some 30,000 generations at 3.3e5 a second
   and wins the state fairly, then crawls, and the card's next trial comes only after its rest of 2 s (folder 8, `new-4`).
   With the engine as it was on 24 December 6 runs of 36 (folders 12 to 14, 16 and 17), one for two seconds, two for the last one of their ten, three for half of one or less. In the longer runs of folder 15 it shows as a picture that stands
   still for seconds while the recursion holds the state, which the program of 17 December never does: there the recursion works its way to
   2^62 beside the card and takes nothing meanwhile. The engine of 24 December, 09:20 (folder 18), lets it take the state only with a lead the card would need 250 ms for:
   the losses in the short runs are gone. What stands still since is what follows a true leap: in the traced run the recursion goes from generation 8 to 52 million at 70.7 s,
   and its next step, 2^24 generations in one piece, takes 14.3 s, in which nothing else moves the picture. With the engine of 10:15 (folder 19) the card goes on meanwhile, from the
   recursion's last landing, and the recursion takes over again when it lands ahead: closed. Where the recursion leads all the way, `primes.mc`, a third of the generations went with it; that is what the frames cost of a picture that moves all the time, not the hand-over (below).

4. **The open panels'.** Folders 1 to 9 are of the readout alone. With the board as shipped the mended program still played some 7 % slower
   than that of 17 December (86.1k against 93.0k, four runs each in turn; without Strips, Selection and Tiles 95k): Selection's map of the
   universe was made on the session's thread, 10 ms four times a second, and with the cursor on a cell its tile's next generation sixty times
   a second, 1 ms each. Both are made beside the run now (folder 11), and the board as shipped plays faster than that of 17 December (folder 13), or as fast with as many
   frames as it drew (folder 17).

5. **The frames' own.** A run at full speed and the frames share the card and four processor cores, and every frame ends a stride. At most 240 frames a second in place of some
   480 are worth 19 % more generations to the movie and to `squares.rle`, and 35 % to `primes.mc`; at most 120, 29, 31 and 40 % (folder 21). The switch sets the least time between two frames of
   the session and of the window both.

Medians of folder 3 are of its runs outside the slow mode (below).

The batches' machine and sources: `run-ui-rate-*.json`.
