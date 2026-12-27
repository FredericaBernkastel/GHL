//! Editing (ui/spec.html, Editing): what is in hand over the universe (the pencil, a rectangle being selected, a pattern not yet set down)
//! and what each does to its cells; what is selected, cleared, copied and turned; the steps taken back and done again.
//!
//! The session takes what is sent to it in its order, so a step is kept as the universe before its edits and after them
//! (`ghl::live::Session::keep`), and nothing here waits for the run: what has to read cells before it changes them does both on the session's
//! thread, asked for from a thread of its own.

use std::collections::{HashSet, VecDeque};

use ghl::{live::Pixels, Grid, Kept, Rect};

use super::{
  scene::Pictures,
  steps::{Did, Steps},
  turn::{self, Turn},
  *,
};
use crate::compose::hand::InHand;

/// How far an arrow with Shift takes a corner of a selection, or a pattern in hand, in cells.
pub(super) const FAR: i64 = 10;
/// The most cells a pattern in hand has, or a selection that is copied or turned: every cell of its box takes a byte.
pub const MOST_CELLS: u64 = 1 << 26;
/// The longest line the pencil draws between two places of the pointer: farther apart, as over a view of the whole of a large universe, the
/// place it came to alone.
const LONGEST_LINE: i64 = 1 << 16;
/// A clipboard's text is read on the frame's thread up to this length.
const SHORT_TEXT: usize = 1 << 15;

/// What is in hand over the universe: what Enter, an arrow with Shift and the pointer's button do there.
#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
  /// the pencil, with the state in hand ([`Editing::state`])
  Draw,
  /// a rectangle being selected, from a corner that stays to the cell cursor
  Select { fixed: (i64, i64) },
  /// a pattern not yet set down, its upper left corner at the cell cursor
  Paste(Clip),
}

/// A pattern in hand. (Two are the same where they have one number: the renderer has its cells by that.)
#[derive(Clone, Debug)]
pub struct Clip {
  pub id: u64,
  pub grid: Arc<Grid>,
}

impl PartialEq for Clip {
  fn eq(&self, o: &Clip) -> bool {
    self.id == o.id
  }
}

/// What holds the pencil down: a stroke lasts until that is let go of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
  Enter,
  Shift,
  Pointer,
}

/// A stroke of the pencil, while it is down.
#[derive(Debug)]
struct Stroke {
  by: By,
  /// what its cells take: the state in hand, or 0 where it began on a cell that had that
  state: u8,
  before: Kept,
  cells: HashSet<(i64, i64)>,
}

/// A selection being turned on the session's thread.
struct Turning {
  job: Job<Result<Whole, ghl::live::Stopped>>,
  did: Did,
  /// where it lies turned
  place: Rect,
}

/// The universe before a step and after it, and what is to be said of it.
type Whole = (Kept, Kept, Option<String>);

/// A copy on its way to the clipboard: its text, and how many of its cells live.
type Copying = Job<Result<(String, usize), ghl::live::Stopped>>;

/// The editing of the pattern that is open.
pub struct Editing {
  /// the state the pencil draws with
  pub state: u8,
  pub tool: Option<Tool>,
  pub steps: Steps<Kept>,
  /// how often a hand changed the cells: what was read of a universe that stands is of one of these
  pub count: u64,
  /// a hand changed the cells of this pattern
  pub edited: bool,
  /// the states edits led to and undoing went to, not looked at yet: one of them may be what the run begins with now ([`App::poll_start`])
  pub(super) landed: VecDeque<Kept>,
  stroke: Option<Stroke>,
  /// the pointer's button went down for what was in hand: until it comes up again the pointer moves nothing else, whatever is in hand then
  pressed: bool,
  /// the cell drawn last with what it took, and the number of the frame there was then: the next one may be of before
  drawn: Option<((i64, i64), u8, u64)>,
  /// how many patterns were in hand
  clips: u64,
  /// the clipboard was asked for by the universe, not by a field
  asked: bool,
  taking: Option<Job<Result<Grid, Refusal>>>,
  copying: Option<(Copying, Rect)>,
  turning: Option<Turning>,
  /// how the rule's states turn is being read out of its table; whether it has been; and a turn that waits for it
  learning: Option<Job<()>>,
  learnt: bool,
  waits: Option<Turn>,
  /// whether an edit made now belongs to the start, as the state line says it
  pub(super) said_start: bool,
}

impl Default for Editing {
  fn default() -> Self {
    Editing {
      state: 1,
      tool: None,
      steps: Steps::default(),
      count: 0,
      edited: false,
      landed: VecDeque::new(),
      stroke: None,
      pressed: false,
      drawn: None,
      clips: 0,
      asked: false,
      taking: None,
      copying: None,
      turning: None,
      learning: None,
      learnt: false,
      waits: None,
      said_start: false,
    }
  }
}

impl Editing {
  /// Nothing in hand and nothing done, in another universe whose rule has `states` states.
  pub(super) fn anew(&mut self, states: u32, steps: Steps<Kept>) {
    let state = if (self.state as u32) < states { self.state } else { 1 };
    *self = Editing { state, steps, count: self.count + 1, clips: self.clips, asked: self.asked, pressed: self.pressed, ..Default::default() };
  }

  /// The engines stopped: nothing is in hand any more, and what was asked of them does not come.
  pub(super) fn gone(&mut self) {
    (self.tool, self.stroke, self.turning, self.copying, self.waits) = (None, None, None, None, None);
  }

