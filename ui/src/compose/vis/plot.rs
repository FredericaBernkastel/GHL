//! A chart's axes as the visuals' drawings draw them (`V.plot` of ui/tools/vis/vis.js): a frame of
//! `w` × `h` points whose plot stands `l`, `r`, `t` and `b` in from its sides, a scale an axis
//! (linear or logarithmic), its ticks with their words, a grid at the ticks (`.k-c-grid`, dashed)
//! and at the minor values (`.v-minor`, dotted), the axes' own lines (`.v-axis`) and their labels
//! (`.k-tag`). The marks are the caller's, in the plot's scales ([`Plot::x`], [`Plot::y`]).
//!
//! The grid lies under the chart's vector marks ([`Pen::fill_under`]), as a drawing's grid lies
//! under its lines; the axes' lines and words over them.

use egui::epaint::{pos2, Color32, PathShape, Shape, Stroke};

use super::{rgba, Pen, CAP, CAP_LINE};
use crate::compose::{chrome::FaceId, theme::Ink};

/// How a tick's value is written.
#[derive(Clone, Debug, PartialEq)]
pub enum Fmt {
  /// grouped by thousands (`V.n`)
  Group,
  /// a power of ten: as a number below 10⁴, as ten raised from there (`V.ten`)
  Ten,
  /// a power of two, raised (`V.two`)
  Two,
  /// the words given, a tick each
  Words(Vec<String>),
}

impl Fmt {
  /// The words of tick `k`, of value `v`.
  pub fn words(&self, k: usize, v: f64) -> String {
    match self {
      Fmt::Group => crate::app::values::group(v.round() as u64),
      Fmt::Ten => {
        let e = v.log10().round() as i32;
        if e < 4 {
          crate::app::values::group(v.round() as u64)
        } else {
          format!("10{}", raised(e))
        }
      }
      Fmt::Two => format!("2{}", raised(v.log2().round() as i32)),
      Fmt::Words(w) => w.get(k).cloned().unwrap_or_default(),
    }
  }
}

/// An exponent in raised digits (`⁵`), which the pen sets smaller and higher.
pub fn raised(e: i32) -> String {
  const R: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
  let s: String = e.unsigned_abs().to_string().chars().map(|c| R[c.to_digit(10).unwrap_or(0) as usize]).collect();
  if e < 0 {
    format!("⁻{s}")
  } else {
    s
  }
}

/// One axis of a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
  pub min: f64,
  pub max: f64,
  pub log: bool,
  pub ticks: Vec<f64>,
  pub minor: Vec<f64>,
  pub fmt: Fmt,
  pub label: Option<String>,
  /// a grid line at every tick (`grid: false` in the drawings leaves it out)
  pub grid: bool,
  /// the last tick's words centred on it rather than ending there (`open`)
  pub open: bool,
}

impl Axis {
  pub fn linear(min: f64, max: f64, ticks: Vec<f64>) -> Axis {
    Axis { min, max, log: false, ticks, minor: Vec::new(), fmt: Fmt::Group, label: None, grid: true, open: false }
  }
  /// A logarithmic axis from `min` to `max` with its decades as ticks (and, `fine`, the values
  /// between them as minor lines), each written as `V.ten` writes it.
  pub fn decades(min: f64, max: f64, fine: bool) -> Axis {
    let (major, minor) = decades(min, max);
    Axis { min, max, log: true, ticks: major, minor: if fine { minor } else { Vec::new() }, fmt: Fmt::Ten, label: None, grid: true, open: false }
  }
  pub fn label(mut self, l: &str) -> Axis {
    self.label = Some(l.to_string());
    self
  }
  pub fn fmt(mut self, f: Fmt) -> Axis {
    self.fmt = f;
    self
  }
  /// Where `v` lies along `len`, as a share from the axis's start (0) to its end (1).
  fn at(&self, v: f64) -> f64 {
    if self.log {
      let v = v.max(self.min);
      (v.log10() - self.min.log10()) / (self.max.log10() - self.min.log10())
    } else {
      (v - self.min) / (self.max - self.min)
    }
  }
}

/// The ticks of a logarithmic axis from `lo` to `hi`: the powers of ten, and between them 2 to 9
/// (`V.decades`).
pub fn decades(lo: f64, hi: f64) -> (Vec<f64>, Vec<f64>) {
  let (mut major, mut minor) = (Vec::new(), Vec::new());
  let mut e = (lo.log10() - 1e-9).ceil() as i32;
  while 10f64.powi(e) <= hi * 1.0000001 {
    major.push(10f64.powi(e));
    e += 1;
  }
  let mut e = lo.log10().floor() as i32;
  while 10f64.powi(e) < hi {
    for m in 2..10 {
      let v = m as f64 * 10f64.powi(e);
      if v > lo && v < hi {
        minor.push(v);
      }
    }
    e += 1;
  }
  (major, minor)
}

/// A chart's frame and scales: its top left at `(x0, y0)` in points, `w` × `h`, the plot `l`, `r`,
/// `t`, `b` in from its sides.
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
  pub x0: f32,
  pub y0: f32,
  pub w: f32,
  pub h: f32,
  pub l: f32,
  pub t: f32,
  pub pw: f32,
  pub ph: f32,
  pub xa: Axis,
  pub ya: Axis,
}

