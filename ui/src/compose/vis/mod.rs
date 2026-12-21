//! The visuals of phase 4 as the renderer draws them (ui/spec.html, Visuals, in general).
//!
//! The chrome draws a visual's plate, its head and its buttons; everything in it that moves with
//! the run (its cells, its marks, its numbers and its foot) is drawn here, as quads in device
//! pixels, every frame its data change, at up to the display's rate. A quad samples either egui's
//! font atlas (a glyph, or its white texel for a flat mark) or the visuals' pictures (the rule's
//! icons), and carries its light: a factor on its colour in linear light, past paper white on a
//! display in HDR (ui/spec.html, Visuals, in general: Light).
//!
//! The layout of each step is the visuals' drawings' (`ui/tools/vis/*.js`, `vis.css`), point for
//! point: a CSS line box of a font is laid out here as the browser lays it out, its baseline half
//! the leading and the ascent under its top.

// A mark is drawn at a place, a size and a light, and a cell, a bit or a slot is found by its
// index in parallel rows of data: positional arguments and indexed loops are this module's nature.
#![allow(clippy::too_many_arguments, clippy::needless_range_loop, reason = "drawing calls: a place, a size, a light")]

pub mod eng;
pub mod film;
pub mod events;
pub mod lanes;
pub mod lengths;
pub mod forms;
pub mod graph;
pub mod inview;
pub mod net;
pub mod plot;
pub mod race;
pub mod rule;
pub mod sel;

use super::{
  chrome::{Face, FaceId},
  theme::Ink,
};
use crate::app::visuals::{Got, VisDraw};

/// A quad of a visual, as the renderer's `vis` pipeline takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VQuad {
  /// in device pixels: x, y, width, height
  pub rect: [f32; 4],
  /// where it samples: u0, v0, u1, v1
  pub uv: [f32; 4],
  /// sRGB, not premultiplied
  pub color: [f32; 4],
  /// what it samples (0 the font atlas's coverage, 1 the pictures' colours), and its light: the
  /// factor on its colour in linear light
  pub extra: [f32; 4],
}

/// The pictures the visuals draw with: the rule's icons at Golly's sizes, a row a size, each state
/// at `state × size` across, painted as Golly paints them (an icon of greys in its state's colour).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pics {
  /// which rule: the renderer sends them again when it changes
  pub key: String,
  pub w: u32,
  pub h: u32,
  /// RGBA, sRGB, not premultiplied
  pub rgba: Vec<u8>,
  /// each size and the row it starts at
  pub rows: Vec<(u32, u32)>,
}

impl Pics {
  /// Where state `s`'s icon of `size` lies, in pixels: x, y.
  pub fn at(&self, size: u32, s: u8) -> Option<(u32, u32)> {
    self.rows.iter().find(|r| r.0 == size).map(|&(z, y)| (s as u32 * z, y))
  }
}

/// How bright a visual's light goes, as factors of paper white: what carries, lit; what changed,
/// the peak in its own colour; and the time a change falls back over (ui/spec.html, Light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
  pub lit: f32,
  pub peak: f32,
  /// seconds
  pub fall: f64,
}

impl Light {
  /// No light: a display without HDR, where nothing is lit and nothing is lost.
  pub const NONE: Light = Light { lit: 1.0, peak: 1.0, fall: 0.1 };
  /// A mark's factor: lit at `lit` (0 none, 0.5 lit, 1 the peak, as the drawings' light canvas has
  /// it), and flashing at the peak from `at` (the app's time it changed) where it changed, falling
  /// back over the fall.
  pub fn factor(&self, lit: f32, changed: bool, since: f64) -> f32 {
    let flash = if changed { (1.0 - since / self.fall).max(0.0) as f32 } else { 0.0 };
    1.0 + (self.peak - 1.0) * lit.max(flash)
  }
  /// A mark lit, at three times paper white.
  pub fn lit(&self) -> f32 {
    self.lit
  }
}

/// What the renderer gives a visual to draw with.
pub struct Pen<'a> {
  pub q: Vec<VQuad>,
  faces: &'a [Face],
  /// device pixels a point
  pub ppp: f32,
  /// egui's atlas: its size, its white texel
  atlas: [f32; 2],
  white: [f32; 4],
  pics: Option<&'a Pics>,
  pub light: Light,
  /// the app's time now, seconds
  pub now: f64,
  /// the rule's colours, sRGB
  pub palette: &'a [[u8; 4]],
  /// a network to draw under the marks, where the visual has one
  pub net: Option<NetReq>,
  /// flat marks drawn under the vector marks ([`Pen::fill_under`]: a chart's grid, as a drawing's
  /// grid lies under its lines)
  pub under: Vec<VQuad>,
  /// the maps drawn, in the order drawn ([`Pen::map`]), and those the renderer holds already
  pub maps: Vec<MapUse>,
  pub maps_have: &'a [(u64, u32, u32, u32)],
  /// a visual maximized: its parts ([`Pen::wide`]), and where each begins among the marks
  /// ([`Pen::part`]); a test holds each part's marks inside it
  pub wide: Option<Wide>,
  pub parts: Vec<(Part, usize)>,
}

/// Pixels of maps the renderer has written to its queue, kept for the next maps to be built in: a
/// map of megabytes allocated afresh at every fetch costs the first touch of each of its pages,
/// a millisecond and more on the frames thread.
static SPARE: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

/// A map's pixels, `len` bytes of zeros, in a spare buffer where one is large enough.
pub fn spare(len: usize) -> Vec<u8> {
  let mut s = SPARE.lock().expect("lock poisoned");
  let mut b = match s.iter().position(|b| b.capacity() >= len) {
    Some(k) => s.swap_remove(k),
    None => Vec::with_capacity(len),
  };
  drop(s);
  b.clear();
  b.resize(len, 0);
  b
}

/// A map's pixels back, once written: a few are kept.
pub fn give_back(b: Vec<u8>) {
  let mut s = SPARE.lock().expect("lock poisoned");
  if s.len() < 4 {
    s.push(b);
  }
}

/// The parts of a visual maximized ([`Wide`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
  Left,
  Middle,
  Right,
  /// the panel's own after the body: its foot
  Panel,
}

/// A visual maximized (step 4) in three parts: its numbers at the left, `lw` wide, its terms at
/// the right, `rw` wide, and between them, `gap` from each, the middle, which takes what is left of
/// the body. A middle is laid out for the room it has, at the largest of its sizes that fits, and
/// stands in the middle of it (ui/spec.html, A layout for every size).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wide {
  pub left: egui::Rect,
  pub mid: egui::Rect,
  pub right: egui::Rect,
}

impl Wide {
  pub fn of(b: egui::Rect, lw: f32, rw: f32, gap: f32) -> Wide {
    let left = egui::Rect::from_min_max(b.min, egui::pos2(b.min.x + lw, b.max.y));
    let right = egui::Rect::from_min_max(egui::pos2(b.max.x - rw, b.min.y), b.max);
    let (m0, m1) = (left.max.x + gap, right.min.x - gap);
    let mid = egui::Rect::from_min_max(egui::pos2(m0, b.min.y), egui::pos2(m1.max(m0), b.max.y));
    Wide { left, mid, right }
  }
  /// The left of a middle `w` wide, in the middle of the room (at its left where it is wider).
  pub fn centre(&self, w: f32) -> f32 {
    self.mid.min.x + ((self.mid.width() - w) / 2.0).max(0.0).floor()
  }
}

/// The first of `options`, largest first, whose size fits `room`; else the last.
pub fn fitting<T: Copy>(options: &[T], room: egui::Vec2, size: impl Fn(T) -> egui::Vec2) -> T {
  let last = *options.last().expect("an option");
  options
    .iter()
    .copied()
    .find(|&o| {
      let s = size(o);
      s.x <= room.x + 0.5 && s.y <= room.y + 0.5
    })
    .unwrap_or(last)
}

