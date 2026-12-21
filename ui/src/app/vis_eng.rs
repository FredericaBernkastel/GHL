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
    self
      .points
      .windows(2)
      .filter_map(|w| {
        let d = w[1].work.since(&w[0].work);
        (d.generations > 0).then(|| {
          let n = d.generations as f64;
          PlainSpan { from: w[0].generation, generation: w[1].generation, ran: d.generations, strips: d.strips as f64 / n, changed: d.strips_changed as f64 / n, tiles: d.tiles as f64 / n, events: d.events as f64 / n }
        })
      })
      .collect()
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
  /// the tile the engine's visuals ring (its first cell): the cursor's, or with no cursor the tile
  /// Selection follows
  pub ring: Option<(i64, i64)>,
  /// the cursor's word (its first cell, its row), where a cursor is placed: framed in Selection
  pub word: Option<(i64, i64)>,
  /// the universe about the live cells and the rectangle, as Selection places the rectangle in it,
  /// where it is asked (read again at most every [`LOCATOR_EVERY`] while the run moves)
  pub locator: Option<Arc<Locator>>,
  /// the universe about them is too large to read for the locator
  pub locator_far: bool,
  /// the rectangle asked for, where it is too large to read ([`SEL_READ`])
  pub sel_too_large: Option<Rect>,
  /// why no tile is drawn, where none is
  pub why: Option<String>,
}

/// The universe about the live cells and the rectangle, at `k` cells a pixel's side: the highest
/// state of each block (`frame` the box of both grown by a tile on the tiles' lattice, `w` × `h`
/// pixels), of generation `generation`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Locator {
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

/// The tile Selection follows where no cursor names one and nothing is selected: the tile whose
/// strips changed most, kept while its strips change, another picked once it has stood still for
/// [`super::visuals::STILL_FOR`] (as the word's visuals follow the busiest word: `Lively`); until a
/// generation has changed any, the tile with the most live cells.
#[derive(Default)]
pub struct TileFollow {
  pub tile: Option<(i64, i64)>,
  since: Option<crate::work::Stamp>,
}

impl TileFollow {
  /// The tile to follow among `tiles` (with their live cells, where read), the one nearest
  /// `middle` among equals.
  pub fn turn(&mut self, tiles: &[CellTile], live: &[Option<u32>], middle: (i64, i64)) -> Option<(i64, i64)> {
    let changed = |t: &CellTile| t.stepped.map_or(0, |s| s.1.count_ones());
    let held = self.tile.and_then(|p| tiles.iter().find(|t| (t.x, t.y) == p));
    match held {
      Some(t) if changed(t) > 0 => self.since = Some(crate::work::Stamp::now()),
      Some(_) if self.since.is_some_and(|s| s.elapsed() < super::visuals::STILL_FOR) => {}
      _ => {
        let dist = |t: &CellTile| (t.x + 32 - middle.0).unsigned_abs().saturating_add((t.y + 32 - middle.1).unsigned_abs());
        let best = tiles.iter().enumerate().max_by(|(i, a), (j, b)| {
          let (la, lb) = (live.get(*i).copied().flatten().unwrap_or(0), live.get(*j).copied().flatten().unwrap_or(0));
          (changed(a), la).cmp(&(changed(b), lb)).then(dist(b).cmp(&dist(a)))
        });
        if let Some((_, t)) = best {
          self.tile = Some((t.x, t.y));
          self.since = Some(crate::work::Stamp::now());
        } else {
          self.tile = None;
        }
      }
    }
    self.tile
  }
}

/// The most cells Selection draws a frame: a larger selection is drawn at the smallest whole
/// number of cells a pixel's side that brings it under this.
pub const SEL_CELLS: u64 = 1 << 20;

/// The most cells Selection reads a frame: a selection larger than this is not read, and the
/// panel says so.
pub const SEL_READ: u64 = 1 << 24;

/// What the plain cells' fetch asked at a frame's cut: the tiles plain cells hold and their live
/// cells, read at once (the host's, while they hold the state), and the selection's cells, which
/// come when whatever holds the state has them ([`ghl::Later`]).
pub struct CellsRead {
  data: CellsData,
  sel: Option<(ghl::Later<Vec<u8>>, Rect, Rect, bool, u64)>,
  locator: Option<(ghl::Later<Vec<u8>>, Rect, u64, u64)>,
  rule: ghl::Rule,
}

