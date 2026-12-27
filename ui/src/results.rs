//! The paper's measurements as data the program ships (ui/spec.html, Visuals: the floor and the results;
//! `data-bundle`): `data/results.json`, which `ui/tools/results.py` writes from the logs of
//! `research/logs` with the paper's own scripts, and `tests/results.rs` holds to those logs. Every
//! number a visual of the results draws is a row of a log; what was measured on this machine since is
//! kept apart from them.

use std::{collections::BTreeMap, path::PathBuf, sync::OnceLock};

use serde::{Deserialize, Serialize};

const BUNDLE: &str = include_str!("../data/results.json");

/// The bundle, read once.
pub fn results() -> &'static Results {
  static READ: OnceLock<Results> = OnceLock::new();
  READ.get_or_init(|| serde_json::from_str(BUNDLE).expect("data/results.json, as ui/tools/results.py writes it"))
}

/// The paper's measurements.
#[derive(Debug, Deserialize)]
pub struct Results {
  /// the one machine every log is from, in the paper's words
  pub machine: String,
  pub logs: BTreeMap<String, Log>,
  /// the suite against Golly 5.1 (the paper's Fig. 7), and bench-xl (Fig. 8)
  pub suite: Vec<Case>,
  pub xl: Vec<Case>,
  pub gpu: GpuCosts,
  pub forms: Forms,
  pub compile: Compile,
  pub batch: Vec<Compiled>,
  pub race: RaceLog,
  pub memo: MemoFigure,
}

/// The recursion's memo in the step of `squares.rle` that Fig. 1 (3) takes apart.
#[derive(Debug, Deserialize)]
pub struct MemoFigure {
  pub pattern: String,
  pub rule: String,
  pub generation: u64,
  /// the generations of the step
  pub step: u64,
  /// a level each: the level, and the windows of it found in the memo, made of their parts and computed at the
  /// floor
  pub asked: Vec<(u32, u64, u64, u64)>,
  pub node: MemoNode,
  pub table: MemoTable,
  pub tables: Vec<LevelRow>,
}

/// A level of the memo: the level, the tiles of the universe that are not empty and how many of them are different
/// (none past the root), the nodes, the slots and the bytes of its table.
pub type LevelRow = (u32, Option<u64>, Option<u64>, u64, u64, u64);

/// The node it takes apart: its first cell and its side, its ID and its result's; the tiles of half its side round
/// it, four a row, its own quarters in the middle.
#[derive(Debug, Deserialize)]
pub struct MemoNode {
  pub at: (i64, i64),
  pub side: u32,
  pub id: u32,
  pub ids: [u32; 16],
  pub result: u32,
}

impl MemoNode {
  /// Its quarters' IDs, the entry's key.
  pub fn key(&self) -> [u32; 4] {
    [5, 6, 9, 10].map(|i| self.ids[i])
  }
}

/// The table it shows the first slots of.
#[derive(Debug, Deserialize)]
pub struct MemoTable {
  pub level: u32,
  pub slots: u64,
  pub nodes: u64,
  pub results: u64,
  /// the nodes in their home slot, one from it, two, and three or more
  pub far: [u64; 4],
  pub bytes: u64,
  /// the slots all of them together lie from home
  pub further: u64,
  /// the first slots: a dot where one is empty, else how far its node lies from home, 3 for three or more
  pub first: String,
}

/// The race on one pattern by its run length (Fig. 6).
#[derive(Debug, Deserialize)]
pub struct RaceLog {
  pub pattern: String,
  pub rule: String,
  /// the seconds each of Golly's configurations was given
  pub golly_limit: f64,
  pub rows: Vec<RaceRow>,
}

/// A run length of it: the generations; Golly's time at its best and the configuration that had it; the
/// race's time and first finisher with the GPU, and with the CPU alone; the recursion, the CPU's tiles and
/// the GPU's tiles, each alone.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct RaceRow(pub u64, pub Option<f64>, pub String, pub (f64, First), pub (f64, First), pub f64, pub f64, pub f64);

/// A log the bundle is from: its file, the day it was measured, and what it holds.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Log {
  pub path: String,
  pub date: String,
  pub what: String,
}

/// The kinds of rule the paper tells apart, by how each is computed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
  #[serde(rename = "life-like")]
  LifeLike,
  #[serde(rename = "von Neumann")]
  VonNeumann,
  #[serde(rename = "table")]
  Table,
  #[serde(rename = "tree")]
  Tree,
}

