//! What a front end asks of a universe: rectangles of cells, per-tile summaries for zoomed-out
//! views, fingerprints, and the statistics of a run.

pub use crate::cpu::Fingerprint;

/// A rectangle of cells: `[x, x + w) x [y, y + h)`, y downwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Rect {
  pub x: i64,
  pub y: i64,
  pub w: u64,
  pub h: u64,
}

impl Rect {
  pub fn new(x: i64, y: i64, w: u64, h: u64) -> Rect {
    Rect { x, y, w, h }
  }
  /// The rectangle `[x0, x1) x [y0, y1)`.
  pub fn from_corners(x0: i64, y0: i64, x1: i64, y1: i64) -> Rect {
    Rect { x: x0, y: y0, w: (x1 as i128 - x0 as i128).max(0) as u64, h: (y1 as i128 - y0 as i128).max(0) as u64 }
  }
  /// One past the right edge (`i64::MAX` for a rectangle that reaches past the coordinates).
  pub fn x1(&self) -> i64 {
    (self.x as i128 + self.w as i128).min(i64::MAX as i128) as i64
  }
  /// One past the bottom edge (`i64::MAX` for a rectangle that reaches past the coordinates).
  pub fn y1(&self) -> i64 {
    (self.y as i128 + self.h as i128).min(i64::MAX as i128) as i64
  }
  /// Cells in the rectangle, `u64::MAX` for one of more.
  pub fn area(&self) -> u64 {
    self.w.saturating_mul(self.h)
  }
  pub fn is_empty(&self) -> bool {
    self.w == 0 || self.h == 0
  }
  pub fn contains(&self, x: i64, y: i64) -> bool {
    x >= self.x && y >= self.y && x < self.x1() && y < self.y1()
  }
  pub fn intersect(&self, o: &Rect) -> Rect {
    Rect::from_corners(self.x.max(o.x), self.y.max(o.y), self.x1().min(o.x1()), self.y1().min(o.y1()))
  }
  pub fn union(&self, o: &Rect) -> Rect {
    if self.is_empty() {
      return *o;
    }
    if o.is_empty() {
      return *self;
    }
    Rect::from_corners(self.x.min(o.x), self.y.min(o.y), self.x1().max(o.x1()), self.y1().max(o.y1()))
  }
  /// The tiles of side `2^level` (on the absolute lattice) that the rectangle touches: their
  /// columns and rows, `(tx0, ty0, nx, ny)`. (A map of them holds [`TILES_MOST`] at most.)
  pub fn tiles(&self, level: u32) -> (i64, i64, usize, usize) {
    let s = 1i64 << level;
    let (tx0, ty0) = (self.x.div_euclid(s), self.y.div_euclid(s));
    let (tx1, ty1) = ((self.x1() - 1).div_euclid(s) + 1, (self.y1() - 1).div_euclid(s) + 1);
    if self.is_empty() {
      return (tx0, ty0, 0, 0);
    }
    (tx0, ty0, (tx1 as i128 - tx0 as i128) as usize, (ty1 as i128 - ty0 as i128) as usize)
  }
}

/// The most tiles a map of tiles holds (the nodes' IDs, the sweep's outcomes): a rectangle that
/// touches more, a view of the universe far zoomed out, gets an empty map, which a front end says
/// is too many to mark. Its cost stays that of a million tiles at any scale.
pub const TILES_MOST: usize = 1 << 20;

/// Whether a map of the tiles of side `2^level` that `rect` touches holds them ([`TILES_MOST`]).
pub(crate) fn tiles_fit(rect: &Rect, level: u32) -> bool {
  let (_, _, nx, ny) = rect.tiles(level);
  nx.saturating_mul(ny) <= TILES_MOST
}

/// One tile of a zoomed-out view: its live cells and the mean colour of its cells (dead cells in
/// the colour of state 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TileSummary {
  /// up to 2^124 for a tile of side 2^62
  pub population: u128,
  pub color: [u8; 3],
}

