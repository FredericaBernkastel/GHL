//! The visuals of phase 4 as the app keeps them (ui/spec.html, Visuals, in general): which are
//! open, what each asks of the engine and what came back, of which generation, and what it cost.
//!
//! A visual's data are fetched on the session's thread with every frame it publishes, as an
//! overlay of the library's that draws nothing and hands its data over with the frame
//! (`ghl::live::Overlay::Custom`, `Layer::payload`): computed at the frame's generation, between
//! two strides, and timed by the session (`Layer::took`). What a fetch reads (the word under the
//! cursor, how many rows) is in parameters the fetch reads at each frame, so that moving the cursor
//! asks the session for nothing.

use std::{
  any::Any,
  collections::HashMap,
  sync::{Arc, Mutex},
};

use ghl::live::{Layer, Overlay};

use super::App;
use crate::{
  layout::{PanelId, Shown},
  vis::{LutData, NetInfo, ViewData, VisId, WordData},
};

/// What the app keeps of the run beside the word's data (`Got::derived` of [`Fetch::Word`]): the
/// network's bands as they moved, and the paths a branching kernel took, a fetched generation a
/// row (the generation, the paths, the states taken as bits), the newest last.
#[derive(Clone, Debug, Default)]
pub struct WordKept {
  pub ages: crate::compose::vis::net::Ages,
  pub paths: std::collections::VecDeque<(u64, u32, u32)>,
  /// the cache lines of a lookup table the word's 32 loads lie on, a fetched generation a row
  pub lines: std::collections::VecDeque<(u64, u32)>,
  /// the word's cells at each generation fetched, the oldest first ([`HISTORY_KEPT`] at most): what
  /// a visual drawn larger than its picture needs shows under it, newest on top. Begun again where
  /// the word moves or the run goes back
  pub cells: std::collections::VecDeque<(u64, [u8; 32])>,
  /// the word they are of: its first cell's x and its row
  pub cells_at: (i64, i64),
  /// the entries of a lookup table the word's 32 loads address and each cell's own state, a fetched
  /// generation a row, the oldest first ([`HISTORY_KEPT`] at most), begun again with `cells`
  pub loads: std::collections::VecDeque<(u64, Vec<(u64, u8)>)>,
}

/// The generations of the word's cells kept: as many rows as a visual's history holds at its
/// largest.
pub const HISTORY_KEPT: usize = 1024;

/// What the app keeps of the run beside the entries in view (`Got::derived` of [`Fetch::Lut`]):
/// the block of the table drawn (that of the state most cells in view had when it began), and
/// every entry of it the cells in view addressed since, a bit an entry.
#[derive(Clone, Debug, Default)]
pub struct LutKept {
  pub block: Option<u64>,
  pub seen: Vec<u64>,
  /// the generation last noted
  pub at: Option<u64>,
}

/// The generations of paths kept: 513, the history's width at its largest.
pub const PATHS_KEPT: usize = 513;

/// The rule's network as the visuals name it, made once a rule (by the rule's name).
pub type Nets = Arc<Mutex<Option<(String, Arc<NetInfo>)>>>;

/// A sum of times, for their mean over a run (ms).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sum {
  pub total: f64,
  pub n: u64,
}

impl Sum {
  pub fn add(&mut self, ms: f64) {
    self.total += ms;
    self.n += 1;
  }
  pub fn mean(&self) -> Option<f64> {
    (self.n > 0).then(|| self.total / self.n as f64)
  }
}

/// What a fetch cost over the run: on the session's thread with every frame, beside the run with
/// every result, and how many results came between the first and the last (its rate).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FetchCost {
  pub session: Sum,
  pub aside: Sum,
  pub results: u64,
  pub first: Option<f64>,
  pub last: f64,
}

impl FetchCost {
  /// New data a second, over the run.
  pub fn rate(&self) -> Option<f64> {
    self.first.filter(|f| self.results > 1 && self.last > *f).map(|f| (self.results - 1) as f64 / (self.last - f))
  }
}

/// What a fetch reads at each frame: set by the app, read on the session's thread.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Params {
  /// the cell whose word the word's visuals show (the cursor's, or a lock's)
  pub word: (i64, i64),
  /// no cursor names the word: the word's visuals follow the busiest word in view ([`Lively`])
  pub follow: bool,
  /// rows above and below the word, the most any open visual of the word draws
  pub up: usize,
  /// the gate picked (`visrule.gate`), a signal of the trace; none, the one picked for the rule
  pub gate: Option<usize>,
  /// the cells the visuals of the cells in view read, where something holds them (a test); none,
  /// those of the view ([`view_rect`])
  pub area: Option<ghl::Rect>,
  /// whether the universe runs: the fetches are held to `FETCH_EVERY` only while it does
  pub running: bool,
  /// the box of the live cells as the app last had it (`App::bbox`, asked off this thread a few
  /// times a second): the visuals frame the same cells as the rest of the window, and the session's
  /// thread asks nothing of the universe at every frame for it (a dense grid on the GPU answers the
  /// box from its last epoch while it is wanted, but its first ask after a while is a census)
  pub bbox: Option<ghl::Rect>,
  /// the rectangle Selection shows: the one selected, or (`true`) the tile under the cursor; none,
  /// the busiest tile plain cells hold (where Selection is open)
  pub sel: Option<(ghl::Rect, bool)>,
  /// Selection is open with no rectangle to show: it follows the busiest tile ([`TileFollow`])
  ///
  /// [`TileFollow`]: super::vis_eng::TileFollow
  pub sel_follow: bool,
  /// the cell under the cursor, where one is placed: the tile the engine's visuals ring
  pub cursor: Option<(i64, i64)>,
  /// Selection is open: the universe about the live cells is read for its locator
  pub sel_open: bool,
  /// the pixels across and down of the largest picture an open Events draws of the cells in view
  /// (none: no picture)
  pub events_room: (usize, usize),
}

/// One visual's data as they came with a frame.
#[derive(Clone)]
pub struct Got {
  pub data: Arc<dyn Any + Send + Sync>,
  /// the data before these, of the generation before, for what changed between the two
  pub before: Option<Arc<dyn Any + Send + Sync>>,
  /// the generation they are of
  pub generation: u64,
  /// the app's time they came at: what changed in them flashes from here
  pub at: f64,
  /// what fetching them took on the session's thread, in seconds
  pub took: f64,
  /// what the app keeps of the run beside them (the network's bands as they moved, `net::Ages`)
  pub derived: Option<Arc<dyn Any + Send + Sync>>,
  /// data worked out beside the run ([`Aside`]): what that took (seconds), and how often new data
  /// come (seconds between them, smoothed)
  pub aside: Option<f64>,
  pub every: Option<f64>,
}

/// The visuals as the app keeps them.
#[derive(Default)]
pub struct Visuals {
  pub params: Arc<Mutex<Params>>,
  /// each fetch's newest data
  pub got: HashMap<Fetch, Got>,
  /// the frame whose layers were read last
  pub seen: u64,
  /// what the open visuals fetch: the session was asked for these, and is asked again when this
  /// list changes
  pub fetching: Vec<Fetch>,
  /// the rule's network as the visuals name it, made once a rule on the session's thread
  pub nets: Nets,
  /// the gate shown for a rule until one is picked (`visrule.gate`), chosen at its first fetch
  pub picks: Arc<Mutex<Option<(String, usize)>>>,
  /// held still (`vis.freeze`): the data stay of the generation they had
  pub frozen: bool,
  /// the pictures made last, and for which rule
  pub pics: Option<(String, Arc<crate::compose::vis::Pics>)>,
  /// what each visual last took the frames' thread to draw, in ms, and over the run
  pub drawn: HashMap<VisId, f64>,
  pub draw_costs: HashMap<VisId, Sum>,
  /// what each fetch cost over the run
  pub fetch_costs: HashMap<Fetch, FetchCost>,
  /// the network's bands as they moved, generation by generation (`visrule.word`'s light), and
  /// the kernel's paths
  pub kept: WordKept,
  /// what every fetch is said to take, where it is held (a test's picture: not the same twice)
  pub pin: Option<f64>,
  /// the wires' shares as they moved, count by count (`visrule.share`'s light)
  pub share_ages: crate::compose::vis::net::Ages,
  /// the threads beside the run that work out the visuals of the cells in view
  pub view_aside: Option<Arc<crate::work::Aside<ViewJob, ViewData>>>,
  pub lut_aside: Option<Arc<crate::work::Aside<LutJob, LutData>>>,
  pub lanes_aside: Option<Arc<crate::work::Aside<super::vis_lanes::LanesJob, super::vis_lanes::LanesData>>>,
  /// Lanes' window in flight and what it last asked, kept as the session's overlays are made
  /// again (the view moved, the cursor did): a dispatch plays on from where it was
  pub lanes_fetch: Arc<Mutex<super::vis_lanes::LanesFetch>>,
  /// the generation of Lanes' dispatch a test's picture holds (none: as it plays)
  pub lanes_at: Option<usize>,
  /// the epochs' overlays' record, taken on the session's thread once an epoch (`vis_epoch`)
  pub epoch_fetch: Arc<Mutex<super::vis_epoch::EpochFetch>>,
  /// the record whose replay is shown, and the moment the interface first saw it (seq, seconds)
  pub epoch_seen: Option<(u64, f64)>,
  /// the dispatch a test's picture holds the replay at (`Some(None)`: the whole epoch)
  pub epoch_at: Option<Option<usize>>,
  /// what wakes the frames' thread when one of them is done
  pub wake: crate::work::Wake,
  /// what copying the cells for them took on the session's thread, with the last frame
  pub copy_took: HashMap<Fetch, f64>,
  /// the table's block and its entries addressed (`visrule.table`), and as last handed on
  pub lut_kept: LutKept,
  pub lut_shared: Option<Arc<LutKept>>,
  /// the word followed where no cursor names one, picked on the session's thread
  pub lively: Arc<Mutex<Lively>>,
  /// the run, a point a frame, kept whatever is open (`vis:run`), and as last handed to the
  /// visuals that draw it
  pub run: super::vis_eng::RunLog,
  pub run_shared: Option<Arc<super::vis_eng::RunLog>>,
  pub run_seen: u64,
  /// Selection's rectangle along the run
  pub sel_hist: super::vis_eng::SelHistory,
  /// the locator the plain cells' data carry (its address), and when it came
  pub locator_seen: (usize, f64),
  /// the session as kept whatever is open (`vis:races`, and its status twenty times a second); the
  /// newest race kept, as the session's thread reads it; the session (`App::epoch`) it is of; and
  /// when the visuals were last handed it
  pub session: super::vis_race::SesLog,
  pub race_seen: Arc<std::sync::atomic::AtomicU64>,
  pub race_frame: u64,
  pub session_begun: u64,
  pub session_at: f64,
  /// the engines' rows as the Engines panel last drew them
  pub engine_rows: Vec<super::vis_race::EngineRow>,
  /// a session handed to Holder and Races as it is, in place of this one (a test's picture of the
  /// session its drawing plays)
  pub session_pin: Option<Arc<super::vis_race::SesData>>,
  /// Film's strip: where the session's thread stands in it, and the run lengths kept
  pub film_state: Arc<Mutex<super::vis_film::FilmState>>,
  pub film: super::vis_film::Film,
  /// Run lengths' timing on a copy of the universe, in flight or over, and as it was last drawn
  pub lengths: Option<super::vis_lengths::Lengths>,
  pub lengths_view: Option<Arc<super::vis_lengths::LengthsView>>,
}

