//! The board: every panel with its place, what it is shown as, which are linked, and the order
//! they were handled in (ui/spec.html, Anatomy of the window: A panel; Snapping, and groups).
//! A person's settings keep it; the layout ([`crate::layout::layout`]) takes it to rectangles.
//!
//! Everything a person does to a panel is a method here that takes the board to the next one:
//! open, close, minimize, maximize, undock, raise, link. Nothing here reads anything but the
//! board and its arguments.

use egui::{pos2, vec2, Rect, Vec2};
use serde::{Deserialize, Serialize};

use crate::layout::STRIP;

/// The panels of this release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PanelId {
  Readout,
  /// the speed asked and had as one round gauge, with who held the state over the last minute
  /// (`probe.dial`)
  Dial,
  /// the sets of visuals kept under the digits, a tile each (`vis.boards`)
  Boards,
  Drawer,
  /// every frame's time, and why a late one was late (`probe.frames`, `probe.cause`)
  Frames,
  /// the run's instruments: the engines, their races, memory and kernels (`probe.hud`)
  Engines,
  /// the readings under the cursor: the cell, its tile, its node (`probe.cell`)
  Probe,
  /// the console: a lamp for every overlay, and what each one's colours mean
  Console,
  /// what the engines did: their trace, a line a record (`probe.log`)
  Log,
  /// every rule the library holds, one of them read in full: as written, what it amounts to, its circuit
  /// (`rules.open`)
  Rules,
  /// every setting there is, by the tree of their groups (`own.window`)
  Settings,
  /// a visual of phase 4, a panel of its own (ui/spec.html, Visuals, in general)
  Vis(crate::vis::VisId),
}

impl PanelId {
  /// The panels that are not visuals.
  pub const ALL: [PanelId; 11] = [
    PanelId::Readout,
    PanelId::Dial,
    PanelId::Boards,
    PanelId::Drawer,
    PanelId::Frames,
    PanelId::Engines,
    PanelId::Probe,
    PanelId::Console,
    PanelId::Log,
    PanelId::Rules,
    PanelId::Settings,
  ];

  /// Whether it is ever a panel: a visual drawn over the cells is an overlay, with none
  /// ([`crate::vis::VisId::over_cells`]).
  pub fn has_panel(self) -> bool {
    !matches!(self, PanelId::Vis(v) if v.over_cells())
  }

  /// Every panel: those that are not visuals, then the visuals in their drawings' order.
  pub fn all() -> impl Iterator<Item = PanelId> {
    PanelId::ALL.into_iter().chain(crate::vis::ALL.iter().map(|i| PanelId::Vis(i.id)))
  }

