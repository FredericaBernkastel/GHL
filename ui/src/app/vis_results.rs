//! The floor and the results (ui/spec.html): the paper's measurements as the program ships them
//! (`crate::results`), and what is measured here set among them: this run as a point that moves
//! (`visres.here`), its pattern timed on a copy as the benchmark timed it (`visres.again`), a
//! generation's time on the GPU (`viseng.cost`), and the rates the engines were calibrated with
//! (`visres.floor`). A case of the logs is a thing like a tile or a gate: picked in one of these
//! visuals it is picked in all of them, and its pattern can be opened (`visres.case`).

use std::{
  path::{Path, PathBuf},
  sync::{Arc, Mutex},
};

use ghl::{live::GpuState, EngineKind};
use serde::{Deserialize, Serialize};

use super::{values::group, visuals::Fetch, App, Doc, Message, PaletteRow, Refusal, Start};
use crate::{
  layout::PanelId,
  results::{self, case, cases_of, same_rule, First, Kind, With},
  vis::VisId,
  work::{Job, Stamp},
};

/// The generations the benchmark runs a pattern for (most of bench-xl's cases, and of the suite's).
pub const BENCH_GENERATIONS: u64 = 65_536;
/// As the benchmark times a run (`ghl/examples/run.rs`): the median of the runs that add up to a
/// second, five at the most.
const RUNS_ADD_UP: f64 = 1.0;
const RUNS_MOST: usize = 5;
/// A run cut off: after as long as bench-xl gave either program.
pub const RUN_MOST: f64 = 30.0;
/// The generations the GPU's kernels are made ready with, untimed.
const WARM: u64 = 256;
/// The timings made here that are kept, the oldest dropped first.
pub const MEASURED_KEPT: usize = 256;
/// The finder's row and the console's lamp of the timing: its item, which is no visual's.
pub const AGAIN: &str = "visres.again";

/// A pattern timed on this machine as the benchmark times it, kept with the settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measured {
  /// the day it was timed
  pub date: String,
  /// the pattern's name, and its file's place under `research/` (or the name of a soup of the
  /// harness's) where it has one there
  pub name: String,
  pub file: Option<String>,
  pub rule: String,
  pub kind: Kind,
  pub gens: u64,
  /// the box of its cells as it was loaded
  pub boxed: (u64, u64),
  /// with the CPU alone, and with the GPU in the race: the seconds, and the engine that finished first
  pub cpu: Option<(f64, First)>,
  pub gpu: Option<(f64, First)>,
  /// the universe on screen ran beside it
  #[serde(default)]
  pub beside: bool,
}

impl Measured {
  pub fn run(&self, with: With) -> Option<(f64, First)> {
    match with {
      With::Cpu => self.cpu,
      With::Gpu => self.gpu,
    }
  }
  /// Its cell-updates, counted as a case's are.
  pub fn updates(&self) -> f64 {
    self.boxed.0 as f64 * self.boxed.1 as f64 * self.gens as f64
  }
  /// The case of bench-xl it is, of the same pattern under the same rule for as long a run.
  pub fn case(&self) -> Option<usize> {
    let suite = results::results().suite.len();
    let of = self.file.as_deref().map(|f| cases_of(f, &self.rule)).unwrap_or_default();
    of.into_iter().filter(|&k| k >= suite).find(|&k| case(k).is_some_and(|c| c.gens == self.gens))
  }
  /// The same pattern under the same rule for as long.
  fn same(&self, o: &Measured) -> bool {
    self.name == o.name && self.file == o.file && self.gens == o.gens && same_rule(&self.rule, &o.rule)
  }
}

/// A timing's place under `research/`, by which the logs name a pattern's file: none for a file from
/// elsewhere.
pub fn library_name(path: &Path) -> Option<String> {
  let rel = path.strip_prefix(crate::files::repo().join("research")).ok()?;
  Some(rel.to_string_lossy().replace('\\', "/"))
}

/// A document's name in the logs: its file's place there, or the harness's soup.
fn logged_name(d: &Doc) -> Option<String> {
  match (&d.start, &d.path) {
    (Start::Bench(side, seed), _) => Some(format!("soup:{side}:{seed}")),
    (Start::Cells(_), _) => None,
    (_, Some(p)) => library_name(p),
    _ => None,
  }
}

/// Where a timing stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
  /// the pattern being read, and a universe made of it
  Reading,
  /// the GPU's kernels being made ready
  Warming,
  Timing,
  Done,
  /// stopped by a person: what was timed whole is kept
  Stopped,
  Failed,
}

