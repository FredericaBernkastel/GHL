//! Introspection: the engine's own data structures and counters, read while it runs (paper's
//! overview figure, live). Three kinds of data at three costs:
//!
//! * **counters**, published once per epoch as an immutable [`Sample`] and kept in a ring as
//!   history: always on;
//! * **maps** (IDs, the outcome of the last sweep, the engine per region, memo slots): answered at
//!   once when the universe is not stepping, else at its next epoch boundary ([`Pending`]);
//! * **traces**: one step wave by wave ([`StepTrace`]), recorded by the engine as it steps; and one
//!   step of a universe that runs, window by window ([`StepRecord`]), recorded when it is asked for.
//!
//! Debug data are read from the engine's own structures and never recomputed by a second
//! implementation; the one exception is the signal trace of the rule's network, a pure function of
//! the rule ([`crate::rule::Network::trace`]).

use std::{
  ops::Range,
  sync::{Arc, Condvar, Mutex, RwLock, Weak},
};

use crate::{
  query::{Memory, Rect},
  sched::{FloorRow, Rates, Regime},
  tile::{TileGeom, TileId},
  universe::Core,
};

pub use crate::query::EngineKind;

bitflags::bitflags! {
  /// Which maps are kept current at epoch boundaries (they cost a read-back on the GPU).
  #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
  pub struct Taps: u32 {
    const IDS = 1;
    const OUTCOMES = 2;
    const REGIONS = 4;
    const MEMO = 8;
  }
}

/// The work of one engine in an epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineUse {
  pub engine: EngineKind,
  /// the kernel, e.g. `life-adder-tree/shared-tile`
  pub kernel: String,
  /// cells per tile of the kernel (shared tile) or of the base tile
  pub tile: (u32, u32),
  /// generations per dispatch
  pub k: u32,
  pub generations: u64,
  pub cell_updates: f64,
  pub micros: f64,
}

/// Counters of one level in an epoch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelCounters {
  pub level: u32,
  /// cells on a side of the level's nodes, `u32::MAX` from level 32 on ([`side_of`])
  pub side: u32,
  /// windows asked for, before deduplication, and the distinct ones (requests after per-wave
  /// deduplication): counted by the level-synchronous recursion alone ([`crate::Config`]'s `trace`,
  /// a controller by regions, the GPU's memo). The depth-first one counts its misses, and these are 0
  pub windows: u64,
  pub distinct: u64,
  pub misses: u64,
  pub inserts: u64,
  /// entries of the level's table
  pub entries: u64,
  pub waves: u64,
}

/// How deep the recursion may go (Algorithm 1, lines 2–6).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Depth {
  pub active_cells: u64,
  pub a1: f64,
  pub a2: f64,
  /// the universe-wide floor: the side of the brute-forced windows, 0 for plain cells
  pub floor: u32,
  pub dispatch_us: f64,
  /// the engines raced, with their last rates in generations/s
  pub raced: Vec<(Regime, f64)>,
}

/// What the engines did, each counted by itself, summed over a universe's life
/// ([`crate::Universe::work`], and in every [`Sample`] as it was at its epoch's end): what a front
/// end shows of the work behind the generations, and the traffic it implies (a tile the GPU steps
/// loads and stores its cells and their ring once; a strip of plain cells is 4 rows of 64 cells a
/// plane; a node of the recursion is an entry of a level's table).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
  /// generations plain cells ran, those with nothing to step included
  pub generations: u64,
  /// tiles of 64×64 plain cells stepped, summed over those generations
  pub tiles: u64,
  /// strips of 64×4 plain cells stepped (16 to a tile), summed over those generations
  pub strips: u64,
  /// strips of those that came out different from two generations before, summed over those
  /// generations (the bits [`CellTile::stepped`] reports of the last one)
  pub strips_changed: u64,
  /// cells the events evaluated, summed over those generations
  pub events: u64,
  /// nodes the recursion made (new entries of its levels' tables), those reclaimed since included
  pub nodes: u64,
  /// dispatches of the GPU's kernels on its dense grid (the active tile's and the plain one's)
  pub dispatches: u64,
  /// tiles the GPU's active-tile kernel stepped, summed over its dispatches
  pub gpu_tiles: u64,
}

impl Work {
  /// What was done after `before`, an earlier count of the same universe.
  pub fn since(&self, before: &Work) -> Work {
    Work {
      generations: self.generations.saturating_sub(before.generations),
      tiles: self.tiles.saturating_sub(before.tiles),
      strips: self.strips.saturating_sub(before.strips),
      strips_changed: self.strips_changed.saturating_sub(before.strips_changed),
      events: self.events.saturating_sub(before.events),
      nodes: self.nodes.saturating_sub(before.nodes),
      dispatches: self.dispatches.saturating_sub(before.dispatches),
      gpu_tiles: self.gpu_tiles.saturating_sub(before.gpu_tiles),
    }
  }
}