impl Kind {
  pub const ALL: [Kind; 4] = [Kind::LifeLike, Kind::VonNeumann, Kind::Table, Kind::Tree];
  pub fn name(self) -> &'static str {
    match self {
      Kind::LifeLike => "Life-like rules",
      Kind::VonNeumann => "von Neumann's family",
      Kind::Table => "other rule tables",
      Kind::Tree => "rule trees",
    }
  }
  /// The kind of a rule.
  pub fn of(r: &ghl::Rule) -> Kind {
    match r.name().to_ascii_lowercase().as_str() {
      "hutton32" | "hutton32b" | "nobili32" | "jvn29" => Kind::VonNeumann,
      _ => match r.source() {
        ghl::rule::Source::LifeLike => Kind::LifeLike,
        ghl::rule::Source::Tree => Kind::Tree,
        _ => Kind::Table,
      },
    }
  }
}

/// Whether two names are of one rule: the same name, whatever its capitals, or the same counts of a
/// Life-like rule (`B3/S23`, `b3s23`, `Life`).
pub fn same_rule(a: &str, b: &str) -> bool {
  // (the digits a cell is born with, those it lives on with, and the neighbourhood's letter)
  let counts = |n: &str| -> Option<(Vec<char>, Vec<char>, String)> {
    let n = n.trim().to_ascii_lowercase();
    let n = if n == "life" { "b3/s23".to_string() } else { n };
    let rest = n.strip_prefix('b')?;
    let (birth, survive) = rest.split_once("/s").or_else(|| rest.split_once('s'))?;
    let tail = survive.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = |s: &str| {
      let mut v: Vec<char> = s.chars().collect();
      v.sort_unstable();
      v
    };
    let survive = &survive[..survive.len() - tail.len()];
    (birth.chars().all(|c| c.is_ascii_digit()) && matches!(tail, "" | "v" | "h")).then(|| (digits(birth), digits(survive), tail.to_string()))
  };
  a.trim().eq_ignore_ascii_case(b.trim()) || counts(a).zip(counts(b)).is_some_and(|(a, b)| a == b)
}

/// The engine that finished first.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum First {
  #[serde(rename = "recursion")]
  Recursion,
  #[serde(rename = "CPU tiles")]
  Tiles,
  #[serde(rename = "events")]
  Events,
  #[serde(rename = "GPU tiles")]
  Gpu,
}

impl First {
  pub const ALL: [First; 4] = [First::Recursion, First::Tiles, First::Events, First::Gpu];
  pub fn name(self) -> &'static str {
    match self {
      First::Recursion => "the recursion",
      First::Tiles => "CPU tiles",
      First::Events => "events",
      First::Gpu => "GPU tiles",
    }
  }
  /// An engine as the paper's figures name it: plain cells on the CPU are tiles where the rule has a
  /// gate network, and events where it has none.
  pub fn of(e: ghl::EngineKind, network: bool) -> First {
    match e {
      ghl::EngineKind::Host | ghl::EngineKind::Cycle => First::Recursion,
      ghl::EngineKind::HostCells if network => First::Tiles,
      ghl::EngineKind::HostCells => First::Events,
      _ => First::Gpu,
    }
  }
  /// Its colour's name (`--c-eng-…`).
  pub fn colour(self) -> &'static str {
    match self {
      First::Recursion => "recursion",
      First::Tiles => "tiles",
      First::Events => "events",
      First::Gpu => "gpu",
    }
  }
}

/// How GHL ran a case: the CPU alone, or with the GPU in the race.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum With {
  Cpu,
  Gpu,
}

impl With {
  pub const ALL: [With; 2] = [With::Cpu, With::Gpu];
  pub fn words(self) -> &'static str {
    match self {
      With::Cpu => "with the CPU alone",
      With::Gpu => "with the GPU in the race",
    }
  }
}

/// A run of GHL's: its time in seconds, who finished first, and whether its final state was compared
/// with Golly's (a state of 10^9 cells and more is not).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Run(pub f64, pub First, pub bool);

/// A pattern as it is loaded: the sides of its box, and its live cells.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Boxed(pub u64, pub u64, pub u64);