  /// Something asked for is on its way: the clipboard's pattern read, a copy or a turn made.
  pub fn works(&self) -> bool {
    self.taking.is_some() || self.copying.is_some() || self.turning.is_some() || self.waits.is_some()
  }
}

/// What the state line says of what is in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct HandWords {
  /// draw, select, paste
  pub mode: &'static str,
  /// the colour of the state in hand
  pub colour: Option<[u8; 3]>,
  /// its number, or the size of what is in hand
  pub figure: String,
  /// what an edit made now belongs to
  pub then: &'static str,
}

/// The rectangle between two corners, both in it.
pub fn between(a: (i64, i64), b: (i64, i64)) -> Rect {
  Rect::new(a.0.min(b.0), a.1.min(b.1), a.0.abs_diff(b.0) + 1, a.1.abs_diff(b.1) + 1)
}

/// Whether the whole of a rectangle lies in the universe.
fn within(r: Rect) -> bool {
  let side = |from: i64, n: u64| from as i128 >= -values::HALF && from as i128 + n as i128 <= values::HALF;
  side(r.x, r.w) && side(r.y, r.h)
}

/// A size in cells: "13 × 7".
pub fn size_words(w: u64, h: u64) -> String {
  format!("{} × {}", values::group(w), values::group(h))
}

/// The cells of a straight line from `a` to `b`, without `a`.
fn line(a: (i64, i64), b: (i64, i64)) -> Vec<(i64, i64)> {
  let (dx, dy) = (b.0 - a.0, b.1 - a.1);
  let n = dx.abs().max(dy.abs());
  if n > LONGEST_LINE {
    return vec![b];
  }
  // (each step the nearest cell to the line, halves away from `a`)
  let at = |d: i64, i: i64| (2 * d * i + d.signum() * n).div_euclid(2 * n) + i64::from(d < 0 && (2 * d * i - n).rem_euclid(2 * n) != 0);
  (1..=n).map(|i| (a.0 + at(dx, i), a.1 + at(dy, i))).collect()
}

/// The pattern a clipboard's text holds, for a rule of `states` states.
pub(super) fn pattern_of(text: &str, rule: &str, states: u32) -> Result<Grid, Refusal> {
  let no = |why: String, next: &str| Refusal::NotDone { tag: "Not pasted", what: String::new(), why, next: next.into() };
  let copy = "Copy a pattern as RLE, here or in Golly, and paste it again";
  if text.trim().is_empty() {
    return Err(no("the clipboard holds no text".into(), copy));
  }
  let first = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or_default();
  if !first.starts_with('x') || !first.contains('=') {
    return Err(no("the clipboard's text is no pattern: RLE begins with its size, x = .., y = ..".into(), copy));
  }
  let rle = patterns::rle_cells_within(text, MOST_CELLS as usize).map_err(|(line, what)| no(format!("line {line} of the clipboard's text: {what}"), copy))?;
  let (w, h) = (rle.w as u64, rle.h as u64);
  if w.saturating_mul(h) > MOST_CELLS {
    return Err(no(format!("its box is {} cells, and what is in hand has {} at the most", size_words(w, h), values::group(MOST_CELLS)), "Save it as a file and open that"));
  }
  let needs = rle.cells.iter().map(|c| c.2 as u32).max().unwrap_or(0) + 1;
  if needs > states {
    let of = patterns::rle_header(text).0.filter(|r| r != rule).map_or(String::new(), |r| format!(" of {r}"));
    return Err(no(format!("its cells use {needs} states{of}, and {rule} has {states}"), "Choose a rule that has them, or a new universe of its own [file.new]"));
  }
  if rle.cells.is_empty() {
    return Err(no("no cell of the clipboard's pattern lives".into(), copy));
  }
  let mut g = Grid::new(rle.w, rle.h);
  rle.cells.iter().for_each(|&(x, y, s)| g.set(x, y, s));
  Ok(g)
}

impl App {
  /// What cannot be done of editing now, and why.
  pub(super) fn can_edit(&self, a: &str) -> Result<(), String> {
    let e = &self.edit;
    if self.saver.is_some() {
      return Err("the screensaver has the universe".into());
    }
    // (what is drawn meanwhile would be gone with this universe, and nobody asked about it)
    if self.opening.is_some() && !matches!(a, "edit.draw" | "edit.select" | "edit.all" | "edit.state" | "edit.take" | "edit.copy") {
      return Err("another pattern is being read, and takes this one's place".into());
    }
    let holds = matches!(e.tool, Some(Tool::Paste(_)));
    match a {
      "edit.set" | "edit.stroke" if e.tool.is_none() => Err("nothing is in hand".into()),
      "edit.copy" if self.selected.is_none() => Err("nothing is selected".into()),
      "edit.clear" if self.selected.is_none() && e.tool != Some(Tool::Draw) => Err("nothing is selected".into()),
      _ if turn::of_action(a).is_some() && self.selected.is_none() && !holds => Err("nothing is selected".into()),
      "edit.undo" if e.stroke.is_none() => match e.steps.newest() {
        None => Err("nothing to undo".into()),
        Some(s) if s.before.is_gone() => Err("the cells before it took more memory than is kept for them".into()),
        Some(_) => Ok(()),
      },
      "edit.redo" => match e.steps.next() {
        None => Err("nothing to redo".into()),
        Some(s) if s.after.is_gone() => Err("the cells after it took more memory than is kept for them".into()),
        Some(_) => Ok(()),
      },
      _ => Ok(()),
    }
  }

