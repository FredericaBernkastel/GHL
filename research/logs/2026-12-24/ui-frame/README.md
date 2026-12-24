# What a frame of the window takes (2026-12-24)

`squares.rle` over the whole display (2560 × 1440, one cell a pixel, 500 Hz), as fast as the frames allow, the board as shipped, the engine on the graphics card
that draws the window. On 17 December the window drew 477 frames a second of it; the program of 24 December, 05:50, with which the hunt for
the lost generations had ended (`../../2026-12-23/ui-rate`), drew 421. That hunt had looked at the generations a second, which do not show it.

    python fs_ab.py OUT ROUNDS SECONDS NAME=EXE ... [-- ARGS]       the programs in turn, the display kept awake and watched (`research/tools/awake.py`)
    cargo test --release --offline --test alone -- frame_parts:: --ignored --nocapture     (in ui/) a frame part by part, headless, and what the slowest have more of

## Results

| program | runs | frames a second | late | work a frame (99th) | generations a second |
|---|---|---|---|---|---|
| 17 December | 5 | **477** (473 to 480) | 5.2 % | 1.32 (2.2) | 257k |
| 23 December, morning (930d6d8) | 5 | **458** (452 to 459) | 8.9 % | 1.48 (3.1) | 199k |
| 24 December, 05:50 | 5 | **421** (418 to 433) | 14.5 % | 1.88 (3.5) | 271k |
| the program as it is now | 5 | **473** (470 to 476) | 7.8 % | 1.20 (2.3) | 256k |

(Frames a second: the median of the runs, the least and the most; late: more than 3 ms after the one before; the frames' thread's work a frame in ms, the median, and
of a hundred frames the slowest but one; generations a second.) Each program has the board it was shipped with: that of 17 December has no dial, and its
Strips, Selection and Tiles show no data. By the program's own account the engine's own steps are what most of the late frames wait for, in all of them
(some 90 to 100 of 120 to 160 in eight seconds): the card and its queue are shared with strides at full speed.

More frames take more of the card: `32x32 movie.mc` with the board as shipped makes 95k generations a second at 472 frames, where the program of 05:50 made 100k at 416
(17 December: 95k at 470); with the readout alone 114k at 477 (`../../2026-12-23/ui-rate`, folder 17).

The window test `the_display_rate_on_four_universes_with_a_view_of_the_displays_size`, twenty seconds each, the first three at 256 generations a frame:

| universe | frames a second | late |
|---|---|---|
| hutton32b_8bit_counter.rle | 500 | 0.1 % |
| metapixel-galaxy.mc.gz | 500 | 0.1 % |
| soup 1440×1440, seed 1 | 500 | 0.0 % |
| squares.rle | 477 | 6.5 % |

## Where it went

A frame's parts, headless at 1920 × 1080 (the tests' build), of the sources of 23 December and those of 24 December, side by side: one run of each named the part.

| part (ms, median) | 23 December, morning | 24 December, 05:50 | now |
|---|---|---|---|
| passes: cells, backdrop | 0.015 | 0.017 | 0.018 |
| passes: halo | 0.007 | 0.014 | 0.013 |
| passes: the window's | 0.085 | 0.091 | 0.052 |
| submit: handed over | 0.105 | 0.093 | 0.088 |
| submit: the commands finished | 0.353 | 0.416 | 0.285 |
| under the lock: the numbers | 0.054 | 0.055 | 0.055 |
| under the lock: the tick | 0.068 | 0.096 | 0.089 |
| under the lock: the visuals | 0.015 | 0.018 | 0.019 |
| upload: cells, numbers, lamps | 0.142 | 0.159 | 0.157 |
| upload: overlays, rulers | 0.044 | 0.312 | 0.003 |
| upload: visuals | 0.009 | 0.011 | 0.011 |
| **the whole, the mean** | **1.21** | **1.66** | **1.08** |

1. **The reticle.** Since the evening of 23 December it marks the focus, and is there all the time. Its three rings were worked out pixel by pixel in every frame,
   0.3 ms, though they turn eight times a second. The marks over the cells are now made of a value of a type of their own (`Marked`) and stand while it is the same;
   and nothing is worked out of the pixels no ring touches.
2. **Draws.** egui cuts the chrome where a clip or a texture is another; each icon was a texture of its own. 209 draws were recorded, checked and sent in every frame.
   The icons lie on shared sheets now, and draws are made one where no pixel is another for it (`compose/join.rs`): some 90.
3. **The dial.** Its ring was worked out over the whole circle 77 times a second (0.9 ms), its band 34 times (0.6 ms): a fifth of all frames had one of them. Both are
   made where they are now (0.06 and 0.16 ms), and each part is kept by itself.
4. **The halo** is made in the frame after the one that has the visuals' new data to draw, on displays fast enough for that.

No pixel changed: some 700 windows drawn joined and apart are equal byte for byte, the dial's marks are those of a search through the whole circle, and the kept pictures
of the tests are met. (Folders 1 to 3 are the steps of the way, each against the program of 17 December; 4 is the program as it is now, 5 the window test's own runs.)

The machine: `run-ui-frame-*.json`.
