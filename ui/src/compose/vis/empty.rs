//! A visual with nothing to show, drawn (ui/spec.html, vis.nodata; `V.nodata` of
//! ui/tools/vis/nodata.js). The visual's own instrument stands there unlit; a line runs through it and is
//! open in the middle, between two contacts; and in the gap stand the words and the control that would
//! fill the picture. The words and the control are the chrome's (`chrome/nodata.rs`): it asks here how
//! much room the instrument leaves them ([`space`]), sets them, and says where they came to stand
//! ([`Gap`]); the instrument and the line are drawn here, round them.

use egui::{pos2, vec2, Pos2, Rect, Shape, Stroke, Vec2};

use super::{rgba, sel, Brush, FaceId, Ink, Pen, Plain, CAP_LINE};
use crate::app::{
  empty::{Axes, Empty, Tick, Unlit},
  visuals::VisDraw,
};
use crate::compose::theme;
use crate::nodata::Kind;
use crate::vis::{VisId, WordData, DRAWN};

/// Where the words stand, and where the line is open for them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
  /// the line's height, and the middles of its two contacts
  pub y: f32,
  pub left: f32,
  pub right: f32,
  /// the contacts' radius; none where there is no room for a line
  pub ring: f32,
  /// the least of the line outside a contact
  pub lead: f32,
  /// the words and the control
  pub words: Rect,
  /// the instrument is drawn round them: there is room for it
  pub lit: bool,
}

impl Gap {
  /// What an instrument that lies behind the words too leaves clear.
  fn clear(&self) -> Rect {
    Rect::from_min_max(pos2(self.left - self.ring - 10.0, self.words.min.y - 12.0), pos2(self.right + self.ring + 10.0, self.words.max.y + 12.0))
  }
}

/// What an instrument leaves the words, in the room's own coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
  /// what it takes at either side of them
  pub side: f32,
  /// the height of its middle
  pub mid: f32,
  /// where not the whole room is the words'
  pub left: f32,
  pub right: f32,
  pub top: f32,
  pub bottom: f32,
  /// its wires run together at the line, which keeps the middle: the words hang on it
  pub fans: bool,
}

impl Space {
  fn of(size: Vec2, side: f32) -> Space {
    Space { side, mid: size.y / 2.0, left: 0.0, right: size.x, top: 0.0, bottom: size.y, fans: false }
  }
}

/// The room of a visual with nothing to show: its panel's body and foot, which is empty as well, without
/// the universe's corner where it has the middle of the window.
pub fn room(id: VisId, rect: Rect, step: usize, corner: Option<Rect>) -> Rect {
  let p = super::padding(step);
  let mut r = match (id, step) {
    // (the circuit's plate: all of it under its head; Selection's picture stands on none)
    (VisId::Network, DRAWN) => Rect::from_min_max(pos2(rect.min.x, rect.min.y + 50.0), rect.max),
    (VisId::Selection, DRAWN) => rect,
    _ => Rect::from_min_max(super::body(rect, step).min, pos2(rect.max.x - p[1], rect.max.y - p[2])),
  };
  if let Some(c) = corner.filter(|c| c.max.x > r.min.x) {
    r.min.x = (c.max.x + 24.0).min(r.max.x);
  }
  r
}

// ---- how each is laid out in a room of a size ----------------------------------------------------------------------------

/// The network's ends: a cell's side, half a bit's height, the rows' pitch, where the rows begin at the left
/// and at the right, and the width of a fan of wires.
struct Wires {
  q: f32,
  hh: f32,
  pitch: f32,
  mx: f32,
  ox: f32,
  fan: f32,
  planes: usize,
  n: usize,
  h: f32,
}

impl Wires {
  fn of(size: Vec2, near: usize, planes: usize) -> Option<Wires> {
    let (w, h) = (size.x, size.y);
    let q = [(1700.0, 9.0), (1000.0, 4.5), (640.0, 3.0), (520.0, 2.0)].into_iter().find(|a| w >= a.0)?.1;
    let (hh, mx, rest, fan) = match q {
      9.0 => (4.5, 104.0, 60.0, 420.0),
      4.5 => (2.5, 66.0, 22.0, 130.0),
      3.0 => (1.5, 44.0, 10.0, 62.0),
      _ => (1.0, 38.0, 10.0, 36.0),
    };
    let n = near * planes;
    let units = n as f32 + 0.6 * (near as f32 - 1.0);
    let pitch = ((h - 4.0) / units).min(hh * if q > 5.0 { 8.0 } else { 3.8 });
    (pitch >= 2.0 * hh + 1.0).then_some(Wires { q, hh, pitch, mx, ox: w - rest - 32.0 * q, fan, planes, n, h })
  }
  fn whole(&self, y: f32) -> f32 {
    (y - self.hh).round() + self.hh
  }
  /// The middle of input row `i`, and of output row `k`.
  fn row(&self, i: usize) -> f32 {
    let units = self.n as f32 + 0.6 * ((self.n / self.planes) as f32 - 1.0);
    self.whole((self.h - self.pitch * units) / 2.0 + self.pitch * (i as f32 + 0.5 + 0.6 * (i / self.planes) as f32))
  }
  fn out(&self, k: usize) -> f32 {
    self.whole(self.h / 2.0 + self.pitch * 2.6 * (k as f32 - (self.planes as f32 - 1.0) / 2.0))
  }
}