  pub(super) fn edit_action(&mut self, a: &str, arg: Arg) -> bool {
    if let Err(why) = self.can_edit(a) {
      let (tag, next) = match a {
        "edit.copy" => ("Not copied", "Select a rectangle first [edit.select, then the arrows], or the whole pattern [edit.all]"),
        "edit.clear" => ("Not cleared", "Select a rectangle first [edit.select, then the arrows], or the whole pattern [edit.all]"),
        "edit.undo" => ("Not undone", "The view, the speed and the settings are no part of it"),
        "edit.redo" => ("Not done again", "What was undone can be done again until the next edit"),
        "edit.set" | "edit.stroke" => ("Not set down", "Take the pencil [edit.draw], or paste a pattern [edit.paste]"),
        _ if turn::of_action(a).is_some() => ("Not turned", "Select a rectangle first [edit.select, then the arrows], or paste a pattern [edit.paste]"),
        _ => ("Not now", "Leave it first (Esc)"),
      };
      let next = if self.opening.is_some() || self.saver.is_some() { "Leave that first (Esc)" } else { next };
      self.refuse(Refusal::NotDone { tag, what: String::new(), why, next: next.into() });
      return false;
    }
    // (what is under way has the cells: it ends first, and a stroke that this is no part of)
    self.land_turn();
    if !matches!(a, "edit.stroke" | "edit.set") {
      self.pen_up();
    }
    if let Some(t) = turn::of_action(a) {
      return self.turn(t);
    }
    match a {
      "edit.draw" => match self.edit.tool {
        Some(Tool::Draw) => self.edit.tool = None,
        _ => self.take_in_hand(|_| Tool::Draw),
      },
      "edit.select" => match self.edit.tool {
        // (it was one: the rectangle stays as it is)
        Some(Tool::Select { .. }) => self.edit.tool = None,
        _ => self.take_in_hand(|fixed| Tool::Select { fixed }),
      },
      "edit.state" => self.ask(a, Ask::State),
      "edit.take" => return self.take_state(),
      "edit.set" => return self.set_down(),
      "edit.stroke" => return self.stroke(arg),
      "edit.all" => return self.select_all(),
      "edit.clear" => self.clear_selected(),
      "edit.copy" => return self.copy_selected(),
      "edit.paste" => {
        self.edit.asked = true;
        self.requests.push(Request::Paste);
      }
      "edit.undo" | "edit.redo" => return self.step_back(a == "edit.redo"),
      _ => return false,
    }
    true
  }

  // ---- what is in hand ----------------------------------------------------------------------------------------------------

  /// A tool in hand, made for the cell it is over: the universe has the keys, and a cell cursor, put as `view.cursor` puts it where there is
  /// none.
  fn take_in_hand(&mut self, tool: impl FnOnce((i64, i64)) -> Tool) {
    self.pen_up();
    self.focus = Focus::Universe;
    let at = self.cursor.unwrap_or_else(|| {
      let ((w, h), (px, py)) = (self.viewport_px(), self.pointer_px().unwrap_or_else(|| self.middle_px()));
      self.view.cell_at(w, h, px, py)
    });
    self.cursor = Some(at);
    self.edit.tool = Some(tool(at));
    if self.edit.tool != Some(Tool::Draw) {
      self.learn_turns();
    }
    self.hand_keeps_up();
    self.chrome_dirty = true;
  }

  /// What is in hand goes with the cell cursor: the corner of a rectangle that moves; and all of it away where there is no cursor any more.
  pub(super) fn hand_keeps_up(&mut self) {
    match (&self.edit.tool, self.cursor) {
      (Some(Tool::Select { fixed }), Some(at)) => {
        let r = between(*fixed, at);
        self.chrome_dirty |= self.selected != Some(r);
        self.selected = Some(r);
      }
      (Some(_), None) => {
        self.pen_up();
        self.edit.tool = None;
        self.chrome_dirty = true;
      }
      _ => {}
    }
  }

  /// Esc: what is in hand put away. Whether there was something.
  pub(super) fn put_tool_away(&mut self) -> bool {
    self.pen_up();
    let Some(t) = self.edit.tool.take() else { return self.edit.waits.take().is_some() };
    if matches!(t, Tool::Select { .. }) {
      self.selected = None;
    }
    self.chrome_dirty = true;
    true
  }

  /// Whether an edit made now belongs to the start: the universe stands at the generation a rewind goes to.
  pub fn at_start(&self) -> bool {
    let st = self.session.status();
    st.generation == st.origin
  }

  /// What the state line says of what is in hand, in place of the speed.
  pub fn hand_words(&self) -> Option<HandWords> {
    let then = if self.edit.said_start { "edits the start" } else { "edits this run" };
    Some(match self.edit.tool.as_ref()? {
      Tool::Draw => {
        HandWords { mode: "draw", colour: Some(self.colour_of(self.edit.state)), figure: self.edit.state.to_string(), then }
      }
      Tool::Select { .. } => {
        let r = self.selected.unwrap_or(Rect::new(0, 0, 1, 1));
        HandWords { mode: "select", colour: None, figure: size_words(r.w, r.h), then: "" }
      }
      Tool::Paste(c) => HandWords { mode: "paste", colour: None, figure: size_words(c.grid.w as u64, c.grid.h as u64), then },
    })
  }

