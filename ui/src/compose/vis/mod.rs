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
pub mod compile;
pub mod events;
pub mod lanes;
pub mod lengths;
pub mod forms;
pub mod graph;
pub mod inview;
pub mod logs;
pub mod memo;
pub mod net;
pub mod paper;
pub mod pen;
pub mod plot;
pub mod price;
pub mod race;
pub mod rule;
pub mod sel;
pub mod trans;
pub mod universes;

use super::{chrome::FaceId, theme::Ink};
use crate::app::values::{beside, one};
use crate::app::visuals::{Got, VisDraw};
use crate::terms::Among;
use crate::vis_set;
pub use pen::{marks, of, Brush, Datum, Drawn, Light, NetReq, Pen, Plain};
use marks::{CellsAt, Lattice, Picks, Reading, Thing};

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
  /// the icons of other rules on the same sheet: of the visuals drawn as the paper printed them
  pub others: Vec<(String, Icons)>,
}

impl Pics {
  /// Where state `s`'s icon of `size` lies, in pixels: x, y.
  pub fn at(&self, size: u32, s: u8) -> Option<(u32, u32)> {
    self.icons().at(size, s)
  }
  /// The running rule's icons.
  pub fn icons(&self) -> Icons {
    Icons::of(self.w, self.h, &self.rows)
  }
}

/// Where a rule's icons lie on the visuals' sheet: the sheet's size, and each of Golly's sizes there is
/// with the row it starts at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Icons {
  pub w: u32,
  pub h: u32,
  rows: [(u32, u32); 3],
}

impl Icons {
  pub fn of(w: u32, h: u32, rows: &[(u32, u32)]) -> Icons {
    let mut of = [(0, 0); 3];
    of.iter_mut().zip(rows).for_each(|(a, b)| *a = *b);
    Icons { w, h, rows: of }
  }
  /// Where state `s`'s icon of `size` lies, in pixels: x, y.
  pub fn at(&self, size: u32, s: u8) -> Option<(u32, u32)> {
    self.rows.iter().find(|r| r.0 == size && size > 0).map(|&(z, y)| (s as u32 * z, y))
  }
  /// Whether the rule has any.
  pub fn any(&self) -> bool {
    self.rows[0].0 > 0
  }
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

/// The largest size a cell is drawn at that is no larger than `room` points: with icons, one of
/// Golly's sizes (7, 15, 31) or a whole multiple of one (14, 21, 28, 30, …), so that an icon is never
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

/// The colour a mark whose colour carries no meaning has, as the visual's settings choose it (the
/// options of `vis_set::GATES`): the warm one as shipped.
pub fn free_colour(k: i32) -> egui::Color32 {
  match k {
    1 => Ink::ink(),
    2 => Ink::cool(),
    3 => Ink::holo2(),
    _ => Ink::hot(),
  }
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

/// A line's runs, one after the other, and whether each is set in the numbers' face: its numbers are, but
/// a run of digits that touches letters, which is a name's.
fn runs(text: &str) -> Vec<(bool, &str)> {
  let chars: Vec<char> = text.chars().collect();
  let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain([text.len()]).collect();
  let joins = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '-'));
  let mut out = Vec::new();
  let mut i = 0;
  while i < chars.len() {
    let n = numeric(&chars, i);
    let start = i;
    while i < chars.len() && numeric(&chars, i) == n {
      i += 1;
    }
    let in_name = n && (joins(start.checked_sub(1).and_then(|k| chars.get(k))) || joins(chars.get(i)));
    out.push((n && !in_name, &text[bytes[start]..bytes[i]]));
  }
  out
}

/// A raised digit's size beside the others'.
pub(crate) const RAISED: f32 = 0.62;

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

impl<'a> Pen<'a> {
  /// [`Pen::wide`] for a visual whose right column holds its terms and where its data are read from
  /// alone: with the terms put away (`vis.settings`) the middle has its room.
  pub fn wide_terms(&mut self, b: egui::Rect, lw: f32, rw: f32, gap: f32) -> Wide {
    let out = if self.on(&vis_set::TERMS) { 0.0 } else { rw + gap };
    self.wide(egui::Rect::from_min_max(b.min, egui::pos2(b.max.x + out, b.max.y)), lw, rw, gap)
  }

  /// Where a visual's data are read from, under its terms and with them.
  pub fn read_from(&mut self, text: &str, x: f32, top: f32, w: f32) {
    if self.on(&vis_set::TERMS) {
      let y = top + self.h("Read from", x, top, w) + 8.0;
      self.para(text, x, y, w);
    }
  }

  /// A visual maximized in its three parts ([`Wide::of`]), kept for a test to see; its left column
  /// ends over the universe's corner, where that stands at its foot ([`corner`]).
  pub fn wide(&mut self, b: egui::Rect, lw: f32, rw: f32, gap: f32) -> Wide {
    let mut w = Wide::of(b, lw, rw, gap);
    if let Some(y) = self.column_ends {
      w.left.max.y = w.left.max.y.min(y);
    }
    self.wide = Some(w);
    w
  }

  /// Where a visual that has no three parts to lay out, because there is nothing of its own to draw,
  /// says why, and where it draws what it can: both the whole of its body `b`; where the universe's
  /// corner has the foot of the left column, that column, over the corner, and all that is beside it.
  pub fn reason_places(&self, b: egui::Rect) -> (egui::Rect, egui::Rect) {
    match self.corner_ends {
      Some(end) => (egui::Rect::from_min_max(b.min, egui::pos2(end, b.max.y)), egui::Rect::from_min_max(egui::pos2(end + 36.0, b.min.y), b.max)),
      None => (b, b),
    }
  }

