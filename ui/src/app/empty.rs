//! A visual with nothing to show (ui/spec.html, vis.nodata): whether it has, and if not, why, what
//! would fill it, and the instrument it stands as meanwhile. Both are asked of every visual by name:
//! one added to [`VisId`] does not compile until it says when it is empty and what it is without its
//! data.

use super::{
  probe::RACED,
  rest::Stir,
  vis_eng::{CellsData, CellsKept, EventsData, RunLog},
  vis_film::FILM_FROM,
  vis_lanes::LanesData,
  vis_memo::{NodeData, StepData, TableData},
  vis_race::SesData,
  App, Asked,
};
use crate::{
  layout::PanelId,
  nodata::{Fill, NoData},
  vis::{ViewData, VisId, WordData},
};

/// How long a visual waits for its first data before it says that it waits: they are there within a
/// frame or two of its opening, and words that come and go in that time are a flicker.
pub(super) const SAYS_IT_WAITS: f64 = 0.25;
const _: () = assert!(SAYS_IT_WAITS < super::rest::ATTENTION);

/// How long the window has shown none of the pattern's cells, with their box all round it, before it says so (seconds): what only passes
/// through it, the gliders of a gun's stream, leaves it empty for moments at a time.
pub(super) const SAYS_EMPTY: f64 = 1.0;
const _: () = assert!(SAYS_EMPTY < super::rest::LONGEST);

/// A visual with nothing to show, as the chrome and the renderer draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct Empty {
  pub why: NoData,
  /// the key that does what its control does
  pub key: Option<String>,
  pub unlit: Unlit,
}

/// A view with no live cell in it (`view.lost`), as the chrome says it under the reticle in what no panel covers: the words and the
/// control of a visual with nothing to show. How far off the pattern is changes as it runs: the renderer writes that ([`Lost::far`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Nothing {
  pub why: NoData,
  /// the key that does what its control does
  pub key: Option<String>,
  /// where the reticle is, or would be if the universe had the focus, and how far out it reaches, in points
  pub about: (egui::Pos2, f32),
}

/// Why the view has no live cell in it, and where the pattern is, where there is one ([`App::lost`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
  pub why: NoData,
  /// the direction and the distance in cells, a sentence
  pub far: Option<String>,
}

/// The two axes of a chart without its data: the words at their ends, and their ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
  pub across: &'static str,
  pub up: &'static str,
  pub xs: &'static [Tick],
  pub ys: &'static [Tick],
}

/// A tick of an axis, as it is written: words, or a power, its exponent raised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
  Is(&'static str),
  Power(u32, u32),
}

