//! What the visuals mark in the viewport (ui/spec.html, Visuals, in general: one selection, shared):
//! the cells picked in one of them, the cells the mark read stands for, and the cells the visuals
//! follow; for what lies out of view, a mark at the edge that points to it; and the word the network
//! computes, joined to its enlargement by two dashed lines, as the main window's drawing has it.

use egui::{pos2, Pos2, Rect};

use super::{
  marks::Read,
  scene::{AwayMark, CellMark, MarkKind, WordLead},
  App,
};
use crate::{
  board::Lock,
  compose::vis::marks::Thing,
  layout::{PanelId, Shown, STRIP},
  vis::{Part, VisId},
};

/// How far in from the edge of what is seen of the universe a mark that points out of it stands, in
/// points: clear of the rulers and their numbers.
const AWAY_IN: f32 = 30.0;

impl App {
  /// The cells in view for which the gate picked gives a one, as last counted (`visrule.gate`): marked
  /// over them, fully where they are of the generation the viewport shows.
  pub fn gate_mask(&self) -> Option<crate::compose::gate::GateMask> {
    let picked = self.marks.picks.gate.filter(|_| !self.clean && !self.card)?;
    let g = self.visuals.got.get(&super::visuals::Fetch::View)?;
    let d = g.data.downcast_ref::<crate::vis::ViewData>().filter(|d| d.gate == picked && d.why.is_none())?;
    let now = d.generation == self.session.frame().generation;
    // (past the cells counted nothing lives, where all that does in view was counted)
    let empty = d.net.as_ref().and_then(|n| n.zero.get(picked)).is_some_and(|z| z & 1 == 1);
    let outside = empty && self.bbox.and_then(|b| b.0).is_some_and(|b| self.all_counted(d, b));
    Some(crate::compose::gate::GateMask { data: g.data.clone(), strength: if now { 1.0 } else { crate::compose::gate::OLDER }, outside })
  }

  /// Whether the cells counted hold every cell in view that lives, `b` the box of all that do: the
  /// view of a large pattern has more than are counted ([`super::visuals::VIEW_CELLS`]).
  fn all_counted(&self, d: &crate::vis::ViewData, b: ghl::Rect) -> bool {
    let end = |a: i64, n: u64| a.saturating_add(n.min(i64::MAX as u64) as i64);
    let v = self.placed().view.rect();
    let (x0, y0) = (b.x.max(v.x), b.y.max(v.y));
    let (x1, y1) = (end(b.x, b.w).min(end(v.x, v.w)), end(b.y, b.h).min(end(v.y, v.h)));
    x1 <= x0 || y1 <= y0 || (d.x <= x0 && d.y <= y0 && end(d.x, d.w as u64) >= x1 && end(d.y, d.h as u64) >= y1)
  }

  /// The cells framed in the viewport for the visuals, those seen: what is picked, what the mark read
  /// stands for, and what the visuals follow while no cursor says it.
  pub fn cell_marks(&self) -> Vec<CellMark> {
    if self.clean || self.card {
      return Vec::new();
    }
    let mut v: Vec<CellMark> = Vec::new();
    let mut put = |l: Lock, kind: MarkKind| {
      if let Some(m) = self.held_mark(l, false) {
        let m = CellMark { x0: m.x0, y0: m.y0, x1: m.x1, y1: m.y1, kind };
        // (two of them on the same cells: the one named first says it)
        if !v.iter().any(|o| (o.x0, o.y0, o.x1, o.y1) == (m.x0, m.y0, m.x1, m.y1)) {
          v.push(m);
        }
      }
    };
    if let Some(l) = self.picked_cells() {
      put(l, MarkKind::Picked);
    }
    for l in self.node_places() {
      put(l, MarkKind::Picked);
    }
    if let Some(l) = self.read_cells() {
      put(l, MarkKind::Read);
    }
    for l in self.followed() {
      put(l, MarkKind::Followed);
    }
    v
  }

  /// The cells picked in the viewport's place: a tile, or a rectangle selected.
  fn picked_cells(&self) -> Option<Lock> {
    self.picks().cells.map(Lock::of)
  }

  /// The tiles in view that are the node picked, as far as they were looked for ([`super::vis_memo::Places`]).
  fn node_places(&self) -> Vec<Lock> {
    let Some((level, id)) = self.marks.picks.node else { return Vec::new() };
    let got = self.visuals.got.get(&super::visuals::Fetch::Node).and_then(|g| g.data.downcast_ref::<super::vis_memo::NodeData>());
    let Some(d) = got.filter(|d| (d.level, d.id) == (level, id) && d.held.is_none()) else { return Vec::new() };
    d.places.at.iter().map(|&(x, y)| Lock { x, y, w: 1 << level, h: 1 << level }).collect()
  }

  /// The cells the mark read stands for, where it is of some.
  fn read_cells(&self) -> Option<Lock> {
    // (those of a visual as printed are the paper's universe's)
    self.marks.read.as_ref().filter(|r| !self.printed(r.vis)).and_then(|r: &Read| r.mark.thing).and_then(Thing::cells).map(Lock::of)
  }

