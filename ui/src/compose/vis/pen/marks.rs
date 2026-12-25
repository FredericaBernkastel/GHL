//! A visual asked instead of drawn: the mark at a point, or the next one that way, and what it
//! reads (ui/spec.html, Visuals, in general: any mark read, one selection shared, the terms).
//!
//! A visual draws a mark by naming it to its pen: where it is, the thing it stands for, what gives its
//! reading, and last the closure that lays its ink; there is no other way to lay any ([`super`]). Drawn,
//! a reading costs nothing: it is not asked for. Asked ([`Pen::ask`]), the pen draws nothing and keeps
//! the mark that answers best ([`Pen::answer`]), so that what is read is what that very drawing has at
//! that place, at every step and size and for every rule.
//!
//! What lies over a visual follows the pointer and the viewport's cursor, not its data: the frame of
//! the mark read, of the cells under the viewport's cursor and of the thing picked, and the tip with
//! the reading. It is drawn apart from the visual's body ([`draw_over`], [`draw_tip`]), which stays
//! as it was made.

use egui::{pos2, vec2, Pos2, Rect};

use super::{super::rgba, Brush, Datum, Pen, Plain};
use crate::{
  app::values::one,
  compose::{chrome::FaceId, theme::Ink},
  keys::Dir,
};

/// How far from a mark a point still reads it, in points: a bar a pixel wide is a mark too.
pub const REACH: f32 = 6.0;
/// How near a chart's line a point is on it; and a wire.
const NEAR_LINE: f32 = 10.0;
const NEAR_WIRE: f32 = 4.0;
/// Past every mark within reach: a chart's series read from anywhere in its plot.
const FAR: f32 = 100.0;

/// What a mark stands for: the same thing in every visual that draws it, and in the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
  /// a cell of the universe
  Cell(i64, i64),
  /// a tile of 64 × 64 cells, by its first cell
  Tile(i64, i64),
  /// a signal of the rule's network, an input or a gate, by its place among them
  Gate(usize),
  /// a node of the recursion's quadtree, by its level and its ID: a slot of the level's table
  Node(u32, u32),
  /// a level of it, the one the memo's visuals look at where it is picked
  Level(u32),
  /// a case of the paper's logs, by its place among them (`crate::results::case`)
  Case(usize),
  /// an entry of a visual's legend that shows or hides what it names: the key of its setting
  Switch(&'static str),
}

impl Thing {
  /// The cells it lies on, where it is a place of the universe.
  pub fn cells(self) -> Option<ghl::Rect> {
    match self {
      Thing::Cell(x, y) => Some(ghl::Rect::new(x, y, 1, 1)),
      Thing::Tile(x, y) => Some(ghl::Rect::new(x, y, 64, 64)),
      Thing::Gate(_) | Thing::Node(..) | Thing::Level(_) | Thing::Case(_) | Thing::Switch(_) => None,
    }
  }
}

/// The things picked, one of each kind: every visual that draws one marks it, and the viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Picks {
  /// a rectangle of cells: a tile picked, or what was selected in the viewport
  pub cells: Option<ghl::Rect>,
  pub gate: Option<usize>,
  /// a node of the quadtree: its level and its ID
  pub node: Option<(u32, u32)>,
  /// the level the memo's visuals look at
  pub level: Option<u32>,
  pub case: Option<usize>,
}

impl Picks {
  pub fn has(&self, t: Thing) -> bool {
    match t {
      Thing::Cell(..) => false,
      Thing::Tile(..) => self.cells.is_some() && self.cells == t.cells(),
      Thing::Gate(g) => self.gate == Some(g),
      Thing::Node(l, id) => self.node == Some((l, id)),
      Thing::Level(l) => self.level == Some(l),
      // (the suite and bench-xl share some)
      Thing::Case(c) => self.case.is_some_and(|k| crate::results::same_case(k, c)),
      Thing::Switch(_) => false,
    }
  }
}

/// What a mark reads: its value with its unit, what it is a mark of, and what the value is measured
/// against (none where it stands alone).
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
  pub value: String,
  pub name: String,
  pub against: Option<String>,
  /// a term of the paper: its name, and in place of a mark's its definition
  pub term: bool,
}

impl Reading {
  pub fn of(value: impl Into<String>, name: impl Into<String>) -> Reading {
    let said = |t: String| one(&t).into_owned();
    Reading { value: said(value.into()), name: said(name.into()), against: None, term: false }
  }
  pub fn against(mut self, what: impl Into<String>) -> Reading {
    self.against = Some(one(&what.into()).into_owned());
    self
  }
  /// The whole of it on a line, as it is copied and as a reader of the screen says it.
  pub fn text(&self) -> String {
    match &self.against {
      Some(a) => format!("{} · {} · {a}", self.value, self.name),
      None => format!("{} · {}", self.value, self.name),
    }
  }
}

/// How a mark read is shown to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Framed {
  /// a line of a pixel round it
  Box,
  /// a point of a chart: a ring, and a dashed line from it to each of its plot's axes
  Point(Rect),
  /// a wire or a fibre: lit by the visual itself, by the thing it stands for
  Line,
}

/// A mark as it answers a question.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
  /// what is framed, and what the tip hangs on
  pub rect: Rect,
  pub framed: Framed,
  pub thing: Option<Thing>,
  pub reading: Reading,
  /// which of the drawing's groups of marks it is of, counted as they are drawn
  pub group: usize,
}

/// What a visual is asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
  /// the mark at a point of the window, in points
  At(Pos2),
  /// the nearest mark that way from one (or from a place where none is)
  Next { from: Rect, group: Option<usize>, dir: Dir },
  /// the very next of all the marks that way, however far beside: those level with it across that way
  /// in their order beside, then those a little on. Every mark has its turn
  Turn { from: Rect, group: Option<usize>, dir: Dir },
  /// the mark read before, in a drawing of newer data: the one that stands for the same thing, else
  /// the one that is where it was
  Again { rect: Rect, group: usize, thing: Option<Thing> },
  /// every mark (a test): of a lattice so many at the most, evenly among them
  All { most: usize },
}

/// The largest lattice that is looked through for a thing that is not where it was.
const LOOK_MOST: usize = 4096;

/// A question while the drawing runs, and the best answer so far.
pub(super) struct Asking {
  ask: Ask,
  best: Option<(f32, Mark)>,
  /// where the best answer of a turn stands in the marks' order ([`Turn`])
  turn: Option<Turn>,
  all: Vec<Mark>,
  groups: usize,
}

/// Where a mark stands in the order of a turn that way: its middle along it, then beside it, in
/// sixty-fourths of a point, then its group (two marks may lie on one another).
type Turn = [i64; 3];

fn turn_of(r: Rect, group: usize, dir: Dir) -> Turn {
  let q = |v: f32| (v as f64 * 64.0).round() as i64;
  let c = r.center();
  match dir {
    Dir::Left | Dir::Right => [q(c.x), q(c.y), group as i64],
    Dir::Up | Dir::Down => [q(c.y), q(c.x), group as i64],
  }
}

/// Whether the order of a turn that way goes up: to the right, or down.
fn onward(dir: Dir) -> bool {
  matches!(dir, Dir::Right | Dir::Down)
}

