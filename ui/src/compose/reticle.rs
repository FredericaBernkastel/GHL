//! The cell cursor and the rulers as the main window's drawing has them (ui/spec.html, Anatomy of
//! the window: the universe; the drawing's callout 3): the cell framed, and the word of 32 cells
//! it lies in, in the focus colour; a reticle about the cell, its rings turning, the one mark of the
//! focus while the universe has it; along the window's top edge, under the strip, and down its left
//! edge, a ruler in cells, the cursor marked on both. Drawn as the overlays are, in squares of device
//! pixels each at its share of coverage, over the cells and the overlays and under the chrome.

use egui::Color32;

use super::{overlay::Rect4, theme::Ink};
use crate::{
  app::scene::{AwayMark, CellMark, CursorMark, FlagMark, FrameMark, HeldMark, MarkKind, Marked, Pictures, Reticle, Rulers},
  layout::{RETICLE, STRIP},
};

/// What the marks are drawn over: the window, or the corner of a visual the universe is in
/// (`vis.middle`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
  /// its size in device pixels, and how many of them a point is
  pub size: [u32; 2],
  pub ppp: f32,
  /// how far down it something lies over it, in points: the window's strip
  pub top: f32,
  /// how far a padlock's square is kept from its left edge, and from that, in points: clear of the
  /// rulers' ticks where it has rulers
  pub clear: f32,
  /// how large the reticle is, of what the drawing has it
  pub reticle: f32,
}

impl Field {
  /// The window.
  pub fn window(size: [u32; 2], ppp: f32) -> Field {
    Field { size, ppp, top: STRIP, clear: HELD_CLEAR, reticle: 1.0 }
  }
  /// A visual's corner, a few hundred points a side: nothing lies over it, and the reticle is half
  /// as large, or it would be most of it.
  pub fn corner(size: [u32; 2], ppp: f32) -> Field {
    Field { size, ppp, top: 0.0, clear: 0.0, reticle: 0.5 }
  }
}

/// What a label is, and with that the faces it is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
  /// a ruler's number: its sign in the words' face, as the drawing has it
  Ruler,
  /// a cell's or a tile's place: all of it in the numbers' face
  Place,
  /// a size in cells
  Size,
  /// the number of the state in hand
  State,
}

/// A ruler's number, or a mark's words, where the renderer writes it: in points, `x` and `y` the start of
/// its baseline; `up`, turned a quarter against the clock (the left ruler's), its baseline then running up
/// the screen from `(x, y)`; `end`, what `x` is the end of.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
  pub text: String,
  pub x: f32,
  pub y: f32,
  pub up: bool,
  pub end: bool,
  pub says: Says,
  pub rgba: [f32; 4],
}

impl Label {
  fn new(says: Says, text: &str, (x, y): (f32, f32), rgba: [f32; 4]) -> Label {
    Label { text: text.to_string(), x, y, up: false, end: false, says, rgba }
  }
}

fn rgba(c: Color32, a: f32) -> [f32; 4] {
  [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, a]
}

/// An extent cut at whole pixels: the pixel at each end at the share of it covered, the whole
/// ones between as one span.
fn spans(a: f32, b: f32) -> Vec<(f32, f32, f32)> {
  let (fa, fb) = (a.floor(), b.floor());
  if fa == fb {
    return vec![(fa, fa + 1.0, b - a)];
  }
  let mut v = Vec::with_capacity(3);
  let mut from = fa;
  if a > fa {
    v.push((fa, fa + 1.0, fa + 1.0 - a));
    from = fa + 1.0;
  }
  if fb > from {
    v.push((from, fb, 1.0));
  }
  if b > fb {
    v.push((fb, fb + 1.0, b - fb));
  }
  v
}

/// The pixels a rectangle of device pixels covers, each at its share: at most nine squares.
fn fill(out: &mut Vec<Rect4>, x0: f32, y0: f32, x1: f32, y1: f32, c: [f32; 4]) {
  if x1 <= x0 || y1 <= y0 {
    return;
  }
  let xs = spans(x0, x1);
  for (ya, yb, cy) in spans(y0, y1) {
    for &(xa, xb, cx) in &xs {
      let a = c[3] * cx * cy;
      if a > 0.003 {
        out.push(Rect4 { x: xa, y: ya, w: xb - xa, h: yb - ya, rgba: [c[0], c[1], c[2], a] });
      }
    }
  }
}

/// A rectangle's outline, a line `t` pixels wide on its edges: a line of whole pixels on whole
/// pixels (an odd width centred on a pixel's middle), sharp.
fn stroke(out: &mut Vec<Rect4>, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, c: [f32; 4]) {
  let snap = |v: f32| if t.fract() != 0.0 { v } else if (t as i32) % 2 == 1 { (v - 0.5).round() + 0.5 } else { v.round() };
  let (x0, y0, x1, y1) = (snap(x0), snap(y0), snap(x1), snap(y1));
  let h = t / 2.0;
  fill(out, x0 - h, y0 - h, x1 + h, y0 + h, c);
  fill(out, x0 - h, y1 - h, x1 + h, y1 + h, c);
  fill(out, x0 - h, y0 + h, x0 + h, y1 - h, c);
  fill(out, x1 - h, y0 + h, x1 + h, y1 - h, c);
}