/// A case: a pattern under a rule for a run length, in both programs.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "Row")]
pub struct Case {
  /// as it is named under the folder of patterns it is from (`Life/Guns/2c5-gun.rle`, `soup:512:2`)
  pub name: String,
  /// its file under `research/`, a commit of Golly's, or a file in a zip of the Rule Table Repository;
  /// none for a soup
  pub file: String,
  pub rule: String,
  pub kind: Kind,
  pub gens: u64,
  /// Golly's time at its best and the configuration that had it; none where Golly did not finish
  pub golly: Option<f64>,
  pub config: String,
  pub cpu: Option<Run>,
  pub gpu: Option<Run>,
  pub boxed: Option<Boxed>,
}

/// A case as the bundle keeps it, a line each.
#[derive(Deserialize)]
#[serde(untagged)]
enum Row {
  Boxed(String, String, String, Kind, u64, Option<f64>, String, Option<Run>, Option<Run>, Boxed),
  Plain(String, String, String, Kind, u64, Option<f64>, String, Option<Run>, Option<Run>),
}

impl From<Row> for Case {
  fn from(r: Row) -> Case {
    let (r, boxed) = match r {
      Row::Boxed(a, b, c, d, e, f, g, h, i, j) => ((a, b, c, d, e, f, g, h, i), Some(j)),
      Row::Plain(a, b, c, d, e, f, g, h, i) => ((a, b, c, d, e, f, g, h, i), None),
    };
    let (name, file, rule, kind, gens, golly, config, cpu, gpu) = r;
    Case { name, file, rule, kind, gens, golly, config, cpu, gpu, boxed }
  }
}

impl Case {
  pub fn run(&self, with: With) -> Option<Run> {
    match with {
      With::Cpu => self.cpu,
      With::Gpu => self.gpu,
    }
  }
  /// How many times faster than Golly GHL ran it.
  pub fn ratio(&self, with: With) -> Option<f64> {
    Some(self.golly? / self.run(with)?.0)
  }
  /// The cell-updates of the case, as the paper counts them: the cells of the pattern's box as it is
  /// loaded, times the generations run.
  pub fn updates(&self) -> Option<f64> {
    self.boxed.map(|b| b.0 as f64 * b.1 as f64 * self.gens as f64)
  }
  /// GHL's cell-updates a second on it.
  pub fn rate(&self, with: With) -> Option<f64> {
    Some(self.updates()? / self.run(with)?.0)
  }
  /// The pattern's own name: its file's without the folders and the ending.
  pub fn short(&self) -> &str {
    if self.file.is_empty() {
      return &self.name;
    }
    let f = self.name.rsplit('/').next().unwrap_or(&self.name);
    f.rsplit_once('.').map_or(f, |(stem, _)| stem)
  }
  /// Whether two are of one pattern under one rule for one run length: the suite and bench-xl share
  /// some.
  pub fn same(&self, o: &Case) -> bool {
    self.name == o.name && self.file == o.file && self.rule == o.rule && self.gens == o.gens
  }
  /// The soup it is, where it is one: its side, and its seed.
  pub fn soup(&self) -> Option<(usize, u32)> {
    let (side, seed) = self.name.strip_prefix("soup:")?.split_once(':')?;
    Some((side.parse().ok()?, seed.parse().ok()?))
  }
  /// Its file, where the library's folders have it.
  pub fn found(&self) -> Option<PathBuf> {
    if self.file.is_empty() {
      return None;
    }
    // (a file of another commit of Golly's, or of a zip, is not the library's of the same name)
    if self.file.starts_with("golly@") || self.file.starts_with("ruletablerepository/") {
      return None;
    }
    let names = [self.name.clone(), format!("{}.gz", self.name)];
    names.iter().map(|n| crate::patterns::library_path(n)).find(|p| p.is_absolute() && p.exists())
  }
}

/// A case by its place: the suite's first, then bench-xl's.
pub fn case(id: usize) -> Option<&'static Case> {
  let r = results();
  r.suite.get(id).or_else(|| r.xl.get(id.checked_sub(r.suite.len())?))
}

/// The place of bench-xl's case `k` among all ([`case`]).
pub fn xl_id(k: usize) -> usize {
  results().suite.len() + k
}

/// The cases of a pattern under a rule, whatever their run lengths: `file` its place under
/// `research/`, or the name of a soup of the harness's.
pub fn cases_of(file: &str, rule: &str) -> Vec<usize> {
  let r = results();
  let all = r.suite.iter().chain(&r.xl).enumerate();
  let of = |c: &Case| if c.file.is_empty() { c.name == file } else { c.file.trim_end_matches(".gz").eq_ignore_ascii_case(file.trim_end_matches(".gz")) };
  all.filter(|(_, c)| of(c) && same_rule(&c.rule, rule)).map(|(k, _)| k).collect()
}

