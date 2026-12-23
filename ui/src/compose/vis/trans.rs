//! The rule's table as a visual (ui/spec.html, Visuals: the rule as a circuit; `visrule.transitions`),
//! drawn as its drawing draws it (`ui/tools/vis/rule.js`): a row a transition, in each of its columns a
//! mark for every state the cell there may have, in that state's colour. The row the cell under the
//! cursor takes in this generation is lit, and at the right a bar a row says how many of the cells in
//! view take it. The rows and which of them holds a neighbourhood are the library's
//! (`Rule::transitions`, `Transitions::row_of`).

use std::hash::{Hash, Hasher};

use egui::{pos2, vec2, Rect, Vec2};
use ghl::rule::{Next, Transition, Transitions};

use super::{
  marks::{Lattice, Reading, Thing},
  of, rgba,
  rule::{cell_name, neighbours_term, own, pos_name, state_no, state_words, terms_of, GENERATION, GRID},
  Brush, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::{
  app::{values::group, visuals::Got},
  compose::{chrome::FaceId, theme::Ink},
  terms::{TRANSITION, VARIABLE},
  vis::{Around, RowsData, RowsTaken, WordData},
  vis_set,
};

/// The room of the columns' names over the table.
const HEADS: f32 = CAP_LINE + 2.0;
/// The room at the table's left for the rows the word's cells take, and between the table and the bars.
const TICK: f32 = 12.0;
const BARS: f32 = 12.0;
/// How strong the rows that the cell does not take are drawn: they are the ground the one it takes
/// stands out of.
const DIM: f32 = 0.42;
/// The plate they are drawn on, for a map's pixels are drawn whole.
const PLATE: [f32; 3] = [12.0, 18.0, 32.0];

/// How a table is laid out in a room: a column for each cell of the neighbourhood, a strip of it a
/// state, and one for the new state; a line a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
  /// the points a strip is wide, and a line high
  pub sw: f32,
  pub rh: f32,
  /// the states a strip stands for, and the rows a line: one, where the room has a point for each
  pub ks: usize,
  pub kr: usize,
  /// the strips of a column, those between two, and those of the new state's
  pub strips: usize,
  pub gap: usize,
  pub new: usize,
  pub cols: usize,
  pub lines: usize,
}

impl Grid {
  /// The largest layout of a table of `rows` rows for a rule of `states` states whose rows name `cols`
  /// cells that `room` holds: whole points a state and a row; where there are more of them than points,
  /// as few to a point as may be.
  pub fn fit(states: usize, cols: usize, rows: usize, room: Vec2) -> Grid {
    let (states, cols, rows) = (states.max(1), cols.max(1), rows.max(1));
    let between = (room.x * 0.014).clamp(5.0, 24.0);
    let mut g = Grid { sw: 1.0, rh: 1.0, ks: 1, kr: 1, strips: states, gap: 1, new: 1, cols, lines: rows };
    'fits: loop {
      g.strips = states.div_ceil(g.ks);
      for sw in [16.0, 12.0, 10.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0f32] {
        g.sw = sw;
        g.gap = (between / sw).round().max(1.0) as usize;
        g.new = ((between * 1.6) / sw).round().max(1.0) as usize;
        if g.size().x <= room.x {
          break 'fits;
        }
      }
      if g.strips == 1 {
        break;
      }
      g.ks += 1;
    }
    g.kr = ((rows as f32 / room.y.max(1.0)).ceil() as usize).max(1);
    g.lines = rows.div_ceil(g.kr);
    g.rh = [12.0, 10.0, 8.0, 6.0, 5.0, 4.0, 3.0, 2.0].into_iter().find(|h| rows as f32 * h <= room.y).unwrap_or(1.0);
    g
  }
  /// Where column `p` begins, the one after the last being the new state's; and how wide one is.
  pub fn col_x(&self, p: usize) -> f32 {
    (p * (self.strips + self.gap)) as f32 * self.sw
  }
  pub fn col_w(&self) -> f32 {
    self.strips as f32 * self.sw
  }
  fn across(&self) -> usize {
    self.cols * (self.strips + self.gap) + self.new
  }
  pub fn size(&self) -> Vec2 {
    vec2(self.across() as f32 * self.sw, self.lines as f32 * self.rh)
  }
  /// How high a row's marks are: lines of three points and more stand a point apart.
  fn mark_h(&self) -> f32 {
    if self.rh > 2.0 {
      self.rh - 1.0
    } else {
      self.rh
    }
  }
  /// The rows of a line, and the states of a strip.
  fn rows(&self, line: usize, of: usize) -> std::ops::Range<usize> {
    line * self.kr..((line + 1) * self.kr).min(of)
  }
  fn states(&self, strip: usize, of: usize) -> std::ops::Range<usize> {
    strip * self.ks..((strip + 1) * self.ks).min(of)
  }
}

/// What is drawn of: the table, the cell and what its word's cells take, the rows of the cells in view.
struct Shown<'a> {
  d: &'a WordData,
  k: &'a RowsTaken,
  t: &'a Transitions,
  /// counted beside the run, where that is done
  view: Option<&'a RowsData>,
  /// the cell's states with those round it, in the table's order, and its state one generation on
  cells: Around,
  next: u8,
}

impl<'a> Shown<'a> {
  fn cols(&self) -> usize {
    self.t.order().len()
  }
  fn cell(&self) -> (i64, i64) {
    (self.d.x0 + self.k.cell as i64, self.d.y)
  }
  /// The cell that stands at place `p` of the neighbourhood.
  fn cell_at(&self, p: usize) -> (i64, i64) {
    let ((x, y), (dx, dy)) = (self.cell(), self.t.order()[p].offset());
    (x + dx as i64, y + dy as i64)
  }
  /// The place in the neighbourhood of the cell that lies on the row's position `p`: that place itself,
  /// but where the table's symmetries hold the neighbourhood turned.
  fn place(&self, p: usize) -> usize {
    self.k.at.map_or(p, |at| at[p] as usize)
  }
  fn turned(&self) -> bool {
    (0..self.cols()).any(|p| self.place(p) != p)
  }
  /// The cells in view that take row `r`.
  fn count(&self, r: usize) -> Option<u64> {
    self.view.and_then(|v| v.counts.get(r).copied())
  }
}

/// A place of a row as the file writes it: a state, or a variable's name.
fn field(row: &Transition, p: usize) -> String {
  let f = &row.cells[p];
  f.var.clone().unwrap_or_else(|| f.states.iter().next().map_or_else(|| "–".into(), |s| s.to_string()))
}

/// A row as the file writes it, and the state it gives.
fn written(t: &Transitions, r: usize) -> String {
  let row = &t.rows[r];
  let cells: Vec<String> = (0..row.cells.len()).map(|p| field(row, p)).collect();
  format!("{}  gives {}", cells.join(" "), gives(row))
}

/// The same among a reading's words.
fn said_as(t: &Transitions, r: usize) -> String {
  written(t, r).replace("  ", " ")
}

/// The new state a row gives, as the file writes it.
fn gives(row: &Transition) -> String {
  match row.next {
    Next::State(s) => s.to_string(),
    Next::Same(p) => field(row, p),
  }
}

/// A row's number as the file's first is 1.
fn row_no(r: usize) -> String {
  format!("row {}", group(r as u64 + 1))
}

