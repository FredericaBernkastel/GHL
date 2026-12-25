//! The one function from the window's size and scale factor and the board to every region's
//! rectangle and state (ui/spec.html, Anatomy of the window: Sizes, and what gives way), and the
//! geometry of panels: how an edge snaps, which panels touch. The board itself is
//! [`crate::board`]'s, and a drag's arithmetic [`crate::gesture`]'s.
//!
//! Everything here is in points, the unit egui lays out in; a point is `scale` device pixels.
//! Nothing here reads anything but its arguments.

use egui::{pos2, vec2, Pos2, Rect, Vec2};

pub use crate::board::{Board, Edges, Overlap, Panel, PanelId, Place, Shown, Side};

/// The top strip's height.
pub const STRIP: f32 = 44.0;
/// How far under the strip the board's top panels stand (Frames' 24).
pub const TOP_MARGIN: f32 = 24.0;
/// How near an edge comes before it snaps: nearer than this.
pub const SNAP: f32 = 10.0;
/// The drawer's head with its plate around it (`.drawer`: 14 above, the head's line of 30, and 14
/// under it): what it is moved by, and all of it that stays minimized.
pub const HEAD: f32 = 58.0;
/// The drawer's tab (`.k-grip`): its width and its height, and how far under the drawer's top it is, under the
/// drawer's head as the main window's drawing has it.
pub const TAB: Vec2 = vec2(14.0, 56.0);
pub const TAB_TOP: f32 = 46.0;
/// How far out the reticle reaches where it is about no cell: it rests in the middle of what no panel covers while the universe has the
/// focus.
pub const RETICLE: f32 = 46.0;
/// The room the words of a view with nothing in it take (`view.lost`), three lines and their control, and how far under the reticle they
/// stand.
pub const NOTHING: Vec2 = vec2(320.0, 104.0);
/// And as wide as the one that says how far off the pattern is may be, with the longest numbers it writes.
const NOTHING_WIDEST: f32 = 420.0;
const NOTHING_UNDER: f32 = 14.0;
/// A panel's small button (`.k-ctl > i`), and the chain on a seam (`.k-link`): a square of 18 points, its icon
/// of 12; a panel's are two apart.
pub const CTL: f32 = 18.0;
pub const CTL_GAP: f32 = 2.0;
/// How far outside a panel's edge the pointer takes the edge to size the panel, and how far
/// inside: the line drawn lies in the middle of what takes it, so a pointer aimed at the line
/// takes it on either side.
pub const GRAB_OUT: f32 = 7.5;
pub const GRAB_IN: f32 = 6.0;
/// How far from a corner, along each of its two edges, the pointer takes the corner.
pub const GRAB_CORNER: f32 = 24.0;
/// The window's own border, where it has no frame of Windows' own and is not maximized: the
/// pointer there sizes the window, and a panel's edge on the window's edge is taken inside it.
pub const WINDOW_BORDER: f32 = 6.0;
/// Under these the window is small: one menu button, panels one at a time.
pub const SMALL_W: f32 = 1280.0;
pub const SMALL_H: f32 = 720.0;
/// The smallest window Windows is allowed to make.
pub const MIN_W: f32 = 640.0;
pub const MIN_H: f32 = 360.0;

/// How much of the top strip there is room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
  /// the menus as one button that opens them as a list
  pub menu_button: bool,
  /// the kinds of tools shown, of [`TOOL_KINDS`], the run's first
  pub tool_kinds: usize,
  /// where the first tool begins: the tools in the middle of the strip, as the main window's
  /// drawing has them, where they fit there; else as near the middle as they fit after the menus
  pub tools_x: f32,
  pub file_name: bool,
  /// the line of what the engines do in the background (`frame.background`), while the readout,
  /// whose line it is, is closed, and where there is room for it after the menus and the tools;
  /// where there is not for it and the file's name both, it takes the name's place and shows the
  /// name while nothing runs
  pub background: bool,
}

/// What stands round the keyboard of the keys panel, across and down: its plate's edges, its head, the line under it.
pub const KEYS_ROUND: Vec2 = vec2(52.0, 112.0);

/// The kinds of tools, in the order they stay: the run's, the view's, the file's, the switches.
pub const TOOL_KINDS: [(&str, &[&str]); 4] = [
  ("run", &["run.rewind", "run.play", "run.step", "run.slower", "run.faster", "run.max"]),
  ("edit", &["edit.draw", "edit.select", "edit.copy", "edit.paste", "edit.undo", "edit.redo"]),
  ("view", &["view.zoom-out", "view.zoom-in", "view.fit", "view.cursor"]),
  ("switches", &["overlay.tiles", "light.activity", "full.toggle", "own.shot"]),
];
/// A tool (`.k-tool`): a square of 32, 4 from the next (`.k-tools`); between two kinds a hairline
/// with its room, 19 more (`.k-sep`: 1 wide, 7 either side of it, and the gap after it).
pub const TOOL_W: f32 = 32.0;
pub const TOOL_GAP: f32 = 4.0;
pub const SEP_W: f32 = 19.0;
/// The program's name with the 24 before it and the 14 after it (`.win .top`, `.brand`: Rajdhani
/// Bold at 15 points, 23.56 wide, letter-spaced .16 em after each of its three letters).
pub const NAME_W: f32 = 24.0 + 23.5625 + 3.0 * 0.16 * 15.0 + 14.0;
/// The menus as one button: `Menus` and 10 either side of it.
pub const MENU_BUTTON_W: f32 = 20.0 + 39.8125;
/// The palette's field (`.k-input.pal`): 10 in, the search icon of 14, 10, `Find a command`, 10, its
/// key in brackets, 10; as wide as the main window's drawing has it.
pub const FIELD_W: f32 = 170.91;
/// The list that drops from it, as its own drawing has it.
pub const PALETTE_W: f32 = 580.0;
/// The file's name, and the 20 between it and the field.
pub const FILE_W: f32 = 200.0;
/// The line of what the engines do in the background.
pub const BACKGROUND_W: f32 = 277.0;
/// The strip's right group ends this far from the window's right edge (`.win .top .right`):
/// Windows' buttons ([`controls::WindowButtons`]), and 20 before them.
pub const RIGHT_W: f32 = 158.0;
/// The least room between the menus and the tools, and between the tools and the field.
pub const STRIP_GAP: f32 = 16.0;