/// A timing as the visuals draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct AgainView {
  pub what: Measured,
  pub phase: Phase,
  /// the way being timed, its run (from 1), and the seconds the run has had, to a tenth
  pub current: Option<(With, usize, f64)>,
  /// why a way has no time, or the whole failed
  pub why: [Option<String>; 2],
  pub failed: Option<String>,
}

struct Board {
  what: Measured,
  phase: Phase,
  current: Option<(With, usize, Stamp)>,
  why: [Option<String>; 2],
  failed: Option<String>,
  /// what ends the run being timed, and whether it was ended for its length
  interrupt: Option<ghl::Interrupt>,
  cut: bool,
}

/// A timing in flight or over.
pub struct Again {
  board: Arc<Mutex<Board>>,
  job: Job<()>,
  /// its times are among those kept
  kept: bool,
}

/// What a timing is made of.
pub struct AgainOf {
  pub what: Measured,
  pub start: Start,
  pub rule: ghl::Rule,
  pub config: ghl::Config,
  pub gpu: Option<ghl::GpuContext>,
  pub rule_dirs: Vec<PathBuf>,
}

impl Again {
  pub fn start(of: AgainOf) -> Again {
    let board = Arc::new(Mutex::new(Board { what: of.what.clone(), phase: Phase::Reading, current: None, why: [None, None], failed: None, interrupt: None, cut: false }));
    let b = board.clone();
    let job = Job::spawn("timing as the benchmark", move |p| time(&b, p, of));
    Again { board, job, kept: false }
  }

  pub fn view(&self) -> AgainView {
    let b = self.board.lock().expect("lock poisoned");
    AgainView {
      what: b.what.clone(),
      phase: b.phase,
      current: b.current.map(|(w, k, at)| (w, k, (at.elapsed().as_secs_f64() * 10.0).floor() / 10.0)),
      why: b.why.clone(),
      failed: b.failed.clone(),
    }
  }

  pub fn over(&self) -> bool {
    matches!(self.board.lock().expect("lock poisoned").phase, Phase::Done | Phase::Stopped | Phase::Failed)
  }

  /// End it now: the run being timed is given up, and what was timed whole is kept.
  pub fn stop(&self) {
    self.job.progress.stop();
    if let Some(i) = &self.board.lock().expect("lock poisoned").interrupt {
      i.raise();
    }
  }

  /// A run longer than the benchmark gave one is cut off; and whether the universe on screen runs
  /// beside the timing is noted.
  fn watch(&self, running: bool) {
    let mut b = self.board.lock().expect("lock poisoned");
    if running && b.current.is_some() {
      b.what.beside = true;
    }
    if b.current.is_some_and(|c| c.2.elapsed().as_secs_f64() > RUN_MOST) && !b.cut {
      b.cut = true;
      if let Some(i) = &b.interrupt {
        i.raise();
      }
    }
  }
}

impl Drop for Again {
  fn drop(&mut self) {
    self.stop();
  }
}

/// The timing: each way in turn, each run on a universe of its own, its making not timed.
fn time(board: &Mutex<Board>, p: &crate::work::Progress, of: AgainOf) {
  let set = |f: &dyn Fn(&mut Board)| f(&mut board.lock().expect("lock poisoned"));
  let pattern = match of.start.pattern(of.rule.states(), &of.rule_dirs, p) {
    Ok(q) => q,
    Err(why) => return set(&|b| (b.phase, b.failed) = (Phase::Failed, Some(why.clone()))),
  };
  let make = |with: With| -> Result<ghl::Universe, String> {
    let u = match (with, &of.gpu) {
      (With::Cpu, _) => ghl::Universe::new(of.rule.clone(), of.config.clone()),
      (With::Gpu, Some(ctx)) => ghl::Universe::with_gpu(of.rule.clone(), ghl::Config { engines: ghl::Engines::Gpu, ..of.config.clone() }, ctx.clone()),
      (With::Gpu, None) => return Err("there is no GPU for the engines here".into()),
    };
    let mut u = u.map_err(|e| e.to_string())?;
    u.load(&pattern, (0, 0)).map_err(|e| e.to_string())?;
    Ok(u)
  };
  for (i, with) in With::ALL.into_iter().enumerate() {
    let one = || -> Result<Option<(f64, First)>, String> {
      if with == With::Gpu {
        // (as the benchmark does: the shader compiler is no part of a run's time)
        set(&|b| b.phase = Phase::Warming);
        make(with)?.step(WARM);
      }
      set(&|b| b.phase = Phase::Timing);
      let (mut times, mut first) = (Vec::new(), First::Recursion);
      while times.len() < RUNS_MOST && times.iter().sum::<f64>() < RUNS_ADD_UP {
        let mut u = make(with)?;
        if p.stopped() {
          return Ok(None);
        }
        let run = times.len() + 1;
        set(&|b| (b.current, b.interrupt) = (Some((with, run, Stamp::now())), Some(u.interrupt())));
        let at = Stamp::now();
        let rep = u.step(of.what.gens);
        let took = at.elapsed().as_secs_f64();
        set(&|b| (b.current, b.interrupt) = (None, None));
        if board.lock().expect("lock poisoned").cut {
          set(&|b| b.cut = false);
          return Err(format!("cut off after {RUN_MOST:.0} s, as the benchmark cuts a run off"));
        }
        if p.stopped() {
          return Ok(None);
        }
        if rep.edge || rep.end || rep.generations < of.what.gens {
          return Err(format!("it stopped at generation {}", group(rep.generations)));
        }
        first = First::of(u.holder(), of.rule.network().is_some());
        times.push(took);
      }
      times.sort_by(f64::total_cmp);
      Ok(Some((results::median(&times), first)))
    };
    match one() {
      Ok(Some(t)) => set(&|b| match with {
        With::Cpu => b.what.cpu = Some(t),
        With::Gpu => b.what.gpu = Some(t),
      }),
      Ok(None) => return set(&|b| b.phase = Phase::Stopped),
      Err(why) => set(&|b| b.why[i] = Some(why.clone())),
    }
    if p.stopped() {
      return set(&|b| b.phase = Phase::Stopped);
    }
  }
  set(&|b| b.phase = Phase::Done);
}

