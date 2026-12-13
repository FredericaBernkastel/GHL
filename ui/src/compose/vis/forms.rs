//! The other ways of computing a rule, as visuals (ui/spec.html, Visuals: the rule as a circuit):
//! the paths of a kernel that branches on a cell's own state (`visrule.paths`), drawn as their
//! drawings draw them (`ui/tools/vis/rule.js`), from the library's answer (`Universe::word`).

use std::hash::{Hash, Hasher};

use egui::{epaint::Shape, pos2, Color32, Rect};

use super::{net::Style, rgba, Pen, Swatch, Td, CAP_LINE};
use crate::{
  app::{
    values::group,
    visuals::{Got, WordKept},
  },
  compose::{chrome::FaceId, theme::Ink},
  vis::WordData,
};

/// The tree of a step (`tree` of rule.js): a place's width, an icon's side, the room for the rows'
/// names, the heights of the two fans, the weight of a line, and what stands under a state.
struct Tree {
  p: f32,
  size: u32,
  gut: f32,
  fan: f32,
  drop: f32,
  w: f32,
  counts: bool,
  names: bool,
  root: &'static str,
}

impl Tree {
  fn boxed(&self) -> f32 {
    self.size as f32 + 2.0
  }
  /// The states' row's top, the fibres' start, the cells' row's top, and the height.
  fn rows(&self) -> (f32, f32, f32, f32) {
    let ys = 9.0 + self.fan;
    let under = if self.counts {
      if self.names {
        32.0
      } else {
        14.0
      }
    } else {
      0.0
    };
    let y1 = ys + self.boxed() + under + 3.0;
    let yc = y1 + self.drop;
    (ys, y1, yc, yc + self.boxed())
  }
  fn left(&self, i: usize) -> f32 {
    // (the drawings' `>> 1`: a whole pixel)
    self.gut + i as f32 * self.p + ((self.p - self.boxed()) / 2.0).floor()
  }
  fn mid(&self, i: usize) -> f32 {
    self.left(i) + self.boxed() / 2.0
  }
  fn width(&self) -> f32 {
    self.gut + 32.0 * self.p
  }
}

/// A vertical curve from `(xa, ya)` to `(xb, yb)` (`curve` of rule.js), `w` wide.
fn curve(xa: f32, ya: f32, xb: f32, yb: f32, w: f32) -> Shape {
  let m = (yb - ya) * 0.55;
  let pts = [pos2(xa, ya), pos2(xa, ya + m), pos2(xb, yb - m), pos2(xb, yb)];
  Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, egui::Stroke::new(w, Color32::WHITE)))
}

fn disc(x: f32, y: f32, r: f32) -> Shape {
  Shape::circle_filled(pos2(x, y), r, Color32::WHITE)
}

/// The word's cells now, by state: how many cells are in each, and the states taken as bits.
fn by_state(cells: &[u8], states: usize) -> Vec<u32> {
  let mut by = vec![0u32; states.max(1)];
  for &c in cells {
    if let Some(b) = by.get_mut(c as usize) {
      *b += 1;
    }
  }
  by
}

/// A cell of the tree as Golly draws it enlarged: the grid's colour round black, its icon in it.
fn cell(pen: &mut Pen, t: &Tree, x: f32, y: f32, s: u8, alpha: f32, light: f32) {
  let b = t.boxed();
  let mut g = rgba(super::rule::GRID);
  g[3] *= alpha;
  pen.fill(x, y, b, b, g, 1.0);
  pen.fill(x + 1.0, y + 1.0, t.size as f32, t.size as f32, [0.0, 0.0, 0.0, alpha], 1.0);
  if s != 0 {
    pen.icon(t.size, s, x + 1.0, y + 1.0, light, alpha);
  }
}

