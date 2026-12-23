//! The rule's visuals of the cells in view (ui/spec.html, Visuals: the rule as a circuit): the gate
//! picked and where it is one (`visrule.gate`), drawn as their drawings draw them
//! (`ui/tools/vis/rule.js`).

use std::hash::{Hash, Hasher};

use egui::{Color32, Rect};

use super::{
  map_code,
  marks::{cell_lattice, Reading, Thing},
  rgba,
  rule::{cell_name, signal_words, state_no, NetReads},
  Pen, Swatch, Td, CAP_LINE,
};
use crate::vis_set;
use crate::{
  app::{values::group, visuals::Got},
  compose::{chrome::FaceId, theme::Ink},
  vis::ViewData,
};

/// The other cells of the gate's map, dimmed (the key's swatch, `#7A5A2A` of rule.js).
const DIMMED: Color32 = Color32::from_rgb(0x7A, 0x5A, 0x2A);

/// The terms of the gate's visual.
const IN_VIEW: (&str, &str) =
  ("In view", "The gate is evaluated for every cell the viewport shows, in the generation shown: the network runs once more on those words and keeps this one signal.");

fn pct(a: u64, b: u64) -> String {
  format!("{:.1} %", if b > 0 { 100.0 * a as f64 / b as f64 } else { 0.0 })
}

/// A key for a map's pixels: the data they are made of, the data before, and the part shown.
fn map_key(got: &Got, part: (i64, i64, usize, usize), scale: f32) -> u64 {
  let mut h = std::hash::DefaultHasher::new();
  (std::sync::Arc::as_ptr(&got.data) as *const u8 as usize).hash(&mut h);
  got.before.as_ref().map(|b| std::sync::Arc::as_ptr(b) as *const u8 as usize).hash(&mut h);
  part.hash(&mut h);
  scale.to_bits().hash(&mut h);
  h.finish()
}

/// The colours of a row of the gate's map (`map` of rule.js), `out.len()` cells from `x0` on row
/// `cy`, sRGB: the warm colour where the gate is one, its state's colour at 0.42 otherwise (`dim`,
/// the drawings' `V.abgr` of a fraction: its whole part; none, those cells are put away), clear where it
/// is empty or not read.
fn gate_row(d: &ViewData, dim: Option<&[[u8; 3]]>, hot: [u8; 3], x0: i64, cy: i64, out: &mut [Option<[u8; 3]>]) {
  out.fill(None);
  let r = cy - d.y;
  if r < 0 || r >= d.h as i64 {
    return;
  }
  let (r, nw) = (r as usize, d.w / 32);
  let cells = &d.cells[r * d.w..(r + 1) * d.w];
  let ones = d.ones.get(r * nw..(r + 1) * nw).unwrap_or(&[]);
  for (i, o) in out.iter_mut().enumerate() {
    let ci = x0 + i as i64 - d.x;
    if ci < 0 || ci >= d.w as i64 {
      continue;
    }
    let ci = ci as usize;
    *o = if ones.get(ci / 32).is_some_and(|v| v >> (ci % 32) & 1 == 1) {
      Some(hot)
    } else {
      match cells[ci] {
        0 => None,
        s => dim.map(|d| d[s as usize]),
      }
    };
  }
}