  /// The cells the open visuals follow, where nothing else frames them: the word while no cell cursor
  /// is placed (its own frame is round it), and the tiles that Selection and Lanes show, those of
  /// Selection where no lines join them to its miniature.
  fn followed(&self) -> Vec<Lock> {
    let mut v = Vec::new();
    for id in self.open_visuals() {
      if self.lock_of(id).is_some() || self.hidden(PanelId::Vis(id)) || self.printed(id) {
        continue;
      }
      let l = match id.info().part {
        Part::Word | Part::Cell if self.cursor.is_none() => self.cells_shown(id),
        Part::Selection if self.selected.is_none() && self.sel_lead().is_none_or(|l| l.on_screen.is_none()) => self.cells_shown(id),
        Part::Tile | Part::Node => self.cells_shown(id),
        _ => None,
      };
      if let Some(l) = l.filter(|l| !v.contains(l)) {
        v.push(l);
      }
    }
    v
  }

  /// The marks at the edge of what is seen of the universe, each pointing to something out of view:
  /// the cell cursor, and what is picked.
  pub fn away_marks(&self) -> Vec<AwayMark> {
    if self.clean || self.card {
      return Vec::new();
    }
    let cursor = self.cursor.map(|(x, y)| (Lock { x, y, w: 1, h: 1 }, MarkKind::Cursor, format!("x {x}, y {y}")));
    let picked = self.picked_cells().map(|l| {
      let words = if l == Lock::tile(l.x, l.y) { format!("tile {}, {}", l.x.div_euclid(64), l.y.div_euclid(64)) } else { format!("x {}, y {}", l.x, l.y) };
      (l, MarkKind::Picked, words)
    });
    [cursor, picked].into_iter().flatten().filter_map(|(l, kind, words)| self.away(l, kind, words)).collect()
  }

  fn away(&self, l: Lock, kind: MarkKind, words: String) -> Option<AwayMark> {
    let (w, h) = self.viewport_px();
    let (ax, ay) = self.view.pixel_of(w, h, l.x, l.y);
    let (bx, by) = self.view.pixel_of(w, h, l.x.saturating_add(l.w as i64 - 1), l.y.saturating_add(l.h as i64 - 1));
    let c = (0.5 / self.view.scale.cells_per_px()).max(0.5);
    // what is seen of it: the viewport under the strip, or the corner of a visual whole
    let top = if self.layout.corner.is_some() { 0.0 } else { (STRIP * self.scale) as f64 };
    if bx + c >= 0.0 && by + c >= top && ax - c <= w && ay - c <= h {
      return None;
    }
    // where no panel is over it, as far as there is such a place: from its middle towards the cells,
    // as far as its edge
    let s = self.scale as f64;
    let seen = match self.layout.corner {
      Some(_) => [0.0, 0.0, w, h],
      None => {
        let f = self.layout.free;
        [f.min.x as f64 * s, (f.min.y as f64 * s).max(top), f.max.x as f64 * s, f.max.y as f64 * s]
      }
    };
    let inset = AWAY_IN as f64 * s;
    let (x0, y0, x1, y1) = (seen[0] + inset, seen[1] + inset, seen[2] - inset, seen[3] - inset);
    if x1 <= x0 || y1 <= y0 {
      return None;
    }
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (dx, dy) = ((ax + bx) / 2.0 - mx, (ay + by) / 2.0 - my);
    let t = [((x1 - mx), dx.abs()), ((y1 - my), dy.abs())].into_iter().filter(|(_, d)| *d > 1e-9).map(|(room, d)| room / d).fold(f64::INFINITY, f64::min);
    // (it lies out of the window but not out of what is seen of it from here: beyond a panel)
    let t = t.min(1.0);
    let len = (dx * dx + dy * dy).sqrt().max(1e-9);
    Some(AwayMark { at: [(mx + dx * t) as f32, (my + dy * t) as f32], dir: [(dx / len) as f32, (dy / len) as f32], kind, words })
  }

  /// The word the Network computes joined to the row of its cells over the network, where both are
  /// seen: the word's frame in the universe, and that row (ui/spec.html, the main window: a thing
  /// shown twice is joined to its enlargement).
  pub fn word_lead(&self) -> Option<WordLead> {
    let b = self.layout.panel(PanelId::Vis(VisId::Network)).filter(|b| b.shown == Shown::Open && !self.clean && !self.hidden(b.id))?;
    let row = self.marks.word_row.as_ref().filter(|(at, _)| at.0 == b.rect)?.1?;
    let l = self.cells_shown(VisId::Network)?;
    let m = self.held_mark(l, false)?;
    let s = self.scale;
    let word = Rect::from_min_max(pos2(m.x0 / s, m.y0 / s), pos2(m.x1 / s, m.y1 / s));
    let under = Rect::from_min_max(pos2(0.0, STRIP), pos2(self.size.x, self.size.y));
    // (each end of it seen, and no part of the word under the panel)
    let ends = |p: Pos2| under.contains(p);
    (ends(word.left_center()) && ends(word.right_center()) && !b.rect.expand(8.0).intersects(word)).then_some(WordLead { word, row })
  }
}