  pub fn name(self) -> &'static str {
    match self {
      PanelId::Readout => "Readout",
      PanelId::Dial => "Dial",
      PanelId::Drawer => "Patterns",
      PanelId::Frames => "Frames",
      PanelId::Engines => "Engines",
      PanelId::Probe => "Under the cursor",
      PanelId::Console => "Overlays",
      PanelId::Log => "Log",
      PanelId::Rules => "Rules",
      PanelId::Settings => "Settings",
      PanelId::Boards => "Boards",
      PanelId::Vis(v) => v.name(),
    }
  }
  pub fn icon(self) -> &'static str {
    match self {
      PanelId::Readout => "binary",
      PanelId::Dial => "gauge",
      PanelId::Drawer => "library",
      PanelId::Frames => "activity",
      PanelId::Engines => "cpu",
      PanelId::Probe => "crosshair-2-dot",
      PanelId::Console => "layers",
      PanelId::Log => "logs",
      PanelId::Rules => "file-code",
      PanelId::Settings => "sliders-horizontal",
      PanelId::Boards => "layout-dashboard",
      // (a visual's head wears its lamp's pictogram; this is for the lists that name panels)
      PanelId::Vis(_) => "layers",
    }
  }
  /// Whether it is moved by its head alone and minimized to it (the drawer, the Rules window and the settings', whose
  /// rows take the pointer): the others are moved anywhere on them, and minimized to their smallest step.
  pub fn has_head(self) -> bool {
    matches!(self, PanelId::Drawer | PanelId::Rules | PanelId::Settings)
  }
  /// Whether it is a window opened over the board for a while (`rules.open`, `own.window`): opened by its command
  /// alone, with no lamp while it is closed and no settings of its own; a pattern is fitted as if it were not there.
  pub fn is_window(self) -> bool {
    matches!(self, PanelId::Rules | PanelId::Settings)
  }
  /// Its steps of detail: the least size each needs, in points, the smallest first.
  pub fn steps(self) -> &'static [Vec2] {
    // (`.k-readout` with its number of 50, its name, its state line and its line of work; then
    // `.k-large` with the pattern's three lines under it, as the main window's drawing has it;
    // then the run so far under those)
    const READOUT: [Vec2; 3] = [vec2(280.0, 123.0), vec2(320.0, 224.0), vec2(460.0, 336.0)];
    const DRAWER: [Vec2; 3] = [vec2(200.0, 140.0), vec2(280.0, 240.0), vec2(560.0, 420.0)];
    // (the dial without its names, its engine, its first run and its inner ring; then as drawn)
    const DIAL: [Vec2; 2] = [vec2(200.0, 200.0), vec2(320.0, 320.0)];
    // (the instruments' steps as the main window's drawing has them at its own sizes: Frames 256 ×
    // 190, Under the cursor 219 × 210, the console 296 × 164)
    const FRAMES: [Vec2; 3] = [vec2(256.0, 90.0), vec2(256.0, 190.0), vec2(560.0, 400.0)];
    const ENGINES: [Vec2; 3] = [vec2(240.0, 90.0), vec2(330.0, 250.0), vec2(520.0, 460.0)];
    const PROBE: [Vec2; 3] = [vec2(200.0, 100.0), vec2(219.0, 200.0), vec2(300.0, 300.0)];
    // (the console: the drawing's honeycomb at its least, and at its most the honeycomb as wide as
    // the panel with its counters; it is made neither smaller nor larger, `max_size`)
    const CONSOLE: [Vec2; 2] = [vec2(322.0, 228.0), vec2(560.0, 352.0)];
    const LOG: [Vec2; 3] = [vec2(300.0, 80.0), vec2(420.0, 200.0), vec2(720.0, 420.0)];
    // (the list alone; with the page, its circuit in words; as its drawing has it)
    const RULES: [Vec2; 3] = [vec2(280.0, 220.0), vec2(760.0, 420.0), vec2(1080.0, 740.0)];
    // (one column, the tree or the page, whichever has the keys; both side by side; as its drawing has it)
    const SETTINGS: [Vec2; 3] = [vec2(420.0, 300.0), vec2(760.0, 360.0), vec2(1080.0, 560.0)];
    // (nine tiles; and a row a board, its tile with its name and its visuals', or in a wide panel three by three)
    const BOARDS: [Vec2; 2] = [vec2(168.0, 134.0), vec2(320.0, 388.0)];
    match self {
      PanelId::Readout => &READOUT,
      PanelId::Dial => &DIAL,
      PanelId::Drawer => &DRAWER,
      PanelId::Frames => &FRAMES,
      PanelId::Engines => &ENGINES,
      PanelId::Probe => &PROBE,
      PanelId::Console => &CONSOLE,
      PanelId::Log => &LOG,
      PanelId::Rules => &RULES,
      PanelId::Settings => &SETTINGS,
      PanelId::Boards => &BOARDS,
      PanelId::Vis(v) => &v.info().steps,
    }
  }
  pub fn min_size(self) -> Vec2 {
    self.steps()[0]
  }
  /// The largest it may be made, where it has a largest: the console's last step.
  pub fn max_size(self) -> Option<Vec2> {
    match self {
      PanelId::Console => self.steps().last().copied(),
      _ => None,
    }
  }
  /// The height of the panel minimized: its head, or where it has none, its smallest step's.
  pub fn min_height(self) -> f32 {
    match self {
      // (a visual's head at its first step, within its plate's padding)
      PanelId::Vis(_) => {
        let pad = crate::compose::vis::padding(0);
        pad[0] + crate::compose::vis::head(0) + pad[2]
      }
      _ if self.has_head() => crate::layout::HEAD,
      _ => self.min_size().y,
    }
  }
  /// Where the main window's drawing has it (ui/spec.html, The main window, drawn), in a window of
  /// [`AS_DRAWN`]; none for a panel the drawing has not.
  pub fn drawn(self) -> Option<Rect> {
    use crate::vis::VisId;
    let r = |x: f32, y: f32, w: f32, h: f32| Some(Rect::from_min_size(pos2(x, y), vec2(w, h)));
    match self {
      // (its plate, and the pattern's lines under it)
      PanelId::Readout => r(24.0, 68.0, 364.0, 224.0),
      PanelId::Dial => r(420.0, 58.0, 320.0, 320.0),
      PanelId::Drawer => r(0.0, 315.0, 288.0, 529.0),
      PanelId::Frames => r(2304.0, 68.0, 256.0, 190.0),
      PanelId::Boards => r(2392.0, 278.0, 168.0, 134.0),
      PanelId::Engines => r(2305.0, 432.0, 255.0, 114.0),
      PanelId::Probe => r(2341.0, 566.0, 219.0, 210.0),
      PanelId::Console => r(0.0, 1200.0, 322.0, 228.0),
      PanelId::Vis(VisId::Tiles) => r(0.0, 844.0, 288.0, 334.0),
      // (the drawing's tile is 266 wide; a visual is no narrower than its one reading)
      PanelId::Vis(VisId::Selection) => r(2272.0, 804.0, 288.0, 256.0),
      PanelId::Vis(VisId::Network) => r(988.0, 1128.0, 1204.0, 300.0),
      PanelId::Vis(VisId::Strips) => r(2208.0, 1128.0, 352.0, 300.0),
      _ => None,
    }
  }
  /// Where it stands on the board as shipped, in a window of [`AS_DRAWN`]: where the drawing has
  /// it, anchored to the edges it is nearest there, so that a larger window keeps the distances
  /// ([`Board::shipped_in`] fits a smaller one); two shipped linked, to the edges the two together are
  /// nearest. A panel the drawing has not stands where it did.
  pub fn shipped(self) -> Place {
    if let Some(r) = self.drawn() {
      let with = SHIPPED_LINKS.iter().filter(|l| l.0 == self || l.1 == self).flat_map(|l| [l.0, l.1]).filter_map(PanelId::drawn);
      let near = Place::of(with.fold(r, |a, b| a.union(b)), AS_DRAWN);
      return Place::anchored(r, AS_DRAWN, near.ax, near.ay);
    }
    match self {
      // a visual opened by name stands at the right under Frames, at its picture's step; a
      // board places it where the board says
      PanelId::Vis(v) => {
        let s = v.info().steps[1];
        Place { ax: Side::End, ay: Side::Start, dx: 0.0, dy: 238.0, w: s.x, h: s.y }
      }
      // in the middle of the window, as large as its own drawing has it
      PanelId::Rules | PanelId::Settings => Place::centred(vec2(1280.0, 990.0), AS_DRAWN),
      _ => Place { ax: Side::End, ay: Side::End, dx: 0.0, dy: 16.0, w: 560.0, h: 260.0 },
    }
  }
  /// Whether it is on the board as shipped, or closed to its lamp: open, the panels the main
  /// window's drawing has (the readout, the dial, the drawer, Tiles, Frames, the boards, the engines,
  /// Under the cursor, Selection, the network, Strips and the console); the rest are opened by their
  /// keys and lamps. (The boards in a window with room for them: [`Board::shipped_in`].)
  pub fn shipped_open(self) -> bool {
    use crate::vis::VisId;
    matches!(
      self,
      PanelId::Readout
        | PanelId::Dial
        | PanelId::Drawer
        | PanelId::Frames
        | PanelId::Boards
        | PanelId::Engines
        | PanelId::Probe
        | PanelId::Console
        | PanelId::Vis(VisId::Tiles | VisId::Selection | VisId::Network | VisId::Strips)
    )
  }
}