  /// The pattern in hand, and where it lies: what the renderer draws over the cells.
  pub fn pattern_in_hand(&self) -> Option<InHand> {
    match (&self.edit.tool, self.cursor) {
      (Some(Tool::Paste(c)), Some(at)) if !self.card => Some(InHand { id: c.id, grid: c.grid.clone(), at }),
      _ => None,
    }
  }

  /// The pictures of the rule's states, where it has some and they were made ([`App::vis_pics`]).
  pub(super) fn pictures(&self) -> Option<Pictures> {
    self.visuals.pics.as_ref().map(|p| Pictures(p.1.clone())).filter(|_| self.doc.rule.icons().is_some())
  }

  /// Done every frame: what was asked for and has come, and what the state line says of the start.
  pub(super) fn poll_edit(&mut self) {
    if self.edit.tool == Some(Tool::Draw) || self.asks_state() {
      self.vis_pics();
    }
    let start = self.at_start();
    if start != self.edit.said_start {
      self.edit.said_start = start;
      self.chrome_dirty |= self.edit.tool.is_some();
    }
    if let Some(r) = self.edit.taking.as_mut().and_then(Job::poll) {
      self.edit.taking = None;
      self.clipped(r);
    }
    if let Some((r, of)) = self.edit.copying.as_mut().and_then(|(j, of)| j.poll().map(|r| (r, *of))) {
      self.edit.copying = None;
      self.copied(r, of);
    }
    if self.edit.learning.as_ref().is_some_and(Job::over) {
      (self.edit.learning, self.edit.learnt) = (None, true);
      if let Some(t) = self.edit.waits.take() {
        self.turn(t);
      }
    }
    if let Some(r) = self.edit.turning.as_mut().and_then(|t| t.job.poll()) {
      if let Some(t) = self.edit.turning.take() {
        self.turned(t.did, t.place, r);
      }
    }
    self.hand_keeps_up();
  }

  // ---- drawing ------------------------------------------------------------------------------------------------------------

  /// The state of a cell, as the newest frame or what was read last has it, with what was drawn since; none where neither shows it.
  pub(super) fn state_seen(&self, (x, y): (i64, i64)) -> Option<u8> {
    let f = self.session.frame();
    if let Some((_, s, _)) = self.edit.drawn.filter(|d| d.0 == (x, y) && f.seq <= d.2 + 1) {
      return Some(s);
    }
    let cells = match &f.pixels {
      Pixels::Cells(c) if f.view.level == 0 && !c.is_empty() => Some(c),
      _ => None,
    };
    let of = |c: &Vec<u8>| {
      let (i, j) = (x.checked_sub(f.view.x)?, y.checked_sub(f.view.y)?);
      ((0..f.view.w as i64).contains(&i) && (0..f.view.h as i64).contains(&j)).then(|| c.get((j * f.view.w as i64 + i) as usize).copied())?
    };
    cells.and_then(of).or_else(|| self.under_cursor.filter(|u| u.0 == (x, y)).map(|u| u.1))
  }

  /// The palette has the rule's states, to take one of.
  fn asks_state(&self) -> bool {
    matches!(&self.palette, Some(p) if matches!(p.mode, palette::Mode::Value { ask: Ask::State, .. }))
  }

  /// A state is being chosen for the pencil in hand: the cell it is for keeps the focus's marks.
  pub(super) fn dips(&self) -> bool {
    self.asks_state() && self.edit.tool == Some(Tool::Draw) && !self.clean && !self.card
  }

  /// The state under the cursor is the one in hand.
  fn take_state(&mut self) -> bool {
    let Some((x, y)) = self.cursor_cell() else {
      self.refuse(Refusal::NotDone { tag: "Not taken", what: String::new(), why: "no cell is under the cursor".into(), next: "Put the cell cursor on one [view.cursor]".into() });
      return false;
    };
    // (one no frame shows is read: a single cell, once)
    let s = match self.state_seen((x, y)) {
      Some(s) => s,
      None => match self.session.try_read(move |u| {
        let mut out = [0u8; 1];
        u.read_region(Rect::new(x, y, 1, 1), &mut out);
        out[0]
      }) {
        Ok(s) => s,
        Err(e) => {
          self.session_stopped(&e.0);
          return false;
        }
      },
    };
    self.state_in_hand(s);
    true
  }

  /// The pencil draws with state `s` from here on; said, where no pencil is in hand to show it.
  pub(super) fn state_in_hand(&mut self, s: u8) {
    self.pen_up();
    self.edit.state = s;
    self.chrome_dirty = true;
    if self.edit.tool != Some(Tool::Draw) {
      let name = self.name_of(s as usize).map_or(String::new(), |n| format!(", {n}"));
      let what = if s == 0 { "erases".to_string() } else { format!("draws with it{name}") };
      self.message = Some(Message::Note(About::State, format!("State {s} in hand: D {what}.")));
    }
  }

  /// The states of the rule by what is typed: by the number, or the first whose name has it.
  pub(super) fn state_by(&self, text: &str) -> Option<u8> {
    let (t, n) = (text.trim().to_lowercase(), self.doc.rule.states().min(256));
    if t.is_empty() {
      return Some(self.edit.state);
    }
    if let Ok(k) = t.parse::<u32>() {
      return (k < n).then_some(k as u8);
    }
    let has = |f: &dyn Fn(&str) -> bool| (0..n as usize).position(|k| self.name_of(k).is_some_and(|m| f(&m.to_lowercase())));
    has(&|m| m.starts_with(&t)).or_else(|| has(&|m| m.contains(&t))).map(|k| k as u8)
  }

