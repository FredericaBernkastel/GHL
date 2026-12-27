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

use super::{
  lively::{Lively, On, TileFollow},
  pace::{Did, Pace},
  App, Asked,
};
use crate::{
  board::Lock,
  layout::{PanelId, Shown},
  nodata::NoData,
  vis::{LutData, NetInfo, RowsData, RowsTaken, ViewData, VisId, WordData},
  work::Beside,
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

impl LutKept {
  /// What is kept of entries counted once and for all: the block most of them lie in.
  pub fn of(d: &LutData) -> LutKept {
    let block = (1..d.blocks.len()).fold(1, |m, b| if d.blocks[b] > d.blocks[m] { b } else { m }) as u64;
    LutKept { block: Some(block), seen: Vec::new(), at: Some(d.generation) }
  }
}

/// Whether two rules are the very one, read once: what is kept of a rule is known by this and not by its name, for its
/// file read again has the name it had and maybe other rows, and two files may have one name. Whoever keeps something
/// of a rule keeps the rule with it, so that no other comes to lie where it lay.
pub fn the_same(a: &ghl::Rule, b: &ghl::Rule) -> bool {
  // (the clones of a rule share what they hold, its name with the rest)
  std::ptr::eq(a.name(), b.name())
}

/// The rule's network as the visuals name it, each made once: one, or the two of a rule that alternates
/// (`Rule::alternates`: empty cells are born under it and full ones die, so that even generations and odd ones are
/// stepped by a network each).
#[derive(Clone, Default)]
pub struct Nets(Arc<Mutex<Vec<NetKept>>>);

struct NetKept {
  /// what the network is of, held so that no other network takes its place in memory: it is known by that (a rule read
  /// again from its file has the name it had, and maybe another network)
  rule: ghl::Rule,
  info: Arc<NetInfo>,
  /// the gate shown until one is picked (`visrule.gate`), chosen at the network's first fetch
  own: Option<usize>,
}

impl NetKept {
  fn is(&self, net: &ghl::Network) -> bool {
    self.rule.network().is_some_and(|n| std::ptr::eq(n, net))
  }
}

impl Nets {
  /// The network of `rule`, which steps the generation in question ([`ghl::Rule::for_generation`]).
  pub fn of(&self, rule: &ghl::Rule, net: &ghl::Network) -> Arc<NetInfo> {
    let mut kept = self.0.lock().expect("lock poisoned");
    if let Some(k) = kept.iter().find(|k| k.is(net)) {
      return k.info.clone();
    }
    let info = Arc::new(net_info(rule, net));
    if kept.len() == 2 {
      kept.remove(0);
    }
    kept.push(NetKept { rule: rule.clone(), info: info.clone(), own: None });
    info
  }
  /// The gate shown of a network until one is picked.
  pub fn own_gate(&self, net: &ghl::Network) -> Option<usize> {
    self.0.lock().expect("lock poisoned").iter().find(|k| k.is(net)).and_then(|k| k.own)
  }
  fn own_gate_is(&self, net: &ghl::Network, g: usize) {
    if let Some(k) = self.0.lock().expect("lock poisoned").iter_mut().find(|k| k.is(net)) {
      k.own = Some(g);
    }
  }
  /// The network of the rule of a name, where a visual has had it.
  pub fn named(&self, name: &str) -> Option<Arc<NetInfo>> {
    self.0.lock().expect("lock poisoned").iter().find(|k| k.rule.name() == name).map(|k| k.info.clone())
  }
}

/// Whether a run passes over generation `g` for the visuals of the network: under a rule that alternates, one stepped by
/// the odd generations' network, as long as the last asked for is no tenth of a second old. A run by single
/// generations would draw the one network and the other in turn, at every frame.
fn passed_over(rule: &ghl::Rule, g: u64, running: bool, asked: Option<&crate::work::Stamp>) -> bool {
  running && g % 2 == 1 && rule.alternates() && asked.is_some_and(|at| at.elapsed().as_secs_f64() < 0.09)
}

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
  /// the cell whose word the word's visuals show: the cell cursor's
  pub word: (i64, i64),
  /// no cell cursor is placed: the word's visuals follow the word under the pointer, or the busiest
  /// in view ([`Lively`])
  pub follow: bool,
  /// what the pointer is on, while no cell cursor is placed (its cell, as the first of its word)
  pub on: On,
  /// rows above and below the word, the most any open visual of the word draws
  pub up: usize,
  /// the words panels are locked on (`vis.lock`), each with the rows its panels draw about it
  pub held: Vec<((i64, i64), usize)>,
  /// a cell of the tile Lanes is locked on
  pub lanes: Option<(i64, i64)>,
  /// the gate picked (`visrule.gate`), a signal of the trace; none, the one picked for the rule
  pub gate: Option<usize>,
  /// the cells the visuals of the cells in view read, where something holds them (a test); none,
  /// those of the view ([`view_rect`])
  pub area: Option<ghl::Rect>,
  /// whether the universe runs: the fetches are held to `FETCH_EVERY` only while it does
  pub running: bool,
  /// and whether as fast as it can, with a use for all that nothing else takes: at a speed it keeps with ease, what works beside
  /// it takes nothing from it
  pub flat_out: bool,
  /// the box of the live cells as the app last had it (`App::bbox`, asked off this thread a few
  /// times a second, and up to eight seconds apart where the GPU holds a run whose box stays):
  /// the visuals frame the same cells as the rest of the window, and the session's
  /// thread asks nothing of the universe at every frame for it (a dense grid on the GPU answers the
  /// box from its last epoch while it is wanted, but its first ask after a while is a census)
  pub bbox: Option<ghl::Rect>,
  /// the same for the cells in view ([`view_rect`]), as new as can be had: while the view follows
  /// what moves, the box the newest frame has
  pub around: Option<ghl::Rect>,
  /// the rectangle Selection shows: the one it is locked on or the one selected, or (`true`) a
  /// tile, the cell cursor's; none, the one followed (where Selection is open)
  pub sel: Option<(ghl::Rect, bool)>,
  /// Selection is open with no rectangle to show: it follows the tile under the pointer, or the
  /// busiest ([`TileFollow`])
  pub sel_follow: bool,
  /// the cell cursor's cell, where one is placed: the tile the engine's visuals ring
  pub cursor: Option<(i64, i64)>,
  /// Selection is open; and it is of a size that draws where its rectangle lies, with that switched on: the universe about the live
  /// cells is read for its locator
  pub sel_open: bool,
  pub sel_map: bool,
  /// the pixels across and down of the largest picture an open Events draws of the cells in view
  /// (none: no picture)
  pub events_room: (usize, usize),
  /// the generations a second Lanes plays its dispatch at
  pub speed: i32,
  /// how the GPU's engines stand: the rates are measured anew once they are ready
  pub gpu: u8,
  /// the level the memo's visuals look at (`vismemo.level`), and the node picked by its ID, where one is
  pub level: u32,
  pub node: Option<(u32, u32)>,
}

impl Params {
  /// Whether cells may be asked for now, for a thread that works them out beside the run: always while the universe stands; while it
  /// runs once that thread is done with the last, so that none are read it has no time for, and has rested where the run is flat out.
  fn room<J: Send + 'static, R: Send + Sync + 'static>(&self, a: &crate::work::Aside<J, R>) -> bool {
    !self.running || if self.flat_out { a.free() } else { a.idle() }
  }
  /// Why there are no cells in view to read ([`view_rect`]).
  fn none_to_read(&self) -> NoData {
    if self.around.is_some() {
      NoData::none_in_view()
    } else {
      NoData::nothing_alive()
    }
  }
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
  /// data worked out beside the run ([`crate::work::Aside`]): what that took (seconds)
  pub aside: Option<f64>,
  /// how often new data come while the run moves
  pub rhythm: Option<Rhythm>,
  /// for how long the viewport had been past the generation of the data these took the place of
  /// (seconds, smoothed)
  pub stale: f64,
}

/// How often a visual's data come while the run moves, smoothed: the seconds between two, and the
/// frames of a new generation the session made for each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rhythm {
  pub every: f64,
  pub frames: f64,
}

impl Rhythm {
  /// What data that came `dt` seconds after those before them weigh in what is said of the last second
  /// or so.
  fn weight(dt: f64) -> f64 {
    1.0 - (-dt.max(0.0) / 0.5).exp()
  }

  /// With data `dt` seconds and `frames` of the run after those before them: how many come in a time,
  /// over the last second or so (a long gap among short ones counts as the time it is).
  fn with(self, dt: f64, frames: f64) -> Rhythm {
    let w = Rhythm::weight(dt);
    let mean = |r: f64, now: f64| 1.0 / (1.0 / r.max(1e-6) + w * (1.0 / now.max(1e-6) - 1.0 / r.max(1e-6)));
    Rhythm { every: mean(self.every, dt), frames: mean(self.frames, frames) }
  }

  /// With every frame of the run, or, where they come less often, how many times a second: to a whole
  /// five from twenty on, which a reading that wavers does not leave.
  pub fn hertz(&self) -> Option<u32> {
    if self.frames < 1.25 || self.every <= 0.0 {
      return None;
    }
    let hz = 1.0 / self.every;
    Some(if hz >= 20.0 { (hz / 5.0).round() as u32 * 5 } else { hz.round().max(1.0) as u32 })
  }
}

/// How long the viewport may have been past a visual's data for the visual to keep up with it: a tenth
/// of a second of the wall's time.
pub const KEEPS_UP: f64 = 0.1;

/// How long a step lasts (seconds) before its cuts are taken for a run's: one a key brings has its data with its own frame.
const LASTS: f64 = 0.1;

/// Each fetch's newest data. Whatever changes them is news, for which a frame is drawn whether or not anything else asks for
/// one ([`App::stirs`]): over a universe that stands nothing else does. To read, it is a map; only what fetching the same data
/// again took ([`Shelf::took`]) changes without being news.
#[derive(Default)]
pub struct Shelf {
  got: HashMap<Fetch, Got>,
  news: u64,
}

impl std::ops::Deref for Shelf {
  type Target = HashMap<Fetch, Got>;
  fn deref(&self) -> &Self::Target {
    &self.got
  }
}

impl Shelf {
  /// How often the data changed so far.
  pub fn news(&self) -> u64 {
    self.news
  }
  /// What fetching the data of `f` took, the same as they were.
  pub fn took(&mut self, f: Fetch, secs: f64) {
    if let Some(g) = self.got.get_mut(&f) {
      g.took = secs;
    }
  }
  fn changed(&mut self) -> &mut HashMap<Fetch, Got> {
    self.news += 1;
    &mut self.got
  }
  pub fn insert(&mut self, f: Fetch, g: Got) -> Option<Got> {
    self.changed().insert(f, g)
  }
  pub fn remove(&mut self, f: &Fetch) -> Option<Got> {
    self.changed().remove(f)
  }
  pub fn get_mut(&mut self, f: &Fetch) -> Option<&mut Got> {
    self.changed().get_mut(f)
  }
  pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Got> {
    self.changed().values_mut()
  }
  pub fn retain(&mut self, keep: impl FnMut(&Fetch, &mut Got) -> bool) {
    self.changed().retain(keep);
  }
  pub fn clear(&mut self) {
    self.changed().clear();
  }
}

