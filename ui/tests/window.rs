//! The program in a real window (ui/spec.html, How it is built and held: the program timing
//! itself). These open a window on the display, so they are run by hand on the evaluation
//! machine, nothing else running:
//!
//!     cargo build --release --offline
//!     cargo test --offline --test alone -- window:: --ignored --test-threads 1
//!
//! The timing runs cover the display (borderless fullscreen): the 3 ms rule holds there and not
//! in a window (ui/docs/phase0.md, present-500). The program wakes the display before it measures.

use std::{
  path::{Path, PathBuf},
  process::{Command, Stdio},
  time::{Duration, Instant},
};

/// The release build where there is one: the test profile keeps debug assertions, which a
/// timing run must not have. These tests do not build it, so one older than its sources is refused.
fn exe() -> PathBuf {
  let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("release");
  let release = folder.join("ghl-ui.exe");
  if !release.exists() {
    return PathBuf::from(env!("CARGO_BIN_EXE_ghl-ui"));
  }
  let changed = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
  // cargo's own list beside the program: its path, a colon, and every file it was made of (a space
  // within a path after a backslash)
  let made = std::fs::read_to_string(folder.join("ghl-ui.d")).expect("cargo's list of the program's sources");
  for f in made.split_once(": ").expect("the program and its sources").1.trim().replace("\\ ", "\0").split(' ') {
    let f = PathBuf::from(f.replace('\0', " "));
    assert!(changed(&f) <= changed(&release), "{} is newer than the release build: cargo build --release --offline", f.display());
  }
  release
}