/// How long the word followed may stand still before another is picked.
pub const STILL_FOR: std::time::Duration = std::time::Duration::from_secs(1);
/// The least time between two reads of the cells in view for a pick.
pub const PICK_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

/// The word the visuals of the word follow where no cursor names one (none is placed until a
/// click on the cells or the cell cursor's keys): of the cells in view read twice, a generation or
/// more apart, the word whose cells changed most ([`busiest_word`]). It is kept while its cells
/// change, and another is picked once it has stood still for [`STILL_FOR`]; until the universe has
/// moved, the word with the most live cells. A universe where nothing in view changes keeps the
/// one it has.
#[derive(Default)]
pub struct Lively {
  /// the word followed: its leftmost cell
  pub word: Option<(i64, i64)>,
  /// when its cells last changed, and as they were then
  since: Option<crate::work::Stamp>,
  seen: Option<Vec<u8>>,
  /// the cells in view read last, of their generation: what the next read is weighed against
  base: Option<(ghl::Rect, u64, Vec<u8>)>,
  /// a read in flight, and when the last was asked
  pending: Option<(ghl::Later<Vec<u8>>, ghl::Rect)>,
  asked: Option<crate::work::Stamp>,
}

impl Lively {
  /// One frame's turn on the session's thread: a read that is in weighed against the one before,
  /// another asked where a word is wanted (read at once where the universe stands, as no frame
  /// comes to finish it); the word to follow now.
  pub fn turn(&mut self, u: &ghl::Universe, bbox: Option<ghl::Rect>, view: &ghl::live::View, running: bool) -> Option<(i64, i64)> {
    if let Some((r, rect)) = self.pending.take() {
      if r.is_ready() || !running {
        self.weigh(rect, r.generation(), r.wait());
      } else {
        self.pending = Some((r, rect));
      }
    }
    let wanted = self.since.is_none_or(|s| s.elapsed() >= STILL_FOR);
    let moved = self.base.as_ref().is_none_or(|b| b.1 != u.generation());
    if wanted && moved && self.pending.is_none() && self.asked.is_none_or(|a| a.elapsed() >= PICK_EVERY) {
      if let Some(rect) = view_rect(bbox, view) {
        let r = u.read_later(rect);
        self.asked = Some(crate::work::Stamp::now());
        if running {
          self.pending = Some((r, rect));
        } else {
          self.weigh(rect, r.generation(), r.wait());
        }
      }
    }
    self.word
  }
  /// The cells in view as a read found them, weighed against the read before.
  fn weigh(&mut self, rect: ghl::Rect, generation: u64, cells: Vec<u8>) {
    if let Some((brect, bgen, b)) = &self.base {
      if *brect == rect && *bgen != generation {
        if let Some(w) = busiest_word(rect, b, &cells) {
          if self.word != Some(w) {
            self.word = Some(w);
            self.since = Some(crate::work::Stamp::now());
            self.seen = None;
          }
        }
      }
    }
    // none picked yet (the universe has stood since): the fullest word, nearest the middle
    if self.word.is_none() {
      self.word = busiest_word(rect, &vec![0; cells.len()], &cells);
    }
    self.base = Some((rect, generation, cells));
  }
  /// The word's cells as a fetch found them: where they changed, the word is lively still.
  pub fn saw(&mut self, cells: &[u8]) {
    if self.seen.as_deref() != Some(cells) {
      if self.seen.is_some() {
        self.since = Some(crate::work::Stamp::now());
      }
      self.seen = Some(cells.to_vec());
    }
  }
}

/// Of the cells of `rect` read twice (`a`, `b`: a row after another, `rect.x` and its width on
/// the lattice of 32), the word whose cells differ most between the two: its leftmost cell; of
/// words that differ as much, the one nearest the middle; none where no cell differs.
pub fn busiest_word(rect: ghl::Rect, a: &[u8], b: &[u8]) -> Option<(i64, i64)> {
  let (w, h) = (rect.w as usize, rect.h as usize);
  if a.len() != w * h || b.len() != w * h {
    return None;
  }
  let (cx, cy) = (rect.x as f64 + rect.w as f64 / 2.0, rect.y as f64 + rect.h as f64 / 2.0);
  let mut best: Option<(usize, f64, (i64, i64))> = None;
  for y in 0..h {
    for wx in 0..w / 32 {
      let o = y * w + wx * 32;
      let n = (0..32).filter(|&i| a[o + i] != b[o + i]).count();
      if n == 0 {
        continue;
      }
      let at = (rect.x + (wx * 32) as i64, rect.y + y as i64);
      let d = (at.0 as f64 + 16.0 - cx).powi(2) + (at.1 as f64 + 0.5 - cy).powi(2);
      if best.is_none_or(|(bn, bd, _)| n > bn || (n == bn && d < bd)) {
        best = Some((n, d, at));
      }
    }
  }
  best.map(|b| b.2)
}

/// A visual as the frames' thread draws it: its panel's rectangle and step, its data, and what
/// its foot says.
#[derive(Clone)]
pub struct VisDraw {
  pub id: VisId,
  /// the panel, in points
  pub rect: egui::Rect,
  /// its step of detail, 0 its one reading to 3 maximized, or [`crate::vis::DRAWN`]: its first step
  /// drawn as the main window's drawing has it
  pub step: usize,
  pub got: Option<Got>,
  /// the data of its second part, where it has one (`Fetch::also`)
  pub also: Option<Got>,
  /// held still: the corner says so
  pub frozen: bool,
}

/// What a visual's data are fetched as: visuals of the same part share one fetch a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fetch {
  /// the word under the cursor, its rows, its next generation and its network's trace
  Word,
  /// the cells in view, every word of them through the network
  View,
  /// the entries of a lookup table the cells in view address
  Lut,
  /// the tiles plain cells hold, each one's live cells, and the selection's cells
  Cells,
  /// the cells the next generation evaluates by events, and the cells in view
  Events,
  /// a tile's window of the GPU's grid, stepped beside the run through a dispatch lane by lane
  Lanes,
  /// the session as the app keeps it: its status a tenth of a second, its races (`vis_race`); made
  /// on the frames' thread, of nothing the session's thread reads for it
  Session,
}

impl Fetch {
  /// The fetch a visual's data come from, where it is built.
  pub fn of(v: VisId) -> Option<Fetch> {
    match v {
      VisId::Word | VisId::GateRows | VisId::BitPlanes | VisId::Network | VisId::Paths => Some(Fetch::Word),
      VisId::Gate | VisId::WireShare => Some(Fetch::View),
      VisId::TableLoads => Some(Fetch::Word),
      VisId::Strips | VisId::Tiles | VisId::Selection => Some(Fetch::Cells),
      VisId::Events => Some(Fetch::Events),
      VisId::Lanes => Some(Fetch::Lanes),
      VisId::Holder | VisId::Races | VisId::Film | VisId::RunLengths => Some(Fetch::Session),
      _ => None,
    }
  }
  /// The fetch of a visual's second part, where it is about two (Table loads: the word's loads,
  /// and the entries the cells in view address).
  pub fn also(v: VisId) -> Option<Fetch> {
    match v {
      VisId::TableLoads => Some(Fetch::Lut),
      _ => None,
    }
  }
  /// The layer its data come under.
  pub fn layer(self) -> &'static str {
    match self {
      Fetch::Word => "vis:word",
      Fetch::View => "vis:view",
      Fetch::Lut => "vis:lut",
      Fetch::Cells => "vis:cells",
      Fetch::Events => "vis:events",
      Fetch::Lanes => "vis:lanes",
      Fetch::Session => "vis:session",
    }
  }
  pub fn of_layer(name: &str) -> Option<Fetch> {
    match name {
      "vis:word" => Some(Fetch::Word),
      "vis:view" => Some(Fetch::View),
      "vis:lut" => Some(Fetch::Lut),
      "vis:cells" => Some(Fetch::Cells),
      "vis:events" => Some(Fetch::Events),
      "vis:lanes" => Some(Fetch::Lanes),
      _ => None,
    }
  }
}

