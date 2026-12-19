//! The dial (ui/spec.html, Probe and instruments: The dial; the main window's drawing, its
//! callout 5): its geometry in the drawing's units, a box of 320 with the dial about its middle,
//! and its moving parts — the band, the notch, the needle, the inner ring and the ring that turns —
//! in squares of device pixels, each at its share of coverage, as the reticle is drawn. What of it
//! stands (the disc, the scale and its names, the words) is the chrome's.

use super::theme::Ink;
use crate::app::scene::DialDraw;

/// The drawing's box: the dial's picture is this many units a side.
pub const BOX: f32 = 320.0;
/// The scale's radius.
pub const R: f32 = 105.0;
/// The angles of the scale's ends, in degrees clockwise from three o'clock: three quarters of a
/// turn from the lower left, by the top, to the lower right.
pub const A0: f32 = 135.0;
pub const A1: f32 = 405.0;

/// Where a share of the scale (`scene::dial_share`) stands, in degrees.
pub fn angle(share: f32) -> f32 {
  A0 + (A1 - A0) * share.clamp(0.0, 1.0)
}

/// A square of device pixels at its colour (sRGB, its alpha the coverage) and light (past 1, lit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
  pub rect: [f32; 4],
  pub rgba: [f32; 4],
  pub light: f32,
}

fn rgba(c: egui::Color32, a: f32) -> [f32; 4] {
  [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, a]
}

fn srgb(c: [u8; 3], a: f32) -> [f32; 4] {
  [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a]
}

/// How much of `[a, b]` lies in `[lo, hi]`.
fn overlap(a: f32, b: f32, lo: f32, hi: f32) -> f32 {
  (b.min(hi) - a.max(lo)).max(0.0)
}

/// How much of a pixel `d` from the centre at the angle `phi` (radians, clockwise from three
/// o'clock) an arc from `from` to `to` (radians, `from` < `to`) covers along it: the pixel's width
/// along the circle through it against the arc's length on that circle, butt ends.
fn along_arc(phi: f32, d: f32, from: f32, to: f32) -> f32 {
  let tau = std::f32::consts::TAU;
  // (the pixel's angle in the turn that starts at `from`, and the turn before, for a pixel that
  // straddles the start)
  let p = from + (phi - from).rem_euclid(tau);
  [p, p - tau].iter().map(|&p| overlap(p * d - 0.5, p * d + 0.5, from * d, to * d)).sum::<f32>().min(1.0)
}

/// A pen of squares: each pixel of a row at its share, the whole ones of a colour side by side as
/// one square.
struct Pen<'a> {
  out: &'a mut Vec<Mark>,
  light: f32,
  run: Option<(i32, i32, i32, [f32; 4])>,
}

impl Pen<'_> {
  fn pixel(&mut self, i: i32, j: i32, c: [f32; 4], cover: f32) {
    if cover >= 0.999 {
      if let Some((_, e, row, col)) = &mut self.run {
        if *row == j && *e == i && *col == c {
          *e = i + 1;
          return;
        }
      }
      self.flush();
      self.run = Some((i, i + 1, j, c));
      return;
    }
    self.flush();
    if cover * c[3] > 0.003 {
      self.out.push(Mark { rect: [i as f32, j as f32, 1.0, 1.0], rgba: [c[0], c[1], c[2], c[3] * cover], light: self.light });
    }
  }
  fn flush(&mut self) {
    if let Some((s, e, j, c)) = self.run.take() {
      self.out.push(Mark { rect: [s as f32, j as f32, (e - s) as f32, 1.0], rgba: c, light: self.light });
    }
  }
}

/// Each pixel of the ring between `r0` and `r1` about `(cx, cy)` (device pixels), at what `at`
/// gives it from where it is (its offset from the centre): a colour and how much of it is covered.
fn ring(out: &mut Vec<Mark>, (cx, cy): (f32, f32), r0: f32, r1: f32, light: f32, at: impl Fn(f32, f32) -> Option<([f32; 4], f32)>) {
  let (ri, ro) = ((r0 - 1.0).max(0.0), r1 + 1.0);
  let mut pen = Pen { out, light, run: None };
  for j in (cy - ro).floor() as i32..(cy + ro).ceil() as i32 {
    let dy = j as f32 + 0.5 - cy;
    if dy.abs() > ro {
      continue;
    }
    let xo = (ro * ro - dy * dy).max(0.0).sqrt();
    let xi = if dy.abs() < ri { (ri * ri - dy * dy).sqrt() } else { 0.0 };
    // the row's stretch across the ring: two, where it passes through the hole
    let spans = if xi > 1.0 {
      [((cx - xo).floor() as i32, (cx - xi).ceil() as i32), ((cx + xi).floor() as i32, (cx + xo).ceil() as i32)]
    } else {
      [((cx - xo).floor() as i32, (cx + xo).ceil() as i32), (0, 0)]
    };
    for (a, b) in spans {
      for i in a..b {
        match at(i as f32 + 0.5 - cx, dy) {
          Some((c, cover)) => pen.pixel(i, j, c, cover),
          None => pen.flush(),
        }
      }
      pen.flush();
    }
  }
  pen.flush();
}

