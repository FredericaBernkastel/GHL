//! Lanes (ui/spec.html, `viseng.lanes`): one workgroup of the GPU's active-tile kernel stepping
//! its tile through the generations of a dispatch, lane by lane, worked out on the host with the
//! rule's own network from the tile's window of cells, as the kernel steps it
//! (ghl/src/gpu/kernels.rs, `active_tile`): the band of rows a generation still steps, the lanes
//! that ran, those the kernel skips (the words their cells read are empty, and the rule keeps
//! nothing from nothing), and the tile it writes back, checked against the host's own kernel
//! (`ghl::cpu::Leaf`) on the same window.
//!
//! The window is read at a cut of the run (`Universe::read_later`: where the GPU holds the cells,
//! nothing waits for it) and stepped beside the run (`work::Aside`); the panel plays its
//! generations at the pace its settings give it (`vis_set::SPEED`, six a second as shipped), and the next
//! window is read once they have played.

use std::sync::Mutex;

use ghl::{inspect::GpuEpoch, EngineKind, Pos, Rect, Rule};

use super::{
  lively::{Look, On},
  visuals::the_same,
};
use crate::nodata::{NoData, Part};

/// What the last generation of a dispatch is held for before the next window is read (seconds).
pub const LANES_HOLD: f64 = 0.5;

/// What a lane did in a generation ([`LanesData::lanes`]): not stepped (outside the band, or
/// outside the GPU's grid), skipped, ran; or the window as loaded, before any generation.
pub const OUT: u8 = 0;
pub const SKIPPED: u8 = 1;
pub const RAN: u8 = 2;
pub const LOADED: u8 = 3;

/// The cells a lane holds: a word of a row of the window.
pub const LANE_CELLS: usize = 32;

/// Where Lanes reads what it draws (its maximized step's "Read from").
pub const LANES_READ: &str = "Computed for the visual on the host, with the rule's own network (`Network::eval64`), as the GPU's workgroup steps it: the window of one tile of the GPU's grid (`Universe::gpu_epoch`), read from the universe (`Universe::read_later`), through the generations of one dispatch, a band of rows a generation and the lanes the kernel skips. The tile it ends with is checked against the host's own kernel on the same window (`cpu::Leaf`).";

/// One workgroup's dispatch as Lanes draws it: the window as loaded and after every generation,
/// and what each lane did in each.
#[derive(Clone, Debug, Default)]
pub struct LanesData {
  /// the generation the window was read at: the dispatch's first
  pub generation: u64,
  /// why no workgroup is drawn
  pub why: Option<NoData>,
  pub holder: Option<EngineKind>,
  /// the tile, in the GPU's grid; its cells across and down; the grid's tiles across and down
  pub tile: (u32, u32),
  pub tile_cells: (u32, u32),
  pub tiles: (u32, u32),
  /// the cursor, the pointer or the panel's lock named the tile (else it is the busiest of the last
  /// epoch)
  pub named: bool,
  /// the cell the panel was locked on when the window was asked for (`vis.lock`)
  pub locked: Option<(i64, i64)>,
  /// the generations of a dispatch
  pub k: u32,
  /// the window: the tile, a lane more at either side and `k` rows above and below
  pub window: Rect,
  /// lanes across
  pub nw: usize,
  /// the window's cells as loaded and after each generation (`k + 1` of them, row by row)
  pub frames: Vec<Vec<u8>>,
  /// what each lane did, as loaded and in each generation (`nw` a row)
  pub lanes: Vec<Vec<u8>>,
  /// per generation, from the first: lanes that ran, lanes skipped, lanes in the band (within the
  /// grid)
  pub ran: Vec<u32>,
  pub skipped: Vec<u32>,
  pub band: Vec<u32>,
  /// the words a lane's cells read besides its own, and whether the rule keeps an empty
  /// neighbourhood empty at both parities (the kernel skips a lane only then)
  pub words: usize,
  pub quiet: bool,
  /// stepped with the rule's network (a rule without one: by the host's own kernel)
  pub network: bool,
  /// the tile it writes back against the host's own kernel on the same window: the cells that
  /// differ (none: not checked)
  pub differs: Option<u64>,
  /// the last epoch's dispatches that stepped this tile, of how many
  pub stepped: Option<(u32, usize)>,
  /// the kernel the GPU runs
  pub kernel: String,
  pub states: u32,
  /// what working it out took beside the run (seconds)
  pub took: f64,
  /// a number a window read: the panel plays a new one from its first generation
  pub seq: u64,
}