/// The label's face as the program has it (Rajdhani Medium at 15 points): each printable ASCII
/// character's advance, from the space to the tilde, as egui lays it out (`x{c}x` less `xx`). A
/// name is as wide as its letters' advances, to a tenth of a point.
const LABEL_ADVANCE: [f32; 95] = [
  3.812, 3.562, 5.062, 10.125, 7.656, 10.844, 9.031, 2.781, 4.344, 4.344, 6.062, 8.031, 2.906, 4.688, 2.906, 6.000, 7.812, 4.812, 7.219, 7.500, 7.875, 7.344, 7.562, 5.938, 7.875,
  7.562, 2.906, 2.906, 7.906, 8.125, 8.125, 7.062, 11.250, 8.094, 8.219, 8.125, 8.344, 7.188, 6.844, 8.125, 8.562, 3.625, 7.562, 8.062, 6.750, 10.562, 8.719, 8.281, 7.875, 8.406,
  8.062, 8.312, 6.406, 8.312, 7.594, 11.938, 7.719, 7.500, 7.406, 4.438, 6.000, 4.438, 7.188, 5.562, 4.156, 7.594, 7.656, 5.969, 7.656, 7.375, 4.781, 7.656, 7.688, 3.312, 3.312,
  6.656, 3.312, 11.656, 7.688, 7.500, 7.656, 7.594, 4.844, 6.500, 5.219, 7.688, 6.469, 10.281, 6.406, 6.938, 6.281, 4.531, 3.219, 4.531, 8.031,
];

/// A name's width at the label's size, by [`LABEL_ADVANCE`] (a letter outside ASCII as an M).
pub fn label_width(name: &str) -> f32 {
  name.chars().map(|c| (c as usize).checked_sub(32).and_then(|i| LABEL_ADVANCE.get(i)).copied().unwrap_or(10.5625)).sum()
}

/// The width of the menus' row, from their names: each name at the label's size and 10 either
/// side of it (`.k-menu > span`).
pub fn menus_width(names: &[&str]) -> f32 {
  names.iter().map(|n| label_width(n) + 20.0).sum()
}

/// The width of the first `kinds` kinds of tools, with the hairlines between them.
pub fn tools_width(kinds: usize) -> f32 {
  let n: usize = TOOL_KINDS[..kinds].iter().map(|(_, t)| t.len()).sum();
  if n == 0 {
    return 0.0;
  }
  n as f32 * (TOOL_W + TOOL_GAP) - TOOL_GAP + kinds.saturating_sub(1) as f32 * SEP_W
}

/// A panel as the layout places it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelBox {
  pub id: PanelId,
  pub rect: Rect,
  /// what it is drawn as: the board's, or given way (minimized where it would overlap and panels
  /// give way, closed in a small window)
  pub shown: Shown,
  /// the step of detail that fits it whole
  pub step: usize,
  /// its place from back to front: drawn after every panel of a lower one, and over it
  pub z: usize,
  /// it has the middle of the window, and the universe a corner of it (`vis.middle`): drawn as it
  /// is maximized, whatever it is on the board
  pub middle: bool,
}

impl PanelBox {
  /// Whether what it shows is seen, and so fetched and drawn ([`Shown::shows`]).
  pub fn seen(&self) -> bool {
    self.shown.shows(self.id)
  }

  /// The step a visual is drawn at in it ([`crate::vis::shown_step`]). In a window of its own, one
  /// the main window's drawing has on no plate is drawn on its plate, its head inside the window.
  pub fn vis_step(&self) -> usize {
    match self.id {
      // (in the middle, the step the universe's corner leaves room for: never the drawing's own)
      PanelId::Vis(_) if self.middle => self.step,
      PanelId::Vis(v) if self.shown != Shown::Undocked || v.drawn().is_none_or(|d| d.plate) => crate::vis::shown_step(v, self.step, self.rect.size()),
      _ => self.step,
    }
  }

  /// The room its visual draws over its top edge, where it is drawn on no plate.
  pub fn vis_above(&self) -> f32 {
    match self.id {
      PanelId::Vis(v) if self.shown != Shown::Undocked && !self.middle => crate::vis::above(v, self.step, self.rect.size()),
      _ => 0.0,
    }
  }
}

/// The corner the universe has in the visual that has the middle of the window (`vis.middle`), and
/// what that leaves of the visual, in points: `compose::vis::corner` works it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
  pub id: PanelId,
  /// where the cells are drawn, on whole device pixels
  pub cells: Rect,
  /// the line of its name over them, as wide as they are
  pub head: Rect,
  /// what the visual is laid out in, as in a panel of that size, and the step that fits it
  pub visual: Rect,
  pub step: usize,
  /// where the visual's left column ends, over the corner, where the corner stands in that column
  pub column_ends: Option<f32>,
}

/// The drawer's tab as the layout places it (`file.drawer-drawn`): on the drawer's edge that faces the window's
/// middle, its right one as shipped; while the drawer is away, at the edge of the window it stands nearest, as
/// high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
  pub rect: Rect,
  /// the drawer stands in the window's right half: the tab is on its left edge, or at the window's right
  pub mirrored: bool,
}

