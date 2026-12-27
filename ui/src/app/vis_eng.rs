//! The visuals of the engines at work as the app keeps them (ui/spec.html, Visuals: the engines at
//! work): what the session's thread reads for them with a frame, and what the app keeps of the run
//! for those that draw it along time.
//!
//! The run is read with every frame the session publishes, whatever is open (`vis:run`): its
//! generation, what the engines did in the universe's life (`Universe::work`, the engines' own
//! counts) and who holds the state. What a visual keeps of the run is kept here, with the run, and
//! not by its panel: a visual opened late, or off screen a while, shows what it would have shown
//! had it been open all along (ui/spec.html, The visuals, drawn).

use std::sync::{Arc, Mutex};

use ghl::{inspect::CellTile, EngineKind, EngineTime, Rect, Work};

use crate::{
  nodata::{NoData, Part},
  work::{Aside, Stamp, Wake},
};

use super::{
  lively::{tile_rect, TileFollow},
  pace::Did,
  visuals::Params,
};

/// A moment of the run, as the session's thread read it with a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunPoint {
  pub generation: u64,
  /// what the engines did in the universe's life up to this generation
  pub work: Work,
  pub holder: EngineKind,
  /// plain cells' own time over the universe's life, and the generations it is for (read a few
  /// times a second: [`PLAIN_EVERY`])
  pub plain: Option<EngineTime>,
  /// the cells of the events' grid, where they keep one and hold the state (`Universe::events_grid`:
  /// one kept while another engine holds the state is not of this generation)
  pub grid: Option<u64>,
  /// the seconds the universe spent in its strides since its state was last set whole (`Universe::ran`)
  pub ran: f64,
  /// the app's time it came at (seconds)
  pub at: f64,
}

/// How often the run's points read the engines' own times (`Universe::gauges`, which counts the
/// memory as well: not a thing to ask at every frame).
pub const PLAIN_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

/// The points of the run kept: a point a frame until there are this many, then the older half
/// thinned to every other point, as the engine thins its own history of samples.
pub const RUN_KEPT: usize = 4096;

/// The run as the app keeps it: a point a frame, the newest last; begun again where the run goes
/// back (a rewind, another pattern), as the universe's own counts begin again.
#[derive(Clone, Debug, Default)]
pub struct RunLog {
  pub points: Vec<RunPoint>,
  /// how many times the run was begun again: what a visual keeps beside it is begun again with it
  pub begun: u64,
}

/// What plain cells did between two moments of the run, a generation at a time on the mean.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlainSpan {
  /// the generation the span runs from, and its last
  pub from: u64,
  pub generation: u64,
  /// generations plain cells ran in it
  pub ran: u64,
  /// strips stepped, strips that came out changed and tiles stepped, a generation on the mean
  pub strips: f64,
  pub changed: f64,
  pub tiles: f64,
  /// cells the events evaluated, a generation on the mean
  pub events: f64,
}

impl RunLog {
  /// A point noted: where it is of the same generation as the last, it takes its place; where the
  /// run went back, the run is begun again from it.
  pub fn note(&mut self, p: RunPoint) {
    if let Some(l) = self.points.last() {
      let w = (&p.work, &l.work);
      if p.generation < l.generation || w.0.generations < w.1.generations || w.0.strips < w.1.strips || w.0.events < w.1.events {
        self.points.clear();
        self.begun += 1;
      } else if p.generation == l.generation {
        *self.points.last_mut().expect("a last point") = p;
        return;
      }
    }
    self.points.push(p);
    if self.points.len() > RUN_KEPT {
      let half = self.points.len() / 2;
      let mut kept: Vec<RunPoint> = self.points[..half].iter().step_by(2).copied().collect();
      kept.extend_from_slice(&self.points[half..]);
      self.points = kept;
    }
  }

  /// What plain cells did between each two points where they ran: the strips, tiles and events of
  /// the span, a generation on the mean (the engines count them summed over the generations they
  /// ran: [`Work`]).
  pub fn plain(&self) -> Vec<PlainSpan> {
    self.spans().collect()
  }
  /// The same, one at a time.
  pub fn spans(&self) -> impl Iterator<Item = PlainSpan> + '_ {
    self.points.windows(2).filter_map(|w| {
      let d = w[1].work.since(&w[0].work);
      (d.generations > 0).then(|| {
        let n = d.generations as f64;
        PlainSpan { from: w[0].generation, generation: w[1].generation, ran: d.generations, strips: d.strips as f64 / n, changed: d.strips_changed as f64 / n, tiles: d.tiles as f64 / n, events: d.events as f64 / n }
      })
    })
  }
}

/// What plain cells hold, as the engine keeps it (`Universe::cell_tiles`), with each tile's live
/// cells counted in the cells read: the data of Strips, Tiles and Selection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellsData {
  pub generation: u64,
  /// what holds the state
  pub holder: Option<EngineKind>,
  /// every tile plain cells hold, with the strips the last generation stepped and changed
  pub tiles: Vec<CellTile>,
  /// each tile's live cells, as it reports them (`CellTile::live`)
  pub live: Vec<Option<u32>>,
  /// the selection, or the tile under the cursor: its rectangle, its cells now, and the cells the
  /// rule's network gives it one generation on (empty for a rule without one)
  pub sel: Option<SelCells>,
  /// the rule's states
  pub states: u32,
  /// the tile the engine's visuals ring (its first cell): the one under the cursor (or the
  /// pointer), else the one Selection follows; and whether it is the first
  pub ring: Option<(i64, i64)>,
  pub ring_under: bool,
  /// the word under the cursor or the pointer (its first cell, its row): framed in Selection
  pub word: Option<(i64, i64)>,
  /// the universe about the live cells and the rectangle, as Selection places the rectangle in it,
  /// where the size it has draws that (read again at most every [`LOCATOR_EVERY`] while the run moves)
  pub locator: Option<Arc<Locator>>,
  /// the universe about them is too large to read for the locator
  pub locator_far: bool,
  /// the rectangle asked for, where it is too large to read ([`SEL_READ`])
  pub sel_too_large: Option<Rect>,
  /// why no tile is drawn, where none is, and why no strip
  pub why: Option<NoData>,
  pub why_strips: Option<NoData>,
  /// the rule has no gate network: plain cells are stepped by events, and hold no tiles
  pub by_events: bool,
  /// asked with Selection open: its rectangle is in them, or why it has none
  pub for_selection: bool,
  /// what making them took beside the run, in seconds (0 where nothing was made there)
  pub took: f64,
}