impl LanesData {
  /// The window's cells across and down.
  pub fn ww(&self) -> usize {
    self.window.w as usize
  }
  pub fn wh(&self) -> usize {
    self.window.h as usize
  }
  /// The tile's own cells, the middle of the window; none where no workgroup is drawn.
  pub fn tile_rect(&self) -> Option<Rect> {
    let (w, h) = self.tile_cells;
    (self.why.is_none() && w > 0 && h > 0).then(|| Rect::new(self.window.x + LANE_CELLS as i64, self.window.y + self.k as i64, w as u64, h as u64))
  }
  /// The generation of the dispatch shown `elapsed` seconds after it came (0: as loaded), played at
  /// `speed` generations a second.
  pub fn shown(&self, elapsed: f64, speed: i32) -> usize {
    ((elapsed.max(0.0) * speed as f64).floor() as usize).min(self.frames.len().saturating_sub(1))
  }
  /// The dispatch as it was at generation `gi`: what came after left out.
  pub fn played_to(&self, gi: usize) -> LanesData {
    let mut d = self.clone();
    d.frames.truncate(gi + 1);
    d.lanes.truncate(gi + 1);
    d.ran.truncate(gi);
    d.skipped.truncate(gi);
    d.band.truncate(gi);
    d
  }
  /// The lanes in the band at generation `gi` had none been skipped, summed from the first.
  pub fn band_so_far(&self, gi: usize) -> u64 {
    self.band.iter().take(gi).map(|&b| b as u64).sum()
  }
}

/// What a window is asked with: the data's header, the rule, and the lanes and rows of the window
/// within the GPU's grid (lanes `q0..q1`, rows `r0..r1`: the kernel reads nothing outside it).
pub struct LanesAsk {
  data: LanesData,
  rule: Rule,
  inside: (usize, usize, usize, usize),
}

/// A job for the thread beside the run.
pub enum LanesJob {
  /// no workgroup to step: why, as the data say
  Why(LanesData),
  /// a window read: its cells, row by row
  Window(LanesAsk, Vec<u8>),
}

/// The GPU's grid as the last ask found it: the cursor's tile is found in it at every frame, and
/// the grid asked for again only when a window is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Geometry {
  x: i64,
  y: i64,
  tile: (u32, u32),
  nx: u32,
  ny: u32,
}

impl Geometry {
  fn tile_at(&self, (cx, cy): (i64, i64)) -> Option<(u32, u32)> {
    let (tx, ty) = ((cx - self.x).div_euclid(self.tile.0.max(1) as i64), (cy - self.y).div_euclid(self.tile.1.max(1) as i64));
    (tx >= 0 && ty >= 0 && tx < self.nx as i64 && ty < self.ny as i64).then_some((tx as u32, ty as u32))
  }
}

/// Who held the state, the cell the panel is locked on, and the tile it or the cursor names.
type LanesKey = (EngineKind, Option<(i64, i64)>, Option<(u32, u32)>);

/// What the last ask was of: who held the state and the tile named, the generation, when, and what
/// it plays.
struct Asked {
  key: LanesKey,
  generation: u64,
  at: crate::work::Stamp,
  /// the generations its dispatch has
  k: u32,
}

/// The positions the cells of `gens` generations from `g` read: their networks' (an alternating
/// rule's two), else the neighbourhood's fields.
fn read_positions(rule: &ghl::Rule, g: u64, gens: usize) -> Vec<Pos> {
  let nets: Vec<Option<&ghl::Network>> = (0..gens.max(1)).map(|i| rule.for_generation(g + i as u64).network()).collect();
  if !nets.iter().all(|n| n.is_some()) {
    return rule.neighbourhood().fields().to_vec();
  }
  let mut pos: Vec<Pos> = Vec::new();
  for p in nets.iter().flatten().flat_map(|n| n.positions()) {
    if !pos.contains(&p) {
      pos.push(p);
    }
  }
  pos
}

/// The words about a lane that the kernel loads for the rule (none drawn: the legend's words).
fn words_read(rule: &ghl::Rule, g: u64) -> usize {
  Loads::of(&read_positions(rule, g, 2)).count()
}

/// The most generations a dispatch of the active tiles runs (`Tuning::gpu`'s tile shapes).
const K_MOST: u32 = 16;
// (over a universe that stands the window draws it to its end, and its last generation's glow, `App::lanes_plays`)
const _: () = assert!((K_MOST as f64 + 1.0) / crate::vis_set::SPEED_LEAST as f64 + (super::light::FALL.1 as f64) < super::rest::LONGEST);

/// How long a dispatch of `k` generations plays at `speed` a second, its last held (seconds).
pub fn plays(k: u32, speed: i32) -> f64 {
  (k as f64 + 1.0) / speed.max(1) as f64 + LANES_HOLD
}