/// Which engine did a piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EngineKind {
  /// the host recursion (`cpu::hl`)
  Host,
  /// one generation at a time on the host's bit-planes (odd generations of alternating rules,
  /// edits that need a dense step)
  HostCells,
  /// the GPU plain kernel over a dense grid
  GpuPlain,
  /// the GPU shared-tile kernel, `k` generations per dispatch
  GpuSharedTile,
  /// the GPU hit path (sweep) with misses learned by the host
  GpuMemoHost,
  /// the GPU hit path with the GPU miss path
  GpuMemo,
  /// a recognised cycle: generations skipped by a lookup
  Cycle,
}

impl EngineKind {
  pub fn name(&self) -> &'static str {
    match self {
      EngineKind::Host => "host recursion",
      EngineKind::HostCells => "host cells",
      EngineKind::GpuPlain => "plain kernel",
      EngineKind::GpuSharedTile => "shared-tile kernel",
      EngineKind::GpuMemoHost => "memo, host learning",
      EngineKind::GpuMemo => "memo",
      EngineKind::Cycle => "cycle",
    }
  }
  pub fn on_gpu(&self) -> bool {
    matches!(self, EngineKind::GpuPlain | EngineKind::GpuSharedTile | EngineKind::GpuMemoHost | EngineKind::GpuMemo)
  }
}

/// The races the engines held, and those that were due and did not come about: a count of the
/// [`RaceRecord`]s ([`crate::Universe::race_records`]) of each kind, every one of them counted
/// as it is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Races {
  /// races held: the engine stayed with against the others, all from one state (the records with
  /// `held`, those cut short undecided among them: a duel interrupted before anyone ran a
  /// generation, a trial ended from outside after its challenger ran)
  pub held: u64,
  /// of those, the ones held in the background while the engine stayed with ran on (a chase:
  /// [`crate::Universe::advance`])
  pub chased: u64,
  /// of those, the ones the GPU ran from its own grid while the host ran from a copy of it
  pub from_gpu: u64,
  /// of those, the ones another engine won
  pub changed: u64,
  /// of those, the ones the recursion won by a leap ahead of the engine stayed with, in a chase
  /// for its long strides
  pub leapt: u64,
  /// races that were due and not held: no other engine could take the state (and, of a race held
  /// in a stride, the state did not reach the others within the pause it may take,
  /// [`crate::Universe::set_race_pause`]); the records without `held`
  pub not_held: u64,
  /// the longest a chase's own work held a stride up on the universe's thread (its copy of the
  /// state, a slice of the quadtree's way to the others, a hand-over)
  pub longest_hold: std::time::Duration,
}

/// One race of the engines, as [`crate::Universe::race_records`] keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceRecord {
  /// counts the races of a universe from 1
  pub seq: u64,
  /// when it was over
  pub at: std::time::Instant,
  /// a duel: the engines ran one stride side by side from one state, and the first to finish took
  /// it. Else a trial: one challenger ran after the engine that held the state, from a copy, for
  /// the trial's length
  pub duel: bool,
  /// the generation the contenders ran from
  pub from: u64,
  /// what held the state when the race began
  pub king: EngineKind,
  /// the engines that took part, the king first where it ran: how far each got and in what time
  pub contenders: Vec<Contender>,
  /// what the state's way to the others took on the king's thread (the copy, a conversion, an
  /// upload to the GPU)
  pub copy: std::time::Duration,
  /// what holds the state after it: the king where nobody took its place; `None` where the race
  /// was cut short undecided (a trial ended from outside, a duel interrupted before anyone ran a
  /// generation) and the state stayed where it was
  pub winner: Option<EngineKind>,
  /// the contenders ran; else the race was due and did not come about, and `why` says why
  pub held: bool,
  /// how it ended, in words
  pub why: String,
}

/// An engine in a race: the generations it made from the race's start and the time it ran for
/// them (the recursion makes whole steps: a step in progress at the end counts for nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contender {
  pub engine: EngineKind,
  pub generations: u64,
  pub ran: std::time::Duration,
}

