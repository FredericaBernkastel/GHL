//! The rule as a circuit, as visuals (ui/spec.html, Visuals: the rule as a circuit), drawn as their
//! drawings draw them (`ui/tools/vis/rule.js`).

use egui::{Color32, Rect};

use super::{rgba, Pen, CAP_LINE};
use crate::{app::visuals::Got, compose::chrome::FaceId, compose::theme::Ink, vis::WordData};

/// The grid between cells enlarged (`GRID` of rule.js).
pub const GRID: Color32 = Color32::from_rgb(0x1B, 0x35, 0x50);

/// The light of a cell as `wordCells` gives it: 0.5 lit, 1 the peak, 0 none.
const LIT: f32 = 0.5;
const PEAK: f32 = 1.0;

/// Cells as Golly draws them enlarged (`V.iconCells`): every state its icon of `size` pixels, a
/// line of one pixel of the grid between, on black; `rows × 32` states from `cells`. `light(i)`:
/// how cell `i` is lit, and whether it changed since the generation before. Returns its size.
pub fn icon_cells(pen: &mut Pen, x: f32, y: f32, size: u32, rows: usize, cells: &[u8], light: &dyn Fn(usize) -> (f32, bool), since: f64) -> (f32, f32) {
  let p = size as f32 + 1.0;
  let (w, h) = (32.0 * p + 1.0, rows as f32 * p + 1.0);
  pen.fill(x, y, w, h, rgba(Color32::BLACK), 1.0);
  let grid = rgba(GRID);
  for k in 0..=32 {
    pen.fill(x + k as f32 * p, y, 1.0, h, grid, 1.0);
  }
  for r in 0..=rows {
    pen.fill(x, y + r as f32 * p, w, 1.0, grid, 1.0);
  }
  for r in 0..rows {
    for c in 0..32 {
      let i = r * 32 + c;
      let s = cells[i];
      if s != 0 {
        let (l, changed) = light(i);
        let f = pen.light.factor(l, changed, since);
        pen.icon(size, s, x + c as f32 * p + 1.0, y + r as f32 * p + 1.0, f, 1.0);
      }
    }
  }
  (w, h)
}

/// A line of one pixel round a cell of [`icon_cells`] (`frame`).
fn cell_frame(pen: &mut Pen, x: f32, y: f32, size: u32, r: usize, c: usize, color: Color32) {
  let p = size as f32 + 1.0;
  pen.frame(x + c as f32 * p, y + r as f32 * p, p + 1.0, p + 1.0, rgba(color), 1.0);
}

/// The word's cells now and one generation on (`wordCells`): a cell that changed since the
/// generation before flashes at the peak; in the next generation a cell that changes is framed in
/// the warm colour and glows at the peak; with rows around it, the word's own row is lit. Returns
/// the size of one of the two.
fn word_cells(pen: &mut Pen, d: &WordData, before: Option<&WordData>, size: u32, at_now: (f32, f32), at_next: Option<(f32, f32)>, since: f64) -> (f32, f32) {
  let rows = d.rows();
  let lit_row = |i: usize| if d.up > 0 && i / 32 == d.up { LIT } else { 0.0 };
  let was = |v: &[u8], b: Option<&[u8]>, i: usize| b.is_some_and(|b| b.len() == v.len() && b[i] != v[i] && v[i] != 0);
  let b_now = before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.up == d.up).map(|b| b.now.as_slice());
  let size_now = icon_cells(pen, at_now.0, at_now.1, size, rows, &d.now, &|i| (lit_row(i), was(&d.now, b_now, i)), since);
  if let (Some(at), false) = (at_next, d.next.is_empty()) {
    let b_next = before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.up == d.up).map(|b| b.next.as_slice());
    icon_cells(pen, at.0, at.1, size, rows, &d.next, &|i| (if d.now[i] != d.next[i] { PEAK } else { lit_row(i) }, was(&d.next, b_next, i)), since);
    for i in 0..32 * rows {
      if d.now[i] != d.next[i] {
        cell_frame(pen, at.0, at.1, size, i / 32, i % 32, Ink::hot());
      }
    }
  }
  size_now
}

/// The rows' names at the left of the cells (`rowNames`): `y` and the row's number, right-aligned
/// in 38 points, each on a line of the cells' pitch; at a pitch under 12 only the word's row.
fn row_names(pen: &mut Pen, d: &WordData, x: f32, y: f32, pitch: f32) {
  for k in 0..d.rows() {
    if pitch < 12.0 && k != d.up {
      continue;
    }
    let t = format!("y {}", d.y - d.up as i64 + k as i64);
    let w = pen.width(FaceId::VisCapNum, &t, 0.0);
    let c = if k == d.up { Ink::ink2() } else { Ink::ink3() };
    pen.num(FaceId::VisCapNum, &t, x + 38.0 - w, y + k as f32 * pitch, pitch, rgba(c), 1.0);
  }
}

/// The states present among the cells shown, now or one generation on.
fn present(d: &WordData) -> [bool; 256] {
  let mut on = [false; 256];
  for &s in d.now.iter().chain(d.next.iter()) {
    on[s as usize] = true;
  }
  on
}

/// The legend of states (`legend`): every state the rule has but the empty one, each in its place
/// on a grid of `cols` columns `w` points apart and 4 apart in rows, its icon of 15 on black with a
/// line of the grid round it and its number, at full strength where it is among the cells shown
/// and at .28 where not; at most `rows` rows, the last place saying how many more there are where
/// the rule has more states than that. Returns its height.
#[allow(clippy::too_many_arguments, reason = "a grid: its place, its columns and rows")]
fn legend(pen: &mut Pen, d: &WordData, states: u32, x: f32, y: f32, cols: usize, w: f32, rows: usize) -> f32 {
  let on = present(d);
  let n = states.saturating_sub(1) as usize;
  let room = cols.max(1) * rows.max(1);
  let shown = if n > room { room - 1 } else { n };
  for k in 0..shown {
    let s = (k + 1) as u8;
    let (cx, cy) = (x + (k % cols) as f32 * w, y + (k / cols) as f32 * 19.0);
    let a = if on[s as usize] { 1.0 } else { 0.28 };
    // the chip (`chip`): 15 square, black, the grid's line round it outside
    let mut grid = rgba(GRID);
    grid[3] *= a;
    pen.frame(cx - 1.0, cy - 1.0, 17.0, 17.0, grid, 1.0);
    let mut black = rgba(Color32::BLACK);
    black[3] = a;
    pen.fill(cx, cy, 15.0, 15.0, black, 1.0);
    pen.icon(15, s, cx, cy, 1.0, a);
    // its number six on (`.v-key>b`: Share Tech Mono at 10, the ink), on a line of 12 centred
    let mut ink = rgba(Ink::ink());
    ink[3] = a;
    pen.num(FaceId::VisKeyNum, &s.to_string(), cx + 21.0, cy + 1.5, CAP_LINE, ink, 1.0);
  }
  if shown < n {
    let k = shown;
    let (cx, cy) = (x + (k % cols) as f32 * w, y + (k / cols) as f32 * 19.0);
    pen.cap(&format!("{} more", n - shown), cx, cy + 1.5, Ink::ink3());
  }
  let rows = (shown + usize::from(shown < n)).div_ceil(cols.max(1));
  rows as f32 * 15.0 + rows.saturating_sub(1) as f32 * 4.0
}

/// The height of [`legend`] with `rows` rows.
fn legend_h(rows: usize) -> f32 {
  rows as f32 * 15.0 + rows.saturating_sub(1) as f32 * 4.0
}

/// The rule file the icons come from, as the drawings name it.
fn rule_file(got: &Got) -> String {
  got.data.downcast_ref::<WordData>().and_then(|d| d.icons.clone()).unwrap_or_else(|| "the rule".into())
}

/// How Word lays out a step of its body (`visrule.cells`): the cells' side in points, the legend's
/// columns and rows, and the size the parts take before the history fills what is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WordFit {
  pub n: u32,
  /// at the first step, the word now and next side by side rather than one over the other
  pub beside: bool,
  pub cols: usize,
  pub rows: usize,
  pub size: egui::Vec2,
}

/// The rows above and below the word each step of Word draws, as its drawings do (`visrule.cells`).
pub const WORD_ROWS: [usize; 4] = [0, 1, 1, 5];

/// Word's layout of step `step` (0 to 2) in a body of `body` with `up` rows above and below the
/// word, for a rule of `states` states drawn with icons or without, with its next generation
/// (`next`) or not: the drawing's arrangement with its cells as large as the width lets them be (a
/// whole multiple of an icon's size), smaller where the height does not hold them. At the first
/// step in a flat body, the word now and next side by side where that lets the cells be larger.
pub fn word_fit(step: usize, body: egui::Vec2, states: u32, icons: bool, next: bool, up: usize) -> WordFit {
  let over = word_fit_as(step, body, states, icons, next, up, false);
  if step == 0 && next {
    let beside = word_fit_as(step, body, states, icons, next, up, true);
    if beside.n > over.n {
      return beside;
    }
  }
  over
}

/// [`word_fit`], the word now and next side by side (`beside`, the first step only) or not.
#[allow(clippy::too_many_arguments, reason = "the layout's inputs")]
fn word_fit_as(step: usize, body: egui::Vec2, states: u32, icons: bool, next: bool, up: usize, beside: bool) -> WordFit {
  let lab = if step == 0 { 0.0 } else { 46.0 };
  let n_states = states.saturating_sub(1).max(1) as usize;
  let blocks = if next { 2.0 } else { 1.0 };
  let block_h = |n: u32| (2 * up + 1) as f32 * (n + 1) as f32 + 1.0;
  let cells_w = |n: u32| 32.0 * (n + 1) as f32 + 1.0;
  let legend_w = |cols: usize| cols as f32 * 36.0 - 4.0;
  let width_n = match step {
    0 if beside => ((body.x - 24.0) / 2.0 - 1.0) / 32.0 - 1.0,
    0 => (body.x - 1.0) / 32.0 - 1.0,
    1 => (body.x - lab - 1.0) / 32.0 - 1.0,
    _ => (body.x - lab - 20.0 - legend_w(4) - 1.0) / 32.0 - 1.0,
  };
  let fit = |n: u32| -> WordFit {
    let b = block_h(n);
    match step {
      0 if beside => WordFit { n, beside, cols: 0, rows: 0, size: egui::vec2(2.0 * cells_w(n) + 24.0, b + 6.0 + CAP_LINE) },
      0 => WordFit { n, beside, cols: 0, rows: 0, size: egui::vec2(cells_w(n), blocks * b + (blocks - 1.0) * 4.0 + 6.0 + CAP_LINE) },
      1 => {
        let cols = ((body.x + 4.0) / 34.0).floor().max(1.0) as usize;
        let cells = blocks * (b + 3.0 + CAP_LINE) + (blocks - 1.0) * 10.0;
        let rows_l = n_states.div_ceil(cols).min(3);
        WordFit { n, beside, cols, rows: rows_l, size: egui::vec2(lab + cells_w(n), cells + 10.0 + CAP_LINE + 6.0 + legend_h(rows_l)) }
      }
      _ => {
        let cells = CAP_LINE + 6.0 + blocks * (b + 3.0 + CAP_LINE) + (blocks - 1.0) * 10.0;
        let lx = lab + cells_w(n) + 20.0;
        let cols = (((body.x - lx + 4.0) / 36.0).floor() as usize).max(4);
        let room = body.y - CAP_LINE - 6.0 - 2.0 * CAP_LINE - 8.0;
        let most = ((room + 4.0) / 19.0).floor().max(1.0) as usize;
        let rows_l = n_states.div_ceil(cols).min(most);
        let tall = cells.max(2.0 * CAP_LINE + 8.0 + legend_h(rows_l));
        WordFit { n, beside, cols, rows: rows_l, size: egui::vec2(lx + legend_w(cols), tall + 6.0 + CAP_LINE) }
      }
    }
  };
  let mut n = cell_px(width_n, icons).min(62);
  loop {
    if fit(n).size.y <= body.y + 0.5 {
      return fit(n);
    }
    let smaller = cell_px(n as f32 - 1.0, icons);
    if smaller >= n || n <= 2 {
      return fit(n);
    }
    n = smaller;
  }
}

use super::cell_px;

/// The least height a history is drawn in: a few rows and its caption (the history itself draws
/// nothing under three rows).
const HISTORY_LEAST: f32 = 36.0;