/// The largest size a cell is drawn at that is no larger than `room` points: with icons, one of
/// Golly's sizes (7, 15, 31) or a whole multiple of one (14, 21, 28, 30, …), so that an icon is never
/// How a map of `w` × `h` cells is best laid in `room`: in how many strips of equal width, one
/// under the other (a sixth of a strip's height apart, four points at the least), and at what scale
/// (whole points a cell where that is one or more). One strip unless more let it be larger.
pub fn fold_fit(w: usize, h: usize, room: egui::Vec2) -> (usize, f32) {
  let (wf, hf) = (w.max(1) as f32, h.max(1) as f32);
  // (k strips and the k - 1 gaps between them, max(h s / 6, 4) each, within the height: both
  // k h s + (k - 1) h s / 6 and k h s + 4 (k - 1) at most the room's)
  let scale = |k: usize| {
    let kf = k as f32;
    let sw = (wf / kf).ceil();
    let by_gap = room.y / (hf * (kf + (kf - 1.0) / 6.0));
    let by_least = (room.y - 4.0 * (kf - 1.0)) / (kf * hf);
    let s = (room.x / sw).min(by_gap).min(by_least);
    if s >= 1.0 { s.floor() } else { s }
  };
  let mut best = (1, scale(1).max(0.0));
  for k in 2..=64.min(w.max(1)) {
    let s = scale(k);
    if s > best.1 * 1.05 {
      best = (k, s);
    }
  }
  best
}

/// enlarged between whole numbers; without, any whole number of points; at the least one.
pub fn cell_px(room: f32, icons: bool) -> u32 {
  let most = room.floor().max(1.0) as u32;
  if !icons || most < 7 {
    return most;
  }
  [7u32, 15, 31].iter().map(|b| most / b * b).max().unwrap_or(7)
}

/// Rows of `n` parts `heights` high laid down a column `room` high with what is left shared out
/// between them, the first at the top and the last at the bottom (one part in the middle): where
/// each begins, from 0.
pub fn spread(heights: &[f32], room: f32) -> Vec<f32> {
  let total: f32 = heights.iter().sum();
  let left = (room - total).max(0.0);
  let n = heights.len();
  if n == 1 {
    return vec![(left / 2.0).floor()];
  }
  let gap = left / (n - 1).max(1) as f32;
  let mut at = 0.0;
  heights
    .iter()
    .map(|h| {
      let y = at;
      at += h + gap;
      y.floor()
    })
    .collect()
}

/// A map a visual draws ([`Pen::map`]): a picture of a pixel a cell, held by the renderer in the
/// visual's own texture at row `y0`. Its pixels are made only where the renderer does not hold
/// them under `key`: sRGB colour, and in the fourth byte its light ([`map_code`]).
pub struct MapUse {
  pub key: u64,
  pub y0: u32,
  pub w: u32,
  pub h: u32,
  pub px: Option<Vec<u8>>,
}

/// A map's pixel's fourth byte: drawn (a pixel without it is clear), lit (0 not, 1 lit, 2 at the
/// peak), and whether it flashes, as what changed in the generation shown does.
pub const fn map_code(lit: u8, flash: bool) -> u8 {
  128 | (lit & 3) | (flash as u8) << 2
}

/// A network a visual asks the renderer for: its layout, where it stands, how thick its wires are,
/// shapes beside it, and every item's style this frame. Its mesh is made again where `key` changes.
pub struct NetReq {
  pub key: String,
  pub geo: std::sync::Arc<net::Geo>,
  pub info: std::sync::Arc<crate::vis::NetInfo>,
  pub at: (f32, f32),
  pub sw: f32,
  pub extra: Vec<egui::epaint::Shape>,
  pub styles: Vec<net::Style>,
}

/// An sRGB colour of the kit as the quads take it.
pub fn rgba(c: egui::Color32) -> [f32; 4] {
  let [r, g, b, a] = c.to_srgba_unmultiplied();
  [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0]
}

/// Whether the character at `i` belongs to a number (as the kit's captions set them,
/// `theme::job`): a digit, or a comma or a point between two.
fn numeric(chars: &[char], i: usize) -> bool {
  let c = chars[i];
  c.is_ascii_digit() || (matches!(c, ',' | '.') && i > 0 && i + 1 < chars.len() && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit())
}

/// A raised digit's size beside the others'.
const RAISED: f32 = 0.62;

/// The digit a raised one (`⁰`…`⁹`) stands for.
fn raised(c: char) -> Option<char> {
  match c {
    '⁰' => Some('0'),
    '¹' => Some('1'),
    '²' => Some('2'),
    '³' => Some('3'),
    '⁴'..='⁹' => char::from_digit(c as u32 - '⁰' as u32, 10),
    _ => None,
  }
}

/// A key's words as the drawings lay them out (`.v-key`, a row of flex items six apart): the runs of
/// words and the numbers among them (`.k-n`) are each an item, so that the spaces at a run's ends
/// are not drawn and the items stand six apart. Each run: whether it is a number, and its text.
pub fn key_runs(text: &str) -> Vec<(bool, String)> {
  let chars: Vec<char> = text.chars().collect();
  let joins = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '-'));
  let mut out = Vec::new();
  let mut word = String::new();
  let put = |out: &mut Vec<(bool, String)>, word: &mut String| {
    let t = word.trim();
    if !t.is_empty() {
      out.push((false, t.to_string()));
    }
    word.clear();
  };
  let mut i = 0;
  while i < chars.len() {
    if chars[i].is_ascii_digit() {
      let start = i;
      while i < chars.len() && numeric(&chars, i) {
        i += 1;
      }
      if joins(start.checked_sub(1).and_then(|k| chars.get(k))) || joins(chars.get(i)) {
        word.extend(&chars[start..i]);
      } else {
        put(&mut out, &mut word);
        out.push((true, chars[start..i].iter().collect()));
      }
    } else {
      word.push(chars[i]);
      i += 1;
    }
  }
  put(&mut out, &mut word);
  out
}

impl<'a> Pen<'a> {
  pub fn new(faces: &'a [Face], ppp: f32, atlas: [f32; 2], pics: Option<&'a Pics>, light: Light, now: f64, palette: &'a [[u8; 4]]) -> Pen<'a> {
    let white = [0.5 / atlas[0], 0.5 / atlas[1], 0.5 / atlas[0], 0.5 / atlas[1]];
    Pen { q: Vec::new(), faces, ppp, atlas, white, pics, light, now, palette, net: None, under: Vec::new(), maps: Vec::new(), maps_have: &[], wide: None, parts: Vec::new() }
  }

  /// A visual maximized in its three parts ([`Wide::of`]), kept for a test to see.
  pub fn wide(&mut self, b: egui::Rect, lw: f32, rw: f32, gap: f32) -> Wide {
    let w = Wide::of(b, lw, rw, gap);
    self.wide = Some(w);
    w
  }

  /// The marks from here on are of `part`.
  pub fn part(&mut self, part: Part) {
    self.parts.push((part, self.q.len()));
  }

  /// Cells as pixels (`V.raster`): each `px` points square in its state's colour, the empty clear
  /// over the black ground; a cell whose colour changed since the generation before glows at the
  /// peak in its own colour and falls back. `before`: the same cells then.
  pub fn raster(&mut self, cells: &[u8], cols: usize, x: f32, y: f32, px: f32, before: Option<&[u8]>, since: f64) {
    let rows = cells.len() / cols.max(1);
    self.fill(x, y, cols as f32 * px, rows as f32 * px, [0.0, 0.0, 0.0, 1.0], 1.0);
    for (i, &s) in cells.iter().enumerate() {
      if s == 0 {
        continue;
      }
      let c = self.palette.get(s as usize).copied().unwrap_or([255; 4]);
      let changed = before.is_some_and(|b| b.get(i).is_some_and(|&o| o != s));
      let f = self.light.factor(0.0, changed, since);
      self.fill(x + (i % cols) as f32 * px, y + (i / cols) as f32 * px, px, px, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0], f);
    }
  }