/// Where the tab of a drawer at `r`, shown as `shown`, is in a window `width` wide; none where the drawer has no
/// edge for it (it fills the window), or a window of its own.
fn tab(r: Rect, shown: Shown, width: f32) -> Option<Tab> {
  let mirrored = r.center().x > width / 2.0;
  let x = match (shown, mirrored) {
    (Shown::Max | Shown::Undocked, _) => return None,
    (Shown::Closed, false) => 0.0,
    (Shown::Closed, true) => width - TAB.x,
    (_, false) => r.max.x.min(width - TAB.x),
    (_, true) => (r.min.x - TAB.x).max(0.0),
  };
  // (beside a drawer shorter than that, one minimized to its head, in its middle)
  let y = r.min.y + TAB_TOP.min(((r.height() - TAB.y) / 2.0).max(0.0).floor());
  Some(Tab { rect: Rect::from_min_size(pos2(x, y), TAB), mirrored })
}

/// Every region of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
  pub size: Vec2,
  pub scale: f32,
  pub strip_rect: Rect,
  pub strip: Strip,
  pub panels: Vec<PanelBox>,
  /// in the clean view, what there is to see all the same: the panels in windows of their own, or
  /// while the screensaver plays its visuals (`vis.show`). The board is laid out in `panels` as it
  /// would be without it, and nothing of it is drawn
  pub clean: Option<Vec<PanelBox>>,
  /// the window is small: panels one at a time
  pub small: bool,
  /// the largest region no panel covers, where a pattern is fitted; while a visual covers the board,
  /// the region there is once it is put back
  pub free: Rect,
  /// where the universe is drawn while a visual has the middle (`vis.middle`): a small view in that
  /// visual's corner; else it has all of the window
  pub corner: Option<Corner>,
  /// the drawer's tab, which stays when the drawer is away
  pub tab: Option<Tab>,
  /// the message row, under the strip in the middle
  pub message: Rect,
  /// the keys panel, in the middle
  pub keys_panel: Rect,
  /// the palette's field in the strip, and the list that drops from it
  pub field: Rect,
  pub palette: Rect,
}

impl Layout {
  pub fn panel(&self, id: PanelId) -> Option<&PanelBox> {
    self.panels.iter().find(|p| p.id == id)
  }
  /// The panels there are to see: the board's, or in the clean view the few there are.
  pub fn there(&self) -> &[PanelBox] {
    self.clean.as_deref().unwrap_or(&self.panels)
  }
  /// The viewport: all of the window.
  pub fn viewport(&self) -> Rect {
    Rect::from_min_size(Pos2::ZERO, self.size)
  }
  /// The panels that cover cells: on the board in their places or maximized.
  pub fn covering(&self) -> impl Iterator<Item = &PanelBox> {
    self.panels.iter().filter(|p| p.shown.on_screen())
  }
  /// The panels drawn, from back to front: those in their places, or where a visual covers the
  /// board, that one and in front of it what is maximized and a window opened over it.
  pub fn drawn(&self) -> Vec<&PanelBox> {
    let mut v: Vec<&PanelBox> = self.covering().collect();
    v.sort_by_key(|p| p.z);
    if let Some(i) = v.iter().rposition(|p| p.shown == Shown::Max && matches!(p.id, PanelId::Vis(_))) {
      v.drain(..i);
      v.retain(|p| p.shown == Shown::Max || p.id.is_window());
    }
    v
  }
  /// The visual that covers the board, if one does: the one in the middle, or the front one of
  /// those maximized.
  pub fn cover(&self) -> Option<PanelId> {
    self.drawn().first().filter(|p| p.shown == Shown::Max && matches!(p.id, PanelId::Vis(_))).map(|p| p.id)
  }
  /// The closed panels that stand as lamps by themselves while the console is closed ([`Layout::lamps`]). (A visual is closed until it is
  /// first asked for; a window is opened by its command; the drawer by its tab, which stays.)
  pub fn closed(&self) -> impl Iterator<Item = PanelId> + '_ {
    self.panels.iter().filter(|b| b.shown == Shown::Closed && !matches!(b.id, PanelId::Vis(_) | PanelId::Drawer) && !b.id.is_window()).map(|b| b.id)
  }
  /// Where those lamps are, a row of cells in the window's lower left corner, or where a panel has that, in that corner of what no panel covers.
  /// The console has a lamp for every panel: only while it is closed itself do the closed ones, and it among them, stand by themselves.
  pub fn lamps(&self) -> Option<Rect> {
    if self.panel(PanelId::Console).is_some_and(|p| p.shown != Shown::Closed) {
      return None;
    }
    let size = controls::Shelf::size(self.closed().count());
    let of = [pos2(12.0, self.size.y - 12.0 - size.y), pos2(self.free.min.x + 12.0, self.free.max.y - 12.0 - size.y)].map(|at| Rect::from_min_size(at, size));
    let clear = |r: &Rect| !self.panels.iter().any(|p| p.shown.on_screen() && p.rect.shrink(0.5).intersects(*r));
    self.closed().next().map(|_| of.iter().copied().find(clear).unwrap_or(of[0]))
  }
  /// Where the words of a view with nothing in it stand, `size` of them, in what no panel covers: under the reticle about `at`, which
  /// reaches `out` from there, or over it where there is no room under it, or as near as there is any.
  pub fn nothing(&self, at: Pos2, out: f32, size: Vec2) -> Rect {
    let f = self.free;
    let (under, over) = (at.y + out + NOTHING_UNDER, at.y - out - NOTHING_UNDER - size.y);
    let top = if under + size.y > f.max.y && over >= f.min.y { over } else { under };
    let half = NOTHING_WIDEST.min(f.width()).max(size.x) / 2.0;
    let mid = at.x.min(f.max.x - half).max(f.min.x + half);
    Rect::from_min_size(pos2((mid - size.x / 2.0).round(), top.min(f.max.y - size.y).max(f.min.y).round()), size)
  }
  /// Whether `id` is on the board, and drawn nowhere because a visual covers it.
  pub fn is_covered(&self, id: PanelId) -> bool {
    self.panel(id).is_some_and(|p| p.shown.on_screen()) && !self.drawn().iter().any(|p| p.id == id)
  }
  /// The rectangles of the chrome, which the instruments' glow comes from: the strip and the panels
  /// drawn, around the corner the universe is in (no glow comes from cells).
  pub fn chrome(&self) -> Vec<Rect> {
    let mut v = vec![self.strip_rect];
    for p in self.drawn() {
      match self.corner.filter(|c| c.id == p.id) {
        Some(c) => v.extend(around(p.rect, c.cells)),
        None => v.push(p.rect),
      }
    }
    v
  }
  /// Whether `id` is drawn over every other panel.
  pub fn is_front(&self, id: PanelId) -> bool {
    self.drawn().last().is_some_and(|p| p.id == id)
  }
  /// The panel in front at a point, if any.
  pub fn panel_at(&self, at: Pos2) -> Option<&PanelBox> {
    self.drawn().into_iter().rev().find(|p| p.rect.contains(at))
  }
}