/// The rows above and below the word Word draws at a step, as its drawings do (`visrule.cells`:
/// 0, 1, 1, 5).
pub fn word_rows(step: usize) -> usize {
  crate::compose::vis::rule::WORD_ROWS[step.min(3)]
}

/// The rows a visual of the word asks for at a step.
fn rows_of(v: VisId, step: usize) -> usize {
  match v {
    VisId::Word => word_rows(step),
    _ => 0,
  }
}

/// A rule's network as the visuals name it: the inputs `c0`…`w4` (a neighbour's name and a plane),
/// the gates `t0`… (the drawings' names, from the rule's netlist), with the rule's states and
/// neighbourhood.
pub fn net_info(r: &ghl::Rule, net: &ghl::Network) -> NetInfo {
  let rule = r.name();
  let n_in = net.inputs().len();
  let sig = |s: ghl::rule::Signal| match s {
    ghl::rule::Signal::Input(i) => i as usize,
    ghl::rule::Signal::Gate(j) => n_in + j as usize,
    _ => usize::MAX,
  };
  let mut names: Vec<String> = net.inputs().iter().map(|(p, b)| format!("{}{b}", p.name())).collect();
  names.extend((0..net.gates().len()).map(|j| format!("t{j}")));
  let gates = net
    .gates()
    .iter()
    .map(|g| {
      let op = match g.op {
        ghl::rule::GateOp::Not => 0,
        ghl::rule::GateOp::And => 1,
        ghl::rule::GateOp::Or => 2,
        ghl::rule::GateOp::Xor => 3,
      };
      (op, sig(g.a), sig(g.b))
    })
    .collect();
  let gates: Vec<(u8, usize, usize)> = gates;
  let mut level = vec![0u32; n_in + gates.len()];
  for (j, &(_, a, b)) in gates.iter().enumerate() {
    level[n_in + j] = 1 + level.get(a).copied().unwrap_or(0).max(level.get(b).copied().unwrap_or(0));
  }
  let zero = net.trace(&vec![0; n_in]);
  let nbhd = ghl::Pos::ALL.iter().copied().filter(|p| *p != ghl::Pos::C && r.neighbourhood().fields().contains(p)).collect();
  NetInfo { rule: rule.to_string(), names, n_in, gates, level, zero, out: net.outputs().iter().map(|&s| sig(s)).collect(), states: r.states(), nbhd }
}

/// The word around `(x, y)` with `up` rows above and below, now and one generation on, as the
/// rule's network computes it: the planes of every row are read from the cells, and the network
/// is the engine's own (`Network::trace`), as it steps the universe.
pub fn fetch_word(u: &ghl::Universe, x: i64, y: i64, up: usize, nets: &Mutex<Option<(String, Arc<NetInfo>)>>) -> WordData {
  WordRead::ask(u, x, y, up).finish(nets)
}

/// The reads a word's data are made of, asked at one cut of the run and finished at a later one
/// (`Universe::read_later`, `Universe::word_later`): where the GPU holds the cells, nothing waits
/// for it. The rows shown, with a row and a column of their neighbours on every side, three words
/// wide (the words beside it as the bit-planes show them); and the word as the library takes it.
pub struct WordRead {
  region: ghl::Later<Vec<u8>>,
  lanes: ghl::Later<ghl::inspect::Word>,
  rule: ghl::Rule,
  x0: i64,
  y: i64,
  up: usize,
}

impl WordRead {
  pub fn ask(u: &ghl::Universe, x: i64, y: i64, up: usize) -> WordRead {
    let x0 = x.div_euclid(32) * 32;
    let rh = 2 * up as u64 + 3;
    WordRead { region: u.read_later(ghl::Rect::new(x0 - 32, y - up as i64 - 1, 96, rh)), lanes: u.word_later(x0, y), rule: u.rule(), x0, y, up }
  }
  /// Whether both reads are in: finishing then waits for nothing.
  pub fn ready(&self) -> bool {
    self.region.is_ready() && self.lanes.is_ready()
  }
  /// The word's data, of the generation the reads were asked at.
  pub fn finish(self, nets: &Mutex<Option<(String, Arc<NetInfo>)>>) -> WordData {
    let generation = self.region.generation();
    let cells = self.region.wait();
    let lanes = self.lanes.wait();
    word_of(&self.rule, generation, self.x0, self.y, self.up, &cells, lanes, nets)
  }
}

/// The word's data from the cells read (`96 × (2 up + 3)`, from `(x0 - 32, y - up - 1)`) and the
/// library's answer for the word.
#[allow(clippy::too_many_arguments, reason = "the reads and what they were of")]
fn word_of(rule: &ghl::Rule, generation: u64, x0: i64, y: i64, up: usize, cells: &[u8], lanes: ghl::inspect::Word, nets: &Mutex<Option<(String, Arc<NetInfo>)>>) -> WordData {
  let h = 2 * up + 1;
  let rw = 96usize;
  let at = |dx: i64, dy: i64| cells[((dy + 1) as usize) * rw + (dx + 32) as usize];
  let mut now = Vec::with_capacity(32 * h);
  for r in 0..h {
    for i in 0..32 {
      now.push(at(i, r as i64));
    }
  }
  let word_row = up as i64;
  let icons = rule.icons().map(|_| format!("{}.rule", rule.name()));
  let around: Vec<u8> = (word_row - 1..=word_row + 1).flat_map(|r| (-32..64).map(move |i| (i, r))).map(|(i, r)| at(i, r)).collect();
  let lanes = Some(lanes);
  let mut d = WordData {
    generation,
    x0,
    y,
    up,
    now,
    next: Vec::new(),
    west: at(-1, word_row),
    east: at(32, word_row),
    why: None,
    icons,
    trace: Vec::new(),
    net: None,
    around,
    lanes,
    states: rule.states(),
    nbhd: ghl::Pos::ALL.iter().copied().filter(|p| *p != ghl::Pos::C && rule.neighbourhood().fields().contains(p)).collect(),
  };
  let Some(net) = rule.network() else {
    d.why = Some(format!("{} is computed without a gate network: its next generation is not drawn here", rule.name()));
    return d;
  };
  let planes = rule.planes() as usize;
  let mut next = vec![0u8; 32 * h];
  for r in 0..h as i64 {
    // per plane, the words at [C, N, NE, E, SE, S, SW, W, NW] (as the engine's inspector reads them)
    let mut words = vec![[0u32; 9]; planes];
    for (k, w) in words.iter_mut().enumerate() {
      for (p, pos) in ghl::Pos::ALL.iter().enumerate() {
        let (ox, oy) = pos.offset();
        let mut v = 0u32;
        for i in 0..32i64 {
          v |= (((at(i + ox as i64, r + oy as i64) >> k) & 1) as u32) << i;
        }
        w[p] = v;
      }
    }
    let trace = net.trace(&net.trace_inputs(&words));
    for (k, &s) in net.outputs().iter().enumerate() {
      let plane = net.signal(&trace, s);
      for i in 0..32 {
        next[r as usize * 32 + i] |= (((plane >> i) & 1) as u8) << k;
      }
    }
  }
  d.next = next;
  // the word's own row: every signal of the network
  let mut words = vec![[0u32; 9]; planes];
  for (k, w) in words.iter_mut().enumerate() {
    for (p, pos) in ghl::Pos::ALL.iter().enumerate() {
      let (ox, oy) = pos.offset();
      let mut v = 0u32;
      for i in 0..32i64 {
        v |= (((at(i + ox as i64, word_row + oy as i64) >> k) & 1) as u32) << i;
      }
      w[p] = v;
    }
  }
  d.trace = net.trace(&net.trace_inputs(&words));
  // the network's names, made once a rule
  let mut cache = nets.lock().expect("lock poisoned");
  match &*cache {
    Some((name, n)) if name == rule.name() => d.net = Some(n.clone()),
    _ => {
      let n = Arc::new(net_info(rule, net));
      *cache = Some((rule.name().to_string(), n.clone()));
      d.net = Some(n);
    }
  }
  d
}

/// The most cells a visual of the cells in view evaluates in a frame: 2,097,152, some 65,000 words.
pub const VIEW_CELLS: u64 = 1 << 21;

