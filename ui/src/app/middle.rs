//! A visual in the middle of the window (ui/spec.html, Visuals, in general: `vis.middle`): it is
//! laid out in the viewport's place, and the universe goes on as a small view in its corner. Where
//! the universe is drawn, the window or that corner, is worked out here ([`App::universe_box`]),
//! and what its view is in one from what it is in the other: what the window showed between the
//! panels is what the corner shows, and what is done to the view in the corner is done to the
//! window's when both are put back.

use super::*;
use crate::{board::Board, vis::VisId};

/// What is kept of the window's view while the universe is in a visual's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cornered {
  window: OfWindow,
  /// the view the corner was given for it: what the person then does to it is told from this
  given: ViewState,
}

/// The window's view, as it is to come back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum OfWindow {
  /// as it was
  As(ViewState),
  /// fitted to these cells (`view.fit`, a pattern opened) in the region that is then free
  Fitted(ghl::Rect),
}

impl App {
  // ---- where the universe is drawn ------------------------------------------------------------------

  /// The window in device pixels.
  pub fn window_px(&self) -> (f64, f64) {
    ((self.size.x * self.scale).round().max(1.0) as f64, (self.size.y * self.scale).round().max(1.0) as f64)
  }

  /// Where the universe is drawn, in device pixels: its left and its top in the window, its width
  /// and its height. All of the window, or while a visual has the middle, the corner of it.
  pub fn universe_box(&self) -> [f64; 4] {
    match self.corner_px() {
      Some(c) => c.map(|v| v as f64),
      None => {
        let (w, h) = self.window_px();
        [0.0, 0.0, w, h]
      }
    }
  }

  /// The corner the universe is in, in whole device pixels, where it is in one.
  pub fn corner_px(&self) -> Option<[u32; 4]> {
    let c = self.layout.corner?.cells;
    let px = |v: f32| (v * self.scale).round().max(0.0) as u32;
    let (x, y) = (px(c.min.x), px(c.min.y));
    Some([x, y, px(c.max.x).saturating_sub(x).max(1), px(c.max.y).saturating_sub(y).max(1)])
  }

  /// The viewport in device pixels: what the universe is drawn in ([`App::universe_box`]).
  pub fn viewport_px(&self) -> (f64, f64) {
    let [_, _, w, h] = self.universe_box();
    (w, h)
  }

  /// The view as it lies on a window of `w × h` device pixels.
  pub fn placed_in(&self, w: f64, h: f64) -> view::Placed {
    match self.corner_px() {
      Some([x, y, cw, ch]) => self.view.placed(cw as f64, ch as f64).moved(x as f64, y as f64),
      None => self.view.placed(w, h),
    }
  }

  /// The view as it lies on the window.
  pub fn placed(&self) -> view::Placed {
    let (w, h) = self.window_px();
    self.placed_in(w, h)
  }

  /// The viewport's device pixel at a point of the window.
  pub(super) fn px_of(&self, at: Pos2) -> (f64, f64) {
    let ([x, y, _, _], s) = (self.universe_box(), self.scale as f64);
    (at.x as f64 * s - x, at.y as f64 * s - y)
  }

  /// The cell at a point of the window.
  pub fn cell_under(&self, at: Pos2) -> (i64, i64) {
    let (w, h) = self.viewport_px();
    let (px, py) = self.px_of(at);
    self.view.cell_at(w, h, px, py)
  }

  /// Whether a point of the window is in the corner the universe is in.
  pub fn in_corner(&self, at: Pos2) -> bool {
    self.layout.corner.is_some_and(|c| c.cells.contains(at))
  }

  /// The middle of what is seen of the universe, in the viewport's device pixels: of the largest region no
  /// panel covers, or of the corner it is in. The reticle rests there while no cell cursor is placed, and
  /// a cell cursor put with the pointer elsewhere comes there.
  pub(super) fn middle_px(&self) -> (f64, f64) {
    if self.layout.corner.is_some() {
      let (w, h) = self.viewport_px();
      return (w / 2.0, h / 2.0);
    }
    let (x, y, w, h) = self.free_px();
    (x + w / 2.0, y + h / 2.0)
  }

  /// The pointer's place in the viewport, where it is over it: a zoom and the cell cursor are about
  /// it. In the corner's visual it is over no cell.
  pub(super) fn pointer_px(&self) -> Option<(f64, f64)> {
    let at = self.pointer.filter(|_| !self.settings.pointer_off)?;
    (self.layout.corner.is_none() || self.in_corner(at)).then(|| self.px_of(at))
  }

  // ---- the view, in the window and in the corner ----------------------------------------------------

  /// The region of the window no panel covers, in device pixels: its left, its top, its width and
  /// its height.
  pub(super) fn free_px(&self) -> (f64, f64, f64, f64) {
    let (f, s) = (self.layout.free, self.scale as f64);
    (f.min.x as f64 * s, f.min.y as f64 * s, f.width() as f64 * s, f.height() as f64 * s)
  }