/// How much of `[a, b]` lies in `[lo, hi]`.
fn overlap(a: f32, b: f32, lo: f32, hi: f32) -> f32 {
  (b.min(hi) - a.max(lo)).max(0.0)
}

/// A ring of the reticle, in points: what is drawn of its circle.
struct Ring {
  r: f32,
  width: f32,
  rgba: [f32; 4],
  /// a dash and the gap after it, from its start at three o'clock
  dash: Option<(f32, f32)>,
  /// or arcs only, in degrees clockwise from three o'clock
  arcs: &'static [(f32, f32)],
  /// the seconds it takes to come round, and which way: clockwise, or back
  period: f32,
  back: bool,
}

/// The reticle as the drawing has it: a dashed ring of 24 in the focus colour, turning once in 72
/// seconds; two warm arcs of 38 and a dotted ring of 46, turning back once in 40.
fn rings() -> [Ring; 3] {
  [
    Ring { r: 24.0, width: 1.0, rgba: rgba(Ink::accent(), 1.0), dash: Some((2.0, 6.0)), arcs: &[], period: 72.0, back: false },
    Ring { r: 38.0, width: 2.0, rgba: rgba(Ink::hot(), 1.0), dash: None, arcs: &[(20.0, 80.0), (200.0, 250.0)], period: 40.0, back: true },
    Ring { r: RETICLE, width: 1.0, rgba: rgba(Ink::chrome2(), 0.9), dash: Some((1.0, 9.0)), arcs: &[], period: 40.0, back: true },
  ]
}

/// How long the ticks are that mark the focus where the reticle has no rings, in points.
const TICK: f32 = 8.0;

/// How much larger than drawn the reticle is about a cell `cell` device pixels a side: as large as
/// `f` has it while its inner ring clears the cell's corners by 8 points (by as much less where it
/// is smaller), else as much larger as it takes (at 64 pixels a cell the drawing's rings would lie
/// inside the cell).
fn grown(cell: f32, f: &Field) -> f32 {
  ((cell * std::f32::consts::FRAC_1_SQRT_2 + 8.0 * f.reticle * f.ppp) / (24.0 * f.ppp)).max(f.reticle)
}

/// How far out the reticle reaches in the window about a cell `cell` device pixels a side (0: about none), in points.
pub fn reach(cell: f32, ppp: f32) -> f32 {
  RETICLE * grown(cell, &Field::window([1, 1], ppp))
}

/// The reticle, every pixel its rings cross at the share of it they cover.
fn reticle(out: &mut Vec<Rect4>, r: &Reticle, f: &Field) {
  let Field { size, ppp, .. } = *f;
  let Reticle { at: [cx, cy], cell, rings: ringed, turn } = *r;
  let rings = rings();
  let g = grown(cell, f);
  if !ringed {
    // four ticks from where the inner ring would be, inwards
    let (far, t) = ((rings[0].r * g * ppp).round(), ppp.round().max(1.0));
    let long = (TICK * ppp).round();
    let (x, y) = ((cx - t / 2.0).round(), (cy - t / 2.0).round());
    let c = rings[0].rgba;
    fill(out, x - far, y, x - far + long, y + t, c);
    fill(out, x + t + far - long, y, x + t + far, y + t, c);
    fill(out, x, y - far, x + t, y - far + long, c);
    fill(out, x, y + t + far - long, x + t, y + t + far, c);
    return;
  }
  let reach = (RETICLE * g + 1.0) * ppp + 1.0;
  let (x0, x1) = ((cx - reach).floor().max(0.0) as i32, ((cx + reach).ceil() as i32).min(size[0] as i32));
  let (y0, y1) = ((cy - reach).floor().max(0.0) as i32, ((cy + reach).ceil() as i32).min(size[1] as i32));
  let tau = std::f32::consts::TAU;
  let turned: Vec<f32> = rings.iter().map(|r| tau * (turn / r.period).fract() * if r.back { -1.0 } else { 1.0 }).collect();
  // how far out, squared, the pixels lie that a ring can touch, a hair to spare: nothing is worked out of the others, which are most
  let bands = rings.each_ref().map(|ring| {
    let (r, half) = (ring.r * g * ppp, ring.width * ppp / 2.0 + 0.51);
    ((r - half).max(0.0).powi(2), (r + half).powi(2))
  });
  for j in y0..y1 {
    for i in x0..x1 {
      let (dx, dy) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
      let d2 = dx * dx + dy * dy;
      if !bands.iter().any(|&(from, to)| d2 >= from && d2 <= to) {
        continue;
      }
      let d = d2.sqrt();
      for (ring, &a) in rings.iter().zip(&turned) {
        let (r, w) = (ring.r * g * ppp, ring.width * ppp);
        let radial = overlap(d - 0.5, d + 0.5, r - w / 2.0, r + w / 2.0);
        if radial <= 0.0 {
          continue;
        }
        // where on the ring the pixel is, as the ring stood before it turned: its length from
        // three o'clock, clockwise
        let s = (dy.atan2(dx) - a).rem_euclid(tau) * r;
        let along = match ring.dash {
          Some((on, off)) => {
            let (on, p) = (on * ppp, (on + off) * ppp);
            let k0 = ((s - 0.5) / p).floor() as i32;
            let k1 = ((s + 0.5) / p).floor() as i32;
            (k0..=k1).map(|k| overlap(s - 0.5, s + 0.5, k as f32 * p, k as f32 * p + on)).sum::<f32>()
          }
          None if ring.arcs.is_empty() => 1.0,
          None => ring.arcs.iter().map(|&(from, to)| overlap(s - 0.5, s + 0.5, from.to_radians() * r, to.to_radians() * r)).sum(),
        };
        let cov = (radial * along).min(1.0);
        if cov > 0.003 {
          out.push(Rect4 { x: i as f32, y: j as f32, w: 1.0, h: 1.0, rgba: [ring.rgba[0], ring.rgba[1], ring.rgba[2], ring.rgba[3] * cov] });
        }
      }
    }
  }
}