/// A line out from the centre at `deg`, from `r0` to `r1` and `w` wide (device pixels), butt ends.
#[allow(clippy::too_many_arguments)]
fn spoke(out: &mut Vec<Mark>, (cx, cy): (f32, f32), deg: f32, r0: f32, r1: f32, w: f32, c: [f32; 4], light: f32) {
  let (s, k) = deg.to_radians().sin_cos();
  let ends = [(cx + r0 * k, cy + r0 * s), (cx + r1 * k, cy + r1 * s)];
  let reach = w / 2.0 + 1.0;
  let (x0, x1) = (ends[0].0.min(ends[1].0) - reach, ends[0].0.max(ends[1].0) + reach);
  let (y0, y1) = (ends[0].1.min(ends[1].1) - reach, ends[0].1.max(ends[1].1) + reach);
  let mut pen = Pen { out, light, run: None };
  for j in y0.floor() as i32..y1.ceil() as i32 {
    for i in x0.floor() as i32..x1.ceil() as i32 {
      let (dx, dy) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
      let (along, across) = (dx * k + dy * s, dy * k - dx * s);
      pen.pixel(i, j, c, overlap(along - 0.5, along + 0.5, r0, r1) * overlap(across - 0.5, across + 0.5, -w / 2.0, w / 2.0));
    }
    pen.flush();
  }
}

/// The dial's moving parts, drawn about the middle of `rect` (points; its side the drawing's box
/// at its scale), `ppp` device pixels a point: the ring that turns, the band with the notch and
/// the needle over it, and the inner ring where it is shown.
pub fn marks(d: &DialDraw, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = ring_marks(d.turn, rect, ppp);
  out.extend(part_marks(d, rect, ppp));
  out
}

/// The centre of the dial in `rect` and the device pixels a unit of the drawing.
fn frame(rect: egui::Rect, ppp: f32) -> ((f32, f32), f32) {
  ((rect.center().x * ppp, rect.center().y * ppp), rect.width().min(rect.height()) / BOX * ppp)
}

/// The ring that turns, `turn` degrees on: a mark every 9°, longer every 45°, and a warm arc.
pub fn ring_marks(turn: f32, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  // (a hairline is a pixel at every size)
  let (c, u) = frame(rect, ppp);
  let tau = std::f32::consts::TAU;
  let turn = turn.to_radians();
  let tick = rgba(Ink::chrome(), 0.8);
  let hot = rgba(Ink::hot(), 1.0);
  let step = 9f32.to_radians();
  ring(&mut out, c, 136.0 * u, 142.0 * u, 1.0, |dx, dy| {
    let dist = (dx * dx + dy * dy).sqrt();
    let phi = dy.atan2(dx) - turn;
    let k = (phi / step).round();
    let off = (phi - k * step + tau / 2.0).rem_euclid(tau) - tau / 2.0;
    let across = dist * off.sin();
    let long = (k as i32).rem_euclid(5) == 0;
    let r1 = if long { 142.0 } else { 139.0 } * u;
    let cover = overlap(across - 0.5, across + 0.5, -0.5, 0.5) * overlap(dist - 0.5, dist + 0.5, 136.0 * u, r1);
    (cover > 0.0).then_some((tick, cover))
  });
  let hw = 1.5 * u;
  ring(&mut out, c, 139.0 * u - hw, 139.0 * u + hw, 1.0, |dx, dy| {
    let dist = (dx * dx + dy * dy).sqrt();
    let cover = overlap(dist - 0.5, dist + 0.5, 139.0 * u - hw, 139.0 * u + hw) * along_arc(dy.atan2(dx) - turn, dist, 250f32.to_radians(), 292f32.to_radians());
    (cover > 0.0).then_some((hot, cover))
  });
  out
}