/// The universe about the live cells and the rectangle, at `k` cells a pixel's side: the highest
/// state of each block (`frame` the box of both grown by a tile on the tiles' lattice, `w` × `h`
/// pixels), of generation `generation`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Locator {
  /// which reading it is: no two have the same
  pub seq: u64,
  pub generation: u64,
  pub frame: Rect,
  pub k: u64,
  pub w: usize,
  pub h: usize,
  pub cells: Vec<u8>,
  /// the pixels whose state changed since the locator read before, of the same frame (none for
  /// the first of a frame)
  pub changed: Vec<bool>,
}

/// The most pixels a locator is read at; Selection pools it further for a smaller step.
pub const LOCATOR_PX: u64 = 1 << 18;

/// The most cells a locator reads: past this many, the universe is too large to place the
/// rectangle in at every frame, and Selection says so.
pub const LOCATOR_CELLS: u64 = 1 << 22;

/// The least time between two reads of the locator while the run moves: it shows where the
/// rectangle lies, which four times a second shows well enough.
pub const LOCATOR_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

/// What asking for it may take of the session's thread: one part in so many. Cells the host holds are read as they are asked for, up to
/// four million of them, and it is asked for the less often, down to once a second ([`super::pace::SELDOM`]).
const LOCATOR_SHARE: u32 = 100;

/// What Selection keeps of its rectangle along the run, a generation an entry: its live cells, the
/// cells the next generation changes in it, its strips stepped and those that changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelHistory {
  pub rect: Option<Rect>,
  pub rows: std::collections::VecDeque<(u64, [u64; 4])>,
}

/// The entries of [`SelHistory`] kept: as many generations as its chart draws.
pub const SEL_KEPT: usize = 257;

impl SelHistory {
  /// The entry of `d`'s rectangle noted: begun again where the rectangle moved or the run went back.
  pub fn note(&mut self, d: &CellsData) {
    let Some(s) = &d.sel else { return };
    if self.rect != Some(s.rect) || self.rows.back().is_some_and(|r| r.0 > d.generation) {
      self.rows.clear();
      self.rect = Some(s.rect);
    }
    if self.rows.back().is_some_and(|r| r.0 == d.generation) {
      return;
    }
    let st = sel_stats(d);
    self.rows.push_back((d.generation, [st.live, st.next, st.stepped, st.changed]));
    while self.rows.len() > SEL_KEPT {
      self.rows.pop_front();
    }
  }
}

/// What the plain cells' visuals keep beside their data: the run, Selection's rectangle along it,
/// and when (the app's seconds) the locator the data carry came: what changed in it glows from then.
#[derive(Clone, Debug, Default)]
pub struct CellsKept {
  pub run: Arc<RunLog>,
  pub sel: Arc<SelHistory>,
  pub locator_at: f64,
}

/// A tile the rectangle lies on, as Selection counts it: its first cell, its cells in the
/// rectangle, its strips that reach into it (from `s0` to `s1`), whether the engine holds it and
/// stepped it, and its strips stepped and changed among those.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelTile {
  pub at: (i64, i64),
  pub cells: u64,
  pub s0: u32,
  pub s1: u32,
  pub held: bool,
  pub on: bool,
  pub need: u32,
  pub chg: u16,
  pub ns: u32,
  pub nc: u32,
}

/// What Selection counts in its rectangle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelStats {
  pub cells: u64,
  pub live: u64,
  /// cells the next generation changes (none counted without a network)
  pub next: u64,
  pub tiles: Vec<SelTile>,
  pub held: u64,
  pub awake: u64,
  /// strips of the tiles held that reach into it, those stepped, those changed
  pub strips: u64,
  pub stepped: u64,
  pub changed: u64,
  /// live cells by state
  pub by: Vec<u64>,
}

/// Selection's counts of `d`'s rectangle: its cells by state, the next generation's changes, and the
/// tiles it lies on with their strips that reach into it.
pub fn sel_stats(d: &CellsData) -> SelStats {
  let Some(s) = &d.sel else { return SelStats::default() };
  let r = s.rect;
  let mut st = SelStats { cells: r.w * r.h, by: vec![0; d.states.max(2) as usize], ..Default::default() };
  // (every cell counted as read, pooled or not)
  for (k, &n) in s.by.iter().enumerate() {
    if k < st.by.len() {
      st.by[k] += n;
    }
  }
  st.live = st.cells.saturating_sub(st.by[0]);
  st.next = s.changes;
  let (tx0, ty0) = (r.x.div_euclid(64), r.y.div_euclid(64));
  let (tx1, ty1) = ((r.x + r.w as i64 - 1).div_euclid(64), (r.y + r.h as i64 - 1).div_euclid(64));
  // (a rectangle on many tiles counts them all; its picture draws those it has room for)
  for ty in ty0..=ty1.min(ty0 + 255) {
    for tx in tx0..=tx1.min(tx0 + 255) {
      let (x, y) = (tx * 64, ty * 64);
      let (x0, x1, y0, y1) = (x.max(r.x), (x + 64).min(r.x + r.w as i64), y.max(r.y), (y + 64).min(r.y + r.h as i64));
      let (s0, s1) = (((y0 - y) >> 2) as u32, ((y1 - y + 3) >> 2) as u32);
      let t = d.tiles.iter().find(|t| t.x == x && t.y == y);
      let (need, chg) = t.and_then(|t| t.stepped).map_or((0, 0), |(n, c)| (n & 0xFFFF, c));
      let mut tile = SelTile { at: (x, y), cells: ((x1 - x0) * (y1 - y0)) as u64, s0, s1, held: t.is_some(), on: t.is_some_and(|t| t.stepped.is_some()), need, chg, ns: 0, nc: 0 };
      for k in s0..s1 {
        tile.ns += need >> k & 1;
        tile.nc += (chg >> k & 1) as u32;
      }
      if tile.held {
        st.held += 1;
        st.strips += (s1 - s0) as u64;
      }
      st.awake += tile.on as u64;
      st.stepped += tile.ns as u64;
      st.changed += tile.nc as u64;
      st.tiles.push(tile);
    }
  }
  st
}

