//! The dial (ui/spec.html, Probe and instruments: The dial; the main window's drawing, its
//! callout 5): its geometry in the drawing's units, a box of 320 with the dial about its middle,
//! and its moving parts — the band, the notch, the needle, the inner ring and the ring that turns —
//! in squares of device pixels, each at its share of coverage, as the reticle is drawn; and the
//! light that runs through the circuit into the inner ring. What of it stands (the disc, the scale
//! and its names, the words, the circuit's wires, breakers and pictograms) is the chrome's:
//! [`circuit`] is the geometry both draw from.

use super::theme::Ink;
use crate::app::scene::{DialDraw, HeldSecond};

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

/// The dial's circuit (`probe.circuit`) in the drawing's units, as ui/tools/mock_main.py draws it (`dial_circuit`). The disc is its board
/// ([`controls::wire::Board`]): the race's bus runs under it over the engines and the hold's under them, from a source at the left of each; an engine's
/// breaker to the one and its switch to the other are blades in two holes; the engines stand on the output's rail, which goes on from the one that
/// holds the state, up and in at 45°, to the inner ring's newest mark. Every wire is on the middle of a pixel, and every box on whole ones.
pub mod circuit {
  use controls::wire::{self, Dash};
  use egui::{pos2, Pos2};

  /// The engines' row, and the output's rail.
  pub const CY: f32 = 251.5;
  /// The race's bus and the hold's.
  pub const YR: f32 = CY - 23.0;
  pub const YH: f32 = CY + 23.0;
  /// From an engine's middle to the hole at it and to the one at the bus, over it and under it.
  pub const NEAR: f32 = 10.0;
  pub const FAR: f32 = 18.0;
  /// How large the disc's holes are, of a page's.
  pub const BOARD: f32 = 0.6;
  /// The sources' middles, on their buses.
  pub const SX: f32 = 114.5;
  /// A source's box, a side.
  pub const SOURCE: f32 = 16.0;
  /// Where the buses come out of the sources' boxes.
  const OUT: f32 = SX + SOURCE / 2.0 + 0.5;
  /// An engine's pictogram and the plate behind it, a side.
  pub const PICTOGRAM: f32 = 15.0;
  pub const PLATE: f32 = 15.0;
  /// A source's pictogram, a side.
  pub const SOURCE_PICTOGRAM: f32 = 11.0;
  /// The light on this board is that of a page's wires ([`wire::pulse`]) at so much of its length and its speed.
  const LIGHT: f32 = 0.4;

  /// The engine at `i` (in `ghl::RACE_ENGINES`' order): its column.
  pub fn x(i: usize) -> f32 {
    136.5 + 18.0 * i as f32
  }

  /// Where the output ends: the middle of the inner ring's newest mark, on its outer edge.
  pub fn ring_end() -> Pos2 {
    let (s, k) = (135.0f32 + 270.0 * 59.5 / 60.0).to_radians().sin_cos();
    pos2(160.0 + 78.0 * k, 160.0 + 78.0 * s)
  }

  /// The output's way from the engine at `i`: along the rail from its plate, up at the rail's right, and in at 45° to the ring ([`ring_end`]).
  pub fn output(i: usize) -> [Pos2; 5] {
    let end = ring_end();
    let up = x(4) + 18.0;
    [pos2(x(i) + PLATE / 2.0, CY), pos2(up - 4.0, CY), pos2(up, CY - 4.0), pos2(up, end.y + (up - end.x)), end]
  }

  /// What feeds the run: the race's source, or the hold's.
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum Source {
    Race,
    Pin,
  }

  /// How the circuit is wired.
  #[derive(Clone, Debug, Default, PartialEq)]
  pub struct Wiring {
    /// of each engine whether its breaker is closed; `None` where the rule or the machine leaves it out, which has no holes
    pub engines: Vec<Option<bool>>,
    /// the engine held, while the hold is in force
    pub held: Option<usize>,
    /// the engine that holds the state
    pub holder: usize,
  }

  impl Wiring {
    /// Whether the race's bus feeds the engine at `i`.
    pub fn fed(&self, i: usize) -> bool {
      self.held.is_none() && self.engines.get(i) == Some(&Some(true))
    }
  }

  /// Of what a stretch of wire is, which says its colour, and which light runs along it.
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum Of {
    /// from a source to what it feeds: that source's light runs along it
    Live(Source),
    /// a bus and its taps where nothing is fed
    Dead,
    /// of an engine the rule or the machine leaves out
    Out,
    /// from the engine that holds the state into the ring, whichever source feeds it
    Output,
  }