/// What a place of the neighbourhood is called: the cell itself, or where its neighbour is.
fn place_name(p: ghl::Pos) -> &'static str {
  if p == ghl::Pos::C {
    "the cell"
  } else {
    pos_name(p)
  }
}

/// The same in a sentence.
fn place_words(p: ghl::Pos) -> String {
  if p == ghl::Pos::C {
    "the cell itself".into()
  } else {
    format!("its neighbour to the {}", pos_name(p))
  }
}

/// The colour a state is marked in: its own, the empty state's a line of the chrome.
fn colour_of(pen: &Pen, s: usize) -> [f32; 4] {
  match s {
    0 => rgba(Ink::chrome2()),
    s => pen.palette.get(s).map_or([1.0; 4], |p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0]),
  }
}

/// A state as a cell drawn `size` points square on black, in a line of the grid's.
fn state_cell(ink: &mut Brush, size: u32, s: u8, x: f32, y: f32, light: f32) {
  let n = size as f32;
  ink.fill(x, y, n + 2.0, n + 2.0, rgba(GRID), 1.0);
  ink.ground(x + 1.0, y + 1.0, n, n);
  if s != 0 {
    ink.icon(size, s, x + 1.0, y + 1.0, light, 1.0);
  }
}

/// An arrow of a point's line, eleven long, its middle at `(x, y)`: from what a cell is to what it
/// becomes.
fn arrow(pen: &mut Pen, x: f32, y: f32) {
  let c = rgba(Ink::ink3());
  pen.plain(Plain::Join, |ink| {
    ink.fill(x - 5.0, y, 10.0, ink.hair(), c, 1.0);
    for k in 1..=3 {
      let k = k as f32;
      ink.fill(x + 5.0 - k, y - k, ink.hair(), ink.hair(), c, 1.0);
      ink.fill(x + 5.0 - k, y + k, ink.hair(), ink.hair(), c, 1.0);
    }
  });
}

/// One cell of the neighbourhood as a mark.
fn cell_reading(s: &Shown, p: usize) -> Reading {
  let (x, y) = s.cell_at(p);
  let v = Reading::of(state_words(s.cells[p]), cell_name(x, y));
  match (p, s.k.row()) {
    (0, Some(r)) => v.against(format!("{} one generation on, by {} of the rule's table", state_no(s.next), row_no(r))),
    (0, None) => v.against("the same one generation on: no row of the rule's table holds it"),
    _ => v.against(format!("{} of the cell read", place_words(s.t.order()[p]).trim_start_matches("its "))),
  }
}

/// The cell one generation on, as a mark.
fn next_reading(s: &Shown) -> Reading {
  let (x, y) = s.cell();
  Reading::of(state_words(s.next), format!("{}, one generation on", cell_name(x, y))).against(if s.next == s.cells[0] {
    "the same as now".to_string()
  } else {
    format!("{} now", state_no(s.cells[0]))
  })
}

/// How many of the cells in view take a line's rows, as a bar's length of `w`.
fn bar_len(n: u64, all: u64, w: f32, linear: bool) -> f32 {
  if n == 0 {
    return 0.0;
  }
  let f = if linear { n as f64 / all.max(1) as f64 } else { (1.0 + n as f64).log10() / (1.0 + all as f64).log10().max(1e-9) };
  (f as f32 * w).round().max(1.0)
}

/// The most the bars' scale goes to: every cell in view on a logarithmic scale, the most that take one
/// row on a linear one.
fn bars_most(v: &RowsData, linear: bool) -> u64 {
  if linear {
    v.counts.iter().copied().max().unwrap_or(0)
  } else {
    (v.w * v.h) as u64
  }
}

/// The columns' names over the table: whole where they fit over their columns, else short.
fn heads(pen: &mut Pen, s: &Shown, g: &Grid, x: f32, y: f32, face: FaceId) {
  let room = g.col_w() + g.gap as f32 * g.sw - 4.0;
  let fits = |pen: &Pen, t: &str| pen.width(face, t, 0.0) <= room;
  let whole = s.t.order().iter().all(|&p| fits(pen, place_name(p)));
  for (p, &pos) in s.t.order().iter().enumerate() {
    let short = if pos == ghl::Pos::C { "C".to_string() } else { pos.name().to_uppercase() };
    let name = if whole { place_name(pos).to_string() } else { short };
    if fits(pen, &name) {
      let c = if p == 0 { Ink::ink2() } else { Ink::ink3() };
      pen.line(face, face, &name, x + g.col_x(p), y, CAP_LINE, rgba(c), 1.0);
    }
  }
  pen.line(face, face, "gives", x + g.col_x(g.cols), y, CAP_LINE, rgba(Ink::ink3()), 1.0);
}

