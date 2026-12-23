//! The recursion's memo as its visuals draw it (ui/spec.html, Visuals: the recursion's memo;
//! `ui/tools/vis/memo.js`): one node with its entry, a level's table slot by slot, how much of what the
//! steps ask for is new, a step wave by wave, and the windows it computed at the floor.
//!
//! Their data are the engine's own record of a step, its tables read in place, and the steps recorded along
//! the run (`app::vis_memo`). A node is a thing wherever one is drawn: a slot, a quarter, a window; picked,
//! it is the one Memo entry follows, marked in the others and wherever in view its content lies. A level is
//! one too: picked, it is the one all of them look at.

use std::hash::{Hash, Hasher};

use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use ghl::{inspect::Answer, NONE};

use super::{
  eng::{columns, count_axis},
  map_code,
  marks::{block_reading, Lattice, Reading, Thing},
  of,
  plot::{self, Anchor, Plot},
  race::brief,
  rgba,
  rule::{cell_name, state_words, GRID},
  Brush, Part, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::{
  app::{
    values::{group, mean},
    vis_memo::{load_of, off_home, percent, side_words, Asked, NodeData, NodeLog, NodeStep, NodeWas, Square, StepData, StepLog, StepWas, TableData, TableLog, FRESH},
    visuals::Got,
  },
  compose::{chrome::FaceId, theme::Ink},
  terms, vis_set,
};

const NODE: (&str, &str) =
  ("Node", "A square of the universe, a power of two of cells a side, held as the IDs of its four quarters. Two squares with the same cells are one node.");
const ID: (&str, &str) = ("ID", "The number a node was given when it was first seen. Equal IDs mean equal cells, wherever and whenever they occur.");
const KEY: (&str, &str) = ("Key", "The four IDs of a node's quarters. The memo is looked up by them: equal quarters, equal result.");
const SLOT: (&str, &str) = ("Slot", "A place in a level's hash table. A node's home slot follows from its four IDs; if it is taken, the node lies in the next free slot.");
const PROBES: (&str, &str) = ("Probes", "The slots a lookup reads before it finds its node: one, and one more for every slot the node lies from home.");
const WINDOW: (&str, &str) = ("Window", "A square the step asks the result of. It is found in the memo, or made from the results of smaller windows, or, at the floor, computed.");
const STEP: (&str, &str) =
  ("Step", "One call of the recursion on the root: as many generations for every cell at once. One of 2 to the power k asks for windows of every size down to the floor.");
const WAVE: (&str, &str) = ("Wave", "All windows of one level asked for at one moment of the step. A step longer than a window's leap reaches a level several times.");
const NOT_FOUND: (&str, &str) = (
  "Not found",
  "A window whose result the memo did not hold: it was made from the results of its parts or, at the floor, computed. The share falls as the run meets what it has seen before.",
);
const MEMO: (&str, &str) = terms::MEMO.pair();
const FLOOR: (&str, &str) = terms::FLOOR.pair();

/// Where each visual's data are read from.
const NODE_READ: &str = "The node by its place (`Observer::ids`) or its ID, its quarters and its population (`Observer::tile`), and its entry (`Observer::memo_lookup`), at a frame's cut; what a step had for it, from the step's own record (`Universe::step_record`).";
const TABLE_READ: &str = "The table as it lies in memory (`Universe::memo_part`), a stretch of it at a frame until it is read through; every level's size and tiles, by a walk over the distinct nodes (`Universe::level_infos`).";
const STEP_READ: &str = "The recursion's own record of a step (`Universe::record_next_step`, `Universe::step_record`), one a few times a second while the universe runs; while it stands, the step it would take (`Universe::rehearse_step`).";

/// The recursion's colour.
fn recursion() -> Color32 {
  Ink::eng("recursion")
}
/// What was not asked for, or is not there.
fn faint() -> Color32 {
  let mut c = rgba(Ink::chrome());
  c[3] *= 0.4;
  Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0) as u8)
}

/// The reason nothing is drawn.
fn reason(pen: &mut Pen, b: Rect, why: &str) {
  let (r, _) = pen.reason_places(b);
  pen.note(why, r.min.x, r.min.y, r.width());
}

/// So many generations, a power of two of them where they are many.
fn gens_words(n: u64) -> String {
  match n {
    1 => "1 generation".into(),
    n if n.is_power_of_two() && n >= 1 << 24 => format!("2{} generations", plot::raised(n.ilog2() as i32)),
    n => format!("{} generations", group(n)),
  }
}
/// The same without the word.
fn gens(n: u64) -> String {
  gens_words(n).split(' ').next().unwrap_or_default().to_string()
}

/// Which step a visual shows, in words.
fn step_words(d: &StepData) -> String {
  if d.rehearsed {
    format!("the step of {} it would take from generation {}", gens_words(d.gens()), group(d.generation))
  } else {
    format!("the step of {} to generation {}", gens_words(d.gens()), group(d.generation))
  }
}

/// What a visual's foot says its data are of, for those of the memo: a step's generations besides.
pub fn foot_words(got: &Got) -> Option<String> {
  if let Some(d) = got.data.downcast_ref::<StepData>() {
    let text = match &d.why {
      Some(_) => format!("generation {}", group(d.generation)),
      None if d.rehearsed => format!("from generation {} · a step of {} to come", group(d.generation), gens(d.gens())),
      None => format!("generation {} · a step of {}", group(d.generation), gens(d.gens())),
    };
    Some(text)
  } else if let Some(d) = got.data.downcast_ref::<TableData>() {
    Some(format!("generation {}", group(d.generation)))
  } else if let Some(d) = got.data.downcast_ref::<NodeData>() {
    let text = match d.step.filter(|_| d.asked.is_some()) {
      Some(s) if s.rehearsed => format!("from generation {} · a step of {} to come", group(d.generation), gens(s.gens)),
      Some(s) => format!("generation {} · a step of {}", group(d.generation), gens(s.gens)),
      None => format!("generation {}", group(d.generation)),
    };
    Some(text)
  } else {
    None
  }
}
/// The engine that holds the state now, where a visual's data are of before it took it from the recursion.
pub fn held_by(got: &Got) -> Option<&'static str> {
  let d = &got.data;
  let step = d.downcast_ref::<StepData>().filter(|d| d.why.is_none()).and_then(|d| d.held);
  let table = d.downcast_ref::<TableData>().filter(|d| d.why.is_none()).and_then(|d| d.held);
  step.or(table).or(d.downcast_ref::<NodeData>().filter(|d| d.why.is_none()).and_then(|d| d.held))
}
/// What the foot says while it does, the longest first.
pub fn held_words(got: &Got, by: &str) -> [String; 4] {
  let whole = foot_words(got).unwrap_or_default();
  let short = whole.split(" · ").next().unwrap_or_default().to_string();
  [format!("{whole} · as it was: the {by} holds the state"), format!("{short} · the {by} holds the state"), format!("{short} · the {by} now"), format!("{short} · as it was")]
}

/// A share as a bar between two stops (`.k-prog`), its end lit.
fn share_bar(pen: &mut Pen, share: f64, x: f32, y: f32, w: f32, read: impl Fn() -> Reading) {
  let (x0, x1) = (x + 9.0, x + w - 9.0);
  let end = x0 + (x1 - x0) * share.clamp(0.0, 1.0) as f32;
  pen.plain(Plain::Ground, |ink| {
    let c = rgba(Ink::chrome2());
    ink.fill(x, y, 5.0, 6.0, c, 1.0);
    ink.fill(x + w - 5.0, y, 5.0, 6.0, c, 1.0);
    let mut c = rgba(Ink::chrome());
    c[3] *= crate::compose::theme::strength("--k-s4");
    let mut at = x0;
    while at < x1 {
      ink.fill(at, y, ink.hair(), 6.0, c, 1.0);
      at += 6.0;
    }
  });
  pen.mark(Rect::from_min_max(pos2(x0, y), pos2(x1, y + 6.0)), read, |ink| {
    let peak = ink.light.peak;
    ink.fill(x0, y, end - x0, 6.0, rgba(Ink::holo2()), 1.0);
    ink.fill((end - 2.0).max(x0), y, 2.0, 6.0, rgba(Ink::glow()), 1.0);
    ink.fill((end - 1.0).max(x0), y, ink.hair(), 6.0, [1.0; 4], peak);
  });
}

/// A number with its words at the left and the last steps as bars at the right, as many as there is room for.
#[allow(clippy::too_many_arguments, reason = "a reading, and its bars")]
fn read_bars(pen: &mut Pen, b: Rect, number: &str, words: &str, words_w: f32, vals: &[f64], max: f64, read: &dyn Fn(usize) -> Reading) {
  let nw = pen.width(FaceId::VisRead, number, 0.0);
  let ww = words_w.min(b.width() - nw - 10.0).max(60.0);
  let used = pen.read_width(number, words, ww);
  let h = (b.height() - 4.0).max(34.0);
  pen.read(number, words, b.min.x, b.min.y + h, ww);
  let n = ((b.width() - used - 14.0) / 3.0).floor().max(0.0) as usize;
  if n < 8 {
    return;
  }
  let from = vals.len().saturating_sub(n);
  pen.meter(&vals[from..], max, b.max.x - n as f32 * 3.0, b.min.y, n as f32 * 3.0, h, 3.0, 1.0, false, &|i| read(from + i));
}

/// The steps a visual shows: those kept of the run, and the one shown where the run has not taken it.
fn steps_of(d: &StepData, got: &Got) -> StepLog {
  let mut log = got.derived.as_ref().and_then(|l| l.downcast_ref::<StepLog>()).cloned().unwrap_or_default();
  if d.why.is_none() && log.steps.last().is_none_or(|l| l.generation != d.generation || d.rehearsed) {
    log.steps.push(StepWas::of(d));
  }
  log
}

/// Steps taken together, in words.
fn was_words(w: &StepWas) -> String {
  if w.steps == 1 {
    format!("the step to generation {}", group(w.generation))
  } else {
    format!("{} steps recorded up to generation {}, a step on the mean", group(w.steps), group(w.generation))
  }
}
/// A count of theirs, a step.
fn each(v: u64, w: &StepWas) -> f64 {
  v as f64 / w.steps.max(1) as f64
}
fn each_words(v: u64, w: &StepWas) -> String {
  if w.steps == 1 {
    group(v)
  } else {
    mean(each(v, w))
  }
}

/// Rows of names and numbers as a list's.
fn row<'s>(name: &'s str, value: impl Into<String>) -> super::KvRow<'s> {
  super::KvRow::Row(name, value.into(), None)
}

// ---- cells as they lie in a node ---------------------------------------------------------------------------

/// How a square of so many a side is drawn in the room it has: the points of each, whether a line parts it
/// from the next, and whether it is a state's icon.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
  px: u32,
  grid: bool,
  icons: bool,
}

impl Fit {
  fn of(pen: &Pen, room: f32, n: usize, cells: bool) -> Fit {
    let n = n.max(1) as f32;
    let whole = (room / n).floor().max(1.0);
    if cells {
      let lined = pen.cell_px(((room - 1.0) / n).floor() - 1.0);
      let plain = pen.cell_px(whole);
      if lined >= 7 && lined * 4 >= plain * 3 {
        return Fit { px: lined, grid: true, icons: true };
      }
      if plain >= 7 {
        return Fit { px: plain, grid: false, icons: true };
      }
    }
    Fit { px: whole as u32, grid: false, icons: false }
  }
  fn pitch(self) -> f32 {
    self.px as f32 + if self.grid { 1.0 } else { 0.0 }
  }
  fn side(self, n: usize) -> f32 {
    n as f32 * self.pitch() + if self.grid { 1.0 } else { 0.0 }
  }
}

/// The colour of a square with so many of its cells alive: from the dark of a few in millions to white, sRGB.
fn live_tone(live: u64, per: u64) -> [u8; 3] {
  if live == 0 {
    return [0, 0, 0];
  }
  let t = (live as f64 / (per as f64 * per as f64)).powf(0.3).min(1.0);
  let mix = |a: f64, b: f64| (a + (b - a) * t).round() as u8;
  [mix(46.0, 226.0), mix(70.0, 240.0), mix(112.0, 250.0)]
}

/// Cells `n × n`, a state each, at `(x, y)`: their icons, or squares of their colours; those that changed
/// since `since` glow and fall back.
fn cells_ink(ink: &mut Brush, cells: &[u8], n: usize, fit: Fit, x: f32, y: f32, lit: &dyn Fn(usize) -> (f32, bool), since: f64) {
  let (p, side) = (fit.pitch(), fit.side(n));
  ink.ground(x, y, side, side);
  let g = if fit.grid { 1.0 } else { 0.0 };
  if fit.grid {
    let c = rgba(GRID);
    for k in 0..=n {
      ink.fill(x + k as f32 * p, y, ink.hair(), side, c, 1.0);
      ink.fill(x, y + k as f32 * p, side, ink.hair(), c, 1.0);
    }
  }
  for (i, &s) in cells.iter().enumerate().filter(|(_, &s)| s != 0) {
    let (l, changed) = lit(i);
    let f = ink.falling(l, changed, since);
    let (cx, cy) = (x + (i % n) as f32 * p + g, y + (i / n) as f32 * p + g);
    if fit.icons {
      ink.icon(fit.px, s, cx, cy, f, 1.0);
    } else {
      let c = ink.palette.get(s as usize).copied().unwrap_or([255; 4]);
      ink.fill(cx, cy, fit.px as f32, fit.px as f32, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0], f);
    }
  }
}