  /// All its wires, dash by dash: each how strong it is and how far from its source, by the way the light takes.
  pub fn wires(w: &Wiring) -> Vec<(Dash, Of)> {
    let mut out = Vec::new();
    let mut put = |path: &[Pos2], begins: f32, k: f32, of: Of| out.extend(wire::dashed(path, |_| k).into_iter().map(|d| (Dash { at: begins + d.at, ..d }, of)));
    // the rail up to the engine that holds the state, and the output from there; as far from either source, the buses being as long as the rail
    if w.holder > 0 {
      put(&[pos2(x(0) + PLATE / 2.0, CY), pos2(x(w.holder) - PLATE / 2.0, CY)], 0.0, 0.2, Of::Dead);
    }
    put(&output(w.holder), x(w.holder) + PLATE / 2.0 - OUT + (CY - YR), 0.8, Of::Output);
    // the taps: of each engine from the bus to its breaker's or its switch's hole
    for (i, e) in w.engines.iter().enumerate() {
      for (y, near, feeds, source) in [(YR, CY - PLATE / 2.0, w.fed(i), Source::Race), (YH, CY + PLATE / 2.0, w.held == Some(i), Source::Pin)] {
        let (from, far) = (pos2(x(i), y), x(i) - OUT);
        match e {
          None => put(&[from, pos2(x(i), near)], far, 0.16, Of::Out),
          Some(_) => put(&[from, pos2(x(i), y + (CY - y).signum() * (YH - CY - FAR - 2.3))], far, if feeds { 0.72 } else { 0.3 }, if feeds { Of::Live(source) } else { Of::Dead }),
        }
      }
    }
    // the buses: live as far as the last engine they feed, dead to the last there is, and faint past it
    let last = |is: &dyn Fn(usize) -> bool| (0..w.engines.len()).rev().find(|&i| is(i)).map_or(0.0, x);
    let there = last(&|i| w.engines[i].is_some());
    let sinks = |d: f32| (1.0 - d / 14.4).max(0.0);
    for (y, reach, source) in [(YR, last(&|i| w.fed(i)), Source::Race), (YH, last(&|i| w.held == Some(i)), Source::Pin)] {
      for d in wire::dashed(&[pos2(OUT, y), pos2(x(4), y)], |_| 0.0) {
        let far = d.at;
        let (k, of) = if d.a.x < reach {
          (0.45 + 0.3 * sinks(far), Of::Live(source))
        } else if d.a.x > there {
          (0.16, Of::Out)
        } else {
          (0.2 + 0.14 * sinks(far), Of::Dead)
        };
        out.push((Dash { b: pos2(if d.a.x < reach { d.b.x.min(reach) } else { d.b.x }, d.b.y), k, ..d }, of));
      }
    }
    out
  }

  /// How much of a light is on a dash, `age` seconds after it left its source: it runs from dash to dash as on a page's wires, less on a weak one.
  pub fn lit(d: &Dash, age: f32) -> f32 {
    wire::pulse(d.at / LIGHT, age) * (0.25 + 0.75 * (d.k / 0.75).min(1.0))
  }

  /// How long a light takes from its source to the ring, in seconds, and how long till none of it is left.
  pub fn runs() -> f32 {
    through() - wire::lasts(0.0)
  }
  pub fn through() -> f32 {
    let way = output(0);
    let along: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
    wire::lasts((x(0) + PLATE / 2.0 - OUT + (CY - YR) + along) / LIGHT)
  }

