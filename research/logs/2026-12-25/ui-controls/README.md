# What a frame takes with every surface on the control library (2026-12-25)

The interface was moved onto the crate `ui/controls`: strip, menus, palette, drawer, settings and Rules windows, readings, log, legend, tips, keys panel, message row,
the console with the panels' lamps, the breakers with the wires under the page. Its cost was timed against the program before that (bb9147a), part by part, headless at
1920 × 1080 with the board as shipped, the two in turn, four rounds, the display kept on and nobody at the machine.

    cargo test --release --offline --test alone -- frame_parts:: --ignored --nocapture     (in ui/, of each version)

| ms | before | on the controls |
|---|---|---|
| **a frame, the mean** | **1.33** (1.15 to 1.37) | **1.19** (1.17 to 1.41) |
| a frame, the median | 1.05 | 1.02 |
| one in a hundred takes more than | 5.3 | 3.7 |
| the chrome built anew, on a thread of its own | 9.5 | 9.5 |

(The median of the rounds, the least and the most. The parts, by the medians:)

| part (ms) | before | on the controls |
|---|---|---|
| passes: cells, backdrop | 0.022 | 0.020 |
| passes: halo | 0.011 | 0.011 |
| passes: the window's | 0.051 | 0.052 |
| submit: handed over | 0.088 | 0.083 |
| submit: the commands finished | 0.305 | 0.304 |
| under the lock: the numbers | 0.054 | 0.052 |
| under the lock: the tick | 0.091 | 0.088 |
| under the lock: the visuals | 0.015 | 0.015 |
| upload: cells, numbers, lamps | 0.159 | 0.153 |
| upload: overlays, rulers | 0.003 | 0.003 |
| upload: visuals | 0.010 | 0.010 |

The controls cost no more than what they replace: 179 pieces are drawn, joined into 97 draws, where it was 171 joined into 91.

With the settings open at Light on a display in HDR, where light runs along the wires for twelve seconds after a hand, the window then drew no frame in the twenty
seconds it was left alone, nor in fifteen with the settings in a window of their own, and used no processor time
(`ghl-ui --size 2200x1300 --rest 20 --hand "own.window 10"`, `--rest 15 --hand "own.window 1 panel.undock 12"`).

The machine and the sources: `run-ui-controls-20261225-090611.json`; `committed-*.txt`, `on-the-controls-*.txt`: what the test said, a round each.