/// The tree at `(x, y)`: its branch at the root, a line to each state the word's cells are in, a
/// line from every cell to its state; places fixed, only the lines change. Lit: the paths taken
/// (a path new since the generation before at the peak), a cell that changed flashing with a
/// spark on its leaf.
fn tree(pen: &mut Pen, t: &Tree, d: &WordData, before: Option<&WordData>, x: f32, y: f32, since: f64) {
  let ns = d.states.clamp(1, 32) as usize;
  let a = d.word();
  let a0 = before.filter(|b| (b.x0, b.y) == (d.x0, d.y)).map(|b| b.word());
  let by = by_state(a, ns);
  let by0 = a0.map(|a0| by_state(a0, ns));
  let (ys, y1, yc, _) = t.rows();
  let (rx, ry) = (t.gut + 16.0 * t.p, 9.0);
  let glow = |a: f32| {
    let mut c = rgba(Ink::glow());
    c[3] = a;
    c
  };
  let (lit, peak) = (pen.light.factor(0.5, false, 0.0), pen.light.factor(1.0, false, 0.0));
  let mut shapes = Vec::new();
  let mut styles: Vec<Style> = Vec::new();
  let mut off = rgba(Ink::chrome2());
  off[3] = 0.4;
  for s in 0..ns {
    let on = by[s] > 0;
    let new = on && by0.as_ref().is_some_and(|b| b[s] == 0);
    let (xs, ye) = (x + t.mid(s), y + ys - 2.0);
    if on {
      let w = t.w * (0.9 + 0.3 * (by[s] as f32 - 1.0)).min(4.6);
      shapes.push(curve(x + rx, y + ry, xs, ye, w));
      styles.push((glow(0.9), if new { peak } else { lit }));
      shapes.push(disc(xs, y + y1, 1.6 * t.w));
      styles.push((rgba(Ink::hot()), lit));
    } else {
      shapes.push(curve(x + rx, y + ry, xs, ye, 0.6));
      styles.push((off, 1.0));
    }
  }
  for (i, &c) in a.iter().enumerate() {
    shapes.push(curve(x + t.mid(c as usize % ns.max(1)), y + y1, x + t.mid(i), y + yc - 2.0, 0.9 * t.w));
    styles.push((glow(0.9), lit));
  }
  for i in 0..32 {
    shapes.push(disc(x + t.mid(i), y + yc - 2.0, 1.3 * t.w));
    styles.push((rgba(Ink::hot()), 1.0));
  }
  shapes.push(disc(x + rx, y + ry, 3.5 * (t.w + 0.2).min(1.3)));
  styles.push((rgba(Ink::hot()), 1.0));
  let mut h = std::hash::DefaultHasher::new();
  (a, a0, x.to_bits(), y.to_bits(), t.p.to_bits()).hash(&mut h);
  pen.shapes(&format!("paths {:x}", h.finish()), shapes, styles);
  // the states and the cells, as Golly draws them; what changed flashes
  for s in 0..ns {
    let on = by[s] > 0;
    let new = on && by0.as_ref().is_some_and(|b| b[s] == 0);
    cell(pen, t, x + t.left(s), y + ys, s as u8, if on { 1.0 } else { 0.32 }, pen.light.factor(0.0, new, since));
  }
  for (i, &c) in a.iter().enumerate() {
    let changed = a0.is_some_and(|a0| a0[i] != c);
    cell(pen, t, x + t.left(i), y + yc, c, 1.0, pen.light.factor(0.0, changed, since));
  }
  for (i, &c) in a.iter().enumerate() {
    if a0.is_some_and(|a0| a0[i] != c) && since < pen.light.fall {
      pen.spark(x + t.mid(i), y + yc - 2.0);
    }
  }
  // the words
  let (face, nums) = if t.names { (FaceId::VisCap12, FaceId::VisBodyNum) } else { (FaceId::VisCap, FaceId::VisCapNum) };
  pen.text_at(face, nums, t.root, x + rx + 10.0, y + ry + 2.0, false, Ink::ink2());
  let b = t.boxed();
  pen.text_at(face, nums, if t.names { "the states" } else { "states" }, x + t.gut - 8.0, y + ys + b / 2.0 + 3.5, true, Ink::ink2());
  pen.text_at(face, nums, if t.names { "the cells" } else { "cells" }, x + t.gut - 8.0, y + yc + b / 2.0 + 3.5, true, Ink::ink2());
  let centred = |pen: &mut Pen, s: &str, cx: f32, base: f32, c: Color32| {
    let w = pen.line_width(face, nums, s);
    pen.text_at(face, nums, s, cx - w / 2.0, base, false, c);
  };
  for s in 0..ns {
    if t.names {
      centred(pen, &s.to_string(), x + t.mid(s), y + ys + b + 12.0, Ink::ink3());
    }
    if t.counts && by[s] > 0 {
      centred(pen, &by[s].to_string(), x + t.mid(s), y + ys + b + if t.names { 26.0 } else { 12.0 }, Ink::ink());
    }
  }
}

/// A number among a caption's words set as a figure (`fig` of rule.js): the numbers' face at the
/// caption's size in the ink, right-aligned in `room` digits; where the words after it begin.
fn figure(pen: &mut Pen, n: &str, room: usize, x: f32, top: f32) -> f32 {
  let ch = pen.width(FaceId::VisKeyNum, "0", 0.0);
  let w = pen.width(FaceId::VisKeyNum, n, 0.0);
  let box_w = w.max(ch * room as f32);
  let base = pen.baseline(FaceId::VisCap, top, CAP_LINE);
  let ntop = base - pen.baseline(FaceId::VisKeyNum, 0.0, CAP_LINE);
  pen.num(FaceId::VisKeyNum, n, x + box_w - w, ntop, CAP_LINE, rgba(Ink::ink()), 1.0);
  x + box_w
}

/// The tree's keys (`KEYS` of rule.js).
fn keys() -> Vec<(Color32, &'static str, Swatch)> {
  vec![(Ink::glow(), "a path taken: the thicker, the more cells take it", Swatch::Line), (Ink::chrome2(), "a path no cell of the word takes", Swatch::Line)]
}