/// The word's cells at the generations fetched before (`WordKept::cells`) under a picture whose 32
/// columns are `pitch` apart from `x` (the cells `inset` in their columns): a row each, newest on
/// top, half a column high (two points at the least), in `h` with its caption under it. A cell is
/// its state's colour on black: full where it changed since the row under it, at half where it
/// stayed, so that what moves stands out of what stands still, and the rows fade a little with
/// their age; rows of four points and more stand a point apart. Nothing where the height holds
/// fewer than three rows.
#[allow(clippy::too_many_arguments, reason = "the history, where it stands, and under what")]
fn history(pen: &mut Pen, got: &Got, x: f32, y: f32, pitch: f32, inset: f32, h: f32, w_cap: f32) {
  let Some(k) = got.derived.as_ref().and_then(|k| k.downcast_ref::<crate::app::visuals::WordKept>()) else { return };
  let rh = (pitch / 2.0).floor().max(2.0);
  let rows = ((h - 6.0 - CAP_LINE) / rh).floor().max(0.0) as usize;
  if rows < 3 {
    return;
  }
  let shown: Vec<&(u64, [u8; 32])> = k.cells.iter().rev().take(rows).collect();
  let w = 32.0 * pitch;
  pen.fill(x, y, w, rows as f32 * rh, [0.0, 0.0, 0.0, 1.0], 1.0);
  let cw = if pitch > 3.0 { pitch - inset.max(1.0) } else { pitch };
  let ch = if rh >= 4.0 { rh - 1.0 } else { rh };
  for (r, (_, row)) in shown.iter().enumerate() {
    let older = shown.get(r + 1).map(|o| &o.1);
    let age = 1.0 - 0.4 * r as f32 / rows as f32;
    for (i, &st) in row.iter().enumerate() {
      if st == 0 {
        continue;
      }
      let c = pen.palette.get(st as usize).copied().unwrap_or([255; 4]);
      let moved = older.is_some_and(|o| o[i] != st);
      let k = age * if moved { 1.0 } else { 0.5 };
      pen.fill(x + i as f32 * pitch + inset, y + r as f32 * rh, cw, ch, [k * c[0] as f32 / 255.0, k * c[1] as f32 / 255.0, k * c[2] as f32 / 255.0, 1.0], 1.0);
    }
  }
  let long = match (shown.first(), shown.last()) {
    (Some(a), Some(b)) if shown.len() > 1 => format!(
      "the word at the generations fetched before, newest on top: generation {} to {} · bright: a cell that changed",
      crate::app::values::group(a.0),
      crate::app::values::group(b.0)
    ),
    _ => "the word at the generations fetched before, newest on top · bright: a cell that changed".to_string(),
  };
  let ty = y + rows as f32 * rh + 6.0;
  let fits = |t: &str, pen: &Pen| pen.wrap(FaceId::VisCap, FaceId::VisCapNum, t, w_cap).len() == 1;
  let t = [long.as_str(), "the word at the generations fetched before, newest on top · bright: changed", "the word before, newest on top"]
    .into_iter()
    .find(|t| fits(t, pen))
    .unwrap_or("before, newest on top");
  pen.cap(t, x, ty, Ink::ink3());
}

/// `visrule.cells`: the word under the cursor with the rows around it, now and one generation on.
pub fn word(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let ch = d.changes();
  if step >= 3 {
    return word_max(pen, b, d, before, since, got);
  }
  // why there is no next generation, wrapped at the top; the rest under it
  let b = match &d.why {
    Some(why) => Rect::from_min_max(egui::pos2(b.min.x, b.min.y + pen.note(why, b.min.x, b.min.y, b.width()) + 6.0), b.max),
    None => b,
  };
  let (x, y) = (b.min.x, b.min.y);
  let f = word_fit(step, b.size(), d.states, pen.has_icons(), !d.next.is_empty(), d.up);
  let (n, rows) = (f.n, d.rows());
  let pitch = (n + 1) as f32;
  let bh = rows as f32 * pitch + 1.0;
  let next = !d.next.is_empty();
  // the room the drawing leaves under its cells goes to the history (what is left of it, when too
  // little for three rows, shared between the parts)
  let left = b.height() - f.size.y;
  let hist = if left >= HISTORY_LEAST + 10.0 { left - 10.0 } else { 0.0 };
  let with_hist = |mut parts: Vec<f32>, at: usize| {
    if hist > 0.0 {
      parts.insert(at, 10.0 + hist);
    }
    parts
  };
  match step {
    0 if f.beside => {
      let parts = with_hist(vec![bh, 6.0 + CAP_LINE], 1);
      let tops = super::spread(&parts, b.height());
      let cx = x + ((b.width() - f.size.x) / 2.0).floor();
      let nx = cx + 32.0 * pitch + 1.0 + 24.0;
      word_cells(pen, d, before, n, (cx, y + tops[0]), Some((nx, y + tops[0])), since);
      if hist > 0.0 {
        history(pen, got, cx, y + tops[1] + 10.0, pitch, 1.0, hist, f.size.x);
      }
      let cy = y + tops[parts.len() - 1] + 6.0;
      pen.cap("the word and the rows beside it", cx, cy, Ink::ink2());
      pen.cap(&format!("one generation on · {ch} of 32 cells change"), nx, cy, Ink::ink2());
    }
    0 => {
      let parts = with_hist(if next { vec![bh, 4.0 + bh, 6.0 + CAP_LINE] } else { vec![bh, 6.0 + CAP_LINE] }, if next { 2 } else { 1 });
      let tops = super::spread(&parts, b.height());
      let cx = x + ((b.width() - f.size.x) / 2.0).floor();
      word_cells(pen, d, before, n, (cx, y + tops[0]), next.then(|| (cx, y + tops[1] + 4.0)), since);
      if hist > 0.0 {
        history(pen, got, cx, y + tops[parts.len() - 2] + 10.0, pitch, 1.0, hist, f.size.x);
      }
      let t = if next { format!("the word and its next generation · {ch} of 32 cells change") } else { "the word and the rows beside it".to_string() };
      pen.cap(&t, cx, y + tops[parts.len() - 1] + 6.0, Ink::ink2());
    }
    1 => {
      // the rows' names, then the cells now, their words, the cells next, theirs, the history; the
      // states under
      let block = bh + 3.0 + CAP_LINE;
      let lh = CAP_LINE + 6.0 + legend_h(f.rows);
      let parts = with_hist(if next { vec![block, 10.0 + block, 10.0 + lh] } else { vec![block, 10.0 + lh] }, if next { 2 } else { 1 });
      let tops = super::spread(&parts, b.height());
      let nx = x + ((b.width() - f.size.x) / 2.0).floor();
      let cx = nx + 46.0;
      row_names(pen, d, nx, y + tops[0], pitch);
      let ny = y + tops[1] + 10.0;
      word_cells(pen, d, before, n, (cx, y + tops[0]), next.then_some((cx, ny)), since);
      pen.cap("the word and the rows beside it", cx, y + tops[0] + bh + 3.0, Ink::ink3());
      if next {
        pen.cap("one generation on · framed: a cell that changes", cx, ny + bh + 3.0, Ink::ink3());
      }
      if hist > 0.0 {
        history(pen, got, cx, y + tops[parts.len() - 2] + 10.0, pitch, 1.0, hist, f.size.x - 46.0);
      }
      let ly = y + tops[parts.len() - 1] + 10.0;
      pen.tag("the states · lit: among these cells", x, ly, Ink::ink3());
      // (the chips spread across the body)
      let w = if f.cols > 1 { ((b.width() - 30.0) / (f.cols - 1) as f32).floor().clamp(34.0, 60.0) } else { 34.0 };
      legend(pen, d, d.states, x, ly + CAP_LINE + 6.0, f.cols, w, f.rows);
    }
    _ => {
      // the columns' x every eight cells over the cells, the block, the history, the legend at the
      // right edge, the count at the foot
      let block = CAP_LINE + 6.0 + bh + 3.0 + CAP_LINE;
      let parts = with_hist(if next { vec![block, 10.0 + bh + 3.0 + CAP_LINE, 6.0 + CAP_LINE] } else { vec![block, 6.0 + CAP_LINE] }, if next { 2 } else { 1 });
      let tops = super::spread(&parts, b.height());
      let cx = x + 46.0;
      for i in [0usize, 8, 16, 24, 31] {
        pen.num(FaceId::VisCapNum, &format!("x {}", d.x0 + i as i64), cx + i as f32 * pitch, y + tops[0], CAP_LINE, rgba(Ink::ink2()), 1.0);
      }
      let by = y + tops[0] + CAP_LINE + 6.0;
      let ny = y + tops[1] + 10.0;
      row_names(pen, d, x, by, pitch);
      word_cells(pen, d, before, n, (cx, by), next.then_some((cx, ny)), since);
      pen.cap("generation now: the word, between the rows above and below", cx, by + bh + 3.0, Ink::ink3());
      if next {
        pen.cap("one generation on · framed: a cell that changes", cx, ny + bh + 3.0, Ink::ink3());
      }
      if hist > 0.0 {
        history(pen, got, cx, y + tops[parts.len() - 2] + 10.0, pitch, 1.0, hist, 32.0 * pitch);
      }
      // the legend's column at the right edge, its tag wrapped in it
      let lw = f.cols as f32 * 36.0 - 4.0;
      let lx = b.max.x - lw;
      let th = pen.tag_in("the states · lit: in these rows", lx, y + tops[0], lw.min(220.0), Ink::ink3());
      legend(pen, d, d.states, lx, y + tops[0] + th + 8.0, f.cols, 36.0, f.rows);
      pen.cap(
        &format!("{ch} of the word's 32 cells change in this generation · a state is drawn as Golly draws it{}", if pen.has_icons() { format!(", with the icons of {}", rule_file(got)) } else { String::new() }),
        x,
        y + tops[parts.len() - 1] + 6.0,
        Ink::ink2(),
      );
    }
  }
}

/// The size of Word maximized's middle with cells `c` apart and `up` rows above and below the word,
/// for a neighbourhood of `nb` cells: the cells now and next, and the table a row a neighbour.
fn word_max_size(c: f32, up: usize, nb: usize) -> egui::Vec2 {
  let col = if c >= 32.0 { 32.0 } else { 24.0 };
  let h = (2 * up + 1) as f32 * c + 1.0;
  let tall = 2.0 * h + (4.0 + CAP_LINE + 4.0 + 10.0 + 4.0) + (4.0 + CAP_LINE + 18.0 + 10.0) + crate::compose::vis::H + 10.0 + (3 + nb) as f32 * (CAP_LINE + 3.0);
  egui::vec2(46.0 + 32.0 * c.max(col), tall)
}

/// Word maximized's cells and rows in a middle of `room`: the cells as large as the width lets them
/// be with five rows above and below, then as many rows as the height holds, at most twelve; `up`,
/// where the rows are given (the data's).
pub fn word_max_fit(room: egui::Vec2, nb: usize, icons: bool, up: Option<usize>) -> (u32, usize) {
  let fits = |n: u32, u: usize| {
    let s = word_max_size(n as f32 + 1.0, u, nb);
    s.x <= room.x + 0.5 && s.y <= room.y + 0.5
  };
  let mut n = cell_px((room.x - 46.0) / 32.0 - 1.0, icons);
  while n > 4 && !fits(n, up.unwrap_or(5)) {
    n = cell_px(n as f32 - 1.0, icons);
  }
  let u = up.unwrap_or_else(|| (5..=12).rev().find(|&u| fits(n, u)).unwrap_or(5));
  (n, u)
}

/// The terms of the rule's visuals, in the drawings' words (`TERMS` of rule.js).
pub const WORD: (&str, &str) = ("Word", "Thirty-two cells of one row, kept as one machine word a bit-plane: the engines step a word at once.");
pub const NEIGHBOURS: (&str, &str) =
  ("Neighbourhood", "The cell and the four cells that touch its sides: north, east, south and west, N, E, S and W in the drawing (von Neumann's).");

/// A bit-plane's term for a rule of `states` states in `planes` planes.
pub fn plane_term(states: u32, planes: usize) -> (&'static str, String) {
  let p = if planes == 1 { "one plane".to_string() } else { format!("{planes} planes") };
  ("Bit-plane", format!("One bit of every cell's state. A rule of {states} states has {p}; plane 0 is the lowest bit."))
}

/// The network's term for a neighbourhood of `nb` cells besides the cell.
pub fn network_term(nb: usize) -> (&'static str, String) {
  ("Gate network", format!("The rule compiled to AND, OR, XOR and NOT of the planes of a cell and its {nb} neighbours. Evaluated on words, one pass computes 32 cells."))
}

/// A level's term for a network whose deepest output is at `depth`.
pub fn level_term(depth: u32) -> (&'static str, String) {
  ("Level", format!("How many gates a signal has passed since the inputs. The deepest output of this network is at level {depth}."))
}

/// A term of the kit's own words, as the owned ones are.
pub fn own(t: (&'static str, &'static str)) -> (&'static str, String) {
  (t.0, t.1.to_string())
}

/// The neighbourhood's term for the rule's own: von Neumann's four, Moore's eight, or the cells it has.
pub fn neighbours_term(nbhd: &[ghl::Pos]) -> (&'static str, String) {
  let names: Vec<String> = nbhd.iter().map(|p| p.name().to_uppercase()).collect();
  let what = match nbhd.len() {
    4 => "the four cells that touch its sides (von Neumann's)".to_string(),
    8 => "the eight cells round it, the corners too (Moore's)".to_string(),
    k => format!("the {k} cells round it the rule reads"),
  };
  ("Neighbourhood", format!("The cell and {what}: {} in the drawing.", names.join(", ")))
}

/// A state's term for the rule's own number of states.
pub fn state_term(states: u32) -> (&'static str, String) {
  ("State", format!("A cell is in one of the rule's {states} states; state 0 is the empty cell. A state is drawn as Golly draws it at this zoom."))
}

/// Terms given as words of their own, as [`Pen::terms`] takes them.
pub fn terms_of<'a>(list: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
  list.iter().map(|(t, d)| (*t, d.as_str())).collect()
}

/// The network's inputs grouped by the cell they come from, in their order: the group's label
/// (`cell`, `N`, `NE`, …) and its inputs.
pub fn input_groups(info: &crate::vis::NetInfo) -> Vec<(String, Vec<usize>)> {
  let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
  for (i, n) in info.names[..info.n_in].iter().enumerate() {
    let p = n.trim_end_matches(|c: char| c.is_ascii_digit());
    let lab = if p == "c" { "cell".to_string() } else { p.to_uppercase() };
    match groups.iter_mut().find(|(l, _)| *l == lab) {
      Some((_, v)) => v.push(i),
      None => groups.push((lab, vec![i])),
    }
  }
  groups
}

/// The bit-planes a cell's state takes: for `states` states, the bits of the largest.
pub fn planes_of(states: u32) -> u32 {
  (32 - states.saturating_sub(1).leading_zeros()).max(1)
}

/// Plane `k` of the word's row `dy` rows from it, moved so that bit i is the bit of the cell `dx`
/// columns from cell i: the bit at the end taken from the word beside it.
fn shifted(d: &WordData, k: u32, dy: i32, dx: i32) -> u32 {
  let c = d.plane(k, dy, 0);
  match dx.signum() {
    1 => (c >> 1) | (d.plane(k, dy, 1) << 31),
    -1 => (c << 1) | (d.plane(k, dy, -1) >> 31),
    _ => c,
  }
}

