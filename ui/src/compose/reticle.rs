//! The cell cursor and the rulers as the main window's drawing has them (ui/spec.html, Anatomy of
//! the window: the universe; the drawing's callout 3): the cell framed, and the word of 32 cells
//! it lies in, in the focus colour; a reticle about the cell, its rings turning; along the
//! window's top edge, under the strip, and down its left edge, a ruler in cells, the cursor marked
//! on both. Drawn as the overlays are, in squares of device pixels each at its share of coverage,
//! over the cells and the overlays and under the chrome.

use egui::Color32;

use super::{overlay::Rect4, theme::Ink};
use crate::{
  app::scene::{CursorMark, Dynamic, Rulers},
  layout::STRIP,
};

/// A ruler's number, where the renderer writes it: in points, `x` and `y` the start of its
/// baseline; `up`, turned a quarter against the clock (the left ruler's), its baseline then
/// running up the screen from `(x, y)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
  pub text: String,
  pub x: f32,
  pub y: f32,
  pub up: bool,
  pub rgba: [f32; 4],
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
    Ring { r: 46.0, width: 1.0, rgba: rgba(Ink::chrome2(), 0.9), dash: Some((1.0, 9.0)), arcs: &[], period: 40.0, back: true },
  ]
}

/// How much larger than drawn the reticle is about a cell `cell` device pixels a side: as drawn
/// while its inner ring clears the cell's corners by 8 points, else as much larger as it takes
/// (at 64 pixels a cell the drawing's rings would lie inside the cell).
fn grown(cell: f32, ppp: f32) -> f32 {
  ((cell * std::f32::consts::FRAC_1_SQRT_2 + 8.0 * ppp) / (24.0 * ppp)).max(1.0)
}

/// The reticle about `(cx, cy)` (a cell `cell` device pixels a side), every pixel its rings cross
/// at the share of it they cover.
fn reticle(out: &mut Vec<Rect4>, cx: f32, cy: f32, cell: f32, turn: f32, size: [u32; 2], ppp: f32) {
  let rings = rings();
  let g = grown(cell, ppp);
  let reach = (46.0 * g + 1.0) * ppp + 1.0;
  let (x0, x1) = ((cx - reach).floor().max(0.0) as i32, ((cx + reach).ceil() as i32).min(size[0] as i32));
  let (y0, y1) = ((cy - reach).floor().max(0.0) as i32, ((cy + reach).ceil() as i32).min(size[1] as i32));
  let tau = std::f32::consts::TAU;
  let turned: Vec<f32> = rings.iter().map(|r| tau * (turn / r.period).fract() * if r.back { -1.0 } else { 1.0 }).collect();
  for j in y0..y1 {
    for i in x0..x1 {
      let (dx, dy) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
      let d = (dx * dx + dy * dy).sqrt();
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
    // the number 4 points right of its tick, its baseline 11 under the strip; none where the
    // left ruler's would meet it
    if let Some(text) = &k.label {
      let x = k.px / ppp + 4.0;
      if x >= 16.0 {
        labels.push(Label { text: text.clone(), x, y: STRIP + 11.0, up: false, rgba: ink });
      }
    }
  }
  for k in &r.left {
    if k.px < top + t {
      continue;
    }
    let len = if k.label.is_some() { 12.0 } else { 4.0 } * ppp;
    fill(out, t, k.px, len, k.px + t, if k.label.is_some() { long } else { short });
    // turned, its baseline 10 points in, ending 4 points over its tick; none that would reach
    // into the top ruler (a figure of the numbers' face is some 4.6 points)
    if let Some(text) = &k.label {
      let y = k.px / ppp - 4.0;
      if y - 4.6 * text.chars().count() as f32 >= STRIP + 16.0 {
        labels.push(Label { text: text.clone(), x: 10.0, y, up: true, rgba: ink });
      }
    }
  }
}

/// The cursor: its marks on the rulers (where they are shown), the reticle, the word's frame and
/// the cell's.
fn cursor(out: &mut Vec<Rect4>, m: &CursorMark, on_rulers: bool, size: [u32; 2], ppp: f32) {
  let a = rgba(Ink::accent(), 1.0);
  let [x, y, w, h] = m.cell;
  let (cx, cy) = (x + w / 2.0, y + h / 2.0);
  if on_rulers {
    let top = STRIP * ppp;
    fill(out, cx - ppp, top, cx + ppp, top + 13.0 * ppp, a);
    fill(out, 0.0, cy - ppp, 13.0 * ppp, cy + ppp, a);
  }
  reticle(out, cx, cy, w.max(h), m.turn, size, ppp);
  // the word framed 3.5 points out at its ends and 4 above and below, a line of a point
  let [wx, wy, ww, wh] = m.word;
  stroke(out, wx - 3.5 * ppp, wy - 4.0 * ppp, wx + ww + 3.5 * ppp, wy + wh + 4.0 * ppp, ppp, a);
  // the cell framed two points out, a line of a point and a half
  stroke(out, x - 2.0 * ppp, y - 2.0 * ppp, x + w + 2.0 * ppp, y + h + 2.0 * ppp, 1.5 * ppp, a);
}

/// What is drawn over the cells and the overlays, in the order it is drawn: the rulers' marks,
/// their numbers, the cursor's marks.
#[derive(Debug, Default)]
pub struct Marks {
  pub rulers: Vec<Rect4>,
  pub labels: Vec<Label>,
  pub cursor: Vec<Rect4>,
}

/// The rulers' marks and numbers and the cursor's marks of `d`, over a target of `size` device
/// pixels, `ppp` of them a point.
pub fn marks(d: &Dynamic, size: [u32; 2], ppp: f32) -> Marks {
  let mut m = Marks::default();
  if let Some(r) = &d.rulers {
    rulers(&mut m.rulers, &mut m.labels, r, size, ppp);
  }
  if let Some(c) = &d.cursor {
    cursor(&mut m.cursor, c, d.rulers.is_some(), size, ppp);
  }
  m
}