/// The table at `(x, y)`: its marks dim, the row the cell takes in full and lit, at its left the rows
/// the word's cells take, at its right the bars of the cells in view, `bars` wide.
#[allow(clippy::too_many_arguments, reason = "the table, where it stands and what is beside it")]
fn table(pen: &mut Pen, s: &Shown, g: &Grid, x: f32, y: f32, tick: f32, bars: f32, since: f64) {
  let (rows, states, size) = (s.t.rows.len(), s.t.states as usize, g.size());
  let name = |l: usize| {
    let r = g.rows(l, rows);
    if r.len() == 1 {
      row_no(r.start)
    } else {
      format!("rows {} to {}", group(r.start as u64 + 1), group(r.end as u64))
    }
  };
  let whole = |l: usize| {
    let r = g.rows(l, rows);
    if r.len() == 1 {
      said_as(s.t, r.start)
    } else {
      format!("{} rows a line of the drawing", r.len())
    }
  };
  // the columns' ground, and the table on it: made once a layout, whatever the cells do
  pen.plain(Plain::Ground, |ink| {
    for p in 0..g.cols {
      ink.fill(x + g.col_x(p), y, g.col_w(), size.y, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.07], 1.0);
    }
  });
  // (as marks: a state at a place of a row, and what the row gives; one picture has them all, drawn with
  // the last of them)
  for (p, &pos) in s.t.order().iter().enumerate() {
    let l = Lattice::new(x + g.col_x(p), y, g.sw, g.rh, g.strips, g.lines).marked(g.sw, g.mark_h());
    let read = |k: usize, l: usize| {
      let on: Vec<usize> = g.states(k, states).filter(|&v| s.t.rows[g.rows(l, rows)].iter().any(|r| r.cells[p].states.contains(v as u8))).collect();
      let what = match on.as_slice() {
        [] => return None,
        [v] => state_words(*v as u8),
        v => format!("states {} to {}", v[0], v[v.len() - 1]),
      };
      Some(Reading::of(what, format!("one that {} may have, in {}", place_words(pos), name(l))).against(whole(l)))
    };
    pen.marks(l, &|_, _| None, &read, |_| {});
  }
  let mut h = std::hash::DefaultHasher::new();
  ("transitions", &s.k.rule, rows, states, &s.t.symmetries, g.strips, g.gap, g.new, g.lines, g.rh.to_bits(), &*pen.palette).hash(&mut h);
  let colours: Vec<[u8; 3]> = (0..states)
    .map(|v| {
      let c = colour_of(pen, v);
      [0, 1, 2].map(|k| (c[k] * 255.0 * DIM + PLATE[k] * (1.0 - DIM)).round() as u8)
    })
    .collect();
  let ground = [0, 1, 2].map(|k| ([150.0, 178.0, 214.0][k] * DIM + PLATE[k] * (1.0 - DIM)).round() as u8);
  let (w, rh, mh) = (g.across(), g.rh as usize, g.mark_h() as usize);
  let build = |px: &mut [u8]| {
    px.fill(0);
    let code = super::map_code(0, false);
    let mut line = vec![[0u8; 4]; w];
    for l in 0..g.lines {
      line.fill([0; 4]);
      for row in &s.t.rows[g.rows(l, rows)] {
        for (p, f) in row.cells.iter().enumerate() {
          for k in 0..g.strips {
            if let Some(v) = g.states(k, states).find(|&v| f.states.contains(v as u8)) {
              let c = colours[v];
              line[p * (g.strips + g.gap) + k] = [c[0], c[1], c[2], code];
            }
          }
        }
        let c = match row.next {
          Next::State(v) => colours.get(v as usize).copied().unwrap_or(ground),
          Next::Same(_) => ground,
        };
        // (a state that is one of the row's own: a line in the middle of its column)
        let at = g.cols * (g.strips + g.gap);
        let mid = matches!(row.next, Next::Same(_)).then_some(g.new / 2);
        for k in (0..g.new).filter(|&k| mid.is_none_or(|m| m == k)) {
          line[at + k] = [c[0], c[1], c[2], code];
        }
      }
      for q in 0..mh.min(rh) {
        let o = (l * rh + q) * w * 4;
        for (k, c) in line.iter().enumerate() {
          px[o + 4 * k..o + 4 * k + 4].copy_from_slice(c);
        }
      }
    }
  };
  let l = Lattice::new(x + g.col_x(g.cols), y, g.new as f32 * g.sw, g.rh, 1, g.lines).marked(g.new as f32 * g.sw, g.mark_h());
  let read = |_: usize, l: usize| {
    let r = g.rows(l, rows);
    let what = match s.t.rows[r.start].next {
      _ if r.len() > 1 => format!("{} rows", r.len()),
      Next::State(v) => state_words(v),
      Next::Same(0) => "its own state".to_string(),
      Next::Same(p) => format!("the state of {}", place_words(s.t.order()[p])),
    };
    Some(Reading::of(what, format!("what {} gives the cell", name(l))).against(whole(l)))
  };
  pen.marks(l, &|_, _| None, &read, |ink| ink.map_scaled(h.finish(), w as u32, (g.lines * rh) as u32, x, y, g.sw, 1.0, 1.0, build));
  // the rows that the word's other cells take, at the left
  let mut lines: Vec<usize> = s.k.rows.iter().flatten().map(|&r| r as usize / g.kr).collect();
  lines.sort_unstable();
  let taken = lines.len();
  let own = s.k.row().map(|r| r / g.kr);
  for same in lines.chunk_by(|a, b| a == b).filter(|c| Some(c[0]) != own) {
    let (l, n) = (same[0], same.len());
    let (ty, th) = (y + l as f32 * g.rh, g.mark_h());
    let read = || {
      let cells = if n == 1 { "1 cell".to_string() } else { format!("{n} cells") };
      Reading::of(cells, format!("of the word under the cursor, that {} {}", if n == 1 { "takes" } else { "take" }, name(l)))
        .against(format!("of the {taken} of it that a row holds · {}", whole(l)))
    };
    pen.mark(Rect::from_min_size(pos2(x - tick, ty), vec2(tick - 6.0, th)), read, |ink| ink.fill(x - tick, ty, tick - 6.0, th, rgba(Ink::ink3()), 1.0));
  }
  // how many of the cells in view take each
  if let Some(v) = s.view.filter(|_| bars > 0.0) {
    let linear = pen.opt(&vis_set::T_BARS) == 1;
    let most = bars_most(v, linear);
    let count = |l: usize| v.counts[g.rows(l, rows)].iter().sum::<u64>();
    let l = Lattice::new(x + size.x + BARS, y, bars, g.rh, 1, g.lines).marked(bars, g.mark_h());
    let read = |_: usize, l: usize| {
      Some(Reading::of(format!("{} cells", group(count(l))), format!("in view that take {}", name(l))).against(format!(
        "of the {} in view · {}",
        group((v.w * v.h) as u64),
        whole(l)
      )))
    };
    pen.marks(l, &|_, _| None, &read, |ink| {
      for l in 0..g.lines {
        let c = if Some(l) == own { rgba(Ink::glow()) } else { rgba(Ink::chrome()) };
        ink.fill(x + size.x + BARS, y + l as f32 * g.rh, bar_len(count(l), most, bars, linear), g.mark_h(), c, 1.0);
      }
    });
  }
  // the row the cell takes, in full: lit, at the peak where the cell has just come to it
  let Some(r) = s.k.row() else { return };
  let (ry, rh) = (y + (r / g.kr) as f32 * g.rh, g.mark_h().max(2.0));
  let lit = pen.falling(0.5, s.k.moved(), since);
  // (over the same row dim, whose marks read it)
  pen.plain(Plain::Over, |ink| {
    ink.fill(x, ry - 1.0, size.x, rh + 2.0, [4.0 / 255.0, 7.0 / 255.0, 11.0 / 255.0, 1.0], 1.0);
    for (p, f) in s.t.rows[r].cells.iter().enumerate() {
      for k in 0..g.strips {
        if let Some(v) = g.states(k, states).find(|&v| f.states.contains(v as u8)) {
          let c = colour_of(ink, v);
          ink.fill(x + g.col_x(p) + k as f32 * g.sw, ry, g.sw, rh, c, lit);
        }
      }
    }
    let c = colour_of(ink, s.next as usize);
    ink.fill(x + g.col_x(g.cols), ry, g.new as f32 * g.sw, rh, c, lit);
  });
  let read = || Reading::of(row_no(r), "the one the cell under the cursor takes in this generation").against(said_as(s.t, r));
  pen.mark(Rect::from_min_size(pos2(x - tick, ry), vec2(tick - 3.0, rh)), read, |ink| ink.fill(x - tick, ry, tick - 3.0, rh, rgba(Ink::glow()), lit));
}