/// A square of the universe at `(x, y)`: each cell, or each of the squares it is made of, a mark; `first` its
/// first cell where it is looked at by its place, `what` what it is where it is not. `before`: the same then.
#[allow(clippy::too_many_arguments, reason = "a square: which, where from, and where it is drawn")]
fn square(pen: &mut Pen, s: &Square, first: Option<(i64, i64)>, what: &str, fit: Fit, x: f32, y: f32, before: Option<&Square>, since: f64) {
  let n = s.side();
  let g = if fit.grid { 1.0 } else { 0.0 };
  let l = Lattice::new(x + g, y + g, fit.pitch(), fit.pitch(), n, n).marked(fit.px as f32, fit.px as f32);
  match s {
    Square::Cells(cells) => {
      let was = match before {
        Some(Square::Cells(b)) if b.len() == cells.len() => Some(b),
        _ => None,
      };
      let name = |c: usize, r: usize| first.map_or_else(|| format!("x {c}, y {r} of {what}"), |f| cell_name(f.0 + c as i64, f.1 + r as i64));
      let read = |c: usize, r: usize| Some(Reading::of(state_words(*cells.get(r * n + c)?), name(c, r)));
      let lit = |i: usize| (0.0, was.is_some_and(|b| b[i] != cells[i]));
      let draw = |ink: &mut Brush| cells_ink(ink, cells, n, fit, x, y, &lit, since);
      match first {
        Some(f) => pen.cells(l, f, 1, &read, draw),
        None => pen.marks(l, &|_, _| None, &read, draw),
      }
    }
    Square::Live(per, live) => {
      let at = |c: usize, r: usize| (c as i64 * *per as i64, r as i64 * *per as i64);
      let read = |c: usize, r: usize| {
        let (dx, dy) = at(c, r);
        let v = *live.get(r * n + c)?;
        Some(match first {
          Some(f) => block_reading(v, (f.0.saturating_add(dx), f.1.saturating_add(dy)), (*per, *per)),
          None => {
            let mut b = block_reading(v, (dx, dy), (*per, *per));
            b.name = format!("{} of {what}", b.name);
            b
          }
        })
      };
      let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        ("a node's squares", per, live).hash(&mut h);
        h.finish()
      };
      let draw = |ink: &mut Brush| {
        ink.ground(x, y, fit.side(n), fit.side(n));
        ink.map(key, n as u32, n as u32, x, y, fit.px as f32, 0.0, |px| {
          for (i, &v) in live.iter().enumerate().filter(|(_, &v)| v > 0) {
            let [r, g, b] = live_tone(v, *per);
            px[i * 4..i * 4 + 4].copy_from_slice(&[r, g, b, map_code(0, false)]);
          }
        });
      };
      match first {
        Some(f) => pen.cells(l, f, *per, &read, draw),
        None => pen.marks(l, &|_, _| None, &read, draw),
      }
    }
  }
}

/// The lines that part a node's four quarters.
fn quarters(pen: &mut Pen, x: f32, y: f32, side: f32) {
  let lit = pen.light.at(0.5);
  pen.plain(Plain::Over, |ink| {
    let (c, m) = (rgba(Ink::hot()), (side / 2.0).floor());
    ink.fill(x + m, y, ink.hair(), side, c, lit);
    ink.fill(x, y + m, side, ink.hair(), c, lit);
  });
}

/// What a picture of a square has a point for: a cell, or so many cells a side.
fn per_words(s: &Square) -> String {
  match s {
    Square::Cells(_) => String::new(),
    Square::Live(per, _) => format!(", a square each {} cells a side, lighter the more of them live", side_words(per.ilog2())),
  }
}

// ---- vismemo.node: a node and its entry ----------------------------------------------------------------------

/// What a step had for a window: its colour and its words.
fn had(a: Option<Answer>) -> (Color32, &'static str) {
  match a {
    Some(Answer::Found) => (Ink::holo2(), "found in the memo"),
    Some(Answer::Again) => (Ink::holo2(), "found: the step had asked for it before"),
    Some(Answer::Made) => (Ink::hot(), "made of its parts"),
    Some(Answer::Computed) => (Ink::hot(), "computed at the floor"),
    None => (faint(), "not asked for"),
  }
}
fn answer(s: Option<&NodeStep>) -> (Color32, &'static str) {
  s.map_or((faint(), "no step recorded yet"), |s| had(s.answer))
}
/// Why a step did not ask for it.
fn unasked(s: &NodeStep) -> Option<String> {
  match (s.answer, s.within) {
    (None, Some(l)) => Some(format!("not asked for: a window of {} cells over it was found", side_words(l))),
    _ => None,
  }
}

fn node_no(id: u32) -> String {
  if id == NONE {
    "none".into()
  } else {
    format!("node {}", group(id))
  }
}

/// The step an entry is of, in words.
fn node_step(s: &NodeStep) -> String {
  if s.rehearsed {
    format!("the step of {} it would take from generation {}", gens_words(s.gens), group(s.generation))
  } else {
    format!("the step of {} from generation {}", gens_words(s.gens), group(s.generation))
  }
}

/// How many times.
fn times_words(n: u64) -> String {
  match n {
    0 => "never".into(),
    1 => "once".into(),
    n => format!("{} times", group(n)),
  }
}

/// The node's own reading: what it is, where it lies, how many of its cells live.
fn node_reading(d: &NodeData) -> Reading {
  let side = side_words(d.level);
  let at = match d.at {
    Some((x, y)) => format!("{side} × {side} cells from x {x}, y {y}"),
    None => format!("{side} × {side} cells, picked by its ID"),
  };
  Reading::of(node_no(d.id), at).against(if d.empty { "nothing lives in it".to_string() } else { format!("{} live cells", group(d.population)) })
}

/// The node's name and what the step had for it, a label: its width.
fn node_title(pen: &mut Pen, d: &NodeData, x: f32, y: f32, w: f32) {
  let long = match d.at {
    Some((x, y)) => format!(" from x {x}, y {y}"),
    None => " picked by its ID".to_string(),
  };
  let state = if d.key.is_none() {
    "a base tile"
  } else if d.empty {
    "empty"
  } else {
    answer(d.step.as_ref()).1
  };
  let whole = d.step.as_ref().filter(|_| d.key.is_some() && !d.empty).and_then(unasked).unwrap_or_else(|| state.to_string());
  let short = state.split(':').next().unwrap_or(state);
  let (no, side) = (node_no(d.id), side_words(d.level));
  let texts = [format!("{no} of {side} cells{long}: {whole}"), format!("{no} of {side} cells{long}: {short}"), format!("{no}: {whole}"), format!("{no}: {short}"), no];
  let fits = |pen: &Pen, t: &str| pen.line_width(FaceId::VisLabel, FaceId::VisLabelNum, t) <= w;
  let t = texts.iter().find(|t| fits(pen, t)).unwrap_or(&texts[4]);
  let tw = pen.line_width(FaceId::VisLabel, FaceId::VisLabelNum, t);
  pen.mark(Rect::from_min_size(pos2(x, y), vec2(tw, super::DT_LINE)), of(Thing::Node(d.level, d.id), || node_reading(d)), |ink| {
    ink.line(FaceId::VisLabel, FaceId::VisLabelNum, t, x, y, super::DT_LINE, rgba(Ink::ink()), 1.0);
  });
}

/// The steps of a node's log, and the one shown where the run has not taken it.
fn entries(d: &NodeData, got: &Got) -> Vec<NodeWas> {
  let mut v = got.derived.as_ref().and_then(|l| l.downcast_ref::<NodeLog>()).map(|l| l.steps.clone()).unwrap_or_default();
  if let Some(step) = d.step.filter(|s| s.rehearsed) {
    v.push(NodeWas { step, level: d.level, id: d.id, key: d.key, result: d.result });
  }
  v
}

/// The node's entry in each of the last steps: a bar a step, `bw` wide, in the colour of what the step had for
/// it; the newest lit where it was asked for.
fn band(pen: &mut Pen, v: &[NodeWas], x: f32, y: f32, w: f32, h: f32, bw: f32) {
  let n = (w / bw).floor().max(1.0) as usize;
  let v = &v[v.len().saturating_sub(n)..];
  let l = Lattice::new(x, y, bw, h, v.len(), 1).marked(bw - 1.0, h);
  pen.plain(Plain::Ground, |ink| {
    let mut c = rgba(Ink::chrome());
    c[3] *= 0.12;
    for k in v.len()..n {
      ink.fill(x + k as f32 * bw, y + 3.0, bw - 1.0, h - 6.0, c, 1.0);
    }
  });
  let read = |i: usize, _: usize| {
    let e = v.get(i)?;
    let words = unasked(&e.step).unwrap_or_else(|| answer(Some(&e.step)).1.to_string());
    let times = if e.step.times > 1 { format!("{words}, asked for {} times", group(e.step.times)) } else { words };
    Some(Reading::of(times, node_step(&e.step)).against(match e.result {
      Some(r) => format!("{}, its result {}", node_no(e.id), node_no(r)),
      None => node_no(e.id),
    }))
  };
  let of_last = v.len().wrapping_sub(1);
  pen.marks(l, &|i, _| v.get(i).map(|e| Thing::Node(e.level, e.id)), &read, |ink| {
    for (i, e) in v.iter().enumerate() {
      let (c, _) = answer(Some(&e.step));
      let (bx, last) = (x + i as f32 * bw, i == of_last);
      if e.step.rehearsed {
        ink.frame(bx, y, bw - 1.0, h, rgba(c), 1.0);
        continue;
      }
      let (top, high) = if last { (y, h) } else { (y + 3.0, h - 6.0) };
      let lit = if last && e.step.answer.is_some() { ink.light.peak } else { 1.0 };
      ink.fill(bx, top, bw - 1.0, high, rgba(c), lit);
    }
  });
  if v.last().is_some_and(|e| e.step.answer.is_some() && !e.step.rehearsed) {
    pen.plain(Plain::Over, |ink| ink.spark(x + of_last as f32 * bw + ((bw - 1.0) / 2.0).floor(), y + (h / 2.0).floor()));
  }
}

/// What the band is of, as long as `w` has the room for.
fn band_words(pen: &Pen, v: &[NodeWas], w: f32) -> String {
  let texts = match (v.first(), v.len()) {
    (Some(e), n) if n > 1 || !e.step.rehearsed => {
      let g = group(e.step.generation);
      vec![format!("its entry in each step recorded, from generation {g}"), format!("in each step recorded, from generation {g}"), format!("from generation {g}")]
    }
    (Some(_), _) => vec!["in the step it would take: none was taken yet".to_string()],
    _ => vec!["a step is recorded a few times a second as the universe runs".to_string(), "no step was recorded yet".to_string()],
  };
  let fits = texts.iter().find(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= w);
  fits.or(texts.last()).cloned().unwrap_or_default()
}

/// IDs in rows of `cols` at `(x, y)`, each the node it names (one of `level`) in its colour, cut to its last
/// figures where they do not fit `room` across: how large it came to.
#[allow(clippy::too_many_arguments, reason = "a small table of IDs")]
fn ids(pen: &mut Pen, v: &[u32], cols: usize, level: u32, (x, y, room): (f32, f32, f32), gap: f32, colour: &dyn Fn(usize) -> Color32, name: &dyn Fn(usize) -> String) -> Vec2 {
  const LINE: f32 = 16.0;
  let whole = |id: u32| if id == NONE { "–".to_string() } else { group(id) };
  let cell = (room + gap) / cols as f32 - gap;
  // (all of them cut alike)
  let keep = (1..=12).rev().find(|&k| v.iter().all(|&i| pen.width(FaceId::VisMono, &super::tail(&whole(i), k), 0.0) <= cell)).unwrap_or(1);
  let words = |id: u32| super::tail(&whole(id), keep);
  let w = v.iter().map(|&i| pen.width(FaceId::VisMono, &words(i), 0.0)).fold(0.0f32, f32::max).ceil();
  for (i, &id) in v.iter().enumerate() {
    let (cx, cy) = (x + (i % cols) as f32 * (w + gap), y + (i / cols) as f32 * LINE);
    let r = Rect::from_min_size(pos2(cx, cy), vec2(w, 14.0));
    let thing = (id != NONE).then_some(Thing::Node(level, id));
    let c = if id == NONE { Ink::ink3() } else { colour(i) };
    pen.mark(r, of(thing, || Reading::of(node_no(id), name(i)).against(format!("{0} × {0} cells", side_words(level)))), |ink| {
      ink.num(FaceId::VisMono, &words(id), cx, cy, 14.0, rgba(c), 1.0);
    });
    if thing.is_some_and(|t| pen.picks.has(t)) {
      pen.picked_frame(r);
    }
  }
  vec2(cols.min(v.len()) as f32 * (w + gap) - gap, v.len().div_ceil(cols) as f32 * LINE - 2.0)
}

const QUARTER: [&str; 4] = ["north-west", "north-east", "south-west", "south-east"];

