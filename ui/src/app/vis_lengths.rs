//! Run lengths (`viseng.lengths`): each engine alone and the race, timed on copies of the universe
//! at run lengths from 2^10 up, beside the session (ui/spec.html, Visuals: the engines at work).
//!
//! The copy is the universe as the timing began, saved by the session's thread as macrocell text
//! with the rule, the settings and the engines it races. Each timing loads it into a universe of
//! its own, so that none finds another's memo; holds it on its engine (the race: races the engines
//! the session raced); and runs the length in strides of a frame's time, as a session runs. Its
//! time is the copy's own in its strides (`Universe::ran`): the making of the universe and of its
//! GPU's kernels is not in it. The timing is started by a person (F T) and can be stopped between
//! two strides; started again, it times the universe as it then is; it stops by itself at the time
//! a person set for it (its settings). Closing its visual stops it, and what was timed is kept.

use std::{
  sync::{Arc, Mutex},
  time::Duration,
};

use ghl::{EngineKind, Universe};

use crate::work::{Job, Progress, Stamp};

/// The run lengths timed, log2 of generations: 2^10 to 2^20, a fourfold a step (the drawing's six).
pub const LENGTHS: [u32; 6] = [10, 12, 14, 16, 18, 20];

/// A timing's strides: a frame's time each, as a session's at full speed.
const STRIDE: Duration = Duration::from_millis(16);

/// The times a person may set for the whole timing, in minutes, and the one as shipped.
pub const LIMITS: [u32; 5] = [1, 2, 5, 10, 30];
pub const LIMIT_SHIPPED: u32 = 5;

/// Where the timing's numbers are read from, as its drawing says it maximized.
pub const LENGTHS_READ: &str = "Timed on a copy, beside the universe: the universe as the timing began, saved by the session's thread (`Universe::save`) with the engines it raced (`Universe::engines`), and loaded into a universe of its own for each timing, with half the memory the session's memo may hold; held on its engine (`Universe::hold`) or racing those engines (`Universe::race_among`), it runs the length in strides of a frame's time (`Universe::step_within`). A time is the copy's own in its strides (`Universe::ran`), its making left out. The marks appear as each run ends, the longest last, and it can be stopped.";

/// Who is timed: an engine alone, or the race.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
  Recursion,
  Cells,
  Gpu,
  Race,
}

impl Who {
  /// In the order they are timed at each length, and drawn.
  pub const ALL: [Who; 4] = [Who::Recursion, Who::Cells, Who::Gpu, Who::Race];

  pub fn name(self) -> &'static str {
    match self {
      Who::Recursion => "recursion",
      Who::Cells => "plain cells",
      Who::Gpu => "GPU tiles",
      Who::Race => "the race",
    }
  }

  /// The engine held, for an engine alone.
  pub fn kind(self) -> Option<EngineKind> {
    match self {
      Who::Recursion => Some(EngineKind::Host),
      Who::Cells => Some(EngineKind::HostCells),
      Who::Gpu => Some(EngineKind::GpuSharedTile),
      Who::Race => None,
    }
  }

  pub fn index(self) -> usize {
    Who::ALL.iter().position(|&w| w == self).unwrap_or(0)
  }
}

/// A timing over: its run length (log2) and who, the seconds it took or why it was not taken (an
/// engine the rule or the machine leaves out, a run stopped at the universe's edge), and the live
/// cells the copy had at its end.
#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
  pub k: u32,
  pub who: Who,
  pub took: Result<f64, String>,
  pub population: u128,
}

/// Where the timing stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
  /// the copy being saved by the session's thread
  Copying,
  Timing,
  Done,
  /// stopped by a person, or at the time set for it, before every timing was taken
  Stopped,
  /// the copy could not be made or read
  Failed,
}

/// The copy the timings run on: the pattern's name, the generation and the live cells it had, and
/// the engines the session raced then (those the race is timed among).
#[derive(Clone, Debug, PartialEq)]
pub struct Copied {
  pub name: String,
  pub generation: u64,
  pub population: u128,
  pub among: Vec<EngineKind>,
}

/// The timing being taken, as drawn: its run length and who, the seconds it has run so far, and
/// the generations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Current {
  pub k: u32,
  pub who: Who,
  pub seconds: f64,
  pub generations: u64,
}

