//! Film (`viseng.film`): the universe at each run length, kept as the run passes it. As the run
//! passes generation `2^k` (from `2^10` on), the session's thread fits the whole universe into one
//! raster of at most [`FILM_SIDE`] blocks a side, each block its live cells and the mean of their
//! colours (`Universe::colours`), and keeps it for the app ([`FilmState`]); the app keeps it with
//! the time the run took to get there and the engine that held the state there. A rewind, a clear
//! or another pattern begins the strip afresh.

use std::sync::{Arc, Mutex};

use ghl::EngineKind;

/// The first run length kept: `2^10` generations.
pub const FILM_FROM: u32 = 10;
/// A raster's most blocks a side.
pub const FILM_SIDE: u64 = 320;
/// The layer the rasters come under.
pub const FILM_LAYER: &str = "vis:film";

/// Where Film's data are read from, as its drawing says it maximized.
pub const FILM_READ: &str = "The universe as the run passes each power of two, fitted into one raster: each block its live cells and the mean of their colours (`Universe::colours`), read on the session's thread with the frame. The time is the universe's in its strides, its pauses left out (`Universe::ran`); the engine, the one that held the state there (`Universe::holder`); the stride, the session's (`Session::status`).";

/// The universe fitted into blocks of `2^level` cells a side: each block's live cells and the mean
/// of their colours in linear light (RGB9E5, `ghl::blocks`), row by row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raster {
  /// the cells it covers
  pub rect: ghl::Rect,
  pub level: u32,
  pub w: usize,
  pub h: usize,
  pub live: Vec<u32>,
  pub mean: Vec<u32>,
  /// its blocks' colours in sRGB, where they are given and not worked out (the paper's, shipped)
  pub given: Vec<[u8; 3]>,
}

impl Raster {
  /// Each block's colour in sRGB: the mean of its live cells' colours, darkened by the share of the
  /// block that is empty (as a picture of the cells made smaller is), black where it has none.
  pub fn srgb(&self) -> Vec<[u8; 3]> {
    if !self.given.is_empty() {
      return self.given.clone();
    }
    // (a block's cells: 4^level, past what an integer holds far out, where blocks are large)
    let area = 4f64.powi(self.level as i32) as f32;
    let enc = |c: f32| {
      let c = c.clamp(0.0, 1.0);
      let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
      (s * 255.0).round() as u8
    };
    self
      .live
      .iter()
      .zip(&self.mean)
      .map(|(&n, &m)| {
        if n == 0 {
          return [0, 0, 0];
        }
        let c = ghl::blocks::rgb9e5_to_rgb(m);
        let k = (n as f32 / area).min(1.0);
        [enc(c[0] * k), enc(c[1] * k), enc(c[2] * k)]
      })
      .collect()
  }
}

/// What the session's thread keeps as the run passes `2^k`.
#[derive(Clone, Debug)]
pub struct Shot {
  pub k: u32,
  pub generation: u64,
  pub at: crate::work::Stamp,
  /// the universe's time in its strides to there ([`ghl::Universe::ran`]), and what held the state
  pub ran: std::time::Duration,
  pub holder: EngineKind,
  pub population: u64,
  pub raster: Arc<Raster>,
}

/// The strip as the session's thread keeps it, shared with the app: where the run began (the
/// session's origin; after a rewind or a clear, where it went back to), the next run length to
/// keep, the generation seen last; and what the app has not taken yet: the run lengths passed, and
/// whether the run went back since (the app's strip begins afresh).
#[derive(Debug)]
pub struct FilmState {
  pub base: Option<u64>,
  pub next: u32,
  pub last: Option<u64>,
  pub reset: bool,
  pub shots: Vec<Shot>,
}

impl Default for FilmState {
  fn default() -> Self {
    FilmState { base: None, next: FILM_FROM, last: None, reset: false, shots: Vec::new() }
  }
}

impl FilmState {
  /// A strip begun at the session's origin.
  pub fn begun(origin: u64) -> FilmState {
    FilmState { base: Some(origin), last: Some(origin), ..Default::default() }
  }

  /// The run at generation `g`: the run lengths it passed since the last call, from the base; where
  /// it went back, the strip begun afresh from there.
  pub fn passed(&mut self, g: u64) -> std::ops::Range<u32> {
    let base = *self.base.get_or_insert(g);
    if self.last.is_some_and(|l| g < l) || g < base {
      self.base = Some(g);
      self.next = FILM_FROM;
      self.reset = true;
      self.shots.clear();
      self.last = Some(g);
      return FILM_FROM..FILM_FROM;
    }
    self.last = Some(g);
    let ks = passed(self.next, g - base);
    self.next = ks.end;
    ks
  }
}

