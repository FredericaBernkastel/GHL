//! The visuals of phase 4 (ui/spec.html, Visuals, in general): each one's name, its lamp's family,
//! the part of the universe it is about and its steps of detail, as the visuals' drawings have
//! them (ui/tools/mock_vis.py, `VIS`). Nothing here reads anything.

use egui::{vec2, Vec2};
use serde::{Deserialize, Serialize};

/// A visual drawn as its drawings draw it, by its drawing's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VisId {
  // the rule as a circuit
  Network,
  GateRows,
  Word,
  BitPlanes,
  Gate,
  WireShare,
  Paths,
  TableLoads,
  // the recursion's memo
  Quadtree,
  Computed,
  MemoEntry,
  MemoTable,
  Learning,
  Waves,
  Floor,
  // the engines at work
  Strips,
  Selection,
  Tiles,
  Events,
  Epoch,
  LightCone,
  Lanes,
  Machine,
  Holder,
  Races,
  Film,
  RunLengths,
}

/// The part of the universe a visual's data are of (ui/spec.html, Panel or overlay, and the cells a
/// visual is about).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
  /// the 32 cells of one row the engine holds as one word, the cursor's cell among them
  Word,
  /// the tile the cursor's cell lies in
  Tile,
  /// the rectangle selected; with nothing selected, the tile under the cursor
  Selection,
  /// every cell the viewport shows
  View,
  /// one node of the quadtree, at the level chosen
  Node,
  /// the memo table of the level chosen
  Table,
  /// everything the engine holds
  Universe,
  /// the cells as they were when a measurement began
  Copy,
  /// the processor, the memories, the card and the links
  Machine,
}

/// What the registry knows of a visual.
#[derive(Clone, Copy, Debug)]
pub struct Info {
  pub id: VisId,
  /// its item in the specification's registry
  pub item: &'static str,
  /// its drawing's name: its head
  pub name: &'static str,
  /// its lamp's family (the console's colours: `rule`, `memo`, `tiles`, `events`, `gpu`, `race`,
  /// `results`)
  pub family: &'static str,
  /// its steps of detail, the least size each needs, in points: its one reading, its picture, every
  /// mark named, and the numbers it is drawn from beside it ([`S4`])
  pub steps: [Vec2; 4],
  pub part: Part,
  /// drawn over the cells it is about rather than in a panel of its own
  pub overlay: bool,
}

/// How the main window's drawing draws a visual it ships with at its first step made larger
/// (`ui/tools/mock_main.py`): under the kit's head with the visual's icon (not its lamp) and its
/// name, its picture grown into the room (ui/spec.html, A layout for every size).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
  pub icon: &'static str,
  pub name: &'static str,
  /// its foot (the generation, what a fetch costs) under its picture: where the drawing leaves room
  pub foot: bool,
  /// on a plate of its own with the kit's head on it; else on none, its head a caption
  /// [`HEAD_ABOVE`] over its top edge (Selection, the drawing's callout 9)
  pub plate: bool,
}

/// The room over a visual drawn on no plate for its head (`.tile-hd`: 28 over its top).
pub const HEAD_ABOVE: f32 = 28.0;

/// The room under a visual drawn on no plate for its key (`.tile-k`: 6 under its foot, a line of
/// a tag).
pub const BELOW: f32 = 20.0;

/// The room a visual at `step` in a panel of `size` draws over its panel's top edge: its head,
/// where it is drawn on no plate.
pub fn above(id: VisId, step: usize, size: Vec2) -> f32 {
  if shown_step(id, step, size) == DRAWN && id.drawn().is_some_and(|d| !d.plate) {
    HEAD_ABOVE
  } else {
    0.0
  }
}

/// The step a visual drawn as the main window's drawing has it is drawn at ([`shown_step`]): its
/// panel and its head as the second step's, its body as the drawing lays it out.
pub const DRAWN: usize = 4;

/// The least height at which a visual at its first step is drawn as the main window's drawing has
/// it: the drawing's panels are 256 to 334 tall; under this, the first step's one reading.
pub const DRAWN_H: f32 = 200.0;