/// `visrule.paths`: the paths a kernel that branches on a cell's own state takes for the word.
pub fn paths(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let Some(w) = &d.lanes else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let kept = got.derived.as_ref().and_then(|k| k.downcast_ref::<WordKept>());
  let hist: Vec<(u64, u32, u32)> = kept.map(|k| k.paths.iter().copied().collect()).unwrap_or_default();
  let n = w.paths.len();
  let ns = d.states.clamp(1, 32);
  match step {
    0 => {
      // the reading at the foot; the word as 32 pixels of three at the right, six over the foot
      let words = format!("paths taken, of the {ns} the kernel has");
      let bottom = b.max.y;
      pen.read(&n.to_string(), &words, x, bottom, 100.0);
      pen.raster(d.word(), 32, b.max.x - 96.0, bottom - 6.0 - 3.0, 3.0, None, since);
    }
    1 => {
      let t = Tree { p: 10.0, size: 7, gut: 44.0, fan: 30.0, drop: 46.0, w: 0.8, counts: false, names: false, root: "the kernel's branch" };
      tree(pen, &t, d, before, x, y, since);
      let ty = y + t.rows().3 + 8.0;
      // the figure, then the words, wrapping within the panel: the first line's room is what the
      // figure leaves
      let at = figure(pen, &n.to_string(), 2, x, ty);
      let words = format!("paths taken of {ns}: a kernel that branches on the cell's own state runs each in turn, for the cells that take it");
      let space = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, " ");
      let mut lines: Vec<String> = Vec::new();
      for word in words.split(' ') {
        let room = if lines.len() <= 1 { b.max.x - at - space } else { b.width() };
        match lines.last_mut() {
          Some(l) if pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &format!("{l} {word}")) <= room => {
            l.push(' ');
            l.push_str(word);
          }
          _ => lines.push(word.to_string()),
        }
      }
      let mut ly = ty;
      for (k, l) in lines.iter().enumerate() {
        pen.cap(l, if k == 0 { at + space } else { x }, ly, Ink::ink2());
        ly += CAP_LINE;
      }
      pen.keys(&keys(), x, ly + 8.0);
    }
    2 => {
      let t = Tree { p: 20.0, size: 15, gut: 56.0, fan: 44.0, drop: 108.0, w: 1.0, counts: true, names: false, root: "the kernel: one branch, on the cell's own state" };
      tree(pen, &t, d, before, x, y, since);
      let mut ty = y + t.rows().3 + 8.0;
      // the two numbers set as figures of their own width (`fig` of rule.js), the words between
      let at = figure(pen, &n.to_string(), 2, x, ty);
      let at = at
        + pen.cap(
          &format!(" paths taken of {ns}, under each the cells that take it · lanes of a vector kernel would compute every path taken for every cell and keep one: "),
          at,
          ty,
          Ink::ink2(),
        );
      let at = figure(pen, &(n * 32).to_string(), 3, at, ty);
      pen.cap(" lane results for 32 cells", at, ty, Ink::ink2());
      ty += CAP_LINE;
      ty += 8.0;
      pen.keys(&keys(), x, ty);
      ty += CAP_LINE + 8.0 + 4.0;
      let mw = b.width() - 60.0;
      let bars = (mw / 6.0).floor() as usize;
      let vals: Vec<f64> = hist.iter().rev().take(bars).rev().map(|h| h.1 as f64).collect();
      pen.meter(&vals, 12.0, x, ty, mw, 40.0, 6.0, 1.0, false);
      if let (Some(first), Some(last)) = (hist.get(hist.len().saturating_sub(bars)), hist.last()) {
        pen.cap(&format!("paths a generation, since the visual was opened: generation {} to {}", group(first.0), group(last.0)), x, ty + 40.0 + 4.0, Ink::ink2());
      }
    }
    _ => paths_max(pen, b, d, before, since, got, &hist),
  }
}