/// The cell and those round it, each under the column of the row's position it lies on: its state's icon
/// and number (and, where the row holds them turned, which neighbour it is), and what the row asks of it;
/// the state the cell has next under the last. `w`: what there is from `x` on. Its height.
fn blocks(pen: &mut Pen, s: &Shown, g: &Grid, x: f32, y: f32, w: f32, big: bool) -> f32 {
  let size = if big { 31 } else { 15 };
  let (n, col) = (size as f32 + 2.0, g.col_w() + g.gap as f32 * g.sw - 8.0);
  let row = s.k.row().map(|r| &s.t.rows[r]);
  let (states, turned) = (s.t.states as usize, s.turned());
  // (maximized, the states its row asks for as large as the column holds them)
  let strip = big && g.ks == 1 && g.sw >= 8.0;
  // what the row asks of each place: by the variable's name too where every place has the room for its
  let asks = |p: usize, named: bool| {
    row.map(|r| &r.cells[p]).map(|f| match (f.states.len(), f.var.as_ref().filter(|_| named)) {
      (1, _) => "this state alone".to_string(),
      (k, Some(v)) => format!("{v}: any of {k} states"),
      (k, None) => format!("any of {k} states"),
    })
  };
  let top = if strip { g.sw + 10.0 } else { 0.0 };
  let (face, nums) = if big { (FaceId::VisBody, FaceId::VisBodyNum) } else { (FaceId::VisCap, FaceId::VisCapNum) };
  let line = if big { super::BODY_LINE } else { CAP_LINE };
  let room = col - n - 6.0;
  let named = (0..g.cols).all(|p| asks(p, true).is_none_or(|t| pen.line_width(face, nums, &t) <= room));
  let beside = (0..g.cols).all(|p| asks(p, false).is_none_or(|t| pen.line_width(face, nums, &t) <= room));
  for p in 0..g.cols {
    let bx = x + g.col_x(p);
    let q = s.place(p);
    let st = s.cells[q];
    let at = s.cell_at(q);
    if let Some(f) = row.map(|r| &r.cells[p]).filter(|_| strip) {
      let c = pen.cell_px(g.sw - 1.0);
      for v in 0..states {
        let on = f.states.contains(v as u8);
        let vx = bx + v as f32 * g.sw;
        let read = || {
          let of = s.k.row().map_or_else(String::new, |r| format!(", in {}", row_no(r)));
          let what = if on { "one that" } else { "none that" };
          Reading::of(state_words(v as u8), format!("{what} {} may have{of}", place_words(s.t.order()[q]))).against(format!("{} now", state_no(st)))
        };
        pen.mark(Rect::from_min_size(pos2(vx, y), vec2(c as f32, c as f32)), read, |ink| {
          if v == 0 {
            let mut c0 = rgba(Ink::chrome2());
            c0[3] *= if on { 1.0 } else { 0.25 };
            ink.fill(vx, y, c as f32, c as f32, c0, 1.0);
          } else {
            ink.icon(c, v as u8, vx, y, 1.0, if on { 1.0 } else { 0.16 });
          }
        });
      }
      let lit = pen.light.at(0.5);
      pen.plain(Plain::Over, |ink| ink.frame_round(bx + st as f32 * g.sw, y, c as f32, c as f32, rgba(Ink::glow()), lit));
    }
    let by = y + top;
    let r = Rect::from_min_size(pos2(bx, by), vec2(n, n));
    if n > col {
      continue;
    }
    pen.mark(r, of(Thing::Cell(at.0, at.1), || cell_reading(s, q)), |ink| state_cell(ink, size, st, bx, by, 1.0));
    let wx = bx + n + 6.0;
    let which = if turned && q > 0 { format!("{}: ", s.t.order()[q].name().to_uppercase()) } else { String::new() };
    let name = [format!("{which}{}", state_no(st)), format!("{which}{st}"), st.to_string()].into_iter().find(|t| pen.line_width(face, nums, t) <= room);
    let ask = asks(p, named).filter(|t| beside || pen.line_width(face, nums, t) <= col);
    let two = beside && ask.is_some();
    let ty = if !two {
      by + (n - line) / 2.0
    } else if big {
      by + (n - 2.0 * line - 2.0) / 2.0
    } else {
      by - 1.0
    };
    if let Some(t) = name {
      pen.line(face, nums, &t, wx, ty, line, rgba(Ink::ink()), 1.0);
    }
    // (beside the cell under its state, or where a column is too narrow for that, under the cell)
    if let Some(t) = ask {
      let (ax, ay) = if beside { (wx, ty + line + if big { 2.0 } else { -2.0 }) } else { (bx, by + n + 2.0) };
      pen.line(face, nums, &t, ax, ay, line, rgba(Ink::ink3()), 1.0);
    }
  }
  // what it becomes
  let (bx, by) = (x + g.col_x(g.cols), y + top);
  let changed = s.next != s.cells[0];
  let light = if changed { pen.light.at(0.5) } else { 1.0 };
  pen.mark(Rect::from_min_size(pos2(bx, by), vec2(n, n)), of(Thing::Cell(s.cell().0, s.cell().1), || next_reading(s)), |ink| state_cell(ink, size, s.next, bx, by, light));
  if changed {
    pen.plain(Plain::Over, |ink| ink.frame(bx, by, n, n, rgba(Ink::hot()), 1.0));
  }
  let what = if changed { "it changes" } else { "it stays" };
  // (nothing stands at its right under the table but the bars' foot: as wide as `w` is what is left)
  let room = w - g.col_x(g.cols) - n - 6.0;
  let whole = [state_no(s.next), what.to_string()].iter().all(|t| pen.line_width(face, nums, t) <= room);
  if whole {
    let (ty, by2) = if big { (by + 1.0, by + line + 3.0) } else { (by - 1.0, by - 1.0 + line - 2.0) };
    pen.line(face, nums, &state_no(s.next), bx + n + 6.0, ty, line, rgba(Ink::ink()), 1.0);
    pen.line(face, nums, what, bx + n + 6.0, by2, line, rgba(Ink::ink3()), 1.0);
  } else if pen.line_width(face, nums, &s.next.to_string()) <= room {
    pen.line(face, nums, &s.next.to_string(), bx + n + 6.0, by + (n - line) / 2.0, line, rgba(Ink::ink()), 1.0);
  }
  top + n + if big { 0.0 } else { 2.0 + CAP_LINE }
}

/// The cell at the generations fetched before (`RowsTaken::before`), under the table: a line each, the
/// newest on top, in every column a mark at the state the cell there had, in its colour. In `h` with
/// its caption under it; nothing where that holds fewer than three lines. Its height.
fn before(pen: &mut Pen, s: &Shown, g: &Grid, x: f32, y: f32, h: f32) -> f32 {
  if !pen.on(&vis_set::T_BEFORE) {
    return 0.0;
  }
  let lh = 3.0;
  let lines = ((h - 6.0 - CAP_LINE) / lh).floor().max(0.0) as usize;
  if lines < 3 {
    return 0.0;
  }
  let shown: Vec<&(u64, Around, Option<u32>, u8)> = s.k.before.iter().rev().take(lines).collect();
  pen.plain(Plain::Ground, |ink| {
    for p in 0..g.cols {
      ink.fill(x + g.col_x(p), y, g.col_w(), lines as f32 * lh, [108.0 / 255.0, 141.0 / 255.0, 224.0 / 255.0, 0.07], 1.0);
    }
  });
  let mw = g.sw.max(2.0);
  let nw = g.new as f32 * g.sw;
  for (l, (gen, cells, row, next)) in shown.iter().enumerate() {
    let ly = y + l as f32 * lh;
    let age = 1.0 - 0.4 * l as f32 / lines as f32;
    let put = |pen: &mut Pen, x: f32, w: f32, v: u8, name: &dyn Fn() -> String| {
      let r = Rect::from_min_size(pos2(x, ly), vec2(w, lh - 1.0));
      let read = || Reading::of(state_words(v), name()).against(row.map_or_else(|| "no row of the table held it".to_string(), |r| format!("{} held it", row_no(r as usize))));
      let c = colour_of(pen, v as usize);
      pen.mark(r, read, |ink| ink.fill(x, ly, w, lh - 1.0, [c[0] * age, c[1] * age, c[2] * age, c[3]], 1.0));
    };
    for (p, &v) in cells[..g.cols].iter().enumerate() {
      let at = x + g.col_x(p) + (v as usize / g.ks) as f32 * g.sw;
      put(pen, at, mw, v, &|| format!("{} at generation {}", place_name(s.t.order()[p]), group(*gen)));
    }
    put(pen, x + g.col_x(g.cols), nw, *next, &|| format!("the cell at generation {}", group(gen.saturating_add(1))));
  }
  let long = match (shown.first(), shown.last()) {
    (Some(a), Some(b)) if shown.len() > 1 => format!("the cell and those round it at the generations fetched before, newest on top: generation {} to {}", group(a.0), group(b.0)),
    _ => "the cell and those round it at the generations fetched before, newest on top".to_string(),
  };
  let w = g.size().x;
  let t =
    [long.as_str(), "the cell and those round it before, newest on top", "before, newest on top"].into_iter().find(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= w);
  if let Some(t) = t {
    pen.cap(t, x, y + lines as f32 * lh + 6.0, Ink::ink3());
  }
  lines as f32 * lh + 6.0 + CAP_LINE
}

