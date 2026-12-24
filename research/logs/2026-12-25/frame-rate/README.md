# The frames a second of a run, and what they cost it (2026-12-25)

A person chooses how many frames a second a universe is drawn with while it plays, fewer than the display shows or more (`view.cap` in `ui/spec.html`), and the
settings say what that costs the universe that is open (`view.cap-cost`). These are the runs behind both: the program on the evaluation machine, a display of 500 Hz
in HDR, a maximized window of 2560 × 1392 with the board as shipped, the universe as fast as the frames allow, the engine on the graphics card that draws the window.

    python by_turns.py OUT EXE PATTERN --frames 240          the settings' own measurement: each rate paces one run in turn (`ghl-ui --rates`)
    python a_run_each.py OUT EXE SECONDS ROUNDS RATE[,RATE...] PATTERN     the same by a run at each rate
    python as_shipped.py OUT SECONDS ROUNDS before=EXE now=EXE -- PATTERN  two programs in turn, no rate chosen
    python load.py LOG COMMAND...                            how busy the processors were beside it, and with what

Run from the repository's folder. Every run had its window in front of all others from beginning to end (`ghl-ui: in front all of N s`, the last lines of each log).
That was not so of many of the runs made before midnight, which are not kept: Windows leaves the window of a program that a script starts behind the windows there are.
There the program drew 740 to 880 frames a second where 750 and more were asked; in front it draws 575.

## What a rate costs

The generations a second as a part of those at 30 frames a second: by turns on one run, and by a run of six seconds each.

| frames a second asked | `squares.rle`: drawn | by turns | a run each | `32x32 movie.mc`: drawn | by turns | a run each |
|---|---|---|---|---|---|---|
| 30 | 30 | 1 (371,000) | 1 (374,000) | 30 | 1 (153,000) | 1 (153,000) |
| 60 | 60 | 0.96 | 1.01 | 62 | 1.02 | 0.99 |
| 120 | 120 | 0.94 | 0.98 | 119 | 0.98 | 0.96 |
| 240 | 240 | 0.97 | 1.02 | 240 | 0.81 | 0.83 |
| 500, the display's, as shipped | 493 | 0.66 | 0.69 | 474 | 0.60 | 0.60 |
| 750 | 591 | 0.55 | 0.54 | 561 | 0.44 | 0.48 |
| 1,000 | 567 | 0.55 | 0.54 | 542 | 0.43 | 0.53 |
| no cap | 576 | 0.54 | 0.53 | 533 | 0.43 | 0.48 |

(By turns: `page.txt`, `page-movie.txt`, which also have the settings' page as it stood then, word for word: the drawing in the specification is made from the first.
A run each: folder 1; those at 60, 120 and 240 are of a build an hour older, against its own run at 30.) What a frame costs differs from universe to universe: at 240 a
second one gives up next to nothing and the other a fifth.

## As shipped, nothing is changed

`32x32 movie.mc`, eight seconds a run, the program of the afternoon before and this one in turn (folder 2): over six rounds 94,300 against 94,600 generations a second,
468.1 against 467.4 frames, 8.30 against 8.35 % of them more than 3 ms after the one before; over the three rounds before that 96,200 against 93,700, 464 against 468.

## More frames than the display shows

Whatever more is asked, the window draws some 570 frames a second beside the engine: maximized in HDR 573 to 576 (`squares.rle`, folder 1), in SDR 567 to 590, over the whole
display 581 to 625 (folder 3, a build an hour older); with the readout alone 738 (the test `a_run_is_drawn_as_often_as_was_chosen_and_the_settings_say_what_that_costs_it`).

How far a run is taken is found on the run, a step at a time (folder 4: the readings of a build that wrote them down, one every 0.3 s; asked for as many as there can be):

| time between two frames | `squares.rle`: new frames a second | generations a second | movie: new frames | generations |
|---|---|---|---|---|
| the display's, 2 ms | 382 | 254,000 | 414 | 79,000 |
| 1.60 ms | 510, 521 | 207,000 | 506, 493 | 63,000, 71,000 |
| 1.28 ms | 529, 590 | 174,000, 178,000 | 603, 524 | 40,000, 31,000 |
| 1.02 ms | 595, 635 | 32,000, 39,000 | 587 | 29,000 |

(New frames: those with a generation that was not shown before, of the ones drawn.) At 1.02 ms the strides are so short that what each costs before its first generation is most
of its time. So the first step is kept, which is what was asked for, and a further one only where the part it adds to the frames is half as large again as the part it takes of
the speed. With half that demand the second step was kept in one run and not in the next, and the price told by turns and the one paid afterwards lay up to 13 points apart.

The machine, the program and the source are in `run-frame-rate-20261225-003554.json`.