// ---- what the visuals of the logs are handed ------------------------------------------------------------

/// What the program knows of the rule open, for the visual of its compilation.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleNow {
  pub name: String,
  pub kind: Kind,
  pub states: u32,
  /// the cells of its neighbourhood, the cell itself among them
  pub cells: usize,
  /// its network as it runs: gates, and the gates its deepest output passes
  pub network: Option<(usize, u32)>,
}

/// What stands beside the paper's logs in the visuals drawn from them: nothing here moves with the run.
#[derive(Clone, Debug, PartialEq)]
pub struct LogData {
  /// the pattern open, and the cases of it under its rule
  pub name: String,
  pub cases: Vec<usize>,
  /// what was timed here, each with its case of bench-xl
  pub measured: Vec<(Measured, Option<usize>)>,
  pub again: Option<AgainView>,
  pub rule: RuleNow,
}

/// This run as a point among the cases (`visres.here`): the generations it has run since its cells were
/// set, the time of the universe's strides they took, and the cell-updates they stand for, counted as a
/// case's are.
#[derive(Clone, Debug, PartialEq)]
pub struct Here {
  pub generation: u64,
  pub gens: u64,
  pub seconds: f64,
  /// the box of its cells as the run began
  pub boxed: (u64, u64),
  pub first: First,
  /// where the point was before, the oldest first
  pub track: Vec<Was>,
}

/// Where this run was at an earlier moment of it: the generations it had run, the seconds of its strides,
/// and its cell-updates a second to there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Was {
  pub gens: u64,
  pub seconds: f64,
  pub rate: f64,
}

impl Here {
  pub fn updates(&self) -> f64 {
    self.boxed.0 as f64 * self.boxed.1 as f64 * self.gens as f64
  }
  /// Its cell-updates a second, where it has run and anything lived.
  pub fn rate(&self) -> Option<f64> {
    (self.seconds > 0.0 && self.updates() > 0.0).then(|| self.updates() / self.seconds)
  }
}

/// What the plot of bench-xl's rates draws beside the logs.
#[derive(Clone, Debug, PartialEq)]
pub struct HereData {
  pub logs: Arc<LogData>,
  pub here: Here,
}

/// The points of the run's way kept for the plot, evenly along the logarithm of its time.
const TRACK_MOST: usize = 256;

/// The run's way through the plot from its points: at each, the time its strides had taken and the
/// cell-updates a second to there, `cells` those of its box and `origin` the generation it began at.
pub fn track(points: &[super::vis_eng::RunPoint], cells: f64, origin: u64) -> Vec<Was> {
  let was = |p: &super::vis_eng::RunPoint| {
    let gens = p.generation - origin;
    Was { gens, seconds: p.ran, rate: cells * gens as f64 / p.ran }
  };
  let all: Vec<Was> = points.iter().filter(|p| p.ran > 0.0 && p.generation > origin).map(was).filter(|p| p.rate > 0.0 && p.rate.is_finite()).collect();
  let (Some(a), Some(b)) = (all.first(), all.last()) else { return Vec::new() };
  let wide = (b.seconds / a.seconds).ln().max(1e-9);
  let at = |t: f64| ((t / a.seconds).ln() / wide * (TRACK_MOST - 1) as f64) as usize;
  let mut out: Vec<Was> = Vec::new();
  let mut last = usize::MAX;
  for &p in &all {
    let k = at(p.seconds);
    match out.last_mut().filter(|_| k == last) {
      Some(o) => *o = p,
      None => out.push(p),
    }
    last = k;
  }
  out
}