/// `r` without `hole`, which lies in it: what is over it, under it, and at its two sides.
fn around(r: Rect, hole: Rect) -> [Rect; 4] {
  [
    Rect::from_min_max(r.min, pos2(r.max.x, hole.min.y)),
    Rect::from_min_max(pos2(r.min.x, hole.max.y), r.max),
    Rect::from_min_max(pos2(r.min.x, hole.min.y), pos2(hole.min.x, hole.max.y)),
    Rect::from_min_max(pos2(hole.max.x, hole.min.y), pos2(r.max.x, hole.max.y)),
  ]
}

/// The step of detail of `id` that fits `size` whole.
pub fn step_for(id: PanelId, size: Vec2) -> usize {
  let s = id.steps();
  (0..s.len()).rev().find(|&i| s[i].x <= size.x + 0.5 && s[i].y <= size.y + 0.5).unwrap_or(0)
}

/// The rectangle of a panel shown as `shown` with its place at `r`.
fn shown_rect(id: PanelId, r: Rect, shown: Shown, under: Rect) -> Rect {
  match shown {
    // a visual maximized stands where the board's top panels do, 24 under the strip (its drawings
    // have it 1,372 tall on a window of 1,440)
    Shown::Max if matches!(id, PanelId::Vis(_)) => Rect::from_min_max(pos2(under.min.x, under.min.y + TOP_MARGIN), under.max),
    // (a panel with a largest size is maximized to it, where it stands)
    Shown::Max if id.max_size().is_some() => keep_inside(Rect::from_min_size(r.min, id.max_size().unwrap_or(r.size())), under),
    Shown::Max => under,
    Shown::Min => Rect::from_min_size(r.min, vec2(r.width(), id.min_height())),
    _ => r,
  }
}

/// Where a panel lies in a window of its own of `size`: all of it but the window's head.
pub fn in_own_window(size: Vec2) -> Rect {
  Rect::from_min_max(pos2(0.0, controls::TitleBar::HIGH.min(size.y)), size.to_pos2())
}

/// Where `id` stands in a window of `size`, `under` the strip: its place kept inside, and a group
/// moved as one, its members keeping their offsets from the group's own rectangle.
pub fn in_place(board: &Board, id: PanelId, size: Vec2, under: Rect) -> Rect {
  let own = board.panel(id).place.rect(size);
  let g = board.group(id);
  if g.len() < 2 {
    return keep_inside(own, under);
  }
  let whole = g.iter().map(|&q| board.panel(q).place.rect(size)).reduce(|a, b| a.union(b)).expect("a group of two or more");
  let d = keep_inside(whole, under).min - whole.min;
  keep_inside(own.translate(d), under)
}

/// The inside of a panel's plate (`.k-panel`: 14 16 14 20).
pub fn inside(r: Rect) -> Rect {
  Rect::from_min_max(pos2(r.min.x + 20.0, r.min.y + 14.0), pos2(r.max.x - 16.0, r.max.y - 14.0))
}