/// The entry: its key, and what it gives. `room`: how high it may be. Its width.
#[allow(clippy::too_many_arguments, reason = "the entry, and where it is drawn")]
fn entry_column(pen: &mut Pen, d: &NodeData, before: Option<&NodeData>, own: Fit, x: f32, y: f32, room: Vec2, long: bool, since: f64) -> f32 {
  let mut cy = y;
  let mut w = 0.0f32;
  let put = |pen: &mut Pen, t: &str, cy: &mut f32, w: &mut f32| {
    pen.tag(t, x, *cy, Ink::ink3());
    *w = w.max(pen.tag_width(t));
    *cy += CAP_LINE + 4.0;
  };
  let Some(key) = d.key else {
    let t = "a base tile: its cells are its content, and the memo keeps no entry for it";
    return pen.note(t, x, y, room.x.max(80.0)).min(0.0) + room.x;
  };
  put(pen, if long { "its quarters' IDs: the entry's key" } else { "its four quarters" }, &mut cy, &mut w);
  let s = ids(pen, &key, 2, d.level - 1, (x, cy, room.x), 12.0, &|_| Ink::holo2(), &|i| format!("its {} quarter, a fourth of the entry's key", QUARTER[i]));
  w = w.max(s.x);
  cy += s.y + 10.0;
  put(pen, &if long { format!("{} give its middle", gens_words(d.gens)) } else { format!("{} give", gens_words(d.gens)) }, &mut cy, &mut w);
  let Some(r) = d.result else {
    let t = "nothing yet: no step has asked for it";
    let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, t, room.x.max(80.0));
    for l in &lines {
      pen.cap(l, x, cy, Ink::ink3());
      w = w.max(pen.line_width(FaceId::VisCap, FaceId::VisCapNum, l));
      cy += CAP_LINE;
    }
    return w;
  };
  let s = ids(pen, &[r], 1, d.level - 1, (x, cy, room.x), 0.0, &|_| Ink::holo2(), &|_| format!("the entry's result: its middle {} on", gens_words(d.gens)));
  w = w.max(s.x);
  cy += s.y + 5.0;
  let n = d.after.side();
  let fit = Fit::of(pen, room.x.min(y + room.y - cy - CAP_LINE - 4.0), n, matches!(d.after, Square::Cells(_)));
  // (at the node's own scale, of which it is half a side, or smaller)
  let fit = if fit.px > own.px { own } else { fit };
  let was = before.filter(|b| (b.at, b.level) == (d.at, d.level)).map(|b| &b.after);
  // (its middle's own cells, but some generations on: named by their place in the result)
  square(pen, &d.after, None, "the result", fit, x, cy, was, since);
  w = w.max(fit.side(n));
  cy += fit.side(n) + 4.0;
  let half = side_words(d.level - 1);
  let texts = [d.asked.map(|g| format!("its middle, {half} × {half}, at generation {}", group(g.saturating_add(d.gens)))), Some(format!("its middle, {half} × {half}"))];
  let fits = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= room.x;
  let t = texts.iter().flatten().find(|t| fits(pen, t)).or(texts[1].as_ref()).cloned().unwrap_or_default();
  pen.cap(&t, x, cy, Ink::ink2());
  w.max(pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t))
}

/// The colours of a node's entry.
fn node_keys() -> [(Color32, &'static str, Swatch); 3] {
  [(Ink::holo2(), "found in the memo", Swatch::Square), (Ink::hot(), "made or computed in that step", Swatch::Square), (faint(), "not asked for", Swatch::Square)]
}

/// How the square itself is drawn in `room`.
fn node_fit(pen: &Pen, d: &NodeData, room: f32) -> Fit {
  Fit::of(pen, room, d.now.side(), matches!(d.now, Square::Cells(_)))
}
/// The square itself with the lines that part its quarters: its side.
fn node_picture(pen: &mut Pen, d: &NodeData, before: Option<&NodeData>, x: f32, y: f32, fit: Fit, since: f64) -> f32 {
  let n = d.now.side();
  let was = before.filter(|b| (b.at, b.level) == (d.at, d.level)).map(|b| &b.now);
  square(pen, &d.now, d.at, "the node", fit, x, y, was, since);
  if d.key.is_some() {
    quarters(pen, x, y, fit.side(n));
  }
  fit.side(n)
}

/// `vismemo.node`: one node of the quadtree, its quarters, the node they give, and what each step had for it.
pub fn entry(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<NodeData>() else { return };
  if let Some(why) = &d.why {
    return reason(pen, b, why);
  }
  let before = got.before.as_ref().and_then(|p| p.downcast_ref::<NodeData>());
  let since = pen.now - got.at;
  let was = entries(d, got);
  let history = pen.on(&vis_set::N_BEFORE);
  let (x, y) = (b.min.x, b.min.y);
  if step == 0 {
    let hist = if history { 10.0 + CAP_LINE + 6.0 } else { 0.0 };
    let top = y + ((b.height() - super::DT_LINE - hist) / 2.0).floor().max(0.0);
    node_title(pen, d, x, top, b.width());
    if history {
      band(pen, &was, x, top + super::DT_LINE + 3.0, b.width(), 10.0, 6.0);
      let t = band_words(pen, &was, b.width());
      pen.cap(&t, x, top + super::DT_LINE + 16.0, Ink::ink2());
    }
    return;
  }
  let side = side_words(d.level);
  let then = d.asked.map_or(String::new(), |g| format!(" at generation {}", group(g)));
  let caption = format!("the node: {side} × {side} cells{then}{}{}", per_words(&d.now), if d.key.is_some() && step > 1 { ", the lines part its four quarters" } else { "" });
  if step < 3 {
    node_title(pen, d, x, y, b.width());
    let top = y + super::DT_LINE + 6.0;
    let bh = if step == 1 { 12.0 } else { 14.0 };
    let keys = node_keys();
    // (the keys are the history's colours: put away with it)
    let foot = if history { 9.0 + bh + 5.0 + CAP_LINE + 4.0 + pen.keys_rows(&keys, b.width()) as f32 * (CAP_LINE + 4.0) } else { 0.0 };
    // the right of the square: the entry, and from the third step on the tiles around it
    let around = step == 2 && pen.on(&vis_set::N_AROUND) && !d.around.is_empty();
    let beside = if step == 1 { 150.0 } else { 190.0 } + if around { 250.0 } else { 0.0 };
    let gap = if step == 1 { 16.0 } else { 22.0 };
    // (its caption no wider than it, on as many lines as that takes, and it as large as they leave)
    let mut lines = Vec::new();
    let (mut fit, mut wide) = (Fit { px: 1, grid: false, icons: false }, 0.0);
    for most in 1..=4 {
      fit = node_fit(pen, d, (b.max.y - foot - top - most as f32 * CAP_LINE - 4.0).min(b.width() - beside));
      wide = fit.side(d.now.side()).max(130.0);
      lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &caption, wide);
      if lines.len() <= most {
        break;
      }
    }
    let s = node_picture(pen, d, before, x, top, fit, since);
    for (k, l) in lines.iter().enumerate() {
      pen.cap(l, x, top + s + 4.0 + k as f32 * CAP_LINE, Ink::ink2());
    }
    let cx = x + wide + gap;
    let cw = entry_column(pen, d, before, fit, cx, top, vec2(if step == 1 { b.max.x - cx } else { 190.0 }, b.max.y - foot - top), step == 2, since);
    if around {
      let ax = cx + cw + gap;
      around_ids(pen, d, ax, top, b.max.x - ax);
    }
    let mut fy = b.max.y - foot + 9.0;
    if history {
      band(pen, &was, x, fy, b.width(), bh, if step == 1 { 6.0 } else { 8.0 });
      fy += bh + 5.0;
      let t = band_words(pen, &was, b.width());
      pen.cap(&t, x, fy, Ink::ink2());
      fy += CAP_LINE + 4.0;
      pen.keys_in(&keys, x, fy, b.width());
    }
    return;
  }
  let parts = pen.wide(b, 300.0, 440.0, 36.0);
  pen.part(Part::Left);
  let asked = |a: &dyn Fn(&NodeWas) -> bool| was.iter().filter(|e| a(e)).count() as u64;
  let mut rows =
    vec![super::KvRow::Head("The node"), row("ID", if d.id == NONE { "none".into() } else { group(d.id) }), row("level", d.level.to_string()), row("cells a side", side.clone())];
  match d.at {
    Some((ax, ay)) => rows.extend([row("its first cell", format!("{ax}, {ay}"))]),
    None => rows.push(row("looked at", "by its ID")),
  }
  rows.extend([row("live cells", group(d.population)), row("its result", d.result.map_or("none yet".into(), group)), row("the result is", format!("{} on", gens_words(d.gens)))]);
  if let Some(n) = d.places.n {
    rows.push(row("in view", if n == 0 { "nowhere".into() } else { times_words(n) }));
  }
  rows.push(super::KvRow::Head("The step"));
  if let Some(s) = &d.step {
    let from = if s.rehearsed { "would begin at" } else { "began at" };
    let had = answer(Some(s)).1;
    rows.extend([
      row(from, group(s.generation)),
      row("generations", gens(s.gens)),
      row("it had the node", had.split(':').next().unwrap_or(had)),
      row("asked for", times_words(s.times as u64)),
    ]);
    if let Some(l) = s.within {
      rows.push(row("found over it", format!("a window of {}", side_words(l))));
    }
  } else {
    rows.push(row("recorded", "none yet"));
  }
  if history {
    rows.extend([
      super::KvRow::Head("The steps kept"),
      row("steps", group(was.len() as u64)),
      row("asked for it in", group(asked(&|e| e.step.answer.is_some()))),
      row("found", group(asked(&|e| matches!(e.step.answer, Some(Answer::Found | Answer::Again))))),
      row("made or computed", group(asked(&|e| matches!(e.step.answer, Some(Answer::Made | Answer::Computed))))),
    ]);
  }
  pen.kv_list(&rows, parts.left.min.x, parts.left.min.y, parts.left.width());

  pen.part(Part::Middle);
  let m = parts.mid;
  let hist = if history { 12.0 + super::H + 8.0 + 22.0 + 8.0 } else { 0.0 };
  let foot = if history { hist + CAP_LINE + 4.0 } else { 0.0 };
  let around = pen.on(&vis_set::N_AROUND) && !d.around.is_empty();
  let col = 230.0;
  let room = (m.width() - 36.0 - col).min(m.height() - 28.0 - 24.0 - foot);
  let fit = node_fit(pen, d, room);
  let s0 = fit.side(d.now.side());
  let x0 = m.min.x + ((m.width() - s0 - 36.0 - col) / 2.0).max(0.0).floor();
  node_title(pen, d, x0, m.min.y, m.max.x - x0);
  let top = m.min.y + 28.0;
  let s = node_picture(pen, d, before, x0, top, fit, since);
  let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &caption, s.max(200.0));
  for (k, l) in lines.iter().enumerate() {
    pen.cap(l, x0, top + s + 6.0 + k as f32 * CAP_LINE, Ink::ink2());
  }
  let cx = x0 + s + 36.0;
  let tiles = if around { 12.0 + 16.0 + 4.0 * 16.0 + 18.0 } else { 0.0 };
  entry_column(pen, d, before, fit, cx, top, vec2(col, s.max(240.0) - tiles), true, since);
  if around {
    around_ids(pen, d, cx, (top + s.max(240.0) - tiles + 12.0).max(top + 200.0), m.max.x - cx);
  }
  if history {
    let mut fy = m.max.y - foot + 12.0;
    fy += pen.h("What each step recorded had for it", m.min.x, fy, m.width()) + 8.0;
    band(pen, &was, m.min.x, fy, m.width(), 22.0, 12.0);
    fy += 22.0 + 8.0;
    let kw = pen.keys(&node_keys(), m.min.x, fy);
    let t = band_words(pen, &was, (m.width() - kw - 16.0).max(0.0));
    let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
    if kw + 16.0 + w <= m.width() {
      pen.cap(&t, m.max.x - w, fy, Ink::ink2());
    }
  }

  pen.part(Part::Right);
  let r = parts.right;
  let mut ry = r.min.y;
  let h = pen.terms(&[NODE, ID, MEMO, KEY, STEP], r.min.x, ry, r.width());
  if h > 0.0 {
    ry += h + 18.0;
  }
  let read = pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, NODE_READ, r.width()).len() as f32 * super::BODY_LINE;
  let read_h = if pen.on(&vis_set::TERMS) { 18.0 + super::H + 8.0 + read + super::BODY_LINE } else { 0.0 };
  if history {
    ry += pen.h("The last steps", r.min.x, ry, r.width()) + 8.0;
    let fit = super::table_rows(ry, r.max.y, read_h);
    let last: Vec<&NodeWas> = was.iter().rev().take(fit).collect();
    let cells: Vec<Vec<Td>> = last
      .iter()
      .map(|e| {
        let key = e.key.map_or("a base tile".into(), |k| k.map(|i| if i == NONE { "–".into() } else { i.to_string() }).join(" "));
        let (c, t) = answer(Some(&e.step));
        let t = t.split(' ').next().unwrap_or(t);
        vec![
          Td::place(group(e.step.generation)),
          Td { place: true, ..Td::mono(key) },
          Td { place: true, ..Td::mono(e.result.map_or("–".into(), |r| r.to_string())) },
          if e.step.answer.is_none() { Td::dim("no") } else { Td { color: c, ..Td::new(t) } },
        ]
      })
      .collect();
    ry += pen.table(&["from generation", "its key", "result", ""], &cells, &[0], (r.min.x, ry, r.width()), &|k| last.get(k).map(|e| Thing::Node(e.level, e.id)), &|k| {
      let e = last[k];
      Reading::of(answer(Some(&e.step)).1, node_step(&e.step)).against(format!("{}, its result {}", node_no(e.id), e.result.map_or("none".into(), node_no)))
    });
    ry += 18.0;
  }
  pen.read_from(NODE_READ, r.min.x, ry, r.width());
}

