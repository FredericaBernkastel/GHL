//! Reading a visual's marks, and picking what they stand for (ui/spec.html, Visuals, in general:
//! what every visual has). One mark is read at a time: the one under the pointer, or, with the keys,
//! the one under the visual's own cursor, which the arrows take from mark to mark while the visual
//! has the focus (`vis.hover`). Enter, or a click, picks the thing the mark stands for, and the same
//! thing is marked in the viewport and in every other visual that draws it (`vis.cross`).
//!
//! What a mark is, and what it reads, the visual itself says: it is asked of its drawing
//! ([`crate::compose::vis::asked`]), anew whenever its data, its place or its step changes.

use std::{collections::HashMap, sync::Arc};

use egui::{pos2, Pos2, Rect};

use super::{
  visuals::{Got, VisDraw},
  App, Focus, Refusal,
};
use crate::{
  board::Lock,
  compose::{
    chrome::Face,
    vis::{
      self,
      marks::{Ask, Mark, Over, Picks, Reads, Thing, Tip},
      Light, Pen,
    },
  },
  keys::{Dir, Key, Mods, Press},
  layout::{PanelBox, PanelId, Shown},
  vis::VisId,
};

/// The mark read now.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
  pub vis: VisId,
  pub mark: Mark,
  /// by the visual's own cursor, and not by the pointer
  pub keys: bool,
}

/// Where a visual's own cursor is: the mark it was on, from the corner of the visual's body, which
/// of the drawing's groups it is of, and what it stands for. `shown`: the arrows brought it there, and
/// its mark is read; one a click left says only where the arrows go on from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Kept {
  rect: Rect,
  group: usize,
  thing: Option<Thing>,
  shown: bool,
}

/// What an answer was of: the visual as it was drawn, and what it was asked. The same again has the
/// same answer.
#[derive(Clone, PartialEq)]
struct Asked {
  vis: VisId,
  ask: Ask,
  rect: Rect,
  step: usize,
  still: bool,
  corner: bool,
  got: [usize; 4],
  /// the generation of Lanes' dispatch, which plays on with the time; and how far behind the viewport
  /// it says it is
  plays: usize,
  behind: Option<f64>,
  /// the cell Transitions is about, and the generation of the rows its word's cells take
  taken: Option<(u64, i64, i64, usize)>,
  /// what was changed of its settings
  own: crate::vis_set::Own,
  rule: String,
  scale: f32,
}

/// The marks read as the app keeps them.
#[derive(Default)]
pub struct Marks {
  /// the visual's panel the pointer is over, as the chrome sees it, and where on it (in the points of
  /// the window it is in)
  pub at: Option<(PanelId, Pos2)>,
  /// the keys were at a visual's cursor since the pointer last moved: its mark is the one read
  keys: bool,
  cursors: HashMap<VisId, Kept>,
  pub read: Option<Read>,
  asked: Option<Asked>,
  /// how many drawings were asked (a test holds that a reading that stands asks none)
  pub asks: u64,
  /// the visuals' faces as the chrome last made them, for the pixels a point they were made for: what
  /// a visual is laid out with
  faces: Option<(f32, Arc<Vec<Face>>)>,
  /// the things picked, and where the cell cursor was as a node was: put elsewhere, the node under it is
  /// the one looked at again
  pub picks: Picks,
  pub node_from: Option<(i64, i64)>,
  /// where Network draws the word's cells over the network, and in what panel, at which step and for
  /// what rule it was so, and whether the word had a next generation there
  pub word_row: Option<(WordRowOf, Option<Rect>)>,
}

/// What the place of Network's cells of the word turns on: its panel, its step, the rule, whether the
/// word had a next generation, and the visual's own settings.
type WordRowOf = (Rect, usize, String, bool, crate::vis_set::Own);

/// What a visual's data are, told apart by the allocations they are in.
fn told_apart(g: Option<&Got>) -> [usize; 2] {
  let ptr = |a: &Arc<dyn std::any::Any + Send + Sync>| Arc::as_ptr(a) as *const u8 as usize;
  g.map_or([0, 0], |g| [ptr(&g.data), g.derived.as_ref().map_or(0, ptr)])
}