/// The cells `w × h` from `(x0, y0)` (in cells of the universe) as the gate's map at `(x, y)`, a
/// cell `scale` points square: black where nothing is drawn; the word under the cursor at the
/// peak; a pixel whose colour changed since the generation before flashes. The cells for which
/// the gate is one there.
#[allow(clippy::too_many_arguments)]
fn gate_map(pen: &mut Pen, d: &ViewData, before: Option<&ViewData>, got: &Got, (x0, y0, w, h): (i64, i64, usize, usize), x: f32, y: f32, scale: f32, since: f64) -> u64 {
  let part = |from: i64, n: usize, first: i64| ((from - first).max(0) as usize, (from - first + n as i64).max(0) as usize);
  let ((px0, px1), (py0, py1)) = (part(x0, w, d.x), part(y0, h, d.y));
  let ones = d.count_in(px0, px1, py0, py1);
  // as marks: the gate for a cell, or for how many of the cells that share a point
  let (l, per) = cell_lattice(x, y, scale, w, h);
  let name = || d.net.as_deref().map_or(String::new(), |n| signal_words(n, d.gate));
  let read = |c: usize, r: usize| {
    let at = (x0 + (c as u64 * per) as i64, y0 + (r as u64 * per) as i64);
    let here = |x: i64, y: i64| (x >= d.x && y >= d.y && x < d.x + d.w as i64 && y < d.y + d.h as i64).then(|| ((x - d.x) as usize, (y - d.y) as usize));
    if per == 1 {
      let (i, r) = here(at.0, at.1)?;
      let s = d.cells[r * d.w + i];
      let v = Reading::of(if d.one(i, r) { "1" } else { "0" }, format!("{}, for {}", name(), cell_name(at.0, at.1)));
      return Some(match d.by_state.get(s as usize) {
        Some(&(of, one)) => v.against(format!("{}: one for {} of the {} cells in view in it", state_no(s), group(one), group(of))),
        None => v,
      });
    }
    let (n, all) = (0..per as i64).flat_map(|dy| (0..per as i64).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| here(at.0 + dx, at.1 + dy)).fold((0u64, 0u64), |(n, all), (i, r)| (n + d.one(i, r) as u64, all + 1));
    (all > 0).then(|| Reading::of(format!("one for {} of {} cells", group(n), group(all)), format!("{}, for the cells from x {}, y {}", name(), at.0, at.1)).against(format!("one for {} of the {} in view", group(d.count()), group((d.w * d.h) as u64))))
  };
  // (each state's colour at 0.42 once, not a pixel at a time)
  let dim: Vec<[u8; 3]> = (0..256).map(|s| pen.palette.get(s).map_or([255; 3], |c| [0, 1, 2].map(|k| (c[k] as f32 * 0.42) as u8))).collect();
  let dim = (pen.opt(&vis_set::OTHERS) == 0).then_some(dim);
  let hot = super::free_colour(pen.opt(&vis_set::ONES));
  let hot = [hot.r(), hot.g(), hot.b()];
  let key = map_key(got, (x0, y0, w, h), scale);
  let build = |px: &mut [u8]| {
    let (mut now_row, mut was_row) = (vec![None; w], vec![None; w]);
    for r in 0..h {
      let cy = y0 + r as i64;
      gate_row(d, dim.as_deref(), hot, x0, cy, &mut now_row);
      if let Some(b) = before {
        gate_row(b, dim.as_deref(), hot, x0, cy, &mut was_row);
      }
      // the word under the cursor at the peak; a pixel that changed, and is drawn, flashes
      let (wa, wb) = if cy == d.word.1 { ((d.word.0 - x0).clamp(0, w as i64) as usize, (d.word.0 + 32 - x0).clamp(0, w as i64) as usize) } else { (0, 0) };
      let has_before = before.is_some();
      for i in 0..w {
        let (now, was) = (now_row[i], was_row[i]);
        let flash = now.is_some() && has_before && was != now;
        let c = now.unwrap_or([0, 0, 0]);
        let o = (r * w + i) * 4;
        px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], map_code(if i >= wa && i < wb { 2 } else { 0 }, flash)]);
      }
    }
  };
  pen.cells(l, (x0, y0), per, &read, |ink| ink.map(key, w as u32, h as u32, x, y, scale, since, build));
  ones
}

/// The part of the frame a map of `w × h` cells shows: about the word under the cursor, within the
/// frame (`view` of rule.js).
fn part(d: &ViewData, w: usize, h: usize) -> (i64, i64) {
  let fx = (d.word.0 - d.x + 16 - (w as i64 >> 1)).min(d.w as i64 - w as i64).max(0);
  let fy = (d.word.1 - d.y - (h as i64 >> 1)).min(d.h as i64 - h as i64).max(0);
  (d.x + fx, d.y + fy)
}