  fn face(&self, f: FaceId) -> Option<&'a Face> {
    self.faces.get(f as usize)
  }

  /// A flat rectangle, in points, at the pixels CSS would cover: its edges rounded to whole pixels.
  pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    let s = self.ppp;
    let (x0, y0, x1, y1) = ((x * s).round(), (y * s).round(), ((x + w) * s).round(), ((y + h) * s).round());
    if x1 > x0 && y1 > y0 {
      self.q.push(VQuad { rect: [x0, y0, x1 - x0, y1 - y0], uv: self.white, color, extra: [0.0, light, 0.0, 0.0] });
    }
  }

  /// A flat rectangle ([`Pen::fill`]) drawn under the visual's vector marks.
  pub fn fill_under(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    let n = self.q.len();
    self.fill(x, y, w, h, color, light);
    if self.q.len() > n {
      let q = self.q.pop().expect("the rectangle just drawn");
      self.under.push(q);
    }
  }

  /// A map at `(x, y)`, `w × h` pixels of its own, each `scale` points square: its pixels are
  /// made by `build` (four bytes a pixel, [`MapUse`]) only where the renderer does not hold them
  /// under `key` already. What changed flashes from `since` seconds ago.
  #[allow(clippy::too_many_arguments)]
  pub fn map(&mut self, key: u64, w: u32, h: u32, x: f32, y: f32, scale: f32, since: f64, build: impl FnOnce(&mut [u8])) {
    self.map_scaled(key, w, h, x, y, scale, scale, since, build)
  }

  /// [`Pen::map`] with pixels `sx × sy` points.
  #[allow(clippy::too_many_arguments)]
  pub fn map_scaled(&mut self, key: u64, w: u32, h: u32, x: f32, y: f32, sx: f32, sy: f32, since: f64, build: impl FnOnce(&mut [u8])) {
    let y0 = self.maps.iter().map(|m| m.y0 + m.h).max().unwrap_or(0);
    let px = if self.maps_have.contains(&(key, y0, w, h)) {
      None
    } else {
      let mut b = spare((w * h * 4) as usize);
      build(&mut b);
      Some(b)
    };
    self.maps.push(MapUse { key, y0, w, h, px });
    let s = self.ppp;
    let (x0, ya) = ((x * s).round(), (y * s).round());
    let (x1, yb) = (((x + w as f32 * sx) * s).round(), ((y + h as f32 * sy) * s).round());
    let flash = (1.0 - since / self.light.fall).max(0.0) as f32;
    // (the colour carries the map's width and its rows in the atlas, which a pixel's texels keep within)
    self.q.push(VQuad { rect: [x0, ya, x1 - x0, yb - ya], uv: [0.0, y0 as f32, w as f32, (y0 + h) as f32], color: [w as f32, y0 as f32, (y0 + h) as f32, 1.0], extra: [2.0, self.light.peak - 1.0, flash, 0.0] });
  }

  /// Cells `w × h` (a state each) as a map filling `r`: a cell in its state's colour, black where
  /// empty; whole pixels a cell where `r` gives a pixel or more, else averaged smaller.
  pub fn map_cells(&mut self, cells: &[u8], w: usize, h: usize, r: egui::Rect) {
    let key = {
      use std::hash::{Hash, Hasher};
      let mut hs = std::collections::hash_map::DefaultHasher::new();
      (cells, w, h).hash(&mut hs);
      hs.finish()
    };
    let palette: Vec<[u8; 3]> = (0..256).map(|s| self.palette.get(s).map_or([255; 3], |c| [c[0], c[1], c[2]])).collect();
    let s = (r.width() / w as f32).min(r.height() / h as f32);
    self.map(key, w as u32, h as u32, r.min.x, r.min.y, s, 0.0, |px| {
      for (i, &c) in cells.iter().take(w * h).enumerate() {
        let col = if c == 0 { [0, 0, 0] } else { palette[c as usize] };
        px[i * 4..i * 4 + 4].copy_from_slice(&[col[0], col[1], col[2], map_code(0, false)]);
      }
    });
  }

  /// The cells of a map `w` × `h` in `room`, at the largest scale that fits (whole pixels a cell
  /// where that is a pixel or more, else averaged down), centred; a map much wider than the room
  /// is cut into strips of equal width laid one under the other, a strip's height apart from the
  /// next by a sixth of it (four points at the least), where that lets it be drawn larger.
  pub fn map_cells_folded(&mut self, cells: &[u8], w: usize, h: usize, room: egui::Rect) {
    let (k, s) = fold_fit(w, h, room.size());
    if s <= 0.0 || w == 0 || h == 0 {
      return;
    }
    let sw = w.div_ceil(k);
    let gap = (h as f32 * s / 6.0).max(4.0).round();
    let (tw, th) = ((sw as f32 * s).floor(), k as f32 * (h as f32 * s).floor() + (k - 1) as f32 * gap);
    let x0 = room.min.x + ((room.width() - tw) / 2.0).floor();
    let y0 = room.min.y + ((room.height() - th) / 2.0).floor();
    for j in 0..k {
      let (c0, c1) = (j * sw, ((j + 1) * sw).min(w));
      if c0 >= c1 {
        break;
      }
      let strip: Vec<u8> = if k == 1 { cells[..w * h].to_vec() } else { (0..h).flat_map(|y| cells[y * w + c0..y * w + c1].iter().copied()).collect() };
      let y = y0 + j as f32 * ((h as f32 * s).floor() + gap);
      let r = egui::Rect::from_min_size(egui::pos2(x0, y), egui::vec2(((c1 - c0) as f32 * s).floor(), (h as f32 * s).floor()));
      self.map_cells(&strip, c1 - c0, h, r);
    }
  }

  /// A frame of one pixel round a rectangle of points, inside it.
  pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    let t = 1.0 / self.ppp;
    self.fill(x, y, w, t, color, light);
    self.fill(x, y + h - t, w, t, color, light);
    self.fill(x, y + t, t, h - 2.0 * t, color, light);
    self.fill(x + w - t, y + t, t, h - 2.0 * t, color, light);
  }

  /// State `s` drawn `size` points square with its top left at `(x, y)` (snapped to a pixel), as
  /// Golly draws a cell enlarged: its icon where the rule has icons and `size` is a whole multiple
  /// of one of Golly's sizes (7, 15, 31), every pixel of the icon a square of whole pixels, never
  /// enlarged between whole numbers; else, and for a rule without icons, a square of its colour.
  pub fn icon(&mut self, size: u32, s: u8, x: f32, y: f32, light: f32, alpha: f32) {
    let icon = self.pics.and_then(|p| [31u32, 15, 7].into_iter().filter(|b| size.is_multiple_of(*b)).find_map(|b| p.at(b, s).map(|at| (p, b, at))));
    let (x0, y0) = ((x * self.ppp).round(), (y * self.ppp).round());
    let side = size as f32 * self.ppp;
    match icon {
      Some((p, b, (ix, iy))) => {
        let (pw, ph) = (p.w as f32, p.h as f32);
        let uv = [ix as f32 / pw, iy as f32 / ph, (ix + b) as f32 / pw, (iy + b) as f32 / ph];
        self.q.push(VQuad { rect: [x0, y0, side, side], uv, color: [1.0, 1.0, 1.0, alpha], extra: [1.0, light, 0.0, 0.0] });
      }
      None => {
        let c = self.palette.get(s as usize).copied().unwrap_or([255; 4]);
        self.q.push(VQuad { rect: [x0, y0, side.round(), side.round()], uv: self.white, color: [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, alpha], extra: [0.0, light, 0.0, 0.0] });
      }
    }
  }

  /// Whether the rule's cells are drawn with icons.
  pub fn has_icons(&self) -> bool {
    self.pics.is_some_and(|p| !p.rows.is_empty())
  }

  /// The largest size a cell is drawn at that is no larger than `room` points ([`cell_px`]).
  pub fn cell_px(&self, room: f32) -> u32 {
    cell_px(room, self.has_icons())
  }

  /// A run of one face from `x` on the baseline `base` (points): its glyphs, `spacing` points
  /// after each; its width.
  fn run(&mut self, face: FaceId, text: &str, x: f32, base: f32, color: [f32; 4], light: f32, spacing: f32) -> f32 {
    let Some(f) = self.face(face) else { return 0.0 };
    let s = self.ppp;
    let mut at = x;
    let mut last: Option<usize> = None;
    for ch in text.chars() {
      // a raised digit (`32⁵`): the face has none, so its own digit, smaller and raised
      let (ch, scale) = match raised(ch) {
        Some(d) => (d, RAISED),
        None => (ch, 1.0),
      };
      let Some(k) = f.slot(ch).or_else(|| f.slot('?')) else { continue };
      let g = &f.glyphs[k];
      if let Some(p) = last {
        at += f.kern(p, k);
      }
      last = Some(k);
      if g.uv_max[0] > g.uv_min[0] {
        let (w, h) = ((g.uv_max[0] - g.uv_min[0]) as f32, (g.uv_max[1] - g.uv_min[1]) as f32);
        // a glyph's offset is from the baseline's pen position, in points; its texels are pixels
        let lift = if scale < 1.0 { f.ascent * 0.42 } else { 0.0 };
        let gx = ((at + g.offset.x * scale) * s).round();
        let gy = ((base - lift + g.offset.y * scale) * s).round();
        let uv = [g.uv_min[0] as f32 / self.atlas[0], g.uv_min[1] as f32 / self.atlas[1], g.uv_max[0] as f32 / self.atlas[0], g.uv_max[1] as f32 / self.atlas[1]];
        self.q.push(VQuad { rect: [gx, gy, (w * scale).round(), (h * scale).round()], uv, color, extra: [0.0, light, 0.0, 0.0] });
      }
      at += g.advance * scale + spacing;
    }
    at - x
  }

  /// The width of `text` in `face`.
  pub fn width(&self, face: FaceId, text: &str, spacing: f32) -> f32 {
    let Some(f) = self.face(face) else { return 0.0 };
    let mut w = 0.0;
    let mut last: Option<usize> = None;
    for c in text.chars() {
      let (c, scale) = match raised(c) {
        Some(d) => (d, RAISED),
        None => (c, 1.0),
      };
      let Some(k) = f.slot(c).or_else(|| f.slot('?')) else { continue };
      w += f.glyphs[k].advance * scale + spacing + last.map_or(0.0, |p| f.kern(p, k));
      last = Some(k);
    }
    w
  }

  /// Where the baseline of a CSS line box of `face` and `line` height lies, its top at `top`: half
  /// the leading, then the ascent.
  pub fn baseline(&self, face: FaceId, top: f32, line: f32) -> f32 {
    let Some(f) = self.face(face) else { return top + line * 0.8 };
    top + (line - f.font_height) / 2.0 + f.ascent
  }

  /// A line of words with their numbers in the numbers' face (the kit's `.k-cap` with its `.k-n`,
  /// `theme::job`): `words` and `nums` the faces, the line box `line` high from `top`; its width.
  pub fn line(&mut self, words: FaceId, nums: FaceId, text: &str, x: f32, top: f32, line: f32, color: [f32; 4], light: f32) -> f32 {
    let base = self.baseline(words, top, line);
    let chars: Vec<char> = text.chars().collect();
    let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain([text.len()]).collect();
    let mut i = 0;
    let mut at = x;
    while i < chars.len() {
      let n = numeric(&chars, i);
      let start = i;
      while i < chars.len() && numeric(&chars, i) == n {
        i += 1;
      }
      let part = &text[bytes[start]..bytes[i]];
      // a run of digits that touches letters is a name's, set in the words' face
      let joins = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '-'));
      let in_name = n && (joins(start.checked_sub(1).and_then(|k| chars.get(k))) || joins(chars.get(i)));
      at += self.run(if n && !in_name { nums } else { words }, part, at, base, color, light, 0.0);
    }
    at - x
  }

  /// The width of [`Pen::line`]'s text.
  pub fn line_width(&self, words: FaceId, nums: FaceId, text: &str) -> f32 {
    let chars: Vec<char> = text.chars().collect();
    let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain([text.len()]).collect();
    let mut w = 0.0;
    let mut i = 0;
    while i < chars.len() {
      let n = numeric(&chars, i);
      let start = i;
      while i < chars.len() && numeric(&chars, i) == n {
        i += 1;
      }
      w += self.width(if n { nums } else { words }, &text[bytes[start]..bytes[i]], 0.0);
    }
    w
  }

  /// A caption (`.k-cap`: Rajdhani 600 at 10 on a line of 12, its numbers in the numbers' face),
  /// its top at `top`.
  pub fn cap(&mut self, text: &str, x: f32, top: f32, color: egui::Color32) -> f32 {
    self.line(FaceId::VisCap, FaceId::VisCapNum, text, x, top, CAP_LINE, rgba(color), 1.0)
  }

  /// A caption in the third ink wrapped at its words within `w`: its height.
  pub fn note(&mut self, text: &str, x: f32, top: f32, w: f32) -> f32 {
    let lines = self.wrap(FaceId::VisCap, FaceId::VisCapNum, text, w);
    for (k, l) in lines.iter().enumerate() {
      self.cap(l, x, top + k as f32 * CAP_LINE, Ink::ink3());
    }
    lines.len() as f32 * CAP_LINE
  }

  /// A tag (`.k-tag`: a caption in capitals, letter-spaced by .06 em, in the third ink).
  pub fn tag(&mut self, text: &str, x: f32, top: f32, color: egui::Color32) -> f32 {
    let base = self.baseline(FaceId::VisCap, top, CAP_LINE);
    self.run(FaceId::VisCap, &text.to_uppercase(), x, base, rgba(color), 1.0, CAP * 0.06)
  }

  /// A tag that wraps at its words within `width`, as a block of that width does: its height.
  pub fn tag_in(&mut self, text: &str, x: f32, top: f32, width: f32, color: egui::Color32) -> f32 {
    let up = text.to_uppercase();
    let mut lines: Vec<String> = Vec::new();
    for word in up.split(' ') {
      match lines.last_mut() {
        Some(l) if self.width(FaceId::VisCap, &format!("{l} {word}"), CAP * 0.06) <= width => {
          l.push(' ');
          l.push_str(word);
        }
        _ => lines.push(word.to_string()),
      }
    }
    for (k, l) in lines.iter().enumerate() {
      self.tag(l, x, top + k as f32 * CAP_LINE, color);
    }
    lines.len() as f32 * CAP_LINE
  }

  /// A number in one face on a CSS line, its top at `top`, right-aligned at `right` where `right`
  /// is set; its width.
  pub fn num(&mut self, face: FaceId, text: &str, x: f32, top: f32, line: f32, color: [f32; 4], light: f32) -> f32 {
    let base = self.baseline(face, top, line);
    self.run(face, text, x, base, color, light, 0.0)
  }
}