/// A workgroup's window, four words across and 80 rows down, and its tile of two and 48.
struct Lanes {
  z: f32,
  lw: f32,
  g: f32,
  fan: f32,
}
const ACROSS: usize = 4;
const ROWS: usize = 80;
const TILE: (usize, usize) = (2, 48);

impl Lanes {
  fn of(size: Vec2) -> Option<Lanes> {
    let (w, h) = (size.x, size.y);
    let z = ((h - 32.0) / ROWS as f32).floor().min(10.0);
    let (lw, g, fan) = if w < 560.0 { (10.0, 1.0, 36.0) } else if w < 1700.0 { (9.0 * z - 2.0, 3.0, 96.0) } else { (84.0, 3.0, 260.0) };
    (z >= 2.0 && w >= 240.0).then_some(Lanes { z, lw, g, fan })
  }
  fn wide(&self, words: usize) -> f32 {
    words as f32 * (self.lw + self.g) - self.g
  }
}

/// The side a node is drawn at, and its fan.
fn entry(size: Vec2) -> Option<(f32, f32)> {
  let (most, fan) = if size.x < 560.0 { (56.0, 24.0) } else if size.x < 1700.0 { (136.0, 70.0) } else { (520.0, 320.0) };
  let s = 2.0 * ((size.y - 34.0).min(most) / 2.0).floor();
  (s >= 48.0 && size.x >= 260.0).then_some((s, fan))
}

/// A chart's plot in its room, its scale's names at its left.
fn plot(size: Vec2, a: &Axes) -> Option<Rect> {
  let wide = a.ys.iter().any(|t| matches!(t, Tick::Is(t) if t.len() > 5));
  (size.y >= 120.0 && size.x >= 300.0).then(|| Rect::from_min_max(pos2(if wide { 46.0 } else { 38.0 }, 16.0), pos2(size.x - 10.0, size.y - 32.0)))
}

/// The pitch and the side of a table's slots, or of the floor's windows, in a room so wide.
fn squares(slots: bool, w: f32) -> (f32, f32) {
  match (slots, w) {
    (true, ..560.0) => (6.0, 4.0),
    (true, ..1700.0) => (8.0, 5.0),
    (true, _) => (12.0, 9.0),
    (false, ..560.0) => (20.0, 17.0),
    (false, ..1700.0) => (28.0, 24.0),
    (false, _) => (44.0, 38.0),
  }
}

/// The pitch of rows a line high in a room so wide: a gate's, a transition's.
fn rows(w: f32) -> f32 {
  if w < 560.0 {
    3.0
  } else if w < 1700.0 {
    4.0
  } else {
    7.0
  }
}

/// The tiles' plot, over the roots of their fibres.
fn tiles(size: Vec2) -> Option<Rect> {
  let r = Rect::from_min_max(pos2(30.0, 24.0), pos2(size.x - 12.0, size.y - 48.0));
  (size.x >= 200.0 && r.height() >= 100.0).then_some(r)
}

/// What the words have of a room of this size beside an instrument; none where the room is too small for
/// it.
pub fn space(u: &Unlit, size: Vec2) -> Option<Space> {
  let whole = Space::of(size, 0.0);
  let behind = |least: Vec2| (size.x >= least.x && size.y >= least.y).then_some(whole);
  match u {
    Unlit::Wires { near, planes } => {
      let l = Wires::of(size, near.len(), *planes as usize)?;
      Some(Space { side: (l.mx + 32.0 * l.q).max(size.x - l.ox) + l.fan, fans: true, ..whole })
    }
    Unlit::Lanes => Lanes::of(size).map(|l| Space { side: l.wide(ACROSS) + l.fan, fans: true, ..whole }),
    Unlit::Entry(_) => entry(size).map(|(s, fan)| Space { side: s + fan, mid: size.y / 2.0 + 6.0, fans: true, ..whole }),
    Unlit::Chart(a) => plot(size, a).map(|p| Space { mid: p.center().y, left: p.min.x, right: p.max.x, top: p.min.y + 4.0, bottom: p.max.y - 6.0, ..whole }),
    Unlit::Tiles => tiles(size).map(|p| Space { mid: p.center().y, top: p.min.y + 6.0, bottom: p.max.y - 6.0, ..whole }),
    Unlit::Corners => (size.y >= 100.0).then_some(Space { side: if size.x < 300.0 { 0.0 } else { 30.0 }, ..whole }),
    // (some whole ones at either side of the words)
    Unlit::Slots => behind(vec2(220.0, 90.0)).map(|s| Space { side: 3.0 * squares(true, size.x).0, ..s }),
    Unlit::Windows => behind(vec2(220.0, 90.0)).map(|s| Space { side: squares(false, size.x).0, ..s }),
    Unlit::Blocks | Unlit::Field => behind(vec2(220.0, 90.0)),
    Unlit::Columns(_) | Unlit::Timeline | Unlit::Bars | Unlit::Pictures => behind(vec2(300.0, 150.0)),
    Unlit::Frame => behind(vec2(0.0, 90.0)),
  }
}

