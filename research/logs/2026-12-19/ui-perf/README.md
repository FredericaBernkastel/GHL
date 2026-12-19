# The frames thread after the panels of phase 3 (2026-12-19)

Interleaved timing runs of `ghl-ui --measure 10 --settle-at-most 2 --size 1920x1080` on the default
board, by `ab.py` (rounds alternate their order; the display held awake by `research/tools/awake.py`;
the median of three rounds per case). Each run's `.tsv` is the program's own summary line, its `.err`
the command, stderr (the sections and the GPU's passes) and the process's CPU time. The machine is
recorded in each folder's `run-ui-perf-ab-*.json`.

Builds compared:

- `base`: the UI of e22fa8d (the 2026-12-13 instrument-costs runs) on HEAD's engine, five casts added
  where the population became 128 bits. It opens 3 panels (Readout, Patterns, Overlays).
- `head`: c7ade16 with the timing switches `--no-halo`, `--no-ground`, `--no-grid`. It opens 11 panels.
- `fix`: the frame strip's numbers worked out once a frame by selection, each visual's body and foot
  made again only when what they show changed (a flash at most 120 times a second), and the chrome's
  halo made again with each egui build and at most 120 times a second between builds.

Universes: `counter` (Hutton32b's 8-bit counter at stride 10; at full speed it reaches the end of
the count at once), `squares` (squares.rle), `soupframe` (a Life soup the size of the window, one
generation a frame), `still` (a block).

| folder | what |
|---|---|
| `hunt` | head against base, and head with the halo, the ground or the lattice off |
| `lock` | head with the app's lock timed by part (a temporary patch): `dynamic` 0.29 ms, most of it the frame strip's numbers sorted three times |
| `fix` | head, fix, fix without the halo, base |

The frames thread's work a frame (median, ms) and the run's speed:

| universe | base | head | fix | fix, no halo |
|---|---|---|---|---|
| counter | 0.59 | 1.66 | 1.12 | 1.03 |
| squares | 0.59 | 1.77 | 1.27 | 1.17 |
| soupframe | 0.60 | 1.65 | 1.14 | 1.07 |
| squares, generations a second | (other view) | 2.34e5 | 2.67e5 | 2.76e5 |

In `fix` the halo takes 0.30 ms of the GPU each time it is made (`gpu_halo`) and 0.05 ms of egui's
pass at every frame (its composite). The rest of the gap to `base` is the eight more panels: their
slots' words, their callbacks and egui's meshes.