/// The run lengths `2^k` passed in going from before `2^next` to `length` generations.
fn passed(next: u32, length: u64) -> std::ops::Range<u32> {
  if length == 0 {
    return next..next;
  }
  let top = 63 - length.leading_zeros();
  next..(top + 1).max(next)
}

/// The cells `w × h` blocks of `2^level` from block `(bx0, by0)` cover: within the universe's
/// coordinates where the blocks reach past them (a raster of the whole universe, from corner to
/// corner, has blocks of 2^55 cells and more).
fn span(bx0: i64, by0: i64, w: usize, h: usize, level: u32) -> ghl::Rect {
  let side = 1i64 << level.min(62);
  let side_of = |n: usize| ((n as u128) << level.min(62)).min(u64::MAX as u128) as u64;
  ghl::Rect::new(bx0.saturating_mul(side), by0.saturating_mul(side), side_of(w), side_of(h))
}

/// The universe fitted into a raster of at most [`FILM_SIDE`] blocks a side.
pub fn raster_of(u: &mut ghl::Universe, palette: &[[f32; 3]]) -> Raster {
  let Some(b) = u.bounding_box() else { return Raster::default() };
  let mut level = 0u32;
  while (b.w.div_ceil(1 << level)).max(b.h.div_ceil(1 << level)) > FILM_SIDE {
    level += 1;
  }
  let side = 1i64 << level;
  let (bx0, by0) = (b.x.div_euclid(side), b.y.div_euclid(side));
  // (the last cell, in a wider integer: a box from corner to corner is wider than an i64 says)
  let last = |o: i64, n: u64| (o as i128 + n as i128 - 1).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
  let (bx1, by1) = (last(b.x, b.w).div_euclid(side), last(b.y, b.h).div_euclid(side));
  let (w, h) = ((bx1 - bx0 + 1) as usize, (by1 - by0 + 1) as usize);
  let mut live = vec![0u32; w * h];
  let mut mean = vec![0u32; w * h];
  u.colours(bx0, by0, level, w, h, palette, &mut live, &mut mean);
  Raster { rect: span(bx0, by0, w, h, level), level, w, h, live, mean, given: Vec::new() }
}

/// The cells of `r` fitted into `room` pixels (across, down): blocks of `2^level` cells a pixel,
/// the smallest level whose blocks of `r` fit, each its live cells and the mean of their colours
/// (`Universe::colours`). The raster covers the blocks `r` touches.
pub fn raster_in(u: &mut ghl::Universe, r: ghl::Rect, room: (usize, usize), palette: &[[f32; 3]]) -> Raster {
  if r.w == 0 || r.h == 0 || room.0 == 0 || room.1 == 0 {
    return Raster::default();
  }
  let (x1, y1) = (r.x.saturating_add(r.w.min(i64::MAX as u64) as i64 - 1), r.y.saturating_add(r.h.min(i64::MAX as u64) as i64 - 1));
  let blocks = |level: u32| {
    let side = 1i64 << level;
    let (bx0, by0, bx1, by1) = (r.x.div_euclid(side), r.y.div_euclid(side), x1.div_euclid(side), y1.div_euclid(side));
    (bx0, by0, (bx1 - bx0 + 1) as u64, (by1 - by0 + 1) as u64)
  };
  let mut level = 0u32;
  while level < 61 && {
    let (_, _, w, h) = blocks(level);
    w > room.0 as u64 || h > room.1 as u64
  } {
    level += 1;
  }
  let (bx0, by0, w, h) = blocks(level);
  let (w, h) = (w as usize, h as usize);
  let mut live = vec![0u32; w * h];
  let mut mean = vec![0u32; w * h];
  u.colours(bx0, by0, level, w, h, palette, &mut live, &mut mean);
  Raster { rect: span(bx0, by0, w, h, level), level, w, h, live, mean, given: Vec::new() }
}

/// The overlay that keeps the strip: with every frame, where the run passed the next run length,
/// the universe as a raster for each length passed (one raster for all where a stride passed more
/// than one), kept in `state` for the app to take; where the run went back, the strip begun
/// afresh. It carries nothing with the frame: a frame the app does not see loses nothing.
pub fn film_overlay(state: Arc<Mutex<FilmState>>, palette: Vec<[f32; 3]>) -> ghl::live::Overlay {
  ghl::live::Overlay::Custom(Arc::new(move |u, _view| {
    let g = u.generation();
    let mut st = state.lock().expect("lock poisoned");
    let ks = st.passed(g);
    if !ks.is_empty() {
      // (the raster read with the lock held: the app takes the strip a frame at a time, and waits
      // the read at most)
      let raster = Arc::new(raster_of(u, &palette));
      let (at, ran, holder, population) = (crate::work::Stamp::now(), u.ran(), u.holder(), u64::try_from(u.population()).unwrap_or(u64::MAX));
      st.shots.extend(ks.map(|k| Shot { k, generation: g, at, ran, holder, population, raster: raster.clone() }));
    }
    ghl::live::Layer { name: FILM_LAYER.into(), ..Default::default() }
  }))
}