/// Whether a visual draws a thing by itself, not by the cells it lies on: a gate's wires, a tile's
/// dot, a cell's fibre.
pub fn draws(v: VisId, t: Thing) -> bool {
  match t {
    Thing::Gate(_) => matches!(v, VisId::Network | VisId::WireShare),
    Thing::Tile(..) => v == VisId::Tiles,
    Thing::Node(..) => matches!(v, VisId::MemoEntry | VisId::MemoTable | VisId::Floor),
    Thing::Level(_) => matches!(v, VisId::MemoTable | VisId::Learning | VisId::Waves),
    Thing::Cell(..) => matches!(v, VisId::Paths | VisId::TableLoads),
    Thing::Case(_) => matches!(v, VisId::Suite | VisId::XlRatio | VisId::XlRate),
    Thing::Switch(_) => false,
  }
}

impl App {
  /// Whether the visuals' faces are wanted of the chrome: none were given yet, or those of another
  /// scale.
  pub fn wants_faces(&self) -> bool {
    self.marks.faces.as_ref().is_none_or(|f| f.0 != self.scale)
  }
  /// The faces of a build of the chrome.
  pub fn take_faces(&mut self, faces: &[Face]) {
    self.marks.faces = Some((self.scale, Arc::new(faces.to_vec())));
  }

  /// The panel a visual is drawn in, wherever it is.
  fn box_of(&self, v: VisId) -> Option<PanelBox> {
    let id = PanelId::Vis(v);
    let shows = |b: &&PanelBox| b.id == id && b.seen();
    self.layout.there().iter().find(shows).filter(|b| b.shown == Shown::Undocked || !self.hidden(id)).copied()
  }

  /// A visual as it is drawn now, where it is.
  fn drawn_now(&self, v: VisId) -> Option<VisDraw> {
    self.box_of(v).and_then(|b| self.visual_draw(&b)).filter(|d| d.got.is_some())
  }

  /// Ask a visual of its marks.
  fn ask_visual(&mut self, d: &VisDraw, ask: Ask) -> Option<Mark> {
    let (_, faces) = self.marks.faces.clone()?;
    let pics = self.vis_pics();
    let palette = super::palette_of(&self.doc.rule);
    let mut pen = Pen::new(&faces, self.scale, [1024.0, 1024.0], pics.as_deref(), Light::NONE, self.now, &palette);
    self.marks.asks += 1;
    vis::asked(&mut pen, d, ask)
  }

  /// Whether a visual's marks can be read now: no window or line of the program's has the keys and
  /// the pointer, and nothing is in the pointer's hand.
  fn may_read(&self) -> bool {
    self.marks.faces.is_some()
      && !self.clean
      && !self.card
      && self.saver.is_none()
      && self.palette.is_none()
      && self.drag.is_none()
      && self.aim.is_none()
      && self.moving.is_none()
  }

  /// The visual with the focus.
  pub(super) fn visual_focused(&self) -> Option<VisId> {
    match self.focus {
      Focus::Panel(id @ PanelId::Vis(v)) if !self.put_away(id) => Some(v),
      _ => None,
    }
  }

  /// The visual whose marks are being read, by the pointer or the keys: its terms are underlined.
  pub fn reading_visual(&self) -> Option<VisId> {
    let pointed = self.marks.at.and_then(|(id, _)| match id {
      PanelId::Vis(v) => Some(v),
      _ => None,
    });
    if !self.may_read() {
      return None;
    }
    pointed.filter(|_| !self.marks.keys && !self.settings.pointer_off).or(self.visual_focused())
  }

