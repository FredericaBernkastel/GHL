//! The dial (ui/spec.html, Probe and instruments: The dial; the main window's drawing, its
//! callout 5): its geometry in the drawing's units, a box of 320 with the dial about its middle,
//! and its moving parts — the band, the notch, the needle, the inner ring and the ring that turns —
//! in squares of device pixels, each at its share of coverage, as the reticle is drawn; and the
//! current that moves along the circuit's live wires and the pulse into the inner ring. What of it
//! stands (the disc, the scale and its names, the words, the circuit's wires and pictograms) is the
//! chrome's: [`circuit`] is the geometry both draw from.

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

/// The degrees from 2^40 to the scale's end, past its cut: as fast as the frames allow (max).
pub const JUMP: f32 = crate::app::scene::DIAL_JUMP;
/// Where the scale is cut, from 2^40 on: its two ends, in degrees (a stroke across each).
pub const CUT: (f32, f32) = (A1 - JUMP + 6.0, A1 - 12.0);

/// The dial's circuit (`probe.circuit`) in the drawing's units, as ui/tools/mock_main.py draws it
/// (`dial_circuit`): the race's bus over the engines and the hold's under them, a source at the left
/// of each, the engines on the output's rail; the rail from the engine that holds the state turns up
/// with a round corner and in at 45° to the inner ring's newest mark.
pub mod circuit {
  /// The engines' row.
  pub const CY: f32 = 251.0;
  /// The race's bus and the hold's.
  pub const YR: f32 = CY - 22.0;
  pub const YH: f32 = CY + 22.0;
  /// The sources' middles, on their buses.
  pub const SX: f32 = 160.0 - 46.0;
  /// A source's box, a side.
  pub const SOURCE: f32 = 15.0;
  /// An engine's pictogram and the plate behind it, a side.
  pub const PICTOGRAM: f32 = 14.0;
  pub const PLATE: f32 = 13.0;
  /// A source's pictogram, a side.
  pub const SOURCE_PICTOGRAM: f32 = 11.0;
  /// The buses' right ends, where each has a short bar across.
  pub const END: f32 = 160.0 - 24.0 + 18.0 * 4.0 + 4.0;
  /// The round corners' radius.
  const F: f32 = 4.0;
  /// A spark of the current and its gap, along a live wire; the seconds it takes to move by it.
  pub const FLOW: f32 = 12.0;
  pub const FLOW_SECONDS: f32 = 0.9;
  /// The pulse into the inner ring: its length, and the share of its second it takes to run in.
  pub const PULSE: f32 = 7.0;
  pub const PULSE_RUN: f32 = 0.7;

  /// The engine at `i` (in `ghl::RACE_ENGINES`' order): its column.
  pub fn x(i: usize) -> f32 {
    160.0 - 24.0 + 18.0 * i as f32
  }

  /// Where the output ends: the middle of the inner ring's newest mark, on its outer edge.
  pub fn ring_end() -> (f32, f32) {
    let (s, k) = (135.0f32 + 270.0 * 59.5 / 60.0).to_radians().sin_cos();
    (160.0 + 78.0 * k, 160.0 + 78.0 * s)
  }

  /// The output's path from the engine at `i`, as points: along the rail from its plate, round up at
  /// the rail's right, up, round in at 45° and on to the ring ([`ring_end`]).
  pub fn output(i: usize) -> Vec<(f32, f32)> {
    let (px, py) = ring_end();
    let rx = x(4) + 18.0;
    let yc = py + (rx - px);
    let quad = |a: (f32, f32), c: (f32, f32), b: (f32, f32), out: &mut Vec<(f32, f32)>| {
      for k in 1..=8 {
        let t = k as f32 / 8.0;
        let u = 1.0 - t;
        out.push((u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1));
      }
    };
    let mut v = vec![(x(i) + PLATE / 2.0, CY), (rx - F, CY)];
    quad((rx - F, CY), (rx, CY), (rx, CY - F), &mut v);
    v.push((rx, yc + F));
    let d = F * std::f32::consts::FRAC_1_SQRT_2;
    quad((rx, yc + F), (rx, yc), (rx - d, yc - d), &mut v);
    v.push((px, py));
    v
  }