/// Whether two places are of one case.
pub fn same_case(a: usize, b: usize) -> bool {
  a == b || case(a).zip(case(b)).is_some_and(|(a, b)| a.same(b))
}

/// How a set of cases came out in one of GHL's two ways: the cases both programs finished, those GHL was
/// faster on and ten times faster on, and the median of how many times.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
  pub n: usize,
  pub faster: usize,
  pub tenfold: usize,
  pub median: f64,
}

pub fn outcome(cases: &[Case], with: With) -> Outcome {
  let mut x: Vec<f64> = cases.iter().filter_map(|c| c.ratio(with)).collect();
  x.sort_by(f64::total_cmp);
  Outcome { n: x.len(), faster: x.iter().filter(|&&v| v > 1.0).count(), tenfold: x.iter().filter(|&&v| v >= 10.0).count(), median: median(&x) }
}

/// The middle of sorted values: of an even number, the mean of the two in the middle, as the paper
/// takes it.
pub fn median(sorted: &[f64]) -> f64 {
  let n = sorted.len();
  match n {
    0 => 0.0,
    _ if n % 2 == 1 => sorted[n / 2],
    _ => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
  }
}

/// What the GPU costs (Fig. 5).
#[derive(Debug, Deserialize)]
pub struct GpuCosts {
  /// microseconds
  pub latency: Latency,
  /// by the rule: the time of a generation at each side of the grid
  pub series: BTreeMap<String, Series>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Latency {
  pub dispatch: f64,
  pub pass: f64,
  pub submit: f64,
  pub readback: f64,
}

/// A soup's time on the GPU: the grid's side, microseconds a generation, cell-updates a second.
pub type SoupTime = (f64, f64, f64);

/// A rule's soups on the GPU alone.
#[derive(Debug, Deserialize)]
pub struct Series {
  /// the active tile: its width in words of 32 cells, its height, and the generations a dispatch
  pub tile: [u32; 3],
  pub plain: Vec<SoupTime>,
  pub tiles: Vec<SoupTime>,
}

/// The rule as a table and as a network (Fig. 2, below).
#[derive(Debug, Deserialize)]
pub struct Forms {
  pub rule: String,
  pub gates: u32,
  /// the bytes of the whole table
  pub table: u64,
  pub gpu: Platform,
  pub cpu: Platform,
}

/// A run of a lookup table: which (`table`, `smaller table`), on what, the bytes of it in use, and
/// cell-updates a second.
pub type TableRun = (String, String, u64, f64);

/// One platform's rates.
#[derive(Debug, Deserialize)]
pub struct Platform {
  pub marks: Vec<TableRun>,
  /// the network's runs, which address no table
  pub network: Vec<f64>,
  /// the network one cell at a time
  #[serde(default)]
  pub scalar: Vec<f64>,
  /// its caches and their bytes
  pub caches: Vec<(String, u64)>,
}

impl Platform {
  /// The rate of a table with `bytes` of it in use, on the line between the runs measured (both scales
  /// logarithmic); at the ends, the nearest run's.
  pub fn table_rate(&self, bytes: f64) -> f64 {
    let mut p: Vec<(f64, f64)> = self.marks.iter().filter(|m| m.0 == "table").map(|m| ((m.2 as f64).ln(), m.3.ln())).collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    // (runs at one place: their mean)
    let mut at: Vec<(f64, f64, f64)> = Vec::new();
    for (x, y) in p {
      match at.last_mut().filter(|l| (l.0 - x).abs() < 1e-9) {
        Some(l) => (l.1, l.2) = (l.1 + y, l.2 + 1.0),
        None => at.push((x, y, 1.0)),
      }
    }
    let at: Vec<(f64, f64)> = at.into_iter().map(|(x, y, n)| (x, y / n)).collect();
    let x = bytes.max(1.0).ln();
    let (Some(first), Some(last)) = (at.first(), at.last()) else { return 0.0 };
    let y = match at.windows(2).find(|w| (w[0].0..=w[1].0).contains(&x)) {
      Some(w) => w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0),
      None if x < first.0 => first.1,
      None => last.1,
    };
    y.exp()
  }
}