/// Keep `r` inside `bounds` by moving it, and shrink it only where it is larger.
pub fn keep_inside(r: Rect, bounds: Rect) -> Rect {
  let w = r.width().min(bounds.width());
  let h = r.height().min(bounds.height());
  let x = r.min.x.clamp(bounds.min.x, bounds.max.x - w);
  let y = r.min.y.clamp(bounds.min.y, bounds.max.y - h);
  Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// The layout of the window: `size` in points at `scale` pixels a point, the board, the menus'
/// names, and what panels do where they come to overlap.
pub fn layout(size: Vec2, scale: f32, board: &Board, menu_names: &[&str], overlap: Overlap) -> Layout {
  let size = vec2(size.x.max(1.0), size.y.max(STRIP + 1.0));
  let small = size.x < SMALL_W || size.y < SMALL_H;
  let strip_rect = Rect::from_min_size(Pos2::ZERO, vec2(size.x, STRIP));
  let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(size.x, size.y));

  // the panels: each at its place, kept inside the window under the strip, a group as one; from
  // the front back, so that where panels give way, the one behind is the one that does
  let mut order = board.back_to_front();
  // the visual in the middle is in front of all of them, but for a window opened over it since
  let middle = board.in_middle();
  if let Some(m) = middle {
    let from = order.iter().position(|&p| p == m).unwrap_or(0);
    let over: Vec<PanelId> = order[from..].iter().copied().filter(|p| p.is_window()).collect();
    order.retain(|p| *p != m && !over.contains(p));
    order.push(m);
    order.extend(over);
  }
  let z_of = |id: PanelId| order.iter().position(|&p| p == id).unwrap_or(0);
  // in a small window: the readout, and the one panel called over the universe
  let called = board.called.filter(|&c| c != PanelId::Readout && matches!(board.panel(c).shown, Shown::Open | Shown::Max));
  // (a window called over the visual in the middle, which has it again once the window is closed)
  let small_open = if small { called.filter(|c| c.is_window()).or(middle).or(called) } else { None };
  let mut boxes: Vec<PanelBox> = Vec::new();
  let mut placed: Vec<(PanelId, Rect)> = Vec::new();
  // where the panels stand, or will once what covers the board is put back
  let mut stands: Vec<Rect> = Vec::new();
  for &id in order.iter().rev() {
    let p = board.panel(id);
    // (in the middle a visual has the room it has maximized, whatever it is on the board)
    let mut shown = if middle == Some(id) { Shown::Max } else { p.shown };
    // a visual drawn over the cells has no panel: the board keeps its place, the layout none
    if !id.has_panel() {
      shown = Shown::Closed;
    }
    if small && id != PanelId::Readout && Some(id) != small_open && shown != Shown::Undocked {
      shown = Shown::Closed;
    }
    let mut rect = in_place(board, id, size, under);
    // a panel with a largest size stands between its least and its largest, whatever was kept
    if let Some(m) = id.max_size() {
      let n = id.min_size();
      rect = keep_inside(Rect::from_min_size(rect.min, rect.size().clamp(n, m)), under);
    }
    let mut r = shown_rect(id, rect, shown, under);
    if small && id == PanelId::Readout && shown == Shown::Open {
      // the readout's generation and state line, whole, in any window
      let m = id.min_size();
      r = keep_inside(Rect::from_min_size(r.min, vec2(r.width().max(m.x), r.height().max(m.y))), under);
    }
    // (a window is there for a while: no panel gives way to it, nor it to one)
    if overlap == Overlap::GiveWay && shown == Shown::Open && !small && !id.is_window() {
      // behind a panel it would overlap: minimized, in its place; closed where its head is covered too
      // (panels linked touch, and overlap where their group is larger than the window)
      let covered = |r: Rect| placed.iter().any(|(_, o)| o.intersect(r).area() > 0.5);
      if covered(r) {
        shown = Shown::Min;
        r = shown_rect(id, rect, shown, under);
        if covered(r) {
          shown = Shown::Closed;
        }
      }
    }
    if shown.in_place() && !id.is_window() {
      placed.push((id, r));
    }
    // the step its size fits, maximized as much as in its place: a visual maximized on a display of
    // 1920 × 1080 or larger has its fourth (`vis::S4`), in a smaller window the one that fits
    let step = step_for(id, r.size());
    boxes.push(PanelBox { id, rect: r, shown, step, z: z_of(id), middle: middle == Some(id) && shown == Shown::Max });
    // (what covers the whole board covers it for a while, and so does a window opened over it: a pattern is
    // fitted for the board as it is once that is put back)
    let own = if middle == Some(id) { p.shown } else { shown };
    if own.on_screen() && !id.is_window() {
      let whole = own == Shown::Max && id.max_size().is_none();
      stands.push(if whole { shown_rect(id, rect, Shown::Open, under) } else if own == shown { r } else { shown_rect(id, rect, own, under) });
    }
  }
  boxes.sort_by_key(|b| b.id);
  // the strip: the program's name and the menus at the left, the tools in the middle, the
  // palette's field and the file's name at the right, Windows' buttons at the right end. The line
  // of what runs in the background is the readout's, and the strip's only while the readout is
  // closed: then it has its room before the field first, for it has no other place. What gives way
  // then: the file's name first, then the tools a kind at a time, the switches first and the run's
  // last
  let readout_draws = boxes.iter().any(|b| b.id == PanelId::Readout && b.shown != Shown::Closed);
  let menu_button = small;
  let menus_end = NAME_W + if menu_button { MENU_BUTTON_W } else { menus_width(menu_names) };
  let field_x = |file: bool| size.x - RIGHT_W - if file { FILE_W } else { 0.0 } - FIELD_W;
  // the line's room, with the 20 between it and the field
  let line = if readout_draws { 0.0 } else { 20.0 + BACKGROUND_W };
  let line_fits = |file: bool| field_x(file) - line >= menus_end + STRIP_GAP;
  // where `kinds` kinds of tools begin, before a field at `end`: in the middle, else as near it
  // as they fit after the menus
  let tools_at = |kinds: usize, end: f32| -> Option<f32> {
    if kinds == 0 {
      return Some(menus_end);
    }
    let w = tools_width(kinds);
    let (lo, hi) = (menus_end + STRIP_GAP, end - STRIP_GAP - w);
    (hi >= lo).then(|| ((size.x - w) / 2.0).clamp(lo, hi))
  };
  let reserve = |file: bool| if line_fits(file) { line } else { 0.0 };
  let mut file_name = tools_at(TOOL_KINDS.len(), field_x(true) - reserve(true)).is_some();
  let tool_kinds = (0..=TOOL_KINDS.len()).rev().find(|&k| tools_at(k, field_x(file_name) - reserve(file_name)).is_some()).unwrap_or(0);
  let tools_x = tools_at(tool_kinds, field_x(file_name) - reserve(file_name)).unwrap_or(menus_end);
  let tools_end = if tool_kinds > 0 { tools_x + tools_width(tool_kinds) } else { menus_end };
  if field_x(file_name) < tools_end {
    file_name = false;
  }
  let background = !readout_draws && field_x(file_name) - 20.0 - STRIP_GAP - tools_end >= BACKGROUND_W;
  let field = Rect::from_min_size(pos2(field_x(file_name).max(0.0), 10.5), vec2(FIELD_W, 23.0));
  let strip = Strip { menu_button, tool_kinds, tools_x, file_name, background };
  let palette = Rect::from_min_size(pos2(field.min.x.min(size.x - PALETTE_W - 8.0).max(0.0), STRIP), vec2(PALETTE_W.min(size.x), (size.y - STRIP - 8.0).min(460.0)));

  let free = largest_free(under, &stands);
  // (let down from the strip by the hairlines it hangs on)
  let mw = (size.x - 2.0 * 24.0).min(640.0);
  let message = Rect::from_min_size(pos2(((size.x - mw) / 2.0).round(), STRIP + 14.0), vec2(mw, 38.0));
  let keys_panel = {
    // (the keyboard as large as the window lets it be, a letter's key 64 at the most, and what stands round it)
    let whole = controls::Keyboard::size(1.0) + vec2(4.0, 4.0);
    let most = vec2(size.x - 32.0, size.y - STRIP - 16.0) - KEYS_ROUND + vec2(4.0, 4.0);
    let unit = (most.x / whole.x).min(most.y / whole.y).clamp(24.0, 64.0).floor();
    let s = controls::Keyboard::size(unit) + KEYS_ROUND;
    Rect::from_min_size(pos2(((size.x - s.x) / 2.0).round(), ((size.y - s.y) / 2.0).round().max(STRIP + 8.0)), s)
  };
  let tab = boxes.iter().find(|b| b.id == PanelId::Drawer).and_then(|b| tab(b.rect, b.shown, size.x));
  Layout { size, scale, strip_rect, strip, panels: boxes, clean: None, small, free, corner: None, tab, message, keys_panel, field, palette }
}