  /// The straight runs of the output a spark moves along: the rail and the rise.
  pub fn output_runs(i: usize) -> [((f32, f32), (f32, f32)); 2] {
    let (px, py) = ring_end();
    let rx = x(4) + 18.0;
    let yc = py + (rx - px);
    [((x(i) + PLATE / 2.0, CY), (rx - F, CY)), ((rx, CY - F), (rx, yc + F))]
  }

  /// The wires current moves along, each from where it flows: the race's bus while the engines race
  /// (to its end), or the hold's to the engine held; each engine fed from the race's bus, down to
  /// its plate; the engine held, up from the hold's bus. `fed`: whose breaker is closed and which can
  /// run, in the engines' order.
  pub fn live(fed: &[bool], held: Option<usize>) -> Vec<((f32, f32), (f32, f32))> {
    let mut v = Vec::new();
    match held {
      Some(h) => v.push(((SX + SOURCE / 2.0, YH), (x(h), YH))),
      None => v.push(((SX + SOURCE / 2.0, YR), (END, YR))),
    }
    if held.is_none() {
      for (i, _) in fed.iter().enumerate().filter(|(_, f)| **f) {
        v.push(((x(i), YR), (x(i), CY - 8.0)));
      }
    }
    if let Some(h) = held {
      v.push(((x(h), YH), (x(h), CY + 8.0)));
    }
    v
  }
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

/// An arc asked about pixel after pixel: [`along_arc`], the angle worked out only of those near its ends, which are few.
struct Arc {
  from: f32,
  to: f32,
  /// which way its ends lie
  ends: [(f32, f32); 2],
}

impl Arc {
  /// From `from` to `to` (radians, less than a turn on).
  fn new(from: f32, to: f32) -> Arc {
    Arc { from, to, ends: [from, to].map(f32::sin_cos) }
  }

  /// How much of the pixel `(dx, dy)` from the centre, `dist` from it, the arc covers along it.
  fn along(&self, dx: f32, dy: f32, dist: f32) -> f32 {
    // how far the pixel lies clockwise of the line through the centre and each end
    let [a, b] = self.ends.map(|(s, c)| dy * c - dx * s);
    if a.abs() < 2.0 || b.abs() < 2.0 {
      return along_arc(dy.atan2(dx), dist, self.from, self.to);
    }
    let within = if self.to - self.from <= std::f32::consts::PI { a > 0.0 && b < 0.0 } else { a > 0.0 || b < 0.0 };
    within as u8 as f32
  }

