//! A visual as the paper printed it (`vis.paper`, F P; ui/spec.html, Visuals, in general): the same
//! drawing, from the paper's own universe at the paper's own moment, or from its logs alone. A universe
//! is made on a thread beside the run, by the same reads the live visual is made of; what the engines
//! would take minutes to come to again is shipped with the program ([`crate::results`]). Nothing of the
//! run on screen is in it, and its marks read as any visual's do; its foot says what it is of, and when
//! and on what machine that was measured. The same key brings the live one back.

use std::{collections::HashMap, sync::Arc};

use ghl::{Config, EngineKind, Pattern, Rect, Rule, Universe};

use super::{
  colours::Palettes,
  refusal::told,
  values::group,
  vis_eng::{self, CellsKept, CellsRead, RunLog, RunPoint, SelHistory},
  vis_film::{Film, FilmFrame, Raster},
  vis_lengths::{LengthsView, Phase, Timing, Who},
  vis_results::{EpochCost, Here, HereData, LogData, OwnRates, RatesNow, RuleNow},
  visuals::{self, Got, LutKept, Params},
  App, Message, Refusal,
};
use crate::{
  board::{PanelId, Shown},
  compose::vis::Icons,
  nodata::NoData,
  patterns,
  results::{paper_runs, results, First, Kind, StripRun},
  vis::{RowsTaken, ViewData, VisId, WordData},
  work::{Job, Progress},
};

type Data = Arc<dyn std::any::Any + Send + Sync>;

/// The generations of the runs of the paper's Fig. 4, and the moment its soup is enlarged at.
const RUN: u64 = 65_536;
const SOUP_AT: u64 = 4096;
/// The moment of `squares.rle` in its Fig. 1.
const SQUARES_AT: u64 = 20_480;
/// The generations over which its Fig. 2 counts the entries a tiled pattern addresses, and the empty cells
/// left round every copy.
const TILED: u64 = 64;
const GAP: usize = 4;

/// Where in the paper a visual is printed; none for one that is not in it.
pub fn figure_of(v: VisId) -> Option<&'static str> {
  Some(match v {
    VisId::Universes => "Fig. 1 (1)",
    VisId::Network => "Fig. 1 (2)",
    VisId::MemoEntry | VisId::MemoTable | VisId::Floor => "Fig. 1 (3)",
    VisId::Lanes => "Fig. 1 (4)",
    VisId::WhyFloor => "Fig. 1 (5)",
    VisId::Word => "Fig. 2, above",
    VisId::Paths => "Fig. 2 (a)",
    VisId::TableLoads => "Fig. 2 (b)",
    VisId::GateRows => "Fig. 2 (c)",
    VisId::Cost => "Fig. 2, below",
    VisId::Transitions | VisId::Compilation => "Fig. 3, above",
    VisId::WireShare => "Fig. 3, middle",
    VisId::Selection => "Fig. 4, above",
    VisId::Strips => "Fig. 4, middle",
    VisId::Events => "Fig. 4, below",
    VisId::GpuCost => "Fig. 5",
    VisId::Film => "Fig. 6, above",
    VisId::RunLengths => "Fig. 6, below",
    VisId::Suite => "Fig. 7",
    VisId::XlRatio => "Fig. 8, left",
    VisId::XlRate => "Fig. 8, right",
    _ => return None,
  })
}

/// A visual's data as the paper has them.
#[derive(Clone)]
pub struct Printed {
  pub figure: &'static str,
  /// what it is of: a pattern and its moment, or what a log timed
  pub of: String,
  /// when and on what it was measured; of a count, that it is one
  pub from: String,
  pub got: Got,
  pub also: Option<Got>,
  pub taken: Option<Arc<RowsTaken>>,
  /// the rule its cells are of
  pub rule: Option<Rule>,
}

/// How the states of a printed visual's rule are drawn: their colours, and their icons on the visuals'
/// sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct States {
  pub palette: Arc<Vec<[u8; 4]>>,
  pub icons: Option<Icons>,
}

/// What a visual's drawing is told of its being the paper's.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintDraw {
  pub figure: &'static str,
  pub of: String,
  pub from: String,
  /// its rule's states, where its cells are of another rule than the one running
  pub states: Option<States>,
  /// it is being worked out: how far, in words
  pub wait: bool,
}

/// Where a printed visual stands.
enum Print {
  Making(Job<Result<Made, NotMade>>),
  Ready(Arc<Printed>),
  /// not to be made here: the pattern it is of is not in the library
  Missing(NoData),
}

impl Prints {
  /// Whether one of them is being made: its visual says so meanwhile.
  pub(super) fn stirs(&self) -> Option<super::rest::Stir> {
    self.0.values().find_map(|p| match p {
      Print::Making(j) => super::rest::Stir::job(Some(j)),
      _ => None,
    })
  }
}

/// Why a printed visual was not made.
#[derive(Clone, Debug, PartialEq, Eq)]
enum NotMade {
  /// the paper's pattern, by its place in the library, is not there
  Missing(String),
  For(String),
}

impl From<String> for NotMade {
  fn from(why: String) -> NotMade {
    NotMade::For(why)
  }
}
impl From<&str> for NotMade {
  fn from(why: &str) -> NotMade {
    NotMade::For(why.to_string())
  }
}

/// The paper's visuals as the app keeps them: each made once.
#[derive(Default)]
pub struct Prints(HashMap<VisId, Print>);

