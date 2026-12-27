//! The session as Holder, Races and the engines' rows draw it (`viseng.holder`, `viseng.race`): a
//! point every tenth of a second of the session's status (who holds the state, the rate, the
//! stride, the races counted), and every race the universe recorded, placed in the app's time.
//!
//! The records come with every frame the session publishes, whatever is open (`vis:races`): those
//! after the last one the app has, which it says to the session's thread by a number they share.
//! The universe keeps its last [`ghl::RACE_RECORDS`]; the app keeps them all, up to
//! [`RACES_KEPT`].

use std::{
  collections::VecDeque,
  sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
  },
};

use ghl::{live::Status, EngineKind, RaceRecord};

use super::{scene::Circuit, values::group};
use crate::compose::vis::race::time_words;

/// The status read every this many seconds (twenty times a second, as the drawings' session was).
pub const SES_EVERY: f64 = 0.05;
/// The seconds of status kept: what the largest picture spans and a half again.
pub const SES_KEPT: f64 = 150.0;
/// How long after a race the rate is read as the rate after it: four readings.
pub const AFTER: f64 = 4.0 * SES_EVERY;
/// The races kept, the oldest dropped first.
pub const RACES_KEPT: usize = 4096;

/// The session's status at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SesPoint {
  /// the app's time (seconds)
  pub at: f64,
  pub generation: u64,
  pub holder: EngineKind,
  /// generations a second, as the session measures them
  pub rate: f64,
  /// the last stride: its generations and its seconds
  pub stride: (u64, f64),
  pub frame_rate: f64,
  /// races held, and of those the ones another engine won
  pub held: u64,
  pub changed: u64,
}

/// A race as the app keeps it: the universe's record and when it was over in the app's time.
#[derive(Clone, Debug, PartialEq)]
pub struct Race {
  pub at: f64,
  pub rec: RaceRecord,
}

impl Race {
  /// The engine that took the state from another: the winner, where it is not the king.
  pub fn taken(&self) -> Option<EngineKind> {
    self.rec.winner.filter(|w| *w != self.rec.king)
  }

  /// The engine that was to be tried in a race not held: the session starts one of itself against one engine, which its record names. (One
  /// that was asked for is against all there are, and its record has who ran in their place.)
  fn untried(&self) -> Option<EngineKind> {
    self.rec.contenders.iter().find(|c| !self.rec.held && c.engine != self.rec.king && c.generations == 0).map(|c| c.engine)
  }

  /// It is one that was asked for (`probe.race`): a duel, held or not. What the session starts of itself is a trial.
  pub fn asked_for(&self) -> bool {
    self.rec.duel || !self.rec.held && self.untried().is_none()
  }

  /// Why it was not held, where it was not.
  pub fn unheld(&self) -> Option<String> {
    let r = &self.rec;
    if r.held {
      return None;
    }
    Some(match self.untried() {
      Some(x) => format!("{}: {}", engine_name(x), r.why.trim_start_matches("not held: ")),
      None => {
        let (who, n) = r.contenders.first().map_or((r.king, 0), |c| (c.engine, c.generations));
        format!("{} the stride's {} generations alone; no other engine takes this state, or nothing moves in it", engine_does(who, "run"), group(n))
      }
    })
  }

  /// It ended before an engine was done, by a command or for a new view: nobody was first, though what ran on may have the state now.
  pub fn cut_short(&self) -> bool {
    self.rec.held && (self.rec.winner.is_none() || self.rec.why.starts_with("cut short"))
  }