/// The counters of one epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
  pub epoch: u64,
  pub generation: u64,
  /// generations of this epoch
  pub generations: u64,
  /// the step in generations, and the region's side
  pub step: u32,
  pub region_side: u32,
  pub regime: Regime,
  pub engines: Vec<EngineUse>,
  /// the recursion's levels, for an epoch of one step of it. Empty for a stride's sample, as a
  /// session's all are; what one step of those asked for: [`StepRecord`]
  pub levels: Vec<LevelCounters>,
  pub depth: Depth,
  pub overflows: u32,
  pub memory: Memory,
  pub population: u128,
  pub micros: f64,
  /// what the engines did in the universe's life up to the epoch's end ([`crate::Universe::work`]):
  /// the work of a span of samples is `last.work.since(&first.work)`, which a history thinned out
  /// keeps exact. Work a race's challenger did on a thread of its own counts once it comes back
  pub work: Work,
  /// the bytes the library moved over the link to the GPU and back, by purpose, in the process's
  /// life up to the epoch's end ([`crate::link_bytes`]; every universe of the process counts in it)
  pub link: crate::LinkBytes,
  /// the events' grid, where they hold a grid (a rule without a gate network): its first cell and
  /// its cells across and down. It grows by half again at a border a change nears
  pub events_grid: Option<crate::Rect>,
}

impl Default for Sample {
  fn default() -> Self {
    Sample {
      epoch: 0,
      generation: 0,
      generations: 0,
      step: 0,
      region_side: 0,
      regime: Regime::HostRecursion,
      engines: Vec::new(),
      levels: Vec::new(),
      depth: Depth::default(),
      overflows: 0,
      memory: Memory::default(),
      population: 0,
      micros: 0.0,
      work: Work::default(),
      link: crate::LinkBytes::default(),
      events_grid: None,
    }
  }
}

/// The constants a run is scheduled with.
#[derive(Clone, Debug, PartialEq)]
pub struct Calibration {
  pub rates: Rates,
  /// the brute-force kernel in use
  pub kernel: String,
  /// R_B per kernel measured, cell-updates/s
  pub r_b: Vec<(String, f64)>,
  /// R_P by table size: `(bytes, probes/s)`
  pub r_p: Vec<(u64, f64)>,
  pub rho: f64,
  /// the base tile's side and the floor window's side
  pub base_tile: u32,
  pub floor_window: u32,
  pub a1: f64,
  pub a2: f64,
}

impl Calibration {
  /// What a hit saves per window size against the price of a probe, by these rates, and which sizes
  /// are memoized on the base tile (the paper's Table II).
  pub fn floor_table(&self) -> Vec<FloorRow> {
    crate::sched::cost::floor_table(self.rho, self.base_tile.ilog2())
  }
}

/// A tile of 64×64 plain cells on the host, as the engine keeps it ([`crate::Universe::cell_tiles`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellTile {
  /// the tile's first cell
  pub x: i64,
  pub y: i64,
  /// stepped in the last generation: a bit per strip of four rows stepped (of sixteen, the top
  /// strip the lowest bit; their number is its `count_ones`), and a bit per strip that came out
  /// different from two generations before
  pub stepped: Option<(u32, u16)>,
  /// on the list for the next generation
  pub active: bool,
  /// live cells in the current generation (of the 4,096)
  pub live: u32,
}

/// The GPU's dense grid and its active tiles ([`crate::Universe::gpu_tiles`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuTiles {
  /// the grid's first cell and its cells across and down
  pub x: i64,
  pub y: i64,
  pub w: u64,
  pub h: u64,
  /// a tile's cells across and down, the generations a dispatch advances it, and the tiles across
  /// and down
  pub tile: (u32, u32),
  pub k: u32,
  pub nx: u32,
  pub ny: u32,
  /// a word per tile, row by row: bit 0, it changed in the last dispatch; bit 1, it holds a live
  /// cell; bits 2 to 5, it changed along its top, bottom, left or right edge
  pub flags: Vec<u32>,
  /// the tiles the last dispatch covered: the first, and one past the last, each way
  pub dispatched: Option<(u32, u32, u32, u32)>,
  /// where cells may be live: `(x0, y0, x1, y1)`
  pub live: Option<(i64, i64, i64, i64)>,
  /// the kernel in use
  pub kernel: String,
}

/// The dispatches at the start of an epoch on the GPU that are recorded one by one
/// ([`GpuEpoch::stepped_by`], [`GpuDispatch::changed`]).
pub const EPOCH_DISPATCHES: usize = 64;

/// A dispatch of the active-tile kernel in the GPU's last epoch ([`GpuEpoch::dispatches`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuDispatch {
  /// its rectangle of tiles: the first, and one past the last, each way
  pub rect: (u32, u32, u32, u32),
  /// it went over a list of the tiles to step (a scan made it), else over every tile of the
  /// rectangle, each testing its own activity
  pub listed: bool,
  /// the tiles that changed in it, and those holding a live cell after it: recorded for the
  /// epoch's first [`EPOCH_DISPATCHES`] dispatches (`None` after them)
  pub changed: Option<u32>,
  pub live: Option<u32>,
}