/// The band, the notch and the needle, and the inner ring where it is shown.
pub fn part_marks(d: &DialDraw, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  let (c, u) = frame(rect, ppp);
  let tau = std::f32::consts::TAU;
  // the band, from the scale's start to the rate had, in the engine's colour
  let had = angle(d.had);
  if d.had > 0.0 {
    let (rb, hw) = ((R - 9.0) * u, 3.5 * u);
    let col = srgb(d.engine, 1.0);
    ring(&mut out, c, rb - hw, rb + hw, 1.0, |dx, dy| {
      let dist = (dx * dx + dy * dy).sqrt();
      let cover = overlap(dist - 0.5, dist + 0.5, rb - hw, rb + hw) * along_arc(dy.atan2(dx), dist, A0.to_radians(), had.to_radians());
      (cover > 0.0).then_some((col, cover))
    });
  }
  // the notch where the first run stood, cut across the band in the ground's colour
  if let Some(f) = d.first {
    spoke(&mut out, c, angle(f), (R - 13.5) * u, (R - 4.5) * u, 2.0 * u, rgba(Ink::bg(), 1.0), 1.0);
  }
  // the needle, in the glow's colour, lit
  spoke(&mut out, c, had, (R - 24.0) * u, (R + 12.0) * u, 2.0 * u, rgba(Ink::glow(), 1.0), d.light.max(1.0));
  // the inner ring: a mark a second, the newest at the scale's end, in the colour of what held the
  // state then; what holds it now at four fifths, a second before the pattern dim
  if !d.held.is_empty() {
    let (ri, hw) = ((R - 29.0) * u, 2.0 * u);
    let n = d.held.len() as f32;
    let dim = rgba(Ink::chrome(), 0.5);
    let cols: Vec<[f32; 4]> = d.held.iter().map(|h| h.map_or(dim, |(c, now)| srgb(c, if now { 0.8 } else { 1.0 }))).collect();
    let (a0, a1) = (A0.to_radians(), A1.to_radians());
    ring(&mut out, c, ri - hw, ri + hw, 1.0, |dx, dy| {
      let dist = (dx * dx + dy * dy).sqrt();
      let radial = overlap(dist - 0.5, dist + 0.5, ri - hw, ri + hw);
      if radial <= 0.0 {
        return None;
      }
      // (the pixel's place along the scale, as a share, and the mark it is nearest)
      let phi = a0 + (dy.atan2(dx) - a0).rem_euclid(tau);
      let k = (((phi - a0) / (a1 - a0)) * n).floor().clamp(0.0, n - 1.0) as usize;
      let (from, to) = (a0 + (a1 - a0) * (k as f32 + 0.12) / n, a0 + (a1 - a0) * (k as f32 + 0.88) / n);
      let cover = radial * along_arc(dy.atan2(dx), dist, from, to);
      (cover > 0.0).then_some((cols[k], cover))
    });
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn draw(had: f32) -> DialDraw {
    DialDraw { had, first: Some(0.25), engine: [0xE6, 0x9F, 0x00], held: vec![None; 60], turn: 0.0, light: 1.0 }
  }

  /// The coverage the marks give a pixel of a colour.
  fn at(m: &[Mark], x: f32, y: f32, c: [f32; 3]) -> f32 {
    m.iter()
      .filter(|k| (k.rgba[0] - c[0]).abs() < 0.01 && (k.rgba[1] - c[1]).abs() < 0.01 && (k.rgba[2] - c[2]).abs() < 0.01)
      .filter(|k| x >= k.rect[0] && x < k.rect[0] + k.rect[2] && y >= k.rect[1] && y < k.rect[1] + k.rect[3])
      .map(|k| k.rgba[3])
      .sum()
  }

  #[test]
  fn the_band_ends_where_the_rate_stands_and_the_needle_crosses_its_end() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(BOX, BOX));
    let orange = [0xE6 as f32 / 255.0, 0x9F as f32 / 255.0, 0.0];
    let m = marks(&draw(0.5), rect, 1.0);
    // half the scale is the top of the dial: the band runs on its circle up to it and no further
    let on = |deg: f32| {
      let (s, k) = deg.to_radians().sin_cos();
      (160.0 + (R - 9.0) * k, 160.0 + (R - 9.0) * s)
    };
    let (x, y) = on(200.0);
    assert!(at(&m, x, y, orange) > 0.99, "the band at 200°");
    let (x, y) = on(300.0);
    assert!(at(&m, x, y, orange) < 0.01, "no band past the rate's 270°");
    let glow = rgba(Ink::glow(), 1.0);
    assert!(at(&m, 160.0, 160.0 - R, [glow[0], glow[1], glow[2]]) > 0.5, "the needle at the top, on the scale's circle");
  }

  #[test]
  fn whole_pixels_of_a_colour_side_by_side_are_one_square() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(BOX, BOX));
    let m = marks(&draw(1.0), rect, 1.0);
    assert!(m.iter().any(|k| k.rect[2] >= 4.0), "the band's whole pixels in runs");
    assert!(m.len() < 6000, "{} squares", m.len());
  }
}
