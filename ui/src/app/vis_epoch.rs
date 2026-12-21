//! Epoch and Light cone (ui/spec.html, `viseng.epoch`, `viseng.cone`): the GPU's last epoch on its
//! dense grid, drawn over the cells in the viewport on the grid the GPU's overlay draws. They are
//! overlays, not panels (ui/spec.html, Visuals: a visual is drawn in one of two places): their
//! marks belong on the tiles they are about, and their count and key are their lines of the
//! overlays' legend.
//!
//! The engine's own record of the epoch (`Universe::gpu_epoch`) is taken once an epoch and replayed
//! a dispatch at a time, three a second, as the drawings play it. Epoch shades each tile by the
//! dispatches that have stepped it so far and frames those the dispatch shown steps; Light cone
//! draws the rectangle each dispatch had to cover: the box the live cells had at the epoch's
//! start, wider by the generations of a dispatch on every side, dispatch by dispatch. Once the
//! replay has played, the whole epoch is held: each tile shaded by every dispatch that stepped it.
//! The record is read on the session's thread when a new one is due, never at every frame; a frame
//! carries the marks of the tiles in view, made from it.

use std::{any::Any, sync::Arc};

use ghl::{
  inspect::{GpuDispatch, EPOCH_DISPATCHES},
  live::{Layer, Mark, View},
  EngineKind, Rect,
};

use super::vis_eng::holder_words;

/// Dispatches a second the replay plays, as the drawings do.
pub const EPOCH_RATE: f64 = 3.0;
/// The whole epoch held after the replay, before another is taken where the universe runs
/// (seconds).
pub const EPOCH_HOLD: f64 = 2.0;
/// The layer the two overlays draw from.
pub const EPOCH_LAYER: &str = "gpu epoch";

/// A tile stepped in the epoch: `value` the recorded dispatches that stepped it, bit `d` dispatch
/// `d`.
pub const TILE_BITS: u32 = 0;
/// A tile stepped in the epoch: `value` how many of all its dispatches stepped it.
pub const TILE_ALL: u32 = 1;
/// A recorded dispatch's rectangle, in cells: `value` the dispatch.
pub const RECT: u32 = 2;
/// The box of the live cells at the epoch's start, in cells.
pub const START: u32 = 3;

/// The tiles' marks a frame carries at the most; past them the tiles are left out of it, and the
/// legend says so (a view zoomed far out over a grid of thousands of tiles).
pub const TILE_MARKS_MOST: usize = 120_000;

/// The GPU's last epoch as the overlays replay it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EpochRecord {
  /// a new record, a new number: the replay begins when the interface first sees it
  pub seq: u64,
  /// why there is no epoch to replay: who holds the state, the plain kernel, no epoch yet
  pub why: Option<String>,
  pub holder: Option<EngineKind>,
  /// the universe's generation when the record was taken
  pub generation: u64,
  /// the grid: its first cell, a tile's cells across and down, the tiles across and down
  pub x: i64,
  pub y: i64,
  pub tile: (u32, u32),
  pub nx: u32,
  pub ny: u32,
  /// the generations a dispatch advances a tile
  pub k: u32,
  /// the box of the live cells at the epoch's start (`x0, y0, x1, y1`, one past the last)
  pub start: Option<(i64, i64, i64, i64)>,
  /// the epoch's generations, the generation it ended at, and its time (seconds)
  pub generations: u64,
  pub end: u64,
  pub took: f64,
  /// every dispatch of the epoch, in order
  pub dispatches: Vec<GpuDispatch>,
  /// per tile, row by row: the dispatches of the whole epoch that stepped it, and which of the
  /// recorded ones did (bit `d`)
  pub stepped: Vec<u32>,
  pub stepped_by: Vec<u64>,
  /// the tiles each recorded dispatch stepped, over the whole grid
  pub per: Vec<u32>,
  /// the most dispatches that stepped one tile
  pub most: u32,
  /// the tile-dispatches of the whole epoch
  pub tiles_stepped: u64,
  /// the kernel's variant
  pub kernel: String,
  /// what reading the record took on the session's thread (seconds)
  pub read: f64,
}