/// The tiles of half the node's side round it, its own quarters in the warm colour.
fn around_ids(pen: &mut Pen, d: &NodeData, x: f32, y: f32, room: f32) {
  let half = side_words(d.level - 1);
  pen.tag(&format!("the tiles of {half} cells round it"), x, y, Ink::ink3());
  let own = |i: usize| matches!(i, 5 | 6 | 9 | 10);
  let name = |i: usize| if own(i) { format!("its {} quarter", QUARTER[(i / 4 - 1) * 2 + i % 4 - 1]) } else { "a tile beside the node".to_string() };
  let s = ids(pen, &d.around, 4, d.level - 1, (x, y + CAP_LINE + 4.0, room), 10.0, &|i| if own(i) { Ink::hot() } else { Ink::holo2() }, &name);
  pen.cap("warm: the node's own four", x, y + CAP_LINE + 4.0 + s.y + 6.0, Ink::ink3());
}

// ---- vismemo.table: a level's table, slot by slot -------------------------------------------------------------

/// A slot by how far its node lies from home: nothing, home, one slot, two, three or more (memo.js `TONE`).
fn tones() -> [Color32; 5] {
  [Color32::BLACK, Color32::from_rgb(56, 76, 124), Color32::from_rgb(108, 141, 224), Ink::holo2(), Ink::hot()]
}
const OFF: [&str; 4] = ["in its home slot", "one slot from home", "two slots from home", "three or more from home"];

fn table_keys(fresh: bool) -> Vec<(Color32, &'static str, Swatch)> {
  let t = tones();
  let mut v: Vec<_> = (0..4).map(|k| (t[k + 1], ["a node in its home slot", "one slot from home", "two", "three or more"][k], Swatch::Square)).collect();
  if fresh {
    v.push((Color32::WHITE, "entered in the last step", Swatch::Square));
  }
  v
}

/// The part of a table that is drawn: so many points a row, the points a point of the drawing takes a side,
/// and how many points are shown, from the table's first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
  cols: usize,
  px: f32,
  shown: usize,
}

impl Sheet {
  /// The whole table as large as `room` lets it be, in whole points, of the shape nearest the room's with a
  /// multiple of 32 slots a row; where a point a slot does not fit, its first rows.
  fn of(points: usize, room: Vec2) -> Sheet {
    let mut best: Option<(Sheet, f32)> = None;
    for cols in (1..=32).map(|k| 32 * k) {
      let rows = points.div_ceil(cols).max(1);
      let px = (room.x / cols as f32).min(room.y / rows as f32).floor();
      let off = ((cols as f32 / rows as f32) / (room.x / room.y.max(1.0))).ln().abs();
      if px >= 1.0 && best.is_none_or(|(b, o)| px > b.px || px == b.px && off < o) {
        best = Some((Sheet { cols, px, shown: points }, off));
      }
    }
    best.map_or_else(
      || {
        let cols = (room.x as usize / 32).clamp(1, 32) * 32;
        let rows = (room.y as usize / 8).max(1) * 8;
        Sheet { cols, px: 1.0, shown: points.min(cols * rows) }
      },
      |b| b.0,
    )
  }
  fn rows(self) -> usize {
    self.shown.div_ceil(self.cols)
  }
  fn size(self) -> Vec2 {
    vec2(self.cols as f32 * self.px, self.rows() as f32 * self.px)
  }
}

/// A point of a table's picture: a slot with its node, or several slots.
fn slot_reading(d: &TableData, i: usize) -> Reading {
  let p = d.points[i];
  let fresh = if p & FRESH != 0 { ", entered in the last step" } else { "" };
  let first = i as u64 * d.per as u64;
  if d.per == 1 {
    let at = format!("slot {} of the table of the nodes of {} cells", group(first), side_words(d.level));
    return match (d.node_in(i), off_home(p)) {
      (Some(id), Some(off)) => Reading::of(node_no(id), at).against(format!("{}{fresh}", OFF[off as usize])),
      // (of the paper's, which nodes they are is not known)
      (None, Some(off)) => Reading::of("a node", at).against(OFF[off as usize]),
      _ => Reading::of("empty", at),
    };
  }
  let at = format!("slots {} to {} of the table of the nodes of {} cells", group(first), group(first + d.per as u64 - 1), side_words(d.level));
  match off_home(p) {
    Some(off) => Reading::of(format!("{:.0} % taken", 100.0 * load_of(p)), at).against(format!("the farthest of their nodes {}{fresh}", OFF[off as usize])),
    None => Reading::of("empty", at),
  }
}

/// The table's slots at `(x, y)`: a point each, a node by how far it lies from home, one entered in the last
/// step white, its own slot at the peak. A slot is the node in it, framed where that is picked.
fn slots(pen: &mut Pen, d: &TableData, s: Sheet, x: f32, y: f32) {
  let marked = pen.on(&vis_set::M_FRESH);
  let rows = s.rows();
  let key = {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ("a table", d.generation, d.level, d.slots, d.nodes, d.fresh, d.step, s.cols, s.shown, marked, std::sync::Arc::as_ptr(&d.points) as usize).hash(&mut h);
    h.finish()
  };
  let l = Lattice::new(x, y, s.px, s.px, s.cols, rows);
  let i_of = |c: usize, r: usize| Some(r * s.cols + c).filter(|&i| i < s.shown);
  let node = |c: usize, r: usize| i_of(c, r).and_then(|i| d.node_in(i)).map(|id| Thing::Node(d.level, id));
  pen.marks(l, &node, &|c, r| i_of(c, r).map(|i| slot_reading(d, i)), |ink| {
    let size = s.size();
    ink.ground(x, y, size.x, size.y);
    ink.map(key, s.cols as u32, rows as u32, x, y, s.px, 0.0, |px| {
      let t = tones();
      let points = &d.points[..s.shown];
      let mut put = |i: usize, c: [u8; 3], lit: u8| {
        if let Some(p) = px.get_mut(i * 4..i * 4 + 4) {
          p.copy_from_slice(&[c[0], c[1], c[2], map_code(lit, false)]);
        }
      };
      for (i, &p) in points.iter().enumerate() {
        if let Some(off) = off_home(p) {
          let c = t[off as usize + 1];
          let f = if d.per > 1 { 0.35 + 0.65 * load_of(p) } else { 1.0 };
          put(i, [c.r(), c.g(), c.b()].map(|v| (v as f32 * f) as u8), 0);
        }
      }
      if !marked {
        return;
      }
      // (where they are few, three points wide, to be found)
      let fresh: Vec<usize> = points.iter().enumerate().filter(|(_, &p)| p & FRESH != 0).map(|(i, _)| i).collect();
      if s.px < 3.0 && fresh.len() * 50 <= s.shown {
        for &i in &fresh {
          let (c, r) = ((i % s.cols) as i64, (i / s.cols) as i64);
          for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
            let (cx, cy) = (c + dx, r + dy);
            if (0..s.cols as i64).contains(&cx) && (0..rows as i64).contains(&cy) {
              put(cy as usize * s.cols + cx as usize, [255; 3], 0);
            }
          }
        }
      }
      for &i in &fresh {
        put(i, [255; 3], 2);
      }
    });
  });
  if let Some((_, id)) = pen.picks.node.filter(|n| n.0 == d.level) {
    if let Some(i) = d.ids[..s.shown.min(d.ids.len())].iter().position(|&v| v == id.wrapping_add(1)) {
      let r = l.rect(i % s.cols, i / s.cols);
      pen.picked_frame(if s.px < 5.0 { r.expand(3.0) } else { r });
    }
  }
}

/// What part of the table is drawn, in words.
fn sheet_words(d: &TableData, s: Sheet, long: bool) -> String {
  let each = if d.per == 1 { "a slot".to_string() } else { format!("{} slots", group(d.per)) };
  let point = if s.px > 1.0 { format!("a square {each}") } else { format!("a point {each}") };
  let of = format!("the table of the nodes of {} cells", side_words(d.level));
  let shown = s.shown as u64 * d.per as u64;
  let part = if shown >= d.slots { format!("{of}: every one of its {} slots", group(d.slots)) } else { format!("{of}: its first {} slots of {}", group(shown), group(d.slots)) };
  // (its numbers parted by more than a comma: they have their own)
  if long {
    format!("{part} · {} a row · {point}", group(s.cols as u64 * d.per as u64))
  } else {
    format!("{part} · {point}")
  }
}

fn table_load(d: &TableData) -> String {
  percent(d.nodes, d.slots)
}

/// The nodes by their distance from home as bars of their count's logarithm.
fn far_bars(pen: &mut Pen, d: &TableData, x: f32, y: f32, h: f32, bw: f32) {
  let n = (d.farthest() + 1).clamp(4, 8).min(d.far.len());
  let of = &d.far[..n.min(d.far.len())];
  let top = of.iter().copied().max().unwrap_or(1).max(10) as f64;
  let high = |v: u64| if v == 0 { 0.0 } else { ((1.0 + v as f64).log10() / (1.0 + top).log10()) as f32 * h };
  let l = Lattice::new(x, y, bw, h, of.len(), 1);
  let bar = |i: usize, _: usize| Rect::from_min_max(pos2(x + i as f32 * bw, y + h - high(of[i]).max(1.0)), pos2(x + (i + 1) as f32 * bw - 2.0, y + h));
  let t = tones();
  pen.marks_framed(l, &bar, &|_, _| None, &|i, _| Some(far_reading(d, i)), |ink| {
    for (i, &v) in of.iter().enumerate() {
      let r = bar(i, 0);
      ink.fill(r.min.x, r.min.y, r.width(), r.height(), rgba(if v == 0 { faint() } else { t[i.min(3) + 1] }), 1.0);
    }
  });
  for i in 0..of.len() {
    plot::text(pen, &i.to_string(), x + i as f32 * bw + (bw - 2.0) / 2.0, y + h + 11.0, Anchor::Middle, Ink::ink2());
  }
}

fn far_reading(d: &TableData, i: usize) -> Reading {
  let v = d.far.get(i).copied().unwrap_or(0);
  let from = match i {
    0 => "in their home slot".to_string(),
    1 => "one slot from home".to_string(),
    k if k + 1 == d.far.len() => format!("{k} slots from home and more"),
    k => format!("{k} slots from home"),
  };
  Reading::of(format!("{} nodes", group(v)), from).against(format!("{} of the table's {}", percent(v, d.nodes), group(d.nodes)))
}

/// The rows of numbers of a table, `n` of them.
fn table_rows(d: &TableData) -> Vec<super::KvRow<'static>> {
  let mut v = vec![row("slots taken", table_load(d)), row("nodes", group(d.nodes)), row("slots", group(d.slots))];
  if let Some((_, _, rehearsed)) = d.step {
    v.push(row(if rehearsed { "that the next step enters" } else { "entered in the last step" }, group(d.fresh)));
  }
  v.extend([row("slots read a lookup", format!("{:.3}", d.probes())), row("bytes", super::forms::bytes(d.bytes))]);
  v
}

/// Keys in a column, a line each.
fn keys_down(pen: &mut Pen, items: &[(Color32, &str, Swatch)], x: f32, top: f32) -> f32 {
  let rows = if pen.on(&vis_set::KEYS) { items.len() } else { 0 };
  for (k, i) in items.iter().enumerate().take(rows) {
    pen.keys(std::slice::from_ref(i), x, top + k as f32 * 17.0);
  }
  rows as f32 * 17.0
}

/// The table along the run, as far down as `bottom`: a bar a reading of it, the nodes entered in the step before
/// it. Nothing where there is no height for it.
fn table_run(pen: &mut Pen, got: &Got, x: f32, y: f32, w: f32, bottom: f32) {
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<TableLog>());
  let h = (bottom - y - super::H - 8.0 - 4.0 - CAP_LINE).min(120.0);
  let Some(log) = log.filter(|l| h >= 40.0 && l.reads.len() > 1 && pen.on(&vis_set::M_RUN)) else { return };
  let top = y + pen.h("The table along the run", x, y, w) + 8.0;
  let fit = (w / 5.0).floor() as usize;
  let last = &log.reads[log.reads.len().saturating_sub(fit)..];
  let vals: Vec<f64> = last.iter().map(|r| r.entered as f64).collect();
  let max = vals.iter().copied().fold(1.0, f64::max);
  pen.meter(&vals, max, x, top, fit as f32 * 5.0, h, 5.0, 1.0, true, &|i| {
    let r = &last[i];
    Reading::of(format!("{} nodes entered", group(r.entered)), format!("by the step before generation {}", group(r.generation))).against(format!(
      "{} nodes in {} slots then, {} taken",
      group(r.nodes),
      group(r.slots),
      percent(r.nodes, r.slots)
    ))
  });
  let t = [
    format!("the nodes each step read entered, from generation {}; the most {}", group(last[0].generation), group(max as u64)),
    format!("the nodes entered; the most {}", group(max as u64)),
  ];
  let fits = t.iter().find(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= w).unwrap_or(&t[1]);
  pen.cap(fits, x, top + h + 4.0, Ink::ink2());
}

