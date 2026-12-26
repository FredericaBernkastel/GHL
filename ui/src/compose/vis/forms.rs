//! The other ways of computing a rule, as visuals (ui/spec.html, Visuals: the rule as a circuit):
//! the paths of a kernel that branches on a cell's own state (`visrule.paths`), drawn as their
//! drawings draw them (`ui/tools/vis/rule.js`), from the library's answer (`Universe::word`).

use std::hash::{Hash, Hasher};

use egui::{epaint::Shape, pos2, Color32, Rect};

use super::{
  marks::{Lattice, Reading, Thing},
  of, rgba,
  rule::{cell_name, state_no, word_row, word_state},
  Brush, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::vis_set;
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
  /// the states' numbers under them at the smaller sizes too: where a place is not a state's own
  named: bool,
  root: &'static str,
}

impl Tree {
  fn boxed(&self) -> f32 {
    self.size as f32 + 2.0
  }
  /// The states' row's top, the fibres' start, the cells' row's top, and the height.
  fn rows(&self) -> (f32, f32, f32, f32) {
    let ys = 9.0 + self.fan;
    let under = match (self.counts, self.names || self.named) {
      (true, true) => 32.0,
      (true, false) | (false, true) => 14.0,
      (false, false) => 0.0,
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
  /// The states' places, `n` of them over the width of the cells': how far apart, and the first's
  /// left (32 states stand over the cells, as in the drawings).
  fn states(&self, n: usize) -> (f32, f32) {
    let across = 32.0 * self.p;
    let pitch = (across / n.max(1) as f32).floor();
    (pitch, self.gut + ((across - pitch * n as f32) / 2.0).floor() + ((pitch - self.boxed()) / 2.0).floor())
  }
  fn width(&self) -> f32 {
    self.gut + 32.0 * self.p
  }
}

/// The points of a vertical curve from `(xa, ya)` to `(xb, yb)` (`curve` of rule.js).
fn curve_points(xa: f32, ya: f32, xb: f32, yb: f32) -> [egui::Pos2; 4] {
  let m = (yb - ya) * 0.55;
  [pos2(xa, ya), pos2(xa, ya + m), pos2(xb, yb - m), pos2(xb, yb)]
}

/// That curve, `w` wide.
fn curve(xa: f32, ya: f32, xb: f32, yb: f32, w: f32) -> Shape {
  Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(curve_points(xa, ya, xb, yb), false, Color32::TRANSPARENT, egui::Stroke::new(w, Color32::WHITE)))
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
fn cell(ink: &mut Brush, t: &Tree, x: f32, y: f32, s: u8, alpha: f32, light: f32) {
  let b = t.boxed();
  let mut g = rgba(super::rule::GRID);
  g[3] *= alpha;
  ink.fill(x, y, b, b, g, 1.0);
  ink.fill(x + 1.0, y + 1.0, t.size as f32, t.size as f32, [0.0, 0.0, 0.0, alpha], 1.0);
  if s != 0 {
    ink.icon(t.size, s, x + 1.0, y + 1.0, light, alpha);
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
  let (sp, sx) = t.states(ns);
  let (at, over) = (|s: usize| sx + s as f32 * sp, |s: usize| sx + s as f32 * sp + t.boxed() / 2.0);
  let (rx, ry) = (t.gut + 16.0 * t.p, 9.0);
  let glow = |a: f32| {
    let mut c = rgba(Ink::glow());
    c[3] = a;
    c
  };
  let (lit, peak) = (pen.light.at(0.5), pen.light.at(1.0));
  // as marks: the branch, a state's path, a cell and its fibre
  let taken = by_all.iter().filter(|&&n| n > 0).count();
  let path = |s: usize| {
    let n = by[s];
    let of = match n {
      0 => "no cell takes it".to_string(),
      1 => "1 cell takes it".to_string(),
      n => format!("{n} cells take it"),
    };
    let r = Reading::of(of, format!("the kernel's path for {}", state_no(shown[s])));
    match &by0 {
      Some(b) => r.against(format!("of the word's 32; {} in the generation before", b[s])),
      None => r.against("of the word's 32"),
    }
  };
  let own = |i: usize| {
    let r = word_state(cell_name(d.x0 + i as i64, d.y), a[i], d.next.get(d.up * 32 + i).copied(), false);
    Reading { name: format!("{}: it takes that state's path", r.name), ..r }
  };
  let root = pos2(x + rx, y + ry);
  let b = t.boxed();
  // (a path no cell takes, where the settings put those away, is no mark)
  let idle = pen.opt(&vis_set::IDLE) == 0;
  let new = |s: usize| by[s] > 0 && by0.as_ref().is_some_and(|b| b[s] == 0);
  let mut off = rgba(Ink::chrome2());
  off[3] = 0.4;
  pen.wires(ns, &|k| curve_points(root.x, root.y, x + over(k), y + ys - 2.0), &|_| None, &|k| (idle || by[k] > 0).then(|| path(k)), |ink| {
    for s in 0..ns {
      let (xs, ye) = (x + over(s), y + ys - 2.0);
      if by[s] > 0 {
        let w = t.w * (0.9 + 0.3 * (by[s] as f32 - 1.0)).min(4.6);
        ink.shape(curve(root.x, root.y, xs, ye, w), glow(0.9), if new(s) { peak } else { lit });
        ink.disc(pos2(xs, y + y1), 1.6 * t.w, rgba(Ink::hot()), lit);
      } else if idle {
        ink.shape(curve(root.x, root.y, xs, ye, 0.6), off, 1.0);
      }
    }
  });
  pen.wires(32, &|k| curve_points(x + over(place(a[k])), y + y1, x + t.mid(k), y + yc - 2.0), &|k| Some(Thing::Cell(d.x0 + k as i64, d.y)), &|k| Some(own(k)), |ink| {
    for (i, &c) in a.iter().enumerate() {
      let read = ink.lit == Some(Thing::Cell(d.x0 + i as i64, d.y));
      ink.shape(curve(x + over(place(c)), y + y1, x + t.mid(i), y + yc - 2.0, 0.9 * t.w), if read { rgba(Ink::accent()) } else { glow(0.9) }, lit);
    }
    for i in 0..32 {
      ink.disc(pos2(x + t.mid(i), y + yc - 2.0), 1.3 * t.w, rgba(Ink::hot()), 1.0);
    }
  });
  let read = || Reading::of(format!("{taken} paths taken"), "the kernel's one branch, on the cell's own state").against(format!("of the {all} it has"));
  pen.mark(Rect::from_center_size(root, egui::vec2(9.0, 9.0)), read, |ink| ink.disc(root, 3.5 * (t.w + 0.2).min(1.3), rgba(Ink::hot()), 1.0));
  // the states and the cells, as Golly draws them; what changed flashes
  pen.marks(Lattice::new(x + sx, y + ys, sp, b, ns, 1).marked(b, b), &|_, _| None, &|s, _| (idle || by[s] > 0).then(|| path(s)), |ink| {
    for (s, &st) in shown.iter().enumerate().filter(|(s, _)| idle || by[*s] > 0) {
      let light = ink.falling(0.0, new(s), since);
      cell(ink, t, x + at(s), y + ys, st, if by[s] > 0 { 1.0 } else { 0.32 }, light);
    }
  });
  let changed = |i: usize| a0.is_some_and(|a0| a0[i] != a[i]);
  pen.cells(Lattice::new(x + t.left(0), y + yc, t.p, b, 32, 1).marked(b, b), (d.x0, d.y), 1, &|i, _| Some(own(i)), |ink| {
    for (i, &c) in a.iter().enumerate() {
      let light = ink.falling(0.0, changed(i), since);
      cell(ink, t, x + t.left(i), y + yc, c, 1.0, light);
    }
  });
  if pen.fresh(since) {
    pen.plain(Plain::Over, |ink| (0..32).filter(|&i| changed(i)).for_each(|i| ink.spark(x + t.mid(i), y + yc - 2.0)));
  }
  // the words
  let (face, nums) = if t.names { (FaceId::VisCap12, FaceId::VisBodyNum) } else { (FaceId::VisCap, FaceId::VisCapNum) };
  pen.text_at(face, nums, t.root, x + rx + 10.0, y + ry + 2.0, false, Ink::ink2());
  let b = t.boxed();
  pen.text_at(face, nums, if t.names { "the states" } else { "states" }, x + t.gut - 8.0, y + ys + b / 2.0 + 3.5, true, Ink::ink2());
  pen.text_at(face, nums, if t.names { "the cells" } else { "cells" }, x + t.gut - 8.0, y + yc + b / 2.0 + 3.5, true, Ink::ink2());
  // (a number only where it has room after the last one written: a mark reads every state)
  let row = |pen: &mut Pen, says: &dyn Fn(usize) -> Option<String>, base: f32, c: Color32| {
    let mut end = f32::NEG_INFINITY;
    for s in 0..ns {
      let Some(v) = says(s) else { continue };
      let w = pen.line_width(face, nums, &v);
      let l = x + over(s) - w / 2.0;
      if l >= end + 3.0 {
        pen.text_at(face, nums, &v, l, base, false, c);
        end = l + w;
      }
    }
  };
  let numbered = t.names || t.named;
  if numbered {
    row(pen, &|s| (idle || by[s] > 0).then(|| shown[s].to_string()), y + ys + b + 12.0, Ink::ink3());
  }
  if t.counts {
    row(pen, &|s| (by[s] > 0).then(|| by[s].to_string()), y + ys + b + if numbered { 26.0 } else { 12.0 }, Ink::ink());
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
fn fit_tree(step: usize, room: egui::Vec2, icons: bool, foot: f32, named: bool) -> Tree {
  let (gut, ratio, pad, counts, root) = if step == 1 {
    (44.0, 30.0 / 76.0, 3.0, false, "the kernel's branch")
  } else {
    (56.0, 44.0 / 152.0, 5.0, true, "the kernel: one branch, on the cell's own state")
  };
  let p = ((room.x - gut) / 32.0).floor().clamp(5.0, 48.0);
  let size = super::cell_px(p - pad, icons).max(3);
  let mut t = Tree { p, size, gut, fan: 0.0, drop: 0.0, w: if step == 1 { 0.8 } else { 1.0 }, counts, names: false, named, root };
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
fn keys(pen: &Pen) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(Ink::glow(), "a path taken: the thicker, the more cells take it", Swatch::Line)];
  if pen.opt(&vis_set::IDLE) == 0 {
    v.push((Ink::chrome2(), "a path no cell of the word takes", Swatch::Line));
  }
  v
}

/// The colour a state is drawn in among numbers: its own, the empty state's a line of the chrome.
fn state_colour(pen: &Pen, s: u8) -> [f32; 4] {
  if s == 0 {
    return rgba(Ink::chrome2());
  }
  pen.palette.get(s as usize).map_or([1.0; 4], |p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0])
}

/// How many paths a generation took.
fn paths_reading(h: &(u64, u32, u32), ns: u32) -> Reading {
  Reading::of(format!("{} paths", h.1), format!("taken for the word at generation {}", group(h.0))).against(format!("of the {ns} the kernel has"))
}

/// Whether a generation took a state's path.
fn path_reading(h: &(u64, u32, u32), s: usize) -> Reading {
  Reading::of(if h.2 >> s & 1 == 1 { "taken" } else { "not taken" }, format!("the path for {} at generation {}", state_no(s as u8), group(h.0))).against(format!("{} paths taken then", h.1))
}

/// The paths a generation since the visual was opened in `w` × `h` at `(x, y)`, the newest at the
/// right, six points a generation: how many as bars (a fifth of the height, 16 to 96 points), and
/// under them, where the height is there, which: a row a state of the first 32, three to twelve
/// points high, lit in the state's colour where the kernel took its path; each with its caption
/// under it, the two centred in the height. Nothing where the history is empty.
#[allow(clippy::too_many_arguments, reason = "the history and where it stands")]
fn paths_history(pen: &mut Pen, hist: &[(u64, u32, u32)], ns: u32, x: f32, y: f32, w: f32, h: f32) {
  if !pen.on(&vis_set::PATHS_BEFORE) {
    return;
  }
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
  pen.meter(&vals, top, x, y, w, mh, 6.0, 1.0, false, &|i| paths_reading(shown[i], ns));
  let range = format!("generation {} to {}", group(first.0), group(last.0));
  let long = format!("paths a generation, since the visual was opened: {range} · the scale ends at {top} paths");
  let t = if pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &long, w).len() == 1 { long } else { "paths a generation, since opened".to_string() };
  pen.cap(&t, x, y + mh + 4.0, Ink::ink2());
  if !with_rows {
    return;
  }
  let ry = y + mh + cap + 12.0;
  pen.ground(x, ry, w, rows as f32 * rr);
  let x0 = x + (bars - shown.len()) as f32 * 6.0;
  pen.marks(Lattice::new(x0, ry, 6.0, rr, shown.len(), rows).marked(5.0, (rr - 1.0).max(1.0)), &|_, _| None, &|i, st| Some(path_reading(shown[i], st)), |ink| {
    for (i, (_, _, mask)) in shown.iter().enumerate() {
      for st in (0..rows).filter(|st| mask >> st & 1 == 1) {
        let c = state_colour(ink, st as u8);
        ink.fill(x0 + i as f32 * 6.0, ry + st as f32 * rr, 5.0, (rr - 1.0).max(1.0), c, 1.0);
      }
    }
  });
  let long = format!("the same generations, a row a state from state 0 at the top: lit where the kernel took its path{}", if ns > 32 { " (the first 32 states)" } else { "" });
  let t = if pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &long, w).len() == 1 { long } else { "a row a state: lit where its path was taken".to_string() };
  pen.cap(&t, x, ry + rows as f32 * rr + 4.0, Ink::ink3());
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
      let (wx, wy) = (b.max.x - 32.0 * px, bottom - 6.0 - ph);
      word_row(pen, d, wx, wy, px, px, false, |ink| ink.raster(d.word(), 32, wx, wy, px, None, since));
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
      let ks = keys(pen);
      let keys_h = if pen.on(&vis_set::KEYS) && pen.keys_width(&ks) <= b.width() { 8.0 + CAP_LINE } else { 0.0 };
      let foot = 8.0 + lines.len() as f32 * CAP_LINE + keys_h;
      let t = fit_tree(1, b.size(), icons, foot, ns > 32);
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
      let meter_least = if pen.on(&vis_set::PATHS_BEFORE) { 12.0 + 40.0 + 4.0 + CAP_LINE } else { 0.0 };
      let foot = 8.0 + words_h + 8.0 + CAP_LINE + meter_least;
      let t = fit_tree(2, b.size(), icons, foot, ns > 32);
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
      let ks = keys(pen);
      pen.keys(&ks, x, ty);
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
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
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
  if !pen.printed {
    ly += 10.0;
    ly += pen.h("Since the visual was opened", x, ly, lw) + 5.0;
    let lo = hist.iter().map(|h| h.1).min().unwrap_or(0);
    let hi = hist.iter().map(|h| h.1).max().unwrap_or(0);
    ly += pen.kv("fewest paths", &lo.to_string(), None, x, ly, lw) + 5.0;
    pen.kv("most paths", &hi.to_string(), None, x, ly, lw);
  }
  // the middle: the tree, its keys, the history; at the largest of its sizes that fits (the
  // drawing's: states 52 apart in icons of 31, a generation three pixels wide), centred
  pen.part(super::Part::Middle);
  let hw = crate::app::visuals::PATHS_KEPT;
  let mut k = keys(pen);
  k.push((Ink::ink3(), "under a state: its number, and the cells of the word that are in it", Swatch::Dot));
  let kw = pen.keys_width(&k);
  // (the states' pitch, their icons, the fan's and the fibres' heights; a generation's width, a
  // state's height in the history, the meter's height)
  type S = (f32, u32, f32, f32, f32, f32, f32);
  let before_on = pen.on(&vis_set::PATHS_BEFORE);
  // (without a history under it, the tree has its height)
  let tall: &[S] = if before_on { &[] } else { &[(52.0, 31, 260.0, 800.0, 3.0, 12.0, 90.0), (52.0, 31, 210.0, 640.0, 3.0, 12.0, 90.0), (52.0, 31, 160.0, 490.0, 3.0, 12.0, 90.0)] };
  let options: [S; 5] = [
    (52.0, 31, 110.0, 340.0, 3.0, 12.0, 90.0),
    (40.0, 31, 90.0, 260.0, 2.0, 10.0, 70.0),
    (32.0, 15, 80.0, 200.0, 2.0, 8.0, 60.0),
    (24.0, 15, 60.0, 140.0, 1.0, 6.0, 50.0),
    (18.0, 15, 50.0, 100.0, 1.0, 5.0, 40.0),
  ];
  let options = [tall, &options].concat();
  let tree_of = |o: S| Tree { p: o.0, size: o.1, gut: 78.0, fan: o.2, drop: o.3, w: 1.6, counts: true, names: true, named: true, root: "the kernel: one branch, on the cell's own state" };
  let size = |o: S| {
    let t = tree_of(o);
    let w = t.width().max(78.0 + hw as f32 * o.4).max(kw);
    if !before_on {
      return egui::vec2(t.width().max(kw), t.rows().3 + 18.0 + CAP_LINE);
    }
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
  if before_on {
    paths_before(pen, hist, ns, (mx, my, mw), (o.4, o.5, o.6), hrows);
  }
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

/// The paths a generation since the visual was opened, maximized, at `(mx, my)` in `mw`: how many, as a
/// meter, and which, a row a state of the first `hrows`; a generation `hq` wide, a state's row `hr` high
/// at the most, the meter `mh`.
fn paths_before(pen: &mut Pen, hist: &[(u64, u32, u32)], ns: usize, (mx, mut my, mw): (f32, f32, f32), (hq, hr, mh): (f32, f32, f32), hrows: usize) {
  let hw = crate::app::visuals::PATHS_KEPT;
  my += pen.h("Paths a generation, since the visual was opened", mx, my, mw) + 6.0;
  let vals: Vec<f64> = hist.iter().map(|h| h.1 as f64).collect();
  let top = (ns.min(12)) as f64;
  pen.meter(&vals, top, mx + 78.0, my, hw as f32 * hq, mh, hq, 1.0, false, &|i| paths_reading(&hist[i], ns as u32));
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
  pen.plain(Plain::Ground, |ink| ink.fill(hx, my, hw as f32 * hq, hh, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.05], 1.0));
  let mut key = std::hash::DefaultHasher::new();
  hist.hash(&mut key);
  let x0 = hw - hist.len().min(hw);
  let tail: Vec<(u64, u32, u32)> = hist.iter().rev().take(hw).rev().copied().collect();
  let build = |px: &mut [u8]| {
    for (i, h) in tail.iter().enumerate() {
      let newest = i + 1 == tail.len();
      for s in 0..hrows {
        let on = h.2 >> s & 1 == 1;
        let c = if on { [150, 178, 214] } else { [18, 28, 46] };
        let o = (s * hw + x0 + i) * 4;
        px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(if on && newest { 2 } else { 0 }, false)]);
      }
    }
  };
  pen.marks(Lattice::new(hx + x0 as f32 * hq, my, hq, row_h, tail.len(), hrows), &|_, _| None, &|i, s| Some(path_reading(&tail[i], s)), |ink| {
    ink.map_scaled(key.finish(), hw as u32, hrows as u32, hx, my, hq, row_h, 1.0, build);
  });
  pen.plain(Plain::Ground, |ink| ink.frame_round(hx, my, hw as f32 * hq, hh, rgba(super::rule::GRID), 1.0));
  let more = if ns > 32 { format!(" · the first 32 of the {ns} states") } else { String::new() };
  pen.cap(&format!("the same generations, a row a state: lit where a cell of the word was in that state, and the kernel took its path{more}"), hx, my + hh + 6.0, Ink::ink2());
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
pub fn loads(d: &WordData) -> Vec<(usize, Vec<u8>, u64, u8)> {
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

pub fn bytes(b: u64) -> String {
  // (the largest unit there is one of)
  let k = b.checked_ilog2().unwrap_or(0) / 10;
  if k == 0 {
    return format!("{b} B");
  }
  format!("{:.1} {}", b as f64 / (1u64 << (10 * k)) as f64, ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"][k as usize - 1])
}

/// Whose entries stand beside the word's, in words: the cells in view; as the paper printed it, its
/// pattern's, laid side by side without end, over 64 generations.
struct Others {
  head: &'static str,
  many: &'static str,
  of_them: &'static str,
  counted: &'static str,
  key: &'static str,
  key_long: &'static str,
  now: &'static str,
}

fn others_many() -> &'static str {
  "the pattern's cells, tiled, over 64 generations"
}

fn others(pen: &Pen) -> Others {
  if pen.printed {
    Others {
      head: "The pattern, tiled, over 64 generations",
      many: others_many(),
      of_them: "of the pattern, tiled, over 64 generations,",
      counted: "the pattern, tiled, over 64 generations",
      key: "entries the pattern addresses, tiled, over 64 generations",
      key_long: "entries the pattern addresses, tiled: brighter where more cells do",
      now: "addressed over 64 generations",
    }
  } else {
    Others {
      head: "The cells in view",
      many: "the cells in view",
      of_them: "in view",
      counted: "in view",
      key: "entries the cells in view address",
      key_long: "entries the cells in view address, brighter where more cells do",
      now: "addressed in this generation",
    }
  }
}

/// One of the word's 32 loads: the entry a cell's load addresses.
fn load_reading(d: &WordData, i: usize, e: u64, s: u8) -> Reading {
  Reading::of(format!("entry {}", group(e)), format!("loaded for {}, in {}", cell_name(d.x0 + i as i64, d.y), state_no(s))).against(format!("on cache line {}, page {}", group(e >> 6), group(e >> 12)))
}

/// How far apart the word's cells stand over the table where they may be `q` apart: with icons, as Golly's
/// sizes have them, a line of the grid between, so that a fibre leaves the middle of its own cell.
fn word_pitch(pen: &Pen, q: f32) -> f32 {
  if q >= 8.0 { super::cell_px(q - 1.0, pen.has_icons()) as f32 + 1.0 } else { q }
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
  // the blocks of the table, a state of its highest field each
  let field = top_name(lut);
  let in_view = pen.on(&vis_set::IN_VIEW);
  let whose = others(pen);
  let read = |k: usize, _: usize| {
    let r = |v: String| Reading::of(v, format!("the block for {} of {field}", state_no(k as u8)));
    Some(match lut.and_then(|l| Some((*l.blocks.get(k)?, l.blocks.iter().sum::<u64>()))) {
      Some((n, all)) => r(format!("{} loads", group(n))).against(format!("of the {} {} that are not of an empty neighbourhood · {} of the table", group(all), whose.of_them, bytes(size / blocks as u64))),
      None => r(bytes(size / blocks as u64)).against(format!("of the table's {}", bytes(size))),
    })
  };
  pen.marks(Lattice::new(x, y + top, bw, bh, blocks, 1), &|_, _| None, &read, |ink| {
    for k in 0..blocks {
      let (x0, x1) = ((k as f32 * bw).round(), ((k + 1) as f32 * bw).round());
      ink.fill(x + x0, y + top, x1 - x0, bh, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, if k % 2 == 1 { 0.10 } else { 0.18 }], 1.0);
    }
  });
  // the entries the cells in view address, a part of the table each
  if let Some(l) = lut.filter(|l| in_view && !l.bins.is_empty()) {
    let (n, each) = (l.bins.len(), (size / l.bins.len() as u64).max(1));
    let all: u64 = l.bins.iter().map(|&v| v as u64).sum();
    let read = |k: usize, _: usize| {
      (l.bins[k] > 0).then(|| {
        Reading::of(format!("{} loads", group(l.bins[k] as u64)), format!("of {}, from entries {} to {}", whose.many, group(k as u64 * each), group((k as u64 + 1) * each - 1))).against(format!("of the {} that are not of an empty neighbourhood", group(all)))
      })
    };
    let most = (1.0 + l.bins.iter().copied().max().unwrap_or(0) as f64).ln();
    pen.marks(Lattice::new(x, y + top + 1.0, w / n as f32, bh - 2.0, n, 1), &|_, _| None, &read, |ink| {
      for px in 0..w as usize {
        let i0 = (px as f64 / w as f64 * n as f64).floor() as usize;
        let i1 = (i0 + 1).max(((px + 1) as f64 / w as f64 * n as f64).floor() as usize).min(n);
        let v = l.bins[i0.min(n - 1)..i1].iter().copied().max().unwrap_or(0);
        if v > 0 && most > 0.0 {
          let a = 0.25 + 0.75 * (1.0 + v as f64).ln() / most;
          ink.fill(x + px as f32, y + top + 1.0, 1.0, bh - 2.0, [130.0 / 255.0, 190.0 / 255.0, 233.0 / 255.0, (a * 100.0).round() as f32 / 100.0], 1.0);
        }
      }
    });
  }
  // a fibre from each cell of the word to its entry, in the cell's colour
  let word_loads = loads(d);
  let at_entry = |i: usize| x + word_loads[i].2 as f32 / size as f32 * w;
  let ends = |i: usize| (x + wx + i as f32 * q + q / 2.0, y + q + 3.0, at_entry(i), y + top - 2.0);
  let fibre = |i: usize| {
    let (xa, ya, xb, yb) = ends(i);
    curve_points(xa, ya, xb, yb)
  };
  let of_word = |i: usize| Some(Thing::Cell(d.x0 + i as i64, d.y));
  let load = |k: usize| load_reading(d, k, word_loads[k].2, word_loads[k].1[0]);
  let lit = pen.light.at(0.5);
  pen.wires(word_loads.len(), &fibre, &of_word, &|k| Some(load(k)), |ink| {
    for (k, (_, st, ..)) in word_loads.iter().enumerate() {
      let (xa, ya, xb, yb) = ends(k);
      let c = if ink.lit == of_word(k) { rgba(Ink::accent()) } else { state_colour(ink, st[0]) };
      ink.shape(curve(xa, ya, xb, yb, 0.5), c, lit);
    }
  });
  // the word, above
  let a = d.word();
  word_row(pen, d, x + wx, y, q, q, false, |ink| {
    if q >= 8.0 {
      let size = super::cell_px(q - 1.0, ink.has_icons());
      super::rule::icon_cells(ink, x + wx, y, size, 1, a, &|_| (0.0, false), since);
    } else {
      ink.raster(a, 32, x + wx, y, q, None, since);
    }
  });
  // the entries marked
  let (spark, l) = if pen.light.peak > 1.0 { ([1.0; 4], pen.light.peak) } else { (rgba(Ink::hot()), 1.0) };
  for k in 0..word_loads.len() {
    let r = Rect::from_min_size(pos2(at_entry(k) - 0.5, y + top - 2.0), egui::vec2(1.0, bh + 4.0));
    pen.mark_in(r.expand2(egui::vec2(1.5, 0.0)), r, of(of_word(k), || load(k)), |ink| ink.fill(r.min.x, r.min.y, ink.hair(), bh + 4.0, spark, l));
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
    // (ticks at a power of two of bytes, some eight across, fewer where their names have no room: the
    // last, which ends at the bar's edge, takes half as much again)
    let named = |k: usize, step: u64| bytes(k as u64 * step).replace(".0 ", " ");
    let mut step = (size / 8).max(1).next_power_of_two();
    loop {
      let n = (size / step) as usize;
      let widest = (0..=n).map(|k| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &named(k, step))).fold(0.0, f32::max);
      if n <= 1 || w / n as f32 >= 1.5 * widest + 6.0 {
        break;
      }
      step *= 2;
    }
    let n = (size / step) as usize;
    for k in 0..=n {
      let t = named(k, step);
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

fn table_keys(pen: &Pen) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(Ink::glow(), "the word's 32 loads, in each cell's colour", Swatch::States)];
  if pen.on(&vis_set::IN_VIEW) {
    v.push((Ink::holo2(), others(pen).key, Swatch::Square));
  }
  v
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
    return;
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
      if let Some(t) = lut.filter(|_| pen.printed) {
        // (as the paper printed it, the pattern's loads by the table's blocks in place of a history: as
        // many blocks a bar as give each three points)
        let rw = pen.read(&num, &format!("cache lines for the word's\n32 loads, of {we} entries"), x, y + h, 130.0);
        let all: u64 = t.blocks.iter().sum();
        let room = (b.width() - rw - 16.0).clamp(24.0, 320.0);
        let per = t.blocks.len().div_ceil(((room / 3.0) as usize).max(1)).next_power_of_two();
        let of: Vec<u64> = t.blocks.chunks(per).map(|c| c.iter().sum()).collect();
        let bar = (room / of.len() as f32).floor();
        let vals: Vec<f64> = of.iter().map(|&n| (1.0 + n as f64).ln()).collect();
        let most = vals.iter().copied().fold(1.0, f64::max);
        let w = bar * vals.len() as f32;
        let field = top_name(Some(t));
        let read = |k: usize| {
          let states = if per == 1 { format!("the block for {}", state_no(k as u8)) } else { format!("the blocks for states {} to {}", k * per, k * per + per - 1) };
          Reading::of(format!("{} loads", group(of[k])), format!("{states} of {field}")).against(format!("of the {} of {} that are not of an empty neighbourhood", group(all), others_many()))
        };
        pen.meter(&vals, most, b.max.x - w, y, w, h, bar, 0.5, false, &read);
        return;
      }
      let room = b.width() - mw - pen.width(FaceId::VisRead, &num, 0.0) - 10.0;
      pen.read(&num, &words, x, y + h, 150f32.min(room));
      let vals: Vec<f64> = kept.map(|k| k.lines.iter().rev().take((mw / 3.0) as usize).rev().map(|v| v.1 as f64).collect()).unwrap_or_default();
      let at: Vec<(u64, u32)> = kept.map(|k| k.lines.iter().rev().take((mw / 3.0) as usize).rev().copied().collect()).unwrap_or_default();
      pen.meter(&vals, 32.0, b.max.x - mw, y, mw, h, 3.0, 1.0, false, &|i| {
        Reading::of(format!("{} cache lines", at[i].1), format!("for the word's loads at generation {}", group(at[i].0))).against("of 32, a line a load")
      });
    }
    1 => {
      // the bar across the body, its band as tall as the room the words leave
      let n = match lut {
        Some(t) => format!("the word: {we} entries on {wl} cache lines · {}: {} entries on {} pages of 4 KiB", others(pen).counted, group(t.entries.len() as u64), group(t.pages)),
        None => format!("the word: {we} entries on {wl} cache lines"),
      };
      let ks = table_keys(pen);
      let keys_h = if pen.on(&vis_set::KEYS) && pen.keys_width(&ks) <= b.width() { 8.0 + CAP_LINE } else { 0.0 };
      let words_h = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &n, b.width()).len() as f32 * CAP_LINE;
      let q = word_pitch(pen, (b.width() / 34.0).floor().clamp(4.0, 32.0));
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
      let q = word_pitch(pen, (b.width() / 34.0).floor().clamp(8.0, 32.0));
      let rows = [
        ("the word: distinct entries", we.to_string()),
        ("cache lines of 64 B", wl.to_string()),
        ("pages of 4 KiB", wp.to_string()),
        (if pen.printed { "the pattern, tiled, over 64 generations: entries" } else { "the cells in view: entries" }, lut.map_or(String::new(), |t| group(t.entries.len() as u64))),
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
      let mut k = vec![(Ink::glow(), "the word's 32 loads: a fibre from each cell to its entry, in the cell's colour", Swatch::States)];
      if pen.on(&vis_set::IN_VIEW) {
        k.push((Ink::holo2(), others(pen).key_long, Swatch::Square));
      }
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
  let whose = others(pen);
  ly += pen.h(whose.head, x, ly, lw) + 5.0;
  let rows: [(&str, String); 6] = [
    (if pen.printed { "cells, generation after generation" } else { "cells" }, lut.map_or(String::new(), |t| group((t.w * t.h) as u64))),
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
  let q = word_pitch(pen, if 32.0 * 32.0 + 1.0 <= mw { 32.0 } else { 16.0 });
  let band = (parts.mid.height() * 0.07).clamp(26.0, 64.0).floor();
  let bh = bar(pen, d, lut, mx, y, mw, q, true, since, band);
  let bar_x = mx;
  let rest_y = y + bh + 18.0;
  let rest = parts.mid.max.y - rest_y;
  // (as the paper printed it there is no history, and the map takes the room)
  let hist_least = 120.0f32.min(rest * 0.4);
  let room = egui::vec2(mw, if pen.printed { rest } else { (rest * 0.6).min(rest - hist_least - 18.0) }.max(32.0));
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
    let none = Vec::new();
    let seen = kept.map_or(&none, |k| &k.seen);
    let base = block * per;
    let printed = pen.printed;
    let read = |c: usize, r: usize| {
      let (mut now, mut before) = (0u64, 0u64);
      for dy in 0..fold {
        for dx in 0..fold {
          let e = (r as u64 * fold + dy) * sx + c as u64 * fold + dx;
          now += t.entries.binary_search(&(base + e)).is_ok() as u64;
          before += seen.get((e / 64) as usize).is_some_and(|v| v >> (e % 64) & 1 == 1) as u64;
        }
      }
      let from = base + (r as u64 * fold) * sx + c as u64 * fold;
      let name = if fold == 1 { format!("entry {}", group(from)) } else { format!("the {fold} × {fold} entries from {}", group(from)) };
      Some(if fold == 1 {
        Reading::of(if now > 0 && printed { whose.now } else if now > 0 { "addressed now" } else if before > 0 { "addressed before" } else { "not addressed" }, name).against(format!("in the block for state {block}, by {}", whose.many))
      } else {
        Reading::of(format!("{now} {}", if printed { whose.now } else { "addressed now" }), name).against(if printed { format!("by {}", whose.many) } else { format!("{before} since the visual was opened, by the cells in view") })
      })
    };
    let shift = t.top_shift;
    let now: Vec<u64> = t.entries.iter().filter(|&&e| e >> shift == block).map(|&e| e & (per - 1)).collect();
    now_n = now.len() as u64;
    let mut hh = std::hash::DefaultHasher::new();
    (std::sync::Arc::as_ptr(&also.unwrap().data) as *const u8 as usize, kept.map(|k| k.at), fold).hash(&mut hh);
    let glow = Ink::glow();
    let build = |pix: &mut [u8]| {
      let (k, w) = (fold, mwid as u64);
      let code = super::map_code(0, false);
      let (lit, dark) = ([60, 84, 140, code], [0, 0, 0, code]);
      pix.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&dark));
      points_seen(seen, sx, k, |x, y| {
        let o = ((y * w + x) * 4) as usize;
        pix[o..o + 4].copy_from_slice(&lit);
      });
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
    };
    pen.marks(Lattice::new(map_x, map_y, px, px, mwid as usize, mhgt as usize), &|_, _| None, &read, |ink| ink.map(hh.finish(), mwid, mhgt, map_x, map_y, px, 1.0, build));
  }
  // what the map shows, in the left column under the block's words
  pen.part(super::Part::Left);
  ly += 8.0;
  let drawn = match (fold, px) {
    (1, p) => format!("{p} px an entry"),
    (f, _) => format!("{f} × {f} entries a px"),
  };
  for (nm, v) in [("entries across × down", format!("{} × {}", group(sx), group(sy))), (whose.now, group(now_n)), ("drawn at", drawn)] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 4.0;
  let keys = [(Ink::glow(), whose.now, Swatch::Square), (Color32::from_rgb(60, 84, 140), "addressed since the visual was opened", Swatch::Square)];
  for one in keys.into_iter().take(if pen.printed { 1 } else { 2 }) {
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
  let list = loads(d);
  let th = pen.table(&head, &rows[..shown], &[], (rx, hy, rw), &|r| Some(Thing::Cell(d.x0 + r as i64, d.y)), &|r| load_reading(d, r, list[r].2, list[r].1[0]));
  if shown < rows.len() {
    pen.cap(&format!("{} more cells, in the same order", rows.len() - shown), rx, hy + th + 4.0, Ink::ink3());
  }
}