/// The cells a visual of the cells in view reads (`Part::View`): the view within the pattern's box
/// (`bbox`, the box of the live cells) grown by 64 free cells on the lattice of 64 (the frame the
/// drawings show, `ui/tools/visdump`), in whole words; at most [`VIEW_CELLS`], about the view's
/// middle. None where nothing lies in view.
pub fn view_rect(bbox: Option<ghl::Rect>, view: &ghl::live::View) -> Option<ghl::Rect> {
  let b = bbox?;
  let lat = |v: i64, up: bool| if up { (v + 63).div_euclid(64) * 64 } else { v.div_euclid(64) * 64 };
  let (fx0, fy0) = (lat(b.x - 64, false), lat(b.y - 64, false));
  let (fx1, fy1) = (lat(b.x + b.w as i64 + 64, true), lat(b.y + b.h as i64 + 64, true));
  let v = view.rect();
  let (vx1, vy1) = (v.x.saturating_add(v.w.min(i64::MAX as u64) as i64), v.y.saturating_add(v.h.min(i64::MAX as u64) as i64));
  let (mut x0, mut y0) = (fx0.max(v.x).div_euclid(32) * 32, fy0.max(v.y));
  let (mut x1, mut y1) = ((fx1.min(vx1) + 31).div_euclid(32) * 32, fy1.min(vy1));
  if x1 <= x0 || y1 <= y0 {
    return None;
  }
  let area = ((x1 - x0) * (y1 - y0)) as u64;
  if area > VIEW_CELLS {
    // as much as may be, about the view's middle, in the same proportions
    let f = (VIEW_CELLS as f64 / area as f64).sqrt();
    let (w, h) = ((((x1 - x0) as f64 * f) as i64 / 32).max(1) * 32, (((y1 - y0) as f64 * f) as i64).max(1));
    let (cx, cy) = (v.x + (v.w / 2) as i64, v.y + (v.h / 2) as i64);
    let nx0 = ((cx - w / 2).clamp(x0, x1 - w)).div_euclid(32) * 32;
    let ny0 = (cy - h / 2).clamp(y0, y1 - h);
    (x0, y0, x1, y1) = (nx0.max(x0), ny0, (nx0 + w).min(x1), ny0 + h);
  }
  Some(ghl::Rect::new(x0, y0, (x1 - x0) as u64, (y1 - y0) as u64))
}

/// The cells in view as the session's thread copies them for the visuals of the cells in view
/// (`Part::View`), with a ring of their neighbours: 32 columns at either side, a row above and
/// below. Everything else is worked out from the copy beside the run ([`Aside`]).
#[derive(Clone)]
pub struct ViewCells {
  pub rule: ghl::Rule,
  pub generation: u64,
  pub rect: ghl::Rect,
  /// `(w + 64) × (h + 2)` states, a row after another
  pub cells: Vec<u8>,
}

/// A read of the cells of a rectangle with their ring, asked at one cut of the run and finished at
/// a later one (`Universe::read_later`): where the GPU holds the cells, nothing waits for it.
pub struct ViewRead {
  later: ghl::Later<Vec<u8>>,
  rule: ghl::Rule,
  rect: ghl::Rect,
}

impl ViewRead {
  pub fn ask(u: &ghl::Universe, rect: ghl::Rect) -> ViewRead {
    let ring = ghl::Rect::new(rect.x - 32, rect.y - 1, rect.w + 64, rect.h + 2);
    ViewRead { later: u.read_later(ring), rule: u.rule(), rect }
  }
  pub fn ready(&self) -> bool {
    self.later.is_ready()
  }
  /// The cells copied, of the generation the read was asked at.
  pub fn finish(self) -> Arc<ViewCells> {
    let generation = self.later.generation();
    Arc::new(ViewCells { rule: self.rule, generation, rect: self.rect, cells: self.later.wait() })
  }
}

impl ViewCells {
  fn row_w(&self) -> usize {
    self.rect.w as usize + 64
  }
  /// The state at `(x, y)` of the rect (the ring at -1 and beyond).
  fn at(&self, x: i64, y: i64) -> u8 {
    self.cells[(y + 1) as usize * self.row_w() + (x + 32) as usize]
  }
}

/// The least time between two fetches of a visual while only the generation moves: 60 a second.
/// Reading the cells waits for the GPU where it holds them, and a read at every frame keeps its
/// queue from batching its epochs.
pub const FETCH_EVERY: std::time::Duration = std::time::Duration::from_micros(16_667);

/// Whether a fetch is due, from what the last was: (the generation moved, what it is about moved,
/// when). The first is due, so is one about something else; one of a new generation at once
/// while the universe stands, and after `FETCH_EVERY` while it runs.
fn due(last: Option<(bool, bool, crate::work::Stamp)>, running: bool) -> bool {
  match last {
    None => true,
    Some((_, true, _)) => true,
    Some((true, false, at)) => !running || at.elapsed() >= FETCH_EVERY,
    Some((false, false, _)) => false,
  }
}

/// What the visuals of the cells in view ask: the copy, the cursor's word and the gate picked.
pub struct ViewJob {
  /// none where nothing lives in view
  pub cells: Option<Arc<ViewCells>>,
  pub generation: u64,
  pub word: (i64, i64),
  pub gate: Option<usize>,
}

/// What the table's entries in view ask: the copy, none where nothing lives in view.
pub struct LutJob {
  pub cells: Option<Arc<ViewCells>>,
  pub generation: u64,
}

/// The entries of a lookup table the cells copied address: as the library's footprint has them
/// (`Universe::lut_footprint`: the states of `Neighbourhood::fields`, `planes` bits each, by
/// `Rule::index`'s order), with the cells counted by where in the table their entry lies (entry 0,
/// an empty neighbourhood, apart).
pub fn eval_lut(job: &LutJob) -> LutData {
  let t0 = crate::work::Stamp::now();
  let Some(v) = job.cells.as_deref() else {
    return LutData { generation: job.generation, why: Some("nothing lives in view".into()), ..Default::default() };
  };
  let r = v.rect;
  let mut d = LutData { x: r.x, y: r.y, w: r.w as usize, h: r.h as usize, generation: v.generation, ..Default::default() };
  let rule = v.rule.for_generation(v.generation);
  let nbhd = rule.neighbourhood();
  let bits = rule.planes();
  let fields = nbhd.fields();
  if bits as usize * fields.len() > 63 {
    d.why = Some(format!("a table of {} would be too large to address", rule.name()));
    return d;
  }
  // (the blocks: the states of the highest field, the cell's own in von Neumann's neighbourhood)
  d.top_shift = bits * (fields.len() as u32 - 1);
  d.top = fields.last().copied();
  d.states = rule.states();
  d.fields = fields.to_vec();
  d.lut_bytes = 1 << (bits as usize * fields.len());
  let offs: Vec<(i64, i64, u32)> = fields.iter().enumerate().map(|(k, p)| (p.offset().0 as i64, p.offset().1 as i64, bits * k as u32)).collect();
  let mut bins = vec![0u32; 1024];
  let mut blocks = vec![0u64; 1 << bits];
  let mut entries = Vec::with_capacity(d.w * d.h);
  for y in 0..d.h as i64 {
    for x in 0..d.w as i64 {
      let e = offs.iter().fold(0u64, |i, &(ox, oy, sh)| i | (v.at(x + ox, y + oy) as u64) << sh);
      entries.push(e);
      if e == 0 {
        d.empty += 1;
        continue;
      }
      bins[((e as u128 * 1024) / d.lut_bytes as u128) as usize] += 1;
      blocks[(e >> d.top_shift) as usize & ((1 << bits) - 1)] += 1;
    }
  }
  entries.sort_unstable();
  entries.dedup();
  let count = |shift: u32| entries.iter().map(|e| e >> shift).fold((0u64, u64::MAX), |(n, last), v| (n + (v != last) as u64, v)).0;
  (d.lines, d.pages) = (count(6), count(12));
  (d.entries, d.bins, d.blocks) = (entries, bins, blocks);
  d.took = t0.elapsed().as_secs_f64();
  d
}

/// What one thread of [`eval_view`] gives back: the counts of its rows, its empty words, its words
/// of the gate (or, the gate not known yet, every signal of its words), the cursor's word's trace.
#[derive(Default)]
struct Part {
  counts: Vec<u64>,
  empty: u64,
  gate_words: Vec<(usize, u32)>,
  traces: Vec<(usize, Vec<u32>)>,
  trace: Option<Vec<u32>>,
}

