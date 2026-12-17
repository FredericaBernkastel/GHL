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
  let a = d.word();
  let a0 = before.filter(|b| (b.x0, b.y) == (d.x0, d.y)).map(|b| b.word());
  // (a place a state where the rule has 32 or fewer; else a place a state the word's cells are in)
  let shown = shown_states(d);
  let ns = shown.len();
  let place = |c: u8| shown.iter().position(|&s| s == c).unwrap_or(0);
  let all = d.states.max(1) as usize;
  let by_all = by_state(a, all);
  let by0_all = a0.map(|a0| by_state(a0, all));
  let by: Vec<u32> = shown.iter().map(|&s| by_all.get(s as usize).copied().unwrap_or(0)).collect();
  let by0: Option<Vec<u32>> = by0_all.map(|b| shown.iter().map(|&s| b.get(s as usize).copied().unwrap_or(0)).collect());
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
    shapes.push(curve(x + t.mid(place(c)), y + y1, x + t.mid(i), y + yc - 2.0, 0.9 * t.w));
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
  for (s, &st) in shown.iter().enumerate() {
    let on = by[s] > 0;
    let new = on && by0.as_ref().is_some_and(|b| b[s] == 0);
    cell(pen, t, x + t.left(s), y + ys, st, if on { 1.0 } else { 0.32 }, pen.light.factor(0.0, new, since));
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
  for (s, &st) in shown.iter().enumerate() {
    if t.names || shown.len() < all {
      centred(pen, &st.to_string(), x + t.mid(s), y + ys + b + 12.0, Ink::ink3());
    }
    if t.counts && by[s] > 0 {
      centred(pen, &by[s].to_string(), x + t.mid(s), y + ys + b + if t.names { 26.0 } else { 12.0 }, Ink::ink());
    }
  }
}

/// The states the tree has a place for: every state where the rule has 32 or fewer, else those the
/// word's cells are in.
fn shown_states(d: &WordData) -> Vec<u8> {
  if d.states <= 32 {
    return (0..d.states.max(1)).map(|s| s as u8).collect();
  }
  let mut v: Vec<u8> = d.word().to_vec();
  v.push(0);
  v.sort_unstable();
  v.dedup();
  v
}