/// A row of [`Pen::kv_list`]: a heading, or a name, its number and the number's unit.
pub enum KvRow<'s> {
  Head(&'s str),
  Row(&'s str, String, Option<&'s str>),
  /// a name and words in the numbers' face after a swatch of their colour (an engine's)
  Swatch(&'s str, String, egui::Color32),
}

impl<'a> Pen<'a> {
  /// A list's heading (`.v-h`: a tag over a hairline of the chrome at half, four below it): its
  /// height, 17.
  pub fn h(&mut self, text: &str, x: f32, top: f32, w: f32) -> f32 {
    self.tag(text, x, top, Ink::ink3());
    let mut c = rgba(Ink::chrome());
    c[3] *= 0.5;
    self.fill(x, top + CAP_LINE + 4.0, w, 1.0, c, 1.0);
    H
  }

  /// A row of a list of names and numbers (`.v-kv`): the name in the body's face at the left, the
  /// number at the right of `w` in the numbers' face at 15 with its unit after it, on one baseline;
  /// its height, the number's line.
  pub fn kv(&mut self, name: &str, value: &str, unit: Option<&str>, x: f32, top: f32, w: f32) -> f32 {
    let base = self.baseline(FaceId::VisLabelNum, top, KV_LINE);
    let name_top = base - (self.baseline(FaceId::VisBody, 0.0, BODY_LINE));
    self.line(FaceId::VisBody, FaceId::VisBodyNum, name, x, name_top, BODY_LINE, rgba(Ink::ink2()), 1.0);
    let uw = unit.map_or(0.0, |u| 4.0 + self.width(FaceId::VisCap, u, 0.0));
    let vw = self.width(FaceId::VisLabelNum, value, 0.0);
    let vx = x + w - uw - vw;
    self.num(FaceId::VisLabelNum, value, vx, top, KV_LINE, rgba(Ink::ink()), 1.0);
    if let Some(u) = unit {
      let ub = base - self.baseline(FaceId::VisCap, 0.0, CAP_LINE);
      self.line(FaceId::VisCap, FaceId::VisCapNum, u, x + w - uw + 4.0, ub, CAP_LINE, rgba(Ink::ink3()), 1.0);
    }
    KV_LINE
  }

  /// A list of names and numbers laid out as the drawings' grid (`.v-kv`): the numbers in a
  /// column as wide as the widest of them, the names left of it fourteen apart, wrapped at their
  /// words where they are wider, each row on its number's baseline and five under the last; a
  /// heading (`.v-h`) where a row is one, ten more above it where it is not the first. Its height.
  pub fn kv_list(&mut self, rows: &[KvRow], x: f32, top: f32, w: f32) -> f32 {
    let unit_w = |p: &Self, u: Option<&str>| u.map_or(0.0, |u| 4.0 + p.width(FaceId::VisCap, u, 0.0));
    let col = rows
      .iter()
      .filter_map(|r| match r {
        KvRow::Row(_, v, u) => Some(self.width(FaceId::VisLabelNum, v, 0.0) + unit_w(self, *u)),
        KvRow::Swatch(_, v, _) => Some(SWATCH + SWATCH_GAP + self.width(FaceId::VisLabelNum, v, 0.0)),
        KvRow::Head(_) => None,
      })
      .fold(0.0f32, f32::max);
    let room = (w - col - 14.0).max(24.0);
    let bv = self.baseline(FaceId::VisLabelNum, 0.0, KV_LINE);
    let bn = self.baseline(FaceId::VisBody, 0.0, BODY_LINE);
    let base = bv.max(bn);
    let mut y = top;
    for (k, r) in rows.iter().enumerate() {
      if k > 0 {
        y += 5.0;
      }
      match r {
        KvRow::Head(t) => {
          if k > 0 {
            y += 10.0;
          }
          y += self.h(t, x, y, w);
        }
        KvRow::Swatch(name, value, c) => {
          let lines = self.wrap(FaceId::VisBody, FaceId::VisBodyNum, name, room);
          let (nt, vt) = (y + base - bn, y + base - bv);
          for (i, l) in lines.iter().enumerate() {
            self.line(FaceId::VisBody, FaceId::VisBodyNum, l, x, nt + i as f32 * BODY_LINE, BODY_LINE, rgba(Ink::ink2()), 1.0);
          }
          let vw = self.width(FaceId::VisLabelNum, value, 0.0);
          let vx = x + w - vw;
          self.fill(vx - SWATCH_GAP - SWATCH, vt + (KV_LINE - SWATCH) / 2.0, SWATCH, SWATCH, rgba(*c), 1.0);
          self.num(FaceId::VisLabelNum, value, vx, vt, KV_LINE, rgba(Ink::ink()), 1.0);
          y = (nt + lines.len().max(1) as f32 * BODY_LINE).max(vt + KV_LINE);
        }
        KvRow::Row(name, value, unit) => {
          let lines = self.wrap(FaceId::VisBody, FaceId::VisBodyNum, name, room);
          let (nt, vt) = (y + base - bn, y + base - bv);
          for (i, l) in lines.iter().enumerate() {
            self.line(FaceId::VisBody, FaceId::VisBodyNum, l, x, nt + i as f32 * BODY_LINE, BODY_LINE, rgba(Ink::ink2()), 1.0);
          }
          let uw = unit_w(self, *unit);
          let vw = self.width(FaceId::VisLabelNum, value, 0.0);
          self.num(FaceId::VisLabelNum, value, x + w - uw - vw, vt, KV_LINE, rgba(Ink::ink()), 1.0);
          if let Some(u) = unit {
            let ub = y + base - self.baseline(FaceId::VisCap, 0.0, CAP_LINE);
            self.line(FaceId::VisCap, FaceId::VisCapNum, u, x + w - uw + 4.0, ub, CAP_LINE, rgba(Ink::ink3()), 1.0);
          }
          y = (nt + lines.len().max(1) as f32 * BODY_LINE).max(vt + KV_LINE);
        }
      }
    }
    y - top
  }

  /// Words that wrap at their spaces within `w`: the lines.
  pub fn wrap(&self, words: FaceId, nums: FaceId, text: &str, w: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    // a line break (`<br>`) starts a line whatever room is left on the last
    for para in text.split('\n') {
      let mut cur: Option<String> = None;
      for word in para.split(' ') {
        match cur.as_mut() {
          Some(l) if self.line_width(words, nums, &format!("{l} {word}")) <= w => {
            l.push(' ');
            l.push_str(word);
          }
          _ => {
            lines.extend(cur.take());
            cur = Some(word.to_string());
          }
        }
      }
      lines.extend(cur);
    }
    lines
  }

  /// Terms defined where they are used (`.v-terms`): each its name (600 at 15, the ink) and its
  /// definition two under it (the body at 12 on lines of 15.6, the second ink), nine apart; their
  /// height.
  pub fn terms(&mut self, list: &[(&str, &str)], x: f32, top: f32, w: f32) -> f32 {
    let mut y = top;
    for (k, (t, d)) in list.iter().enumerate() {
      if k > 0 {
        y += 9.0;
      }
      self.line(FaceId::VisLabel, FaceId::VisLabelNum, t, x, y, DT_LINE, rgba(Ink::ink()), 1.0);
      y += DT_LINE + 2.0;
      for l in self.wrap(FaceId::VisBody, FaceId::VisBodyNum, d, w) {
        self.line(FaceId::VisBody, FaceId::VisBodyNum, &l, x, y, DD_LINE, rgba(Ink::ink2()), 1.0);
        y += DD_LINE;
      }
    }
    y - top
  }
}

impl<'a> Pen<'a> {
  /// A paragraph (`p.k-body`: the body at 12 on lines of 14.4, the second ink) wrapped at its words
  /// within `w`, a name between backticks set as a file's (`.k-file`: the mono face, the second
  /// holo blue); its height.
  pub fn para(&mut self, text: &str, x: f32, top: f32, w: f32) -> f32 {
    // the words, each its runs with whether each is of a name: a name and the words it touches
    // with no space between (`(Session::status):`) are one word, broken nowhere
    let mut words: Vec<Vec<(String, bool)>> = Vec::new();
    let mut glue = false;
    for (k, part) in text.split('`').enumerate() {
      let code = k % 2 == 1;
      let toks: Vec<&str> = part.split(' ').collect();
      for (i, t) in toks.iter().enumerate() {
        if t.is_empty() {
          continue;
        }
        match words.last_mut() {
          Some(last) if i == 0 && glue => last.push((t.to_string(), code)),
          _ => words.push(vec![(t.to_string(), code)]),
        }
      }
      // the next part's first word joins this one's last where no space parts them
      glue = !part.is_empty() && !part.ends_with(' ') || part.is_empty() && glue;
    }
    let space = self.width(FaceId::VisBody, " ", 0.0);
    let run_w = |pen: &Pen, (t, code): &(String, bool)| if *code { pen.width(FaceId::VisMono, t, 0.0) } else { pen.line_width(FaceId::VisBody, FaceId::VisBodyNum, t) };
    let wide = |pen: &Pen, wd: &Vec<(String, bool)>| wd.iter().map(|r| run_w(pen, r)).sum::<f32>();
    let mut lines: Vec<Vec<Vec<(String, bool)>>> = vec![Vec::new()];
    let mut at = 0.0;
    for wd in words {
      let ww = wide(self, &wd);
      let line = lines.last_mut().expect("a line");
      if !line.is_empty() && at + space + ww > w {
        lines.push(vec![wd]);
        at = ww;
      } else {
        at += if line.is_empty() { ww } else { space + ww };
        lines.last_mut().expect("a line").push(wd);
      }
    }
    for (k, line) in lines.iter().enumerate() {
      let ly = top + k as f32 * BODY_LINE;
      let base = self.baseline(FaceId::VisBody, ly, BODY_LINE);
      let mut cx = x;
      for (i, wd) in line.iter().enumerate() {
        if i > 0 {
          cx += space;
        }
        for (t, code) in wd {
          cx += if *code {
            self.run(FaceId::VisMono, t, cx, base, rgba(Ink::holo2()), 1.0, 0.0)
          } else {
            self.line(FaceId::VisBody, FaceId::VisBodyNum, t, cx, ly, BODY_LINE, rgba(Ink::ink2()), 1.0)
          };
        }
      }
    }
    lines.len() as f32 * BODY_LINE
  }
}

/// How a key's swatch is drawn (`.v-key>i`): a square of 10, a line of 2, a ring, a dot of 7.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swatch {
  Square,
  Line,
  Ring,
  Dot,
  /// a line in the colours of the rule's first states (the fibres of a word's loads)
  States,
}