  /// A box of cells fitted into the window: whole in the largest region no panel covers.
  fn fitted(&self, b: ghl::Rect) -> ViewState {
    let (w, h) = self.window_px();
    ViewState::fitting(b.x, b.y, b.w, b.h, w, h, self.free_px())
  }

  /// The box of the live cells whole in the largest region no panel covers, or in the corner.
  pub(super) fn fit_now(&mut self, b: Option<ghl::Rect>) {
    let Some(b) = b else { return };
    self.fit(b);
    self.send_view();
  }

  fn fit(&mut self, b: ghl::Rect) {
    self.view = if self.cornered.is_some() {
      let (w, h) = self.viewport_px();
      let given = ViewState::fitting(b.x, b.y, b.w, b.h, w, h, (0.0, 0.0, w, h));
      self.cornered = Some(Cornered { window: OfWindow::Fitted(b), given });
      given
    } else {
      self.fitted(b)
    };
  }

  /// The view of the window: the one it has, or the one it will have once the universe is back in
  /// it. What is kept of a pattern's views (`view.keep`) and by the screensaver is the window's.
  pub(super) fn window_view(&self) -> ViewState {
    match &self.cornered {
      Some(c) => self.out_of_corner(c),
      None => self.view,
    }
  }

  /// The window given a view: its own, or what the corner shows of it.
  pub(super) fn set_window_view(&mut self, v: ViewState) {
    self.view = v;
    if self.layout.corner.is_some() {
      let given = self.seen_in_corner(v);
      self.cornered = Some(Cornered { window: OfWindow::As(v), given });
      self.view = given;
    }
  }

  /// What the corner shows of the window's view `v`: the cells it has in the region no panel covers,
  /// all of them, in the middle.
  fn seen_in_corner(&self, v: ViewState) -> ViewState {
    let ((w, h), (x, y, fw, fh), (cw, ch)) = (self.window_px(), self.free_px(), self.viewport_px());
    let mut c = v;
    c.pan_px(x + (fw - w) / 2.0, y + (fh - h) / 2.0);
    c.scale = Scale::at_least(v.scale.cells_per_px() * (fw / cw).max(fh / ch).max(1.0));
    c
  }

  /// The window's view for what the corner shows: as it was where nothing was done to it, moved by as
  /// many cells where it was only moved, and where it was zoomed, what the corner shows in the
  /// region no panel covers.
  fn out_of_corner(&self, c: &Cornered) -> ViewState {
    let mut v = match c.window {
      OfWindow::As(v) => v,
      OfWindow::Fitted(b) => self.fitted(b),
    };
    let now = self.view;
    if now.scale == c.given.scale {
      let by = |a: view::Pos, from: view::Pos, to: view::Pos| a.add(to.c as i128 - from.c as i128, to.f - from.f);
      (v.x, v.y) = (by(v.x, c.given.x, now.x), by(v.y, c.given.y, now.y));
      return v;
    }
    let smaller = c.given.scale.cells_per_px() / v.scale.cells_per_px();
    let mut out = ViewState { scale: Scale::at_least(now.scale.cells_per_px() / smaller), ..now };
    let ((w, h), (x, y, fw, fh)) = (self.window_px(), self.free_px());
    out.pan_px((w - fw) / 2.0 - x, (h - fh) / 2.0 - y);
    out
  }

  /// After the layout was made: the universe goes into a visual's corner, or comes back to the
  /// window, and shows there what it showed. In another corner, or beside other panels, a view
  /// nothing was done to is worked out anew.
  fn view_follows(&mut self) {
    match (self.cornered.take(), self.layout.corner.is_some()) {
      (None, false) => {}
      (None, true) => self.set_window_view(self.view),
      (Some(c), false) => self.view = self.out_of_corner(&c),
      (Some(c), true) if c.given != self.view => self.cornered = Some(c),
      (Some(c), true) => match c.window {
        OfWindow::As(v) => self.set_window_view(v),
        OfWindow::Fitted(b) => {
          self.cornered = Some(c);
          self.fit(b);
        }
      },
    }
  }

  // ---- the layout -----------------------------------------------------------------------------------