/// A tree that fills a body of `room` at step `step` (1 or 2), for a rule drawn with icons or
/// without, with `foot` points under it for the words: its places as wide as the width lets them be,
/// its cells as large as a place holds (a whole multiple of an icon's size), its fans as tall as the
/// height leaves, in the drawings' proportions, but no taller than half the tree's width: past that
/// the height goes to the history under it.
fn fit_tree(step: usize, room: egui::Vec2, icons: bool, foot: f32) -> Tree {
  let (gut, ratio, pad, counts, root) = if step == 1 {
    (44.0, 30.0 / 76.0, 3.0, false, "the kernel's branch")
  } else {
    (56.0, 44.0 / 152.0, 5.0, true, "the kernel: one branch, on the cell's own state")
  };
  let p = ((room.x - gut) / 32.0).floor().clamp(5.0, 48.0);
  let size = super::cell_px(p - pad, icons).max(3);
  let mut t = Tree { p, size, gut, fan: 0.0, drop: 0.0, w: if step == 1 { 0.8 } else { 1.0 }, counts, names: false, root };
  // (what the tree takes besides its fans; the fans share the rest, at the least the drawings')
  let (_, _, _, fixed) = t.rows();
  let least: f32 = if step == 1 { 76.0 } else { 152.0 };
  let fans = (room.y - foot - fixed).min(16.0 * p).max(least.min(16.0 * p));
  t.fan = (fans * ratio).floor();
  t.drop = (fans - t.fan).floor();
  t.w *= (p / if step == 1 { 10.0 } else { 20.0 }).clamp(0.8, 1.6);
  t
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
/// The paths a generation since the visual was opened in `w` × `h` at `(x, y)`, the newest at the
/// right, six points a generation: how many as bars (a fifth of the height, 16 to 96 points), and
/// under them, where the height is there, which: a row a state of the first 32, three to twelve
/// points high, lit in the state's colour where the kernel took its path; each with its caption
/// under it, the two centred in the height. Nothing where the history is empty.
#[allow(clippy::too_many_arguments, reason = "the history and where it stands")]
fn paths_history(pen: &mut Pen, hist: &[(u64, u32, u32)], ns: u32, x: f32, y: f32, w: f32, h: f32) {
  let bars = (w / 6.0).floor() as usize;
  let shown: Vec<&(u64, u32, u32)> = hist.iter().rev().take(bars).rev().collect();
  let (Some(first), Some(last)) = (shown.first(), shown.last()) else { return };
  // (the scale ends at three eighths of the states, the drawings' 12 of 32, and at the least at
  // four paths or every state; a generation of more paths stands at the top)
  let n = ns.min(32) as f64;
  let top = (n * 0.375).ceil().max(n.min(4.0));
  let rows = ns.min(32) as usize;
  let cap = 4.0 + CAP_LINE;
  let mh = (h * 0.2).clamp(16.0, 96.0).min(h - cap);
  let rr = ((h - mh - cap - 12.0 - cap) / rows as f32).floor().min(12.0);
  let with_rows = rr >= 3.0;
  let used = mh + cap + if with_rows { 12.0 + rows as f32 * rr + cap } else { 0.0 };
  let y = y + ((h - used) / 2.0).max(0.0).floor();
  let vals: Vec<f64> = shown.iter().map(|h| (h.1 as f64).min(top)).collect();
  pen.meter(&vals, top, x, y, w, mh, 6.0, 1.0, false);
  let range = format!("generation {} to {}", group(first.0), group(last.0));
  let long = format!("paths a generation, since the visual was opened: {range} · the scale ends at {top} paths");
  let t = if pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &long, w).len() == 1 { long } else { "paths a generation, since opened".to_string() };
  pen.cap(&t, x, y + mh + 4.0, Ink::ink2());
  if !with_rows {
    return;
  }
  let ry = y + mh + cap + 12.0;
  pen.fill(x, ry, w, rows as f32 * rr, [0.0, 0.0, 0.0, 1.0], 1.0);
  let x0 = x + (bars - shown.len()) as f32 * 6.0;
  for (i, (_, _, mask)) in shown.iter().enumerate() {
    for st in 0..rows {
      if mask >> st & 1 == 0 {
        continue;
      }
      let c = if st == 0 { rgba(Ink::chrome2()) } else { pen.palette.get(st).map_or([1.0; 4], |p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0]) };
      pen.fill(x0 + i as f32 * 6.0, ry + st as f32 * rr, 5.0, (rr - 1.0).max(1.0), c, 1.0);
    }
  }
  let long = format!("the same generations, a row a state from state 0 at the top: lit where the kernel took its path{}", if ns > 32 { " (the first 32 states)" } else { "" });
  let t = if pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &long, w).len() == 1 { long } else { "a row a state: lit where its path was taken".to_string() };
  pen.cap(&t, x, ry + rows as f32 * rr + 4.0, Ink::ink3());
}