/// The rulers: a line under the strip and one down the left edge, a tick of 12 points at each
/// numbered cell and of 4 between, the numbers in the third ink beside them.
fn rulers(out: &mut Vec<Rect4>, labels: &mut Vec<Label>, r: &Rulers, size: [u32; 2], ppp: f32) {
  let (w, h) = (size[0] as f32, size[1] as f32);
  let top = STRIP * ppp;
  let t = ppp;
  let long = rgba(Ink::chrome(), 0.8);
  let short = rgba(Ink::chrome(), 0.4);
  let ink = rgba(Ink::ink3(), 1.0);
  fill(out, 0.0, top, w, top + t, long);
  fill(out, 0.0, top + t, t, h, long);
  for k in &r.top {
    let len = if k.label.is_some() { 12.0 } else { 4.0 } * ppp;
    fill(out, k.px, top + t, k.px + t, top + len, if k.label.is_some() { long } else { short });
    // the number 4 points right of its tick's middle, its baseline 11 under the strip; none where the
    // left ruler's would meet it
    if let Some(text) = &k.label {
      let x = k.px / ppp + 0.5 + 4.0;
      if x >= 16.5 {
        labels.push(Label::new(Says::Ruler, text, (x, STRIP + 11.0), ink));
      }
    }
  }
  for k in &r.left {
    if k.px < top + t {
      continue;
    }
    let len = if k.label.is_some() { 12.0 } else { 4.0 } * ppp;
    fill(out, t, k.px, len, k.px + t, if k.label.is_some() { long } else { short });
    // turned, its baseline 10 points in, from 4 points over its tick's middle up; none that would
    // reach into the top ruler (a figure of the numbers' face is some 4.6 points)
    if let Some(text) = &k.label {
      let y = k.px / ppp + 0.5 - 4.0;
      if y - 4.6 * text.chars().count() as f32 >= STRIP + 16.5 {
        labels.push(Label { up: true, ..Label::new(Says::Ruler, text, (10.0, y), ink) });
      }
    }
  }
}

/// The cursor: its marks on the rulers (where they are shown), and where it frames them the word and the cell, in the
/// colour of its marks ([`cursor_ink`]).
fn cursor(out: &mut Vec<Rect4>, m: &CursorMark, focus: bool, on_rulers: bool, f: &Field) {
  let ppp = f.ppp;
  let a = rgba(cursor_ink(focus), 1.0);
  let [x, y, w, h] = m.cell;
  let (cx, cy) = (x + w / 2.0, y + h / 2.0);
  if on_rulers {
    let top = STRIP * ppp;
    fill(out, cx - ppp, top, cx + ppp, top + 13.0 * ppp, a);
    fill(out, 0.0, cy - ppp, 13.0 * ppp, cy + ppp, a);
  }
  // the word framed 3.5 points out at its ends and 4 above and below, a line of a point
  if let Some([wx, wy, ww, wh]) = m.word {
    stroke(out, wx - 3.5 * ppp, wy - 4.0 * ppp, wx + ww + 3.5 * ppp, wy + wh + 4.0 * ppp, ppp, a);
  }
  // the cell framed two points out, a line of a point and a half
  if m.framed {
    stroke(out, x - 2.0 * ppp, y - 2.0 * ppp, x + w + 2.0 * ppp, y + h + 2.0 * ppp, 1.5 * ppp, a);
  }
}