/// A table on its way to a network (Fig. 3).
#[derive(Debug, Deserialize)]
pub struct Compile {
  pub rules: BTreeMap<String, Stages>,
  pub run: Optimised,
}

/// What the compiler reports of a rule of von Neumann's family.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Stages {
  pub states: u32,
  /// the network embedded: two-input nodes, gates with its inverters, the gates its deepest output passes
  pub nodes: u32,
  pub gates: u32,
  pub depth: u32,
  /// the neighbourhoods it was compared with the table on: all of them
  pub checked: u64,
  pub transitions: u32,
  pub simplified: u32,
  /// the ways of building it, and each one's nodes
  pub built: Vec<(String, u32)>,
  /// the smallest of those as gates
  pub raw_gates: u32,
  pub raw_depth: u32,
  /// the symmetry found: a turn of this order, the states it leaves alone and those it turns, and the
  /// transitions that serve all of the turned
  pub turn: u32,
  pub symmetric: u32,
  pub oriented: u32,
  pub folded: u32,
}

/// A step of an optimisation run: its seconds, the nodes after it, and what it was (`sweep`,
/// `restructure`).
pub type RunStep = (f64, u32, String);

/// The optimisation run behind JvN29's circuit.
#[derive(Debug, Deserialize)]
pub struct Optimised {
  pub rule: String,
  pub steps: Vec<RunStep>,
  pub kept: u32,
  pub of: u32,
  pub widened: u32,
  pub to_all: u32,
  /// with inverters: (seconds, gates before, gates after, nodes)
  pub inverters: (f64, u32, u32, u32),
  /// its end: (seconds, gates, depth)
  pub end: (f64, u32, u32),
  /// the run continued from there: (seconds, nodes at its start, at its end, gates, depth)
  pub more: (f64, u32, u32, u32, u32),
}

/// A rule's table compiled and optimised by the batch.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Compiled {
  pub rule: String,
  pub states: u32,
  pub neighbourhood: String,
  pub neighbourhoods: f64,
  pub transitions: Option<u32>,
  pub after_simplification: Option<u32>,
  pub symmetries: Option<String>,
  pub built_gates: Option<u32>,
  pub built_depth: Option<u32>,
  pub best_gates: Option<u32>,
  pub best_and: Option<u32>,
  pub best_or: Option<u32>,
  pub best_xor: Option<u32>,
  pub best_not: Option<u32>,
  pub best_depth: Option<u32>,
  pub slices: Option<u32>,
  pub optimiser_seconds: Option<f64>,
  pub checked: Option<f64>,
  pub exhaustive: Option<bool>,
  pub status: String,
}

/// The universes of the suite as small pictures (`visres.universes`): each pattern as it is loaded, made
/// by the library itself (`tests/results.rs`, `the_universes_are_drawn_again`) and kept as one picture,
/// one under another.
pub struct Universes {
  pub of: Vec<Pictured>,
  /// RGBA, `w` across
  pub w: u32,
  pub rgba: Vec<u8>,
}

/// A universe pictured: its file or its soup, and where its picture lies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pictured {
  /// the pattern as the suite names it, and its file
  pub name: String,
  pub file: String,
  /// the first of the suite's cases of it
  pub case: usize,
  /// the box of its cells as it is loaded, and those that live
  pub boxed: Boxed,
  /// the cells across and down that are pictured, at one end of it, where the whole of it would be a line
  /// (a machine with the tape it reads)
  pub part: Option<(u64, u64)>,
  /// its picture: the row it begins at, and its size; and the cells a side of one of its pixels
  pub y: u32,
  pub w: u32,
  pub h: u32,
  pub per: u32,
}

const PICTURED: &str = include_str!("../data/universes.json");
const PICTURES: &[u8] = include_bytes!("../data/universes.png");

/// The largest side of a universe's picture, in pixels.
pub const PICTURE: u32 = 384;

pub fn universes() -> &'static Universes {
  static READ: OnceLock<Universes> = OnceLock::new();
  READ.get_or_init(|| {
    let of: Vec<Pictured> = serde_json::from_str(PICTURED).expect("data/universes.json, as tests/results.rs writes it");
    let (w, rgba) = read_png(PICTURES).expect("data/universes.png, as tests/results.rs writes it");
    Universes { of, w, rgba }
  })
}