/// The window the board as shipped is drawn for.
pub const AS_DRAWN: Vec2 = vec2(2560.0, 1440.0);

/// What the board as shipped is: a board laid out from an older one is brought up to it once
/// ([`Board::bring_up`], `Settings::board_as_shipped`). 1: the drawing's panels, none linked; 2: the
/// drawer and Tiles linked; 3: the boards' panel.
pub const SHIPPED: u32 = 3;

/// The panels shipped linked, as the main window's drawing has them: the drawer of patterns, and Tiles on its
/// lower edge.
pub const SHIPPED_LINKS: [(PanelId, PanelId); 1] = [(PanelId::Drawer, PanelId::Vis(crate::vis::VisId::Tiles))];

/// The least room between two panels of the shipped board, and between one and the window's edge, in a window that has room for their contents:
/// less only where the drawing has less.
const APART: f32 = 12.0;

/// One panel of the drawing along one axis: where it begins and ends there (from the strip, down),
/// the least it may shrink to, and whether it keeps its distance from the axis's start.
#[derive(Clone, Copy)]
struct Span {
  lo: f32,
  hi: f32,
  keep: f32,
  start: bool,
}

/// The spans of a drawing `drawn` long laid along `len`, `before(i, j)` where span i lies before
/// span j with nothing between them taken (the two face each other across the other axis): each
/// span's place and length. Where `len` holds the drawing, every span keeps its length and its
/// distance from the edge it is nearest. Where it does not, in each group of spans that face each
/// other (one after another), by as little as the group needs: first the room between the spans
/// kept near the start and those kept near the end gives way, as on any board; then the rest of
/// the room, between them and from the edges, all alike, down to [`APART`]; then what each has
/// beyond its `keep`, all alike; and the last of the room only then. The spans nearer the start
/// stack from it, the others from the end. Where even that does not fit: None.
fn fit_spans(spans: &[Span], before: &dyn Fn(usize, usize) -> bool, drawn: f32, len: f32) -> Option<Vec<(f32, f32)>> {
  let n = spans.len();
  let mut order: Vec<usize> = (0..n).collect();
  order.sort_by(|&a, &b| spans[a].lo.total_cmp(&spans[b].lo));
  // the groups: spans joined by facing each other
  let mut group: Vec<usize> = (0..n).collect();
  let root = |group: &Vec<usize>, mut i: usize| {
    while group[i] != i {
      i = group[i];
    }
    i
  };
  for i in 0..n {
    for j in 0..n {
      if before(i, j) {
        let (a, b) = (root(&group, i), root(&group, j));
        group[a] = b;
      }
    }
  }
  let group: Vec<usize> = (0..n).map(|i| root(&group, i)).collect();
  // t in 0..=4 for each group: the room between the start's spans and the end's left at 1 - t,
  // the rest of the room at 2 - t, the lengths beyond keep at 3 - t, the last of the room at 4 - t;
  // each span's place and length, and which groups fit
  // (`slack`: how much room a group must have left to fit)
  let place = |t: &[f32], slack: f32| -> (Vec<(f32, f32)>, Vec<bool>) {
    let left = |i: usize, phase: f32| (phase - t[group[i]]).clamp(0.0, 1.0);
    // the room between a span kept near the start (or the start) and one kept near the end (or
    // the end) is the middle's
    let room = |i: usize, drawn: f32, from_start: bool, to_end: bool| (drawn * left(i, if from_start && to_end { 1.0 } else { 2.0 })).max(drawn.min(APART) * left(i, 4.0));
    let size: Vec<f32> = (0..n).map(|i| spans[i].keep + (spans[i].hi - spans[i].lo - spans[i].keep) * left(i, 3.0)).collect();
    // the soonest each may begin, from the start, and the latest, from the end
    let mut first = vec![0.0f32; n];
    for &i in &order {
      first[i] = room(i, spans[i].lo, true, !spans[i].start);
      for &j in &order {
        if before(j, i) {
          first[i] = first[i].max(first[j] + size[j] + room(i, spans[i].lo - spans[j].hi, spans[j].start, !spans[i].start));
        }
      }
    }
    let mut last = vec![0.0f32; n];
    for &i in order.iter().rev() {
      let mut end = len - room(i, drawn - spans[i].hi, spans[i].start, true);
      for &j in &order {
        if before(i, j) {
          end = end.min(last[j] - room(i, spans[j].lo - spans[i].hi, spans[i].start, !spans[j].start));
        }
      }
      last[i] = end - size[i];
    }
    let mut fits = vec![true; n];
    for i in 0..n {
      fits[group[i]] &= first[i] + slack <= last[i] + 0.01;
    }
    ((0..n).map(|i| (if spans[i].start { first[i] } else { last[i] }, size[i])).collect(), fits)
  };
  let at = |t: f32| place(&vec![t; n], 0.0).1;
  let (most, none) = (at(4.0), at(0.0));
  if (0..n).any(|g| group[g] == g && !most[g]) {
    return None;
  }
  // the least giving way that fits, group by group (they do not meet, so each is tried alone),
  // with half a point to spare, so that two spans whose edges are rounded to whole points do not
  // meet by one
  let mut lo = vec![0.0f32; n];
  let mut hi: Vec<f32> = (0..n).map(|g| if none[g] { 0.0 } else { 4.0 }).collect();
  for _ in 0..48 {
    let mid: Vec<f32> = (0..n).map(|g| (lo[g] + hi[g]) / 2.0).collect();
    let fits = place(&mid, 0.5).1;
    for g in 0..n {
      if fits[g] {
        hi[g] = mid[g];
      } else {
        lo[g] = mid[g];
      }
    }
  }
  Some(place(&hi, 0.0).0)
}