/// What Run lengths draws: the timing as it stands, read from its job a tenth of a second.
#[derive(Clone, Debug, PartialEq)]
pub struct LengthsView {
  /// the run lengths timed (log2), the shortest first
  pub lengths: Vec<u32>,
  pub done: Vec<Timing>,
  pub current: Option<Current>,
  pub copy: Option<Copied>,
  pub phase: Phase,
  /// the seconds spent so far, and those left as the timings taken tell (`None`: nothing taken
  /// yet tells)
  pub spent: f64,
  pub left: Option<f64>,
  /// why it stopped or failed
  pub why: Option<String>,
  /// the seconds it may take, as set
  pub limit: f64,
}

impl LengthsView {
  /// The timings planned: each length, each engine and the race.
  pub fn planned(&self) -> usize {
    self.lengths.len() * Who::ALL.len()
  }

  /// A timing taken, where it was.
  pub fn timing(&self, k: u32, who: Who) -> Option<&Timing> {
    self.done.iter().find(|t| t.k == k && t.who == who)
  }

  /// How far it is, for its bar: by the seconds where the seconds left are known, else by the
  /// timings taken.
  pub fn share(&self) -> f64 {
    match (self.phase, self.left) {
      (Phase::Done, _) => 1.0,
      (Phase::Timing, Some(left)) if self.spent + left > 0.0 => (self.spent / (self.spent + left)).clamp(0.0, 1.0),
      _ => self.done.len() as f64 / self.planned().max(1) as f64,
    }
  }

  /// The longest run length at which every engine and the race were timed (or refused).
  pub fn longest_whole(&self) -> Option<u32> {
    self.lengths.iter().rev().copied().find(|&k| Who::ALL.iter().all(|&w| self.timing(k, w).is_some()))
  }
}

/// The timing as its job and the app share it.
struct Board {
  /// what is timed, in order: each length, the shortest first, each engine and then the race
  plan: Vec<(u32, Who)>,
  done: Vec<Timing>,
  /// the timing being taken: its place in the plan, since when, and the generations it ran so far
  current: Option<(usize, Stamp, u64)>,
  copy: Option<Copied>,
  phase: Phase,
  began: Stamp,
  /// the seconds it took, once over
  spent: Option<f64>,
  why: Option<String>,
  limit: Duration,
}

impl Board {
  fn new(lengths: &[u32], limit: Duration) -> Board {
    let plan = lengths.iter().flat_map(|&k| Who::ALL.iter().map(move |&w| (k, w))).collect();
    Board { plan, done: Vec::new(), current: None, copy: None, phase: Phase::Copying, began: Stamp::now(), spent: None, why: None, limit }
  }

  fn view(&self) -> LengthsView {
    let mut lengths: Vec<u32> = self.plan.iter().map(|p| p.0).collect();
    lengths.dedup();
    let current = self.current.and_then(|(i, at, g)| self.plan.get(i).map(|&(k, who)| Current { k, who, seconds: at.elapsed().as_secs_f64(), generations: g }));
    LengthsView {
      lengths,
      done: self.done.clone(),
      current,
      copy: self.copy.clone(),
      phase: self.phase,
      spent: self.spent.unwrap_or_else(|| self.began.elapsed().as_secs_f64()),
      left: left(&self.plan, &self.done, self.phase, current.map(|c| c.seconds)),
      why: self.why.clone(),
      limit: self.limit.as_secs_f64(),
    }
  }
}

/// What is left to take, in seconds, from what was taken: each timing left as long as the same
/// engine's last, made longer by the lengths' ratio (a run's time grows about with its length),
/// less what the one being taken has run; `None` while one is left that nothing taken tells about.
/// An engine refused at a length is refused at once at every length.
fn left(plan: &[(u32, Who)], done: &[Timing], phase: Phase, current: Option<f64>) -> Option<f64> {
  if phase != Phase::Timing && phase != Phase::Copying {
    return Some(0.0);
  }
  let mut sum = 0.0;
  for (i, &(k, who)) in plan.iter().enumerate().skip(done.len()) {
    let mine = || done.iter().filter(|t| t.who == who);
    let est = match mine().rev().find_map(|t| t.took.as_ref().ok().map(|&s| (t.k, s))) {
      Some((at, s)) => s * 2f64.powi(k as i32 - at as i32),
      None if mine().next().is_some() => 0.0,
      None => return None,
    };
    let so_far = if i == done.len() { current.unwrap_or(0.0) } else { 0.0 };
    sum += (est - so_far).max(0.0);
  }
  Some(sum)
}

/// A timing running, or over: its job, and what it shares with the app.
pub struct Lengths {
  board: Arc<Mutex<Board>>,
  pub(super) job: Job<()>,
}