/// The paper's mark in a panel's head, as the chrome draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintMark {
  pub panel: PanelId,
  pub figure: &'static str,
}

/// What a job hands back: a printed visual but for the time it came.
struct Made {
  of: String,
  from: String,
  generation: u64,
  data: Data,
  derived: Option<Data>,
  also: Option<(Data, Option<Data>)>,
  taken: Option<Arc<RowsTaken>>,
  rule: Option<Rule>,
}

impl Made {
  fn new(of: impl Into<String>, from: impl Into<String>, generation: u64, data: impl std::any::Any + Send + Sync) -> Made {
    Made { of: of.into(), from: from.into(), generation, data: Arc::new(data), derived: None, also: None, taken: None, rule: None }
  }
  fn rule(self, r: &Rule) -> Made {
    Made { rule: Some(r.clone()), ..self }
  }
  fn printed(self, v: VisId, now: f64) -> Printed {
    let g = self.generation;
    let got = |data: Data, derived: Option<Data>| Got { data, before: None, generation: g, at: now, took: 0.0, derived, aside: None, rhythm: None, stale: 0.0 };
    Printed {
      figure: figure_of(v).unwrap_or(""),
      of: self.of,
      from: self.from,
      got: got(self.data, self.derived),
      also: self.also.map(|(d, k)| got(d, k)),
      taken: self.taken,
      rule: self.rule,
    }
  }
}

/// What is said of numbers that are counted, not timed.
const COUNTED: &str = "a count, the same on any machine";

/// When a log was measured, and on what.
fn measured(log: &str) -> String {
  let r = results();
  format!("{} · {}", r.logs[log].date, r.machine)
}

impl App {
  /// Whether a visual is drawn as the paper printed it.
  pub fn printed(&self, v: VisId) -> bool {
    self.saver.is_none() && figure_of(v).is_some() && self.settings.board.panel(PanelId::Vis(v)).paper
  }

  /// A printed visual's data, once they are there.
  pub fn print_of(&self, v: VisId) -> Option<&Arc<Printed>> {
    match self.visuals.prints.0.get(&v) {
      Some(Print::Ready(p)) if self.printed(v) => Some(p),
      _ => None,
    }
  }

  /// What a printed visual's drawing is told.
  pub(super) fn print_draw(&self, v: VisId) -> Option<PrintDraw> {
    if !self.printed(v) {
      return None;
    }
    let figure = figure_of(v)?;
    Some(match self.visuals.prints.0.get(&v) {
      Some(Print::Ready(p)) => {
        let other = p.rule.as_ref().filter(|r| !visuals::the_same(r, &self.doc.rule));
        let icons = |r: &Rule| self.visuals.pics.as_ref().and_then(|(_, p)| p.others.iter().find(|o| o.0 == r.name()).map(|o| o.1)).filter(|i| i.any());
        PrintDraw { figure, of: p.of.clone(), from: p.from.clone(), states: other.map(|r| States { icons: icons(r), palette: Arc::new(self.settings.palettes.of(r)) }), wait: false }
      }
      _ => {
        PrintDraw { figure, of: String::new(), from: String::new(), states: None, wait: true }
      }
    })
  }

  /// Why a printed visual shows nothing: it is being made, and how far that is; or what it is made from is
  /// missing.
  pub(super) fn no_print(&self, v: VisId) -> Option<NoData> {
    match self.visuals.prints.0.get(&v) {
      Some(Print::Ready(_)) => None,
      Some(Print::Missing(why)) => Some(why.clone()),
      made => {
        let far = match made {
          Some(Print::Making(j)) => j.progress.get(),
          _ => (0, 0),
        };
        Some(NoData::making(figure_of(v)?, (far.1 > 0).then(|| (100 * far.0 / far.1) as u32)))
      }
    }
  }

  /// The rules the printed visuals on screen are of, but the one running, each once.
  pub(super) fn printed_rules(&self) -> Vec<Rule> {
    let mut v: Vec<Rule> = Vec::new();
    for id in self.open_visuals() {
      if let Some(r) = self.print_of(id).and_then(|p| p.rule.as_ref()) {
        if r.icons().is_some() && !visuals::the_same(r, &self.doc.rule) && v.iter().all(|o| o.name() != r.name()) {
          v.push(r.clone());
        }
      }
    }
    v
  }

  /// The heads' marks of the visuals drawn as the paper printed them.
  pub fn print_marks(&self) -> Vec<PrintMark> {
    let there = self.layout.there().iter().filter(|p| p.shown != Shown::Closed);
    there
      .filter_map(|p| match p.id {
        PanelId::Vis(v) if self.printed(v) => Some(PrintMark { panel: p.id, figure: figure_of(v)? }),
        _ => None,
      })
      .collect()
  }

  /// F P: the visual with the focus as the paper printed it, or live again.
  pub(super) fn paper_action(&mut self) -> bool {
    let asked = "Not shown as printed".to_string();
    match self.visual_meant() {
      Ok(v) => self.toggle_paper(v),
      Err(why) => {
        self.refuse(Refusal::Unavailable { asked, why, next: "Go to a visual that is open [frame.next] or click on one, or open one by its name [vis.find]".into() });
        false
      }
    }
  }