/// Which edge a panel keeps its distance from, on one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
  /// the left, or the strip's lower edge
  Start,
  /// the right, or the window's bottom
  End,
}

/// Where a panel stands: its size, and its distance from the edges it is nearest.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
  pub ax: Side,
  pub ay: Side,
  pub dx: f32,
  pub dy: f32,
  pub w: f32,
  pub h: f32,
}

impl Place {
  /// Its rectangle in a window of `size` points.
  pub fn rect(&self, size: Vec2) -> Rect {
    let x = match self.ax {
      Side::Start => self.dx,
      Side::End => size.x - self.dx - self.w,
    };
    let y = match self.ay {
      Side::Start => STRIP + self.dy,
      Side::End => size.y - self.dy - self.h,
    };
    Rect::from_min_size(pos2(x, y), vec2(self.w, self.h))
  }
  /// The place of `r` in a window of `size`, anchored to the edges `r` is nearest.
  pub fn of(r: Rect, size: Vec2) -> Place {
    let (left, right) = (r.min.x, size.x - r.max.x);
    let (top, bottom) = (r.min.y - STRIP, size.y - r.max.y);
    let ax = if left <= right { Side::Start } else { Side::End };
    let ay = if top <= bottom { Side::Start } else { Side::End };
    Place::anchored(r, size, ax, ay)
  }
  /// The place of a panel of `size` in the middle of a window under its strip, as much of it as fits 24 from the
  /// window's edges.
  pub fn centred(size: Vec2, window: Vec2) -> Place {
    let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(window.x, window.y));
    let size = size.min((under.size() - vec2(48.0, 48.0)).max(vec2(1.0, 1.0))).floor();
    let min = under.center() - size / 2.0;
    Place::of(Rect::from_min_size(min.round(), size), window)
  }
  /// The place of `r` anchored to given edges.
  pub fn anchored(r: Rect, size: Vec2, ax: Side, ay: Side) -> Place {
    Place {
      ax,
      ay,
      dx: if ax == Side::Start { r.min.x } else { size.x - r.max.x },
      dy: if ay == Side::Start { r.min.y - STRIP } else { size.y - r.max.y },
      w: r.width(),
      h: r.height(),
    }
  }
}

/// What a panel is on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shown {
  Open,
  /// its head alone, in its place
  Min,
  /// the window under the strip
  Max,
  /// gone from the board; its lamp, its menu row or the palette opens it again
  Closed,
  /// a window of its own
  Undocked,
}

impl Shown {
  /// On the board in its place: open, or minimized to its head.
  pub fn in_place(self) -> bool {
    matches!(self, Shown::Open | Shown::Min)
  }
  /// Whether what the panel `id` shows is drawn, and so read for it: open, maximized or in a window of its own; and minimized, where it has no
  /// head to be minimized to but goes to its smallest step.
  pub fn shows(self, id: PanelId) -> bool {
    match self {
      Shown::Open | Shown::Max | Shown::Undocked => true,
      Shown::Min => !id.has_head() && !matches!(id, PanelId::Vis(_)),
      Shown::Closed => false,
    }
  }
  /// Drawn in the main window: in its place, or maximized.
  pub fn on_screen(self) -> bool {
    matches!(self, Shown::Open | Shown::Min | Shown::Max)
  }
}