/// How much of what lives under words a veil takes away, as the plates that float over the universe have it.
const VEIL: f32 = 0.82;

/// The veil under words, from corner to corner in points: whole pixels.
fn veil(out: &mut Vec<Rect4>, (x0, y0): (f32, f32), (x1, y1): (f32, f32), ppp: f32) {
  let [x0, y0, x1, y1] = [x0, y0, x1, y1].map(|v| (v * ppp).round());
  fill(out, x0, y0, x1, y1, [0.0, 0.0, 0.0, VEIL]);
}

/// How far the mark of a frame's corner reaches from it either way, and how wide a figure of a size is, in points.
const CORNER: f32 = 11.0;
const SIZE_FIGURE: f32 = 7.22;

/// Cells selected, or under a pattern in hand (the drawings of editing): a wash, a line of a point just outside them, dashed about what is in hand,
/// a target's mark of two points at each corner, and their size under the lower right one, kept in what is seen.
fn boxed(Marks { washes, veils, frames: out, labels, .. }: &mut Marks, m: &FrameMark, f: &Field) {
  let Field { size, ppp, top, .. } = *f;
  let c = rgba(if m.hand { Ink::hot() } else { Ink::accent() }, 1.0);
  let with = |a: f32| [c[0], c[1], c[2], a];
  let t = ppp.round().max(1.0);
  // (a place too small to be seen is framed at the least a held one is)
  let least = (HELD_LEAST * ppp).round();
  let wide = |a: f32, b: f32| if b - a < least { let from = ((a + b - least) / 2.0).round(); (from, from + least) } else { (a, b) };
  let ((x0, x1), (y0, y1)) = (wide(m.x0, m.x1), wide(m.y0, m.y1));
  fill(washes, x0, y0, x1, y1, with(0.07));
  // (of a line that leaves the window, the dashes in it)
  let dash = 4.0 * t;
  let line = |out: &mut Vec<Rect4>, a: f32, b: f32, most: f32, put: &dyn Fn(&mut Vec<Rect4>, f32, f32)| {
    if !m.hand {
      return put(out, a, b);
    }
    let mut k = ((a.max(-dash) - a) / (2.0 * dash)).floor().max(0.0);
    while a + 2.0 * dash * k < b.min(most) {
      let from = a + 2.0 * dash * k;
      put(out, from, (from + dash).min(b));
      k += 1.0;
    }
  };
  let (w, h) = (size[0] as f32, size[1] as f32);
  for y in [y0 - t, y1] {
    line(out, x0 - t, x1 + t, w, &|out, a, b| fill(out, a, y, b, y + t, with(0.8)));
  }
  for x in [x0 - t, x1] {
    line(out, y0, y1, h, &|out, a, b| fill(out, x, a, x + t, b, with(0.8)));
  }
  // (of a small one a third of its side: the marks do not close to a frame)
  let long = |a: f32, b: f32| (CORNER * ppp).round().min(((b - a + 4.0 * t) / 3.0).floor());
  let (lx, ly) = (long(x0, x1), long(y0, y1));
  for (x, sx) in [(x0 - 2.0 * t, 1.0), (x1 + 2.0 * t, -1.0)] {
    for (y, sy) in [(y0 - 2.0 * t, 1.0), (y1 + 2.0 * t, -1.0)] {
      let across = |out: &mut Vec<Rect4>, dx: f32, dy: f32| fill(out, x.min(x + sx * dx), y.min(y + sy * dy), x.max(x + sx * dx), y.max(y + sy * dy), c);
      across(out, lx, 2.0 * t);
      // (the rest of it down, that the corner's own square is laid once)
      let (from, to) = (y + sy * 2.0 * t, y + sy * ly);
      fill(out, x.min(x + sx * 2.0 * t), from.min(to), x.max(x + sx * 2.0 * t), from.max(to), c);
    }
  }
  let wide = SIZE_FIGURE * m.words.chars().count() as f32;
  let x = (x1 / ppp + 1.5).min(w / ppp - 6.0).max(wide + 16.0);
  let y = (y1 / ppp + 15.5).min(h / ppp - 6.0).max(top + 26.0);
  veil(veils, (x - wide - 3.0, y - 12.5), (x + 2.5, y + 3.5), ppp);
  labels.push(Label { end: true, ..Label::new(Says::Size, &m.words, (x, y), c) });
}