/// The largest rectangle of `bounds` that none of `covered` overlaps.
pub fn largest_free(bounds: Rect, covered: &[Rect]) -> Rect {
  let mut xs: Vec<f32> = vec![bounds.min.x, bounds.max.x];
  let mut ys: Vec<f32> = vec![bounds.min.y, bounds.max.y];
  for c in covered {
    for x in [c.min.x, c.max.x] {
      if x > bounds.min.x && x < bounds.max.x {
        xs.push(x);
      }
    }
    for y in [c.min.y, c.max.y] {
      if y > bounds.min.y && y < bounds.max.y {
        ys.push(y);
      }
    }
  }
  xs.sort_by(f32::total_cmp);
  xs.dedup();
  ys.sort_by(f32::total_cmp);
  ys.dedup();
  let mut best = Rect::NOTHING;
  let mut best_area = 0.0;
  for (i, &x0) in xs.iter().enumerate() {
    for &x1 in &xs[i + 1..] {
      for (j, &y0) in ys.iter().enumerate() {
        for &y1 in &ys[j + 1..] {
          let r = Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
          let a = r.area();
          if a <= best_area {
            continue;
          }
          if covered.iter().all(|c| c.intersect(r).area() <= 0.01 || !c.intersects(r)) {
            best = r;
            best_area = a;
          }
        }
      }
    }
  }
  if best_area == 0.0 {
    bounds
  } else {
    best
  }
}

/// A seam: where a dragged panel meets an edge it snapped to, as a line to light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seam {
  pub a: Pos2,
  pub b: Pos2,
}

/// Overlap of two intervals, positive where they share some length.
fn shared(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
  a1.min(b1) - a0.max(b0)
}

/// Snap a rectangle being moved: an edge within [`SNAP`] of an edge it faces, along a stretch
/// the two share (another panel's, the window's, the strip's lower edge), jumps onto it, and an
/// end then within [`SNAP`] of the other's end lines up with it. `bounds` is the window under
/// the strip. Returns the rectangle and the seams to light.
pub fn snap_move(r: Rect, others: &[Rect], bounds: Rect) -> (Rect, Vec<Seam>) {
  // horizontal: the best dx, from panels' facing edges and the window's sides
  let mut best_x: Option<(f32, Option<Rect>)> = None;
  let mut consider_x = |d: f32, o: Option<Rect>| {
    if d.abs() < SNAP && best_x.is_none_or(|(b, _)| d.abs() < b.abs()) {
      best_x = Some((d, o));
    }
  };
  for o in others {
    if shared(r.min.y, r.max.y, o.min.y, o.max.y) > 0.0 {
      consider_x(o.max.x - r.min.x, Some(*o));
      consider_x(o.min.x - r.max.x, Some(*o));
    }
  }
  consider_x(bounds.min.x - r.min.x, None);
  consider_x(bounds.max.x - r.max.x, None);
  let mut best_y: Option<(f32, Option<Rect>)> = None;
  let mut consider_y = |d: f32, o: Option<Rect>| {
    if d.abs() < SNAP && best_y.is_none_or(|(b, _)| d.abs() < b.abs()) {
      best_y = Some((d, o));
    }
  };
  for o in others {
    if shared(r.min.x, r.max.x, o.min.x, o.max.x) > 0.0 {
      consider_y(o.max.y - r.min.y, Some(*o));
      consider_y(o.min.y - r.max.y, Some(*o));
    }
  }
  consider_y(bounds.min.y - r.min.y, None);
  consider_y(bounds.max.y - r.max.y, None);

  let mut out = r;
  let mut seams = Vec::new();
  if let Some((d, o)) = best_x {
    out = out.translate(vec2(d, 0.0));
    // side by side: line up a top or a bottom within reach, unless an edge snapped vertically
    if let (Some(o), None) = (o, best_y) {
      let dt = o.min.y - out.min.y;
      let db = o.max.y - out.max.y;
      let e = if dt.abs() <= db.abs() { dt } else { db };
      if e.abs() < SNAP {
        out = out.translate(vec2(0.0, e));
      }
    }
  }
  if let Some((d, o)) = best_y {
    out = out.translate(vec2(0.0, d));
    if let (Some(o), None) = (o, best_x) {
      let dl = o.min.x - out.min.x;
      let dr = o.max.x - out.max.x;
      let e = if dl.abs() <= dr.abs() { dl } else { dr };
      if e.abs() < SNAP {
        out = out.translate(vec2(e, 0.0));
      }
    }
  }
  if let Some((_, o)) = best_x {
    let x = if (out.min.x - o.map_or(bounds.min.x, |o| o.max.x)).abs() < 0.5 { out.min.x } else { out.max.x };
    let (y0, y1) = o.map_or((out.min.y, out.max.y), |o| (out.min.y.max(o.min.y), out.max.y.min(o.max.y)));
    seams.push(Seam { a: pos2(x, y0), b: pos2(x, y1) });
  }
  if let Some((_, o)) = best_y {
    let y = if (out.min.y - o.map_or(bounds.min.y, |o| o.max.y)).abs() < 0.5 { out.min.y } else { out.max.y };
    let (x0, x1) = o.map_or((out.min.x, out.max.x), |o| (out.min.x.max(o.min.x), out.max.x.min(o.max.x)));
    seams.push(Seam { a: pos2(x0, y), b: pos2(x1, y) });
  }
  (out, seams)
}