// ---- its ink -----------------------------------------------------------------------------------------------------------------

type C = [f32; 4];
fn at(c: egui::Color32, strength: &str) -> C {
  let mut c = rgba(c);
  c[3] *= theme::strength(strength);
  c
}
fn share(c: egui::Color32, a: f32) -> C {
  let mut c = rgba(c);
  c[3] *= a;
  c
}
/// Its frames and ticks; its idle rows and slots, and those further off; what it still knows.
fn line_ink() -> C {
  at(Ink::chrome(), "--k-s5")
}
fn fill_ink() -> C {
  at(Ink::chrome(), "--k-s4")
}
fn faint_ink() -> C {
  at(Ink::chrome(), "--k-s3")
}
fn known_ink() -> C {
  at(Ink::chrome2(), "--k-s6")
}

/// The wires of an idle network, each from left to right, stroked at once.
fn wires(ink: &mut Brush, ends: impl IntoIterator<Item = (Pos2, Pos2)>) {
  let wire = |(a, b): (Pos2, Pos2)| {
    let m = (b.x - a.x) / 2.0;
    let pts = [a, pos2(a.x + m, a.y), pos2(b.x - m, b.y), b];
    Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(pts, false, egui::Color32::TRANSPARENT, Stroke::new(0.6, egui::Color32::WHITE)))
  };
  ink.hairlines(Shape::Vec(ends.into_iter().map(wire).collect()), share(Ink::chrome2(), 0.4));
}

/// A flat rectangle but for the part of it that is to be left clear.
fn past(ink: &mut Brush, r: Rect, clear: Rect, c: C) {
  let o = r.intersect(clear);
  let mut put = |r: Rect| {
    if r.width() > 0.01 && r.height() > 0.01 {
      ink.fill(r.min.x, r.min.y, r.width(), r.height(), c, 1.0);
    }
  };
  if o.width() <= 0.0 || o.height() <= 0.0 {
    return put(r);
  }
  put(Rect::from_min_max(r.min, pos2(r.max.x, o.min.y)));
  put(Rect::from_min_max(pos2(r.min.x, o.max.y), r.max));
  put(Rect::from_min_max(pos2(r.min.x, o.min.y), pos2(o.min.x, o.max.y)));
  put(Rect::from_min_max(pos2(o.max.x, o.min.y), pos2(r.max.x, o.max.y)));
}

/// A dashed line of the grid, across or down, but for the part to be left clear.
fn grid(ink: &mut Brush, a: Pos2, b: Pos2, clear: Rect) {
  let c = share(Ink::chrome(), 0.28);
  let dash = Some((2.0, 4.0));
  if a.y == b.y {
    if a.y > clear.min.y && a.y < clear.max.y {
      ink.hline(a.x, clear.min.x.max(a.x), a.y, dash, c, false);
      ink.hline(clear.max.x.min(b.x), b.x, a.y, dash, c, false);
    } else {
      ink.hline(a.x, b.x, a.y, dash, c, false);
    }
  } else if a.x > clear.min.x && a.x < clear.max.x {
    ink.vline(a.x, a.y, clear.min.y.max(a.y), dash, c, false);
    ink.vline(a.x, clear.max.y.min(b.y), b.y, dash, c, false);
  } else {
    ink.vline(a.x, a.y, b.y, dash, c, false);
  }
}

/// A name of a part of the instrument, its baseline at `base`; none where the words of the visual stand.
fn cap(pen: &mut Pen, t: &str, x: f32, base: f32, align: egui::Align) {
  let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
  let x = match align {
    egui::Align::Min => x,
    egui::Align::Center => x - w / 2.0,
    egui::Align::Max => x - w,
  };
  if free(pen, Rect::from_min_max(pos2(x, base - 8.0), pos2(x + w, base + 2.0))) {
    pen.text_at(FaceId::VisCap, FaceId::VisCapNum, t, x, base, false, Ink::ink3());
  }
}

/// The same as a tag, its top at `top`.
fn head(pen: &mut Pen, t: &str, x: f32, top: f32) {
  let w = pen.tag_width(t);
  if free(pen, Rect::from_min_size(pos2(x, top), vec2(w, CAP_LINE))) {
    pen.tag(t, x, top, Ink::ink3());
  }
}

fn free(pen: &Pen, r: Rect) -> bool {
  pen.gap.is_none_or(|g| !g.words.expand2(vec2(6.0, 2.0)).intersects(r))
}

/// The word's own bits, which are known whatever computes the cells: of cell `i` in plane `k` of its `g`th
/// neighbour (0 the cell itself).
fn bits(d: &WordData, g: usize, k: usize) -> u32 {
  use ghl::Pos;
  let p = std::iter::once(Pos::C).chain(d.nbhd.iter().copied()).nth(g).unwrap_or(Pos::C);
  let (dx, dy) = p.offset();
  (0..32i32).filter(|i| d.around.get(((1 + dy) * 96 + 32 + i + dx) as usize).is_some_and(|s| s >> k & 1 == 1)).fold(0, |b, i| b | 1 << i)
}