/// A visual of the network drawn for a rule without one: why there is none, at the top, and the word
/// with the rows beside it as large as the rest of the body lets them be.
fn no_network(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64) {
  let why = d.why.clone().unwrap_or_else(|| "the rule is computed without a gate network".into());
  word_with_reason(pen, b, d, before, since, &why);
}

/// Why a visual has nothing of its own to draw for the rule, at the top, and the word with the rows
/// beside it as large as the rest of the body lets them be.
pub fn word_with_reason(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64, why: &str) {
  let rows = d.rows() as f32;
  let head = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, why, b.width()).len() as f32 * CAP_LINE + 10.0;
  // (the caption under the cells where the height holds it beside cells of three points, the
  // longest of its sayings that fits the width; else the cells alone)
  let cap = ["the word and the rows beside it, as they are now", "the word, as it is now"].into_iter().find(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= b.width());
  let cap = cap.filter(|_| b.height() - head - 6.0 - CAP_LINE >= rows * 4.0 + 1.0);
  let foot = if cap.is_some() { 6.0 + CAP_LINE } else { 0.0 };
  let room = egui::vec2(b.width(), b.height() - head - foot);
  let n = cell_px(((room.x - 1.0) / 32.0 - 1.0).min((room.y - 1.0) / rows - 1.0).min(31.0), pen.has_icons()).max(2);
  let (w, h) = (32.0 * (n + 1) as f32 + 1.0, rows * (n + 1) as f32 + 1.0);
  let tops = super::spread(&[head, h, foot], b.height());
  pen.note(why, b.min.x, b.min.y + tops[0], b.width());
  let cx = b.min.x + ((b.width() - w) / 2.0).floor();
  word_cells(pen, d, before, n, (cx, b.min.y + tops[1]), None, since);
  if let Some(t) = cap {
    let tw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
    let tx = if cx + tw <= b.max.x { cx } else { b.min.x };
    pen.cap(t, tx, b.min.y + tops[2] + 6.0, Ink::ink3());
  }
}

/// The full name of a cell of the neighbourhood, as the words say it.
pub fn pos_name(p: ghl::Pos) -> &'static str {
  pos_word(p)
}

/// The full name of a cell of the neighbourhood.
fn pos_word(p: ghl::Pos) -> &'static str {
  match p {
    ghl::Pos::C => "state",
    ghl::Pos::N => "north",
    ghl::Pos::NE => "north-east",
    ghl::Pos::E => "east",
    ghl::Pos::SE => "south-east",
    ghl::Pos::S => "south",
    ghl::Pos::SW => "south-west",
    ghl::Pos::W => "west",
    ghl::Pos::NW => "north-west",
  }
}

/// The state of the neighbour `p` of the word's cell `i`, from the rows round the word.
fn neighbour(d: &WordData, i: usize, p: ghl::Pos) -> u8 {
  let (dx, dy) = p.offset();
  d.around.get(((1 + dy) as usize) * 96 + (32 + i as i32 + dx) as usize).copied().unwrap_or(0)
}
pub const GENERATION: (&str, &str) = ("Generation", "One application of the rule to every cell at once.");

/// Word maximized (step 4): the numbers at the left, the word at 31 pixels with five rows above and
/// below in the middle and what the rule reads of every cell under it, the terms at the right
/// (`V.wide`: 300 and 340 wide, 36 apart).
fn word_max(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64, got: &Got) {
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let up = d.up;
  let o = up * 32;
  let has_next = !d.next.is_empty();
  // the left: the word, the rows beside it, the states
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  let live = d.word().iter().filter(|&&s| s != 0).count();
  let mut st = [false; 256];
  for &s in d.word() {
    if s != 0 {
      st[s as usize] = true;
    }
  }
  let ch = d.changes();
  let changed = |r: usize| if has_next { (0..32).filter(|&i| d.now[r * 32 + i] != d.next[r * 32 + i]).count() } else { 0 };
  let rows: [(&str, String); 6] = [
    ("generation", crate::app::values::group(got.generation)),
    ("cells", format!("x {}–{}, y {}", d.x0, d.x0 + 31, d.y)),
    ("live cells", format!("{live} of 32")),
    ("distinct states", st.iter().filter(|&&b| b).count().to_string()),
    ("cells that change", ch.to_string()),
    ("cells that stay", (32 - ch).to_string()),
  ];
  for (k, (n, v)) in rows.iter().enumerate() {
    ly += pen.kv(n, v, None, x, ly, lw) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
  }
  ly += 10.0 + 5.0;
  ly += pen.h("The rows beside it", x, ly, lw) + 5.0;
  ly += pen.kv("changes in the row above", &changed(up - 1).to_string(), None, x, ly, lw) + 5.0;
  ly += pen.kv("changes in the row below", &changed(up + 1).to_string(), None, x, ly, lw);
  ly += 18.0;
  ly += pen.h(&format!("The {} states", d.states), x, ly, lw) + 8.0;
  // every state but the empty one, its chip and its number, wrapping in the column; where the rule
  // has more than the column holds, the states present and how many are left out
  let on = present(d);
  let (mut kx, mut ky) = (x, ly);
  let room_rows = ((b.max.y - ly - CAP_LINE - 8.0) / 21.0).floor().max(1.0) as usize;
  let all: Vec<u8> = (1..d.states.min(256) as usize).map(|s| s as u8).collect();
  let per_row = ((lw + 10.0) / (15.0 + 6.0 + 18.0 + 10.0)).floor().max(1.0) as usize;
  let list: Vec<u8> = if all.len() > room_rows * per_row { all.iter().copied().filter(|&s| on[s as usize]).take(room_rows * per_row - 1).collect() } else { all.clone() };
  for &s in &list {
    let t = s.to_string();
    let w = 15.0 + 6.0 + pen.width(FaceId::VisKeyNum, &t, 0.0);
    if kx > x && kx + w > x + lw {
      kx = x;
      ky += 15.0 + 6.0;
    }
    let a = if on[s as usize] { 1.0 } else { 0.28 };
    let mut grid = rgba(GRID);
    grid[3] *= a;
    pen.frame(kx - 1.0, ky - 1.0, 17.0, 17.0, grid, 1.0);
    let mut black = rgba(Color32::BLACK);
    black[3] = a;
    pen.fill(kx, ky, 15.0, 15.0, black, 1.0);
    pen.icon(15, s, kx, ky, 1.0, a);
    let mut ink = rgba(Ink::ink());
    ink[3] = a;
    pen.num(FaceId::VisKeyNum, &t, kx + 21.0, ky + 1.5, CAP_LINE, ink, 1.0);
    kx += w + 10.0;
  }
  if list.len() < all.len() {
    pen.cap(&format!("{} more", all.len() - list.len()), kx, ky + 1.5, Ink::ink3());
  }
  pen.cap("lit: present in the rows shown", x, ky + 15.0 + 8.0, Ink::ink3());
  // the middle: the rows' names, the cells now and one generation on, at the largest of Golly's
  // icons that fits (31, 15 or 7 pixels, a pixel apart); the table under them a column a cell,
  // 32 apart with the largest and 24 with the others
  pen.part(super::Part::Middle);
  let (n, _) = word_max_fit(parts.mid.size(), d.nbhd.len(), pen.has_icons(), Some(d.up));
  let c = n as f32 + 1.0;
  let col = |c: f32| if c >= 32.0 { 32.0 } else { 24.0 };
  let size = |c: f32| word_max_size(c, d.up, d.nbhd.len());
  let rows = d.rows() as f32;
  let (mw, tp) = (size(c).x, col(c));
  let mx = parts.centre(mw);
  // (the cells in the middle of the table where it is the wider)
  let nx = mx + ((mw - (46.0 + 32.0 * c)) / 2.0).floor();
  let cx = nx + 38.0 + 8.0;
  let h = rows * c + 1.0;
  row_names(pen, d, nx, y, c);
  let ny = y + h + 4.0 + CAP_LINE + 4.0 + 10.0 + 4.0;
  word_cells(pen, d, before, c as u32 - 1, (cx, y), Some((cx, ny)), since);
  pen.cap(&format!("generation now: the word in the middle row, {} rows above and below", d.up), cx, y + h + 4.0, Ink::ink3());
  pen.cap("one generation on · framed: a cell that changes", cx, ny + h + 4.0, Ink::ink3());
  // the word, cell by cell: what the rule reads and what it gives
  let sy = ny + h + 4.0 + CAP_LINE + 18.0 + 10.0;
  pen.h("The word, cell by cell: what the rule reads and what it gives", mx, sy, mw);
  let gy = sy + crate::compose::vis::H + 10.0;
  let gx = mx + 8.0;
  // a row a cell of the neighbourhood: the cell's x, its state, each neighbour's, its next
  let mut names: Vec<&str> = vec!["x", "state"];
  names.extend(d.nbhd.iter().map(|p| pos_word(*p)));
  names.push("next");
  let last = names.len() - 1;
  for (k, n) in names.iter().enumerate() {
    let top = gy + k as f32 * (CAP_LINE + 3.0);
    let w = pen.width(FaceId::VisCap, n, 0.0);
    pen.cap(n, gx + 38.0 - 8.0 - w, top, Ink::ink3());
    for i in 0..32usize {
      let v = match k {
        0 => {
          if i % 4 == 0 || i == 31 {
            (d.x0 + i as i64).to_string()
          } else {
            "·".to_string()
          }
        }
        1 => d.now[o + i].to_string(),
        k if k == last => {
          if has_next {
            d.next[o + i].to_string()
          } else {
            "–".to_string()
          }
        }
        k => neighbour(d, i, d.nbhd[k - 2]).to_string(),
      };
      let warm = k == last && has_next && d.next[o + i] != d.now[o + i];
      let c = if warm {
        Ink::hot()
      } else if k == 1 {
        Ink::ink()
      } else {
        Ink::ink2()
      };
      let w = pen.width(FaceId::VisCapNum, &v, 0.0);
      let cell_x = gx + 38.0 + i as f32 * tp;
      pen.num(FaceId::VisCapNum, &v, cell_x + (tp - w) / 2.0, top, CAP_LINE, rgba(c), 1.0);
    }
  }
  // the history under the table, at the cells' columns, where the middle leaves the height
  let end = gy + names.len() as f32 * (CAP_LINE + 3.0);
  let room = parts.mid.max.y - end - 20.0;
  if room >= HISTORY_LEAST {
    history(pen, got, cx, end + 20.0, c, 1.0, room, 32.0 * c);
  }
  // the right: the terms
  pen.part(super::Part::Right);
  let own = [(WORD.0, WORD.1.to_string()), neighbours_term(&d.nbhd), (GENERATION.0, GENERATION.1.to_string()), state_term(d.states)];
  pen.terms(&terms_of(&own), rx, y, rw);
}

/// The ink of a bit that is one, and of one that is not (`blocks`, `bitsCanvas`).
fn off_bit() -> [f32; 4] {
  [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.16]
}

/// The order the rows of signals stand in (`order`): every signal as the engine evaluates them,
/// the inputs first, then the outputs again at the end.
fn order(n: &crate::vis::NetInfo) -> Vec<usize> {
  (0..n.names.len()).chain(n.out.iter().copied().filter(|&o| o != usize::MAX)).collect()
}

/// The word's trace before, where it was of the same word.
fn trace_before<'a>(d: &WordData, before: Option<&'a WordData>) -> Option<&'a [u32]> {
  before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.trace.len() == d.trace.len()).map(|b| b.trace.as_slice())
}

/// How the signals stand as blocks in a room: a square's pitch, the blocks, the rows a block, the
/// gap between blocks, and how many signals are shown (the rest said under the last block).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Blocks {
  /// a row's pitch, and a cell's across (wider where the room is)
  q: f32,
  qx: f32,
  nb: usize,
  per: usize,
  gap: f32,
  shown: usize,
}

/// The blocks that fill `room` with `rows` rows of 32 squares, `labels` under them: the largest
/// squares (a pitch of 2 to 10 points) for which the rows fit in blocks side by side, the fewest
/// blocks at that pitch, so that they are as tall as the room, and the blocks spread across it.
/// Where even the smallest squares do not hold every row, as many as fit, full.
fn blocks_fit(rows: usize, room: egui::Vec2, labels: bool) -> Blocks {
  let under = if labels { 30.0 } else { 0.0 };
  let gap_of = |q: f32| if q >= 4.0 { 44.0 } else { 26.0 };
  let h = (room.y - under).max(1.0);
  for q in (2..=20).rev().map(|q| q as f32) {
    let per_max = (h / q).floor() as usize;
    if per_max == 0 {
      continue;
    }
    let nb = rows.div_ceil(per_max).max(1);
    let w = nb as f32 * 32.0 * q + (nb - 1) as f32 * gap_of(q);
    if w <= room.x + 0.5 {
      return across(q, nb, rows.div_ceil(nb), rows, room.x, gap_of(q));
    }
  }
  // too many: the smallest squares, as many blocks as the width holds, each full
  let q = 2.0;
  let nb = (((room.x + gap_of(q)) / (32.0 * q + gap_of(q))).floor() as usize).max(1);
  let per = ((h / q).floor() as usize).max(1);
  across(q, nb, per, (nb * per).min(rows), room.x, gap_of(q))
}

/// Blocks of rows `q` apart laid across a width: each cell as wide as the width lets it be with the
/// least gap between blocks (at most three times a row's pitch, and twelve points), the rest
/// between the blocks.
fn across(q: f32, nb: usize, per: usize, shown: usize, w: f32, least: f32) -> Blocks {
  let qx = ((w - (nb - 1) as f32 * least) / (nb as f32 * 32.0)).floor().clamp(q, (3.0 * q).min(12.0).max(q));
  let gap = if nb > 1 { ((w - nb as f32 * 32.0 * qx) / (nb - 1) as f32).floor() } else { 0.0 };
  Blocks { q, qx, nb, per, gap, shown }
}