  /// A stretch of it in points, the dial's middle at `c` and `k` points a unit: across the way it goes on the middle of a pixel of `ppp` a point.
  pub fn placed(a: Pos2, b: Pos2, c: Pos2, k: f32, ppp: f32) -> (Pos2, Pos2) {
    let at = |p: Pos2| c + (p - pos2(160.0, 160.0)) * k;
    let mid = |v: f32| ((v * ppp - 0.01).floor() + 0.5) / ppp;
    let (mut a, mut b) = (at(a), at(b));
    if (a.y - b.y).abs() < 1e-3 {
      (a.y, b.y) = (mid(a.y), mid(a.y));
    }
    if (a.x - b.x).abs() < 1e-3 {
      (a.x, b.x) = (mid(a.x), mid(a.x));
    }
    (a, b)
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

/// The light that runs through the circuit (`circuit::lit`), one a second from the source that feeds, on the dashes it has come to: along the bus and
/// down every breaker that is closed in the holo blue, and out of the engine that holds the state into the inner ring in that engine's colour; lit.
pub fn current_marks(d: &DialDraw, rect: egui::Rect, ppp: f32) -> Vec<Mark> {
  let mut out = Vec::new();
  let Some(c) = &d.current else { return out };
  let k = rect.width().min(rect.height()) / BOX;
  let holo = Ink::holo();
  for (dash, of) in circuit::wires(&c.wiring) {
    let ink = match of {
      circuit::Of::Live(_) => [holo.r(), holo.g(), holo.b()],
      circuit::Of::Output => c.colour,
      circuit::Of::Dead | circuit::Of::Out => continue,
    };
    let on = |l: &&(f32, circuit::Source)| of == circuit::Of::Output || of == circuit::Of::Live(l.1);
    let share = c.lights.iter().filter(on).map(|l| circuit::lit(&dash, l.0)).fold(0.0, f32::max);
    if share >= 0.02 {
      let (a, b) = circuit::placed(dash.a, dash.b, rect.center(), k, ppp);
      dash_mark(&mut out, a, b, 1.0, ink, share, c.light, ppp);
    }
  }
  out
}

/// A dash from `a` to `b` (points), `wide` points, with light on it: its colour half way to white, at `share`, on the pixels the dash has.
#[allow(clippy::too_many_arguments)]
fn dash_mark(out: &mut Vec<Mark>, a: egui::Pos2, b: egui::Pos2, wide: f32, ink: [u8; 3], share: f32, light: f32, ppp: f32) {
  let c = ink.map(|v| ((v as f32 + 255.0) / 2.0) / 255.0);
  let rgba = [c[0], c[1], c[2], share];
  let (a, b) = ((a.x * ppp, a.y * ppp), (b.x * ppp, b.y * ppp));
  let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
  if y1 - y0 < 0.01 {
    let ((x, w), (y, h)) = (along_pixels(x0, x1), across_pixels(y0, wide));
    out.push(Mark { rect: [x, y, w, h], rgba, light });
  } else if x1 - x0 < 0.01 {
    let ((x, w), (y, h)) = (across_pixels(x0, wide), along_pixels(y0, y1));
    out.push(Mark { rect: [x, y, w, h], rgba, light });
  } else {
    line(out, a, b, wide, rgba, light);
  }
}

/// The pixels a hairline of `w` pixels about `mid` has across it, the first and how many, as egui puts it on them (`Stroke::round_center_to_pixel`):
/// about the middle of a pixel, or where it is an even number of them wide about the edge between two.
fn across_pixels(mid: f32, w: f32) -> (f32, f32) {
  let n = w.round().max(1.0);
  let mid = if n % 2.0 == 1.0 { mid.floor() + 0.5 } else { mid.round() };
  (mid - n / 2.0, n)
}

/// The pixels it has along it, from `a` to `b`, likewise (epaint's `tessellate_line_segment`: a quarter of a pixel less at each end, then whole ones).
fn along_pixels(a: f32, b: f32) -> (f32, f32) {
  let (from, to) = ((a + 0.25).floor(), (b - 0.25).floor() + 1.0);
  (from, (to - from).max(1.0))
}

/// The light that runs along the wires under a page of settings (`controls::wire`), `since` seconds after the pulse under way was sent: each dash as much
/// brighter as there is of it there, less where the wire is deep.
pub fn pulse_marks(of: &controls::wire::Feed, since: f32, lit: f32, ppp: f32) -> Vec<Mark> {
  use controls::wire::{pulse, STRONG};
  let mut out = Vec::new();
  let hot = Ink::hot();
  for d in &of.dashes {
    let share = pulse(d.at, since) * (0.25 + 0.75 * (d.k / STRONG).min(1.0));
    if share >= 0.02 {
      dash_mark(&mut out, d.a, d.b, ppp, [hot.r(), hot.g(), hot.b()], share, lit, ppp);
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
pub fn held_marks(held: &[HeldSecond], rect: egui::Rect, ppp: f32) -> Vec<Mark> {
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

  /// A light goes from dash to dash wherever it runs: every live one but the first follows another, a gap further from the source; and the ring is as
  /// far from it whichever engine holds the state, so that a light under way as that changes goes on.
  #[test]
  fn the_circuits_wires_are_one_way_from_the_source_to_the_ring() {
    use circuit::{wires, Of, Source, Wiring};
    let mut ends = Vec::new();
    for held in [None, Some(0), Some(3)] {
      for holder in 0..5 {
        for engines in [vec![Some(true); 5], vec![Some(true), Some(false), Some(true), Some(false), None], vec![Some(true), Some(true), None, None, None]] {
          let w = wires(&Wiring { engines: engines.clone(), held, holder });
          let source = if held.is_some() { Source::Pin } else { Source::Race };
          assert!(w.iter().all(|(_, of)| !matches!(of, Of::Live(s) if *s != source)), "one source feeds");
          let live: Vec<_> = w.iter().filter(|(_, of)| *of == Of::Live(source)).map(|(d, _)| *d).collect();
          for d in live.iter().filter(|d| d.at > 1.0) {
            let before = live.iter().filter(|e| e.at < d.at).map(|e| [e.a, e.b].iter().map(|p| p.distance(d.a)).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
            assert!(before <= 3.1, "{d:?} follows nothing");
          }
          // live as far as the last engine fed, and no further
          let last = match held {
            Some(h) => h,
            None => (0..5).rev().find(|&i| engines[i] == Some(true)).unwrap(),
          };
          assert!(live.iter().all(|d| d.b.x.max(d.a.x) <= circuit::x(last) + 0.01), "{held:?} {engines:?}");
          let out: Vec<_> = w.iter().filter(|(_, of)| *of == Of::Output).map(|(d, _)| *d).collect();
          let end = out.last().expect("the output");
          assert!(end.b.distance(circuit::ring_end()) < 6.1, "{end:?}");
          ends.push(end.at + end.b.distance(circuit::ring_end()) + end.a.distance(end.b));
        }
      }
    }
    assert!(ends.iter().all(|e| (e - ends[0]).abs() < 0.01), "{ends:?}");
    assert!((circuit::runs() - ends[0] / 60.0).abs() < 1e-3 && circuit::through() < 4.0, "{} s for {}", circuit::runs(), ends[0]);
  }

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