  /// The cells of a map `w` × `h` in `room`, at the largest scale that fits (whole pixels a cell
  /// where that is a pixel or more, else averaged down), centred; a map much wider than the room
  /// is cut into strips of equal width laid one under the other, a strip's height apart from the
  /// next by a sixth of it (four points at the least), where that lets it be drawn larger. `first`: the
  /// first of the cells.
  pub fn map_cells_folded(&mut self, cells: &[u8], w: usize, h: usize, first: (i64, i64), room: egui::Rect) {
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
      self.cell_marks(&strip, (c1 - c0, h), (first.0 + c0 as i64, first.1), r.min.x, r.min.y, s, &|_| None, |ink| ink.map_cells(&strip, c1 - c0, h, r));
    }
  }

  /// The largest size a cell is drawn at that is no larger than `room` points ([`cell_px`]).
  pub fn cell_px(&self, room: f32) -> u32 {
    cell_px(room, self.has_icons())
  }

  /// `text` with its numbers cut to as many of their last digits as let it fit `w` points ([`tail`]).
  pub fn cut_to(&self, face: FaceId, text: &str, w: f32) -> String {
    let fits = |t: &str| self.width(face, t, 0.0) <= w;
    if fits(text) {
      return text.to_string();
    }
    (1..=18).rev().map(|keep| tail(text, keep)).find(|t| fits(t)).unwrap_or_else(|| tail(text, 1))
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
    let mut at = x;
    for (number, part) in runs(&one(text)) {
      at += self.run(if number { nums } else { words }, part, at, base, color, light, 0.0);
    }
    at - x
  }

  /// The width of [`Pen::line`]'s text.
  pub fn line_width(&self, words: FaceId, nums: FaceId, text: &str) -> f32 {
    self.runs_width(words, nums, &one(text))
  }

  /// The width of `text` as it stands, set as a line is.
  fn runs_width(&self, words: FaceId, nums: FaceId, text: &str) -> f32 {
    runs(text).into_iter().map(|(number, part)| self.width(if number { nums } else { words }, part, 0.0)).sum()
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
    self.run(FaceId::VisCap, &one(text).to_uppercase(), x, base, rgba(color), 1.0, CAP * 0.06)
  }

  /// How wide [`Pen::tag`] draws.
  pub fn tag_width(&self, text: &str) -> f32 {
    self.width(FaceId::VisCap, &one(text).to_uppercase(), CAP * 0.06)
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
    self.plain(Plain::Rule, |ink| ink.fill(x, top + CAP_LINE + 4.0, w, ink.hair(), c, 1.0));
    H
  }

  /// A row of a list of names and numbers (`.v-kv`): the name in the body's face at the left, the
  /// number at the right of `w` in the numbers' face at 15 with its unit after it, on one baseline;
  /// its height, the number's line. A value that leaves its name no room (a cell far away) is on
  /// lines of its own under it.
  pub fn kv(&mut self, name: &str, value: &str, unit: Option<&str>, x: f32, top: f32, w: f32) -> f32 {
    let base = self.baseline(FaceId::VisLabelNum, top, KV_LINE);
    let name_top = base - (self.baseline(FaceId::VisBody, 0.0, BODY_LINE));
    let uw = unit.map_or(0.0, |u| 4.0 + self.width(FaceId::VisCap, u, 0.0));
    let vw = self.width(FaceId::VisLabelNum, value, 0.0);
    if self.line_width(FaceId::VisBody, FaceId::VisBodyNum, name) + 8.0 + vw + uw > w {
      return self.kv_long(name, value, unit, x, name_top, w) - top;
    }
    self.line(FaceId::VisBody, FaceId::VisBodyNum, name, x, name_top, BODY_LINE, rgba(Ink::ink2()), 1.0);
    let vx = x + w - uw - vw;
    self.num(FaceId::VisLabelNum, value, vx, top, KV_LINE, rgba(Ink::ink()), 1.0);
    if let Some(u) = unit {
      let ub = base - self.baseline(FaceId::VisCap, 0.0, CAP_LINE);
      self.line(FaceId::VisCap, FaceId::VisCapNum, u, x + w - uw + 4.0, ub, CAP_LINE, rgba(Ink::ink3()), 1.0);
    }
    KV_LINE
  }

  /// A name with its value under it, right-aligned on as many lines as it takes, broken after its
  /// spaces and its dashes: where they end.
  fn kv_long(&mut self, name: &str, value: &str, unit: Option<&str>, x: f32, top: f32, w: f32) -> f32 {
    let mut y = top;
    for l in self.wrap(FaceId::VisBody, FaceId::VisBodyNum, name, w) {
      self.line(FaceId::VisBody, FaceId::VisBodyNum, &l, x, y, BODY_LINE, rgba(Ink::ink2()), 1.0);
      y += BODY_LINE;
    }
    let uw = unit.map_or(0.0, |u| 4.0 + self.width(FaceId::VisCap, u, 0.0));
    let mut lines: Vec<String> = Vec::new();
    // (a number longer than the list is wide goes on at one of its commas)
    let whole = |p: &&Self, t: &str| p.width(FaceId::VisLabelNum, t.trim_end(), 0.0) <= w - uw;
    let pieces = value.split_inclusive([' ', '–']).flat_map(|t| if whole(&&*self, t) { vec![t] } else { t.split_inclusive(',').collect() });
    for piece in pieces.collect::<Vec<_>>() {
      match lines.last_mut() {
        Some(l) if self.width(FaceId::VisLabelNum, format!("{l}{piece}").trim_end(), 0.0) <= w - uw => l.push_str(piece),
        _ => lines.push(piece.to_string()),
      }
    }
    for l in &lines {
      let l = l.trim_end();
      let vw = self.width(FaceId::VisLabelNum, l, 0.0);
      self.num(FaceId::VisLabelNum, l, x + w - uw - vw, y, KV_LINE, rgba(Ink::ink()), 1.0);
      y += KV_LINE;
    }
    if let Some(u) = unit {
      let ub = self.baseline(FaceId::VisLabelNum, y - KV_LINE, KV_LINE) - self.baseline(FaceId::VisCap, 0.0, CAP_LINE);
      self.line(FaceId::VisCap, FaceId::VisCapNum, u, x + w - uw + 4.0, ub, CAP_LINE, rgba(Ink::ink3()), 1.0);
    }
    y
  }

  /// A list of names and numbers laid out as the drawings' grid (`.v-kv`): the numbers in a
  /// column as wide as the widest of them, the names left of it fourteen apart, wrapped at their
  /// words where they are wider, each row on its number's baseline and five under the last; a
  /// heading (`.v-h`) where a row is one, ten more above it where it is not the first. A value that
  /// would leave the names less than [`KV_NAME`] is no part of the column: where its own name does
  /// not fit beside it, it is under it. Its height.
  pub fn kv_list(&mut self, rows: &[KvRow], x: f32, top: f32, w: f32) -> f32 {
    let rows: Vec<KvRow> = rows
      .iter()
      .map(|r| match r {
        KvRow::Row(name, v, unit) => KvRow::Row(name, one(v).into_owned(), *unit),
        KvRow::Swatch(name, v, c) => KvRow::Swatch(name, one(v).into_owned(), *c),
        KvRow::Head(t) => KvRow::Head(t),
      })
      .collect();
    let unit_w = |p: &Self, u: Option<&str>| u.map_or(0.0, |u| 4.0 + p.width(FaceId::VisCap, u, 0.0));
    let widest = w - 14.0 - KV_NAME.min(0.42 * w);
    let col = rows
      .iter()
      .filter_map(|r| match r {
        KvRow::Row(_, v, u) => Some(self.width(FaceId::VisLabelNum, v, 0.0) + unit_w(self, *u)).filter(|&v| v <= widest),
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
          self.plain(Plain::Beside, |ink| ink.fill(vx - SWATCH_GAP - SWATCH, vt + (KV_LINE - SWATCH) / 2.0, SWATCH, SWATCH, rgba(*c), 1.0));
          self.num(FaceId::VisLabelNum, value, vx, vt, KV_LINE, rgba(Ink::ink()), 1.0);
          y = (nt + lines.len().max(1) as f32 * BODY_LINE).max(vt + KV_LINE);
        }
        KvRow::Row(name, value, unit) => {
          let (nt, vt) = (y + base - bn, y + base - bv);
          let uw = unit_w(self, *unit);
          let vw = self.width(FaceId::VisLabelNum, value, 0.0);
          let mut room = room;
          if vw + uw > widest {
            if self.line_width(FaceId::VisBody, FaceId::VisBodyNum, name) + 8.0 + vw + uw > w {
              y = self.kv_long(name, value, *unit, x, nt, w);
              continue;
            }
            room = w;
          }
          let lines = self.wrap(FaceId::VisBody, FaceId::VisBodyNum, name, room);
          for (i, l) in lines.iter().enumerate() {
            self.line(FaceId::VisBody, FaceId::VisBodyNum, l, x, nt + i as f32 * BODY_LINE, BODY_LINE, rgba(Ink::ink2()), 1.0);
          }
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
    let text = &*one(text);
    let mut lines: Vec<String> = Vec::new();
    // a line break (`<br>`) starts a line whatever room is left on the last
    for para in text.split('\n') {
      let mut cur: Option<(String, f32)> = None;
      for word in para.split(' ') {
        // (what a word adds to its line: itself after the line's last letter and a space, whose
        // kerning is with those two)
        let more = cur.as_ref().map(|(l, at)| {
          let last = l.chars().next_back().map(String::from).unwrap_or_default();
          let more = at + self.runs_width(words, nums, &format!("{last} {word}")) - self.runs_width(words, nums, &last);
          // (at the very edge, the line as it will be drawn: the two sums differ in their last figures)
          if (more - w).abs() < 0.01 { self.runs_width(words, nums, &format!("{l} {word}")) } else { more }
        });
        match (cur.as_mut(), more) {
          (Some((l, at)), Some(more)) if more <= w => {
            l.push(' ');
            l.push_str(word);
            *at = more;
          }
          _ => {
            lines.extend(cur.take().map(|c| c.0));
            cur = Some((word.to_string(), self.runs_width(words, nums, word)));
          }
        }
      }
      lines.extend(cur.map(|c| c.0));
    }
    lines
  }

  /// Terms defined where they are used (`.v-terms`): each its name (600 at 15, the ink) and its
  /// definition two under it (the body at 12 on lines of 15.6, the second ink), nine apart; their
  /// height.
  pub fn terms(&mut self, list: &[(&str, &str)], x: f32, top: f32, w: f32) -> f32 {
    if !self.on(&vis_set::TERMS) {
      return 0.0;
    }
    let mut y = top;
    let was = std::mem::replace(&mut self.defining, true);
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
    self.defining = was;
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
    // (a path wider than a line may break after any of its folders: the pieces after the first follow the
    // one before them with no space)
    let mut parts: Vec<(Vec<(String, bool)>, bool)> = Vec::new();
    for wd in words {
      if wide(self, &wd) <= w || !wd.iter().any(|r| r.1 && r.0.contains('/')) {
        parts.push((wd, false));
        continue;
      }
      let pieces = wd.into_iter().flat_map(|(t, code)| if code { t.split_inclusive('/').map(|p| (p.to_string(), true)).collect::<Vec<_>>() } else { vec![(t, false)] });
      parts.extend(pieces.enumerate().map(|(k, p)| (vec![p], k > 0)));
    }
    let mut lines: Vec<Vec<(Vec<(String, bool)>, bool)>> = vec![Vec::new()];
    let mut at = 0.0;
    for (wd, joined) in parts {
      let ww = wide(self, &wd);
      let line = lines.last_mut().expect("a line");
      let gap = if line.is_empty() || joined { 0.0 } else { space };
      if !line.is_empty() && at + gap + ww > w {
        lines.push(vec![(wd, joined)]);
        at = ww;
      } else {
        at += gap + ww;
        line.push((wd, joined));
      }
    }
    for (k, line) in lines.iter().enumerate() {
      let ly = top + k as f32 * BODY_LINE;
      let base = self.baseline(FaceId::VisBody, ly, BODY_LINE);
      let mut cx = x;
      for (i, (wd, joined)) in line.iter().enumerate() {
        if i > 0 && !joined {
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
  /// a round mark, hollow: a point of a chart that moves
  Circle,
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
  /// a line of 12 from `top`; the width. None where the visual's settings put them away.
  pub fn keys(&mut self, items: &[(egui::Color32, &str, Swatch)], x: f32, top: f32) -> f32 {
    if !self.on(&vis_set::KEYS) {
      return 0.0;
    }
    let mut at = x;
    for (k, (c, t, kind)) in items.iter().enumerate() {
      if k > 0 {
        at += 14.0;
      }
      let mid = top + CAP_LINE / 2.0;
      self.plain(Plain::Key, |ink| match kind {
        Swatch::Square => ink.fill(at, mid - 5.0, 10.0, 10.0, rgba(*c), 1.0),
        Swatch::Line => ink.fill(at, mid - 1.0, 10.0, 2.0, rgba(*c), 1.0),
        Swatch::Ring => ink.frame(at, mid - 5.0, 10.0, 10.0, rgba(*c), 1.0),
        Swatch::Dot => ink.fill(at + 1.5, mid - 3.5, 7.0, 7.0, rgba(*c), 1.0),
        Swatch::Circle => ink.ring(at + 5.0, mid, 4.0, 1.4, rgba(*c), 1.0),
        Swatch::States => {
          for s in 1..=5usize {
            let p = ink.palette.get(s).copied().unwrap_or([255; 4]);
            ink.fill(at + (s - 1) as f32 * 2.0, mid - 1.0, 2.0, 2.0, [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0], 1.0);
          }
        }
      });
      let sw = if *kind == Swatch::Dot { 7.0 } else { 10.0 };
      at += sw + 6.0;
      at += self.key_text(t, at, top, Ink::ink2());
    }
    at - x
  }

  /// The width of [`Pen::keys`].
  pub fn keys_width(&self, items: &[(egui::Color32, &str, Swatch)]) -> f32 {
    if !self.on(&vis_set::KEYS) {
      return 0.0;
    }
    items.iter().enumerate().map(|(k, (_, t, kind))| if k > 0 { 14.0 } else { 0.0 } + if *kind == Swatch::Dot { 7.0 } else { 10.0 } + 6.0 + self.key_text_width(t)).sum()
  }

  /// The keys as rows within `w`, each as many of them as fit.
  fn keys_laid<'k, 'n>(&self, items: &'k [(egui::Color32, &'n str, Swatch)], w: f32) -> Vec<&'k [(egui::Color32, &'n str, Swatch)]> {
    let (mut rows, mut from) = (Vec::new(), 0);
    for to in 1..=items.len() {
      if to == items.len() || self.keys_width(&items[from..=to]) > w {
        rows.push(&items[from..to]);
        from = to;
      }
    }
    rows
  }
  /// How many rows [`Pen::keys_in`] takes.
  pub fn keys_rows(&self, items: &[(egui::Color32, &str, Swatch)], w: f32) -> usize {
    if self.on(&vis_set::KEYS) { self.keys_laid(items, w).len() } else { 0 }
  }
  /// [`Pen::keys`] in as many rows as `w` makes of them, four between two; their height.
  pub fn keys_in(&mut self, items: &[(egui::Color32, &str, Swatch)], x: f32, top: f32, w: f32) -> f32 {
    let rows = if self.on(&vis_set::KEYS) { self.keys_laid(items, w) } else { Vec::new() };
    for (k, row) in rows.iter().enumerate() {
      self.keys(row, x, top + k as f32 * (CAP_LINE + 4.0));
    }
    rows.len() as f32 * (CAP_LINE + 4.0)
  }

  /// A key's words, beside its swatch: a caption; the width.
  pub fn key_text(&mut self, text: &str, x: f32, top: f32, color: egui::Color32) -> f32 {
    self.cap(text, x, top, color)
  }

  /// The width of [`Pen::key_text`].
  pub fn key_text_width(&self, text: &str) -> f32 {
    self.line_width(FaceId::VisCap, FaceId::VisCapNum, text)
  }

  /// How wide a reading draws ([`Pen::read`]).
  pub fn read_width(&self, number: &str, words: &str, words_w: f32) -> f32 {
    let nw = self.width(FaceId::VisRead, number, 0.0);
    let lines = self.wrap(FaceId::VisCap, FaceId::VisCapNum, &beside(number, words), words_w);
    nw + 10.0 + lines.iter().map(|l| self.line_width(FaceId::VisCap, FaceId::VisCapNum, l)).fold(0.0, f32::max)
  }

  /// The one reading of a small panel (`V.read`): its number in the numbers' face at 34 and its
  /// words beside it, ten apart, both standing on `bottom`; the words wrap within `words_w`. Returns
  /// the width.
  pub fn read(&mut self, number: &str, words: &str, x: f32, bottom: f32, words_w: f32) -> f32 {
    let nw = self.width(FaceId::VisRead, number, 0.0);
    self.big(number, words, x, bottom - 34.0);
    let lines = self.wrap(FaceId::VisCap, FaceId::VisCapNum, &beside(number, words), words_w);
    let lh = 12.5;
    let wx = x + nw + 10.0;
    let top = bottom - 3.0 - lines.len() as f32 * lh;
    for (k, l) in lines.iter().enumerate() {
      self.line(FaceId::VisCap, FaceId::VisCapNum, l, wx, top + k as f32 * lh, lh, rgba(Ink::ink2()), 1.0);
    }
    nw + 10.0 + lines.iter().map(|l| self.line_width(FaceId::VisCap, FaceId::VisCapNum, l)).fold(0.0, f32::max)
  }

  /// The one reading of a small panel in its body `b` ([`Pen::read`]), its words wrapped in what the
  /// number leaves of the width.
  pub fn read_in(&mut self, number: &str, words: &str, b: egui::Rect) -> f32 {
    let room = b.width() - self.width(FaceId::VisRead, number, 0.0) - 10.0;
    self.read(number, words, b.min.x, b.min.y + 34.0, room.max(40.0))
  }

  /// The reading at the head of a body `b` that goes on under it ([`Pen::read`]), its words wrapped in
  /// what the number leaves of the width: how high it is, 34 or what its words need.
  pub fn read_top(&mut self, number: &str, words: &str, b: egui::Rect) -> f32 {
    let room = (b.width() - self.width(FaceId::VisRead, number, 0.0) - 10.0).max(40.0);
    let lines = self.wrap(FaceId::VisCap, FaceId::VisCapNum, &beside(number, words), room).len();
    let h = (lines as f32 * 12.5 + 3.0).max(34.0);
    self.read(number, words, b.min.x, b.min.y + h, room);
    h
  }

  /// Whether a reading's number and its words, a line each of theirs, fit `w` points.
  pub fn fits_beside(&self, number: &str, words: &str, w: f32) -> bool {
    let room = w - self.width(FaceId::VisRead, number, 0.0) - 10.0;
    beside(number, words).lines().all(|l| self.line_width(FaceId::VisCap, FaceId::VisCapNum, l) <= room)
  }

  /// How many bars three apart stand beside a reading of a body `w` wide, `most` points of them at the
  /// most: none where its number and its words leave them less than eight.
  pub fn bars_beside(&self, number: &str, words: &str, words_w: f32, w: f32, most: f32) -> usize {
    let n = (most.min(w - self.read_width(number, words, words_w) - 14.0) / 3.0).floor();
    if n < 8.0 {
      0
    } else {
      n as usize
    }
  }

  /// A reading's number, 34 high from `top`: a mark as the others are, which reads its words, those
  /// after a line's end as what it is measured against.
  pub fn big(&mut self, number: &str, words: &str, x: f32, top: f32) -> f32 {
    let w = self.width(FaceId::VisRead, number, 0.0);
    let read = || {
      let words = beside(number, words);
      let (name, against) = words.split_once('\n').map_or((&*words, None), |(a, b)| (a, Some(b)));
      Reading { value: number.to_string(), name: name.to_string(), against: against.map(|a| a.replace('\n', " · ")), term: false }
    };
    self.mark(egui::Rect::from_min_size(egui::pos2(x, top), egui::vec2(w, 34.0)), read, |ink| ink.num(FaceId::VisRead, number, x, top, 34.0, rgba(Ink::ink()), 1.0))
  }

  /// Bars, one a value (`V.meter`): `bw` points a bar with a point between, `h` high at `max`,
  /// from the left or ending at the right of `w`; the last bar in the glow's colour and lit as
  /// `last` says (0 not, 0.5 lit, 1 the peak), the others in the second holo at 0.8. Each is read
  /// over the whole height of its column (`read`, by the value's place among `vals`).
  #[allow(clippy::too_many_arguments)]
  pub fn meter(&mut self, vals: &[f64], max: f64, x: f32, y: f32, w: f32, h: f32, bw: f32, last: f32, left: bool, read: &dyn Fn(usize) -> Reading) {
    let n = (w / bw).floor() as usize;
    let high = |v: f64| ((v / max.max(1e-12) * h as f64).round() as f32).max(1.0);
    let first = if left { 0 } else { n.saturating_sub(vals.len()) };
    let l = Lattice::new(x + first as f32 * bw, y, bw, h, vals.len(), 1);
    let bar = |i: usize, _: usize| egui::Rect::from_min_size(egui::pos2(l.x + i as f32 * bw, y + h - high(vals[i])), egui::vec2(bw - 1.0, high(vals[i])));
    self.marks_framed(l, &bar, &|_, _| None, &|i, _| Some(read(i)), |ink| {
      for (i, &v) in vals.iter().enumerate() {
        let hh = high(v);
        let k = if left { i } else { (n + i).saturating_sub(vals.len()) };
        let bx = x + k as f32 * bw;
        if i + 1 == vals.len() {
          let l = ink.light.at(last);
          ink.fill(bx, y + h - hh, bw - 1.0, hh, rgba(Ink::glow()), l);
        } else {
          let mut c = rgba(Ink::holo2());
          c[3] *= 0.8;
          ink.fill(bx, y + h - hh, bw - 1.0, hh, c, 1.0);
        }
      }
    });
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
  /// a place among the cells or in the run, whose last digits tell it from those beside it: cut to
  /// them where the table has no room for the whole of it ([`tail`])
  pub place: bool,
}

impl Td {
  pub fn new(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: false, color: Ink::ink(), bits: None, full: false, state: None, swatch: None, place: false }
  }
  pub fn dim(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: false, color: Ink::ink3(), bits: None, full: false, state: None, swatch: None, place: false }
  }
  pub fn mono(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: true, color: Ink::holo2(), bits: None, full: false, state: None, swatch: None, place: false }
  }
  pub fn bits(v: u32) -> Td {
    Td { text: String::new(), mono: false, color: Ink::ink(), bits: Some(v), full: false, state: None, swatch: None, place: false }
  }
  /// A cell of a table of numbers: its numbers at the words' size.
  pub fn num(text: impl Into<String>) -> Td {
    Td { text: text.into(), mono: false, color: Ink::ink(), bits: None, full: true, state: None, swatch: None, place: false }
  }
  /// A coordinate or a generation, in a table of numbers.
  pub fn place(text: impl Into<String>) -> Td {
    Td { place: true, ..Td::num(text) }
  }
  /// Words after a swatch of their colour (an engine's).
  pub fn swatch(text: impl Into<String>, c: egui::Color32) -> Td {
    Td { swatch: Some(c), ..Td::new(text) }
  }
  /// A state as its chip: its icon, its number.
  pub fn state(s: u8) -> Td {
    Td { text: s.to_string(), mono: false, color: Ink::ink(), bits: None, full: true, state: Some(s), swatch: None, place: false }
  }
}