/// The signals as blocks (`blocks`), laid out as `l` says: a row a signal and a square of `q` a
/// cell; under a block its cells' first and last and the gates in it. Light: the outputs' ones lit;
/// a square that turned on in this generation white and flashing at the peak; a spark on each bit
/// the network sets. Returns the stage's size.
#[allow(clippy::too_many_arguments, reason = "the blocks: where, laid out how, to which edge")]
fn signal_blocks(pen: &mut Pen, d: &WordData, before: Option<&WordData>, since: f64, x: f32, y: f32, l: Blocks, labels: bool, edge: f32) -> (f32, f32) {
  let Some(n) = d.net.as_deref() else { return (0.0, 0.0) };
  let ord = order(n);
  let Blocks { q, qx, nb, per, gap, shown } = l;
  // (where not every row is shown, the outputs are: the last rows, after the first that fit)
  let rows: Vec<usize> = if shown < ord.len() {
    let outs = n.out.len().min(shown);
    (0..shown - outs).chain(ord.len() - outs..ord.len()).collect()
  } else {
    (0..ord.len()).collect()
  };
  let w = 32.0 * qx;
  let sq = if q > 2.0 { q - 1.0 } else { q };
  let sqx = if qx > 2.0 { qx - 1.0 } else { qx };
  let s0 = trace_before(d, before);
  let (on, warm, cool) = (rgba(Ink::ink()), rgba(Ink::hot()), [69.0 / 255.0, 186.0 / 255.0, 203.0 / 255.0, 0.9]);
  let gates = n.gates.len();
  let mut sparks = Vec::new();
  for (k, &r) in rows.iter().enumerate() {
    let s = ord[r];
    let b = k / per;
    let (bx, by) = (x + b as f32 * (w + gap), y + (k % per) as f32 * q);
    let v = d.trace[s];
    let out = r >= ord.len() - n.out.len();
    let nw = s0.map_or(0, |t| v & !t[s]);
    for i in 0..32 {
      let one = v >> i & 1 == 1;
      let fresh = nw >> i & 1 == 1;
      let c = if one {
        if out {
          warm
        } else if fresh {
          [1.0, 1.0, 1.0, 1.0]
        } else {
          on
        }
      } else {
        off_bit()
      };
      let f = pen.light.factor(if out && one { LIT } else { 0.0 }, fresh, since);
      pen.fill(bx + i as f32 * qx, by, sqx, sq, c, f);
    }
    if q > 2.0 && s < n.n_in && r < n.n_in {
      pen.fill(bx - 4.0, by, 2.0, q - 1.0, cool, 1.0);
    }
    if out {
      // a spark on each bit the network sets: one in the output where the cell's own plane is zero
      let k = r - (ord.len() - n.out.len());
      let flips = v & !d.trace.get(k).copied().unwrap_or(0);
      for i in 0..32 {
        if flips >> i & 1 == 1 {
          sparks.push((bx + i as f32 * qx + sqx / 2.0, by + sq / 2.0));
        }
      }
    }
  }
  for (sx, sy) in sparks {
    pen.spark(sx, sy);
  }
  let ch = per as f32 * q;
  if labels {
    let ni = n.n_in;
    for b in 0..nb {
      let bx = x + b as f32 * (w + gap);
      let Some(&a) = rows.get(b * per) else { continue };
      let z = rows[((b + 1) * per).min(rows.len()) - 1];
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, "cell 0", bx, y + ch + 12.0, false, Ink::ink2());
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, "31", bx + w, y + ch + 12.0, true, Ink::ink2());
      let gate = |r: usize| r + 1 - ni;
      // (the long words where they fit before the next block, or the panel's edge: `edge`)
      let room = if b + 1 < nb { w + gap } else { edge - bx };
      let long = |pen: &Pen, t: &str| pen.width(FaceId::VisCap, &t.to_uppercase(), 0.0) * 1.06 <= room;
      let t = if q < 4.0 {
        if a < ni {
          format!("in · 1–{}", gate(z.max(ni)))
        } else if z >= ord.len() - n.out.len() {
          format!("{}–{gates} · out", gate(a))
        } else {
          format!("{}–{}", gate(a), gate(z))
        }
      } else if a < ni {
        let t = format!("inputs, then gates 1–{}", gate(z.max(ni)));
        if long(pen, &t) { t } else { format!("in · 1–{}", gate(z.max(ni))) }
      } else if z >= ord.len() - n.out.len() {
        let t = format!("gates {}–{gates}, then the outputs", gate(a));
        if long(pen, &t) { t } else { format!("{}–{gates} · out", gate(a)) }
      } else {
        format!("gates {}–{}", gate(a), gate(z))
      };
      let base = y + ch + 26.0;
      let top = base - pen.baseline(FaceId::VisCap, 0.0, CAP_LINE);
      pen.tag(&t, bx, top, Ink::ink3());
    }
  }
  (nb as f32 * w + (nb - 1) as f32 * gap, ch + if labels { 30.0 } else { 0.0 })
}

/// `visrule.rows`: every signal of the network for the word's 32 cells, a row a signal.
pub fn gate_rows(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let (x, y) = (b.min.x, b.min.y);
  let Some(n) = d.net.as_deref() else { return no_network(pen, b, d, before, since) };
  let total: u32 = d.trace.iter().map(|v| v.count_ones()).sum();
  // (the first step draws the blocks too where its panel is tall enough for them)
  let step = if step == 0 && b.height() >= 150.0 { 1 } else { step };
  let signals = n.names.len();
  let rows = order(n).len();
  let left_out = |l: &Blocks| if l.shown < rows { format!(" · {} more rows: a larger panel shows them", rows - l.shown) } else { String::new() };
  match step {
    0 => {
      // the reading: how many signals give a one; a bar a cell of how many of its signals are
      // one, the bars of the cells that change in this generation sparks; the bars as wide as the
      // room the reading leaves (three points a bar at the least, twelve at the most)
      let lit = d.trace.iter().filter(|&&v| v != 0).count();
      let h = b.height() - 4.0;
      let rw = pen.read(&lit.to_string(), &format!("of {signals} signals give a one"), x, b.min.y + h, 78.0);
      let pitch = ((b.width() - rw - 24.0) / 32.0).floor().clamp(3.0, 40.0);
      let mx = b.max.x - 32.0 * pitch;
      let o = d.up * 32;
      for i in 0..32usize {
        let k: u32 = d.trace.iter().map(|v| v >> i & 1).sum();
        let hh = ((k as f32 / signals as f32 * h).round()).max(1.0);
        let changes = !d.next.is_empty() && d.now[o + i] != d.next[o + i];
        let (c, l) = if changes {
          (rgba(Ink::glow()), pen.light.peak)
        } else if i == 31 {
          (rgba(Ink::glow()), 1.0)
        } else {
          let mut c = rgba(Ink::holo2());
          c[3] = 0.8;
          (c, 1.0)
        };
        pen.fill(mx + i as f32 * pitch, b.min.y + h - hh, pitch - 1.0, hh, c, l);
      }
    }
    1 => {
      let keys = [(Ink::ink(), "one for that cell", super::Swatch::Square), (Ink::hot(), "the outputs: the cell, next", super::Swatch::Square)];
      let keys_h = if pen.keys_width(&keys) <= b.width() { 8.0 + CAP_LINE } else { 0.0 };
      let says = |l: &Blocks| {
        format!(
          "{} of {} squares lit · a row a signal · under a block: the gates in it{}",
          crate::app::values::group(total as u64),
          crate::app::values::group((signals * 32) as u64),
          left_out(l)
        )
      };
      // (the caption wrapped: its lines as the blocks' first guess leaves them)
      let first = blocks_fit(rows, egui::vec2(b.width(), b.height() - (CAP_LINE + 8.0) - keys_h), true);
      let head = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &says(&first), b.width()).len() as f32 * CAP_LINE + 8.0;
      let l = blocks_fit(rows, egui::vec2(b.width(), b.height() - head - keys_h), true);
      pen.note(&says(&l), x, y, b.width());
      signal_blocks(pen, d, before, since, x, y + head, l, true, b.max.x);
      if keys_h > 0.0 {
        pen.keys(&keys, x, b.max.y - CAP_LINE);
      }
    }
    3 => gate_rows_max(pen, b, d, before, since, got),
    _ => {
      let keys = [
        (Ink::ink(), "one for that cell", super::Swatch::Square),
        (Ink::hot(), "the outputs: the cell, next", super::Swatch::Square),
        (Ink::cool(), "an input", super::Swatch::Square),
      ];
      let kw = pen.keys_width(&keys);
      let cap_w = b.width() - kw - 16.0;
      let says = |l: &Blocks| {
        format!(
          "{} of {} squares lit · the word at x {} to {}, y {}{}",
          crate::app::values::group(total as u64),
          crate::app::values::group((signals * 32) as u64),
          d.x0,
          d.x0 + 31,
          d.y,
          left_out(l)
        )
      };
      // (the caption wrapped beside the keys: its lines as the blocks' first guess leaves them)
      let first = blocks_fit(rows, egui::vec2(b.width() - 6.0, b.height() - (CAP_LINE + 10.0)), true);
      let head = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &says(&first), cap_w).len() as f32 * CAP_LINE + 10.0;
      let l = blocks_fit(rows, egui::vec2(b.width() - 6.0, b.height() - head), true);
      let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &says(&l), cap_w);
      for (k, t) in lines.iter().enumerate() {
        pen.cap(t, x, y + k as f32 * CAP_LINE, Ink::ink2());
      }
      pen.keys(&keys, b.max.x - kw, y);
      signal_blocks(pen, d, before, since, x + 6.0, y + head, l, true, b.max.x);
    }
  }
}

/// The rule's visuals' terms (`TERMS` of rule.js).
pub const PLANE: (&str, &str) = ("Bit-plane", "One bit of every cell's state. A rule of 32 states has five planes; plane 0 is the lowest bit.");
pub const NETWORK: (&str, &str) =
  ("Gate network", "The rule compiled to AND, OR, XOR and NOT of the planes of a cell and its four neighbours. Evaluated on words, one pass computes 32 cells.");
pub const GATE: (&str, &str) = ("Gate", "One AND, OR, XOR or NOT. Its output is a word: bit i is its value for cell i.");
pub const LEVEL: (&str, &str) = ("Level", "How many gates a signal has passed since the inputs. The deepest output of this network is at level 80.");
const OP: [&str; 4] = ["not", "and", "or", "xor"];