/// How far `to` is from `from` that way, the least the nearest: the gap between them along the way,
/// twice the gap beside it, a little for not being level. None where it is not that way, or lies
/// far more beside it than ahead.
fn step(from: Rect, to: Rect, dir: Dir) -> Option<f32> {
  let (dx, dy) = dir.step();
  let (f, t) = (from.center(), to.center());
  let along = (t.x - f.x) * dx as f32 + (t.y - f.y) * dy as f32;
  if along <= 0.5 {
    return None;
  }
  let gap = |a: (f32, f32), b: (f32, f32)| (b.0 - a.1).max(a.0 - b.1).max(0.0);
  let across = gap((from.min.x, from.max.x), (to.min.x, to.max.x));
  let down = gap((from.min.y, from.max.y), (to.min.y, to.max.y));
  let (ahead, beside, off) = if dx != 0 { (across, down, (t.y - f.y).abs()) } else { (down, across, (t.x - f.x).abs()) };
  (beside <= 2.0 * ahead + 60.0).then_some(ahead + 2.0 * beside + 0.1 * off + 0.01 * along)
}

/// The straight pieces a wire's curve is read as.
const PIECES: usize = 8;

/// Piece `k` of `n` of a cubic curve, as the straight line between its ends.
fn curve_piece(c: [Pos2; 4], k: usize, n: usize) -> (Pos2, Pos2) {
  let at = |t: f32| {
    let u = 1.0 - t;
    (c[0].to_vec2() * (u * u * u) + c[1].to_vec2() * (3.0 * u * u * t) + c[2].to_vec2() * (3.0 * u * t * t) + c[3].to_vec2() * (t * t * t)).to_pos2()
  };
  (at(k as f32 / n as f32), at((k + 1) as f32 / n as f32))
}

/// The lattice of cells `w × h` drawn `scale` points a cell at `(x, y)`, and how many cells a side a
/// place is: one where a cell has a point or more, else as many as make one.
pub fn cell_lattice(x: f32, y: f32, scale: f32, w: usize, h: usize) -> (Lattice, u64) {
  let per = if scale >= 1.0 { 1 } else { (1.0 / scale.max(1e-6)).ceil() as u64 };
  let p = per as f32 * scale;
  (Lattice::new(x, y, p, p, (w as u64).div_ceil(per) as usize, (h as u64).div_ceil(per) as usize), per)
}

/// The point of the segment `a b` nearest `p`.
fn on_segment(p: Pos2, a: Pos2, b: Pos2) -> Pos2 {
  let d = b - a;
  let l = d.length_sq();
  if l <= 0.0 {
    return a;
  }
  a + d * ((p - a).dot(d) / l).clamp(0.0, 1.0)
}

impl Asking {
  /// Whether it is an arrow's: from mark to mark.
  pub(super) fn steps(&self) -> bool {
    matches!(self.ask, Ask::Next { .. } | Ask::Turn { .. })
  }
  /// A group of marks that is not asked.
  pub(super) fn pass(&mut self) {
    self.groups += 1;
  }
  /// How well a mark read in `area` and framed as `rect` answers: the least the best, none where it
  /// does not.
  fn rank(&self, area: Rect, rect: Rect, thing: Option<Thing>) -> Option<f32> {
    match &self.ask {
      Ask::At(p) => Some(area.distance_to_pos(*p)).filter(|d| *d <= REACH),
      Ask::Next { from, dir, .. } => step(*from, rect, *dir),
      // (told by its place in their order: `Asking::in_turn`)
      Ask::Turn { .. } => None,
      Ask::Again { rect: was, group, thing: of } => {
        if of.is_some() && *of == thing {
          return Some(if *group == self.groups { 0.0 } else { 1.0 });
        }
        Some(area.distance_to_pos(was.center())).filter(|d| *d <= 4.0 * REACH).map(|d| 10.0 + d)
      }
      Ask::All { .. } => Some(0.0),
    }
  }
  /// Whether a mark at `rect` is the next so far of a turn: the first after the one it goes on from.
  fn in_turn(&mut self, rect: Rect) -> bool {
    let Ask::Turn { from, group, dir } = &self.ask else { return false };
    let (k, up) = (turn_of(rect, self.groups, *dir), onward(*dir));
    // (from no mark: from before the first of those there)
    let at = turn_of(*from, group.unwrap_or(if up { 0 } else { usize::MAX >> 1 }), *dir);
    let next = if up { k > at && self.turn.is_none_or(|t| k < t) } else { k < at && self.turn.is_none_or(|t| k > t) };
    if next {
      self.turn = Some(k);
    }
    next
  }
  /// The next of a turn so far.
  fn set(&mut self, mark: impl FnOnce(usize) -> Mark) {
    self.best = Some((0.0, mark(self.groups)));
  }
  /// A mark that answers as well as any before it: the last drawn is on top.
  fn take(&mut self, rank: f32, mark: impl FnOnce(usize) -> Mark) {
    if matches!(self.ask, Ask::All { .. }) {
      let m = mark(self.groups);
      self.all.push(m);
    } else if self.best.as_ref().is_none_or(|b| rank <= b.0) {
      self.best = Some((rank, mark(self.groups)));
    }
  }
}

/// Marks in rows and columns: `cols × rows` places `px × py` points apart from `(x, y)`, the mark
/// `w × h` from its place's upper left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
  pub x: f32,
  pub y: f32,
  pub px: f32,
  pub py: f32,
  pub w: f32,
  pub h: f32,
  pub cols: usize,
  pub rows: usize,
}

impl Lattice {
  /// Marks as large as their places.
  pub fn new(x: f32, y: f32, px: f32, py: f32, cols: usize, rows: usize) -> Lattice {
    Lattice { x, y, px, py, w: px, h: py, cols, rows }
  }
  /// Marks smaller than their places.
  pub fn marked(self, w: f32, h: f32) -> Lattice {
    Lattice { w, h, ..self }
  }
  pub fn rect(&self, c: usize, r: usize) -> Rect {
    Rect::from_min_size(pos2(self.x + c as f32 * self.px, self.y + r as f32 * self.py), vec2(self.w, self.h))
  }
  pub fn whole(&self) -> Rect {
    Rect::from_min_size(pos2(self.x, self.y), vec2(self.cols as f32 * self.px, self.rows as f32 * self.py))
  }
  /// The place nearest a point.
  pub fn near(&self, p: Pos2) -> (usize, usize) {
    let at = |v: f32, from: f32, pitch: f32, n: usize| (((v - from) / pitch.max(1e-6)).floor().max(0.0) as usize).min(n.saturating_sub(1));
    (at(p.x, self.x, self.px, self.cols), at(p.y, self.y, self.py, self.rows))
  }
  /// The places in the order of a turn that way, from the one level with `from` on: along it column by
  /// column (or row by row), each from its end that comes first.
  fn turns(self, from: Rect, dir: Dir) -> impl Iterator<Item = (usize, usize)> {
    let (c, r) = self.near(from.center());
    let across = matches!(dir, Dir::Left | Dir::Right);
    let up = onward(dir);
    // (a column or a row back as well: `from` may stand between two)
    let (major, minor, majors, minors) = if across { (c, r, self.cols, self.rows) } else { (r, c, self.rows, self.cols) };
    let at = move |k: usize| {
      let (j, i) = (k / minors, k % minors);
      let (j, i) = if up { (j, i) } else { (majors - 1 - j, minors - 1 - i) };
      if across {
        (j, i)
      } else {
        (i, j)
      }
    };
    let here = if up { major * minors + minor } else { (majors - 1 - major) * minors + (minors - 1 - minor) };
    // the rest of its own column from just before it, then the columns after it whole
    let own = here.saturating_sub(1)..(here / minors + 1) * minors;
    let rest = (here / minors + 1) * minors..majors * minors;
    own.chain(rest).map(at)
  }
  /// The place first met that way from the middle of `from`, in the row or column level with it.
  fn first(&self, from: Rect, dir: Dir) -> Option<(usize, usize)> {
    let f = from.center();
    let (c, r) = self.near(f);
    let past = |v: f32, start: f32, pitch: f32, size: f32, n: usize, up: bool| -> Option<usize> {
      // (the middle of place k is `start + size / 2 + k pitch`)
      let k = (v - start - size / 2.0) / pitch.max(1e-6);
      // (as far on as `step` asks, and a hair)
      let k = if up { (k + 0.75 / pitch.max(1e-6)).ceil() } else { (k - 0.75 / pitch.max(1e-6)).floor() };
      match up {
        true if k < n as f32 => Some(k.max(0.0) as usize),
        false if k >= 0.0 => Some((k as usize).min(n - 1)),
        _ => None,
      }
    };
    match dir {
      Dir::Right => past(f.x, self.x, self.px, self.w, self.cols, true).map(|c| (c, r)),
      Dir::Left => past(f.x, self.x, self.px, self.w, self.cols, false).map(|c| (c, r)),
      Dir::Down => past(f.y, self.y, self.py, self.h, self.rows, true).map(|r| (c, r)),
      Dir::Up => past(f.y, self.y, self.py, self.h, self.rows, false).map(|r| (c, r)),
    }
  }
}

