//! The program in a real window (ui/spec.html, How it is built and held: the program timing
//! itself). These open a window on the display, so they are run by hand on the evaluation
//! machine, nothing else running:
//!
//!     cargo build --release --offline
//!     cargo test --release --offline --test window -- --ignored --test-threads 1
//!
//! The timing runs cover the display (borderless fullscreen): the 3 ms rule holds there and not
//! in a window (ui/docs/phase0.md, present-500). The program wakes the display before it measures.

use std::{
  path::PathBuf,
  process::{Command, Stdio},
  time::{Duration, Instant},
};

/// The release build where there is one: the test profile keeps debug assertions, which a
/// timing run must not have.
fn exe() -> PathBuf {
  let release = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("release").join("ghl-ui.exe");
  if release.exists() {
    release
  } else {
    PathBuf::from(env!("CARGO_BIN_EXE_ghl-ui"))
  }
}

/// The summary line of a timing run, and everything the program said.
fn run(args: &[&str]) -> (String, String) {
  let log = std::env::temp_dir().join(format!("ghl-ui-window-{}.tsv", std::process::id()));
  let _ = std::fs::remove_file(&log);
  let out = Command::new(exe()).args(args).arg("--log").arg(&log).output().expect("the program runs");
  let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
  let line = std::fs::read_to_string(&log).unwrap_or_default();
  (line, said)
}

/// The program's exit code, everything it said and how long it ran; killed, with no code, if it
/// is still running after `limit`.
fn exit_of(args: &[&str], limit: Duration) -> (Option<i32>, String, Duration) {
  let t = Instant::now();
  let mut child = Command::new(exe()).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("the program runs");
  let code = loop {
    if let Some(status) = child.try_wait().expect("the program's state") {
      break status.code();
    }
    if t.elapsed() > limit {
      let _ = child.kill();
      break None;
    }
    std::thread::sleep(Duration::from_millis(50));
  };
  let took = t.elapsed();
  let out = child.wait_with_output().expect("what the program said");
  (code, format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)), took)
}

/// A number after `key` in a summary line.
fn field(line: &str, key: &str) -> f64 {
  let at = line.find(key).unwrap_or_else(|| panic!("{key} in {line}")) + key.len();
  line[at..]
    .trim_start()
    .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == 'e' || c == '+' || c == '-'))
    .next()
    .and_then(|s| s.parse().ok())
    .unwrap_or_else(|| panic!("a number after {key} in {line}"))
}

fn research(rel: &str) -> String {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("research").join("patterns").join(rel).display().to_string()
}

/// Hutton32-Computer's patterns, as the repository holds them (the submodule `research/hutton32-computer`).
fn hutton32(rel: &str) -> String {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("research").join("hutton32-computer").join(rel).display().to_string()
}

/// Golly's collection of patterns, as the repository holds it (the submodule `research/golly`).
fn golly(rel: &str) -> String {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("research").join("golly").join("Patterns").join(rel).display().to_string()
}

/// spec: frame.lost
#[test]
#[ignore = "opens a window on the display"]
fn after_a_driver_reset_the_window_draws_again_within_a_second() {
  // a generation a frame, so that every refresh has a new one to draw (at full speed the counter
  // reaches the last generation within seconds and stands, and a picture that stands is not
  // drawn again), and the measured stretch from the first second on, the loss three seconds in
  let (line, said) = run(&["--size", "1600x900", "--measure", "6", "--lose-after", "3", "--stride", "0", "--settle-at-most", "1"]);
  let ms = said
    .lines()
    .find_map(|l| l.split("drawing again after ").nth(1))
    .and_then(|r| r.split(' ').next())
    .and_then(|n| n.parse::<f64>().ok())
    .unwrap_or_else(|| panic!("the device made anew: {said}"));
  assert!(ms < 1000.0, "drawing again within a second: {ms} ms");
  assert!(said.contains("the run goes on from generation"), "the message row says where the run goes on from: {said}");
  // some 1000 frames come before the loss, some 2000 after it
  assert!(field(&line, "frames") > 2000.0, "frames went on after the loss: {line}");
}

/// spec: frame.stopped
#[test]
#[ignore = "opens a window on the display"]
fn a_window_whose_frames_stop_ends_the_program_and_says_why() {
  // the frame's thread panics two seconds in, in a timing run and outside one
  for measure in [true, false] {
    let mut a = vec!["--size", "1600x900", "--frames-fault", "panic", "2"];
    if measure {
      a.extend(["--measure", "30"]);
    }
    let (code, said, took) = exit_of(&a, Duration::from_secs(30));
    assert_eq!(code, Some(3), "the program ends with exit code 3 (a timing run: {measure}): {said}");
    assert!(said.contains("the frame's thread panicked; the program ends"), "and says why: {said}");
    assert!(took < Duration::from_secs(10), "within seconds of the panic: {took:?}");
  }
  // the frame's thread stops drawing two seconds into a timing run and never returns
  let (code, said, took) = exit_of(&["--size", "1600x900", "--frames-fault", "stall", "2", "--measure", "60"], Duration::from_secs(60));
  assert_eq!(code, Some(4), "the timing run ends with exit code 4: {said}");
  assert!(said.contains("no frame for 10 s in the timing run"), "and says why: {said}");
  assert!(took < Duration::from_secs(20), "some ten seconds after its last frame: {took:?}");
}