pub fn paths(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let Some(w) = &d.lanes else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let kept = got.derived.as_ref().and_then(|k| k.downcast_ref::<WordKept>());
  let hist: Vec<(u64, u32, u32)> = kept.map(|k| k.paths.iter().copied().collect()).unwrap_or_default();
  let n = w.paths.len();
  let ns = d.states.max(1);
  let icons = pen.has_icons();
  // (the first step draws the second's tree where its panel is tall enough for it)
  let step = if step == 0 && b.height() >= 170.0 { 1 } else { step };
  match step {
    0 => {
      // the reading at the foot; the word as 32 pixels at the right, as wide as the room the
      // reading leaves (three to sixteen points a cell), six over the foot
      let words = format!("paths taken, of the {ns} the kernel has");
      let bottom = b.max.y;
      let rw = pen.read(&n.to_string(), &words, x, bottom, 100.0);
      let px = ((b.width() - rw - 24.0) / 32.0).floor().clamp(3.0, 16.0);
      let ph = px.min((b.height() - 12.0).max(3.0));
      pen.raster(d.word(), 32, b.max.x - 32.0 * px, bottom - 6.0 - ph, px, None, since);
      // the history over the reading, where the height is there for it
      let room = b.height() - 34.0 - 12.0 - 4.0 - CAP_LINE;
      if room >= 16.0 {
        paths_history(pen, &hist, ns, x, y, b.width(), room);
      }
    }
    1 => {
      // the figure, then the words, wrapping within the panel: the first line's room is what the
      // figure leaves; the keys under them
      let words = format!("paths taken of {ns}: a kernel that branches on the cell's own state runs each in turn, for the cells that take it");
      let space = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, " ");
      let fig_w = pen.width(FaceId::VisKeyNum, "00", 0.0);
      let mut lines: Vec<String> = Vec::new();
      for word in words.split(' ') {
        let room = if lines.len() <= 1 { b.width() - fig_w - space } else { b.width() };
        match lines.last_mut() {
          Some(l) if pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &format!("{l} {word}")) <= room => {
            l.push(' ');
            l.push_str(word);
          }
          _ => lines.push(word.to_string()),
        }
      }
      let ks = keys();
      let keys_h = if pen.keys_width(&ks) <= b.width() { 8.0 + CAP_LINE } else { 0.0 };
      let foot = 8.0 + lines.len() as f32 * CAP_LINE + keys_h;
      let t = fit_tree(1, b.size(), icons, foot);
      let tx = x + ((b.width() - t.width()) / 2.0).floor();
      tree(pen, &t, d, before, tx, y, since);
      let ty = y + t.rows().3 + 8.0;
      let at = figure(pen, &n.to_string(), 2, x, ty);
      let mut ly = ty;
      for (k, l) in lines.iter().enumerate() {
        pen.cap(l, if k == 0 { at + space } else { x }, ly, Ink::ink2());
        ly += CAP_LINE;
      }
      if keys_h > 0.0 {
        pen.keys(&ks, x, ly + 8.0);
      }
      // the history under them, where the tree leaves the height for it
      let hy = ly + keys_h + 16.0;
      let room = b.max.y - hy - 4.0 - CAP_LINE;
      if room >= 32.0 {
        paths_history(pen, &hist, ns, x, hy, b.width(), room);
      }
    }
    2 => {
      // the tree; under it the numbers and words (on a line where they fit, else wrapped), the
      // keys, and the paths a generation since the visual opened, as tall as is left
      let long = format!(
        "{n} paths taken of {ns}, under each the cells that take it · lanes of a vector kernel would compute every path taken for every cell and keep one: {} lane results for 32 cells",
        n * 32
      );
      let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &long, b.width());
      let words_h = lines.len() as f32 * CAP_LINE;
      let meter_least = 40.0 + 4.0 + CAP_LINE;
      let foot = 8.0 + words_h + 8.0 + CAP_LINE + 12.0 + meter_least;
      let t = fit_tree(2, b.size(), icons, foot);
      let tx = x + ((b.width() - t.width()) / 2.0).floor();
      tree(pen, &t, d, before, tx, y, since);
      let mut ty = y + t.rows().3 + 8.0;
      if lines.len() == 1 {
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
      } else {
        pen.note(&long, x, ty, b.width());
      }
      ty += words_h + 8.0;
      pen.keys(&keys(), x, ty);
      ty += CAP_LINE + 12.0;
      let mh = (b.max.y - ty - 4.0 - CAP_LINE).max(40.0);
      paths_history(pen, &hist, ns, x, ty, b.width(), mh);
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
  let ns = d.states.max(1) as usize;
  let by = by_state(d.word(), ns);
  let n = by.iter().filter(|&&c| c > 0).count();
  let big = (0..ns).fold(0, |m, s| if by[s] > by[m] { s } else { m });
  // (the history's rows: a state each, of the first 32)
  let hrows = ns.min(32);
  let ones = by.iter().filter(|&&c| c == 1).count();
  let gates = d.net.as_ref().map_or(0, |n| n.gates.len());
  // the left
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  let rows: [(&str, String); 5] = [
    ("generation", group(got.generation)),
    ("cells", format!("x {}–{}, y {}", d.x0, d.x0 + 31, d.y)),
    (&*format!("paths taken, of {ns}"), n.to_string()),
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
  let top = (ns.min(12)) as f64;
  pen.meter(&vals, top, mx + 78.0, my, hw as f32 * hq, mh, hq, 1.0, false);
  my += mh + 6.0;
  if let (Some(first), Some(last)) = (hist.first(), hist.last()) {
    pen.cap(&format!("paths taken · generation {} to {} · the scale ends at {top} paths", group(first.0), group(last.0)), mx, my, Ink::ink2());
  }
  my += CAP_LINE + 6.0 + 8.0;
  // a column a generation, a row a state: lit where a cell of the word was in it; the newest at
  // the peak
  // (a rule of fewer states has fewer rows, no taller than twelve points: not a slab of two)
  let row_h = (32.0 * hr / hrows as f32).floor().min(hr.max(12.0)).max(1.0);
  let (hx, hh) = (mx + 78.0, hrows as f32 * row_h);
  let last_s = format!("state {}", hrows - 1);
  pen.cap("state 0", hx - 8.0 - pen.line_width(FaceId::VisCap, FaceId::VisCapNum, "state 0"), my, Ink::ink2());
  pen.cap(&last_s, hx - 8.0 - pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &last_s), my + hh - CAP_LINE, Ink::ink2());
  pen.fill(hx, my, hw as f32 * hq, hh, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.05], 1.0);
  let mut key = std::hash::DefaultHasher::new();
  hist.hash(&mut key);
  let x0 = hw - hist.len().min(hw);
  let tail: Vec<(u64, u32, u32)> = hist.iter().rev().take(hw).rev().copied().collect();
  pen.map_scaled(key.finish(), hw as u32, hrows as u32, hx, my, hq, row_h, 1.0, |px| {
    for (i, h) in tail.iter().enumerate() {
      let newest = i + 1 == tail.len();
      for s in 0..hrows {
        let on = h.2 >> s & 1 == 1;
        let c = if on { [150, 178, 214] } else { [18, 28, 46] };
        let o = (s * hw + x0 + i) * 4;
        px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(if on && newest { 2 } else { 0 }, false)]);
      }
    }
  });
  pen.frame(hx - 1.0, my - 1.0, hw as f32 * hq + 2.0, hh + 2.0, rgba(super::rule::GRID), 1.0);
  let more = if ns > 32 { format!(" · the first 32 of the {ns} states") } else { String::new() };
  pen.cap(&format!("the same generations, a row a state: lit where a cell of the word was in that state, and the kernel took its path{more}"), hx, my + hh + 6.0, Ink::ink2());
  // the right: the terms
  pen.part(super::Part::Right);
  let tree_term = if ns <= 32 {
    format!("The kernel's one branch is the root. A line leaves it for each of the rule's {ns} states; a line joins every cell of the word to the state it is in. Places are fixed: from one generation to the next only the lines change.")
  } else {
    format!("The kernel's one branch is the root. Of the rule's {ns} states, a line leaves it for each the word's cells are in; a line joins every cell of the word to its state.")
  };
  let own = [
    ("Path", "A kernel that branches on the cell's own state runs different code for each state: a path. In a word of 32 cells every distinct state is one path taken.".to_string()),
    ("The tree", tree_term),
    super::rule::own(super::rule::WORD),
    super::rule::network_term(d.nbhd.len()),
    ("Why it matters", "A branching kernel cannot step 32 cells at once unless they take one path. The network has no branches: its cost does not depend on the cells.".to_string()),
  ];
  pen.terms(&super::rule::terms_of(&own), rx, y, rw);
}