/// The GPU's last epoch as a point on the paper's curves (`viseng.cost`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EpochCost {
  pub generation: u64,
  /// why there is none: who holds the state, or that no epoch was run
  pub why: Option<String>,
  /// the grid's cells across and down, the generations a dispatch (0: the plain kernel), the epoch's
  /// generations and its seconds
  pub w: u64,
  pub h: u64,
  pub k: u32,
  pub gens: u64,
  pub took: f64,
  pub kernel: String,
  /// the rule: its name, its bit-planes, and its gates where it has a network
  pub rule: String,
  pub planes: u32,
  pub gates: Option<usize>,
  /// the epochs before it of this universe, the oldest first
  pub before: Vec<EpochWas>,
}

/// An epoch the GPU ran earlier: the generation it ended at, its grid's side, its seconds a generation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpochWas {
  pub generation: u64,
  pub side: f64,
  pub each: f64,
}

/// The epochs before the last kept for the visual.
pub const EPOCHS_KEPT: usize = 256;

impl EpochCost {
  /// The side of a square grid of as many cells.
  pub fn side(&self) -> f64 {
    (self.w as f64 * self.h as f64).sqrt()
  }
  /// Its seconds a generation.
  pub fn each(&self) -> Option<f64> {
    (self.gens > 0 && self.took > 0.0).then(|| self.took / self.gens as f64)
  }
}

/// The epoch the GPU ran last, read on the session's thread.
pub fn epoch_cost(u: &ghl::Universe, before: &[EpochWas]) -> EpochCost {
  let (rule, holder) = (u.rule(), u.holder());
  let mut e = EpochCost {
    generation: u.generation(),
    rule: rule.name().to_string(),
    planes: rule.planes(),
    gates: rule.network().map(|n| n.gates().len()),
    before: before.to_vec(),
    ..Default::default()
  };
  if !holder.on_gpu() {
    e.why = Some(format!("the {} holds the state: the GPU steps nothing now", super::vis_eng::holder_words(holder)));
    return e;
  }
  match u.gpu_epoch() {
    Some(g) => (e.w, e.h, e.k, e.gens, e.took, e.kernel) = (g.w, g.h, g.k, g.generations, g.took.as_secs_f64(), g.kernel),
    None => {
      e.why = Some(match holder {
        EngineKind::GpuMemo | EngineKind::GpuMemoHost => "the GPU's memo holds the state: it steps nodes of the recursion, and no grid".into(),
        _ => "the GPU has run no epoch on its grid yet".into(),
      })
    }
  }
  e
}

/// The rates the engines are scheduled with, and the floor that follows from them (`visres.floor`); and this
/// machine's own, where the engines run with the shipped ones.
#[derive(Clone, Debug, PartialEq)]
pub struct RatesNow {
  pub generation: u64,
  pub rule: String,
  pub cal: Arc<ghl::inspect::Calibration>,
  pub floor: Vec<ghl::sched::FloorRow>,
  pub here: OwnRates,
}