/// What two panels do where they come to overlap (the settings' Panels: `panel.overlap`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Overlap {
  /// both stay as they are, the one handled last in front
  #[default]
  Overlap,
  /// the one handled longer ago gives way: minimized to its head in its place, or closed where
  /// even its head would be covered
  GiveWay,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
  pub id: PanelId,
  pub place: Place,
  pub shown: Shown,
  /// when it was last opened, moved, sized or clicked (a count): the one handled last is in
  /// front, and the one handled longer ago gives way where panels give way
  #[serde(alias = "opened")]
  pub touched: u64,
  /// the cells its padlock holds it on (`vis.lock`), where it is shut: a visual that follows the
  /// cursor or the selection
  #[serde(default)]
  pub lock: Option<Lock>,
  /// a visual drawn as the paper printed it (`vis.paper`)
  #[serde(default)]
  pub paper: bool,
}

/// The cells a panel's padlock holds it on (ui/spec.html, Holding a panel on its cells), by their
/// coordinates: a word of 32 cells, a tile, or a rectangle, whatever the pattern does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Lock {
  /// the upper left cell
  pub x: i64,
  pub y: i64,
  /// the cells across and down
  pub w: u64,
  pub h: u64,
}

impl Lock {
  /// The word of 32 cells `(x, y)` lies in.
  pub fn word(x: i64, y: i64) -> Lock {
    Lock { x: x.div_euclid(32) * 32, y, w: 32, h: 1 }
  }
  /// The tile of plain cells' grid `(x, y)` lies in: 64 × 64 cells.
  pub fn tile(x: i64, y: i64) -> Lock {
    Lock { x: x.div_euclid(64) * 64, y: y.div_euclid(64) * 64, w: 64, h: 64 }
  }
  pub fn of(r: ghl::Rect) -> Lock {
    Lock { x: r.x, y: r.y, w: r.w, h: r.h }
  }
  pub fn rect(self) -> ghl::Rect {
    ghl::Rect::new(self.x, self.y, self.w, self.h)
  }
  /// Its middle cell.
  pub fn middle(self) -> (i64, i64) {
    (self.x.saturating_add((self.w / 2).min(i64::MAX as u64) as i64), self.y.saturating_add((self.h / 2).min(i64::MAX as u64) as i64))
  }
}

/// A set of visuals kept under a digit (ui/spec.html, Boards: F and the digit): each with its place
/// and whether it was maximized. A shipped one names its visuals alone, laid out beside the
/// window's other panels when it is brought back ([`crate::layout::pack`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisBoard {
  /// what a shipped one is called
  #[serde(default)]
  pub name: Option<String>,
  pub visuals: Vec<BoardVis>,
}

/// A visual of a kept board.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardVis {
  pub vis: crate::vis::VisId,
  /// its panel's place (`None`: laid out when it is brought back, or it has no panel)
  #[serde(default)]
  pub place: Option<Place>,
  #[serde(default)]
  pub max: bool,
  /// the cells its padlock held it on
  #[serde(default)]
  pub lock: Option<Lock>,
  /// drawn as the paper printed it
  #[serde(default)]
  pub paper: bool,
}

/// The digits a board is kept under.
pub const VIS_BOARDS: usize = 9;

/// The board under `d` (1 to 9): the one kept there, else the one shipped (`None`: neither).
pub fn vis_board(kept: &std::collections::BTreeMap<u8, VisBoard>, d: u8) -> Option<VisBoard> {
  let i = (d as usize).checked_sub(1)?;
  kept.get(&d).cloned().or_else(|| VisBoard::shipped().get(i).cloned().flatten())
}

impl VisBoard {
  /// The boards as shipped, under 1 to 6 (ui/spec.html, Boards); the rest empty.
  pub fn shipped() -> Vec<Option<VisBoard>> {
    use crate::vis::VisId::*;
    let of = |name: &str, v: &[crate::vis::VisId]| {
      Some(VisBoard { name: Some(name.into()), visuals: v.iter().map(|&vis| BoardVis { vis, place: None, max: false, lock: None, paper: false }).collect() })
    };
    let mut b = vec![
      of("The rule", &[Network, GateRows, Word]),
      of("The memo", &[Quadtree, Computed, MemoEntry, MemoTable]),
      of("Plain cells", &[Selection, Tiles, Strips, Events]),
      of("The GPU", &[Epoch, LightCone, Lanes, Machine]),
      of("The race", &[Holder, Races, Film]),
      of("The results", &[WhyFloor, Suite, XlRate]),
    ];
    b.resize(VIS_BOARDS, None);
    b
  }
}

/// A board: the panels with their places, and which are linked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
  pub panels: Vec<Panel>,
  /// pairs of linked panels, the lower id first
  pub links: Vec<(PanelId, PanelId)>,
  /// the panel opened over a small window, where every panel but the readout is closed to its
  /// lamp and one is open at a time
  pub called: Option<PanelId>,
  /// the visual that has the middle of the window (`vis.middle`), the universe a small view in its
  /// corner; its panel is on the board as it was, to be put back so
  pub middle: Option<crate::vis::VisId>,
}

impl Default for Board {
  fn default() -> Self {
    Board {
      panels: PanelId::all()
        .enumerate()
        .map(|(i, id)| Panel { id, place: id.shipped(), shown: if id.shipped_open() { Shown::Open } else { Shown::Closed }, touched: i as u64, lock: None, paper: false })
        .collect(),
      links: SHIPPED_LINKS.to_vec(),
      called: None,
      middle: None,
    }
  }
}