  /// What the rule calls a state, where it says it.
  fn name_of(&self, state: usize) -> Option<&str> {
    self.doc.rule.state_names()?.get(state).map(String::as_str).filter(|n| !n.is_empty())
  }

  /// The rule's states as the palette has them: a row each, though they are drawn as a honeycomb.
  pub(super) fn state_rows(&self) -> Vec<PaletteRow> {
    (0..self.doc.rule.states().min(256)).map(|k| PaletteRow::new(format!("state {k}")).note(self.name_of(k as usize).map(String::from)).gives(k.to_string())).collect()
  }

  /// The honeycomb of them, with the palette's line at one.
  pub(super) fn comb_scene(&self, p: &Palette) -> palette::CombScene {
    let n = self.doc.rule.states().min(256) as usize;
    palette::CombScene {
      colours: self.palette_now().iter().take(n).map(|c| [c[0], c[1], c[2]]).collect(),
      pictures: self.pictures(),
      drawn: self.edit.state as usize,
      at: p.selected.min(n.saturating_sub(1)),
      names: self.doc.rule.state_names().map_or(Vec::new(), |names| names.iter().take(n).cloned().collect()),
      unknown: !p.text.trim().is_empty() && self.state_by(&p.text).is_none(),
    }
  }

  /// Enter, or a press, with what is in hand.
  fn set_down(&mut self) -> bool {
    match self.edit.tool.clone() {
      Some(Tool::Draw) => {
        self.pen_down(By::Enter);
        // (a key that no hand holds, as one pressed on the keys panel: a cell, and the pencil is up again)
        if !self.down.contains(&Key::Enter) {
          self.pen_up();
        }
      }
      Some(Tool::Select { .. }) => self.edit.tool = None,
      Some(Tool::Paste(c)) => {
        let Some(at) = self.cursor else { return false };
        let (w, h) = (c.grid.w as u64, c.grid.h as u64);
        if !within(Rect::new(at.0, at.1, w, h)) {
          self.past_the_edge("Not set down", "Move it away from the edge first (the arrows)");
          return false;
        }
        self.edit.tool = None;
        let did = Did::Pasted { w, h };
        self.step(did, |s| s.paste(Pattern::Cells((*c.grid).clone()), at));
      }
      None => return false,
    }
    true
  }

  /// What would reach past the universe's edge is not done: its cells there would be lost, and nobody would see it.
  fn past_the_edge(&mut self, tag: &'static str, next: &str) {
    let why = format!("a part of it would lie past the universe's edge, {} cells from the origin", values::coord(values::HALF as i64));
    self.refuse(Refusal::NotDone { tag, what: String::new(), why, next: next.into() });
  }

  /// An arrow with Shift: the pencil draws the cell left and the one come to, a corner or a pattern in hand goes ten cells.
  fn stroke(&mut self, arg: Arg) -> bool {
    let Arg::Dir(d) = arg else { return false };
    let far = self.far();
    if self.edit.tool == Some(Tool::Draw) {
      self.pen_down(By::Shift);
    }
    self.follow_off();
    self.move_cursor(d, far);
    self.held.insert(d, (self.now, self.now));
    if !self.mods.shift {
      self.pen_up();
    }
    self.moved_by_hand();
    true
  }

  /// How many cells an arrow takes the cell cursor at once.
  pub(super) fn far(&self) -> i64 {
    match self.edit.tool {
      Some(Tool::Select { .. } | Tool::Paste(_)) if self.mods.shift => FAR,
      _ => 1,
    }
  }

  /// The pencil put down on the cell under the cursor.
  fn pen_down(&mut self, by: By) {
    let Some(at) = self.cursor.filter(|_| self.edit.stroke.is_none()) else { return };
    let hand = self.edit.state;
    // (a cell that has the state already loses it, as a click in Golly has it; one drawn over while moving stays)
    let state = if by != By::Shift && self.state_seen(at) == Some(hand) { 0 } else { hand };
    self.stop_measuring();
    self.edit.stroke = Some(Stroke { by, state, before: self.session.keep(), cells: HashSet::new() });
    self.draw(vec![at]);
  }

  /// The cell cursor came from `from` to where it is: with the pencil down, what is between them is drawn.
  pub(super) fn drawn_along(&mut self, from: (i64, i64)) {
    if let Some(to) = self.cursor.filter(|&to| to != from && self.edit.stroke.is_some()) {
      self.draw(line(from, to));
    }
  }

  fn draw(&mut self, cells: Vec<(i64, i64)>) {
    let (Some(s), Some(&last)) = (&mut self.edit.stroke, cells.last()) else { return };
    let state = s.state;
    s.cells.extend(&cells);
    self.session.edit(cells.into_iter().map(|c| (c, state)).collect());
    self.cells_changed();
    self.edit.drawn = Some((last, state, self.session.frame().seq));
  }

  /// The pencil lifted: what it drew is a step.
  pub(super) fn pen_up(&mut self) {
    if let Some(s) = self.edit.stroke.take() {
      self.stepped(Did::Drew { cells: s.cells.len() as u64, state: s.state }, s.before, self.session.keep());
    }
  }

  /// A step done, from the universe before it to the one after it.
  fn stepped(&mut self, did: Did, before: Kept, after: Kept) {
    self.edit.landed.push_back(after.clone());
    self.edit.steps.add(did, before, after);
    self.chrome_dirty = true;
  }