/// How text stands on its point: its start, its middle or its end there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
  Start,
  Middle,
  End,
}

impl Plot {
  #[allow(clippy::too_many_arguments, reason = "a chart's frame, as the drawings give it")]
  pub fn new(x0: f32, y0: f32, w: f32, h: f32, l: f32, r: f32, t: f32, b: f32, xa: Axis, ya: Axis) -> Plot {
    Plot { x0, y0, w, h, l, t, pw: w - l - r, ph: h - t - b, xa, ya }
  }
  /// The x of value `v`, in points.
  pub fn x(&self, v: f64) -> f32 {
    self.x0 + self.l + (self.xa.at(v) as f32) * self.pw
  }
  /// The y of value `v`, in points (upwards).
  pub fn y(&self, v: f64) -> f32 {
    self.y0 + self.t + self.ph - (self.ya.at(v) as f32) * self.ph
  }
  /// The plot's left, right, top and bottom, in points.
  pub fn left(&self) -> f32 {
    self.x0 + self.l
  }
  pub fn right(&self) -> f32 {
    self.x0 + self.l + self.pw
  }
  pub fn top(&self) -> f32 {
    self.y0 + self.t
  }
  pub fn bottom(&self) -> f32 {
    self.y0 + self.t + self.ph
  }

  /// The axes: their grid (dashed at the ticks, dotted at the minor values) under the chart's
  /// vector marks, their lines and their words over them, as a drawing layers its grid, its marks
  /// and its axes.
  pub fn axes(&self, pen: &mut Pen) {
    let (l, t, pw, ph) = (self.left(), self.top(), self.pw, self.ph);
    // the minor values: dotted (1 on, 3 off), the chrome at .16
    let mut minor = rgba(Ink::chrome());
    minor[3] *= 0.16;
    for &v in &self.xa.minor {
      vline(pen, self.x(v), t, t + ph, Some((1.0, 3.0)), minor, true);
    }
    for &v in &self.ya.minor {
      hline(pen, l, l + pw, self.y(v), Some((1.0, 3.0)), minor, true);
    }
    // the grid at the ticks: dashed (2 on, 4 off), the chrome at .28; on whole pixels
    let mut grid = rgba(Ink::chrome());
    grid[3] *= 0.28;
    let mut axis = rgba(Ink::chrome());
    axis[3] *= 0.8;
    for (k, &v) in self.xa.ticks.iter().enumerate() {
      let x = self.x(v).round() + 0.5;
      if self.xa.grid {
        vline(pen, x, t, t + ph, Some((2.0, 4.0)), grid, true);
      }
      vline(pen, x, t + ph, t + ph + 4.0, None, axis, false);
      let anchor = if v == self.xa.max && !self.xa.open {
        Anchor::End
      } else if v == self.xa.min {
        Anchor::Start
      } else {
        Anchor::Middle
      };
      text(pen, &self.xa.fmt.words(k, v), x, t + ph + 15.0, anchor, Ink::ink2());
    }
    for (k, &v) in self.ya.ticks.iter().enumerate() {
      let y = self.y(v).round() + 0.5;
      if self.ya.grid {
        hline(pen, l, l + pw, y, Some((2.0, 4.0)), grid, true);
      }
      hline(pen, l - 4.0, l, y, None, axis, false);
      text(pen, &self.ya.fmt.words(k, v), l - 7.0, y + 3.5, Anchor::End, Ink::ink2());
    }
    // the axes' own lines: along the bottom, half a pixel under it, and up the left
    hline(pen, l, l + pw, t + ph + 0.5, None, axis, false);
    vline(pen, l - 0.5, t, t + ph, None, axis, false);
    if let Some(lab) = &self.xa.label {
      tag(pen, lab, l + pw, self.y0 + self.h - 1.0, Anchor::End);
    }
    if let Some(lab) = &self.ya.label {
      tag(pen, lab, l, t - 6.0, Anchor::Start);
    }
  }
}

/// A line of one pixel across, its middle at `y`, from `x0` to `x1` (as SVG strokes a path of
/// width 1): dashed from `x0` where `dash` (on, off) is given; under the vector marks or over them.
pub fn hline(pen: &mut Pen, x0: f32, x1: f32, y: f32, dash: Option<(f32, f32)>, c: [f32; 4], under: bool) {
  let (on, off) = dash.unwrap_or((x1 - x0, 0.0));
  let mut s = x0;
  while s < x1 {
    let e = (s + on).min(x1);
    if under {
      pen.fill_under(s, y - 0.5, e - s, 1.0, c, 1.0);
    } else {
      pen.fill(s, y - 0.5, e - s, 1.0, c, 1.0);
    }
    if off <= 0.0 {
      break;
    }
    s += on + off;
  }
}