/// The row the cell takes, in a line: its number, how the file writes it, and how many of the cells in
/// view take it, as much of that as `w` holds.
fn said(pen: &mut Pen, s: &Shown, x: f32, y: f32, w: f32) {
  let (name, text) = match s.k.row() {
    Some(r) => (row_no(r), written(s.t, r)),
    None => ("no row".to_string(), "holds the cell: it keeps its state".to_string()),
  };
  let n = pen.cap(&name, x, y, Ink::ink());
  let count = match (s.k.row(), s.view) {
    (Some(r), Some(_)) => s.count(r).map(|n| format!("{} cells in view take it", group(n))),
    (None, Some(v)) => Some(format!("so do {} of the cells in view", group(v.none))),
    _ => None,
  };
  let turned = s.turned().then(|| format!("turned, by the table's {}", s.t.symmetries));
  let cw = count.as_ref().map_or(0.0, |c| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, c));
  let mono = s.k.row().is_some();
  // (the row first: the count is said beside it where that leaves it room, its numbers cut if need be)
  let holds = |room: f32| room >= 80.0 && (!mono || pen.width(FaceId::VisMono, &pen.cut_to(FaceId::VisMono, &text, room), 0.0) <= room);
  let count = count.filter(|_| holds(w - n - 10.0 - cw - 14.0));
  let mut room = w - n - 10.0 - if count.is_some() { cw + 14.0 } else { 0.0 };
  let tw = turned.as_ref().map_or(0.0, |t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t));
  let turned = turned.filter(|_| holds(room - tw - 14.0));
  if turned.is_some() {
    room -= tw + 14.0;
  }
  let mut at = x + n + 10.0;
  if mono {
    let t = pen.cut_to(FaceId::VisMono, &text, room);
    at += pen.num(FaceId::VisMono, &t, at, y - 1.0, 14.0, rgba(Ink::holo2()), 1.0);
  } else {
    let t = if pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &text) <= room { text } else { "holds the cell".into() };
    at += pen.cap(&t, at, y, Ink::ink2());
  }
  if let Some(t) = turned {
    pen.cap(&t, at + 14.0, y, Ink::ink3());
  }
  if let Some(c) = count {
    pen.cap(&c, x + w - cw, y, Ink::ink2());
  }
}

const NOTE: &str = "a mark: a state the cell there may have, in its colour · lit: the row this cell takes";

fn keys(pen: &Pen, s: &Shown) -> Vec<(egui::Color32, &'static str, Swatch)> {
  let mut v = vec![(Ink::glow(), "the row the cell under the cursor takes", Swatch::Line), (Ink::ink3(), "at the left: rows the other cells of its word take", Swatch::Line)];
  if pen.on(&vis_set::T_COUNTS) && s.view.is_some() {
    v.push((Ink::chrome(), "at the right: the cells in view that take a row", Swatch::Line));
  }
  v
}

/// The keys that fit in `w`, the first of them first.
fn keys_in(pen: &Pen, s: &Shown, w: f32) -> Vec<(egui::Color32, &'static str, Swatch)> {
  let mut v = if pen.on(&vis_set::KEYS) { keys(pen, s) } else { Vec::new() };
  while !v.is_empty() && pen.keys_width(&v) > w {
    v.pop();
  }
  v
}

/// `visrule.transitions`: the rule's table, a row a transition, and the row the cell takes.
pub fn transitions(pen: &mut Pen, b: Rect, step: usize, got: &Got, also: Option<&Got>, taken: Option<&RowsTaken>) {
  let Some(d) = got.data.downcast_ref::<WordData>() else { return };
  let since = pen.now - got.at;
  let Some(k) = taken else {
    pen.cap("finding the rows the cells take", b.min.x, b.min.y, Ink::ink3());
    return;
  };
  let Some(t) = k.table.as_deref().filter(|t| !t.rows.is_empty()) else {
    let before = got.before.as_ref().and_then(|b| b.downcast_ref::<WordData>());
    return super::rule::word_with_reason(pen, b, d, before, since, &format!("{} is given {}: it has no table of transitions to show", k.rule, k.given));
  };
  let mut cells = Around::default();
  if !k.of_a_cell() {
    return table_alone(pen, b, step, &Shown { d, k, t, view: None, cells, next: 0 }, since);
  }
  for (s, p) in cells.iter_mut().zip(t.order()) {
    let (dx, dy) = p.offset();
    *s = d.around.get(((1 + dy) * 96 + 32 + k.cell as i32 + dx) as usize).copied().unwrap_or(0);
  }
  // (counted for this very table: a rule opened since has none yet)
  let view = also.and_then(|g| g.data.downcast_ref::<RowsData>()).filter(|v| v.why.is_none() && v.counts.len() == t.rows.len());
  let s = Shown { d, k, t, view, cells, next: crate::app::vis_table::next_of(d, k.cell) };
  // (the first step draws the second's picture where its panel is tall enough for it)
  let step = if step == 0 && b.height() >= 150.0 { 1 } else { step };
  match step {
    0 => reading(pen, b, &s),
    1 => {
      let note = if pen.on(&vis_set::KEYS) { pen.wrap(FaceId::VisCap, FaceId::VisCapNum, NOTE, b.width()).len() as f32 * CAP_LINE + 6.0 } else { 0.0 };
      let foot = 8.0 + CAP_LINE + note;
      let room = vec2(b.width() - TICK, b.height() - HEADS - foot);
      let g = Grid::fit(t.states as usize, s.cols(), t.rows.len(), room);
      let x = b.min.x + ((b.width() - TICK - g.size().x) / 2.0).floor() + TICK;
      let y = b.min.y + HEADS;
      heads(pen, &s, &g, x, b.min.y, FaceId::VisCap);
      table(pen, &s, &g, x, y, TICK, 0.0, since);
      before(pen, &s, &g, x, y + g.size().y + 8.0, room.y - g.size().y - 8.0);
      let fy = b.max.y - foot + 8.0;
      said(pen, &s, b.min.x, fy, b.width());
      if note > 0.0 {
        pen.note(NOTE, b.min.x, fy + CAP_LINE + 6.0, b.width());
      }
    }
    2 => {
      let bars = if pen.on(&vis_set::T_COUNTS) { (b.width() * 0.2).max(90.0) } else { 0.0 };
      let ks = keys_in(pen, &s, b.width());
      let foot = 8.0 + CAP_LINE + if ks.is_empty() { 0.0 } else { 8.0 + CAP_LINE };
      let under = 8.0 + 17.0 + 2.0 + CAP_LINE;
      let gap = if bars > 0.0 { BARS + bars } else { 0.0 };
      let room = vec2(b.width() - TICK - gap, b.height() - HEADS - under - foot);
      let g = Grid::fit(t.states as usize, s.cols(), t.rows.len(), room);
      // (the bars have what the table leaves, and the two stand in the middle where they are small)
      let bars = if bars > 0.0 { (b.width() - TICK - g.size().x - BARS).min(bars * 2.0) } else { 0.0 };
      let whole = TICK + g.size().x + if bars > 0.0 { BARS + bars } else { 0.0 };
      let x = b.min.x + ((b.width() - whole) / 2.0).floor() + TICK;
      let y = b.min.y + HEADS;
      heads(pen, &s, &g, x, b.min.y, FaceId::VisCap);
      if bars > 0.0 {
        // (at the right end of the bars: the last column's name runs on over their beginning)
        let from = x + g.col_x(g.cols) + pen.width(FaceId::VisCap, "gives", 0.0) + 10.0;
        let end = x + g.size().x + BARS + bars;
        bars_name(pen, from, b.min.y, end - from, true);
      }
      table(pen, &s, &g, x, y, TICK, bars, since);
      let h = before(pen, &s, &g, x, y + g.size().y + 8.0, room.y - g.size().y - 8.0);
      let by = y + g.size().y + if h > 0.0 { 8.0 + h } else { 0.0 } + 8.0;
      blocks(pen, &s, &g, x, by, b.max.x - x, false);
      let fy = b.max.y - foot + 8.0;
      said(pen, &s, b.min.x, fy, b.width());
      if !ks.is_empty() {
        pen.keys(&ks, b.min.x, fy + CAP_LINE + 8.0);
      }
    }
    _ => max(pen, b, &s, got, since),
  }
}