/// Where a drawing has cells of the universe: the place `(c, r)` of a lattice is the `per.0 × per.1`
/// cells from `first + (c per.0, r per.1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellsAt {
  pub l: Lattice,
  pub first: (i64, i64),
  pub per: (u64, u64),
}

impl CellsAt {
  /// Where the drawing has a rectangle of cells, as far as it has them: none where it has none of
  /// them.
  pub fn of(&self, r: ghl::Rect) -> Option<Rect> {
    if self.l.cols == 0 || self.l.rows == 0 {
      return None;
    }
    let span = |a: i64, n: u64, first: i64, per: u64, most: usize| -> Option<(usize, usize)> {
      let per = per.max(1) as i128;
      let (lo, hi) = ((a as i128 - first as i128).div_euclid(per), (a as i128 + n.max(1) as i128 - 1 - first as i128).div_euclid(per));
      (hi >= 0 && lo < most as i128).then(|| (lo.max(0) as usize, hi.min(most as i128 - 1) as usize))
    };
    let (c0, c1) = span(r.x, r.w, self.first.0, self.per.0, self.l.cols)?;
    let (r0, r1) = span(r.y, r.h, self.first.1, self.per.1, self.l.rows)?;
    Some(self.l.rect(c0, r0).union(self.l.rect(c1, r1)))
  }
}

impl<'a> Pen<'a> {
  /// Asks the drawing that follows a question: the pen draws nothing, and [`Pen::answer`] has the
  /// mark that answers.
  pub fn ask(&mut self, ask: Ask) {
    self.asking = Some(Box::new(Asking { ask, best: None, turn: None, all: Vec::new(), groups: 0 }));
    self.canvas.mute = true;
  }
  /// Every mark of the drawing that follows, which is drawn as well (a test holds the one to the
  /// other): of a lattice `most` at the most.
  pub fn ask_beside(&mut self, most: usize) {
    self.ask(Ask::All { most });
    self.canvas.mute = false;
  }
  /// Whether nothing is drawn: a map's pixels need not be made, nor told apart.
  pub fn muted(&self) -> bool {
    self.canvas.mute
  }
  /// Whether the drawing is asked a question: what it names of its marks one by one, it need not
  /// go through where none is.
  pub fn asked(&self) -> bool {
    self.asking.is_some()
  }
  /// The mark that answered the question asked, once the visual has run.
  pub fn answer(&mut self) -> Option<Mark> {
    self.asking.as_mut().and_then(|a| a.best.take()).map(|b| b.1)
  }
  /// Every mark, where they were all asked for.
  pub fn answers(&mut self) -> Vec<Mark> {
    self.asking.as_mut().map(|a| std::mem::take(&mut a.all)).unwrap_or_default()
  }

  /// A point of data at `r`: read and framed there, and drawn by `draw`.
  pub fn mark<R>(&mut self, r: Rect, d: impl Datum, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    self.mark_in(r, r, d, draw)
  }

  /// A point of data read anywhere in `area` and framed as `r`: a bar is read over the whole of its
  /// column.
  pub fn mark_in<R>(&mut self, area: Rect, r: Rect, d: impl Datum, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    self.ask_mark(area, r, 0.0, d);
    self.lay(draw)
  }

  /// A term's mark in words written now. In the words a mark is drawn with, it lies under that mark: the
  /// word `recursion` of a legend's entry is the entry's, and a click on it is a click on that.
  pub(super) fn term(&mut self, r: Rect, d: impl Datum) {
    self.ask_mark(r, r, if self.within { 1e-3 } else { 0.0 }, d);
  }

  /// Offers a mark to the question asked, `under` as far under those already there.
  fn ask_mark(&mut self, area: Rect, r: Rect, under: f32, d: impl Datum) {
    let Some(a) = &mut self.asking else { return };
    a.groups += 1;
    let thing = d.thing();
    if a.in_turn(r) {
      a.set(|group| Mark { rect: r, framed: Framed::Box, thing, reading: d.reading(), group });
    } else if let Some(k) = a.rank(area, r, thing) {
      a.take(k + under, |group| Mark { rect: r, framed: Framed::Box, thing, reading: d.reading(), group });
    }
  }

  /// Draws a mark: what is written meanwhile is of it.
  fn lay<R>(&mut self, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    let before = std::mem::replace(&mut self.within, true);
    let r = draw(&mut Brush { pen: self });
    self.within = before;
    r
  }

  /// A point of data of a chart about `at`, `r` in radius: of those that lie on each other the one whose
  /// middle is nearest is read.
  pub fn point<R>(&mut self, at: Pos2, r: f32, d: impl Datum, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    let side = 2.0 * r + 3.0;
    self.mark_in(Rect::from_center_size(at, vec2(0.0, 0.0)), Rect::from_center_size(at, vec2(side, side)), d, draw)
  }

  /// Points of data scattered over a chart, each drawn `r` in radius about its place: what each stands
  /// for, and its reading. `draw` draws them all.
  pub fn points<R>(&mut self, at: &[Pos2], r: f32, thing: &dyn Fn(usize) -> Option<Thing>, read: &dyn Fn(usize) -> Reading, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    if self.asking.is_some() {
      for (i, &p) in at.iter().enumerate() {
        self.mark(Rect::from_center_size(p, vec2(2.0 * r, 2.0 * r)), super::of(thing(i), || read(i)), |_| {});
      }
    }
    self.lay(draw)
  }

  /// Marks in rows and columns: what each stands for and its reading, none where a place has no
  /// mark. `draw` draws them all.
  pub fn marks<R>(
    &mut self,
    l: Lattice,
    thing: &dyn Fn(usize, usize) -> Option<Thing>,
    read: &dyn Fn(usize, usize) -> Option<Reading>,
    draw: impl FnOnce(&mut Brush<'_, 'a>) -> R,
  ) -> R {
    self.marks_framed(l, &|c, r| l.rect(c, r), thing, read, draw)
  }

  /// [`Pen::marks`] each framed as `frame` says: the bars of a meter are read over their whole
  /// columns.
  pub fn marks_framed<R>(
    &mut self,
    l: Lattice,
    frame: &dyn Fn(usize, usize) -> Rect,
    thing: &dyn Fn(usize, usize) -> Option<Thing>,
    read: &dyn Fn(usize, usize) -> Option<Reading>,
    draw: impl FnOnce(&mut Brush<'_, 'a>) -> R,
  ) -> R {
    if let Some(a) = &mut self.asking {
      a.lattice(l, frame, thing, read);
    }
    self.lay(draw)
  }