  /// The visual an action about one is of: the one with the focus, else the only one open.
  pub(super) fn visual_meant(&self) -> Result<VisId, String> {
    let open = self.open_visuals();
    match (self.visual_focused(), open.as_slice()) {
      (Some(v), _) => Ok(v),
      (None, [v]) => Ok(*v),
      (None, []) => Err("no visual is open".into()),
      (None, v) => Err(format!("{} visuals are open, and none has the focus", v.len())),
    }
  }

  /// A visual as the paper printed it, or live again; one the paper has no figure of is refused.
  pub fn toggle_paper(&mut self, v: VisId) -> bool {
    let asked = format!("{}: not shown as printed", v.name());
    if self.saver.is_some() {
      self.refuse(Refusal::Unavailable { asked, why: "the screensaver plays, and its visuals follow its own universes".into(), next: "Esc ends it".into() });
      return false;
    }
    let Some(figure) = figure_of(v) else {
      let with: Vec<VisId> = self.open_visuals().into_iter().filter(|&o| figure_of(o).is_some()).collect();
      self.refuse(Refusal::Unavailable {
        asked,
        why: "the paper has no figure of it".into(),
        next: match with.as_slice() {
          [] => "Those it has: the rule's visuals, the engines' and the results'".into(),
          v => format!("Of those open it has {}", super::vis_open::names(v)),
        },
      });
      return false;
    };
    let on = !self.settings.board.panel(PanelId::Vis(v)).paper;
    self.settings.board.panel_mut(PanelId::Vis(v)).paper = on;
    self.message =
      Some(Message::Note(super::About::Paper, if on { format!("{} as printed: the paper's {figure}. The same command brings the live one back [vis.paper].", v.name()) } else { format!("{} is live again.", v.name()) }));
    // (its pattern may have come into the library since)
    if matches!(self.visuals.prints.0.get(&v), Some(Print::Missing(_))) {
      self.visuals.prints.0.remove(&v);
    }
    // (what plays, plays from its beginning)
    if let (true, Some(Print::Ready(p))) = (on, self.visuals.prints.0.get_mut(&v)) {
      let mut again = Printed::clone(p);
      again.got.at = self.now;
      *p = Arc::new(again);
    }
    // (at once: its own fetch ends, or begins again)
    self.feed_visuals();
    self.print_visuals();
    self.chrome_dirty = true;
    true
  }

  /// The printed visuals on screen: those not made yet begun, those done taken.
  pub(super) fn print_visuals(&mut self) {
    let want: Vec<VisId> = self.open_visuals().into_iter().filter(|&v| self.printed(v)).collect();
    let wake = self.visuals.wake.clone();
    for v in want {
      let colours = &self.settings.palettes;
      let now = self.now;
      let slot = self.visuals.prints.0.entry(v).or_insert_with(|| match at_once(v) {
        Some(m) => Print::Ready(Arc::new(m.printed(v, now))),
        None => Print::Making(Job::spawn(&wake, format!("{} as printed", v.name()), {
          let colours = colours.clone();
          move |p| make(v, &colours, p)
        })),
      });
      let Print::Making(j) = slot else { continue };
      match j.poll() {
        Some(Ok(m)) => {
          *slot = Print::Ready(Arc::new(m.printed(v, now)));
          self.chrome_dirty = true;
        }
        Some(Err(NotMade::Missing(file))) => *slot = Print::Missing(NoData::pattern_missing(&file)),
        Some(Err(NotMade::For(why))) => self.not_printed(v, why),
        None if j.lost() => self.not_printed(v, "working it out was cut short".into()),
        None => {}
      }
    }
    // (their rules' icons on the sheet, before they are drawn)
    self.vis_pics();
  }

  /// The colours of the rules are others: a printed visual with a picture in the old ones is made again.
  pub(super) fn prints_recoloured(&mut self) {
    if self.visuals.prints.0.remove(&VisId::Events).is_some() {
      self.print_visuals();
    }
  }

  /// A printed visual that could not be made: why, and the live one again.
  fn not_printed(&mut self, v: VisId, why: String) {
    self.visuals.prints.0.remove(&v);
    self.settings.board.panel_mut(PanelId::Vis(v)).paper = false;
    self.refuse(Refusal::Unavailable { asked: format!("{}: not shown as printed", v.name()), why, next: "The live visual is there".into() });
    self.feed_visuals();
    self.chrome_dirty = true;
  }
}

// ---- what is there at once: the logs --------------------------------------------------------------------

/// The logs' data with nothing of this machine beside them.
fn logs_alone(rule: &str) -> LogData {
  let r = Rule::named(rule).expect("a rule of the library");
  let network = r.network().map(|n| (n.gates().len(), visuals::net_info(&r, n).depth()));
  LogData {
    name: String::new(),
    cases: Vec::new(),
    measured: Vec::new(),
    again: None,
    rule: RuleNow { name: r.name().to_string(), kind: Kind::of(&r), states: r.states(), cells: r.neighbourhood().fields().len(), network },
  }
}