/// The terms of a lookup table: for a rule of `states` states and a neighbourhood of `nb` cells
/// besides the cell.
fn lut_term(states: u32, nb: usize) -> (&'static str, String) {
  ("LUT", format!("A lookup table: the rule as one byte for every combination of a cell and its {nb} neighbours, {} entries. A step is one load a cell.", group((states.max(1) as u64).saturating_pow(nb as u32 + 1))))
}
const LINES: (&str, &str) = (
  "Cache line, page",
  "The processor fetches memory 64 bytes at a time and maps it 4,096 bytes at a time. Loads spread over many lines and pages are slow; the network loads nothing.",
);

/// The word's 32 loads: each lane's states (its own, then its neighbours', north first and
/// clockwise, as `WordData::nbhd`), its entry, and the state it gives.
fn loads(d: &WordData) -> Vec<(usize, Vec<u8>, u64, u8)> {
  let Some(w) = &d.lanes else { return Vec::new() };
  let Some(e) = &w.entries else { return Vec::new() };
  let at = |i: usize, p: ghl::Pos| {
    let (dx, dy) = p.offset();
    d.around.get(((1 + dy) as usize) * 96 + (32 + i as i32 + dx) as usize).copied().unwrap_or(0)
  };
  (0..32).map(|i| (i, std::iter::once(w.cells[i]).chain(d.nbhd.iter().map(|&p| at(i, p))).collect(), e[i], w.next[i])).collect()
}

/// The table's bytes for the word's rule: a byte an entry, the states of every cell of the
/// neighbourhood an entry.
fn table_bytes(d: &WordData) -> u64 {
  1u64 << (super::rule::planes_of(d.states) as usize * (d.nbhd.len() + 1)).min(63)
}

/// The side of a block's map (`per` entries, a power of two): as square as may be, wider by two
/// where its bits are odd. Returns the width and the height.
fn block_sides(per: u64) -> (u64, u64) {
  let bits = 63 - per.max(1).leading_zeros() as u64;
  (1 << bits.div_ceil(2), 1 << (bits / 2))
}