  /// How it went, in a sentence: who has the state now and how long the first took, and how many times as long each other engine is at it.
  pub fn went(&self) -> String {
    let r = &self.rec;
    let at = group(r.from);
    if let Some(why) = self.unheld() {
      return format!("No race at generation {at}: {why}.");
    }
    let w = r.winner.unwrap_or(r.king);
    let has = format!("{} the state", engine_does(w, if w == r.king { "keep" } else { "take" }));
    if self.cut_short() {
      return format!("Cut short at generation {at}: {has}.");
    }
    let Some(first) = r.contenders.iter().find(|c| c.engine == w) else { return format!("At generation {at} {has}.") };
    let others: Vec<String> = r
      .contenders
      .iter()
      .filter(|c| c.engine != w)
      .map(|c| if pace(c) > 0.0 { format!("{} {:.1}× the time", engine_name(c.engine), pace(first) / pace(c)) } else { format!("{} no generation", engine_name(c.engine)) })
      .collect();
    let than = if others.is_empty() { String::new() } else { format!("; {}", others.join(", ")) };
    format!("At generation {at} {has}, first in {}{than}.", time_words(first.ran.as_secs_f64()))
  }
}

/// Generations a second of an engine in a race.
pub fn pace(c: &ghl::Contender) -> f64 {
  let t = c.ran.as_secs_f64();
  if t > 0.0 {
    c.generations as f64 / t
  } else {
    0.0
  }
}

/// The session as the app keeps it.
#[derive(Clone, Debug, Default)]
pub struct SesLog {
  pub points: VecDeque<SesPoint>,
  /// (shared with the visuals handed them: a race is not copied again with every hand-over)
  pub races: VecDeque<Arc<Race>>,
  /// the app's time the session began (its pattern loaded)
  pub began: f64,
  /// the seconds the GPU's kernels took to get ready after the session began, as it says them
  pub gpu_ready: Option<f64>,
  /// the newest record kept: the universe's count of its races
  pub last_seq: u64,
}

impl SesLog {
  /// Note the status at `now`, where a tenth of a second has passed since the last point.
  pub fn note(&mut self, st: &Status, now: f64) {
    if let ghl::live::GpuState::Ready { seconds } = st.gpu {
      self.gpu_ready = Some(seconds);
    }
    if self.points.back().is_some_and(|p| now - p.at < SES_EVERY - 1e-9 && now >= p.at) {
      return;
    }
    // (time that went back is a clock begun again: what was kept is of another)
    if self.points.back().is_some_and(|p| now < p.at) {
      self.points.clear();
    }
    self.points.push_back(SesPoint {
      at: now,
      generation: st.generation,
      holder: st.holder,
      rate: st.rate,
      stride: (st.stride.0, st.stride.1.as_secs_f64()),
      frame_rate: st.frame_rate,
      held: st.races.held,
      changed: st.races.changed,
    });
    while self.points.front().is_some_and(|p| now - p.at > SES_KEPT) {
      self.points.pop_front();
    }
  }

  /// Keep the records that came, the newest last; `ago` turns a record's moment into seconds before
  /// `now`. One that is here already comes a second time with every frame cut before the app has said
  /// what it kept, and is let be. Another that is counted no higher than the newest kept is of a
  /// universe begun again (another pattern): what was kept of the races is dropped first.
  pub fn merge(&mut self, recs: &[RaceRecord], now: f64, ago: impl Fn(&RaceRecord) -> f64) {
    for r in recs {
      if r.seq <= self.last_seq {
        if self.races.iter().rev().any(|k| k.rec.seq == r.seq && k.rec.at == r.at) {
          continue;
        }
        self.races.clear();
      }
      self.last_seq = r.seq;
      self.races.push_back(Arc::new(Race { at: now - ago(r), rec: r.clone() }));
    }
    while self.races.len() > RACES_KEPT {
      self.races.pop_front();
    }
  }

  /// Begin again at `now` (another pattern): the races and the points are of the session before.
  pub fn begin(&mut self, now: f64) {
    self.races.clear();
    self.points.clear();
    self.last_seq = 0;
    self.gpu_ready = None;
    self.began = now;
  }

  /// The point in force at `t`: the last at or before it.
  pub fn at(&self, t: f64) -> Option<&SesPoint> {
    let i = self.points.partition_point(|p| p.at <= t);
    if i == 0 {
      self.points.front()
    } else {
      self.points.get(i - 1)
    }
  }