fn at_once(v: VisId) -> Option<Made> {
  let log = |of: &str, log: &str, data: LogData| Made::new(of, measured(log), 0, data);
  Some(match v {
    VisId::Suite => log("the suite against Golly 5.1", "suite", logs_alone("B3/S23")),
    VisId::XlRatio => log("bench-xl against Golly 5.1", "xl", logs_alone("B3/S23")),
    VisId::XlRate => {
      let here = Here { generation: 0, gens: 0, seconds: 0.0, boxed: (0, 0), first: First::Recursion, track: Vec::new() };
      Made::new("bench-xl", measured("xl"), 0, HereData { logs: Arc::new(logs_alone("B3/S23")), here })
    }
    VisId::Universes => Made::new("the suite's universes, as they are loaded", COUNTED, 0, logs_alone("B3/S23")),
    VisId::Compilation => log("JvN29's table on its way to a network", "run", logs_alone(&results().compile.run.rule)),
    VisId::GpuCost => {
      let e = EpochCost { why: Some(NoData::no_epoch()), rule: "Hutton32".into(), planes: 5, ..Default::default() };
      Made::new("random soups stepped on the GPU alone", measured("gpu"), 0, e)
    }
    VisId::Cost => {
      let f = &results().forms;
      let r = Rule::named(&f.rule).expect("the rule of the forms' log");
      let d = crate::vis::LutData { states: r.states(), lut_bytes: f.table, why: Some(NoData::none_in_view()), ..Default::default() };
      Made::new(format!("{} as a table and as a network", f.rule), measured("forms_gpu"), 0, d)
    }
    VisId::Strips => {
      let runs: Vec<Arc<StripRun>> = paper_runs().strips.iter().map(|s| Arc::new(s.clone())).collect();
      Made::new(format!("soup:256:1 under Life and squares.rle under Hutton32, {} generations", group(RUN)), COUNTED, RUN, StripsPrinted { runs })
    }
    VisId::Film | VisId::RunLengths => {
      let r = &results().race;
      let s = race_session();
      let last = r.rows.last().map_or(0, |r| r.0);
      Made::new(format!("{} at {} run lengths, to {} generations", r.pattern, r.rows.len(), group(last)), measured("race"), last, s)
    }
    _ => return None,
  })
}

/// The two runs of Fig. 4 as Strips draws them.
#[derive(Clone, Debug)]
pub struct StripsPrinted {
  pub runs: Vec<Arc<StripRun>>,
}

/// When a raster of the paper's was kept, on the session's clock: none of them is new.
const LONG_AGO: f64 = -1e9;

/// The race on `squares.rle` by its run length as the session's visuals have one: a raster and the race's
/// time at each length, and each engine's time alone.
fn race_session() -> super::vis_race::SesData {
  let r = &results().race;
  let runs = paper_runs();
  let engine = |f: First| match f {
    First::Recursion => EngineKind::Host,
    First::Tiles | First::Events => EngineKind::HostCells,
    First::Gpu => EngineKind::GpuSharedTile,
  };
  let k_of = |g: u64| g.trailing_zeros();
  let frames = runs
    .film
    .iter()
    .zip(&r.rows)
    .map(|(f, row)| {
      let across = runs.film_w as usize * 4;
      let given = (0..f.h as usize).flat_map(|y| runs.film_rgba[(f.y as usize + y) * across..][..f.w as usize * 4].as_chunks::<4>().0).map(|&[r, g, b, _]| [r, g, b]).collect();
      let (x, y, w, h) = f.cells;
      let raster = Raster { rect: Rect::new(x, y, w, h), level: f.per.trailing_zeros(), w: f.w as usize, h: f.h as usize, given, ..Default::default() };
      FilmFrame {
        k: k_of(f.generation),
        generation: f.generation,
        at: LONG_AGO,
        seconds: row.3 .0,
        stride: (f.generation, row.3 .0),
        engine: engine(row.3 .1),
        population: f.population,
        raster: Arc::new(raster),
      }
    })
    .collect();
  let mut done = Vec::new();
  for (row, f) in r.rows.iter().zip(&runs.film) {
    for (who, t) in [(Who::Recursion, row.5), (Who::Cells, row.6), (Who::Gpu, row.7), (Who::Race, row.3 .0)] {
      done.push(Timing { k: k_of(row.0), who, took: Ok(t), population: f.population as u128 });
    }
  }
  let lengths =
    LengthsView { lengths: r.rows.iter().map(|r| k_of(r.0)).collect(), done, current: None, copy: None, phase: Phase::Done, spent: 0.0, left: None, why: None, limit: 0.0 };
  super::vis_race::SesData {
    now: 0.0,
    log: Arc::default(),
    film: Arc::new(Film { frames }),
    lengths: Some(Arc::new(lengths)),
    circuit: super::scene::Circuit { engines: Vec::new(), held: None, holder: EngineKind::Host },
    gpu: ghl::live::GpuState::None,
    not_held: 0,
  }
}

// ---- what is made on a thread: the universes -----------------------------------------------------------

fn make(v: VisId, colours: &Palettes, p: &Progress) -> Result<Made, NotMade> {
  match v {
    VisId::Word | VisId::Paths | VisId::GateRows | VisId::TableLoads => counters_word(v),
    VisId::Network => squares_word(p),
    VisId::WireShare => every_neighbourhood(p),
    VisId::Transitions => jvn29_table(),
    VisId::Selection => soups_tile(p),
    VisId::Events => turmite(colours, p),
    VisId::Lanes => workgroup(p),
    VisId::MemoEntry | VisId::MemoTable | VisId::Floor => squares_memo(v, p),
    VisId::WhyFloor => floor(),
    _ => Err("the paper has no figure of it".into()),
  }
}

/// A pattern of the library, by its place in it, under its own rule.
fn pattern(name: &str) -> Result<(Pattern, Rule), NotMade> {
  let path = patterns::library_path(name);
  let o = patterns::open_under(&path, None, &patterns::known_folders().1, &Progress::default()).map_err(|r| match r {
    Refusal::Unreadable { .. } => NotMade::Missing(name.to_string()),
    r => NotMade::For(r.sentence()),
  })?;
  Ok((o.pattern, o.rule))
}