impl Board {
  /// The board as shipped, laid out for a window of `window` points: the drawing's panels where it
  /// has them, in a window smaller than the drawing on an axis fitted along it (`fit_spans`),
  /// each first at the step of detail it has in the drawing, else at its least, so that no two of
  /// them meet; any that are left meet as little as their least sizes let them. Two shipped linked
  /// one on the other are as wide as one another in every window. The boards' panel is open where all
  /// have room at the drawing's steps, and else closed to its lamp: it shows nothing that F and a digit do not say.
  pub fn shipped_in(window: Vec2) -> Board {
    if let Some(b) = Board::fitted(window, true) {
      return b;
    }
    let mut b = Board::fitted(window, false).expect("laid out however small the window is");
    b.panel_mut(PanelId::Boards).shown = Shown::Closed;
    b
  }

  /// [`Board::shipped_in`] with the boards' panel among the others, where all of them have room for what the drawing shows in them; or without
  /// it, whatever room there is.
  fn fitted(window: Vec2, boards: bool) -> Option<Board> {
    let mut board = Board::default();
    let drawn: Vec<(PanelId, Rect)> = PanelId::all().filter(|&id| boards || id != PanelId::Boards).filter_map(|id| id.drawn().map(|r| (id, r))).collect();
    let anchors: Vec<Place> = drawn.iter().map(|&(id, _)| id.shipped()).collect();
    // what each keeps: the least size it is drawn at as the drawing has it; for want of room, that of the step it is at there; or of its least step
    #[derive(Clone, Copy, PartialEq)]
    enum Keeps {
      AsDrawn,
      ItsStep,
      Least,
    }
    let kept = |id: PanelId, r: Rect, k: Keeps| -> Vec2 {
      let steps = id.steps();
      let step = if k == Keeps::Least { 0 } else { steps.iter().rposition(|s| s.x <= r.width() + 0.5 && s.y <= r.height() + 0.5).unwrap_or(0) };
      let drawn = if let (PanelId::Vis(v), Keeps::AsDrawn) = (id, k) { v.drawn().map_or(Vec2::ZERO, |d| d.at.1) } else { Vec2::ZERO };
      steps[step].max(drawn).min(r.size())
    };
    let overlap = |a: (f32, f32), b: (f32, f32)| a.0 < b.1 - 0.5 && b.0 < a.1 - 0.5;
    let axis = |a: usize| -> Option<Vec<(f32, f32)>> {
      let (origin, drawn_len, len) = if a == 0 { (0.0, AS_DRAWN.x, window.x) } else { (STRIP, AS_DRAWN.y - STRIP, window.y - STRIP) };
      let range = |r: Rect, a: usize| if a == 0 { (r.min.x, r.max.x) } else { (r.min.y, r.max.y) };
      let before = |i: usize, j: usize| overlap(range(drawn[i].1, 1 - a), range(drawn[j].1, 1 - a)) && range(drawn[i].1, a).1 <= range(drawn[j].1, a).0 + 0.5;
      // the panels linked that are as long as one another along this axis: one length for the two
      let place_of = |id: PanelId| drawn.iter().position(|d| d.0 == id);
      let alike: Vec<(usize, usize)> = SHIPPED_LINKS.iter().filter_map(|l| place_of(l.0).zip(place_of(l.1))).filter(|&(i, j)| range(drawn[i].1, a) == range(drawn[j].1, a)).collect();
      let spans = |k: Keeps| -> Vec<Span> {
        let mut v: Vec<Span> = drawn
          .iter()
          .zip(&anchors)
          .map(|(&(id, r), p)| {
            let (lo, hi) = range(r, a);
            Span { lo: lo - origin, hi: hi - origin, keep: kept(id, r, k)[a], start: (if a == 0 { p.ax } else { p.ay }) == Side::Start }
          })
          .collect();
        for &(i, j) in &alike {
          let keep = v[i].keep.max(v[j].keep);
          (v[i].keep, v[j].keep) = (keep, keep);
        }
        v
      };
      let fit = |k: Keeps| fit_spans(&spans(k), &before, drawn_len, len);
      let whole = fit(Keeps::AsDrawn);
      if boards && whole.is_none() {
        return None;
      }
      let fitted = whole.or_else(|| fit(Keeps::ItsStep)).or_else(|| fit(Keeps::Least));
      // too small for even the least sizes: each at its least, from the edge it is nearest
      let mut fitted = fitted.unwrap_or_else(|| spans(Keeps::Least).iter().map(|s| (if s.start { 0.0 } else { len - s.keep }, s.keep)).collect());
      for &(i, j) in &alike {
        let (x, y) = (fitted[i], fitted[j]);
        let from = x.0.max(y.0);
        let one = (from, (x.0 + x.1).min(y.0 + y.1) - from);
        (fitted[i], fitted[j]) = (one, one);
      }
      Some(fitted.into_iter().map(|(at, size)| (at + origin, size)).collect())
    };
    let (xs, ys) = (axis(0)?, axis(1)?);
    for (k, &(id, _)) in drawn.iter().enumerate() {
      // (edges on whole points: two panels that touch share an edge, rounded once)
      let r = Rect::from_min_max(pos2(xs[k].0.round(), ys[k].0.round()), pos2((xs[k].0 + xs[k].1).round(), (ys[k].0 + ys[k].1).round()));
      let p = &anchors[k];
      if let Some(panel) = board.panels.iter_mut().find(|q| q.id == id) {
        panel.place = Place::anchored(r, window, p.ax, p.ay);
      }
    }
    Some(board)
  }