/// What is said under a table alone.
const ALONE: &str = "a row a transition; a mark: a state the cell there may have, in its colour · a cell takes the first row that holds it, and keeps its state where none does";

/// The table with no cell beside it, as the paper printed it: its picture, as large as the room lets it be,
/// and what its rows ask and give counted.
fn table_alone(pen: &mut Pen, b: Rect, step: usize, s: &Shown, since: f64) {
  let (rows, states) = (s.t.rows.len(), s.t.states as usize);
  if step == 0 && b.height() < 150.0 {
    let w = pen.read(&group(rows as u64), &format!("transitions of {states} states:\nthe whole table of {}", s.k.rule), b.min.x, b.min.y + b.height() - 4.0, 130.0);
    let g = Grid::fit(states, s.cols(), rows, vec2(b.width() - w - 24.0, b.height() - 4.0));
    let size = g.size();
    table(pen, s, &g, b.max.x - size.x, b.min.y + ((b.height() - 4.0 - size.y) / 2.0).max(0.0).floor(), 0.0, 0.0, since);
    return;
  }
  if step < 3 {
    let note = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, ALONE, b.width()).len() as f32 * CAP_LINE;
    let room = vec2(b.width(), b.height() - HEADS - 8.0 - note);
    let g = Grid::fit(states, s.cols(), rows, room);
    let (x, y) = (b.min.x + ((b.width() - g.size().x) / 2.0).floor(), b.min.y + HEADS + ((room.y - g.size().y) / 2.0).max(0.0).floor());
    heads(pen, s, &g, x, y - HEADS, FaceId::VisCap);
    table(pen, s, &g, x, y, 0.0, 0.0, since);
    pen.note(ALONE, b.min.x, b.max.y - note, b.width());
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let (lx, lw) = (parts.left.min.x, parts.left.width());
  let count = |f: &dyn Fn(&ghl::rule::Transition) -> bool| group(s.t.rows.iter().filter(|r| f(r)).count() as u64);
  let fields = rows * s.cols();
  let any = s.t.rows.iter().flat_map(|r| &r.cells).filter(|f| f.states.len() == states).count();
  let list = [
    KvRow::Head("The table"),
    KvRow::Row("transitions", group(rows as u64), None),
    KvRow::Row("states", states.to_string(), None),
    KvRow::Row("neighbourhood", nbhd_words(s.cols()), None),
    KvRow::Row("symmetries", s.t.symmetries.clone(), None),
    KvRow::Head("What its rows ask"),
    KvRow::Row("one state of the cell itself", count(&|r| r.cells[0].states.len() == 1), None),
    KvRow::Row("places where any state will do", format!("{} of {}", group(any as u64), group(fields as u64)), None),
    KvRow::Head("What they give"),
    KvRow::Row("a state of their own", count(&|r| matches!(r.next, Next::State(_))), None),
    KvRow::Row("the state of a cell round it", count(&|r| matches!(r.next, Next::Same(p) if p > 0)), None),
    KvRow::Row("the cell's own", count(&|r| matches!(r.next, Next::Same(0))), None),
  ];
  let mut y = parts.left.min.y + pen.kv_list(&list, lx, parts.left.min.y, lw) + 18.0;
  // the states given, those most rows give first
  let mut of = vec![0u32; states];
  for r in &s.t.rows {
    if let Next::State(v) = r.next {
      of[v as usize] += 1;
    }
  }
  let mut given: Vec<usize> = (0..states).filter(|&v| of[v] > 0).collect();
  given.sort_by_key(|&v| (std::cmp::Reverse(of[v]), v));
  y += pen.h("The states most rows give", lx, y, lw) + 8.0;
  given.truncate(super::table_rows(y, parts.left.max.y, 0.0));
  let table_rows: Vec<Vec<Td>> = given.iter().map(|&v| vec![Td::state(v as u8), Td::num(of[v].to_string())]).collect();
  let read = |k: usize| {
    Reading::of(format!("{} rows", of[given[k]]), format!("that give the cell {}", state_words(given[k] as u8))).against(format!("of the table's {}", group(rows as u64)))
  };
  pen.table(&["state", "rows"], &table_rows, &[], (lx, y, lw), &|_| None, &read);
  pen.part(super::Part::Middle);
  let m = parts.mid;
  let note = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, ALONE, m.width()).len() as f32 * CAP_LINE;
  let room = vec2(m.width(), m.height() - HEADS - 2.0 - 14.0 - note);
  let g = Grid::fit(states, s.cols(), rows, room);
  let (x, y) = (m.min.x + ((m.width() - g.size().x) / 2.0).floor(), m.min.y + HEADS + 2.0 + ((room.y - g.size().y) / 2.0).max(0.0).floor());
  heads(pen, s, &g, x, y - HEADS - 2.0, FaceId::VisCap12);
  table(pen, s, &g, x, y, 0.0, 0.0, since);
  pen.note(ALONE, x, y + g.size().y + 14.0, g.size().x.max(300.0).min(m.max.x - x));
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let list = [own(TRANSITION.pair()), own(VARIABLE.pair()), neighbours_term(&s.t.order()[1..]), own(GENERATION), own(NO_ROW)];
  let th = pen.terms(&terms_of(&list), rx, parts.right.min.y, rw);
  pen.read_from("The rows are the rule's table as its file writes it (`Rule::transitions`), one of those the library knows by heart: the table the paper's compiler begins with on the way to the rule's gate network.", rx, parts.right.min.y + th + 18.0, rw);
}