/// A rectangle of cells, as Selection draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelCells {
  pub rect: Rect,
  /// whether it is the tile under the cursor, nothing being selected
  pub tile: bool,
  /// its cells at `k` cells a pixel's side (`k` = 1: every cell), row-major, `rect.w / k` across:
  /// at more than one, the highest state of the cells a pixel covers
  pub k: u64,
  pub cells: Vec<u8>,
  /// its cells one generation on, by the rule's network (every cell: `k` = 1 only)
  pub next: Vec<u8>,
  /// every cell of it counted by state, as read (pooled or not)
  pub by: Vec<u64>,
  /// the cells of it the next generation changes (of `next`; none without it)
  pub changes: u64,
}

/// `cells` counted by state.
fn count_states(cells: &[u8]) -> Vec<u64> {
  let mut by = vec![0u64; 256];
  for &c in cells {
    by[c as usize] += 1;
  }
  let n = by.iter().rposition(|&v| v > 0).map_or(1, |k| k + 1);
  by.truncate(n.max(1));
  by
}

impl SelCells {
  /// Pixels across and down at `k` cells a pixel.
  pub fn size(&self) -> (usize, usize) {
    (self.rect.w.div_ceil(self.k) as usize, self.rect.h.div_ceil(self.k) as usize)
  }
}

impl CellsData {
  /// The tiles the last generation stepped, the strips it stepped and those that changed.
  pub fn stepped(&self) -> (u64, u64, u64) {
    self.tiles.iter().filter_map(|t| t.stepped).fold((0, 0, 0), |(n, s, c), (st, ch)| (n + 1, s + (st & 0xFFFF).count_ones() as u64, c + ch.count_ones() as u64))
  }
  /// The tile at `(x, y)` (its first cell), and its index.
  pub fn tile_at(&self, x: i64, y: i64) -> Option<(usize, &CellTile)> {
    let (tx, ty) = (x.div_euclid(64) * 64, y.div_euclid(64) * 64);
    self.tiles.iter().enumerate().find(|(_, t)| t.x == tx && t.y == ty)
  }
}

/// Every tile plain cells can hold: as far as 32-bit tile coordinates reach.
const EVERY_TILE: Rect = Rect { x: -(1 << 37), y: -(1 << 37), w: 1 << 38, h: 1 << 38 };

/// The most cells Selection draws a frame: a larger selection is drawn at the smallest whole
/// number of cells a pixel's side that brings it under this.
pub const SEL_CELLS: u64 = 1 << 20;

/// The most cells Selection reads a frame: a selection larger than this is not read, and the
/// panel says so.
pub const SEL_READ: u64 = 1 << 24;

/// The universe about the live cells and the rectangle, asked of whatever holds it: its cells come later.
pub struct LocatorRead {
  later: ghl::Later<Vec<u8>>,
  frame: Rect,
  k: u64,
  /// what the session's thread took to ask
  took: std::time::Duration,
  /// it is on its way for as long as this lives ([`CellsShelf`])
  coming: Arc<()>,
}

/// What a locator is to be of: the box of the live cells and the rectangle, on the tiles' lattice, and the rectangle.
#[derive(Clone, Copy, Debug)]
struct About {
  frame: Rect,
  rect: Option<Rect>,
}

impl About {
  /// Whether a locator has it: of the same box, or one the rectangle lies in.
  fn is_in(&self, l: &Locator) -> bool {
    l.frame == self.frame || self.rect.is_none_or(|r| l.frame.intersect(&r) == r)
  }
}

impl LocatorRead {
  /// The locator, its cells waited for where they did not come yet; `prev`, the one read before, for what changed since.
  pub fn finish(self, prev: Option<&Locator>) -> Locator {
    let LocatorRead { later, frame, k, .. } = self;
    let generation = later.generation();
    let cells = later.wait();
    let (w, h) = (frame.w.div_ceil(k) as usize, frame.h.div_ceil(k) as usize);
    let cells = pool(&cells, frame.w as usize, frame.h as usize, k as usize);
    let changed = match prev {
      Some(p) if p.frame == frame && p.k == k && p.cells.len() == cells.len() => cells.iter().zip(&p.cells).map(|(a, b)| a != b).collect(),
      _ => Vec::new(),
    };
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Locator { seq, generation, frame, k, w, h, cells, changed }
  }
}

/// Whether a fetch of the plain cells' data asks for a locator with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locate {
  /// yes
  Now,
  /// where the last has not the rectangle or, while the universe stands, is not of its box
  Moved,
  /// one is on its way
  Coming,
}

/// The plain cells' data as they came: set down by the run that asks for them, or by the thread beside it before it wakes the window, and
/// taken from here by the app, so that none wait for the frame of a next generation. It outlives the fetch itself, which is begun anew with
/// every change of what is asked of the run; another universe has another.
#[derive(Default)]
pub struct CellsShelf {
  /// how many fetches were asked for, and the newest data, with which of those they are of
  asked: u64,
  data: Option<(u64, Arc<CellsData>)>,
  /// the locator read last, when, and with which of them it was asked for
  locator: Option<(Arc<Locator>, Stamp, u64)>,
  /// held by the read of another for as long as that is on its way
  coming: std::sync::Weak<()>,
  /// the least time to the next, by what asking for one took
  every: Option<std::time::Duration>,
}

impl CellsShelf {
  /// The newest data.
  pub fn data(&self) -> Option<Arc<CellsData>> {
    self.data.as_ref().map(|d| d.1.clone())
  }

