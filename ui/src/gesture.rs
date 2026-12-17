//! A panel moved or sized, by the pointer or by keys (ui/spec.html, Anatomy of the window: A
//! panel; Snapping, and groups): taken at a point by its head (a move, its group with it) or by
//! an edge or a corner (a size), and the board it makes at each point the pointer comes to. The
//! arithmetic alone: the app keeps the gesture, the chrome reports the pointer.
//!
//! Every board a gesture makes is made from the board it began on, so a pointer that goes back
//! puts everything back, and Esc is that board again.

use egui::{pos2, Pos2, Rect, Vec2};

use crate::{
  board::{Board, Edges, PanelId, Place},
  layout::{self, Layout, Seam, STRIP},
};

/// Whether a drag snaps: Ctrl held while dragging snaps nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snapping {
  On,
  Off,
}

/// A panel in hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Gesture {
  pub panel: PanelId,
  /// the edges taken; none, the panel moved by its head
  pub edges: Edges,
  /// where the pointer took it
  pub from: Pos2,
  /// the board as it was taken: what every step is made from, and what Esc puts back
  pub start: Board,
  /// the panels it moves (its group, for a move) with their places' rectangles and the rectangles
  /// drawn (a minimized one's, its head), as it was taken
  moved: Vec<(PanelId, Rect, Rect)>,
  /// the panels on screen that it does not move, as drawn when it was taken: what it snaps to
  others: Vec<Rect>,
  /// where its edges met what they snapped to at the last step: lines to light
  pub seams: Vec<Seam>,
}

impl Gesture {
  /// `panel` taken by `edges` at `from`, on `board` as `layout` draws it.
  pub fn begin(board: &Board, layout: &Layout, panel: PanelId, edges: Edges, from: Pos2) -> Gesture {
    let under = under(layout.size);
    let ids = if edges.is_move() { board.group(panel) } else { vec![panel] };
    let moved = ids
      .iter()
      .map(|&id| {
        let place = layout::in_place(board, id, layout.size, under);
        (id, place, layout.panel(id).filter(|b| b.shown.in_place()).map_or(place, |b| b.rect))
      })
      .collect();
    let others = layout.panels.iter().filter(|b| b.shown.in_place() && !ids.contains(&b.id)).map(|b| b.rect).collect();
    Gesture { panel, edges, from, start: board.clone(), moved, others, seams: Vec::new() }
  }

  /// The board with the pointer at `at`, in a window of `size` points.
  pub fn to(&mut self, at: Pos2, snapping: Snapping, size: Vec2) -> Board {
    let delta = at - self.from;
    let (rects, seams) = if self.edges.is_move() { self.moved_by(delta, snapping, size) } else { self.sized_by(delta, snapping, size) };
    self.seams = seams;
    let mut board = self.start.clone();
    if self.edges.is_move() {
      // a group keeps one anchor, the nearest edges of the whole, so that a smaller window moves
      // it as one; a panel alone takes its own nearest edges
      let whole = rects.iter().map(|r| r.1).reduce(|a, b| a.union(b)).unwrap_or(Rect::NOTHING);
      let anchor = Place::of(whole, size);
      for &(id, r) in &rects {
        board.panel_mut(id).place = if rects.len() > 1 { Place::anchored(r, size, anchor.ax, anchor.ay) } else { Place::of(r, size) };
      }
    } else {
      // sized, a panel keeps the edges it is anchored to
      for &(id, r) in &rects {
        let p = board.panel(id).place;
        board.panel_mut(id).place = Place::anchored(r, size, p.ax, p.ay);
      }
    }
    board
  }

  /// The group moved by `delta`, snapped by its outer edges, kept in the window.
  fn moved_by(&self, delta: Vec2, snapping: Snapping, size: Vec2) -> (Vec<(PanelId, Rect)>, Vec<Seam>) {
    let under = under(size);
    // snapped and kept in by what is drawn, and the places moved as far
    let whole = self.moved.iter().map(|m| m.2).reduce(|a, b| a.union(b)).unwrap_or(Rect::NOTHING);
    let (to, seams) = match snapping {
      Snapping::On => layout::snap_move(whole.translate(delta), &self.others, under),
      Snapping::Off => (whole.translate(delta), Vec::new()),
    };
    let shift = layout::keep_inside(to, under).min - whole.min;
    (self.moved.iter().map(|&(id, place, _)| (id, place.translate(shift))).collect(), seams)
  }