impl VisId {
  /// How the main window's drawing draws it, where it does.
  pub fn drawn(self) -> Option<Drawn> {
    match self {
      VisId::Strips => Some(Drawn { icon: "rows-3", name: "Strips", foot: true, plate: true }),
      VisId::Tiles => Some(Drawn { icon: "chart-scatter", name: "Tiles", foot: false, plate: true }),
      VisId::Selection => Some(Drawn { icon: "grid-lines", name: "Selection", foot: false, plate: false }),
      _ => None,
    }
  }
}

/// The step a visual is drawn at in a panel of `size` at layout step `step`: [`DRAWN`] where the
/// main window's drawing draws it and the first step is made larger to at least [`DRAWN_H`].
pub fn shown_step(id: VisId, step: usize, size: Vec2) -> usize {
  if step == 0 && size.y >= DRAWN_H && id.drawn().is_some() {
    DRAWN
  } else {
    step
  }
}

/// The smallest a panel goes: its one reading.
pub const S1: Vec2 = vec2(288.0, 104.0);
const S3: Vec2 = vec2(760.0, 520.0);
/// The fourth step's least size, the same for every visual: inside the room a visual maximized has
/// on a display of 1920 × 1080 (1,920 × 1,012) and on one of 1600 × 900 (1,600 × 832), so that
/// there and on any larger display every visual maximized has it (ui/spec.html, A layout for every
/// size).
pub const S4: Vec2 = vec2(1600.0, 800.0);
/// The network's drawing, and the panel's own edge round it.
const NET2: Vec2 = vec2(756.0 + 36.0, 170.0 + 110.0);
const NET3: Vec2 = vec2(1204.0 + 36.0, 268.0 + 114.0);

#[allow(clippy::too_many_arguments, reason = "a row of the table")]
const fn info(id: VisId, item: &'static str, name: &'static str, family: &'static str, s2: Vec2, s3: Vec2, part: Part, overlay: bool) -> Info {
  Info { id, item, name, family, steps: [S1, s2, s3, S4], part, overlay }
}

/// Every visual, in the drawings' order.
pub const ALL: [Info; 27] = [
  info(VisId::Network, "visrule.word", "Network", "rule", NET2, NET3, Part::Word, false),
  info(VisId::GateRows, "visrule.rows", "Gate rows", "rule", vec2(420.0, 344.0), vec2(760.0, 514.0), Part::Word, false),
  info(VisId::Word, "visrule.cells", "Word", "rule", vec2(420.0, 262.0), vec2(760.0, 308.0), Part::Word, false),
  info(VisId::BitPlanes, "visrule.planes", "Bit-planes", "rule", vec2(420.0, 212.0), vec2(760.0, 428.0), Part::Word, false),
  info(VisId::Gate, "visrule.gate", "Gate", "rule", vec2(420.0, 312.0), S3, Part::View, true),
  info(VisId::WireShare, "visrule.share", "Wire share", "rule", NET2, NET3, Part::View, false),
  info(VisId::Paths, "visrule.paths", "Paths", "rule", vec2(420.0, 258.0), vec2(760.0, 434.0), Part::Word, false),
  info(VisId::TableLoads, "visrule.table", "Table loads", "rule", vec2(420.0, 210.0), vec2(760.0, 370.0), Part::Word, false),
  info(VisId::Quadtree, "vismemo.tree", "Quadtree", "memo", vec2(420.0, 380.0), vec2(760.0, 596.0), Part::View, true),
  info(VisId::Computed, "vismemo.computed", "Computed", "memo", vec2(456.0, 420.0), vec2(760.0, 580.0), Part::View, true),
  info(VisId::MemoEntry, "vismemo.node", "Memo entry", "memo", vec2(420.0, 324.0), vec2(760.0, 440.0), Part::Node, false),
  info(VisId::MemoTable, "vismemo.table", "Memo table", "memo", vec2(420.0, 366.0), vec2(760.0, 650.0), Part::Table, false),
  info(VisId::Learning, "vismemo.learning", "Learning", "memo", vec2(420.0, 348.0), vec2(760.0, 568.0), Part::Universe, false),
  info(VisId::Waves, "vismemo.waves", "Waves", "memo", vec2(420.0, 356.0), vec2(760.0, 572.0), Part::Universe, false),
  info(VisId::Floor, "vismemo.floor", "Floor", "memo", vec2(456.0, 400.0), vec2(760.0, 564.0), Part::Universe, false),
  info(VisId::Strips, "viseng.strips", "Strips", "tiles", vec2(420.0, 300.0), vec2(760.0, 490.0), Part::Universe, false),
  info(VisId::Selection, "viseng.selection", "Selection", "tiles", vec2(448.0, 318.0), vec2(900.0, 504.0), Part::Selection, false),
  info(VisId::Tiles, "viseng.work", "Tiles", "tiles", vec2(420.0, 300.0), S3, Part::Universe, false),
  info(VisId::Events, "viseng.events", "Events", "events", vec2(456.0, 350.0), S3, Part::Universe, false),
  info(VisId::Epoch, "viseng.epoch", "Epoch", "gpu", vec2(420.0, 316.0), vec2(760.0, 480.0), Part::View, true),
  info(VisId::LightCone, "viseng.cone", "Light cone", "gpu", vec2(420.0, 334.0), vec2(760.0, 494.0), Part::View, true),
  info(VisId::Lanes, "viseng.lanes", "Lanes", "gpu", vec2(420.0, 296.0), vec2(840.0, 440.0), Part::Tile, false),
  info(VisId::Machine, "viseng.machine", "Machine", "gpu", vec2(460.0, 292.0), vec2(980.0, 600.0), Part::Machine, false),
  info(VisId::Holder, "viseng.holder", "Holder", "race", vec2(420.0, 260.0), vec2(760.0, 420.0), Part::Universe, false),
  info(VisId::Races, "viseng.race", "Races", "race", vec2(420.0, 310.0), vec2(760.0, 470.0), Part::Universe, false),
  info(VisId::Film, "viseng.film", "Film", "race", vec2(420.0, 360.0), S3, Part::Universe, false),
  info(VisId::RunLengths, "viseng.lengths", "Run lengths", "race", vec2(420.0, 320.0), vec2(760.0, 540.0), Part::Copy, false),
];