/// A chip's icon's side, and the room between it and its number (eng.js `chip`: 15; `.v-key`: 6).
const CHIP: f32 = 15.0;
const CHIP_GAP: f32 = 6.0;
/// A swatch's side, and the room after it (eng.js `sw8`: 8, its margin 6).
pub const SWATCH: f32 = 8.0;
pub const SWATCH_GAP: f32 = 6.0;

/// The numbers in `text` of more than `keep` digits cut to their last ones, after an ellipsis: what
/// tells cells beside each other apart, where they lie so far away that a table has no room for the
/// whole of it.
pub fn tail(text: &str, keep: usize) -> String {
  let mut out = String::new();
  let mut rest = text;
  while !rest.is_empty() {
    let is = |c: char| c.is_ascii_digit() || c == ',';
    let to = rest.find(|c| !is(c)).unwrap_or(rest.len());
    // (a comma at its end parts it from the next number)
    let num = rest[..to].trim_end_matches(',');
    let digits = num.chars().filter(|c| c.is_ascii_digit()).count();
    if digits > keep {
      let mut left = digits - keep;
      out.push('…');
      out.extend(num.chars().skip_while(|c| {
        let skip = left > 0 || *c == ',';
        left -= (left > 0 && c.is_ascii_digit()) as usize;
        skip
      }));
    } else {
      out.push_str(num);
    }
    rest = &rest[num.len()..];
    let from = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
    out.push_str(&rest[..from]);
    rest = &rest[from..];
  }
  out
}