  /// The layout again, after the window or the board changed.
  pub fn relayout(&mut self) {
    let before = (self.view, self.universe_box());
    // nothing but the universe, or the test card in its place: a visual in the middle is so again
    // after
    let waits = self.clean || self.card;
    let laid_out = |board: &Board| layout::layout(self.size, self.scale, board, &self.menu_names(), self.settings.panels.overlap);
    let made = match self.settings.board.middle {
      Some(_) if waits => laid_out(&Board { middle: None, ..self.settings.board.clone() }),
      _ => laid_out(&self.settings.board),
    };
    self.layout = made;
    // an undocked panel fills the window it has, under the window's head
    let large = self.magnified();
    for b in self.layout.panels.iter_mut().filter(|b| b.shown == Shown::Undocked) {
      if let Some(s) = self.windows.get(&b.id).map(|s| *s / large) {
        b.rect = layout::in_own_window(s);
        b.step = layout::step_for(b.id, b.rect.size());
      }
    }
    // one held at a step of detail draws no later one, however large its panel (`vis.settings`)
    let held: Vec<usize> = self.layout.panels.iter().map(|b| if let PanelId::Vis(v) = b.id { self.held_step(v) } else { usize::MAX }).collect();
    for (b, held) in self.layout.panels.iter_mut().zip(held) {
      b.step = b.step.min(held);
    }
    // the visual in the middle, and the corner it leaves the universe
    let most = self.layout.panels.iter().find(|b| b.middle).map_or(3, |b| if let PanelId::Vis(v) = b.id { self.held_step(v) } else { 3 });
    if let Some(b) = self.layout.panels.iter_mut().find(|b| b.middle) {
      if let PanelId::Vis(v) = b.id {
        let c = crate::compose::vis::corner(v, b.rect, self.scale, most);
        b.step = c.step;
        self.layout.corner = Some(c);
      }
    }
    if self.clean {
      // nothing but the universe: of the panels, those in windows of their own, or while the
      // screensaver plays its own visuals; and the window is free but for the room those take
      self.layout.clean = Some(match &self.saver {
        Some(_) => self.show_boxes(),
        None => self.layout.panels.iter().filter(|b| b.shown == Shown::Undocked).copied().collect(),
      });
      self.layout.free = self.show_free().unwrap_or(egui::Rect::from_min_size(Pos2::ZERO, self.size));
    }
    self.view_follows();
    if (self.view, self.universe_box()) != before {
      self.send_view();
    }
    // the focus is on what is seen: from a panel a visual covers now it goes to that visual, and from one
    // the layout has closed (over a small window, or giving way to another) to the universe
    if let Focus::Panel(p) = self.focus {
      match self.layout.cover() {
        Some(c) if self.layout.is_covered(p) => self.focus = Focus::Panel(c),
        _ if self.layout.panel(p).is_none_or(|b| b.shown == Shown::Closed) => self.focus = Focus::Universe,
        _ => {}
      }
    }
    // a panel opened, moved or sized under a pointer that stays still is under it all the same
    self.hover(self.pointer);
    self.chrome_dirty = true;
  }

  // ---- the middle given, and given back -------------------------------------------------------------

  /// F M: the focused visual is given the middle of the window, and the universe a corner of it;
  /// where that visual has it, or no other is focused, both are put back.
  pub(super) fn middle_action(&mut self) -> bool {
    let focused = match self.focus {
      Focus::Panel(id @ PanelId::Vis(v)) if self.settings.board.panel(id).shown != Shown::Closed => Some(v),
      _ => None,
    };
    match (focused, self.settings.board.in_middle()) {
      (Some(v), had) if had != Some(PanelId::Vis(v)) => self.give_middle(v),
      (_, Some(PanelId::Vis(v))) => self.put_back(v),
      _ => {
        let why = match self.focus {
          Focus::Panel(p) => format!("{} has the focus, and is no visual", p.name()),
          Focus::Universe => "no visual has the focus".to_string(),
        };
        self.refuse(Refusal::Unavailable {
          asked: "Not given the middle".into(),
          why,
          next: "Go to a visual that is open [frame.next] or click on one, or open one by its name [vis.find]".into(),
        });
        return false;
      }
    }
    true
  }

  /// Whether F M would do something now, and if not why.
  pub(super) fn can_middle(&self) -> Result<(), String> {
    match (self.focus, self.settings.board.in_middle()) {
      (_, Some(_)) | (Focus::Panel(PanelId::Vis(_)), _) => Ok(()),
      _ => Err("no visual has the focus".into()),
    }
  }

  /// A visual given the middle of the window, in place of the one that has it.
  pub(super) fn give_middle(&mut self, v: VisId) {
    let id = PanelId::Vis(v);
    self.end_gesture_on(id);
    self.settings.board.middle = Some(v);
    self.focus = Focus::Panel(id);
    self.relayout();
  }

  /// The visual in the middle back on the board as it was, and the universe in the window. (Over a
  /// small window it is then the one panel open there.)
  pub(super) fn put_back(&mut self, v: VisId) {
    let id = PanelId::Vis(v);
    self.end_gesture_on(id);
    self.settings.board.leave_middle(id);
    self.settings.board.called = Some(id);
    self.relayout();
    self.keep_touching_links();
  }

  /// A panel just opened is seen: the visual that covers it, in the middle or maximized, is put back
  /// on the board, behind it.
  pub(super) fn uncover(&mut self, id: PanelId) {
    if !self.settings.board.panel(id).shown.on_screen() {
      return;
    }
    // (each turn puts one back: at most as many as there are)
    for _ in 0..self.layout.panels.len() {
      let Some(c) = self.layout.cover().filter(|&c| c != id && !self.layout.drawn().iter().any(|p| p.id == id)) else { return };
      self.settings.board.toggle(c, Shown::Max);
      self.settings.board.raise(id);
      self.relayout();
    }
  }

  /// Every visual that covers the board put back on it: the cells are seen again.
  pub(super) fn put_back_covers(&mut self) {
    for _ in 0..self.layout.panels.len() {
      let Some(c) = self.layout.cover() else { return };
      self.settings.board.toggle(c, Shown::Max);
      self.relayout();
    }
  }
}