impl<'a> Pen<'a> {
  /// Text set as SVG sets it: its baseline at `base`, starting at `x` or (`end`) ending there.
  pub fn text_at(&mut self, words: FaceId, nums: FaceId, text: &str, x: f32, base: f32, end: bool, color: egui::Color32) -> f32 {
    let w = self.line_width(words, nums, text);
    let x = if end { x - w } else { x };
    let top = base - self.baseline(words, 0.0, CAP_LINE);
    self.line(words, nums, text, x, top, CAP_LINE, rgba(color), 1.0)
  }

  /// A row of keys (`.v-keys`): each its swatch and its words, six apart, fourteen between keys, on
  /// a line of 12 from `top`; the width.
  pub fn keys(&mut self, items: &[(egui::Color32, &str, Swatch)], x: f32, top: f32) -> f32 {
    let mut at = x;
    for (k, (c, t, kind)) in items.iter().enumerate() {
      if k > 0 {
        at += 14.0;
      }
      let mid = top + CAP_LINE / 2.0;
      match kind {
        Swatch::Square => self.fill(at, mid - 5.0, 10.0, 10.0, rgba(*c), 1.0),
        Swatch::Line => self.fill(at, mid - 1.0, 10.0, 2.0, rgba(*c), 1.0),
        Swatch::Ring => self.frame(at, mid - 5.0, 10.0, 10.0, rgba(*c), 1.0),
        Swatch::Dot => self.fill(at + 1.5, mid - 3.5, 7.0, 7.0, rgba(*c), 1.0),
        Swatch::States => {
          for s in 1..=5usize {
            let p = self.palette.get(s).copied().unwrap_or([255; 4]);
            self.fill(at + (s - 1) as f32 * 2.0, mid - 1.0, 2.0, 2.0, [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0], 1.0);
          }
        }
      }
      let sw = if *kind == Swatch::Dot { 7.0 } else { 10.0 };
      at += sw + 6.0;
      at += self.key_text(t, at, top, Ink::ink2());
    }
    at - x
  }