  /// The panel sized by its edges moved by `delta`, snapped, between its smallest and the window;
  /// a seam it shares with a panel it is linked to moves that panel's edge too, down to that
  /// panel's smallest.
  fn sized_by(&self, delta: Vec2, snapping: Snapping, size: Vec2) -> (Vec<(PanelId, Rect)>, Vec<Seam>) {
    let under = under(size);
    let e = self.edges;
    let r0 = self.moved[0].1;
    let mut r = r0;
    if e.left {
      r.min.x += delta.x;
    }
    if e.right {
      r.max.x += delta.x;
    }
    if e.top {
      r.min.y += delta.y;
    }
    if e.bottom {
      r.max.y += delta.y;
    }
    let (r, seams) = match snapping {
      Snapping::On => layout::snap_resize(r, e, &self.others, under),
      Snapping::Off => (r, Vec::new()),
    };
    let mut r = clamp_size(self.panel, r, e, under);
    // the linked panels across a dragged edge, and how far that edge may go before one of them is
    // at its smallest
    const SAME: f32 = 0.75;
    let neighbours: Vec<(PanelId, Rect)> = self
      .start
      .panels
      .iter()
      .filter(|p| p.id != self.panel && self.start.linked(self.panel, p.id) && p.shown.in_place())
      .map(|p| (p.id, layout::in_place(&self.start, p.id, size, under)))
      .collect();
    for &(id, o) in &neighbours {
      let m = id.min_size();
      if e.right && (o.min.x - r0.max.x).abs() < SAME {
        r.max.x = r.max.x.min(o.max.x - m.x);
      }
      if e.left && (o.max.x - r0.min.x).abs() < SAME {
        r.min.x = r.min.x.max(o.min.x + m.x);
      }
      if e.bottom && (o.min.y - r0.max.y).abs() < SAME {
        r.max.y = r.max.y.min(o.max.y - m.y);
      }
      if e.top && (o.max.y - r0.min.y).abs() < SAME {
        r.min.y = r.min.y.max(o.min.y + m.y);
      }
    }
    let mut out = vec![(self.panel, r)];
    for &(id, o) in &neighbours {
      let mut o2 = o;
      if e.right && (o.min.x - r0.max.x).abs() < SAME {
        o2.min.x = r.max.x;
      }
      if e.left && (o.max.x - r0.min.x).abs() < SAME {
        o2.max.x = r.min.x;
      }
      if e.bottom && (o.min.y - r0.max.y).abs() < SAME {
        o2.min.y = r.max.y;
      }
      if e.top && (o.max.y - r0.min.y).abs() < SAME {
        o2.max.y = r.min.y;
      }
      if o2 != o {
        out.push((id, o2));
      }
    }
    (out, seams)
  }
}

/// The window under the strip, in a window of `size`.
fn under(size: Vec2) -> Rect {
  Rect::from_min_max(pos2(0.0, STRIP), pos2(size.x, size.y))
}

/// A sized rectangle kept between the panel's smallest readable size and the window under the
/// strip, the edges not dragged staying where they are.
fn clamp_size(id: PanelId, mut r: Rect, e: Edges, under: Rect) -> Rect {
  let m = id.min_size();
  r.min.x = r.min.x.max(under.min.x);
  r.min.y = r.min.y.max(under.min.y);
  r.max.x = r.max.x.min(under.max.x);
  r.max.y = r.max.y.min(under.max.y);
  if r.width() < m.x {
    if e.left {
      r.min.x = r.max.x - m.x;
    } else {
      r.max.x = r.min.x + m.x;
    }
  }
  if r.height() < m.y {
    if e.top {
      r.min.y = r.max.y - m.y;
    } else {
      r.max.y = r.min.y + m.y;
    }
  }
  // and no larger than its largest, where it has one (the console)
  if let Some(m) = id.max_size() {
    if r.width() > m.x {
      if e.left {
        r.min.x = r.max.x - m.x;
      } else {
        r.max.x = r.min.x + m.x;
      }
    }
    if r.height() > m.y {
      if e.top {
        r.min.y = r.max.y - m.y;
      } else {
        r.max.y = r.min.y + m.y;
      }
    }
  }
  r
}