  /// Cells of the universe in rows and columns, `per` a side to a place, the first at `first`: each
  /// place stands for its cell (the one in its middle, where it is of several). Kept, drawn or
  /// asked, for the marks of the viewport's cursor and of what is picked ([`draw_over`]).
  pub fn cells<R>(&mut self, l: Lattice, first: (i64, i64), per: u64, read: &dyn Fn(usize, usize) -> Option<Reading>, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    self.shows_cells(l, first, (per, per));
    let k = per.max(1) as i64;
    let at = move |c: usize, r: usize| Some(Thing::Cell(first.0.saturating_add(c as i64 * k + k / 2), first.1.saturating_add(r as i64 * k + k / 2)));
    self.marks(l, &at, read, draw)
  }

  /// Cells `w × h` from `first`, a state each, drawn `scale` points a cell at `(x, y)`: each its state
  /// (against what `against` says of the cell at that place), or, where a point has several, how many
  /// of a block of them live.
  #[allow(clippy::too_many_arguments, reason = "cells: which, from where, and where they are drawn")]
  pub fn cell_marks<R>(
    &mut self,
    cells: &[u8],
    (w, h): (usize, usize),
    first: (i64, i64),
    x: f32,
    y: f32,
    scale: f32,
    against: &dyn Fn(usize) -> Option<String>,
    draw: impl FnOnce(&mut Brush<'_, 'a>) -> R,
  ) -> R {
    let (l, per) = cell_lattice(x, y, scale, w, h);
    let read = |c: usize, r: usize| {
      let (cx, cy) = (first.0 + (c as u64 * per) as i64, first.1 + (r as u64 * per) as i64);
      if per == 1 {
        let i = r * w + c;
        let s = *cells.get(i)?;
        let v = Reading::of(super::super::rule::state_words(s), super::super::rule::cell_name(cx, cy));
        return Some(match against(i) {
          Some(a) => v.against(a),
          None => v,
        });
      }
      let block = |v: usize, most: usize| (v * per as usize, ((v + 1) * per as usize).min(most));
      let ((c0, c1), (r0, r1)) = (block(c, w), block(r, h));
      let live = (r0..r1).map(|r| cells.get(r * w + c0..r * w + c1).map_or(0, |v| v.iter().filter(|&&s| s != 0).count())).sum::<usize>();
      Some(block_reading(live as u64, (cx, cy), ((c1 - c0) as u64, (r1 - r0) as u64)))
    };
    self.cells(l, first, per, &read, draw)
  }

  /// A lattice of cells whose marks are named by themselves: a column of bits is one cell's.
  pub fn shows_cells(&mut self, l: Lattice, first: (i64, i64), per: (u64, u64)) {
    self.cells_at.push(CellsAt { l, first, per });
  }

  /// The points of a chart's series, in their order along `x`: read from anywhere in the plot, the
  /// series nearest the point first.
  pub fn series<R>(&mut self, plot: Rect, pts: &[Pos2], read: &dyn Fn(usize) -> Reading, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    if let Some(a) = &mut self.asking {
      a.series(plot, pts, read);
    }
    self.lay(draw)
  }

  /// Wires, or fibres: `n` cubic curves, each of a thing. The one nearest a point on it is read
  /// there; the keys go to what they join, not to them.
  pub fn wires<R>(
    &mut self,
    n: usize,
    curve: &dyn Fn(usize) -> [Pos2; 4],
    thing: &dyn Fn(usize) -> Option<Thing>,
    read: &dyn Fn(usize) -> Option<Reading>,
    draw: impl FnOnce(&mut Brush<'_, 'a>) -> R,
  ) -> R {
    if let Some(a) = &mut self.asking {
      a.wires(n, curve, thing, read);
    }
    self.lay(draw)
  }
}

impl Asking {
  /// Marks in rows and columns asked ([`Pen::marks_framed`]).
  fn lattice(&mut self, l: Lattice, frame: &dyn Fn(usize, usize) -> Rect, thing: &dyn Fn(usize, usize) -> Option<Thing>, read: &dyn Fn(usize, usize) -> Option<Reading>) {
    let a = self;
    a.groups += 1;
    if l.cols == 0 || l.rows == 0 {
      return;
    }
    let mark = |c: usize, r: usize, reading: Reading| move |group: usize| Mark { rect: frame(c, r), framed: Framed::Box, thing: thing(c, r), reading, group };
    match a.ask.clone() {
      Ask::At(p) => {
        let d = l.whole().distance_to_pos(p);
        if d <= REACH && a.best.as_ref().is_none_or(|b| d <= b.0) {
          let (c, r) = l.near(p);
          if let Some(v) = read(c, r) {
            a.take(d, mark(c, r, v));
          }
        }
      }
      Ask::Next { from, dir, .. } => {
        let Some((mut c, mut r)) = l.first(from, dir) else { return };
        let (dx, dy) = dir.step();
        // (past the places that have no mark, as a strip's not come to yet)
        for _ in 0..l.cols.max(l.rows) {
          let Some(k) = step(from, frame(c, r), dir) else { return };
          if a.best.as_ref().is_some_and(|b| k > b.0) {
            return;
          }
          if let Some(v) = read(c, r) {
            a.take(k, mark(c, r, v));
            return;
          }
          let next = (c as i64 + dx, r as i64 + dy);
          if next.0 < 0 || next.1 < 0 || next.0 >= l.cols as i64 || next.1 >= l.rows as i64 {
            return;
          }
          (c, r) = (next.0 as usize, next.1 as usize);
        }
      }
      Ask::Turn { from, dir, .. } => {
        let n = l.cols * l.rows;
        if n <= LOOK_MOST {
          for i in 0..n {
            let (c, r) = (i % l.cols, i / l.cols);
            let was = a.turn;
            if a.in_turn(frame(c, r)) {
              match read(c, r) {
                Some(v) => a.set(mark(c, r, v)),
                None => a.turn = was,
              }
            }
          }
          return;
        }
        // (a map of many cells, each framed as its place is: the places in their order from there on)
        for (c, r) in l.turns(from, dir).take(LOOK_MOST) {
          let was = a.turn;
          if !a.in_turn(frame(c, r)) {
            continue;
          }
          if let Some(v) = read(c, r) {
            a.set(mark(c, r, v));
            return;
          }
          a.turn = was;
        }
      }
      Ask::Again { rect: was, group, thing: of } => {
        let here = l.near(was.center());
        // (the place it was at first; a small lattice is looked through for the thing)
        let found = of.and_then(|t| {
          let is = |&(c, r): &(usize, usize)| thing(c, r) == Some(t);
          Some(here).filter(is).or_else(|| (l.cols * l.rows <= LOOK_MOST).then(|| (0..l.rows).flat_map(|r| (0..l.cols).map(move |c| (c, r))).find(is)).flatten())
        });
        let (at, k) = match found {
          Some(at) => (at, if group == a.groups { 0.0 } else { 1.0 }),
          None => {
            let d = l.whole().distance_to_pos(was.center());
            if d > 4.0 * REACH {
              return;
            }
            // (a group of the same place in the drawing stands for the same marks)
            (here, if group == a.groups { 5.0 } else { 10.0 } + d)
          }
        };
        if a.best.as_ref().is_none_or(|b| k <= b.0) {
          if let Some(v) = read(at.0, at.1) {
            a.take(k, mark(at.0, at.1, v));
          }
        }
      }
      Ask::All { most } => {
        let n = l.cols * l.rows;
        for i in (0..n).step_by(n.div_ceil(most.max(1)).max(1)) {
          let (c, r) = (i % l.cols, i / l.cols);
          if let Some(v) = read(c, r) {
            a.take(0.0, mark(c, r, v));
          }
        }
      }
    }
  }