impl EpochRecord {
  /// The dispatches replayed one by one: the epoch's first [`EPOCH_DISPATCHES`], those the engine
  /// records.
  pub fn recorded(&self) -> usize {
    self.dispatches.len().min(EPOCH_DISPATCHES)
  }
  /// How long the replay plays and holds the whole epoch (seconds).
  pub fn plays(&self) -> f64 {
    self.recorded() as f64 / EPOCH_RATE + EPOCH_HOLD
  }
  /// The dispatch shown `elapsed` seconds into the replay; `None` once it has played (the whole
  /// epoch shown), or where there is none.
  pub fn shown(&self, elapsed: f64) -> Option<usize> {
    let d = (elapsed.max(0.0) * EPOCH_RATE).floor() as usize;
    (self.why.is_none() && d < self.recorded()).then_some(d)
  }
  /// A rectangle of tiles in cells.
  pub fn cells(&self, r: (u32, u32, u32, u32)) -> Rect {
    let (tw, th) = (self.tile.0 as i64, self.tile.1 as i64);
    Rect::new(self.x + r.0 as i64 * tw, self.y + r.1 as i64 * th, r.2.saturating_sub(r.0) as u64 * tw as u64, r.3.saturating_sub(r.1) as u64 * th as u64)
  }
  /// The cells a dispatch's rectangle reaches past the start's box on every side.
  pub fn grown(&self, d: usize) -> u64 {
    self.k as u64 * (d as u64 + 1)
  }
  /// The generations dispatch `d` steps: from, to.
  pub fn generations_of(&self, d: usize) -> (u64, u64) {
    let g0 = self.end.saturating_sub(self.generations) + self.k as u64 * d as u64;
    (g0, g0 + self.k as u64)
  }
  /// The tile-dispatches up to dispatch `d` (the tiles stepped, summed), and the tiles their
  /// rectangles covered.
  pub fn sums(&self, d: usize) -> (u64, u64) {
    let n = (d + 1).min(self.recorded());
    (self.per[..n].iter().map(|&c| c as u64).sum(), self.dispatches[..n].iter().map(|q| tiles(q.rect)).sum())
  }
  /// The tile at `(tx, ty)`: its place in the per-tile counts.
  fn at(&self, tx: i64, ty: i64) -> usize {
    (ty * self.nx as i64 + tx) as usize
  }
}

/// The tiles of a rectangle of tiles.
pub fn tiles(r: (u32, u32, u32, u32)) -> u64 {
  r.2.saturating_sub(r.0) as u64 * r.3.saturating_sub(r.1) as u64
}

/// The dispatches up to and with `d` of a tile's recorded ones (bit `d`: dispatch `d`).
pub fn so_far(bits: u64, d: usize) -> u32 {
  let mask = if d >= 63 { u64::MAX } else { (2u64 << d) - 1 };
  (bits & mask).count_ones()
}

/// The overlays' fetch on the session's thread: the record held while its replay plays, and
/// another taken when one is due.
#[derive(Debug, Default)]
pub struct EpochFetch {
  rec: Arc<EpochRecord>,
  /// when the record was taken, who held the state then, and at which generation
  taken: Option<(crate::work::Stamp, EngineKind, u64)>,
  seq: u64,
}

impl EpochFetch {
  /// The record for this frame. Another is taken where none is yet, where who holds the state
  /// changed, where the run went back, where the universe stands at another generation (stepped
  /// by hand: no later frame of the session's comes to ask in), or where it runs and the replay
  /// shown has played.
  pub fn turn(&mut self, u: &ghl::Universe, running: bool) -> Arc<EpochRecord> {
    let (g, holder) = (u.generation(), u.holder());
    let due = match &self.taken {
      None => true,
      Some((at, h, tg)) => *h != holder || g < *tg || (g != *tg && (!running || at.elapsed().as_secs_f64() >= self.rec.plays())),
    };
    if due {
      self.seq += 1;
      let t0 = crate::work::Stamp::now();
      let mut rec = take(u, g, holder, self.seq);
      rec.read = t0.elapsed().as_secs_f64();
      self.rec = Arc::new(rec);
      self.taken = Some((crate::work::Stamp::now(), holder, g));
    }
    self.rec.clone()
  }
}

