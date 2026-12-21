//! Panels (ui/spec.html, Anatomy of the window: A panel; Snapping, and groups): what the
//! chrome's grips, edges, buttons, chains and lamps ask of the board, and the panel keys. The
//! board's own operations are [`crate::board`]'s, and a drag's arithmetic [`crate::gesture`]'s;
//! here they are applied, the layout made again, and the focus kept.

use super::*;
use crate::{gesture::Snapping, layout::PanelBox};

/// A key move: ten points a press, one with Shift.
const KEY_STEP: f32 = 10.0;

impl App {
  /// The panel the panel keys act on: the focused one.
  fn focused_panel(&self) -> Option<PanelId> {
    match self.focus {
      Focus::Panel(p) => Some(p),
      Focus::Universe => None,
    }
  }

  /// A panel as the layout draws it, if it is in its place on screen (open, or minimized).
  fn in_place(&self, id: PanelId) -> Option<&PanelBox> {
    self.layout.panel(id).filter(|b| b.shown.in_place())
  }

  pub(super) fn panel_action(&mut self, a: &str, arg: Arg) -> bool {
    let _ = arg;
    let Some(id) = self.focused_panel() else {
      let label = self.keymap.row(a).map_or(a.to_string(), |r| r.label.clone());
      self.refuse(Refusal::NoPanel { asked: format!("Not done: {}", label.to_lowercase()) });
      return false;
    };
    match a {
      "panel.settings" => self.open_settings(super::pages::Section::Panel(id)),
      "panel.min" => self.toggle_shown(id, Shown::Min),
      "panel.max" => self.toggle_shown(id, Shown::Max),
      "panel.undock" => self.toggle_shown(id, Shown::Undocked),
      "panel.close" => self.close_panel(id),
      "panel.move" => {
        // in hand until Enter keeps it or Esc puts it back; a panel not in its place has none
        if self.in_place(id).is_some() {
          self.settings.board.raise(id);
          self.relayout();
          self.moving = Some((id, self.settings.board.clone()));
        }
      }
      "panel.link" => self.linking = true,
      _ => return false,
    }
    self.chrome_dirty = true;
    true
  }

  /// Minimized, maximized or undocked, or back to its place.
  fn toggle_shown(&mut self, id: PanelId, s: Shown) {
    self.end_gesture_on(id);
    self.settings.board.toggle(id, s);
    self.relayout();
    self.keep_touching_links();
  }

  /// A link holds while its two panels touch: one that comes back to its place (opened, put
  /// back from maximized or undocked) where the group has moved away from it is no longer
  /// linked. A minimized panel touches by its place, not by its head.
  fn keep_touching_links(&mut self) {
    let (size, board) = (self.size, &self.settings.board);
    let under = egui::Rect::from_min_max(pos2(0.0, layout::STRIP), pos2(size.x, size.y));
    let apart: Vec<(PanelId, PanelId)> = board
      .links
      .iter()
      .copied()
      .filter(|&(a, b)| board.panel(a).shown.in_place() && board.panel(b).shown.in_place())
      .filter(|&(a, b)| layout::touching(layout::in_place(board, a, size, under), layout::in_place(board, b, size, under)).is_none())
      .collect();
    if !apart.is_empty() {
      for (a, b) in apart {
        self.settings.board.set_link(a, b, false);
      }
      self.relayout();
    }
  }

  fn close_panel(&mut self, id: PanelId) {
    // a visual drawn over the cells is an overlay, with no panel: closed, it is turned off
    if let Some(ov) = super::overlays::Ov::over_cells(id) {
      self.overlay_off(ov);
      return;
    }
    self.end_gesture_on(id);
    if self.layout.small && self.settings.board.called == Some(id) {
      // over a small window, closed to its lamp: the board keeps it open for the larger window
      self.settings.board.called = None;
      self.relayout();
      return;
    }
    self.settings.board.close(id);
    if self.focus == Focus::Panel(id) {
      self.focus = Focus::Universe;
    }
    if id == PanelId::Drawer {
      self.library.typing = false;
    }
    self.relayout();
  }

  /// Open a panel where it was, in front (its lamp, its menu row, the palette, its key).
  pub(super) fn open_panel(&mut self, id: PanelId) {
    // a visual drawn over the cells is an overlay, with no panel: opened, it is turned on
    if let Some(ov) = super::overlays::Ov::over_cells(id) {
      self.overlay_on(ov);
      return;
    }
    self.settings.board.open(id);
    // over a small window it is the one panel open there
    self.settings.board.called = Some(id);
    self.relayout();
    self.keep_touching_links();
  }