/// The points of a block's map, `across` entries a row and `fold × fold` of them a point, that stand for any entry of `seen`, a bit
/// an entry. Of the million a block has few are ever addressed: those are gone through, and not the points, each with its entries,
/// which took milliseconds of the frames' thread at every fetch.
fn points_seen(seen: &[u64], across: u64, fold: u64, mut f: impl FnMut(u64, u64)) {
  for (i, &word) in seen.iter().enumerate() {
    let mut left = word;
    while left != 0 {
      let e = i as u64 * 64 + left.trailing_zeros() as u64;
      left &= left - 1;
      f(e % across / fold, e / across / fold);
    }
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
  if !pen.on(&vis_set::LOADS_BEFORE) {
    return 0.0;
  }
  let Some(k) = got.derived.as_ref().and_then(|k| k.downcast_ref::<WordKept>()) else { return 0.0 };
  let rh = 3.0;
  let rows = ((h - 6.0 - CAP_LINE) / rh).floor().max(0.0) as usize;
  if rows < 4 {
    return 0.0;
  }
  let shown: Vec<&(u64, Vec<(u64, u8)>)> = k.loads.iter().rev().take(rows).collect();
  pen.ground(x, y, w, rows as f32 * rh);
  let tick = (w / 512.0).clamp(1.0, 3.0).round();
  for (r, (g, row)) in shown.iter().enumerate() {
    let age = 1.0 - 0.4 * r as f32 / rows as f32;
    for &(e, st) in row {
      let c = state_colour(pen, st);
      let ex = (e as f64 / size.max(1) as f64 * w as f64) as f32;
      let at = Rect::from_min_size(pos2((x + ex).min(x + w - tick), y + r as f32 * rh), egui::vec2(tick, rh - 1.0));
      let read = || Reading::of(format!("entry {}", group(e)), format!("loaded for a cell in {} at generation {}", state_no(st), group(*g))).against(format!("on cache line {}, page {}", group(e >> 6), group(e >> 12)));
      pen.mark(at, read, |ink| ink.fill(at.min.x, at.min.y, tick, rh - 1.0, [c[0] * age, c[1] * age, c[2] * age, c[3]], 1.0));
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_point_of_the_tables_map_is_lit_where_any_entry_it_stands_for_was_addressed() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut seen = vec![0u64; 1 << 9];
    for _ in 0..700 {
      x ^= x << 13;
      x ^= x >> 7;
      x ^= x << 17;
      seen[(x % (1 << 9)) as usize] |= 1 << (x >> 58);
    }
    // (32,768 entries: 256 across, 128 down)
    let (across, down) = (256, 128);
    for fold in [1, 2, 4] {
      let mut lit = std::collections::BTreeSet::new();
      points_seen(&seen, across, fold, |x, y| _ = lit.insert((x, y)));
      for (x, y) in (0..down / fold).flat_map(|y| (0..across / fold).map(move |x| (x, y))) {
        let any = (0..fold * fold).map(|k| (y * fold + k / fold) * across + x * fold + k % fold).any(|e| seen[(e / 64) as usize] >> (e % 64) & 1 == 1);
        assert_eq!(lit.remove(&(x, y)), any, "point {x}, {y}, {fold} entries a side");
      }
      assert!(lit.is_empty(), "points outside the map: {lit:?}");
    }
  }
}