/// The cells copied through the rule's network, every word of them (`Network::trace`, a word at a
/// time; a word whose neighbourhood is empty takes the network's value on empty cells), the rows
/// shared among `threads`: how many cells each signal is one for, and the words of the gate picked.
pub fn eval_view(job: &ViewJob, threads: usize, nets: &Mutex<Option<(String, Arc<NetInfo>)>>, picks: &Mutex<Option<(String, usize)>>) -> ViewData {
  let t0 = crate::work::Stamp::now();
  let Some(v) = job.cells.as_deref() else {
    return ViewData { generation: job.generation, why: Some("nothing lives in view".into()), ..Default::default() };
  };
  let rule = &v.rule;
  let word = (job.word.0.div_euclid(32) * 32, job.word.1);
  let r = v.rect;
  let (w, h) = (r.w as usize, r.h as usize);
  let mut d = ViewData { word, x: r.x, y: r.y, w, h, generation: v.generation, ..Default::default() };
  let rw = v.row_w();
  d.cells = (0..h).flat_map(|y| v.cells[(y + 1) * rw + 32..(y + 1) * rw + 32 + w].iter().copied()).collect();
  let Some(net) = rule.network() else {
    // (the cells in view drawn under why, as the visuals draw them for such a rule)
    d.why = Some(format!("{} is computed without a gate network: there is no gate to show", rule.name()));
    return d;
  };
  let info = {
    let mut cache = nets.lock().expect("lock poisoned");
    match &*cache {
      Some((name, n)) if name == rule.name() => n.clone(),
      _ => {
        let n = Arc::new(net_info(rule, net));
        *cache = Some((rule.name().to_string(), n.clone()));
        n
      }
    }
  };
  d.net = Some(info.clone());
  let nw = w / 32;
  // the planes, a word of 32 cells a plane, of every word read (the ring's words too)
  let planes = rule.planes() as usize;
  let (pw, ph) = (nw + 2, h + 2);
  let mut p = vec![0u32; planes * pw * ph];
  for y in 0..ph {
    for x in 0..rw {
      let c = v.cells[y * rw + x];
      if c != 0 {
        for k in 0..planes {
          if c >> k & 1 == 1 {
            p[(k * ph + y) * pw + x / 32] |= 1 << (x % 32);
          }
        }
      }
    }
  }
  let ns = info.names.len();
  let picked = job.gate.filter(|&g| g < ns);
  // the gate, where it is known before the count: picked, or the rule's pick of an earlier fetch
  let known = picked.or_else(|| picks.lock().expect("lock poisoned").as_ref().filter(|(name, _)| name == rule.name()).map(|(_, g)| *g));
  let word_at = (word.1 - r.y, (word.0 - r.x).div_euclid(32));
  let rows_of = |y0: usize, y1: usize| -> Part {
    // the word of plane k at word q (0 the ring's left), row y, shifted by a cell
    let at = |k: usize, q: usize, y: usize, ox: i32| -> u32 {
      let row = &p[(k * ph + y) * pw..(k * ph + y + 1) * pw];
      match ox {
        0 => row[q],
        1 => (row[q] >> 1) | (row[q + 1] << 31),
        _ => (row[q] << 1) | (row[q - 1] >> 31),
      }
    };
    let mut part = Part { counts: vec![0; ns], ..Default::default() };
    let mut words = vec![[0u32; 9]; planes];
    for y in y0..y1 {
      for q in 0..nw {
        let mut any = 0u32;
        for (k, wd) in words.iter_mut().enumerate() {
          for (pi, pos) in ghl::Pos::ALL.iter().enumerate() {
            let (ox, oy) = pos.offset();
            let val = at(k, q + 1, (y as i64 + 1 + oy as i64) as usize, ox);
            wd[pi] = val;
            any |= val;
          }
        }
        if any == 0 {
          part.empty += 1;
          continue;
        }
        let t = net.trace(&net.trace_inputs(&words));
        for (c, val) in part.counts.iter_mut().zip(&t) {
          *c += val.count_ones() as u64;
        }
        if (y as i64, q as i64) == word_at {
          part.trace = Some(t.clone());
        }
        match known {
          Some(g) => part.gate_words.push((y * nw + q, t[g])),
          None => part.traces.push((y * nw + q, t)),
        }
      }
    }
    part
  };
  let parts: Vec<Part> = crate::work::in_parts(threads, h, &rows_of);
  let mut counts = vec![0u64; ns];
  let mut empty = 0u64;
  for pt in &parts {
    for (c, x) in counts.iter_mut().zip(&pt.counts) {
      *c += x;
    }
    empty += pt.empty;
    if let Some(t) = &pt.trace {
      d.trace = t.clone();
    }
  }
  for (c, z) in counts.iter_mut().zip(&info.zero) {
    *c += empty * z.count_ones() as u64;
  }
  // the gate: the one picked, or the rule's own pick, made at its first fetch: of the gates zero on
  // empty cells that lie three levels in or more and are no output, the one for the most cells
  let g = known.unwrap_or_else(|| {
    let best = (info.n_in..ns)
      .filter(|&i| info.zero[i] == 0 && info.level[i] >= 3 && info.output(i).is_none())
      .max_by_key(|&i| (counts[i], std::cmp::Reverse(i)))
      .unwrap_or(ns.saturating_sub(1));
    *picks.lock().expect("lock poisoned") = Some((rule.name().to_string(), best));
    best
  });
  let mut ones = vec![info.zero[g]; nw * h];
  for pt in &parts {
    for &(k, val) in &pt.gate_words {
      ones[k] = val;
    }
    for (k, t) in &pt.traces {
      ones[*k] = t[g];
    }
  }
  d.gate = g;
  d.ones = ones;
  d.counts = counts;
  d.by_state = vec![(0, 0); 256];
  for r in 0..h {
    for i in 0..w {
      let s = d.cells[r * w + i] as usize;
      let one = d.one(i, r) as u64;
      d.by_state[s].0 += 1;
      d.by_state[s].1 += one;
    }
  }
  d.live = d.by_state[1..].iter().map(|b| b.0).sum();
  d.took = t0.elapsed().as_secs_f64();
  d
}

impl App {
  /// The visuals open on the board, in its order.
  pub fn open_visuals(&self) -> Vec<VisId> {
    self
      .layout
      .panels
      .iter()
      .filter(|p| matches!(p.shown, Shown::Open | Shown::Max))
      .filter_map(|p| match p.id {
        PanelId::Vis(v) => Some(v),
        _ => None,
      })
      .collect()
  }