  /// The mark read, found again where what it is of has changed: what the pointer is on, else what
  /// the focused visual's cursor is on.
  pub(super) fn read_marks(&mut self) {
    let asked = self.reading_visual().and_then(|v| {
      let d = self.drawn_now(v)?;
      let at = self.marks.at.filter(|(id, _)| *id == PanelId::Vis(v) && !self.marks.keys && !self.settings.pointer_off);
      let ask = match at {
        Some((_, p)) => Ask::At(p),
        None => {
          let k = self.marks.cursors.get(&v).filter(|k| k.shown)?;
          Ask::Again { rect: k.rect.translate(vis::body(d.rect, d.step).min.to_vec2()), group: k.group, thing: k.thing }
        }
      };
      let plays = d.got.as_ref().and_then(|g| g.data.downcast_ref::<super::vis_lanes::LanesData>().map(|l| vis::lanes::shown_at(self.now, l, g, self.lanes_speed()))).unwrap_or(0);
      let ([a, b], [c, e]) = (told_apart(d.got.as_ref()), told_apart(d.also.as_ref()));
      let key = Asked {
        vis: v,
        ask,
        rect: d.rect,
        step: d.step,
        still: d.still,
        corner: d.corner.is_some(),
        got: [a, b, c, e],
        plays,
        behind: d.behind,
        taken: d.taken.as_ref().map(|t| (t.generation, t.x0, t.y, t.cell)),
        own: d.own.clone(),
        rule: self.doc.rule.name().to_string(),
        scale: self.scale,
      };
      Some((key, d))
    });
    let Some((key, d)) = asked else {
      self.marks.asked = None;
      self.read_is(None);
      return;
    };
    if self.marks.asked.as_ref() == Some(&key) {
      return;
    }
    let (v, keys) = (key.vis, matches!(key.ask, Ask::Again { .. }));
    let mark = self.ask_visual(&d, key.ask.clone());
    self.marks.asked = Some(key);
    if let (true, Some(m)) = (keys, &mark) {
      self.keep_cursor(v, &d, m, true);
    }
    self.read_is(mark.map(|mark| Read { vis: v, mark, keys }));
  }

  /// Where Network, on the board, draws the word's cells over the network (`App::word_lead`): asked
  /// of its drawing when its panel, its step or the rule changes.
  pub(super) fn place_word_row(&mut self) {
    let id = PanelId::Vis(VisId::Network);
    let open = self.layout.panel(id).is_some_and(|b| b.shown == Shown::Open) && !self.clean && !self.hidden(id);
    let Some(d) = open.then(|| self.drawn_now(VisId::Network)).flatten() else {
      self.marks.word_row = None;
      return;
    };
    let next = d.got.as_ref().and_then(|g| g.data.downcast_ref::<crate::vis::WordData>()).is_some_and(|d| !d.next.is_empty());
    let key = (d.rect, d.step, self.doc.rule.name().to_string(), next, d.own.clone());
    if self.marks.word_row.as_ref().is_some_and(|w| w.0 == key) {
      return;
    }
    let Some((_, faces)) = self.marks.faces.clone() else { return };
    let pics = self.vis_pics();
    let palette = super::palette_of(&self.doc.rule);
    let mut pen = Pen::new(&faces, self.scale, [1024.0, 1024.0], pics.as_deref(), Light::NONE, self.now, &palette);
    pen.ask(Ask::At(pos2(-1e6, -1e6)));
    vis::draw_body(&mut pen, &d);
    self.marks.word_row = Some((key, pen.word_at));
  }

  /// The mark read is this now. The chrome is built again where it says so itself: a node for a
  /// reader of the screen, the pointer's shape, the probe's panel; not for a value that moves on.
  fn read_is(&mut self, r: Option<Read>) {
    let says = |r: &Option<Read>| r.as_ref().map(|r| (r.vis, r.mark.reading.name.clone(), r.mark.thing, r.keys));
    if says(&self.marks.read) != says(&r) {
      self.chrome_dirty = true;
    }
    self.marks.read = r;
  }

  fn keep_cursor(&mut self, v: VisId, d: &VisDraw, m: &Mark, shown: bool) {
    let from = vis::body(d.rect, d.step).min.to_vec2();
    self.marks.cursors.insert(v, Kept { rect: m.rect.translate(-from), group: m.group, thing: m.thing, shown });
  }

  /// The pointer is over a visual's panel at a point of its window, or over none, as the chrome sees
  /// it: what is over the panel (a menu, a tip's own window) has the pointer in its place.
  pub(super) fn pointer_on(&mut self, at: Option<(PanelId, Pos2)>) {
    if at != self.marks.at {
      self.marks.at = at;
      self.marks.keys = false;
    }
  }

