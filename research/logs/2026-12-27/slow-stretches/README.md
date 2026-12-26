# Why the window all but stood still (2026-12-27)

The timing of 26 December (`../../2026-12-26/ui-controls`) had met stretches of 12 to 30 seconds in which `squares.rle` had 12 frames a second, or one: in 8 of 18 runs, in
the program's old and new versions alike. This is what they are, and what ended them.

GeForce RTX 5060 Ti, driver 591.59, Windows 11 (22631), a display of 2560 × 1440 at 500 Hz in HDR. G-SYNC is off, as the driver says (`nv.py`), so what was suspected on the 26th
is not the reason.

## The cause: the display's refresh interrupt is lost

Windows switches a display's refresh interrupt off at the first refresh that nobody waits for, and on again for the next to wait. Over the whole display the window is alone:
the other programs' windows are covered and wait for nothing. In Fifo the graphics driver's own thread in the program waits for one refresh a frame, and for one refresh in four
it came too late. So the interrupt went off and on about a hundred times a second (`3-switchings.txt`), and twice in 5,000 recorded times the card left it off where Windows
had it on. Both times the program's wait came 0.1 ms after the switching off, 0.2 ms after a refresh (`1-lost.txt`).

From then on nobody hears of a refresh, not the window, not Windows' compositor, not any other program. A wait ends at its time limit, some 80 ms, which makes 12 frames a second;
the compositor brought the desktop up to date once in two seconds. (The stretches of the 26th with a single frame a second did not come up again while events were recorded: that
they have the same cause is likely, and not shown.) The display itself goes on showing 500 pictures a second. Nothing in the program tells this from a slow
display: it was found in the events of Windows' graphics kernel, recorded in a ring until a stretch had begun.

**It carries over.** One interrupt was lost at 03:22:21, in the 32nd second of a run of the old version. The three runs after it had none from beginning to end, whichever version
ran, and so had the desktop with no window of ours open, until 03:28:18: a run that met the fault may have spoiled the ones after it. (Another program's
graphics process was started anew meanwhile, at 03:24:06.)

**The batches of `bench_ui.py` have none of it**, the paper's among them, as the session that keeps them read in their logs: in the 6,926 seconds of `../../2026-12-16/bench-ui/run`
(the display at 60 Hz) no two seconds in a row have few frames that the engine's own strides do not explain, nor in `../../2026-12-11/bench-ui/baseline` and
`../../2026-12-12/bench-ui/v8-8g`.

**What heals it:** an update of the display that the driver asks Windows to have made a second time (`2-healed.txt`), which comes by chance; or the display switched off and on
(`power.py`), which did it the one time it was tried. What did not: opening and closing the window, setting the same mode again, writing the same gamma table, a full-screen colour effect.

    python pulse.py 3        whether the interrupt is heard now
    python power.py          the display off for two seconds, and on

## The mend

While a window draws, one thread waits for every refresh of the display it is on (`ui/src/refresh.rs`), and nothing is left to switch.

| `squares.rle` | the version before | the version now |
|---|---|---|
| switchings on a second, over the whole display | 91 to 104 | 0 while it plays (also with a compiler running beside it) |
| the same, a window of the display's size | 323 | 1 |
| runs that lost the interrupt | 11 of 22 (8 of 18 on the 26th; 3 of 4 here) | 0 of 8, of 42 s each |
| frames a second over the whole display | 413 | 469 to 479 |
| generations a second, over the whole display | 233,000 | 240,000 to 253,000 |

The frames of the version before are those of the 31 seconds of one run in which the interrupt was there; of the version now, of four runs with nothing beside them (433 to 456 with
the compiler). In a window that is not fullscreen the switching costs no frames: both versions have some 470 to 480 there, as on the 26th.

The thread waits again 7 µs after a refresh, 0.26 ms at the most with the compiler running, and has 2 ms for it; it takes 0.16 % of one processor. It sleeps a quarter of a second
after the last frame. What it cannot prevent is a loss by other programs' waits while no window of ours draws: 21 to 33 switchings were theirs, as a run began and ended.
A timing run in which a wait heard no refresh says so in a line (`the display's refresh signal was lost`), and is to be made again after the display was switched off and on.

## The dark screen: not to be had again

Seen by the user in some of the runs: everything darker than usual, nothing brighter than some 200 nits, on a QD-OLED (its mode: "EOTF Boost"). Looked for again by the user later on
27 December, in a window and fullscreen: it does not get dark in either. Two things had changed by then: the display had been switched off and on, and the program built last holds the
refresh signal. Whether one of them is the reason is not known. What was found before that: it was neither the program's frames nor the driver's settings.

- The frames ask for the same light throughout (`ui/tests/frame_light.rs`): white at 280 nits; what glows, close to 1000 nits, on 0.4 to 0.9 % of the screen; the program's own
  limit never took hold.

  | at full speed, a cell a pixel | mean (nits) | brighter than 100 nits | than 900 nits |
  |---|---|---|---|
  | `squares.rle` | 6 | 3 % of the screen | 0.4 to 0.6 % |
  | `32x32 movie.mc` | 30 | 26 % of the screen | 0.8 to 0.9 % |

- The driver's HDR settings (1037 nits at the most, 329 over the whole screen, tone mapping left to the programs) and Windows' white (280 nits) were read four times a second over
  a run with a stretch in it, and never changed.

Should it come back, these are the two places to look. No program can see how bright the screen is; a person can tell them apart.

1. **The display dims by itself.** An OLED of this kind has 1000 nits for 2 % of its area, 530 for 10 %, 315 for all of it (TechSpot's measurement of this model), and in its bright modes it
   dims the whole picture by one factor, white with it, as more of the screen is lit. The movie lights eight times as much of it as `squares.rle`. Then it is dark with the movie, in a window and
   fullscreen alike, and brighter again as the pattern is moved out of sight.
2. **Fullscreen goes another way.** The window goes through Windows, on an overlay plane of its own marked as HDR10. Fullscreen, the graphics driver puts the frames on the display by itself,
   and Windows knows nothing of them. The numbers are the same, and in neither case does the program say with them how bright its picture gets (HDR metadata; wgpu 30 has no call for it).
   Then it is dark fullscreen, with either pattern, and not in a window.

## The scripts

`events.ps1` writes the events' names and fields from Windows' own manifests (once); `etw.py` reads a recording; `catch.py` runs the window until a stretch is caught, `providers.txt`
says which events are kept (an account in "Performance Log Users" may record them); `race.py` counts the switchings, `gaps.py` and `line.py` list the events about a moment; `beside.py` records one run, with a
waiting program beside it or not; `ab.py` runs versions in turn (`4-runs.txt`) and looks for the interrupt before and after each; `toggle.py` waits for refreshes as the driver does, without a window. The recordings, some 100 MB each, are not kept.