/// The GPU's last epoch on its dense grid ([`crate::Universe::gpu_epoch`]): the dispatches of the
/// active-tile kernel it was made of, each over the tiles that cells could have reached by its end
/// (the box of the live cells at the epoch's start, wider by the generations of a dispatch on every
/// side, dispatch by dispatch, rounded out to tiles), and per tile how many of them stepped it and
/// which. An epoch replays dispatch by dispatch from it: the tiles each one stepped, those stepped
/// so far, and what each one changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuEpoch {
  /// the grid's first cell and its cells across and down, a tile's cells across and down, and the
  /// tiles across and down
  pub x: i64,
  pub y: i64,
  pub w: u64,
  pub h: u64,
  pub tile: (u32, u32),
  pub nx: u32,
  pub ny: u32,
  /// the generations a dispatch advances a tile (0: the epoch ran on the plain kernel alone, and
  /// `dispatches`, `stepped` and `stepped_by` are empty)
  pub k: u32,
  /// where cells could be live when the epoch began, in cells (`(x0, y0, x1, y1)`, one past the
  /// last): dispatch `d`'s rectangle is this box wider by `k (d + 1)` cells each way, rounded out to
  /// tiles and within the grid (the first after a change of the grid also holds the tiles flagged
  /// before it). `None`: nothing was live
  pub start: Option<(i64, i64, i64, i64)>,
  /// the epoch's generations, the generation it ended at, and its time on the session's thread
  /// (recording, the GPU's work and the read-back of its record)
  pub generations: u64,
  pub generation: u64,
  pub took: std::time::Duration,
  /// the dispatches, in order. A run's last generations below a dispatch go to the plain kernel and
  /// are not among them
  pub dispatches: Vec<GpuDispatch>,
  /// per tile, row by row: how many dispatches stepped it
  pub stepped: Vec<u32>,
  /// per tile, row by row: which of the epoch's first [`EPOCH_DISPATCHES`] dispatches stepped it
  /// (bit `d`: dispatch `d`)
  pub stepped_by: Vec<u64>,
  /// the tiles stepped, summed over the dispatches (the sum of `stepped`)
  pub tiles_stepped: u64,
  /// the kernel's variant
  pub kernel: String,
}

/// A word of 32 cells in a row, and how each way of computing a rule takes it
/// ([`crate::Universe::word`]): a kernel that branches, a lookup table, and the rule table's rows.
/// (The gate network's signals for a word are [`crate::Network::trace`] of
/// [`crate::Network::trace_inputs`] on [`Observer::read_planes`].)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
  /// the first cell; the word runs to the right from it
  pub x: i64,
  pub y: i64,
  /// lane by lane: the cell's state, and its next state by the rule of the universe's generation
  pub cells: Vec<u8>,
  pub next: Vec<u8>,
  /// a kernel that branches on a cell's own state: the paths it takes for the word, in the order
  /// its lanes first take them, each a state and its lanes (bit `i`: lane `i`). The 32 threads of a
  /// warp run them one after another, each thread waiting through the others' paths
  pub paths: Vec<(u8, u32)>,
  /// each lane's row of the rule's table ([`crate::Rule::transitions`]; `None`: no row holds its
  /// neighbourhood, and the cell keeps its state); `None` for a rule without the rows of a table
  pub rows: Option<Vec<Option<usize>>>,
  /// each lane's entry of a lookup table of a byte per neighbourhood ([`crate::Rule::index`]: the
  /// states of [`crate::Neighbourhood::fields`], `planes` bits each), and the table's bytes;
  /// `None` for an index of more than 63 bits
  pub entries: Option<Vec<u64>>,
  pub lut_bytes: u64,
}

/// The entries of a lookup table that the cells of a rectangle address in one generation
/// ([`crate::Universe::lut_footprint`]): what a kernel that looks the rule up keeps in its caches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footprint {
  pub rect: crate::Rect,
  /// the entries addressed, each once and in order ([`Word::entries`]), and the cache lines of 64
  /// entries and the pages of 4,096 they lie on
  pub entries: Vec<u64>,
  pub lines: u64,
  pub pages: u64,
  /// the table's bytes, a byte an entry
  pub lut_bytes: u64,
}

/// A level of the universe's quadtree: its side, non-empty and distinct tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelInfo {
  pub level: u32,
  pub side: u64,
  pub nonempty: u64,
  pub distinct: u64,
  /// nodes (or tiles) the level's table holds, and results memoized
  pub entries: u64,
  pub results: u64,
  /// the empty node's ID (the empty tile at the base level), once it exists
  pub empty: Option<TileId>,
  /// `nonempty`, `distinct` and `results` were counted ([`crate::Universe::level_infos`] counts for
  /// as long as it may); else they are 0
  pub counted: bool,
}

/// A tile's content: cells of a base tile, or the four children of a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tile {
  Cells { side: u32, cells: Vec<u8> },
  Node { level: u32, children: [TileId; 4], population: u128 },
}

/// What the last sweep did at a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
  Hit,
  Miss,
  Empty,
}

/// The engine of a region, its prices and the time charged (Algorithm 3's grid).
#[derive(Clone, Debug, PartialEq)]
pub struct RegionInfo {
  pub x: i64,
  pub y: i64,
  pub side: u32,
  pub engine: RegionEngine,
  /// steps spent at the floor and in plain cells
  pub steps: [u32; 2],
  pub price_floor_ns: f64,
  pub price_cells_ns: f64,
  pub charged_ns: f64,
  pub switches: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionEngine {
  /// missed windows of this side are brute-forced
  Floor(u32),
  Cells,
}

/// Occupancy and probe lengths of a memo table: the GPU's where it holds the state, else the host's
/// own (an entry a node of the level, whether or not its result is memoized).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemoStats {
  pub level: u32,
  pub entries: u64,
  pub slots: u64,
  pub bytes: u64,
  pub load: f64,
  pub avg_probes: f64,
  /// entries by displacement from their home slot (0..=31, the last bucket for 31 and more)
  pub displacement: Vec<u64>,
}