/// Lanes' fetch on the session's thread: a window in flight, and what the last ask was of.
#[derive(Default)]
pub struct LanesFetch {
  pending: Option<(ghl::Later<Vec<u8>>, LanesAsk)>,
  asked: Option<Asked>,
  geometry: Option<Geometry>,
  seq: u64,
  /// the tile the pointer was on last where something lived in it: followed while the GPU steps it
  look: Look,
  followed: Option<Rect>,
}

impl LanesFetch {
  /// The tile of the GPU's grid the cell `(x, y)` lies in, as the last ask found the grid; none
  /// where no grid is known, or it does not reach the cell.
  pub fn tile_of(&self, x: i64, y: i64) -> Option<Rect> {
    let g = self.geometry?;
    let (tx, ty) = g.tile_at((x, y))?;
    let (w, h) = (g.tile.0 as i64, g.tile.1 as i64);
    Some(Rect::new(g.x + tx as i64 * w, g.y + ty as i64 * h, w as u64, h as u64))
  }
  /// One frame's turn: a window read at an earlier cut handed on where it is in (at once, where
  /// the universe stands); another asked where the dispatch shown has played and the run moved on,
  /// the cursor went to another tile, or what holds the state changed.
  /// `locked`: a cell of the tile the panel is locked on, in place of the cursor's (`vis.lock`).
  #[allow(clippy::too_many_arguments, reason = "what a turn turns on, each from another place")]
  pub fn turn(&mut self, u: &ghl::Universe, cursor: Option<(i64, i64)>, locked: Option<(i64, i64)>, on: On, middle: Option<(i64, i64)>, running: bool, speed: i32) -> Option<LanesJob> {
    let cursor = locked.or(cursor);
    // the tile under the pointer, where something lives in it, and that one still once the pointer
    // is elsewhere
    let under = on.cell().and_then(|(x, y)| self.tile_of(x, y));
    if cursor.is_some() {
      self.followed = None;
    } else if let Some((r, _)) = self.look.turn(u, under.filter(|_| under != self.followed), running) {
      self.followed = Some(r);
    }
    let cursor = cursor.or(self.followed.map(|r| (r.x + r.w as i64 / 2, r.y + r.h as i64 / 2)));
    if let Some((r, a)) = self.pending.take() {
      if r.is_ready() || !running {
        return Some(LanesJob::Window(a, r.wait()));
      }
      self.pending = Some((r, a));
      return None;
    }
    let (g, holder) = (u.generation(), u.holder());
    let key = (holder, locked, cursor.and_then(|c| self.geometry.and_then(|geo| geo.tile_at(c))));
    // (a run gone back, or another pattern: at once; and a universe that stands, stepped by hand,
    // publishes no frame after this one to ask again in when the dispatch shown has played)
    let due = self.asked.as_ref().is_none_or(|a| a.key != key || g < a.generation || (a.generation != g && (!running || a.at.elapsed().as_secs_f64() >= plays(a.k, speed))));
    if !due {
      return None;
    }
    self.seq += 1;
    let rule = u.rule();
    let mut d = LanesData { generation: g, holder: Some(holder), locked, seq: self.seq, states: rule.states(), words: words_read(&rule, g), ..Default::default() };
    let asked = |key, k: u32| Some(Asked { key, generation: g, at: crate::work::Stamp::now(), k });
    if !holder.on_gpu() {
      self.geometry = None;
      self.asked = asked((holder, locked, None), 16);
      d.why = Some(NoData::held_by(holder, Part::Workgroups));
      return Some(LanesJob::Why(d));
    }
    let Some(e) = u.gpu_epoch() else {
      self.geometry = None;
      self.asked = asked((holder, locked, None), 16);
      d.why = Some(match holder {
        EngineKind::GpuMemo | EngineKind::GpuMemoHost => NoData::held_by(holder, Part::Workgroups),
        _ => NoData::no_epoch(),
      });
      return Some(LanesJob::Why(d));
    };
    let geo = Geometry { x: e.x, y: e.y, tile: e.tile, nx: e.nx, ny: e.ny };
    self.geometry = Some(geo);
    let mut named = cursor.and_then(|c| geo.tile_at(c));
    // (the one followed was at rest through the last epoch of a run, and the pointer is not on it
    // nor on a panel that shows it: the busiest)
    let steps = |(tx, ty): (u32, u32)| e.stepped.get(ty as usize * e.nx as usize + tx as usize).is_some_and(|&n| n > 0);
    if running && self.followed.is_some() && on != On::Panel && under != self.followed && !named.is_some_and(steps) {
      (self.followed, named) = (None, None);
    }
    self.asked = asked((holder, locked, named), e.k.max(1));
    d.kernel = e.kernel.clone();
    d.tiles = (e.nx, e.ny);
    if e.k == 0 {
      d.why = Some(NoData::epoch_without_tiles(true));
      return Some(LanesJob::Why(d));
    }
    // (a lock is of cells: where the grid does not reach them, no other tile stands in for theirs)
    if locked.is_some() && named.is_none() {
      d.why = Some(NoData::outside_grid());
      return Some(LanesJob::Why(d));
    }
    let (tx, ty) = named.unwrap_or_else(|| busiest(&e, middle));
    let (tw, th, k) = (e.tile.0 as i64, e.tile.1 as i64, e.k as i64);
    let window = Rect::new(e.x + tx as i64 * tw - LANE_CELLS as i64, e.y + ty as i64 * th - k, (tw + 2 * LANE_CELLS as i64) as u64, (th + 2 * k) as u64);
    let nw = window.w as usize / LANE_CELLS;
    // the window's lanes and rows within the grid (its groups across: `w / 32`)
    let twg = tw / LANE_CELLS as i64;
    let gw = (e.w / LANE_CELLS as u64) as i64;
    let first_group = tx as i64 * twg - 1;
    let (q0, q1) = ((-first_group).clamp(0, nw as i64) as usize, (gw - first_group).clamp(0, nw as i64) as usize);
    let first_row = ty as i64 * th - k;
    let (r0, r1) = ((-first_row).clamp(0, window.h as i64) as usize, (e.h as i64 - first_row).clamp(0, window.h as i64) as usize);
    d.tile = (tx, ty);
    d.tile_cells = e.tile;
    d.named = named.is_some();
    d.k = e.k;
    d.window = window;
    d.nw = nw;
    let i = ty as usize * e.nx as usize + tx as usize;
    d.stepped = e.stepped.get(i).map(|&n| (n, e.dispatches.len()));
    let ask = LanesAsk { data: d, rule, inside: (q0, q1, r0, r1) };
    let r = u.read_later(window);
    if running {
      self.pending = Some((r, ask));
      None
    } else {
      Some(LanesJob::Window(ask, r.wait()))
    }
  }
}