  /// The width of [`Pen::keys`].
  pub fn keys_width(&self, items: &[(egui::Color32, &str, Swatch)]) -> f32 {
    items.iter().enumerate().map(|(k, (_, t, kind))| if k > 0 { 14.0 } else { 0.0 } + if *kind == Swatch::Dot { 7.0 } else { 10.0 } + 6.0 + self.key_text_width(t)).sum()
  }

  /// A key's words as a caption, their runs and numbers six apart ([`key_runs`]); the width.
  pub fn key_text(&mut self, text: &str, x: f32, top: f32, color: egui::Color32) -> f32 {
    self.items_text(text, x, top, 6.0, color)
  }

  /// Words as a caption in a row of flex items `gap` apart (a `.k-cap` that is a flex box, as the
  /// main window's drawing sets Selection's head: `.tile-h`, eight apart): its runs of words and
  /// its numbers each an item ([`key_runs`]); the width.
  pub fn items_text(&mut self, text: &str, x: f32, top: f32, gap: f32, color: egui::Color32) -> f32 {
    // the items are centred on the row (`align-items: center`): a number's line is its own face's
    // size at the caption's leading of 1.2
    let base = self.baseline(FaceId::VisCap, top, CAP_LINE);
    let nl = CAP * crate::compose::theme::NUM_SCALE * 1.2;
    let nbase = self.baseline(FaceId::VisCapNum, top + (CAP_LINE - nl) / 2.0, nl);
    let mut at = x;
    for (k, (num, t)) in key_runs(text).iter().enumerate() {
      if k > 0 {
        at += gap;
      }
      at += if *num { self.run(FaceId::VisCapNum, t, at, nbase, rgba(color), 1.0, 0.0) } else { self.run(FaceId::VisCap, t, at, base, rgba(color), 1.0, 0.0) };
    }
    at - x
  }

  /// The width of [`Pen::key_text`].
  pub fn key_text_width(&self, text: &str) -> f32 {
    key_runs(text).iter().enumerate().map(|(k, (num, t))| if k > 0 { 6.0 } else { 0.0 } + self.width(if *num { FaceId::VisCapNum } else { FaceId::VisCap }, t, 0.0)).sum()
  }

  /// The one reading of a small panel (`V.read`): its number in the numbers' face at 34 and its
  /// words beside it, ten apart, both standing on `bottom`; the words wrap within `words_w`. The
  /// number's box is `room` digits wide at the least. Returns the width.
  /// How wide a reading draws ([`Pen::read`]).
  pub fn read_width(&self, number: &str, words: &str, words_w: f32) -> f32 {
    let nw = self.width(FaceId::VisRead, number, 0.0);
    let lines = self.wrap(FaceId::VisCap, FaceId::VisCapNum, words, words_w);
    nw + 10.0 + lines.iter().map(|l| self.line_width(FaceId::VisCap, FaceId::VisCapNum, l)).fold(0.0, f32::max)
  }

  /// A reading ([`Pen::read`]) drawn: its width.
  pub fn read(&mut self, number: &str, words: &str, x: f32, bottom: f32, words_w: f32) -> f32 {
    let nw = self.width(FaceId::VisRead, number, 0.0);
    self.num(FaceId::VisRead, number, x, bottom - 34.0, 34.0, rgba(Ink::ink()), 1.0);
    let lines = self.wrap(FaceId::VisCap, FaceId::VisCapNum, words, words_w);
    let lh = 12.5;
    let wx = x + nw + 10.0;
    let top = bottom - 3.0 - lines.len() as f32 * lh;
    for (k, l) in lines.iter().enumerate() {
      self.line(FaceId::VisCap, FaceId::VisCapNum, l, wx, top + k as f32 * lh, lh, rgba(Ink::ink2()), 1.0);
    }
    nw + 10.0 + lines.iter().map(|l| self.line_width(FaceId::VisCap, FaceId::VisCapNum, l)).fold(0.0, f32::max)
  }

  /// Bars, one a value (`V.meter`): `bw` points a bar with a point between, `h` high at `max`,
  /// from the left or ending at the right of `w`; the last bar in the glow's colour and lit as
  /// `last` says (0 not, 0.5 lit, 1 the peak), the others in the second holo at 0.8.
  #[allow(clippy::too_many_arguments)]
  pub fn meter(&mut self, vals: &[f64], max: f64, x: f32, y: f32, w: f32, h: f32, bw: f32, last: f32, left: bool) {
    let n = (w / bw).floor() as usize;
    for (i, &v) in vals.iter().enumerate() {
      let hh = ((v / max.max(1e-12) * h as f64).round() as f32).max(1.0);
      let k = if left { i } else { (n + i).saturating_sub(vals.len()) };
      let bx = x + k as f32 * bw;
      if i + 1 == vals.len() {
        let l = self.light.factor(last, false, 0.0);
        self.fill(bx, y + h - hh, bw - 1.0, hh, rgba(Ink::glow()), l);
      } else {
        let mut c = rgba(Ink::holo2());
        c[3] *= 0.8;
        self.fill(bx, y + h - hh, bw - 1.0, hh, c, 1.0);
      }
    }
  }

  /// Vector marks (curves, discs, in points) drawn under the visual's others, each in its style
  /// this frame: tessellated by the renderer again only where `key` changed.
  pub fn shapes(&mut self, key: &str, shapes: Vec<egui::epaint::Shape>, styles: Vec<net::Style>) {
    match &mut self.net {
      Some(nr) => {
        nr.key.push(' ');
        nr.key.push_str(key);
        nr.extra.extend(shapes);
        nr.styles.extend(styles);
      }
      None => {
        self.net = Some(NetReq {
          key: key.to_string(),
          geo: std::sync::Arc::new(net::Geo::default()),
          info: std::sync::Arc::new(crate::vis::NetInfo::default()),
          at: (0.0, 0.0),
          sw: 1.0,
          extra: shapes,
          styles,
        })
      }
    }
  }

  /// A spark (`V.spark`): a point of white at the peak, where something happens now.
  pub fn spark(&mut self, cx: f32, cy: f32) {
    let l = self.light.peak;
    let white = [1.0, 1.0, 1.0, 1.0];
    // a disc of radius 1.6: its middle pixel whole, the pixels about it at their cover
    let s = self.ppp;
    let (px, py) = ((cx * s).floor(), (cy * s).floor());
    for (dx, dy, a) in
      [(0.0, 0.0, 1.0), (-1.0, 0.0, 0.62), (1.0, 0.0, 0.62), (0.0, -1.0, 0.62), (0.0, 1.0, 0.62), (-1.0, -1.0, 0.2), (1.0, -1.0, 0.2), (-1.0, 1.0, 0.2), (1.0, 1.0, 0.2)]
    {
      self.q.push(VQuad { rect: [px + dx, py + dy, 1.0, 1.0], uv: self.white, color: [white[0], white[1], white[2], a], extra: [0.0, l, 0.0, 0.0] });
    }
  }
}