/// Something a universe or a session does beside its strides that takes a time a front end
/// should show (a spinner with its text): [`crate::live::Status::background`], or
/// [`crate::Universe::background`] for the universe's own.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Activity {
  /// the rule's GPU kernels compiled on a thread of their own ([`crate::live::Session::attach_gpu`]);
  /// the universe plays on the host's engines meanwhile. `gates`: the gates of the rule's network,
  /// where it has one (what the kernels compile from; the larger, the longer: a minute for some on
  /// a first run, the kernel cache's afterwards)
  CompilingKernels { since: std::time::Instant, gates: Option<usize> },
  /// engines raced in the background against the one stayed with, which runs on (a chase): it
  /// ends by itself, the challenger taking the engine's place or not
  Racing { since: std::time::Instant, stayed_with: EngineKind, challengers: Vec<EngineKind> },
  /// the memo reclaimed in parts between strides (the generation stands still while it lasts)
  Reclaiming { since: std::time::Instant, turns: u32 },
  /// the memo's tables made larger ahead of need between strides; `urgency`, 0 to 1: how far the
  /// one nearest to it has gone toward doubling at once in a stride
  Growing { urgency: f64 },
  /// the recursion working through content new to it: its strides, which are those shown, given
  /// up at the frames' deadlines and taken up again for longer than a stride of its pace stands
  /// still (four times `Budget::still_bound`); the generation stands still while it lasts
  CatchingUp { since: std::time::Instant },
}

/// The work of one engine within a call to `step`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct EngineTime {
  pub generations: u64,
  /// cell-updates the generations stand for: the bounding box's cells times generations
  pub cell_updates: f64,
  pub wall: std::time::Duration,
}

/// What a call to `step` or `step_for` did.
#[derive(Clone, Debug, Default)]
pub struct StepReport {
  pub generations: u64,
  pub generation: u64,
  /// cell-updates over the pattern's bounding box
  pub cell_updates: f64,
  pub wall: std::time::Duration,
  pub epochs: u32,
  pub by_engine: Vec<(EngineKind, EngineTime)>,
  /// the call ended before it had run what it was asked for, on an [`crate::Interrupt`]
  pub interrupted: bool,
  /// the call ran fewer generations than it was asked for, and stopped at the universe's edge: a
  /// live cell stands on its outermost cells, and the next generation could take it out
  /// ([`crate::Universe::edge`]); for an alternating rule (B0 without S8) it may stand a cell
  /// short of them, where the next run that ends on an even generation could take it out. Calls
  /// run nothing more until an edit takes it back.
  pub edge: bool,
  /// the call ran fewer generations than it was asked for, and stopped at the end of the count,
  /// generation 2^62 ([`crate::END`]): calls run nothing more (a rewind goes back from there)
  pub end: bool,
  /// the call's time went to the memo, and what it ran (nothing, mostly) is all it could: a turn of
  /// a reclaim in parts, or a stride given up at its deadline, which the next call takes up again
  /// from what it memoized. A session shows a frame all the same ([`crate::live::Session`]): the
  /// frames keep the display's pace while the universe stands
  pub held: bool,
  /// the work of the kinds that make a stride long that ran while the call did, on the universe's
  /// thread and its engines' threads, by kind, the longest first ([`crate::Part`]): what a call
  /// that took longer than its engines' steps would spent its time on. Work of a challenger on a
  /// thread of its own is counted as well, though the call need not have waited for it
  pub parts: Vec<(crate::Part, std::time::Duration)>,
}