/// The tile shown where the cursor names none: the one the last epoch stepped most, the nearest
/// to `middle` (the middle of the cells in view) among those; where it stepped none, the tile at
/// the middle of the live cells (or of the view), within the grid.
fn busiest(e: &GpuEpoch, middle: Option<(i64, i64)>) -> (u32, u32) {
  let (nx, ny) = (e.nx.max(1) as i64, e.ny.max(1) as i64);
  let (tw, th) = (e.tile.0.max(1) as i64, e.tile.1.max(1) as i64);
  let mid = middle.or(e.start.map(|(x0, y0, x1, y1)| ((x0 + x1) / 2, (y0 + y1) / 2))).unwrap_or((e.x + e.w as i64 / 2, e.y + e.h as i64 / 2));
  let (mx, my) = (((mid.0 - e.x).div_euclid(tw)).clamp(0, nx - 1), ((mid.1 - e.y).div_euclid(th)).clamp(0, ny - 1));
  let most = e.stepped.iter().copied().max().unwrap_or(0);
  if most == 0 {
    return (mx as u32, my as u32);
  }
  let mut best = (mx, my, i64::MAX);
  for (i, &n) in e.stepped.iter().enumerate() {
    if n != most {
      continue;
    }
    let (x, y) = (i as i64 % nx, i as i64 / nx);
    let dist = (x - mx).pow(2) + (y - my).pow(2);
    if dist < best.2 {
      best = (x, y, dist);
    }
  }
  (best.0 as u32, best.1 as u32)
}

/// The words of the rows about a lane a kernel loads, by the positions its cells read
/// (ghl/src/gpu/kernels.rs, `needs`).
#[derive(Clone, Copy, Debug)]
struct Loads {
  up: bool,
  down: bool,
  left: bool,
  right: bool,
  ul: bool,
  ur: bool,
  dl: bool,
  dr: bool,
}

impl Loads {
  fn of(pos: &[Pos]) -> Loads {
    let has = |p: Pos| pos.contains(&p);
    Loads {
      up: has(Pos::N) || has(Pos::NE) || has(Pos::NW),
      down: has(Pos::S) || has(Pos::SE) || has(Pos::SW),
      left: has(Pos::W) || has(Pos::NW) || has(Pos::SW),
      right: has(Pos::E) || has(Pos::NE) || has(Pos::SE),
      ul: has(Pos::NW),
      ur: has(Pos::NE),
      dl: has(Pos::SW),
      dr: has(Pos::SE),
    }
  }
  /// The words loaded besides the lane's own.
  fn count(&self) -> usize {
    [self.up, self.down, self.left, self.right, self.ul, self.ur, self.dl, self.dr].iter().filter(|b| **b).count()
  }
}