  /// What held the pencil down was let go of, or another key: the stroke ends with its own.
  pub(super) fn let_go(&mut self, enter: bool, shift: bool) {
    if self.edit.stroke.as_ref().is_some_and(|s| s.by == By::Enter && enter || s.by == By::Shift && shift) {
      self.pen_up();
    }
  }

  /// The cells were changed by a hand: what was read of them is of before.
  pub(super) fn cells_changed(&mut self) {
    self.edit.count += 1;
    self.edit.edited = true;
    self.edit.drawn = None;
    self.under_cursor = None;
    self.empty_since = None;
    self.bbox_of = None;
    self.chrome_dirty = true;
  }

  /// A step: the universe kept before the edits `f` sends, and after them.
  fn step(&mut self, did: Did, f: impl FnOnce(&Session)) {
    self.stop_measuring();
    let before = self.session.keep();
    f(&self.session);
    let after = self.session.keep();
    self.stepped(did, before, after);
    self.cells_changed();
  }

  // ---- back and forward ---------------------------------------------------------------------------------------------------

  /// The step done last taken back, or the one taken back last done again.
  fn step_back(&mut self, again: bool) -> bool {
    let steps = &mut self.edit.steps;
    let Some(s) = (if again { steps.redo() } else { steps.undo() }) else { return false };
    let (did, to) = (s.did, if again { s.after.clone() } else { s.before.clone() });
    self.stop_measuring();
    let was = self.session.status().generation;
    self.session.go_to(&to);
    self.edit.landed.push_back(to.clone());
    self.long = None;
    self.clear_work();
    self.cells_changed();
    // (a run goes back with it: what the light and the figures say of what changed begins anew there)
    let goes = to.generation().filter(|&g| g != was);
    if goes.is_some() {
      self.epoch += 1;
      self.unmeasured = None;
    }
    let at = goes.map_or(String::new(), |g| format!("; the universe is at generation {}", values::group(g)));
    self.message = Some(Message::Note(if again { About::Redone } else { About::Undone }, format!("{}{at}.", did.words())));
    true
  }

  // ---- the selection ------------------------------------------------------------------------------------------------------

  /// The box of the live cells selected.
  fn select_all(&mut self) -> bool {
    match self.session.try_read(|u| u.bounding_box()) {
      Ok(Some(b)) => {
        self.selected = Some(b);
        if matches!(self.edit.tool, Some(Tool::Select { .. })) {
          self.edit.tool = None;
        }
        self.learn_turns();
        true
      }
      Ok(None) => {
        self.refuse(Refusal::Empty { asked: "Not selected".into() });
        false
      }
      Err(e) => {
        self.session_stopped(&e.0);
        false
      }
    }
  }

  /// Every cell of the selection dead; with none and the pencil in hand, the cell under the cursor.
  fn clear_selected(&mut self) {
    let r = match (self.selected, self.cursor) {
      (Some(r), _) => r,
      (None, Some((x, y))) => Rect::new(x, y, 1, 1),
      _ => return,
    };
    let did = if self.selected.is_some() { Did::Cleared { w: r.w, h: r.h } } else { Did::Drew { cells: 1, state: 0 } };
    self.step(did, |s| s.clear_rect(r));
  }

  /// Whether a rectangle is of too many cells to be read whole; said.
  fn too_many(&mut self, r: Rect, tag: &'static str) -> bool {
    let many = r.w.checked_mul(r.h).is_none_or(|n| n > MOST_CELLS);
    if many {
      let why = format!("the selection is {} cells, and {} are read at the most", size_words(r.w, r.h), values::group(MOST_CELLS));
      self.refuse(Refusal::NotDone { tag, what: String::new(), why, next: "Select less, or save the pattern as a file [file.save]".into() });
    }
    many
  }

  /// The selection to the clipboard, as RLE with its rule: read between two strides, written beside the run.
  fn copy_selected(&mut self) -> bool {
    let Some(r) = self.selected else { return false };
    if self.too_many(r, "Not copied") {
      return false;
    }
    let (s, rule, two) = (self.session.clone(), self.rule_in_files(), self.doc.rule.states() == 2);
    let job = Job::spawn(&self.visuals.wake, "a copy", move |_| {
      let g = s.try_read(move |u| {
        let mut g = Grid::new(r.w as usize, r.h as usize);
        u.read_region(r, &mut g.cells);
        g
      })?;
      Ok((ghl::io::write_rle(&g, &rule, two), g.population()))
    });
    self.edit.copying = Some((job, r));
    true
  }

  fn copied(&mut self, r: Result<(String, usize), ghl::live::Stopped>, of: Rect) {
    match r {
      Ok((text, live)) => {
        self.requests.push(Request::Copy(text));
        let live = if live == 1 { "1 of them lives".to_string() } else { format!("{} of them live", values::group(live as u64)) };
        self.message = Some(Message::Note(About::Copied, format!("{} cells, {live}.", size_words(of.w, of.h))));
        self.chrome_dirty = true;
      }
      Err(e) => self.session_stopped(&e.0),
    }
  }

  // ---- a pattern in hand --------------------------------------------------------------------------------------------------

  /// The clipboard's text, where the universe asked for it: whether it did.
  pub(super) fn clipboard(&mut self, t: &str) -> bool {
    if !std::mem::take(&mut self.edit.asked) {
      return false;
    }
    let (rule, states) = (self.doc.rule.name().to_string(), self.doc.rule.states());
    if t.len() <= SHORT_TEXT {
      self.clipped(pattern_of(t, &rule, states));
    } else {
      let t = t.to_string();
      self.edit.taking = Some(Job::spawn(&self.visuals.wake, "the clipboard's pattern", move |_| pattern_of(&t, &rule, states)));
    }
    true
  }