/// A line of one pixel down, its middle at `x`, from `y0` to `y1` ([`hline`]).
pub fn vline(pen: &mut Pen, x: f32, y0: f32, y1: f32, dash: Option<(f32, f32)>, c: [f32; 4], under: bool) {
  let (on, off) = dash.unwrap_or((y1 - y0, 0.0));
  let mut s = y0;
  while s < y1 {
    let e = (s + on).min(y1);
    if under {
      pen.fill_under(x - 0.5, s, 1.0, e - s, c, 1.0);
    } else {
      pen.fill(x - 0.5, s, 1.0, e - s, c, 1.0);
    }
    if off <= 0.0 {
      break;
    }
    s += on + off;
  }
}

/// A polyline through points, `width` points thick, as a vector mark lit at `light`.
pub fn polyline(shapes: &mut Vec<Shape>, styles: &mut Vec<super::net::Style>, pts: Vec<egui::Pos2>, width: f32, c: [f32; 4], light: f32) {
  if pts.len() < 2 {
    return;
  }
  shapes.push(Shape::Path(PathShape::line(pts, Stroke::new(width, Color32::WHITE))));
  styles.push((c, light));
}

/// A series against a plot's axes as the lowest and the highest value of every pixel column it
/// covers, as the drawings draw a long one (`V.hull`): `f(i)` for `i` in `i0..=i1`, at x `px(i)`.
pub fn hull(px: &dyn Fn(f64) -> f32, py: &dyn Fn(f64) -> f32, i0: u64, i1: u64, f: &dyn Fn(u64) -> f64) -> Vec<egui::Pos2> {
  let mut out = Vec::new();
  let (mut cx, mut lo, mut hi, mut a, mut b) = (None::<f32>, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
  let flush = |out: &mut Vec<egui::Pos2>, cx: Option<f32>, lo: f32, hi: f32, a: f32, b: f32| {
    if let Some(x) = cx {
      out.push(pos2(x, a));
      if lo != hi {
        out.push(pos2(x, lo));
        out.push(pos2(x, hi));
        out.push(pos2(x, b));
      }
    }
  };
  for i in i0..=i1 {
    let x = px(i as f64).round();
    let y = py(f(i));
    if Some(x) != cx {
      flush(&mut out, cx, lo, hi, a, b);
      cx = Some(x);
      lo = y;
      hi = y;
      a = y;
    }
    lo = lo.min(y);
    hi = hi.max(y);
    b = y;
  }
  flush(&mut out, cx, lo, hi, a, b);
  out
}

/// A caption's words set as SVG sets `text.k-cap`: its baseline at `base`, anchored at `x`.
pub fn text(pen: &mut Pen, s: &str, x: f32, base: f32, anchor: Anchor, color: Color32) -> f32 {
  let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, s);
  let x = match anchor {
    Anchor::Start => x,
    Anchor::Middle => x - w / 2.0,
    Anchor::End => x - w,
  };
  pen.text_at(FaceId::VisCap, FaceId::VisCapNum, s, x, base, false, color)
}

/// A tag set as SVG sets `text.k-tag` (capitals spaced by .06 em, the third ink): its baseline at
/// `base`, anchored at `x`.
pub fn tag(pen: &mut Pen, s: &str, x: f32, base: f32, anchor: Anchor) {
  let up = s.to_uppercase();
  let w = pen.width(FaceId::VisCap, &up, CAP * 0.06);
  let x = match anchor {
    Anchor::Start => x,
    Anchor::Middle => x - w / 2.0,
    Anchor::End => x - w,
  };
  let top = base - pen.baseline(FaceId::VisCap, 0.0, CAP_LINE);
  pen.tag(&up, x, top, Ink::ink3());
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn decades_are_the_powers_of_ten_and_the_values_between() {
    let (major, minor) = decades(1.0, 1e5);
    assert_eq!(major, vec![1.0, 10.0, 100.0, 1000.0, 1e4, 1e5]);
    assert_eq!(minor.len(), 8 * 5);
    assert_eq!(minor[0], 2.0);
    assert_eq!(Fmt::Ten.words(0, 1e4), "10⁴");
    assert_eq!(Fmt::Ten.words(0, 1000.0), "1,000");
  }

  #[test]
  fn a_plots_scales_run_from_its_corner() {
    let p = Plot::new(10.0, 20.0, 200.0, 100.0, 38.0, 10.0, 16.0, 30.0, Axis::decades(1.0, 1e5, false), Axis::decades(1.0, 1e4, false));
    assert_eq!(p.x(1.0), 48.0);
    assert_eq!(p.x(1e5), 200.0);
    assert_eq!(p.y(1.0), 90.0);
    assert_eq!(p.y(1e4), 36.0);
    // below a logarithmic axis's least: at it
    assert_eq!(p.y(0.0), 90.0);
  }

  #[test]
  fn a_hull_keeps_the_extremes_of_every_column() {
    let pts = hull(&|v| (v as u64 / 10) as f32, &|v| v as f32, 0, 29, &|i| if i % 10 == 3 { 9.0 } else { 1.0 });
    // three columns, each with its first, lowest, highest and last value
    assert_eq!(pts.len(), 12);
    assert!(pts.iter().any(|p| p.y == 9.0));
  }
}