/// The same as a grid with no empty row or column at its sides, and where in the pattern it begins.
fn trimmed(p: Pattern) -> Result<(ghl::Grid, (i64, i64)), NotMade> {
  let Pattern::Cells(g) = p else { return Err("a pattern of the paper's is no grid of cells".into()) };
  let live: Vec<(usize, usize)> = (0..g.h).flat_map(|y| (0..g.w).map(move |x| (x, y))).filter(|&(x, y)| g.cells[y * g.w + x] != 0).collect();
  let span = |f: &dyn Fn(&(usize, usize)) -> usize| live.iter().map(f).min().zip(live.iter().map(f).max());
  let (Some((x0, x1)), Some((y0, y1))) = (span(&|c| c.0), span(&|c| c.1)) else { return Err("a pattern of the paper's is empty".into()) };
  let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
  Ok((ghl::Grid { w, h, cells: (y0..=y1).flat_map(|y| g.cells[y * g.w + x0..=y * g.w + x1].to_vec()).collect() }, (x0 as i64, y0 as i64)))
}

fn universe(rule: &Rule, p: &Pattern, at: (i64, i64)) -> Result<Universe, NotMade> {
  let mut u = Universe::new(rule.clone(), Config::cpu()).map_err(told)?;
  u.load(p, at).map_err(told)?;
  Ok(u)
}

/// The same stepped by plain cells alone, from its first generation.
fn plain_cells(rule: &Rule, p: &Pattern) -> Result<Universe, NotMade> {
  let mut u = universe(rule, p, (0, 0))?;
  u.hold(Some(EngineKind::HostCells)).map_err(|e| e.to_string())?;
  Ok(u)
}

fn named(rule: &str) -> Result<Rule, NotMade> {
  Rule::named(rule).map_err(|e| told(e).into())
}

/// A run to a generation in strides, how far it is told on the way.
fn run_to(u: &mut Universe, to: u64, p: &Progress) -> Result<(), NotMade> {
  while u.generation() < to {
    if p.stopped() {
      return Err("it was stopped".into());
    }
    u.step((to - u.generation()).min((to / 64).max(1)));
    p.set(u.generation(), to);
  }
  Ok(())
}

/// The word of Fig. 2: of `hutton32b_8bit_counter.rle` with four empty cells round it, the first of the
/// words of 32 cells with the most states.
fn counters_word(v: VisId) -> Result<Made, NotMade> {
  const FILE: &str = "presets/hutton32b_8bit_counter.rle";
  let (p, rule) = pattern(FILE)?;
  let (g, begins) = trimmed(p)?;
  let (w, h) = (g.w + 2 * GAP, g.h + 2 * GAP);
  let mut cells = vec![0u8; w * h];
  for y in 0..g.h {
    cells[(y + GAP) * w + GAP..][..g.w].copy_from_slice(&g.cells[y * g.w..][..g.w]);
  }
  let states = |x: usize, y: usize| {
    let mut s = cells[y * w + x..][..32].to_vec();
    s.sort_unstable();
    s.dedup();
    s.len()
  };
  let (y, x) =
    (0..h).flat_map(|y| (0..w - 31).step_by(32).map(move |x| (y, x))).max_by_key(|&(y, x)| (states(x, y), std::cmp::Reverse((y, x)))).ok_or("the counter has no word")?;
  let u = universe(&rule, &Pattern::Cells(g), (GAP as i64, GAP as i64))?;
  let mut d: WordData = visuals::fetch_word(&u, x as i64, y as i64, 12, &visuals::Nets::default());
  // (its cells named as those of the pattern, not of the empty cells laid round it)
  (d.x0, d.y) = (d.x0 - GAP as i64 + begins.0, d.y - GAP as i64 + begins.1);
  let mut m = Made::new("hutton32b_8bit_counter.rle, as it is loaded", COUNTED, 0, d).rule(&rule);
  if v == VisId::TableLoads {
    // the entries the pattern addresses, laid side by side without end, over 64 generations
    let mut f = visuals::Footprint::new(&rule, 0).ok_or("a table of its rule is too large to address")?;
    for _ in 0..TILED {
      f.add((0..h as i64).flat_map(|y| (0..w as i64).map(move |x| (x, y))), |x, y| cells[y.rem_euclid(h as i64) as usize * w + x.rem_euclid(w as i64) as usize]);
      let ring: Vec<u8> =
        (-1..=h as i64).flat_map(|y| (-1..=w as i64).map(move |x| (x, y))).map(|(x, y)| cells[y.rem_euclid(h as i64) as usize * w + x.rem_euclid(w as i64) as usize]).collect();
      cells = vis_eng::next_cells(&rule, &ring, w + 2, h + 2);
    }
    let mut t = f.done();
    (t.w, t.h) = (w, h * TILED as usize);
    let kept = LutKept::of(&t);
    m.also = Some((Arc::new(t), Some(Arc::new(kept))));
    m.of = format!("hutton32b_8bit_counter.rle, tiled, over {TILED} generations");
  }
  Ok(m)
}