/// How many rows a table that starts at `top` has over `bottom`, with its heads and `foot` points
/// under it: one at the least.
pub fn table_rows(top: f32, bottom: f32, foot: f32) -> usize {
  ((bottom - top - CAP_LINE - 5.0 - foot) / (TD_LINE + 4.0)).floor().max(1.0) as usize
}

impl<'a> Pen<'a> {
  /// How wide a cell of a table is.
  fn cell_w(&self, t: &Td) -> f32 {
    if t.bits.is_some() {
      96.0
    } else if t.state.is_some() {
      CHIP + 1.0 + CHIP_GAP + self.width(FaceId::VisTdNum, &t.text, 0.0)
    } else if t.mono {
      self.width(FaceId::VisMono, &t.text, 0.0)
    } else {
      t.swatch.map_or(0.0, |_| SWATCH + SWATCH_GAP) + self.line_width(FaceId::VisBody, if t.full { FaceId::VisTdNum } else { FaceId::VisBodyNum }, &t.text)
    }
  }

  /// How wide a table's columns are at the least: its heads', its cells', and twelve between them.
  fn table_columns(&self, head: &[&str], rows: &[Vec<Td>]) -> Vec<f32> {
    let mut cw: Vec<f32> = head.iter().map(|h| self.width(FaceId::VisCap, &h.to_uppercase(), CAP * 0.06)).collect();
    for r in rows {
      for (k, t) in r.iter().enumerate().take(head.len()) {
        cw[k] = cw[k].max(self.cell_w(t));
      }
    }
    for c in cw.iter_mut().skip(1) {
      *c += 12.0;
    }
    cw
  }