/// The record of the universe's last epoch on the GPU, or why there is none.
pub fn take(u: &ghl::Universe, g: u64, holder: EngineKind, seq: u64) -> EpochRecord {
  let mut r = EpochRecord { seq, generation: g, holder: Some(holder), ..Default::default() };
  if !holder.on_gpu() {
    r.why = Some(format!("the {} holds the state: only the GPU's tiles are stepped in epochs of dispatches", holder_words(holder)));
    return r;
  }
  let Some(e) = u.gpu_epoch() else {
    r.why = Some(match holder {
      EngineKind::GpuMemo | EngineKind::GpuMemoHost => "the GPU's memo holds the state: it steps nodes of the recursion, not tiles of a grid".to_string(),
      _ => "the GPU has run no epoch on its grid yet".to_string(),
    });
    return r;
  };
  (r.x, r.y, r.tile, r.nx, r.ny, r.k, r.start) = (e.x, e.y, e.tile, e.nx, e.ny, e.k, e.start);
  (r.generations, r.end, r.took, r.kernel) = (e.generations, e.generation, e.took.as_secs_f64(), e.kernel.clone());
  if e.k == 0 {
    r.why = Some("the GPU's last epoch ran on its plain kernel, a generation a dispatch: it has no dispatches of tiles to replay".to_string());
    return r;
  }
  if e.dispatches.is_empty() {
    r.why = Some("the GPU's last epoch was shorter than a dispatch: its generations went to the plain kernel".to_string());
    return r;
  }
  r.dispatches = e.dispatches;
  r.stepped = e.stepped;
  r.stepped_by = e.stepped_by;
  r.tiles_stepped = e.tiles_stepped;
  r.most = r.stepped.iter().copied().max().unwrap_or(0);
  let n = r.recorded();
  r.per = vec![0; n];
  for &bits in &r.stepped_by {
    let mut b = bits;
    while b != 0 {
      let d = b.trailing_zeros() as usize;
      if d < n {
        r.per[d] += 1;
      }
      b &= b - 1;
    }
  }
  r
}

/// The frame's layer: the marks of the tiles in view the epoch stepped, each recorded dispatch's
/// rectangle and the start's box, in cells; and the record, for the legend and the replay.
pub fn epoch_layer(rec: &Arc<EpochRecord>, view: &View) -> Layer {
  let mut marks = Vec::new();
  let mut text = Vec::new();
  if rec.why.is_none() {
    let v = view.rect();
    let (tw, th) = (rec.tile.0.max(1) as i128, rec.tile.1.max(1) as i128);
    // the tiles in view, in a wider integer (a view far out reaches past the grid's coordinates)
    let span = |lo: i64, len: u64, o: i64, side: i128, n: u32| {
      let a = ((lo as i128 - o as i128).div_euclid(side)).clamp(0, n as i128) as i64;
      let b = ((lo as i128 + len as i128 - o as i128 + side - 1).div_euclid(side)).clamp(0, n as i128) as i64;
      (a, b)
    };
    let (tx0, tx1) = span(v.x, v.w, rec.x, tw, rec.nx);
    let (ty0, ty1) = span(v.y, v.h, rec.y, th, rec.ny);
    let mut left_out = 0u64;
    for ty in ty0..ty1 {
      for tx in tx0..tx1 {
        let i = rec.at(tx, ty);
        let n = rec.stepped.get(i).copied().unwrap_or(0);
        if n == 0 {
          continue;
        }
        if marks.len() + 2 > TILE_MARKS_MOST {
          left_out += 1;
          continue;
        }
        let rect = Rect::new(rec.x + tx * tw as i64, rec.y + ty * th as i64, tw as u64, th as u64);
        let bits = rec.stepped_by.get(i).copied().unwrap_or(0);
        if bits != 0 {
          marks.push(Mark { rect, kind: TILE_BITS, value: bits });
        }
        marks.push(Mark { rect, kind: TILE_ALL, value: n as u64 });
      }
    }
    if left_out > 0 {
      text.push(format!("{} tiles in view left out: zoom in to see each", crate::app::values::group(left_out)));
    }
    for (d, q) in rec.dispatches.iter().take(rec.recorded()).enumerate() {
      marks.push(Mark { rect: rec.cells(q.rect), kind: RECT, value: d as u64 });
    }
    if let Some((x0, y0, x1, y1)) = rec.start {
      marks.push(Mark { rect: Rect::from_corners(x0, y0, x1, y1), kind: START, value: 0 });
    }
  }
  Layer { name: EPOCH_LAYER.into(), marks, text, payload: Some(rec.clone() as Arc<dyn Any + Send + Sync>), ..Default::default() }
}