/// The 32 cells of Fig. 1 (2): of `squares.rle` at generation 20,480, x 533 to 564 of row 320, those
/// where most cells change.
fn squares_word(p: &Progress) -> Result<Made, NotMade> {
  let (pat, rule) = pattern("misc/squares.rle")?;
  // (moved so that they are a word of the universe's own)
  const MOVED: i64 = 544 - 533;
  let mut u = universe(&rule, &pat, (MOVED, 0))?;
  run_to(&mut u, SQUARES_AT, p)?;
  let mut d = visuals::fetch_word(&u, 533 + MOVED, 320, 0, &visuals::Nets::default());
  d.x0 -= MOVED;
  Ok(Made::new(format!("squares.rle at generation {}", group(SQUARES_AT)), COUNTED, SQUARES_AT, d).rule(&rule))
}

/// Fig. 1 (3), the table of the nodes of 16 cells: its first slots and what it holds, as the figure counted them.
fn figures_table() -> super::vis_memo::TableData {
  use super::vis_memo::{point, LevelTable, TableData};
  let (m, t) = (&results().memo, &results().memo.table);
  let points = t.first.bytes().map(|c| if c == b'.' { 0 } else { point(1, 1, (c - b'0') as u32, false) }).collect();
  let levels = m.tables.iter().map(|&(level, placed, distinct, nodes, slots, bytes)| LevelTable { level, slots, nodes, bytes, placed: placed.zip(distinct) }).collect();
  TableData {
    generation: m.generation + m.step,
    level: t.level,
    slots: t.slots,
    nodes: t.nodes,
    bytes: t.bytes,
    per: 1,
    points: Arc::new(points),
    far: t.far.to_vec(),
    further: Some(t.further),
    results: t.results,
    levels,
    ..Default::default()
  }
}

/// Fig. 1 (3): `squares.rle` on the recursion, in steps of eight generations from its start as the paper took it,
/// and the step from generation 20,480: the windows it computed at the floor, and the node of 32 cells the figure
/// takes apart, by the IDs it had there (a node's ID is the number it was met at, which is the run's own).
fn squares_memo(v: VisId, p: &Progress) -> Result<Made, NotMade> {
  use super::vis_memo::{node, work, NodeAt, StepSeen};
  let m = &results().memo;
  let (of, end) = (format!("squares.rle, the step from generation {}", group(m.generation)), m.generation + m.step);
  if v == VisId::MemoTable {
    return Ok(Made::new(of, COUNTED, end, figures_table()));
  }
  let (pat, rule) = pattern("misc/squares.rle")?;
  let mut u = universe(&rule, &pat, (0, 0))?;
  u.hold(Some(EngineKind::Host)).map_err(|e| e.to_string())?;
  while u.generation() < m.generation {
    if p.stopped() {
      return Err("it was stopped".into());
    }
    u.step(m.step);
    p.set(u.generation(), m.generation);
  }
  u.record_next_step();
  u.step(m.step);
  let seen = StepSeen::recorded(&u).ok_or("the recursion does not hold the state: its step was not recorded")?;
  let made = if v == VisId::Floor {
    Made::new(of, COUNTED, end, work(seen))
  } else {
    let (n, half) = (&m.node, m.node.side as i64 / 2);
    let at = NodeAt::Cell(n.at.0 + half, n.at.1 + half);
    let mut d = node(&u, &ghl::live::View::cells(0, 0, 1, 1), m.node.side.ilog2(), at, &seen);
    if d.at != Some(n.at) || d.result.is_none() {
      return Err("the step did not ask for the node of the paper's".into());
    }
    (d.id, d.key, d.result) = (n.id, Some(n.key()), Some(n.result));
    (d.around, d.places) = (n.ids.to_vec(), Default::default());
    Made::new(of, COUNTED, end, d)
  };
  Ok(made.rule(&rule))
}

/// JvN29's network over every neighbourhood its table has: on how many of them each signal is one.
fn every_neighbourhood(p: &Progress) -> Result<Made, NotMade> {
  let rule = named("JvN29")?;
  let net = rule.network().ok_or("JvN29 has no network")?;
  let info = Arc::new(visuals::net_info(&rule, net));
  let (s, planes) = (rule.states() as usize, rule.planes() as usize);
  let at: Vec<usize> = rule.neighbourhood().fields().iter().map(|f| ghl::Pos::ALL.iter().position(|q| q == f).expect("a place")).collect();
  // the first field's states side by side in a word, every combination of the others' beside them
  let lanes: Vec<u32> = (0..planes).map(|k| (0..s).fold(0u32, |w, i| w | ((i >> k & 1) as u32) << i)).collect();
  let all = if s == 32 { u32::MAX } else { (1u32 << s) - 1 };
  let of_first = s.pow(at.len() as u32 - 2);
  let done = std::sync::atomic::AtomicU64::new(0);
  let part = |from: usize, to: usize| -> Vec<u64> {
    let mut counts = vec![0u64; info.names.len()];
    let mut words = vec![[0u32; 9]; planes];
    for (k, w) in words.iter_mut().enumerate() {
      w[at[0]] = lanes[k];
    }
    for a in from..to {
      for b in 0..of_first {
        let mut rest = a * of_first + b;
        for &f in &at[1..] {
          let v = rest % s;
          rest /= s;
          for (k, w) in words.iter_mut().enumerate() {
            w[f] = if v >> k & 1 == 1 { u32::MAX } else { 0 };
          }
        }
        for (c, t) in counts.iter_mut().zip(net.trace(&net.trace_inputs(&words))) {
          *c += (t & all).count_ones() as u64;
        }
      }
      p.set(done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, s as u64);
    }
    counts
  };
  let mut counts = vec![0u64; info.names.len()];
  for c in crate::work::in_parts(crate::work::aside_threads(), s, &part) {
    counts.iter_mut().zip(c).for_each(|(t, v)| *t += v);
  }
  let n = s.pow(at.len() as u32);
  let d = ViewData { w: n, h: 1, counts, net: Some(info), every: true, ..Default::default() };
  Ok(Made::new(format!("JvN29's network on all {} neighbourhoods", group(n as u64)), COUNTED, 0, d).rule(&rule))
}