/// Paths maximized (step 4): the numbers at the left, the tree at its largest in the middle with
/// the history of the paths under it, a row a state, and the terms at the right.
fn paths_max(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64, got: &Got, hist: &[(u64, u32, u32)]) {
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let ns = d.states.clamp(1, 32) as usize;
  let by = by_state(d.word(), ns);
  let n = by.iter().filter(|&&c| c > 0).count();
  let big = (0..ns).fold(0, |m, s| if by[s] > by[m] { s } else { m });
  let ones = by.iter().filter(|&&c| c == 1).count();
  let gates = d.net.as_ref().map_or(0, |n| n.gates.len());
  // the left
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  let rows: [(&str, String); 5] = [
    ("generation", group(got.generation)),
    ("cells", format!("x {}–{}, y {}", d.x0, d.x0 + 31, d.y)),
    ("paths taken, of 32", n.to_string()),
    ("the path most cells take", format!("state {big}: {} cells", by[big])),
    ("paths of one cell", ones.to_string()),
  ];
  for (nm, v) in &rows {
    ly += pen.kv(nm, v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("A vector kernel", x, ly, lw) + 5.0;
  for (nm, v) in [("lane results computed", (n * 32).to_string()), ("of them kept", "32".into()), ("the network instead", format!("{gates} gates, once"))] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("Since the visual was opened", x, ly, lw) + 5.0;
  let lo = hist.iter().map(|h| h.1).min().unwrap_or(0);
  let hi = hist.iter().map(|h| h.1).max().unwrap_or(0);
  ly += pen.kv("fewest paths", &lo.to_string(), None, x, ly, lw) + 5.0;
  pen.kv("most paths", &hi.to_string(), None, x, ly, lw);
  // the middle: the tree, its keys, the history; at the largest of its sizes that fits (the
  // drawing's: states 52 apart in icons of 31, a generation three pixels wide), centred
  pen.part(super::Part::Middle);
  let hw = crate::app::visuals::PATHS_KEPT;
  let mut k = keys();
  k.push((Ink::ink3(), "under a state: its number, and the cells of the word that are in it", Swatch::Dot));
  let kw = pen.keys_width(&k);
  // (the states' pitch, their icons, the fan's and the fibres' heights; a generation's width, a
  // state's height in the history, the meter's height)
  type S = (f32, u32, f32, f32, f32, f32, f32);
  let options: [S; 5] = [
    (52.0, 31, 110.0, 340.0, 3.0, 12.0, 90.0),
    (40.0, 31, 90.0, 260.0, 2.0, 10.0, 70.0),
    (32.0, 15, 80.0, 200.0, 2.0, 8.0, 60.0),
    (24.0, 15, 60.0, 140.0, 1.0, 6.0, 50.0),
    (18.0, 15, 50.0, 100.0, 1.0, 5.0, 40.0),
  ];
  let tree_of = |o: S| Tree { p: o.0, size: o.1, gut: 78.0, fan: o.2, drop: o.3, w: 1.6, counts: true, names: true, root: "the kernel: one branch, on the cell's own state" };
  let size = |o: S| {
    let t = tree_of(o);
    let w = t.width().max(78.0 + hw as f32 * o.4).max(kw);
    let h = t.rows().3 + 18.0 + CAP_LINE + 28.0 + crate::compose::vis::H + 6.0 + o.6 + 6.0 + CAP_LINE + 14.0 + 32.0 * o.5 + 6.0 + CAP_LINE;
    egui::vec2(w, h)
  };
  let o = super::fitting(&options, parts.mid.size(), size);
  let t = tree_of(o);
  let mw = size(o).x;
  let mx = parts.centre(mw);
  tree(pen, &t, d, before, mx, y, since);
  let mut my = y + t.rows().3 + 18.0;
  pen.keys(&k, mx, my);
  my += CAP_LINE + 18.0 + 10.0;
  my += pen.h("Paths a generation, since the visual was opened", mx, my, mw) + 6.0;
  let (hq, hr, mh) = (o.4, o.5, o.6);
  let vals: Vec<f64> = hist.iter().map(|h| h.1 as f64).collect();
  pen.meter(&vals, 12.0, mx + 78.0, my, hw as f32 * hq, mh, hq, 1.0, false);
  my += mh + 6.0;
  if let (Some(first), Some(last)) = (hist.first(), hist.last()) {
    pen.cap(&format!("paths taken · generation {} to {} · the scale ends at 12 paths", group(first.0), group(last.0)), mx, my, Ink::ink2());
  }
  my += CAP_LINE + 6.0 + 8.0;
  // a column a generation, a row a state: lit where a cell of the word was in it; the newest at
  // the peak
  let (hx, hh) = (mx + 78.0, 32.0 * hr);
  pen.cap("state 0", hx - 8.0 - pen.line_width(FaceId::VisCap, FaceId::VisCapNum, "state 0"), my, Ink::ink2());
  pen.cap("state 31", hx - 8.0 - pen.line_width(FaceId::VisCap, FaceId::VisCapNum, "state 31"), my + hh - CAP_LINE, Ink::ink2());
  pen.fill(hx, my, hw as f32 * hq, hh, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.05], 1.0);
  let mut key = std::hash::DefaultHasher::new();
  hist.hash(&mut key);
  let x0 = hw - hist.len().min(hw);
  let tail: Vec<(u64, u32, u32)> = hist.iter().rev().take(hw).rev().copied().collect();
  pen.map_scaled(key.finish(), hw as u32, 32, hx, my, hq, hr, 1.0, |px| {
    for (i, h) in tail.iter().enumerate() {
      let newest = i + 1 == tail.len();
      for s in 0..32 {
        let on = h.2 >> s & 1 == 1;
        let c = if on { [150, 178, 214] } else { [18, 28, 46] };
        let o = (s * hw + x0 + i) * 4;
        px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(if on && newest { 2 } else { 0 }, false)]);
      }
    }
  });
  pen.frame(hx - 1.0, my - 1.0, hw as f32 * hq + 2.0, hh + 2.0, rgba(super::rule::GRID), 1.0);
  pen.cap("the same generations, a row a state: lit where a cell of the word was in that state, and the kernel took its path", hx, my + hh + 6.0, Ink::ink2());
  // the right: the terms
  pen.part(super::Part::Right);
  pen.terms(
    &[
      ("Path", "A kernel that branches on the cell's own state runs different code for each state: a path. In a word of 32 cells every distinct state is one path taken."),
      (
        "The tree",
        "The kernel's one branch is the root. A line leaves it for each of the rule's 32 states; a line joins every cell of the word to the state it is in. Places are fixed: from one generation to the next only the lines change.",
      ),
      super::rule::WORD,
      super::rule::NETWORK,
      ("Why it matters", "A branching kernel cannot step 32 cells at once unless they take one path. The network has no branches: its cost does not depend on the cells."),
    ],
    rx,
    y,
    rw,
  );
}

