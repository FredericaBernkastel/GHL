# What a visual of the cells in view cost a large run (2026-12-27)

Found by the user: with Table loads open, `32x32 movie.mc` made half as many generations a second. So it did with Gate and Transitions, and Wire share reads the same cells.

    python cost.py SECONDS ROUNDS "|visrule.table|visrule.gate" --fullscreen MOVIE      the real window, which covers the display
    python threads.py SECONDS "|visrule.table" --fullscreen MOVIE                       the processor's time of each of its threads
    cargo test --release --offline --test alone -- what_the_visuals_of_the_cells_in_view --ignored --nocapture        without a window

The whole display (2560 × 1440 at 500 Hz) at a cell a pixel, as fast as the frames allow, the visual beside the board as shipped; thousands of generations a second, and frames.
Before: one or two rounds; after: two (`before.txt`, `after-*.txt`).

| open | before | after | frames a second, before | after | its data a second, before | after |
|---|---|---|---|---|---|---|
| the board as shipped | 84 to 92 | 89 to 95 | 474 to 478 | 444 to 478 | | |
| and Table loads | 46 to 52 | 91 to 92 | 408 to 416 | 428 to 451 | 14 | 18 to 21 |
| and Gate | 42 | 93 to 95 | 449 | 450 to 454 | 10 | 11 to 12 |
| and Transitions | 40 | 86 to 93 | 455 | 447 to 456 | 33 | 22 |
| and Wire share | not taken | 87 to 93 | | 458 to 467 | | 12 |
| and all four | not taken | 86 to 90 | | 411 to 424 | | 10 to 22 |
| Table loads maximized | not taken | 79 to 89 | | 382 to 411 | | 22 |

Against the board as shipped of the same rounds: Table loads -0.5 %, Gate +3.0 %, Transitions -0.4 %, Wire share 0.0 %, which is the noise; all four together -5.5 %. Maximized, Table loads takes 6 to 13 %:
the graphics card draws a frame with a panel of the display's size in 0.74 ms where it takes 0.54, whatever the panel shows. Without a window, by rounds: Table loads -3.6 % (-19 % before), Gate -2.8 %,
Wire share -2.2 %, Transitions -4.8 %, all four -8.6 %, and of the session's thread at most 0.9 % each, where Table loads took 9.7 (`after-headless.txt`).

## Why

The cells in view, here 1.5 million, are asked for without waiting for the graphics card, and what the visual shows is worked out on a thread beside the run. But between the two they were
unpacked, from the planes the card has them in to a byte a cell, **on the session's thread**: 3 ms a time, 23 to 35 times a second. That is a tenth of that thread's time, and within the
visuals' budget. It cost half of the run all the same: that thread hands the card its work, and the card ran dry each time. Unpacked beside the run and nothing else changed, Table loads
left the run 88.7 of 90.2, and Gate 87.7.

It had been so since these visuals were made (13 December), and was not seen because they were priced on `squares.rle`, with a fifth as many cells. The library's own words say that a read is to be
taken on another thread (`ghl::Later`), and Selection's had been moved there on the 24th for that reason.

## What changed

- The read is handed to the thread beside the run as the card gave it. What unpacks it asks for a `work::Beside`, which only such a thread is given: on the session's thread it does not compile.
- None is asked for that the thread has no time for. (Of 23 reads a second Table loads had used 14.)
- While the run is flat out, that thread rests three times as long as it worked. Without rest the visuals took a processor each, two for Gate, and the window drew 419 and 447 frames a second for 477.
- The sums themselves are quicker (`ui/src/app/in_view.rs`), a result's time beside the run, for 1.5 million cells: Table loads 68 → 10 ms, Gate and Wire share 118 → 21, Transitions 25 → 10.
  The index of each cell's neighbourhood is made a row at a time and counted by runs of equal ones, an entry met is a bit and not a place in a list to be sorted, and the network is worked out for sixteen
  words at once. The results are the same (`ui/tests/visuals.rs`, `ui/tests/vis_table.rs`, against the library's and cell by cell).
- Maximized, Table loads draws a map of a million of the table's entries, made anew with every fetch on the frames' thread, point by point with the entries of each. It is made of the entries that were
  addressed alone (`points_seen`): a slow frame's work there 7.3 → 4.6 ms (one in a hundred), frames 384 → 409 a second (`after-3-map-before.txt`, `after-3.txt`).