/// This machine's own rates for a rule, measured beside the universe (`ghl::gpu::measure`).
#[derive(Clone, Debug, PartialEq)]
pub enum OwnRates {
  /// not measured, and why
  Not(String),
  /// not yet, and once what they will be
  Once(&'static str),
  Measuring,
  Measured {
    cal: Arc<ghl::inspect::Calibration>,
    floor: Vec<ghl::sched::FloorRow>,
    date: String,
  },
}

impl RatesNow {
  /// With this machine's own rates in the engines' place, where they were measured.
  pub fn own(&self) -> Option<RatesNow> {
    let OwnRates::Measured { cal, floor, .. } = &self.here else { return None };
    Some(RatesNow { cal: cal.clone(), floor: floor.clone(), ..self.clone() })
  }
}

/// The rule rates are measured for: its name and where it is from.
type RatesOf = (String, crate::patterns::RuleAt);
type Measurer = crate::work::Aside<(RatesOf, ghl::Rule, ghl::Config, ghl::GpuContext), (RatesOf, Result<ghl::inspect::Calibration, String>)>;

/// How long the GPU has had nothing to step before it is measured (seconds).
const RATES_REST: f64 = 0.5;

/// This machine's rates as they are measured: once a rule for as long as the program runs, on a thread of its own,
/// while the GPU steps nothing (its epochs would count as the measurement's time).
#[derive(Default)]
pub struct RatesHere {
  /// the engines' rates as the session gave them last, and what reading them took it
  engines: Option<(Arc<dyn std::any::Any + Send + Sync>, f64)>,
  thread: Option<Measurer>,
  /// what is being measured, and whether the GPU stepped a universe since it began
  asked: Option<(RatesOf, bool)>,
  taken: Option<Arc<(RatesOf, Result<ghl::inspect::Calibration, String>)>>,
  kept: Vec<(RatesOf, OwnRates)>,
  /// since when the GPU has had nothing to step
  rest: Option<f64>,
}

impl App {
  /// Whether the visuals of the logs are open whose data are made here, and their data made anew where
  /// they changed.
  pub(super) fn results_visuals(&mut self) {
    // what a timing came to is kept with the settings, once it is over
    let running = self.session.status().running;
    if let Some(a) = &mut self.visuals.again {
      a.watch(running);
      if a.over() && !a.kept {
        a.kept = true;
        let v = a.view();
        self.measured(v);
      }
    }
    self.rates_here();
    let wants = |f: Fetch| self.visuals.fetching.contains(&f);
    let (logs, here) = (wants(Fetch::Logs), wants(Fetch::Here));
    if !logs && !here {
      return;
    }
    let data = self.log_data();
    let st = self.session.status();
    if logs {
      self.hand(Fetch::Logs, data.clone(), st.generation);
    }
    if here {
      let due = self.visuals.got.get(&Fetch::Here).is_none_or(|g| {
        let same = g.data.downcast_ref::<HereData>().is_some_and(|h| Arc::ptr_eq(&h.logs, &data));
        !same || self.now - g.at >= self.asked_every(Fetch::Here).as_secs_f64() - 1e-9 || self.now < g.at
      });
      if due {
        let h = HereData { logs: data, here: self.here(&st) };
        let g = h.here.generation;
        let same = self.visuals.got.get(&Fetch::Here).and_then(|g| g.data.downcast_ref::<HereData>()).is_some_and(|o| *o == h);
        if !same {
          self.hand(Fetch::Here, Arc::new(h), g);
        }
      }
    }
  }

  /// The engines' rates as the session read them: [`App::rates_here`] sets this machine's own beside them.
  pub(super) fn engines_rates(&mut self, data: Arc<dyn std::any::Any + Send + Sync>, took: f64) {
    self.visuals.rates.engines = Some((data, took));
  }

  /// Whether Why the floor waits for the GPU to have rested a while: frames keep coming until it has.
  pub(super) fn rates_waiting(&self) -> bool {
    self.visuals.fetching.contains(&Fetch::Rates) && self.visuals.rates.rest.is_some_and(|t| self.now - t < RATES_REST + 0.1)
  }

  /// Why the floor's data: the engines' rates with this machine's own, which are measured while it is open.
  fn rates_here(&mut self) {
    let of = (self.doc.rule.name().to_string(), self.doc.rule_at.clone());
    let st = self.session.status();
    let on_gpu = |k: EngineKind| !matches!(k, EngineKind::Host | EngineKind::HostCells);
    let steps = (st.running || st.pending_steps > 0) && (on_gpu(st.holder) || st.engine.is_some_and(on_gpu));
    let races = st.background.iter().any(|a| matches!(a, ghl::Activity::Racing { challengers, .. } if challengers.iter().any(|&k| on_gpu(k))));
    let date = self.hooks.today.as_ref().map(|t| t()).unwrap_or_default();
    let r = &mut self.visuals.rates;
    r.rest = if steps || races { None } else { r.rest.or(Some(self.now)) };
    if let Some(a) = &mut r.asked {
      a.1 |= steps || races;
    }
    if let Some(d) = r.thread.as_ref().and_then(|t| t.latest()).filter(|d| r.taken.as_ref().is_none_or(|t| !Arc::ptr_eq(t, d))) {
      let spoiled = r.asked.take().is_some_and(|a| a.1);
      match &d.1 {
        // (measured again, once the GPU rests)
        Ok(_) if spoiled => {}
        Ok(c) => r.kept.push((d.0.clone(), OwnRates::Measured { cal: Arc::new(c.clone()), floor: c.floor_table(), date })),
        Err(why) => r.kept.push((d.0.clone(), OwnRates::Not(why.clone()))),
      }
      r.taken = Some(d);
    }
    if !self.visuals.fetching.contains(&Fetch::Rates) {
      return;
    }
    let Some((engines, took)) = r.engines.clone().and_then(|(d, t)| d.downcast::<RatesNow>().ok().map(|d| (d, t))) else { return };
    let not = |t: &str| OwnRates::Not(t.to_string());
    let here = if let Some((_, k)) = r.kept.iter().find(|k| k.0 == of) {
      k.clone()
    } else if engines.cal.rates.measured {
      not("the engines run with them")
    } else if r.asked.as_ref().is_some_and(|a| a.0 == of) {
      OwnRates::Measuring
    } else {
      match &st.gpu {
        GpuState::None => not("the universe runs on the processor alone"),
        GpuState::Failed(why) => OwnRates::Not(format!("the GPU's engines are not there: {why}")),
        GpuState::Compiling => OwnRates::Once("the GPU's kernels are compiled"),
        GpuState::Ready { .. } if r.asked.is_some() || r.rest.is_none_or(|t| self.now - t < RATES_REST) => OwnRates::Once("the GPU has nothing to step"),
        GpuState::Ready { .. } => match self.hooks.gpu.as_ref().and_then(|h| h()) {
          None => not("the program has no GPU of its own to measure"),
          Some(ctx) => {
            let wake = self.visuals.wake.clone();
            let t = r.thread.get_or_insert_with(|| {
              crate::work::Aside::new("visuals: this machine's rates", wake, |(of, rule, config, ctx): (RatesOf, ghl::Rule, ghl::Config, ghl::GpuContext)| {
                let c = ghl::gpu::measure(&ctx, &rule, &config).map_err(|e| e.to_string());
                (of, c)
              })
            });
            t.give((of.clone(), self.doc.rule.clone(), self.engines.clone(), ctx));
            r.asked = Some((of, false));
            OwnRates::Measuring
          }
        },
      }
    };
    let next = RatesNow { here, ..(*engines).clone() };
    if self.visuals.got.get(&Fetch::Rates).and_then(|g| g.data.downcast_ref::<RatesNow>()) != Some(&next) {
      let g = next.generation;
      self.hand(Fetch::Rates, Arc::new(next), g);
      if let Some(g) = self.visuals.got.get_mut(&Fetch::Rates) {
        g.took = took;
      }
      self.chrome_dirty = true;
    }
  }