impl Lengths {
  /// Begin a timing of `lengths` on a copy of the universe `session` holds, `name` the pattern's:
  /// the copy saved by its thread, then each timing on a universe of its own, with the GPU's
  /// device where `gpu` gives one; over at `limit` at the latest.
  pub fn start(wake: &crate::work::Wake, session: Arc<ghl::live::Session>, name: String, gpu: Option<ghl::GpuContext>, limit: Duration, lengths: &[u32]) -> Lengths {
    let board = Arc::new(Mutex::new(Board::new(lengths, limit)));
    let b = board.clone();
    let job = Job::spawn(wake, "timing by run length", move |p| run(&b, p, &session, name, gpu));
    Lengths { board, job }
  }

  /// The time it may take, all of it, from now on.
  pub fn set_limit(&self, limit: Duration) {
    self.board.lock().expect("lock poisoned").limit = limit;
  }

  /// Stop it between two strides: what was timed is kept.
  pub fn stop(&self) {
    self.job.progress.stop();
  }

  /// Whether it is over: done, stopped or failed.
  pub fn over(&self) -> bool {
    matches!(self.board.lock().expect("lock poisoned").phase, Phase::Done | Phase::Stopped | Phase::Failed)
  }

  /// Whether it was asked to stop and has not yet.
  pub fn stopping(&self) -> bool {
    self.job.progress.stopped() && !self.over()
  }

  pub fn view(&self) -> LengthsView {
    self.board.lock().expect("lock poisoned").view()
  }
}

impl Drop for Lengths {
  /// A timing no one keeps is stopped: its thread ends at its next stride.
  fn drop(&mut self) {
    self.stop();
  }
}

/// The job: the copy, then each timing in turn, until all are taken, a person stops it or the time
/// set for it is over.
fn run(board: &Mutex<Board>, p: &Progress, session: &ghl::live::Session, name: String, gpu: Option<ghl::GpuContext>) {
  let set = |f: &dyn Fn(&mut Board)| f(&mut board.lock().expect("lock poisoned"));
  // (the time set is read at every stride: a person may change it while it runs)
  let out_of_time = || {
    let b = board.lock().expect("lock poisoned");
    b.began.elapsed() >= b.limit
  };
  let over = || p.stopped() || out_of_time();
  // the copy: the universe as it stands, saved on the session's thread as macrocell text, with its
  // rule, its settings and the engines it races
  let copied = session.try_with(|u| {
    let mut text = Vec::new();
    let saved = u.save(ghl::Format::Macrocell, &mut text).map(|_| text).map_err(|e| e.to_string());
    let among: Vec<EngineKind> = u.engines().into_iter().filter(|(k, ok)| ok.is_ok() && ghl::RACE_ENGINES.contains(k)).map(|(k, _)| k).collect();
    (saved, u.generation(), u.population(), u.rule(), u.config(), among)
  });
  let (text, generation, population, rule, mut config, among) = match copied {
    Ok((Ok(t), g, n, r, c, a)) => (t, g, n, r, c, a),
    Ok((Err(e), ..)) => return fail(board, format!("the universe was not saved: {e}")),
    Err(e) => return fail(board, format!("the session stopped: {e}")),
  };
  let pattern = match std::str::from_utf8(&text).map_err(|e| e.to_string()).and_then(|t| ghl::Macrocell::parse(t).map_err(|e| e.to_string())) {
    Ok(m) => ghl::Pattern::Macrocell(m),
    Err(e) => return fail(board, format!("the copy was not read: {e}")),
  };
  drop(text);
  // (a copy's memo beside the session's: half what the session's may hold)
  config.host_memory_limit /= 2;
  set(&|b| {
    b.copy = Some(Copied { name: name.clone(), generation, population, among: among.clone() });
    b.phase = Phase::Timing;
  });
  let plan = board.lock().expect("lock poisoned").plan.clone();
  for (i, &(k, who)) in plan.iter().enumerate() {
    if over() {
      break;
    }
    set(&|b| b.current = Some((i, Stamp::now(), 0)));
    let tell = |g: u64| {
      if let Some(c) = board.lock().expect("lock poisoned").current.as_mut() {
        c.2 = g;
      }
    };
    let (took, population) = time_one(k, who, &pattern, &rule, &config, &among, gpu.clone(), &over, &tell);
    // (a timing cut short by the stop is not one)
    if over() && took.is_err() {
      break;
    }
    set(&|b| {
      b.done.push(Timing { k, who, took: took.clone(), population });
      b.current = None;
    });
    p.set(i as u64 + 1, plan.len() as u64);
  }
  set(&|b| {
    b.current = None;
    if b.done.len() < b.plan.len() {
      b.phase = Phase::Stopped;
      b.why = Some(if p.stopped() { "stopped".to_string() } else { format!("stopped at the {} set for it", limit_words(b.limit)) });
    } else {
      b.phase = Phase::Done;
    }
    b.spent = Some(b.began.elapsed().as_secs_f64());
  });
}

