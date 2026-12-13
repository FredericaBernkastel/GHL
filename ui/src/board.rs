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
  /// a visual of phase 4, a panel of its own (ui/spec.html, Visuals, in general)
  Vis(crate::vis::VisId),
}

impl PanelId {
  /// The panels that are not visuals.
  pub const ALL: [PanelId; 7] = [PanelId::Readout, PanelId::Drawer, PanelId::Frames, PanelId::Engines, PanelId::Probe, PanelId::Console, PanelId::Log];

  /// Every panel: those that are not visuals, then the visuals in their drawings' order.
  pub fn all() -> impl Iterator<Item = PanelId> {
    PanelId::ALL.into_iter().chain(crate::vis::ALL.iter().map(|i| PanelId::Vis(i.id)))
  }

  pub fn name(self) -> &'static str {
    match self {
      PanelId::Readout => "Readout",
      PanelId::Drawer => "Patterns",
      PanelId::Frames => "Frames",
      PanelId::Engines => "Engines",
      PanelId::Probe => "Under the cursor",
      PanelId::Console => "Overlays",
      PanelId::Log => "Log",
      PanelId::Vis(v) => v.name(),
    }
  }
  pub fn icon(self) -> &'static str {
    match self {
      PanelId::Readout => "gauge",
      PanelId::Drawer => "library",
      PanelId::Frames => "activity",
      PanelId::Engines => "cpu",
      PanelId::Probe => "crosshair-2-dot",
      PanelId::Console => "layers",
      PanelId::Log => "logs",
      // (a visual's head wears its lamp's pictogram; this is for the lists that name panels)
      PanelId::Vis(_) => "layers",
    }
  }
  /// Whether it has a head of the board's (the drawer): the readout has none, and the instruments
  /// draw their own as the main window's drawing has them (a large head, or a tag).
  pub fn has_head(self) -> bool {
    matches!(self, PanelId::Drawer)
  }
  /// Whether it stands on the board's plate (the drawer): the instruments draw their own, or none.
  pub fn has_plate(self) -> bool {
    matches!(self, PanelId::Drawer)
  }
  /// Its steps of detail: the least size each needs, in points, the smallest first.
  pub fn steps(self) -> &'static [Vec2] {
    const READOUT: [Vec2; 3] = [vec2(280.0, 92.0), vec2(320.0, 150.0), vec2(460.0, 300.0)];
    const DRAWER: [Vec2; 3] = [vec2(200.0, 140.0), vec2(280.0, 240.0), vec2(560.0, 420.0)];
    // (the instruments' steps as the main window's drawing has them at its own sizes: Frames 256 ×
    // 190, Under the cursor 220 × 210, the console 296 × 164)
    const FRAMES: [Vec2; 3] = [vec2(256.0, 90.0), vec2(256.0, 190.0), vec2(560.0, 400.0)];
    const ENGINES: [Vec2; 3] = [vec2(240.0, 90.0), vec2(330.0, 250.0), vec2(520.0, 460.0)];
    const PROBE: [Vec2; 3] = [vec2(200.0, 100.0), vec2(220.0, 200.0), vec2(300.0, 300.0)];
    const CONSOLE: [Vec2; 3] = [vec2(150.0, 70.0), vec2(290.0, 160.0), vec2(460.0, 330.0)];
    const LOG: [Vec2; 3] = [vec2(300.0, 80.0), vec2(420.0, 200.0), vec2(720.0, 420.0)];
    match self {
      PanelId::Readout => &READOUT,
      PanelId::Drawer => &DRAWER,
      PanelId::Frames => &FRAMES,
      PanelId::Engines => &ENGINES,
      PanelId::Probe => &PROBE,
      PanelId::Console => &CONSOLE,
      PanelId::Log => &LOG,
      PanelId::Vis(v) => &v.info().steps,
    }
  }
  pub fn min_size(self) -> Vec2 {
    self.steps()[0]
  }
  /// The height of the panel minimized: its head, or where it has none, its smallest step's.
  pub fn min_height(self) -> f32 {
    if self.has_head() {
      crate::layout::HEAD
    } else {
      self.min_size().y
    }
  }
  /// Where it stands on the board as shipped, at 2560 × 1440 (anchored to the nearest edges, so
  /// that any window keeps the distances).
  pub fn shipped(self) -> Place {
    match self {
      PanelId::Readout => Place { ax: Side::Start, ay: Side::Start, dx: 16.0, dy: 12.0, w: 520.0, h: 168.0 },
      PanelId::Drawer => Place { ax: Side::Start, ay: Side::Start, dx: 16.0, dy: 180.0, w: 340.0, h: 640.0 },
      // the main window's drawing: Frames at the top right, Under the cursor at the right, the
      // console at the lower left
      PanelId::Frames => Place { ax: Side::End, ay: Side::Start, dx: 0.0, dy: 24.0, w: 256.0, h: 190.0 },
      PanelId::Engines => Place { ax: Side::End, ay: Side::Start, dx: 0.0, dy: 238.0, w: 360.0, h: 270.0 },
      PanelId::Probe => Place { ax: Side::End, ay: Side::Start, dx: 0.0, dy: 522.0, w: 220.0, h: 210.0 },
      PanelId::Console => Place { ax: Side::Start, ay: Side::End, dx: 0.0, dy: 12.0, w: 296.0, h: 164.0 },
      PanelId::Log => Place { ax: Side::End, ay: Side::End, dx: 0.0, dy: 16.0, w: 560.0, h: 260.0 },
      // a visual opened by name stands at the right under Frames, at its picture's step; a
      // board places it where the board says
      PanelId::Vis(v) => {
        let s = v.info().steps[1];
        Place { ax: Side::End, ay: Side::Start, dx: 0.0, dy: 238.0, w: s.x, h: s.y }
      }
    }
  }
  /// Whether it is on the board as shipped, or closed to its lamp: the instruments are opened by
  /// their keys (I, Shift+I) and lamps, the readout, the drawer and the console are there.
  pub fn shipped_open(self) -> bool {
    matches!(self, PanelId::Readout | PanelId::Drawer | PanelId::Console)
  }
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
}

/// A board: the panels with their places, and which are linked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
  pub panels: Vec<Panel>,
  /// pairs of linked panels, the lower id first
  pub links: Vec<(PanelId, PanelId)>,
  /// the panel opened over a small window, where every panel but the readout is closed to its
  /// lamp and one is open at a time
  #[serde(default)]
  pub called: Option<PanelId>,
}

impl Default for Board {
  fn default() -> Self {
    Board {
      panels: PanelId::all()
        .enumerate()
        .map(|(i, id)| Panel { id, place: id.shipped(), shown: if id.shipped_open() { Shown::Open } else { Shown::Closed }, touched: i as u64 })
        .collect(),
      links: Vec::new(),
      called: None,
    }
  }
}

impl Board {
  /// Every panel of this release on the board: a board kept by an earlier one gains the panels it
  /// did not have, in their shipped places and closed to their lamps (the console open).
  pub fn complete(&mut self) {
    for id in PanelId::all() {
      if !self.panels.iter().any(|p| p.id == id) {
        let shown = if id == PanelId::Console { Shown::Open } else { Shown::Closed };
        let touched = self.next_touch();
        self.panels.push(Panel { id, place: id.shipped(), shown, touched });
      }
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
    self.panel_mut(id).shown = Shown::Closed;
  }
  /// Minimized, maximized or undocked, or back to its place where it is so already (the same
  /// button or key both ways); back, it is in front.
  pub fn toggle(&mut self, id: PanelId, s: Shown) {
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