/// Gate rows maximized (step 4): the numbers at the left, every signal as a row in columns (its
/// name, how it is made, its bits for the word's 32 cells, how many are one), the terms at the
/// right (`V.wide`: 260 and 300 wide). The columns are as tall as the room: rows 18 apart with how
/// each signal is made where they fit (the drawing's six columns of 62 at 2,560 × 1,440), closer
/// and without it where they do not; a window too small for any shows the signals that fit and
/// says how many are left out.
fn gate_rows_max(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64, got: &Got) {
  let Some(n) = d.net.as_deref() else { return };
  let parts = pen.wide(b, 260.0, 300.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  // the middle's layout: a row's pitch, whether it says how the signal is made, the bits' pitch
  #[derive(Clone, Copy)]
  struct L {
    rh: f32,
    how: bool,
    q: f32,
  }
  let ns = d.trace.len();
  let room = parts.mid.size();
  let pitch = |l: L| 44.0 + if l.how { 96.0 } else { 0.0 } + 32.0 * l.q + 24.0 + 24.0;
  let per_col = |l: L| ((room.y / l.rh).floor() as usize).max(1);
  let cols = |l: L| ns.div_ceil(per_col(l)).max(1);
  let size = |l: L| egui::vec2(cols(l) as f32 * pitch(l) - 24.0, ns.div_ceil(cols(l)) as f32 * l.rh);
  let options = [
    L { rh: 18.0, how: true, q: 3.0 },
    L { rh: 15.0, how: true, q: 3.0 },
    L { rh: 18.0, how: false, q: 3.0 },
    L { rh: 15.0, how: false, q: 3.0 },
    L { rh: 13.0, how: false, q: 3.0 },
  ];
  let l = super::fitting(&options, room, size);
  // (where even the closest rows are too many: the columns that fit, full)
  let fit_cols = (((room.x + 24.0) / pitch(l)).floor() as usize).max(1);
  let nc = cols(l).min(fit_cols);
  let per = if nc < cols(l) { per_col(l) } else { ns.div_ceil(nc) };
  // (the last row of the last column says how many are left out)
  let shown = if nc * per < ns { nc * per - 1 } else { ns };
  let (cw, rh, q) = (pitch(l), l.rh, l.q);
  let mx = parts.centre(nc as f32 * cw - 24.0);
  let bx_off = 44.0 + if l.how { 96.0 } else { 0.0 };
  let bit_h = 9.0f32.min(rh - 4.0);
  pen.part(super::Part::Middle);
  let s0 = trace_before(d, before);
  let mut per_cell = [0u32; 32];
  let mut lit = 0;
  let mut squares = 0u32;
  let mut sparks = Vec::new();
  for (i, &v) in d.trace.iter().enumerate() {
    let p = v.count_ones();
    for (k, c) in per_cell.iter_mut().enumerate() {
      *c += v >> k & 1;
    }
    if v != 0 {
      lit += 1;
    }
    squares += p;
    if i >= shown {
      continue;
    }
    let (cx, ry) = (mx + (i / per) as f32 * cw, y + (i % per) as f32 * rh);
    let out = n.output(i);
    // its name (44 wide, the warm colour for an output) and how it is made
    let name_c = if out.is_some() { Ink::hot() } else { Ink::ink() };
    pen.cap(&n.names[i], cx, ry + (rh - CAP_LINE) / 2.0, name_c);
    if l.how {
      let how = if i < n.n_in {
        "input".to_string()
      } else {
        let (op, a, bb) = n.gates[i - n.n_in];
        let nm = |s: usize| n.names.get(s).map_or("0", |t| t.as_str()).to_string();
        if op == 0 {
          format!("{} {}", OP[0], nm(a))
        } else {
          format!("{} {} {}", OP[op as usize], nm(a), nm(bb))
        }
      };
      pen.cap(&how, cx + 44.0, ry + (rh - CAP_LINE) / 2.0, Ink::ink3());
    }
    // its bits: a one in the ink, a fresh one white and flashing, the outputs' ones in the warm
    // colour and lit
    let nw = s0.map_or(0, |t| v & !t[i]);
    let (bx, by) = (cx + bx_off, ry + ((rh - bit_h) / 2.0).floor());
    for k in 0..32 {
      let one = v >> k & 1 == 1;
      let fresh = nw >> k & 1 == 1;
      let c = if one {
        if out.is_some() {
          rgba(Ink::hot())
        } else if fresh {
          [1.0, 1.0, 1.0, 1.0]
        } else {
          rgba(Ink::ink())
        }
      } else {
        off_bit()
      };
      let f = pen.light.factor(if out.is_some() && one { LIT } else { 0.0 }, fresh, since);
      pen.fill(bx + k as f32 * q, by, q - 1.0, bit_h, c, f);
    }
    if let Some(o) = out {
      let flips = v & !d.trace.get(o).copied().unwrap_or(0);
      for k in 0..32 {
        if flips >> k & 1 == 1 {
          sparks.push((bx + k as f32 * q + (q - 1.0) / 2.0, by + bit_h / 2.0));
        }
      }
    }
    // how many of the 32 are one, right-aligned in 18
    let t = p.to_string();
    let w = pen.width(FaceId::VisCapNum, &t, 0.0);
    pen.num(FaceId::VisCapNum, &t, bx + 32.0 * q + 6.0 + 18.0 - w, ry + (rh - CAP_LINE) / 2.0, CAP_LINE, rgba(Ink::ink2()), 1.0);
  }
  for (sx, sy) in sparks {
    pen.spark(sx, sy);
  }
  if shown < ns {
    let t = format!("{} more: a larger window shows them", ns - shown);
    pen.cap(&t, mx + (shown / per) as f32 * cw, y + (shown % per) as f32 * rh + (rh - CAP_LINE) / 2.0, Ink::ink3());
  }
  // the left: the word, its signals
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  ly += pen.kv("generation", &crate::app::values::group(got.generation), None, x, ly, lw) + 5.0;
  ly += pen.kv("cells", &format!("x {}–{}, y {}", d.x0, d.x0 + 31, d.y), None, x, ly, lw);
  ly += 10.0 + 5.0;
  ly += pen.h("Its signals", x, ly, lw) + 5.0;
  let total = d.trace.len() * 32;
  let hi = (0..32).max_by_key(|&k| (per_cell[k], std::cmp::Reverse(k))).unwrap_or(0);
  let lo = (0..32).min_by_key(|&k| (per_cell[k], k)).unwrap_or(0);
  let rows: [(&str, String); 6] = [
    ("signals", n.names.len().to_string()),
    ("one for a cell", lit.to_string()),
    ("squares lit", crate::app::values::group(squares as u64)),
    ("of all squares", format!("{:.1} %", 100.0 * squares as f64 / total.max(1) as f64)),
    ("the cell with most ones", format!("cell {hi}: {}", per_cell[hi])),
    ("the cell with fewest", format!("cell {lo}: {}", per_cell[lo])),
  ];
  for (k, (nm, v)) in rows.iter().enumerate() {
    ly += pen.kv(nm, v, None, x, ly, lw) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
  }
  pen.keys(&[(Ink::ink(), "one for that cell", super::Swatch::Square), (Ink::hot(), "an output", super::Swatch::Square)], x, ly + 18.0);
  // the right: the terms, and how to read a row
  pen.part(super::Part::Right);
  let own = [own(GATE), own(WORD), plane_term(n.states, n.out.len()), level_term(n.depth()), network_term(n.nbhd.len())];
  let th = pen.terms(&terms_of(&own), rx, y, rw);
  let cells: Vec<String> = std::iter::once("c".to_string()).chain(n.nbhd.iter().map(|p| p.name().to_string())).collect();
  let para = format!(
    "A row: the signal's name, how it is made, its value for the word's 32 cells (cell 0 at the left) and for how many of them it is one. The signals stand in the order the engine evaluates them: the {} inputs first ({}: the cell and its neighbours, 0 to {}: the plane).",
    n.n_in,
    cells.join(", "),
    n.out.len().saturating_sub(1)
  );
  let mut py = y + th + 18.0;
  for l in pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, &para, rw) {
    pen.line(FaceId::VisBody, FaceId::VisBodyNum, &l, rx, py, super::DD_LINE, rgba(Ink::ink2()), 1.0);
    py += super::DD_LINE;
  }
}

/// A row of 32 squares `q` apart, `sw` × `sh`, lit where a word's bit is one (`bitsCanvas`): a bit
/// that turned on since `before` white and flashing at the peak; the ones lit where `lit`.
fn bits(pen: &mut Pen, x: f32, y: f32, q: f32, sw: f32, sh: f32, word: u32, lit: bool, before: Option<u32>, since: f64, zero: [f32; 4]) {
  let nw = before.map_or(0, |b| word & !b);
  for i in 0..32 {
    let one = word >> i & 1 == 1;
    let fresh = nw >> i & 1 == 1;
    let c = if fresh {
      [1.0, 1.0, 1.0, 1.0]
    } else if one {
      rgba(Ink::ink())
    } else {
      zero
    };
    let f = pen.light.factor(if lit && one { LIT } else { 0.0 }, fresh, since);
    pen.fill(x + i as f32 * q, y, sw, sh, c, f);
  }
}

/// The zero bit of the bit-planes (`rgba(108,141,224,.22)`).
fn zero_plane() -> [f32; 4] {
  [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.22]
}

/// A word as the engine holds it: eight hexadecimal digits.
fn hex(v: u32) -> String {
  format!("{v:08X}")
}

/// Plane `k` of the word `dq` words and `dr` rows from it, the generation before, where the data
/// before were of the same word.
fn plane_before(d: &WordData, before: Option<&WordData>, k: u32, dr: i32, dq: i32) -> Option<u32> {
  before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.around.len() == d.around.len()).map(|b| b.plane(k, dr, dq))
}

/// The bit-planes of the word's cells: the network's outputs, or as many as the rule's states take.
fn planes(d: &WordData) -> u32 {
  d.net.as_ref().map_or_else(|| planes_of(d.states), |n| n.out.len() as u32)
}

/// Whether the rule reads the cells at the corners, so that the rows above and below take a bit in
/// from the words beside them too.
fn corners(d: &WordData) -> bool {
  d.nbhd.iter().any(|p| matches!(p, ghl::Pos::NE | ghl::Pos::SE | ghl::Pos::SW | ghl::Pos::NW))
}

/// `visrule.planes`: the word as its bit-planes, with the neighbour words the network reads.
pub fn bit_planes(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let (x, y) = (b.min.x, b.min.y);
  let planes = planes(d);
  let mono_base = |pen: &Pen, top: f32| pen.baseline(FaceId::VisMono, top, 14.0);
  let hex_w = pen.width(FaceId::VisMono, "00000000", 0.0);
  // the history under the bits, where the drawing leaves the height for it
  let hist_of = |left: f32| if left >= HISTORY_LEAST + 10.0 { left - 10.0 } else { 0.0 };
  match step {
    0 => {
      // a row of 32 bits a plane at the left, as wide as the room the count leaves, the bits
      // square; how many are one at the right, in the middle of the bits' height; the history
      // under them
      let ones: u32 = (0..planes).map(|k| d.plane(k, 0, 0).count_ones()).sum();
      let says = [format!("{planes} planes of 32 bits"), format!("{ones} bits are one")];
      let tw = says.iter().map(|t| pen.width(FaceId::VisCap, t, 0.0)).fold(0.0, f32::max);
      let q = ((b.width() - tw - 16.0) / 32.0).floor().clamp(3.0, 40.0);
      // (rows taller than the bits are wide where the height is there, at most twice)
      let r = (2.0 * q).min((b.height() / planes as f32).floor()).max(2.0);
      let bits_h = r * planes as f32;
      let hist = hist_of(b.height() - bits_h);
      let tops = super::spread(&if hist > 0.0 { vec![bits_h, 10.0 + hist] } else { vec![bits_h] }, b.height());
      let top = y + tops[0];
      for k in 0..planes {
        let v = d.plane(k, 0, 0);
        bits(pen, x, top + k as f32 * r, q, q - 1.0, r - 1.0, v, true, plane_before(d, before, k, 0, 0), since, zero_plane());
      }
      let cx = b.max.x - tw;
      let cy = top + ((bits_h - 2.0 * CAP_LINE) / 2.0).floor();
      pen.cap(&says[0], cx, cy, Ink::ink2());
      pen.cap(&says[1], cx, cy + CAP_LINE, Ink::ink2());
      if hist > 0.0 {
        history(pen, got, x, y + tops[1] + 10.0, q, 0.0, hist, b.width());
      }
    }
    1 => {
      // the cells, then a row a plane: its name, its bits, the word as the engine holds it; the
      // bits as wide as the room lets them be, square; the history under them, the caption at the
      // foot
      let t = "a row a plane: bit i of the word is that bit of cell i's state · at the right the word as the engine holds it";
      let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, t, b.width());
      let foot = lines.len() as f32 * CAP_LINE;
      let q = ((b.width() - 50.0 - 12.0 - hex_w) / 32.0).floor().clamp(4.0, 40.0);
      let r = (q + 3.0).max(CAP_LINE).min(((b.height() - foot - 16.0) / (planes as f32 + 1.0)).floor().max(9.0));
      let block = (planes as f32 + 1.0) * r + 8.0;
      let hist = hist_of(b.height() - block - 8.0 - foot);
      let parts = if hist > 0.0 { vec![block, 10.0 + hist, 8.0 + foot] } else { vec![block, 8.0 + foot] };
      let tops = super::spread(&parts, b.height());
      let (cy0, py) = (y + tops[0], y + tops[0] + r + 8.0);
      pen.cap("cells", x, cy0 + ((r - 1.0 - CAP_LINE) / 2.0).floor(), Ink::ink2());
      let word = d.word().to_vec();
      let wb = before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.up == d.up).map(|b| b.word().to_vec());
      raster_wide(pen, &word, x + 50.0, cy0, q, r - 3.0, wb.as_deref(), since);
      for k in 0..planes {
        let v = d.plane(k, 0, 0);
        let ry = py + k as f32 * r;
        pen.cap(&format!("plane {k}"), x, ry + ((r - 3.0 - CAP_LINE) / 2.0).floor(), Ink::ink2());
        bits(pen, x + 50.0, ry, q, q - 1.0, r - 3.0, v, true, plane_before(d, before, k, 0, 0), since, zero_plane());
        let hb = mono_base(pen, ry + ((r - 3.0 - 14.0) / 2.0).floor());
        pen.text_at(FaceId::VisMono, FaceId::VisMono, &hex(v), x + 50.0 + 32.0 * q + 12.0, hb, false, Ink::holo2());
      }
      if hist > 0.0 {
        history(pen, got, x + 50.0, y + tops[1] + 10.0, q, 0.0, hist, b.width() - 50.0);
      }
      let fy = y + tops[parts.len() - 1] + 8.0;
      for (k, l) in lines.iter().enumerate() {
        pen.cap(l, x, fy + k as f32 * CAP_LINE, Ink::ink2());
      }
    }
    2 => {
      // a row a plane and a row of cells (the word's, above and below): the label, the name, the
      // bits with those coming in at the ends, the word in hexadecimal; as many planes as fit, the
      // rest said in the caption; the history under them
      let diag = corners(d);
      let t = if diag {
        "every row moved by one cell is a neighbour: east and west the cell's own row, the corners the rows above and below · the square at each end is the bit that comes in from the word beside it"
      } else {
        "east and west are the cell's own row moved by one cell: the square at each end is the bit that comes in from the word beside it"
      };
      let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, t, b.width());
      let foot = lines.len() as f32 * CAP_LINE + CAP_LINE;
      let canvas_x = x + 120.0;
      let q = ((b.width() - 120.0 - 2.0 * 12.0 - 16.0 - hex_w) / 34.0).floor().clamp(4.0, 40.0);
      let room = b.height() - (CAP_LINE + 8.0) - foot - 8.0;
      // (a plane's three rows and half a row between planes; a caption's line a row at the least,
      // as square as the bits at the most)
      let r_least = CAP_LINE + 2.0;
      let shown = (((room + r_least / 2.0) / (3.5 * r_least)).floor() as u32).min(planes).max(1);
      let r = (room / (3.5 * shown as f32 - 0.5)).floor().clamp(r_least, (q + 4.0).max(r_least));
      let block = 3.5 * r * shown as f32 - 0.5 * r;
      let head = CAP_LINE.max(q.min(r)) + 8.0;
      let hist = hist_of(b.height() - head - block - foot);
      let parts = if hist > 0.0 { vec![head, block, 10.0 + hist, foot] } else { vec![head, block, foot] };
      let tops = super::spread(&parts, b.height());
      pen.cap("cells", x, y + tops[0], Ink::ink2());
      let word = d.word().to_vec();
      let wb = before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.up == d.up).map(|b| b.word().to_vec());
      raster_wide(pen, &word, canvas_x + 12.0, y + tops[0], q, q.min(r).max(CAP_LINE), wb.as_deref(), since);
      let gy = y + tops[1];
      let hex_x = b.max.x - hex_w;
      for k in 0..shown {
        for (j, (nm, dr)) in [("north", -1), ("cell", 0), ("south", 1)].iter().enumerate() {
          let top = gy + k as f32 * 3.5 * r + j as f32 * r;
          let mid = top + ((r - 2.0 - CAP_LINE) / 2.0).floor();
          if *dr == 0 {
            pen.cap(&format!("plane {k}"), x, mid, Ink::ink2());
          }
          let short = if *nm == "cell" { "c".to_string() } else { nm[..1].to_string() };
          pen.cap(&format!("{nm} {short}{k}"), x + 64.0, mid, Ink::ink3());
          let v = d.plane(k, *dr, 0);
          let sh = r - 2.0;
          bits(pen, canvas_x + 12.0, top, q, q - 1.0, sh, v, *dr == 0, plane_before(d, before, k, *dr, 0), since, zero_plane());
          if *dr == 0 || diag {
            let l = d.plane(k, *dr, -1) >> 31;
            let rr = d.plane(k, *dr, 1) & 1;
            let side = |on: u32| if on == 1 { rgba(Ink::cool()) } else { zero_plane() };
            let lf = pen.light.factor(if l == 1 { LIT } else { 0.0 }, false, since);
            pen.fill(canvas_x, top, q - 1.0, sh, side(l), lf);
            let rf = pen.light.factor(if rr == 1 { LIT } else { 0.0 }, false, since);
            pen.fill(canvas_x + 12.0 + 32.0 * q + 12.0 - q, top, q - 1.0, sh, side(rr), rf);
          }
          let hb = mono_base(pen, top + ((r - 2.0 - 14.0) / 2.0).floor());
          pen.text_at(FaceId::VisMono, FaceId::VisMono, &hex(v), hex_x, hb, false, Ink::holo2());
        }
      }
      if hist > 0.0 {
        history(pen, got, canvas_x + 12.0, y + tops[2] + 10.0, q, 0.0, hist, b.max.x - canvas_x - 12.0);
      }
      let fy = y + tops[parts.len() - 1] + CAP_LINE;
      for (k, l) in lines.iter().enumerate() {
        pen.cap(l, x, fy + k as f32 * CAP_LINE, Ink::ink2());
      }
      if shown < planes {
        pen.cap(&format!("{} more planes: a larger panel shows them", planes - shown), x, fy - CAP_LINE, Ink::ink3());
      }
    }
    _ => bit_planes_max(pen, b, d, before, since, got),
  }
}