  /// The data of the `n`th fetch set down, where none of a later one are there.
  fn set_down(&mut self, n: u64, d: CellsData) {
    if self.data.as_ref().is_none_or(|h| h.0 < n) {
      self.data = Some((n, Arc::new(d)));
    }
  }

  /// The locator asked for with the `n`th set down, likewise.
  fn set_locator(&mut self, n: u64, l: Locator) {
    if self.locator.as_ref().is_none_or(|h| h.2 < n) {
      self.locator = Some((Arc::new(l), Stamp::now(), n));
    }
  }

  /// Whether another locator is wanted with a fetch at generation `g`.
  fn wanted(&self, g: u64, running: bool) -> Locate {
    let every = self.every.unwrap_or(LOCATOR_EVERY);
    let old = self.locator.as_ref().is_none_or(|(l, at, _)| l.generation != g && (!running || at.elapsed() >= every));
    match old {
      // (a universe that stands waits for none: one on its way is of the run that stopped, and no cut is sure to follow it)
      _ if running && self.coming.strong_count() > 0 => Locate::Coming,
      true => Locate::Now,
      false => Locate::Moved,
    }
  }
}

/// The plain cells' fetch from one frame's cut to the next: the cells asked for that have not come, and the thread beside the run that makes
/// the data of those that came ([`CellsRead::finish`]): the selection's next generation and its counts, and the locator of up to four million
/// cells. On the session's thread, that took a run on the GPU 4 % of its generations with Selection alone open, and 7 % with Strips and Tiles
/// beside it (2026-12-24).
pub struct CellsFetch {
  follow: Arc<Mutex<TileFollow>>,
  shelf: Arc<Mutex<CellsShelf>>,
  wake: Wake,
  beside: Option<Aside<(u64, CellsRead), ()>>,
  pending: Option<(u64, CellsRead)>,
  /// the newest data a cut has seen on the shelf
  seen: u64,
}

impl CellsFetch {
  pub fn new(follow: Arc<Mutex<TileFollow>>, shelf: Arc<Mutex<CellsShelf>>, wake: Wake) -> CellsFetch {
    let seen = shelf.lock().expect("lock poisoned").data.as_ref().map_or(0, |d| d.0);
    CellsFetch { follow, shelf, wake, beside: None, pending: None, seen }
  }

  /// Whether the cells asked for last are still to come, or to be handed on.
  pub fn waits(&self) -> bool {
    self.pending.is_some()
  }

  /// Whether there are data on the shelf no cut has seen.
  fn news(&mut self) -> bool {
    let n = self.shelf.lock().expect("lock poisoned").data.as_ref().map_or(0, |d| d.0);
    std::mem::replace(&mut self.seen, n) < n
  }

  /// The data of the `n`th fetch's cells, their locator's among them, onto the shelf; whoever follows a tile told what is in it. `beside`:
  /// not on the session's thread, and how long it took is said.
  fn make(n: u64, mut r: CellsRead, follow: &Mutex<TileFollow>, shelf: &Mutex<CellsShelf>, beside: bool) {
    let from = Stamp::now();
    let (follows, locator, about) = (r.follows, r.locator.take(), r.about);
    let mut d = r.finish();
    if let Some(l) = locator {
      let (_coming, prev) = (l.coming.clone(), shelf.lock().expect("lock poisoned").locator.as_ref().map(|k| k.0.clone()));
      let l = l.finish(prev.as_deref());
      shelf.lock().expect("lock poisoned").set_locator(n, l);
    }
    // (the newest there is by now, be it asked for with these cells or with those before)
    d.locator = about.and_then(|a| shelf.lock().expect("lock poisoned").locator.as_ref().map(|k| k.0.clone()).filter(|l| a.is_in(l)));
    if let Some(s) = d.sel.as_ref().filter(|s| follows && s.tile && s.k == 1) {
      follow.lock().expect("lock poisoned").saw(s.rect, &s.cells);
    }
    if beside {
      d.took = from.elapsed().as_secs_f64();
    }
    shelf.lock().expect("lock poisoned").set_down(n, d);
  }

  /// One frame's cut later: cells that came go to the thread beside the run, which sets their data down as it has them. For a universe that
  /// stands all of it is waited for: no later cut is sure to come, and there is no run to hold up.
  pub fn turn(&mut self, running: bool) -> Did {
    if let (false, Some(b)) = (running, &self.beside) {
      b.settle();
    }
    let mut given = false;
    if let Some((n, r)) = self.pending.take() {
      if !running {
        Self::make(n, r, &self.follow, &self.shelf, false);
      } else if r.ready() && self.beside.as_ref().is_none_or(Aside::idle) {
        let (follow, shelf) = (self.follow.clone(), self.shelf.clone());
        let beside =
          self.beside.get_or_insert_with(|| Aside::new("visuals: the selection's cells", self.wake.clone(), move |(n, r), _| Self::make(n, r, &follow, &shelf, true)));
        beside.give((n, r));
        given = true;
      } else {
        self.pending = Some((n, r));
      }
    }
    match (self.news(), given) {
      (true, _) => Did::Fetched,
      (false, true) => Did::Part,
      (false, false) => Did::Nothing,
    }
  }

  /// Ask anew, where nothing [`waits`](CellsFetch::waits).
  pub fn ask(&mut self, u: &ghl::Universe, p: &Params, view: Rect) -> Did {
    let (n, locate) = {
      let mut shelf = self.shelf.lock().expect("lock poisoned");
      shelf.asked += 1;
      // (one of before the map was closed is none for when it is opened again)
      if !p.sel_map {
        shelf.locator = None;
      }
      let was = shelf.locator.as_ref().map(|k| k.0.frame);
      (shelf.asked, p.sel_map.then(|| (was, shelf.wanted(u.generation(), p.running))))
    };
    let r = CellsRead::ask(u, p, &mut self.follow.lock().expect("lock poisoned"), locate, view);
    if let Some(l) = &r.locator {
      let mut shelf = self.shelf.lock().expect("lock poisoned");
      (shelf.coming, shelf.every) = (Arc::downgrade(&l.coming), Some((l.took * LOCATOR_SHARE).clamp(LOCATOR_EVERY, super::pace::SELDOM)));
    }
    // (the tiles alone are data as they are)
    if !p.running || r.sel.is_none() && r.locator.is_none() {
      Self::make(n, r, &self.follow, &self.shelf, false);
      self.news();
      return Did::Fetched;
    }
    self.pending = Some((n, r));
    // (what the host holds is there at once)
    match self.turn(true) {
      Did::Nothing => Did::Part,
      did => did,
    }
  }
}

