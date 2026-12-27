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
      // (the settings' own window has none: it stays as it is)
      "panel.settings" if id == PanelId::Settings => return false,
      "panel.settings" => self.open_settings(super::pages::Section::of_panel(id)),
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
      "panel.lock" => return self.toggle_lock(id),
      "panel.goto" => return self.go_to_lock(id),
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
  pub(super) fn keep_touching_links(&mut self) {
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

  pub(super) fn close_panel(&mut self, id: PanelId) {
    // a visual drawn over the cells is an overlay, with no panel: closed, it is turned off
    if let Some(ov) = super::overlays::Ov::over_cells(id) {
      self.overlay_off(ov);
      return;
    }
    self.end_gesture_on(id);
    // (a window is there for a while in any size of the main one: closed, it is closed)
    if self.layout.small && !id.is_window() && !self.in_own_window(id) && (self.settings.board.called == Some(id) || self.settings.board.in_middle() == Some(id)) {
      // over a small window, closed to its lamp: the board keeps it open for the larger window
      self.settings.board.called = None;
      self.settings.board.leave_middle(id);
    } else {
      self.settings.board.close(id);
      self.settings.board.called = self.settings.board.called.filter(|&c| c != id);
    }
    if self.focus == Focus::Panel(id) {
      self.focus = Focus::Universe;
    }
    if id == PanelId::Drawer {
      self.library.typing = false;
    }
    if id == PanelId::Rules {
      self.leave_rules();
    }
    if id == PanelId::Settings {
      self.leave_settings();
    }
    self.relayout();
  }

  /// Open a panel where it was, in front (its lamp, its menu row, the palette, its key).
  pub(super) fn open_panel(&mut self, id: PanelId) {
    // a visual drawn over the cells is an overlay, with no panel: opened, it is turned on, and what
    // hides the cells is put back (in a visual's corner they are seen)
    if let Some(ov) = super::overlays::Ov::over_cells(id) {
      self.overlay_on(ov);
      if self.layout.corner.is_none() {
        self.put_back_covers();
      }
      return;
    }
    self.settings.board.open(id);
    if self.in_own_window(id) {
      self.requests.push(Request::Of(id, OwnWindow::Front));
    } else {
      // over a small window it is the one panel open there
      self.settings.board.called = Some(id);
    }
    self.relayout();
    self.uncover(id);
    self.keep_touching_links();
  }

  /// Whether a panel is away for a while: in the clean view, where none are but those in windows of their own, and while the screensaver plays those
  /// neither.
  pub(super) fn put_away(&self, id: PanelId) -> bool {
    self.clean && !self.layout.there().iter().any(|b| b.id == id && b.shown == Shown::Undocked)
  }

  /// What keeps a panel away ends, for one that is asked for: the screensaver, which would go on under the board and open its next pattern over
  /// what a person does there; and the clean view, but for a panel in a window of its own, which is there beside it.
  pub(super) fn bring_back(&mut self, id: PanelId) {
    if self.saver.is_some() {
      self.stop_saver();
    }
    if self.clean && !self.in_own_window(id) {
      self.set_clean(false);
    }
  }

  /// The focus to a panel. Where that is in a window of its own, what had the focus in the main window has it again once that has the keyboard
  /// ([`App::keys_here`]).
  pub(super) fn focus_on(&mut self, id: PanelId) {
    let own = |a: &App, f: Focus| matches!(f, Focus::Panel(p) if a.in_own_window(p));
    if own(self, Focus::Panel(id)) && !own(self, self.focus) {
      self.focus_here = self.focus;
    }
    self.focus = Focus::Panel(id);
  }

  /// A panel that is there with more than its head: on the board, maximized, or in a window of its own.
  pub(super) fn on_view(&self, id: PanelId) -> Option<&layout::PanelBox> {
    self.layout.there().iter().find(|b| b.id == id && b.seen())
  }

  /// Whether a panel is open and nothing of it is seen: a visual in the middle, or maximized, covers
  /// it, another panel is the one open over a small window, or it gave way whole to those in front
  /// of it. Its key, or its lamp, then shows it.
  pub(super) fn hidden(&self, id: PanelId) -> bool {
    let open = id.has_panel() && self.settings.board.panel(id).shown != Shown::Closed;
    open && (self.layout.is_covered(id) || self.layout.panel(id).is_none_or(|b| b.shown == Shown::Closed))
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
      _ if self.hidden(id) => self.open_panel(id),
      _ => self.close_panel(id),
    }
  }

  /// The drawer's key and its tab: away, or back with its folders as they were.
  pub(super) fn toggle_drawer(&mut self) {
    if self.layout.panel(PanelId::Drawer).is_some_and(|b| b.shown.on_screen()) && !self.hidden(PanelId::Drawer) {
      self.close_panel(PanelId::Drawer);
    } else {
      self.open_panel(PanelId::Drawer);
    }
  }

  /// A gesture on a panel that is leaving its place ends where it is.
  pub(super) fn end_gesture_on(&mut self, id: PanelId) {
    if self.aim.is_some_and(|a| a.id == id) {
      self.aim = None;
    }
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
      PanelCmd::Toggle(id) => match id {
        PanelId::Vis(v) => {
          self.toggle_visual(v);
        }
        _ => self.toggle_panel(id),
      },
      PanelCmd::Focus(id) => {
        self.focus_on(id);
        self.settings.board.raise(id);
        self.relayout();
      }
      PanelCmd::Raise(id) => {
        self.settings.board.raise(id);
        self.relayout();
      }
      PanelCmd::Lock(id) => {
        self.focus = Focus::Panel(id);
        self.toggle_lock(id);
      }
      PanelCmd::Fill(id, f) => {
        self.focus = Focus::Panel(id);
        self.fill_visual(id, f);
      }
      PanelCmd::Paper(id) => {
        self.focus = Focus::Panel(id);
        if let PanelId::Vis(v) = id {
          self.toggle_paper(v);
        }
      }
      PanelCmd::Goto(id) => {
        self.focus = Focus::Panel(id);
        self.go_to_lock(id);
      }
      PanelCmd::Back(id) => {
        if let (PanelId::Vis(v), true) = (id, self.settings.board.in_middle() == Some(id)) {
          self.focus = Focus::Panel(id);
          self.put_back(v);
        }
      }
      PanelCmd::Window(id, size) => {
        if self.windows.insert(id, size) != Some(size) {
          self.relayout();
        }
      }
      PanelCmd::Maximized(id, max) => {
        if self.windows_max.contains(&id) != max {
          self.windows_max.retain(|w| *w != id);
          self.windows_max.extend(max.then_some(id));
          self.chrome_dirty = true;
        }
      }
      PanelCmd::Over(id, over) => {
        if over || self.over == Some(id) {
          self.over = over.then_some(id);
        }
        if !over && self.marks.at.is_some_and(|(at, _)| at == id) {
          self.pointer_on(None);
        }
      }
      // (the main window's none says nothing of a window of its own the pointer has gone to)
      PanelCmd::Read(None) if self.marks.at.is_some_and(|(id, _)| self.settings.board.panel(id).shown == Shown::Undocked) => {}
      PanelCmd::Read(at) => self.pointer_on(at),
      PanelCmd::Pick(id, at) => self.pick_at(id, at),
      PanelCmd::AimBegin(id, at) => self.aim_begin(id, at),
      PanelCmd::AimTo(at, over) => self.aim_to(at, over),
      PanelCmd::AimEnd => {
        self.aim_end();
        self.hover(self.pointer);
      }
      PanelCmd::AimOff => {
        self.aim = None;
        self.hover(self.pointer);
      }
    }
  }

  /// Link two panels that touch, or unlink two that are linked.
  fn chain(&mut self, a: PanelId, b: PanelId) {
    let on = !self.settings.board.linked(a, b);
    let rect = |id: PanelId| self.in_place(id).map(|p| p.rect);
    let touch = matches!((rect(a), rect(b)), (Some(ra), Some(rb)) if layout::touching(ra, rb).is_some());
    if on && !touch {
      return;
    }
    self.settings.board.chain(a, b, on, self.size);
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
    let shown: Vec<&PanelBox> = self.layout.panels.iter().filter(|b| b.shown.in_place() && !self.hidden(b.id)).collect();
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

  /// The panel in front at a point of the window, those open reaching `out` further than they are
  /// drawn. (A visual drawn on no plate has its head over its top edge: a point there is on it. In
  /// the corner of the one that has the middle is the universe, and in the clean view all of the
  /// window.)
  fn panel_under(&self, at: Pos2, out: f32) -> Option<PanelId> {
    if self.clean || self.in_corner(at) {
      return None;
    }
    let reach = |b: &layout::PanelBox| {
      let r = egui::Rect::from_min_max(egui::pos2(b.rect.min.x, b.rect.min.y - b.vis_above()), b.rect.max);
      r.expand(if b.shown == Shown::Open { out } else { 0.0 })
    };
    self.layout.drawn().into_iter().rev().find(|b| reach(b).contains(at)).map(|b| b.id)
  }

  /// Whether the cells are what is at a point of the window: under its strip, and no panel there.
  /// (For a pointer that another window has, an undocked panel's: the chrome sees its own.)
  pub fn cells_under(&self, at: Pos2) -> bool {
    self.palette.is_none() && self.uncovered(at)
  }
  /// The same, whatever the palette asks for.
  pub(super) fn uncovered(&self, at: Pos2) -> bool {
    egui::Rect::from_min_max(egui::pos2(0.0, layout::STRIP), egui::pos2(self.size.x, self.size.y)).contains(at) && self.panel_under(at, 0.0).is_none()
  }

  /// The pointer over the window: the panel in front under it shows its buttons, and keeps them
  /// for 0.3 s after the pointer leaves; on the band outside its edge that sizes it, it is still
  /// over it.
  pub(super) fn hover(&mut self, at: Option<Pos2>) {
    // (a padlock in the pointer's hand is its panel's, whatever the pointer passes over)
    let front = match self.aim {
      Some(a) => Some(a.id),
      None => at.and_then(|p| self.panel_under(p, layout::GRAB_OUT)),
    };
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