  /// The box round it at the radius `r`, in pixels from the centre: its left, top, right and bottom.
  fn bounds(&self, r: f32) -> [f32; 4] {
    let quarter = std::f32::consts::FRAC_PI_2;
    let corners = ((self.from / quarter).ceil() as i32..=(self.to / quarter).floor() as i32).map(|k| (k as f32 * quarter).sin_cos());
    self.ends.into_iter().chain(corners).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[x0, y0, x1, y1], (s, c)| [x0.min(c * r), y0.min(s * r), x1.max(c * r), y1.max(s * r)])
  }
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
fn ring(out: &mut Vec<Mark>, c: (f32, f32), r0: f32, r1: f32, light: f32, at: impl Fn(f32, f32) -> Option<([f32; 4], f32)>) {
  ring_in(out, c, r0, r1, [f32::MIN, f32::MIN, f32::MAX, f32::MAX], light, at);
}

/// The same of those pixels alone that lie in the box `within`, in pixels from the centre, or a pixel past it.
fn ring_in(out: &mut Vec<Mark>, (cx, cy): (f32, f32), r0: f32, r1: f32, within: [f32; 4], light: f32, at: impl Fn(f32, f32) -> Option<([f32; 4], f32)>) {
  let (ri, ro) = ((r0 - 1.0).max(0.0), r1 + 1.0);
  let mut pen = Pen { out, light, run: None };
  let [x0, y0, x1, y1] = within;
  let (x0, x1) = ((cx + x0 - 1.0).floor() as i32, (cx + x1 + 1.0).ceil() as i32);
  for j in (cy + y0.max(-ro) - 1.0).floor() as i32..(cy + y1.min(ro) + 1.0).ceil() as i32 {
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
      for i in a.max(x0)..b.min(x1) {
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
/// the needle over it, the inner ring where it is shown, and the circuit's current and pulse.
pub fn marks(d: &DialDraw, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = ring_marks(d.turn, rect, ppp);
  out.extend(band_marks(Band::of(d), rect, ppp));
  out.extend(held_marks(&d.held, rect, ppp));
  out.extend(current_marks(d, rect, ppp));
  out
}

/// A line from `a` to `b` (device pixels), `w` wide, butt ends.
fn line(out: &mut Vec<Mark>, a: (f32, f32), b: (f32, f32), w: f32, c: [f32; 4], light: f32) {
  let (dx, dy) = (b.0 - a.0, b.1 - a.1);
  let n = (dx * dx + dy * dy).sqrt();
  if n < 1e-3 {
    return;
  }
  let (k, s) = (dx / n, dy / n);
  let reach = w / 2.0 + 1.0;
  let (x0, x1) = (a.0.min(b.0) - reach, a.0.max(b.0) + reach);
  let (y0, y1) = (a.1.min(b.1) - reach, a.1.max(b.1) + reach);
  let mut pen = Pen { out, light, run: None };
  for j in y0.floor() as i32..y1.ceil() as i32 {
    for i in x0.floor() as i32..x1.ceil() as i32 {
      let (px, py) = (i as f32 + 0.5 - a.0, j as f32 + 0.5 - a.1);
      let (along, across) = (px * k + py * s, py * k - px * s);
      pen.pixel(i, j, c, overlap(along - 0.5, along + 0.5, 0.0, n) * overlap(across - 0.5, across + 0.5, -w / 2.0, w / 2.0));
    }
    pen.flush();
  }
}

/// The part of a path (points of the drawing) from `s0` to `s1` along it, as its pieces.
fn along(path: &[(f32, f32)], s0: f32, s1: f32) -> Vec<((f32, f32), (f32, f32))> {
  let mut v = Vec::new();
  let mut at = 0.0;
  for w in path.windows(2) {
    let (a, b) = (w[0], w[1]);
    let n = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let (lo, hi) = (s0.max(at), s1.min(at + n));
    if hi > lo && n > 0.0 {
      let p = |s: f32| (a.0 + (b.0 - a.0) * (s - at) / n, a.1 + (b.1 - a.1) * (s - at) / n);
      v.push((p(lo), p(hi)));
    }
    at += n;
  }
  v
}

/// The circuit's current: a spark a pixel wide and a pixel and a half long every [`circuit::FLOW`]
/// along each live wire, moved on by its phase, lit; and the pulse, [`circuit::PULSE`] long, along
/// the output from the engine that holds the state into the inner ring, in its colour, lit.
pub fn current_marks(d: &DialDraw, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  let Some(c) = &d.current else { return out };
  let (o, u) = frame(rect, ppp);
  let at = |p: (f32, f32)| (o.0 + (p.0 - 160.0) * u, o.1 + (p.1 - 160.0) * u);
  let glow = rgba(Ink::glow(), 1.0);
  let w = 1.0;
  let mut wires = circuit::live(&c.fed, c.held);
  wires.extend(circuit::output_runs(c.holder));
  for (a, b) in wires {
    let n = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let path = [a, b];
    let mut s = c.flow * circuit::FLOW - circuit::FLOW;
    while s < n {
      for (p, q) in along(&path, s.max(0.0), (s + 1.5).min(n)) {
        line(&mut out, at(p), at(q), w, glow, c.light);
      }
      s += circuit::FLOW;
    }
  }
  if let Some(t) = c.pulse {
    let path = circuit::output(c.holder);
    let len: f32 = path.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
    // (from wholly before the rail's start to its end in the first seven tenths of the second)
    let head = (t / circuit::PULSE_RUN).min(1.0) * (len + circuit::PULSE);
    if t < circuit::PULSE_RUN {
      for (p, q) in along(&path, head - circuit::PULSE, head) {
        line(&mut out, at(p), at(q), w, srgb(c.colour, 1.0), c.light);
      }
    }
  }
  out
}

/// The centre of the dial in `rect` and the device pixels a unit of the drawing.
fn frame(rect: egui::Rect, ppp: f32) -> ((f32, f32), f32) {
  ((rect.center().x * ppp, rect.center().y * ppp), rect.width().min(rect.height()) / BOX * ppp)
}

/// The ring that turns, `turn` degrees on: a mark every 9°, longer every 45°, and a warm arc. (It is made anew some eighty times a second:
/// nothing is worked out but where the marks and the arc are.)
pub fn ring_marks(turn: f32, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  // (a hairline is a pixel at every size)
  let (c, u) = frame(rect, ppp);
  let turn = turn.to_radians();
  let tick = rgba(Ink::chrome(), 0.8);
  let hot = rgba(Ink::hot(), 1.0);
  let step = 9f32.to_radians();
  for k in 0..40 {
    let (s, co) = (turn + k as f32 * step).sin_cos();
    let (r0, r1) = (136.0 * u, if k % 5 == 0 { 142.0 } else { 139.0 } * u);
    // the box round it, in pixels from the centre: as wide as a pixel lies askew, and one more
    let box_of = |v: f32| ((r0 * v).min(r1 * v) - 2.0, (r0 * v).max(r1 * v) + 2.0);
    let ((x0, x1), (y0, y1)) = (box_of(co), box_of(s));
    let mut pen = Pen { out: &mut out, light: 1.0, run: None };
    for j in (c.1 + y0).floor() as i32..(c.1 + y1).ceil() as i32 {
      for i in (c.0 + x0).floor() as i32..(c.0 + x1).ceil() as i32 {
        let (dx, dy) = (i as f32 + 0.5 - c.0, j as f32 + 0.5 - c.1);
        let (across, dist) = (dy * co - dx * s, (dx * dx + dy * dy).sqrt());
        pen.pixel(i, j, tick, overlap(across - 0.5, across + 0.5, -0.5, 0.5) * overlap(dist - 0.5, dist + 0.5, r0, r1));
      }
      pen.flush();
    }
  }
  let (hw, arc) = (1.5 * u, Arc::new(turn + 250f32.to_radians(), turn + 292f32.to_radians()));
  let (out_at, in_at) = (arc.bounds(139.0 * u + hw), arc.bounds(139.0 * u - hw));
  let within = [out_at[0].min(in_at[0]), out_at[1].min(in_at[1]), out_at[2].max(in_at[2]), out_at[3].max(in_at[3])];
  ring_in(&mut out, c, 139.0 * u - hw, 139.0 * u + hw, within, 1.0, |dx, dy| {
    let dist = (dx * dx + dy * dy).sqrt();
    let cover = overlap(dist - 0.5, dist + 0.5, 139.0 * u - hw, 139.0 * u + hw) * arc.along(dx, dy, dist);
    (cover > 0.0).then_some((hot, cover))
  });
  out
}

/// What the band says, with the notch and the needle over it: all that their marks are made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
  had: f32,
  first: Option<f32>,
  engine: [u8; 3],
  light: f32,
}

impl Band {
  pub fn of(d: &DialDraw) -> Band {
    Band { had: d.had, first: d.first, engine: d.engine, light: d.light }
  }
}

/// The band, the notch and the needle.
pub fn band_marks(d: Band, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  let (c, u) = frame(rect, ppp);
  // the band, from the scale's start to the rate had, in the engine's colour
  let had = angle(d.had);
  if d.had > 0.0 {
    let (rb, hw) = ((R - 9.0) * u, 3.5 * u);
    let col = srgb(d.engine, 1.0);
    let arc = Arc::new(A0.to_radians(), had.to_radians());
    ring(&mut out, c, rb - hw, rb + hw, 1.0, |dx, dy| {
      let dist = (dx * dx + dy * dy).sqrt();
      let cover = overlap(dist - 0.5, dist + 0.5, rb - hw, rb + hw) * arc.along(dx, dy, dist);
      (cover > 0.0).then_some((col, cover))
    });
  }
  // the notch where the first run stood, cut across the band in the ground's colour
  if let Some(f) = d.first {
    spoke(&mut out, c, angle(f), (R - 13.5) * u, (R - 4.5) * u, 2.0 * u, rgba(Ink::bg(), 1.0), 1.0);
  }
  // the needle, in the glow's colour, lit
  spoke(&mut out, c, had, (R - 24.0) * u, (R + 12.0) * u, 2.0 * u, rgba(Ink::glow(), 1.0), d.light.max(1.0));
  out
}

/// The inner ring, where it is shown: a mark a second, the newest at the scale's end, in the colour of what held the
/// state then; what holds it now at four fifths, a second before the pattern dim.
pub fn held_marks(held: &[Option<([u8; 3], bool)>], rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  let (c, u) = frame(rect, ppp);
  let tau = std::f32::consts::TAU;
  if !held.is_empty() {
    let (ri, hw) = ((R - 29.0) * u, 2.0 * u);
    let n = held.len() as f32;
    let dim = rgba(Ink::chrome(), 0.5);
    let cols: Vec<[f32; 4]> = held.iter().map(|h| h.map_or(dim, |(c, now)| srgb(c, if now { 0.8 } else { 1.0 }))).collect();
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
    DialDraw { had, first: Some(0.25), engine: [0xE6, 0x9F, 0x00], held: vec![None; 60], turn: 0.0, light: 1.0, current: None }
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

  /// The marks and the band are made where they are, the angle worked out of few of their pixels; they are those that a search through
  /// the whole of their rings finds, the angle asked of every pixel.
  #[test]
  fn the_marks_made_where_they_are_are_those_found_in_the_whole_ring() {
    let tau = std::f32::consts::TAU;
    let covers = |m: &[Mark], n: usize| {
      let mut g = vec![0f32; n * n];
      for k in m {
        for j in 0..k.rect[3] as usize {
          for i in 0..k.rect[2] as usize {
            g[(k.rect[1] as usize + j) * n + k.rect[0] as usize + i] += k.rgba[3];
          }
        }
      }
      g
    };
    for (side, ppp) in [(320.0, 1.0), (320.0, 1.25), (200.0, 1.0), (460.0, 2.0)] {
      let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(side, side));
      let ((cx, cy), u) = frame(rect, ppp);
      let n = (side * ppp).ceil() as usize;
      let searched = |at: &dyn Fn(f32, f32) -> f32| -> Vec<f32> {
        (0..n * n)
          .map(|k| {
            let (dx, dy) = ((k % n) as f32 + 0.5 - cx, (k / n) as f32 + 0.5 - cy);
            at((dx * dx + dy * dy).sqrt(), dy.atan2(dx))
          })
          .collect()
      };
      for k in 0..24 {
        let turn = k as f32 * 15.2;
        let of = |c: egui::Color32| {
          let c = rgba(c, 1.0);
          ring_marks(turn, rect, ppp).into_iter().filter(|m| m.rgba[..3] == c[..3]).collect::<Vec<_>>()
        };
        let ticks = searched(&|dist, phi| {
          let (phi, step) = (phi - turn.to_radians(), 9f32.to_radians());
          let k = (phi / step).round();
          let across = dist * ((phi - k * step + tau / 2.0).rem_euclid(tau) - tau / 2.0).sin();
          let r1 = if (k as i32).rem_euclid(5) == 0 { 142.0 } else { 139.0 } * u;
          0.8 * overlap(across - 0.5, across + 0.5, -0.5, 0.5) * overlap(dist - 0.5, dist + 0.5, 136.0 * u, r1)
        });
        let radial = |dist: f32, r: f32, hw: f32| overlap(dist - 0.5, dist + 0.5, (r - hw) * u, (r + hw) * u);
        let arc = searched(&|dist, phi| radial(dist, 139.0, 1.5) * along_arc(phi - turn.to_radians(), dist, 250f32.to_radians(), 292f32.to_radians()));
        let had = k as f32 / 23.0;
        let d = DialDraw { first: None, ..draw(had) };
        let band: Vec<Mark> = band_marks(Band::of(&d), rect, ppp).into_iter().filter(|m| m.rgba[..3] == srgb(d.engine, 1.0)[..3]).collect();
        let on_band = searched(&|dist, phi| if had > 0.0 { radial(dist, R - 9.0, 3.5) * along_arc(phi, dist, A0.to_radians(), angle(had).to_radians()) } else { 0.0 });
        for (what, m, want) in [("the marks", of(Ink::chrome()), ticks), ("the arc", of(Ink::hot()), arc), ("the band", band, on_band)] {
          let worst = covers(&m, n).iter().zip(&want).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
          assert!(worst < 0.004, "{what} at {turn}° and {had}, {side} points at {ppp}: a pixel is {worst} off");
        }
      }
    }
  }

  #[test]
  fn whole_pixels_of_a_colour_side_by_side_are_one_square() {
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(BOX, BOX));
    let m = marks(&draw(1.0), rect, 1.0);
    assert!(m.iter().any(|k| k.rect[2] >= 4.0), "the band's whole pixels in runs");
    assert!(m.len() < 6000, "{} squares", m.len());
  }
}