/// A run length kept: when, where, by which engine, and the universe there.
#[derive(Clone, Debug)]
pub struct FilmFrame {
  pub k: u32,
  pub generation: u64,
  /// the app's time it was kept at, and the seconds the run took to get there from its beginning,
  /// its pauses left out (the universe's time in its strides: a rewind and a clear set it to 0, as
  /// they begin the strip afresh)
  pub at: f64,
  pub seconds: f64,
  /// the session's stride that passed it, as its status said it then: its generations and its
  /// seconds
  pub stride: (u64, f64),
  /// what held the state there: the engine that finished the stride
  pub engine: EngineKind,
  pub population: u64,
  pub raster: Arc<Raster>,
}

/// The strip as the app keeps it, the shortest run length first.
#[derive(Clone, Debug, Default)]
pub struct Film {
  pub frames: Vec<FilmFrame>,
}

impl Film {
  /// Take what the session's thread kept: the strip begun afresh where the run went back, then each
  /// run length passed. `now` the app's time, `st` the session's status as it stands.
  pub fn take(&mut self, state: &Mutex<FilmState>, now: f64, st: &ghl::live::Status) {
    let (reset, shots) = {
      let mut f = state.lock().expect("lock poisoned");
      (std::mem::take(&mut f.reset), std::mem::take(&mut f.shots))
    };
    if reset {
      self.frames.clear();
    }
    for s in shots {
      let ago = s.at.elapsed().as_secs_f64();
      self.frames.retain(|f| f.k < s.k);
      self.frames.push(FilmFrame {
        k: s.k,
        generation: s.generation,
        at: now - ago,
        seconds: s.ran.as_secs_f64(),
        stride: (st.stride.0, st.stride.1.as_secs_f64()),
        engine: s.holder,
        population: s.population,
        raster: s.raster,
      });
    }
  }

  /// The newest run length kept.
  pub fn newest(&self) -> Option<&FilmFrame> {
    self.frames.last()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_strip_counts_from_where_the_run_began_and_begins_again_where_it_went_back() {
    let mut f = FilmState::begun(100);
    assert_eq!(f.passed(100 + 1023), 10..10);
    assert_eq!(f.passed(100 + 1024), 10..11, "a run length counts from the origin");
    assert_eq!(f.passed(100 + 9000), 11..14);
    assert!(!f.reset);
    // a rewind: back to the origin, the strip afresh, and the lengths passed again
    assert_eq!(f.passed(100), 10..10);
    assert!(f.reset && f.next == FILM_FROM);
    assert_eq!(f.passed(100 + 2048), 10..12);
    // a clear, to generation 0, below the origin: begun from there
    f.reset = false;
    assert_eq!(f.passed(0), 10..10);
    assert!(f.reset);
    assert_eq!(f.passed(1024), 10..11);
    // a strip begun without an origin: from the first generation it sees
    let mut f = FilmState::default();
    assert_eq!(f.passed(5000), 10..10);
    assert_eq!(f.passed(5000 + 1024), 10..11);
  }

  #[test]
  fn the_lengths_passed_are_the_powers_of_two_crossed() {
    assert_eq!(passed(10, 1023), 10..10);
    assert_eq!(passed(10, 1024), 10..11);
    assert_eq!(passed(10, 5000), 10..13, "a stride past three lengths");
    assert_eq!(passed(13, 8191), 13..13);
    assert_eq!(passed(10, 0), 10..10);
    assert_eq!(passed(10, u64::MAX), 10..64);
  }

  #[test]
  fn a_block_is_its_mean_colour_darkened_by_its_empty_share() {
    let white = ghl::blocks::rgb9e5([1.0, 1.0, 1.0]);
    let r = Raster { rect: ghl::Rect::new(0, 0, 4, 2), level: 1, w: 2, h: 1, live: vec![4, 1], mean: vec![white, white], given: Vec::new() };
    let c = r.srgb();
    assert_eq!(c[0], [255, 255, 255]);
    // a quarter of white in linear light, as sRGB
    assert!((c[1][0] as i32 - 137).abs() <= 1, "{:?}", c[1]);
  }
}