  /// Data made on this thread handed to their visuals: new where they are of another allocation.
  fn hand(&mut self, f: Fetch, data: Arc<dyn std::any::Any + Send + Sync>, generation: u64) {
    if self.visuals.got.get(&f).is_some_and(|g| Arc::ptr_eq(&g.data, &data)) {
      return;
    }
    let before = self.visuals.got.remove(&f).map(|g| g.data);
    self.visuals.got.insert(f, super::visuals::Got { data, before, generation, at: self.now, took: 0.0, derived: None, aside: None, rhythm: None, stale: 0.0 });
  }

  /// What the logs' visuals are drawn from: made where a part of it is another than before, else the very same, so
  /// that nothing is drawn again. The pattern's cases (it is looked for in the library, and among five hundred), and
  /// what is counted of its rule, are worked out once a universe: at every tick they took an eighth of a frame.
  fn log_data(&mut self) -> Arc<LogData> {
    let again = self.visuals.again.as_ref().map(|a| a.view()).filter(|v| !matches!(v.phase, Phase::Done));
    let kept = self.visuals.logs.as_ref().filter(|_| self.visuals.logs_of == self.epoch);
    if let Some(d) = kept.filter(|d| d.again == again && d.measured.iter().map(|m| &m.0).eq(&self.settings.measured)) {
      return d.clone();
    }
    let (name, cases, rule) = match kept {
      Some(d) => (d.name.clone(), d.cases.clone(), d.rule.clone()),
      None => {
        let r = &self.doc.rule;
        let cases = logged_name(&self.doc).map(|n| cases_of(&n, r.name())).unwrap_or_default();
        let network = r.network().map(|n| (n.gates().len(), super::visuals::net_info(r, n).depth()));
        (self.doc.name.clone(), cases, RuleNow { name: r.name().to_string(), kind: Kind::of(r), states: r.states(), cells: r.neighbourhood().fields().len(), network })
      }
    };
    let measured = self.settings.measured.iter().map(|m| (m.clone(), m.case())).collect();
    let d = Arc::new(LogData { name, cases, measured, again, rule });
    (self.visuals.logs, self.visuals.logs_of) = (Some(d.clone()), self.epoch);
    d
  }

  /// This run as a point among the cases.
  fn here(&self, st: &ghl::live::Status) -> Here {
    let points = &self.visuals.run.points;
    let last = points.last();
    let (generation, seconds) = last.map_or((st.generation, 0.0), |p| (p.generation, p.ran));
    let boxed = self.doc.size;
    let first = First::of(last.map_or(st.holder, |p| p.holder), self.doc.rule.network().is_some());
    let cells = boxed.0 as f64 * boxed.1 as f64;
    Here { generation, gens: generation.saturating_sub(st.origin), seconds, boxed, first, track: track(points, cells, st.origin) }
  }

  // ---- timing as the benchmark does -----------------------------------------------------------------