/// What a visual is without its data: the instrument, unlit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlit {
  /// a gate network's two ends: a row a bit-plane of the cell and of each neighbour the rule reads,
  /// and of the cell one generation on
  Wires { near: Vec<&'static str>, planes: u32 },
  /// a workgroup's lanes: its window as loaded, the tile it writes back
  Lanes,
  /// a memo entry: the node in its quarters, the middle it gives; the node's side in cells
  Entry(u64),
  /// a table's slots
  Slots,
  /// a series along the run
  Chart(&'static Axes),
  /// the tiles as points, and the roots of those stepped and of those asleep
  Tiles,
  /// the corners of a rectangle of cells
  Corners,
  /// blocks of rows, a row a gate, 32 cells across
  Blocks,
  /// the cells in view, small
  Field,
  /// a column for the cell and for each neighbour the rule reads, and for what it gives
  Columns(Vec<&'static str>),
  /// a line of the run's seconds, and a list under it
  Timeline,
  /// pictures in a row
  Pictures,
  /// a bar a level
  Bars,
  /// windows side by side
  Windows,
  /// the corners of its picture: one that is only ever empty until its first data come
  Frame,
}

const DECADES: [Tick; 6] = [Tick::Is("1"), Tick::Is("10"), Tick::Is("100"), Tick::Is("1,000"), Tick::Power(10, 4), Tick::Power(10, 5)];
static STRIPS: Axes = Axes { across: "generations run", up: "strips a generation", xs: &DECADES, ys: DECADES.split_at(5).0 };
static EVENTS: Axes = Axes { across: "generations run", up: "cells evaluated a generation", xs: &DECADES, ys: &DECADES };
static LENGTHS: Axes = Axes {
  across: "generations run",
  up: "time",
  xs: &[Tick::Power(2, 10), Tick::Power(2, 12), Tick::Power(2, 14), Tick::Power(2, 16), Tick::Power(2, 18), Tick::Power(2, 20)],
  ys: &[Tick::Is("1 ms"), Tick::Is("10 ms"), Tick::Is("100 ms"), Tick::Is("1 s"), Tick::Is("10 s"), Tick::Is("100 s")],
};
static LEARNING: Axes = Axes { across: "generations run", up: "windows not found in the memo", xs: &DECADES, ys: &[Tick::Is("0 %"), Tick::Is("50 %"), Tick::Is("100 %")] };

impl App {
  /// What a visual shows in place of its data, where it has nothing to show.
  pub fn empty_of(&self, v: VisId) -> Option<Empty> {
    let why = self.no_data(v)?;
    let why = self.with_its_control(v, why);
    let key = self.key_of(&why);
    Some(Empty { why, key, unlit: self.unlit(v) })
  }

  /// The key that does what the control of a reason does, where it works: some are the viewport's own.
  fn key_of(&self, why: &NoData) -> Option<String> {
    why.fill().and_then(Fill::item).and_then(|a| self.keymap.row(a)).filter(|r| self.keymap.applies(r, self.place_of_focus())).and_then(|r| r.key.clone())
  }

  /// What the window says of a view with no live cell in it: nothing while something else has its middle (a visual, the test card, the
  /// screensaver, a pattern being opened), or the chrome is away.
  pub(super) fn nothing(&self) -> Option<Nothing> {
    let away = self.clean || self.card || self.saver.is_some() || self.opening.is_some() || self.layout.cover().is_some() || self.layout.corner.is_some();
    let why = self.lost().filter(|_| !away)?.why;
    let key = self.key_of(&why);
    let (x, y, cell) = self.reticle_px();
    let s = self.scale;
    Some(Nothing { why, key, about: (egui::pos2((x as f32 / s).round(), (y as f32 / s).round()), crate::compose::reticle::reach(cell, s).ceil()) })
  }

  /// The chrome built anew where the view has come to show no live cell, or shows some again: with no input at all.
  pub(super) fn note_nothing(&mut self) {
    let nothing = self.nothing();
    if nothing != self.nothing_said {
      self.nothing_said = nothing;
      self.chrome_dirty = true;
    }
  }

  /// The visuals on screen with nothing to show, in the panels' order.
  pub fn empties(&self) -> Vec<(VisId, Empty)> {
    self.open_visuals().into_iter().filter_map(|v| Some((v, self.empty_of(v)?))).collect()
  }

  /// Why a visual has nothing to show; `None` where it has something, or where it was opened a moment
  /// ago.
  fn no_data(&self, v: VisId) -> Option<NoData> {
    if self.printed(v) {
      return self.no_print(v);
    }
    if v == VisId::Lanes {
      if let ghl::live::GpuState::Failed(why) = &self.session.status().gpu {
        return Some(NoData::no_gpu(why));
      }
    }
    let (Some(got), _) = self.shown_of(v) else {
      if self.stopped.is_some() {
        return Some(NoData::engines_stopped());
      }
      let since = self.visuals.waits.iter().find(|w| w.0 == v)?.1;
      return (self.now - since >= SAYS_IT_WAITS).then(NoData::waiting);
    };
    let rule = &self.doc.rule;
    let word = || got.data.downcast_ref::<WordData>();
    let view = || got.data.downcast_ref::<ViewData>().and_then(|d| d.why.clone());
    let cells = || got.data.downcast_ref::<CellsData>();
    let session = || got.data.downcast_ref::<SesData>();
    let step = || got.data.downcast_ref::<StepData>().and_then(|d| d.why.clone());
    match v {
      VisId::Network | VisId::GateRows => word()?.why.clone(),
      VisId::Gate | VisId::WireShare => view(),
      VisId::TableLoads => word().filter(|d| crate::compose::vis::forms::loads(d).is_empty()).map(|_| NoData::table_too_large(rule)),
      VisId::Transitions => self.visuals.taken.as_ref().filter(|t| t.table.as_deref().is_none_or(|t| t.rows.is_empty())).map(|_| NoData::no_transitions(rule)),
      VisId::MemoEntry => got.data.downcast_ref::<NodeData>()?.why.clone(),
      VisId::MemoTable => got.data.downcast_ref::<TableData>()?.why.clone(),
      VisId::Learning | VisId::Waves => step(),
      // (at the steps of detail that are of the windows alone: at the others it has its numbers, and says of the
      // windows that there are none in their place)
      VisId::Floor => step().or_else(|| got.data.downcast_ref::<StepData>().filter(|d| d.totals()[3] == 0 && matches!(self.step_of(v), Some(1 | 2))).map(|_| NoData::none_at_floor())),
      // (with none now, there may be those of the run so far to show)
      VisId::Strips => {
        let ran = got.derived.as_ref().and_then(|k| k.downcast_ref::<CellsKept>()).is_some_and(|k| k.run.spans().next().is_some());
        cells()?.why_strips.clone().filter(|_| !ran || rule.network().is_none())
      }
      VisId::Tiles => cells()?.why.clone(),
      VisId::Selection => {
        let d = cells()?;
        match (&d.sel, d.sel_too_large) {
          (Some(_), _) => None,
          (None, Some(r)) => Some(NoData::selection_too_large(r.w, r.h)),
          (None, None) if self.bbox.is_some_and(|b| b.0.is_none()) => Some(NoData::nothing_alive()),
          (None, None) => Some(NoData::nothing_selected()),
        }
      }
      // (the run so far is drawn from the third step of detail on)
      VisId::Events => {
        let ran = got.derived.as_ref().and_then(|k| k.downcast_ref::<RunLog>()).is_some_and(|l| l.spans().any(|s| s.events > 0.0));
        let drawn = ran && self.step_of(v).is_some_and(|s| s >= 2);
        got.data.downcast_ref::<EventsData>()?.why.clone().filter(|_| !drawn || rule.network().is_some())
      }
      VisId::Lanes => got.data.downcast_ref::<LanesData>()?.why.clone(),
      VisId::Races => session()?.log.races.is_empty().then(|| self.session.status().held.map_or_else(NoData::no_race, NoData::no_race_while_held)),
      VisId::Film => session()?.film.newest().is_none().then(|| NoData::no_pictures(FILM_FROM)),
      VisId::RunLengths => session()?.lengths.is_none().then(NoData::not_timed),
      // these always have something of the universe, of the paper's logs or of the machine to show; what
      // one part of them lacks they say in its place
      VisId::Word | VisId::BitPlanes | VisId::Paths | VisId::Cost | VisId::Compilation | VisId::Holder | VisId::GpuCost => None,
      VisId::Universes | VisId::WhyFloor | VisId::Suite | VisId::XlRatio | VisId::XlRate => None,
      // drawn over the cells, with no panel to be empty; the last is not built
      VisId::Quadtree | VisId::Computed | VisId::Epoch | VisId::LightCone | VisId::Machine => None,
    }
  }

  /// The step of detail a visual is drawn at, where it has a panel on the screen or in a window of its own.
  fn step_of(&self, v: VisId) -> Option<usize> {
    let id = PanelId::Vis(v);
    self.layout.corner.filter(|c| c.id == id).map(|c| c.step).or_else(|| self.layout.panel(id).map(|p| p.vis_step()))
  }

  /// A reason with the control that serves here: none that would do nothing, or be refused.
  fn with_its_control(&self, v: VisId, why: NoData) -> NoData {
    let fill = why.fill().filter(|_| self.saver.is_none()).and_then(|f| self.serving(v, f));
    match fill {
      Some(f) => why.with(f),
      None => why.without_control(),
    }
  }

  /// What does here what `fill` is to do: itself, or what has to come before it; none where nothing would.
  fn serving(&self, v: VisId, fill: Fill) -> Option<Fill> {
    // (held still, a visual is drawn from what it had: another pattern lets go of it, and another visual has its own)
    if self.visuals.still.is_some() && !matches!(fill, Fill::Open | Fill::Show(_) | Fill::Live) {
      return None;
    }
    let st = self.session.status();
    let runs = Stir::runs(&st).is_some();
    // (a universe at the end of the count, or with a live cell at its edge, runs no further)
    let play = (!runs && !st.end && st.edge.is_none()).then_some(Fill::Play);
    match fill {
      Fill::Play => play,
      // a race is of a run, among two engines at the least, and of a stride long enough: a run that fills the frames'
      // time makes one for it, one that keeps a pace has the strides of that
      Fill::Race if self.racers() < 2 => None,
      Fill::Race if !runs => play,
      Fill::Race if st.stride.0 < RACED && self.asked != Asked::Max && self.long.is_none() => Some(Fill::Full),
      // (a panel locked on a place does not follow the cursor; and one that is placed would be put away)
      Fill::Cursor if self.lock_of(v).is_some() => Some(Fill::Unlock),
      Fill::Cursor if self.cursor.is_some() => None,
      // (held on it already, the state comes to it with the next stride)
      Fill::SwitchTo(e) if st.held == Some(e) => play,
      Fill::SwitchTo(e) if !self.can_hold(e) => None,
      Fill::Show(o) if self.is_seen(o) => None,
      f => Some(f),
    }
  }

  /// Whether a visual is open and more than its head of it is seen.
  fn is_seen(&self, v: VisId) -> bool {
    let id = PanelId::Vis(v);
    self.vis_on(v) && !self.hidden(id) && self.layout.panel(id).is_none_or(|p| p.shown != crate::board::Shown::Min)
  }

  /// How many engines a race here is among.
  pub(super) fn racers(&self) -> usize {
    let out = self.session.status().left_out;
    ghl::RACE_ENGINES.into_iter().filter(|e| !out.contains(e) && self.can_hold(*e)).count()
  }

  /// Whether the run can be held on an engine, as the session last said it.
  fn can_hold(&self, e: ghl::EngineKind) -> bool {
    if e.on_gpu() && !matches!(self.session.status().gpu, ghl::live::GpuState::Ready { .. }) {
      return false;
    }
    self.probe.engines.as_ref().is_none_or(|v| v.iter().any(|(k, can)| *k == e && can.is_ok()))
  }

  /// The instrument a visual stands as without its data.
  fn unlit(&self, v: VisId) -> Unlit {
    let rule = &self.doc.rule;
    // (the cell, then its neighbours, as the drawings name them)
    let near = || std::iter::once("cell").chain(neighbours(rule)).collect::<Vec<_>>();
    match v {
      VisId::Network | VisId::WireShare => Unlit::Wires { near: near(), planes: rule.planes() },
      VisId::GateRows => Unlit::Blocks,
      VisId::Gate => Unlit::Field,
      VisId::Transitions | VisId::TableLoads => Unlit::Columns(near().into_iter().chain(["gives"]).collect()),
      VisId::MemoEntry => Unlit::Entry(1u64 << self.settings.overlays.nodes_level.min(62)),
      VisId::MemoTable => Unlit::Slots,
      VisId::Learning => Unlit::Chart(&LEARNING),
      VisId::Waves => Unlit::Bars,
      VisId::Floor => Unlit::Windows,
      VisId::Strips => Unlit::Chart(&STRIPS),
      VisId::Events => Unlit::Chart(&EVENTS),
      VisId::RunLengths => Unlit::Chart(&LENGTHS),
      VisId::Tiles => Unlit::Tiles,
      VisId::Selection => Unlit::Corners,
      VisId::Lanes => Unlit::Lanes,
      VisId::Races => Unlit::Timeline,
      VisId::Film => Unlit::Pictures,
      VisId::Word | VisId::BitPlanes | VisId::Paths | VisId::Cost | VisId::Compilation | VisId::Holder | VisId::GpuCost => Unlit::Frame,
      VisId::Universes | VisId::WhyFloor | VisId::Suite | VisId::XlRatio | VisId::XlRate => Unlit::Frame,
      VisId::Quadtree | VisId::Computed | VisId::Epoch | VisId::LightCone | VisId::Machine => Unlit::Frame,
    }
  }

  /// The chrome built anew where a visual has become empty, or has something to show again: with no
  /// input at all.
  pub(super) fn note_empties(&mut self) {
    let open = self.open_visuals();
    let bare: Vec<VisId> = open.into_iter().filter(|&v| self.shown_of(v).0.is_none() && !self.printed(v)).collect();
    let now = self.now;
    self.visuals.waits.retain(|w| bare.contains(&w.0));
    for v in bare {
      if !self.visuals.waits.iter().any(|w| w.0 == v) {
        self.visuals.waits.push((v, now));
      }
    }
    let empties = self.empties();
    if empties != self.visuals.empties {
      self.visuals.empties = empties;
      self.chrome_dirty = true;
    }
  }

  /// What the control of an empty visual does ([`Fill`]), in its panel.
  pub(super) fn fill_visual(&mut self, id: PanelId, f: Fill) {
    use super::{CircuitCmd, Command, PanelCmd};
    let c = match f {
      Fill::SwitchTo(e) => Command::Circuit(CircuitCmd::Hold(Some(e))),
      Fill::Release => Command::Circuit(CircuitCmd::Hold(None)),
      Fill::Show(v) => Command::Panel(PanelCmd::Open(PanelId::Vis(v))),
      Fill::Unlock => Command::Panel(PanelCmd::Lock(id)),
      Fill::Live => Command::Panel(PanelCmd::Paper(id)),
      Fill::Root(level) => return self.level_to(level),
      Fill::Cursor => return self.cursor_on_live(),
      Fill::Open | Fill::Fit | Fill::LevelUp | Fill::Full | Fill::Play | Fill::Race | Fill::Time => match f.item() {
        Some(a) => Command::act(a),
        None => return,
      },
    };
    self.apply(c);
  }
}

/// The neighbours a rule reads, in the paper's order, as the drawings name them.
fn neighbours(r: &ghl::Rule) -> Vec<&'static str> {
  use ghl::Pos;
  let name = |p: Pos| match p {
    Pos::C => "cell",
    Pos::N => "N",
    Pos::NE => "NE",
    Pos::E => "E",
    Pos::SE => "SE",
    Pos::S => "S",
    Pos::SW => "SW",
    Pos::W => "W",
    Pos::NW => "NW",
  };
  Pos::ALL.iter().copied().filter(|p| *p != Pos::C && r.neighbourhood().fields().contains(p)).map(name).collect()
}