  /// A panel opened where it was, or closed to its lamp if it is open: the key of an instrument.
  pub(super) fn toggle_panel(&mut self, id: PanelId) {
    if let Some(ov) = super::overlays::Ov::over_cells(id) {
      if self.overlays.on(ov) {
        self.overlay_off(ov);
      } else {
        self.overlay_on(ov);
      }
      return;
    }
    match self.settings.board.panel(id).shown {
      Shown::Closed => self.open_panel(id),
      _ => self.close_panel(id),
    }
  }

  /// The drawer's key and grip: away, or back with its folders as they were.
  pub(super) fn toggle_drawer(&mut self) {
    if self.layout.panel(PanelId::Drawer).is_some_and(|b| b.shown.on_screen()) {
      self.close_panel(PanelId::Drawer);
    } else {
      self.open_panel(PanelId::Drawer);
    }
  }

  /// A gesture on a panel that is leaving its place ends where it is.
  fn end_gesture_on(&mut self, id: PanelId) {
    if self.drag.as_ref().is_some_and(|g| self.settings.board.group(g.panel).contains(&id)) {
      self.drag = None;
    }
    if self.moving.as_ref().is_some_and(|m| m.0 == id) {
      self.moving = None;
    }
  }

  pub(super) fn panel_cmd(&mut self, c: PanelCmd) {
    self.chrome_dirty = true;
    match c {
      PanelCmd::Begin(id, edges, at) => {
        self.focus = Focus::Panel(id);
        self.settings.board.raise(id);
        self.relayout();
        // moved while in its place; sized while open (a minimized panel is its head, a
        // maximized one the window)
        let shown = self.layout.panel(id).map(|b| b.shown);
        let can = match edges.is_move() {
          true => shown.is_some_and(|s| s.in_place()),
          false => shown == Some(Shown::Open),
        };
        self.drag = can.then(|| Gesture::begin(&self.settings.board, &self.layout, id, edges, at));
      }
      PanelCmd::To(at, snapping) => {
        let Some(g) = &mut self.drag else { return };
        if self.layout.panel(g.panel).is_none_or(|b| !b.shown.in_place()) {
          // gone from its place while in hand (a key closed it): the gesture is over
          self.drag = None;
          return;
        }
        self.settings.board = g.to(at, snapping, self.size);
        self.relayout();
      }
      PanelCmd::End => {
        if self.drag.take().is_some() {
          self.keep_touching_links();
        }
      }
      PanelCmd::Button(id, which) => {
        self.focus = Focus::Panel(id);
        let a = match which {
          "settings" => "panel.settings",
          "min" => "panel.min",
          "max" => "panel.max",
          "undock" => "panel.undock",
          _ => "panel.close",
        };
        self.panel_action(a, Arg::None);
      }
      PanelCmd::Chain(a, b) => self.chain(a, b),
      PanelCmd::Open(id) => self.open_panel(id),
      PanelCmd::Focus(id) => {
        self.focus = Focus::Panel(id);
        self.settings.board.raise(id);
        self.relayout();
      }
      PanelCmd::Raise(id) => {
        self.settings.board.raise(id);
        self.relayout();
      }
    }
  }

  /// Link two panels that touch, or unlink two that are linked. Each group then keeps where its
  /// panels stand, anchored together to the edges it is nearest, so that a smaller window moves
  /// it as one.
  fn chain(&mut self, a: PanelId, b: PanelId) {
    let on = !self.settings.board.linked(a, b);
    let rect = |id: PanelId| self.in_place(id).map(|p| p.rect);
    let touch = matches!((rect(a), rect(b)), (Some(ra), Some(rb)) if layout::touching(ra, rb).is_some());
    if on && !touch {
      return;
    }
    let (size, before) = (self.size, self.settings.board.clone());
    let under = egui::Rect::from_min_max(pos2(0.0, layout::STRIP), pos2(size.x, size.y));
    self.settings.board.set_link(a, b, on);
    for one in [a, b] {
      let rects: Vec<(PanelId, egui::Rect)> = self.settings.board.group(one).into_iter().map(|id| (id, layout::in_place(&before, id, size, under))).collect();
      let whole = rects.iter().map(|r| r.1).reduce(|x, y| x.union(y)).expect("a group has its panel");
      let anchor = crate::board::Place::of(whole, size);
      for (id, r) in rects {
        self.settings.board.panel_mut(id).place = crate::board::Place::anchored(r, size, anchor.ax, anchor.ay);
      }
    }
    self.relayout();
  }