impl VisId {
  pub fn info(self) -> &'static Info {
    &ALL[self as usize]
  }
  pub fn name(self) -> &'static str {
    self.info().name
  }
  pub fn item(self) -> &'static str {
    self.info().item
  }
  /// The visual a lamp of the console stands for, by its item: `visrule.network` is the network
  /// as `visrule.word` draws it, lit or not.
  pub fn of_item(item: &str) -> Option<VisId> {
    if item == "visrule.network" {
      return Some(VisId::Network);
    }
    ALL.iter().find(|i| i.item == item).map(|i| i.id)
  }
  /// Whether it is drawn over the cells in the viewport, as an overlay with no panel (ui/spec.html,
  /// Visuals: a visual is drawn in one of two places): Epoch and Light cone. (Gate, Quadtree and
  /// Computed are overlays too as the spec has them; Gate is drawn in a panel until its marks over
  /// the viewport are built, and the other two are not built yet.)
  pub fn over_cells(self) -> bool {
    matches!(self, VisId::Epoch | VisId::LightCone)
  }
  /// Whether it has a padlock: a panel about the word or the tile under the cursor, or the
  /// selection (ui/spec.html, Holding a panel on its cells).
  pub fn locks(self) -> bool {
    let i = self.info();
    !i.overlay && matches!(i.part, Part::Word | Part::Tile | Part::Selection)
  }
}

// ---- what the engine answers, a visual a kind ----------------------------------------------------------

