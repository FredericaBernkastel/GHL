//! A front end's side of a session, timed: what `examples/uibench.rs` prints and
//! `tests/latency.rs` asserts. The measuring thread plays the display: it takes every frame as it
//! is published and clocks what a person at the keyboard would wait for. While it plays it runs at
//! the priority of the UI's frame thread ([`FrameThread`]), and the gaps between frames are the
//! session's own times of publishing them ([`Frame::at`]), not the times the thread took them.

#![allow(dead_code)]

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use ghl::{
  live::{Frame, Pixels, Priority, Session, Speed, View},
  EngineKind,
};

/// A session thread's priority by its name: `above`, `normal`, `critical`, `mmcss` (the default).
pub fn priority(name: &str) -> Priority {
  match name {
    "above" => Priority::AboveNormal,
    "normal" => Priority::Normal,
    "critical" => Priority::TimeCritical,
    "mmcss" => Priority::Mmcss,
    _ => panic!("a priority of above|normal|critical|mmcss, not {name}"),
  }
}

/// The session thread's priority `GHL_PRIORITY` names ([`priority`]), the default where it is not set.
pub fn priority_from_env() -> Priority {
  std::env::var("GHL_PRIORITY").map_or(Priority::default(), |p| priority(p.trim()))
}

/// The calling thread's priority as `GetThreadPriority` tells it (Windows; elsewhere 0): run on a
/// session's thread by [`Session::with`] to see what it was given.
pub fn thread_priority() -> i32 {
  #[cfg(windows)]
  {
    // SAFETY: the calling thread's pseudo-handle
    unsafe { os::GetThreadPriority(os::GetCurrentThread()) }
  }
  #[cfg(not(windows))]
  {
    0
  }
}

/// Median, 99th percentile and maximum of a set of times, in seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dist {
  pub n: usize,
  pub median: f64,
  pub p99: f64,
  pub max: f64,
}