/// A slot of a memo table as it lies in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotState {
  Empty,
  /// claimed in the current batch by element `j`
  Claimed(u32),
  Committed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
  pub state: SlotState,
  pub key: [TileId; 4],
  pub value: TileId,
  /// distance from the home slot
  pub displacement: u32,
}

/// A memo entry: four IDs give one ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoEntry {
  pub level: u32,
  pub key: [TileId; 4],
  pub id: TileId,
  /// the result, `None` while not computed
  pub result: Option<TileId>,
  pub slot: u64,
}

/// A word of 32 cells and its neighbour words, per bit-plane, as the bit-sliced kernel sees them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planes {
  /// the word's first cell
  pub x: i64,
  pub y: i64,
  /// per plane: the words at `[C, N, NE, E, SE, S, SW, W, NW]` (bit i = the neighbour of cell `x + i`)
  pub words: Vec<[u32; 9]>,
  /// the cells' states
  pub cells: Vec<u8>,
}

/// One wave of a step: a batch of distinct windows at one level.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wave {
  pub level: u32,
  pub side: u32,
  /// generations the level's result stands for
  pub generations: u32,
  pub requests: u64,
  pub distinct: u64,
  pub misses: u64,
  pub inserts: u64,
  pub dispatches: u32,
  pub capacity: u64,
  pub micros: f32,
  /// the wave whose misses asked for this one
  pub parent: Option<u32>,
}

/// One window of an atlas: its cells before and its centre after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasWindow {
  pub id: TileId,
  pub cells: Vec<u8>,
  pub result: Vec<u8>,
}

/// The atlas of a brute-force wave: the missed windows side by side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Atlas {
  pub wave: u32,
  pub level: u32,
  pub side: u32,
  pub generations: u32,
  pub windows: Vec<AtlasWindow>,
}

/// One step, wave by wave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepTrace {
  pub generation: u64,
  /// generations of the step
  pub step: u64,
  pub engine: Option<EngineKind>,
  pub waves: Vec<Wave>,
  pub atlases: Vec<Atlas>,
}

impl StepTrace {
  /// The atlas of wave `wave`, if it brute-forced windows.
  pub fn atlas(&self, wave: u32) -> Option<&Atlas> {
    self.atlases.iter().find(|a| a.wave == wave)
  }
  /// The largest atlas of the step.
  pub fn largest_atlas(&self) -> Option<&Atlas> {
    self.atlases.iter().max_by_key(|a| a.windows.len())
  }
  /// Per level: `(level, distinct requests, misses, waves)`.
  pub fn totals(&self) -> Vec<(u32, u64, u64, u64)> {
    let mut t: Vec<(u32, u64, u64, u64)> = Vec::new();
    for w in &self.waves {
      match t.iter_mut().find(|x| x.0 == w.level) {
        Some(x) => {
          x.1 += w.distinct;
          x.2 += w.misses;
          x.3 += 1;
        }
        None => t.push((w.level, w.distinct, w.misses, 1)),
      }
    }
    t.sort_by_key(|x| x.0);
    t
  }
}

// ---- a step of the recursion as it ran ---------------------------------------------------------

/// The asks a [`StepRecord`] lists at most: a step that asks for more counts them all, and lists the
/// first.
pub const STEP_ASKS: usize = 1 << 18;
/// The floor windows a [`StepRecord`] keeps the cells of at most, the first the step computed.
pub const STEP_WINDOWS: usize = 4096;

/// What the recursion had for a window it asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
  /// the memo held its result from before the step
  Found,
  /// the step had asked for it already, here or elsewhere: found as well
  Again,
  /// made of its parts, windows a level below
  Made,
  /// computed at the floor, cell by cell
  Computed,
}

/// A window a step of the recursion asked for ([`StepRecord::asks`]): a node, and where and when in
/// the step it lay. Its result is its centre, a quarter of its side in and half of it wide, a
/// quarter of its side of generations on (fewer where the step is shorter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
  /// the window's first cell, its side `2^level` cells
  pub x: i64,
  pub y: i64,
  /// the generations into the step its cells are of
  pub t: u64,
  /// its node, until the next reclaim ([`StepRecord::epoch`])
  pub id: TileId,
  pub level: u8,
  pub answer: Answer,
}

/// A level of the recursion in one step ([`StepRecord::levels`]). Empty windows are counted apart;
/// every other window asked for is one of the four answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepLevel {
  pub level: u32,
  /// windows without a live cell, wherever they lay
  pub empty: u64,
  pub found: u64,
  pub again: u64,
  pub made: u64,
  pub computed: u64,
  /// the level's nodes before the step and after it: the IDs from `first_new` to `nodes` are of
  /// nodes the step made
  pub first_new: u32,
  pub nodes: u32,
}

impl StepLevel {
  /// Windows with a live cell asked for, each time one was.
  pub fn asked(&self) -> u64 {
    self.found + self.again + self.made + self.computed
  }
  /// Different windows asked for: those the memo held before the step, and those it did not.
  pub fn distinct(&self) -> u64 {
    self.found + self.missed()
  }
  /// Different windows the memo did not hold: made of their parts, or computed at the floor.
  pub fn missed(&self) -> u64 {
    self.made + self.computed
  }
}