/// The state in hand on a line from the reticle's inner ring: 45° out, ten along, then the picture the rule gives it, 15 a side, and its number. To
/// the lower right, or to whichever side has the room.
fn flag(Marks { veils, cursor: out, labels, .. }: &mut Marks, m: &FlagMark, focus: bool, f: &Field) {
  let ppp = f.ppp;
  let a = rgba(cursor_ink(focus), 1.0);
  let number = m.state.to_string();
  let [cx, cy] = m.at;
  let near = 17.0 * grown(m.cell, f);
  let elbow = near + 27.0;
  let far = elbow + 10.0 + 4.0 + 15.0 + 5.0 + STATE_FIGURE * number.len() as f32;
  let sx = if cx / ppp + far > f.size[0] as f32 / ppp - 4.0 { -1.0 } else { 1.0 };
  let sy = if cy / ppp + elbow + 9.0 > f.size[1] as f32 / ppp - 4.0 { -1.0 } else { 1.0 };
  // the slant a row of pixels at a time, as wide across as a line of a point at 45° is
  let half = ppp.max(1.0) * std::f32::consts::FRAC_1_SQRT_2;
  let (from, to) = (cy + sy * near * ppp, cy + sy * elbow * ppp);
  for j in from.min(to).round() as i32..from.max(to).round() as i32 {
    let x = cx + sx * (j as f32 + 0.5 - cy).abs();
    fill(out, x - half, j as f32, x + half, j as f32 + 1.0, a);
  }
  let t = ppp.round().max(1.0);
  let (ex, ey) = (cx + sx * elbow * ppp, to.round());
  let along = ex + sx * 10.0 * ppp;
  fill(out, ex.min(along), ey - (t / 2.0).floor(), ex.max(along), ey - (t / 2.0).floor() + t, a);
  // the picture, each of its pixels as many of the screen's as there are whole ones to it
  let k = ppp.round().max(1.0);
  let side = 15.0 * k;
  let left = if sx > 0.0 { along + 4.0 * ppp } else { along - 4.0 * ppp - side }.round();
  let top = (ey - 8.0 * ppp).round();
  let picture = m.pictures.as_ref().and_then(|p| p.of(m.state));
  match picture {
    _ if m.state == 0 => {
      let c = rgba(Ink::ink2(), 1.0);
      for &(x, y, n, a) in glyph("eraser", side as u32).iter() {
        out.push(Rect4 { x: left + x as f32, y: top + y as f32, w: n as f32, h: 1.0, rgba: [c[0], c[1], c[2], a] });
      }
    }
    Some(px) => {
      for (j, row) in px.as_chunks::<{ Pictures::SIDE }>().0.iter().enumerate() {
        let mut i = 0;
        for run in row.chunk_by(|a, b| a == b) {
          if run[0][3] > 0 {
            let [r, g, b, _] = run[0].map(|v| v as f32 / 255.0);
            out.push(Rect4 { x: left + i as f32 * k, y: top + j as f32 * k, w: run.len() as f32 * k, h: k, rgba: [r, g, b, 1.0] });
          }
          i += run.len();
        }
      }
    }
    None => {
      let c = m.colour.map(|v| v as f32 / 255.0);
      fill(out, left + 2.0 * k, top + 2.0 * k, left + side - 2.0 * k, top + side - 2.0 * k, [c[0], c[1], c[2], 1.0]);
    }
  }
  let x = if sx > 0.0 { left + side + 5.0 * ppp } else { left - 5.0 * ppp };
  let end = x / ppp + sx * (STATE_FIGURE * number.len() as f32 + 3.5);
  let begin = if sx > 0.0 { left } else { left + side } / ppp - sx * 3.0;
  veil(veils, (begin.min(end), top / ppp - 2.0), (begin.max(end), (top + side) / ppp + 2.0), ppp);
  labels.push(Label { end: sx < 0.0, ..Label::new(Says::State, &number, (x / ppp, ey / ppp + 5.0), rgba(Ink::ink(), 1.0)) });
}

/// How wide a figure of the number of the state in hand is, in points.
const STATE_FIGURE: f32 = 8.4;

/// The colour of the cursor's marks: the focus colour while the universe has the focus, else the second
/// chrome.
pub fn cursor_ink(focus: bool) -> Color32 {
  if focus {
    Ink::accent()
  } else {
    Ink::chrome2()
  }
}

/// The colour of a mark by whose it is, `focus` whether the universe has the focus.
fn mark_colour(k: MarkKind, focus: bool) -> [f32; 4] {
  match k {
    MarkKind::Selected => rgba(Ink::accent(), 1.0),
    MarkKind::Picked => rgba(Ink::hot(), 1.0),
    MarkKind::Read => rgba(Ink::ink(), 1.0),
    MarkKind::Followed => rgba(Ink::hot(), 0.75),
    MarkKind::Cursor => rgba(cursor_ink(focus), 1.0),
  }
}

/// Cells framed for the visuals: a line of a point just outside them, a place too small to be seen
/// framed at [`HELD_LEAST`] about its middle, as a held place is.
fn framed(out: &mut Vec<Rect4>, m: &CellMark, focus: bool, ppp: f32) {
  let c = mark_colour(m.kind, focus);
  let t = ppp.round().max(1.0);
  let least = (HELD_LEAST * ppp).round();
  let wide = |a: f32, b: f32| if b - a < least { ((a + b - least) / 2.0).round() } else { a };
  let (x0, y0) = (wide(m.x0, m.x1), wide(m.y0, m.y1));
  let (x1, y1) = (m.x1.max(x0 + least), m.y1.max(y0 + least));
  fill(out, x0 - t, y0 - t, x1 + t, y0, c);
  fill(out, x0 - t, y1, x1 + t, y1 + t, c);
  fill(out, x0 - t, y0, x0, y1, c);
  fill(out, x1, y0, x1 + t, y1, c);
}