/// `vismemo.table`: a level's memo table, a point a slot.
pub fn table(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<TableData>() else { return };
  if let Some(why) = &d.why {
    return reason(pen, b, why);
  }
  let (x, y) = (b.min.x, b.min.y);
  let read_load = || {
    Reading::of(table_load(d), format!("of the slots of the table of the nodes of {} cells are taken", side_words(d.level))).against(format!(
      "{} of {}",
      group(d.nodes),
      group(d.slots)
    ))
  };
  if step == 0 {
    let load = table_load(d);
    let words = |n: &dyn Fn(u64) -> String| format!("of the slots for nodes of {} cells\n{} of {}", side_words(d.level), n(d.nodes), n(d.slots));
    let full = words(&|n| group(n));
    let ww = b.width() - pen.width(FaceId::VisRead, &load, 0.0) - 10.0;
    let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &full, ww).len();
    pen.read_in(&load, &if lines <= 3 { full } else { words(&brief) }, b);
    share_bar(pen, d.nodes as f64 / d.slots.max(1) as f64, x, y + 40.0, b.width(), read_load);
    return;
  }
  let keys = table_keys(pen.on(&vis_set::M_FRESH) && d.step.is_some());
  if step < 3 {
    let side = if step == 1 { 128.0 } else { 200.0 };
    let gap = if step == 1 { 12.0 } else { 18.0 };
    // (the picture from the caption's first line down: as wide as what is beside it leaves)
    let room = vec2(b.width() - side - gap, b.height() - 2.0 * CAP_LINE - 8.0);
    let s = Sheet::of(d.points.len(), room);
    let words = sheet_words(d, s, false);
    let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &words, b.width());
    for (k, l) in lines.iter().take(2).enumerate() {
      pen.cap(l, x, y + k as f32 * CAP_LINE, Ink::ink2());
    }
    let top = y + lines.len().min(2) as f32 * CAP_LINE + 8.0;
    slots(pen, d, s, x, top);
    let (cx, cw) = (x + s.size().x + gap, b.max.x - x - s.size().x - gap);
    let cw = cw.min(side + 60.0);
    let mut rows = table_rows(d);
    if step == 1 {
      rows.retain(|r| matches!(r, super::KvRow::Row(n, _, _) if ["slots taken", "entered in the last step", "that the next step enters", "slots read a lookup"].contains(n)));
    }
    let mut cy = top + pen.kv_list(&rows, cx, top, cw) + 12.0;
    if step == 2 && pen.on(&vis_set::M_FAR) {
      pen.tag("nodes by their distance from home", cx, cy, Ink::ink3());
      cy += CAP_LINE + 6.0;
      far_bars(pen, d, cx, cy, 62.0, 22.0);
      cy += 62.0 + 14.0;
      pen.cap("in slots; the bars logarithmic", cx, cy, Ink::ink2());
      cy += CAP_LINE + 12.0;
    }
    keys_down(pen, &keys, cx, cy);
    table_run(pen, got, x, top + s.size().y + 14.0, s.size().x, b.max.y);
    return;
  }
  let parts = pen.wide(b, 300.0, 420.0, 36.0);
  pen.part(Part::Left);
  let (lx, lw) = (parts.left.min.x, parts.left.width());
  let mut rows = vec![super::KvRow::Head("The table"), row("its nodes' side", format!("{} cells", side_words(d.level))), row("level", d.level.to_string())];
  rows.extend(table_rows(d));
  rows.extend([
    row("with a result", group(d.results)),
    row("the farthest from home", if d.farthest() + 1 == d.far.len() { format!("{} slots and more", d.farthest()) } else { format!("{} slots", d.farthest()) }),
  ]);
  let mut ly = parts.left.min.y + pen.kv_list(&rows, lx, parts.left.min.y, lw) + 18.0;
  if pen.on(&vis_set::M_FAR) {
    ly += pen.h("Nodes by their distance from home", lx, ly, lw) + 8.0;
    let fit = super::table_rows(ly, parts.left.max.y, 0.0).min(d.farthest() + 1);
    let cells: Vec<Vec<Td>> = (0..fit)
      .map(|i| vec![Td::num(if i + 1 == d.far.len() { format!("{i} and more") } else { i.to_string() }), Td::num(group(d.far[i])), Td::num(percent(d.far[i], d.nodes))])
      .collect();
    pen.table(&["slots from home", "nodes", "share"], &cells, &[], (lx, ly, lw), &|_| None, &|i| far_reading(d, i));
  }

  pen.part(Part::Middle);
  let m = parts.mid;
  let foot = CAP_LINE + 8.0;
  let s = Sheet::of(d.points.len(), vec2(m.width(), m.height() - 2.0 * CAP_LINE - 8.0 - foot));
  let mx = parts.centre(s.size().x);
  let words = sheet_words(d, s, true);
  let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &words, m.max.x - mx);
  for (k, l) in lines.iter().enumerate() {
    pen.cap(l, mx, m.min.y + k as f32 * CAP_LINE, Ink::ink2());
  }
  let top = m.min.y + lines.len() as f32 * CAP_LINE + 8.0;
  slots(pen, d, s, mx, top);
  let ky = top + s.size().y + 8.0;
  let ky = ky + pen.keys_in(&keys, mx, ky, m.max.x - mx);
  table_run(pen, got, mx, ky + 18.0, s.size().x.max(320.0).min(m.max.x - mx), m.max.y);

  pen.part(Part::Right);
  let r = parts.right;
  let mut ry = r.min.y;
  let h = pen.terms(&[SLOT, NODE, MEMO, PROBES], r.min.x, ry, r.width());
  if h > 0.0 {
    ry += h + 18.0;
  }
  ry += pen.h("The tables of every level", r.min.x, ry, r.width()) + 8.0;
  let read_h = if pen.on(&vis_set::TERMS) {
    18.0 + super::H + 8.0 + pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, TABLE_READ, r.width()).len() as f32 * super::BODY_LINE + super::BODY_LINE
  } else {
    0.0
  };
  let fit = super::table_rows(ry, r.max.y, read_h);
  let from = d.levels.iter().position(|l| l.level == d.level).map_or(0, |k| k.saturating_sub(fit.saturating_sub(1)).min(d.levels.len().saturating_sub(fit)));
  let shown = &d.levels[from..(from + fit).min(d.levels.len())];
  let cells: Vec<Vec<Td>> = shown
    .iter()
    .map(|l| {
      let placed = l.placed.map_or_else(|| ["–".into(), "–".into()], |(n, k)| [brief(n), brief(k)]);
      let [n, k] = placed;
      vec![
        Td::num(l.level.to_string()),
        Td::num(side_words(l.level)),
        Td::num(n),
        Td::num(k),
        Td::num(brief(l.nodes)),
        Td::num(percent(l.nodes, l.slots)),
        Td::num(super::forms::bytes(l.bytes)),
      ]
    })
    .collect();
  let on: Vec<usize> = shown.iter().position(|l| l.level == d.level).into_iter().collect();
  ry +=
    pen.table(&["level", "side", "tiles", "distinct", "nodes", "taken", "bytes"], &cells, &on, (r.min.x, ry, r.width()), &|k| shown.get(k).map(|l| Thing::Level(l.level)), &|k| {
      let l = &shown[k];
      let tiles = l.placed.map_or("the universe's tiles of that side were not counted in the time there is".to_string(), |(n, k)| {
        format!("{} tiles of the universe are not empty, {} of them distinct", group(n), group(k))
      });
      Reading::of(
        format!("{} nodes", group(l.nodes)),
        format!("the table of the nodes of {} cells, {} of its {} slots taken", side_words(l.level), percent(l.nodes, l.slots), group(l.slots)),
      )
      .against(tiles)
    });
  pen.read_from(TABLE_READ, r.min.x, ry + 18.0, r.width());
}

// ---- vismemo.learning: how much of what the steps ask for is new --------------------------------------------------

/// A level's lane: its share of windows not found over spans of the run, and in the step shown.
struct Lane {
  level: u32,
  /// (generations since the log began, the windows asked for, those not found, the first and the last
  /// generation of the span)
  spans: Vec<(f64, u64, u64, u64, u64)>,
  now: Option<Asked>,
}

/// The lanes of the levels `levels`: spans an eighth of an octave wide, or on a linear axis a hundredth of it.
fn lanes(log: &StepLog, levels: &[u32], linear: bool) -> Vec<Lane> {
  let from = log.from();
  let end = log.steps.last().map_or(1, |s| s.generation.saturating_sub(from)).max(1) as f64;
  let bin = |g: f64| if linear { (100.0 * g / end) as i64 } else { (8.0 * g.max(1.0).log2()) as i64 };
  levels
    .iter()
    .map(|&level| {
      let mut spans: Vec<(f64, u64, u64, u64, u64)> = Vec::new();
      let mut at = None;
      for s in &log.steps {
        let Some(a) = s.level(level) else { continue };
        let g = s.generation.saturating_sub(from).max(1) as f64;
        match spans.last_mut().filter(|_| at == Some(bin(g))) {
          Some(l) => *l = (g, l.1 + a.asked, l.2 + a.missed, l.3, s.generation),
          None => spans.push((g, a.asked, a.missed, s.from, s.generation)),
        }
        at = Some(bin(g));
      }
      Lane { level, spans, now: log.steps.last().and_then(|s| s.level(level)).copied() }
    })
    .collect()
}

/// `n` of the levels, evenly among them, the smallest and the largest windows with them.
fn some_of(levels: &[u32], n: usize) -> Vec<u32> {
  if levels.len() <= n || n < 2 {
    return levels[..levels.len().min(n.max(1))].to_vec();
  }
  (0..n).map(|k| levels[k * (levels.len() - 1) / (n - 1)]).collect()
}

/// A lane's colour: the recursion's, nearer the ink the larger the windows.
fn lane_tone(k: usize, n: usize) -> Color32 {
  let t = if n > 1 { 0.66 * k as f32 / (n - 1) as f32 } else { 0.0 };
  let (a, b) = (recursion(), Ink::ink());
  let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
  Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// The least a lane is high, and what is between two.
const LANE: f32 = 28.0;
const LANE_GAP: f32 = 14.0;

/// The lanes one over the other, the largest windows on top, each from 0 to 100 %, against the generations run
/// since the first step kept.
fn lanes_chart(pen: &mut Pen, area: Rect, log: &StepLog, full: bool) {
  let linear = pen.opt(&vis_set::X_RUN) == 1;
  let from = log.from();
  let end = log.steps.last().map_or(1, |s| s.generation.saturating_sub(from)).max(1) as f64;
  let xa = count_axis(if linear { end } else { end.max(100.0) }, linear, full).label(&if from == 0 {
    "generations run".to_string()
  } else {
    format!("generations since {}", group(from))
  });
  let mut ya = plot::Axis::linear(0.0, 1.0, Vec::new());
  ya.label = Some("windows not found in the memo".into());
  let p = Plot::new(area.min.x, area.min.y, area.width(), area.height(), 40.0, 74.0, 18.0, 30.0, xa, ya);
  p.axes(pen);
  let levels = log.levels();
  let most = ((p.ph + LANE_GAP) / (LANE + LANE_GAP)).floor().max(1.0) as usize;
  let drawn = lanes(log, &some_of(&levels, most), linear);
  let n = drawn.len().max(1);
  let lh = (p.ph - LANE_GAP * (n - 1) as f32) / n as f32;
  let ask = pen.on(&vis_set::L_NOW);
  let lit = pen.light.at(0.5);
  let mut sparks = Vec::new();
  for (k, lane) in drawn.iter().enumerate() {
    let row = n - 1 - k;
    let y1 = (p.top() + (row + 1) as f32 * lh + row as f32 * LANE_GAP).round();
    let y0 = (y1 - lh).round();
    let at = |v: f64| y1 - v as f32 * (y1 - y0);
    let tone = lane_tone(k, n);
    pen.plain(Plain::Axis, |ink| {
      let mut grid = rgba(Ink::chrome());
      grid[3] *= 0.28;
      ink.hline(p.left(), p.right(), y0 + 0.5, Some((2.0, 4.0)), grid, true);
      if lh >= 80.0 {
        let mut minor = rgba(Ink::chrome());
        minor[3] *= 0.16;
        ink.hline(p.left(), p.right(), at(0.5).round() + 0.5, Some((1.0, 3.0)), minor, true);
      }
      if row + 1 < n {
        let mut axis = rgba(Ink::chrome());
        axis[3] *= 0.8;
        ink.hline(p.left(), p.right(), y1 + 0.5, None, axis, false);
      }
    });
    plot::text(pen, "100 %", p.left() - 7.0, y0 + 4.0, Anchor::End, Ink::ink2());
    plot::text(pen, "0", p.left() - 7.0, y1 + 4.0, Anchor::End, Ink::ink2());
    if lh >= 80.0 {
      plot::text(pen, "50 %", p.left() - 7.0, at(0.5) + 4.0, Anchor::End, Ink::ink2());
    }
    let side = side_words(lane.level);
    let share = |a: u64, m: u64| m as f64 / a.max(1) as f64;
    let pts: Vec<Pos2> = lane.spans.iter().map(|s| pos2(p.x(s.0), at(share(s.1, s.2)))).collect();
    let read = |i: usize| {
      let s = &lane.spans[i];
      let words = if s.3 == s.4 { format!("to generation {}", group(s.4)) } else { format!("in the steps from generation {} to {}", group(s.3), group(s.4)) };
      Reading::of(format!("{} not found", percent(s.2, s.1)), format!("windows of {side} cells, {words}")).against(format!("{} of {} asked for", group(s.2), group(s.1)))
    };
    pen.series(Rect::from_min_max(pos2(p.left(), y0), pos2(p.right(), y1)), &pts, &read, |ink| {
      // the lane tinted under its line, a column a point
      let mut c = rgba(tone);
      c[3] *= 0.12;
      let mut i = 0;
      let (mut cx, end) = (pts.first().map_or(0.0, |p| p.x.floor()), pts.last().map_or(0.0, |p| p.x));
      while cx < end {
        while i + 1 < pts.len() && pts[i + 1].x < cx {
          i += 1;
        }
        let (a, z) = (pts[i], *pts.get(i + 1).unwrap_or(&pts[i]));
        let v = if z.x > a.x { a.y + (z.y - a.y) * ((cx - a.x) / (z.x - a.x)).clamp(0.0, 1.0) } else { a.y };
        ink.fill_under(cx, v, 1.0, y1 - v, c, 1.0);
        cx += 1.0;
      }
      let line: Vec<(f32, f32)> = pts.iter().map(|p| (p.x, p.y)).collect();
      ink.polyline(columns(&line), 1.25, rgba(tone), lit);
      if let (1, Some(&q)) = (pts.len(), pts.first()) {
        ink.disc(q, 1.5, rgba(tone), lit);
      }
    });
    if let (Some(a), Some(last), true) = (lane.now, lane.spans.last(), ask) {
      let q = pos2(p.x(last.0), at(share(a.asked, a.missed)));
      let read = || {
        Reading::of(format!("{} not found", percent(a.missed, a.asked)), format!("windows of {side} cells in the last step alone")).against(format!(
          "{} of {} asked for",
          group(a.missed),
          group(a.asked)
        ))
      };
      pen.point(q, 2.5, of(Thing::Level(lane.level), read), |ink| ink.disc(q, 2.5, rgba(tone), lit));
      sparks.push(q);
    }
    // its name: the side of its windows, and the level all of the memo's visuals look at where it is that
    let name = format!("{side} cells");
    let (nx, nb) = (p.right() + 8.0, ((y0 + y1) / 2.0).round() + 4.0);
    let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &name);
    let thing = Thing::Level(lane.level);
    let picked = pen.picks.has(thing);
    let r = Rect::from_min_size(pos2(nx, nb - 9.0), vec2(nw, CAP_LINE));
    pen.mark(
      r,
      of(thing, || {
        Reading::of(format!("windows of {side} cells"), format!("level {}", lane.level)).against(if picked {
          "the level the memo's visuals look at"
        } else {
          "a click: the memo's visuals look at it"
        })
      }),
      |ink| {
        plot::text(ink, &name, nx, nb, Anchor::Start, if picked { Ink::hot() } else { Ink::ink2() });
      },
    );
  }
  pen.plain(Plain::Over, |ink| sparks.iter().for_each(|p| ink.spark(p.x, p.y)));
}