/// The visual drawn: its instrument, where the gap leaves room for one, and the line with its contacts.
pub fn draw(pen: &mut Pen, d: &VisDraw, e: &Empty, g: &Gap) {
  let r = room(d.id, d.rect, d.step, d.corner.as_ref().map(|c| c.cells));
  if d.step == DRAWN && d.id == VisId::Selection {
    // (on no plate: the black its cells stand on, and its name over its top edge)
    pen.plain(Plain::Ground, |ink| ink.fill_under(r.min.x, r.min.y, r.width(), r.height(), [0.0, 0.0, 0.0, 0.8], 1.0));
    sel::named(pen, d.rect);
  }
  let word = d.got.as_ref().and_then(|g| g.data.downcast_ref::<WordData>()).filter(|_| d.id == VisId::Network);
  let ends = if g.lit { instrument(pen, &e.unlit, r, g, word) } else { (r.min.x, r.max.x) };
  if g.ring > 0.0 {
    line(pen, e.why.kind(), g, ends);
  }
}

/// The line: from `from` to the first contact, open, and from the second to `to`; the contacts by the
/// kind of the reason. (One that is on its way has the spinner for its first, which the chrome places.)
fn line(pen: &mut Pen, kind: Kind, g: &Gap, (from, to): (f32, f32)) {
  let (c, dash) = match kind {
    Kind::Here => (at(Ink::hot(), "--k-s6"), Some((3.0, 3.0))),
    _ => (rgba(Ink::chrome2()), None),
  };
  let turn = if kind == Kind::Coming { spinner(g.ring) / 2.0 } else { g.ring };
  pen.plain(Plain::Unlit, |ink| {
    ink.hline(from, g.left - turn, g.y, dash, c, false);
    ink.hline(g.right + g.ring, to, g.y, dash, c, false);
    let w = 1.0;
    if kind != Kind::Coming {
      ink.ring(g.left, g.y, g.ring, w, c, 1.0);
    }
    ink.ring(g.right, g.y, g.ring, w, c, 1.0);
    if kind == Kind::Now {
      // the switch that stands open: its arm, up from the first contact
      let (cos, sin) = (0.7f32.cos(), 0.7f32.sin());
      let long = if g.ring > 3.5 { 15.0 } else if g.ring > 3.0 { 10.0 } else { 6.0 };
      let arm = |r: f32| pos2(g.left + r * cos, g.y - r * sin);
      ink.polyline(vec![arm(g.ring), arm(g.ring + long)], 1.0, c, 1.0);
    }
  });
}

/// The side of the spinner in the place of a contact of radius `ring`.
pub fn spinner(ring: f32) -> f32 {
  if ring > 3.5 {
    16.0
  } else {
    9.0
  }
}