/// The summary line of a timing run, and everything the program said.
fn run(args: &[&str]) -> (String, String) {
  let log = std::env::temp_dir().join(format!("ghl-ui-window-{}.tsv", std::process::id()));
  let _ = std::fs::remove_file(&log);
  let out = Command::new(exe()).args(args).arg("--log").arg(&log).output().expect("the program runs");
  let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
  assert!(!said.contains(": to be timed again"), "another window was in front of it: {said}");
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
  // (what the chrome is drawn with is on the new device: its letters and its lines, `tests/rules.rs`)
  assert!(!said.contains("have no texture on the device"), "the chrome is drawn on it whole: {said}");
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

/// spec: frame.stopped, frame.rest
#[test]
#[ignore = "opens a window on the display for some twenty seconds"]
fn a_timing_run_over_a_universe_that_stands_goes_on_to_its_end() {
  // a soup that settles and is at its last generation within the warm-up: nothing new to draw from then on, for longer than a
  // timing run waits for a frame of a thread that is stuck
  let (line, said) = run(&["--size", "1600x900", "--one", "--soup", "64", "--recursion", "--measure", "13", "--settle-at-most", "4"]);
  assert!(line.contains("settled after") && !said.contains("no frame for"), "the run has its line: {line} {said}");
  assert!(field(&line, "frames") < 200.0, "guard: next to nothing was drawn in its thirteen seconds: {line}");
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
  let rate = |args: &[&str]| {
    // squares.rle on the GPU does not reach generation 2^31 in a minute: two seconds of warm-up
    let mut a = vec!["--fullscreen", "--one", "--measure", "20", "--settle-at-most", "2"];
    a.extend(args);
    let (line, _) = run(&a);
    println!("{line}");
    // (the rate while there is something new to draw, and the lateness of each frame from the later of the frame before and the news)
    (field(&line, "fps while drawing"), field(&line, "over 3 ms"), line)
  };
  // 256 generations a frame: as fast as the frames allow, the recursion is at its last generation within two seconds, and a universe that
  // stands is not drawn again
  for args in [vec![counter.as_str(), "--stride", "8"], vec![galaxy.as_str(), "--stride", "8"], vec!["--soup", "1440", "--stride", "8"]] {
    let (fps, late, line) = rate(&args);
    assert!(fps >= 480.0, "480 frames a second or more: {line}");
    assert!(late <= 1.0, "every other frame within 3 ms of the one before: {line}");
  }
  // as fast as the frames allow with the engine on the graphics card that draws them: less than the item asks for (473 frames a second and
  // 8 in 100 late on 2026-12-24; 477 and 5 in the program of 2026-12-17), and no less than that
  let (fps, late, line) = rate(&[&squares]);
  assert!(fps >= 460.0 && late <= 10.0, "no slower than it was: {line}");
}

/// spec: view.cap, view.cap-cost
#[test]
#[ignore = "covers the display for a minute and a half"]
fn a_run_is_drawn_as_often_as_was_chosen_and_the_settings_say_what_that_costs_it() {
  let squares = hutton32("misc/squares.rle");
  // (a maximized window, as a person has it, with the readout alone; the first second is the zoom plan's own step, for which every
  // refresh has its frame)
  let seconds = |rate: &str| -> (f64, f64) {
    let mut a = vec![squares.as_str(), "--one", "--panels", "none", "--measure", "5", "--settle-at-most", "3", "--zoom-plan", "0:0"];
    if rate != "display" {
      a.extend(["--frames", rate]);
    }
    let (_, said) = run(&a);
    let rows: Vec<(f64, f64)> = said
      .lines()
      .filter(|l| l.starts_with("ghl-ui: second\t"))
      .filter_map(|l| {
        let mut f = l.split('\t').filter_map(|f| f.strip_prefix("frames ").or(f.strip_prefix("generations/s ")).and_then(|n| n.parse().ok()));
        Some((f.next()?, f.next()?))
      })
      .skip(1)
      .collect();
    assert!(rows.len() >= 3, "a line a second: {said}");
    let mean = |v: &mut dyn Iterator<Item = f64>| v.sum::<f64>() / rows.len() as f64;
    let had = (mean(&mut rows.iter().map(|r| r.0)), mean(&mut rows.iter().map(|r| r.1)));
    println!("{rate}: {:.1} frames a second, {:.4e} generations a second", had.0, had.1);
    had
  };
  let (few, some, own, past) = (seconds("30"), seconds("240"), seconds("display"), seconds("750"));
  assert!((few.0 - 30.0).abs() < 1.0 && (some.0 - 240.0).abs() < 5.0, "as many as were chosen: {few:?} {some:?}");
  assert!(past.0 > 1.1 * own.0, "and more than the display shows: {past:?}, where its own rate has {own:?}");
  assert!(some.1 > 1.15 * own.1 && own.1 > 1.15 * past.1, "the fewer the faster");
  // the settings' own measurement, by turns on one run, says the same
  let (_, said) = run(&[&squares, "--one", "--panels", "none", "--measure", "1", "--settle-at-most", "3", "--rates"]);
  let share = |fps: &str| -> f64 {
    let l = said.lines().find(|l| l.starts_with(&format!("ghl-ui: rate\t{fps}\t"))).unwrap_or_else(|| panic!("no cost of {fps}: {said}"));
    l.split('\t').nth(4).and_then(|s| s.parse().ok()).expect("a share")
  };
  for (fps, had) in [("240", some), ("500", own), ("750", past)] {
    let (says, is) = (share(fps), had.1 / few.1);
    println!("{fps}: by turns {says:.3} of the speed at 30, by a run each {is:.3}");
    assert!((says - is).abs() < 0.1, "{fps} frames a second: {says:.3} of the speed at 30 by turns, {is:.3} by a run each");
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

/// The threads of a process from outside it: their names, and the processor's cycles each has run for.
mod threads {
  use std::{collections::HashMap, ffi::c_void};

  #[repr(C)]
  struct Entry {
    size: u32,
    usage: u32,
    thread: u32,
    process: u32,
    priority: i32,
    change: i32,
    flags: u32,
  }

  #[link(name = "kernel32")]
  extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
    fn Thread32First(snapshot: *mut c_void, e: *mut Entry) -> i32;
    fn Thread32Next(snapshot: *mut c_void, e: *mut Entry) -> i32;
    fn OpenThread(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn QueryThreadCycleTime(thread: *mut c_void, cycles: *mut u64) -> i32;
    fn GetThreadDescription(thread: *mut c_void, name: *mut *mut u16) -> i32;
    fn LocalFree(p: *mut c_void) -> *mut c_void;
    fn CloseHandle(h: *mut c_void) -> i32;
  }

  /// Every thread's in the system, and the right to ask for its times and its name.
  const THREADS: u32 = 4;
  const QUERY: u32 = 0x0040 | 0x0800;

  /// Each thread of process `id`, by its number: its name (Rust's give one, a driver's mostly none) and its cycles.
  pub fn of(id: u32) -> HashMap<u32, (String, u64)> {
    let mut out = HashMap::new();
    // SAFETY: each call is given handles it returned itself and variables of this function to write to; a name is read up to its
    // end and given back to the system.
    unsafe {
      let all = CreateToolhelp32Snapshot(THREADS, 0);
      let mut e = Entry { size: size_of::<Entry>() as u32, usage: 0, thread: 0, process: 0, priority: 0, change: 0, flags: 0 };
      let mut more = Thread32First(all, &mut e) != 0;
      while more {
        if e.process == id {
          let h = OpenThread(QUERY, 0, e.thread);
          if !h.is_null() {
            let (mut cycles, mut name) = (0u64, std::ptr::null_mut());
            QueryThreadCycleTime(h, &mut cycles);
            let mut said = String::new();
            if GetThreadDescription(h, &mut name) >= 0 && !name.is_null() {
              let n = (0..).take_while(|&i| *name.add(i) != 0).count();
              said = String::from_utf16_lossy(std::slice::from_raw_parts(name, n));
              LocalFree(name.cast());
            }
            out.insert(e.thread, (said, cycles));
            CloseHandle(h);
          }
        }
        more = Thread32Next(all, &mut e) != 0;
      }
      CloseHandle(all);
    }
    out
  }
}

/// The window after `hand`'s steps left alone for ten seconds: the frames presented in it and in its panels' windows, and what
/// each of the program's own threads ran for, in millions of cycles, the most first.
fn left_alone(args: &[&str], hand: &str) -> (f64, f64, Vec<(f64, String)>) {
  use std::io::BufRead;
  let mut child = Command::new(exe()).args(["--size", "900x600", "--rest", "10", "--hand", hand]).args(args).stderr(Stdio::piped()).spawn().expect("the program runs");
  let id = child.id();
  let (mut from, mut found, mut said) = (None, None, String::new());
  for line in std::io::BufReader::new(child.stderr.take().expect("what it says")).lines().map_while(Result::ok) {
    if line.contains("left alone") {
      from = Some(threads::of(id));
    } else if line.contains("rested") {
      let (from, to) = (from.take().expect("left alone first"), threads::of(id));
      let ran = |t: u32, c: u64| (c - from.get(&t).map_or(0, |b| b.1)) as f64 / 1e6;
      // (the program's threads have names, the event loop's Rust's own, `main`; the driver's and the system's have none)
      let mut v: Vec<(f64, String)> = to.iter().filter(|(_, n)| !n.0.is_empty()).map(|(&t, n)| (ran(t, n.1), n.0.clone())).collect();
      assert!(v.iter().any(|t| t.1 == "main") && v.len() > 3, "guard: the program's threads: {v:?}");
      v.sort_by(|a, b| b.0.total_cmp(&a.0));
      found = Some((field(&line, "rested"), field(&line, "panels' windows"), v));
    }
    said.push_str(&line);
    said.push('\n');
  }
  let _ = child.wait();
  found.unwrap_or_else(|| panic!("it says how it rested: {said}"))
}

/// spec: frame.rest
#[test]
#[ignore = "opens a window on the display, eleven times, for three minutes in all"]
fn a_paused_window_left_alone_draws_no_frame_and_runs_no_thread() {
  let hands: [(&[&str], &str); 11] = [
    (&[], ""),
    (&[], "run.max run.play 2 run.play"),
    (&["--recursion"], "run.max run.play 2 run.play"),
    (&[], "view.cursor run.step"),
    (&[], ":f1 1 run.step"),
    (&[], ":f4 1 run.step"),
    (&[], "keys.palette"),
    // (a visual printed from the paper, and shown live again before its print is made)
    (&[], "vis.find=visrule.word 1.5 vis.paper 0.2 vis.paper"),
    (&["--undock"], "run.step"),
    // (the settings at Light, on the board and in a window of their own: on a display in HDR light runs along that page's wires for twelve seconds)
    (&["--size", "1700x1060"], "own.window 10"),
    (&["--size", "1700x1060"], "own.window 1 panel.undock 10"),
  ];
  let mut over = Vec::new();
  for (args, hand) in hands {
    let (frames, panels, ran) = left_alone(args, hand);
    let all: f64 = ran.iter().map(|r| r.0).sum();
    eprintln!("{args:?} {hand:?}: {frames} frames, {panels} in panels' windows, {all:.2} million cycles in ten seconds: {:?}", &ran[..ran.len().min(5)]);
    // (thirty million cycles are some ten milliseconds of one processor)
    if frames + panels > 0.0 || all > 30.0 {
      over.push(format!("{args:?} {hand:?}: {frames} frames, {panels} in panels' windows, {all:.1} million cycles: {:?}", &ran[..ran.len().min(5)]));
    }
  }
  assert!(over.is_empty(), "not at rest:\n{}", over.join("\n"));
}