/// Epoch's line of the legend at dispatch `d` (`None`: the whole epoch held): the count it holds
/// beside its marks, as short as the legend's two lines.
pub fn epoch_words(rec: &EpochRecord, d: Option<usize>) -> String {
  use crate::app::values::group;
  if let Some(why) = &rec.why {
    return why.clone();
  }
  let n = rec.dispatches.len();
  match d {
    Some(d) => {
      let q = &rec.dispatches[d];
      let count = |v: Option<u32>| v.map_or("–".to_string(), |c| group(c as u64));
      format!(
        "dispatch {} of {}{}: {} tiles stepped, {} changed, {} live; {} tile-dispatches so far",
        d + 1,
        group(n as u64),
        replayed(rec),
        group(rec.per[d] as u64),
        count(q.changed),
        count(q.live),
        group(rec.sums(d).0)
      )
    }
    None => format!(
      "the whole epoch: {} dispatches, {} generations in {}; {} tile-dispatches, {} the most on a tile",
      group(n as u64),
      group(rec.generations),
      ms_words(rec.took),
      group(rec.tiles_stepped),
      group(rec.most as u64)
    ),
  }
}

/// Light cone's line of the legend at dispatch `d` (`None`: the whole epoch held).
pub fn cone_words(rec: &EpochRecord, d: Option<usize>) -> String {
  use crate::app::values::group;
  if let Some(why) = &rec.why {
    return why.clone();
  }
  let n = rec.dispatches.len();
  let size = |r: (u32, u32, u32, u32)| format!("{} × {}", r.2.saturating_sub(r.0), r.3.saturating_sub(r.1));
  match d {
    Some(d) => {
      let r = rec.dispatches[d].rect;
      format!(
        "dispatch {} of {}{}: {} tiles, {} cells past the box a side; {} stepped, {}",
        d + 1,
        group(n as u64),
        replayed(rec),
        size(r),
        group(rec.grown(d)),
        group(rec.per[d] as u64),
        percent(rec.per[d] as u64, tiles(r))
      )
    }
    None => {
      let box_words = rec.start.map_or("nothing live at its start".to_string(), |(x0, y0, x1, y1)| format!("the box at its start {} × {} cells", group((x1 - x0).max(0) as u64), group((y1 - y0).max(0) as u64)));
      format!("the whole epoch: {} rectangles, {} to {} tiles; {box_words}", group(n as u64), size(rec.dispatches[0].rect), size(rec.dispatches[n - 1].rect))
    }
  }
}

/// Where the epoch is longer than its record: how many of its dispatches are replayed.
fn replayed(rec: &EpochRecord) -> String {
  if rec.recorded() < rec.dispatches.len() {
    format!(" ({} replayed)", rec.recorded())
  } else {
    String::new()
  }
}

impl super::App {
  /// The dispatch the epochs' overlays show now: their replay's, from the moment the interface
  /// first saw the record (`None`: the whole epoch, once it has played). A test's picture holds it
  /// where it pins it (`Visuals::epoch_at`).
  pub fn epoch_shown(&self, rec: &EpochRecord) -> Option<usize> {
    if let Some(d) = self.visuals.epoch_at {
      return d.filter(|&d| rec.why.is_none() && d < rec.recorded());
    }
    let at = match self.visuals.epoch_seen {
      Some((seq, at)) if seq == rec.seq => at,
      _ => self.now,
    };
    rec.shown(self.now - at)
  }

