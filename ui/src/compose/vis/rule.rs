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
/// and at .28 where not. Returns its height.
fn legend(pen: &mut Pen, d: &WordData, states: u8, x: f32, y: f32, cols: usize, w: f32) -> f32 {
  let on = present(d);
  let n = states.saturating_sub(1) as usize;
  for k in 0..n {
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
  let rows = n.div_ceil(cols);
  rows as f32 * 15.0 + rows.saturating_sub(1) as f32 * 4.0
}

/// The rule file the icons come from, as the drawings name it.
fn rule_file(got: &Got) -> String {
  got.data.downcast_ref::<WordData>().and_then(|d| d.icons.clone()).unwrap_or_else(|| "the rule".into())
}

/// `visrule.cells`: the word under the cursor with the rows around it, now and one generation on.
pub fn word(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let (x, y) = (b.min.x, b.min.y);
  if let Some(why) = &d.why {
    pen.cap(why, x, y, Ink::ink3());
  }
  let ch = d.changes();
  match step {
    0 => {
      // the word now, the word one generation on, and what changes: four apart
      let (_, h) = word_cells(pen, d, before, 7, (x, y), Some((x, y + 9.0 + 4.0)), since);
      pen.cap(&format!("the word and its next generation · {ch} of 32 cells change"), x, y + 2.0 * (h + 4.0), Ink::ink2());
    }
    1 => {
      // the block: the rows' names, then the cells now, their words, four, the cells next, theirs
      let cx = x + 38.0 + 8.0;
      let h = 3.0 * 8.0 + 1.0;
      row_names(pen, d, x, y, 8.0);
      word_cells(pen, d, before, 7, (cx, y), Some((cx, y + h + 3.0 + CAP_LINE + 3.0 + 4.0 + 3.0)), since);
      pen.cap("the word and the rows beside it", cx, y + h + 3.0, Ink::ink3());
      pen.cap("one generation on · framed: a cell that changes", cx, y + 2.0 * h + 3.0 + CAP_LINE + 3.0 + 4.0 + 3.0 + 3.0, Ink::ink3());
      let block = 2.0 * h + 2.0 * CAP_LINE + 4.0 + 4.0 * 3.0;
      let ly = y + block + 10.0;
      pen.tag("the states · lit: among these cells", x, ly, Ink::ink3());
      legend(pen, d, 32, x, ly + CAP_LINE + 6.0, 11, 34.0);
    }
    3 => word_max(pen, b, d, before, since, got),
    _ => {
      // the columns' x every eight cells over the cells, the block, the legend at the right
      let cx = x + 38.0 + 8.0;
      for i in [0usize, 8, 16, 24, 31] {
        pen.num(FaceId::VisCapNum, &format!("x {}", d.x0 + i as i64), x + 46.0 + i as f32 * 16.0, y, CAP_LINE, rgba(Ink::ink2()), 1.0);
      }
      let by = y + 13.0 + 6.0;
      let h = 3.0 * 16.0 + 1.0;
      row_names(pen, d, x, by, 16.0);
      word_cells(pen, d, before, 15, (cx, by), Some((cx, by + h + 3.0 + CAP_LINE + 3.0 + 4.0 + 3.0)), since);
      pen.cap("generation now: the word, between the rows above and below", cx, by + h + 3.0, Ink::ink3());
      pen.cap("one generation on · framed: a cell that changes", cx, by + 2.0 * h + 3.0 + CAP_LINE + 3.0 + 4.0 + 3.0 + 3.0, Ink::ink3());
      let block = 2.0 * h + 2.0 * CAP_LINE + 4.0 + 4.0 * 3.0;
      // the legend's column as wide as its grid (and its tag wrapped in it)
      let lx = cx + 32.0 * 16.0 + 1.0 + 20.0;
      let th = pen.tag_in("the states · lit: in these rows", lx, by, 145.0, Ink::ink3());
      let lh = th + 8.0 + legend(pen, d, 32, lx, by + th + 8.0, 4, 36.0);
      pen.cap(
        &format!("{ch} of the word's 32 cells change in this generation · a state is drawn as Golly draws it, with the icons of {}", rule_file(got)),
        x,
        by + block.max(lh) + 6.0,
        Ink::ink2(),
      );
    }
  }
}

/// The terms of the rule's visuals, in the drawings' words (`TERMS` of rule.js).
pub const WORD: (&str, &str) = ("Word", "Thirty-two cells of one row, kept as one machine word a bit-plane: the engines step a word at once.");
pub const NEIGHBOURS: (&str, &str) =
  ("Neighbourhood", "The cell and the four cells that touch its sides: north, east, south and west, N, E, S and W in the drawing (von Neumann's).");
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
  ly += pen.h("The 32 states", x, ly, lw) + 8.0;
  // every state but the empty one, its chip and its number, wrapping in the column
  let on = present(d);
  let (mut kx, mut ky) = (x, ly);
  for s in 1..32u8 {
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
  pen.cap("lit: present in the rows shown", x, ky + 15.0 + 8.0, Ink::ink3());
  // the middle: the rows' names, the cells now and one generation on, at the largest of Golly's
  // icons that fits (31, 15 or 7 pixels, a pixel apart); the table under them a column a cell,
  // 32 apart with the largest and 24 with the others
  pen.part(super::Part::Middle);
  let rows = d.rows() as f32;
  let col = |c: f32| if c >= 32.0 { 32.0 } else { 24.0 };
  let size = |c: f32| {
    let h = rows * c + 1.0;
    let tall = 2.0 * h + (4.0 + CAP_LINE + 4.0 + 10.0 + 4.0) + (4.0 + CAP_LINE + 18.0 + 10.0) + crate::compose::vis::H + 10.0 + 7.0 * (CAP_LINE + 3.0);
    egui::vec2(46.0 + 32.0 * c.max(col(c)), tall)
  };
  let c = super::fitting(&[32.0f32, 16.0, 8.0], parts.mid.size(), size);
  let (mw, tp) = (size(c).x, col(c));
  let mx = parts.centre(mw);
  // (the cells in the middle of the table where it is the wider)
  let nx = mx + ((mw - (46.0 + 32.0 * c)) / 2.0).floor();
  let cx = nx + 38.0 + 8.0;
  let h = rows * c + 1.0;
  row_names(pen, d, nx, y, c);
  let ny = y + h + 4.0 + CAP_LINE + 4.0 + 10.0 + 4.0;
  word_cells(pen, d, before, c as u32 - 1, (cx, y), Some((cx, ny)), since);
  pen.cap("generation now: the word in the middle row, five rows above and below", cx, y + h + 4.0, Ink::ink3());
  pen.cap("one generation on · framed: a cell that changes", cx, ny + h + 4.0, Ink::ink3());
  // the word, cell by cell: what the rule reads and what it gives
  let sy = ny + h + 4.0 + CAP_LINE + 18.0 + 10.0;
  pen.h("The word, cell by cell: what the rule reads and what it gives", mx, sy, mw);
  let gy = sy + crate::compose::vis::H + 10.0;
  let gx = mx + 8.0;
  let names = ["x", "state", "north", "east", "south", "west", "next"];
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
        2 => d.now[o - 32 + i].to_string(),
        3 => (if i < 31 { d.now[o + i + 1] } else { d.east }).to_string(),
        4 => d.now[o + 32 + i].to_string(),
        5 => (if i > 0 { d.now[o + i - 1] } else { d.west }).to_string(),
        _ => {
          if has_next {
            d.next[o + i].to_string()
          } else {
            "–".to_string()
          }
        }
      };
      let warm = k == 6 && has_next && d.next[o + i] != d.now[o + i];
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
  // the right: the terms
  pen.part(super::Part::Right);
  pen.terms(
    &[WORD, NEIGHBOURS, GENERATION, ("State", "A cell is in one of the rule's 32 states; state 0 is the empty cell. A state is drawn as Golly draws it at this zoom.")],
    rx,
    y,
    rw,
  );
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

/// The signals as blocks (`blocks`): `nb` blocks of rows, a row a signal and a square of `q` a
/// cell; under a block its cells' first and last and the gates in it. Light: the outputs' ones lit;
/// a square that turned on in this generation white and flashing at the peak; a spark on each bit
/// the network sets. Returns the stage's size.
fn signal_blocks(pen: &mut Pen, d: &WordData, before: Option<&WordData>, since: f64, x: f32, y: f32, q: f32, nb: usize, labels: bool) -> (f32, f32) {
  let Some(n) = d.net.as_deref() else { return (0.0, 0.0) };
  let ord = order(n);
  let per = ord.len().div_ceil(nb);
  let w = 32.0 * q;
  let gap = if q >= 4.0 { 44.0 } else { 26.0 };
  let sq = if q > 2.0 { q - 1.0 } else { q };
  let s0 = trace_before(d, before);
  let (on, warm, cool) = (rgba(Ink::ink()), rgba(Ink::hot()), [69.0 / 255.0, 186.0 / 255.0, 203.0 / 255.0, 0.9]);
  let gates = n.gates.len();
  let mut sparks = Vec::new();
  for (r, &s) in ord.iter().enumerate() {
    let b = r / per;
    let (bx, by) = (x + b as f32 * (w + gap), y + (r % per) as f32 * q);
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
      pen.fill(bx + i as f32 * q, by, sq, sq, c, f);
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
          sparks.push((bx + i as f32 * q + sq / 2.0, by + sq / 2.0));
        }
      }
    }
  }
  for (sx, sy) in sparks {
    pen.spark(sx, sy);
  }
  let ch = per as f32 * q;
  if labels {
    for b in 0..nb {
      let bx = x + b as f32 * (w + gap);
      let (a, z) = (b * per, ((b + 1) * per).min(ord.len()) - 1);
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, "cell 0", bx, y + ch + 12.0, false, Ink::ink2());
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, "31", bx + w, y + ch + 12.0, true, Ink::ink2());
      let ni = n.n_in;
      let t = if q < 4.0 {
        if a < ni {
          format!("in · 1–{}", z + 1 - ni)
        } else if z >= ord.len() - n.out.len() {
          format!("{}–{gates} · out", a + 1 - ni)
        } else {
          format!("{}–{}", a + 1 - ni, z + 1 - ni)
        }
      } else if a < ni {
        format!("inputs, then gates 1–{}", z + 1 - ni)
      } else if z >= ord.len() - n.out.len() {
        format!("gates {}–{gates}, then the outputs", a + 1 - ni)
      } else {
        format!("gates {}–{}", a + 1 - ni, z + 1 - ni)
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
  let Some(n) = d.net.as_deref() else {
    if let Some(why) = &d.why {
      pen.cap(why, x, y, Ink::ink3());
    }
    return;
  };
  let total: u32 = d.trace.iter().map(|v| v.count_ones()).sum();
  let signals = n.names.len();
  match step {
    0 => {
      // the reading: how many signals give a one; a bar a cell of how many of its signals are
      // one, the bars of the cells that change in this generation sparks
      // (the row stands as high as the meter, four under the body's height)
      let lit = d.trace.iter().filter(|&&v| v != 0).count();
      let h = b.height() - 4.0;
      pen.read(&lit.to_string(), &format!("of {signals} signals give a one"), x, b.min.y + h, 78.0);
      let mx = b.max.x - 96.0;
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
        pen.fill(mx + i as f32 * 3.0, b.min.y + h - hh, 2.0, hh, c, l);
      }
    }
    1 => {
      pen.cap(
        &format!(
          "{} of {} squares lit · a row a signal · under a block: the gates in it",
          crate::app::values::group(total as u64),
          crate::app::values::group((signals * 32) as u64)
        ),
        x,
        y,
        Ink::ink2(),
      );
      let (_, h) = signal_blocks(pen, d, before, since, x, y + CAP_LINE + 8.0, 2.0, 4, true);
      pen.keys(&[(Ink::ink(), "one for that cell", super::Swatch::Square), (Ink::hot(), "the outputs: the cell, next", super::Swatch::Square)], x, y + CAP_LINE + 8.0 + h + 8.0);
    }
    3 => gate_rows_max(pen, b, d, before, since, got),
    _ => {
      let keys = [
        (Ink::ink(), "one for that cell", super::Swatch::Square),
        (Ink::hot(), "the outputs: the cell, next", super::Swatch::Square),
        (Ink::cool(), "an input", super::Swatch::Square),
      ];
      pen.cap(
        &format!(
          "{} of {} squares lit · the word at x {} to {}, y {}",
          crate::app::values::group(total as u64),
          crate::app::values::group((signals * 32) as u64),
          d.x0,
          d.x0 + 31,
          d.y
        ),
        x,
        y,
        Ink::ink2(),
      );
      let kw = pen.keys_width(&keys);
      pen.keys(&keys, b.max.x - kw, y);
      signal_blocks(pen, d, before, since, x, y + CAP_LINE + 10.0, 4.0, 4, true);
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
  let th = pen.terms(&[GATE, WORD, PLANE, LEVEL, NETWORK], rx, y, rw);
  let para = "A row: the signal's name, how it is made, its value for the word's 32 cells (cell 0 at the left) and for how many of them it is one. The signals stand in the order the engine evaluates them: the 25 inputs first (c, n, e, s, w: the cell and its neighbours, 0 to 4: the plane).";
  let mut py = y + th + 18.0;
  for l in pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, para, rw) {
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

/// `visrule.planes`: the word as its bit-planes, with the neighbour words the network reads.
pub fn bit_planes(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
  let since = pen.now - got.at;
  let (x, y) = (b.min.x, b.min.y);
  let planes = d.net.as_ref().map_or(5, |n| n.out.len() as u32);
  let mono_base = |pen: &Pen, top: f32| pen.baseline(FaceId::VisMono, top, 14.0);
  match step {
    0 => {
      // five rows of 32 bits, a plane a row; how many are one
      let mut ones = 0;
      for k in 0..planes {
        let v = d.plane(k, 0, 0);
        ones += v.count_ones();
        bits(pen, x, y + k as f32 * 5.0, 4.0, 3.0, 4.0, v, true, plane_before(d, before, k, 0, 0), since, zero_plane());
      }
      let cx = x + 128.0 + 12.0;
      pen.cap(&format!("{planes} planes of 32 bits"), cx, y, Ink::ink2());
      pen.cap(&format!("{ones} bits are one"), cx, y + CAP_LINE, Ink::ink2());
    }
    1 => {
      pen.cap("cells", x, y, Ink::ink2());
      let word = d.word().to_vec();
      let wb = before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.up == d.up).map(|b| b.word().to_vec());
      pen.raster(&word, 32, x + 50.0, y + 2.0, 8.0, wb.as_deref(), since);
      let py = y + CAP_LINE + 10.0;
      for k in 0..planes {
        let v = d.plane(k, 0, 0);
        let ry = py + k as f32 * 11.0;
        pen.num(FaceId::VisCap, &format!("plane {k}"), x, ry, 8.0, rgba(Ink::ink2()), 1.0);
        bits(pen, x + 50.0, ry, 8.0, 7.0, 8.0, v, true, plane_before(d, before, k, 0, 0), since, zero_plane());
        let hb = mono_base(pen, ry - 1.0);
        pen.text_at(FaceId::VisMono, FaceId::VisMono, &hex(v), x + 50.0 + 256.0 + 8.0, hb, false, Ink::holo2());
      }
      let cy = py + planes as f32 * 11.0 + 10.0;
      for (k, l) in pen
        .wrap(FaceId::VisCap, FaceId::VisCapNum, "a row a plane: bit i of the word is that bit of cell i's state · at the right the word as the engine holds it", b.width())
        .iter()
        .enumerate()
      {
        pen.cap(l, x, cy + k as f32 * CAP_LINE, Ink::ink2());
      }
    }
    2 => {
      pen.cap("cells", x, y, Ink::ink2());
      let word = d.word().to_vec();
      let wb = before.filter(|b| b.x0 == d.x0 && b.y == d.y && b.up == d.up).map(|b| b.word().to_vec());
      pen.raster(&word, 32, x + 132.0, y + 2.0, 8.0, wb.as_deref(), since);
      // a row a plane and a neighbour: the label, the name, the bits with those coming in at the
      // ends, the word in hexadecimal; the grid's two free columns share the room past their
      // content
      let gy = y + CAP_LINE + 8.0;
      let (canvas_x, hex_x) = (x + 120.0, x + 120.0 + 280.0 + (b.width() - 130.0 - 280.0 - 54.0) / 2.0 + 10.0);
      for k in 0..planes {
        for (j, (nm, dr)) in [("north", -1), ("cell", 0), ("south", 1)].iter().enumerate() {
          let top = gy + k as f32 * 60.2 + 8.0 + j as f32 * 17.4;
          if *dr == 0 {
            pen.cap(&format!("plane {k}"), x, top + 1.2, Ink::ink2());
          }
          let short = if *nm == "cell" { "c".to_string() } else { nm[..1].to_string() };
          pen.cap(&format!("{nm} {short}{k}"), x + 64.0, top + 1.2, Ink::ink3());
          let v = d.plane(k, *dr, 0);
          let cy = top + 3.2;
          bits(pen, canvas_x + 12.0, cy, 8.0, 7.0, 8.0, v, *dr == 0, plane_before(d, before, k, *dr, 0), since, zero_plane());
          if *dr == 0 {
            let l = d.plane(k, 0, -1) >> 31;
            let r = d.plane(k, 0, 1) & 1;
            let side = |on: u32| if on == 1 { rgba(Ink::cool()) } else { zero_plane() };
            let lf = pen.light.factor(if l == 1 { LIT } else { 0.0 }, false, since);
            pen.fill(canvas_x, cy, 7.0, 8.0, side(l), lf);
            let rf = pen.light.factor(if r == 1 { LIT } else { 0.0 }, false, since);
            pen.fill(canvas_x + 33.0 * 8.0 + 8.0, cy, 7.0, 8.0, side(r), rf);
          }
          let hb = mono_base(pen, top - 1.0);
          pen.text_at(FaceId::VisMono, FaceId::VisMono, &hex(v), hex_x, hb, false, Ink::holo2());
        }
      }
      let cy = gy + planes as f32 * 60.2 - 3.0 + 8.0;
      let t = "east and west are the cell's own row moved by one cell: the square at each end is the bit that comes in from the word beside it";
      for (k, l) in pen.wrap(FaceId::VisCap, FaceId::VisCapNum, t, b.width()).iter().enumerate() {
        pen.cap(l, x, cy + k as f32 * CAP_LINE, Ink::ink2());
      }
    }
    _ => bit_planes_max(pen, b, d, before, since, got),
  }
}

/// Bit-planes maximized (step 4): the numbers and the network's 25 inputs at the left, the word as
/// cells and as nine words a plane in the middle, the terms at the right.
fn bit_planes_max(pen: &mut Pen, b: Rect, d: &WordData, before: Option<&WordData>, since: f64, got: &Got) {
  let (x, y) = (b.min.x, b.min.y);
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (lw, rw, rx) = (parts.left.width(), parts.right.width(), parts.right.min.x);
  let planes = d.net.as_ref().map_or(5, |n| n.out.len() as u32);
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
  ly += pen.kv("words a plane", "9", None, x, ly, lw) + 5.0;
  ly += pen.kv("of them the network reads", "5", None, x, ly, lw) + 5.0;
  ly += pen.kv("bytes", &(planes * 9 * 4).to_string(), None, x, ly, lw);
  ly += 18.0;
  ly += pen.h("The 25 inputs of the network", x, ly, lw) + 8.0;
  let mut rows = Vec::new();
  for k in 0..planes {
    let cc = d.plane(k, 0, 0);
    let e = (cc >> 1) | (d.plane(k, 0, 1) << 31);
    let w = (cc << 1) | (d.plane(k, 0, -1) >> 31);
    for (nm, is, v) in [
      (format!("c{k}"), "the word", cc),
      (format!("n{k}"), "the row above", d.plane(k, -1, 0)),
      (format!("e{k}"), "moved east", e),
      (format!("s{k}"), "the row below", d.plane(k, 1, 0)),
      (format!("w{k}"), "moved west", w),
    ] {
      rows.push(vec![super::Td::new(nm), super::Td::dim(is), super::Td::mono(hex(v)), super::Td::new(v.count_ones().to_string())]);
    }
  }
  pen.table(&["input", "is", "word", "ones"], &rows, x, ly, lw);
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
  pen.cap(
    "the word in the middle, the words around it · dim: the corner words, which a rule of von Neumann's neighbourhood does not read",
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
        let corner = dr != 0 && dq != 0;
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
  pen.part(super::Part::Right);
  pen.terms(
    &[
      PLANE,
      WORD,
      NEIGHBOURS,
      ("Input", "A word the network reads: plane k of the cell (c), of the row above (n) and below (s), and of the cell's own row moved one cell east (e) and west (w)."),
    ],
    rx,
    y,
    rw,
  );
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
fn net_picture(pen: &mut Pen, d: &WordData, got: &Got, key: usize, scale: f32, x: f32, y: f32, since: f64, rule: &str) {
  let Some(info) = d.net.clone() else { return };
  let ages = got.derived.as_ref().and_then(|a| a.downcast_ref::<crate::app::visuals::WordKept>()).map(|k| &k.ages).filter(|a| a.at == (d.x0, d.y));
  let band = |s: usize| super::net::band(d.trace[s]);
  let nu = |s: usize| ages.is_some_and(|a| a.nu.get(s).copied().unwrap_or(false));
  let side = Side::Bits(&d.trace);
  let o = d.up * 32;
  let rows = (!d.next.is_empty()).then(|| (&d.now[o..o + 32], &d.next[o..o + 32]));
  draw_net(pen, &info, rule, key, scale, x, y, since, &band, &nu, side, rows);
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
  scale: f32,
  x: f32,
  y: f32,
  since: f64,
  band: &dyn Fn(usize) -> usize,
  nu: &dyn Fn(usize) -> bool,
  side: Side,
  rows: Option<(&[u8], &[u8])>,
) {
  let g = super::net::geo(info, rule, key, scale);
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
  let key_s = format!("{rule} {key} {scale} {} {} {}", x, y, pen.ppp);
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
  let groups = ["cell", "N", "E", "S", "W"];
  let per = (g.in_y.len() / groups.len()).max(1);
  for (gi, lab) in groups.iter().enumerate() {
    let (Some(&y0), Some(&y1)) = (g.in_y.get(gi * per), g.in_y.get(gi * per + per - 1)) else { continue };
    let bx = g.mx - if full { 34.0 } else { 6.0 };
    pen.fill(x + bx - 3.0, y + y0 - hh, 3.0, 1.0, tick, 1.0);
    pen.fill(x + bx - 3.0, y + y0 - hh, 1.0, y1 - y0 + 2.0 * hh, tick, 1.0);
    pen.fill(x + bx - 3.0, y + y1 + hh - 1.0, 3.0, 1.0, tick, 1.0);
    pen.text_at(face, face, lab, x + bx - 8.0, y + (y0 + y1) / 2.0 + 3.5, true, Ink::ink2());
    if full {
      for k in 0..per {
        if let (Some(&yy), Some(n)) = (g.in_y.get(gi * per + k), info.names.get(gi * per + k)) {
          pen.text_at(FaceId::VisCap, FaceId::VisCap, n, x + g.mx - 8.0, y + yy + 3.5, true, Ink::ink3());
        }
      }
    }
  }
  let oy_min = g.out_y.iter().copied().fold(f32::MAX, f32::min);
  let label = if small { "the cell, next" } else { "the cell, next: a row a bit-plane" };
  pen.text_at(face, face, label, x + g.ox, y + oy_min - if small { 8.0 } else { 12.0 * u.min(1.4) }, false, Ink::ink2());
  if full {
    for (k, &oy) in g.out_y.iter().enumerate() {
      pen.text_at(FaceId::VisCap, FaceId::VisCapNum, &format!("o{k}"), x + g.ox + mat + 8.0, y + oy + 3.5, false, Ink::ink3());
    }
    // the levels, under the graph
    let mut xs: HashMap<usize, f32> = HashMap::new();
    for j in 0..info.gates.len() {
      xs.entry(g.level[info.n_in + j]).or_insert(g.pos[info.n_in + j].0);
    }
    for l in [1usize, 10, 20, 30, 40, 50, 60, 70, 80] {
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
    if let Some(why) = &d.why {
      pen.cap(why, x, y, Ink::ink3());
    }
    return;
  };
  let rule = d.net.as_ref().map_or_else(|| "the rule".to_string(), |n| n.rule.clone());
  let gates_lit = d.trace[n.n_in..].iter().filter(|&&v| v != 0).count();
  let changes = d.changes();
  match step {
    0 => {
      // the reading; the word now and next as two strips of pixels at the right, each beside its
      // name on a row of 12, five apart, four over the row's foot (the row as tall as the reading)
      let bottom = b.min.y + 34.0;
      pen.read(&gates_lit.to_string(), &format!("of {} gates give a one for a cell", n.gates.len()), x, bottom, 84.0);
      let o = d.up * 32;
      let sx = b.max.x - 64.0;
      let now = d.now[o..o + 32].to_vec();
      let next = if d.next.is_empty() { vec![0; 32] } else { d.next[o..o + 32].to_vec() };
      for (j, (lab, cells)) in [("now", &now), ("next", &next)].iter().enumerate() {
        let mid = bottom - 4.0 - 6.0 - (1 - j) as f32 * (CAP_LINE + 5.0);
        let lw = pen.width(FaceId::VisCap, lab, 0.0);
        pen.cap(lab, sx - 6.0 - lw, mid - CAP_LINE / 2.0, Ink::ink3());
        pen.raster(cells, 32, sx, mid - 1.0, 2.0, None, since);
        if j == 1 {
          for i in 0..32 {
            if now[i] != next[i] && next[i] != 0 {
              let c = pen.palette.get(next[i] as usize).copied().unwrap_or([255; 4]);
              let f = pen.light.factor(PEAK, false, since);
              pen.fill(sx + i as f32 * 2.0, mid - 1.0, 2.0, 2.0, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0], f);
            }
          }
        }
      }
    }
    1 => {
      net_picture(pen, d, got, 0, 1.0, x, y, since, &rule);
      let ly = y + 170.0 + 8.0;
      pen.cap(&about(d, &rule), x, ly, Ink::ink2());
      let mid = format!("{changes} of 32 cells change");
      let right = "lit by how many of the 32 cells give a one";
      let rw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, right);
      let aw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &about(d, &rule));
      let mw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &mid);
      let space = (b.width() - aw - mw - rw) / 2.0;
      pen.cap(&mid, x + aw + space, ly, Ink::ink2());
      pen.cap(right, b.max.x - rw, ly, Ink::ink3());
    }
    3 => network_max(pen, b, d, got, since, &rule),
    _ => {
      net_picture(pen, d, got, 1, 1.0, x, y, since, &rule);
      let ly = y + 268.0 + 10.0;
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
    ("inputs: 5 planes × 5 cells", n.n_in.to_string()),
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
  let under = row_h + 18.0 + 18.0 + CAP_LINE;
  let scale = (parts.mid.width() / p.w).min((parts.mid.height() - under) / p.h).min(1.0);
  let mw = (p.w * scale).floor();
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
  net_picture(pen, d, got, 2, scale, mx, py, since, rule);
  let mut extra = Vec::new();
  let mut kstyles = Vec::new();
  kind_keys(pen, &n, mx + mw, cy, &mut extra, &mut kstyles);
  if let Some(nr) = pen.net.as_mut() {
    nr.extra.extend(extra);
    nr.styles.extend(kstyles);
  }
  let cap_y = py + (p.h * scale).floor() + 18.0;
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
  let th = pen.terms(&[NETWORK, GATE, WORD, PLANE, LEVEL, NEIGHBOURS], rx, y, rw);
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