/// A cell of a table (`V.table`): its words, and how they are set.
#[derive(Clone, Debug)]
pub struct Td {
  pub text: String,
  /// the face: the body's, or a word as the engine holds it
  pub mono: bool,
  pub color: egui::Color32,
  /// a word drawn as a row of 32 bits (`bitsCanvas(1, 3, 0)`), in place of words
  pub bits: Option<u32>,
  /// its numbers at the words' size (a table of numbers, `table.v-num`)
  pub full: bool,
  /// a state as its chip (eng.js `chip`): its icon of 15 on black in a line of the grid's colour,
  /// its number after it
  pub state: Option<u8>,
  /// a swatch of eight before its words (eng.js `sw8`: an engine's colour)
  pub swatch: Option<egui::Color32>,
}

impl Td {
  pub fn new(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: false, color: Ink::ink(), bits: None, full: false, state: None, swatch: None }
  }
  pub fn dim(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: false, color: Ink::ink3(), bits: None, full: false, state: None, swatch: None }
  }
  pub fn mono(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: true, color: Ink::holo2(), bits: None, full: false, state: None, swatch: None }
  }
  pub fn bits(v: u32) -> Td {
    Td { text: String::new(), mono: false, color: Ink::ink(), bits: Some(v), full: false, state: None, swatch: None }
  }
  /// A cell of a table of numbers: its numbers at the words' size.
  pub fn num(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: false, color: Ink::ink(), bits: None, full: true, state: None, swatch: None }
  }
  /// Words after a swatch of their colour (an engine's).
  pub fn swatch(text: impl Into<String>, c: egui::Color32) -> Td {
    Td { swatch: Some(c), ..Td::new(text) }
  }
  /// A state as its chip: its icon, its number.
  pub fn state(s: u8) -> Td {
    Td { text: s.to_string(), mono: false, color: Ink::ink(), bits: None, full: true, state: Some(s), swatch: None }
  }
}

/// A chip's icon's side, and the room between it and its number (eng.js `chip`: 15; `.v-key`: 6).
const CHIP: f32 = 15.0;
const CHIP_GAP: f32 = 6.0;
/// A swatch's side, and the room after it (eng.js `sw8`: 8, its margin 6).
pub const SWATCH: f32 = 8.0;
pub const SWATCH_GAP: f32 = 6.0;

impl<'a> Pen<'a> {
  /// A table of numbers (`table.v-t`): its heads as tags, right-aligned but the first, five over
  /// the rows; a row a thing on lines of 13.8 with two above and below; twelve between columns;
  /// as wide as `w`, the room past its content shared among its columns by their widths, as a
  /// browser lays out a table that is stretched. Its height.
  pub fn table(&mut self, head: &[&str], rows: &[Vec<Td>], x: f32, top: f32, w: f32) -> f32 {
    self.table_on(head, rows, None, x, top, w)
  }

  /// A table ([`Pen::table`]) with one row the one now (`tr.is-on`: the chrome at the third
  /// strength behind it).
  pub fn table_on(&mut self, head: &[&str], rows: &[Vec<Td>], on: Option<usize>, x: f32, top: f32, w: f32) -> f32 {
    let n = head.len();
    let cell_w = |pen: &Pen, t: &Td| {
      if t.bits.is_some() {
        96.0
      } else if t.state.is_some() {
        CHIP + 1.0 + CHIP_GAP + pen.width(FaceId::VisTdNum, &t.text, 0.0)
      } else if t.mono {
        pen.width(FaceId::VisMono, &t.text, 0.0)
      } else {
        t.swatch.map_or(0.0, |_| SWATCH + SWATCH_GAP) + pen.line_width(FaceId::VisBody, if t.full { FaceId::VisTdNum } else { FaceId::VisBodyNum }, &t.text)
      }
    };
    let mut cw: Vec<f32> = head.iter().map(|h| self.width(FaceId::VisCap, &h.to_uppercase(), CAP * 0.06)).collect();
    for r in rows {
      for (k, t) in r.iter().enumerate().take(n) {
        cw[k] = cw[k].max(cell_w(self, t));
      }
    }
    for (k, c) in cw.iter_mut().enumerate() {
      if k > 0 {
        *c += 12.0;
      }
    }
    let sum: f32 = cw.iter().sum();
    if sum < w && sum > 0.0 {
      let f = w / sum;
      for c in cw.iter_mut() {
        *c *= f;
      }
    }
    let mut cx = vec![x; n];
    for k in 1..n {
      cx[k] = cx[k - 1] + cw[k - 1];
    }
    // the heads
    for (k, h) in head.iter().enumerate() {
      let t = h.to_uppercase();
      let tw = self.width(FaceId::VisCap, &t, CAP * 0.06);
      let hx = if k == 0 { cx[0] } else { cx[k] + cw[k] - tw };
      self.tag(h, hx, top, Ink::ink3());
    }
    let mut y = top + CAP_LINE + 5.0;
    for (ri, r) in rows.iter().enumerate() {
      if on == Some(ri) {
        let mut c = rgba(Ink::chrome());
        c[3] *= super::theme::strength("--k-s3");
        let right = cx[n - 1] + cw[n - 1];
        self.fill(x, y, right - x, TD_LINE + 4.0, c, 1.0);
      }
      for (k, t) in r.iter().enumerate().take(n) {
        let tw = cell_w(self, t);
        let tx = if k == 0 { cx[0] } else { cx[k] + cw[k] - tw };
        if let Some(v) = t.bits {
          // a row of 32 bits three apart (`bitsCanvas(1, 3, 0)`, a canvas three high): a block,
          // so at its cell's left after the padding, in the middle of the row
          let (bx, by) = (cx[k] + if k > 0 { 12.0 } else { 0.0 }, y + 2.0 + (TD_LINE - 3.0) / 2.0);
          for i in 0..32 {
            let c = if v >> i & 1 == 1 { rgba(Ink::ink()) } else { [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.22] };
            self.fill(bx + i as f32 * 3.0, by, 2.0, 2.0, c, 1.0);
          }
        } else if let Some(s) = t.state {
          // the state's icon on black in a line of the grid's colour, centred on the row; its
          // number six after it
          let (ix, iy) = (tx + 1.0, y + 2.0 + (TD_LINE - CHIP) / 2.0);
          self.fill(ix - 1.0, iy - 1.0, CHIP + 2.0, CHIP + 2.0, rgba(rule::GRID), 1.0);
          self.fill(ix, iy, CHIP, CHIP, [0.0, 0.0, 0.0, 1.0], 1.0);
          self.icon(CHIP as u32, s, ix, iy, 1.0, 1.0);
          self.line(FaceId::VisBody, FaceId::VisTdNum, &t.text, ix + CHIP + CHIP_GAP, y + 2.0, TD_LINE, rgba(t.color), 1.0);
        } else if t.mono {
          // a word in the mono face, on its own line of 14 centred on the row's
          let top = y + 2.0 + (TD_LINE - 14.0) / 2.0;
          self.num(FaceId::VisMono, &t.text, tx, top, 14.0, rgba(t.color), 1.0);
        } else {
          let mut tx = tx;
          if let Some(c) = t.swatch {
            self.fill(tx, y + 2.0 + (TD_LINE - SWATCH) / 2.0, SWATCH, SWATCH, rgba(c), 1.0);
            tx += SWATCH + SWATCH_GAP;
          }
          self.line(FaceId::VisBody, if t.full { FaceId::VisTdNum } else { FaceId::VisBodyNum }, &t.text, tx, y + 2.0, TD_LINE, rgba(t.color), 1.0);
        }
      }
      y += TD_LINE + 4.0;
    }
    y - top
  }
}

/// A table's row's line (`table.v-t`: the body at 12 and a leading of 1.15).
pub const TD_LINE: f32 = 13.8;