/// The window's cells as bit-planes, as the GPU keeps them: plane `b`, row `r`, lane `q` at
/// `(b * wh + r) * nw + q`, bit `i` of a word the cell `32 q + i` of its row.
fn planes_of(cells: &[u8], ww: usize, wh: usize, planes: usize) -> Vec<u32> {
  let nw = ww / LANE_CELLS;
  let mut p = vec![0u32; planes * wh * nw];
  for r in 0..wh {
    for x in 0..ww {
      let s = cells[r * ww + x];
      if s == 0 {
        continue;
      }
      for b in 0..planes {
        if (s >> b) & 1 == 1 {
          p[(b * wh + r) * nw + x / LANE_CELLS] |= 1 << (x % LANE_CELLS);
        }
      }
    }
  }
  p
}

/// The cells of bit-planes ([`planes_of`]).
fn cells_of(p: &[u32], ww: usize, wh: usize, planes: usize) -> Vec<u8> {
  let nw = ww / LANE_CELLS;
  let mut cells = vec![0u8; ww * wh];
  for b in 0..planes {
    for r in 0..wh {
      for q in 0..nw {
        let w = p[(b * wh + r) * nw + q];
        if w == 0 {
          continue;
        }
        for i in 0..LANE_CELLS {
          if (w >> i) & 1 == 1 {
            cells[r * ww + q * LANE_CELLS + i] |= 1 << b;
          }
        }
      }
    }
  }
  cells
}

/// The word of plane `b` that the cells of lane `q` of row `r` read at `pos`: their own, the rows
/// above and below, and shifted by a cell with the end of the word beside (a word beyond the
/// window is empty), as the kernel's `east` and `west` make them.
fn lane_input(p: &[u32], nw: usize, wh: usize, b: usize, r: usize, q: usize, pos: Pos) -> u32 {
  let w = |rr: usize, qq: isize| if qq < 0 || qq as usize >= nw { 0 } else { p[(b * wh + rr) * nw + qq as usize] };
  let q = q as isize;
  let east = |c: u32, right: u32| (c >> 1) | (right << 31);
  let west = |c: u32, left: u32| (c << 1) | (left >> 31);
  match pos {
    Pos::C => w(r, q),
    Pos::N => w(r - 1, q),
    Pos::S => w(r + 1, q),
    Pos::E => east(w(r, q), w(r, q + 1)),
    Pos::W => west(w(r, q), w(r, q - 1)),
    Pos::NE => east(w(r - 1, q), w(r - 1, q + 1)),
    Pos::SE => east(w(r + 1, q), w(r + 1, q + 1)),
    Pos::SW => west(w(r + 1, q), w(r + 1, q - 1)),
    Pos::NW => west(w(r - 1, q), w(r - 1, q - 1)),
  }
}

/// Whether any word the kernel loads for lane `q` of row `r` holds a live cell, in any plane: its
/// own and those the positions read (a word beside it only where the window has one).
fn lane_any(p: &[u32], nw: usize, wh: usize, planes: usize, r: usize, q: usize, l: Loads) -> bool {
  let w = |b: usize, rr: usize, qq: isize| if qq < 0 || qq as usize >= nw { 0 } else { p[(b * wh + rr) * nw + qq as usize] };
  let q = q as isize;
  (0..planes).any(|b| {
    let mut a = w(b, r, q);
    if l.up {
      a |= w(b, r - 1, q);
    }
    if l.down {
      a |= w(b, r + 1, q);
    }
    if l.left {
      a |= w(b, r, q - 1);
    }
    if l.right {
      a |= w(b, r, q + 1);
    }
    if l.ul {
      a |= w(b, r - 1, q - 1);
    }
    if l.ur {
      a |= w(b, r - 1, q + 1);
    }
    if l.dl {
      a |= w(b, r + 1, q - 1);
    }
    if l.dr {
      a |= w(b, r + 1, q + 1);
    }
    a != 0
  })
}

/// The host's own kernel for a rule, made once a rule (it compiles the rule's step).
pub type LeafCache = Mutex<Option<(Rule, ghl::cpu::Leaf)>>;

/// The thread beside the run's work: a window stepped, or why there is none.
pub fn work(job: LanesJob, leaf: &LeafCache) -> LanesData {
  match job {
    LanesJob::Why(d) => d,
    LanesJob::Window(a, cells) => replay(a, cells, leaf),
  }
}