  // ---- the keys -----------------------------------------------------------------------------------

  /// A key of a visual's own while it has the focus: the arrows from mark to mark (with Shift, each
  /// that has its turn that way), Enter to pick.
  pub(super) fn visual_key(&mut self, p: Press) -> bool {
    let turn = p.mods == Mods { shift: true, ..Mods::NONE } && Dir::of(p.key).is_some();
    let Some(v) = self.visual_focused().filter(|_| (p.mods == Mods::NONE || turn) && self.group.is_none()) else { return false };
    match (Dir::of(p.key), p.key) {
      (Some(d), _) => {
        self.mark_next(v, d, turn);
        true
      }
      (None, Key::Enter) => {
        self.pick_read();
        true
      }
      _ => false,
    }
  }

  /// The visual's cursor to the next mark that way: from the one read there, or, with none, in from
  /// the opposite side; the nearest, or (`turn`) the very next of all, however far beside. Where
  /// nothing lies that way it stays.
  pub(super) fn mark_next(&mut self, v: VisId, dir: Dir, turn: bool) -> bool {
    if !self.may_read() {
      return false;
    }
    let Some(d) = self.drawn_now(v) else { return false };
    let b = vis::body(d.rect, d.step);
    let read = self.marks.read.as_ref().filter(|r| r.vis == v).map(|r| (r.mark.rect, Some(r.mark.group)));
    let kept = self.marks.cursors.get(&v).map(|k| (k.rect.translate(b.min.to_vec2()), Some(k.group)));
    let (from, group) = read.or(kept).unwrap_or_else(|| (entry(d.rect, dir), None));
    let next = self.ask_visual(&d, if turn { Ask::Turn { from, group, dir } } else { Ask::Next { from, group, dir } });
    self.marks.keys = true;
    self.marks.asked = None;
    if let Some(m) = next {
      self.keep_cursor(v, &d, &m, true);
      self.read_is(Some(Read { vis: v, mark: m, keys: true }));
      return true;
    }
    // (the pointer had read it: the keys go on from there)
    if let Some(m) = self.marks.read.as_ref().filter(|r| r.vis == v).map(|r| r.mark.clone()) {
      self.keep_cursor(v, &d, &m, true);
    }
    false
  }

  /// Esc: the visual's cursor put away, or a thing picked let go. Whether there was one.
  pub(super) fn marks_escape(&mut self) -> bool {
    if let Some(v) = self.visual_focused() {
      if self.marks.cursors.remove(&v).is_some_and(|k| k.shown) {
        self.marks.keys = false;
        self.marks.asked = None;
        return true;
      }
    }
    if self.selected.take().is_some() {
      return true;
    }
    self.marks.picks.gate.take().is_some() || self.marks.picks.node.take().is_some() || self.marks.picks.case.take().is_some()
  }

  // ---- picking ------------------------------------------------------------------------------------

  /// A click on a visual at a point: what the mark there stands for is picked. A click where there is
  /// none, or on one that stands for nothing of the universe or the rule, only gives the focus.
  pub(super) fn pick_at(&mut self, id: PanelId, at: Pos2) {
    let PanelId::Vis(v) = id else { return };
    if !self.may_read() {
      return;
    }
    let Some(d) = self.drawn_now(v) else { return };
    if let Some(m) = self.ask_visual(&d, Ask::At(at)) {
      // (the arrows go on from there)
      self.keep_cursor(v, &d, &m, false);
      match m.thing {
        // (a click picks a case, and one on the case picked opens its pattern)
        Some(Thing::Case(k)) if self.marks.picks.has(Thing::Case(k)) => {
          self.open_case(k);
        }
        Some(t) => self.pick_in(v, t),
        None => {}
      }
    }
  }