  /// The fetches of the open visuals, as overlays of the library's that draw nothing.
  pub fn visual_overlays(&self) -> Vec<Overlay> {
    let mut v = Vec::new();
    for f in &self.visuals.fetching {
      let params = self.visuals.params.clone();
      let name = f.layer();
      match f {
        // (made on the frames' thread: `App::session_visuals`)
        Fetch::Session => {}
        Fetch::Word => {
          let nets = self.visuals.nets.clone();
          let lively = self.visuals.lively.clone();
          // a read in flight, and what the last asked was of: the data are handed on until new
          // ones are in, asked for where the word moved, or the generation did (at most every
          // `FETCH_EVERY` while the run moves)
          let state = Mutex::new((None::<(WordRead, ((i64, i64), usize))>, None::<(u64, ((i64, i64), usize), crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            // the cursor's word, or where none is placed, the busiest word in view
            let word = if p.follow { lively.lock().expect("lock poisoned").turn(u, p.bbox, view, p.running).unwrap_or(p.word) } else { p.word };
            let (g, here) = (u.generation(), (word, p.up));
            let mut st = state.lock().expect("lock poisoned");
            let (pending, asked, last) = &mut *st;
            let took = |d: WordData| {
              if p.follow {
                lively.lock().expect("lock poisoned").saw(&d.now);
              }
              Arc::new(d) as Arc<dyn Any + Send + Sync>
            };
            // the read asked at an earlier cut, where it is in (the universe standing, at once)
            if let Some((r, k)) = pending.take() {
              if r.ready() || !p.running {
                *last = Some(took(r.finish(&nets)));
              } else {
                *pending = Some((r, k));
              }
            }
            if pending.is_none() && due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at)), p.running) {
              let r = WordRead::ask(u, word.0, word.1, p.up);
              if p.running {
                *pending = Some((r, here));
              } else {
                *last = Some(took(r.finish(&nets)));
              }
              *asked = Some((g, here, crate::work::Stamp::now()));
            }
            Layer { name: name.into(), payload: last.clone(), ..Default::default() }
          })))
        }
        Fetch::Lut => {
          let Some(aside) = self.visuals.lut_aside.clone() else { continue };
          let state = Mutex::new((None::<ViewRead>, None::<(u64, Option<ghl::Rect>, crate::work::Stamp)>));
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            let (g, r) = (u.generation(), p.area.or_else(|| view_rect(p.bbox, view)));
            let mut st = state.lock().expect("lock poisoned");
            let (pending, asked) = &mut *st;
            // the cells read at an earlier cut go to the thread beside the run, where they are in;
            // its result is picked up by the app as it is ready (`App::take_visuals`)
            if let Some(rd) = pending.take() {
              if rd.ready() || !p.running {
                let c = rd.finish();
                aside.give(LutJob { generation: c.generation, cells: Some(c) });
              } else {
                *pending = Some(rd);
              }
            }
            if pending.is_none() && due(asked.as_ref().map(|(ag, ar, at)| (*ag != g, *ar != r, *at)), p.running) {
              match r {
                None => aside.give(LutJob { cells: None, generation: g }),
                Some(rect) => {
                  let rd = ViewRead::ask(u, rect);
                  if p.running {
                    *pending = Some(rd);
                  } else {
                    let c = rd.finish();
                    aside.give(LutJob { generation: c.generation, cells: Some(c) });
                  }
                }
              }
              *asked = Some((g, r, crate::work::Stamp::now()));
            }
            Layer { name: name.into(), ..Default::default() }
          })))
        }
        Fetch::Cells => {
          // asked at a frame while the run moves (at most every `FETCH_EVERY`), and at once where
          // what it is about moved: plain cells' tiles are the host's, read at the cut; the
          // selection's cells come when whatever holds the state has them, at a later cut
          type Key = (Option<(ghl::Rect, bool)>, Option<ghl::Rect>, bool, Option<(i64, i64)>, bool);
          type Kept = Option<(Arc<super::vis_eng::Locator>, crate::work::Stamp)>;
          let state = Mutex::new((None::<super::vis_eng::CellsRead>, None::<(u64, Key, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>, super::vis_eng::TileFollow::default(), None as Kept));
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            let (g, here): (u64, Key) = (u.generation(), (p.sel, p.bbox, p.sel_follow, p.cursor, p.sel_open));
            // (the tiles whose live cells a frame counts are those nearest the view's middle)
            let vr = view.rect();
            let middle = (vr.x.saturating_add((vr.w / 2).min(i64::MAX as u64) as i64), vr.y.saturating_add((vr.h / 2).min(i64::MAX as u64) as i64));
            let mut st = state.lock().expect("lock poisoned");
            let (pending, asked, last, follow, kept) = &mut *st;
            // (the locator read last is kept with the data: read again where it is due)
            let mut fin = |r: super::vis_eng::CellsRead, kept: &mut Kept| {
              let d = r.finish(kept.as_ref().map(|k| &*k.0));
              if let Some(l) = &d.locator {
                if kept.as_ref().is_none_or(|k| !Arc::ptr_eq(&k.0, l)) {
                  *kept = Some((l.clone(), crate::work::Stamp::now()));
                }
              }
              *last = Some(Arc::new(d) as Arc<dyn Any + Send + Sync>);
            };
            if let Some(r) = pending.take() {
              if r.ready() || !p.running {
                fin(r, kept);
              } else {
                *pending = Some(r);
              }
            }
            if pending.is_none() && due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at)), p.running) {
              let locate = p.sel_open.then(|| {
                let due = kept.as_ref().is_none_or(|(l, at)| l.generation != g && (!p.running || at.elapsed() >= super::vis_eng::LOCATOR_EVERY));
                (kept.as_ref().map(|k| k.0.clone()), due)
              });
              let r = super::vis_eng::CellsRead::ask(u, p.bbox, p.sel, p.sel_follow.then_some(follow), p.cursor, locate, middle);
              if p.running && !r.ready() {
                *pending = Some(r);
              } else {
                fin(r, kept);
              }
              *asked = Some((g, here, crate::work::Stamp::now()));
            }
            Layer { name: name.into(), payload: last.clone(), ..Default::default() }
          })))
        }
        Fetch::Events => {
          // asked at a frame while the run moves (at most every `FETCH_EVERY`), and at once where
          // the view moved or the picture asked for grew: the list is the engine's, at the cut
          let palette = self.linear_palette();
          let pattern = self.doc.name.clone();
          type Key = (ghl::Rect, (usize, usize));
          let state = Mutex::new((None::<(u64, Key, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            let r = p.area.unwrap_or_else(|| view.rect());
            let (g, here): (u64, Key) = (u.generation(), (r, p.events_room));
            let mut st = state.lock().expect("lock poisoned");
            let (asked, last) = &mut *st;
            if due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at)), p.running) {
              *last = Some(Arc::new(super::vis_eng::events_read(u, &pattern, r, p.events_room, &palette)) as Arc<dyn Any + Send + Sync>);
              *asked = Some((g, here, crate::work::Stamp::now()));
            }
            Layer { name: name.into(), payload: last.clone(), ..Default::default() }
          })))
        }
        Fetch::Lanes => {
          // a window asked where the dispatch shown has played (or the cursor's tile, or the
          // holder, changed), read at a later cut, stepped beside the run
          let Some(aside) = self.visuals.lanes_aside.clone() else { continue };
          let state = self.visuals.lanes_fetch.clone();
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            let middle = view_rect(p.bbox, view).map(|r| (r.x + (r.w / 2) as i64, r.y + (r.h / 2) as i64));
            if let Some(job) = state.lock().expect("lock poisoned").turn(u, p.cursor, middle, p.running) {
              aside.give(job);
            }
            Layer { name: name.into(), payload: None, ..Default::default() }
          })))
        }
        Fetch::View => {
          let Some(aside) = self.visuals.view_aside.clone() else { continue };
          let lively = self.visuals.lively.clone();
          type Key = (Option<ghl::Rect>, (i64, i64), Option<usize>);
          let state = Mutex::new((None::<(ViewRead, Key)>, None::<(u64, Key, crate::work::Stamp)>));
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            let g = u.generation();
            let word = if p.follow { lively.lock().expect("lock poisoned").word.unwrap_or(p.word) } else { p.word };
            let here: Key = (p.area.or_else(|| view_rect(p.bbox, view)), word, p.gate);
            let mut st = state.lock().expect("lock poisoned");
            let (pending, asked) = &mut *st;
            let give = |c: Option<Arc<ViewCells>>, g: u64, k: Key| aside.give(ViewJob { generation: c.as_ref().map_or(g, |c| c.generation), cells: c, word: k.1, gate: k.2 });
            if let Some((rd, k)) = pending.take() {
              if rd.ready() || !p.running {
                give(Some(rd.finish()), g, k);
              } else {
                *pending = Some((rd, k));
              }
            }
            if pending.is_none() && due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at)), p.running) {
              match here.0 {
                None => give(None, g, here),
                Some(rect) => {
                  let rd = ViewRead::ask(u, rect);
                  if p.running {
                    *pending = Some((rd, here));
                  } else {
                    give(Some(rd.finish()), g, here);
                  }
                }
              }
              *asked = Some((g, here, crate::work::Stamp::now()));
            }
            Layer { name: name.into(), ..Default::default() }
          })))
        }
      }
    }
    v
  }

  /// Whether a visual plays what it was handed while the universe may stand (Lanes' dispatch, a
  /// generation at a time, and its last generation's glow): the window is drawn again meanwhile.
  pub(super) fn visuals_playing(&self) -> bool {
    self.visuals.fetching.contains(&Fetch::Lanes)
      && self.visuals.got.get(&Fetch::Lanes).is_some_and(|g| {
        g.data.downcast_ref::<super::vis_lanes::LanesData>().is_some_and(|d| d.why.is_none() && self.now - g.at < (d.k as f64 + 1.0) / super::vis_lanes::LANES_RATE + self.levels().fall as f64)
      })
  }

  /// The fetches the open visuals need, after the board changed: the session is asked for the new
  /// list where it differs.
  pub(super) fn visuals_changed(&mut self) {
    let mut want: Vec<Fetch> = self.open_visuals().into_iter().flat_map(|v| Fetch::of(v).into_iter().chain(Fetch::also(v))).collect();
    want.sort();
    want.dedup();
    if want != self.visuals.fetching {
      if want.contains(&Fetch::View) && self.visuals.view_aside.is_none() {
        let (nets, picks) = (self.visuals.nets.clone(), self.visuals.picks.clone());
        self.visuals.view_aside = Some(Arc::new(crate::work::Aside::new("visuals: the cells in view", self.visuals.wake.clone(), move |job: ViewJob| {
          eval_view(&job, crate::work::aside_threads(), &nets, &picks)
        })));
      }
      if want.contains(&Fetch::Lut) && self.visuals.lut_aside.is_none() {
        self.visuals.lut_aside = Some(Arc::new(crate::work::Aside::new("visuals: a table's entries", self.visuals.wake.clone(), |job: LutJob| eval_lut(&job))));
      }
      if want.contains(&Fetch::Lanes) && self.visuals.lanes_aside.is_none() {
        let leaf = super::vis_lanes::LeafCache::default();
        self.visuals.lanes_aside = Some(Arc::new(crate::work::Aside::new("visuals: a workgroup's lanes", self.visuals.wake.clone(), move |job| super::vis_lanes::work(job, &leaf))));
      }
      self.visuals.fetching = want;
      self.visuals.got.retain(|f, _| self.visuals.fetching.contains(f));
      self.overlays_changed();
    }
  }

  /// What the fetches read now: the word under the cursor, as many rows as the largest open step
  /// draws.
  pub(super) fn visual_params(&mut self) {
    let word = self.under_cursor.map(|(c, _)| c).unwrap_or_else(|| self.visuals.params.lock().expect("lock poisoned").word);
    let mut up = 0;
    for p in &self.layout.panels {
      if let (PanelId::Vis(v), Shown::Open | Shown::Max) = (p.id, p.shown) {
        up = up.max(rows_of(v, p.step));
      }
    }
    let (gate, area) = {
      let p = self.visuals.params.lock().expect("lock poisoned");
      (p.gate, p.area)
    };
    let running = self.session.status().running;
    let bbox = self.bbox.and_then(|(b, _)| b);
    // until a cursor is placed (a click on the cells, the cell cursor's keys), the busiest word
    let follow = self.under_cursor.is_none();
    // Selection's rectangle, where it is open: the one selected (`edit.select`), else the tile
    // under the cursor
    let sel_open = self.layout.panels.iter().any(|p| p.id == PanelId::Vis(VisId::Selection) && matches!(p.shown, Shown::Open | Shown::Max));
    let sel = if sel_open {
      self.selected.filter(|r| r.w > 0 && r.h > 0).map(|r| (r, false)).or_else(|| self.under_cursor.map(|((x, y), _)| (ghl::Rect::new(x.div_euclid(64) * 64, y.div_euclid(64) * 64, 64, 64), true)))
    } else {
      None
    };
    let sel_follow = sel_open && sel.is_none();
    let cursor = self.under_cursor.map(|(c, _)| c);
    // (the largest picture an open Events draws: a maximized one's)
    let events_room = self
      .layout
      .panels
      .iter()
      .filter(|p| p.id == PanelId::Vis(VisId::Events) && matches!(p.shown, Shown::Open | Shown::Max))
      .map(|p| super::vis_eng::EVENTS_ROOM[if p.shown == Shown::Max { 3 } else { p.step.min(3) }])
      .max_by_key(|r| r.0 * r.1)
      .unwrap_or((0, 0));
    let want = Params { word, follow, up, gate, area, running, bbox, sel, sel_follow, cursor, sel_open, events_room };
    let changed = {
      let mut g = self.visuals.params.lock().expect("lock poisoned");
      let changed = *g != want;
      *g = want;
      changed
    };
    // a universe that stands publishes no frame by itself: the session is asked for one, with the
    // fetches of the new place (one that runs fetches them with its next frame anyway)
    if changed && !self.visuals.fetching.is_empty() && !self.session.status().running {
      self.session.set_overlays(self.engine_overlays());
    }
  }

  /// The session as Holder and Races draw it: its status noted twenty times a second, the races
  /// that came with the frame kept, and where one of them is open, handed to it as often (the
  /// session's status is read so often; time moves the pictures where nothing runs). A session
  /// pinned (`Visuals::session_pin`) is handed as it is.
  pub(super) fn session_visuals(&mut self, frame: &ghl::live::Frame) {
    use super::vis_race::{SesData, SES_EVERY};
    use std::sync::atomic::Ordering;
    let now = self.now;
    // another session (another pattern): what was kept is of the one before. (A rewind is not: the
    // session's status is the wall's, and the universe's races go on being counted.)
    if self.epoch != self.visuals.session_begun || self.visuals.session.began == 0.0 && self.visuals.session.points.is_empty() {
      self.visuals.session_begun = self.epoch;
      self.visuals.session.begin(self.started);
      self.visuals.race_seen.store(0, Ordering::Relaxed);
    }
    if frame.seq != self.visuals.race_frame {
      self.visuals.race_frame = frame.seq;
      let layer = |name: &str| frame.layers.iter().find(|l| l.name == name).and_then(|l| l.payload.clone());
      if let Some(recs) = layer(super::vis_race::RACE_LAYER).as_ref().and_then(|d| d.downcast_ref::<Vec<ghl::RaceRecord>>()) {
        self.visuals.session.merge(recs, now, |r| r.at.elapsed().as_secs_f64());
        self.visuals.race_seen.store(self.visuals.session.last_seq, Ordering::Relaxed);
      }
    }
    // Run lengths' timing: stopped once its visual is gone from the board
    self.lengths_closed();
    // Film's strip: what the session's thread kept since the last tick
    let st = self.session.status();
    let state = self.visuals.film_state.clone();
    self.visuals.film.take(&state, now, &st);
    if let Some(d) = self.visuals.session_pin.clone() {
      let rows = super::vis_race::engine_rows(&d.log, &d.circuit, &d.gpu);
      if rows != self.visuals.engine_rows {
        self.visuals.engine_rows = rows;
        self.chrome_dirty = true;
      }
      let same = self.visuals.got.get(&Fetch::Session).is_some_and(|g| std::ptr::eq(Arc::as_ptr(&g.data) as *const u8, Arc::as_ptr(&d) as *const u8));
      if self.visuals.fetching.contains(&Fetch::Session) && !same {
        let generation = d.now_point().map_or(0, |p| p.generation);
        self.visuals.got.insert(Fetch::Session, Got { data: d, before: None, generation, at: now, took: self.visuals.pin.unwrap_or(0.0), derived: None, aside: None, every: None });
      }
      return;
    }
    self.visuals.session.note(&st, now);
    // the Engines panel's rows: the chrome drawn again where one of them says something new
    if matches!(self.settings.board.panel(crate::board::PanelId::Engines).shown, crate::board::Shown::Open | crate::board::Shown::Max | crate::board::Shown::Undocked) {
      let rows = super::vis_race::engine_rows(&self.visuals.session, &self.dial_circuit(&st), &st.gpu);
      if rows != self.visuals.engine_rows {
        self.visuals.engine_rows = rows;
        self.chrome_dirty = true;
      }
    }
    if !self.visuals.fetching.contains(&Fetch::Session) || self.visuals.frozen {
      return;
    }
    let due = self.visuals.got.get(&Fetch::Session).is_none_or(|_| now - self.visuals.session_at >= SES_EVERY - 1e-9 || now < self.visuals.session_at);
    if !due {
      return;
    }
    let t = crate::work::Stamp::now();
    let lengths = self.lengths_view();
    let data = SesData {
      now,
      lengths,
      film: Arc::new(self.visuals.film.clone()),
      log: Arc::new(self.visuals.session.clone()),
      circuit: self.dial_circuit(&st),
      gpu: st.gpu.clone(),
      not_held: st.races.not_held,
    };
    let took = self.visuals.pin.unwrap_or(t.elapsed().as_secs_f64());
    self.visuals.session_at = now;
    let prev = self.visuals.got.remove(&Fetch::Session);
    self.visuals.got.insert(
      Fetch::Session,
      Got { data: Arc::new(data), before: prev.map(|g| g.data), generation: st.generation, at: now, took, derived: None, aside: None, every: None },
    );
  }

  /// The visuals' data that came with `frame`, kept unless the visuals are held still.
  pub(super) fn take_visuals(&mut self, frame: &ghl::live::Frame) {
    // the run's point of this frame, kept whether or not the visuals are held still: it is the
    // run's, not theirs
    if frame.seq != self.visuals.run_seen {
      self.visuals.run_seen = frame.seq;
      if let Some(p) = frame.layers.iter().find(|l| l.name == super::vis_eng::RUN_LAYER).and_then(|l| l.payload.as_ref()).and_then(|d| d.downcast_ref::<super::vis_eng::RunPoint>()) {
        let mut p = *p;
        p.at = self.now;
        // (a test's picture holds plain cells' own time, measured a few times a second, as it
        // holds what the fetches took: its pin's time a generation)
        if let Some(pin) = self.visuals.pin {
          let g = p.generation;
          p.plain = p.plain.map(|t| ghl::EngineTime { generations: g, cell_updates: t.cell_updates, wall: std::time::Duration::from_secs_f64(pin * g as f64) });
        }
        self.visuals.run.note(p);
        self.visuals.run_shared = None;
      }
    }
    if self.visuals.frozen {
      return;
    }
    if frame.seq != self.visuals.seen {
      self.visuals.seen = frame.seq;
      for l in &frame.layers {
        let Some(id) = Fetch::of_layer(&l.name) else { continue };
        self.visuals.fetch_costs.entry(id).or_default().session.add(l.took.as_secs_f64() * 1e3);
        let took = self.visuals.pin.unwrap_or(l.took.as_secs_f64());
        match l.payload.clone() {
          Some(data) => self.take(id, data, took, frame.generation),
          // (a fetch worked out beside the run: what its copy took here)
          None => {
            self.visuals.copy_took.insert(id, took);
          }
        }
      }
    }
    // the results worked out beside the run, as they are ready
    let ready: Vec<(Fetch, Arc<dyn Any + Send + Sync>)> = [
      (Fetch::View, self.visuals.view_aside.as_ref().and_then(|a| a.latest()).map(|d| d as Arc<dyn Any + Send + Sync>)),
      (Fetch::Lut, self.visuals.lut_aside.as_ref().and_then(|a| a.latest()).map(|d| d as Arc<dyn Any + Send + Sync>)),
      (Fetch::Lanes, self.visuals.lanes_aside.as_ref().and_then(|a| a.latest()).map(|d| d as Arc<dyn Any + Send + Sync>)),
    ]
    .into_iter()
    .filter(|(f, _)| self.visuals.fetching.contains(f))
    .filter_map(|(f, d)| d.map(|d| (f, d)))
    .collect();
    for (id, data) in ready {
      let took = self.visuals.pin.unwrap_or(self.visuals.copy_took.get(&id).copied().unwrap_or(0.0));
      self.take(id, data, took, frame.generation);
    }
  }

  /// A visual's data taken: new data replace the old, which are kept as the generation before.
  fn take(&mut self, id: Fetch, data: Arc<dyn Any + Send + Sync>, took: f64, frame_generation: u64) {
    // (a test's picture holds what the events' list took, as it holds what the fetches took; and
    // Lanes' dispatch at a generation)
    let data = match (self.visuals.pin, data.downcast_ref::<super::vis_eng::EventsData>()) {
      (Some(p), Some(d)) => Arc::new(super::vis_eng::EventsData { took: p / 10.0, ..d.clone() }) as Arc<dyn Any + Send + Sync>,
      _ => data,
    };
    let data = match (self.visuals.lanes_at, data.downcast_ref::<super::vis_lanes::LanesData>()) {
      (Some(gi), Some(d)) if d.frames.len() > gi + 1 => Arc::new(d.played_to(gi)) as Arc<dyn Any + Send + Sync>,
      _ => data,
    };
    {
      // data worked out beside the run are of their own generation, and come when they are ready
      let aside = data
        .downcast_ref::<ViewData>()
        .map(|d| (d.generation, d.took))
        .or_else(|| data.downcast_ref::<LutData>().map(|d| (d.generation, d.took)))
        .or_else(|| data.downcast_ref::<super::vis_lanes::LanesData>().map(|d| (d.generation, d.took)));
      // (a window of Lanes read anew, of the same generation or not, plays from its first)
      let replay = data.downcast_ref::<super::vis_lanes::LanesData>().is_some_and(|d| {
        self.visuals.got.get(&id).and_then(|g| g.data.downcast_ref::<super::vis_lanes::LanesData>()).is_none_or(|o| o.seq != d.seq)
      });
      let generation = aside
        .map(|a| a.0)
        .or_else(|| data.downcast_ref::<WordData>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_eng::CellsData>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_eng::EventsData>().map(|d| d.generation))
        .unwrap_or(frame_generation);
      let aside_took = aside.map(|a| self.visuals.pin.unwrap_or(a.1));
      if let Some(g) = self.visuals.got.get_mut(&id) {
        if Arc::ptr_eq(&g.data, &data) {
          // the same result again: only what fetching it took on the session's thread is new
          g.took = took;
          return;
        }
      }
      let now = self.now;
      let c = self.visuals.fetch_costs.entry(id).or_default();
      c.results += 1;
      c.first.get_or_insert(now);
      c.last = now;
      if let Some(a) = aside {
        c.aside.add(a.1 * 1e3);
      }
      let every = |g: &Got| {
        aside.map(|_| match g.every {
          _ if self.visuals.pin.is_some() => 1.0 / 60.0,
          Some(e) => 0.8 * e + 0.2 * (now - g.at),
          None => now - g.at,
        })
      };
      match self.visuals.got.get_mut(&id) {
        // a frame of the same generation again (the view moved, the cursor did): the data are
        // new, and what they are weighed against is still the generation before
        Some(g) if g.generation == generation && !replay => {
          g.data = data;
          g.took = took;
          g.aside = aside_took;
        }
        Some(g) => {
          let e = every(g);
          let before = Some(std::mem::replace(&mut g.data, data));
          *g = Got { data: g.data.clone(), before, generation, at: now, took, derived: None, aside: aside_took, every: e };
        }
        None => {
          // (a test's picture holds the rate too, as it holds the costs)
          let every = aside.and(self.visuals.pin).map(|_| 1.0 / 60.0);
          self.visuals.got.insert(id, Got { data, before: None, generation, at: now, took, derived: None, aside: aside_took, every });
        }
      }
      // the wires' shares weighed with every count: a wire glows until the next where its band moved
      if id == Fetch::View {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<ViewData>() {
            if !d.counts.is_empty() {
              let n = (d.w * d.h).max(1) as f64;
              let side: Vec<u32> = d.counts.iter().map(|&c| c.min(u32::MAX as u64) as u32).collect();
              self.visuals.share_ages.note_with((d.x, d.y), &side, &|c| crate::compose::vis::net::share_band(c as f64 / n) as u8, 1);
              g.derived = Some(Arc::new(self.visuals.share_ages.clone()));
            }
          }
        }
      }
      // the table's block: chosen once, its entries addressed noted once a generation
      if id == Fetch::Lut {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<LutData>() {
            let k = &mut self.visuals.lut_kept;
            if !d.blocks.is_empty() && k.at != Some(generation) {
              if k.at.is_some_and(|a| a > generation) {
                *k = LutKept::default();
              }
              let block = *k.block.get_or_insert_with(|| (1..d.blocks.len()).fold(1, |m, b| if d.blocks[b] > d.blocks[m] { b } else { m }) as u64);
              let size = d.lut_bytes >> (d.blocks.len().trailing_zeros());
              if k.seen.len() as u64 != size.div_ceil(64) {
                k.seen = vec![0; size.div_ceil(64) as usize];
              }
              for &e in &d.entries {
                if e >> d.top_shift == block {
                  let i = (e & (size - 1)) as usize;
                  k.seen[i / 64] |= 1 << (i % 64);
                }
              }
              k.at = Some(generation);
              self.visuals.lut_shared = None;
            }
            // (shared until the next generation: the entries seen are some hundred kilobytes)
            let shared = self.visuals.lut_shared.get_or_insert_with(|| Arc::new(self.visuals.lut_kept.clone()));
            g.derived = Some(shared.clone());
          }
        }
      }
      // the run, as it stands, and Selection's rectangle along it, with the plain cells' data
      if id == Fetch::Cells {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<super::vis_eng::CellsData>() {
            self.visuals.sel_hist.note(d);
            // (a locator read anew: what changed in it glows from now)
            let l = d.locator.as_ref().map_or(0, |l| Arc::as_ptr(l) as usize);
            if self.visuals.locator_seen.0 != l {
              self.visuals.locator_seen = (l, self.now);
            }
          }
          let run = self.visuals.run_shared.get_or_insert_with(|| Arc::new(self.visuals.run.clone())).clone();
          g.derived = Some(Arc::new(super::vis_eng::CellsKept { run, sel: Arc::new(self.visuals.sel_hist.clone()), locator_at: self.visuals.locator_seen.1 }));
        }
      }
      // the run, as it stands, with the events' data: the cells they evaluated along it
      if id == Fetch::Events {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          let run = self.visuals.run_shared.get_or_insert_with(|| Arc::new(self.visuals.run.clone())).clone();
          g.derived = Some(run as Arc<dyn Any + Send + Sync>);
        }
      }
      // the network's bands weighed with every generation (`net::Ages`); the kernel's paths noted
      // once a generation (a run gone back starts them again)
      if id == Fetch::Word {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<WordData>() {
            let k = &mut self.visuals.kept;
            if !d.trace.is_empty() {
              k.ages.note((d.x0, d.y), &d.trace);
            }
            // the word's cells, a row a generation fetched
            if k.cells_at != (d.x0, d.y) || k.cells.back().is_some_and(|c| c.0 > generation) {
              k.cells.clear();
              k.loads.clear();
              k.cells_at = (d.x0, d.y);
            }
            let entries = crate::compose::vis::forms::load_entries(d);
            if !entries.is_empty() {
              if k.loads.back().is_some_and(|c| c.0 == generation) {
                k.loads.pop_back();
              }
              k.loads.push_back((generation, entries));
              if k.loads.len() > HISTORY_KEPT {
                k.loads.pop_front();
              }
            }
            if let Ok(row) = <[u8; 32]>::try_from(d.word()) {
              if k.cells.back().is_some_and(|c| c.0 == generation) {
                k.cells.pop_back();
              }
              k.cells.push_back((generation, row));
              if k.cells.len() > HISTORY_KEPT {
                k.cells.pop_front();
              }
            }
            if let Some(w) = &d.lanes {
              if k.paths.back().is_some_and(|p| p.0 > generation) {
                k.paths.clear();
              }
              // a row a generation: the newest data of it (the cursor may have moved since its first)
              if k.paths.back().is_some_and(|p| p.0 == generation) {
                k.paths.pop_back();
              }
              let mask = w.paths.iter().filter(|p| p.0 < 32).fold(0u32, |m, p| m | 1 << p.0);
              k.paths.push_back((generation, w.paths.len() as u32, mask));
              if k.paths.len() > PATHS_KEPT {
                k.paths.pop_front();
              }
              if let Some(e) = &w.entries {
                let mut lines: Vec<u64> = e.iter().map(|v| v >> 6).collect();
                lines.sort_unstable();
                lines.dedup();
                if k.lines.back().is_some_and(|p| p.0 == generation) {
                  k.lines.pop_back();
                }
                k.lines.push_back((generation, lines.len() as u32));
                if k.lines.len() > PATHS_KEPT {
                  k.lines.pop_front();
                }
              }
            }
            g.derived = Some(Arc::new(k.clone()));
          }
        }
      }
    }
  }

  /// What the frames' thread draws of the visuals.
  pub fn visual_draws(&self) -> Vec<VisDraw> {
    self
      .layout
      .panels
      .iter()
      .filter(|p| matches!(p.shown, Shown::Open | Shown::Max))
      .filter_map(|p| match p.id {
        PanelId::Vis(id) => Some(VisDraw {
          id,
          rect: p.rect,
          step: crate::vis::shown_step(id, p.step, p.rect.size()),
          got: Fetch::of(id).and_then(|f| self.visuals.got.get(&f)).cloned(),
          also: Fetch::also(id).and_then(|f| self.visuals.got.get(&f)).cloned(),
          frozen: self.visuals.frozen,
        }),
        _ => None,
      })
      .collect()
  }
}