/// A row of cells, a square of `q` points across and `side` down a cell in its state's colour, on
/// black (as [`Pen::raster`] draws them, wider where the row is).
#[allow(clippy::too_many_arguments, reason = "a row: where, how large, and what changed")]
fn raster_wide(pen: &mut Pen, cells: &[u8], x: f32, y: f32, q: f32, side: f32, before: Option<&[u8]>, since: f64) {
  pen.fill(x, y, cells.len() as f32 * q, side, [0.0, 0.0, 0.0, 1.0], 1.0);
  for (i, &s) in cells.iter().enumerate() {
    if s == 0 {
      continue;
    }
    let c = pen.palette.get(s as usize).copied().unwrap_or([255; 4]);
    let fresh = before.is_some_and(|b| b.get(i) != Some(&s));
    let f = pen.light.factor(0.0, fresh, since);
    pen.fill(x + i as f32 * q, y, q, side, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0], f);
  }
}

/// Bit-planes maximized (step 4): the numbers and the network's 25 inputs at the left, the word as
/// cells and as nine words a plane in the middle, the terms at the right.
fn bit_planes_max(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64, got: &Got) {
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let planes = planes(d);
  // the left
  let mut ones = 0;
  for k in 0..planes {
    ones += d.plane(k, 0, 0).count_ones();
  }
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  ly += pen.kv("generation", &crate::app::values::group(got.generation), None, x, ly, lw) + 5.0;
  ly += pen.kv("cells", &format!("x {}–{}, y {}", d.x0, d.x0 + 31, d.y), None, x, ly, lw) + 5.0;
  ly += pen.kv(&format!("bits at one, of {}", planes * 32), &ones.to_string(), None, x, ly, lw);
  ly += 15.0;
  ly += pen.h("What is fetched", x, ly, lw) + 5.0;
  // (the words a cell's neighbourhood reaches: its row's and those above and below, and the words
  // beside them where a neighbour lies east or west)
  let cells: Vec<ghl::Pos> = std::iter::once(ghl::Pos::C).chain(d.nbhd.iter().copied()).collect();
  let mut words: Vec<(i32, i32)> = Vec::new();
  for p in &cells {
    let (ox, oy) = p.offset();
    for w in [(oy, 0), (oy, ox.signum())] {
      if !words.contains(&w) {
        words.push(w);
      }
    }
  }
  ly += pen.kv("words a plane", "9", None, x, ly, lw) + 5.0;
  ly += pen.kv(if d.net.is_some() { "of them the network reads" } else { "of them a cell's neighbours lie in" }, &words.len().to_string(), None, x, ly, lw) + 5.0;
  ly += pen.kv("bytes", &(planes * 9 * 4).to_string(), None, x, ly, lw);
  ly += 18.0;
  let n_in = planes as usize * cells.len();
  ly += pen.h(&if d.net.is_some() { format!("The {n_in} inputs of the network") } else { format!("The {n_in} words of the neighbourhood") }, x, ly, lw) + 8.0;
  // (as many as the column holds above the foot, the rest counted)
  let most = (((b.max.y - ly - CAP_LINE - 30.0) / 17.0).floor().max(1.0)) as usize;
  let mut rows = Vec::new();
  'all: for k in 0..planes {
    for p in &cells {
      if rows.len() + 1 >= most && rows.len() + 1 < n_in {
        break 'all;
      }
      let (ox, oy) = p.offset();
      let v = shifted(d, k, oy, ox);
      let nm = format!("{}{k}", p.name());
      let is = match (ox, oy) {
        (0, 0) => "the word".to_string(),
        (0, -1) => "the row above".to_string(),
        (0, 1) => "the row below".to_string(),
        (_, 0) => format!("moved {}", pos_word(*p)),
        _ => format!("{} row, moved {}", if oy < 0 { "above" } else { "below" }, if ox > 0 { "east" } else { "west" }),
      };
      rows.push(vec![super::Td::new(nm), super::Td::dim(is), super::Td::mono(hex(v)), super::Td::new(v.count_ones().to_string())]);
    }
  }
  let th = pen.table(&["input", "is", "word", "ones"], &rows, x, ly, lw);
  if rows.len() < n_in {
    pen.cap(&format!("{} more: plane by plane in the same order", n_in - rows.len()), x, ly + th + 6.0, Ink::ink3());
  }
  // the middle: the word as cells, then nine words a plane; at the largest squares of the bits
  // and cells that fit (the drawing's 14 and 32)
  pen.part(super::Part::Middle);
  let colw = pen.width(FaceId::VisMono, "00000000", 0.0) + 12.0;
  let plane_h = |q: f32| (3.0 * (q + 3.0)).max(3.0 * (14.0 + 3.0)) + 18.0;
  let size = |(c, q): (f32, f32)| {
    let cells = 3.0 * c + 1.0 + 4.0 + CAP_LINE + 8.0 + 18.0;
    let words = crate::compose::vis::H + 12.0 + CAP_LINE + 12.0 + planes as f32 * plane_h(q) - 18.0;
    egui::vec2((46.0 + 32.0 * c).max(84.0 + 3.0 * (32.0 * q + 14.0) + 14.0 + 3.0 * colw), cells + words)
  };
  let options = [(32.0f32, 14.0f32), (32.0, 12.0), (32.0, 10.0), (32.0, 8.0), (32.0, 6.0), (16.0, 6.0), (16.0, 5.0), (16.0, 4.0)];
  let (c, q) = super::fitting(&options, parts.mid.size(), size);
  let mw = size((c, q)).x;
  let mx = parts.centre(mw);
  let cx = mx + 38.0 + 8.0;
  row_names(pen, &WordData { up: 1, ..d.clone() }, mx, y, c);
  let around: Vec<u8> = d.around.chunks(96).flat_map(|r| r[32..64].to_vec()).collect();
  let shown = WordData { up: 1, now: around, next: Vec::new(), ..d.clone() };
  let shown_before = before.filter(|b| b.around.len() == d.around.len()).map(|b| WordData {
    up: 1,
    now: b.around.chunks(96).flat_map(|r| r[32..64].to_vec()).collect(),
    next: Vec::new(),
    ..b.clone()
  });
  let (_, h) = word_cells(pen, &shown, shown_before.as_ref(), c as u32 - 1, (cx, y), None, since);
  pen.cap("the word between the rows above and below, as cells", cx, y + h + 4.0, Ink::ink3());
  let sy = y + h + 4.0 + CAP_LINE + 8.0 + 18.0;
  pen.h("The same cells as the engine holds them: nine words a plane", mx, sy, mw);
  let diag = corners(d);
  pen.cap(
    if diag { "the word in the middle, the words around it: the rule reads all nine" } else { "the word in the middle, the words around it · dim: the corner words, which a rule of von Neumann's neighbourhood does not read" },
    mx,
    sy + crate::compose::vis::H + 12.0,
    Ink::ink2(),
  );
  let st = sy + crate::compose::vis::H + 12.0 + CAP_LINE + 12.0;
  for k in 0..planes {
    let ry = st + k as f32 * plane_h(q);
    pen.num(FaceId::VisLabel500, &format!("plane {k}"), mx, ry, 18.0, rgba(Ink::ink()), 1.0);
    let c0 = mx + 70.0 + 14.0;
    let mut hexes = Vec::new();
    for dr in -1..=1i32 {
      for dq in -1..=1i32 {
        let v = d.plane(k, dr, dq);
        let corner = dr != 0 && dq != 0 && !diag;
        let (x0, y0) = (c0 + (dq + 1) as f32 * (32.0 * q + 14.0), ry + (dr + 1) as f32 * (q + 3.0));
        let nw = plane_before(d, before, k, dr, dq).map_or(0, |p| v & !p);
        for i in 0..32 {
          let one = v >> i & 1 == 1;
          let c = if one {
            if corner {
              [220.0 / 255.0, 235.0 / 255.0, 242.0 / 255.0, 0.35]
            } else {
              rgba(Ink::ink())
            }
          } else if corner {
            [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.08]
          } else {
            zero_plane()
          };
          let f = pen.light.factor(if dr == 0 && dq == 0 && one { LIT } else { 0.0 }, nw >> i & 1 == 1, since);
          pen.fill(x0 + i as f32 * q, y0, q - 1.0, q, c, f);
        }
        hexes.push((hex(v), corner));
      }
    }
    // the nine words, three a row
    let hx0 = c0 + 3.0 * (32.0 * q + 14.0) + 14.0;
    for (j, (t, corner)) in hexes.iter().enumerate() {
      let (hx, hy) = (hx0 + (j % 3) as f32 * colw, ry + (j / 3) as f32 * (14.0 + 3.0));
      let hb = pen.baseline(FaceId::VisMono, hy, 14.0);
      pen.text_at(FaceId::VisMono, FaceId::VisMono, t, hx, hb, false, if *corner { Ink::ink3() } else { Ink::holo2() });
    }
  }
  // the history under the planes, at the cells' columns, where the middle leaves the height
  let end = st + planes as f32 * plane_h(q) - 18.0;
  let room = parts.mid.max.y - end - 24.0;
  if room >= HISTORY_LEAST {
    history(pen, got, cx, end + 24.0, c, 1.0, room, 32.0 * c);
  }
  pen.part(super::Part::Right);
  let input = if diag {
    "A word the network reads: plane k of the cell (c), of the row above (n) and below (s), of the cell's own row moved one cell east (e) and west (w), and of the rows above and below moved so (ne, nw, se, sw)."
  } else {
    "A word the network reads: plane k of the cell (c), of the row above (n) and below (s), and of the cell's own row moved one cell east (e) and west (w)."
  };
  let own = [plane_term(d.states, planes as usize), own(WORD), neighbours_term(&d.nbhd), ("Input", input.to_string())];
  pen.terms(&terms_of(&own), rx, y, rw);
}

/// The chrome's second colour (`--k-chrome2`) and the chrome's.
fn chrome2() -> [f32; 4] {
  rgba(Ink::chrome2())
}
fn chrome() -> [f32; 4] {
  rgba(Ink::chrome())
}

/// A colour at a strength.
fn at(mut c: [f32; 4], a: f32) -> [f32; 4] {
  c[3] *= a;
  c
}

/// The network drawn with its top left at `(x, y)` (`netDraw`): its wires and gates by how many of
/// the 32 cells each is one for, the rows of the planes of its inputs and outputs, what is named; at
/// the smaller layouts the gates' shapes named and the word now and next above it. `side(s)`: a
/// signal's word. Light: a wire whose band moved in the last three generations glows white at the
/// peak and its gate at the peak in its own colour; the rest is unlit.
#[allow(clippy::too_many_arguments, reason = "the network, its layout and its place")]
fn net_picture(pen: &mut Pen, d: &WordData, got: &Got, key: usize, size: egui::Vec2, x: f32, y: f32, since: f64, rule: &str) {
  let Some(info) = d.net.clone() else { return };
  let ages = got.derived.as_ref().and_then(|a| a.downcast_ref::<crate::app::visuals::WordKept>()).map(|k| &k.ages).filter(|a| a.at == (d.x0, d.y));
  let band = |s: usize| super::net::band(d.trace[s]);
  let nu = |s: usize| ages.is_some_and(|a| a.nu.get(s).copied().unwrap_or(false));
  let side = Side::Bits(&d.trace);
  let o = d.up * 32;
  let rows = (!d.next.is_empty()).then(|| (&d.now[o..o + 32], &d.next[o..o + 32]));
  draw_net(pen, &info, rule, key, size, x, y, since, &band, &nu, side, rows);
}