fn learning_keys(pen: &Pen) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(recursion(), "a lane: windows of one side, 0 to 100 %", Swatch::Line)];
  if pen.on(&vis_set::L_NOW) {
    v.push((recursion(), "the last step alone", Swatch::Dot));
  }
  v
}

/// A step's windows not found, as a reading.
fn missed_reading(w: &StepWas) -> Reading {
  let a = w.sum();
  Reading::of(format!("{} not found", percent(a.missed, a.asked)), was_words(w)).against(format!("{} of {} windows asked for", each_words(a.missed, w), each_words(a.asked, w)))
}

/// `vismemo.learning`: the share of the windows asked for that the memo did not hold, along the run.
pub fn learning(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<StepData>() else { return };
  if let Some(why) = &d.why {
    return reason(pen, b, why);
  }
  let log = steps_of(d, got);
  let now = StepWas::of(d).sum();
  let share = |w: &StepWas| {
    let a = w.sum();
    a.missed as f64 / a.asked.max(1) as f64
  };
  if step == 0 {
    let vals: Vec<f64> = log.steps.iter().map(share).collect();
    let max = vals.iter().rev().take(60).copied().fold(0.02, f64::max);
    let number = if now.asked == 0 { "–".into() } else { format!("{:.0} %", 100.0 * now.missed as f64 / now.asked as f64) };
    read_bars(pen, b, &number, "of the windows asked for were not in the memo", 108.0, &vals, max, &|i| missed_reading(&log.steps[i]));
    return;
  }
  let keys = learning_keys(pen);
  if step < 3 {
    let rows = pen.keys_rows(&keys, b.width());
    let foot = rows as f32 * (CAP_LINE + 4.0) + 4.0;
    lanes_chart(pen, Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - foot)), &log, step == 2);
    let kw = pen.keys_width(&keys);
    pen.keys_in(&keys, b.min.x, b.max.y - foot + 4.0, b.width());
    let t = "each share over an eighth of an octave of the run";
    let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
    if step == 2 && rows == 1 && kw + 20.0 + w <= b.width() && pen.opt(&vis_set::X_RUN) == 0 {
      pen.cap(t, b.max.x - w, b.max.y - foot + 4.0, Ink::ink2());
    }
    return;
  }
  let parts = pen.wide_terms(b, 340.0, 340.0, 36.0);
  pen.part(Part::Left);
  let (lx, lw) = (parts.left.min.x, parts.left.width());
  let (all, n) = log.sum();
  let rows = [
    super::KvRow::Head(if d.rehearsed { "The step it would take" } else { "This step" }),
    row(if d.rehearsed { "from generation" } else { "to generation" }, group(d.generation)),
    row("windows asked for", group(now.asked)),
    row("not found in the memo", group(now.missed)),
    row("share", percent(now.missed, now.asked)),
    row("computed at the floor", group(now.computed)),
    super::KvRow::Head("The steps kept"),
    row("steps", group(n)),
    row("from generation", group(log.from())),
    row("windows asked for", group(all.asked)),
    row("not found", group(all.missed)),
    row("share", percent(all.missed, all.asked)),
  ];
  let mut ly = parts.left.min.y + pen.kv_list(&rows, lx, parts.left.min.y, lw) + 18.0;
  ly += pen.h(if d.rehearsed { "The step, level by level" } else { "This step, level by level" }, lx, ly, lw) + 8.0;
  level_table(pen, d, Some(&log), (lx, ly, lw), parts.left.max.y);

  pen.part(Part::Middle);
  let m = parts.mid;
  pen.keys_in(&keys, m.min.x, m.min.y, m.width());
  let bars = 17.0 + 8.0 + 90.0 + 4.0 + CAP_LINE;
  lanes_chart(pen, Rect::from_min_max(pos2(m.min.x, m.min.y + 24.0), pos2(m.max.x, m.max.y - bars - 16.0)), &log, true);
  let mut my = m.max.y - bars;
  my += pen.h("The windows not found in each step", m.min.x, my, m.width()) + 8.0;
  let fit = ((m.width() - 40.0) / 5.0).floor() as usize;
  let last = &log.steps[log.steps.len().saturating_sub(fit)..];
  let vals: Vec<f64> = last.iter().map(|w| each(w.sum().missed, w)).collect();
  let max = vals.iter().copied().fold(1.0, f64::max);
  pen.meter(&vals, max, m.min.x + 40.0, my, fit as f32 * 5.0, 90.0, 5.0, 1.0, true, &|i| {
    let a = last[i].sum();
    Reading::of(format!("{} windows not found", each_words(a.missed, &last[i])), was_words(&last[i])).against(format!(
      "{} of {} asked for",
      percent(a.missed, a.asked),
      each_words(a.asked, &last[i])
    ))
  });
  pen.cap(
    &format!("a bar a step recorded, from generation {} on; the tallest {}", group(last.first().map_or(0, |w| w.from)), group(max.round() as u64)),
    m.min.x + 40.0,
    my + 94.0,
    Ink::ink2(),
  );

  pen.part(Part::Right);
  let r = parts.right;
  let h = pen.terms(&[MEMO, WINDOW, FLOOR, NOT_FOUND, STEP], r.min.x, r.min.y, r.width());
  pen.read_from(STEP_READ, r.min.x, r.min.y + h + 18.0, r.width());
}

/// A step's levels, a row each, the root's first, as many as fit over `bottom`; with a log, the share not found
/// in the last eighth of an octave of the run besides.
fn level_table(pen: &mut Pen, d: &StepData, log: Option<&StepLog>, (x, y, w): (f32, f32, f32), bottom: f32) -> f32 {
  let levels: Vec<_> = d.rec.levels.iter().filter(|l| l.asked() > 0).rev().collect();
  let fit = super::table_rows(y, bottom, 0.0);
  // (the smallest windows are the most: where they do not all fit, the root's are left out)
  let shown = &levels[levels.len().saturating_sub(fit)..];
  let late: Vec<Option<(u64, u64)>> = shown.iter().map(|l| log.and_then(|g| lanes(g, &[l.level], false)[0].spans.last().map(|s| (s.1, s.2)))).collect();
  let cells: Vec<Vec<Td>> = shown
    .iter()
    .zip(&late)
    .map(|(l, late)| {
      let mut v = vec![Td::num(l.level.to_string()), Td::num(side_words(l.level)), Td::num(group(l.asked())), Td::num(group(l.missed())), Td::num(percent(l.missed(), l.asked()))];
      if log.is_some() {
        v.push(Td::num(late.map_or("–".into(), |(a, m)| percent(m, a))));
      }
      v
    })
    .collect();
  let head: &[&str] = if log.is_some() { &["level", "side", "asked", "new", "share", "of late"] } else { &["level", "side", "asked", "new", "share"] };
  let on: Vec<usize> = shown.iter().position(|l| pen.picks.has(Thing::Level(l.level))).into_iter().collect();
  pen.table(head, &cells, &on, (x, y, w), &|k| shown.get(k).map(|l| Thing::Level(l.level)), &|k| {
    let l = shown[k];
    Reading::of(format!("{} windows asked for", group(l.asked())), format!("of {} cells a side, level {}", side_words(l.level), l.level)).against(format!(
      "{} found, {} made of their parts, {} computed at the floor",
      group(l.found + l.again),
      group(l.made),
      group(l.computed)
    ))
  })
}

// ---- vismemo.waves: one step, wave by wave --------------------------------------------------------------------------

/// A row of Waves: the windows of a level asked for at one moment of the step, or at all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct WaveRow {
  level: u32,
  /// how many waves it is, the moment it begins at (of the first), and the generations a window leaps
  waves: u64,
  t: u64,
  leap: u64,
  found: u64,
  made: u64,
  computed: u64,
}

impl WaveRow {
  fn asked(&self) -> u64 {
    self.found + self.missed()
  }
  fn missed(&self) -> u64 {
    self.made + self.computed
  }
}

/// A step's waves as rows from the root down: a row a wave where they are at the most `fit`, else a row a level.
fn wave_rows(d: &StepData, fit: usize, by_level: bool) -> Vec<WaveRow> {
  let of = |w: &ghl::inspect::StepWave| WaveRow {
    level: w.level,
    waves: 1,
    t: w.t,
    leap: (1u64 << (w.level - 2).min(63)).min(d.gens()),
    found: w.found + w.again,
    made: w.made,
    computed: w.computed,
  };
  if !by_level && d.waves.len() <= fit && d.rec.asks_left_out == 0 {
    return d.waves.iter().map(of).collect();
  }
  let mut rows: Vec<WaveRow> = Vec::new();
  for l in d.rec.levels.iter().rev().filter(|l| l.asked() > 0) {
    let mine: Vec<_> = d.waves.iter().filter(|w| w.level == l.level).collect();
    rows.push(WaveRow {
      level: l.level,
      waves: mine.len() as u64,
      t: mine.first().map_or(0, |w| w.t),
      leap: (1u64 << (l.level - 2).min(63)).min(d.gens()),
      found: l.found + l.again,
      made: l.made,
      computed: l.computed,
    });
  }
  // (more levels than there are rows: the root's taken together, few windows each)
  while rows.len() > fit.max(1) {
    let a = rows.remove(0);
    let b = &mut rows[0];
    *b = WaveRow { level: b.level, waves: a.waves + b.waves, t: a.t.min(b.t), leap: b.leap, found: a.found + b.found, made: a.made + b.made, computed: a.computed + b.computed };
  }
  rows
}

/// When in the step a row's windows begin and end, or how many moments they begin at.
fn when(r: &WaveRow, d: &StepData) -> String {
  if r.waves > 1 {
    format!("{} waves", group(r.waves))
  } else if r.leap >= d.gens() {
    "the whole step".into()
  } else {
    format!("its generations {} to {}", group(r.t), group(r.t + r.leap))
  }
}

fn wave_reading(r: &WaveRow, d: &StepData) -> Reading {
  Reading::of(format!("{} windows asked for", group(r.asked())), format!("of {} cells a side, {}", side_words(r.level), when(r, d))).against(format!(
    "{} found, {} made of their parts, {} computed at the floor",
    group(r.found),
    group(r.made),
    group(r.computed)
  ))
}