  /// Enter: what the mark read stands for is picked.
  pub(super) fn pick_read(&mut self) -> bool {
    let of = |v: Option<VisId>| v.map_or("a visual", VisId::name);
    let Some(r) = self.marks.read.clone() else {
      self.refuse(Refusal::Unavailable {
        asked: "Nothing picked".into(),
        why: format!("no mark of {} is read", of(self.visual_focused())),
        next: "The arrows go from mark to mark; Enter picks what one stands for".into(),
      });
      return false;
    };
    match r.mark.thing {
      // (Enter opens a case's pattern: `visres.case`)
      Some(Thing::Case(k)) => self.open_case(k),
      Some(t) => {
        self.pick_in(r.vis, t);
        true
      }
      None => {
        self.refuse(Refusal::Unavailable {
          asked: format!("Not picked: {}", r.mark.reading.value),
          why: "it stands for no cell, tile, gate, node or case".into(),
          next: "A mark that does, picked, is marked in the viewport and in every other visual that draws it".into(),
        });
        false
      }
    }
  }

  /// A thing picked in a visual: an entry of its legend shows or hides what it names, there alone.
  fn pick_in(&mut self, v: VisId, t: Thing) {
    if self.printed(v) && !matches!(t, Thing::Case(_) | Thing::Switch(_)) {
      let what = match t {
        Thing::Gate(_) => "a gate of the paper's network",
        Thing::Node(..) => "a node of the paper's quadtree",
        Thing::Level(_) => "a level of the paper's quadtree",
        _ => "it lies in the paper's universe",
      };
      self.refuse(Refusal::Unavailable {
        asked: format!("Not picked in {}", v.name()),
        why: format!("{what}, not in the one on screen"),
        next: "F P brings the live visual back, whose marks can be picked".into(),
      });
      return;
    }
    let Thing::Switch(key) = t else { return self.pick(t) };
    if let Some(d) = crate::vis_set::of(v).into_iter().find(|d| d.key == key) {
      let on = self.settings.vis.get(v, d);
      self.settings.vis.set(v, d, 1 - on);
      self.chrome_dirty = true;
    }
  }

  /// A thing picked: a cell has the viewport's cursor, a tile is selected, a gate is the one every
  /// visual of the network marks, a node the one the memo's visuals follow and mark, a case the one every
  /// plot of the logs marks. Picked again, the viewport goes to it; a gate, which is nowhere, is let go, and
  /// so are a node, whose content may lie anywhere, and a case.
  pub fn pick(&mut self, t: Thing) {
    self.chrome_dirty = true;
    match t {
      Thing::Cell(x, y) if self.cursor == Some((x, y)) => self.show_cells(Lock { x, y, w: 1, h: 1 }),
      Thing::Cell(x, y) => self.cursor = Some((x, y)),
      Thing::Tile(..) if self.picks().has(t) => {
        if let Some(r) = t.cells() {
          self.show_cells(Lock::of(r));
        }
      }
      Thing::Tile(..) => self.selected = t.cells(),
      Thing::Gate(g) => self.marks.picks.gate = (self.marks.picks.gate != Some(g)).then_some(g),
      Thing::Node(l, id) => {
        self.marks.picks.node = (self.marks.picks.node != Some((l, id))).then_some((l, id));
        self.marks.node_from = self.cursor;
      }
      Thing::Level(l) => self.set_nodes_level(l),
      Thing::Case(_) if self.marks.picks.has(t) => self.marks.picks.case = None,
      Thing::Case(k) => self.marks.picks.case = Some(k),
      Thing::Switch(_) => {}
    }
  }

  /// The things picked now.
  pub fn picks(&self) -> Picks {
    Picks { cells: self.selected.filter(|r| !r.is_empty()), level: Some(self.settings.overlays.nodes_level), ..self.marks.picks }
  }

  // ---- what is drawn of it ------------------------------------------------------------------------

  /// What lies over a visual's marks: the viewport's cursor where the visual has its cell, the cells
  /// picked, the mark read; and in the others the cells that mark stands for.
  pub(super) fn over_of(&self, v: VisId) -> Over {
    let read = self.marks.read.as_ref();
    let own = read.filter(|r| r.vis == v);
    // (one as printed is of another universe: the cursor and the cells picked are not in it)
    if self.printed(v) {
      return Over { read: own.map(|r| (r.mark.rect, r.mark.framed)), ..Default::default() };
    }
    let linked = read.filter(|r| r.vis != v && !self.printed(r.vis)).and_then(|r| r.mark.thing).and_then(Thing::cells);
    Over { cursor: self.cursor_cell(), picked: self.picks().cells, read: own.map(|r| (r.mark.rect, r.mark.framed)), linked }
  }