/// The selection's cells, asked for.
struct SelRead {
  later: ghl::Later<Vec<u8>>,
  /// the cells read: the selection's, with a ring about them where it is read whole
  read: Rect,
  rect: Rect,
  /// it is a tile's
  tile: bool,
  /// cells a pixel's side it is drawn at ([`sel_k`])
  k: u64,
}

/// What the plain cells' fetch asked at a frame's cut: the tiles plain cells hold and their live
/// cells, read at once (the host's, while they hold the state), and the selection's cells, which
/// come when whatever holds the state has them ([`ghl::Later`]).
pub struct CellsRead {
  data: CellsData,
  sel: Option<SelRead>,
  /// the locator asked for with them, and what theirs is to be of, whichever it comes to be
  locator: Option<LocatorRead>,
  about: Option<About>,
  rule: ghl::Rule,
  /// the rectangle is that of a tile followed
  follows: bool,
}

impl CellsRead {
  /// Ask: the tiles plain cells hold, each one's live cells, and the selection's cells (or the tile's followed) with a ring of one cell (for their next
  /// generation) or, at more than [`SEL_CELLS`], the cells themselves to be pooled.
  /// `locate`, where Selection draws where it lies: the box the locator read last is of, and whether another is wanted.
  pub fn ask(u: &ghl::Universe, p: &Params, follow: &mut TileFollow, locate: Option<(Option<Rect>, Locate)>, view: Rect) -> CellsRead {
    let bbox = p.bbox;
    let all = u.rule();
    let generation = u.generation();
    let rule = all.for_generation(generation).clone();
    let holder = u.holder();
    let mut d = CellsData { generation, holder: Some(holder), states: rule.states(), by_events: rule.network().is_none(), for_selection: p.sel_open, ..Default::default() };
    // (every tile there is, and not those about the box of the live cells: that is of a moment ago,
    // and a pattern that moves may have left it)
    d.tiles = u.cell_tiles(EVERY_TILE);
    // (every tile reports its live cells: `CellTile::live`)
    d.live = d.tiles.iter().map(|t| Some(t.live)).collect();
    if d.tiles.is_empty() {
      let none = |part| match holder {
        _ if bbox.is_none() => NoData::nothing_alive(),
        _ if d.by_events => NoData::stepped_by_events(&rule, part),
        // (they are held with the next generation)
        EngineKind::HostCells => NoData::waiting(),
        _ => NoData::held_by(holder, part),
      };
      (d.why, d.why_strips) = (Some(none(Part::Tiles)), Some(none(Part::Strips)));
    }
    // the rectangle: the one asked for, or the tile followed; the ring, the cell cursor's tile, one
    // plain cells hold under the pointer, or that one
    let sel = p.sel.or_else(|| p.sel_follow.then(|| follow.turn(u, &d.tiles, &d.live, view, p.on, p.running)).flatten().map(|r| (r, true)));
    let tile = |c| (tile_rect(c).x, tile_rect(c).y);
    d.ring = p.cursor.map(tile).or_else(|| p.on.cell().map(tile).filter(|&(x, y)| d.tiles.iter().any(|t| (t.x, t.y) == (x, y))));
    d.ring_under = d.ring.is_some();
    d.ring = d.ring.or_else(|| sel.filter(|s| s.1).map(|s| (s.0.x, s.0.y)));
    d.word = p.cursor.or(p.on.cell()).map(|(x, y)| (x.div_euclid(32) * 32, y));
    // the universe the rectangle lies in, to place it there: the box of the live cells and the
    // rectangle grown by a tile on the tiles' lattice, where it is small enough to read
    let mut about = None;
    let locator = locate.and_then(|(was, want)| {
      let b = match (bbox, sel) {
        (Some(b), Some((r, _))) => b.union(&r),
        (Some(b), None) => b,
        (None, Some((r, _))) => r,
        (None, None) => return None,
      };
      let lat = |v: i64, up: bool| if up { v.saturating_add(63).div_euclid(64) * 64 } else { v.div_euclid(64) * 64 };
      let (x0, y0) = (lat(b.x.saturating_sub(64), false), lat(b.y.saturating_sub(64), false));
      let (x1, y1) = (lat(b.x.saturating_add(b.w.min(i64::MAX as u64) as i64).saturating_add(64), true), lat(b.y.saturating_add(b.h.min(i64::MAX as u64) as i64).saturating_add(64), true));
      let (fw, fh) = (x1.abs_diff(x0), y1.abs_diff(y0));
      if fw.saturating_mul(fh) > LOCATOR_CELLS {
        d.locator_far = true;
        return None;
      }
      let frame = Rect::new(x0, y0, fw, fh);
      about = Some(About { frame, rect: sel.map(|s| s.0) });
      // (a box that grew is another one: while the run moves, the map there is still has the rectangle, and is read again in its time)
      let there = was.is_some_and(|f| f == frame || p.running && sel.is_none_or(|(r, _)| f.intersect(&r) == r));
      if want == Locate::Coming || want == Locate::Moved && there {
        return None;
      }
      let mut k = 1u64;
      while frame.w.div_ceil(k) * frame.h.div_ceil(k) > LOCATOR_PX {
        k *= 2;
      }
      let from = Stamp::now();
      let later = u.read_later(frame);
      Some(LocatorRead { later, frame, k, took: from.elapsed(), coming: Arc::new(()) })
    });
    d.sel_too_large = sel.filter(|(r, _)| r.w.saturating_mul(r.h) > SEL_READ).map(|(r, _)| r);
    let sel = sel.filter(|(r, _)| r.w.saturating_mul(r.h) <= SEL_READ).map(|(r, tile)| {
      let k = sel_k(r);
      // (a selection read whole carries a ring for its next generation; a pooled one does not)
      let read = if k == 1 { Rect::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2) } else { r };
      SelRead { later: u.read_later(read), read, rect: r, tile, k }
    });
    CellsRead { data: d, sel, locator, about, rule, follows: p.sel_follow }
  }

  /// Whether the cells are in, the selection's and the locator's: finishing then waits for nothing. (A thread that waits for cells of the
  /// GPU's holds up whoever presents a frame meanwhile, and the run behind it.)
  pub fn ready(&self) -> bool {
    self.sel.as_ref().is_none_or(|s| s.later.is_ready()) && self.locator.as_ref().is_none_or(|l| l.later.is_ready())
  }

  /// The data, of the generation they were asked at.
  pub fn finish(self) -> CellsData {
    let mut d = self.data;
    if let Some(l) = self.locator {
      d.locator = Some(Arc::new(l.finish(None)));
    }
    if let Some(SelRead { later, read, rect: r, tile, k }) = self.sel {
      let cells = later.wait();
      if k == 1 {
        let inner = crop(&cells, read.w as usize, 1, 1, r.w as usize, r.h as usize);
        let next = next_cells(&self.rule, &cells, read.w as usize, read.h as usize);
        let changes = if next.len() == inner.len() { inner.iter().zip(&next).filter(|(a, b)| a != b).count() as u64 } else { 0 };
        d.sel = Some(SelCells { rect: r, tile, k, by: count_states(&inner), cells: inner, next, changes });
      } else {
        let by = count_states(&cells);
        d.sel = Some(SelCells { rect: r, tile, k, cells: pool(&cells, r.w as usize, r.h as usize, k as usize), next: Vec::new(), by, changes: 0 });
      }
    }
    d
  }
}