/// Where the pointer takes a panel drawn at `r` to size it by `e`, in a window whose area under the
/// strip is `under`: a band along an edge, [`GRAB_OUT`] outside the line and [`GRAB_IN`] inside
/// it; at a corner, the two bands' ends for [`GRAB_CORNER`] from it, an L that leaves the panel's
/// buttons alone. On the window's edge the band reaches [`WINDOW_BORDER`] further in, past the
/// border that sizes the window; it never reaches over the strip.
pub fn grab_zones(r: Rect, e: Edges, under: Rect) -> Vec<Rect> {
  let depth = |on_window: bool| GRAB_IN + if on_window { WINDOW_BORDER } else { 0.0 };
  let (dl, dr) = (depth(r.min.x <= under.min.x + 0.5), depth(r.max.x >= under.max.x - 0.5));
  let (dt, db) = (depth(r.min.y <= under.min.y + 0.5), depth(r.max.y >= under.max.y - 0.5));
  // the band across an edge: from outside the line to inside it
  let xl = r.min.x - GRAB_OUT..=r.min.x + dl;
  let xr = r.max.x - dr..=r.max.x + GRAB_OUT;
  let yt = r.min.y - GRAB_OUT..=r.min.y + dt;
  let yb = r.max.y - db..=r.max.y + GRAB_OUT;
  let along_x = r.min.x - GRAB_OUT..=r.max.x + GRAB_OUT;
  let along_y = r.min.y - GRAB_OUT..=r.max.y + GRAB_OUT;
  let zones = match (e.left, e.right, e.top, e.bottom) {
    (true, false, false, false) => vec![Rect::from_x_y_ranges(xl, along_y)],
    (false, true, false, false) => vec![Rect::from_x_y_ranges(xr, along_y)],
    (false, false, true, false) => vec![Rect::from_x_y_ranges(along_x, yt)],
    (false, false, false, true) => vec![Rect::from_x_y_ranges(along_x, yb)],
    (l, _, t, _) => {
      // a corner: along its horizontal edge, then along its vertical one
      let x_end = if l { r.min.x - GRAB_OUT..=r.min.x + GRAB_CORNER } else { r.max.x - GRAB_CORNER..=r.max.x + GRAB_OUT };
      let y_end = if t { r.min.y - GRAB_OUT..=r.min.y + GRAB_CORNER } else { r.max.y - GRAB_CORNER..=r.max.y + GRAB_OUT };
      vec![Rect::from_x_y_ranges(x_end, if t { yt } else { yb }), Rect::from_x_y_ranges(if l { xl } else { xr }, y_end)]
    }
  };
  zones.into_iter().map(|z| Rect::from_min_max(pos2(z.min.x, z.min.y.max(under.min.y)), z.max)).filter(|z| z.is_positive()).collect()
}

/// Snap the edges being dragged in a resize, as [`snap_move`] snaps a move.
pub fn snap_resize(r: Rect, edges: Edges, others: &[Rect], bounds: Rect) -> (Rect, Vec<Seam>) {
  let mut out = r;
  let mut seams = Vec::new();
  let near = |v: f32, targets: &[f32]| targets.iter().map(|t| t - v).filter(|d| d.abs() < SNAP).min_by(|a, b| a.abs().total_cmp(&b.abs()));
  let xs_l: Vec<f32> = others.iter().filter(|o| shared(r.min.y, r.max.y, o.min.y, o.max.y) > 0.0).map(|o| o.max.x).chain([bounds.min.x]).collect();
  let xs_r: Vec<f32> = others.iter().filter(|o| shared(r.min.y, r.max.y, o.min.y, o.max.y) > 0.0).map(|o| o.min.x).chain([bounds.max.x]).collect();
  let ys_t: Vec<f32> = others.iter().filter(|o| shared(r.min.x, r.max.x, o.min.x, o.max.x) > 0.0).map(|o| o.max.y).chain([bounds.min.y]).collect();
  let ys_b: Vec<f32> = others.iter().filter(|o| shared(r.min.x, r.max.x, o.min.x, o.max.x) > 0.0).map(|o| o.min.y).chain([bounds.max.y]).collect();
  if edges.left {
    if let Some(d) = near(r.min.x, &xs_l) {
      out.min.x += d;
      seams.push(Seam { a: pos2(out.min.x, out.min.y), b: pos2(out.min.x, out.max.y) });
    }
  }
  if edges.right {
    if let Some(d) = near(r.max.x, &xs_r) {
      out.max.x += d;
      seams.push(Seam { a: pos2(out.max.x, out.min.y), b: pos2(out.max.x, out.max.y) });
    }
  }
  if edges.top {
    if let Some(d) = near(r.min.y, &ys_t) {
      out.min.y += d;
      seams.push(Seam { a: pos2(out.min.x, out.min.y), b: pos2(out.max.x, out.min.y) });
    }
  }
  if edges.bottom {
    if let Some(d) = near(r.max.y, &ys_b) {
      out.max.y += d;
      seams.push(Seam { a: pos2(out.min.x, out.max.y), b: pos2(out.max.x, out.max.y) });
    }
  }
  (out, seams)
}