  /// The thing read, where a visual draws it by itself: its wire, its fibre or its dot is lit.
  pub(super) fn lit_of(&self, v: VisId) -> Option<Thing> {
    // (a cell or a gate of the paper's universe is lit in the visual that has it, and in no other)
    let here = |r: &&Read| r.vis == v || !(self.printed(r.vis) || self.printed(v)) || matches!(r.mark.thing, Some(Thing::Case(_)));
    self.marks.read.as_ref().filter(here).and_then(|r| r.mark.thing).filter(|t| draws(v, *t))
  }

  /// The things picked, as a visual marks them: of one as printed, the paper's cases alone.
  pub(super) fn picks_in(&self, v: VisId) -> Picks {
    if self.printed(v) {
      Picks { case: self.marks.picks.case, ..Default::default() }
    } else {
      self.picks()
    }
  }

  /// What of the reading a window draws beside its visuals: the main one (`None`), or an undocked
  /// panel's own.
  pub fn reads(&self, window: Option<PanelId>) -> Reads {
    let Some(r) = &self.marks.read else { return Reads::default() };
    let own = |id: PanelId| {
      self.layout.there().iter().find(|b| b.id == id && (b.shown == Shown::Undocked) == (window == Some(id)) && b.seen()).filter(|b| b.shown == Shown::Undocked || !self.hidden(id))
    };
    let tip = own(PanelId::Vis(r.vis)).map(|b| {
      let window = if b.shown == Shown::Undocked { b.rect } else { Rect::from_min_max(pos2(0.0, crate::layout::STRIP), pos2(self.size.x, self.size.y)) };
      Tip { mark: r.mark.rect, reading: r.mark.reading.clone(), window }
    });
    // (at its largest the panel has a plate, and what it reads stands within that)
    let inside = |b: &PanelBox| if b.step >= PanelId::Probe.steps().len() - 1 { crate::layout::inside(b.rect) } else { b.rect };
    let probe = own(PanelId::Probe).map(|b| (Rect::from_min_max(inside(b).min + egui::vec2(0.0, PROBE_HEAD), inside(b).max), r.mark.reading.clone()));
    Reads { tip, probe }
  }

  /// What the visuals and the viewport draw of the marks, and the visuals' data as they are, noted as drawn: a frame is wanted
  /// again where they are others ([`App::stirs`]).
  pub fn drawn(&mut self) {
    self.marks_drawn = self.marks_now();
    self.visuals.news_drawn = self.visuals.got.news();
  }
  pub(super) fn marks_now(&self) -> MarksDrawn {
    (self.marks.read.clone(), self.picks(), self.cursor_cell(), self.reading_visual())
  }
}

/// What was drawn of the marks: the one read, the things picked, the cell under the cursor, the
/// visual whose terms are underlined.
pub type MarksDrawn = (Option<Read>, Picks, Option<(i64, i64)>, Option<VisId>);

/// Where an arrow comes in from while a visual has no mark read: the whole of the side of its panel
/// `b` that the arrow comes from, so that a mark is met however far along that side it lies.
pub fn entry(b: Rect, dir: Dir) -> Rect {
  let (l, r, t, d) = (b.min.x - 1.0, b.max.x + 1.0, b.min.y - 1.0, b.max.y + 1.0);
  match dir {
    Dir::Right => Rect::from_min_max(pos2(l, b.min.y), pos2(l, b.max.y)),
    Dir::Left => Rect::from_min_max(pos2(r, b.min.y), pos2(r, b.max.y)),
    Dir::Down => Rect::from_min_max(pos2(b.min.x, t), pos2(b.max.x, t)),
    Dir::Up => Rect::from_min_max(pos2(b.min.x, d), pos2(b.max.x, d)),
  }
}

/// The head of the probe's panel, which its readings stand under.
const PROBE_HEAD: f32 = 26.0;