  /// A record the frame brought that the interface has not seen: its replay begins now.
  pub(super) fn epochs_seen(&mut self, frame: &ghl::live::Frame) {
    let Some(rec) = frame.layers.iter().find(|l| l.name == EPOCH_LAYER).and_then(|l| l.data::<EpochRecord>()) else { return };
    if self.visuals.epoch_seen.is_none_or(|(seq, _)| seq != rec.seq) {
      self.visuals.epoch_seen = Some((rec.seq, self.now));
    }
  }

  /// Whether an epoch's replay is playing: frames are wanted for it while the universe stands.
  pub(super) fn epoch_playing(&self) -> bool {
    use super::overlays::Ov;
    if !(self.overlays.on(Ov::Epoch) || self.overlays.on(Ov::Cone)) || self.visuals.epoch_at.is_some() {
      return false;
    }
    let frame = self.session.frame();
    let Some(rec) = frame.layers.iter().find(|l| l.name == EPOCH_LAYER).and_then(|l| l.data::<EpochRecord>()) else { return false };
    let at = match self.visuals.epoch_seen {
      Some((seq, at)) if seq == rec.seq => at,
      _ => return true,
    };
    // (and a frame after the last dispatch: the whole epoch drawn)
    rec.why.is_none() && self.now - at < rec.recorded() as f64 / EPOCH_RATE + 0.5
  }
}

/// A share as the visuals write it: one decimal, a dash where there is nothing to share.
fn percent(a: u64, of: u64) -> String {
  if of == 0 {
    "–".to_string()
  } else {
    format!("{:.1} %", a as f64 * 100.0 / of as f64)
  }
}