/// spec: frame.panel-undock
#[test]
#[ignore = "opens a window on the display"]
fn an_undocked_panel_draws_in_a_window_of_its_own() {
  let (line, _) = run(&["--size", "1600x900", "--measure", "4", "--undock"]);
  assert!(field(&line, "undocked window's frames") > 100.0, "the panel's window keeps up with the run: {line}");
}

/// spec: view.rate, view.size
#[test]
#[ignore = "covers the display for some two minutes"]
fn the_display_rate_on_four_universes_with_a_view_of_the_displays_size() {
  let counter = research("presets/hutton32b_8bit_counter.rle");
  let galaxy = golly("HashLife/Metacell/metapixel-galaxy.mc.gz");
  let squares = hutton32("misc/squares.rle");
  for args in [vec![counter.as_str(), "--one"], vec![galaxy.as_str(), "--one"], vec![squares.as_str(), "--one"], vec!["--soup", "1440", "--one"]] {
    // squares.rle on the GPU does not reach generation 2^31 in a minute: two seconds of warm-up
    let mut a = vec!["--fullscreen", "--measure", "20", "--settle-at-most", "2"];
    a.extend(args.iter().copied());
    let (line, _) = run(&a);
    println!("{line}");
    // (a universe that stands still at its last generation is not drawn again: the rate is the
    // one while there is something new to draw, and the lateness of each frame is from the later
    // of the frame before and the news)
    assert!(field(&line, "fps while drawing") >= 480.0, "480 frames a second or more: {line}");
    assert!(field(&line, "over 3 ms") <= 1.0, "every other frame within 3 ms of the one before: {line}");
  }
}

/// spec: run.max-recursion
#[test]
#[ignore = "covers the display for half a minute"]
fn a_settled_universe_on_the_recursion_keeps_its_frames_at_two_to_the_thirty_a_stride() {
  let (line, _) = run(&["--fullscreen", "--measure", "20", "--soup", "512", "--stride", "30"]);
  println!("{line}");
  assert!(field(&line, "p99") <= 12.0, "one frame in a hundred within 12 ms of the one before: {line}");
}

/// spec: run.max-memo
#[test]
#[ignore = "covers the display for some five minutes"]
fn a_memo_that_grows_and_is_reclaimed_holds_no_frame_and_no_generation_up() {
  // a soup of Life on the recursion as fast as the frames allow, a minute from settled, at the
  // default memory limit and at one of 1 GB: its memo grows by millions of nodes a second and is
  // reclaimed every few seconds
  for (soup, memory) in [("512", None), ("512", Some("1024")), ("2560x1440", None), ("2560x1440", Some("1024"))] {
    let mut a = vec!["--fullscreen", "--one", "--soup", soup, "--recursion", "--measure", "60"];
    if let Some(mb) = memory {
      a.extend(["--memory", mb]);
    }
    let (line, said) = run(&a);
    println!("{line}");
    assert!(line.contains("settled after"), "the soup settled before its minute: {line} {said}");
    assert!(field(&line, "reclaims") >= 1.0, "its memo was reclaimed in the minute: {line}");
    assert!(field(&line, "worst") <= 20.0, "no frame more than 20 ms after the one before: {line}");
    assert!(field(&line, "longest still") <= 20.0, "the generation stood still no longer than 20 ms: {line}");
  }
}

/// spec: full.saver
#[test]
#[ignore = "covers the display for an hour"]
fn the_screensaver_plays_its_list_for_an_hour_within_the_frame_bounds() {
  // the playlist as shipped, each entry for its minutes or until it settles, over and over
  // the list's entries play at their own speeds, most never at generation 2^31
  let (line, said) = run(&["--fullscreen", "--saver", "--measure", "3600", "--settle-at-most", "2"]);
  println!("{line}");
  assert!(!line.is_empty(), "the run reached its end and wrote its summary: {said}");
  let entries = field(&line, "entries");
  assert!(entries >= 5.0, "a list, not one universe: {line}");
  assert_eq!(field(&line, "played"), entries, "every entry played: {line}");
  assert_eq!(field(&line, "not opened"), 0.0, "every entry opened its pattern: {line}");
  assert!(field(&line, "fps") >= 480.0, "480 frames a second or more for the hour: {line} {said}");
  assert!(field(&line, "over 3 ms") <= 1.0, "every other frame within 3 ms of the one before: {line}");
}