/// The terms of a lookup table.
const LUT: (&str, &str) = ("LUT", "A lookup table: the rule as one byte for every combination of a cell and its four neighbours, 32⁵ entries. A step is one load a cell.");
const LINES: (&str, &str) = (
  "Cache line, page",
  "The processor fetches memory 64 bytes at a time and maps it 4,096 bytes at a time. Loads spread over many lines and pages are slow; the network loads nothing.",
);

/// The word's 32 loads: each lane's states (own, N, E, S, W), its entry, and the state it gives.
fn loads(d: &WordData) -> Vec<(usize, [u8; 5], u64, u8)> {
  let Some(w) = &d.lanes else { return Vec::new() };
  let Some(e) = &w.entries else { return Vec::new() };
  let row = |r: usize, i: i64| d.around.get(r * 96 + (32 + i) as usize).copied().unwrap_or(0);
  (0..32).map(|i| (i, [w.cells[i], row(0, i as i64), row(1, i as i64 + 1), row(2, i as i64), row(1, i as i64 - 1)], e[i], w.next[i])).collect()
}

fn distinct(v: impl Iterator<Item = u64>) -> usize {
  let mut v: Vec<u64> = v.collect();
  v.sort_unstable();
  v.dedup();
  v.len()
}

fn bytes(b: u64) -> String {
  if b < 1024 {
    format!("{b} B")
  } else if b < 1 << 20 {
    format!("{:.1} KiB", b as f64 / 1024.0)
  } else {
    format!("{:.1} MiB", b as f64 / (1u64 << 20) as f64)
  }
}

/// The table as a bar of its bytes at `(x, y)`, `w` wide (`bar` of rule.js): the word above it at
/// `q` points a cell, a fibre from each cell to its entry in the cell's colour, lit, the entries
/// marked; under them the entries the cells in view address, brighter where more cells do; its
/// blocks a state of the cell itself. Returns its height.
#[allow(clippy::too_many_arguments)]
fn bar(pen: &mut Pen, d: &WordData, lut: Option<&crate::vis::LutData>, x: f32, y: f32, w: f32, q: f32, named: bool, since: f64) -> f32 {
  let top = q + 34.0;
  let bh = if named { 26.0 } else { 16.0 };
  let h = top + bh + if named { 30.0 } else { 16.0 };
  let blocks = lut.map_or(32, |l| l.blocks.len().max(1));
  let size = lut.map_or(1u64 << 25, |l| l.lut_bytes.max(1));
  let bw = w / blocks as f32;
  let wx = ((w - 32.0 * q) / 2.0).round();
  // the blocks, and the entries in view
  for k in 0..blocks {
    let (x0, x1) = ((k as f32 * bw).round(), ((k + 1) as f32 * bw).round());
    pen.fill(x + x0, y + top, x1 - x0, bh, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, if k % 2 == 1 { 0.10 } else { 0.18 }], 1.0);
  }
  if let Some(l) = lut.filter(|l| !l.bins.is_empty()) {
    let most = (1.0 + l.bins.iter().copied().max().unwrap_or(0) as f64).ln();
    let n = l.bins.len();
    for px in 0..w as usize {
      let i0 = (px as f64 / w as f64 * n as f64).floor() as usize;
      let i1 = (i0 + 1).max(((px + 1) as f64 / w as f64 * n as f64).floor() as usize).min(n);
      let v = l.bins[i0.min(n - 1)..i1].iter().copied().max().unwrap_or(0);
      if v > 0 && most > 0.0 {
        let a = 0.25 + 0.75 * (1.0 + v as f64).ln() / most;
        pen.fill(x + px as f32, y + top + 1.0, 1.0, bh - 2.0, [130.0 / 255.0, 190.0 / 255.0, 233.0 / 255.0, (a * 100.0).round() as f32 / 100.0], 1.0);
      }
    }
  }
  // the word, above
  let a = d.word();
  if q >= 8.0 {
    super::rule::icon_cells(pen, x + wx, y, q as u32 - 1, 1, a, &|_| (0.0, false), since);
  } else {
    pen.raster(a, 32, x + wx, y, q, None, since);
  }
  // a fibre from each cell to its entry, and the entries marked
  let lit = pen.light.factor(0.5, false, 0.0);
  let mut shapes = Vec::new();
  let mut styles = Vec::new();
  let mut marks = Vec::new();
  for (i, st, e, _) in loads(d) {
    let ex = e as f32 / size as f32 * w;
    let (xa, ya, xb, yb) = (x + wx + i as f32 * q + q / 2.0, y + q + 3.0, x + ex, y + top - 2.0);
    shapes.push(curve(xa, ya, xb, yb, 0.5));
    let c =
      if st[0] == 0 { rgba(Ink::chrome2()) } else { pen.palette.get(st[0] as usize).map_or([1.0; 4], |p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0]) };
    styles.push((c, lit));
    marks.push(x + ex);
  }
  let mut hh = std::hash::DefaultHasher::new();
  (a, x.to_bits(), y.to_bits(), w.to_bits(), q.to_bits()).hash(&mut hh);
  pen.shapes(&format!("loads {:x}", hh.finish()), shapes, styles);
  let (spark, l) = if pen.light.peak > 1.0 { ([1.0; 4], pen.light.peak) } else { (rgba(Ink::hot()), 1.0) };
  for m in marks {
    pen.fill(m - 0.5, y + top - 2.0, 1.0, bh + 4.0, spark, l);
  }
  // the blocks named, or the megabytes counted
  if named {
    for k in 0..blocks {
      let t = k.to_string();
      let tw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, &t, x + (k as f32 + 0.5) * bw - tw / 2.0, y + top + bh + 12.0, false, Ink::ink2());
    }
    let mib = size >> 20;
    let t = format!("the state of the cell itself: a block of {} MiB each · {mib} MiB in all", (mib / blocks as u64).max(1));
    let top_t = y + top + bh + 27.0 - pen.baseline(FaceId::VisCap, 0.0, CAP_LINE);
    pen.tag(&t, x, top_t, Ink::ink3());
  } else {
    let mib = (size >> 20).max(1) as usize;
    for k in (0..=mib).step_by(4) {
      let t = format!("{k} MiB");
      let tw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
      let tx = k as f32 * w / mib as f32;
      let tx = if k == mib {
        tx - tw
      } else if k > 0 {
        tx - tw / 2.0
      } else {
        tx
      };
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, &t, x + tx, y + top + bh + 12.0, false, Ink::ink2());
    }
  }
  h
}