fn keys(pen: &Pen) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(super::free_colour(pen.opt(&vis_set::ONES)), "the gate is one for this cell", Swatch::Square)];
  if pen.opt(&vis_set::OTHERS) == 0 {
    v.push((DIMMED, "other cells, dimmed", Swatch::Square));
  }
  v
}

/// `visrule.gate`: a gate picked, and the cells in view for which it gives a one.
pub fn gate(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<ViewData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  if let Some(why) = &d.why {
    return no_view_network(pen, b, d, why);
  }
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<ViewData>());
  let since = pen.now - got.at;
  let text = d.gate_text();
  let all = d.count();
  // (the first step draws the second's map where its panel is tall enough for it)
  let step = if step == 0 && b.height() >= 120.0 { 1 } else { step };
  match step {
    0 => {
      // the reading alone: its words 150 wide at most, and no wider than the room the number
      // leaves (the drawings' row of flex items shrinks them)
      let num = group(all);
      let room = b.width() - pen.width(FaceId::VisRead, &num, 0.0) - 10.0;
      let rw = pen.read(&num, &format!("cells in view where the gate is one\n{text}"), x, y + 34.0, 150f32.min(room));
      // the map at the right, where a flat panel leaves the width for it: a pixel a cell
      let mx = x + rw + 24.0;
      if b.max.x - mx >= 120.0 {
        let (w, h) = ((b.max.x - mx) as usize, b.height().max(1.0) as usize);
        let (px, py) = part(d, w, h);
        gate_map(pen, d, before, got, (px, py, w, h), mx, y, 1.0, since);
      }
    }
    1 => {
      // the caption wrapped over the map, the keys under it where they fit
      let says = |k: u64| format!("{text} · one for {} cells here, {} in the frame", group(k), group(all));
      let head = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &says(all), b.width()).len() as f32 * CAP_LINE + 7.0;
      let ks = keys(pen);
      let foot = if pen.on(&vis_set::KEYS) && pen.keys_width(&ks) <= b.width() { 7.0 + CAP_LINE } else { 0.0 };
      let (w, h) = (b.width() as usize, (b.height() - head - foot).max(1.0) as usize);
      let (px, py) = part(d, w, h);
      let k = gate_map(pen, d, before, got, (px, py, w, h), x, y + head, 1.0, since);
      pen.note(&says(k), x, y, b.width());
      if foot > 0.0 {
        pen.keys(&ks, x, y + head + h as f32 + 7.0);
      }
    }
    2 => {
      let (w, h) = (b.width() as usize, (b.height() - 62.0) as usize);
      let (px, py) = part(d, w, h);
      // the gate's name at 15, the count at the right on its line's foot
      let lh = 18.0;
      let k = gate_map(pen, d, before, got, (px, py, w, h), x, y + lh + 8.0, 1.0, since);
      pen.line(FaceId::VisLabel500, FaceId::VisLabel500Num, &text, x, y, lh, rgba(Ink::ink()), 1.0);
      let n = format!("one for {} cells here · {} of the frame's {}", group(k), group(all), group((d.w * d.h) as u64));
      let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &n);
      pen.cap(&n, b.max.x - nw, y + lh - CAP_LINE, Ink::ink2());
      let fy = y + lh + 8.0 + h as f32 + 8.0;
      let ks = keys(pen);
      pen.keys(&ks, x, fy);
      let c = format!("cells x {} to {}, y {} to {} · a pixel a cell", px, px + w as i64 - 1, py, py + h as i64 - 1);
      let cw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &c);
      pen.cap(&c, b.max.x - cw, fy, Ink::ink2());
    }
    _ => gate_max(pen, b, d, before, got, since),
  }
}