impl CellsRead {
  /// Ask: the tiles plain cells hold about the box of the live cells, each one's live cells, and
  /// the selection's cells
  /// with a ring of one cell (for their next generation) or, at more than [`SEL_CELLS`], the
  /// cells themselves to be pooled.
  /// `locate`, where Selection is open: the locator kept, and whether it is due to be read again
  /// (it is read again anyway where the universe about the rectangle moved).
  pub fn ask(
    u: &ghl::Universe,
    bbox: Option<Rect>,
    sel: Option<(Rect, bool)>,
    follow: Option<&mut TileFollow>,
    cursor: Option<(i64, i64)>,
    locate: Option<(Option<Arc<Locator>>, bool)>,
    middle: (i64, i64),
  ) -> CellsRead {
    let all = u.rule();
    let generation = u.generation();
    let rule = all.for_generation(generation).clone();
    let holder = u.holder();
    let mut d = CellsData { generation, holder: Some(holder), states: rule.states(), ..Default::default() };
    match bbox {
      None => d.why = Some("nothing lives in the universe".into()),
      Some(b) => {
        // (the tiles beside a live cell are held too: one tile further on every side)
        let around = Rect::new(b.x - 64, b.y - 64, b.w + 128, b.h + 128);
        d.tiles = u.cell_tiles(around);
        if d.tiles.is_empty() {
          d.why = Some(format!("plain cells do not hold the state: the {} does", holder_words(holder)));
        } else {
          // (every tile reports its live cells: `CellTile::live`)
          d.live = d.tiles.iter().map(|t| Some(t.live)).collect();
        }
      }
    }
    // the rectangle: the one asked for, or the tile followed; the ring, the cursor's tile or that
    let sel = sel.or_else(|| follow.and_then(|f| f.turn(&d.tiles, &d.live, middle)).map(|(x, y)| (Rect::new(x, y, 64, 64), true)));
    d.ring = cursor.map(|(x, y)| (x.div_euclid(64) * 64, y.div_euclid(64) * 64)).or_else(|| sel.filter(|s| s.1).map(|s| (s.0.x, s.0.y)));
    d.word = cursor.map(|(x, y)| (x.div_euclid(32) * 32, y));
    // the universe the rectangle lies in, to place it there: the box of the live cells and the
    // rectangle grown by a tile on the tiles' lattice, where it is small enough to read
    let mut kept = None;
    let locator = locate.and_then(|(was, due)| {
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
      if let Some(l) = was.filter(|l| l.frame == frame && !due) {
        kept = Some(l);
        return None;
      }
      let mut k = 1u64;
      while frame.w.div_ceil(k) * frame.h.div_ceil(k) > LOCATOR_PX {
        k *= 2;
      }
      Some((u.read_later(frame), frame, k, generation))
    });
    d.locator = kept;
    d.sel_too_large = sel.filter(|(r, _)| r.w.saturating_mul(r.h) > SEL_READ).map(|(r, _)| r);
    let sel = sel.filter(|(r, _)| r.w.saturating_mul(r.h) <= SEL_READ).map(|(r, tile)| {
      let k = sel_k(r);
      // (a selection read whole carries a ring for its next generation; a pooled one does not)
      let read = if k == 1 { Rect::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2) } else { r };
      (u.read_later(read), read, r, tile, k)
    });
    CellsRead { data: d, sel, locator, rule }
  }

  /// Whether the selection's cells are in: finishing then waits for nothing.
  pub fn ready(&self) -> bool {
    self.sel.as_ref().is_none_or(|s| s.0.is_ready()) && self.locator.as_ref().is_none_or(|l| l.0.is_ready())
  }

  /// The data, of the generation they were asked at; `prev`, the locator read before, for what
  /// changed in the new one.
  pub fn finish(self, prev: Option<&Locator>) -> CellsData {
    let mut d = self.data;
    if let Some((later, frame, k, generation)) = self.locator {
      let cells = later.wait();
      let (w, h) = (frame.w.div_ceil(k) as usize, frame.h.div_ceil(k) as usize);
      let cells = pool(&cells, frame.w as usize, frame.h as usize, k as usize);
      let changed = match prev {
        Some(p) if p.frame == frame && p.k == k && p.cells.len() == cells.len() => cells.iter().zip(&p.cells).map(|(a, b)| a != b).collect(),
        _ => Vec::new(),
      };
      d.locator = Some(Arc::new(Locator { generation, frame, k, w, h, cells, changed }));
    }
    if let Some((later, read, r, tile, k)) = self.sel {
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
    let p = RunPoint { generation: u.generation(), work: u.work(), holder, plain: pl.1, grid, at: 0.0 };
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

/// Why the events keep no list for a rule with a gate network (the words of its overlay's lamp).
pub const EVENTS_NETWORK: &str = "the rule has a gate network, and the events step only rules without one";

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
  pub why: Option<String>,
  /// why the cells in view are not drawn, where a picture is asked and they are not
  pub why_view: Option<String>,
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
    d.why = Some(EVENTS_NETWORK.into());
  } else if holder != EngineKind::HostCells && d.population == Some(0) {
    // (nothing lives: nothing is evaluated, whatever holds the universe)
    d.n = Some(0);
  } else if holder != EngineKind::HostCells {
    d.why = Some(format!("the {} holds the state: the events keep no list now", holder_words(holder)));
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
  if room.0 > 0 && room.1 > 0 {
    if host {
      d.view = Some(super::vis_film::raster_in(u, view, room, palette));
    } else {
      d.why_view = Some(format!("the {} holds the state: the cells in view are not read for this picture", holder_words(holder)));
    }
  }
  d
}

#[cfg(test)]
mod tests {
  use super::*;

  fn p(generation: u64, gens: u64, strips: u64) -> RunPoint {
    RunPoint { generation, work: Work { generations: gens, strips, strips_changed: strips / 2, tiles: strips / 4, ..Default::default() }, holder: EngineKind::HostCells, plain: None, grid: None, at: 0.0 }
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