/// The bars of a step's rows: what was asked for, and over it what was not found.
fn wave_bars(pen: &mut Pen, d: &StepData, rows: &[WaveRow], area: Rect, full: bool) {
  let text = |r: &WaveRow| {
    let side = side_words(r.level);
    match (full, r.waves > 1, r.leap < d.gens()) {
      (true, _, _) => format!("{side} cells · {}", when(r, d)),
      (false, true, _) => format!("{side} cells, {} waves", group(r.waves)),
      (false, _, true) => format!("{side} cells from gen. {}", group(r.t)),
      (false, _, false) => format!("{side} cells"),
    }
  };
  let count = |r: &WaveRow| if full { format!("{} · {} new", group(r.asked()), group(r.missed())) } else { group(r.asked()) };
  let widest = |pen: &Pen, of: &dyn Fn(&WaveRow) -> String| rows.iter().map(|r| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &of(r))).fold(0.0f32, f32::max).ceil();
  let (lab, num) = ((widest(pen, &text) + 10.0).max(if full { 120.0 } else { 70.0 }), (widest(pen, &count) + 10.0).max(40.0));
  let linear = pen.opt(&vis_set::W_X) == 1;
  let most = rows.iter().map(|r| r.asked()).max().unwrap_or(1) as f64;
  let ph = area.height() - 32.0;
  let rh = (ph / rows.len().max(1) as f32).floor().min(if full { 62.0 } else { 40.0 });
  let xa = count_axis(most, linear, full);
  let mut ya = plot::Axis::linear(0.0, 1.0, Vec::new());
  ya.grid = false;
  let h = rh * rows.len() as f32;
  let xa = xa.label(if linear { "windows" } else { "windows, logarithmic" });
  let p = Plot::new(area.min.x, area.min.y, area.width(), h + 32.0, lab, num, 0.0, 32.0, xa, ya);
  p.axes(pen);
  let lit = pen.light.at(0.5);
  let x_of = |v: u64| if v == 0 { p.left() } else { p.x(v as f64).max(p.left() + 1.0) };
  let bh = (rh - 7.0).max(4.0);
  let l = Lattice::new(area.min.x, area.min.y, area.width(), rh, 1, rows.len());
  let bar = |_: usize, r: usize| Rect::from_min_max(pos2(p.left(), area.min.y + r as f32 * rh + 3.0), pos2(x_of(rows[r].asked()), area.min.y + r as f32 * rh + 3.0 + bh));
  let mut tip = None;
  pen.marks_framed(l, &bar, &|_, r| Some(Thing::Level(rows[r].level)), &|_, r| Some(wave_reading(&rows[r], d)), |ink| {
    for (i, r) in rows.iter().enumerate() {
      let y = area.min.y + i as f32 * rh + 3.0;
      let mut c = rgba(recursion());
      c[3] *= 0.38;
      ink.fill(p.left(), y, x_of(r.asked()) - p.left(), bh, c, 1.0);
      let (my, mh) = if full { (y + (bh / 2.0).floor(), bh - (bh / 2.0).floor()) } else { (y, bh) };
      if r.missed() > 0 {
        // (where some were made and some computed, in their order)
        let end = x_of(r.missed());
        let cut = if r.computed == 0 {
          end
        } else if r.made == 0 {
          p.left()
        } else {
          p.left() + (end - p.left()) * r.made as f32 / r.missed() as f32
        };
        ink.fill(p.left(), my, cut - p.left(), mh, rgba(recursion()), lit);
        ink.fill(cut, my, end - cut, mh, rgba(Ink::hot()), lit);
      }
      if i + 1 == rows.len() {
        tip = Some(if r.missed() > 0 { pos2(x_of(r.missed()), my + mh / 2.0) } else { pos2(x_of(r.asked()), y + bh / 2.0) });
      }
      let base = y + bh / 2.0 + 3.5;
      plot::text(ink, &text(r), area.min.x, base, Anchor::Start, Ink::ink2());
      plot::text(ink, &count(r), p.right() + 8.0, base, Anchor::Start, Ink::ink());
    }
  });
  if let Some(q) = tip {
    pen.plain(Plain::Over, |ink| ink.spark(q.x, q.y));
  }
}

fn wave_keys() -> [(Color32, &'static str, Swatch); 3] {
  let r = recursion();
  [
    (Color32::from_rgba_unmultiplied(r.r(), r.g(), r.b(), 97), "windows asked for", Swatch::Square),
    (r, "not found: made from their parts", Swatch::Square),
    (Ink::hot(), "not found: computed at the floor", Swatch::Square),
  ]
}

/// What the step came to: how many waves, how many windows, how many of them at the floor.
fn asked_reading(w: &StepWas) -> Reading {
  let a = w.sum();
  Reading::of(format!("{} windows asked for", each_words(a.asked, w)), was_words(w)).against(format!(
    "{} not found, {} computed at the floor",
    each_words(a.missed, w),
    each_words(a.computed, w)
  ))
}

/// `vismemo.waves`: a step of the recursion from the root down, wave by wave.
pub fn waves(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<StepData>() else { return };
  if let Some(why) = &d.why {
    return reason(pen, b, why);
  }
  let log = steps_of(d, got);
  let [asked, found, made, computed] = d.totals();
  if step == 0 {
    let vals: Vec<f64> = log.steps.iter().map(|w| each(w.sum().asked, w)).collect();
    let max = vals.iter().rev().take(60).copied().fold(1.0, f64::max);
    let words = format!("waves in the {} step\n{} windows, {} at the floor", if d.rehearsed { "next" } else { "last" }, group(asked), group(computed));
    read_bars(pen, b, &group(d.waves.len() as u64), &words, f32::INFINITY, &vals, max, &|i| asked_reading(&log.steps[i]));
    return;
  }
  let by_level = pen.opt(&vis_set::W_ROWS) == 1;
  let keys = wave_keys();
  if step < 3 {
    let short: Vec<_> = keys.iter().map(|k| (k.0, k.1.strip_prefix("not found: ").unwrap_or(k.1), k.2)).collect();
    let keys = if step == 1 { short } else { keys.to_vec() };
    let foot = pen.keys_rows(&keys, b.width()) as f32 * (CAP_LINE + 4.0);
    let mut top = b.min.y;
    if step == 2 {
      pen.cap(
        &format!("{}, from the root down: a row {}, with the side of its windows", step_words(d), if by_level { "a level" } else { "a wave where they are few, else a level" }),
        b.min.x,
        top,
        Ink::ink2(),
      );
      top += CAP_LINE + 8.0;
    }
    let area = Rect::from_min_max(pos2(b.min.x, top), pos2(b.max.x, b.max.y - foot - 2.0));
    let least = if step == 1 { 15.0 } else { 20.0 };
    let rows = wave_rows(d, ((area.height() - 32.0) / least).floor() as usize, by_level);
    wave_bars(pen, d, &rows, area, step == 2);
    pen.keys_in(&keys, b.min.x, b.max.y - foot + 4.0, b.width());
    return;
  }
  let parts = pen.wide_terms(b, 320.0, 340.0, 36.0);
  pen.part(Part::Left);
  let (lx, lw) = (parts.left.min.x, parts.left.width());
  let cells = d.floor_cells().0;
  let rows = [
    super::KvRow::Head(if d.rehearsed { "The step it would take" } else { "The step" }),
    row(if d.rehearsed { "from generation" } else { "to generation" }, group(d.generation)),
    row("generations", gens(d.gens())),
    row("waves", group(d.waves.len() as u64)),
    row("windows asked for", group(asked)),
    row("found in the memo", group(found)),
    row("made from their parts", group(made)),
    row("computed at the floor", group(computed)),
    row("cells stepped at the floor", group(cells)),
    super::KvRow::Head("The engine"),
    row("the step took, recorded", format!("{:.3} ms", d.rec.took.as_secs_f64() * 1e3)),
    row("a window of the floor", format!("{0} × {0} cells", d.floor().0)),
  ];
  let mut ly = parts.left.min.y + pen.kv_list(&rows, lx, parts.left.min.y, lw) + 18.0;
  ly += pen.h("Level by level", lx, ly, lw) + 8.0;
  level_table(pen, d, None, (lx, ly, lw), parts.left.max.y);

  pen.part(Part::Middle);
  let m = parts.mid;
  let bars_h = 17.0 + 8.0 + 110.0 + 4.0 + CAP_LINE;
  let left_out = if d.rec.asks_left_out > 0 { format!("; {} windows of it are only counted", group(d.rec.asks_left_out)) } else { String::new() };
  pen.cap(
    &format!("{} from the root down: a row {}{left_out}", step_words(d), if by_level { "a level" } else { "a wave where they are few, else a level" }),
    m.min.x,
    m.min.y,
    Ink::ink2(),
  );
  let foot = pen.keys_rows(&keys, m.width()) as f32 * (CAP_LINE + 4.0);
  let room = m.height() - CAP_LINE - 10.0 - bars_h - 18.0 - foot - 6.0;
  let list = wave_rows(d, ((room - 32.0) / 22.0).floor() as usize, by_level);
  let rh = ((room - 32.0) / list.len().max(1) as f32).floor().min(62.0);
  let area = Rect::from_min_size(pos2(m.min.x, m.min.y + CAP_LINE + 10.0), vec2(m.width(), rh * list.len() as f32 + 32.0));
  wave_bars(pen, d, &list, area, true);
  pen.keys_in(&keys, m.min.x, area.max.y + 6.0, m.width());
  let mut my = m.max.y - bars_h;
  my += pen.h("Windows asked for, step by step", m.min.x, my, m.width()) + 8.0;
  let fit = ((m.width() - 40.0) / 6.0).floor() as usize;
  let last = &log.steps[log.steps.len().saturating_sub(fit)..];
  let vals: Vec<f64> = last.iter().map(|w| each(w.sum().asked, w)).collect();
  let max = vals.iter().copied().fold(1.0, f64::max);
  pen.meter(&vals, max, m.min.x + 40.0, my, fit as f32 * 6.0, 110.0, 6.0, 1.0, true, &|i| asked_reading(&last[i]));
  pen.cap(
    &format!("a bar a step recorded, from generation {} on; the tallest {} windows", group(last.first().map_or(0, |w| w.from)), group(max.round() as u64)),
    m.min.x + 40.0,
    my + 114.0,
    Ink::ink2(),
  );

  pen.part(Part::Right);
  let r = parts.right;
  let h = pen.terms(&[WAVE, WINDOW, FLOOR, MEMO, STEP], r.min.x, r.min.y, r.width());
  pen.read_from(STEP_READ, r.min.x, r.min.y + h + 18.0, r.width());
}

// ---- vismemo.floor: the windows a step computed at the floor ----------------------------------------------------------

/// The windows side by side: so many a row and in all, the points a cell takes, and the cells from one to the
/// next, each window's result beside it where that is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mosaic {
  side: usize,
  px: f32,
  cols: usize,
  rows: usize,
  /// cells between two windows, and from a window to its result
  gap: usize,
  result: bool,
}

impl Mosaic {
  /// The largest that has `n` windows of `side` cells in `room`; where they do not fit at `least` points a cell,
  /// as many as do.
  fn of(n: usize, side: usize, room: Vec2, least: u32, result: bool) -> Mosaic {
    let at = |px: u32| {
      let gap = match px {
        1 => 2,
        2 => 3,
        _ => 2,
      };
      let m = Mosaic { side, px: px as f32, cols: 1, rows: 1, gap, result };
      let g = gap as f32 * m.px;
      let cols = ((room.x + g) / (m.across() as f32 * m.px)).floor().max(1.0) as usize;
      let rows = ((room.y + g) / (m.down() as f32 * m.px)).floor().max(1.0) as usize;
      Mosaic { cols, rows, ..m }
    };
    (least..=12).rev().map(at).find(|m| m.cols * m.rows >= n).unwrap_or_else(|| at(least))
  }
  /// The cells from one window to the next, across and down.
  fn across(self) -> usize {
    self.side + if self.result { self.gap + self.side / 2 } else { 0 } + self.gap
  }
  fn down(self) -> usize {
    self.side + self.gap
  }
  fn place(self) -> usize {
    self.cols * self.rows
  }
}

/// How many windows a mosaic is laid out for: the most any of the last steps computed, so that it keeps its size
/// from step to step.
fn windows_for(d: &StepData, log: &StepLog) -> usize {
  let of = |w: &StepWas| (w.sum().computed as f64 / w.steps.max(1) as f64).ceil() as usize;
  let kept = d.rec.num_windows();
  log.steps.iter().rev().take(64).map(of).max().unwrap_or(0).min(kept.max(1024)).max(kept)
}

fn window_reading(w: &ghl::inspect::FloorWindow, d: &StepData) -> Reading {
  let live = w.cells.iter().filter(|&&c| c != 0).count();
  Reading::of(format!("{0} × {0} cells computed", w.side), format!("from x {}, y {}, generation {}", w.x, w.y, group(d.rec.generation.saturating_add(w.t)))).against(format!(
    "{} of its {} cells alive; {} give its middle {}",
    group(live as u64),
    group(w.cells.len() as u64),
    gens_words(w.generations),
    w.side / 2
  ))
}

/// The windows at `(x, y)`: each its cells as it was read, its middle framed, and what it gave beside it.
fn mosaic(pen: &mut Pen, d: &StepData, m: Mosaic, x: f32, y: f32) {
  let n = d.rec.num_windows().min(m.place());
  let middle = pen.on(&vis_set::F_MIDDLE);
  let (aw, ah) = (m.across(), m.down());
  let (w, h) = (m.cols * aw - m.gap, m.rows * ah - m.gap);
  let key = {
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    ("the floor", d.seq, d.generation, n, m.cols, m.rows, m.result, m.px as u32, &*pen.palette, std::sync::Arc::as_ptr(&d.rec) as usize).hash(&mut hs);
    hs.finish()
  };
  let l = Lattice::new(x, y, aw as f32 * m.px, ah as f32 * m.px, m.cols, m.rows).marked((aw - m.gap) as f32 * m.px, m.side as f32 * m.px);
  let at = |c: usize, r: usize| Some(r * m.cols + c).filter(|&i| i < n).and_then(|i| d.rec.window(i));
  pen.marks(l, &|c, r| at(c, r).map(|w| Thing::Node(w.level, w.id)), &|c, r| at(c, r).map(|w| window_reading(&w, d)), |ink| {
    let palette: Vec<[u8; 4]> = ink.palette.to_vec();
    ink.map(key, w as u32, h as u32, x, y, m.px, 0.0, |px| {
      let mut put = |cx: usize, cy: usize, c: [u8; 3], lit: u8| {
        if cx < w && cy < h {
          let o = (cy * w + cx) * 4;
          px[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], map_code(lit, false)]);
        }
      };
      const BED: [u8; 3] = [10, 20, 32];
      const RING: [u8; 3] = [70, 50, 44];
      let rgb = |s: u8| palette.get(s as usize).map_or([255; 3], |c| [c[0], c[1], c[2]]);
      for i in 0..n {
        let Some(win) = d.rec.window(i) else { break };
        let (ox, oy) = ((i % m.cols) * aw, (i / m.cols) * ah);
        let side = win.side as usize;
        // (one smaller than the largest stands in the middle of its place)
        let (ox, oy) = (ox + (m.side.saturating_sub(side)) / 2, oy + (m.side.saturating_sub(side)) / 2);
        for (k, &s) in win.cells.iter().enumerate() {
          put(ox + k % side, oy + k / side, if s == 0 { BED } else { rgb(s) }, if s != 0 && i == 0 { 2 } else { 0 });
        }
        let q = side / 4;
        if middle && m.px >= 2.0 {
          for k in 0..2 * q {
            for (cx, cy) in [(q + k, q - 1), (q + k, 3 * q), (q - 1, q + k), (3 * q, q + k)] {
              if win.cells[cy * side + cx] == 0 {
                put(ox + cx, oy + cy, RING, 0);
              }
            }
          }
        }
        if m.result {
          for (k, &s) in win.result.iter().enumerate() {
            put(ox + side + m.gap + k % (side / 2), oy + q + k / (side / 2), if s == 0 { BED } else { rgb(s) }, (s != 0) as u8);
          }
        }
      }
    });
  });
  if n > 0 {
    let c = m.side as f32 * m.px / 2.0;
    pen.plain(Plain::Over, |ink| ink.spark(x + c, y + c));
  }
  if let Some((lv, id)) = pen.picks.node {
    for i in (0..n).filter(|&i| d.rec.window(i).is_some_and(|w| (w.level, w.id) == (lv, id))).collect::<Vec<_>>() {
      pen.picked_frame(l.rect(i % m.cols, i / m.cols));
    }
  }
}