fn table_keys() -> Vec<(Color32, &'static str, Swatch)> {
  vec![(Ink::glow(), "the word's 32 loads, in each cell's colour", Swatch::States), (Ink::holo2(), "entries the cells in view address", Swatch::Square)]
}

/// `visrule.table`: what a lookup table loads for the word, over the entries the cells in view
/// address.
pub fn table(pen: &mut Pen, b: Rect, step: usize, got: &Got, also: Option<&Got>) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let lut = also.and_then(|g| g.data.downcast_ref::<crate::vis::LutData>()).filter(|l| l.why.is_none());
  let since = pen.now - got.at;
  let l = loads(d);
  if l.is_empty() {
    pen.cap("a table of this rule would be too large to address", x, y, Ink::ink3());
    return;
  }
  let size = lut.map_or(1u64 << 25, |l| l.lut_bytes);
  let we = distinct(l.iter().map(|v| v.2));
  let wl = distinct(l.iter().map(|v| v.2 >> 6));
  let wp = distinct(l.iter().map(|v| v.2 >> 12));
  match step {
    0 => {
      let kept = got.derived.as_ref().and_then(|k| k.downcast_ref::<WordKept>());
      let h = b.height() - 4.0;
      let num = wl.to_string();
      let room = b.width() - 42.0 - pen.width(FaceId::VisRead, &num, 0.0) - 10.0;
      pen.read(&num, &format!("cache lines of the table for the word's 32 loads\n{we} distinct entries of {}", group(size)), x, y + h, 150f32.min(room));
      let vals: Vec<f64> = kept.map(|k| k.lines.iter().rev().take(14).rev().map(|v| v.1 as f64).collect()).unwrap_or_default();
      pen.meter(&vals, 32.0, b.max.x - 42.0, y, 42.0, h, 3.0, 1.0, false);
    }
    1 => {
      let bh = bar(pen, d, lut, x, y, b.width(), 8.0, false, since);
      let n = match lut {
        Some(t) => format!("the word: {we} entries on {wl} cache lines · in view: {} entries on {} pages of 4 KiB", group(t.entries.len() as u64), group(t.pages)),
        None => format!("the word: {we} entries on {wl} cache lines"),
      };
      pen.cap(&n, x, y + bh + 8.0, Ink::ink2());
      pen.keys(&table_keys(), x, y + bh + 8.0 + CAP_LINE + 8.0);
    }
    2 => {
      let bh = bar(pen, d, lut, x, y, b.width(), 16.0, true, since);
      let ky = y + bh + 14.0;
      let mut ly = ky;
      let rows = [
        ("the word: distinct entries", we.to_string()),
        ("cache lines of 64 B", wl.to_string()),
        ("pages of 4 KiB", wp.to_string()),
        ("the cells in view: entries", lut.map_or(String::new(), |t| group(t.entries.len() as u64))),
        ("cache lines", lut.map_or(String::new(), |t| group(t.lines))),
        ("pages", lut.map_or(String::new(), |t| group(t.pages))),
        ("bytes of the table on those pages", lut.map_or(String::new(), |t| bytes(t.pages * 4096))),
      ];
      for (k, (nm, v)) in rows.iter().enumerate() {
        ly += pen.kv(nm, v, None, x, ly, 330.0) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
      }
      let rx = x + 330.0 + 28.0;
      let k = vec![
        (Ink::glow(), "the word's 32 loads: a fibre from each cell to its entry, in the cell's colour", Swatch::States),
        (Ink::holo2(), "entries the cells in view address, brighter where more cells do", Swatch::Square),
      ];
      // (the keys wrap within the room left)
      let rw = b.max.x - rx;
      let mut kx = rx;
      let mut kyy = ky;
      for (c, t, s) in &k {
        let one = [(*c, *t, *s)];
        let w = pen.keys_width(&one);
        if kx > rx && kx + w > rx + rw {
          kx = rx;
          kyy += CAP_LINE + 4.0;
        }
        kx += pen.keys(&one, kx, kyy) + 14.0;
      }
      let mut py = kyy + CAP_LINE + 10.0;
      let text = "An entry's address is made of the five states: the cell's own in the highest bits, then north, east, south, west. Cells in one state load from one megabyte.";
      for line in pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, text, rw) {
        pen.line(FaceId::VisBody, FaceId::VisBodyNum, &line, rx, py, super::BODY_LINE, rgba(Ink::ink2()), 1.0);
        py += super::BODY_LINE;
      }
    }
    _ => table_max(pen, b, d, lut, also, got, since, (we, wl, wp)),
  }
}

