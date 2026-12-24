# A paused window left alone (2026-12-23, 24)

The user's rule: when the universe is paused, nothing draws frames on its own and the program uses no processor time; work with an end
(kernels being compiled) is the exemption. How the program keeps to it is in `ui/spec.html`, At rest, and in `ui/src/app/rest.rs`.

    python rest_probe.py EXE HAND [HAND...]     opens the program's own window (900 x 600) once a HAND, does the hand's steps, leaves the
                                                window alone for eight seconds, and says what each of its threads ran for meanwhile
    python rest_probe.py --old EXE ""           a program from before 23 December, which has no `--rest` and no `--hand`

What is counted is processor cycles, thread by thread (`QueryThreadCycleTime`), which misses nothing however short; the processor runs 3,500
million a second. The program says itself how many frames it presented.

## Results

The program of 24 December, 05:50; cycles in millions a second (`paused.txt`).

| before it was left alone | frames in 8 s | the program's own threads | the graphics driver's |
|---|---|---|---|
| opened, nothing done | 0 | none | 5.7 |
| played at full speed for two seconds, and paused | 0 | none | 5.6 |
| the cell cursor placed, one step | 0 | 0.1, the thread of the window's messages | 5.6 |
| the first board of visuals opened, one step | 0 | none | 5.6 |
| a panel in a window of its own, one step | 0 | none | 8.5 |
| a visual found by its name, the paper's own shown and put away | 0 | none | 5.6 |
| one step, and the window minimized | 0 | none | 5.3 |
| *the program of 23 December, morning:* opened, nothing done | not counted | 17.7 (the frames' thread 15.8, the window's 1.9) | 6.4 |

And with the universe playing at full speed, the window minimized: 3 frames in the eight seconds, those of the moment it went; the frames'
thread then runs for 1 % of a core. Before, it drew some five hundred a second for nobody.

The thread that waits out the eight seconds and does the hand's steps (0.03) is the measurement's own, and left out. What is left is the
graphics driver's: threads without a name, begun in its own libraries (`nvoglv64.dll`, `nvwgf2umx.dll`), that wake a few hundred times a second
for as long as a device is open, 0.2 % of a core in all.