/// The word under the cursor with `up` rows above and below it, now and one generation on, as the
/// rule's own network computes it (`visrule.cells`, `visrule.word`, …).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordData {
  /// the generation the cells were read at
  pub generation: u64,
  /// the word's first cell, and its row
  pub x0: i64,
  pub y: i64,
  /// rows above and below the word
  pub up: usize,
  /// `32 × (2 up + 1)` states, the row above the word first
  pub now: Vec<u8>,
  /// the same cells one generation on; empty where the rule has no network to compute them with
  pub next: Vec<u8>,
  /// the cells just beyond the word's ends in its row, now: the network reads them as the word's
  /// east and west neighbours
  pub west: u8,
  pub east: u8,
  /// why there is no next generation, where there is none
  pub why: Option<String>,
  /// the file the rule's icons are drawn from, as its drawings name it (`Hutton32b.rule`)
  pub icons: Option<String>,
  /// every signal of the rule's network for the word's 32 cells, the inputs and then the gates
  /// (`Network::trace`), now; and the generation before, where the data before were of the same
  /// word (what turned on is weighed against it)
  pub trace: Vec<u32>,
  /// the rule's network, as the visuals name it
  pub net: Option<std::sync::Arc<NetInfo>>,
  /// the rows above, of and below the word, three words wide (the word in the middle): `96 × 3`
  pub around: Vec<u8>,
  /// the word as the other ways of computing a rule take it (`Universe::word`): a kernel that
  /// branches on the cell's own state, and a lookup table
  pub lanes: Option<ghl::inspect::Word>,
  /// the rule's states: the paths a kernel that branches on a cell's own state has
  pub states: u32,
  /// the cells of the rule's neighbourhood but the cell itself, north first and clockwise (four for
  /// von Neumann's, eight for Moore's)
  pub nbhd: Vec<ghl::Pos>,
}

impl WordData {
  /// Plane `k` of the word `dq` words and `dr` rows from it (`dq`, `dr` in -1..=1), bit i its
  /// cell i's.
  pub fn plane(&self, k: u32, dr: i32, dq: i32) -> u32 {
    if self.around.len() < 288 {
      return 0;
    }
    let o = ((dr + 1) as usize) * 96 + ((dq + 1) as usize) * 32;
    (0..32).fold(0u32, |v, i| v | ((((self.around[o + i] >> k) & 1) as u32) << i))
  }
}

/// A rule's gate network as the visuals draw it: its signals' names, its gates and its outputs,
/// indices into a trace.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetInfo {
  /// the rule's name, as its file names it
  pub rule: String,
  /// `c0`…`w4` for the inputs (a neighbour's name and a plane), `t0`… for the gates
  pub names: Vec<String>,
  pub n_in: usize,
  /// each gate: its operation (0 not, 1 and, 2 or, 3 xor) and its operands, signals of the trace
  pub gates: Vec<(u8, usize, usize)>,
  /// plane k of the next state: a signal of the trace (`usize::MAX` for a constant)
  pub out: Vec<usize>,
  /// each signal's level: the gates it has passed since the inputs (0 for an input)
  pub level: Vec<u32>,
  /// each signal where the whole neighbourhood is empty (`Network::trace` of empty planes)
  pub zero: Vec<u32>,
  /// the rule's states, and the cells of its neighbourhood but the cell itself (as [`WordData`])
  pub states: u32,
  pub nbhd: Vec<ghl::Pos>,
}

impl NetInfo {
  /// The level of the deepest output.
  pub fn depth(&self) -> u32 {
    self.out.iter().filter_map(|&o| self.level.get(o)).copied().max().unwrap_or(0)
  }
  /// Which output a signal is, if one.
  pub fn output(&self, s: usize) -> Option<usize> {
    self.out.iter().position(|&o| o == s)
  }
}

/// The cells in view as the network evaluates them, every word of them (`visrule.gate`,
/// `visrule.share`): how many cells each signal is one for, and where the gate picked is one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewData {
  /// the generation they are of, and what working them out took beside the run (seconds)
  pub generation: u64,
  pub took: f64,
  /// the cells read: the view within the pattern's box grown by 64 cells (`frame`), whole words
  pub x: i64,
  pub y: i64,
  pub w: usize,
  pub h: usize,
  /// their states, a row after another
  pub cells: Vec<u8>,
  /// each signal of the network: of how many of the cells it is one
  pub counts: Vec<u64>,
  /// the gate shown, a signal of the trace
  pub gate: usize,
  /// the gate's word for every word of the cells, a row of `w / 32` after another
  pub ones: Vec<u32>,
  /// the live cells, and by each state the cells in it and of them those the gate is one for
  /// (worked out with the rest, beside the run, not by the drawing a frame)
  pub live: u64,
  pub by_state: Vec<(u64, u64)>,
  /// the word under the cursor (its first cell, and its row), and its 32 cells' signals
  pub word: (i64, i64),
  pub trace: Vec<u32>,
  pub net: Option<std::sync::Arc<NetInfo>>,
  /// why nothing is drawn, where nothing is
  pub why: Option<String>,
}