/// The visuals as the app keeps them.
#[derive(Default)]
pub struct Visuals {
  pub params: Arc<Mutex<Params>>,
  /// each fetch's newest data, and how often they had changed when they were drawn last
  pub got: Shelf,
  pub news_drawn: u64,
  /// the frame whose layers were read last
  pub seen: u64,
  /// the generation of the frame the viewport shows, when it first showed each of late (seconds, the
  /// newest last), and how many it has shown
  pub viewport: u64,
  pub viewport_log: std::collections::VecDeque<(f64, u64)>,
  pub viewport_frames: u64,
  /// each fetch's data: at which of those frames they came
  pub came_at: HashMap<Fetch, (u64, bool)>,
  /// how often each fetch is made, as they share the session's thread
  pub pace: Arc<Mutex<Pace>>,
  /// what the open visuals fetch: the session was asked for these, and is asked again when this
  /// list changes
  pub fetching: Vec<Fetch>,
  /// the overlays and fetches as the session was last asked for them, with where each fetch stands
  pub asked: Vec<Overlay>,
  /// the fetch each open visual's data come from: a locked one's is its own word's (`vis.lock`)
  pub fed: Vec<(VisId, Fetch)>,
  /// whether a gate picked has the cells in view counted
  pub fed_picks: (bool, bool),
  /// the rule's network as the visuals name it, made once a rule on the session's thread
  pub nets: Nets,
  /// held still (`vis.freeze`): what they are drawn from meanwhile
  pub still: Option<super::still::Still>,
  /// the pictures made last, and for which rule
  pub pics: Option<(String, Arc<crate::compose::vis::Pics>)>,
  /// what each visual last took the frames' thread to draw, in ms, and over the run
  pub drawn: HashMap<VisId, f64>,
  pub draw_costs: HashMap<VisId, Sum>,
  /// what each fetch cost over the run
  pub fetch_costs: HashMap<Fetch, FetchCost>,
  /// the visuals on screen with nothing to show, as the chrome last had them; and those that wait for their
  /// first data, since when (`vis.nodata`)
  pub empties: Vec<(VisId, super::empty::Empty)>,
  pub waits: Vec<(VisId, f64)>,
  /// the visuals as the paper printed them, those made so far (`vis.paper`)
  pub prints: super::vis_paper::Prints,
  /// the network's bands as they moved, generation by generation (`visrule.word`'s light), and
  /// the kernel's paths: of the word followed, and of each word a panel is locked on
  pub kept: HashMap<Fetch, WordKept>,
  /// what every fetch is said to take, where it is held (a test's picture: not the same twice)
  pub pin: Option<f64>,
  /// the wires' shares as they moved, count by count (`visrule.share`'s light)
  pub share_ages: crate::compose::vis::net::Ages,
  /// the threads beside the run that work out the visuals of the cells in view
  pub view_aside: Option<Arc<crate::work::Aside<ViewJob, ViewData>>>,
  pub lut_aside: Option<Arc<crate::work::Aside<CellsJob, LutData>>>,
  pub rows_aside: Option<Arc<crate::work::Aside<CellsJob, RowsData>>>,
  /// Transitions' cell and the rows its word's cells take (`vis_table`), and the rows of the
  /// neighbourhoods met
  pub taken: Option<Arc<RowsTaken>>,
  pub rows_met: Arc<Mutex<super::vis_table::RowCache>>,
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
  /// the word and the tile followed where no cell cursor names one, picked on the session's thread
  pub lively: Arc<Mutex<Lively>>,
  pub tile_follow: Arc<Mutex<TileFollow>>,
  /// the plain cells' data as they came, of the universe that is open
  pub cells: Arc<Mutex<super::vis_eng::CellsShelf>>,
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
  /// a timing of the pattern as the benchmark's, in flight or over, and what the visuals of the logs
  /// were last handed
  pub again: Option<super::vis_results::Again>,
  /// this machine's rates, measured beside the universe (Why the floor)
  pub rates: super::vis_results::RatesHere,
  pub logs: Option<Arc<super::vis_results::LogData>>,
  /// the universe they were made for (`App::epoch`)
  pub logs_of: u64,
  /// the step of the recursion the memo's visuals show, followed on the session's thread, and the thread
  /// that works its data out; the steps kept along the run, and as last handed on
  pub step_fetch: Arc<Mutex<super::vis_memo::StepFetch>>,
  pub step_aside: Option<Arc<crate::work::Aside<super::vis_memo::StepJob, super::vis_memo::StepData>>>,
  pub step_given: Arc<std::sync::atomic::AtomicU64>,
  pub step_log: super::vis_memo::StepLog,
  /// the table being read, the node looked at along the run, and the IDs the nodes' overlay had last
  pub table_fetch: Arc<Mutex<super::vis_memo::TableFetch>>,
  pub node_fetch: Arc<Mutex<super::vis_memo::NodeFetch>>,
  pub node_log: super::vis_memo::NodeLog,
  pub table_log: super::vis_memo::TableLog,
  pub ids_seen: Arc<Mutex<super::vis_memo::IdsSeen>>,
  /// the GPU's epochs of this universe as GPU cost read them
  pub epochs: Arc<Mutex<Vec<super::vis_results::EpochWas>>>,
  /// Run lengths' timing on a copy of the universe, in flight or over, and as it was last drawn
  pub lengths: Option<super::vis_lengths::Lengths>,
  pub lengths_view: Option<Arc<super::vis_lengths::LengthsView>>,
}

/// What became of the fetches' parameters since the frame before.
#[derive(Clone, Copy, PartialEq)]
enum Moved {
  No,
  /// the pointer went to another word, or off the cells: nothing else
  Pointer,
  More,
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
  pub still: bool,
  /// where the marks in its head begin (a padlock shut, a snowflake), or its right edge
  pub head: f32,
  /// the corner the universe has beside it, where it has the middle of the window (`vis.middle`)
  pub corner: Option<crate::compose::vis::CornerDraw>,
  /// the generation the viewport shows, and for how long it has been past the visual's data, where
  /// that is longer than keeping up allows ([`KEEPS_UP`], seconds)
  pub viewport: u64,
  pub behind: Option<f64>,
  /// how much of it is drawn: 1, but for one of the screensaver's that comes or goes (`vis.show`)
  pub alpha: f32,
  /// the thing whose wire or fibre is lit, the things picked, and whether its terms are underlined
  pub lit: Option<crate::compose::vis::marks::Thing>,
  pub picks: crate::compose::vis::marks::Picks,
  pub terms: bool,
  /// the universe has the focus: the cursor's marks are in the focus colour, here as in the universe
  pub focus: bool,
  /// what lies over its marks
  pub over: crate::compose::vis::marks::Over,
  /// what was changed of its settings (`vis.settings`)
  pub own: crate::vis_set::Own,
  /// Transitions' cell, and the rows its word's cells take
  pub taken: Option<Arc<RowsTaken>>,
  /// drawn as the paper printed it (`vis.paper`): where, of what, and since when
  pub print: Option<super::vis_paper::PrintDraw>,
  /// with nothing to show: why, and what it stands as meanwhile (`vis.nodata`)
  pub empty: Option<super::empty::Empty>,
}

/// The generation of the run a visual's data are of, as its corner says it: Film's, of the newest
/// raster kept (as its drawing has it); none for Run lengths', timed on a copy, and for the paper's
/// logs.
pub fn generation_of(v: VisId, g: &Got) -> Option<u64> {
  match g.data.downcast_ref::<super::vis_race::SesData>() {
    _ if g.data.is::<super::vis_results::LogData>() || g.data.is::<super::vis_results::RatesNow>() => None,
    Some(_) if v == VisId::RunLengths => None,
    Some(s) if v == VisId::Film => Some(s.film.newest().map_or(0, |f| f.generation)),
    _ => Some(g.generation),
  }
}

/// What a visual's data are fetched as: visuals of the same part share one fetch a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Fetch {
  /// the word under the cursor, its rows, its next generation and its network's trace
  Word,
  /// the same of a word panels are locked on, by its first cell (`vis.lock`)
  WordAt(i64, i64),
  /// the cells in view, every word of them through the network
  View,
  /// the entries of a lookup table the cells in view address
  Lut,
  /// the rows of the rule's table the cells in view take
  Rows,
  /// the tiles plain cells hold, each one's live cells, and the selection's cells
  Cells,
  /// the cells the next generation evaluates by events, and the cells in view
  Events,
  /// a tile's window of the GPU's grid, stepped beside the run through a dispatch lane by lane
  Lanes,
  /// the session as the app keeps it: its status a tenth of a second, its races (`vis_race`); made
  /// on the frames' thread, of nothing the session's thread reads for it
  Session,
  /// what stands beside the paper's logs and does not move with the run (`vis_results`), and this run
  /// among them, which does: made on the frames' thread too
  Logs,
  Here,
  /// the GPU's last epoch: its grid and its time
  Epochs,
  /// the rates the engines are scheduled with, and the floor that follows from them
  Rates,
  /// a step of the recursion, recorded a few times a second: worked out beside the run
  Step,
  /// a level's table of the memo, slot by slot, and a node with its entry
  Table,
  Node,
}

impl Fetch {
  /// The fetch a visual's data come from, where it is built.
  pub fn of(v: VisId) -> Option<Fetch> {
    match v {
      VisId::Word | VisId::GateRows | VisId::BitPlanes | VisId::Network | VisId::Paths => Some(Fetch::Word),
      VisId::Gate | VisId::WireShare => Some(Fetch::View),
      VisId::TableLoads | VisId::Transitions => Some(Fetch::Word),
      VisId::Strips | VisId::Tiles | VisId::Selection => Some(Fetch::Cells),
      VisId::Events => Some(Fetch::Events),
      VisId::Lanes => Some(Fetch::Lanes),
      VisId::Holder | VisId::Races | VisId::Film | VisId::RunLengths => Some(Fetch::Session),
      VisId::Cost => Some(Fetch::Lut),
      VisId::Compilation | VisId::Universes | VisId::Suite | VisId::XlRatio => Some(Fetch::Logs),
      VisId::XlRate => Some(Fetch::Here),
      VisId::GpuCost => Some(Fetch::Epochs),
      VisId::WhyFloor => Some(Fetch::Rates),
      VisId::Learning | VisId::Waves | VisId::Floor => Some(Fetch::Step),
      VisId::MemoTable => Some(Fetch::Table),
      VisId::MemoEntry => Some(Fetch::Node),
      _ => None,
    }
  }
  /// The fetch of a visual's second part, where it is about two (Table loads: the word's loads,
  /// and the entries the cells in view address; Transitions: the cell's row, and those of the cells in
  /// view).
  pub fn also(v: VisId) -> Option<Fetch> {
    match v {
      VisId::TableLoads => Some(Fetch::Lut),
      VisId::Transitions => Some(Fetch::Rows),
      _ => None,
    }
  }
  /// The layer its data come under.
  pub fn layer(self) -> String {
    match self {
      Fetch::Word => "vis:word".into(),
      Fetch::WordAt(x, y) => format!("vis:word {x} {y}"),
      Fetch::View => "vis:view".into(),
      Fetch::Lut => "vis:lut".into(),
      Fetch::Rows => "vis:rows".into(),
      Fetch::Cells => "vis:cells".into(),
      Fetch::Events => "vis:events".into(),
      Fetch::Lanes => "vis:lanes".into(),
      Fetch::Session => "vis:session".into(),
      Fetch::Logs => "vis:logs".into(),
      Fetch::Here => "vis:here".into(),
      Fetch::Epochs => "vis:epochs".into(),
      Fetch::Rates => "vis:rates".into(),
      Fetch::Step => "vis:step".into(),
      Fetch::Table => "vis:table".into(),
      Fetch::Node => "vis:node".into(),
    }
  }
  pub fn of_layer(name: &str) -> Option<Fetch> {
    if let Some(at) = name.strip_prefix("vis:word ") {
      let (x, y) = at.split_once(' ')?;
      return Some(Fetch::WordAt(x.parse().ok()?, y.parse().ok()?));
    }
    match name {
      "vis:word" => Some(Fetch::Word),
      "vis:view" => Some(Fetch::View),
      "vis:lut" => Some(Fetch::Lut),
      "vis:rows" => Some(Fetch::Rows),
      "vis:cells" => Some(Fetch::Cells),
      "vis:events" => Some(Fetch::Events),
      "vis:lanes" => Some(Fetch::Lanes),
      "vis:epochs" => Some(Fetch::Epochs),
      "vis:rates" => Some(Fetch::Rates),
      "vis:step" => Some(Fetch::Step),
      "vis:table" => Some(Fetch::Table),
      "vis:node" => Some(Fetch::Node),
      _ => None,
    }
  }
}