/// What the rows of a network's planes show: the word's bits, or a bar a share of the cells.
#[derive(Clone, Copy)]
pub enum Side<'a> {
  Bits(&'a [u32]),
  Shares(&'a [f32]),
}

/// A network drawn as its drawings draw it (`netDraw` of rule.js), at layout `key` with its top
/// left at `(x, y)`: every wire and gate in the shade of its signal's `band` (0 to 4), a signal
/// that moved lately (`nu`) glowing; the rows of the planes at its sides, of bits or of shares;
/// above the graph, short of the largest, the gates' shapes named and `rows`, the word now and next.
#[allow(clippy::too_many_arguments)]
pub fn draw_net(
  pen: &mut Pen,
  info: &std::sync::Arc<crate::vis::NetInfo>,
  rule: &str,
  key: usize,
  size: egui::Vec2,
  x: f32,
  y: f32,
  since: f64,
  band: &dyn Fn(usize) -> usize,
  nu: &dyn Fn(usize) -> bool,
  side: Side,
  rows: Option<(&[u8], &[u8])>,
) {
  let g = super::net::geo(info, rule, key, size);
  let Some(p) = g.p else { return };
  let (u, q) = (p.u, p.q);
  let (full, small) = (key == 2, u < 1.0);
  let sw = if small {
    0.75
  } else if u > 1.0 {
    1.4
  } else {
    1.0
  };
  let ns = info.names.len();
  let hdr = pen.light.peak > 1.0;
  // the items' styles: a wire thin where its signal is one for no cell, thick and in the glow's
  // colour where it is; a gate by its band
  let mut styles: Vec<super::net::Style> = vec![([0.0; 4], 1.0); 4 * ns];
  for s in 0..ns {
    let k = band(s);
    let lit = nu(s) && k > 0;
    if k == 0 {
      styles[4 * s] = (at(chrome2(), 0.4), 1.0);
    } else if lit {
      let a = if k < 4 { [0.0, 0.35, 0.55, 0.8][k] } else { 0.9 };
      styles[4 * s + 1] = if hdr { ([1.0, 1.0, 1.0, a], pen.light.peak) } else { (at(rgba(Ink::glow()), a), 1.0) };
    } else {
      styles[4 * s + 1] = (at(rgba(Ink::glow()), [0.0, 0.15, 0.24, 0.34, 0.42][k]), 1.0);
    }
    if s >= info.n_in {
      styles[4 * s + 2] = if k == 0 { (at(chrome2(), 0.55), 1.0) } else { (at(rgba(Ink::hot()), [0.0, 0.45, 0.65, 0.85, 1.0][k]), if lit { pen.light.peak } else { 1.0 }) };
    }
  }
  // above the graph: the gates' shapes named (as extra items of the mesh, each in the warm colour)
  let (rq, ry) = if small { (6.0, 5.0) } else { (9.0, 4.0) };
  let mut extra = Vec::new();
  let ops = [1u8, 2, 3, 0];
  let names = ["and", "or", "xor", "not"];
  if !full {
    let (big, pitch) = if small { (1.1, 44.0) } else { (1.4, 52.0) };
    let yc = ry + rq + 5.0;
    for (k, &op) in ops.iter().enumerate() {
      let gx = g.gx0 + 6.0 + k as f32 * pitch;
      extra.push(super::net::gate_shape(op, x + gx, y + yc, big));
      styles.push((rgba(Ink::hot()), 1.0));
      let (tx, ty) = (gx + if small { 8.0 } else { 10.0 }, yc + if small { 3.5 } else { 4.5 });
      let face = if small { FaceId::VisCap } else { FaceId::VisCap12 };
      pen.text_at(face, face, names[k], x + tx, y + ty, false, Ink::ink2());
    }
  }
  let key_s = format!("{rule} {key} {} {} {} {} {}", size.x.round(), size.y.round(), x, y, pen.ppp);
  pen.net = Some(super::NetReq { key: key_s, geo: g.clone(), info: info.clone(), at: (x, y), sw, extra, styles });
  // the rows of the planes: a square a cell, in the ink where the bit is one; or a bar, the ink
  // over the share
  let hh = 2.5 * u;
  let mat = 32.0 * q;
  let plane = |pen: &mut Pen, rx: f32, yy: f32, s: usize| match side {
    Side::Bits(t) => {
      let v = t.get(s).copied().unwrap_or(0);
      for i in 0..32 {
        let c = if v >> i & 1 == 1 { rgba(Ink::ink()) } else { at(chrome(), 0.4) };
        pen.fill(x + rx + i as f32 * q, y + yy - hh, q - 1.0, 2.0 * hh, c, 1.0);
      }
    }
    Side::Shares(f) => {
      pen.fill(x + rx, y + yy - hh, mat, 2.0 * hh, at(chrome(), 0.4), 1.0);
      let w = mat * f.get(s).copied().unwrap_or(0.0);
      if w > 0.0 {
        pen.fill(x + rx, y + yy - hh, w, 2.0 * hh, rgba(Ink::ink()), 1.0);
      }
    }
  };
  for (i, &iy) in g.in_y.iter().enumerate() {
    plane(pen, g.mx, iy, i);
  }
  for (k, &oy) in g.out_y.iter().enumerate() {
    if let Some(&o) = info.out.get(k) {
      plane(pen, g.ox, oy, o);
    }
  }
  // what is named: the inputs by the cell they come from, with a bracket; the outputs
  let (face, fsize) = if full { (FaceId::VisCap12, 12.0) } else { (FaceId::VisCap, 10.0) };
  let _ = fsize;
  let tick = at(chrome(), 0.8);
  // (a group a cell of the neighbourhood, as the inputs' names say: `c0`, `n0`, …, `nw4`)
  let groups = input_groups(info);
  for (lab, ins) in &groups {
    let (Some(&y0), Some(&y1)) = (ins.first().and_then(|&i| g.in_y.get(i)), ins.last().and_then(|&i| g.in_y.get(i))) else { continue };
    let bx = g.mx - if full { 34.0 } else { 6.0 };
    pen.fill(x + bx - 3.0, y + y0 - hh, 3.0, 1.0, tick, 1.0);
    pen.fill(x + bx - 3.0, y + y0 - hh, 1.0, y1 - y0 + 2.0 * hh, tick, 1.0);
    pen.fill(x + bx - 3.0, y + y1 + hh - 1.0, 3.0, 1.0, tick, 1.0);
    pen.text_at(face, face, lab, x + bx - 8.0, y + (y0 + y1) / 2.0 + 3.5, true, Ink::ink2());
    if full {
      for &i in ins {
        if let (Some(&yy), Some(n)) = (g.in_y.get(i), info.names.get(i)) {
          pen.text_at(FaceId::VisCap, FaceId::VisCap, n, x + g.mx - 8.0, y + yy + 3.5, true, Ink::ink3());
        }
      }
    }
  }
  let oy_min = g.out_y.iter().copied().fold(f32::MAX, f32::min);
  let label = if small { "the cell, next" } else { "the cell, next: a row a bit-plane" };
  // (over the outputs, but within the picture: right-aligned to its edge where it would pass it)
  let lw = pen.width(face, label, 0.0);
  let lx = (x + g.ox).min(x + size.x - lw).max(x);
  pen.text_at(face, face, label, lx, y + oy_min - if small { 8.0 } else { 12.0 * u.min(1.4) }, false, Ink::ink2());
  if full {
    for (k, &oy) in g.out_y.iter().enumerate() {
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, &format!("o{k}"), x + g.ox + mat + 8.0, y + oy + 3.5, false, Ink::ink3());
    }
    // the levels, under the graph
    let mut xs: HashMap<usize, f32> = HashMap::new();
    for j in 0..info.gates.len() {
      xs.entry(g.level[info.n_in + j]).or_insert(g.pos[info.n_in + j].0);
    }
    let deepest = g.level.iter().copied().max().unwrap_or(0);
    let every = if deepest > 120 { 20 } else { 10 };
    for l in std::iter::once(1usize).chain((every..=deepest).step_by(every)) {
      if let Some(&lx) = xs.get(&l) {
        pen.fill(x + lx - 0.5, y + g.bottom + 8.0, 1.0, 5.0, tick, 1.0);
        let t = l.to_string();
        let w = pen.width(FaceId::VisCapNum, &t, 0.0);
        pen.text_at(FaceId::VisCapNum, FaceId::VisCapNum, &t, x + lx - w / 2.0, y + g.bottom + 25.0, false, Ink::ink3());
      }
    }
    pen.text_at(FaceId::VisCap, FaceId::VisCapNum, "level: the gates a signal has passed since the inputs", x + g.gx1, y + g.bottom + 40.0, true, Ink::ink3());
  } else if let Some((now, next)) = rows {
    // the word now and the word it becomes, a square a cell in its state's colour
    let row_x = g.ox + mat - 32.0 * rq + 1.0;
    for (j, lab) in ["now", "next"].iter().enumerate() {
      let yy = ry + (rq + 5.0) * j as f32;
      pen.text_at(FaceId::VisCap, FaceId::VisCap, lab, x + row_x - 10.0, y + yy + rq - 1.5, true, Ink::ink2());
      for i in 0..32 {
        let s = if j == 0 { now[i] } else { next[i] };
        let c = pen.palette.get(s as usize).copied().unwrap_or([0, 0, 0, 255]);
        let fill = if s == 0 { [0.0, 0.0, 0.0, 1.0] } else { [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0] };
        let changes = j == 1 && now[i] != next[i];
        let l = if changes { pen.light.factor(PEAK, false, since) } else { 1.0 };
        let (cx, cy) = (x + row_x + i as f32 * rq, y + yy);
        pen.fill(cx, cy, rq - 1.0, rq - 1.0, at(chrome(), 1.0), 1.0);
        pen.fill(cx + 0.25, cy + 0.25, rq - 1.5, rq - 1.5, fill, l);
      }
    }
  }
}

use std::collections::HashMap;

/// The network's keys of light (`lit` of rule.js): the first in the chrome's colour, the others in
/// the warm one, each at its band's strength.
pub fn lit_keys<'a>(names: &[&'a str]) -> Vec<(Color32, &'a str, super::Swatch)> {
  names
    .iter()
    .enumerate()
    .map(|(k, t)| {
      let c = if k == 0 { Ink::chrome2() } else { Ink::hot() };
      (crate::compose::theme::at(c, [0.55, 0.45, 0.65, 0.85, 1.0][k.min(4)]), *t, super::Swatch::Square)
    })
    .collect()
}

/// The rule's name and its network's size, as the network's captions give them.
fn about(d: &WordData, rule: &str) -> String {
  let n = d.net.as_deref();
  let gates = n.map_or(0, |n| n.gates.len());
  format!("{rule} · {gates} gates · depth {}", depth(d))
}

/// The network's depth: the deepest output's level.
fn depth(d: &WordData) -> usize {
  let Some(n) = d.net.as_deref() else { return 0 };
  let mut lvl = vec![0usize; n.names.len()];
  for (j, &(_, a, b)) in n.gates.iter().enumerate() {
    let la = lvl.get(a).copied().unwrap_or(0);
    let lb = lvl.get(b).copied().unwrap_or(0);
    lvl[n.n_in + j] = 1 + la.max(lb);
  }
  n.out.iter().filter_map(|&o| lvl.get(o)).copied().max().unwrap_or(0)
}