/// What the paper's figures show of runs that take the engines a while, made by them once
/// (`tests/results.rs`, `the_papers_runs_are_made_again`): `squares.rle` at the run lengths of Fig. 6, and
/// the strips stepped in every generation of the two runs of Fig. 4.
pub struct PaperRuns {
  pub film: Vec<Filmed>,
  /// the film's pictures one under another, RGBA, `film_w` across
  pub film_w: u32,
  pub film_rgba: Vec<u8>,
  pub strips: Vec<StripRun>,
}

/// The universe at a run length: its live cells, the cells its picture covers, the cells a side of one of
/// the picture's pixels, and where the picture lies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filmed {
  pub generation: u64,
  pub population: u64,
  pub cells: (i64, i64, u64, u64),
  pub per: u64,
  pub y: u32,
  pub w: u32,
  pub h: u32,
}

/// A run on the CPU's tiles, a generation at a time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StripRun {
  pub name: String,
  pub rule: String,
  /// the tiles held at its end, each of sixteen strips
  pub held: u32,
  /// every generation's strips stepped, those of them that changed, and the tiles stepped
  #[serde(skip)]
  pub of: Vec<[u16; 3]>,
}

const RUNS: &str = include_str!("../data/runs.json");
const FILM: &[u8] = include_bytes!("../data/film.png");
const STRIPS: &[u8] = include_bytes!("../data/strips.png");

pub fn paper_runs() -> &'static PaperRuns {
  static READ: OnceLock<PaperRuns> = OnceLock::new();
  READ.get_or_init(|| {
    let (film, mut strips): (Vec<Filmed>, Vec<StripRun>) = serde_json::from_str(RUNS).expect("data/runs.json, as tests/results.rs writes it");
    let (film_w, film_rgba) = read_png(FILM).expect("data/film.png, as tests/results.rs writes it");
    let (_, px) = read_png(STRIPS).expect("data/strips.png, as tests/results.rs writes it");
    let each = px.len() / strips.len().max(1);
    for (s, b) in strips.iter_mut().zip(px.chunks_exact(each)) {
      s.of = unpacked(b);
    }
    PaperRuns { film, film_w, film_rgba, strips }
  })
}

/// Counts packed for a picture's compression: each column apart, a value by how far it is from the one
/// before (the sign last), the low bytes and then the high.
pub fn packed(v: &[[u16; 3]]) -> Vec<u8> {
  let mut out = Vec::with_capacity(v.len() * 6);
  for k in 0..3 {
    let mut was = 0u16;
    let steps: Vec<u16> = v
      .iter()
      .map(|r| {
        let d = r[k].wrapping_sub(std::mem::replace(&mut was, r[k])) as i16;
        ((d << 1) ^ (d >> 15)) as u16
      })
      .collect();
    out.extend(steps.iter().map(|d| *d as u8));
    out.extend(steps.iter().map(|d| (d >> 8) as u8));
  }
  out
}

/// [`packed`] undone.
pub fn unpacked(b: &[u8]) -> Vec<[u16; 3]> {
  let n = b.len() / 6;
  let mut out = vec![[0u16; 3]; n];
  for k in 0..3 {
    let (lo, hi) = b[2 * k * n..2 * (k + 1) * n].split_at(n);
    let mut v = 0u16;
    for (i, (&l, &h)) in lo.iter().zip(hi).enumerate() {
      let d = u16::from_le_bytes([l, h]);
      v = v.wrapping_add((d >> 1) ^ (d & 1).wrapping_neg());
      out[i][k] = v;
    }
  }
  out
}

/// An RGBA picture's width and its pixels.
pub fn read_png(bytes: &[u8]) -> Result<(u32, Vec<u8>), String> {
  let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().map_err(|e| e.to_string())?;
  let mut px = vec![0; r.output_buffer_size().ok_or("too large a picture")?];
  let i = r.next_frame(&mut px).map_err(|e| e.to_string())?;
  if i.color_type != png::ColorType::Rgba || i.bit_depth != png::BitDepth::Eight {
    return Err(format!("{:?} of {:?}", i.color_type, i.bit_depth));
  }
  px.truncate(i.buffer_size());
  Ok((i.width, px))
}

/// The suite's patterns, each once, in the order of its cases: the place of the first case of each.
pub fn suite_patterns() -> Vec<usize> {
  let s = &results().suite;
  (0..s.len()).filter(|&k| !s[..k].iter().any(|c| c.name == s[k].name && c.file == s[k].file)).collect()
}