/// Where two panels touch: the side of `a` that `b` is at, and the middle of the stretch they
/// share (where the chain goes); `None` where they do not touch.
pub fn touching(a: Rect, b: Rect) -> Option<(crate::keys::Dir, Pos2)> {
  use crate::keys::Dir;
  const E: f32 = 0.75;
  let sy = shared(a.min.y, a.max.y, b.min.y, b.max.y);
  let sx = shared(a.min.x, a.max.x, b.min.x, b.max.x);
  if sy > 1.0 {
    let my = (a.min.y.max(b.min.y) + a.max.y.min(b.max.y)) / 2.0;
    if (a.max.x - b.min.x).abs() < E {
      return Some((Dir::Right, pos2(a.max.x, my)));
    }
    if (a.min.x - b.max.x).abs() < E {
      return Some((Dir::Left, pos2(a.min.x, my)));
    }
  }
  if sx > 1.0 {
    let mx = (a.min.x.max(b.min.x) + a.max.x.min(b.max.x)) / 2.0;
    if (a.max.y - b.min.y).abs() < E {
      return Some((Dir::Down, pos2(mx, a.max.y)));
    }
    if (a.min.y - b.max.y).abs() < E {
      return Some((Dir::Up, pos2(mx, a.min.y)));
    }
  }
  None
}

/// The room between a board's panels where it is packed.
pub const PACK_GAP: f32 = 10.0;

/// Where panels of `sizes` stand in `area` beside `taken` (the panels already there), each
/// [`PACK_GAP`] from what is near it: the first at the right, down the right side, then the next
/// column to its left. Each of `sizes` is a panel's sizes, the one it is wanted at first; the
/// first of them with room is taken. `None` where none has.
pub fn pack(area: Rect, taken: &[Rect], sizes: &[Vec<Vec2>]) -> Vec<Option<Rect>> {
  let mut held: Vec<Rect> = taken.to_vec();
  let mut out = Vec::new();
  for want in sizes {
    let mut found = None;
    for &s in want {
      if s.x > area.width() || s.y > area.height() {
        continue;
      }
      // against the area's edges, or a gap beside or under what is there
      let mut xs: Vec<f32> = vec![area.max.x - s.x];
      xs.extend(held.iter().map(|t| t.min.x - PACK_GAP - s.x));
      let mut ys: Vec<f32> = vec![area.min.y];
      ys.extend(held.iter().map(|t| t.max.y + PACK_GAP));
      xs.sort_by(|a, b| b.total_cmp(a));
      ys.sort_by(|a, b| a.total_cmp(b));
      let free = |r: Rect| area.expand(0.01).contains_rect(r) && held.iter().all(|t| !t.expand(PACK_GAP - 0.01).intersects(r));
      found = xs.iter().flat_map(|&x| ys.iter().map(move |&y| Rect::from_min_size(pos2(x, y), s))).find(|&r| free(r));
      if found.is_some() {
        break;
      }
    }
    if let Some(r) = found {
      held.push(r);
    }
    out.push(found);
  }
  out
}

#[cfg(test)]
mod pack_tests {
  use super::*;

  fn apart(rects: &[Rect]) {
    for (i, a) in rects.iter().enumerate() {
      for b in &rects[i + 1..] {
        assert!(!a.expand(PACK_GAP - 0.5).intersects(*b), "{a:?} and {b:?} a gap apart");
      }
    }
  }

  #[test]
  fn panels_stand_down_the_right_side_then_in_the_next_column_clear_of_what_is_there() {
    let area = Rect::from_min_max(pos2(0.0, 44.0), pos2(2560.0, 1440.0));
    // a panel at the top right, one at the right's foot
    let taken = [Rect::from_min_size(pos2(2272.0, 44.0), vec2(288.0, 228.0)), Rect::from_min_size(pos2(2294.0, 1100.0), vec2(266.0, 340.0))];
    let sizes = vec![vec![vec2(420.0, 300.0), vec2(288.0, 104.0)]; 5];
    let r = pack(area, &taken, &sizes);
    let got: Vec<Rect> = r.iter().map(|r| r.expect("room")).collect();
    let mut all = taken.to_vec();
    all.extend(&got);
    apart(&all);
    assert!(got.iter().all(|r| area.contains_rect(*r)));
    assert_eq!(got[0].min, pos2(2140.0, 282.0), "against the right edge, under the first");
    assert!(got[1].min.y > got[0].max.y || got[1].max.x < got[0].min.x, "then down, or the next column");
    // no room at the first size: the second; none at all: none
    let small = Rect::from_min_max(pos2(0.0, 44.0), pos2(300.0, 200.0));
    let r = pack(small, &[], &[vec![vec2(420.0, 300.0), vec2(288.0, 104.0)], vec![vec2(288.0, 104.0)], vec![vec2(288.0, 104.0)]]);
    assert_eq!(r[0], Some(Rect::from_min_size(pos2(12.0, 44.0), vec2(288.0, 104.0))));
    assert_eq!(r[2], None, "one more does not fit under it");
  }
}