/// The smallest whole number of cells a pixel's side that brings `r` under [`SEL_CELLS`] drawn.
pub fn sel_k(r: Rect) -> u64 {
  let n = r.w.saturating_mul(r.h);
  if n <= SEL_CELLS {
    return 1;
  }
  let mut k = ((n as f64 / SEL_CELLS as f64).sqrt().ceil() as u64).max(2);
  while r.w.div_ceil(k) * r.h.div_ceil(k) > SEL_CELLS {
    k += 1;
  }
  k
}

/// The `w` × `h` cells from `(x0, y0)` of a buffer `stride` cells across.
fn crop(cells: &[u8], stride: usize, x0: usize, y0: usize, w: usize, h: usize) -> Vec<u8> {
  let mut out = Vec::with_capacity(w * h);
  for y in 0..h {
    let a = (y0 + y) * stride + x0;
    out.extend_from_slice(&cells[a..a + w]);
  }
  out
}

/// `w` × `h` cells at `k` cells a pixel's side: the highest state a pixel covers.
pub fn pool(cells: &[u8], w: usize, h: usize, k: usize) -> Vec<u8> {
  let (pw, ph) = (w.div_ceil(k), h.div_ceil(k));
  let mut out = vec![0u8; pw * ph];
  for y in 0..h {
    let row = &cells[y * w..(y + 1) * w];
    let o = (y / k) * pw;
    for (x, &c) in row.iter().enumerate() {
      let p = &mut out[o + x / k];
      *p = (*p).max(c);
    }
  }
  out
}

/// The engine that holds the state, as a sentence names it.
pub fn holder_words(e: EngineKind) -> &'static str {
  match e {
    EngineKind::Host => "recursion",
    EngineKind::HostCells => "plain cells' engine",
    EngineKind::GpuPlain | EngineKind::GpuSharedTile => "GPU",
    EngineKind::GpuMemoHost | EngineKind::GpuMemo => "GPU's memo",
    EngineKind::Cycle => "cycle found",
  }
}

/// The inner cells of a block `w` × `h` (a ring of one cell about them) one generation on, as the
/// rule's own network computes them (`Network::trace`, a word of 32 cells at a time, as the engine
/// steps a universe); empty for a rule without a network.
pub fn next_cells(rule: &ghl::Rule, cells: &[u8], w: usize, h: usize) -> Vec<u8> {
  let Some(net) = rule.network() else { return Vec::new() };
  let (iw, ih) = (w - 2, h - 2);
  let planes = rule.planes() as usize;
  let at = |x: i64, y: i64| -> u8 {
    // (beyond the ring nothing was read: those cells count as empty, and only the cells of the
    // last word past the block's right edge read them)
    if x < -1 || y < -1 || x > iw as i64 || y > ih as i64 {
      0
    } else {
      cells[(y + 1) as usize * w + (x + 1) as usize]
    }
  };
  let mut next = vec![0u8; iw * ih];
  let mut words = vec![[0u32; 9]; planes];
  for y in 0..ih as i64 {
    let mut q = 0i64;
    while q < iw as i64 {
      for (k, wd) in words.iter_mut().enumerate() {
        for (pi, pos) in ghl::Pos::ALL.iter().enumerate() {
          let (ox, oy) = pos.offset();
          let mut v = 0u32;
          for i in 0..32i64 {
            v |= (((at(q + i + ox as i64, y + oy as i64) >> k) & 1) as u32) << i;
          }
          wd[pi] = v;
        }
      }
      let trace = net.trace(&net.trace_inputs(&words));
      for i in 0..32usize.min(iw - q as usize) {
        let mut s = 0u8;
        for (k, &o) in net.outputs().iter().enumerate() {
          s |= (((net.signal(&trace, o) >> i) & 1) as u8) << k;
        }
        next[y as usize * iw + q as usize + i] = s;
      }
      q += 32;
    }
  }
  next
}