/// A time set for the timing, as `the … set for it` has it: `minute`, `5 minutes`, or seconds
/// below a minute (`second`, `30 seconds`).
pub fn limit_words(d: Duration) -> String {
  let s = d.as_secs_f64().round();
  if s < 60.0 {
    if s <= 1.0 {
      "second".to_string()
    } else {
      format!("{s:.0} seconds")
    }
  } else if s == 60.0 {
    "minute".to_string()
  } else {
    format!("{:.0} minutes", s / 60.0)
  }
}

fn fail(board: &Mutex<Board>, why: String) {
  let mut b = board.lock().expect("lock poisoned");
  b.phase = Phase::Failed;
  b.why = Some(why);
  b.spent = Some(b.began.elapsed().as_secs_f64());
}

/// One timing: `2^k` generations of the copy, held on `who`'s engine or racing `among`; the
/// seconds, or why not, and the live cells at its end. `ran`: the generations run so far, told
/// after each stride; `over`: whether to stop.
#[allow(clippy::too_many_arguments)]
fn time_one(
  k: u32,
  who: Who,
  pattern: &ghl::Pattern,
  rule: &ghl::Rule,
  config: &ghl::Config,
  among: &[EngineKind],
  gpu: Option<ghl::GpuContext>,
  over: &dyn Fn() -> bool,
  ran: &dyn Fn(u64),
) -> (Result<f64, String>, u128) {
  let on_gpu = |k: EngineKind| matches!(k, EngineKind::GpuPlain | EngineKind::GpuSharedTile | EngineKind::GpuMemo | EngineKind::GpuMemoHost);
  // a GPU for the GPU's engine alone, and for a race with the GPU's engines in it; none opened of
  // the copy's own for the host's engines
  let wants_gpu = match who.kind() {
    Some(e) => on_gpu(e),
    None => among.iter().any(|&e| on_gpu(e)),
  };
  let made = match gpu.filter(|_| wants_gpu) {
    Some(ctx) => Universe::with_gpu(rule.clone(), config.clone(), ctx),
    None => {
      let mut c = config.clone();
      if c.engines == ghl::Engines::Gpu && !wants_gpu {
        c.engines = ghl::Engines::Auto;
      }
      Universe::new(rule.clone(), c)
    }
  };
  let mut u = match made {
    Ok(u) => u,
    Err(e) => return (Err(format!("no universe: {e}")), 0),
  };
  if let Err(e) = u.load(pattern, (0, 0)) {
    return (Err(format!("the copy was not loaded: {e}")), 0);
  }
  let chosen = match who.kind() {
    Some(e) => u.hold(Some(e)),
    None => u.race_among(among),
  };
  if let Err(why) = chosen {
    return (Err(why), u.population());
  }
  let n = 1u64 << k;
  let (mut done, mut idle) = (0u64, 0u32);
  while done < n {
    if over() {
      return (Err("stopped".into()), u.population());
    }
    let rep = u.step_within(STRIDE, n - done);
    done += rep.generations;
    ran(done);
    if rep.edge {
      return (Err(format!("stopped at the universe's edge after {} generations", crate::app::values::group(done))), u.population());
    }
    if rep.end {
      return (Err("the end of the count".into()), u.population());
    }
    // (a stride that ran nothing, again and again: the engine cannot run it)
    idle = if rep.generations == 0 { idle + 1 } else { 0 };
    if idle > 1000 {
      return (Err("no generation ran".into()), u.population());
    }
  }
  (Ok(u.ran().as_secs_f64()), u.population())
}

impl super::App {
  /// The visual's panel is on the board (open, minimized, maximized or in a window of its own).
  fn lengths_shown(&self) -> bool {
    !matches!(self.settings.board.panel(crate::board::PanelId::Vis(crate::vis::VisId::RunLengths)).shown, crate::board::Shown::Closed)
  }

  /// F T: time each engine and the race by run length on a copy of the universe as it is now, its
  /// visual opened where it is not; or, with a timing in flight, stop it (what it took is kept).
  pub(super) fn time_lengths(&mut self) -> bool {
    if let Some(l) = &self.visuals.lengths {
      if !l.over() {
        l.stop();
        self.message = Some(super::Message::Note(super::About::Stopped, "The timing by run length is stopped; what it took is kept.".into()));
        return true;
      }
    }
    let gpu = self.hooks.gpu.as_ref().and_then(|h| h());
    let limit = Duration::from_secs(60 * u64::from(self.settings.vis.lengths_minutes));
    self.visuals.lengths = Some(Lengths::start(&self.visuals.wake, self.session.clone(), self.doc.name.clone(), gpu, limit, &LENGTHS));
    self.visuals.lengths_view = None;
    if !self.lengths_shown() {
      self.open_panel(crate::board::PanelId::Vis(crate::vis::VisId::RunLengths));
    }
    true
  }