  /// F B: the pattern's run of 65,536 generations timed on a copy, with the CPU alone and with the GPU
  /// in the race, as the benchmark times one; or, with such a timing in flight, stopped.
  pub(super) fn time_as_benchmark(&mut self) -> bool {
    self.chrome_dirty = true;
    if let Some(a) = self.visuals.again.as_ref().filter(|a| !a.over()) {
      a.stop();
      self.message = Some(Message::Note("The timing is stopped; a way of running it that was timed whole is kept.".into()));
      return true;
    }
    if self.doc.size.0 == 0 {
      self.refuse(Refusal::Empty { asked: "Not timed".into() });
      return false;
    }
    let d = &self.doc;
    let logged = logged_name(d);
    let what = Measured {
      date: self.hooks.today.as_ref().map(|t| t()).unwrap_or_default(),
      name: d.name.clone(),
      file: logged,
      rule: d.rule.name().to_string(),
      kind: Kind::of(&d.rule),
      gens: BENCH_GENERATIONS,
      boxed: d.size,
      cpu: None,
      gpu: None,
      beside: false,
    };
    // (the engines as the program was given them, with nothing a person holds: a memo beside the
    // session's has half of what that may hold)
    let config = ghl::Config { host_memory_limit: self.engines.host_memory_limit / 2, ..Default::default() };
    let gpu = self.hooks.gpu.as_ref().and_then(|h| h());
    self.visuals.again = Some(Again::start(AgainOf { what, start: d.start.clone(), rule: d.rule.clone(), config, gpu, rule_dirs: self.settings.rule_folders.clone() }));
    // where it is drawn, where neither plot is open
    if ![VisId::XlRate, VisId::XlRatio].iter().any(|&v| self.vis_on(v)) {
      self.open_panel(PanelId::Vis(VisId::XlRate));
    }
    true
  }

  /// A timing over: its times kept with the settings in place of an older timing of the same run, and
  /// said.
  fn measured(&mut self, v: AgainView) {
    self.chrome_dirty = true;
    let m = v.what;
    if let Some(why) = v.failed {
      self.refuse(Refusal::Unavailable { asked: format!("Not timed: {}", m.name), why, next: "Open the pattern again (Ctrl+R)".into() });
      return;
    }
    let time = |t: Option<(f64, First)>, why: &Option<String>| match (t, why) {
      (Some((s, _)), _) => crate::compose::vis::race::time_words(s),
      (None, Some(w)) => format!("no time ({w})"),
      (None, None) => "no time".into(),
    };
    if v.phase == Phase::Done {
      self.message = Some(Message::Note(format!(
        "{} for {} generations: {} with the CPU alone, {} with the GPU in the race.",
        m.name,
        group(m.gens),
        time(m.cpu, &v.why[0]),
        time(m.gpu, &v.why[1])
      )));
    }
    if m.cpu.is_none() && m.gpu.is_none() {
      return;
    }
    let kept = &mut self.settings.measured;
    kept.retain(|o| !o.same(&m));
    kept.push(m);
    let over = kept.len().saturating_sub(MEASURED_KEPT);
    kept.drain(..over);
  }

  /// Whether a timing is in flight: its lamp is lit.
  pub fn timing_as_benchmark(&self) -> bool {
    self.visuals.again.as_ref().is_some_and(|a| !a.over())
  }

  // ---- a case of the logs ----------------------------------------------------------------------------

  /// A case of the paper's logs opened: its pattern under its rule, from the library's folders; a soup of
  /// the harness's, made again. One whose file is not there says which.
  pub fn open_case(&mut self, id: usize) -> bool {
    self.chrome_dirty = true;
    let Some(c) = case(id) else { return false };
    self.marks.picks.case = Some(id);
    let ran = format!("a case of the paper's: {} generations under {}", group(c.gens), c.rule);
    if let Some((side, seed)) = c.soup() {
      let rule = match crate::patterns::find_rule(&c.rule, None, &self.settings.rule_folders) {
        Ok(r) => r,
        Err(r) => {
          self.refuse(r);
          return false;
        }
      };
      let made = self.made(c.name.clone(), results::harness_soup(side, seed), rule, None, Start::Bench(side, seed));
      if made {
        self.message = Some(Message::Note(format!("{}, a soup of {side} × {side} cells: {ran}.", c.name)));
      }
      return made;
    }
    match c.found() {
      Some(p) => {
        self.start_open_under(p, Some(c.rule.clone()), false, Some(format!("{}: {ran}.", c.short())));
        true
      }
      None => {
        self.refuse(Refusal::Unavailable {
          asked: format!("Not opened: {}", c.short()),
          why: format!("its file is not in the library: the paper took it from {}", c.file),
          next: "Every other case opens the same way; the universe on screen is unchanged".into(),
        });
        false
      }
    }
  }