/// The gate maximized (step 4): the gate and its counts at the left over the cells by their state,
/// the frame at two pixels a cell in the middle, the terms at the right.
fn gate_max(pen: &mut Pen, b: Rect, d: &ViewData, before: Option<&ViewData>, got: &Got, since: f64) {
  let Some(n) = d.net.clone() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let g = d.gate;
  let (op, a, bb) = g.checked_sub(n.n_in).and_then(|j| n.gates.get(j)).copied().unwrap_or((0, usize::MAX, usize::MAX));
  let nm = |s: usize| n.names.get(s).cloned().unwrap_or_default();
  // the middle: the frame at the most pixels a cell that fit, of two, one, a half and a quarter
  // (whole pixels, or whole cells a pixel); the keys under it, and what it shows beside them or,
  // where both do not fit, under them
  pen.part(super::Part::Middle);
  let ks = keys(pen);
  let kw = pen.keys_width(&ks);
  let words = |s: f32| match s {
    4.0 => "four pixels a cell".to_string(),
    3.0 => "three pixels a cell".to_string(),
    2.0 => "two pixels a cell".to_string(),
    1.0 => "a pixel a cell".to_string(),
    s => format!("{:.1} cells a pixel, averaged", 1.0 / s),
  };
  let says = |s: f32| format!("the frame: x {} to {}, y {} to {} · {}", d.x, d.x + d.w as i64 - 1, d.y, d.y + d.h as i64 - 1, words(s));
  let one_line = |s: f32| kw + 24.0 + pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &says(s)) <= (d.w as f32 * s).max(kw);
  let size = |s: f32| egui::vec2((d.w as f32 * s).ceil(), (d.h as f32 * s).ceil() + 18.0 + if one_line(s) { CAP_LINE } else { 2.0 * CAP_LINE + 6.0 });
  // (whole pixels a cell, at most four, where one fits; else as many cells a pixel as make it fit)
  let room = parts.mid.size();
  let sc = [4.0f32, 3.0, 2.0, 1.0].into_iter().find(|&s| size(s).x <= room.x + 0.5 && size(s).y <= room.y + 0.5).unwrap_or_else(|| {
    let under = size(1.0).y - d.h as f32;
    (room.x / d.w.max(1) as f32).min((room.y - under) / d.h.max(1) as f32).clamp(0.05, 1.0)
  });
  let (mw, on_one) = (size(sc).x, one_line(sc));
  let mx = parts.centre(mw);
  gate_map(pen, d, before, got, (d.x, d.y, d.w, d.h), mx, y, sc, since);
  let ky = y + (d.h as f32 * sc).ceil() + 18.0;
  pen.keys(&ks, mx, ky);
  let c = says(sc);
  let cw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &c);
  if on_one {
    pen.cap(&c, mx + mw - cw, ky, Ink::ink2());
  } else {
    pen.cap(&c, mx, ky + CAP_LINE + 6.0, Ink::ink2());
  }
  // the left: the gate, and this generation's counts (worked out with the data)
  let by = &d.by_state;
  let (live, one) = (d.live, d.count());
  let uses = n.gates.iter().filter(|q| q.1 == g || q.2 == g).count();
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The gate", x, ly, lw) + 5.0;
  let of = if op == 0 { nm(a) } else { format!("{}, {}", nm(a), nm(bb)) };
  let rows: [(&str, String); 5] =
    [("signal", nm(g)), ("made by", ["NOT", "AND", "OR", "XOR"][op as usize & 3].into()), ("of", of), ("level", n.level[g].to_string()), ("gates that read it", uses.to_string())];
  for (nm, v) in &rows {
    ly += pen.kv(nm, v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("In this generation", x, ly, lw) + 5.0;
  let word = d.trace.get(g).map_or(0, |v| v.count_ones());
  let rows: [(&str, String); 5] = [
    ("generation", group(got.generation)),
    ("cells where it is one", group(one)),
    ("live cells in view", group(live)),
    ("of the live cells", pct(one, live)),
    ("cells of the word", format!("{word} of 32")),
  ];
  for (k, (nm, v)) in rows.iter().enumerate() {
    ly += pen.kv(nm, v, None, x, ly, lw) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
  }
  ly += 18.0;
  ly += pen.h("By the cell's state", x, ly, lw) + 8.0;
  let mut states: Vec<usize> = (0..by.len()).filter(|&s| by[s].1 > 0).collect();
  states.sort_by_key(|&s| std::cmp::Reverse(by[s].1));
  // (as many as the column holds, twenty at the most, the rest counted)
  let most = super::table_rows(ly, parts.left.max.y, 4.0 + CAP_LINE).min(20);
  let rows: Vec<Vec<Td>> = states.iter().take(most).map(|&s| vec![Td::num(s.to_string()), Td::num(group(by[s].0)), Td::num(group(by[s].1))]).collect();
  let read = |r: usize| {
    let (of, one) = by[states[r]];
    Reading::of(format!("one for {} of {} cells", group(one), group(of)), format!("in {}, of the cells in view", state_no(states[r] as u8))).against(pct(one, of))
  };
  let th = pen.table(&["state", "cells", "where the gate is one"], &rows, &[], (x, ly, lw), &|_| None, &read);
  let more = states.len() - rows.len();
  if more > 0 {
    pen.cap(&if more == 1 { "and one state more".to_string() } else { format!("and {more} states more") }, x, ly + th + 4.0, Ink::ink3());
  }
  // the right: the terms
  pen.part(super::Part::Right);
  let (nb, depth) = d.net.as_ref().map_or((0, 0), |n| (n.nbhd.len(), n.depth()));
  let own = [super::rule::own(super::rule::GATE), super::rule::network_term(nb), super::rule::level_term(depth), super::rule::own(super::rule::WORD), super::rule::own(IN_VIEW)];
  pen.terms(&super::rule::terms_of(&own), rx, y, rw);
}

/// A visual of the network in view drawn for a rule without one: why, at the top, and the cells in
/// view under it, as large as the rest of the body lets them be (whole pixels a cell, or averaged
/// smaller; [`Pen::reason_places`]).
fn no_view_network(pen: &mut Pen, b: Rect, d: &ViewData, why: &str) {
  let (at, b) = pen.reason_places(b);
  let said = pen.note(why, at.min.x, at.min.y, at.width()) + 10.0;
  let head = if at == b { said } else { 0.0 };
  if d.w == 0 || d.h == 0 || d.cells.len() < d.w * d.h {
    return;
  }
  let room = Rect::from_min_max(egui::pos2(b.min.x, b.min.y + head), b.max);
  pen.map_cells_folded(&d.cells, d.w, d.h, (d.x, d.y), room);
}

/// The bands of a wire's share (`LIT` of `visrule.share`).
fn share_lit(d: &ViewData) -> [&'static str; 5] {
  ["never one", if d.every { "up to 1 % of the neighbourhoods" } else { "up to 1 % of the cells" }, "to 10 %", "to 50 %", "more"]
}

/// The term of a share: of the cells in view, or, as the paper printed it, of every neighbourhood.
fn share_term(d: &ViewData) -> (&'static str, &'static str) {
  let of = if d.every {
    "Of all the neighbourhoods the rule tells apart, the part for which the wire carries a one. Each counts once, however often a universe has it."
  } else {
    "Of the cells the viewport shows, the part for which the wire carries a one in this generation. An empty cell among empty cells counts: a NOT of an empty plane is one for it."
  };
  ("Share", of)
}

/// The network lit by the shares of the cells in view, at layout `key`.
#[allow(clippy::too_many_arguments, reason = "the network, its layout and its place")]
fn share_picture(pen: &mut Pen, d: &ViewData, got: &Got, key: usize, size: egui::Vec2, x: f32, y: f32) {
  let Some(info) = d.net.clone() else { return };
  let n = (d.w * d.h).max(1) as f64;
  let shares: Vec<f32> = d.counts.iter().map(|&c| (c as f64 / n) as f32).collect();
  let ages = got.derived.as_ref().and_then(|a| a.downcast_ref::<super::net::Ages>()).filter(|a| a.at == (d.x, d.y));
  let band = |s: usize| super::net::share_band(shares.get(s).copied().unwrap_or(0.0) as f64);
  let nu = |s: usize| ages.is_some_and(|a| a.nu.get(s).copied().unwrap_or(false));
  let signal = |s: usize| share_reading(d, &info, s);
  super::rule::draw_net(pen, &info, &info.rule, key, size, x, y, &band, &nu, super::rule::Side::Shares(&shares), None, &NetReads { signal: &signal, bit: None, word: None }, super::rule::Look::Visual);
}

/// The share of the cells in view a wire is one for.
fn share_reading(d: &ViewData, n: &crate::vis::NetInfo, s: usize) -> Reading {
  let (one, all) = (d.counts.get(s).copied().unwrap_or(0), (d.w * d.h) as u64);
  let share = 100.0 * one as f64 / all.max(1) as f64;
  let places = if share > 0.0 && share < 0.01 { 4 } else { 2 };
  let (of, what) = if d.every { ("the neighbourhoods", "neighbourhoods") } else { ("the cells in view", "cells") };
  Reading::of(format!("one for {share:.places$} % of {of}"), signal_words(n, s)).against(format!("{} of {} {what}", group(one), group(all)))
}

/// How many wires are in a band of shares.
fn band_reading(d: &ViewData, hist: &[f64; 5], k: usize) -> Reading {
  let all: f64 = hist.iter().sum();
  let (none, few) = if d.every { ("for no neighbourhood", "for up to 1 % of the neighbourhoods") } else { ("for no cell in view", "for up to 1 % of the cells in view") };
  let of = [none, few, "for more than 1 %, up to 10 %", "for more than 10 %, up to 50 %", "for more than half of them"];
  Reading::of(format!("{} wires", hist[k] as u64), format!("carry a one {}", of[k])).against(format!("of the network's {}", all as u64))
}

/// `visrule.share`: the network, each wire lit by the share of the cells in view for which it
/// carries a one.
pub fn share(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<ViewData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  if let Some(why) = &d.why {
    return no_view_network(pen, b, d, why);
  }
  let Some(n) = d.net.clone() else { return };
  let cells = (d.w * d.h) as u64;
  let ns = n.names.len();
  let carried = d.counts.iter().filter(|&&c| c > 0).count();
  let mut hist = [0f64; 5];
  for &c in &d.counts {
    hist[super::net::share_band(c as f64 / cells.max(1) as f64)] += 1.0;
  }
  let most = hist.iter().copied().fold(0.0, f64::max);
  match step {
    0 if b.height() < 120.0 => {
      // the reading at the foot of the row; at its right a bar a band, the top band's at the
      // peak, the bars as wide as the room the reading leaves (twenty points each at the least)
      let h = b.height() - 4.0;
      let rw = pen.read(&carried.to_string(), &format!("of {ns} wires carry a one"), x, y + h, 80.0);
      let mw = (b.width() - rw - 24.0).clamp(100.0, 400.0);
      let bar = ((mw - 4.0 * 4.0) / 5.0).floor().max(16.0);
      pen.meter(&hist, most, b.max.x - mw, y, mw, h, bar, 1.0, false, &|k| band_reading(d, &hist, k));
    }
    0 | 1 => {
      // the picture over the whole body but its foot; the foot's two sayings side by side where
      // they fit, else one under the other
      let l = if d.every { format!("lit by the share of all {} neighbourhoods for which a wire carries a one", group(cells)) } else { format!("lit by the share of the {} cells in view for which a wire carries a one", group(cells)) };
      let r = "bars: the share for each input, left, and each output, right";
      let (lw, rw) = (pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &l), pen.line_width(FaceId::VisCap, FaceId::VisCapNum, r));
      let one_line = lw + 24.0 + rw <= b.width();
      let foot = if one_line { CAP_LINE } else { pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &l, b.width()).len() as f32 * CAP_LINE + CAP_LINE };
      // (the picture no taller than 1.6 times its width, the rest shared above and below it)
      let room = b.height() - 8.0 - foot;
      let ph = room.min(1.6 * b.width());
      let py = y + ((room - ph) / 2.0).floor();
      share_picture(pen, d, got, 0, egui::vec2(b.width(), ph), x, py);
      let ly = py + ph + 8.0;
      if one_line {
        pen.cap(&l, x, ly, Ink::ink2());
        pen.cap(r, b.max.x - rw, ly, Ink::ink3());
      } else {
        let h = pen.note(&l, x, ly, b.width());
        pen.cap(r, x, ly + h, Ink::ink3());
      }
    }
    2 => {
      let lit = share_lit(d);
      let keys = super::rule::lit_keys(&lit);
      let kw = pen.keys_width(&keys);
      let t = if d.every {
        format!("{carried} of {ns} wires carry a one for a neighbourhood · lit by the share of all {} neighbourhoods; bars: the share for each input and output", group(cells))
      } else {
        format!("{carried} of {ns} wires carry a one for a cell in view · lit by the share of the {} cells in view; bars: the share for each input and output", group(cells))
      };
      let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &t, (b.width() - kw - 24.0).max(200.0));
      let foot = lines.len() as f32 * CAP_LINE;
      let ph = b.height() - 10.0 - foot;
      share_picture(pen, d, got, 1, egui::vec2(b.width(), ph), x, y);
      let ly = y + ph + 10.0;
      for (k, l) in lines.iter().enumerate() {
        pen.cap(l, x, ly + k as f32 * CAP_LINE, Ink::ink2());
      }
      pen.keys(&keys, b.max.x - kw, ly);
    }
    _ => share_max(pen, b, d, got, &hist, most),
  }
}