  /// A timing in flight stopped once its visual is gone from the board (closed, or on a board not
  /// shown): what it took is kept.
  pub(super) fn lengths_closed(&mut self) {
    let shown = self.lengths_shown();
    if let Some(l) = &self.visuals.lengths {
      if !shown && !l.over() && !l.stopping() {
        l.stop();
      }
    }
  }

  /// The timing as the visual draws it, read a tenth of a second with the session's data.
  pub(super) fn lengths_view(&mut self) -> Option<Arc<LengthsView>> {
    let v = self.visuals.lengths.as_ref()?.view();
    // (the same view kept while nothing in it changes, as Film's strip is)
    if self.visuals.lengths_view.as_deref() != Some(&v) {
      self.visuals.lengths_view = Some(Arc::new(v));
    }
    self.visuals.lengths_view.clone()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn t(k: u32, who: Who, s: Result<f64, String>) -> Timing {
    Timing { k, who, took: s, population: 1 }
  }

  #[test]
  fn the_plan_is_each_length_the_shortest_first_each_engine_then_the_race() {
    let b = Board::new(&LENGTHS, Duration::from_secs(60));
    assert_eq!(b.plan.len(), 24);
    assert_eq!(&b.plan[..5], &[(10, Who::Recursion), (10, Who::Cells), (10, Who::Gpu), (10, Who::Race), (12, Who::Recursion)]);
    assert_eq!(b.plan[23], (20, Who::Race));
    let v = b.view();
    assert_eq!(v.lengths, LENGTHS.to_vec());
    assert_eq!(v.planned(), 24);
  }

  #[test]
  fn what_is_left_grows_with_the_lengths_from_each_engines_last() {
    let plan: Vec<(u32, Who)> = [10u32, 12].iter().flat_map(|&k| Who::ALL.iter().map(move |&w| (k, w))).collect();
    assert_eq!(left(&plan, &[], Phase::Timing, None), None, "nothing taken tells about what is left");
    let mut done = Vec::new();
    for (w, s) in [(Who::Recursion, 0.01), (Who::Cells, 0.02), (Who::Gpu, 0.001), (Who::Race, 0.005)] {
      done.push(t(10, w, Ok(s)));
    }
    // each of the four at 2^12: four times its time at 2^10, less what the first has run
    let l = left(&plan, &done, Phase::Timing, Some(0.01)).expect("known");
    assert!((l - (4.0 * (0.01 + 0.02 + 0.001 + 0.005) - 0.01)).abs() < 1e-9, "{l}");
    // an engine refused: refused at once at every length
    let done = vec![t(10, Who::Recursion, Ok(0.5)), t(10, Who::Cells, Ok(0.5)), t(10, Who::Gpu, Err("no GPU".into())), t(10, Who::Race, Ok(0.25))];
    assert!((left(&plan, &done, Phase::Timing, None).expect("known") - 4.0 * 1.25).abs() < 1e-9);
    assert_eq!(left(&plan, &done, Phase::Done, None), Some(0.0));
    assert_eq!(left(&plan, &done, Phase::Stopped, None), Some(0.0));
  }

  #[test]
  fn the_bar_goes_by_the_seconds_where_they_are_known_and_by_the_timings_where_not() {
    let mut v = Board::new(&[10, 12], Duration::from_secs(60)).view();
    v.phase = Phase::Timing;
    assert_eq!(v.share(), 0.0);
    v.done = vec![t(10, Who::Recursion, Ok(1.0)), t(10, Who::Cells, Ok(1.0))];
    v.left = None;
    assert_eq!(v.share(), 2.0 / 8.0);
    v.spent = 3.0;
    v.left = Some(1.0);
    assert_eq!(v.share(), 0.75);
    v.phase = Phase::Stopped;
    assert_eq!(v.share(), 2.0 / 8.0, "a timing stopped is as far as its timings");
    v.phase = Phase::Done;
    assert_eq!(v.share(), 1.0);
    assert_eq!(v.longest_whole(), None);
    v.done.extend([t(10, Who::Gpu, Err("no GPU".into())), t(10, Who::Race, Ok(0.5))]);
    assert_eq!(v.longest_whole(), Some(10), "a length with an engine refused is whole");
  }
}