/// JvN29's table, with no cell that takes a row of it.
fn jvn29_table() -> Result<Made, NotMade> {
  let rule = named("JvN29")?;
  let t = rule.transitions().ok_or("JvN29 has no table")?;
  let u = Universe::new(rule.clone(), Config::cpu()).map_err(told)?;
  let d = visuals::fetch_word(&u, 0, 0, 0, &visuals::Nets::default());
  let n = t.rows.len();
  let taken = RowsTaken::table_alone(&rule, t);
  let mut m = Made::new(format!("JvN29's table, {n} transitions"), COUNTED, 0, d).rule(&rule);
  m.taken = Some(Arc::new(taken));
  Ok(m)
}

/// The tile of Fig. 4 above: of the suite's soup of Life at generation 4,096, the one tile near where it
/// began that is still stepped.
fn soups_tile(p: &Progress) -> Result<Made, NotMade> {
  let rule = named("B3/S23")?;
  let soup = Pattern::Cells(crate::results::harness_soup(256, 1));
  let mut u = plain_cells(&rule, &soup)?;
  // the figure's view: six tiles by six about the soup
  let view = Rect::new(-128, -128, 512, 512);
  let before = SOUP_AT - vis_eng::SEL_KEPT as u64 + 1;
  run_to(&mut u, before, p)?;
  let busy = |u: &Universe| u.cell_tiles(view).into_iter().filter(|t| t.stepped.is_some_and(|s| s.0 & 0xFFFF != 0)).map(|t| (t.x, t.y)).collect::<Vec<_>>();
  // (which it is, is known at the end: its history is read of each that was busy there before)
  let mut hist: HashMap<(i64, i64), SelHistory> = HashMap::new();
  let data = |u: &Universe, (x, y): (i64, i64), locate: bool| {
    let q = Params { sel: Some((Rect::new(x, y, 64, 64), true)), bbox: Some(Rect::new(-64, -64, 384, 384)), sel_open: locate, ..Default::default() };
    CellsRead::ask(u, &q, &mut Default::default(), locate.then_some((None, vis_eng::Locate::Now)), view).finish()
  };
  loop {
    for t in busy(&u) {
      hist.entry(t).or_default().note(&data(&u, t, false));
    }
    if u.generation() >= SOUP_AT {
      break;
    }
    u.step(1);
  }
  let tile = *busy(&u).first().ok_or("no tile of the soup is stepped there")?;
  let d = data(&u, tile, true);
  let kept = CellsKept { run: Arc::new(RunLog::default()), sel: Arc::new(hist.remove(&tile).unwrap_or_default()), locator_at: 0.0 };
  let mut m = Made::new(format!("soup:256:1 under Life at generation {}", group(SOUP_AT)), COUNTED, SOUP_AT, d).rule(&rule);
  m.derived = Some(Arc::new(kept));
  Ok(m)
}

/// The turmite of Fig. 4 below, on the events, through its 65,536 generations.
fn turmite(colours: &Palettes, p: &Progress) -> Result<Made, NotMade> {
  const FILE: &str = "Turmites/Highway2074575.rle";
  let (pat, rule) = pattern(FILE)?;
  let mut u = plain_cells(&rule, &pat)?;
  let mut run = RunLog::default();
  let point = |u: &Universe| RunPoint { generation: u.generation(), work: u.work(), holder: u.holder(), plain: None, grid: u.events_grid().map(|g| g.w * g.h), ran: 0.0, at: 0.0 };
  run.note(point(&u));
  while u.generation() < RUN {
    if p.stopped() {
      return Err("it was stopped".into());
    }
    // (a generation at a time at first, then some hundredth of the way)
    let g = u.generation();
    u.step((g / 128).max(1).min(RUN - g));
    run.note(point(&u));
    p.set(u.generation(), RUN);
  }
  let grid = u.events_grid().ok_or("the events keep no grid of it")?;
  let d = vis_eng::events_read(&mut u, "Highway2074575.rle", grid, vis_eng::EVENTS_ROOM[1], &colours.linear(&rule));
  let mut m = Made::new(format!("Highway2074575.rle at generation {}", group(RUN)), COUNTED, RUN, d).rule(&rule);
  m.derived = Some(Arc::new(run));
  Ok(m)
}