  /// A board laid out from the board as shipped `from`, brought up to this one ([`SHIPPED`]) for a window
  /// of `window` points: one laid out from none is laid out as shipped. What a person has made of an older
  /// one stays as it is; two panels shipped linked since, which still stand on one another as they were
  /// shipped and are linked to nothing, are linked; and a panel shipped since is open where it is shipped, if nothing else is there.
  pub fn bring_up(&mut self, from: u32, window: Vec2) {
    if from == 0 {
      *self = Board::shipped_in(window);
    }
    if from == 1 {
      self.complete();
      let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(window.x, window.y));
      for (a, b) in SHIPPED_LINKS {
        let r = [a, b].map(|id| crate::layout::in_place(self, id, window, under));
        let on = [a, b].iter().all(|&id| self.panel(id).shown == Shown::Open && !self.links.iter().any(|l| l.0 == id || l.1 == id));
        if on && (r[0].min.x, r[0].max.x) == (r[1].min.x, r[1].max.x) && crate::layout::touching(r[0], r[1]).is_some() {
          self.chain(a, b, true, window);
        }
      }
    }
    if (1..3).contains(&from) {
      self.complete();
      let new = Board::shipped_in(window).panel(PanelId::Boards).clone();
      let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(window.x, window.y));
      let place = new.place.rect(window).expand(1.0);
      let free = !self.panels.iter().any(|p| p.shown.in_place() && !p.id.is_window() && crate::layout::in_place(self, p.id, window, under).intersects(place));
      if new.shown == Shown::Open && free && self.panel(PanelId::Boards).shown == Shown::Closed {
        let p = self.panel_mut(PanelId::Boards);
        (p.place, p.shown) = (new.place, Shown::Open);
      }
    }
  }

  /// The links of panels that do not touch in a window of this size, gone: a link holds while they do. One that comes back to its place (opened, put
  /// back from maximized or undocked, brought into a smaller window) where the group has moved away from it is no longer linked. A minimized panel
  /// touches by its place, not by its head. Whether there were any.
  pub fn unlink_apart(&mut self, window: Vec2) -> bool {
    let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(window.x, window.y));
    let was = self.links.len();
    // (a group that lost one keeps inside the window by itself: another of its links may not hold then)
    loop {
      let there = |id: PanelId| self.panel(id).shown.in_place();
      let at = |id| crate::layout::in_place(self, id, window, under);
      let apart: Vec<_> = self.links.iter().copied().filter(|&(a, b)| there(a) && there(b) && crate::layout::touching(at(a), at(b)).is_none()).collect();
      if apart.is_empty() {
        return self.links.len() < was;
      }
      self.links.retain(|l| !apart.contains(l));
    }
  }

  /// Every panel of this release on the board: a board kept by an earlier one gains the panels it
  /// did not have, in their shipped places and closed to their lamps (the console open).
  pub fn complete(&mut self) {
    for id in PanelId::all() {
      if !self.panels.iter().any(|p| p.id == id) {
        let shown = if id == PanelId::Console { Shown::Open } else { Shown::Closed };
        let touched = self.next_touch();
        self.panels.push(Panel { id, place: id.shipped(), shown, touched, lock: None, paper: false });
      }
    }
    // (the middle is an open visual's)
    if self.in_middle().is_none() {
      self.middle = None;
    }
  }
  pub fn panel(&self, id: PanelId) -> &Panel {
    self.panels.iter().find(|p| p.id == id).expect("every panel is on the board")
  }
  pub fn panel_mut(&mut self, id: PanelId) -> &mut Panel {
    self.panels.iter_mut().find(|p| p.id == id).expect("every panel is on the board")
  }
  fn next_touch(&self) -> u64 {
    self.panels.iter().map(|p| p.touched).max().map_or(0, |m| m + 1)
  }

  /// `id` and its group handled now: in front of every other panel, the group's panels keeping
  /// their order among themselves.
  pub fn raise(&mut self, id: PanelId) {
    let n = self.next_touch();
    let mut g = self.group(id);
    g.sort_by_key(|&p| (self.panel(p).touched, p));
    for (k, p) in g.into_iter().enumerate() {
      self.panel_mut(p).touched = n + k as u64;
    }
  }
  /// Opened where it was, at the size it had, in front (its lamp, its menu row, the palette, its
  /// key); a minimized one opens too. A maximized or undocked one stays so.
  pub fn open(&mut self, id: PanelId) {
    let p = self.panel_mut(id);
    if matches!(p.shown, Shown::Closed | Shown::Min) {
      p.shown = Shown::Open;
    }
    self.raise(id);
  }
  /// Gone to its lamp; its place, size and links are kept for when it opens again.
  pub fn close(&mut self, id: PanelId) {
    self.leave_middle(id);
    self.panel_mut(id).shown = Shown::Closed;
  }
  /// The panel that has the middle: a visual's, of those with a panel, that is not closed.
  pub fn in_middle(&self) -> Option<PanelId> {
    self.middle.map(PanelId::Vis).filter(|&id| id.has_panel() && self.panel(id).shown != Shown::Closed)
  }
  /// Out of the middle, where it has it, and on the board as it was. Whether it had it.
  pub fn leave_middle(&mut self, id: PanelId) -> bool {
    let had = self.in_middle() == Some(id);
    if had {
      self.middle = None;
    }
    had
  }
  /// Minimized, maximized or undocked, or back to its place where it is so already (the same
  /// button or key both ways); back, it is in front. In the middle a visual is as large as it gets:
  /// maximizing puts it back as it was.
  pub fn toggle(&mut self, id: PanelId, s: Shown) {
    if self.leave_middle(id) {
      if s != Shown::Max {
        self.panel_mut(id).shown = s;
      }
      return;
    }
    let p = self.panel_mut(id);
    p.shown = if p.shown == s { Shown::Open } else { s };
    if matches!(self.panel(id).shown, Shown::Open | Shown::Max) {
      self.raise(id);
    }
  }

  pub fn linked(&self, a: PanelId, b: PanelId) -> bool {
    self.links.contains(&link_key(a, b))
  }
  pub fn set_link(&mut self, a: PanelId, b: PanelId, on: bool) {
    let k = link_key(a, b);
    self.links.retain(|l| *l != k);
    if on && a != b {
      self.links.push(k);
    }
  }
  /// Two panels linked, or unlinked. Each group then keeps where its panels stand in a window of `size`
  /// points, anchored together to the edges it is nearest, so that another window moves it as one.
  pub fn chain(&mut self, a: PanelId, b: PanelId, on: bool, size: Vec2) {
    let before = self.clone();
    let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(size.x, size.y));
    self.set_link(a, b, on);
    for one in [a, b] {
      let rects: Vec<(PanelId, Rect)> = self.group(one).into_iter().map(|id| (id, crate::layout::in_place(&before, id, size, under))).collect();
      let whole = rects.iter().map(|r| r.1).reduce(|x, y| x.union(y)).expect("a group has its panel");
      let near = Place::of(whole, size);
      for (id, r) in rects {
        self.panel_mut(id).place = Place::anchored(r, size, near.ax, near.ay);
      }
    }
  }
  /// `id` and every panel joined to it by links, of those on the board in their places (a
  /// maximized, closed or undocked panel is out of its group while it is so).
  pub fn group(&self, id: PanelId) -> Vec<PanelId> {
    let in_place = |p: PanelId| self.panel(p).shown.in_place();
    let mut out = vec![id];
    if !in_place(id) {
      return out;
    }
    let mut i = 0;
    while i < out.len() {
      let a = out[i];
      for &(x, y) in &self.links {
        let other = match (x == a, y == a) {
          (true, _) => y,
          (_, true) => x,
          _ => continue,
        };
        if in_place(other) && !out.contains(&other) {
          out.push(other);
        }
      }
      i += 1;
    }
    out
  }
  /// The panels from the one handled longest ago to the one handled last: the order they are
  /// drawn in, the last in front.
  pub fn back_to_front(&self) -> Vec<PanelId> {
    let mut v: Vec<&Panel> = self.panels.iter().collect();
    v.sort_by_key(|p| (p.touched, p.id));
    v.into_iter().map(|p| p.id).collect()
  }
}