/// An instrument in its room `r`, unlit: where the line comes from and where it goes.
fn instrument(pen: &mut Pen, u: &Unlit, r: Rect, g: &Gap, word: Option<&WordData>) -> (f32, f32) {
  let (w, h) = (r.width(), r.height());
  let (x0, y0) = (r.min.x, r.min.y);
  let on = |x: f32, y: f32| pos2(x0 + x, y0 + y);
  let clear = g.clear();
  // the two points where wires run together with the line
  let (xl, xr) = (g.left - g.ring - g.lead, g.right + g.ring + g.lead);
  match u {
    Unlit::Wires { near, planes } => {
      let Some(l) = Wires::of(r.size(), near.len(), *planes as usize) else { return (r.min.x, r.max.x) };
      let known = |g: usize, k: usize| word.filter(|d| d.nbhd.len() + 1 == near.len() && d.around.len() == 288).map_or(0, |d| bits(d, g, k));
      pen.plain(Plain::Unlit, |ink| {
        let mut row = |x: f32, y: f32, ones: u32| {
          for i in 0..32 {
            let c = if ones >> i & 1 == 1 { known_ink() } else { fill_ink() };
            ink.fill(x0 + x + i as f32 * l.q, y0 + y - l.hh, l.q - 1.0, 2.0 * l.hh, c, 1.0);
          }
        };
        for i in 0..l.n {
          row(l.mx, l.row(i), known(i / l.planes, i % l.planes));
        }
        for k in 0..l.planes {
          row(l.ox, l.out(k), 0);
        }
        let ins = (0..l.n).map(|i| (on(l.mx + 32.0 * l.q + l.q, l.row(i)), pos2(xl, g.y)));
        wires(ink, ins.chain((0..l.planes).map(|k| (pos2(xr, g.y), on(l.ox - l.q, l.out(k))))));
        for k in 0..near.len() {
          let (a, b) = (y0 + l.row(k * l.planes) - l.hh, y0 + l.row((k + 1) * l.planes - 1) + l.hh);
          let x = x0 + l.mx - 8.5;
          ink.fill(x, a, 1.0, b - a, line_ink(), 1.0);
          ink.fill(x, a, 3.0, 1.0, line_ink(), 1.0);
          ink.fill(x, b - 1.0, 3.0, 1.0, line_ink(), 1.0);
        }
      });
      for (k, name) in near.iter().enumerate() {
        let mid = (l.row(k * l.planes) + l.row((k + 1) * l.planes - 1)) / 2.0;
        cap(pen, name, x0 + l.mx - 14.0, y0 + mid + 3.5, egui::Align::Max);
      }
      let words = if l.q > 4.0 { "the cell, next: a row a bit-plane" } else { "the cell, next" };
      cap(pen, words, x0 + l.ox, y0 + l.out(0) - l.hh - 8.0, egui::Align::Min);
      (xl, xr)
    }
    Unlit::Lanes => {
      let Some(l) = Lanes::of(r.size()) else { return (r.min.x, r.max.x) };
      let (wh, th) = (ROWS as f32 * l.z - 1.0, TILE.1 as f32 * l.z - 1.0);
      let (ww, tw) = (l.wide(ACROSS), l.wide(TILE.0));
      let inset = (ROWS - TILE.1) / 2;
      let (wx, tx, wy) = (4.0, w - 4.0 - tw, ((h - wh) / 2.0).round());
      let ty = wy + inset as f32 * l.z;
      let bar = (l.z - 1.0).max(1.0);
      pen.plain(Plain::Unlit, |ink| {
        for j in 0..ROWS {
          for c in 0..ACROSS {
            let own = (inset..inset + TILE.1).contains(&j) && (1..=TILE.0).contains(&c);
            ink.fill(x0 + wx + c as f32 * (l.lw + l.g), y0 + wy + j as f32 * l.z, l.lw, bar, if own { fill_ink() } else { faint_ink() }, 1.0);
          }
        }
        for j in 0..TILE.1 {
          for c in 0..TILE.0 {
            ink.fill(x0 + tx + c as f32 * (l.lw + l.g), y0 + ty + j as f32 * l.z, l.lw, bar, fill_ink(), 1.0);
          }
        }
        let every = if l.z > 2.0 { 4 } else { 8 };
        let ins = (every / 2..ROWS).step_by(every).map(|j| (on(wx + ww + 5.0, wy + j as f32 * l.z), pos2(xl, g.y)));
        wires(ink, ins.chain((every / 2..TILE.1).step_by(every).map(|j| (pos2(xr, g.y), on(tx - 5.0, ty + j as f32 * l.z)))));
        for x in [wx + l.lw + l.g, tx] {
          ink.frame_round(x0 + x - 2.0, y0 + ty - 2.0, tw + 4.0, th + 4.0, line_ink(), 1.0);
        }
      });
      let narrow = w < 560.0;
      cap(pen, if narrow { "the window" } else { "the window: 4 × 80 lanes" }, x0 + wx, y0 + wy - 7.0, egui::Align::Min);
      cap(pen, if narrow { "the tile" } else { "its tile, 16 generations on" }, x0 + tx + tw, y0 + ty - 9.0, egui::Align::Max);
      (xl, xr)
    }
    Unlit::Entry(side) => {
      let Some((s, _)) = entry(r.size()) else { return (r.min.x, r.max.x) };
      let (nx, ny) = (0.0, (h / 2.0 + 6.0 - s / 2.0).round());
      let (mx, my) = (w - s / 2.0, ny + s / 4.0);
      pen.plain(Plain::Unlit, |ink| {
        for (x, y, s) in [(nx, ny, s), (mx, my, s / 2.0)] {
          ink.fill(x0 + x, y0 + y, s, s, faint_ink(), 1.0);
          ink.frame(x0 + x, y0 + y, s, s, line_ink(), 1.0);
        }
        ink.fill(x0 + nx + s / 2.0, y0 + ny, 1.0, s, line_ink(), 1.0);
        ink.fill(x0 + nx, y0 + ny + s / 2.0, s, 1.0, line_ink(), 1.0);
        let quarters = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].map(|(i, j)| on(nx + s * i, ny + s * j));
        wires(ink, quarters.map(|p| (p, pos2(xl, g.y))).into_iter().chain([(pos2(xr, g.y), pos2(x0 + mx, g.y))]));
        for p in quarters {
          ink.fill(p.x - 1.5, p.y - 1.5, 3.0, 3.0, known_ink(), 1.0);
        }
      });
      let narrow = w < 560.0;
      let n = crate::app::values::group(*side);
      cap(pen, &if narrow { "the node".to_string() } else { format!("the node: {n} × {n} cells") }, x0 + nx, y0 + ny - 7.0, egui::Align::Min);
      let on = format!("its middle, up to {} generations on", crate::app::values::group((*side / 4).max(1)));
      cap(pen, if narrow { "its middle" } else { &on }, x0 + mx + s / 2.0, y0 + my - 7.0, egui::Align::Max);
      (xl, xr)
    }
    Unlit::Slots | Unlit::Windows => {
      let (p, s) = squares(matches!(u, Unlit::Slots), w);
      let (nx, ny) = (((w + p - s) / p).floor(), ((h + p - s) / p).floor());
      let (sx, sy) = (((w - nx * p + p - s) / 2.0).round(), ((h - ny * p + p - s) / 2.0).round());
      pen.plain(Plain::Unlit, |ink| {
        for j in 0..ny as usize {
          for i in 0..nx as usize {
            let c = Rect::from_min_size(on(sx + i as f32 * p, sy + j as f32 * p), vec2(s, s));
            // (none half hidden: behind the words, or under the line)
            if !c.intersects(clear) && (c.center().y - g.y).abs() > s / 2.0 + 1.5 {
              ink.fill(c.min.x, c.min.y, s, s, faint_ink(), 1.0);
            }
          }
        }
      });
      (x0 + sx, x0 + sx + nx * p - p + s)
    }
    Unlit::Blocks => {
      // blocks of 32 cells across, a row a gate
      let row = rows(w);
      let cell = row - 1.0;
      let (bw, gap) = (32.0 * cell, 22.0 * cell);
      let n = ((w + gap) / (bw + gap)).floor().max(1.0);
      let left = ((w - n * (bw + gap) + gap) / 2.0).round();
      pen.plain(Plain::Unlit, |ink| {
        for b in 0..n as usize {
          for j in 0..(h / row) as usize {
            let bar = Rect::from_min_size(on(left + b as f32 * (bw + gap), j as f32 * row), vec2(bw, row - 1.0));
            if (bar.center().y - g.y).abs() > row / 2.0 + 1.0 {
              past(ink, bar, clear, faint_ink());
            }
          }
        }
      });
      (r.min.x, r.max.x)
    }
    Unlit::Field => {
      pen.plain(Plain::Unlit, |ink| {
        // (its frame, but where the words take the whole of its height)
        for (x, y, w, h) in [(x0, y0, w, 1.0), (x0, r.max.y - 1.0, w, 1.0), (x0, y0, 1.0, h), (r.max.x - 1.0, y0, 1.0, h)] {
          past(ink, Rect::from_min_size(pos2(x, y), vec2(w, h)), clear, line_ink());
        }
        let every = if w < 560.0 { 32.0 } else { 64.0 };
        let (nx, ny) = ((w / every).ceil() as usize, (h / every).ceil() as usize);
        for i in 1..nx {
          let x = (x0 + i as f32 * every).round() + 0.5;
          grid(ink, pos2(x, y0), pos2(x, r.max.y), clear);
        }
        for j in 1..ny {
          let y = (y0 + j as f32 * every).round() + 0.5;
          if (y - g.y).abs() > 4.0 {
            grid(ink, pos2(x0, y), pos2(r.max.x, y), clear);
          }
        }
      });
      (r.min.x, r.max.x)
    }
    Unlit::Columns(names) => {
      // (the last is what the row gives: one state, a narrow column)
      let (gap, last, top) = (6.0, 12.0, 16.0);
      let n = names.len().saturating_sub(1).max(1);
      let cw = ((w - last - n as f32 * gap) / n as f32).max(4.0);
      let row = rows(w);
      pen.plain(Plain::Unlit, |ink| {
        for j in 0..((h - top) / row) as usize {
          let y = top + j as f32 * row;
          if (y0 + y + (row - 1.0) / 2.0 - g.y).abs() <= row / 2.0 + 1.0 {
            continue; // (the line runs there)
          }
          for k in 0..=n {
            past(ink, Rect::from_min_size(on(k as f32 * (cw + gap), y), vec2(if k == n { last } else { cw }, row - 1.0)), clear, faint_ink());
          }
        }
      });
      let widest = names[..n].iter().map(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t)).fold(0.0, f32::max);
      if widest + 4.0 <= cw {
        for (k, name) in names[..n].iter().enumerate() {
          cap(pen, name, x0 + k as f32 * (cw + gap), y0 + top - 6.0, egui::Align::Min);
        }
        cap(pen, names[n], x0 + w, y0 + top - 6.0, egui::Align::Max);
      }
      (r.min.x, r.max.x)
    }
    Unlit::Timeline => {
      let axis = (y0 + 22.0).round() + 0.5;
      let n = ((w / 70.0).floor() as usize).clamp(4, 24);
      pen.plain(Plain::Unlit, |ink| {
        ink.hline(x0, x0 + w, axis, None, line_ink(), false);
        for k in 0..=n {
          let x = (x0 + (w - 1.0) * k as f32 / n as f32).round() + 0.5;
          ink.vline(x, axis - 12.0, axis, None, line_ink(), false);
        }
        // (the rows of the races' list)
        let mut y = y0 + 64.0;
        while y + 10.0 <= r.max.y {
          if (y + 5.0 - g.y).abs() > 9.0 {
            for (a, b) in [(0.0, 0.16), (0.36, 0.56), (0.76, 1.0)] {
              past(ink, Rect::from_min_max(pos2(x0 + a * w, y), pos2(x0 + b * w, y + 10.0)), clear, faint_ink());
            }
          }
          y += 18.0;
        }
      });
      for k in 0..=n {
        let align = if k == 0 { egui::Align::Min } else if k == n { egui::Align::Max } else { egui::Align::Center };
        cap(pen, &format!("{} s", 5 * k), x0 + w * k as f32 / n as f32, axis + 14.0, align);
      }
      for (t, a) in [("at", 0.0), ("held by", 0.36), ("won by", 0.76)] {
        head(pen, t, x0 + a * w, y0 + 46.0);
      }
      (r.min.x, r.max.x)
    }
    Unlit::Pictures => {
      let (pw, gap) = if w < 560.0 { (88.0, 8.0) } else if w < 1700.0 { (150.0, 12.0) } else { (300.0, 20.0) };
      let ph = (pw * 0.68f32).round();
      let under = 18.0;
      let (nx, ny) = (((w + gap) / (pw + gap)).floor().max(1.0), ((h + gap) / (ph + under + gap)).floor().max(1.0));
      let left = ((w - nx * (pw + gap) + gap) / 2.0).round();
      let mut names = Vec::new();
      pen.plain(Plain::Unlit, |ink| {
        for k in 0..(nx * ny) as usize {
          let (i, j) = (k % nx as usize, k / nx as usize);
          let f = Rect::from_min_size(on(left + i as f32 * (pw + gap), j as f32 * (ph + under + gap)), vec2(pw, ph));
          let whole = Rect::from_min_max(f.min, f.max + vec2(0.0, under));
          if whole.intersects(clear) || (whole.min.y..=whole.max.y).contains(&g.y) {
            continue;
          }
          ink.fill(f.min.x, f.min.y, pw, ph, faint_ink(), 1.0);
          ink.frame(f.min.x, f.min.y, pw, ph, line_ink(), 1.0);
          names.push((k as i32, pos2(f.min.x, f.max.y + 12.0)));
        }
      });
      for (k, p) in names {
        cap(pen, &power(2, 10 + k), p.x, p.y, egui::Align::Min);
      }
      (r.min.x, r.max.x)
    }
    Unlit::Bars => {
      let foot = 26.0;
      let axis = (r.max.y - foot).round() + 0.5;
      pen.plain(Plain::Unlit, |ink| {
        let mut y = y0 + 2.0;
        while y + 10.0 <= axis - 6.0 {
          if (y + 5.0 - g.y).abs() > 9.0 {
            past(ink, Rect::from_min_size(pos2(x0, y), vec2(w, 10.0)), clear, faint_ink());
          }
          y += 18.0;
        }
        ink.hline(x0, r.max.x, axis, None, line_ink(), false);
        for k in 0..4 {
          let x = (x0 + (w - 1.0) * k as f32 / 3.0).round() + 0.5;
          ink.vline(x, axis, axis + 4.0, None, line_ink(), false);
        }
      });
      for (k, t) in ["1", "10", "100", "1,000"].into_iter().enumerate() {
        let align = [egui::Align::Min, egui::Align::Center, egui::Align::Center, egui::Align::Max][k];
        cap(pen, t, x0 + w * k as f32 / 3.0, axis + 15.0, align);
      }
      (r.min.x, r.max.x)
    }
    Unlit::Chart(a) => match plot(r.size(), a) {
      Some(p) => chart(pen, a, r, p.translate(r.min.to_vec2()), g),
      None => (r.min.x, r.max.x),
    },
    Unlit::Tiles => {
      let Some(p) = tiles(r.size()).map(|p| p.translate(r.min.to_vec2())) else { return (r.min.x, r.max.x) };
      let n = if p.height() < 260.0 { 2 } else { 4 };
      let m = if w < 560.0 { 4 } else { 8 };
      let root = r.max.y - 16.0;
      let mut labels = Vec::new();
      pen.plain(Plain::Unlit, |ink| {
        for k in 0..=n {
          let y = (p.max.y - p.height() * k as f32 / n as f32).round() + 0.5;
          if (y - g.y).abs() < 11.0 {
            continue; // (the line runs there)
          }
          grid(ink, pos2(p.min.x - 6.0, y), pos2(p.max.x, y), clear);
          labels.push((format!("{}", 16 * k / n), pos2(p.min.x - 10.0, y + 3.0), egui::Align::Max));
        }
        for k in 0..=m {
          let x = (p.min.x + p.width() * k as f32 / m as f32).round() + 0.5;
          ink.vline(x, p.min.y - 5.0, p.min.y, None, line_ink(), false);
          labels.push((crate::app::values::group(4096 * k as u64 / m as u64), pos2(x, p.min.y - 9.0), if k == m { egui::Align::Max } else { egui::Align::Center }));
        }
        for (name, a) in [("stepped", 0.3), ("asleep", 0.76)] {
          let x = p.min.x + p.width() * a;
          ink.ring(x, root, 9.0, 1.0, line_ink(), 1.0);
          ink.fill(x - 1.5, root - 1.5, 3.0, 3.0, known_ink(), 1.0);
          labels.push((name.to_string(), pos2(x - 16.0, root + 4.0), egui::Align::Max));
        }
      });
      for (t, p, a) in labels {
        cap(pen, &t, p.x, p.y, a);
      }
      (r.min.x, r.max.x)
    }
    Unlit::Corners => {
      let c = (h / 8.0).min(26.0);
      pen.plain(Plain::Unlit, |ink| {
        corners(ink, r.shrink(1.0), c, share(Ink::chrome(), 0.8));
        let (nx, ny) = ((((w - 2.0 * c) / 64.0).round() as usize).max(4), (((h - 2.0 * c) / 32.0).round() as usize).max(2));
        for i in 1..nx {
          let x = (x0 + w * i as f32 / nx as f32).round() + 0.5;
          ink.vline(x, y0 + 1.0, y0 + 6.0, None, line_ink(), false);
          ink.vline(x, r.max.y - 6.0, r.max.y - 1.0, None, line_ink(), false);
        }
        for j in 1..ny {
          let y = (y0 + h * j as f32 / ny as f32).round() + 0.5;
          if (y - g.y).abs() > 8.0 {
            ink.hline(x0 + 1.0, x0 + 6.0, y, None, line_ink(), false);
            ink.hline(r.max.x - 6.0, r.max.x - 1.0, y, None, line_ink(), false);
          }
        }
        let x = (x0 + w / 2.0).round() + 0.5;
        if clear.min.y > y0 + 34.0 {
          ink.vline(x, y0 + 1.0, (clear.min.y - 6.0).min(y0 + 40.0), None, line_ink(), false);
        }
        if r.max.y - clear.max.y > 34.0 {
          ink.vline(x, (clear.max.y + 6.0).max(r.max.y - 40.0), r.max.y - 1.0, None, line_ink(), false);
        }
      });
      (r.min.x + 1.0, r.max.x - 1.0)
    }
    Unlit::Frame => {
      pen.plain(Plain::Unlit, |ink| corners(ink, r, 14.0, line_ink()));
      (r.min.x, r.max.x)
    }
  }
}