  /// How wide a table is at the least.
  pub fn table_width(&self, head: &[&str], rows: &[Vec<Td>]) -> f32 {
    self.table_columns(head, rows).iter().sum()
  }

  /// The frame of the thing picked, where a drawing has it: a line of a pixel in the warm colour just
  /// outside it, lit.
  pub fn picked_frame(&mut self, r: egui::Rect) {
    let lit = self.light.at(0.5);
    let r = r.expand(1.0 / self.ppp);
    self.plain(Plain::Over, |ink| ink.frame(r.min.x, r.min.y, r.width(), r.height(), rgba(Ink::hot()), lit));
  }

  /// A table of numbers (`table.v-t`) at `(x, top)`, `w` wide: its heads as tags, right-aligned but
  /// the first, five over the rows; a row a point of data, on lines of 13.8 with two above and below;
  /// twelve between columns, the room past its content shared among its columns by their widths, as a
  /// browser lays out a table that is stretched. `on`: the rows of now (`tr.is-on`: the chrome at the
  /// third strength behind them). A row reads whole, with the thing it stands for, which is framed
  /// where it is picked. Its height.
  /// A table too wide for `w` (cells far away, a long run) has its places cut to their last digits
  /// ([`Td::place`]), all alike.
  pub fn table(&mut self, head: &[&str], rows: &[Vec<Td>], on: &[usize], (x, top, w): (f32, f32, f32), thing: &dyn Fn(usize) -> Option<Thing>, read: &dyn Fn(usize) -> Reading) -> f32 {
    let l = Lattice::new(x, top + CAP_LINE + 5.0, w, TD_LINE + 4.0, 1, rows.len());
    let h = self.marks(l, &|_, r| thing(r), &|_, r| Some(read(r)), |ink| ink.table_rows(head, rows, on, x, top, w));
    if let Some(r) = (0..rows.len()).find(|&r| thing(r).is_some_and(|t| self.picks.has(t))) {
      self.picked_frame(l.rect(0, r));
    }
    h
  }