  /// A chart's series asked ([`Pen::series`]).
  fn series(&mut self, plot: Rect, pts: &[Pos2], read: &dyn Fn(usize) -> Reading) {
    let a = self;
    a.groups += 1;
    if pts.is_empty() {
      return;
    }
    let mark = |i: usize| move |group: usize| Mark { rect: Rect::from_center_size(pts[i], vec2(1.0, 1.0)), framed: Framed::Point(plot), thing: None, reading: read(i), group };
    // the point nearest across, of those as near the nearest down
    let nearest = |p: Pos2| {
      let d = |q: &Pos2| ((q.x - p.x).abs(), (q.y - p.y).abs());
      (0..pts.len()).min_by(|&i, &k| d(&pts[i]).partial_cmp(&d(&pts[k])).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0)
    };
    match a.ask.clone() {
      Ask::At(p) => {
        if !plot.expand(REACH).contains(p) {
          return;
        }
        let i = nearest(p);
        let seg = |i: usize, k: usize| on_segment(p, pts[i], pts[k]).distance(p);
        let near = [Some(pts[i].distance(p)), i.checked_sub(1).map(|k| seg(k, i)), (i + 1 < pts.len()).then(|| seg(i, i + 1))].into_iter().flatten().fold(f32::INFINITY, f32::min);
        a.take(if near <= NEAR_LINE { near } else { FAR + near }, mark(i));
      }
      Ask::Next { from, group, dir } => {
        let f = from.center();
        let along = matches!(dir, Dir::Left | Dir::Right);
        if group == Some(a.groups) && along {
          // along its own series: the next point a pixel on
          let next = if dir == Dir::Right { (0..pts.len()).find(|&i| pts[i].x > f.x + 0.75) } else { (0..pts.len()).rev().find(|&i| pts[i].x < f.x - 0.75) };
          if let Some(i) = next {
            a.take(0.0, mark(i));
          }
          return;
        }
        let rank = |i: usize| step(from, Rect::from_center_size(pts[i], vec2(1.0, 1.0)), dir);
        let best =
          if along { (0..pts.len()).filter_map(|i| rank(i).map(|k| (k, i))).min_by(|x, y| x.0.total_cmp(&y.0)) } else { Some(nearest(f)).and_then(|i| rank(i).map(|k| (k, i))) };
        if let Some((k, i)) = best {
          a.take(k, mark(i));
        }
      }
      Ask::Turn { .. } => {
        for i in 0..pts.len() {
          if a.in_turn(Rect::from_center_size(pts[i], vec2(1.0, 1.0))) {
            a.set(mark(i));
          }
        }
      }
      Ask::Again { rect: was, group, .. } => {
        let i = nearest(was.center());
        let d = pts[i].distance(was.center());
        if group == a.groups {
          a.take(0.5, mark(i));
        } else if d <= 4.0 * REACH {
          a.take(10.0 + d, mark(i));
        }
      }
      Ask::All { most } => {
        for i in (0..pts.len()).step_by(pts.len().div_ceil(most.max(1)).max(1)) {
          a.take(0.0, mark(i));
        }
      }
    }
  }

  /// Wires asked ([`Pen::wires`]).
  fn wires(&mut self, n: usize, curve: &dyn Fn(usize) -> [Pos2; 4], thing: &dyn Fn(usize) -> Option<Thing>, read: &dyn Fn(usize) -> Option<Reading>) {
    let a = self;
    a.groups += 1;
    let Ask::At(p) = a.ask else { return };
    let mut best: Option<(f32, usize, Pos2)> = None;
    for i in 0..n {
      let c = curve(i);
      // (a curve lies within the box of its four points: most lie nowhere near)
      if !Rect::from_points(&c).expand(NEAR_WIRE).contains(p) {
        continue;
      }
      for k in 0..PIECES {
        let (from, to) = curve_piece(c, k, PIECES);
        let q = on_segment(p, from, to);
        let d = q.distance(p);
        if d <= NEAR_WIRE && best.is_none_or(|b| d < b.0) {
          best = Some((d, i, q));
        }
      }
    }
    if let Some((d, i, q)) = best {
      // (what a wire joins, as near, is read before it)
      if a.best.as_ref().is_none_or(|b| d + 0.5 <= b.0) {
        if let Some(reading) = read(i) {
          a.take(d + 0.5, |group| Mark { rect: Rect::from_center_size(q, vec2(1.0, 1.0)), framed: Framed::Line, thing: thing(i), reading, group });
        }
      }
    }
  }
}

/// A block of cells that share a point: how many of them live.
pub fn block_reading(live: u64, (x, y): (i64, i64), (w, h): (u64, u64)) -> Reading {
  use crate::app::values::group;
  Reading::of(if live == 1 { "1 live cell".to_string() } else { format!("{} live cells", group(live)) }, format!("in x {x} to {}, y {y} to {}", x + w as i64 - 1, y + h as i64 - 1))
    .against(format!("of the {} cells there", group(w * h)))
}

/// What lies over a visual's marks: the cell under the viewport's cursor and the cells picked,
/// framed wherever the visual has them; the mark read; and in the other visuals, the cells the mark
/// read stands for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Over {
  pub cursor: Option<(i64, i64)>,
  pub picked: Option<ghl::Rect>,
  pub read: Option<(Rect, Framed)>,
  pub linked: Option<ghl::Rect>,
}

/// What of a reading a window draws beside its visuals: the tip at the mark, and the reading in the
/// probe's panel, in the rectangle that panel leaves it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reads {
  pub tip: Option<Tip>,
  pub probe: Option<(Rect, Reading)>,
}

/// The least a frame round cells is drawn at, in points: a cell a pixel wide is found by its frame.
const FRAME_LEAST: f32 = 5.0;

/// A rectangle as it is framed: at least [`FRAME_LEAST`] a side, about its middle.
fn at_least(r: Rect) -> Rect {
  Rect::from_center_size(r.center(), vec2(r.width().max(FRAME_LEAST), r.height().max(FRAME_LEAST)))
}

/// Draws what lies over a visual's marks, `cells` where it has cells of the universe: the frame of
/// what is picked in the warm colour, of the cursor's cell in the focus colour, of the mark read in
/// the ink, each a line of a pixel outside it; a chart's point ringed, dashed to its axes.
pub fn draw_over(pen: &mut Pen, cells: &[CellsAt], o: &Over) {
  let t = 1.0 / pen.ppp;
  let round = |pen: &mut Pen, r: Rect, c: [f32; 4], light: f32| {
    let r = at_least(r).expand(t);
    pen.plain(Plain::Over, |k| k.frame(r.min.x, r.min.y, r.width(), r.height(), c, light));
  };
  if let Some(p) = o.picked {
    let lit = pen.light.at(0.5);
    for r in cells.iter().filter_map(|c| c.of(p)) {
      round(pen, r, rgba(Ink::hot()), lit);
    }
  }
  if let Some(l) = o.linked {
    let mut c = rgba(Ink::ink());
    c[3] = 0.7;
    for r in cells.iter().filter_map(|c| c.of(l)) {
      round(pen, r, c, 1.0);
    }
  }
  if let Some((x, y)) = o.cursor {
    for r in cells.iter().filter_map(|c| c.of(ghl::Rect::new(x, y, 1, 1))) {
      round(pen, r, rgba(Ink::accent()), 1.0);
    }
  }
  match o.read {
    Some((r, Framed::Box)) => round(pen, r, rgba(Ink::ink()), 1.0),
    Some((r, Framed::Point(plot))) => {
      let at = r.center();
      let mut c = rgba(Ink::ink());
      c[3] = 0.5;
      pen.plain(Plain::Over, |k| {
        k.vline(at.x.floor() + 0.5, at.y + 5.0, plot.max.y, Some((2.0, 3.0)), c, false);
        k.hline(plot.min.x, at.x - 5.0, at.y.floor() + 0.5, Some((2.0, 3.0)), c, false);
        k.ring(at.x, at.y, 4.0, 1.25, rgba(Ink::ink()), 1.0);
      });
    }
    Some((_, Framed::Line)) | None => {}
  }
}