/// The windows of one level that begin at one time of a step ([`StepRecord::waves`]): a wave of the
/// recursion taken level by level, each window counted by its answer. (The recursion on the host
/// goes window by window, depth first: a window that several waves ask for is found, made or
/// computed in the one that came to it first, and asked for again in the others.)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepWave {
  pub level: u32,
  /// generations into the step
  pub t: u64,
  pub found: u64,
  pub again: u64,
  pub made: u64,
  pub computed: u64,
}

/// A square of a step's map ([`StepRecord::map`]): the smallest window whose result lay over it, at
/// any time of the step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepSquare {
  /// [`Answer::Computed`], or [`Answer::Found`] (where it was asked for again as well); `None`:
  /// nothing but empty windows lay there
  pub answer: Option<Answer>,
  /// the level of that window
  pub level: u8,
  /// floor windows computed whose results lay over the square: for a square of the map's finest
  /// level, those of so many of the step's [`StepRecord::slices`]
  pub computed: u32,
}

/// A window computed at the floor ([`StepRecord::window`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FloorWindow {
  pub level: u32,
  pub id: TileId,
  /// its first cell, and the generations into the step its cells are of
  pub x: i64,
  pub y: i64,
  pub t: u64,
  /// the generations it was stepped
  pub generations: u64,
  /// its `side × side` cells before, row by row, and the `side / 2` a side of its middle after
  pub side: u32,
  pub cells: Vec<u8>,
  pub result: Vec<u8>,
}

/// The floor windows of a record, as the engine keeps their cells: the bit-plane words of each
/// one's base tiles, quarter by quarter, and of its result's.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Windows {
  geom: Option<TileGeom>,
  list: Vec<KeptWindow>,
  words: Vec<u32>,
}

/// A window of [`Windows`]: what [`FloorWindow`] says of it, and where its words begin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct KeptWindow {
  level: u32,
  id: TileId,
  /// `(x, y, t)`
  at: (i64, i64, u64),
  generations: u64,
  first: usize,
}

impl Windows {
  pub(crate) fn new(geom: TileGeom) -> Windows {
    Windows { geom: Some(geom), ..Default::default() }
  }
  pub(crate) fn len(&self) -> usize {
    self.list.len()
  }
  pub(crate) fn push(&mut self, level: u32, id: TileId, at: (i64, i64, u64), generations: u64, words: impl FnOnce(&mut Vec<u32>)) {
    self.list.push(KeptWindow { level, id, at, generations, first: self.words.len() });
    words(&mut self.words);
  }
  fn get(&self, i: usize) -> Option<FloorWindow> {
    let geom = self.geom?;
    let &KeptWindow { level, id, at: (x, y, t), generations, first } = self.list.get(i)?;
    let mut words = self.words[first..].chunks_exact(geom.words());
    let side = 1usize << level;
    let mut square = |side: usize| {
      let mut cells = vec![0u8; side * side];
      Self::unpack(&geom, &mut words, &mut cells, side, (0, 0), side);
      cells
    };
    let (cells, result) = (square(side), square(side / 2));
    Some(FloorWindow { level, id, x, y, t, generations, side: side as u32, cells, result })
  }
  /// The tiles of a square of `s` cells a side into its place in `cells`, `w` cells a row.
  fn unpack<'a>(geom: &TileGeom, words: &mut impl Iterator<Item = &'a [u32]>, cells: &mut [u8], w: usize, (x, y): (usize, usize), s: usize) {
    if s > geom.side {
      let h = s / 2;
      for (dx, dy) in [(0, 0), (h, 0), (0, h), (h, h)] {
        Self::unpack(geom, words, cells, w, (x + dx, y + dy), h);
      }
      return;
    }
    let tile = geom.unpack(words.next().expect("the words of every tile of a window"));
    for (j, row) in tile.chunks_exact(s).enumerate() {
      cells[(y + j) * w + x..][..s].copy_from_slice(row);
    }
  }
}

/// A step of the host's recursion as it ran, window by window
/// ([`crate::Universe::record_next_step`], [`crate::Universe::rehearse_step`]): what it asked for,
/// where and when in the step each window lay, and what of it the memo held.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepRecord {
  /// the generation it began at, and the log2 of its generations
  pub generation: u64,
  pub step: u32,
  /// the base tile's level
  pub tile: u32,
  /// the time it took, longer than it takes unrecorded, over all the times it was taken: a
  /// step given up (the universe wanted the engine, or its time was over) is taken again from the
  /// root, and finds what the attempts before it memoized. The record is of all of them together,
  /// each window counted by what the first ask for it met
  pub took: std::time::Duration,
  pub attempts: u32,
  /// the reclaims the memo had before it: its IDs are of the nodes as they were numbered then
  /// ([`MemoPart::epoch`])
  pub epoch: u64,
  /// per level, from the floor's lowest up to the root's
  pub levels: Vec<StepLevel>,
  /// every window with a live cell asked for, in order; [`STEP_ASKS`] at most, and how many are left
  /// out (the levels count them all)
  pub asks: Vec<Ask>,
  pub asks_left_out: u64,
  pub(crate) windows: Windows,
  /// the floor windows computed beyond the [`STEP_WINDOWS`] whose cells are kept
  pub windows_left_out: u64,
}

impl StepRecord {
  /// The floor windows whose cells are kept, in the order they were computed.
  pub fn num_windows(&self) -> usize {
    self.windows.len()
  }
  /// The cells of floor window `i` before and after.
  pub fn window(&self, i: usize) -> Option<FloorWindow> {
    self.windows.get(i)
  }