/// A neighbourhood by its cells, in words.
fn nbhd_words(cells: usize) -> String {
  match cells {
    3 => "one row's, 3 cells".to_string(),
    5 => "von Neumann's, 5 cells".to_string(),
    7 => "the hexagons', 7 cells".to_string(),
    9 => "Moore's, 9 cells".to_string(),
    n => format!("{n} cells"),
  }
}

/// The term of a cell no row holds.
const NO_ROW: (&str, &str) =
  ("Where no row holds", "The cell keeps its state. Most cells of most universes do: a table lists what changes, and the cases that must be told from it.");

/// The bars' name over them, as much of it as `w` holds, from `x` on or ending at `x + w`.
fn bars_name(pen: &mut Pen, x: f32, y: f32, w: f32, end: bool) {
  let t = ["cells in view that take the row", "cells that take the row", "cells"].into_iter().find(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= w);
  if let Some(t) = t {
    let at = if end { x + w - pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) } else { x };
    pen.cap(t, at, y, Ink::ink3());
  }
}

/// The first step: the number of the row the cell takes, and at its right the cell among those round
/// it, with the state it has next.
fn reading(pen: &mut Pen, b: Rect, s: &Shown) {
  let h = b.height() - 4.0;
  let n = pen.cell_px(((h - 1.0) / 3.0 - 1.0).min(31.0)).max(3);
  let p = n as f32 + 1.0;
  let side = 3.0 * p + 1.0;
  let right = side + 8.0 + 11.0 + 8.0 + p + 1.0;
  let (px, py) = (b.max.x - right, b.min.y + ((h - side) / 2.0).max(0.0).floor());
  let (num, words) = match s.k.row() {
    Some(r) => (group(r as u64 + 1), format!("the row this cell takes, of the table's {}", group(s.t.rows.len() as u64))),
    None => ("–".to_string(), "no row of the table holds this cell: it keeps its state".to_string()),
  };
  let room = px - b.min.x - pen.width(FaceId::VisRead, &num, 0.0) - 10.0 - 12.0;
  pen.read(&num, &words, b.min.x, b.min.y + h, room.clamp(40.0, 170.0));
  for (q, pos) in s.t.order().iter().enumerate() {
    let (dx, dy) = pos.offset();
    let (cx, cy) = (px + (dx + 1) as f32 * p, py + (dy + 1) as f32 * p);
    let at = s.cell_at(q);
    pen.mark(Rect::from_min_size(pos2(cx, cy), vec2(p + 1.0, p + 1.0)), of(Thing::Cell(at.0, at.1), || cell_reading(s, q)), |ink| state_cell(ink, n, s.cells[q], cx, cy, 1.0));
  }
  let my = py + (side / 2.0).floor();
  arrow(pen, px + side + 8.0 + 5.0, my);
  let (nx, ny) = (b.max.x - p - 1.0, py + p);
  let changed = s.next != s.cells[0];
  let light = if changed { pen.light.at(0.5) } else { 1.0 };
  pen.mark(Rect::from_min_size(pos2(nx, ny), vec2(p + 1.0, p + 1.0)), of(Thing::Cell(s.cell().0, s.cell().1), || next_reading(s)), |ink| state_cell(ink, n, s.next, nx, ny, light));
  if changed {
    pen.plain(Plain::Over, |ink| ink.frame(nx, ny, p + 1.0, p + 1.0, rgba(Ink::hot()), 1.0));
  }
}

/// Transitions maximized (step 4): the numbers and the rows most cells take at the left, the table in
/// the middle with the bars at a scale of their own and the cell's states under it, the terms at the
/// right.
fn max(pen: &mut Pen, b: Rect, s: &Shown, got: &Got, since: f64) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (lx, lw) = (parts.left.min.x, parts.left.width());
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let row = s.k.row();
  let (cx, cy) = s.cell();
  let all = s.view.map(|v| (v.w * v.h) as u64);
  let some = |v: Option<u64>| v.map_or_else(|| "–".to_string(), group);
  // the left: the table, the cell, the cells in view
  pen.part(super::Part::Left);
  let kinds = s.view.map(|v| v.counts.iter().filter(|&&n| n > 0).count() as u64);
  let big = s.view.and_then(|v| (0..v.counts.len()).filter(|&r| v.counts[r] > 0).max_by_key(|&r| (v.counts[r], std::cmp::Reverse(r))));
  let nbhd = nbhd_words(s.cols());
  let states = s.cells[..s.cols()].iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ");
  let names = s.t.order().iter().map(|p| p.name().to_uppercase()).collect::<Vec<_>>().join(" ");
  let its = format!("its states, {names}");
  let rows = [
    KvRow::Head("The table"),
    KvRow::Row("transitions", group(s.t.rows.len() as u64), None),
    KvRow::Row("states", s.t.states.to_string(), None),
    KvRow::Row("neighbourhood", nbhd, None),
    KvRow::Row("symmetries", s.t.symmetries.clone(), None),
    KvRow::Head("The cell under the cursor"),
    KvRow::Row("generation", group(got.generation), None),
    KvRow::Row("cell", format!("x {cx}, y {cy}"), None),
    KvRow::Row("the row it takes", row.map_or_else(|| "none".to_string(), |r| group(r as u64 + 1)), None),
    KvRow::Row(
      "it lies on it",
      if row.is_none() {
        "–".to_string()
      } else if s.turned() {
        format!("turned, by {}", s.t.symmetries)
      } else {
        "as it stands".to_string()
      },
      None,
    ),
    KvRow::Row(&its, states, None),
    KvRow::Row("its next state", s.next.to_string(), None),
    KvRow::Head("The cells in view"),
    KvRow::Row("cells", some(all), None),
    KvRow::Row("held by a row", some(s.view.zip(all).map(|(v, a)| a - v.none)), None),
    KvRow::Row("held by none: they stay", some(s.view.map(|v| v.none)), None),
    KvRow::Row(if crate::app::vis_table::any_order(s.t) { "neighbourhoods, in any order" } else { "different neighbourhoods" }, some(s.view.map(|v| v.kinds)), None),
    KvRow::Row("rows taken", some(kinds), Some(if s.view.is_some() { "of the table's" } else { "" })),
    KvRow::Row("the row most of them take", big.map_or_else(|| "–".to_string(), |r| group(r as u64 + 1)), None),
  ];
  let mut ly = parts.left.min.y + pen.kv_list(&rows, lx, parts.left.min.y, lw) + 18.0;
  if let Some(v) = s.view {
    let least = 17.0 + 8.0 + CAP_LINE + 5.0 + 2.0 * (super::TD_LINE + 4.0);
    if parts.left.max.y - ly >= least {
      ly += pen.h("The rows most cells take", lx, ly, lw) + 8.0;
      let mut top: Vec<usize> = (0..v.counts.len()).filter(|&r| v.counts[r] > 0).collect();
      top.sort_by_key(|&r| (std::cmp::Reverse(v.counts[r]), r));
      top.truncate(super::table_rows(ly, parts.left.max.y, 0.0).min(16));
      let text = |pen: &Pen, r: usize| pen.cut_to(FaceId::VisMono, &written(s.t, r), lw - 90.0);
      let list: Vec<Vec<Td>> = top.iter().map(|&r| vec![Td::num(group(r as u64 + 1)), Td::mono(text(pen, r)), Td::num(group(v.counts[r]))]).collect();
      let on: Vec<usize> = top.iter().position(|&r| Some(r) == row).into_iter().collect();
      let read = |k: usize| {
        let r = top[k];
        Reading::of(format!("{} cells", group(v.counts[r])), format!("in view that take {}", row_no(r))).against(said_as(s.t, r))
      };
      pen.table(&["row", "as the file writes it", "cells"], &list, &on, (lx, ly, lw), &|_| None, &read);
    }
  }
  // the middle: the table as large as fits with the bars beside it, the cell at the generations
  // before where there is height for them, its states under their columns, the keys
  pen.part(super::Part::Middle);
  let m = parts.mid;
  let counts = pen.on(&vis_set::T_COUNTS);
  let bars = if counts { (m.width() * 0.15).clamp(120.0, 340.0) } else { 0.0 };
  let ks = keys_in(pen, s, m.width());
  let top = if counts { CAP_LINE + 4.0 } else { 0.0 } + HEADS;
  let foot = 14.0 + 16.0 + 10.0 + 33.0 + if ks.is_empty() { 0.0 } else { 14.0 + CAP_LINE };
  let room = vec2(m.width() - TICK - 6.0 - if counts { BARS + bars } else { 0.0 }, m.height() - top - foot);
  let g = Grid::fit(s.t.states as usize, s.cols(), s.t.rows.len(), room);
  let tick = TICK + 6.0;
  let size = g.size();
  let bars = if counts { (m.width() - tick - size.x - BARS).min(400.0) } else { 0.0 };
  let whole = tick + size.x + if counts { BARS + bars } else { 0.0 };
  let left = room.y - size.y;
  let hist = pen.on(&vis_set::T_BEFORE) && left >= 14.0 + 6.0 + CAP_LINE + 9.0;
  let x = m.min.x + ((m.width() - whole) / 2.0).floor() + tick;
  // (what the height has over goes to the generations before; without them the whole is centred)
  let y = m.min.y + top + if hist { 0.0 } else { (left / 2.0).floor() };
  heads(pen, s, &g, x, y - HEADS - 2.0, FaceId::VisCap12);
  if counts {
    let bx = x + size.x + BARS;
    bars_name(pen, bx, y - top, bars, false);
    bars_axis(pen, s, bx, y, size.y, bars);
  }
  table(pen, s, &g, x, y, tick, bars, since);
  let h = if hist { before(pen, s, &g, x, y + size.y + 14.0, left - 14.0) } else { 0.0 };
  let by = y + size.y + 14.0 + if h > 0.0 { h + 14.0 } else { 0.0 };
  let bh = blocks(pen, s, &g, x, by, m.max.x - x, true);
  if !ks.is_empty() {
    pen.keys(&ks, x, (by + bh + 14.0).min(m.max.y - CAP_LINE));
  }
  // the right: the terms, and where the data are read from
  pen.part(super::Part::Right);
  let list = [own(TRANSITION.pair()), own(VARIABLE.pair()), neighbours_term(&s.t.order()[1..]), own(GENERATION), own(NO_ROW)];
  let th = pen.terms(&terms_of(&list), rx, parts.right.min.y, rw);
  pen.read_from(
    "The rows are the rule's table as its file writes it (`Rule::transitions`), and the one that holds a neighbourhood is the library's answer (`Transitions::row_of`): the first that does, under the table's symmetries. The next state is the engine's own. The cells in view are copied at a frame and their rows counted beside the run.",
    rx,
    parts.right.min.y + th + 18.0,
    rw,
  );
}

