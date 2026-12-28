# What a frame takes on the control library, once more (2026-12-26)

The interface was moved onto the crate `ui/controls` on 25 December; its cost was timed that morning (`../../2026-12-25/ui-controls`), before the boards' panel and the
mends of the reviews. These are the runs for the program as committed (6cb35047), against the one before the move (55fa669e). The library `ghl` is the same in both.

    python parts.py OUT ROUNDS NAME=EXE@FOLDER ... -- CASE:VAR=VALUE;... ...     a frame part by part, headless (`ui/tests/frame_parts.rs`)
    python windows.py OUT ROUNDS SECONDS NAME=EXE ... -- CASE ...                the real window, in front of all others

Both programs in turn, the order turned round every round, the display kept on and watched; what others took of the processors stands beside each run (9 to 15 % in all of
them). A version unpacked for such a comparison needs `research/hutton32-computer`, a submodule that `git archive` leaves out: without its start pattern the program plays
another universe, on the host, at half the cost of a frame. Each line says who held the universe.

## A frame, headless

The board as shipped, `squares.rle` as fast as the frames allow, four rounds. In ms, the median of the rounds; in brackets the least and the most.

| the window | a frame's median, before | now | the mean, before | now | one in a hundred takes more than, before | now |
|---|---|---|---|---|---|---|
| 1920 × 1080 | 0.774 (0.768 to 0.781) | 0.792 (0.788 to 0.796) | 0.863 | 0.885 | 2.4 | 2.3 |
| 2560 × 1440 | 0.779 (0.739 to 0.785) | 0.824 (0.818 to 0.834) | 0.869 | 0.917 | 2.4 | 2.4 |
| 2560 × 1440, the settings open | 0.775 (0.757 to 0.797) | 0.815 (0.795 to 0.823) | 0.865 | 0.911 | 2.3 | 2.4 |
| 2560 × 1440, the four instruments at their largest | 0.773 (0.758 to 0.805) | 0.797 (0.767 to 0.801) | 0.879 | 0.897 | 2.3 | 2.4 |

A frame takes 0.02 to 0.05 ms more than before the move, 2 to 6 %, of the 2 ms it has at 500 Hz. It is in two parts of it:

| part (ms, 2560 × 1440) | before | now |
|---|---|---|
| submit: the commands finished | 0.240 | 0.260 |
| upload: cells, numbers, lamps | 0.126 | 0.139 |
| under the lock: the numbers | 0.046 | 0.037 |
| all others together | 0.220 | 0.223 |

96 draws are sent where it was 90. The boards' panel, which ships open in a window of this size, is not the reason: with it a frame takes 0.807 ms, without it 0.792
(`2-boards`, five rounds, whose least and most overlap).

The chrome built anew, on a thread of its own, takes as long as before (7.1 and 7.2 ms), and with the settings open 9.7 ms where it was 8.7.

The times are lower than those of 25 December (1.05 and 1.02 ms), when the machine was busy with other work: only runs of one batch can be compared.

## The real window

A window as large as the display, 2560 × 1440 at 500 Hz in HDR, as fast as the frames allow, ten seconds a run, in front of all others from beginning to end; four rounds.
The median of the runs, in brackets the least and the most.

| | frames a second, before | now | generations a second, before | now | work a frame (ms), before | now |
|---|---|---|---|---|---|---|
| `squares.rle`, as shipped | 479 (476 to 482) | 478 (476 to 478) | 268k (265k to 271k) | 264k (264k to 265k) | 1.13 | 1.15 |
| `32x32 movie.mc`, as shipped | 476 (474 to 477) | 474 (471 to 480) | 97.2k (97.0k to 97.9k) | 97.9k (95.3k to 99.2k) | 1.21 | 1.24 |
| `32x32 movie.mc`, the readout alone | 477 (470 to 483) | 483 (481 to 487) | 114.4k (113.6k to 116.9k) | 114.5k (114.0k to 115.2k) | 0.67 | 0.67 |

The frames a second are the same. The 0.02 ms more of work that the headless runs show are there too. The movie makes as many generations as before, and as in the records of
23 and 24 December (114k alone, 95k as shipped); `squares.rle` 1.5 % fewer, of which the hitches below, met by two of its three runs, are a part.

(The first round of `squares.rle` is left out of the table for both versions: it fell into a slow stretch, see below. A second counts where the shared-tile kernel held the
universe, as in `rate_run.py`.)

## Seen on the way: a hitch

Once in some twenty seconds on `squares.rle` the app's tick, which the frames' thread does under the app's lock, takes tens of milliseconds instead of a twentieth of one
(the engines race then, but there they do nearly all the time). In the window 86 and 107 ms, in two of three runs of the version now and in none of the version before; headless
(`frame_parts::the_longest_under_the_lock`, 24 s a run, `4-hitch` and four runs more that are not kept) the longest of a run was 34, 49, 21 and 4 ms before, 8, 31, 5 and 4 ms now.
So it is not of the move; whether the window meets it more often now, three runs cannot say. Which step of the tick waits, and for what, is open.

## Seen on the way: slow stretches

For 12 to 30 seconds at a time the window got 12 frames a second, or one, and then as many as ever: in both versions, fullscreen or not, in 8 of the evening's 18 runs of
`squares.rle` and in none of its 23 of the movie. The card's own times of a frame stay as they are; the frame's thread waits, 80 ms in each `present`, or 996 ms for the window's next
texture. With one frame a second the engine went on as fast as it can (420k generations a second); with twelve it made 7k to 28k, mostly on the host, presumably because
`present` holds the queue that the engine on the card hands its strides to as well. No other program's window lay above, and driver, system and display mode are those of
24 December, when the same runs had none of it. While the display's refreshes were counted there was no such stretch, so whether the display itself slows down then is open
(`5-slow-stretches.txt`; the batch that was stopped for it is not kept).

The machine and the sources: `run-*.json` in the folders; `1-parts.txt`, `2-boards.txt`, `3-windows.txt`: every run and the summary; in the folders what the test said, a file each.