/// The four corners of a frame, each arm `c` long.
fn corners(ink: &mut Brush, r: Rect, c: f32, ink_of: C) {
  for (x, y, i, j) in [(r.min.x, r.min.y, 1.0, 1.0), (r.max.x, r.min.y, -1.0, 1.0), (r.min.x, r.max.y, 1.0, -1.0), (r.max.x, r.max.y, -1.0, -1.0)] {
    let t = ink.hair();
    let (ax, ay) = (if i > 0.0 { x } else { x - c }, if j > 0.0 { y } else { y - t });
    ink.fill(ax, ay, c, t, ink_of, 1.0);
    let (ax, ay) = (if i > 0.0 { x } else { x - t }, if j > 0.0 { y + t } else { y - c });
    ink.fill(ax, ay, t, c - t, ink_of, 1.0);
  }
}

/// `base` to the power `k`, its exponent raised.
fn power(base: u32, k: i32) -> String {
  format!("{base}{}", super::plot::raised(k))
}

/// A series' two axes with their ticks, and no line on them.
fn chart(pen: &mut Pen, a: &Axes, r: Rect, p: Rect, g: &Gap) -> (f32, f32) {
  let clear = g.clear();
  let words = |t: &Tick| match t {
    Tick::Is(t) => t.to_string(),
    Tick::Power(b, k) => power(*b, *k as i32),
  };
  let (nx, ny) = (a.xs.len() - 1, a.ys.len() - 1);
  let x_at = |k: usize| (p.min.x + p.width() * k as f32 / nx as f32).round() + 0.5;
  let y_at = |k: usize| (p.max.y - p.height() * k as f32 / ny as f32).round() + 0.5;
  pen.plain(Plain::Unlit, |ink| {
    for k in 0..=nx {
      grid(ink, pos2(x_at(k), p.min.y), pos2(x_at(k), p.max.y), clear);
      ink.vline(x_at(k), p.max.y, p.max.y + 4.0, None, line_ink(), false);
    }
    for k in 0..=ny {
      if (y_at(k) - g.y).abs() > 4.0 {
        grid(ink, pos2(p.min.x, y_at(k)), pos2(p.max.x, y_at(k)), clear);
      }
      ink.hline(p.min.x - 4.0, p.min.x, y_at(k), None, line_ink(), false);
    }
    ink.hline(p.min.x, p.max.x, p.max.y + 0.5, None, line_ink(), false);
    ink.vline(p.min.x - 0.5, p.min.y, p.max.y, None, line_ink(), false);
  });
  for (k, t) in a.xs.iter().enumerate() {
    let align = if k == 0 { egui::Align::Min } else if k == nx { egui::Align::Max } else { egui::Align::Center };
    cap(pen, &words(t), x_at(k), p.max.y + 15.0, align);
  }
  for (k, t) in a.ys.iter().enumerate() {
    cap(pen, &words(t), p.min.x - 7.0, y_at(k) + 3.5, egui::Align::Max);
  }
  head(pen, a.up, p.min.x, p.min.y - 5.0 - CAP_LINE + 1.0);
  let w = pen.tag_width(a.across);
  head(pen, a.across, p.max.x - w, r.max.y - CAP_LINE);
  (p.min.x, p.max.x)
}