/// The dispatch of a workgroup of no grid at hand (the paper's): its window's cells, the tile's own of them
/// `tile` across and down, stepped `k` generations as the kernel steps them; `at` the tile's place among
/// the `of` of its grid.
#[allow(clippy::too_many_arguments, reason = "a window, and where it was")]
pub fn window_alone(rule: &Rule, generation: u64, window: Rect, tile: (u32, u32), k: u32, at: (u32, u32), of: (u32, u32), cells: Vec<u8>) -> LanesData {
  let nw = window.w as usize / LANE_CELLS;
  let d = LanesData { generation, holder: Some(EngineKind::GpuSharedTile), tile: at, tile_cells: tile, tiles: of, named: true, k, window, nw, states: rule.states(), words: words_read(rule, generation), ..Default::default() };
  replay(LanesAsk { data: d, rule: rule.clone(), inside: (0, nw, 0, window.h as usize) }, cells, &Mutex::new(None))
}

/// A window stepped through the dispatch's generations as the kernel steps it.
fn replay(a: LanesAsk, mut cells: Vec<u8>, leaf: &LeafCache) -> LanesData {
  let t0 = crate::work::Stamp::now();
  let LanesAsk { data: mut d, rule, inside: (q0, q1, r0, r1) } = a;
  let (ww, wh, nw, k) = (d.ww(), d.wh(), d.nw, d.k as usize);
  let planes = rule.planes() as usize;
  if cells.len() != ww * wh || nw * LANE_CELLS != ww || wh < 2 * k + 1 {
    d.why = Some(NoData::waiting());
    return d;
  }
  // (outside the grid the kernel reads nothing: those cells count as empty)
  let within = |r: usize, q: usize| r >= r0 && r < r1 && q >= q0 && q < q1;
  for r in 0..wh {
    for x in 0..ww {
      if !within(r, x / LANE_CELLS) {
        cells[r * ww + x] = 0;
      }
    }
  }
  // the host's kernel for the rule: what the tile written back is checked against, and whether
  // the rule keeps nothing from nothing (as the GPU's kernels are made: an empty grid stepped at
  // both parities)
  let mut lf = leaf.lock().expect("lock poisoned");
  if !lf.as_ref().is_some_and(|(r, _)| the_same(r, &rule)) {
    *lf = Some((rule.clone(), ghl::cpu::Leaf::new(&rule)));
  }
  let host = &lf.as_ref().expect("a kernel").1;
  d.quiet = (0..2u64).all(|g0| {
    let mut g = ghl::cpu::PlaneGrid::new(planes, 64, 8);
    let mut tmp = g.clone();
    host.step(&mut g, &mut tmp, 1, g0);
    g.to_cells(64, 8).iter().all(|&c| c == 0)
  });
  // the networks of the dispatch's generations (an alternating rule's two), and the positions
  // their cells read: the words a lane loads
  let nets: Vec<Option<&ghl::Network>> = (0..k).map(|i| rule.for_generation(d.generation + i as u64).network()).collect();
  d.network = nets.iter().all(|n| n.is_some());
  let pos = read_positions(&rule, d.generation, k);
  let loads = Loads::of(&pos);
  d.words = loads.count();
  let mut p = planes_of(&cells, ww, wh, planes);
  let loaded: Vec<u8> = (0..wh * nw).map(|i| if within(i / nw, i % nw) { LOADED } else { OUT }).collect();
  d.frames = vec![cells.clone()];
  d.lanes = vec![loaded];
  let mut scratch = Vec::new();
  // (a rule without a network: its cells stepped a generation at a time by the host's kernel)
  let mut grid = (!d.network).then(|| ghl::cpu::PlaneGrid::from_cells(planes, ww, wh, &cells));
  let mut tmp = grid.clone().unwrap_or_default();
  for g in 1..=k {
    let mut next = p.clone();
    let mut lane = vec![OUT; nw * wh];
    let (mut ran, mut skipped, mut band) = (0u32, 0u32, 0u32);
    for r in g..wh - g {
      for q in 0..nw {
        if !within(r, q) {
          continue;
        }
        band += 1;
        if d.quiet && !lane_any(&p, nw, wh, planes, r, q, loads) {
          lane[r * nw + q] = SKIPPED;
          skipped += 1;
        } else {
          lane[r * nw + q] = RAN;
          ran += 1;
        }
      }
      // the lanes that ran, two to an evaluation of 64 cells
      if let Some(net) = nets[g - 1] {
        let mut out = vec![0u64; net.outputs().len()];
        for q in (0..nw).step_by(2) {
          let runs = |qq: usize| qq < nw && lane[r * nw + qq] == RAN;
          if !runs(q) && !runs(q + 1) {
            continue;
          }
          let input = |at: Pos, b: u32| -> u64 {
            let lo = lane_input(&p, nw, wh, b as usize, r, q, at) as u64;
            let hi = if q + 1 < nw { lane_input(&p, nw, wh, b as usize, r, q + 1, at) as u64 } else { 0 };
            lo | (hi << 32)
          };
          net.eval64(&input, &mut scratch, &mut out);
          for (half, qq) in [q, q + 1].into_iter().enumerate() {
            if runs(qq) {
              for b in 0..planes {
                next[(b * wh + r) * nw + qq] = out.get(b).map_or(0, |&o| (o >> (32 * half)) as u32);
              }
            }
          }
        }
      }
    }
    if let Some(gr) = grid.as_mut() {
      // the rows of the band, as the host's kernel steps the whole window a generation
      host.step(gr, &mut tmp, 1, d.generation + g as u64 - 1);
      let stepped = planes_of(&gr.to_cells(ww, wh), ww, wh, planes);
      for r in g..wh - g {
        for q in 0..nw {
          if lane[r * nw + q] == RAN {
            for b in 0..planes {
              next[(b * wh + r) * nw + q] = stepped[(b * wh + r) * nw + q];
            }
          }
        }
      }
    }
    // (a skipped lane's words are empty and stay so; rows outside the band keep what they had)
    p = next;
    d.frames.push(cells_of(&p, ww, wh, planes));
    d.lanes.push(lane);
    d.ran.push(ran);
    d.skipped.push(skipped);
    d.band.push(band);
  }
  // the tile written back against the host's kernel on the same window
  if d.network {
    let mut g = ghl::cpu::PlaneGrid::from_cells(planes, ww, wh, &d.frames[0]);
    let mut t = g.clone();
    host.step(&mut g, &mut t, k, d.generation);
    let theirs = g.to_cells(ww, wh);
    let ours = d.frames.last().expect("a last generation");
    let (tw, th) = (d.tile_cells.0 as usize, d.tile_cells.1 as usize);
    let mut n = 0u64;
    for y in k..k + th {
      for x in LANE_CELLS..LANE_CELLS + tw {
        if ours[y * ww + x] != theirs[y * ww + x] {
          n += 1;
        }
      }
    }
    d.differs = Some(n);
  }
  d.took = t0.elapsed().as_secs_f64();
  d
}