  fn clipped(&mut self, r: Result<Grid, Refusal>) {
    match r {
      Ok(g) => self.take_pattern(g),
      Err(r) => self.refuse(r),
    }
  }

  /// A pattern in hand, its corner at the cursor.
  fn take_pattern(&mut self, g: Grid) {
    self.edit.clips += 1;
    let c = Clip { id: self.edit.clips, grid: Arc::new(g) };
    self.take_in_hand(|_| Tool::Paste(c));
  }

  // ---- turning ------------------------------------------------------------------------------------------------------------

  /// How the rule's states turn, read out of its table on a thread of its own the first time something is there to be turned: that takes up to
  /// a second for a rule of 32 states.
  fn learn_turns(&mut self) {
    if self.edit.learnt || self.edit.learning.is_some() {
      return;
    }
    let rule = self.doc.rule.clone();
    self.edit.learning = Some(Job::spawn(&self.visuals.wake, "how the rule's states turn", move |_| {
      for (_, t) in turn::KEYED {
        // (the answer stays with the rule)
        let _ = rule.turned(t);
      }
    }));
  }

  /// What is in hand turned, or else the selection.
  fn turn(&mut self, t: Turn) -> bool {
    if !self.edit.learnt {
      self.learn_turns();
      self.edit.waits = Some(t);
      return true;
    }
    let map = match self.doc.rule.turned(t) {
      Ok(m) => m,
      Err(why) => {
        self.refuse(Refusal::NotDone { tag: "Not turned", what: String::new(), why, next: "The cells are as they were".into() });
        return false;
      }
    };
    if let Some(Tool::Paste(c)) = &self.edit.tool {
      let g = c.grid.clone();
      let said = turn::apart(t, &map, &g);
      self.take_pattern(turn::grid(&g, t, &map.states));
      self.say_apart(said);
      return true;
    }
    let Some(r) = self.selected else { return false };
    if self.too_many(r, "Not turned") {
      return false;
    }
    let place = turn::place(r, t);
    if !within(place) {
      self.past_the_edge("Not turned", "Turn a selection farther from the edge");
      return false;
    }
    self.stop_measuring();
    let s = self.session.clone();
    let job = Job::spawn(&self.visuals.wake, "a turn", move |_| {
      // (in the queue's order with nothing between them: whoever edits next waits for this to land, `App::land_turn`)
      let before = s.keep();
      let said = s.try_with(move |u| {
        let mut g = Grid::new(r.w as usize, r.h as usize);
        u.read_region(r, &mut g.cells);
        let to = turn::grid(&g, t, &map.states);
        let there = |x: i64, y: i64| {
          let (i, j) = (x - place.x, y - place.y);
          i >= 0 && j >= 0 && (i as usize) < to.w && (j as usize) < to.h && to.get(i as usize, j as usize) != 0
        };
        let at = |r: Rect, g: &Grid, i: usize| (r.x + (i % g.w) as i64, r.y + (i / g.w) as i64);
        // what it leaves, but for what it comes to lie on; then itself
        let mut cells: Vec<((i64, i64), u8)> = g.cells.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, _)| at(r, &g, i)).filter(|&(x, y)| !there(x, y)).map(|c| (c, 0)).collect();
        cells.extend(to.cells.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, &s)| (at(place, &to, i), s)));
        u.set_cells(&cells);
        turn::apart(t, &map, &g)
      })?;
      Ok((before, s.keep(), said))
    });
    self.edit.turning = Some(Turning { job, did: Did::Turned { w: r.w, h: r.h, turn: t }, place });
    true
  }

  /// The turn under way landed: a step like any other.
  fn turned(&mut self, did: Did, place: Rect, r: Result<Whole, ghl::live::Stopped>) {
    match r {
      Ok((before, after, said)) => {
        self.stepped(did, before, after);
        self.selected = Some(place);
        self.cells_changed();
        self.say_apart(said);
      }
      Err(e) => self.session_stopped(&e.0),
    }
  }

  fn say_apart(&mut self, said: Option<String>) {
    if let Some(t) = said {
      self.message = Some(Message::Note(About::Turned, format!("{t}.")));
      self.chrome_dirty = true;
    }
  }

  /// A turn under way waited for: the next edit is one of the cells as it leaves them. (It takes the session's thread some milliseconds.)
  pub(super) fn land_turn(&mut self) {
    if let Some(t) = self.edit.turning.take() {
      if let Some(r) = t.job.wait() {
        self.turned(t.did, t.place, r);
      }
    }
  }

  // ---- the pointer --------------------------------------------------------------------------------------------------------

  /// The commands for what is in hand, or selected: the first of those the right button offers over the universe.
  pub(super) fn edits_first(&self) -> &'static [&'static str] {
    match self.edit.tool {
      Some(Tool::Draw) => &["edit.take", "edit.state", "edit.draw", "edit.undo"],
      Some(Tool::Paste(_)) => &["edit.set", "edit.turn-right", "edit.turn-left", "edit.mirror-x", "edit.mirror-y"],
      _ if self.selected.is_some() => &["edit.copy", "edit.clear", "edit.turn-right", "edit.turn-left", "edit.mirror-x", "edit.mirror-y", "edit.select"],
      _ => &[],
    }
  }

  /// The pointer's button went down over a cell, with something in hand.
  pub(super) fn hand_presses(&mut self, at: (i64, i64)) {
    // (put away since the window was built: then the press is nobody's)
    if self.edit.tool.is_none() {
      return;
    }
    self.edit.pressed = true;
    if let Err(why) = self.can_edit("edit.set") {
      self.refuse(Refusal::NotDone { tag: "Not set down", what: String::new(), why, next: "Leave that first (Esc)".into() });
      return;
    }
    self.land_turn();
    self.focus = Focus::Universe;
    self.cursor = Some(at);
    self.chrome_dirty = true;
    match self.edit.tool {
      Some(Tool::Draw) => {
        self.pen_up();
        self.pen_down(By::Pointer);
      }
      Some(Tool::Select { .. }) => {
        self.edit.tool = Some(Tool::Select { fixed: at });
        self.hand_keeps_up();
      }
      Some(Tool::Paste(_)) => {
        self.set_down();
      }
      None => {}
    }
  }

  /// Whether the pointer's button is down for what is in hand, or was in hand as it went down.
  pub(super) fn hand_pressed(&self) -> bool {
    self.edit.pressed
  }

  /// The pointer went to a cell with its button down.
  pub(super) fn hand_drags(&mut self, at: (i64, i64)) {
    if !self.edit.pressed {
      return;
    }
    if let Some(from) = self.cursor.filter(|&c| c != at && matches!(self.edit.tool, Some(Tool::Draw | Tool::Select { .. }))) {
      self.cursor = Some(at);
      self.drawn_along(from);
      self.hand_keeps_up();
      self.chrome_dirty = true;
    }
  }

  /// The pointer's button was let go of: a stroke ends, and a rectangle dragged is selected.
  pub(super) fn hand_lets_go(&mut self) {
    if !std::mem::take(&mut self.edit.pressed) {
      return;
    }
    if self.edit.stroke.as_ref().is_some_and(|s| s.by == By::Pointer) {
      self.pen_up();
    }
    if let (Some(Tool::Select { fixed }), Some(at)) = (&self.edit.tool, self.cursor) {
      if *fixed != at {
        self.edit.tool = None;
        self.chrome_dirty = true;
      }
    }
  }

  /// The pointer is over another cell: a pattern in hand goes with it.
  pub(super) fn hand_hovers(&mut self, at: (i64, i64)) {
    if matches!(self.edit.tool, Some(Tool::Paste(_))) && self.cursor != Some(at) {
      self.cursor = Some(at);
      self.chrome_dirty = true;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// spec: edit.draw
  #[test]
  fn a_line_has_every_cell_between_its_ends_and_each_once() {
    for to in [(5, 0), (-5, 0), (0, 7), (0, -7), (9, 4), (-9, 4), (9, -4), (-9, -4), (3, 11), (6, 6), (-1, 1), (1, 0)] {
      let l = line((10, -20), (10 + to.0, -20 + to.1));
      assert_eq!(l.len() as i64, to.0.abs().max(to.1.abs()), "{to:?}");
      assert_eq!(l.last(), Some(&(10 + to.0, -20 + to.1)));
      let mut from = (10, -20);
      for c in l {
        assert!((c.0 - from.0).abs() <= 1 && (c.1 - from.1).abs() <= 1 && c != from, "{to:?}: {from:?} {c:?}");
        // (never more than half a cell off the straight line)
        let off = (c.0 - 10) * to.1 - (c.1 + 20) * to.0;
        assert!(2 * off.abs() <= to.0.abs().max(to.1.abs()), "{to:?}: {c:?} is {off} off");
        from = c;
      }
    }
    assert!(line((3, 3), (3, 3)).is_empty());
    assert_eq!(line((0, 0), (1 << 40, 5)), [(1 << 40, 5)], "too far apart to be one");
  }

  /// spec: edit.select
  #[test]
  fn a_rectangle_has_both_its_corners_in_it() {
    assert_eq!(between((3, 9), (3, 9)), Rect::new(3, 9, 1, 1));
    assert_eq!((between((3, 9), (-2, 12)), between((-2, 12), (3, 9))), (Rect::new(-2, 9, 6, 4), Rect::new(-2, 9, 6, 4)));
  }

  /// spec: edit.paste
  #[test]
  fn a_clipboards_text_is_a_pattern_of_the_rule_or_says_why_it_is_none() {
    let g = pattern_of("#C x\nx = 3, y = 2, rule = B3/S23\nobo$b2o!\n", "B3/S23", 2).unwrap();
    assert_eq!((g.w, g.h, &g.cells[..]), (3, 2, &[1u8, 0, 1, 0, 1, 1][..]));
    let why = |t: &str| pattern_of(t, "B3/S23", 2).err().map(|r| r.stopped()).unwrap_or_default();
    assert_eq!(why("  \n"), "the clipboard holds no text");
    assert!(why("Dear all,\n").contains("is no pattern"));
    assert!(why("x = 3, y = 1\n3b!").contains("no cell"));
    assert!(why("x = 3, y = 1\n3z!").contains("line 2"), "{}", why("x = 3, y = 1\n3z!"));
    assert_eq!(why("x = 1, y = 1, rule = Hutton32b\nI!"), "its cells use 10 states of Hutton32b, and B3/S23 has 2");
    assert!(why("x = 100000, y = 100000\no!").contains("100,000 × 100,000"));
  }
}