/// A mark's tip: its reading, the mark it hangs on, and the window it stays in.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
  pub mark: Rect,
  pub reading: Reading,
  pub window: Rect,
}

/// A tip's paddings (the kit's `.k-tip`: 9 14 10 12, top, right, bottom, left), the gap under its
/// first line, the lines of its two sizes, and how wide its words run at the most.
const TIP_PAD: [f32; 4] = [9.0, 14.0, 10.0, 12.0];
const TIP_GAP: f32 = 5.0;
const TIP_B: f32 = 16.5;
const TIP_LINE: f32 = 15.0;
const TIP_MOST: f32 = 300.0;
/// How far a tip stands from its mark.
const TIP_OFF: f32 = 8.0;

/// A tip laid out: its lines, each with what it is (0 the value, 1 the name, 2 what it is measured
/// against), and its rectangle.
struct TipLaid {
  value: Vec<String>,
  lines: Vec<(String, bool)>,
  rect: Rect,
}

fn tip_laid(pen: &Pen, t: &Tip) -> TipLaid {
  let most = TIP_MOST.min(t.window.width() - TIP_PAD[1] - TIP_PAD[3] - 8.0).max(40.0);
  let value = pen.wrap(FaceId::VisLabel, FaceId::VisLabelNum, &t.reading.value, most);
  let mut lines: Vec<(String, bool)> = pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, &t.reading.name, most).into_iter().map(|l| (l, false)).collect();
  if let Some(a) = &t.reading.against {
    lines.extend(pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, a, most).into_iter().map(|l| (l, true)));
  }
  let vw = value.iter().map(|l| pen.line_width(FaceId::VisLabel, FaceId::VisLabelNum, l)).fold(0.0, f32::max);
  let lw = lines.iter().map(|(l, _)| pen.line_width(FaceId::VisBody, FaceId::VisBodyNum, l)).fold(0.0, f32::max);
  let w = (TIP_PAD[3] + vw.max(lw) + TIP_PAD[1]).ceil();
  let h = (TIP_PAD[0] + value.len() as f32 * TIP_B + if lines.is_empty() { 0.0 } else { TIP_GAP } + lines.len() as f32 * TIP_LINE + TIP_PAD[2]).ceil();
  TipLaid { value, lines, rect: tip_place(t.mark, vec2(w, h), t.window) }
}

/// Where a tip of `size` stands by a mark in a window: over it, from its middle to the right; under
/// it where there is no room over it; to the left where there is none at the right; beside it where
/// it would lie on it.
pub fn tip_place(mark: Rect, size: egui::Vec2, window: Rect) -> Rect {
  let edge = window.shrink(4.0);
  let mark = at_least(mark);
  let x = mark.center().x - TIP_PAD[3];
  let x = if x + size.x <= edge.max.x { x } else { mark.center().x + TIP_PAD[1] - size.x };
  let x = x.min(edge.max.x - size.x).max(edge.min.x);
  let (over, under) = (mark.min.y - TIP_OFF - size.y, mark.max.y + TIP_OFF);
  let y = if over >= edge.min.y {
    over
  } else if under + size.y <= edge.max.y {
    under
  } else {
    // neither: beside it, at the side that has the room, else where it covers the least
    let y = (mark.center().y - size.y / 2.0).min(edge.max.y - size.y).max(edge.min.y);
    let (right, left) = (mark.max.x + TIP_OFF, mark.min.x - TIP_OFF - size.x);
    let x = if right + size.x <= edge.max.x || edge.max.x - mark.max.x >= mark.min.x - edge.min.x { right.min(edge.max.x - size.x) } else { left }.max(edge.min.x);
    return Rect::from_min_size(pos2(x.round(), y.round()), size);
  };
  Rect::from_min_size(pos2(x.round(), y.round()), size)
}

/// The rectangle a tip takes.
pub fn tip_rect(pen: &Pen, t: &Tip) -> Rect {
  tip_laid(pen, t).rect
}

/// Draws a mark's tip as the kit's tips are (`.k-tip`, as `controls::Tip` has them): the plate of what comes up, a hairline
/// round it, one of the glow along its top; the value in the ink, under it the name, and in the third ink what the value is
/// measured against.
pub fn draw_tip(pen: &mut Pen, t: &Tip) {
  let l = tip_laid(pen, t);
  let r = l.rect;
  let on = controls::draw::pop();
  let edge = rgba(controls::draw::between(Ink::chrome2(), 0.38, on));
  pen.plain(Plain::Ground, |k| {
    k.fill(r.min.x, r.min.y, r.width(), r.height(), edge, 1.0);
    k.fill(r.min.x + 1.0, r.min.y + 1.0, r.width() - 2.0, r.height() - 2.0, rgba(on), 1.0);
    k.fill(r.min.x, r.min.y, r.width(), 1.0, rgba(Ink::glow()), 1.0);
  });
  let x = r.min.x + TIP_PAD[3];
  let mut y = r.min.y + TIP_PAD[0];
  for v in &l.value {
    pen.line(FaceId::VisLabel, FaceId::VisLabelNum, v, x, y, TIP_B, rgba(Ink::ink()), 1.0);
    y += TIP_B;
  }
  y += TIP_GAP;
  for (line, against) in &l.lines {
    pen.line(FaceId::VisBody, FaceId::VisBodyNum, line, x, y, TIP_LINE, rgba(if *against { Ink::ink3() } else { Ink::ink2() }), 1.0);
    y += TIP_LINE;
  }
}

/// A reading in the probe's panel (`.k-readout`, wrapped to its width; its words are small, so on a
/// plate's fill, which the cells behind it do not show through): the box and its corners, the value in
/// the ink, the name in the warm colour, and in the third ink what it is measured against.
/// Its height.
pub fn draw_reading(pen: &mut Pen, r: Rect, read: &Reading) -> f32 {
  let w = r.width() - 28.0;
  let value = pen.wrap(FaceId::VisLabel, FaceId::VisLabelNum, &read.value, w);
  let name = pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, &read.name, w);
  let against = read.against.as_ref().map(|a| pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, a, w)).unwrap_or_default();
  let h = 12.0 + value.len() as f32 * TIP_B + 2.0 + name.len() as f32 * TIP_LINE + if against.is_empty() { 0.0 } else { 2.0 + against.len() as f32 * TIP_LINE } + 12.0;
  pen.plain(Plain::Ground, |k| {
    k.fill(r.min.x, r.min.y, r.width(), h, rgba(crate::compose::kit::plate_fill()), 1.0);
    for (x, y) in [(r.min.x, r.min.y), (r.max.x - 2.0, r.min.y), (r.min.x, r.min.y + h - 2.0), (r.max.x - 2.0, r.min.y + h - 2.0)] {
      k.fill(x, y, 2.0, 2.0, rgba(Ink::chrome2()), 1.0);
    }
  });
  let x = r.min.x + 14.0;
  let mut y = r.min.y + 12.0;
  for l in &value {
    pen.line(FaceId::VisLabel, FaceId::VisLabelNum, l, x, y, TIP_B, rgba(Ink::ink()), 1.0);
    y += TIP_B;
  }
  y += 2.0;
  for l in &name {
    pen.line(FaceId::VisBody, FaceId::VisBodyNum, l, x, y, TIP_LINE, rgba(if read.term { Ink::ink2() } else { Ink::hot() }), 1.0);
    y += TIP_LINE;
  }
  y += 2.0;
  for l in &against {
    pen.line(FaceId::VisBody, FaceId::VisBodyNum, l, x, y, TIP_LINE, rgba(Ink::ink3()), 1.0);
    y += TIP_LINE;
  }
  h
}