  /// The times of the step at which windows of the floor begin: the step's generations by those a
  /// floor window is stepped.
  pub fn slices(&self) -> u64 {
    1 << self.step.saturating_sub(self.tile - 1)
  }

  /// The asks listed, by level and by the time they begin at: from the root's level down, and
  /// within a level in the order of time.
  pub fn waves(&self) -> Vec<StepWave> {
    let mut waves: std::collections::BTreeMap<(std::cmp::Reverse<u32>, u64), StepWave> = Default::default();
    for a in &self.asks {
      let level = a.level as u32;
      let w = waves.entry((std::cmp::Reverse(level), a.t)).or_insert(StepWave { level, t: a.t, ..Default::default() });
      *match a.answer {
        Answer::Found => &mut w.found,
        Answer::Again => &mut w.again,
        Answer::Made => &mut w.made,
        Answer::Computed => &mut w.computed,
      } += 1;
    }
    waves.into_values().collect()
  }

  /// What the step did where: per square of side `2^level` that `rect` touches (row-major over
  /// [`Rect::tiles`]), the smallest window whose result lay over it at any time of the step, by the
  /// asks listed. The finest level is a base tile's half, of which every floor window's result is
  /// made; a finer one asked for is that one. Returns the level taken (no squares where they are
  /// more than [`crate::TILES_MOST`]).
  pub fn map(&self, rect: Rect, level: u32) -> (u32, Vec<StepSquare>) {
    let level = level.max(self.tile.saturating_sub(1));
    if !crate::query::tiles_fit(&rect, level) {
      return (level, Vec::new());
    }
    let (tx, ty, nx, ny) = rect.tiles(level);
    let mut map = vec![StepSquare::default(); nx * ny];
    for a in self.asks.iter().filter(|a| a.answer != Answer::Made) {
      // (the squares its centre touches, within the map)
      let quarter = 1i128 << (a.level - 2);
      let along = |v: i64, t0: i64, n: usize| {
        let (from, to) = (v as i128 + quarter, v as i128 + 3 * quarter);
        let square = |c: i128| ((c >> level) - t0 as i128).clamp(0, n as i128) as usize;
        square(from)..square(to + (1i128 << level) - 1)
      };
      let (xs, computed) = (along(a.x, tx, nx), a.answer == Answer::Computed);
      for j in along(a.y, ty, ny) {
        for s in &mut map[j * nx..][xs.clone()] {
          s.computed += computed as u32;
          let known = s.answer.is_some();
          if !known || a.level < s.level || (a.level == s.level && computed) {
            *s = StepSquare { answer: Some(if computed { Answer::Computed } else { Answer::Found }), level: a.level, computed: s.computed };
          }
        }
      }
    }
    (level, map)
  }
}

/// A slot of the recursion's own table on the host ([`MemoPart`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoSlot {
  /// the node in it, [`crate::NONE`] in an empty slot
  pub id: TileId,
  /// its result for the engine's step, [`crate::NONE`] while the memo holds none
  pub result: TileId,
  /// how many slots past its home it lies
  pub displacement: u32,
}

/// A stretch of a level's table on the host as it lies in memory
/// ([`crate::Universe::memo_part`]), and the size of the whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoPart {
  pub level: u32,
  pub generation: u64,
  /// the memo's reclaims: each renumbers the nodes and lays the tables out anew, so the parts of
  /// one table are of one epoch and one number of slots
  pub epoch: u64,
  /// the table's slots, the nodes in them, and the bytes of both
  pub slots: u64,
  pub entries: u64,
  pub bytes: u64,
  /// the stretch: its first slot, and its slots
  pub first: u64,
  pub part: Vec<MemoSlot>,
}

// ---- pending answers --------------------------------------------------------------------------

struct Slot0<T> {
  value: Mutex<Option<T>>,
  cv: Condvar,
}

/// An answer that is filled at the next epoch boundary, or at once on a universe that is not
/// stepping. `poll` from any thread, `wait` from a thread other than the universe's.
pub struct Pending<T>(Arc<Slot0<T>>);

impl<T> Clone for Pending<T> {
  fn clone(&self) -> Self {
    Pending(self.0.clone())
  }
}

impl<T: Clone> Pending<T> {
  fn new() -> Pending<T> {
    Pending(Arc::new(Slot0 { value: Mutex::new(None), cv: Condvar::new() }))
  }
  fn ready(v: T) -> Pending<T> {
    let p = Pending::new();
    p.fill(v);
    p
  }
  pub(crate) fn fill(&self, v: T) {
    *self.0.value.lock().unwrap() = Some(v);
    self.0.cv.notify_all();
  }
  /// The answer, if it is there.
  pub fn poll(&self) -> Option<T> {
    self.0.value.lock().unwrap().clone()
  }
  pub fn is_ready(&self) -> bool {
    self.0.value.lock().unwrap().is_some()
  }
  /// Block until the answer is there (from a thread other than the universe's).
  pub fn wait(&self) -> T {
    let mut g = self.0.value.lock().unwrap();
    while g.is_none() {
      g = self.0.cv.wait(g).unwrap();
    }
    g.clone().unwrap()
  }
  /// Block at most `timeout`.
  pub fn wait_timeout(&self, timeout: std::time::Duration) -> Option<T> {
    let g = self.0.value.lock().unwrap();
    let (g, _) = self.0.cv.wait_timeout_while(g, timeout, |v| v.is_none()).unwrap();
    g.clone()
  }
}