/// The workgroup of Fig. 1 (4): of 2 × 2 Unit Life Cells, the tile where most cells change in the
/// seventeenth dispatch from generation 2,560.
fn workgroup(p: &Progress) -> Result<Made, NotMade> {
  const FILE: &str = "Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle";
  const PITCH: usize = 512;
  const FROM: u64 = 2560 + 16 * 16;
  let (pat, rule) = pattern(FILE)?;
  let Pattern::Cells(one) = pat else { return Err("the Unit Life Cell is no grid of cells".into()) };
  let mut block = ghl::Grid::new(PITCH + one.w, PITCH + one.h);
  for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
    block.blit(&one, PITCH * i, PITCH * j);
  }
  let mut u = universe(&rule, &Pattern::Cells(block), (0, 0))?;
  run_to(&mut u, FROM, p)?;
  // the figure's window: the tile's 64 × 48 cells, a lane beside it and sixteen rows above and below
  let window = Rect::new(32, 912, 128, 80);
  let mut cells = vec![0u8; (window.w * window.h) as usize];
  u.read_region(window, &mut cells);
  let d = super::vis_lanes::window_alone(&rule, FROM, window, (64, 48), 16, (25, 52), (3 * 2048 / 64, 3 * 2048 / 48), cells);
  Ok(Made::new(format!("2 × 2 Unit Life Cells, 16 generations from {}", group(FROM)), COUNTED, FROM, d).rule(&rule))
}

/// The rates measured on the paper's machine, and the floor they put.
fn floor() -> Result<Made, NotMade> {
  let rule = named("Hutton32")?;
  let u = Universe::new(rule.clone(), Config::cpu()).map_err(told)?;
  let o = u.observer();
  let d = RatesNow { generation: 0, rule: rule.name().to_string(), cal: o.calibration(), floor: o.floor_table(), here: OwnRates::Not("they are the paper's machine's".into()) };
  Ok(Made::new("the rates of the paper's machine, for Hutton32", format!("as shipped · {}", results().machine), 0, d))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::app::{AppConfig, Message};

  #[test]
  fn a_pattern_the_library_has_not_is_named_as_the_reason() {
    assert_eq!(pattern("presets/no such pattern.rle").err(), Some(NotMade::Missing("presets/no such pattern.rle".into())));
  }

  /// A pattern the library has not: the panel stays as printed and says which file is missing, its control brings
  /// the live visual, and as printed again it is looked for again.
  #[test]
  fn a_figure_whose_pattern_is_missing_says_so_in_its_panel() {
    let mut a = App::new(AppConfig { size: egui::vec2(1280.0, 800.0), engines: Config::cpu(), ..Default::default() });
    let id = PanelId::Vis(VisId::Word);
    a.settings.board.panel_mut(id).shown = Shown::Open;
    a.relayout();
    a.settings.board.panel_mut(id).paper = true;
    a.visuals.prints.0.insert(VisId::Word, Print::Making(Job::spawn(&Default::default(), "a figure", |_| Err(NotMade::Missing("Turmites/gone.rle".into())))));
    let e = a.empty_of(VisId::Word).expect("nothing to show yet");
    assert_eq!((e.why.kind(), e.why.head()), (crate::nodata::Kind::Coming, "Computing"));
    for k in 0..400 {
      a.tick(k as f64 * 0.01);
      if matches!(a.visuals.prints.0.get(&VisId::Word), Some(Print::Missing(_))) {
        break;
      }
      crate::work::rest(std::time::Duration::from_millis(5));
    }
    assert!(a.printed(VisId::Word), "as printed still");
    let e = a.empty_of(VisId::Word).expect("nothing to show");
    assert_eq!(e.why, NoData::pattern_missing("Turmites/gone.rle"));
    assert_eq!(e.key.as_deref(), Some("F P"));
    a.apply(crate::app::Command::Panel(crate::app::PanelCmd::Fill(id, e.why.fill().expect("a control"))));
    assert!(!a.printed(VisId::Word), "the live one");
    a.toggle_paper(VisId::Word);
    assert!(!matches!(a.visuals.prints.0.get(&VisId::Word), Some(Print::Missing(_))), "looked for again");
  }

  /// What cannot be worked out says why, and the live visual is there again; so does what is cut short.
  #[test]
  fn a_figure_that_cannot_be_made_says_why_and_leaves_the_live_visual() {
    type Make = fn(&Progress) -> Result<Made, NotMade>;
    let make: [(Make, &str); 2] = [
      (|_| Err("the paper's counter is not in the library".into()), "the paper's counter is not in the library"),
      (|_| panic!("a job that falls"), "working it out was cut short"),
    ];
    for (job, why) in make {
      let mut a = App::new(AppConfig { size: egui::vec2(1280.0, 800.0), engines: Config::cpu(), ..Default::default() });
      a.settings.board.panel_mut(PanelId::Vis(VisId::Word)).shown = Shown::Open;
      a.relayout();
      a.settings.board.panel_mut(PanelId::Vis(VisId::Word)).paper = true;
      assert!(a.printed(VisId::Word));
      a.visuals.prints.0.insert(VisId::Word, Print::Making(Job::spawn(&Default::default(), "a figure", job)));
      assert!(a.print_draw(VisId::Word).unwrap().wait);
      let e = a.empty_of(VisId::Word).expect("nothing to show yet");
      assert_eq!(e.why.why().map(|w| w.text()).as_deref(), Some("The paper's own universe is run again for Fig. 2, above."));
      for k in 0..400 {
        a.tick(k as f64 * 0.01);
        if !a.printed(VisId::Word) {
          break;
        }
        crate::work::rest(std::time::Duration::from_millis(5));
      }
      assert!(!a.printed(VisId::Word) && a.print_marks().is_empty());
      let Some(Message::Refusal(r)) = &a.message else { panic!("{:?}", a.message) };
      assert_eq!((r.asked().as_str(), r.stopped().as_str()), ("Word: not shown as printed", why));
    }
  }
}