impl App {
  /// The visuals' pictures: the rule's icons at Golly's sizes of 7, 15 and 31 pixels, a row a
  /// size, each state at `state × size` across, painted as the drawings paint them
  /// (ui/tools/mock_vis.py, `pack_icons`): an icon of greys in its state's colour, one of colours
  /// as it is; black and empty pixels clear. Made again only when the rule changes.
  pub fn vis_pics(&mut self) -> Option<Arc<crate::compose::vis::Pics>> {
    let key = self.doc.rule.name().to_string();
    if let Some((k, p)) = &self.visuals.pics {
      if *k == key {
        return Some(p.clone());
      }
    }
    let icons = self.doc.rule.icons()?;
    let states = self.doc.rule.states().min(256);
    let palette = super::palette_of(&self.doc.rule);
    let sizes: Vec<u32> = [7u32, 15, 31].into_iter().filter(|&z| icons.fitting(z).is_some_and(|s| s.size() == z)).collect();
    let w = states * 31;
    let h: u32 = sizes.iter().sum();
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut rows = Vec::new();
    let mut y0 = 0;
    for &z in &sizes {
      let set = icons.fitting(z).expect("a set of this size");
      for s in 1..states {
        let Some(icon) = set.icon(s) else { continue };
        let own = palette.get(s as usize).copied().unwrap_or([255; 4]);
        for (k, px) in icon.iter().enumerate() {
          let (x, y) = (k as u32 % z, k as u32 / z);
          // a grey icon's pixel is its state's colour with the shape's cover as its alpha
          // (`ghl::rule::Icons::multicolour`): drawn over the black ground, the colour times the
          // cover, as the drawings paint it; a coloured one's black is clear
          if px[3] == 0 || (icons.multicolour() && px[0] == 0 && px[1] == 0 && px[2] == 0) {
            continue;
          }
          let c = if icons.multicolour() { [px[0], px[1], px[2]] } else { [0, 1, 2].map(|i| ((own[i] as u32 * px[3] as u32 + 127) / 255) as u8) };
          let o = (((y0 + y) * w + s * z + x) * 4) as usize;
          rgba[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
      }
      rows.push((z, y0));
      y0 += z;
    }
    let p = Arc::new(crate::compose::vis::Pics { key: key.clone(), w, h, rgba, rows });
    self.visuals.pics = Some((key, p.clone()));
    Some(p)
  }

  /// The visuals' light: lit at three times paper white and the peak at five, as far as the
  /// display goes (ui/spec.html, Visuals, in general: Light); none without HDR.
  pub fn vis_light(&self, l: &super::light::Levels) -> crate::compose::vis::Light {
    if !l.hdr {
      return crate::compose::vis::Light::NONE;
    }
    let most = (l.peak / l.paper.max(1e-3)).max(1.0);
    crate::compose::vis::Light { lit: 3.0f32.min(most), peak: 5.0f32.min(most), fall: l.fall.max(0.01) as f64 }
  }
}

/// Whether a visual is built: its data are fetched and it is drawn.
pub fn fetches(v: VisId) -> bool {
  Fetch::of(v).is_some()
}