/// A word, as the terms write small counts.
pub fn count_words(n: usize) -> String {
  ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"].get(n).map_or_else(|| n.to_string(), |w| w.to_string())
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A glider in a window of 128 × 80 with a tile of 64 × 48, read as the GPU's grid would hand it.
  fn ask_glider(rule: &str, at: (usize, usize)) -> (LanesAsk, Vec<u8>) {
    let rule = Rule::named(rule).expect("a rule");
    let (ww, wh) = (128usize, 80usize);
    let mut cells = vec![0u8; ww * wh];
    for (x, y) in [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)] {
      cells[(at.1 + y) * ww + at.0 + x] = 1;
    }
    let data = LanesData { generation: 0, tile_cells: (64, 48), k: 16, window: Rect::new(-32, -16, ww as u64, wh as u64), nw: 4, states: 2, ..Default::default() };
    (LanesAsk { data, rule, inside: (0, 4, 0, wh) }, cells)
  }

  #[test]
  fn a_glider_in_the_tile_is_stepped_lane_by_lane_to_what_the_host_steps() {
    let leaf = LeafCache::default();
    let (a, cells) = ask_glider("B3/S23", (60, 40));
    let d = replay(a, cells, &leaf);
    assert!(d.why.is_none(), "{:?}", d.why);
    assert!(d.network && d.quiet);
    assert_eq!(d.words, 8, "Life's cells read all eight words about their own");
    assert_eq!(d.frames.len(), 17);
    assert_eq!(d.differs, Some(0), "the tile written back is the host's");
    // the band: a row fewer above and below every generation
    for (i, &b) in d.band.iter().enumerate() {
      let g = i + 1;
      assert_eq!(b as usize, (80 - 2 * g) * 4);
      assert_eq!(d.ran[i] + d.skipped[i], b);
    }
    // a glider spans two lanes at most, and the lanes about them run: a few in a band of hundreds
    assert!(d.ran.iter().all(|&r| r > 0 && r <= 4 * 6), "{:?}", d.ran);
    // after 16 generations the glider has moved 4 cells down and right, and is the same glider
    let last = d.frames.last().unwrap();
    let live: Vec<(usize, usize)> = (0..80 * 128).filter(|&i| last[i] == 1).map(|i| (i % 128, i / 128)).collect();
    assert_eq!(live, vec![(65, 44), (66, 45), (64, 46), (65, 46), (66, 46)]);
  }

  /// The host's kernel is kept from one window to the next, of the very rule and not of its name: a rule's file edited
  /// and read again has another kernel.
  #[test]
  fn two_rules_of_one_name_have_a_kernel_each() {
    let table = |rows: &str| Rule::from_rule_text(&format!("n_states:2\nneighborhood:vonNeumann\nsymmetries:rotate4\n{rows}"), "Same", "table").expect("a rule");
    let (one, two) = (table("0,1,0,0,0,1\n"), table("0,1,1,0,0,1\n1,0,0,0,0,0\n"));
    assert_eq!((one.name(), one.states()), (two.name(), two.states()));
    let leaf = LeafCache::default();
    for rule in [&one, &two, &one] {
      let (a, cells) = ask_glider("B3/S23", (60, 40));
      let d = replay(LanesAsk { rule: rule.clone(), ..a }, cells.clone(), &leaf);
      let (a, _) = ask_glider("B3/S23", (60, 40));
      let own = replay(LanesAsk { rule: rule.clone(), ..a }, cells, &LeafCache::default());
      assert_eq!((d.why, d.frames), (own.why, own.frames), "as with nothing kept");
      assert_eq!(d.differs, own.differs);
    }
  }

  #[test]
  fn an_empty_window_skips_every_lane_and_a_lane_beside_a_live_word_runs() {
    let leaf = LeafCache::default();
    let (a, mut cells) = ask_glider("B3/S23", (60, 40));
    cells.iter_mut().for_each(|c| *c = 0);
    let d = replay(a, cells, &leaf);
    assert_eq!(d.ran.iter().sum::<u32>(), 0);
    assert_eq!(d.skipped[0], d.band[0]);
    assert_eq!(d.differs, Some(0));
    // a single cell at the right end of lane 1, row 40: its own word, the words beside it, and the
    // rows about them run; the lanes two words away do not
    let (a, mut cells) = ask_glider("B3/S23", (60, 40));
    cells.iter_mut().for_each(|c| *c = 0);
    cells[40 * 128 + 63] = 1;
    let d = replay(a, cells, &leaf);
    let lane = &d.lanes[1];
    for r in 39..=41 {
      for q in 0..=2 {
        assert_eq!(lane[r * 4 + q], RAN, "row {r}, lane {q}");
      }
      assert_eq!(lane[r * 4 + 3], SKIPPED, "row {r}, lane 3");
    }
    assert_eq!(lane[38 * 4 + 1], SKIPPED);
    assert_eq!(d.ran[0], 9);
  }

  #[test]
  fn lanes_outside_the_grid_are_never_stepped_and_read_as_empty() {
    let leaf = LeafCache::default();
    let (mut a, cells) = ask_glider("B3/S23", (60, 40));
    // the grid begins at the window's second lane and its 17th row (a tile at the grid's corner)
    a.inside = (1, 4, 16, 80);
    let d = replay(a, cells, &leaf);
    assert_eq!(d.lanes[0][0], OUT);
    assert_eq!(d.lanes[0][16 * 4 + 1], LOADED);
    for (i, &b) in d.band.iter().enumerate() {
      let g = i + 1;
      assert_eq!(b as usize, (80 - g - 16.max(g)) * 3, "generation {g}");
    }
    assert_eq!(d.differs, Some(0));
  }

  #[test]
  fn von_neumann_s_lanes_read_four_words_beside_their_own() {
    let leaf = LeafCache::default();
    let (mut a, mut cells) = ask_glider("B3/S23", (60, 40));
    a.rule = Rule::named("Hutton32").expect("Hutton32");
    a.data.states = 32;
    cells.iter_mut().for_each(|c| *c = 0);
    // a cell of state 9 at the right end of lane 1, row 40: lanes 0 and 2 of its row run (their
    // own word, or the word beside them), and lane 1 of the rows above and below; not the lanes
    // at its corners, which von Neumann's cells do not read
    cells[40 * 128 + 63] = 9;
    let d = replay(a, cells, &leaf);
    assert!(d.why.is_none() && d.network && d.quiet, "{:?} {} {}", d.why, d.network, d.quiet);
    assert_eq!(d.words, 4);
    let lane = &d.lanes[1];
    for (r, q, want) in [(40, 0, RAN), (40, 1, RAN), (40, 2, RAN), (40, 3, SKIPPED), (39, 1, RAN), (41, 1, RAN), (39, 0, SKIPPED), (41, 2, SKIPPED)] {
      assert_eq!(lane[r * 4 + q], want, "row {r}, lane {q}");
    }
    assert_eq!(d.differs, Some(0));
  }

  #[test]
  fn an_alternating_rule_is_stepped_by_each_generation_s_own_network() {
    let leaf = LeafCache::default();
    let (a, cells) = ask_glider("B03/S23", (60, 40));
    let d = replay(a, cells, &leaf);
    assert!(d.why.is_none(), "{:?}", d.why);
    assert_eq!(d.differs, Some(0), "network {}, quiet {}", d.network, d.quiet);
  }

  #[test]
  fn small_counts_are_written_as_words() {
    assert_eq!(count_words(8), "eight");
    assert_eq!(count_words(4), "four");
    assert_eq!(count_words(12), "12");
  }
}