/// The run's points as the session's thread reads them with every frame (`vis:run`).
pub fn run_overlay() -> ghl::live::Overlay {
  let plain = Mutex::new((None::<crate::work::Stamp>, None::<EngineTime>));
  ghl::live::Overlay::Custom(Arc::new(move |u, _view| {
    let mut pl = plain.lock().expect("lock poisoned");
    if pl.0.as_ref().is_none_or(|t| t.elapsed() >= PLAIN_EVERY) {
      pl.1 = u.gauges().engines.iter().find(|(k, _)| *k == EngineKind::HostCells).map(|(_, t)| *t);
      pl.0 = Some(crate::work::Stamp::now());
    }
    let holder = u.holder();
    let grid = if holder == EngineKind::HostCells { u.events_grid().map(|r| r.w.saturating_mul(r.h)) } else { None };
    let p = RunPoint { generation: u.generation(), work: u.work(), holder, plain: pl.1, grid, ran: u.ran().as_secs_f64(), at: 0.0 };
    ghl::live::Layer { name: RUN_LAYER.into(), payload: Some(Arc::new(p)), ..Default::default() }
  }))
}

/// The layer the run's points come under.
pub const RUN_LAYER: &str = "vis:run";

/// The rooms Events fits the cells in view into, a step each (its drawing's pictures: 139 × 131
/// cells at 2, 3 and 6 pixels a cell); the first step draws none.
pub const EVENTS_ROOM: [(usize, usize); 4] = [(0, 0), (278, 262), (417, 393), (834, 786)];

/// The cells evaluated that Events lists, maximized, at the most.
pub const EVENTS_LISTED: usize = 32;

/// Where Events reads what it draws (its maximized step's "Read from").
pub const EVENTS_READ: &str = "The cells in view are the viewport's own, fitted into the picture (`Universe::colours`); the cells evaluated are the engine's list for the generation it makes next (`Universe::events`), and the grid the rectangle it keeps a state per cell of (`Universe::events_grid`), read on the session's thread with the frame. The run so far is the engines' own count since the pattern was loaded or the run went back (`Universe::work`), read with every frame.";

/// What Events draws (`viseng.events`): the cells in view and those of them the next generation
/// evaluates, every cell it evaluates counted, and the grid the events keep a state per cell of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventsData {
  /// the pattern's name
  pub name: String,
  pub generation: u64,
  pub holder: Option<EngineKind>,
  /// the rule's states, and whether it has a gate network
  pub states: u32,
  pub network: bool,
  /// the rectangle the events keep a state per cell of (`Universe::events_grid`), while they hold
  /// the state
  pub grid: Option<Rect>,
  /// the cells in view: the rectangle read for the picture and the cells evaluated in it
  pub area: Rect,
  /// the cells the next generation evaluates, all of them; `None` where the events keep no list
  pub n: Option<u64>,
  /// the cells in view, fitted into the picture's room, where they were read
  pub view: Option<super::vis_film::Raster>,
  /// the cells in view the next generation evaluates
  pub events: Vec<(i64, i64)>,
  /// the first cells of the list, in its order, with their states (at most [`EVENTS_LISTED`])
  pub listed: Vec<(i64, i64, u8)>,
  /// the live cells, where what holds the state counts them as it goes
  pub population: Option<u128>,
  /// what reading the list took on the session's thread (seconds)
  pub took: f64,
  /// why the events keep no list, where they keep none
  pub why: Option<NoData>,
}

impl EventsData {
  /// The cells of the events' grid.
  pub fn grid_cells(&self) -> Option<u64> {
    self.grid.map(|g| g.w.saturating_mul(g.h))
  }
}

/// Events' data now: every cell the next generation evaluates, and those in `view`; with a `room`
/// (pixels across and down), the cells of `view` fitted into it. The events keep their list while
/// their engine holds the state; the cells in view are read where the host holds it (a dense grid
/// on the GPU would be brought to it for them).
pub fn events_read(u: &mut ghl::Universe, name: &str, view: Rect, room: (usize, usize), palette: &[[f32; 3]]) -> EventsData {
  let generation = u.generation();
  let rule = u.rule().for_generation(generation).clone();
  let holder = u.holder();
  let network = rule.network().is_some();
  let mut d = EventsData { name: name.to_string(), generation, holder: Some(holder), states: rule.states(), network, area: view, ..Default::default() };
  let host = matches!(holder, EngineKind::Host | EngineKind::HostCells);
  if host {
    d.population = Some(u.population());
  }
  if network {
    d.why = Some(NoData::stepped_in_strips(&rule));
  } else if holder != EngineKind::HostCells && d.population == Some(0) {
    // (nothing lives: nothing is evaluated, whatever holds the universe)
    d.n = Some(0);
  } else if holder != EngineKind::HostCells {
    d.why = Some(NoData::held_by(holder, Part::Events));
  } else {
    d.grid = u.events_grid();
    let t = crate::work::Stamp::now();
    let all = d.grid.map_or_else(Vec::new, |g| u.events(g));
    d.took = t.elapsed().as_secs_f64();
    d.n = Some(all.len() as u64);
    let (vx1, vy1) = (view.x.saturating_add(view.w.min(i64::MAX as u64) as i64), view.y.saturating_add(view.h.min(i64::MAX as u64) as i64));
    d.events = all.iter().filter(|&&(x, y)| x >= view.x && x < vx1 && y >= view.y && y < vy1).copied().collect();
    for &(x, y) in all.iter().take(EVENTS_LISTED) {
      let mut c = [0u8];
      u.read_region(Rect::new(x, y, 1, 1), &mut c);
      d.listed.push((x, y, c[0]));
    }
  }
  if room.0 > 0 && room.1 > 0 && host {
    d.view = Some(super::vis_film::raster_in(u, view, room, palette));
  }
  d
}

#[cfg(test)]
mod tests {
  use super::*;

  fn p(generation: u64, gens: u64, strips: u64) -> RunPoint {
    RunPoint { generation, work: Work { generations: gens, strips, strips_changed: strips / 2, tiles: strips / 4, ..Default::default() }, holder: EngineKind::HostCells, plain: None, grid: None, ran: 0.0, at: 0.0 }
  }