/// Wire share maximized (step 4): the counts and the wires by their share at the left, the network
/// at its largest in the middle, the terms and the gates one least often at the right.
fn share_max(pen: &mut Pen, b: Rect, d: &ViewData, got: &Got, hist: &[f64; 5], most: f64) {
  let Some(n) = d.net.clone() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let cells = (d.w * d.h) as u64;
  let live = d.cells.iter().filter(|&&s| s != 0).count() as u64;
  let share = |c: u64| c as f64 / cells.max(1) as f64;
  let on = d.counts.iter().filter(|&&c| c > 0).count();
  let half = d.counts.iter().filter(|&&c| share(c) > 0.5).count();
  let mean: f64 = d.counts.iter().map(|&c| share(c)).sum::<f64>() / d.counts.len().max(1) as f64;
  // the left
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h(if d.every { "Every neighbourhood" } else { "In view" }, x, ly, lw) + 5.0;
  let of = if d.every {
    [("states of a cell", n.states.to_string()), ("cells of a neighbourhood", (n.nbhd.len() + 1).to_string()), ("neighbourhoods", group(cells))]
  } else {
    [("generation fetched", group(got.generation)), ("cells", group(cells)), ("live cells", group(live))]
  };
  for (nm, v) in of {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("The wires", x, ly, lw) + 5.0;
  let rows: [(&str, String); 5] = [
    ("wires", n.names.len().to_string()),
    (if d.every { "carry a one for some of them" } else { "carry a one for a cell" }, on.to_string()),
    (if d.every { "never one" } else { "never one here" }, (d.counts.len() - on).to_string()),
    ("one for more than half", half.to_string()),
    ("mean share", format!("{:.2} %", 100.0 * mean)),
  ];
  for (k, (nm, v)) in rows.iter().enumerate() {
    ly += pen.kv(nm, v, None, x, ly, lw) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
  }
  ly += 18.0;
  ly += pen.h("Wires by their share", x, ly, lw) + 8.0;
  pen.meter(hist, most, x, ly, 240.0, 90.0, 48.0, 0.5, false, &|k| band_reading(d, hist, k));
  ly += 90.0 + 8.0;
  let lit = share_lit(d);
  pen.cap(&lit.join(" · "), x, ly, Ink::ink3());
  pen.cap(&hist.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" · "), x, ly + CAP_LINE + 8.0, Ink::ink2());
  // the middle: its caption, the network laid out for the room it has (the drawing's 1,780 ×
  // 1,040 at most), the bands' keys at the left and the kinds at the right, the kinds under them
  // where both do not fit
  pen.part(super::Part::Middle);
  let cap = if d.every {
    "a wire is lit by the share of all the neighbourhoods for which it carries a one · bars: that share for each input, left, and each output, right"
  } else {
    "a wire is lit by the share of the cells in view for which it carries a one · bars: that share for each input, left, and each output, right"
  };
  let p = super::net::LAYOUTS[2];
  let keys = super::rule::lit_keys(&lit);
  let (bw, kw) = (pen.keys_width(&keys), super::rule::kind_keys_width(pen, &n));
  let caps = |w: f32| pen.wrap(FaceId::VisCap, FaceId::VisCapNum, cap, w).len().max(1) as f32;
  let under = |w: f32| 18.0 + if bw + 24.0 + kw <= w { CAP_LINE } else { 2.0 * CAP_LINE + 6.0 };
  let fit = |w: f32| ((parts.mid.width() / p.w).min((parts.mid.height() - caps(w) * CAP_LINE - 18.0 - under(w)) / p.h)).min(1.0);
  // (the caption's lines and the keys' rows as they would be at the width the room allows)
  let scale = fit((p.w * fit(parts.mid.width())).floor());
  let mw = parts.mid.width().floor();
  let ph = (parts.mid.height() - caps(mw) * CAP_LINE - 18.0 - under(mw)).floor().max(p.h * scale);
  let mx = parts.centre(mw);
  let mut cy = y;
  for l in pen.wrap(FaceId::VisCap, FaceId::VisCapNum, cap, mw) {
    pen.cap(&l, mx, cy, Ink::ink2());
    cy += CAP_LINE;
  }
  let py = cy + 18.0;
  share_picture(pen, d, got, 2, egui::vec2(mw, ph), mx, py);
  let ky = py + ph + 18.0;
  pen.keys(&keys, mx, ky);
  let kinds_y = if bw + 24.0 + kw <= mw { ky } else { ky + CAP_LINE + 6.0 };
  super::rule::kind_keys(pen, &n, mx + mw, kinds_y);
  // the right: the terms, and the gates one least often
  pen.part(super::Part::Right);
  let own = [super::rule::network_term(n.nbhd.len()), super::rule::own(super::rule::GATE), super::rule::own(share_term(d)), super::rule::level_term(n.depth())];
  let th = pen.terms(&super::rule::terms_of(&own), rx, y, rw);
  let ty = y + th + 18.0;
  let hy = ty + pen.h("The gates that are one least often, and are one at all", rx, ty, rw) + 8.0;
  let mut idx: Vec<usize> = (n.n_in..d.counts.len()).filter(|&i| d.counts[i] > 0).collect();
  idx.sort_by_key(|&i| d.counts[i]);
  let nm = |s: usize| n.names.get(s).cloned().unwrap_or_default();
  let rows: Vec<Vec<Td>> = idx
    .iter()
    .take(18)
    .map(|&i| {
      let (op, a, bb) = n.gates[i - n.n_in];
      let made = if op == 0 { format!("not {}", nm(a)) } else { format!("{} {} {}", ["not", "and", "or", "xor"][op as usize & 3], nm(a), nm(bb)) };
      vec![Td::new(nm(i)), Td::dim(made), Td::num(group(d.counts[i])), Td::num(format!("{:.3} %", 100.0 * share(d.counts[i])))]
    })
    .collect();
  pen.table(&["wire", "made by", if d.every { "neighbourhoods" } else { "cells" }, "share"], &rows, &[], (rx, hy, rw), &|r| Some(Thing::Gate(idx[r])), &|r| share_reading(d, &n, idx[r]));
}