/// The bars' axis over and through them: the powers of ten, or a quarter of the most at a time.
fn bars_axis(pen: &mut Pen, s: &Shown, x: f32, y: f32, h: f32, w: f32) {
  let Some(v) = s.view else { return };
  let linear = pen.opt(&vis_set::T_BARS) == 1;
  let most = bars_most(v, linear);
  let ticks: Vec<u64> = if linear {
    let mut q: Vec<u64> = (1..=4).map(|k| most * k / 4).collect();
    q.dedup();
    q
  } else {
    (0..19).map(|e| 10u64.pow(e)).take_while(|&t| t <= most).collect()
  };
  let mut free = x;
  let mut line = rgba(Ink::chrome());
  line[3] *= 0.25;
  for t in ticks.into_iter().filter(|&t| t > 0) {
    let tx = x + bar_len(t, most, w, linear);
    pen.plain(Plain::Axis, |ink| ink.vline(tx, y, y + h, None, line, true));
    let words = if linear { super::race::count_tick(t as f64) } else { super::plot::Fmt::Ten.words(0, t as f64) };
    let tw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &words);
    let at = (tx - tw / 2.0).clamp(x, x + w - tw);
    if at >= free {
      pen.cap(&words, at, y - CAP_LINE - 2.0, Ink::ink3());
      free = at + tw + 8.0;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_table_is_as_large_as_its_room_lets_it_be_and_never_larger() {
    // Hutton32's 296 rows of five cells of 32 states, at the second step's room and maximized
    let g = Grid::fit(32, 5, 296, vec2(380.0, 340.0));
    assert_eq!((g.sw, g.rh, g.ks, g.kr), (2.0, 1.0, 1, 1));
    let g = Grid::fit(32, 5, 296, vec2(1500.0, 1150.0));
    assert_eq!((g.sw, g.rh), (8.0, 3.0));
    // a small table is drawn no larger than reads as one
    let g = Grid::fit(4, 9, 14, vec2(1500.0, 1150.0));
    assert_eq!((g.sw, g.rh), (16.0, 12.0));
    // more states, or rows, than points: as few to a point as may be, every one of them on it
    for (states, cols, rows, room) in [(256, 9, 40, vec2(700.0, 300.0)), (32, 5, 5000, vec2(380.0, 300.0)), (256, 9, 9000, vec2(250.0, 80.0)), (2, 5, 1, vec2(100.0, 20.0))] {
      let g = Grid::fit(states, cols, rows, room);
      let size = g.size();
      assert!(size.x <= room.x && size.y <= room.y, "{states} states, {rows} rows: {size:?} in {room:?}");
      assert_eq!(g.states(g.strips - 1, states).end, states);
      assert_eq!(g.rows(g.lines - 1, rows).end, rows);
      assert!((0..g.strips).map(|k| g.states(k, states).len()).sum::<usize>() == states && (0..g.lines).map(|l| g.rows(l, rows).len()).sum::<usize>() == rows);
      assert!(g.ks == 1 || Grid { ks: g.ks - 1, strips: states.div_ceil(g.ks - 1), sw: 1.0, ..g }.size().x > room.x, "no more states a strip than must be: {g:?}");
    }
  }

  #[test]
  fn a_bar_is_as_long_as_its_share_and_a_single_cell_is_seen() {
    assert_eq!(bar_len(0, 1000, 100.0, false), 0.0);
    assert_eq!(bar_len(1, 1_000_000, 100.0, true), 1.0);
    assert_eq!(bar_len(1000, 1000, 100.0, false), 100.0);
    assert_eq!(bar_len(500, 1000, 100.0, true), 50.0);
  }
}