/// A list's heading's height; a row of names and numbers; the lines of the body, of a term's name and
/// of its definition (the kit's tokens at `vis.css`'s line heights).
pub const H: f32 = 17.0;
pub const KV_LINE: f32 = 16.5;
pub const BODY_LINE: f32 = 14.4;
pub const DT_LINE: f32 = 17.25;
pub const DD_LINE: f32 = 15.6;

/// The caption's size and line (`--k-t-cap` at the kit's leading of 1.2).
pub const CAP: f32 = 10.0;
pub const CAP_LINE: f32 = 12.0;

/// A panel's paddings at a step, as `vis.css` has them: top, right, bottom, left.
pub fn padding(step: usize) -> [f32; 4] {
  match step {
    0 => [10.0, 14.0, 9.0, 14.0],
    3 => [22.0, 28.0, 18.0, 30.0],
    _ => [14.0, 16.0, 14.0, 20.0],
  }
}

/// The height of a panel's head at a step: at the first a tag with its lamp of 16 and the row of
/// buttons (18, hidden until the pointer is over the panel, but laid out), the kit's head of 30
/// after.
pub fn head(step: usize) -> f32 {
  if step == 0 {
    18.0
  } else {
    30.0
  }
}

/// The body's top margin and the foot's, at a step.
fn margins(step: usize) -> (f32, f32) {
  match step {
    0 => (6.0, 4.0),
    3 => (16.0, 8.0),
    _ => (10.0, 8.0),
  }
}

/// How much larger `b`, a body of `id` at `step`, is than its body at the step's least size: room
/// a picture grows into as the panel grows (ui/spec.html, A layout for every size).
pub fn extra(id: crate::vis::VisId, step: usize, b: egui::Rect) -> egui::Vec2 {
  let least = id.info().steps[step.min(3)];
  let at = body(egui::Rect::from_min_size(egui::Pos2::ZERO, least), step.min(3));
  (b.size() - at.size()).max(egui::Vec2::ZERO)
}

/// The body of a visual's panel: under its head, over its foot.
pub fn body(rect: egui::Rect, step: usize) -> egui::Rect {
  let p = padding(step);
  let (mt, mf) = margins(step);
  egui::Rect::from_min_max(egui::pos2(rect.min.x + p[3], rect.min.y + p[0] + head(step) + mt), egui::pos2(rect.max.x - p[1], rect.max.y - p[2] - CAP_LINE - mf))
}

/// A visual: its body as its step draws it, and its foot: the generation its data are of at the
/// left, what fetching them costs at the right.
pub fn draw(pen: &mut Pen, d: &VisDraw) {
  draw_body(pen, d);
  draw_foot(pen, d);
}

/// A visual's body as its step draws it ([`draw`]): all of it but the foot, which says what
/// fetching its data took and changes with every fetch where the body may not.
pub fn draw_body(pen: &mut Pen, d: &VisDraw) {
  let b = body(d.rect, d.step);
  let Some(got) = &d.got else {
    pen.cap("waiting for the engine's first frame", b.min.x, b.min.y, super::theme::Ink::ink3());
    return;
  };
  match d.id {
    crate::vis::VisId::Word => rule::word(pen, b, d.step, got),
    crate::vis::VisId::GateRows => rule::gate_rows(pen, b, d.step, got),
    crate::vis::VisId::BitPlanes => rule::bit_planes(pen, b, d.step, got),
    crate::vis::VisId::Network => rule::network(pen, b, d.step, got),
    crate::vis::VisId::Gate => inview::gate(pen, b, d.step, got),
    crate::vis::VisId::WireShare => inview::share(pen, b, d.step, got),
    crate::vis::VisId::Paths => forms::paths(pen, b, d.step, got),
    crate::vis::VisId::TableLoads => forms::table(pen, b, d.step, got, d.also.as_ref()),
    crate::vis::VisId::Strips => eng::strips(pen, b, d.step, got),
    crate::vis::VisId::Tiles => eng::work(pen, b, d.step, got),
    crate::vis::VisId::Selection => sel::selection(pen, d.rect, b, d.step, got),
    crate::vis::VisId::Holder => race::holder(pen, b, d.step, got),
    crate::vis::VisId::Races => race::races(pen, b, d.step, got),
    crate::vis::VisId::Film => film::film(pen, b, d.step, got),
    crate::vis::VisId::RunLengths => lengths::lengths(pen, b, d.step, got),
    crate::vis::VisId::Events => events::events(pen, b, d.step, got),
    crate::vis::VisId::Lanes => lanes::lanes(pen, b, d.step, got),
    _ => {}
  }
}

/// A visual's foot ([`draw`]): the generation its data are of at the left, what fetching them
/// costs at the right; nothing while it waits for its first data.
pub fn draw_foot(pen: &mut Pen, d: &VisDraw) {
  let Some(got) = &d.got else { return };
  // (drawn as the main window's drawing has it: where that leaves room for it)
  if d.step == crate::vis::DRAWN && d.id.drawn().is_some_and(|dr| !dr.foot) {
    return;
  }
  let p = padding(d.step);
  let foot = d.rect.max.y - p[2] - CAP_LINE;
  // (Film's, the generation of the newest raster kept, as its drawing has it)
  let generation = match got.data.downcast_ref::<crate::app::vis_race::SesData>() {
    Some(s) if d.id == crate::vis::VisId::Film => s.film.newest().map_or(0, |f| f.generation),
    _ => got.generation,
  };
  let held = if d.frozen { " · held still" } else { "" };
  // (Run lengths', the timings taken: its data are of a copy, not of a generation of the run)
  let lanes = got.data.downcast_ref::<crate::app::vis_lanes::LanesData>();
  let gen = match got.data.downcast_ref::<crate::app::vis_race::SesData>() {
    Some(s) if d.id == crate::vis::VisId::RunLengths => format!("{}{held}", lengths::taken_words(s)),
    // (Lanes', the dispatch's generation as it plays, and how far it is)
    _ if lanes.is_some() => format!("{}{held}", lanes::gen_words(lanes.expect("Lanes' data"), lanes::shown_at(pen.now, lanes.expect("Lanes' data"), got))),
    _ => format!("generation {}{held}", crate::app::values::group(generation)),
  };
  if !pen.parts.is_empty() {
    pen.part(Part::Panel);
  }
  pen.cap(&gen, d.rect.min.x + p[3], foot, super::theme::Ink::ink2());
  // (the session's visuals read its status, so often a second)
  let cost = match got.data.downcast_ref::<crate::app::vis_race::SesData>() {
    Some(s) if d.id == crate::vis::VisId::Film => film::cost_words(s, d.step),
    Some(s) if d.id == crate::vis::VisId::RunLengths => lengths::cost_words(s, d.step),
    Some(_) => race::cost_words(d.step),
    None if lanes.is_some() => lanes::cost_words(d.step, lanes.is_some_and(|l| l.why.is_none())),
    None => cost_words(got, d.step),
  };
  // (where the long words do not fit beside the generation, their short part: as at the first step)
  let room = d.rect.width() - p[1] - p[3] - pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &gen) - 16.0;
  let mut w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &cost);
  let cost = match cost.rsplit_once(" · ") {
    Some((_, short)) if w > room => {
      w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, short);
      short.to_string()
    }
    _ => cost,
  };
  pen.cap(&cost, d.rect.max.x - p[1] - w, foot, super::theme::Ink::ink3());
}

/// What fetching a visual's data costs, as its foot says it: at the first step only the part after
/// the last ` · ` (ui/tools/mock_vis.py: the foot's short part). Data worked out beside the run say
/// how often they come, and what they took there besides.
pub fn cost_words(got: &Got, step: usize) -> String {
  // (in ms at every size: the words' face has no µ)
  let ms = |s: f64| {
    let ms = s * 1e3;
    if ms < 10.0 {
      format!("{ms:.3} ms")
    } else {
      format!("{ms:.0} ms")
    }
  };
  let t = ms(got.took);
  match (step, got.aside) {
    (0, _) => t,
    // (fetched with every frame the session publishes: at full speed a frame is many generations)
    (_, None) => format!("fetched every frame · {t}"),
    (_, Some(a)) => {
      let rate = got.every.filter(|e| *e > 0.0).map_or("fetched as they are ready".to_string(), |e| format!("{:.0} Hz", 1.0 / e));
      format!("{rate} · {t}, and {} beside the run", ms(a))
    }
  }
}