  /// The races held, the newest last.
  pub fn held(&self) -> impl DoubleEndedIterator<Item = &Race> {
    self.races.iter().map(|r| &**r).filter(|r| r.rec.held)
  }
}

/// Where Holder's data are read from, as its drawing says it maximized (the words name the
/// engine's calls, which the visuals' drawing code never names).
pub const HOLDER_READ: &str = "The session's own status (`Session::status`), twenty times a second: the holder, the rate and the stride, and its count of races; each race as the universe records it (`Universe::race_records`), read with every frame.";
/// Where Races' data are read from, as its drawing says it maximized.
pub const RACES_READ: &str = "Each race as the universe records it (`Universe::race_records`): when it was over, the engine that held the state, every contender's generations and time, what the copy took and who took the state. The session counts its races and names the holder (`Session::status`).";

/// The layer the records come under.
pub const RACE_LAYER: &str = "vis:races";

/// The records after the one `seen` names, as the session's thread reads them with every frame
/// (`vis:races`): what the app has not yet kept.
pub fn race_overlay(seen: Arc<AtomicU64>) -> ghl::live::Overlay {
  ghl::live::Overlay::Custom(Arc::new(move |u, _view| {
    let after = seen.load(Ordering::Relaxed);
    let recs = u.race_records(Some(after));
    let payload = (!recs.is_empty()).then(|| Arc::new(recs) as Arc<dyn std::any::Any + Send + Sync>);
    ghl::live::Layer { name: RACE_LAYER.into(), payload, ..Default::default() }
  }))
}

/// The engines as the rows of the main window's drawing group them (its Engines panel): plain
/// cells' tiles, the recursion, the GPU's kernels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
  Tiles,
  Recursion,
  Gpu,
}

impl Family {
  pub const ALL: [Family; 3] = [Family::Tiles, Family::Recursion, Family::Gpu];

  pub fn of(k: EngineKind) -> Family {
    match k {
      EngineKind::HostCells => Family::Tiles,
      EngineKind::Host | EngineKind::Cycle => Family::Recursion,
      EngineKind::GpuPlain | EngineKind::GpuSharedTile | EngineKind::GpuMemoHost | EngineKind::GpuMemo => Family::Gpu,
    }
  }
  /// Its name in a row.
  pub fn name(self) -> &'static str {
    match self {
      Family::Tiles => "CPU tiles",
      Family::Recursion => "Recursion",
      Family::Gpu => "GPU",
    }
  }
  /// Its colour's name (`--c-eng-…`).
  pub fn colour(self) -> &'static str {
    match self {
      Family::Tiles => "tiles",
      Family::Recursion => "recursion",
      Family::Gpu => "gpu",
    }
  }
}

/// The engine of a kind as the visuals' sentences name it (their drawings' `V.ENG`: `plain cells`,
/// `GPU tiles`, `recursion`), drawn in its family's colour.
pub fn engine_name(k: EngineKind) -> &'static str {
  match k {
    EngineKind::Host => "recursion",
    EngineKind::HostCells => "plain cells",
    EngineKind::GpuPlain => "GPU plain",
    EngineKind::GpuSharedTile => "GPU tiles",
    EngineKind::GpuMemoHost | EngineKind::GpuMemo => "GPU memo",
    EngineKind::Cycle => "cycle",
  }
}

/// What an engine does, as a sentence says it: "the recursion" does one thing, "plain cells" and "GPU
/// tiles" are several (`recursion holds`, `plain cells hold`).
pub fn engine_does(k: EngineKind, verb: &str) -> String {
  let name = engine_name(k);
  if name.ends_with('s') { format!("{name} {verb}") } else { format!("{name} {verb}s") }
}

/// An engine's colour (`--c-eng-…`), its family's.
pub fn engine_colour(k: EngineKind) -> egui::Color32 {
  crate::compose::theme::Ink::eng(Family::of(k).colour())
}

/// A row of the engines: a family and what it did.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineRow {
  pub family: Family,
  pub words: String,
  /// it holds the state
  pub holds: bool,
}

