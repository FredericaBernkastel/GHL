//! The program: the window and its threads (the platform), around the interface (`ghl_ui`).
//!
//!     ghl-ui [PATTERN] [--rule RULE] [--speed SPEED] [--play] [--fullscreen] [--clean] [--display N] [--hdr on|off]
//!            [--saver] [--settings FILE] [--displays] [--help]
//!     ghl-ui /s | /p HWND | /c[:HWND]
//!
//! `--help` says what each does (`ghl_ui::start`). The second line is how Windows starts the program as its screensaver, under the name `GHL.scr`:
//! to play, to be seen in the small window of Windows' settings, and to be set. Such a run writes nothing of a person's but the playlist, and that
//! once they say OK.
//!
//! The rest is for the tools that time it:
//!
//!     ghl-ui [PATTERN] [--size WxH] [--measure SECONDS --log PATH] [--settle-at-most SECONDS] [--zoom-plan SECONDS:K,...]
//!            [--bench SECONDS] [--soup N|WxH] [--one] [--memory MB] [--recursion] [--leave-one] [--frames N] [--rates]
//!            [--frames-highest] [--frames-mmcss-priority low|normal|high|critical]
//!
//! `--bench SECONDS` is the run research/tools/bench_ui.py makes of every pattern of its suite: a
//! timing run without a warm-up, its seconds counted from the moment of play, that ends after
//! them or at 2^62 generations, and writes to standard error a line a second of the frames (the
//! generation shown, the frames, their longest gap, the longest still, who holds the universe),
//! a line a second of the session's and the engines' figures (rate, strides, races, memory,
//! reclaims, the work in the background, the generations and time of each engine), and the time
//! every power of two of generations was first shown. Its window shows the readout alone: every
//! other panel is closed, and the visuals with them, which would ask the engines for their data
//! between strides (`--panels` and `--overlays` add to that, for a diagnostic run).
//!
//! `--size WxH` puts the window wholly on one display, centred: the one `--display` names (by its number or its
//! name as `ghl-ui --displays` lists the displays, or `primary`), else the primary one. A window
//! the system places may lie across two displays, and its frames then follow the timing of either.
//! A timing run says where its window lies (`ghl-ui: placed NAME whole|across`), and why where
//! the pattern named did not open (`ghl-ui: refused ...`; the window then runs its preset). It puts its window in front of
//! all others, and says at its end whether it was there all the while (`ghl-ui: in front all of 8.0 s`, or for how much of them): a
//! window behind others is timed in another case than a person's.
//! `ghl-ui --opens FILE...` opens each file as the window would, prints `opens FILE ok` or the
//! refusal, and leaves: research/tools/bench_ui.py schedules only what opens.
//!
//! `--measure` is the timing run of the
//! specification (How it is built and held: the instruments): the universe plays as fast as the
//! frames allow, and once it has settled (a second of play and generation 2^31 or more, a minute at
//! the most, or `--settle-at-most`'s seconds) every frame's time is kept for that long, and a
//! summary goes to the log: frames a second, the gaps between frames, those over 3 ms and over 20
//! ms, the longest time the generation stood still while frames kept coming and how many such
//! stills were over 20 ms, the engines' reclaims in that time, how often the engine holding the
//! universe changed, the priorities of the session's thread and of the frames' thread, the cap on
//! the engines' raised threads the session was made with (`raised cap off` or `leave one`, and
//! `GHL_RAISED_CAP`'s value where the environment puts that in its place), and the warm-up apart:
//! when it settled, its longest gap and its longest still. `--zoom-plan 0:0,10:1,20:0` changes the
//! scale at those seconds into the measured stretch, to 2^K cells a pixel (K below 0: 2^-K pixels a
//! cell), and writes a line a second to standard error: the scale, the frames, the generations a
//! second and who held the universe. `--soup` plays a soup of
//! Life in place of the pattern, `--one` at one cell a pixel; `--memory` sets the engines' memory
//! limit, `--recursion` keeps the universe on the host's recursion, `--leave-one` turns on the
//! setting "Leave one processor free for drawing" (a timing run has every setting as shipped, and
//! that one is shipped off), `--frames N` draws the run with at most N frames a second, fewer than the
//! display shows or more, in place of one a refresh (the setting under Frame rate), `--rates` has the
//! settings measure what each of these rates costs the run, writes a line of each to standard error
//! (`ghl-ui: rate`: the frames a second asked and had, the generations a second, their share of those
//! with the fewest frames, and how far its turns lay apart) and is over with that, and `--frames-highest` keeps
//! the frames' thread at the highest priority alone, out of the multimedia class scheduler's task
//! "Games" it joins by default (`--frames-mmcss`, the default, is taken as well);
//! `--frames-mmcss-priority` sets its priority within that task, the task's own by default.
//!
//! It is a window, and opens no console beside it. Its lines go to the pipe or the file it was given for them, else to the terminal it
//! was started from, which does not wait for it: `ghl-ui --displays | cat` does. (`GHL_TRACE`'s lines are the engine's own, and are had
//! in a pipe or a file alone: `ghl-ui 2> trace.txt`.)

#![cfg_attr(not(test), windows_subsystem = "windows")]

#[macro_use]
mod terminal;
mod own;
mod platform;
mod refresh;

fn main() {
  terminal::begin();
  // (a panic of this thread; what ends the frames' thread the platform tells)
  if std::panic::catch_unwind(platform::run).is_err() {
    terminal::ends("the program ends", "GHL has stopped at a fault of its own.", terminal::fault());
    std::process::exit(EXIT_PANICKED);
  }
}

/// The exit code of a program that panicked, as Rust has it.
const EXIT_PANICKED: i32 = 101;