/// A map request queued while the universe steps.
pub(crate) enum Request {
  Ids(Rect, u32, Pending<Vec<TileId>>),
  Tile(u32, TileId, Pending<Option<Tile>>),
  Outcomes(Rect, Pending<Vec<Outcome>>),
  Regions(Rect, Pending<Vec<RegionInfo>>),
  MemoMap(u32, Range<u64>, Pending<Vec<Slot>>),
  MemoLookup(u32, [TileId; 4], Pending<Option<MemoEntry>>),
  Planes(i64, i64, Pending<Planes>),
  LevelInfo(u32, Pending<LevelInfo>),
  MemoStats(u32, Pending<MemoStats>),
}

impl Request {
  /// Answer from the engine's structures.
  pub(crate) fn answer(self, core: &Core) {
    match self {
      Request::Ids(r, l, p) => p.fill(core.ids(r, l)),
      Request::Tile(l, id, p) => p.fill(core.tile(l, id)),
      Request::Outcomes(r, p) => p.fill(core.outcomes(r)),
      Request::Regions(r, p) => p.fill(core.regions(r)),
      Request::MemoMap(l, s, p) => p.fill(core.memo_map(l, s)),
      Request::MemoLookup(l, k, p) => p.fill(core.memo_lookup(l, k)),
      Request::Planes(x, y, p) => p.fill(core.read_planes(x, y)),
      Request::LevelInfo(l, p) => p.fill(core.level_info(l)),
      Request::MemoStats(l, p) => p.fill(core.memo_stats(l)),
    }
  }
}

/// History of samples: a ring, thinned to log-spaced generations when full.
pub(crate) struct History {
  samples: Vec<Arc<Sample>>,
  cap: usize,
}

impl History {
  fn push(&mut self, s: Arc<Sample>) {
    self.samples.push(s);
    if self.samples.len() > self.cap {
      // keep every other sample of the older half: older generations get sparser
      let half = self.samples.len() / 2;
      let mut kept: Vec<Arc<Sample>> = self.samples[..half].iter().step_by(2).cloned().collect();
      kept.extend_from_slice(&self.samples[half..]);
      self.samples = kept;
    }
  }
}

/// What the universe shares with its observers.
pub(crate) struct Hub {
  pub sample: RwLock<Arc<Sample>>,
  pub history: Mutex<History>,
  pub calibration: RwLock<Arc<Calibration>>,
  pub floor_table: RwLock<Vec<FloorRow>>,
  pub requests: Mutex<Vec<Request>>,
  /// observers handed out: they read the host's quadtree between steps, so it is kept current
  pub(crate) observers: std::sync::atomic::AtomicUsize,
  pub level_cache: Mutex<rustc_hash::FxHashMap<u32, LevelInfo>>,
  pub memo_cache: Mutex<rustc_hash::FxHashMap<u32, MemoStats>>,
  /// set from another thread to end the step in progress early ([`crate::Interrupt`])
  pub(crate) interrupt: Arc<std::sync::atomic::AtomicBool>,
  /// the time of the work that makes strides long, by kind, on the universe's threads
  /// ([`crate::StepReport::parts`])
  pub(crate) parts: Arc<crate::trace::Parts>,
}

impl Hub {
  pub fn new(calibration: Calibration, floor_table: Vec<FloorRow>, history: usize) -> Hub {
    Hub {
      sample: RwLock::new(Arc::new(Sample::default())),
      history: Mutex::new(History { samples: Vec::new(), cap: history.max(16) }),
      calibration: RwLock::new(Arc::new(calibration)),
      floor_table: RwLock::new(floor_table),
      requests: Mutex::new(Vec::new()),
      observers: std::sync::atomic::AtomicUsize::new(0),
      level_cache: Mutex::new(Default::default()),
      memo_cache: Mutex::new(Default::default()),
      interrupt: Arc::new(std::sync::atomic::AtomicBool::new(false)),
      parts: Arc::default(),
    }
  }
  pub fn publish(&self, s: Sample) {
    let s = Arc::new(s);
    *self.sample.write().unwrap() = s.clone();
    self.history.lock().unwrap().push(s);
  }
  pub fn clear_history(&self) {
    self.history.lock().unwrap().samples.clear();
  }
  /// Answer every queued request.
  pub fn serve(&self, core: &Core) {
    let reqs: Vec<Request> = std::mem::take(&mut *self.requests.lock().unwrap());
    for r in reqs {
      match r {
        Request::LevelInfo(l, p) => {
          let v = core.level_info(l);
          self.level_cache.lock().unwrap().insert(l, v);
          p.fill(v);
        }
        Request::MemoStats(l, p) => {
          let v = core.memo_stats(l);
          self.memo_cache.lock().unwrap().insert(l, v.clone());
          p.fill(v);
        }
        r => r.answer(core),
      }
    }
  }
}

/// The handle of a UI thread: `Clone + Send + Sync`; reading never blocks stepping and stepping
/// never waits for it.
///
/// While any observer lives, the host's quadtree is kept current between strides for it to read:
/// the recursion steps on the universe's thread and does not fly. Each one, clones too, counts
/// until it is dropped, so a short-lived one (made for one look) holds the recursion home only
/// while it is held.
pub struct Observer {
  pub(crate) hub: Arc<Hub>,
  pub(crate) core: Weak<RwLock<Core>>,
}