/// What each family did, as the main window's drawing words it: `holds the state`, `raced 8×,
/// took the state once`, `off: the CPU alone`.
pub fn engine_rows(log: &SesLog, circuit: &Circuit, gpu: &ghl::live::GpuState) -> Vec<EngineRow> {
  let holder = Family::of(circuit.holder);
  Family::ALL
    .iter()
    .map(|&f| {
      let kinds: Vec<_> = circuit.engines.iter().filter(|e| Family::of(e.kind) == f).collect();
      let words = if f == holder {
        "holds the state".to_string()
      } else if !kinds.is_empty() && kinds.iter().all(|e| e.off.is_some()) {
        let why = kinds.iter().find_map(|e| e.off.clone()).unwrap_or_default();
        format!("off: {}", off_words(f, &why))
      } else if f == Family::Gpu && matches!(gpu, ghl::live::GpuState::Compiling) {
        "its kernels being compiled".to_string()
      } else if !kinds.is_empty() && kinds.iter().all(|e| !e.member) {
        "left out of the race".to_string()
      } else {
        let raced = log.held().filter(|r| r.rec.contenders.iter().any(|c| Family::of(c.engine) == f) && Family::of(r.rec.king) != f).count();
        let took = log.held().filter(|r| r.taken().is_some_and(|w| Family::of(w) == f && Family::of(r.rec.king) != f)).count();
        match (raced, took) {
          (0, _) => "in the race, not raced yet".to_string(),
          (n, 0) => format!("raced {n}×, never took it"),
          (n, 1) => format!("raced {n}×, took the state once"),
          (n, m) => format!("raced {n}×, took the state {m}×"),
        }
      };
      EngineRow { family: f, words, holds: f == holder }
    })
    .collect()
}

/// Why an engine is off, short enough for its row: the GPU's absence as the drawing words it.
fn off_words(f: Family, why: &str) -> String {
  if f == Family::Gpu && why.starts_with("no GPU") {
    "the CPU alone".to_string()
  } else {
    why.to_string()
  }
}

/// What Holder and Races draw: the session as kept, as it stood at `now`.
#[derive(Clone, Debug)]
pub struct SesData {
  /// the app's time it was read at; the session's beginning is the log's
  pub now: f64,
  pub log: Arc<SesLog>,
  /// Film's strip (`viseng.film`)
  pub film: Arc<super::vis_film::Film>,
  /// Run lengths' timing (`viseng.lengths`), where one was started
  pub lengths: Option<Arc<super::vis_lengths::LengthsView>>,
  pub circuit: Circuit,
  pub gpu: ghl::live::GpuState,
  /// the races that were due, or asked for, and not held
  pub not_held: u64,
}

impl SesData {
  /// The seconds since the session began.
  pub fn into(&self) -> f64 {
    (self.now - self.log.began).max(0.0)
  }
  /// The session's second of an app's time.
  pub fn second(&self, at: f64) -> f64 {
    at - self.log.began
  }
  /// The point of now: the newest.
  pub fn now_point(&self) -> Option<&SesPoint> {
    self.log.points.back()
  }
  /// The rate the session measured at `t`.
  pub fn rate_at(&self, t: f64) -> Option<f64> {
    self.log.at(t).map(|p| p.rate)
  }
  /// The rate before a race, and four readings after it (where they have been read: the
  /// drawings' `after`).
  pub fn rates_about(&self, r: &Race) -> (Option<f64>, Option<f64>) {
    let before = self.log.at(r.at - 1e-6).map(|p| p.rate);
    let after = (self.now - r.at >= AFTER - 1e-9).then(|| self.rate_at(r.at + AFTER)).flatten();
    (before, after)
  }
  /// The longest a race's copy held up its king's stride.
  pub fn longest_copy(&self) -> Option<f64> {
    self.log.held().map(|r| r.rec.copy.as_secs_f64()).fold(None, |m, v| Some(m.map_or(v, |m: f64| m.max(v))))
  }
}