impl StepReport {
  pub fn cell_updates_per_s(&self) -> f64 {
    self.cell_updates / self.wall.as_secs_f64().max(1e-12)
  }
  pub fn gens_per_s(&self) -> f64 {
    self.generations as f64 / self.wall.as_secs_f64().max(1e-12)
  }
  /// The report of a later run of the same call added to this one (its generations are its
  /// engines').
  pub(crate) fn then(&mut self, r: StepReport) {
    for (e, et) in r.by_engine {
      self.add(e, et.generations, et.cell_updates, et.wall);
    }
    self.generation = r.generation;
    self.wall += r.wall;
    self.epochs += r.epochs;
    self.held |= r.held;
  }
  pub(crate) fn add(&mut self, e: EngineKind, gens: u64, cu: f64, wall: std::time::Duration) {
    self.generations = self.generations.saturating_add(gens);
    self.cell_updates += cu;
    match self.by_engine.iter_mut().find(|x| x.0 == e) {
      Some(x) => {
        x.1.generations = x.1.generations.saturating_add(gens);
        x.1.cell_updates += cu;
        x.1.wall += wall;
      }
      None => self.by_engine.push((e, EngineTime { generations: gens, cell_updates: cu, wall })),
    }
  }
}

/// Memory held by the engines, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
  /// host tiles, nodes and tables
  pub host: u64,
  /// GPU cell grids or ID grids
  pub grids: u64,
  /// GPU memo tables
  pub tables: u64,
  /// GPU tile store
  pub tile_store: u64,
  /// GPU atlas and miss-path buffers
  pub atlas: u64,
}

/// What a monitor reads of a universe while it plays, without a cost to the run
/// ([`crate::Universe::gauges`]): the figures as they are, the quadtree not brought up to date for
/// them ([`Stats`] does that, which moves a state the GPU or the plain cells hold to the host).
#[derive(Clone, Debug, Default)]
pub struct Gauges {
  pub generation: u64,
  /// the memo of the host's recursion and the GPU's stores
  pub memory: Memory,
  /// the plain cells' tiles or events, where the host keeps the state in them
  pub cells_bytes: u64,
  pub host_nodes: u64,
  pub host_tiles: u64,
  pub gpu_entries: u64,
  pub reclaims: u64,
  pub reclaims_in_parts: u64,
  /// generations, cell-updates and time per engine since the universe was made
  pub engines: Vec<(EngineKind, EngineTime)>,
  /// the recursion while it runs on its own thread ([`crate::Universe::step_for`]); `host` of
  /// `memory`, `host_nodes`, `host_tiles` and `reclaims` are then its own as it last said them
  pub flight: Option<Flight>,
}

/// The recursion in flight ([`Gauges::flight`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flight {
  /// it holds the universe's state (else it is a trial's challenger)
  pub king: bool,
  /// the generation of its last landing: `Gauges::generation` is that of its last time home
  pub generation: u64,
  /// the step in progress: log2 of its generations, and how long it has run (`None`: between
  /// two steps)
  pub step_log2: Option<u32>,
  pub step_for: Option<std::time::Duration>,
}

/// Statistics of a universe: engines, hit rates, memory, overflows.
#[derive(Clone, Debug, Default)]
pub struct Stats {
  pub generation: u64,
  pub population: u128,
  pub engine: Option<EngineKind>,
  /// generations, cell-updates and time per engine since the universe was made
  pub engines: Vec<(EngineKind, EngineTime)>,
  /// per level of the recursion: `(level, requests, misses)` since the universe was made
  pub levels: Vec<(u32, u64, u64)>,
  pub host_nodes: u64,
  pub host_tiles: u64,
  pub gpu_entries: u64,
  pub memory: Memory,
  pub overflows: u64,
  pub reclaims: u64,
  /// the reclaims that were done in parts, in the time between the strides of a run within a time
  /// budget ([`Universe::step_for`]); the others are included in `reclaims` all the same
  pub reclaims_in_parts: u64,
  /// the step in generations and the base tile's side
  pub step: u64,
  pub base_tile: u32,
  /// a period found by cycle detection: `(period, dx, dy)`
  pub cycle: Option<(u64, i64, i64)>,
  /// the error after which the GPU's engines stopped and the host recursion took over
  pub gpu_error: Option<String>,
}

impl Stats {
  /// Share of requests that hit, over all levels.
  pub fn hit_rate(&self) -> f64 {
    let (r, m) = self.levels.iter().fold((0u64, 0u64), |a, l| (a.0 + l.1, a.1 + l.2));
    if r == 0 {
      0.0
    } else {
      1.0 - m as f64 / r as f64
    }
  }
}