impl Clone for Observer {
  fn clone(&self) -> Observer {
    self.hub.observers.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Observer { hub: self.hub.clone(), core: self.core.clone() }
  }
}

impl Drop for Observer {
  fn drop(&mut self) {
    self.hub.observers.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
  }
}

impl Observer {
  /// Counters of the last finished epoch.
  pub fn sample(&self) -> Arc<Sample> {
    self.hub.sample.read().unwrap().clone()
  }
  /// Every published sample, oldest first, thinned to log-spaced generations when the ring is full.
  pub fn history(&self) -> Vec<Arc<Sample>> {
    self.hub.history.lock().unwrap().samples.clone()
  }
  /// R_B per kernel, R_P by table size, R_I, latencies; `rho`, the floor and the thresholds.
  pub fn calibration(&self) -> Arc<Calibration> {
    self.hub.calibration.read().unwrap().clone()
  }
  /// The paper's Table II for this run's `rho`: window, V, V / rho, memoized or not.
  pub fn floor_table(&self) -> Vec<FloorRow> {
    self.hub.floor_table.read().unwrap().clone()
  }

  /// Answer now if the universe is not stepping, else at its next epoch boundary.
  fn ask<T: Clone>(&self, make: impl FnOnce(Pending<T>) -> Request, now: impl FnOnce(&Core) -> T) -> Pending<T> {
    let Some(core) = self.core.upgrade() else {
      // the universe is gone: the answer never comes; hand back an unfilled handle
      return Pending::new();
    };
    if let Ok(c) = core.try_read() {
      return Pending::ready(now(&c));
    }
    let p = Pending::new();
    self.hub.requests.lock().unwrap().push(make(p.clone()));
    p
  }

  /// Side, non-empty and distinct tiles of a level: computed now when the universe is not
  /// stepping, else the value of its last epoch boundary.
  pub fn level_info(&self, level: u32) -> LevelInfo {
    if let Some(core) = self.core.upgrade() {
      if let Ok(c) = core.try_read() {
        let v = c.level_info(level);
        self.hub.level_cache.lock().unwrap().insert(level, v);
        return v;
      }
      let p = Pending::new();
      self.hub.requests.lock().unwrap().push(Request::LevelInfo(level, p));
    }
    self.hub.level_cache.lock().unwrap().get(&level).copied().unwrap_or(LevelInfo { level, side: 1u64 << level, ..Default::default() })
  }
  /// IDs of the tiles of side `2^level` that the rectangle touches, row-major over
  /// [`Rect::tiles`].
  pub fn ids(&self, rect: Rect, level: u32) -> Pending<Vec<TileId>> {
    self.ask(|p| Request::Ids(rect, level, p), |c| c.ids(rect, level))
  }
  /// Cells of a base tile, or the four children of a node.
  pub fn tile(&self, level: u32, id: TileId) -> Pending<Option<Tile>> {
    self.ask(|p| Request::Tile(level, id, p), |c| c.tile(level, id))
  }
  /// Hit, Miss or Empty per window of the last sweep (or of the sweep that would run now).
  pub fn outcomes(&self, rect: Rect) -> Pending<Vec<Outcome>> {
    self.ask(|p| Request::Outcomes(rect, p), |c| c.outcomes(rect))
  }
  pub fn regions(&self, rect: Rect) -> Pending<Vec<RegionInfo>> {
    self.ask(|p| Request::Regions(rect, p), |c| c.regions(rect))
  }
  /// Entries, slots, bytes and the probe-length histogram of a level's table, by a pass over all of
  /// it: computed now when the universe is not stepping, else the value of its last epoch boundary.
  pub fn memo_stats(&self, level: u32) -> MemoStats {
    if let Some(core) = self.core.upgrade() {
      if let Ok(c) = core.try_read() {
        let v = c.memo_stats(level);
        self.hub.memo_cache.lock().unwrap().insert(level, v.clone());
        return v;
      }
      let p = Pending::new();
      self.hub.requests.lock().unwrap().push(Request::MemoStats(level, p));
    }
    self.hub.memo_cache.lock().unwrap().get(&level).cloned().unwrap_or(MemoStats { level, ..Default::default() })
  }
  /// The slots `slots` of a level's table as they lie in memory, at the cost of those alone.
  pub fn memo_map(&self, level: u32, slots: Range<u64>) -> Pending<Vec<Slot>> {
    let s2 = slots.clone();
    self.ask(|p| Request::MemoMap(level, s2, p), |c| c.memo_map(level, slots))
  }
  pub fn memo_lookup(&self, level: u32, key: [TileId; 4]) -> Pending<Option<MemoEntry>> {
    self.ask(|p| Request::MemoLookup(level, key, p), |c| c.memo_lookup(level, key))
  }
  /// A word of 32 cells at `(x, y)` (x rounded down to a multiple of 32) and its neighbour words.
  pub fn read_planes(&self, x: i64, y: i64) -> Pending<Planes> {
    self.ask(|p| Request::Planes(x, y, p), |c| c.read_planes(x, y))
  }
}

/// Cells on a side of a node of level `l`: `2^l`, `u32::MAX` from level 32 on (a universe stepped
/// at full speed for long reaches those levels).
pub fn side_of(l: u32) -> u32 {
  1u32.checked_shl(l).unwrap_or(u32::MAX)
}