  /// After P M: the arrows move the panel in hand and its group, snapping; Shift by one point
  /// without; Ctrl moves its lower right corner. Enter keeps it.
  pub(super) fn move_key(&mut self, p: Press) -> bool {
    let Some((id, _)) = self.moving.clone() else { return false };
    if p.key == Key::Enter {
      self.moving = None;
      self.chrome_dirty = true;
      return true;
    }
    let Some(d) = Dir::of(p.key) else { return false };
    let Some(r) = self.in_place(id).map(|b| (b.rect, b.shown)) else {
      self.moving = None;
      return false;
    };
    let (dx, dy) = d.step();
    let step = if p.mods.shift { 1.0 } else { KEY_STEP };
    let v = vec2(dx as f32 * step, dy as f32 * step);
    let snapping = if p.mods.shift { Snapping::Off } else { Snapping::On };
    let (from, edges) = match (p.mods.ctrl, r.1) {
      (true, Shown::Open) => (r.0.max, Edges::LOWER_RIGHT),
      (true, _) => return true,
      (false, _) => (r.0.center(), Edges::MOVE),
    };
    let mut g = Gesture::begin(&self.settings.board, &self.layout, id, edges, from);
    self.settings.board = g.to(from + v, snapping, self.size);
    self.relayout();
    true
  }

  /// P L and an arrow: link the panel snapped at that side, or unlink it.
  pub(super) fn link_side(&mut self, d: Dir) {
    let Some(id) = self.focused_panel() else { return };
    let Some(r) = self.in_place(id).map(|b| b.rect) else { return };
    let other = self.layout.panels.iter().filter(|b| b.id != id && b.shown.in_place()).find(|b| layout::touching(r, b.rect).is_some_and(|(side, _)| side == d)).map(|b| b.id);
    match other {
      Some(o) => self.panel_cmd(PanelCmd::Chain(id, o)),
      None => {
        let side = match d {
          Dir::Left => "left",
          Dir::Right => "right",
          Dir::Up => "top",
          Dir::Down => "bottom",
        };
        self.refuse(Refusal::NoNeighbour { side: side.into() });
      }
    }
  }

  /// The chains drawn: on the seam of every two panels that touch, lit where they are linked.
  pub fn chains(&self) -> Vec<(PanelId, PanelId, Pos2, bool)> {
    let shown: Vec<&PanelBox> = self.layout.panels.iter().filter(|b| b.shown.in_place()).collect();
    let mut v = Vec::new();
    for (i, a) in shown.iter().enumerate() {
      for b in &shown[i + 1..] {
        if let Some((_, at)) = layout::touching(a.rect, b.rect) {
          v.push((a.id, b.id, at, self.settings.board.linked(a.id, b.id)));
        }
      }
    }
    v
  }

  /// The pointer over the window: the panel in front under it shows its buttons, and keeps them
  /// for 0.3 s after the pointer leaves; on the band outside its edge that sizes it, it is still
  /// over it.
  pub(super) fn hover(&mut self, at: Option<Pos2>) {
    // (a visual drawn on no plate has its head over its top edge: the pointer there is over it)
    let near = |b: &layout::PanelBox| {
      let above = match b.id {
        PanelId::Vis(v) if b.shown == Shown::Open => crate::vis::above(v, b.step, b.rect.size()),
        _ => 0.0,
      };
      let r = egui::Rect::from_min_max(egui::pos2(b.rect.min.x, b.rect.min.y - above), b.rect.max);
      r.expand(if b.shown == Shown::Open { layout::GRAB_OUT } else { 0.0 })
    };
    let front = at.and_then(|p| self.layout.drawn().into_iter().rev().find(|b| near(b).contains(p)).map(|b| b.id));
    let mut changed = false;
    for b in &self.layout.panels {
      let over = front == Some(b.id);
      let was = self.hovered.get(&b.id).copied();
      match (over, was) {
        (true, Some(t)) if t == f64::INFINITY => {}
        (true, _) => {
          self.hovered.insert(b.id, f64::INFINITY);
          changed = true;
        }
        (false, Some(t)) if t == f64::INFINITY => {
          self.hovered.insert(b.id, self.now);
          changed = true;
        }
        _ => {}
      }
    }
    if changed {
      self.chrome_dirty = true;
    }
  }

  /// Whether a panel shows its five buttons: the pointer over it, or gone from it less than
  /// 0.3 s ago.
  pub fn buttons_shown(&self, id: PanelId) -> bool {
    !self.settings.pointer_off && self.hovered.get(&id).is_some_and(|t| *t == f64::INFINITY || self.now - *t < 0.3)
  }
}
