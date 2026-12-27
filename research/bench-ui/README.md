# bench-ui

How far GHL's window (`ghl-ui`) gets in a fixed time against Golly 5.1's `bgolly`, on **every pattern
GHL supports**, as one batch that you start with one command and that runs for hours: you can pause
it, resume it and quit it, it picks up where it stopped after any interruption, it tells you the time
left, it draws the figure as results come in, and at the end it packs everything into one ZIP.

```sh
cargo bench-ui                      # from the repository's root
```

The measuring is done by [`research/tools/bench_ui.py`](../tools/bench_ui.py), whose docstring
explains the method. This crate is the runner: a terminal interface ([ratatui](https://github.com/ratatui/ratatui))
that splits the batch into jobs, each one a call of that script.

## Before the first batch

The runner checks all of this itself before it starts, and stops with instructions if a required
item is missing. `cargo bench-ui --check` prints the same list without starting a batch.

| Needed | Where it comes from |
|---|---|
| Rust | builds the runner and the window |
| Python 3.9+ | `python` on Windows, `python3` elsewhere (`--python` or `PYTHON` picks another); the standard library is enough |
| git, and the submodules | `git submodule update --init` (the patterns and rules come from them) |
| `bgolly` 5.1 | Golly 5.1 in `C:\Program Files\golly` on Windows, `bgolly` on the PATH elsewhere; `BGOLLY` points to another |
| `ghl-ui` | `cd ui && cargo build --release`; the check warns when the binary is older than its sources; `GHL_UI` points to another |
| the display | the batch's display is connected and the window fits on it entirely (`--display`) |
| memory | `--memory` per program, and `--jobs` bgolly runs at once, plus 4 GB for everything else (a warning) |
| `nvidia-smi` | optional: the GPU's load, memory and power go into the logs |
| a usable display | a run made while the display was off is thrown away and made again (Windows) |

## Running a batch

```text
cargo bench-ui [LABEL] [--seconds 60] [--memory 8192] [--size 1920x1080] [--display D] [--only RE] [--jobs 2]
```

- **LABEL** names the batch (default `run`). If a batch with that label already exists, from any
  day, the same command continues it. Any other label starts a new batch in
  `research/logs/<today>/bench-ui/<LABEL>/`.
- **--seconds, --memory, --size** take effect when a batch is created; the batch keeps them from
  then on. If you pass different values to an existing batch, the runner refuses them and suggests a
  new label rather than mixing settings within one batch.
- **--display D** sets the display that every window run uses. D is `primary` (the default), a number
  from the list that `--check` prints, or a name such as `\\.\DISPLAY2`. The window is centred on
  that display and must fit on it entirely; the check refuses a `--size` larger than the display.
  The batch stores the display by name when it is created and uses it in every later session. If
  you pass a different `--display` to an existing batch, the runner refuses it. The check also
  warns if the display's resolution, refresh rate or scaling has changed since the batch was made.
  ghl-ui reports where each window ended up. A run whose window was not entirely on the batch's
  display is recorded with a status saying where it was, and is not counted. Otherwise, with two
  displays, Windows might place a window across both, and its frames would follow either
  display's timing.
- **--only RE** restricts a new batch to the cases whose id, rule or pattern matches the regular
  expression, e.g. `--only "^c00[1-9]$"` for a short trial or `--only Hutton32` for one rule.
- **--jobs N** sets how many bgolly runs go side by side (each uses one thread).

Expect about 12 hours for the full suite of 357 patterns at 60 s each: 357 window runs and 571 bgolly
runs (two algorithms for each Life-like rule). Golly's runs are cached, so later batches skip them
and take about 7½ hours.

### Keys

| Key | What it does |
|---|---|
| `p` (or space) | Pause: no new run starts, and the runs in progress finish. Press again to resume. |
| `s` | Stop now: ends the runs in progress, pauses the batch, and makes those runs again later. |
| `f` | Toggles the figure between full screen and beside the lists. |
| `q` (or Esc, Ctrl-C) | Quits. If runs are in progress, the first press asks and the second stops them. Start the same command to continue. |

### What the screen shows

- **The header**: the batch's folder and settings; patterns measured and left; runs done; the
  time already spent (over every session); the **time left**; and the state (running, pausing,
  paused, packing, complete).
- **Now**: the runs in progress. A window run shows its seconds and the generation it reached, read
  live from its log.
- **Next**: the runs in the order they will start.
- **Done**: results, newest first: generations, frames a second, and how many times further than
  bgolly.
- **The figure**: [`fig_bench_ui.svg`](../figures/fig_bench_ui.svg) drawn in the terminal and updated
  after every window run. It uses the same geometry and the same marks: bgolly's generations against
  GHL-UI's, both logarithmic, turned 45° so that the flat middle line means "as far" and height
  means "how many times further". The colour is the engine that held the universe longest, the
  shape is the kind of rule, `∞` marks a run that reached the end of the count (2^62), and a hollow
  shape a run that stopped where a live cell reached GHL-UI's universe's edge (about 2^61 cells from
  the centre; bgolly's universe has none). Each mark comes from `fig_bench_ui.case_point`, the
  function that also places the SVG's. As in the SVG, the diamond's right tip is a pink `∞` in a
  circle. The cases bgolly ran to 2^62, which would all land on that tip, are spread out in a ribbon
  outside the lower-right edge, joined to the tip by a cone, in rows by GHL-UI's time to 2^61
  (`<0.1 s`, `0.1–1 s`, `>1 s`; 2^60 where its edge came first). Along the ribbon they are placed by
  how many times sooner GHL-UI got there than bgolly (bgolly's time ÷ GHL-UI's, logarithmic, with a
  line at 1×); a hollow mark stopped at the edge, a grey one ran out of time before 2^62. The
  legend's last two lines give the rows' tally and, in each, how often GHL-UI was sooner.

### The time left

Each kind of run is estimated by the average duration of those already done in this batch, across
sessions (`runner.json`). Before any have run, a window run counts as its seconds + 10 and a bgolly
run as its seconds + 3. bgolly runs are divided among the `--jobs` slots; every other run has the
machine to itself and is added in full.

## How the runner schedules runs

Each case has up to three kinds of jobs:

1. **bgolly**: one per algorithm that runs the rule. These run side by side, up to `--jobs` at once.
2. **kernels** (`warm`): once per rule, before its first window run, so that every measured run finds
   the GPU kernels already compiled. A warm run that has not reported its kernels ready within 2 minutes is
   abandoned, and the rule's first measured run compiles them itself.
3. **the window** (`ui`): the measured run.

Before scheduling anything, the batch opens every pattern in ghl-ui exactly as the window does
(`ghl-ui --opens`: its own reader, its rule found, its universe made and loaded). A pattern the
window refuses is not scheduled; it appears in Done with the window's reason and doesn't count
among the patterns to measure. The answers are kept in `opens.json` in the batch, and are asked
again only of a different build of ghl-ui. The first time, this takes about a minute for the
full suite.

A run that needs the machine to itself (the kernels, the window, and the final packing) starts only
when nothing else is running, and while it waits, no new bgolly run starts. A case's window run
waits for its bgolly runs, so every result arrives with both programs' numbers and its mark appears
in the figure at once. A run that fails without a result is tried up to three times and is then left
for this session; the next start tries it again. A window run that did produce a result, but not an
`ok` one (for example a non-zero exit code, no bench lines, the harness's time limit, a window
not entirely on the batch's display, or a pattern played under another rule than its own), is kept in
its log and redone at the next start. The report compares only `ok` runs with bgolly's, and the
figure leaves out a pattern that was played under another rule. Each run's output is kept in
`jobs/<run>.log`.

## Interruptions

What is done is known from the files `bench_ui.py` writes. Each is written in full or not at all
(written to `.part`, then renamed), and `bench_ui.py plan` reads them at every start. A batch can
therefore be interrupted in any way (`q`, a closed terminal, a crash, a power cut) and the same
command continues it. Only the runs that were in progress are made again.

Each job's standard input is its **lifeline**: a pipe that the runner holds open and never writes
to. When the pipe closes, because the runner stopped the job or because the runner itself ended
(the operating system closes its handles), the job ends every program it started (`ghl-ui`, `bgolly`,
`nvidia-smi`) and then itself. This works the same way on every system, so no Windows job objects
or Unix process groups are needed, and no program is left running.

## At the end

When every run has finished, the runner runs `bench_ui.py finish`, which writes:

- `summary.tsv` and `report.txt`, the report of `bench_ui.py report`;
- `fig_bench_ui.svg`, the batch's own figure from `fig_bench_ui.py`. If the figure cannot be laid out
  (its labels are fitted by hand for the published batch), `figure.err` says why;
- **`<LABEL>.zip`**, beside the batch's folder, containing the whole folder (every case's logs and
  JSON, the suite, the run records, the job logs, the report and figure) and Golly's runs of the
  batch's cases from the shared cache in `research/out/bench-ui/golly/`, with the records of the
  batches that made them.

## The batch's folder

```text
research/logs/<day>/bench-ui/<LABEL>/
  batch.json, suite.tsv   settings (the display by name, and its mode then) and suite, fixed when the batch was made
  session.json            the run records of the latest session (machine, source, programs)
  run-ui-<time>.json      one run record per session
  cases/<id>.*            each window run: .json (the result), .seconds.tsv, .err, .out
  warm/<rule>.json        one per rule whose kernels were compiled
  opens.json              whether ghl-ui opens each pattern, and which build said so
  jobs/<run>.log          everything each run printed
  runner.json             the runner's times and failures
  summary.tsv, report.txt, fig_bench_ui.svg, figure.err
research/logs/<day>/bench-ui/<LABEL>.zip
research/out/bench-ui/golly/M<MB>-T<S>/<key>.<algo>.*   Golly's runs, shared by batches, keyed by content
```

## Running the steps by hand

The runner only calls these commands; each one also works on its own:

```sh
python research/tools/bench_ui.py check                     # what a batch needs
python research/tools/bench_ui.py plan --label NAME         # create or open a batch; JSON of what is left
python research/tools/bench_ui.py job ui --batch DIR --case c001
python research/tools/bench_ui.py job golly --batch DIR --case c001 --algo HashLife
python research/tools/bench_ui.py finish --batch DIR        # report, figure, ZIP
python research/tools/bench_ui.py suite --write             # rewrite the suite from the patterns known
```

## On other systems

Nothing in the runner or the scripts is tied to one system. The Rust code uses only the standard
library and ratatui. In Python, [`sysprobe.py`](../tools/sysprobe.py) reads processes and the
machine, and [`awake.py`](../tools/awake.py) keeps the display on, each with separate Windows, Linux
and macOS implementations:

| | Windows | Linux | macOS |
|---|---|---|---|
| program CPU and memory | Win32 | `/proc` | `ps` |
| machine CPU and memory | Win32 | `/proc` | `vm_stat` (memory only) |
| GPU per program | performance counters | — | — |
| display kept on | power requests and input, **watched** | `systemd-inhibit` | `caffeinate` |

Anything a system cannot read stays blank (NaN) in the logs, and `check` reports what is read.
Outside Windows the display is kept on but not watched, so a run made while the display was off is
not detected. Today a batch runs only on Windows, because the window (`ghl-ui`) and its `--bench`
mode are Windows-only. The Linux and macOS code is written but has not been run yet.

## Development

```sh
cargo test --release --manifest-path research/bench-ui/Cargo.toml -- --nocapture   # renders the screen and the figure
```