/// The rows above and below the word Word draws at a step, as its drawings do (`visrule.cells`:
/// 0, 1, 1, 5).
pub fn word_rows(step: usize) -> usize {
  crate::compose::vis::rule::WORD_ROWS[step.min(3)]
}

/// The rows a visual of the word asks for at a step: Word's own settings' where they say.
fn rows_of(v: VisId, step: usize, set: &crate::settings::VisSettings) -> usize {
  match v {
    VisId::Word => crate::vis_set::ROWS_OF[set.get(v, &crate::vis_set::ROWS) as usize].unwrap_or_else(|| word_rows(step)),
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
pub fn fetch_word(u: &ghl::Universe, x: i64, y: i64, up: usize, nets: &Nets) -> WordData {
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
  pub fn finish(self, nets: &Nets) -> WordData {
    let generation = self.region.generation();
    let cells = self.region.wait();
    let lanes = self.lanes.wait();
    // (computed with the rule that steps this very generation)
    word_of(self.rule.for_generation(generation), generation, self.x0, self.y, self.up, &cells, lanes, nets)
  }
}

/// The word's data from the cells read (`96 × (2 up + 3)`, from `(x0 - 32, y - up - 1)`) and the
/// library's answer for the word.
#[allow(clippy::too_many_arguments, reason = "the reads and what they were of")]
fn word_of(rule: &ghl::Rule, generation: u64, x0: i64, y: i64, up: usize, cells: &[u8], lanes: ghl::inspect::Word, nets: &Nets) -> WordData {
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
    d.why = Some(NoData::no_network(rule));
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
  d.net = Some(nets.of(rule, net));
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
/// below. Everything else is worked out from the copy beside the run ([`crate::work::Aside`]).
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
  /// The cells copied, of the generation the read was asked at. To unpack them is work, 2 ms for a million, and is done beside the
  /// run alone: on the session's thread it halved a run on the GPU (`32x32 movie.mc`, 2026-12-27).
  pub fn finish(self, _: &Beside) -> ViewCells {
    let generation = self.later.generation();
    ViewCells { rule: self.rule, generation, rect: self.rect, cells: self.later.wait() }
  }
}

impl ViewCells {
  fn row_w(&self) -> usize {
    self.rect.w as usize + 64
  }
  /// The 32 cells of the word at `at` (its first cell), where they are among those copied.
  fn word(&self, at: (i64, i64)) -> Option<&[u8]> {
    let (x, y) = (at.0 - self.rect.x, at.1 - self.rect.y);
    let inside = x >= 0 && y >= 0 && x + 32 <= self.rect.w as i64 && y < self.rect.h as i64;
    inside.then(|| &self.cells[(y + 1) as usize * self.row_w() + x as usize + 32..][..32])
  }
  /// Of row `y` of the rect, the cells that lie at `(ox, oy)` from its own, a column and a row away at the most.
  pub fn row(&self, y: usize, (ox, oy): (i32, i32)) -> &[u8] {
    &self.cells[(y as i64 + 1 + oy as i64) as usize * self.row_w() + (32 + ox) as usize..][..self.rect.w as usize]
  }
  /// The state at `(x, y)` of the rect (the ring at -1 and beyond).
  pub fn at(&self, x: i64, y: i64) -> u8 {
    self.cells[(y + 1) as usize * self.row_w() + (x + 32) as usize]
  }
}

/// The least time between two fetches of a visual while only the generation moves: 60 a second.
/// Reading the cells waits for the GPU where it holds them, and a read at every frame keeps its
/// queue from batching its epochs.
pub const FETCH_EVERY: std::time::Duration = std::time::Duration::from_micros(16_667);

/// A fetch's turn at a frame: whether the universe runs, how often the fetch is made meanwhile, and
/// whether the frame's budget has room for one ([`Pace`]).
#[derive(Clone, Copy)]
struct Turn {
  running: bool,
  every: std::time::Duration,
  may: bool,
}

impl Turn {
  /// Whether a fetch is due, from what the last was: (the generation moved, what it is about moved,
  /// when). The first is due; one of a new generation, or about something else, at once while the
  /// universe stands, and while it runs as often as the fetch is made and the budget has room; or, passed over
  /// for as long again, whether it has or not: in a slow run every cut has the same fetches due, and there is
  /// none between two of them for one that costs more than the others leave.
  fn due(&self, last: Option<(bool, bool, crate::work::Stamp)>) -> bool {
    match last {
      None => true,
      Some((generation, about, at)) => (generation || about) && (!self.running || self.in_turn(at.elapsed())),
    }
  }

  /// The same of a fetch in a run, made last so long ago.
  fn in_turn(&self, since: std::time::Duration) -> bool {
    since >= self.every && (self.may || since >= 2 * self.every)
  }
}

type Payload = Option<Arc<dyn Any + Send + Sync>>;

/// A fetch as an overlay of the library's that draws nothing: `turn` does its part of it at a frame
/// and hands the data on; what that took of the session's thread is noted, and how often it is asked
/// again follows from it.
fn paced(pace: Arc<Mutex<Pace>>, params: Arc<Mutex<Params>>, f: Fetch, turn: impl Fn(&mut ghl::Universe, &ghl::live::View, &Params, Turn) -> (Payload, Did) + Send + Sync + 'static) -> Overlay {
  let name = f.layer();
  Overlay::Custom(Arc::new(move |u, view| {
    let p = params.lock().expect("lock poisoned").clone();
    let t = {
      let pace = pace.lock().expect("lock poisoned");
      Turn { running: p.running, every: pace.every(f), may: pace.may(f) }
    };
    let from = crate::work::Stamp::now();
    let (payload, did) = turn(u, view, &p, t);
    if did != Did::Nothing {
      pace.lock().expect("lock poisoned").took(f, from.elapsed(), did);
    }
    Layer { name: name.clone(), payload, ..Default::default() }
  }))
}

/// What the thread beside the run is handed for a visual of the cells in view: their read, still as the GPU gave it, or why there is
/// none and at which generation.
pub type CellsJob = Result<ViewRead, (NoData, u64)>;

/// The same for the visuals of the rule's network, with the cursor's word and the gate picked; and whether that word is the one
/// followed, which whoever follows it is shown.
pub struct ViewJob {
  pub cells: CellsJob,
  pub word: (i64, i64),
  pub gate: Option<usize>,
  pub follow: bool,
}

/// The entries of a lookup table the cells copied address: as the library's footprint has them
/// (`Universe::lut_footprint`: the states of `Neighbourhood::fields`, `planes` bits each, by
/// `Rule::index`'s order), with the cells counted by where in the table their entry lies (entry 0,
/// an empty neighbourhood, apart).
pub fn eval_lut(job: CellsJob, beside: &Beside) -> LutData {
  let t0 = crate::work::Stamp::now();
  let v = match job {
    Ok(read) => read.finish(beside),
    Err((why, generation)) => return LutData { generation, why: Some(why), ..Default::default() },
  };
  let r = v.rect;
  let rule = v.rule.for_generation(v.generation);
  let Some(mut f) = Footprint::new(rule, v.generation) else {
    return LutData { x: r.x, y: r.y, w: r.w as usize, h: r.h as usize, generation: v.generation, why: Some(NoData::table_too_large(rule)), ..Default::default() };
  };
  (f.d.x, f.d.y, f.d.w, f.d.h) = (r.x, r.y, r.w as usize, r.h as usize);
  f.add_all(&v);
  let mut d = f.done();
  d.took = t0.elapsed().as_secs_f64();
  d
}

/// The entries of a rule's table that cells address, counted a set of cells at a time.
pub struct Footprint {
  d: LutData,
  bits: u32,
  offs: Vec<(i64, i64, u32)>,
  /// the entries met, each once: which they are by a bit for each of the table's, or by their hash for a table of more than [`MARKED`]
  marks: Vec<u64>,
  hashed: std::collections::HashSet<u64, std::hash::BuildHasherDefault<super::vis_table::Short>>,
  met: Vec<u64>,
}

/// The entries of a table that a bit each is kept for: 16 MB of them, of which the machine gives only what is written to.
const MARKED: u64 = 1 << 27;

impl Footprint {
  /// None for a rule whose table no index addresses.
  pub fn new(rule: &ghl::Rule, generation: u64) -> Option<Footprint> {
    let (fields, bits) = (rule.neighbourhood().fields(), rule.planes());
    if bits as usize * fields.len() > 63 {
      return None;
    }
    // (the blocks: the states of the highest field, the cell's own in von Neumann's neighbourhood)
    let d = LutData {
      generation,
      top_shift: bits * (fields.len() as u32 - 1),
      top: fields.last().copied(),
      states: rule.states(),
      fields: fields.to_vec(),
      lut_bytes: 1 << (bits as usize * fields.len()),
      bins: vec![0; 1024],
      blocks: vec![0; 1 << bits],
      ..Default::default()
    };
    let offs = fields.iter().enumerate().map(|(k, p)| (p.offset().0 as i64, p.offset().1 as i64, bits * k as u32)).collect();
    let marks = if d.lut_bytes <= MARKED { vec![0; d.lut_bytes.div_ceil(64) as usize] } else { Vec::new() };
    Some(Footprint { d, bits, offs, marks, hashed: Default::default(), met: Vec::new() })
  }
  /// The entries the cells at `cells` address, a cell's state being `at` its place.
  pub fn add(&mut self, cells: impl Iterator<Item = (i64, i64)>, at: impl Fn(i64, i64) -> u8) {
    for (x, y) in cells {
      let e = self.offs.iter().fold(0u64, |i, &(ox, oy, sh)| i | (at(x + ox, y + oy) as u64) << sh);
      self.count(e, 1);
    }
  }
  /// The entries all the cells copied address.
  pub fn add_all(&mut self, v: &ViewCells) {
    let fields = self.d.fields.clone();
    super::in_view::runs(v, &fields, self.bits, 0..v.rect.h as usize, |e, n| self.count(e, n));
  }
  /// `n` cells that address entry `e`.
  fn count(&mut self, e: u64, n: u64) {
    let new = if self.marks.is_empty() {
      self.hashed.insert(e)
    } else {
      let (word, bit) = (&mut self.marks[(e / 64) as usize], 1 << (e % 64));
      std::mem::replace(word, *word | bit) & bit == 0
    };
    if new {
      self.met.push(e);
    }
    let d = &mut self.d;
    if e == 0 {
      d.empty += n;
      return;
    }
    // (which 1,024th of the table, whose entries are a power of two)
    let size = d.lut_bytes.trailing_zeros();
    d.bins[(if size > 10 { e >> (size - 10) } else { e << (10 - size) }) as usize] += n as u32;
    d.blocks[(e >> d.top_shift) as usize & ((1 << self.bits) - 1)] += n;
  }
  pub fn done(self) -> LutData {
    let (mut d, mut entries) = (self.d, self.met);
    entries.sort_unstable();
    let count = |shift: u32| entries.iter().map(|e| e >> shift).fold((0u64, u64::MAX), |(n, last), v| (n + (v != last) as u64, v)).0;
    (d.lines, d.pages) = (count(6), count(12));
    d.entries = entries;
    d
  }
}

/// The cells copied through the rule's network, every word of them ([`super::in_view::Wide`]), the rows
/// shared among `threads`: how many cells each signal is one for, and the words of the gate picked.
pub fn eval_view(job: ViewJob, beside: &Beside, threads: usize, nets: &Nets, lively: &Mutex<Lively>) -> ViewData {
  let t0 = crate::work::Stamp::now();
  let v = match job.cells {
    Ok(read) => read.finish(beside),
    Err((why, generation)) => return ViewData { generation, why: Some(why), ..Default::default() },
  };
  if let Some(cells) = v.word(job.word).filter(|_| job.follow) {
    lively.lock().expect("lock poisoned").saw(job.word, cells);
  }
  let rule = v.rule.for_generation(v.generation);
  let word = (job.word.0.div_euclid(32) * 32, job.word.1);
  let r = v.rect;
  let (w, h) = (r.w as usize, r.h as usize);
  let mut d = ViewData { word, x: r.x, y: r.y, w, h, generation: v.generation, ..Default::default() };
  d.cells = Vec::with_capacity(w * h);
  (0..h).for_each(|y| d.cells.extend_from_slice(v.row(y, (0, 0))));
  let Some(net) = rule.network() else {
    d.why = Some(NoData::no_network(rule));
    return d;
  };
  let info = nets.of(rule, net);
  d.net = Some(info.clone());
  let nw = w / 32;
  let planes = super::in_view::Planes::of(&v, rule.planes() as usize);
  let wide = super::in_view::Wide::new(net);
  let ns = info.names.len();
  let picked = job.gate.filter(|&g| g < ns);
  // the gate, where it is known before the count: picked, or the rule's pick of an earlier fetch
  let known = picked.or_else(|| nets.own_gate(net));
  let over = |gate: Option<usize>| crate::work::in_parts(threads, h, &|y0, y1| wide.over(&planes, y0..y1, gate));
  let mut parts = over(known);
  let mut counts = vec![0u64; ns];
  for part in &parts {
    counts.iter_mut().zip(&part.counts).for_each(|(c, n)| *c += n);
  }
  // the cursor's word: every signal of it, where anything lives in it or next to it
  let (y, q) = (word.1 - r.y, (word.0 - r.x).div_euclid(32));
  if (0..h as i64).contains(&y) && (0..nw as i64).contains(&q) {
    let words: Vec<[u32; 9]> = (0..rule.planes() as usize).map(|k| ghl::Pos::ALL.map(|p| planes.at(k, q as usize, y as usize, p.offset()))).collect();
    if words.iter().flatten().any(|&w| w != 0) {
      d.trace = net.trace(&net.trace_inputs(&words));
    }
  }
  // the gate: the one picked, or the rule's own pick, made at its first fetch: of the gates zero on
  // empty cells that lie three levels in or more and are no output, the one for the most cells
  let g = known.unwrap_or_else(|| {
    let best = (info.n_in..ns)
      .filter(|&i| info.zero[i] == 0 && info.level[i] >= 3 && info.output(i).is_none())
      .max_by_key(|&i| (counts[i], std::cmp::Reverse(i)))
      .unwrap_or(ns.saturating_sub(1));
    nets.own_gate_is(net, best);
    best
  });
  // (the rule's pick is known once the cells are counted: its words come with a second look at them, at this one fetch)
  if known.is_none() {
    parts = over(Some(g));
  }
  d.gate = g;
  d.ones = parts.into_iter().flat_map(|p| p.ones).collect();
  d.counts = counts;
  d.by_state = vec![(0, 0); 256];
  for (cells, ones) in d.cells.as_chunks::<32>().0.iter().zip(&d.ones) {
    // (most words of most universes)
    if cells.iter().all(|&c| c == 0) {
      d.by_state[0].0 += 32;
      d.by_state[0].1 += ones.count_ones() as u64;
      continue;
    }
    for (i, &s) in cells.iter().enumerate() {
      d.by_state[s as usize].0 += 1;
      d.by_state[s as usize].1 += (ones >> i & 1) as u64;
    }
  }
  d.live = d.by_state[1..].iter().map(|b| b.0).sum();
  d.took = t0.elapsed().as_secs_f64();
  d
}

impl App {
  /// The visuals open on the board or in windows of their own, in the board's order; while the
  /// screensaver plays, its own.
  pub fn open_visuals(&self) -> Vec<VisId> {
    self
      .layout
      .there()
      .iter()
      .filter(|p| p.seen())
      .filter_map(|p| match p.id {
        PanelId::Vis(v) => Some(v),
        _ => None,
      })
      .collect()
  }

  /// The fetch of a word's data: the cell cursor's word, where none is placed the word followed
  /// ([`Lively`]), or, `at` given, the word panels are locked on.
  fn word_overlay(&self, f: Fetch, at: Option<(i64, i64)>) -> Overlay {
    let nets = self.visuals.nets.clone();
    let lively = self.visuals.lively.clone();
    // a read in flight, and what the last asked was of: the data are handed on until new ones are
    // in, asked for where the word moved, or the generation did
    type Key = ((i64, i64), usize);
    let state = Mutex::new((None::<(WordRead, Key)>, None::<(u64, Key, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
    paced(self.visuals.pace.clone(), self.visuals.params.clone(), f, move |u, view, p, t| {
      let mut did = Did::Nothing;
      let follow = at.is_none() && p.follow;
      let (word, up) = match at {
        Some(a) => (a, p.held.iter().find(|h| h.0 == a).map_or(0, |h| h.1)),
        None if follow => (lively.lock().expect("lock poisoned").turn(u, p.around, view, p.on, p.running).unwrap_or(p.word), p.up),
        None => (p.word, p.up),
      };
      let (g, here) = (u.generation(), (word, up));
      let mut st = state.lock().expect("lock poisoned");
      let (pending, asked, last) = &mut *st;
      let took = |d: WordData| {
        if follow {
          lively.lock().expect("lock poisoned").saw((d.x0, d.y), d.word());
        }
        Arc::new(d) as Arc<dyn Any + Send + Sync>
      };
      // the read asked at an earlier cut, where it is in (the universe standing, at once)
      if let Some((r, k)) = pending.take() {
        if r.ready() || !p.running {
          *last = Some(took(r.finish(&nets)));
          did = Did::Fetched;
        } else {
          *pending = Some((r, k));
        }
      }
      let over = passed_over(&u.rule(), g, p.running, asked.as_ref().map(|a| &a.2));
      if pending.is_none() && !over && t.due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at))) {
        let r = WordRead::ask(u, word.0, word.1, up);
        if p.running {
          *pending = Some((r, here));
          did = if did == Did::Nothing { Did::Part } else { did };
        } else {
          *last = Some(took(r.finish(&nets)));
          did = Did::Fetched;
        }
        *asked = Some((g, here, crate::work::Stamp::now()));
      }
      (last.clone(), did)
    })
  }

  /// The step the memo's visuals show, followed at a frame's cut: another one is given to the thread that works
  /// its data out, once, and whether one was. None where that thread was not begun.
  pub(super) fn next_step(&self) -> Option<impl Fn(&ghl::Universe, bool) -> bool + Send + Sync + 'static> {
    use std::sync::atomic::Ordering;
    let aside = self.visuals.step_aside.clone()?;
    let (step, given) = (self.visuals.step_fetch.clone(), self.visuals.step_given.clone());
    Some(move |u: &ghl::Universe, running: bool| {
      let seen = step.lock().expect("lock poisoned").turn(u, running);
      let new = given.swap(seen.seq, Ordering::Relaxed) != seen.seq;
      if new {
        aside.give(seen);
      }
      new
    })
  }

  /// The fetches of the open visuals, as overlays of the library's that draw nothing.
  pub fn visual_overlays(&self) -> Vec<Overlay> {
    let mut v = Vec::new();
    if self.visuals.fetching.is_empty() {
      return v;
    }
    // (a frame begins, with its budget whole)
    let pace = self.visuals.pace.clone();
    v.push(Overlay::Custom(Arc::new(move |_, _| {
      pace.lock().expect("lock poisoned").begin();
      Layer { name: "vis:pace".into(), ..Default::default() }
    })));
    for f in &self.visuals.fetching {
      let (pace, params) = (self.visuals.pace.clone(), self.visuals.params.clone());
      match f {
        // (made on the frames' thread: `App::session_visuals`, `App::results_visuals`)
        Fetch::Session | Fetch::Logs | Fetch::Here => {}
        Fetch::Epochs => {
          // the last epoch's record, a few times a second while the run goes on: a read-back
          let kept = self.visuals.epochs.clone();
          let state = Mutex::new((None::<(u64, ghl::EngineKind, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(paced(pace, params, *f, move |u, _view, _p, t| {
            let mut did = Did::Nothing;
            let (g, holder) = (u.generation(), u.holder());
            let mut st = state.lock().expect("lock poisoned");
            let (asked, last) = &mut *st;
            if t.due(asked.as_ref().map(|(ag, ah, at)| (*ag != g, *ah != holder, *at))) {
              let mut kept = kept.lock().expect("lock poisoned");
              let d = super::vis_results::epoch_cost(u, &kept);
              if let Some(each) = d.each().filter(|_| d.why.is_none()) {
                kept.push(super::vis_results::EpochWas { generation: d.generation, side: d.side(), each });
                let over = kept.len().saturating_sub(super::vis_results::EPOCHS_KEPT);
                kept.drain(..over);
              }
              *last = Some(Arc::new(d) as Arc<dyn Any + Send + Sync>);
              *asked = Some((g, holder, crate::work::Stamp::now()));
              did = Did::Fetched;
            }
            (last.clone(), did)
          }))
        }
        Fetch::Rates => {
          // measured once, and again when the GPU's engines are ready: read then alone (an observer
          // brings a recursion in flight home)
          let state = Mutex::new((None::<u8>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(paced(pace, params, *f, move |u, _view, p, _t| {
            let mut did = Did::Nothing;
            let mut st = state.lock().expect("lock poisoned");
            if st.0 != Some(p.gpu) {
              let o = u.observer();
              let d = super::vis_results::RatesNow { generation: u.generation(), rule: u.rule().name().to_string(), cal: o.calibration(), floor: o.floor_table(), here: super::vis_results::OwnRates::Not(String::new()) };
              *st = (Some(p.gpu), Some(Arc::new(d)));
              did = Did::Fetched;
            }
            (st.1.clone(), did)
          }))
        }
        Fetch::Step => {
          // the step recorded last, as soon as it is another, to the thread that works it out
          let Some(next) = self.next_step() else { continue };
          v.push(paced(pace, params, *f, move |u, _view, p, _t| (None, if next(u, p.running) { Did::Fetched } else { Did::Nothing })))
        }
        Fetch::Table => {
          // a stretch of the table at a frame, until it is read through; begun again where the generation,
          // the level or the step whose nodes are marked is another
          let (step, table) = (self.visuals.step_fetch.clone(), self.visuals.table_fetch.clone());
          type Key = (u32, u64);
          let state = Mutex::new((None::<(u64, Key, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(paced(pace, params, *f, move |u, _view, p, t| {
            let mut did = Did::Nothing;
            let seen = step.lock().expect("lock poisoned").turn(u, p.running);
            let (g, here): (u64, Key) = (u.generation(), (p.level.max(u.base_tile_log2()), seen.seq));
            let mut st = state.lock().expect("lock poisoned");
            let (asked, last) = &mut *st;
            let mut table = table.lock().expect("lock poisoned");
            // (while another engine holds the state, the table as it was read last)
            if let Some((was, new)) = seen.held.and_then(|h| table.last(Some(h))) {
              return (Some(was as Arc<dyn Any + Send + Sync>), if new { Did::Fetched } else { Did::Nothing });
            }
            if table.begun() || t.due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, ak.0 != here.0 || (!p.running && *ak != here), *at))) {
              if !table.begun() {
                *asked = Some((g, here, crate::work::Stamp::now()));
              }
              // (a universe that stands makes no frame to go on at: read through at once)
              let within = if p.running { super::vis_memo::STRETCH } else { super::vis_memo::REHEARSE };
              did = match table.turn(u, here.0, &seen, within) {
                Some(d) => {
                  *last = Some(table.keep(d) as Arc<dyn Any + Send + Sync>);
                  Did::Fetched
                }
                None => Did::Part,
              };
            }
            (last.clone(), did)
          }))
        }
        Fetch::Node => {
          let (step, lively, node) = (self.visuals.step_fetch.clone(), self.visuals.lively.clone(), self.visuals.node_fetch.clone());
          type Key = (u32, super::vis_memo::NodeAt, u64);
          let state = Mutex::new((None::<(u64, Key, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(paced(pace, params, *f, move |u, view, p, t| {
            use super::vis_memo::NodeAt;
            let mut did = Did::Nothing;
            let seen = step.lock().expect("lock poisoned").turn(u, p.running);
            // the node picked, else the one the cell cursor is on; with no cursor, one that holds a word that
            // moves, kept whatever the pointer does
            let mut node = node.lock().expect("lock poisoned");
            let at = match (p.node, p.cursor) {
              (Some((l, id)), _) => NodeAt::Id(l, id),
              (None, Some((x, y))) => {
                node.placed((x, y));
                NodeAt::Cell(x, y)
              }
              (None, None) => {
                let (x, y) = node.cell(|| lively.lock().expect("lock poisoned").turn(u, p.around, view, On::Elsewhere, p.running).unwrap_or(p.word));
                NodeAt::Cell(x, y)
              }
            };
            let level = p.level.max(u.base_tile_log2());
            // (one a step asked for is as that step had it, however far the run went on since)
            let of_step = node.of_step();
            let (g, here): (u64, Key) = (if of_step { 0 } else { u.generation() }, (level, at, seen.seq));
            let mut st = state.lock().expect("lock poisoned");
            let (asked, last) = &mut *st;
            if let Some((was, new)) = seen.held.and_then(|h| node.last(Some(h))) {
              return (Some(was as Arc<dyn Any + Send + Sync>), if new { Did::Fetched } else { Did::Nothing });
            }
            if t.due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at))) {
              *last = Some(node.keep(super::vis_memo::node(u, view, level, at, &seen)) as Arc<dyn Any + Send + Sync>);
              *asked = Some((g, here, crate::work::Stamp::now()));
              did = Did::Fetched;
            }
            (last.clone(), did)
          }))
        }
        Fetch::Word => v.push(self.word_overlay(*f, None)),
        Fetch::WordAt(x, y) => v.push(self.word_overlay(*f, Some((*x, *y)))),
        Fetch::Lut | Fetch::Rows => {
          // (the same copy, each for the thread that works its data out)
          let (lut, rows) = (self.visuals.lut_aside.clone().filter(|_| *f == Fetch::Lut), self.visuals.rows_aside.clone().filter(|_| *f == Fetch::Rows));
          let state = Mutex::new((None::<ViewRead>, None::<(u64, Option<ghl::Rect>, crate::work::Stamp)>));
          v.push(paced(pace, params, *f, move |u, view, p, t| {
            let mut did = Did::Nothing;
            let give = |j: CellsJob| match (&lut, &rows) {
              (Some(a), _) => a.give(j),
              (_, Some(a)) => a.give(j),
              _ => {}
            };
            let room = || lut.as_ref().is_some_and(|a| p.room(a)) || rows.as_ref().is_some_and(|a| p.room(a));
            let (g, r) = (u.generation(), p.area.or_else(|| view_rect(p.around, view)));
            let mut st = state.lock().expect("lock poisoned");
            let (pending, asked) = &mut *st;
            // the cells read at an earlier cut go to the thread beside the run, once they are in; its
            // result is picked up by the app as it is ready (`App::take_visuals`)
            if let Some(rd) = pending.take_if(|rd| rd.ready() || !p.running) {
              give(Ok(rd));
              did = Did::Fetched;
            }
            // (and none are asked for before it has time for them)
            if pending.is_none() && room() && t.due(asked.as_ref().map(|(ag, ar, at)| (*ag != g, *ar != r, *at))) {
              let done = match r {
                None => {
                  give(Err((p.none_to_read(), g)));
                  true
                }
                Some(rect) => {
                  let rd = ViewRead::ask(u, rect);
                  if p.running {
                    *pending = Some(rd);
                    false
                  } else {
                    give(Ok(rd));
                    true
                  }
                }
              };
              did = if done || did == Did::Fetched { Did::Fetched } else { Did::Part };
              *asked = Some((g, r, crate::work::Stamp::now()));
            }
            (None, did)
          }))
        }
        Fetch::Cells => {
          // plain cells' tiles are the host's, read at the cut; the selection's cells come when
          // whatever holds the state has them, and their data are made beside the run: they are
          // picked up by the app as they are ready (`App::take_visuals`)
          type Key = (Option<(ghl::Rect, bool)>, Option<ghl::Rect>, bool, Option<(i64, i64)>, Option<(i64, i64)>, (bool, bool));
          let fetch = super::vis_eng::CellsFetch::new(self.visuals.tile_follow.clone(), self.visuals.cells.clone(), self.visuals.wake.clone());
          let state = Mutex::new((fetch, None::<(u64, Key, crate::work::Stamp)>));
          v.push(paced(pace, params, *f, move |u, view, p, t| {
            let (g, here): (u64, Key) = (u.generation(), (p.sel, p.bbox, p.sel_follow, p.cursor, p.on.cell(), (p.sel_open, p.sel_map)));
            let mut st = state.lock().expect("lock poisoned");
            let (fetch, asked) = &mut *st;
            let mut did = fetch.turn(p.running);
            if !fetch.waits() && t.due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at))) {
              let next = fetch.ask(u, p, view.rect());
              did = if did == Did::Fetched { did } else { next };
              *asked = Some((g, here, crate::work::Stamp::now()));
            }
            (None, did)
          }))
        }
        Fetch::Events => {
          // (asked anew where the view moved or the picture asked for grew: the list is the engine's,
          // at the cut)
          let palette = self.linear_palette();
          let pattern = self.doc.name.clone();
          type Key = (ghl::Rect, (usize, usize));
          let state = Mutex::new((None::<(u64, Key, crate::work::Stamp)>, None::<Arc<dyn Any + Send + Sync>>));
          v.push(paced(pace, params, *f, move |u, view, p, t| {
            let mut did = Did::Nothing;
            let r = p.area.unwrap_or_else(|| view.rect());
            let (g, here): (u64, Key) = (u.generation(), (r, p.events_room));
            let mut st = state.lock().expect("lock poisoned");
            let (asked, last) = &mut *st;
            if t.due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at))) {
              *last = Some(Arc::new(super::vis_eng::events_read(u, &pattern, r, p.events_room, &palette)) as Arc<dyn Any + Send + Sync>);
              *asked = Some((g, here, crate::work::Stamp::now()));
              did = Did::Fetched;
            }
            (last.clone(), did)
          }))
        }
        Fetch::Lanes => {
          // a window asked where the dispatch shown has played (or the cursor's tile, or the
          // holder, changed), read at a later cut, stepped beside the run
          let Some(aside) = self.visuals.lanes_aside.clone() else { continue };
          let state = self.visuals.lanes_fetch.clone();
          let name = f.layer();
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let p = params.lock().expect("lock poisoned").clone();
            let middle = view_rect(p.around, view).map(|r| (r.x + (r.w / 2) as i64, r.y + (r.h / 2) as i64));
            if let Some(job) = state.lock().expect("lock poisoned").turn(u, p.cursor, p.lanes, p.on, middle, p.running, p.speed) {
              aside.give(job);
            }
            Layer { name: name.clone(), payload: None, ..Default::default() }
          })))
        }
        Fetch::View => {
          let Some(aside) = self.visuals.view_aside.clone() else { continue };
          let lively = self.visuals.lively.clone();
          type Key = (Option<ghl::Rect>, (i64, i64), Option<usize>);
          let state = Mutex::new((None::<(ViewRead, Key)>, None::<(u64, Key, crate::work::Stamp)>));
          v.push(paced(pace, params, *f, move |u, view, p, t| {
            let mut did = Did::Nothing;
            let g = u.generation();
            let word = if p.follow { lively.lock().expect("lock poisoned").turn(u, p.around, view, p.on, p.running).unwrap_or(p.word) } else { p.word };
            let here: Key = (p.area.or_else(|| view_rect(p.around, view)), word, p.gate);
            let mut st = state.lock().expect("lock poisoned");
            let (pending, asked) = &mut *st;
            let give = |cells: CellsJob, k: Key| aside.give(ViewJob { cells, word: k.1, gate: k.2, follow: p.follow });
            // (handed over, and asked for, as the table's entries are: above)
            if let Some((rd, k)) = pending.take_if(|(rd, _)| rd.ready() || !p.running) {
              give(Ok(rd), k);
              did = Did::Fetched;
            }
            let over = passed_over(&u.rule(), g, p.running, asked.as_ref().map(|a| &a.2));
            if pending.is_none() && !over && p.room(&aside) && t.due(asked.as_ref().map(|(ag, ak, at)| (*ag != g, *ak != here, *at))) {
              let done = match here.0 {
                None => {
                  give(Err((p.none_to_read(), g)), here);
                  true
                }
                Some(rect) => {
                  let rd = ViewRead::ask(u, rect);
                  if p.running {
                    *pending = Some((rd, here));
                    false
                  } else {
                    give(Ok(rd), here);
                    true
                  }
                }
              };
              did = if done || did == Did::Fetched { Did::Fetched } else { Did::Part };
              *asked = Some((g, here, crate::work::Stamp::now()));
            }
            (None, did)
          }))
        }
      }
    }
    v
  }

  /// What a visual plays of what it was handed, whether or not the universe goes on (Lanes' dispatch, a generation at a time,
  /// and its last generation's glow): since when, and for how many seconds. It plays once, and holds its last generation.
  pub(super) fn lanes_plays(&self) -> Option<(f64, f64)> {
    let plays = |g: &Got| {
      let d = g.data.downcast_ref::<super::vis_lanes::LanesData>().filter(|d| d.why.is_none())?;
      Some((g.at, (d.k as f64 + 1.0) / self.lanes_speed() as f64 + self.levels().fall as f64))
    };
    let live = self.visuals.got.get(&Fetch::Lanes).filter(|_| self.visuals.fetching.contains(&Fetch::Lanes) && self.visuals.still.is_none());
    live.and_then(plays).into_iter().chain(self.print_of(VisId::Lanes).and_then(|p| plays(&p.got))).reduce(|a, b| if a.0 > b.0 { a } else { b })
  }

  /// The least time between two fetches of `f` the settings of the visuals that read it leave: that of
  /// the one that asks most.
  pub(super) fn asked_every(&self, f: Fetch) -> std::time::Duration {
    use crate::vis_set::{RATE, RATES, RATES_SESSION, RATE_SESSION};
    let reads = |v: &VisId| self.fetch_of(*v) == Some(f) || Fetch::also(*v) == Some(f);
    let of = |v: VisId| match f {
      Fetch::Session | Fetch::Here => RATES_SESSION[self.settings.vis.get(v, &RATE_SESSION) as usize],
      _ => RATES[self.settings.vis.get(v, &RATE) as usize],
    };
    let least = self.open_visuals().into_iter().filter(reads).map(of).min_by(f64::total_cmp);
    match f {
      Fetch::Session | Fetch::Here => std::time::Duration::from_secs_f64(least.unwrap_or(super::vis_race::SES_EVERY)),
      Fetch::Epochs => std::time::Duration::from_secs_f64(least.unwrap_or(0.0).max(EPOCHS_EVERY)),
      _ => least.filter(|&s| s > RATES[0]).map_or(FETCH_EVERY, std::time::Duration::from_secs_f64),
    }
  }

  /// The generations a second Lanes plays its dispatch at.
  pub(super) fn lanes_speed(&self) -> i32 {
    self.settings.vis.get(VisId::Lanes, &crate::vis_set::SPEED)
  }

  /// The last step of detail a visual draws: the one its settings hold it at, else every one.
  pub(super) fn held_step(&self, v: VisId) -> usize {
    match self.settings.vis.get(v, &crate::vis_set::DETAIL) {
      0 => 3,
      k => k as usize - 1,
    }
  }

  /// The open visuals' fetches and what they read, after the board, a lock or the cursor changed:
  /// the session has both at once, and what they read first, so that a fetch begun reads the place
  /// its panel was opened for from its first cut on.
  pub(super) fn feed_visuals(&mut self) {
    let moved = self.visual_params();
    let begun = self.visuals_changed();
    let fetches: Vec<(Fetch, std::time::Duration)> = self.visuals.fetching.iter().map(|&f| (f, self.asked_every(f))).collect();
    self.visuals.pace.lock().expect("lock poisoned").open(self.frame_every().max(self.frame_interval * self.frame_parts), &fetches);
    // a universe that stands publishes no frame by itself: the session is asked for one, with the
    // fetches of the new place (one that runs fetches them with its next frame anyway); where only
    // the pointer moved, by the same fetches, so that those it does not concern read nothing again
    // (what the last step computed, over the cells, is worked out at the cut where it stands)
    let reads = !self.visuals.fetching.is_empty() || self.overlays.on(super::overlays::Ov::Outcomes) && moved == Moved::More;
    // (a step that lasts is a run here as well: its own cuts fetch, and to begin the fetches anew at each move of the view would lose
    // what they wait for)
    let runs = self.visuals.params.lock().expect("lock poisoned").running;
    if moved != Moved::No && !begun && reads && !runs {
      match moved {
        Moved::Pointer => self.session.set_overlays(self.visuals.asked.clone()),
        _ => self.ask_overlays(),
      }
    }
  }

  /// The fetches the open visuals need, after the board changed: the session is asked for the new
  /// list where it differs, and whether it was.
  fn visuals_changed(&mut self) -> bool {
    let fed: Vec<(VisId, Fetch)> = self.open_visuals().into_iter().filter_map(|v| self.fetch_of(v).map(|f| (v, f))).collect();
    // (a gate picked is marked in the viewport whatever is open: its cells are counted for that)
    // (and a node's places likewise)
    let picks = (self.marks.picks.gate.is_some(), self.marks.picks.node.is_some());
    if fed == self.visuals.fed && picks == self.visuals.fed_picks {
      return false;
    }
    self.visuals.fed_picks = picks;
    let (gate, node) = picks;
    let mut want: Vec<Fetch> = fed.iter().flat_map(|&(v, f)| [f].into_iter().chain(Fetch::also(v))).chain(gate.then_some(Fetch::View)).chain(node.then_some(Fetch::Node)).collect();
    want.sort();
    want.dedup();
    // a panel locked, or let follow the cursor again, goes on from what it showed until its own
    // fetch has new data: the same word, with its history
    for &(v, f) in &fed {
      let before = self.visuals.fed.iter().find(|o| o.0 == v).map(|o| o.1).filter(|&o| o != f);
      // (where the fetch it goes to is another panel's already, its data are as new)
      if let Some(o) = before.filter(|_| !self.visuals.fetching.contains(&f)) {
        if let Some(g) = self.visuals.got.get(&o).cloned() {
          self.visuals.got.insert(f, g);
        }
        if let Some(k) = self.visuals.kept.get(&o).cloned() {
          self.visuals.kept.insert(f, k);
        }
      }
    }
    self.visuals.fed = fed;
    let begun = want != self.visuals.fetching;
    if begun {
      if want.contains(&Fetch::View) && self.visuals.view_aside.is_none() {
        let (nets, lively) = (self.visuals.nets.clone(), self.visuals.lively.clone());
        self.visuals.view_aside = Some(Arc::new(crate::work::Aside::new("visuals: the cells in view", self.visuals.wake.clone(), move |job: ViewJob, beside| {
          eval_view(job, beside, crate::work::aside_threads(), &nets, &lively)
        })));
      }
      if want.contains(&Fetch::Lut) && self.visuals.lut_aside.is_none() {
        self.visuals.lut_aside = Some(Arc::new(crate::work::Aside::new("visuals: a table's entries", self.visuals.wake.clone(), eval_lut)));
      }
      if want.contains(&Fetch::Rows) && self.visuals.rows_aside.is_none() {
        let met = self.visuals.rows_met.clone();
        self.visuals.rows_aside =
          Some(Arc::new(crate::work::Aside::new("visuals: the rows of the rule's table", self.visuals.wake.clone(), move |job: CellsJob, beside| super::vis_table::eval_rows(job, beside, crate::work::aside_threads(), &met))));
      }
      if want.contains(&Fetch::Step) {
        // (the step as it is now is worked out again for a visual opened now)
        self.visuals.begin_steps();
        self.visuals.step_given.store(0, std::sync::atomic::Ordering::Relaxed);
      }
      if want.contains(&Fetch::Lanes) && self.visuals.lanes_aside.is_none() {
        let leaf = super::vis_lanes::LeafCache::default();
        self.visuals.lanes_aside = Some(Arc::new(crate::work::Aside::new("visuals: a workgroup's lanes", self.visuals.wake.clone(), move |job, _| super::vis_lanes::work(job, &leaf))));
      }
      self.visuals.fetching = want;
      self.visuals.got.retain(|f, _| self.visuals.fetching.contains(f));
      // (what was kept of the word followed goes on when a visual of it is opened again; a lock's
      // ends with the lock)
      self.visuals.kept.retain(|f, _| *f == Fetch::Word || self.visuals.fetching.contains(f));
      if !self.visuals.fetching.contains(&Fetch::Cells) {
        // (nor are data of before their visuals were closed any for when one is opened again)
        self.visuals.cells = Default::default();
      }
      self.overlays_changed();
    }
    begun
  }

  /// Whether the pointer is on a visual's panel, in the window or in one of its own.
  fn reads_visual(&self) -> bool {
    let here = self.pointer.and_then(|p| self.layout.panel_at(p)).map(|b| b.id);
    let own = self.over.filter(|&id| self.settings.board.panel(id).shown == Shown::Undocked);
    matches!(here.or(own), Some(PanelId::Vis(_)))
  }

  /// What the fetches read now: the word under the cursor (as placed: its cell's state is read
  /// where the engines are at home, which a long flight keeps waiting), as many rows as the
  /// largest open step draws. What became of it.
  fn visual_params(&mut self) -> Moved {
    let cursor = self.cursor;
    let word = cursor.unwrap_or_else(|| self.visuals.params.lock().expect("lock poisoned").word);
    let mut up = 0;
    let mut held: Vec<((i64, i64), usize)> = Vec::new();
    for p in self.layout.there().iter().filter(|p| p.seen()) {
      let PanelId::Vis(v) = p.id else { continue };
      let rows = rows_of(v, p.step, &self.settings.vis);
      match self.fetch_of(v) {
        Some(Fetch::WordAt(x, y)) => match held.iter_mut().find(|h| h.0 == (x, y)) {
          Some(h) => h.1 = h.1.max(rows),
          None => held.push(((x, y), rows)),
        },
        _ => up = up.max(rows),
      }
    }
    let area = self.visuals.params.lock().expect("lock poisoned").area;
    let gate = self.marks.picks.gate;
    // (a step that lasts is a run while it does: what its cuts read is held to a run's budget, and made beside it)
    let st = self.session.status();
    let running = st.running || st.pending_steps > 0 && self.steps_since.is_some_and(|t| self.now - t >= LASTS);
    let flat_out = running && !matches!(self.asked, Asked::PerSecond(e) if st.rate >= 0.9 * (2f64).powi(e));
    let bbox = self.bbox.and_then(|(b, _)| b);
    let around = self.frame_box().filter(|_| self.follow.is_some()).or(bbox);
    // with no cell cursor (placed by a click, or by keys), what is under the pointer is followed, or
    // the busiest in view
    let follow = cursor.is_none();
    let followed = self.visuals.fetching.iter().any(|f| matches!(f, Fetch::Word | Fetch::View | Fetch::Cells | Fetch::Lanes));
    let on = match self.pointed {
      _ if !follow || !followed => On::Elsewhere,
      Some((x, y)) => On::Cell(x.div_euclid(32) * 32, y),
      None if self.reads_visual() => On::Panel,
      None => On::Elsewhere,
    };
    // Selection's rectangle, where it is open: the one it is locked on, else the one selected
    // (`edit.select`), else the cell cursor's tile, else the one followed
    let selection = |p: &&crate::layout::PanelBox| p.id == PanelId::Vis(VisId::Selection) && p.seen();
    let sel_open = self.layout.there().iter().any(|p| selection(&p));
    // (as the main window's drawing has it, it does not say where its rectangle lies)
    let sel_map = self.layout.there().iter().filter(selection).any(|p| p.vis_step() != crate::vis::DRAWN) && self.settings.vis.get(VisId::Selection, &crate::vis_set::SEL_WHERE) != 0;
    let sel = if sel_open {
      let locked = self.lock_of(VisId::Selection).map(|l| (l.rect(), l == Lock::tile(l.x, l.y)));
      locked.or_else(|| self.selected.filter(|r| r.w > 0 && r.h > 0).map(|r| (r, r == Lock::tile(r.x, r.y).rect()))).or_else(|| cursor.map(|(x, y)| (Lock::tile(x, y).rect(), true)))
    } else {
      None
    };
    let sel_follow = sel_open && sel.is_none();
    // (the largest picture an open Events draws: a maximized one's)
    let events_room = self
      .layout
      .there()
      .iter()
      .filter(|p| p.id == PanelId::Vis(VisId::Events) && p.seen())
      .map(|p| super::vis_eng::EVENTS_ROOM[if p.shown == Shown::Max { 3 } else { p.step.min(3) }])
      .max_by_key(|r| r.0 * r.1)
      .unwrap_or((0, 0));
    let lanes = self.lock_of(VisId::Lanes).map(|l| l.middle());
    let gpu = match self.session.status().gpu {
      ghl::live::GpuState::None => 0,
      ghl::live::GpuState::Compiling => 1,
      ghl::live::GpuState::Ready { .. } => 2,
      ghl::live::GpuState::Failed(_) => 3,
    };
    if self.cursor != self.marks.node_from && self.cursor.is_some() {
      self.marks.picks.node = None;
    }
    let (level, node) = (self.settings.overlays.nodes_level, self.marks.picks.node);
    let want = Params { word, follow, on, up, held, lanes, gate, area, running, flat_out, bbox, around, sel, sel_follow, cursor, sel_open, sel_map, events_room, speed: self.lanes_speed(), gpu, level, node };
    let mut g = self.visuals.params.lock().expect("lock poisoned");
    let moved = match *g == want {
      true => Moved::No,
      false if (Params { on: want.on, ..g.clone() }) == want => Moved::Pointer,
      false => Moved::More,
    };
    *g = want;
    moved
  }

  /// The session as Holder and Races draw it: its status noted twenty times a second, the races
  /// that came with the frame kept, and where one of them is open, handed to it as often (the
  /// session's status is read so often; time moves the pictures where nothing runs). A session
  /// pinned (`Visuals::session_pin`) is handed as it is.
  pub(super) fn session_visuals(&mut self, frame: &ghl::live::Frame) {
    use super::vis_race::SesData;
    use std::sync::atomic::Ordering;
    let now = self.now;
    // another session (another pattern): what was kept is of the one before. (A rewind is not: the
    // session's status is the wall's, and the universe's races go on being counted.)
    if self.epoch != self.visuals.session_begun || self.visuals.session.began == 0.0 && self.visuals.session.points.is_empty() {
      self.visuals.session_begun = self.epoch;
      self.visuals.session.begin(self.started);
      self.visuals.race_seen.store(0, Ordering::Relaxed);
      self.visuals.epochs.lock().expect("lock poisoned").clear();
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
        self.visuals.got.insert(Fetch::Session, Got { data: d, before: None, generation, at: now, took: self.visuals.pin.unwrap_or(0.0), derived: None, aside: None, rhythm: None, stale: 0.0 });
      }
      return;
    }
    // (a universe that stands: its status is what it was, and time alone moves no picture of it)
    if !self.stood() || self.visuals.session.points.back().is_none_or(|p| p.at < self.stands.unwrap_or(0.0)) {
      self.visuals.session.note(&st, now);
    }
    // the Engines panel's rows: the chrome drawn again where one of them says something new
    if self.settings.board.panel(PanelId::Engines).shown.shows(PanelId::Engines) {
      let rows = super::vis_race::engine_rows(&self.visuals.session, &self.dial_circuit(&st), &st.gpu);
      if rows != self.visuals.engine_rows {
        self.visuals.engine_rows = rows;
        self.chrome_dirty = true;
      }
    }
    if !self.visuals.fetching.contains(&Fetch::Session) {
      return;
    }
    let every = self.asked_every(Fetch::Session).as_secs_f64();
    // (once more when it has come to stand, whatever pace is set, and then not again till something goes on)
    let last = self.stands.map(|t| t + super::rest::STOOD);
    let due = self.visuals.got.get(&Fetch::Session).is_none_or(|_| match last {
      Some(t) if now >= t => self.visuals.session_at < t,
      _ => now - self.visuals.session_at >= every - 1e-9 || now < self.visuals.session_at,
    });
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
      Got { data: Arc::new(data), before: prev.map(|g| g.data), generation: st.generation, at: now, took, derived: None, aside: None, rhythm: None, stale: 0.0 },
    );
  }

  /// The visuals' data that came with `frame`, and the run's point of it. (Taken while the visuals
  /// are held still too: what they keep of the run has no gap, `still`.)
  pub(super) fn take_visuals(&mut self, frame: &ghl::live::Frame) {
    self.note_viewport(frame.generation);
    // (a test's picture holds the run's log as it holds what the fetches took)
    if frame.seq != self.visuals.run_seen && self.visuals.pin.is_none() {
      self.visuals.run_seen = frame.seq;
      if let Some(p) = frame.layers.iter().find(|l| l.name == super::vis_eng::RUN_LAYER).and_then(|l| l.payload.as_ref()).and_then(|d| d.downcast_ref::<super::vis_eng::RunPoint>()) {
        let mut p = *p;
        p.at = self.now;
        self.visuals.run.note(p);
        self.visuals.run_shared = None;
      }
    }
    if frame.seq != self.visuals.seen {
      self.visuals.seen = frame.seq;
      for l in &frame.layers {
        // (a frame made before the last change of what is fetched: a visual closed since, or a word
        // panels were locked on)
        let Some(id) = Fetch::of_layer(&l.name).filter(|f| self.visuals.fetching.contains(f)) else { continue };
        self.visuals.fetch_costs.entry(id).or_default().session.add(l.took.as_secs_f64() * 1e3);
        // (a fetch's turns together, and not the last alone)
        let whole = self.visuals.pace.lock().expect("lock poisoned").last(id);
        let took = self.visuals.pin.unwrap_or(whole.unwrap_or(l.took).as_secs_f64());
        match l.payload.clone() {
          Some(data) if id == Fetch::Rates => self.engines_rates(data, took),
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
      (Fetch::Rows, self.visuals.rows_aside.as_ref().and_then(|a| a.latest()).map(|d| d as Arc<dyn Any + Send + Sync>)),
      (Fetch::Lanes, self.visuals.lanes_aside.as_ref().and_then(|a| a.latest()).map(|d| d as Arc<dyn Any + Send + Sync>)),
      (Fetch::Step, self.visuals.step_aside.as_ref().and_then(|a| a.latest()).map(|d| d as Arc<dyn Any + Send + Sync>)),
      (Fetch::Cells, self.visuals.cells.lock().expect("lock poisoned").data().map(|d| d as Arc<dyn Any + Send + Sync>)),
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
    let data = match (self.visuals.pin, data.downcast_ref::<super::vis_memo::StepData>()) {
      (Some(p), Some(d)) => Arc::new(d.pinned(p)) as Arc<dyn Any + Send + Sync>,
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
        .or_else(|| data.downcast_ref::<RowsData>().map(|d| (d.generation, d.took)))
        .or_else(|| data.downcast_ref::<super::vis_memo::StepData>().map(|d| (d.generation, d.took)))
        .or_else(|| data.downcast_ref::<super::vis_lanes::LanesData>().map(|d| (d.generation, d.took)))
        .or_else(|| data.downcast_ref::<super::vis_eng::CellsData>().filter(|d| d.took > 0.0).map(|d| (d.generation, d.took)));
      // (a window of Lanes read anew, of the same generation or not, plays from its first)
      let replay = data.downcast_ref::<super::vis_lanes::LanesData>().is_some_and(|d| {
        self.visuals.got.get(&id).and_then(|g| g.data.downcast_ref::<super::vis_lanes::LanesData>()).is_none_or(|o| o.seq != d.seq)
      });
      let generation = aside
        .map(|a| a.0)
        .or_else(|| data.downcast_ref::<WordData>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_eng::CellsData>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_eng::EventsData>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_results::EpochCost>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_results::RatesNow>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_memo::TableData>().map(|d| d.generation))
        .or_else(|| data.downcast_ref::<super::vis_memo::NodeData>().map(|d| d.generation))
        .unwrap_or(frame_generation);
      let aside_took = aside.map(|a| self.visuals.pin.unwrap_or(a.1));
      if self.visuals.got.get(&id).is_some_and(|g| Arc::ptr_eq(&g.data, &data)) {
        // the same result again: only what fetching it took on the session's thread is new
        self.visuals.got.took(id, took);
        return;
      }
      let now = self.now;
      let c = self.visuals.fetch_costs.entry(id).or_default();
      c.results += 1;
      c.first.get_or_insert(now);
      c.last = now;
      if let Some(a) = aside {
        c.aside.add(a.1 * 1e3);
      }
      // how often they come while the run moves, and how far the viewport was past the last ones
      let running = self.session.status().running;
      // (from data that came while it moved to the next: not over the time it stood between)
      let came = self.visuals.came_at.insert(id, (self.visuals.viewport_frames, running)).filter(|c| c.1);
      let frames = self.visuals.viewport_frames.saturating_sub(came.map_or(0, |c| c.0)) as f64;
      let past = self.visuals.got.get(&id).map_or(0.0, |g| self.visuals.past(g.generation, now));
      // (a test's picture holds the rate of what is worked out beside the run, as it holds the costs)
      let held = Rhythm { every: 1.0 / 60.0, frames: 8.0 };
      let rhythm = |g: &Got| match g.rhythm {
        _ if self.visuals.pin.is_some() => aside.map(|_| held),
        r if !running || came.is_none() => r,
        Some(r) => Some(r.with(now - g.at, frames)),
        None => Some(Rhythm { every: now - g.at, frames }),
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
          let (r, stale) = (rhythm(g), if running { g.stale + Rhythm::weight(now - g.at) * (past - g.stale) } else { 0.0 });
          let before = Some(std::mem::replace(&mut g.data, data));
          *g = Got { data: g.data.clone(), before, generation, at: now, took, derived: None, aside: aside_took, rhythm: r, stale };
        }
        None => {
          let rhythm = aside.and(self.visuals.pin).map(|_| held);
          self.visuals.got.insert(id, Got { data, before: None, generation, at: now, took, derived: None, aside: aside_took, rhythm, stale: 0.0 });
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
      // the steps recorded along the run, and the node looked at in each of them
      if id == Fetch::Step {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<super::vis_memo::StepData>() {
            self.visuals.step_log.note(d);
          }
          g.derived = Some(Arc::new(self.visuals.step_log.clone()));
        }
      }
      if id == Fetch::Table {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<super::vis_memo::TableData>() {
            self.visuals.table_log.note(d);
          }
          g.derived = Some(Arc::new(self.visuals.table_log.clone()));
        }
      }
      if id == Fetch::Node {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<super::vis_memo::NodeData>() {
            self.visuals.node_log.note(d);
          }
          g.derived = Some(Arc::new(self.visuals.node_log.clone()));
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
      if matches!(id, Fetch::Word | Fetch::WordAt(..)) {
        if let Some(g) = self.visuals.got.get_mut(&id) {
          if let Some(d) = g.data.downcast_ref::<WordData>() {
            let k = self.visuals.kept.entry(id).or_default();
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

  /// What the frames' thread draws of the visuals in the main window: those open or maximized, or
  /// where one of them covers the others, that one; while the screensaver plays, its own, as far
  /// as each has come.
  pub fn visual_draws(&self) -> Vec<VisDraw> {
    let drawn = |p: &&crate::layout::PanelBox| matches!(p.shown, Shown::Open | Shown::Max) && (self.clean || !self.hidden(p.id));
    self.layout.there().iter().filter(drawn).filter_map(|p| self.visual_draw(p)).filter(|d| d.alpha > 0.0).collect()
  }

  /// What the thread of an undocked visual's window draws in it.
  pub fn window_draw(&self, id: PanelId) -> Option<VisDraw> {
    self.layout.panels.iter().find(|p| p.id == id && p.shown == Shown::Undocked).and_then(|p| self.visual_draw(p))
  }

  pub(super) fn visual_draw(&self, p: &crate::layout::PanelBox) -> Option<VisDraw> {
    let PanelId::Vis(id) = p.id else { return None };
    let (got, also) = self.shown_of(id);
    let (print, printed) = (self.print_draw(id), self.print_of(id));
    let (got, also) = printed.map_or((got, also), |p| (Some(&p.got), p.also.as_ref()));
    let still = self.visuals.still.is_some() && print.is_none();
    let [padlock, flake] = crate::compose::vis::head_marks(p);
    let head = match (still, self.lock_of(id).is_some() || print.is_some()) {
      (true, _) => flake.min.x,
      (false, true) => padlock.min.x,
      (false, false) => p.rect.max.x,
    };
    // (in the middle, what the universe's corner leaves of it)
    let c = self.layout.corner.filter(|c| c.id == p.id);
    let (rect, step) = c.map_or((p.rect, p.vis_step()), |c| (c.visual, c.step));
    let corner = c.map(|c| crate::compose::vis::CornerDraw { cells: c.cells, head: c.head, scale: self.view.scale.describe(), column_ends: c.column_ends });
    Some(VisDraw {
      id,
      rect,
      step,
      got: got.cloned(),
      also: also.cloned(),
      still,
      head,
      corner,
      viewport: printed.map_or(self.visuals.viewport, |p| p.got.generation),
      // (while another engine holds the state, the memo's are of before it: said in their foot)
      behind: self.behind(id).filter(|_| !got.is_some_and(|g| crate::compose::vis::memo::held_by(g).is_some())),
      alpha: self.vis_alpha(id),
      lit: self.lit_of(id),
      picks: self.picks_in(id),
      terms: self.reading_visual() == Some(id),
      focus: self.focus_mark() == Some(super::Focus::Universe),
      over: self.over_of(id),
      own: self.settings.vis.own(id),
      empty: self.empty_of(id),
      taken: if print.is_some() { printed.and_then(|p| p.taken.clone()) } else { self.visuals.taken.clone().filter(|_| id == VisId::Transitions) },
      print,
    })
  }
}

/// The least time between two reads of the GPU's last epoch while the run goes on (seconds).
pub const EPOCHS_EVERY: f64 = 0.25;

/// The seconds of the viewport's generations kept: longer than any fetch waits.
const VIEWPORT_KEPT: f64 = 10.0;

impl Visuals {
  /// What was read of a universe's memo, and the thread that works on it, begun afresh for another universe.
  pub(super) fn forget_memo(&mut self) {
    (self.step_fetch, self.step_given, self.step_log) = Default::default();
    (self.table_fetch, self.table_log, self.node_fetch, self.node_log, self.ids_seen) = Default::default();
    if let Some(a) = self.step_aside.take() {
      drop(a);
      self.begin_steps();
    }
    for f in [Fetch::Step, Fetch::Table, Fetch::Node] {
      self.got.remove(&f);
    }
  }

  /// The thread that works a step's data out, begun with the first that asks for them.
  pub(super) fn begin_steps(&mut self) {
    if self.step_aside.is_none() {
      self.step_aside = Some(Arc::new(crate::work::Aside::new("visuals: a step of the recursion", self.wake.clone(), |job, _| super::vis_memo::work(job))));
    }
  }

  /// For how long, at `now`, the viewport has been past generation `g`: none while it shows it, or one
  /// before it.
  pub fn past(&self, g: u64, now: f64) -> f64 {
    let first = self.viewport_log.iter().rev().take_while(|v| v.1 > g).last();
    first.map_or(0.0, |v| (now - v.0).max(0.0))
  }
}

impl App {
  /// The generation the viewport shows, noted with the time it first did.
  fn note_viewport(&mut self, g: u64) {
    let v = &mut self.visuals;
    v.viewport = g;
    if v.viewport_log.back().is_some_and(|l| l.1 == g) {
      return;
    }
    // (a run gone back, or another pattern: what is before is of no use to it)
    if v.viewport_log.back().is_some_and(|l| l.1 > g) {
      v.viewport_log.clear();
    }
    v.viewport_frames += 1;
    v.viewport_log.push_back((self.now, g));
    while v.viewport_log.len() > 2 && self.now - v.viewport_log[1].0 > VIEWPORT_KEPT {
      v.viewport_log.pop_front();
    }
  }

  /// For how long the viewport has been past a visual's data, where that is longer than keeping up
  /// allows ([`KEEPS_UP`]): what it was as the last data came, or longer already. Of the data of a run
  /// alone: Film's are of the generations it kept, the timings' of a copy, Lanes' of a dispatch it
  /// plays.
  fn behind(&self, v: VisId) -> Option<f64> {
    let f = self.fetch_of(v).filter(|f| !matches!(f, Fetch::Session | Fetch::Lanes | Fetch::Logs | Fetch::Here | Fetch::Epochs | Fetch::Rates | Fetch::Step | Fetch::Table))?;
    if self.visuals.still.is_some() || self.visuals.pin.is_some() || !self.session.status().running {
      return None;
    }
    let g = self.visuals.got.get(&f)?;
    let s = self.visuals.past(g.generation, self.now).max(g.stale);
    // (to a tenth of a second, which a reading that wavers does not leave)
    (s > KEEPS_UP).then(|| (s * 10.0).ceil() / 10.0)
  }

  /// The visuals' pictures: the rule's icons at Golly's sizes of 7, 15 and 31 pixels, a row a
  /// size, each state at `state × size` across, painted as the drawings paint them
  /// (ui/tools/mock_vis.py, `pack_icons`): an icon of greys in its state's colour, one of colours
  /// as it is; black and empty pixels clear. Under them, as many rows again for each other rule that a
  /// visual is printed of. Made again only when the rules change.
  pub fn vis_pics(&mut self) -> Option<Arc<crate::compose::vis::Pics>> {
    use crate::compose::vis::{Icons, Pics};
    let others = self.printed_rules();
    // (the rule open is this universe's, whatever another of its name had: [`App::palette`])
    let key = format!("{}\n{}", self.epoch, std::iter::once(&self.doc.rule).chain(&others).map(|r| r.name()).collect::<Vec<_>>().join("\n"));
    if let Some((k, p)) = &self.visuals.pics {
      if *k == key {
        return Some(p.clone());
      }
    }
    let rules: Vec<&ghl::Rule> = std::iter::once(&self.doc.rule).chain(&others).collect();
    let w = rules.iter().filter(|r| r.icons().is_some()).map(|r| r.states().min(256) * 31).max()?;
    let mut rgba = Vec::new();
    let of: Vec<Vec<(u32, u32)>> = rules.iter().map(|r| icon_rows(r, &self.settings.palettes.of(r), w, &mut rgba)).collect();
    let h = rgba.len() as u32 / (4 * w);
    let named = others.iter().zip(&of[1..]).map(|(r, rows)| (r.name().to_string(), Icons::of(w, h, rows))).collect();
    let p = Arc::new(Pics { key: key.clone(), w, h, rgba, rows: of[0].clone(), others: named });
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

/// A rule's icons painted in its states' colours under what `rgba` holds already, `w` pixels across, a row a size: each size and
/// the row it starts at. None for a rule without icons.
fn icon_rows(rule: &ghl::Rule, palette: &[[u8; 4]], w: u32, rgba: &mut Vec<u8>) -> Vec<(u32, u32)> {
  let Some(icons) = rule.icons() else { return Vec::new() };
  let states = rule.states().min(256);
  let mut rows = Vec::new();
  for z in [7u32, 15, 31].into_iter().filter(|&z| icons.fitting(z).is_some_and(|s| s.size() == z)) {
    let y0 = rgba.len() as u32 / (4 * w);
    rgba.resize(((y0 + z) * w * 4) as usize, 0);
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
  }
  rows
}

/// Whether a visual is built: its data are fetched and it is drawn.
pub fn fetches(v: VisId) -> bool {
  Fetch::of(v).is_some()
}

#[cfg(test)]
mod rhythm_tests {
  use super::Rhythm;

  #[test]
  fn a_rhythm_is_how_many_come_in_a_time_and_follows_a_change_within_seconds() {
    // forty a second, in pairs: a hundredth of a second, then four
    let mut r = Rhythm { every: 0.1, frames: 10.0 };
    for k in 0..200 {
      let dt = if k % 2 == 0 { 0.01 } else { 0.04 };
      r = r.with(dt, dt * 500.0);
    }
    assert_eq!(r.hertz(), Some(40), "{r:?}");
    assert!((r.frames - 12.5).abs() < 1.0, "{r:?}");
    // then twice a second: said so after three seconds
    for _ in 0..6 {
      r = r.with(0.5, 250.0);
    }
    assert_eq!(r.hertz(), Some(2), "{r:?}");
    // and with every frame of the run, none
    for _ in 0..100 {
      r = r.with(0.016, 1.0);
    }
    assert_eq!(r.hertz(), None, "{r:?}");
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// spec: vis.live
  #[test]
  fn a_fetch_passed_over_for_want_of_room_has_its_turn_in_a_slow_run() {
    let ms = std::time::Duration::from_millis;
    let t = |may| Turn { running: true, every: ms(20), may };
    // at a fast run's cuts it waits for one with room, for as long again as the time between two of it
    assert!(t(true).in_turn(ms(20)) && !t(false).in_turn(ms(20)) && !t(false).in_turn(ms(39)));
    // at the cuts of a slow one, which all have the same fetches due, no longer
    assert!(t(false).in_turn(ms(250)));
    assert!(!t(true).in_turn(ms(19)), "nor sooner than it is made at all");
  }
}