/// The top field's name as the words say it: the cell's own, or a neighbour's.
fn top_name(lut: Option<&crate::vis::LutData>) -> String {
  match lut.and_then(|l| l.top) {
    None | Some(ghl::Pos::C) => "the cell itself".into(),
    Some(p) => format!("the cell's {} neighbour", super::rule::pos_name(p)),
  }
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
fn bar(pen: &mut Pen, d: &WordData, lut: Option<&crate::vis::LutData>, x: f32, y: f32, w: f32, q: f32, named: bool, since: f64, band: f32) -> f32 {
  let top = q + 34.0;
  let bh = band;
  let h = top + bh + if named { 30.0 } else { 16.0 };
  let blocks = lut.map_or(1usize << super::rule::planes_of(d.states), |l| l.blocks.len().max(1));
  let size = lut.map_or_else(|| table_bytes(d), |l| l.lut_bytes.max(1));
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
    super::rule::icon_cells(pen, x + wx, y, super::cell_px(q - 1.0, pen.has_icons()), 1, a, &|_| (0.0, false), since);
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
    let t = format!("the state of {}: a block of {} each · {} in all", top_name(lut), bytes(size / blocks as u64), bytes(size));
    let top_t = y + top + bh + 27.0 - pen.baseline(FaceId::VisCap, 0.0, CAP_LINE);
    pen.tag(&t, x, top_t, Ink::ink3());
  } else {
    // (ticks at a power of two of bytes, some eight across)
    let step = (size / 8).max(1).next_power_of_two();
    let n = (size / step) as usize;
    for k in (0..=n).step_by(1) {
      let t = bytes(k as u64 * step).replace(".0 ", " ");
      let tw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
      let tx = k as f32 * w / n.max(1) as f32;
      let tx = if k == n {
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

/// How an entry's address is made, in words: the fields from the highest, and the block a state of
/// the highest addresses.
fn address_words(d: &WordData, lut: Option<&crate::vis::LutData>, size: u64) -> String {
  let fields: Vec<ghl::Pos> = lut.map(|l| l.fields.clone()).filter(|f| !f.is_empty()).unwrap_or_else(|| std::iter::once(ghl::Pos::C).chain(d.nbhd.iter().copied()).collect());
  let name = |p: &ghl::Pos| if *p == ghl::Pos::C { "the cell's own".to_string() } else { super::rule::pos_name(*p).to_string() };
  let mut order: Vec<String> = fields.iter().rev().map(name).collect();
  let first = order.remove(0);
  let blocks = 1u64 << super::rule::planes_of(d.states);
  format!(
    "An entry's address is made of the {} states: {first} in the highest bits, then {}. Cells alike in the first load from one block of {}.",
    fields.len(),
    order.join(", "),
    bytes(size / blocks.max(1))
  )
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
    let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
    return super::rule::word_with_reason(pen, b, d, before, since, "a table of this rule would be too large to address: there are no loads to show");
  }
  let size = lut.map_or_else(|| table_bytes(d), |l| l.lut_bytes);
  let we = distinct(l.iter().map(|v| v.2));
  let wl = distinct(l.iter().map(|v| v.2 >> 6));
  let wp = distinct(l.iter().map(|v| v.2 >> 12));
  // (the first step draws the second's bar where its panel is tall enough for it)
  let step = if step == 0 && b.height() >= 130.0 { 1 } else { step };
  match step {
    0 => {
      // the reading at the foot; at its right the cache lines a generation, as wide as the room
      // the reading leaves
      let kept = got.derived.as_ref().and_then(|k| k.downcast_ref::<WordKept>());
      let h = b.height() - 4.0;
      let num = wl.to_string();
      let words = format!("cache lines of the table for the word's 32 loads\n{we} distinct entries of {}", group(size));
      let rw = pen.read_width(&num, &words, 150.0);
      let mw = (b.width() - rw - 24.0).clamp(42.0, 320.0).floor();
      let room = b.width() - mw - pen.width(FaceId::VisRead, &num, 0.0) - 10.0;
      pen.read(&num, &words, x, y + h, 150f32.min(room));
      let vals: Vec<f64> = kept.map(|k| k.lines.iter().rev().take((mw / 3.0) as usize).rev().map(|v| v.1 as f64).collect()).unwrap_or_default();
      pen.meter(&vals, 32.0, b.max.x - mw, y, mw, h, 3.0, 1.0, false);
    }
    1 => {
      // the bar across the body, its band as tall as the room the words leave
      let n = match lut {
        Some(t) => format!("the word: {we} entries on {wl} cache lines · in view: {} entries on {} pages of 4 KiB", group(t.entries.len() as u64), group(t.pages)),
        None => format!("the word: {we} entries on {wl} cache lines"),
      };
      let ks = table_keys();
      let keys_h = if pen.keys_width(&ks) <= b.width() { 8.0 + CAP_LINE } else { 0.0 };
      let words_h = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &n, b.width()).len() as f32 * CAP_LINE;
      let q = (b.width() / 34.0).floor().clamp(4.0, 32.0);
      let band = (b.height() - (q + 34.0) - 16.0 - 8.0 - words_h - keys_h).clamp(16.0, 140.0).floor();
      let bh = bar(pen, d, lut, x, y, b.width(), q, false, since, band);
      // the loads before, under the bar, where the height is there for them; the words at the foot
      let words_at = b.max.y - words_h - keys_h;
      let hh = load_history(pen, got, size, x, y + bh + 10.0, b.width(), words_at - 8.0 - (y + bh + 10.0));
      let wy = if hh > 0.0 { words_at } else { y + bh + 8.0 };
      pen.note(&n, x, wy, b.width());
      if keys_h > 0.0 {
        pen.keys(&ks, x, wy + words_h + 8.0);
      }
    }
    2 => {
      let q = (b.width() / 34.0).floor().clamp(8.0, 32.0);
      let rows = [
        ("the word: distinct entries", we.to_string()),
        ("cache lines of 64 B", wl.to_string()),
        ("pages of 4 KiB", wp.to_string()),
        ("the cells in view: entries", lut.map_or(String::new(), |t| group(t.entries.len() as u64))),
        ("cache lines", lut.map_or(String::new(), |t| group(t.lines))),
        ("pages", lut.map_or(String::new(), |t| group(t.pages))),
        ("bytes of the table on those pages", lut.map_or(String::new(), |t| bytes(t.pages * 4096))),
      ];
      let rows_h = rows.len() as f32 * (crate::compose::vis::KV_LINE + 5.0);
      let band = (b.height() - (q + 34.0) - 30.0 - 14.0 - rows_h).clamp(26.0, 160.0).floor();
      let bh = bar(pen, d, lut, x, y, b.width(), q, true, since, band);
      // the loads before, under the bar, where the height is there for them; the numbers at the foot
      let rows_at = b.max.y - rows_h;
      let hh = load_history(pen, got, size, x, y + bh + 12.0, b.width(), rows_at - 14.0 - (y + bh + 12.0));
      let ky = if hh > 0.0 { rows_at } else { y + bh + 14.0 };
      let mut ly = ky;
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
      let text = address_words(d, lut, size);
      for line in pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, &text, rw) {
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
  let size = lut.map_or_else(|| table_bytes(d), |l| l.lut_bytes);
  let bits = (size.max(2) as f64).log2().round() as u32;
  let per = (size >> block_bits(d, lut)).max(1);
  let (sx, sy) = block_sides(per);
  // (the fields across the block's map, its lowest bits, and down it)
  let fields: Vec<ghl::Pos> = lut.map(|l| l.fields.clone()).filter(|f| !f.is_empty()).unwrap_or_default();
  let planes = super::rule::planes_of(d.states) as u64;
  let names = |r: std::ops::Range<u64>| -> String {
    let v: Vec<String> = fields.iter().enumerate().filter(|(k, _)| r.contains(&(*k as u64 * planes))).map(|(_, p)| p.name().to_uppercase()).collect();
    if v.is_empty() { "–".into() } else { v.join(", ") }
  };
  let (bx, by_bits) = (63 - sx.leading_zeros() as u64, 63 - sy.leading_zeros() as u64);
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
  ly += pen.h(&format!("The block of state {block}: {}", bytes(per)), x, ly, lw) + 8.0;
  let how = format!("every entry of the block as a point of the map: across, the states of {}; down, of {}", names(0..bx), names(bx..bx + by_bits));
  for line in pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &how, lw) {
    pen.cap(&line, x, ly, Ink::ink2());
    ly += CAP_LINE;
  }
  // the middle, down its width: the bar of the whole table with the word's cells over it; under
  // it, at the bar's scale, where the word's loads fell at the generations before; at the foot,
  // centred, the block of one state as a map of its entries (an entry whole pixels where it fits,
  // at most 32; else 2, 4, 8 … entries a side a pixel, lit where any of them is: a map averaged
  // smaller would lose single entries), what it shows said in the left column. The map takes at
  // most three fifths of the height under the bar, and the history what it leaves
  pen.part(super::Part::Middle);
  // (the word's cells of 32 pixels where they fit across, else of 16)
  let q = if 32.0 * 32.0 + 1.0 <= mw { 32.0 } else { 16.0 };
  let band = (parts.mid.height() * 0.07).clamp(26.0, 64.0).floor();
  let bh = bar(pen, d, lut, mx, y, mw, q, true, since, band);
  let bar_x = mx;
  let rest_y = y + bh + 18.0;
  let rest = parts.mid.max.y - rest_y;
  let hist_least = 120.0f32.min(rest * 0.4);
  let room = egui::vec2(mw, (rest * 0.6).min(rest - hist_least - 18.0).max(32.0));
  let fit_px = (room.x / sx as f32).min(room.y / sy as f32).floor();
  let (fold, px) = if fit_px >= 1.0 { (1u64, fit_px.min(32.0)) } else { ((sx as f32 / room.x).max(sy as f32 / room.y).ceil().max(2.0).next_up() as u64, 1.0) };
  let fold = if fold > 1 { fold.next_power_of_two() } else { 1 };
  let (mwid, mhgt) = ((sx / fold).max(1) as u32, (sy / fold).max(1) as u32);
  let side = mhgt as f32 * px;
  let map_y = parts.mid.max.y - side;
  let map_x = bar_x + ((mw - mwid as f32 * px) / 2.0).floor();
  load_history(pen, got, lut.map_or_else(|| table_bytes(d), |l| l.lut_bytes), bar_x, rest_y, mw, map_y - 18.0 - rest_y);
  let mut now_n = 0u64;
  if let Some(t) = lut {
    let shift = t.top_shift;
    let now: Vec<u64> = t.entries.iter().filter(|&&e| e >> shift == block).map(|&e| e & (per - 1)).collect();
    now_n = now.len() as u64;
    let mut hh = std::hash::DefaultHasher::new();
    (std::sync::Arc::as_ptr(&also.unwrap().data) as *const u8 as usize, kept.map(|k| k.at), fold).hash(&mut hh);
    let seen = kept.map(|k| k.seen.clone()).unwrap_or_default();
    let glow = Ink::glow();
    pen.map(hh.finish(), mwid, mhgt, map_x, map_y, px, 1.0, |pix| {
      let (k, w, h) = (fold, mwid as u64, mhgt as u64);
      let code = super::map_code(0, false);
      let (lit, dark) = ([60, 84, 140, code], [0, 0, 0, code]);
      let seen_at = |e: u64| seen.get((e / 64) as usize).is_some_and(|v| v >> (e % 64) & 1 == 1);
      for qy in 0..h {
        for qx in 0..w {
          let on = (0..k).any(|dy| (0..k).any(|dx| seen_at((qy * k + dy) * sx + qx * k + dx)));
          let o = ((qy * w + qx) * 4) as usize;
          pix[o..o + 4].copy_from_slice(&if on { lit } else { dark });
        }
      }
      // (an entry addressed now three entries wide where an entry is under a pixel, else one)
      let r = if px >= 3.0 { 0 } else { 1 };
      for &e in &now {
        let (cx, cy) = ((e & (sx - 1)) as i64, (e >> bx) as i64);
        for dy in -r..=r {
          for dx in -r..=r {
            let (ex, ey) = (cx + dx, cy + dy);
            if (0..sx as i64).contains(&ex) && (0..sy as i64).contains(&ey) {
              let (xx, yy) = (ex as u64 / k, ey as u64 / k);
              let o = ((yy * w + xx) * 4) as usize;
              pix[o..o + 4].copy_from_slice(&[glow.r(), glow.g(), glow.b(), super::map_code(2, false)]);
            }
          }
        }
      }
    });
  }
  // what the map shows, in the left column under the block's words
  pen.part(super::Part::Left);
  ly += 8.0;
  let drawn = match (fold, px) {
    (1, p) => format!("{p} px an entry"),
    (f, _) => format!("{f} × {f} entries a px"),
  };
  for (nm, v) in [("entries across × down", format!("{} × {}", group(sx), group(sy))), ("addressed in this generation", group(now_n)), ("drawn at", drawn)] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 4.0;
  for one in [(Ink::glow(), "addressed in this generation", Swatch::Square), (Color32::from_rgb(60, 84, 140), "addressed since the visual was opened", Swatch::Square)] {
    pen.keys(&[one], x, ly);
    ly += CAP_LINE + 4.0;
  }
  // the right: the terms and the word's loads
  pen.part(super::Part::Right);
  let own = [lut_term(d.states, d.nbhd.len()), super::rule::own(LINES), super::rule::own(super::rule::WORD), super::rule::neighbours_term(&d.nbhd)];
  let th = pen.terms(&super::rule::terms_of(&own), rx, y, rw);
  let ty = y + th + 18.0;
  let hy = ty + pen.h("The word's 32 loads", rx, ty, rw) + 8.0;
  let rows: Vec<Vec<Td>> = loads(d)
    .iter()
    .map(|(i, s, e, next)| {
      let mut g = Td::num(next.to_string());
      if next != &s[0] {
        g.color = Ink::hot();
      }
      let mut row = vec![Td::num(i.to_string())];
      row.extend(s.iter().map(|v| Td::num(v.to_string())));
      row.extend([Td::mono(format!("{e:0w$X}", w = (bits as usize).div_ceil(4))), Td::num(group(e >> 6)), Td::num(group(e >> 12)), g]);
      row
    })
    .collect();
  let names: Vec<String> = d.nbhd.iter().map(|p| p.name().to_uppercase()).collect();
  let mut head: Vec<&str> = vec!["cell", "own"];
  head.extend(names.iter().map(|s| s.as_str()));
  head.extend(["address", "line", "page", "gives"]);
  // (as many rows as the column holds over the foot, the rest counted)
  let most = (((b.max.y - hy - CAP_LINE - 8.0) / (super::TD_LINE + 4.0)).floor() as usize).saturating_sub(1).max(1);
  let shown = if rows.len() > most { most - 1 } else { rows.len() };
  let th = pen.table(&head, &rows[..shown], rx, hy, rw);
  if shown < rows.len() {
    pen.cap(&format!("{} more cells, in the same order", rows.len() - shown), rx, hy + th + 4.0, Ink::ink3());
  }
}

/// The entries the word's 32 loads address and each cell's own state, for the history.
pub(crate) fn load_entries(d: &WordData) -> Vec<(u64, u8)> {
  loads(d).iter().map(|(_, s, e, _)| (*e, s[0])).collect()
}

/// The word's loads at the generations fetched before (`WordKept::loads`) under a table's bar `w`
/// wide at `x`, the table `size` bytes: a row each, newest on top, three points high, a tick where
/// a load fell in the cell's colour (an empty cell's dim), the rows fading a little with their
/// age; in `h` with its caption under it. Nothing where the height holds fewer than four rows.
#[allow(clippy::too_many_arguments, reason = "the history and where it stands")]
fn load_history(pen: &mut Pen, got: &Got, size: u64, x: f32, y: f32, w: f32, h: f32) -> f32 {
  let Some(k) = got.derived.as_ref().and_then(|k| k.downcast_ref::<WordKept>()) else { return 0.0 };
  let rh = 3.0;
  let rows = ((h - 6.0 - CAP_LINE) / rh).floor().max(0.0) as usize;
  if rows < 4 {
    return 0.0;
  }
  let shown: Vec<&(u64, Vec<(u64, u8)>)> = k.loads.iter().rev().take(rows).collect();
  pen.fill(x, y, w, rows as f32 * rh, [0.0, 0.0, 0.0, 1.0], 1.0);
  let tick = (w / 512.0).clamp(1.0, 3.0).round();
  for (r, (_, row)) in shown.iter().enumerate() {
    let age = 1.0 - 0.4 * r as f32 / rows as f32;
    for &(e, st) in row {
      let c = if st == 0 { rgba(Ink::chrome2()) } else { pen.palette.get(st as usize).map_or([1.0; 4], |p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0]) };
      let ex = (e as f64 / size.max(1) as f64 * w as f64) as f32;
      pen.fill((x + ex).min(x + w - tick), y + r as f32 * rh, tick, rh - 1.0, [c[0] * age, c[1] * age, c[2] * age, c[3]], 1.0);
    }
  }
  let long = match (shown.first(), shown.last()) {
    (Some(a), Some(b)) if shown.len() > 1 => format!("where the word's loads fell at the generations fetched before, a row each, newest on top: generation {} to {}", group(a.0), group(b.0)),
    _ => "where the word's loads fell at the generations fetched before, a row each, newest on top".to_string(),
  };
  let t = if pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &long, w).len() == 1 { long } else { "the word's loads before, newest on top".to_string() };
  pen.cap(&t, x, y + rows as f32 * rh + 6.0, Ink::ink3());
  rows as f32 * rh + 6.0 + CAP_LINE
}

/// The bits of an entry's index in its highest field: the blocks, as a power of two.
fn block_bits(d: &WordData, lut: Option<&crate::vis::LutData>) -> u32 {
  lut.map_or_else(|| super::rule::planes_of(d.states), |l| l.blocks.len().trailing_zeros())
}