/// `visrule.word`: the network computing the 32 cells under the cursor.
pub fn network(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let since = pen.now - got.at;
  let (x, y) = (b.min.x, b.min.y);
  let Some(n) = d.net.as_deref() else {
    let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
    return no_network(pen, b, d, before, since);
  };
  let rule = d.net.as_ref().map_or_else(|| "the rule".to_string(), |n| n.rule.clone());
  let gates_lit = d.trace[n.n_in..].iter().filter(|&&v| v != 0).count();
  let changes = d.changes();
  // (the first step draws the second's picture where its panel is tall enough for it)
  let step = if step == 0 && b.height() >= 120.0 { 1 } else { step };
  match step {
    0 => {
      // the reading; the word now and next as two strips at the right, each beside its name, as
      // wide and as tall as the room the reading leaves (a cell 2 to 24 points across), in the
      // middle of the height
      let rw = pen.read_width(&gates_lit.to_string(), &format!("of {} gates give a one for a cell", n.gates.len()), 84.0);
      let lw = pen.width(FaceId::VisCap, "next", 0.0) + 6.0;
      let px = ((b.width() - rw - 24.0 - lw) / 32.0).floor().clamp(2.0, 24.0);
      let ph = (2.0 * px).min(((b.height() - 5.0) / 2.0).floor()).max(2.0);
      let row = (ph + 5.0).max(CAP_LINE);
      let bottom = b.min.y + ((b.height() + 34.0) / 2.0).floor().min(b.height());
      pen.read(&gates_lit.to_string(), &format!("of {} gates give a one for a cell", n.gates.len()), x, bottom, 84.0);
      let o = d.up * 32;
      let sx = b.max.x - 32.0 * px;
      let now = d.now[o..o + 32].to_vec();
      let next = if d.next.is_empty() { vec![0; 32] } else { d.next[o..o + 32].to_vec() };
      let top0 = b.min.y + ((b.height() - row - ph) / 2.0).floor();
      for (j, (lab, cells)) in [("now", &now), ("next", &next)].iter().enumerate() {
        let top = top0 + j as f32 * row;
        let w = pen.width(FaceId::VisCap, lab, 0.0);
        pen.cap(lab, sx - 6.0 - w, top + ((ph - CAP_LINE) / 2.0).floor(), Ink::ink3());
        raster_wide(pen, cells, sx, top, px, ph, None, since);
        if j == 1 {
          for i in 0..32 {
            if now[i] != next[i] && next[i] != 0 {
              let c = pen.palette.get(next[i] as usize).copied().unwrap_or([255; 4]);
              let f = pen.light.factor(PEAK, false, since);
              pen.fill(sx + i as f32 * px, top, px, ph, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0], f);
            }
          }
        }
      }
    }
    1 => {
      // the picture over the whole body but its foot; the foot's three sayings on one line where
      // they fit, else one under the other
      let mid = format!("{changes} of 32 cells change");
      let right = "lit by how many of the 32 cells give a one";
      let says = [about(d, &rule), mid, right.to_string()];
      let ws: Vec<f32> = says.iter().map(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t)).collect();
      let one_line = ws.iter().sum::<f32>() + 48.0 <= b.width();
      let foot = if one_line { CAP_LINE } else { 3.0 * CAP_LINE };
      // (the picture no taller than 1.6 times its width, the rest shared above and below it)
      let room = b.height() - 8.0 - foot;
      let ph = room.min(1.6 * b.width());
      let py = y + ((room - ph) / 2.0).floor();
      net_picture(pen, d, got, 0, egui::vec2(b.width(), ph), x, py, since, &rule);
      let ly = py + ph + 8.0;
      if one_line {
        let space = (b.width() - ws.iter().sum::<f32>()) / 2.0;
        pen.cap(&says[0], x, ly, Ink::ink2());
        pen.cap(&says[1], x + ws[0] + space, ly, Ink::ink2());
        pen.cap(&says[2], b.max.x - ws[2], ly, Ink::ink3());
      } else {
        for (k, t) in says.iter().enumerate() {
          pen.cap(t, x, ly + k as f32 * CAP_LINE, if k == 2 { Ink::ink3() } else { Ink::ink2() });
        }
      }
    }
    3 => network_max(pen, b, d, got, since, &rule),
    _ => {
      let ph = b.height() - 10.0 - CAP_LINE;
      net_picture(pen, d, got, 1, egui::vec2(b.width(), ph), x, y, since, &rule);
      let ly = y + ph + 10.0;
      let keys: Vec<(egui::Color32, &str, super::Swatch)> = ["one for no cell", "1 to 8 cells", "9 to 16", "17 to 24", "25 to 32"]
        .iter()
        .enumerate()
        .map(|(k, t)| {
          let c = if k == 0 { Ink::chrome2() } else { Ink::hot() };
          (crate::compose::theme::at(c, [0.55, 0.45, 0.65, 0.85, 1.0][k]), *t, super::Swatch::Square)
        })
        .collect();
      let kw = pen.keys_width(&keys);
      let mid = format!("{changes} of 32 cells change · {gates_lit} of {} gates are one for a cell", n.gates.len());
      let aw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &about(d, &rule));
      let mw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &mid);
      let space = (b.width() - aw - mw - kw) / 2.0;
      pen.cap(&about(d, &rule), x, ly, Ink::ink2());
      pen.cap(&mid, x + aw + space, ly, Ink::ink2());
      pen.keys(&keys, b.max.x - kw, ly);
    }
  }
}

/// The gates' kinds named with their shapes (`kindKeys`): AND, OR, XOR, NOT with how many of each,
/// at the right of `right`; its width.
pub fn kind_keys(pen: &mut Pen, n: &crate::vis::NetInfo, right: f32, top: f32, mesh_extra: &mut Vec<egui::epaint::Shape>, styles: &mut Vec<super::net::Style>) -> f32 {
  let items = kind_items(n);
  let w = kind_keys_width(pen, n);
  let mut at = right - w;
  for (k, (op, t)) in items.iter().enumerate() {
    if k > 0 {
      at += 14.0;
    }
    mesh_extra.push(super::net::gate_shape(*op, at + 6.0, top + CAP_LINE / 2.0, 1.4));
    styles.push((rgba(Ink::hot()), 1.0));
    at += 18.0;
    at += pen.key_text(t, at, top, Ink::ink2());
  }
  w
}

/// The kinds of gates with how many the network has of each, as [`kind_keys`] names them.
fn kind_items(n: &crate::vis::NetInfo) -> Vec<(u8, String)> {
  let counts = |op: u8| n.gates.iter().filter(|g| g.0 == op).count();
  [1u8, 2, 3, 0].iter().map(|&op| (op, format!("{} {}", OP[op as usize], counts(op)))).collect()
}

/// How wide [`kind_keys`] draws.
pub fn kind_keys_width(pen: &Pen, n: &crate::vis::NetInfo) -> f32 {
  kind_items(n).iter().enumerate().map(|(k, (_, t))| if k > 0 { 14.0 } else { 0.0 } + 12.0 + 6.0 + pen.key_text_width(t)).sum()
}

/// Network maximized (step 4): the numbers and the gates by how many cells they are one for at the
/// left, the word now and next over the network at its largest in the middle, the terms and the
/// outputs with the gates before them at the right.
fn network_max(pen: &mut Pen, b: Rect, d: &WordData, got: &Got, since: f64, rule: &str) {
  let Some(n) = d.net.clone() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let ng = n.gates.len();
  let (mut lit, mut all) = (0, 0);
  let mut by = [0usize; 4];
  let mut hist = [0usize; 6];
  for j in 0..ng {
    let c = d.trace[n.n_in + j].count_ones();
    if c > 0 {
      lit += 1;
      by[n.gates[j].0 as usize] += 1;
    }
    if c == 32 {
      all += 1;
    }
    hist[if c == 32 { 5 } else { super::net::band(d.trace[n.n_in + j]) }] += 1;
  }
  let counts = |op: usize| n.gates.iter().filter(|g| g.0 as usize == op).count();
  // the left
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("The word", x, ly, lw) + 5.0;
  ly += pen.kv("generation", &crate::app::values::group(got.generation), None, x, ly, lw) + 5.0;
  ly += pen.kv("cells", &format!("x {}–{}, y {}", d.x0, d.x0 + 31, d.y), None, x, ly, lw) + 5.0;
  ly += pen.kv("cells that change", &format!("{} of 32", d.changes()), None, x, ly, lw);
  ly += 15.0;
  ly += pen.h("The network", x, ly, lw) + 5.0;
  let rows: [(&str, String); 6] = [
    ("gates", crate::app::values::group(ng as u64)),
    (&*format!("inputs: {} × {} cells", if n.out.len() == 1 { "one plane".to_string() } else { format!("{} planes", n.out.len()) }, n.nbhd.len() + 1), n.n_in.to_string()),
    ("levels", depth(d).to_string()),
    ("gates one for a cell", lit.to_string()),
    ("gates one for no cell", (ng - lit).to_string()),
    ("gates one for all 32", all.to_string()),
  ];
  for (k, (nm, v)) in rows.iter().enumerate() {
    ly += pen.kv(nm, v, None, x, ly, lw) + if k + 1 < rows.len() { 5.0 } else { 0.0 };
  }
  ly += 15.0;
  ly += pen.h("By kind", x, ly, lw) + 5.0;
  for (k, (nm, op)) in [("AND, one for a cell", 1usize), ("OR", 2), ("XOR", 3), ("NOT", 0)].iter().enumerate() {
    ly += pen.kv(nm, &format!("{} of {}", by[*op], counts(*op)), None, x, ly, lw) + if k < 3 { 5.0 } else { 0.0 };
  }
  ly += 18.0;
  ly += pen.h("Gates by the cells they are one for", x, ly, lw) + 8.0;
  // a bar a class, thirty apart, the last (all 32) lit
  let most = *hist.iter().max().unwrap_or(&1) as f32;
  let n_bars = (240.0 / 30.0) as usize;
  for (i, &v) in hist.iter().enumerate() {
    let hh = ((v as f32 / most.max(1.0) * 90.0).round()).max(1.0);
    let bx = x + (n_bars - hist.len() + i) as f32 * 30.0;
    let last = i + 1 == hist.len();
    let (c, l) = if last { (rgba(Ink::glow()), pen.light.lit()) } else { (at(rgba(Ink::holo2()), 0.8), 1.0) };
    pen.fill(bx, ly + 90.0 - hh, 29.0, hh, c, l);
  }
  ly += 90.0 + 8.0;
  pen.cap("none · 1–8 · 9–16 · 17–24 · 25–32 · all", x, ly, Ink::ink3());
  pen.cap(&hist.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" · "), x, ly + CAP_LINE + 8.0, Ink::ink2());
  // the middle: the word now and next with the kinds at the right, the network, its caption; the
  // network laid out for the room it has (the drawing's 1,780 × 1,040 at most), the words' cells
  // of 15 pixels where they fit beside the kinds, else of 7
  pen.part(super::Part::Middle);
  let row_h = 17.0;
  let p = super::net::LAYOUTS[2];
  let under = row_h + 18.0 + 18.0 + CAP_LINE + CAP_LINE + 6.0;
  let mw = parts.mid.width().floor();
  let ph = (parts.mid.height() - under).floor().min(mw * p.h / p.w * 1.4);
  let mx = parts.centre(mw);
  let kw = mw - kind_keys_width(pen, &n);
  let label = |t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) + 10.0;
  let fits = |c: f32| label("now") + 32.0 * c + 1.0 + 10.0 + label("next") + 32.0 * c + 1.0 + 24.0 <= kw;
  let ic: u32 = if fits(16.0) { 15 } else { 7 };
  let words = WordData { up: 0, now: d.word().to_vec(), next: if d.next.is_empty() { Vec::new() } else { d.next[d.up * 32..(d.up + 1) * 32].to_vec() }, ..d.clone() };
  let cy = y + (row_h - CAP_LINE) / 2.0;
  let mut at_x = mx;
  at_x += pen.cap("now", at_x, cy, Ink::ink2()) + 10.0;
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let before_w =
    before.map(|b| WordData { up: 0, now: b.word().to_vec(), next: if b.next.is_empty() { Vec::new() } else { b.next[b.up * 32..(b.up + 1) * 32].to_vec() }, ..b.clone() });
  word_cells(pen, &WordData { next: Vec::new(), ..words.clone() }, before_w.as_ref(), ic, (at_x, y), None, since);
  at_x += 32.0 * (ic + 1) as f32 + 1.0 + 10.0;
  at_x += pen.cap("next", at_x, cy, Ink::ink2()) + 10.0;
  // (the next word drawn as the word now of a block, its changes framed)
  let as_now = WordData { now: words.next.clone(), next: Vec::new(), ..words.clone() };
  word_cells(pen, &as_now, None, ic, (at_x, y), None, since);
  for i in 0..32 {
    if !words.next.is_empty() && words.now[i] != words.next[i] {
      cell_frame(pen, at_x, y, ic, 0, i, Ink::hot());
    }
  }
  let py = y + row_h + 18.0;
  net_picture(pen, d, got, 2, egui::vec2(mw, ph), mx, py, since, rule);
  let mut extra = Vec::new();
  let mut kstyles = Vec::new();
  kind_keys(pen, &n, mx + mw, cy, &mut extra, &mut kstyles);
  if let Some(nr) = pen.net.as_mut() {
    nr.extra.extend(extra);
    nr.styles.extend(kstyles);
  }
  let cap_y = py + ph + 18.0;
  let cap = format!("{} · lit by how many of the 32 cells give a one", about(d, rule));
  pen.cap(&cap, mx, cap_y, Ink::ink2());
  let keys: Vec<(egui::Color32, &str, super::Swatch)> = ["one for no cell", "1 to 8 cells", "9 to 16", "17 to 24", "25 to 32"]
    .iter()
    .enumerate()
    .map(|(k, t)| (crate::compose::theme::at(if k == 0 { Ink::chrome2() } else { Ink::hot() }, [0.55, 0.45, 0.65, 0.85, 1.0][k]), *t, super::Swatch::Square))
    .collect();
  let kw = pen.keys_width(&keys);
  // (beside the caption where both fit, else under it)
  let ky = if pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &cap) + 24.0 + kw <= mw { cap_y } else { cap_y + CAP_LINE + 6.0 };
  pen.keys(&keys, mx + mw - kw, ky);
  // the right: the terms, and the outputs with the gates before them
  pen.part(super::Part::Right);
  let own = [network_term(n.nbhd.len()), own(GATE), own(WORD), plane_term(n.states, n.out.len()), level_term(n.depth()), neighbours_term(&n.nbhd)];
  let th = pen.terms(&terms_of(&own), rx, y, rw);
  let ty = y + th + 18.0;
  let hy = ty + pen.h("The outputs and the gates before them", rx, ty, rw) + 8.0;
  let mut shown: Vec<usize> = Vec::new();
  for &o in &n.out {
    if o != usize::MAX && !shown.contains(&o) {
      shown.push(o);
    }
  }
  for &o in &n.out {
    if o >= n.n_in && o != usize::MAX {
      let (_, a, bb) = n.gates[o - n.n_in];
      for s in [a, bb] {
        if s != usize::MAX && !shown.contains(&s) {
          shown.push(s);
        }
      }
    }
  }
  shown.truncate(15);
  let rows: Vec<Vec<super::Td>> = shown
    .iter()
    .map(|&i| {
      let name = match n.output(i) {
        Some(k) => format!("o{k} = {}", n.names[i]),
        None => n.names[i].clone(),
      };
      let (kind, of) = if i >= n.n_in {
        let (op, a, bb) = n.gates[i - n.n_in];
        let nm = |s: usize| n.names.get(s).cloned().unwrap_or_default();
        (OP[op as usize].to_string(), if op == 0 { nm(a) } else { format!("{}, {}", nm(a), nm(bb)) })
      } else {
        ("input".to_string(), String::new())
      };
      vec![super::Td::new(name), super::Td::new(kind), super::Td::new(of), super::Td::bits(d.trace[i])]
    })
    .collect();
  pen.table(&["gate", "", "of", "cells"], &rows, rx, hy, rw);
}