/// How many of the windows are drawn, in words after them.
fn shown_words(d: &StepData, m: Mosaic) -> String {
  let (kept, all) = (d.rec.num_windows() as u64, d.totals()[3]);
  let shown = kept.min(m.place() as u64);
  if shown < all {
    format!(" · the first {} of {}", group(shown), group(all))
  } else {
    String::new()
  }
}

/// The bit-planes of a window as the engine steps them: `n` planes of `side` rows.
fn window_planes(pen: &mut Pen, w: &ghl::inspect::FloorWindow, states: u32, x: f32, y: f32, room: Vec2) -> f32 {
  let planes = (32 - states.saturating_sub(1).leading_zeros()).max(1) as usize;
  let side = w.side as usize;
  let q = ((room.x - 10.0 * (planes - 1) as f32) / (planes * side) as f32).min(room.y / side as f32).floor().clamp(1.0, 5.0);
  let wide = side as f32 * q + 10.0;
  let l = Lattice::new(x, y, wide, side as f32 * q, planes, 1).marked(side as f32 * q, side as f32 * q);
  let bit = |i: usize, p: usize| w.cells[i] >> p & 1 == 1;
  let read = |p: usize, _: usize| {
    let ones = (0..w.cells.len()).filter(|&i| bit(i, p)).count();
    Some(
      Reading::of(format!("{} ones", group(ones as u64)), format!("bit {p} of the state of each of its {} cells", group(w.cells.len() as u64)))
        .against("a plane of the window, in registers"),
    )
  };
  pen.marks(l, &|_, _| None, &read, |ink| {
    let mut off = rgba(Ink::holo());
    off[3] *= 0.2;
    let d = if q >= 3.0 { q - 1.0 } else { q };
    for p in 0..planes {
      for i in 0..w.cells.len() {
        let c = if bit(i, p) { rgba(Ink::ink()) } else { off };
        ink.fill(x + p as f32 * wide + (i % side) as f32 * q, y + (i / side) as f32 * q, d, d, c, 1.0);
      }
    }
  });
  side as f32 * q
}

/// `vismemo.floor`: the windows a step had to compute at the floor, with their cells.
pub fn floor(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<StepData>() else { return };
  if let Some(why) = &d.why {
    return reason(pen, b, why);
  }
  let log = steps_of(d, got);
  let (side, leap) = d.floor();
  let levels = d.floor_levels();
  let (asked, found) = levels.iter().fold((0, 0), |(a, f), l| (a + l.asked(), f + l.found + l.again));
  let n = d.totals()[3];
  if step == 0 {
    let vals: Vec<f64> = log.steps.iter().map(|w| each(w.sum().computed, w)).collect();
    let max = vals.iter().rev().take(60).copied().fold(1.0, f64::max);
    let words = format!("windows of {side} × {side} cells computed\nof {} asked for at the floor", group(asked));
    if pen.printed {
      pen.read_in(&group(n), &words, b);
      return;
    }
    read_bars(pen, b, &group(n), &words, 158.0, &vals, max, &|i| {
      let w = &log.steps[i];
      Reading::of(format!("{} windows computed", each_words(w.sum().computed, w)), was_words(w)).against(format!("of {} asked for", each_words(w.sum().asked, w)))
    });
    return;
  }
  let which = if d.rehearsed { "the step it would take has to compute" } else { "the last step computed" };
  let none = format!("{}: every window it asked for was in the memo, and nothing was computed at the floor", step_words(d));
  if step < 3 {
    if n == 0 {
      return reason(pen, b, &none);
    }
    let room = vec2(b.width(), b.height() - 2.0 * CAP_LINE - 8.0);
    let m = Mosaic::of(windows_for(d, &log), side as usize, room, step as u32, false);
    let cell = if m.px > 1.0 { format!("{} points a cell", m.px) } else { "a point a cell".into() };
    let t = if step == 1 {
      format!("the {} windows {which}, {cell}{}", group(n), shown_words(d, m))
    } else {
      format!("the windows {which}: {side} × {side} cells each as it was read, {cell}{} · {} give the middle {}", shown_words(d, m), gens_words(leap), side / 2)
    };
    let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &t, b.width());
    for (k, l) in lines.iter().take(2).enumerate() {
      pen.cap(l, b.min.x, b.min.y + k as f32 * CAP_LINE, Ink::ink2());
    }
    let mw = (m.cols * m.across() - m.gap) as f32 * m.px;
    mosaic(pen, d, m, b.min.x + ((b.width() - mw) / 2.0).max(0.0).floor(), b.min.y + lines.len().min(2) as f32 * CAP_LINE + 8.0);
    return;
  }
  let parts = pen.wide(b, 320.0, 460.0, 36.0);
  pen.part(Part::Left);
  let (lx, lw) = (parts.left.min.x, parts.left.width());
  let waves: Vec<_> = d.waves.iter().filter(|w| levels.len() == 1 && w.level == levels[0].level).collect();
  let mut rows = vec![
    super::KvRow::Head(if d.rehearsed { "The step it would take" } else { "The last step" }),
    row(if d.rehearsed { "from generation" } else { "to generation" }, group(d.generation)),
    row("generations", gens(d.gens())),
    row("asked for at the floor", group(asked)),
    row("found in the memo", group(found)),
    row("computed", group(n)),
  ];
  let moments: Vec<String> = waves.iter().map(|w| format!("in generations {} to {}", group(w.t), group(w.t + leap))).collect();
  if (2..=6).contains(&waves.len()) {
    rows.extend(waves.iter().zip(&moments).map(|(w, t)| row(t, group(w.computed))));
  }
  let (stepped, gave) = d.floor_cells();
  rows.extend([row("cells stepped", group(stepped)), row("cells that gave", group(gave))]);
  // (the paper's step is one of its own run, whose time and whose steps before it say nothing of this one)
  let printed = pen.printed;
  rows.push(super::KvRow::Head("The engine"));
  if !printed {
    rows.push(row("the step took, recorded", format!("{:.3} ms", d.rec.took.as_secs_f64() * 1e3)));
  }
  rows.push(row("a window's leap", gens_words(leap)));
  let mut ly = parts.left.min.y + pen.kv_list(&rows, lx, parts.left.min.y, lw) + 18.0;
  if !printed {
    ly += pen.h("Windows computed, step by step", lx, ly, lw) + 8.0;
    let fit = (lw / 4.0).floor() as usize;
    let last = &log.steps[log.steps.len().saturating_sub(fit)..];
    let vals: Vec<f64> = last.iter().map(|w| each(w.sum().computed, w)).collect();
    let max = vals.iter().copied().fold(1.0, f64::max);
    let mh = (parts.left.max.y - ly - CAP_LINE - 6.0).clamp(40.0, 90.0);
    pen.meter(&vals, max, lx, ly, fit as f32 * 4.0, mh, 4.0, 1.0, true, &|i| {
      let w = &last[i];
      Reading::of(format!("{} windows computed", each_words(w.sum().computed, w)), was_words(w)).against(format!("of {} asked for", each_words(w.sum().asked, w)))
    });
    pen.cap(&format!("the tallest {}", group(max.round() as u64)), lx, ly + mh + 4.0, Ink::ink2());
  }

  // the window enlarged: the one picked where the step computed it, else the first
  let one = pen.picks.node.and_then(|p| (0..d.rec.num_windows()).filter_map(|i| d.rec.window(i)).find(|w| (w.level, w.id) == p)).or_else(|| d.rec.window(0));
  pen.part(Part::Middle);
  let m = parts.mid;
  let result = pen.on(&vis_set::F_RESULTS);
  if n == 0 {
    pen.note(&none, m.min.x, m.min.y, m.width());
  } else {
    let room = vec2(m.width(), m.height() - 2.0 * CAP_LINE - 10.0);
    let mo = Mosaic::of(windows_for(d, &log), side as usize, room, 2, result);
    let t = format!(
      "every window {which}: {side} × {side} cells as it was read{}, {} points a cell{}",
      if result { format!(", at its right the {0} × {0} that {1} gave", side / 2, gens_words(leap)) } else { String::new() },
      mo.px,
      shown_words(d, mo)
    );
    let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &t, m.width());
    for (k, l) in lines.iter().take(2).enumerate() {
      pen.cap(l, m.min.x, m.min.y + k as f32 * CAP_LINE, Ink::ink2());
    }
    let mw = (mo.cols * mo.across() - mo.gap) as f32 * mo.px;
    mosaic(pen, d, mo, parts.centre(mw), m.min.y + lines.len().min(2) as f32 * CAP_LINE + 10.0);
  }

  pen.part(Part::Right);
  let r = parts.right;
  let mut ry = r.min.y;
  let h = pen.terms(&[FLOOR, WINDOW, MEMO], r.min.x, ry, r.width());
  if h > 0.0 {
    ry += h + 18.0;
  }
  if let Some(w) = one {
    let picked = pen.picks.node == Some((w.level, w.id));
    ry += pen.h(if picked { "The one picked, enlarged" } else { "The first of them, enlarged" }, r.min.x, ry, r.width()) + 8.0;
    let ws = w.side as usize;
    let place = format!("x {} to {}, y {} to {}, at generation {}", w.x, w.x + ws as i64 - 1, w.y, w.y + ws as i64 - 1, group(d.rec.generation.saturating_add(w.t)));
    for l in pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &place, r.width()) {
      pen.cap(&l, r.min.x, ry, Ink::ink2());
      ry += CAP_LINE;
    }
    ry += 6.0;
    let read_h =
      if pen.on(&vis_set::TERMS) { 18.0 + super::H + 8.0 + pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, STEP_READ, r.width()).len() as f32 * super::BODY_LINE } else { 0.0 };
    let states = d.states.max(2);
    // it and what it gave, side by side; its planes under them, two points a bit where there is the height
    let under = 18.0 + 10.0 + CAP_LINE + 6.0;
    let least = if ws <= 32 { 5.0 * 16.0 } else { ws as f32 };
    let left = r.max.y - ry - read_h - under - least;
    let room = (r.width() - 24.0) * 2.0 / 3.0;
    let fit = Fit::of(pen, room.min(left.max(ws as f32)), ws, true);
    let s = Square::Cells(w.cells.clone());
    square(pen, &s, Some((w.x, w.y)), "the window", fit, r.min.x, ry, None, 0.0);
    let sw = fit.side(ws);
    let q = ws / 4;
    pen.plain(Plain::Over, |ink| {
      let p = fit.pitch();
      ink.frame(r.min.x + q as f32 * p, ry + q as f32 * p, 2.0 * q as f32 * p + 1.0, 2.0 * q as f32 * p + 1.0, rgba(Ink::hot()), ink.light.at(0.5));
    });
    let gx = r.min.x + sw + 24.0;
    square(pen, &Square::Cells(w.result.clone()), None, "the result", fit, gx, ry + q as f32 * fit.pitch(), None, 0.0);
    let gives = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &format!("{} on, its middle {}", gens_words(w.generations), ws / 2), (r.max.x - gx).max(60.0));
    for (k, l) in gives.iter().enumerate() {
      pen.cap(l, gx, ry + 3.0 * q as f32 * fit.pitch() + 6.0 + k as f32 * CAP_LINE, Ink::ink2());
    }
    ry += sw + 10.0;
    let planes = (32 - (states - 1).leading_zeros()).max(1);
    pen.cap(
      &if planes == 1 {
        format!("as the engine steps it: a plane of {ws} rows of {ws} bits")
      } else {
        format!("as the engine steps it: {planes} bit-planes, {ws} rows of {ws} bits each")
      },
      r.min.x,
      ry,
      Ink::ink2(),
    );
    ry += CAP_LINE + 6.0;
    ry += window_planes(pen, &w, states, r.min.x, ry, vec2(r.width(), r.max.y - ry - read_h - 18.0)) + 18.0;
  }
  pen.read_from(STEP_READ, r.min.x, ry, r.width());
}