#[cfg(test)]
mod tests {
  use super::{super::of, *};
  use crate::compose::vis::Light;

  fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
  }
  fn pen<'a>() -> Pen<'a> {
    Pen::new(&[], 1.0, [64.0, 64.0], None, Light::NONE, 0.0, &[])
  }
  fn asked(ask: Ask, draw: impl Fn(&mut Pen)) -> Option<Mark> {
    let mut p = pen();
    p.ask(ask);
    draw(&mut p);
    assert!(p.quads().is_empty() && p.under().is_empty() && p.net().is_none(), "asked, it draws nothing");
    p.answer()
  }
  /// Eight by four places twelve apart, their marks ten; under them a bar.
  fn board(p: &mut Pen) {
    let l = Lattice::new(10.0, 10.0, 12.0, 12.0, 8, 4).marked(10.0, 10.0);
    p.cells(l, (100, 200), 1, &|c, r| (c != 5).then(|| Reading::of(format!("{c},{r}"), "cell")), |_| {});
    p.mark(r(10.0, 80.0, 90.0, 6.0), || Reading::of("bar", "the bar").against("all"), |ink| ink.fill(10.0, 80.0, 90.0, 6.0, [1.0; 4], 1.0));
  }
  fn value(m: Option<Mark>) -> String {
    m.map_or("none".into(), |m| m.reading.value)
  }

  /// A hairline is one pixel of the display thick wherever it lies, at every scale Windows sets: not one here and two
  /// there, as a line a point thick would be at 125 per cent.
  #[test]
  fn a_hairline_is_one_pixel_of_the_display_at_any_scale() {
    let palette = [[0u8; 4]; 2];
    let c = [1.0f32; 4];
    for ppp in [1.0f32, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
      for k in 0..60 {
        let at = 10.0 + k as f32 * 0.37;
        let mut p = Pen::new(&[], ppp, [1024.0, 1024.0], None, Light::NONE, 0.0, &palette);
        p.plain(Plain::Axis, |ink| {
          ink.hline(5.0, 60.0, at, None, c, false);
          ink.vline(at, 5.0, 60.0, None, c, false);
          ink.frame(20.0, at, 30.0, 40.0, c, 1.0);
          ink.frame_round(20.0, at, 30.0, 40.0, c, 1.0);
          let hair = ink.hair();
          ink.fill(5.0, at, 50.0, hair, c, 1.0);
        });
        let q = p.quads();
        assert_eq!(q.len(), 11, "two lines, two frames of four sides, and one more line");
        for q in q {
          assert!(q.rect[2].min(q.rect[3]) == 1.0 && q.rect[2].max(q.rect[3]) > 20.0, "{:?} at {at}, {ppp} pixels a point", q.rect);
        }
      }
    }
  }

  #[test]
  fn a_point_reads_the_mark_it_is_on_and_one_it_is_near() {
    assert_eq!(value(asked(Ask::At(pos2(12.0, 12.0)), board)), "0,0");
    // in the gap between two marks: the place it is of
    assert_eq!(value(asked(Ask::At(pos2(21.5, 12.0)), board)), "0,0");
    assert_eq!(value(asked(Ask::At(pos2(93.0, 47.0)), board)), "6,3");
    // just off the lattice, and too far off it
    assert_eq!(value(asked(Ask::At(pos2(5.0, 12.0)), board)), "0,0");
    assert_eq!(value(asked(Ask::At(pos2(2.0, 12.0)), board)), "none");
    // a place with no mark reads nothing
    assert_eq!(value(asked(Ask::At(pos2(75.0, 12.0)), board)), "none");
    assert_eq!(value(asked(Ask::At(pos2(50.0, 83.0)), board)), "bar");
    let m = asked(Ask::At(pos2(12.0, 12.0)), board).expect("a mark");
    assert_eq!((m.thing, m.rect), (Some(Thing::Cell(100, 200)), r(10.0, 10.0, 10.0, 10.0)));
    assert_eq!(asked(Ask::At(pos2(50.0, 83.0)), board).expect("the bar").reading.text(), "bar · the bar · all");
  }

  #[test]
  fn an_arrow_goes_to_the_nearest_mark_that_way() {
    let go = |from: &Mark, dir| asked(Ask::Next { from: from.rect, group: Some(from.group), dir }, board);
    let at = asked(Ask::At(pos2(12.0, 12.0)), board).expect("a mark");
    let right = go(&at, Dir::Right).expect("one at the right");
    assert_eq!(right.reading.value, "1,0");
    assert_eq!(value(go(&right, Dir::Down)), "1,1");
    assert_eq!(value(go(&at, Dir::Left)), "none", "nothing lies there");
    // over the places that have no mark
    let four = asked(Ask::At(pos2(60.0, 24.0)), board).expect("a mark");
    assert_eq!(four.reading.value, "4,1");
    assert_eq!(value(go(&four, Dir::Right)), "6,1");
    // out of the lattice, and back into the column it is level with
    let last = asked(Ask::At(pos2(36.0, 47.0)), board).expect("a mark");
    let bar = go(&last, Dir::Down).expect("the bar under it");
    assert_eq!(bar.reading.value, "bar");
    assert_eq!(value(go(&bar, Dir::Up)), "3,3");
    // from no mark: the first met from that side
    let from = Rect::from_center_size(pos2(0.0, 30.0), vec2(0.0, 0.0));
    assert_eq!(value(asked(Ask::Next { from, group: None, dir: Dir::Right }, board)), "0,1");
  }

  #[test]
  fn a_turn_goes_through_every_mark_in_order_and_ends() {
    // a lattice with a column that has no marks, a bar, two marks on one another, and a map of more
    // places than are looked through one by one
    let draw = |p: &mut Pen| {
      board(p);
      for w in ["one", "other"] {
        p.mark(r(40.0, 120.0, 4.0, 4.0), || Reading::of(w, "two on one another"), |_| {});
      }
    };
    for (dir, first, last) in [(Dir::Right, "0,0", "7,3"), (Dir::Down, "0,0", "other"), (Dir::Left, "7,3", "0,0"), (Dir::Up, "other", "0,0")] {
      let (mut from, mut group, mut seen) = (Rect::from_center_size(if onward(dir) { pos2(0.0, 0.0) } else { pos2(900.0, 900.0) }, vec2(0.0, 0.0)), None, Vec::new());
      while let Some(m) = asked(Ask::Turn { from, group, dir }, draw) {
        (from, group) = (m.rect, Some(m.group));
        seen.push(m.reading.value);
        assert!(seen.len() <= 40, "{dir:?} goes round: {seen:?}");
      }
      assert_eq!((seen[0].as_str(), seen[seen.len() - 1].as_str()), (first, last), "{dir:?}");
      let n = seen.len();
      seen.sort();
      seen.dedup();
      assert_eq!((n, seen.len()), (7 * 4 + 3, 7 * 4 + 3), "{dir:?}: every mark once");
    }
    let map = |p: &mut Pen| p.cells(Lattice::new(10.0, 10.0, 1.0, 1.0, 300, 200), (0, 0), 1, &|c, r| (c % 50 != 7).then(|| Reading::of(format!("{c},{r}"), "cell")), |_| {});
    for (dir, from, want) in [
      (Dir::Right, (3, 5), "3,6"),
      (Dir::Right, (3, 199), "4,0"),
      (Dir::Right, (6, 199), "8,0"),
      (Dir::Left, (3, 5), "3,4"),
      (Dir::Left, (8, 0), "6,199"),
      (Dir::Down, (3, 5), "4,5"),
      (Dir::Down, (299, 5), "0,6"),
      (Dir::Up, (0, 6), "299,5"),
      (Dir::Up, (8, 6), "6,6"),
    ] {
      let at = Lattice::new(10.0, 10.0, 1.0, 1.0, 300, 200).rect(from.0, from.1);
      assert_eq!(value(asked(Ask::Turn { from: at, group: Some(1), dir }, map)), want, "{dir:?} from {from:?}");
    }
    assert_eq!(value(asked(Ask::Turn { from: Lattice::new(10.0, 10.0, 1.0, 1.0, 300, 200).rect(299, 199), group: Some(1), dir: Dir::Right }, map)), "none");
  }

  #[test]
  fn a_mark_read_before_is_found_again_by_what_it_stands_for() {
    let at = asked(Ask::At(pos2(36.0, 24.0)), board).expect("a mark");
    assert_eq!(at.thing, Some(Thing::Cell(102, 201)));
    let again = Ask::Again { rect: at.rect, group: at.group, thing: at.thing };
    // the same cells a column on: the cell has moved with them
    let moved = |p: &mut Pen| {
      let l = Lattice::new(10.0, 10.0, 12.0, 12.0, 8, 4);
      p.cells(l, (101, 200), 1, &|c, r| Some(Reading::of(format!("{c},{r}"), "cell")), |_| {});
    };
    let m = asked(again.clone(), moved).expect("found");
    assert_eq!((m.reading.value.as_str(), m.thing), ("1,1", Some(Thing::Cell(102, 201))));
    // cells of another place: the mark where it was
    let other = |p: &mut Pen| {
      let l = Lattice::new(10.0, 10.0, 12.0, 12.0, 8, 4);
      p.cells(l, (900, 900), 1, &|c, r| Some(Reading::of(format!("{c},{r}"), "cell")), |_| {});
    };
    assert_eq!(value(asked(again, other)), "2,1");
  }

  #[test]
  fn a_series_is_read_from_anywhere_in_its_plot_and_walked_point_by_point() {
    let plot = r(0.0, 0.0, 200.0, 100.0);
    let a: Vec<Pos2> = (0..=20).map(|i| pos2(i as f32 * 10.0, 20.0)).collect();
    let b: Vec<Pos2> = (0..=20).map(|i| pos2(i as f32 * 10.0, 80.0)).collect();
    let draw = |p: &mut Pen| {
      p.series(plot, &a, &|i| Reading::of(format!("a{i}"), "a"), |_| {});
      p.series(plot, &b, &|i| Reading::of(format!("b{i}"), "b"), |_| {});
    };
    assert_eq!(value(asked(Ask::At(pos2(52.0, 22.0)), draw)), "a5");
    assert_eq!(value(asked(Ask::At(pos2(52.0, 60.0)), draw)), "b5", "the nearer of the two, from afar");
    assert_eq!(value(asked(Ask::At(pos2(52.0, 200.0)), draw)), "none");
    let m = asked(Ask::At(pos2(52.0, 22.0)), draw).expect("a point");
    assert_eq!(m.framed, Framed::Point(plot));
    let next = asked(Ask::Next { from: m.rect, group: Some(m.group), dir: Dir::Right }, draw);
    assert_eq!(value(next), "a6");
    assert_eq!(value(asked(Ask::Next { from: m.rect, group: Some(m.group), dir: Dir::Down }, draw)), "b5");
    // a mark in the plot within reach is read before the series are from afar
    let with = |p: &mut Pen| {
      draw(p);
      p.mark(r(50.0, 48.0, 4.0, 4.0), || Reading::of("dot", "dot"), |_| {});
    };
    assert_eq!(value(asked(Ask::At(pos2(52.0, 50.0)), with)), "dot");
  }

  #[test]
  fn a_wire_is_read_along_it_and_what_it_joins_before_it() {
    let draw = |p: &mut Pen| {
      let line = |i: usize| (pos2(0.0, 10.0 + 30.0 * i as f32), pos2(100.0, 30.0 + 30.0 * i as f32));
      p.wires(
        2,
        &|i| [line(i).0, line(i).0 + (line(i).1 - line(i).0) / 3.0, line(i).0 + (line(i).1 - line(i).0) / 1.5, line(i).1],
        &|i| Some(Thing::Gate(i)),
        &|i| Some(Reading::of(format!("w{i}"), "wire")),
        |_| {},
      );
      p.mark(r(96.0, 26.0, 8.0, 8.0), of(Thing::Gate(7), || Reading::of("gate", "gate")), |_| {});
    };
    let m = asked(Ask::At(pos2(50.0, 21.0)), draw).expect("a wire");
    assert_eq!((m.reading.value.as_str(), m.thing, m.framed), ("w0", Some(Thing::Gate(0)), Framed::Line));
    assert!((m.rect.center() - pos2(50.0, 20.0)).length() < 1.5, "its tip hangs where it is touched: {:?}", m.rect);
    assert_eq!(value(asked(Ask::At(pos2(50.0, 35.0)), draw)), "none", "between two wires");
    assert_eq!(value(asked(Ask::At(pos2(98.0, 29.0)), draw)), "gate");
  }

  #[test]
  fn cells_are_found_where_a_drawing_has_them_and_no_further() {
    let l = Lattice::new(10.0, 20.0, 5.0, 5.0, 32, 3);
    let c = CellsAt { l, first: (544, 299), per: (1, 1) };
    assert_eq!(c.of(ghl::Rect::new(545, 300, 1, 1)), Some(r(15.0, 25.0, 5.0, 5.0)));
    assert_eq!(c.of(ghl::Rect::new(576, 300, 1, 1)), None);
    // a tile that reaches past them: the part of it they have
    assert_eq!(c.of(ghl::Rect::new(512, 256, 64, 64)), Some(l.whole()));
    // eight cells a place, and places before the universe's first cell
    let far = CellsAt { l, first: (-256, -8), per: (8, 8) };
    assert_eq!(far.of(ghl::Rect::new(-1, -1, 1, 1)), Some(r(10.0 + 31.0 * 5.0, 20.0, 5.0, 5.0)));
    let edge = CellsAt { l, first: (i64::MAX - 40, 0), per: (1, 1) };
    assert_eq!(edge.of(ghl::Rect::new(i64::MIN, 0, 1, 1)), None);
  }

  #[test]
  fn a_tip_stands_by_its_mark_in_the_window_and_never_on_it() {
    let window = r(0.0, 0.0, 800.0, 600.0);
    let size = vec2(200.0, 70.0);
    for (x, y) in [(400.0, 300.0), (2.0, 2.0), (790.0, 2.0), (2.0, 590.0), (790.0, 590.0), (400.0, 40.0)] {
      let mark = r(x, y, 8.0, 8.0);
      let t = tip_place(mark, size, window);
      assert!(window.contains_rect(t), "in the window: {t:?} by {mark:?}");
      assert!(!t.intersects(mark), "clear of its mark: {t:?} by {mark:?}");
    }
    // a window too low for it over or under: beside it
    let low = r(0.0, 0.0, 700.0, 90.0);
    let mark = r(100.0, 40.0, 10.0, 10.0);
    let t = tip_place(mark, size, low);
    assert!(low.contains_rect(t) && !t.intersects(mark), "{t:?}");
  }

  #[test]
  fn a_ring_covers_as_much_as_its_line_is_long() {
    let mut p = pen();
    p.plain(Plain::Over, |ink| ink.ring(50.0, 50.0, 4.0, 1.25, [1.0; 4], 1.0));
    let sum: f32 = p.quads().iter().map(|q| q.color[3]).sum();
    let line = std::f32::consts::TAU * 4.0 * 1.25;
    assert!((sum - line).abs() < 0.15 * line, "{sum} of {line}");
    assert!(p.quads().iter().all(|q| q.rect[2] == 1.0 && q.rect[3] == 1.0));
  }
}