  /// The rows of the finder of cases (F C): every case by its pattern, its rule and its run length, the
  /// words typed narrowing them; each with how many times faster it was.
  pub fn case_rows(&self, text: &str) -> Vec<PaletteRow> {
    let r = results::results();
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(|w| w.replace(',', "")).collect();
    // (the suite's cases that bench-xl has too are named once, as bench-xl's)
    let twice = |k: usize| k < r.suite.len() && r.xl.iter().any(|c| c.same(&r.suite[k]));
    let mut rows: Vec<(u32, usize)> = (0..r.suite.len() + r.xl.len())
      .filter(|&k| !twice(k))
      .filter_map(|k| {
        let c = case(k)?;
        let line = format!("{} {} {}", c.short(), c.rule, c.gens).to_lowercase();
        if !words.iter().all(|w| line.contains(w.as_str())) {
          return None;
        }
        let begins = words.first().is_none_or(|w| c.short().to_lowercase().starts_with(w.as_str()));
        Some((!begins as u32, k))
      })
      .collect();
    rows.sort_by_key(|&(s, k)| (s, case(k).map(|c| (c.short().to_lowercase(), c.gens))));
    rows
      .into_iter()
      .take(200)
      .filter_map(|(_, k)| {
        let c = case(k)?;
        let x = c.ratio(With::Gpu).or(c.ratio(With::Cpu)).map(|x| format!("{}×", crate::compose::vis::logs::ratio_words(x)));
        Some(PaletteRow {
          label: format!("{} · {} · {} generations", c.short(), c.rule, group(c.gens)),
          key: x,
          icon: "chart-scatter".into(),
          svg: None,
          action: None,
          value: Some(k.to_string()),
          enabled: Ok(()),
        })
      })
      .collect()
  }

  /// A case found by its name: picked in every plot that has it, one opened where none is.
  pub(super) fn find_case(&mut self, id: usize) -> bool {
    self.marks.picks.case = Some(id);
    let suite = id < results::results().suite.len();
    let has = |v: VisId| if suite { v == VisId::Suite } else { matches!(v, VisId::XlRatio | VisId::XlRate) };
    let open = [VisId::Suite, VisId::XlRatio, VisId::XlRate].into_iter().filter(|&v| has(v)).find(|&v| self.vis_on(v));
    let v = open.unwrap_or(if suite { VisId::Suite } else { VisId::XlRatio });
    self.open_panel(PanelId::Vis(v));
    self.focus = super::Focus::Panel(PanelId::Vis(v));
    self.chrome_dirty = true;
    true
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::app::vis_eng::RunPoint;

  fn m(name: &str, file: Option<&str>, rule: &str, gens: u64) -> Measured {
    Measured {
      date: "2026-12-23".into(),
      name: name.into(),
      file: file.map(String::from),
      rule: rule.into(),
      kind: Kind::VonNeumann,
      gens,
      boxed: (650, 423),
      cpu: Some((1.0, First::Tiles)),
      gpu: None,
      beside: false,
    }
  }

  #[test]
  fn a_timing_finds_its_case_of_bench_xl() {
    let k = m("squares.rle", Some("hutton32-computer/misc/squares.rle"), "Hutton32", 65_536).case().expect("bench-xl has it");
    let c = case(k).unwrap();
    assert_eq!((c.short(), c.gens, k >= results::results().suite.len()), ("squares", 65_536, true));
    assert_eq!(m("squares.rle", Some("hutton32-computer/misc/squares.rle"), "Hutton32", 65_537).case(), None);
    assert_eq!(m("mine.rle", None, "Hutton32", 65_536).case(), None);
  }

  #[test]
  fn the_way_of_a_run_is_thinned_evenly_and_keeps_its_ends() {
    let p = |g: u64, ran: f64| RunPoint { generation: g, work: Default::default(), holder: EngineKind::Host, plain: None, grid: None, ran, at: 0.0 };
    let points: Vec<RunPoint> = (0..4000).map(|k| p(100 + k * 10, 0.001 * k as f64)).collect();
    let t = track(&points, 1000.0, 100);
    assert!(t.len() <= TRACK_MOST && t.len() > 50, "{}", t.len());
    assert_eq!(t[t.len() - 1], Was { gens: 39_990, seconds: 3.999, rate: 1000.0 * 39_990.0 / 3.999 });
    assert!((t[0].seconds - 0.001).abs() < 1e-12 && t.windows(2).all(|w| w[1].seconds > w[0].seconds));
    assert!(track(&points[..1], 1000.0, 100).is_empty(), "nothing ran yet");
    assert!(track(&points, 0.0, 100).is_empty(), "nothing lives");
  }
}