/// The entries of a lookup table the cells in view address (`visrule.table`): the library's
/// footprint (`Universe::lut_footprint`), and how many cells address each part of the table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LutData {
  /// the generation they are of, and what working them out took beside the run (seconds)
  pub generation: u64,
  pub took: f64,
  /// the cells read (the same as [`ViewData`]'s)
  pub x: i64,
  pub y: i64,
  pub w: usize,
  pub h: usize,
  /// the entries addressed, each once and in order; the cache lines of 64 and the pages of 4,096
  /// they lie on; the table's entries
  pub entries: Vec<u64>,
  pub lines: u64,
  pub pages: u64,
  pub lut_bytes: u64,
  /// the cells whose neighbourhood is not empty, by the 1,024th of the table their entry lies in,
  /// and by the cell's own state (a block of the table each); the cells that load entry 0
  pub bins: Vec<u32>,
  pub blocks: Vec<u64>,
  pub empty: u64,
  /// where in an entry's index its highest field is, the state of `top` (the cell's own in von
  /// Neumann's neighbourhood): its shift; the table's blocks are that field's states
  pub top_shift: u32,
  pub top: Option<ghl::Pos>,
  /// the rule's states, and the cells of its neighbourhood in the table's order (field 0 lowest)
  pub states: u32,
  pub fields: Vec<ghl::Pos>,
  pub why: Option<String>,
}

impl ViewData {
  /// Whether the gate is one for the cell at `(i, r)` of the cells read.
  pub fn one(&self, i: usize, r: usize) -> bool {
    self.ones.get(r * (self.w / 32) + i / 32).is_some_and(|v| v >> (i % 32) & 1 == 1)
  }
  /// The cells for which the gate is one.
  pub fn count(&self) -> u64 {
    self.ones.iter().map(|v| v.count_ones() as u64).sum()
  }
  /// The gate as the visuals name it: `t207 = and t12, t40 · level 9`.
  pub fn gate_text(&self) -> String {
    let Some(n) = self.net.as_deref() else { return String::new() };
    let g = self.gate;
    let Some(&(op, a, b)) = g.checked_sub(n.n_in).and_then(|j| n.gates.get(j)) else { return n.names.get(g).cloned().unwrap_or_default() };
    let nm = |s: usize| n.names.get(s).cloned().unwrap_or_default();
    let of = if op == 0 { nm(a) } else { format!("{}, {}", nm(a), nm(b)) };
    format!("{} = {} {of} · level {}", nm(g), ["not", "and", "or", "xor"][op as usize & 3], n.level[g])
  }
}

impl WordData {
  /// The rows a visual draws, the word's in the middle.
  pub fn rows(&self) -> usize {
    2 * self.up + 1
  }
  /// The state of cell `i` of row `r` (0 the top row shown), now.
  pub fn at(&self, r: usize, i: usize) -> u8 {
    self.now[r * 32 + i]
  }
  /// The word's own cells, now.
  pub fn word(&self) -> &[u8] {
    &self.now[self.up * 32..(self.up + 1) * 32]
  }
  /// How many of the word's own cells change in this generation.
  pub fn changes(&self) -> usize {
    if self.next.is_empty() {
      return 0;
    }
    let o = self.up * 32;
    (0..32).filter(|&i| self.now[o + i] != self.next[o + i]).count()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_table_is_in_the_enums_order() {
    for (k, i) in ALL.iter().enumerate() {
      assert_eq!(i.id as usize, k, "{}", i.name);
    }
    // eight follow the cursor or the selection, as the drawings have it
    assert_eq!(ALL.iter().filter(|i| i.id.locks()).count(), 8);
    assert_eq!(ALL.iter().filter(|i| i.overlay).count(), 5);
  }
}