impl Dist {
  pub fn of(mut v: Vec<f64>) -> Dist {
    if v.is_empty() {
      return Dist::default();
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    Dist { n: v.len(), median: q(0.5), p99: q(0.99), max: q(1.0) }
  }
  /// `median / p99 / max` in milliseconds.
  pub fn ms(&self) -> String {
    format!("{:.2} / {:.2} / {:.2}", self.median * 1e3, self.p99 * 1e3, self.max * 1e3)
  }
}

/// The calling thread at the priority of the UI's frame thread (`THREAD_PRIORITY_HIGHEST`) while
/// this lives, as it was after. A display that waits for a core takes its frames late: on a busy
/// machine a measuring thread of normal priority misses frames, and its own waits would be counted
/// as the session's.
pub struct FrameThread {
  #[cfg(windows)]
  was: i32,
}

#[cfg(windows)]
mod os {
  unsafe extern "system" {
    pub fn GetCurrentThread() -> isize;
    pub fn GetThreadPriority(thread: isize) -> i32;
    pub fn SetThreadPriority(thread: isize, priority: i32) -> i32;
  }
  pub const THREAD_PRIORITY_HIGHEST: i32 = 2;
  /// what `GetThreadPriority` returns when it fails
  pub const THREAD_PRIORITY_ERROR_RETURN: i32 = 0x7fff_ffff;
}

impl FrameThread {
  pub fn raise() -> FrameThread {
    #[cfg(windows)]
    {
      // SAFETY: the calling thread's pseudo-handle and a priority; a failure leaves it as it was
      let was = unsafe { os::GetThreadPriority(os::GetCurrentThread()) };
      unsafe { os::SetThreadPriority(os::GetCurrentThread(), os::THREAD_PRIORITY_HIGHEST) };
      FrameThread { was: if was == os::THREAD_PRIORITY_ERROR_RETURN { 0 } else { was } }
    }
    #[cfg(not(windows))]
    FrameThread {}
  }
}

impl Drop for FrameThread {
  fn drop(&mut self) {
    // SAFETY: as in `raise`
    #[cfg(windows)]
    unsafe {
      os::SetThreadPriority(os::GetCurrentThread(), self.was);
    }
  }
}

/// The frames of a stretch of playing, as the measuring thread takes them.
#[derive(Default)]
pub struct Tally {
  /// seconds between two frames in a row
  pub gaps: Vec<f64>,
  /// seconds the generation stood still: from a frame that showed a new generation to the next
  /// one that did (a frame of the same generation repeats the picture: the call's time went to the
  /// memo, [`ghl::StepReport::held`])
  pub stills: Vec<f64>,
  /// frames that showed the generation of the frame before
  pub held: u64,
  /// frames published that the measuring thread did not take (a stand-still across one is not
  /// counted: the generation may have moved in it)
  pub missed: u64,
  moved: Option<Instant>,
}

impl Tally {
  /// Counting from frame `first`.
  pub fn from(first: &Frame) -> Tally {
    Tally { moved: Some(first.at), ..Tally::default() }
  }
  /// Frame `f`, taken after `last`.
  pub fn take(&mut self, last: &Frame, f: &Frame) {
    let next = f.seq == last.seq + 1;
    if next {
      self.gaps.push(f.at.duration_since(last.at).as_secs_f64());
    } else {
      self.missed += f.seq - last.seq - 1;
    }
    if f.generation == last.generation {
      self.held += next as u64;
    } else {
      if let Some(m) = self.moved.filter(|_| next) {
        self.stills.push(f.at.duration_since(m).as_secs_f64());
      }
      self.moved = Some(f.at);
    }
  }
}

/// The next frame after frame `seq` that `want` accepts, within ten seconds.
pub fn frame_when(s: &Session, mut seq: u64, want: impl Fn(&Frame) -> bool) -> Arc<Frame> {
  let t = Instant::now();
  loop {
    if let Some(f) = s.frame_after(seq, Duration::from_millis(50)) {
      if want(&f) {
        return f;
      }
      seq = f.seq;
    }
    assert!(t.elapsed() < Duration::from_secs(20), "no such frame in twenty seconds (the session is at {:?})", s.status());
  }
}

/// A generation per keypress on a paused session, `n` times: from the key to the frame that shows
/// the generation.
pub fn key_steps(s: &Session, n: usize) -> Dist {
  steps(s, n, 1)
}

/// A step of `generations` on a paused session, `n` times: from the key to the frame that shows
/// the generation it ends at.
pub fn steps(s: &Session, n: usize, generations: u64) -> Dist {
  s.pause();
  s.settle();
  let mut times = Vec::with_capacity(n);
  for _ in 0..n {
    let before = s.frame();
    let t = Instant::now();
    s.step(generations);
    let f = frame_when(s, before.seq, |f| f.generation >= before.generation + generations);
    times.push(t.elapsed().as_secs_f64());
    assert_eq!(f.generation, before.generation + generations, "a step of {generations} from generation {}", before.generation);
  }
  Dist::of(times)
}

/// A cell set per stroke on a paused session, `n` times: from the stroke to the frame that shows
/// the cell.
pub fn edits(s: &Session, n: usize) -> Dist {
  s.pause();
  s.settle();
  let view = s.frame().view;
  assert_eq!(view.level, 0, "edits are timed on a view of cells");
  let mut times = Vec::with_capacity(n);
  for i in 0..n {
    let before = s.frame();
    // a cell of the view, toggled
    let (px, py) = ((7 + 13 * i as u32) % view.w, (5 + 29 * i as u32) % view.h);
    let Pixels::Cells(cells) = &before.pixels else { unreachable!() };
    let state = if cells[(py * view.w + px) as usize] == 0 { 1 } else { 0 };
    let at = (view.x + px as i64, view.y + py as i64);
    let t = Instant::now();
    s.edit(vec![(at, state)]);
    let f = frame_when(s, before.seq, |f| matches!(&f.pixels, Pixels::Cells(c) if c[(py * view.w + px) as usize] == state));
    times.push(t.elapsed().as_secs_f64());
    assert_eq!(f.generation, before.generation, "an edit on a paused session runs nothing");
  }
  Dist::of(times)
}

/// What a stretch of playing came to.
#[derive(Clone, Debug)]
pub struct Played {
  pub seconds: f64,
  pub generations: u64,
  /// frames published, and the times between two frames in a row
  pub frames: u64,
  pub gaps: Dist,
  /// the times the generation stood still, the frames that repeated one, and the frames the
  /// measuring thread did not take ([`Tally`])
  pub stills: Dist,
  pub held: u64,
  pub missed: u64,
  /// the time to cut a frame
  pub render: Dist,
  /// the engine of most strides seen, and what held the state at the end
  pub engine: Option<EngineKind>,
  pub holder: EngineKind,
}

impl Played {
  pub fn fps(&self) -> f64 {
    self.frames as f64 / self.seconds
  }
  pub fn rate(&self) -> f64 {
    self.generations as f64 / self.seconds
  }
}

/// Play for `seconds` at `speed` with a display of `interval` between frames, taking every frame.
/// The session is left playing.
pub fn play(s: &Session, speed: Speed, interval: Duration, seconds: f64) -> Played {
  let _display = FrameThread::raise();
  s.set_frame_interval(interval);
  s.set_speed(speed);
  s.play();
  s.settle();
  let first = s.frame();
  let t = Instant::now();
  let mut render = Vec::new();
  let mut tally = Tally::from(&first);
  let mut last = first.clone();
  let mut engines: Vec<(EngineKind, u32)> = Vec::new();
  while t.elapsed().as_secs_f64() < seconds {
    let Some(f) = s.frame_after(last.seq, Duration::from_millis(100)) else { continue };
    tally.take(&last, &f);
    render.push(f.render.as_secs_f64());
    if let Some(e) = s.status().engine {
      match engines.iter_mut().find(|x| x.0 == e) {
        Some(x) => x.1 += 1,
        None => engines.push((e, 1)),
      }
    }
    last = f;
  }
  let seconds = t.elapsed().as_secs_f64();
  Played {
    seconds,
    generations: last.generation - first.generation,
    frames: last.seq - first.seq,
    gaps: Dist::of(tally.gaps),
    stills: Dist::of(tally.stills),
    held: tally.held,
    missed: tally.missed,
    render: Dist::of(render),
    engine: engines.iter().max_by_key(|e| e.1).map(|e| e.0),
    holder: last.holder,
  }
}

/// From a pause to the session standing still, in seconds.
pub fn pause(s: &Session) -> f64 {
  let t = Instant::now();
  s.pause();
  s.settle();
  let dt = t.elapsed().as_secs_f64();
  assert!(!s.status().running);
  dt
}

/// From a rewind to the frame of the state it goes to, in seconds.
pub fn rewind(s: &Session) -> f64 {
  let origin = s.status().origin;
  let before = s.frame();
  let t = Instant::now();
  s.rewind();
  if before.generation != origin {
    frame_when(s, before.seq, |f| f.generation == origin);
  } else {
    s.settle();
  }
  t.elapsed().as_secs_f64()
}

/// The view moved `n` times while the session does what it does: from the move to the frame that
/// shows the new view.
pub fn pans(s: &Session, n: usize) -> Dist {
  let mut times = Vec::with_capacity(n);
  let home = s.frame().view;
  for i in 0..n {
    let before = s.frame();
    let v = View { x: home.x + 8 * ((i as i64 % 9) - 4), y: home.y + 8 * ((i as i64 % 5) - 2), ..home };
    if v == before.view {
      continue;
    }
    let t = Instant::now();
    s.set_view(v);
    frame_when(s, before.seq, |f| f.view == v);
    times.push(t.elapsed().as_secs_f64());
  }
  s.set_view(home);
  s.settle();
  Dist::of(times)
}