/// Table loads maximized (step 4): the numbers at the left, the table's bar and the megabyte of one
/// state as a map of its entries in the middle, the terms and the word's 32 loads at the right.
#[allow(clippy::too_many_arguments)]
fn table_max(pen: &mut Pen, b: Rect, d: &WordData, lut: Option<&crate::vis::LutData>, also: Option<&Got>, got: &Got, since: f64, (we, wl, wp): (usize, usize, usize)) {
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 470.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width());
  let kept = also.and_then(|g| g.derived.as_ref()).and_then(|k| k.downcast_ref::<crate::app::visuals::LutKept>());
  let block = kept.and_then(|k| k.block).unwrap_or(1);
  let size = lut.map_or(1u64 << 25, |l| l.lut_bytes);
  let bits = (size.max(2) as f64).log2().round() as u32;
  // the left
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The table", x, ly, lw) + 5.0;
  for (nm, v) in [("entries, one byte each", group(size)), ("bytes", bytes(size)), ("an address", format!("{bits} bits"))] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  for (nm, v) in [("generation", group(got.generation)), ("distinct entries", we.to_string()), ("cache lines of 64 B", wl.to_string()), ("pages of 4 KiB", wp.to_string())] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("The cells in view", x, ly, lw) + 5.0;
  let rows: [(&str, String); 6] = [
    ("cells", lut.map_or(String::new(), |t| group((t.w * t.h) as u64))),
    ("of them load entry 0", lut.map_or(String::new(), |t| group(t.empty))),
    ("distinct entries", lut.map_or(String::new(), |t| group(t.entries.len() as u64))),
    ("cache lines", lut.map_or(String::new(), |t| group(t.lines))),
    ("pages", lut.map_or(String::new(), |t| group(t.pages))),
    ("bytes on those pages", lut.map_or(String::new(), |t| bytes(t.pages * 4096))),
  ];
  for (k, (nm, v)) in rows.iter().enumerate() {
    ly += pen.kv(nm, v, None, x, ly, lw) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
  }
  ly += 18.0;
  ly += pen.h(&format!("The megabyte of state {block}"), x, ly, lw) + 8.0;
  for line in pen.wrap(
    FaceId::VisCap,
    FaceId::VisCapNum,
    "every entry of the block as a point: across, the states to the south and west; down, to the north and east · bright: addressed in this generation; dim: since the visual was opened",
    lw,
  ) {
    pen.cap(&line, x, ly, Ink::ink2());
    ly += CAP_LINE;
  }
  // the middle: the bar across it, and under it, in its middle, the megabyte as a map of its
  // entries with what it shows beside it: an entry a pixel where it fits, else two or four a
  // side a pixel, lit where any of them is (a map drawn smaller would lose single entries)
  pen.part(super::Part::Middle);
  // (the word's cells of 32 pixels where they fit across, else of 16)
  let q = if 32.0 * 32.0 + 1.0 <= mw { 32.0 } else { 16.0 };
  let bh = bar(pen, d, lut, mx, y, mw, q, true, since);
  let my = y + bh + 18.0;
  let per = (size >> block_bits(lut)).max(1);
  let says = [format!("state {block}: {} entries, 1,024 a side", group(per)), "000,000 entries addressed in this generation, drawn three entries wide".to_string()];
  let beside = says.iter().map(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t)).fold(0.0, f32::max) + 14.0;
  let fold = super::fitting(&[1u32, 2, 4], egui::vec2(mw, parts.mid.height() - bh - 18.0), |k| egui::vec2((1024 / k) as f32 + beside, (1024 / k) as f32));
  let side = 1024 / fold;
  let mx = parts.centre(side as f32 + beside);
  let mut now_n = 0u64;
  if let Some(t) = lut {
    let shift = t.own_shift;
    let now: Vec<u64> = t.entries.iter().filter(|&&e| e >> shift == block).map(|&e| e & (per - 1)).collect();
    now_n = now.len() as u64;
    let mut hh = std::hash::DefaultHasher::new();
    (std::sync::Arc::as_ptr(&also.unwrap().data) as *const u8 as usize, kept.map(|k| k.at), fold).hash(&mut hh);
    let seen = kept.map(|k| k.seen.clone()).unwrap_or_default();
    let glow = Ink::glow();
    pen.map(hh.finish(), side, side, mx, my, 1.0, 1.0, |px| {
      let (k, sd) = (fold as usize, side as usize);
      let code = super::map_code(0, false);
      let (lit, dark) = ([60, 84, 140, code], [0, 0, 0, code]);
      if k == 1 {
        // an entry a pixel: the noted entries' words, 64 pixels a word
        for (wi, run) in px.as_chunks_mut::<{ 64 * 4 }>().0.iter_mut().enumerate() {
          let v = seen.get(wi).copied().unwrap_or(0);
          for (b, p) in run.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *p = if v >> b & 1 == 1 { lit } else { dark };
          }
        }
      } else {
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
          let (qx, qy) = (i % sd * k, i / sd * k);
          let on = (0..k).any(|dy| {
            (0..k).any(|dx| {
              let e = (qy + dy) * 1024 + qx + dx;
              seen.get(e / 64).is_some_and(|w| w >> (e % 64) & 1 == 1)
            })
          });
          *p = if on { lit } else { dark };
        }
      }
      for &e in &now {
        let (cx, cy) = ((e & 1023) as i64, (e >> 10) as i64);
        for dy in -1..=1 {
          for dx in -1..=1 {
            let (xx, yy) = ((cx + dx).div_euclid(k as i64), (cy + dy).div_euclid(k as i64));
            if (0..sd as i64).contains(&xx) && (0..sd as i64).contains(&yy) && (0..1024).contains(&(cx + dx)) && (0..1024).contains(&(cy + dy)) {
              let o = (yy as usize * sd + xx as usize) * 4;
              px[o..o + 4].copy_from_slice(&[glow.r(), glow.g(), glow.b(), super::map_code(2, false)]);
            }
          }
        }
      }
    });
  }
  let cx = mx + side as f32 + 14.0;
  let wide = if fold == 1 { "three pixels wide" } else { "three entries wide" };
  pen.cap(&format!("{now_n} entries addressed in this generation, drawn {wide}"), cx, my + side as f32 - CAP_LINE, Ink::ink3());
  pen.cap(&format!("state {block}: {} entries, 1,024 a side", group(per)), cx, my + side as f32 - 2.0 * CAP_LINE - 6.0, Ink::ink2());
  // the right: the terms and the word's loads
  pen.part(super::Part::Right);
  let th = pen.terms(&[LUT, LINES, super::rule::WORD, super::rule::NEIGHBOURS], rx, y, rw);
  let ty = y + th + 18.0;
  let hy = ty + pen.h("The word's 32 loads", rx, ty, rw) + 8.0;
  let rows: Vec<Vec<Td>> = loads(d)
    .iter()
    .map(|(i, s, e, next)| {
      let mut g = Td::num(next.to_string());
      if next != &s[0] {
        g.color = Ink::hot();
      }
      vec![
        Td::num(i.to_string()),
        Td::num(s[0].to_string()),
        Td::num(s[1].to_string()),
        Td::num(s[2].to_string()),
        Td::num(s[3].to_string()),
        Td::num(s[4].to_string()),
        Td::mono(format!("{e:07X}")),
        Td::num(group(e >> 6)),
        Td::num(group(e >> 12)),
        g,
      ]
    })
    .collect();
  pen.table(&["cell", "own", "N", "E", "S", "W", "address", "line", "page", "gives"], &rows, rx, hy, rw);
}

/// The bits of an entry's index under the cell's own state: the size of a block, as a power of two.
fn block_bits(lut: Option<&crate::vis::LutData>) -> u32 {
  lut.map_or(5, |l| l.blocks.len().trailing_zeros())
}
