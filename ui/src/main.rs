//! The program: the window and its threads (the platform), around the interface (`ghl_ui`).
//!
//!     ghl-ui [PATTERN] [--fullscreen] [--size WxH] [--measure SECONDS --log PATH]
//!            [--settle-at-most SECONDS]
//!            [--soup N|WxH] [--one] [--memory MB] [--recursion] [--leave-one] [--frames-highest]
//!            [--frames-mmcss-priority low|normal|high|critical]
//!
//! A pattern named opens in place of the default preset. `--measure` is the timing run of the
//! specification (How it is built and held: the instruments): the universe plays as fast as the
//! frames allow, and once it has settled (a second of play and generation 2^31 or more, a minute at
//! the most, or `--settle-at-most`'s seconds) every frame's time is kept for that long, and a
//! summary goes to the log: frames a second, the gaps between frames, those over 3 ms and over 20
//! ms, the longest time the generation stood still while frames kept coming and how many such
//! stills were over 20 ms, the engines' reclaims in that time, how often the engine holding the
//! universe changed, the priorities of the session's thread and of the frames' thread, the cap on
//! the engines' raised threads the session was made with (`raised cap off` or `leave one`, and
//! `GHL_RAISED_CAP`'s value where the environment puts that in its place), and the warm-up apart:
//! when it settled, its longest gap and its longest still. `--soup` plays a soup of
//! Life in place of the pattern, `--one` at one cell a pixel; `--memory` sets the engines' memory
//! limit, `--recursion` keeps the universe on the host's recursion, `--leave-one` turns on the
//! setting "Leave one processor free for drawing" (a timing run has every setting as shipped, and
//! that one is shipped off), and `--frames-highest` keeps
//! the frames' thread at the highest priority alone, out of the multimedia class scheduler's task
//! "Games" it joins by default (`--frames-mmcss`, the default, is taken as well);
//! `--frames-mmcss-priority` sets its priority within that task, the task's own by default.

mod platform;

fn main() {
  platform::run(platform::Args::parse());
}