/// A random soup as the harness of the paper makes it (`soup:<side>:<seed>` of `vs_golly.py`): two
/// states at a density of one half, from a xorshift of 32 bits.
pub fn harness_soup(side: usize, seed: u32) -> ghl::Grid {
  let mut s = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
  if s == 0 {
    s = 1;
  }
  let mut cells = Vec::with_capacity(side * side);
  for _ in 0..side * side {
    s ^= s << 13;
    s ^= s >> 17;
    s ^= s << 5;
    cells.push((s & 0x10000 != 0) as u8);
  }
  ghl::Grid { w: side, h: side, cells }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_bundle_is_read_whole_and_says_where_each_part_is_from() {
    let r = results();
    assert_eq!((r.suite.len(), r.xl.len()), (56, 471));
    assert!(r.machine.contains("i5-6600K") && r.machine.contains("RTX 5060 Ti"));
    // (the memo's part is of the figure that takes a step of it apart: what it counts is in no log)
    for l in r.logs.values() {
      let from = l.path.starts_with("research/logs/") || l.path == "research/figures/ghl_overview.svg";
      assert!(from && l.date.starts_with("2026-") && !l.what.is_empty(), "{l:?}");
    }
    assert!(r.xl.iter().all(|c| c.boxed.is_some()) && r.suite.iter().all(|c| c.boxed.is_none()));
    assert_eq!(case(0), r.suite.first());
    assert_eq!(case(xl_id(3)), r.xl.get(3));
    assert_eq!(case(56 + 471), None);
  }

  #[test]
  fn a_rule_is_the_same_by_any_of_its_names() {
    for (a, b) in [("B3/S23", "b3s23"), ("Life", "B3/S23"), ("B36/S23", "B63/S32"), ("JvN29", "jvn29"), ("B2/S34H", "b2/s43h")] {
      assert!(same_rule(a, b) && same_rule(b, a), "{a}, {b}");
    }
    for (a, b) in [("B3/S23", "B3/S2"), ("B3/S23V", "B3/S23"), ("Hutton32", "Hutton32b"), ("Banks-I", "Banks-II"), ("BBM", "b"), ("Byl-Loop", "Life")] {
      assert!(!same_rule(a, b) && !same_rule(b, a), "{a}, {b}");
    }
  }

  #[test]
  fn a_patterns_cases_are_those_of_its_file_under_its_rule() {
    let of = |f: &str, r: &str| cases_of(f, r).into_iter().filter_map(case).map(|c| (c.short(), c.gens)).collect::<Vec<_>>();
    let sq = of("hutton32-computer/misc/squares.rle", "Hutton32");
    assert!(sq.contains(&("squares", 4096)) && sq.contains(&("squares", 65536)), "{sq:?}");
    assert!(of("hutton32-computer/misc/squares.rle", "Hutton32b").is_empty());
    assert!(!of("soup:256:1", "Life").is_empty());
    assert!(of("patterns/nothing.rle", "B3/S23").is_empty());
    let r = Kind::of(&ghl::Rule::named("JvN29").unwrap());
    assert_eq!((r, Kind::of(&ghl::Rule::named("B36/S23").unwrap())), (Kind::VonNeumann, Kind::LifeLike));
  }

  #[test]
  fn a_tables_rate_lies_on_the_line_between_the_runs_measured() {
    let p = Platform {
      marks: vec![("table".into(), "a".into(), 1000, 100.0), ("smaller table".into(), "b".into(), 10, 7.0), ("table".into(), "c".into(), 100_000, 1.0)],
      network: vec![],
      scalar: vec![],
      caches: vec![],
    };
    assert!((p.table_rate(1000.0) - 100.0).abs() < 1e-6 && (p.table_rate(10_000.0) - 10.0).abs() < 1e-6);
    assert!((p.table_rate(1.0) - 100.0).abs() < 1e-6 && (p.table_rate(1e9) - 1.0).abs() < 1e-6, "past the ends, the nearest run's");
  }

  #[test]
  fn the_harnesses_soup_begins_as_the_harness_writes_it() {
    // (the first bits of soup:256:1, worked out by hand from vs_golly.py's xorshift)
    let g = harness_soup(8, 1);
    let mut s: u32 = 2_654_435_762;
    let mut want = Vec::new();
    for _ in 0..64 {
      s ^= s << 13;
      s ^= s >> 17;
      s ^= s << 5;
      want.push((s >> 16 & 1) as u8);
    }
    assert_eq!(g.cells, want);
  }
}