  /// A table's heads and its rows, for [`Pen::table`].
  fn table_rows(&mut self, head: &[&str], rows: &[Vec<Td>], on: &[usize], x: f32, top: f32, w: f32) -> f32 {
    let n = head.len();
    let widths = |pen: &Pen, rows: &[Vec<Td>]| pen.table_columns(head, rows);
    let mut cw = widths(self, rows);
    let mut cut: Vec<Vec<Td>> = Vec::new();
    let places = rows.iter().flatten().any(|t| t.place);
    for keep in (3..=15).rev() {
      if !places || cw.iter().sum::<f32>() <= w {
        break;
      }
      cut = rows.iter().map(|r| r.iter().map(|t| if t.place { Td { text: tail(&t.text, keep), ..t.clone() } } else { t.clone() }).collect()).collect();
      cw = widths(self, &cut);
    }
    let rows = if cut.is_empty() { rows } else { &cut };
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
      if on.contains(&ri) {
        let mut c = rgba(Ink::chrome());
        c[3] *= super::theme::strength("--k-s3");
        let right = cx[n - 1] + cw[n - 1];
        self.plain(Plain::Ground, |ink| ink.fill(x, y, right - x, TD_LINE + 4.0, c, 1.0));
      }
      for (k, t) in r.iter().enumerate().take(n) {
        let tw = self.cell_w(t);
        let tx = if k == 0 { cx[0] } else { cx[k] + cw[k] - tw };
        if let Some(v) = t.bits {
          // a row of 32 bits three apart (`bitsCanvas(1, 3, 0)`, a canvas three high): a block,
          // so at its cell's left after the padding, in the middle of the row
          let (bx, by) = (cx[k] + if k > 0 { 12.0 } else { 0.0 }, y + 2.0 + (TD_LINE - 3.0) / 2.0);
          self.plain(Plain::Beside, |ink| {
            for i in 0..32 {
              let c = if v >> i & 1 == 1 { rgba(Ink::ink()) } else { [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.22] };
              ink.fill(bx + i as f32 * 3.0, by, 2.0, 2.0, c, 1.0);
            }
          });
        } else if let Some(s) = t.state {
          // the state's icon on black in a line of the grid's colour, centred on the row; its
          // number six after it
          let (ix, iy) = (tx + 1.0, y + 2.0 + (TD_LINE - CHIP) / 2.0);
          self.plain(Plain::Beside, |ink| {
            ink.fill(ix - 1.0, iy - 1.0, CHIP + 2.0, CHIP + 2.0, rgba(rule::GRID), 1.0);
            ink.ground(ix, iy, CHIP, CHIP);
            ink.icon(CHIP as u32, s, ix, iy, 1.0, 1.0);
          });
          self.line(FaceId::VisBody, FaceId::VisTdNum, &t.text, ix + CHIP + CHIP_GAP, y + 2.0, TD_LINE, rgba(t.color), 1.0);
        } else if t.mono {
          // a word in the mono face, on its own line of 14 centred on the row's
          let top = y + 2.0 + (TD_LINE - 14.0) / 2.0;
          self.num(FaceId::VisMono, &t.text, tx, top, 14.0, rgba(t.color), 1.0);
        } else {
          let mut tx = tx;
          if let Some(c) = t.swatch {
            self.plain(Plain::Beside, |ink| ink.fill(tx, y + 2.0 + (TD_LINE - SWATCH) / 2.0, SWATCH, SWATCH, rgba(c), 1.0));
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
/// The least room a list's values leave its names ([`Pen::kv_list`]), in a column of 300: a value of
/// more than about 24 characters is on a line of its own.
const KV_NAME: f32 = 110.0;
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

/// Where the row of small buttons in a visual's head ends: its right end and its top.
pub fn head_right(p: &crate::layout::PanelBox) -> egui::Pos2 {
  if p.vis_above() > 0.0 {
    return egui::pos2(p.rect.max.x, p.rect.min.y - p.vis_above());
  }
  // the circuit's stand beside its head, as drawn: over its middle are the gates' names, at its right
  // the word
  if p.id == crate::layout::PanelId::Vis(crate::vis::VisId::Network) && p.vis_step() == crate::vis::DRAWN {
    use crate::layout::{CTL, CTL_GAP};
    return p.rect.min + egui::vec2(rule::CIRCUIT_BUTTONS + 5.0 * CTL + 4.0 * CTL_GAP, rule::CIRCUIT_HEAD.y);
  }
  let pad = padding(p.vis_step());
  egui::pos2(p.rect.max.x - pad[1], p.rect.min.y + pad[0])
}

/// The squares in a visual's head, eight left of its five buttons' room: its padlock's
/// (`vis.lock`), and the snowflake's while it is held still (`vis.freeze`), which stands left of
/// the padlock's where the visual has one and in its place where it has none, so that neither moves
/// the other. In a window of its own a panel has no buttons: they are at the head's right end.
pub fn head_marks(p: &crate::layout::PanelBox) -> [egui::Rect; 2] {
  use crate::layout::{CTL, CTL_GAP};
  let end = head_right(p);
  let right = if p.shown == crate::layout::Shown::Undocked { end.x } else { end.x - (5.0 * CTL + 4.0 * CTL_GAP) - 8.0 };
  let at = |right: f32| egui::Rect::from_min_size(egui::pos2(right - CTL, end.y), egui::vec2(CTL, CTL));
  let locks = matches!(p.id, crate::layout::PanelId::Vis(v) if v.locks());
  [at(right), at(if locks { right - CTL - CTL_GAP } else { right })]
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

/// The gap between the universe's corner and what of the visual is over it, and beside it
/// ([`corner`]).
const CORNER_OVER: f32 = 16.0;
const CORNER_BESIDE: f32 = 24.0;
/// The least the universe is shown at in the corner, and the least of a column of its own.
const CORNER_LEAST: f32 = 100.0;
const CORNER_COLUMN: f32 = 160.0;
/// The corner's heading and the gap under it, as every heading of a column has it.
const CORNER_HEAD: f32 = H + 8.0;

/// How wide a visual's left column is at the last step ([`Wide`]), and how high the numbers in it
/// need it to be, whatever the rule and however far the run and its cells have gone: a column that
/// ends in a list as long as there is room for is taken with some rows of the list
/// (`tests/vis_middle.rs` holds each visual to its own). None needs more than leaves the least
/// window the last step is drawn in a corner.
fn left_column(id: crate::vis::VisId) -> (f32, f32) {
  use crate::vis::VisId as V;
  let numbers = match id {
    V::GateRows => return (260.0, 330.0),
    V::Paths | V::Film => 360.0,
    V::Word => 400.0,
    V::BitPlanes | V::WireShare => 420.0,
    V::Gate => 460.0,
    V::Holder | V::Races => 480.0,
    V::Strips | V::Selection | V::Tiles | V::Events => 540.0,
    V::Network => 585.0,
    _ => 550.0,
  };
  (300.0, numbers)
}

/// Where the universe is, and what is left to the visual, where `id` has the middle of the window
/// (`vis.middle`), `rect` what it has maximized, at `ppp` pixels a point.
///
/// At the last step a visual's left column holds its numbers, and there is room under them: the
/// universe has the foot of that column, as wide as it and at most as high as it is wide, and the
/// visual is laid out as it is maximized. Where the window is too low for that, or too small for
/// the last step, the universe has a column of its own at the left, and the visual is laid out in
/// what is left at the step that fits it: the column as wide as leaves it that step. `most`: the step
/// its settings hold it at, 3 where they do not.
pub fn corner(id: crate::vis::VisId, rect: egui::Rect, ppp: f32, most: usize) -> crate::layout::Corner {
  use egui::{pos2, vec2, Rect};
  let panel = crate::layout::PanelId::Vis(id);
  // the cells a pixel in from the column's edges, for the line round them; on whole pixels
  let hair = 1.0 / ppp;
  let cells_in = |r: Rect| {
    let up = |v: f32| ((v + hair) * ppp).ceil() / ppp;
    let down = |v: f32| ((v - hair) * ppp).floor() / ppp;
    Rect::from_min_max(pos2(up(r.min.x), up(r.min.y)), pos2(down(r.max.x), down(r.max.y)))
  };
  let step = crate::layout::step_for(panel, rect.size()).min(most);
  let whole = body(rect, step);
  if step == 3 {
    let (w, numbers) = left_column(id);
    let h = (whole.height() - numbers - CORNER_OVER - CORNER_HEAD).min(w).floor();
    if h >= CORNER_LEAST {
      let top = whole.max.y - h;
      let head = Rect::from_min_size(pos2(whole.min.x, top - CORNER_HEAD), vec2(w, H));
      let cells = cells_in(Rect::from_min_max(pos2(whole.min.x, top), pos2(whole.min.x + w, whole.max.y)));
      return crate::layout::Corner { id: panel, cells, head, visual: rect, step, column_ends: Some(head.min.y - CORNER_OVER) };
    }
  }
  let widest = (0.28 * whole.width()).clamp(CORNER_COLUMN, 300.0).floor();
  let left = |w: f32| Rect::from_min_max(pos2(rect.min.x + w + CORNER_BESIDE, rect.min.y), rect.max);
  let step_at = |w: f32| crate::layout::step_for(panel, left(w).size()).min(most);
  let best = step_at(CORNER_COLUMN);
  let w = (0..).map(|k| widest - k as f32).take_while(|&w| w >= CORNER_COLUMN).find(|&w| step_at(w) == best).unwrap_or(CORNER_COLUMN);
  let visual = left(w);
  let b = body(visual, best);
  let x = rect.min.x + padding(best)[3];
  let head = Rect::from_min_size(pos2(x, b.min.y), vec2(w, H));
  let cells = cells_in(Rect::from_min_max(pos2(x, b.min.y + CORNER_HEAD), pos2(x + w, b.max.y)));
  crate::layout::Corner { id: panel, cells, head, visual, step: best, column_ends: None }
}

/// The small button at the right end of the corner's heading, over its hairline, that puts the
/// universe back in the window.
pub fn corner_button(head: egui::Rect) -> egui::Rect {
  let side = crate::layout::CTL;
  egui::Rect::from_min_size(egui::pos2(head.max.x - side, head.max.y - 3.0 - side), egui::vec2(side, side))
}

/// The body of a visual's panel: under its head, over its foot.
pub fn body(rect: egui::Rect, step: usize) -> egui::Rect {
  let p = padding(step);
  let (mt, mf) = margins(step);
  egui::Rect::from_min_max(egui::pos2(rect.min.x + p[3], rect.min.y + p[0] + head(step) + mt), egui::pos2(rect.max.x - p[1], rect.max.y - p[2] - CAP_LINE - mf))
}

/// What a visual answers when it is asked of its marks ([`marks::Ask`]) in place of being drawn.
pub fn asked(pen: &mut Pen, d: &VisDraw, ask: marks::Ask) -> Option<marks::Mark> {
  pen.ask(ask);
  draw_body(pen, d);
  draw_foot(pen, d);
  pen.answer()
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
  (pen.among, pen.underline, pen.lit, pen.picks) = (Among::of(d.id), d.terms, d.lit, d.picks);
  pen.set_own(&d.own);
  pen.of_the_paper(d.print.as_ref());
  if let Some(c) = &d.corner {
    draw_corner(pen, c);
    pen.column_ends = c.column_ends;
    pen.corner_ends = c.column_ends.map(|_| c.cells.max.x);
  }
  let Some(got) = &d.got else {
    match d.print.as_ref().and_then(|p| p.wait.as_deref()) {
      Some(t) => pen.note(t, b.min.x, b.min.y, b.width()),
      None => pen.cap("waiting for the engine's first frame", b.min.x, b.min.y, super::theme::Ink::ink3()),
    };
    return;
  };
  match d.id {
    crate::vis::VisId::Word => rule::word(pen, b, d.step, got),
    crate::vis::VisId::GateRows => rule::gate_rows(pen, b, d.step, got),
    crate::vis::VisId::BitPlanes => rule::bit_planes(pen, b, d.step, got),
    crate::vis::VisId::Network if d.step == crate::vis::DRAWN => rule::network_drawn(pen, d.rect, got),
    crate::vis::VisId::Network => rule::network(pen, b, d.step, got),
    crate::vis::VisId::Gate => inview::gate(pen, b, d.step, got),
    crate::vis::VisId::WireShare => inview::share(pen, b, d.step, got),
    crate::vis::VisId::Paths => forms::paths(pen, b, d.step, got),
    crate::vis::VisId::TableLoads => forms::table(pen, b, d.step, got, d.also.as_ref()),
    crate::vis::VisId::Transitions => trans::transitions(pen, b, d.step, got, d.also.as_ref(), d.taken.as_deref()),
    crate::vis::VisId::Strips => eng::strips(pen, b, d.step, got),
    crate::vis::VisId::Tiles => eng::work(pen, b, d.step, got, d.still),
    crate::vis::VisId::Selection => sel::selection(pen, d.rect, b, d.step, got, d.still, d.head),
    crate::vis::VisId::Holder => race::holder(pen, b, d.step, got),
    crate::vis::VisId::Races => race::races(pen, b, d.step, got),
    crate::vis::VisId::Film => film::film(pen, b, d.step, got),
    crate::vis::VisId::RunLengths => lengths::lengths(pen, b, d.step, got),
    crate::vis::VisId::Events => events::events(pen, b, d.step, got),
    crate::vis::VisId::Lanes => lanes::lanes(pen, b, d.step, got),
    crate::vis::VisId::Cost => price::table_or_network(pen, b, d.step, got),
    crate::vis::VisId::Compilation => compile::compilation(pen, b, d.step, got),
    crate::vis::VisId::GpuCost => price::gpu_cost(pen, b, d.step, got),
    crate::vis::VisId::Universes => universes::universes(pen, b, d.step, got),
    crate::vis::VisId::WhyFloor => price::why_floor(pen, b, d.step, got),
    crate::vis::VisId::MemoEntry => memo::entry(pen, b, d.step, got),
    crate::vis::VisId::MemoTable => memo::table(pen, b, d.step, got),
    crate::vis::VisId::Learning => memo::learning(pen, b, d.step, got),
    crate::vis::VisId::Waves => memo::waves(pen, b, d.step, got),
    crate::vis::VisId::Floor => memo::floor(pen, b, d.step, got),
    crate::vis::VisId::Suite => logs::suite(pen, b, d.step, got),
    crate::vis::VisId::XlRatio => logs::ratio(pen, b, d.step, got),
    crate::vis::VisId::XlRate => logs::rate(pen, b, d.step, got),
    _ => {}
  }
}

/// What the renderer draws of the universe's corner beside its cells (`vis.middle`).
#[derive(Clone, Debug, PartialEq)]
pub struct CornerDraw {
  pub cells: egui::Rect,
  pub head: egui::Rect,
  /// the scale the cells are drawn at, in words
  pub scale: String,
  pub column_ends: Option<f32>,
}

/// The universe's corner: a heading as a column's others are, the scale at its right end before the
/// button there, and a line of a pixel round the cells.
fn draw_corner(pen: &mut Pen, c: &CornerDraw) {
  let h = c.head;
  pen.h("The universe", h.min.x, h.min.y, h.width());
  let named = pen.width(FaceId::VisCap, "THE UNIVERSE", CAP * 0.06);
  let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &c.scale);
  let right = corner_button(h).min.x - 8.0;
  if h.min.x + named + 12.0 + w <= right {
    pen.cap(&c.scale, right - w, h.min.y, Ink::ink3());
  }
  let hair = 1.0 / pen.ppp;
  let r = c.cells.expand(hair);
  pen.plain(Plain::Ground, |ink| ink.frame(r.min.x, r.min.y, r.width(), r.height(), rgba(Ink::chrome()), 1.0));
}

/// How far the viewport, at generation `now`, has gone on from a visual held still at `g`, for its
/// foot: the words, and the short of them.
fn since_words(g: u64, now: u64) -> (String, String) {
  let (n, way) = if now >= g { (now - g, "behind") } else { (g - now, "ahead") };
  let n_words = crate::app::values::group(n);
  match n {
    0 => (String::new(), String::new()),
    1 => (format!("1 generation {way}"), format!("1 {way}")),
    _ => (format!("{n_words} generations {way}"), format!("{n_words} {way}")),
  }
}

/// What a visual plays by itself once its data have come (Lanes, its dispatch): the generation of it that is
/// shown at `now`, and since when.
pub fn plays(d: &VisDraw, now: f64) -> Option<(usize, f64)> {
  let got = d.got.as_ref()?;
  let l = got.data.downcast_ref::<crate::app::vis_lanes::LanesData>().filter(|l| l.why.is_none())?;
  let speed = d.own.get(&vis_set::SPEED).max(1);
  let g = l.shown(now - got.at, speed);
  Some((g, got.at + g as f64 / speed as f64))
}

/// A visual's foot ([`draw`]): the generation its data are of at the left, what fetching them
/// costs at the right; nothing while it waits for its first data. Held still (`vis.freeze`), it
/// says so, and at the right how far the universe has gone on since.
pub fn draw_foot(pen: &mut Pen, d: &VisDraw) {
  pen.set_own(&d.own);
  let Some(got) = &d.got else { return };
  // (drawn as the main window's drawing has it: where that leaves room for it)
  if d.step == crate::vis::DRAWN && d.id.drawn().is_some_and(|dr| !dr.foot) {
    return;
  }
  // (the circuit's drawing has none: it is in the sixteen points under its picture)
  let circuit = d.step == crate::vis::DRAWN && d.id == crate::vis::VisId::Network;
  let p = if circuit { [14.0, 22.0, 2.0, 22.0] } else { padding(d.step) };
  let foot = d.rect.max.y - p[2] - CAP_LINE;
  if let Some(m) = &d.print {
    let was = std::mem::replace(&mut pen.defining, true);
    print_foot(pen, d.rect, m, (p, foot));
    pen.defining = was;
    return;
  }
  let generation = crate::app::visuals::generation_of(d.id, got);
  let held = if d.still { " · held still" } else { "" };
  // (Run lengths', the timings taken: its data are of a copy, not of a generation of the run)
  let lanes = got.data.downcast_ref::<crate::app::vis_lanes::LanesData>();
  let gen = match got.data.downcast_ref::<crate::app::vis_race::SesData>() {
    Some(s) if d.id == crate::vis::VisId::RunLengths => format!("{}{held}", lengths::taken_words(s)),
    // (Lanes', the dispatch's generation as it plays, and how far it is)
    _ if lanes.is_some() => format!("{}{held}", lanes::gen_words(lanes.expect("Lanes' data"), lanes::shown_at(pen.now, lanes.expect("Lanes' data"), got, pen.opt(&vis_set::SPEED)))),
    // (the paper's logs: the day they were measured, and on what)
    _ if got.data.is::<crate::app::vis_results::RatesNow>() => format!("{}{held}", got.data.downcast_ref().map_or(String::new(), price::whose)),
    _ if generation.is_none() => match logs::log_of(d.id) {
      Some(l) => format!("{}{held}", logs::measured_words(pen, l, 0.62 * (d.rect.width() - p[1] - p[3]))),
      None => format!("measured here{held}"),
    },
    // (the memo's: a step, and which engine holds the state where it is not the recursion)
    _ => match memo::foot_words(got) {
      Some(t) => format!("{t}{held}"),
      None => format!("generation {}{held}", crate::app::values::group(generation.unwrap_or(got.generation))),
    },
  };
  // (what its step before says beside its picture: how many cells change)
  let gen = match got.data.downcast_ref::<crate::vis::WordData>().filter(|w| circuit && !w.next.is_empty()) {
    Some(w) => format!("{gen} · {} of 32 cells change", w.changes()),
    None => gen,
  };
  if !pen.parts.is_empty() {
    pen.part(Part::Panel);
  }
  // (nothing here is a term's use: its words are the panel's own)
  let was = std::mem::replace(&mut pen.defining, true);
  foot_written(pen, d, got, gen, generation, lanes, (p, foot));
  pen.defining = was;
}

/// The foot of a visual drawn as the paper printed it: the figure and what it is of at the left, when and on
/// what it was measured at the right; as much of both as the panel has the room for.
fn print_foot(pen: &mut Pen, r: egui::Rect, m: &crate::app::vis_paper::PrintDraw, (p, foot): ([f32; 4], f32)) {
  use super::theme::Ink;
  if m.wait.is_some() {
    return;
  }
  if !pen.parts.is_empty() {
    pen.part(Part::Panel);
  }
  let width = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
  let room = r.width() - p[1] - p[3];
  let lefts = [format!("the paper's {} · {}", m.figure, m.of), format!("the paper's {}", m.figure), m.figure.to_string()];
  let day = m.from.split(" · ").next().unwrap_or(&m.from).to_string();
  let rights = [m.from.clone(), day, String::new()];
  // (what it is of before when: the first pair that fits)
  let pairs = [(0, 0), (0, 1), (1, 0), (1, 1), (0, 2), (1, 2), (2, 2)];
  let (a, b) = pairs.into_iter().find(|&(a, b)| width(pen, &lefts[a]) + width(pen, &rights[b]) + if rights[b].is_empty() { 0.0 } else { 16.0 } <= room).unwrap_or((2, 2));
  let (left, right) = (&lefts[a], &rights[b]);
  let x = r.min.x + p[3];
  let w = pen.cap(left, x, foot, Ink::hot());
  foot_mark(pen, x, foot, w, || Reading::of(format!("the paper's {}", m.figure), m.of.clone()).against(m.from.clone()));
  if !right.is_empty() {
    let w = width(pen, right);
    let x = r.max.x - p[1] - w;
    pen.cap(right, x, foot, Ink::ink3());
    foot_mark(pen, x, foot, w, || Reading::of(m.from.clone(), format!("when and on what the paper's {} was measured", m.figure)));
  }
}

/// A mark of the foot: words on its line (written), and what they say in full.
fn foot_mark(pen: &mut Pen, x: f32, foot: f32, w: f32, read: impl Fn() -> Reading) {
  pen.mark(egui::Rect::from_min_size(egui::pos2(x, foot), egui::vec2(w, CAP_LINE)), read, |_| {});
}

fn foot_written(pen: &mut Pen, d: &VisDraw, got: &Got, gen: String, generation: Option<u64>, lanes: Option<&crate::app::vis_lanes::LanesData>, (p, foot): ([f32; 4], f32)) {
  let width = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
  // (the memo's while another engine holds the state: which it is, in place of what is read no more)
  if let Some(by) = memo::held_by(got).filter(|_| !d.still) {
    let words = memo::held_words(got, by);
    let t = words.iter().find(|t| width(pen, t) <= d.rect.width() - p[1] - p[3]).unwrap_or(&words[3]);
    let x = d.rect.min.x + p[3];
    let w = pen.cap(t, x, foot, super::theme::Ink::hot());
    foot_mark(pen, x, foot, w, || Reading::of(words[0].clone(), "as the recursion left it").against("it is read again once the recursion holds the state"));
    return;
  }
  // what its data cost, said shorter each time (as at the first step: the part after the last ` · `)
  let mut costs = Vec::new();
  if !d.still && pen.on(&vis_set::COST) {
    costs.push(foot_cost(pen, d, got, lanes));
    if let Some((_, short)) = costs[0].rsplit_once(" · ") {
      costs.push(short.to_string());
    }
    if let Some((least, _)) = costs[costs.len() - 1].split_once(", and ") {
      costs.push(least.to_string());
    }
  }
  // (behind the viewport for longer than keeping up allows: by how much, where the panel has room for
  // it beside the least of them)
  let whole = d.rect.width() - p[1] - p[3] - 16.0;
  let least = costs.last().map_or(0.0, |t| width(pen, t));
  let gen = match d.behind.map(|s| format!("{gen} · {s:.1} s behind")) {
    Some(t) if !d.still && width(pen, &t) + least <= whole => t,
    _ => gen,
  };
  let gw = pen.cap(&gen, d.rect.min.x + p[3], foot, if d.still { super::theme::Ink::hot() } else { super::theme::Ink::ink2() });
  foot_mark(pen, d.rect.min.x + p[3], foot, gw, || {
    let r = Reading::of(gen.clone(), if generation.is_some() { "the generation of the run its data are of" } else { "what its data are of" });
    match (d.still, d.behind) {
      (true, _) => r.against("held still: the universe goes on without it"),
      (false, Some(s)) => r.against(format!("the viewport has been past it for {s:.1} s")),
      (false, None) if generation.is_some() => r.against("the viewport's, or less than a tenth of a second behind it"),
      _ => r,
    }
  });
  let room = whole - gw;
  if d.still {
    let (long, short) = generation.map(|g| since_words(g, d.viewport)).unwrap_or_default();
    let fits = [long, short].into_iter().map(|t| (pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t), t)).find(|(w, _)| *w <= room);
    if let Some((w, t)) = fits.filter(|(_, t)| !t.is_empty()) {
      let x = d.rect.max.x - p[1] - w;
      pen.cap(&t, x, foot, super::theme::Ink::ink3());
      foot_mark(pen, x, foot, w, || Reading::of(t.clone(), "how far it is from the generation the viewport shows").against(format!("the viewport is at generation {}", crate::app::values::group(d.viewport))));
    }
    return;
  }
  // (as much of it as fits beside the generation: a run far along may leave it no room)
  let Some((w, cost)) = costs.into_iter().map(|t| (width(pen, &t), t)).find(|(w, _)| *w <= room) else { return };
  let x = d.rect.max.x - p[1] - w;
  pen.cap(&cost, x, foot, super::theme::Ink::ink3());
  let session = got.data.is::<crate::app::vis_race::SesData>() || lanes.is_some() || logs_cost(d, got).is_some();
  foot_mark(pen, x, foot, w, || {
    if session {
      // (theirs say it whole)
      return Reading::of(cost.clone(), "how its data come");
    }
    let of = match got.aside {
      Some(a) => format!("of the session's thread, to fetch its data; {} beside the run, to work them out", ms_words(a)),
      None => "of the session's thread, to fetch its data".to_string(),
    };
    Reading::of(ms_words(got.took), of).against(format!("{}; all the visuals together have {} ms a frame", rate_words(got), crate::app::pace::BUDGET.as_micros() as f64 / 1e3))
  });
}

/// What a visual's foot says its data cost, in full (the session's visuals read its status, so often a
/// second).
fn foot_cost(pen: &Pen, d: &VisDraw, got: &Got, lanes: Option<&crate::app::vis_lanes::LanesData>) -> String {
  match got.data.downcast_ref::<crate::app::vis_race::SesData>() {
    Some(s) if d.id == crate::vis::VisId::Film => film::cost_words(s, d.step),
    Some(s) if d.id == crate::vis::VisId::RunLengths => lengths::cost_words(s, d.step),
    Some(_) => race::cost_words(d.step),
    None if lanes.is_some() => lanes::cost_words(d.step, lanes.is_some_and(|l| l.why.is_none()), pen.opt(&vis_set::SPEED)),
    None => logs_cost(d, got).unwrap_or_else(|| cost_words(got, d.step)),
  }
}

/// What the foot of a visual of the paper's logs, or of what the engines measured at their start, says its
/// data cost; none for the others.
fn logs_cost(d: &VisDraw, got: &Got) -> Option<String> {
  use crate::app::vis_results::{HereData, LogData, RatesNow};
  if let Some(r) = got.data.downcast_ref::<RatesNow>() {
    return Some(format!("for {}", r.rule));
  }
  if got.data.is::<HereData>() {
    return Some(if d.step == 0 { "this run".into() } else { "among the paper's cases · this run".into() });
  }
  got.data.is::<LogData>().then(|| if d.step == 0 { "the logs".into() } else { "in the program · the paper's logs".into() })
}

/// A time as the foot writes it: in ms at every size (the words' face has no µ).
fn ms_words(s: f64) -> String {
  let ms = s * 1e3;
  if ms < 10.0 {
    format!("{ms:.3} ms")
  } else {
    format!("{ms:.0} ms")
  }
}

/// How often a visual's data are fetched while the run moves: with every frame, or how many times a
/// second.
fn rate_words(got: &Got) -> String {
  got.rhythm.and_then(|r| r.hertz()).map_or("fetched every frame".to_string(), |hz| format!("{hz} Hz"))
}

/// What fetching a visual's data costs, as its foot says it: how often they are fetched, and what one
/// takes of the session's thread; at the first step only the part after the last ` · `
/// (ui/tools/mock_vis.py: the foot's short part). Data worked out beside the run say what they took
/// there besides.
pub fn cost_words(got: &Got, step: usize) -> String {
  let t = ms_words(got.took);
  match (step, got.aside) {
    (0, _) => t,
    (_, None) => format!("{} · {t}", rate_words(got)),
    (_, Some(a)) => format!("{} · {t}, and {} beside the run", rate_words(got), ms_words(a)),
  }
}