fn link_key(a: PanelId, b: PanelId) -> (PanelId, PanelId) {
  if a < b {
    (a, b)
  } else {
    (b, a)
  }
}

/// The edges a resize drags; none, a move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Edges {
  pub left: bool,
  pub right: bool,
  pub top: bool,
  pub bottom: bool,
}

impl Edges {
  pub const MOVE: Edges = Edges { left: false, right: false, top: false, bottom: false };
  pub const LEFT: Edges = Edges { left: true, right: false, top: false, bottom: false };
  pub const RIGHT: Edges = Edges { left: false, right: true, top: false, bottom: false };
  pub const TOP: Edges = Edges { left: false, right: false, top: true, bottom: false };
  pub const BOTTOM: Edges = Edges { left: false, right: false, top: false, bottom: true };
  pub const UPPER_LEFT: Edges = Edges { left: true, right: false, top: true, bottom: false };
  pub const UPPER_RIGHT: Edges = Edges { left: false, right: true, top: true, bottom: false };
  pub const LOWER_LEFT: Edges = Edges { left: true, right: false, top: false, bottom: true };
  pub const LOWER_RIGHT: Edges = Edges { left: false, right: true, top: false, bottom: true };
  /// The eight a panel is sized by, each with the words that name it ("by its left edge").
  pub const ALL: [(Edges, &'static str); 8] = [
    (Edges::LEFT, "left edge"),
    (Edges::RIGHT, "right edge"),
    (Edges::TOP, "top edge"),
    (Edges::BOTTOM, "bottom edge"),
    (Edges::UPPER_LEFT, "upper left corner"),
    (Edges::UPPER_RIGHT, "upper right corner"),
    (Edges::LOWER_LEFT, "lower left corner"),
    (Edges::LOWER_RIGHT, "lower right corner"),
  ];
  /// Whether this moves the panel rather than sizing it.
  pub fn is_move(self) -> bool {
    self == Edges::MOVE
  }
}