/// A time in ms, as the compose words write times (their face has no µ).
fn ms_words(s: f64) -> String {
  let ms = s * 1e3;
  if ms >= 100.0 {
    format!("{} ms", crate::app::values::group(ms.round() as u64))
  } else if ms >= 1.0 {
    format!("{ms:.1} ms")
  } else {
    format!("{ms:.2} ms")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// An epoch of four dispatches of 16 generations over a grid of 4 × 3 tiles of 64 × 48 cells
  /// from (−128, −96): the live box at the start one tile, each dispatch a tile wider each way.
  fn record() -> EpochRecord {
    let d = |rect, changed, live| GpuDispatch { rect, listed: false, changed: Some(changed), live: Some(live) };
    let mut r = EpochRecord {
      seq: 1,
      holder: Some(EngineKind::GpuSharedTile),
      generation: 1064,
      x: -128,
      y: -96,
      tile: (64, 48),
      nx: 4,
      ny: 3,
      k: 16,
      start: Some((0, 0, 40, 30)),
      generations: 64,
      end: 1064,
      took: 0.0021,
      dispatches: vec![d((2, 2, 3, 3), 1, 1), d((1, 1, 3, 3), 2, 2), d((1, 1, 4, 3), 2, 3), d((0, 0, 4, 3), 1, 3)],
      kernel: "active-tile k16".into(),
      ..Default::default()
    };
    // tile (2, 2) stepped by all four, (1, 1) by the second and third, (3, 2) by the last
    r.stepped = vec![0; 12];
    r.stepped_by = vec![0; 12];
    for (t, bits) in [((2, 2), 0b1111u64), ((1, 1), 0b0110), ((3, 2), 0b1000)] {
      let i = t.1 * 4 + t.0;
      r.stepped_by[i] = bits;
      r.stepped[i] = bits.count_ones();
    }
    r.per = vec![1, 2, 2, 2];
    r.most = 4;
    r.tiles_stepped = 7;
    r
  }

  #[test]
  fn the_replay_plays_three_dispatches_a_second_then_holds_the_whole_epoch() {
    let r = record();
    assert_eq!((r.shown(0.0), r.shown(0.34), r.shown(1.0), r.shown(1.34)), (Some(0), Some(1), Some(3), None));
    assert_eq!(r.plays(), 4.0 / 3.0 + EPOCH_HOLD);
    let why = EpochRecord { why: Some("no".into()), ..r.clone() };
    assert_eq!(why.shown(0.0), None, "nothing replayed where there is no epoch");
    assert_eq!((so_far(0b0110, 0), so_far(0b0110, 1), so_far(0b0110, 3), so_far(u64::MAX, 63)), (0, 1, 2, 64));
    assert_eq!(r.generations_of(0), (1000, 1016));
    assert_eq!(r.generations_of(3), (1048, 1064));
    assert_eq!(r.sums(1), (3, 1 + 4));
    assert_eq!(r.grown(3), 64);
  }

  #[test]
  fn the_layer_marks_the_tiles_in_view_and_every_recorded_rectangle_in_cells() {
    let r = Arc::new(record());
    // the whole grid in view
    let l = epoch_layer(&r, &View::cells(-200, -200, 600, 400));
    let tiles_of = |k: u32| l.marks.iter().filter(|m| m.kind == k).map(|m| (m.rect, m.value)).collect::<Vec<_>>();
    assert_eq!(tiles_of(TILE_BITS), vec![(Rect::new(-64, -48, 64, 48), 0b0110), (Rect::new(0, 0, 64, 48), 0b1111), (Rect::new(64, 0, 64, 48), 0b1000)]);
    assert_eq!(tiles_of(TILE_ALL).iter().map(|t| t.1).collect::<Vec<_>>(), vec![2, 4, 1]);
    assert_eq!(tiles_of(RECT), vec![(Rect::new(0, 0, 64, 48), 0), (Rect::new(-64, -48, 128, 96), 1), (Rect::new(-64, -48, 192, 96), 2), (Rect::new(-128, -96, 256, 144), 3)]);
    assert_eq!(tiles_of(START), vec![(Rect::new(0, 0, 40, 30), 0)]);
    assert!(l.data::<EpochRecord>().is_some_and(|d| d.seq == 1), "the record rides with the layer");
    // a view of one tile: its marks alone, and every rectangle still
    let l = epoch_layer(&r, &View::cells(70, 10, 20, 20));
    assert_eq!(l.marks.iter().filter(|m| m.kind <= TILE_ALL).map(|m| m.rect).collect::<Vec<_>>(), vec![Rect::new(64, 0, 64, 48); 2]);
    // a view off the grid: no tiles; one far out, past the coordinates' ends: the whole grid
    let off = epoch_layer(&r, &View::cells(10_000, 10_000, 100, 100));
    assert!(off.marks.iter().all(|m| m.kind > TILE_ALL), "a view off the grid");
    let far = epoch_layer(&r, &View { level: 62, ..View::cells(-2, -2, 4, 4) });
    assert_eq!(far.marks.iter().filter(|m| m.kind == TILE_ALL).count(), 3, "a view far out holds the whole grid");
    // no epoch: no marks, and the record says why
    let why = Arc::new(EpochRecord { why: Some("the recursion holds the state".into()), ..Default::default() });
    assert!(epoch_layer(&why, &View::cells(0, 0, 10, 10)).marks.is_empty());
  }

  #[test]
  fn the_legend_says_the_dispatch_shown_or_the_whole_epoch() {
    let r = record();
    assert_eq!(epoch_words(&r, Some(1)), "dispatch 2 of 4: 2 tiles stepped, 2 changed, 2 live; 3 tile-dispatches so far");
    assert_eq!(epoch_words(&r, None), "the whole epoch: 4 dispatches, 64 generations in 2.1 ms; 7 tile-dispatches, 4 the most on a tile");
    assert_eq!(cone_words(&r, Some(2)), "dispatch 3 of 4: 3 × 2 tiles, 48 cells past the box a side; 2 stepped, 33.3 %");
    assert_eq!(cone_words(&r, None), "the whole epoch: 4 rectangles, 1 × 1 to 4 × 3 tiles; the box at its start 40 × 30 cells");
    let why = EpochRecord { why: Some("the recursion holds the state: …".into()), ..Default::default() };
    assert_eq!(epoch_words(&why, None), "the recursion holds the state: …");
    // an epoch longer than its record: the replay's share named
    let mut long = record();
    long.dispatches = (0..100).map(|i| GpuDispatch { rect: (0, 0, 4, 3), listed: true, changed: (i < 64).then_some(1), live: (i < 64).then_some(1) }).collect();
    long.per = vec![1; 64];
    assert!(epoch_words(&long, Some(0)).starts_with("dispatch 1 of 100 (64 replayed): "));
  }
}