/// The size of a mark that points out of view, in points from its middle to its tip; and how wide a
/// figure of the rulers' face is.
const AWAY: f32 = 9.0;
const FIGURE: f32 = 4.6;
/// How far two such marks stand from one another at the least, down, where the words of one are over the other's.
const AWAY_LINE: f32 = 11.0;

/// Where the words of a mark that points out of view begin across, and how wide they are, in points: away from the
/// edge it stands at, before it where it points right, else after it.
fn beside(m: &AwayMark, f: &Field) -> (f32, f32) {
  let w = FIGURE * m.words.chars().count() as f32;
  let px = m.at[0] / f.ppp;
  let x = if m.dir[0] > 0.3 { px - AWAY - 6.0 - w } else { px + AWAY + 6.0 };
  (x.clamp(4.0, (f.size[0] as f32 / f.ppp - w - 4.0).max(4.0)), w)
}

/// The marks that point out of view. The cursor and what is picked may lie the same way: their words would stand on one
/// another, and the two are set a line apart, the upper one as much higher as the lower one is lower.
fn parted(marks: &[AwayMark], f: &Field) -> Vec<AwayMark> {
  let mut v = marks.to_vec();
  if let [a, b] = &mut v[..] {
    let ((ax, aw), (bx, bw)) = (beside(a, f), beside(b, f));
    let short = AWAY_LINE * f.ppp - (a.at[1] - b.at[1]).abs();
    if short > 0.0 && ax < bx + bw && bx < ax + aw {
      let (up, down) = if a.at[1] <= b.at[1] { (a, b) } else { (b, a) };
      up.at[1] -= short / 2.0;
      down.at[1] += short / 2.0;
    }
  }
  v
}

/// A mark that points out of view: an arrowhead, every pixel at the share of it covered, and what it
/// points to in the rulers' face beside it, on the side that has the room.
fn away(out: &mut Vec<Rect4>, labels: &mut Vec<Label>, m: &AwayMark, focus: bool, f: &Field) {
  let c = mark_colour(m.kind, focus);
  let (s, [dx, dy], [cx, cy]) = (AWAY * f.ppp, m.dir, m.at);
  // the tip ahead, the two ends of its base behind at either side, a notch between them: twice as
  // long as it is wide, so that which way it points is seen at a glance
  let tip = (cx + dx * s, cy + dy * s);
  let base = |side: f32| (cx - dx * s * 0.6 - dy * s * 0.42 * side, cy - dy * s * 0.6 + dx * s * 0.42 * side);
  let (a, b, notch) = (base(1.0), base(-1.0), (cx - dx * s * 0.25, cy - dy * s * 0.25));
  let edge = |p: (f32, f32), q: (f32, f32), x: f32, y: f32| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
  let within = |t: [(f32, f32); 3], x: f32, y: f32| {
    let turn = edge(t[0], t[1], t[2].0, t[2].1).signum();
    (0..3).all(|k| edge(t[k], t[(k + 1) % 3], x, y) * turn >= 0.0)
  };
  let inside = |x: f32, y: f32| within([tip, a, notch], x, y) || within([tip, notch, b], x, y);
  let (x0, x1) = ((cx - s - 1.0).floor() as i32, (cx + s + 1.0).ceil() as i32);
  let (y0, y1) = ((cy - s - 1.0).floor() as i32, (cy + s + 1.0).ceil() as i32);
  const N: i32 = 4;
  for j in y0..y1 {
    for i in x0..x1 {
      let n = (0..N * N).filter(|k| inside(i as f32 + ((k % N) as f32 + 0.5) / N as f32, j as f32 + ((k / N) as f32 + 0.5) / N as f32)).count();
      if n > 0 {
        out.push(Rect4 { x: i as f32, y: j as f32, w: 1.0, h: 1.0, rgba: [c[0], c[1], c[2], c[3] * n as f32 / (N * N) as f32] });
      }
    }
  }
  labels.push(Label::new(Says::Place, &m.words, (beside(m, f).0, cy / f.ppp + 3.0), c));
}

/// The least a held place is framed at, in points across and down: a word a pixel high, or a tile
/// a pixel wide, is found by its frame.
const HELD_LEAST: f32 = 4.0;
/// The side of the padlock's square at a held place's corner, and of its padlock.
const HELD_LOCK: (f32, f32) = (14.0, 12.0);
/// How far in from the window's left edge, and under its strip, that square is kept: clear of the
/// rulers' ticks ([`Field::clear`]).
const HELD_CLEAR: f32 = 14.0;