  #[test]
  fn the_run_is_noted_a_point_a_generation_and_begun_again_where_it_goes_back() {
    let mut l = RunLog::default();
    l.note(p(10, 10, 100));
    l.note(p(10, 10, 100));
    l.note(p(20, 20, 300));
    assert_eq!(l.points.len(), 2, "the same generation twice is one point");
    let s = l.plain();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].strips, 20.0, "200 strips over 10 generations: 20 a generation");
    assert_eq!(s[0].changed, 10.0);
    l.note(p(5, 5, 50));
    assert_eq!((l.points.len(), l.begun), (1, 1), "a rewind begins the run again");
  }

  #[test]
  fn a_full_log_thins_its_older_half() {
    let mut l = RunLog::default();
    for g in 1..=(RUN_KEPT as u64 + 1) {
      l.note(p(g, g, g * 10));
    }
    assert!(l.points.len() <= RUN_KEPT, "{}", l.points.len());
    assert_eq!(l.points.last().unwrap().generation, RUN_KEPT as u64 + 1, "the newest is kept");
    assert_eq!(l.points[0].generation, 1, "and the first");
  }

  /// A soup of Life on the host, and what Selection asks of it with its map while it runs.
  fn soup() -> (ghl::Universe, Params, Rect) {
    let mut u = ghl::Universe::new(ghl::Rule::named("B3/S23").unwrap(), ghl::Config::cpu()).unwrap();
    u.load(&ghl::Pattern::Cells(crate::results::harness_soup(256, 1)), (0, 0)).unwrap();
    let whole = Rect::new(0, 0, 256, 256);
    (u, Params { sel: Some((Rect::new(64, 64, 64, 64), true)), bbox: Some(whole), running: true, sel_open: true, sel_map: true, ..Default::default() }, whole)
  }

  /// spec: viseng.selection
  #[test]
  fn a_map_is_never_followed_by_the_one_before_it() {
    let (mut u, p, view) = soup();
    let (follow, shelf) = (Mutex::new(TileFollow::default()), Mutex::new(CellsShelf::default()));
    let ask = |u: &ghl::Universe, want| CellsRead::ask(u, &p, &mut follow.lock().unwrap(), Some((None, want)), view);
    let shown = || shelf.lock().unwrap().data().map(|d| (d.generation, d.locator.as_ref().map(|l| l.generation)));
    CellsFetch::make(1, ask(&u, Locate::Now), &follow, &shelf, true);
    assert_eq!(shown(), Some((0, Some(0))));
    // one asked for with another map, and the next asked for while that is on its way
    u.step(8);
    let second = ask(&u, Locate::Now);
    u.step(8);
    let third = ask(&u, Locate::Coming);
    CellsFetch::make(2, second, &follow, &shelf, true);
    assert_eq!(shown(), Some((8, Some(8))));
    CellsFetch::make(3, third, &follow, &shelf, true);
    assert_eq!(shown(), Some((16, Some(8))), "the newest map there is, though it had not come when these cells were asked for");
    // data that come after those of a later fetch are passed over
    CellsFetch::make(2, ask(&u, Locate::Moved), &follow, &shelf, true);
    assert_eq!(shown(), Some((16, Some(8))));
    // and so is a map that comes after a later one: of the run that was paused, whose helper was still at it
    let late = ask(&u, Locate::Now);
    u.step(8);
    CellsFetch::make(5, ask(&u, Locate::Now), &follow, &shelf, false);
    CellsFetch::make(4, late, &follow, &shelf, true);
    CellsFetch::make(6, ask(&u, Locate::Moved), &follow, &shelf, false);
    assert_eq!(shown(), Some((24, Some(24))));
  }

  /// spec: viseng.selection
  #[test]
  fn a_run_whose_box_grows_reads_its_map_no_sooner_for_it() {
    let (u, p, view) = soup();
    let asks = |p: &Params, was: Rect| CellsRead::ask(&u, p, &mut TileFollow::default(), Some((Some(was), Locate::Moved)), view).locator.is_some();
    // the map there is, of a smaller box that has the rectangle, and of one that has not
    let (has, not) = (Rect::new(0, 0, 192, 192), Rect::new(128, 128, 192, 192));
    assert_eq!([asks(&p, has), asks(&p, not)], [false, true], "while the run moves");
    let stands = Params { running: false, ..p.clone() };
    assert_eq!([asks(&stands, has), asks(&stands, not)], [true, true], "and of a universe that stands");
  }

  /// spec: viseng.selection
  #[test]
  fn a_map_that_was_given_up_is_asked_for_again() {
    let (u, p, view) = soup();
    let mut shelf = CellsShelf::default();
    assert_eq!(shelf.wanted(0, true), Locate::Now);
    let r = CellsRead::ask(&u, &p, &mut TileFollow::default(), Some((None, Locate::Now)), view);
    shelf.coming = Arc::downgrade(&r.locator.as_ref().expect("asked for").coming);
    assert_eq!(shelf.wanted(8, true), Locate::Coming);
    assert_eq!(shelf.wanted(8, false), Locate::Now, "a universe that stands waits for none of the run that stopped");
    // (the run's fetches are begun anew with every panel opened or closed: what was on its way goes with them)
    drop(r);
    assert_eq!(shelf.wanted(8, true), Locate::Now);
  }

  #[test]
  fn a_large_selection_is_pooled_to_its_highest_state() {
    assert_eq!(sel_k(Rect::new(0, 0, 1024, 1024)), 1);
    let k = sel_k(Rect::new(0, 0, 4096, 4096));
    assert!(4096u64.div_ceil(k).pow(2) <= SEL_CELLS && k >= 2, "{k}");
    let cells = [0, 1, 0, 0, 0, 0, 0, 2, 3];
    // (a pixel of two cells a side: the first row's two cells and the second's; the third column's
    // half pixel; the last row's)
    assert_eq!(pool(&cells, 3, 3, 2), vec![1, 0, 2, 3]);
  }
}