/// An icon of the kit's at `px` device pixels a side, as runs of pixels a row covers alike: where each is,
/// how long, and how much of it is covered. Rasterized once a size.
fn glyph(name: &'static str, px: u32) -> std::sync::Arc<Vec<(u32, u32, u32, f32)>> {
  use std::sync::{Arc, Mutex};
  type Runs = Arc<Vec<(u32, u32, u32, f32)>>;
  static MADE: Mutex<Vec<((&'static str, u32), Runs)>> = Mutex::new(Vec::new());
  let mut made = MADE.lock().expect("lock poisoned");
  if let Some((_, r)) = made.iter().find(|m| m.0 == (name, px)) {
    return r.clone();
  }
  let mut runs: Vec<(u32, u32, u32, f32)> = Vec::new();
  if let Some(rgba) = super::icons::rasterize(name, px) {
    for y in 0..px {
      let mut x = 0;
      while x < px {
        let a = |x: u32| rgba[((y * px + x) * 4 + 3) as usize];
        let (from, v) = (x, a(x));
        while x < px && a(x) == v {
          x += 1;
        }
        if v > 0 {
          runs.push((from, y, x - from, v as f32 / 255.0));
        }
      }
    }
  }
  let r = Arc::new(runs);
  made.push(((name, px), r.clone()));
  r
}

/// The cells a panel is locked on (`.k-held`): a warm line of a point around them, just outside,
/// and on it, at its upper left corner, the padlock on a warm square of 14, kept in the window
/// under the strip while any of the cells are. A place too small to be seen is framed at
/// [`HELD_LEAST`] about its middle.
fn held(lit: &mut Vec<Rect4>, ink: &mut Vec<Rect4>, m: &HeldMark, f: &Field) {
  let Field { size, ppp, .. } = *f;
  let warm = rgba(Ink::hot(), 1.0);
  let t = ppp.round().max(1.0);
  let least = (HELD_LEAST * ppp).round();
  let wide = |a: f32, b: f32| {
    let short = least - (b - a);
    if short > 0.0 {
      let from = a - (short / 2.0).floor();
      (from, from + least)
    } else {
      (a, b)
    }
  };
  let ((x0, x1), (y0, y1)) = (wide(m.x0, m.x1), wide(m.y0, m.y1));
  fill(lit, x0 - t, y0 - t, x1 + t, y0, warm);
  fill(lit, x0 - t, y1, x1 + t, y1 + t, warm);
  fill(lit, x0 - t, y0, x0, y1, warm);
  fill(lit, x1, y0, x1 + t, y1, warm);
  if !m.shut {
    return;
  }
  let (side, glyph) = ((HELD_LOCK.0 * ppp).round(), (HELD_LOCK.1 * ppp).round());
  let clear = (f.clear * ppp).round();
  let left = (x0 - t).min(size[0] as f32 - side).max(clear);
  let top = (y0 - side).min(size[1] as f32 - side).max((f.top * ppp).round() + clear);
  fill(lit, left, top, left + side, top + side, warm);
  let (gx, gy) = (left + ((side - glyph) / 2.0).floor(), top + ((side - glyph) / 2.0).floor());
  let ground = rgba(Ink::bg(), 1.0);
  for &(x, y, n, a) in super::reticle::glyph("lock", glyph as u32).iter() {
    ink.push(Rect4 { x: gx + x as f32, y: gy + y as f32, w: n as f32, h: 1.0, rgba: [ground[0], ground[1], ground[2], a] });
  }
}

/// What is drawn over the cells and the overlays, in the order it is drawn: the wash over what is selected and over what is in hand, and the veils
/// under words that lie over the cells, neither of which has a halo; the frames about what is selected and in hand, the rulers' marks, their numbers, the frames of the cells panels are locked on (lit where the display can) with
/// their padlocks, the reticle and the marks of the cells the visuals are about, and the cursor's
/// frames, lit too while they are the focus's.
#[derive(Debug, Default)]
pub struct Marks {
  pub washes: Vec<Rect4>,
  /// the ground there, as strong as the colour given says: what lives under the words does not read through them, and over empty cells nothing is
  /// seen of it
  pub veils: Vec<Rect4>,
  pub frames: Vec<Rect4>,
  pub rulers: Vec<Rect4>,
  pub labels: Vec<Label>,
  pub held: Vec<Rect4>,
  pub padlocks: Vec<Rect4>,
  pub cursor: Vec<Rect4>,
  pub focus: Vec<Rect4>,
}

/// The rulers' marks and numbers and the cursor's marks of `d`, over a window of `size` device
/// pixels, `ppp` of them a point.
pub fn marks(d: &Marked, size: [u32; 2], ppp: f32) -> Marks {
  marks_on(d, &Field::window(size, ppp))
}

/// The same marks over `f`, from its upper left corner.
pub fn marks_on(d: &Marked, f: &Field) -> Marks {
  let mut m = Marks::default();
  let focus = d.focus;
  for b in &d.frames {
    boxed(&mut m, b, f);
  }
  if let Some(r) = &d.rulers {
    rulers(&mut m.rulers, &mut m.labels, r, f.size, f.ppp);
  }
  // (what is picked is lit, as a held place is)
  for c in &d.cells {
    framed(if c.kind == MarkKind::Picked { &mut m.held } else { &mut m.cursor }, c, focus, f.ppp);
  }
  for h in &d.held {
    held(&mut m.held, &mut m.padlocks, h, f);
  }
  for a in parted(&d.away, f) {
    away(&mut m.cursor, &mut m.labels, &a, focus, f);
  }
  if let Some(r) = &d.reticle {
    reticle(&mut m.cursor, r, f);
  }
  if let Some(k) = &d.flag {
    flag(&mut m, k, focus, f);
  }
  if let Some(c) = &d.cursor {
    cursor(if focus { &mut m.focus } else { &mut m.cursor }, c, focus, d.rulers.is_some(), f);
  }
  m
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_mark_that_points_out_of_view_is_heavier_behind_its_tip_whichever_way_it_points() {
    let f = Field::window([400, 400], 1.0);
    for deg in (0..360).step_by(15) {
      let (dy, dx) = (deg as f32).to_radians().sin_cos();
      let m = AwayMark { at: [200.0, 200.0], dir: [dx, dy], kind: MarkKind::Cursor, words: "x 1, y 2".into() };
      let (mut q, mut l) = (Vec::new(), Vec::new());
      away(&mut q, &mut l, &m, true, &f);
      // along the way it points: as far ahead as its tip, and as far beside as its base
      let along = |r: &Rect4| ((r.x + 0.5 - 200.0) * dx + (r.y + 0.5 - 200.0) * dy, (r.x + 0.5 - 200.0) * dy - (r.y + 0.5 - 200.0) * dx);
      let (mut far, mut wide, mut back) = (0.0f32, 0.0f32, 0.0f32);
      for r in &q {
        let (a, b) = along(r);
        (far, wide, back) = (far.max(a), wide.max(b.abs()), back.max(-a));
      }
      assert!((7.0..=9.6).contains(&far) && (2.5..=5.0).contains(&wide) && (4.0..=6.6).contains(&back), "{deg}: {far} ahead, {back} behind, {wide} beside");
      // its words clear of it, in the window
      let w = FIGURE * 8.0;
      assert!(l[0].x >= 4.0 && l[0].x + w <= 396.0 && (l[0].x > 200.0 + 9.0 || l[0].x + w < 200.0 - 9.0), "{deg}: {:?}", l[0]);
    }
    // at the window's edges the words stay in it
    for x in [6.0, 394.0] {
      let m = AwayMark { at: [x, 200.0], dir: [if x < 200.0 { -1.0 } else { 1.0 }, 0.0], kind: MarkKind::Picked, words: "x -1234567, y -7654321".into() };
      let (mut q, mut l) = (Vec::new(), Vec::new());
      away(&mut q, &mut l, &m, true, &f);
      assert!(l[0].x >= 4.0 && l[0].x + FIGURE * 22.0 <= 396.5, "{:?}", l[0]);
    }
  }

  #[test]
  fn two_marks_that_point_the_same_way_stand_a_line_apart_and_others_where_they_are() {
    let mark = |x: f32, y: f32, dx: f32, kind| AwayMark { at: [x, y], dir: [dx, 0.0], kind, words: "x 545, y 300".into() };
    for ppp in [1.0, 1.25, 2.0] {
      let f = Field::window([800, 800], ppp);
      let ys = |a: AwayMark, b: AwayMark| {
        let v = parted(&[a, b], &f);
        [v[0].at[1] / ppp, v[1].at[1] / ppp]
      };
      let (cursor, picked) = (MarkKind::Cursor, MarkKind::Picked);
      // over one another, either first, or on the very same place
      for (y, z) in [(400.0, 403.0), (403.0, 400.0), (400.0, 400.0)] {
        let [a, b] = ys(mark(700.0, y, 1.0, cursor), mark(700.0, z, 1.0, picked));
        assert!(((a - b).abs() - AWAY_LINE).abs() < 0.01 && (a <= b) == (y <= z), "{a}, {b} at {ppp}");
        assert!(((a + b) / 2.0 - (y + z) / 2.0 / ppp).abs() < 0.01, "about where they were");
      }
      // far enough, or beside one another, or at the two sides of the window: as they are
      for (a, b) in [(mark(700.0, 400.0, 1.0, cursor), mark(700.0, 400.0 + AWAY_LINE * ppp, 1.0, picked)), (mark(700.0, 400.0, 1.0, cursor), mark(100.0, 402.0, -1.0, picked))] {
        assert_eq!(parted(&[a.clone(), b.clone()], &f), [a, b]);
      }
    }
  }
}
