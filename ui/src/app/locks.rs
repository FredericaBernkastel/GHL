//! Holding a panel on its cells (ui/spec.html, Holding a panel on its cells). A panel about the
//! word or the tile under the cursor, or about the selection, has a padlock: shut, it keeps the
//! cells it showed whatever the cursor and the selection do, and goes on with the run (`vis.lock`,
//! P K). All of them are shut at once on what they show (`vis.lock-all`, F K); one is locked on
//! other cells by dragging its padlock there (`vis.lock-aim`); and the viewport goes to the cells
//! a panel holds (`vis.lock-find`, P G). A lock is kept with its panel on the board, and with a
//! kept board of visuals; another pattern opens them all.

use egui::Pos2;

use super::{
  view::{Pos, ViewState},
  visuals::Fetch,
  App, Doc, Message, Refusal,
};
use crate::{
  board::{Lock, PanelId, Shown},
  layout::STRIP,
  vis::{Part, VisId, WordData},
};

/// A padlock in the pointer's hand: the panel it is of, where it was taken, where the pointer is
/// (both in the main window's points, whichever window the panel is in), and whether that is over
/// the cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
  pub id: PanelId,
  pub from: Pos2,
  pub at: Pos2,
  pub over: bool,
}

/// The pattern a lock's cells are of: its file, or a soup's name (its size and its seed). The same
/// cells under another rule are the same places.
pub fn pattern_key(d: &Doc) -> String {
  match &d.path {
    Some(p) => p.display().to_string(),
    None => d.name.clone(),
  }
}

/// A lock's place as its panel's head names it: a rectangle by its size and its corner, a word or
/// a tile by its first cell.
pub fn place_words(v: VisId, l: Lock) -> String {
  use super::values::group;
  match v.info().part {
    Part::Selection => format!("{} × {} at {}, {}", group(l.w), group(l.h), l.x, l.y),
    _ => format!("x {}, y {}", l.x, l.y),
  }
}

impl App {
  /// The cells a visual's padlock holds it on, where it is shut.
  pub fn lock_of(&self, v: VisId) -> Option<Lock> {
    let l = self.settings.board.panel(PanelId::Vis(v)).lock.filter(|_| v.locks())?;
    // (the screensaver's universes are not the one the board's panels are locked in, nor is the
    // last of them, until the pattern open before it is open again; and the paper's is another)
    let here = self.saver.is_none() && !self.printed(v) && self.settings.here.locks_of.as_ref() == Some(&pattern_key(&self.doc));
    here.then_some(l)
  }

  /// The fetch a visual's data come from now: a panel locked on a word has that word's own; one drawn as
  /// the paper printed it has none.
  pub fn fetch_of(&self, v: VisId) -> Option<Fetch> {
    if self.printed(v) {
      return None;
    }
    match (Fetch::of(v), self.lock_of(v)) {
      (Some(Fetch::Word), Some(l)) => Some(Fetch::WordAt(l.x, l.y)),
      (f, _) => f,
    }
  }

  /// The visuals with a padlock whose panels are not closed: open, maximized, in windows of their
  /// own, or minimized to their heads.
  fn padlocked(&self) -> Vec<VisId> {
    let here = |v: VisId| self.layout.panel(PanelId::Vis(v)).is_some_and(|p| p.shown != Shown::Closed);
    crate::vis::ALL.iter().map(|i| i.id).filter(|&v| v.locks() && here(v)).collect()
  }

  /// The cells a visual that follows the cursor or the selection shows at this moment, from the
  /// data it is drawn from; none where it shows none.
  pub(super) fn cells_shown(&self, v: VisId) -> Option<Lock> {
    let got = self.shown_of(v).0?;
    match v.info().part {
      Part::Word => got.data.downcast_ref::<WordData>().map(|d| Lock::word(d.x0, d.y)),
      Part::Cell => self.visuals.taken.as_ref().map(|t| Lock { x: t.x0 + t.cell as i64, y: t.y, w: 1, h: 1 }),
      Part::Selection => got.data.downcast_ref::<super::vis_eng::CellsData>()?.sel.as_ref().map(|s| Lock::of(s.rect)),
      Part::Tile => got.data.downcast_ref::<super::vis_lanes::LanesData>()?.tile_rect().map(Lock::of),
      Part::Node => {
        let d = got.data.downcast_ref::<super::vis_memo::NodeData>()?;
        d.at.map(|(x, y)| Lock { x, y, w: 1 << d.level.min(62), h: 1 << d.level.min(62) })
      }
      _ => None,
    }
  }

  /// The word, or the tile, `(x, y)` lies in, as a visual's lock on it is: a tile of the GPU's
  /// grid for Lanes where a grid is known (else one of the tiles its kernels have).
  fn cells_at(&self, v: VisId, x: i64, y: i64) -> Lock {
    match v.info().part {
      Part::Word => Lock::word(x, y),
      Part::Cell => Lock { x, y, w: 1, h: 1 },
      Part::Tile => {
        let tile = self.visuals.lanes_fetch.lock().expect("lock poisoned").tile_of(x, y);
        tile.map_or(Lock { x: x.div_euclid(64) * 64, y: y.div_euclid(48) * 48, w: 64, h: 48 }, Lock::of)
      }
      _ => Lock::tile(x, y),
    }
  }

  /// The cells a locked visual holds, as they are framed and named: its lock's; Lanes', the tile
  /// it shows, where the GPU's grid was laid anew since (a tile lies where its grid does).
  pub fn held_cells(&self, v: VisId) -> Option<Lock> {
    let l = self.lock_of(v)?;
    if v.info().part == Part::Tile {
      let (mx, my) = l.middle();
      let inside = |r: &Lock| mx >= r.x && my >= r.y && mx - r.x < r.w as i64 && my - r.y < r.h as i64;
      return Some(self.cells_shown(v).filter(inside).unwrap_or(l));
    }
    Some(l)
  }

  /// Shut a visual's padlock on `l`, or open it (`None`).
  fn set_lock(&mut self, v: VisId, l: Option<Lock>) {
    // (locks left of another pattern do not come back with this one)
    self.locks_opened();
    self.settings.board.panel_mut(PanelId::Vis(v)).lock = l;
    // (at once, not at the next frame: what it shows is handed on to its own fetch)
    self.feed_visuals();
    self.chrome_dirty = true;
  }

  /// Whether the board's padlocks can be turned: not while the screensaver plays, whose visuals
  /// follow its own universes; that is said, and that they cannot.
  fn may_lock(&mut self, asked: String) -> bool {
    if self.saver.is_none() {
      return true;
    }
    self.refuse(Refusal::Unavailable {
      asked,
      why: "the screensaver plays, and its visuals follow its own universes".into(),
      next: "Esc ends it: the board and its padlocks are as they were".into(),
    });
    false
  }

  /// P K, or a click on the padlock: shut on the cells the panel shows, or open again.
  pub fn toggle_lock(&mut self, id: PanelId) -> bool {
    let asked = |w: &str| format!("{w}: {}", id.name());
    if !self.may_lock(asked("Not locked")) {
      return false;
    }
    let PanelId::Vis(v) = id else {
      self.refuse(Refusal::Unavailable { asked: asked("Not locked"), why: NO_PADLOCK.into(), next: WHICH.into() });
      return false;
    };
    if !v.locks() {
      self.refuse(Refusal::Unavailable { asked: asked("Not locked"), why: NO_PADLOCK.into(), next: WHICH.into() });
      return false;
    }
    if self.printed(v) {
      self.refuse(Refusal::Unavailable {
        asked: asked("Not locked"),
        why: "it is drawn as the paper printed it, and follows nothing".into(),
        next: "Bring the live one back [vis.paper]".into(),
      });
      return false;
    }
    if self.lock_of(v).is_some() {
      self.set_lock(v, None);
      return true;
    }
    // (minimized to its head, it shows none: the cursor's)
    let cells = self.cells_shown(v).or_else(|| self.cursor_cell().map(|(x, y)| self.cells_at(v, x, y)));
    let Some(l) = cells else {
      self.refuse(Refusal::Unavailable {
        asked: asked("Not locked"),
        why: "it shows no cells now".into(),
        next: "Point at live cells, place the cursor (C, or a click on the cells), or drag its padlock onto some".into(),
      });
      return false;
    };
    self.set_lock(v, Some(l));
    true
  }

  /// F K: the padlock of every open panel that follows the cursor or the selection shut, each on
  /// what it shows; with all of them shut, opened.
  pub(super) fn lock_all(&mut self) -> bool {
    if !self.may_lock("Nothing locked".into()) {
      return false;
    }
    let open: Vec<VisId> = self.open_visuals().into_iter().filter(|&v| v.locks() && !self.printed(v)).collect();
    if open.is_empty() {
      self.refuse(Refusal::Unavailable {
        asked: "Nothing locked".into(),
        why: "no panel that follows the cursor or the selection is open".into(),
        next: format!("Open one [vis.find]: {}", super::vis_open::names(&crate::vis::ALL.iter().map(|i| i.id).filter(|v| v.locks()).collect::<Vec<_>>())),
      });
      return false;
    }
    let names = super::vis_open::names;
    if open.iter().all(|&v| self.lock_of(v).is_some()) {
      for &v in &open {
        self.set_lock(v, None);
      }
      self.message = Some(Message::Note(super::About::Lock, format!("Following the cursor again: {}.", names(&open))));
      return true;
    }
    let (mut shut, mut left) = (Vec::new(), Vec::new());
    for &v in open.iter().filter(|&&v| self.lock_of(v).is_none()) {
      match self.cells_shown(v) {
        Some(l) => shut.push((v, l)),
        None => left.push(v),
      }
    }
    for &(v, l) in &shut {
      self.set_lock(v, Some(l));
    }
    let shut: Vec<VisId> = shut.into_iter().map(|s| s.0).collect();
    if shut.is_empty() {
      self.refuse(Refusal::Unavailable {
        asked: format!("Not locked: {}", names(&left)),
        why: if left.len() == 1 { "it shows no cells now".into() } else { "they show no cells now".into() },
        next: "Point at live cells, or place the cursor (C, or a click on the cells)".into(),
      });
      return false;
    }
    let mut words = format!("Locked on what {} shows: {}.", if shut.len() == 1 { "it" } else { "each" }, names(&shut));
    if !left.is_empty() {
      words += &format!(" Not {}, which {} no cells now.", names(&left), if left.len() == 1 { "shows" } else { "show" });
    }
    self.message = Some(Message::Note(super::About::Lock, words));
    self.chrome_dirty = true;
    true
  }

  /// P G, or a click on the place a shut padlock names: the viewport centred on it, at the scale
  /// it has, or where the place does not fit, at the largest that shows it whole. The cursor and
  /// the lock stay.
  pub fn go_to_lock(&mut self, id: PanelId) -> bool {
    if !self.may_lock(format!("Not gone to the cells of {}", id.name())) {
      return false;
    }
    let held = match id {
      PanelId::Vis(v) => self.held_cells(v),
      _ => None,
    };
    let Some(l) = held else {
      let locks = matches!(id, PanelId::Vis(v) if v.locks());
      self.refuse(Refusal::Unavailable {
        asked: format!("Not gone to the cells of {}", id.name()),
        why: if locks { "its padlock is open: it is locked on none".into() } else { NO_PADLOCK.into() },
        next: if locks { "Lock it on the cells it shows first [panel.lock]".into() } else { WHICH.into() },
      });
      return false;
    };
    self.show_cells(l);
    true
  }

  /// The viewport centred on cells, at the scale it has, or where they do not fit, at the largest that
  /// shows them whole.
  pub(super) fn show_cells(&mut self, l: Lock) {
    self.follow_off();
    let (w, h) = self.viewport_px();
    // (under the strip no cell is seen: the place clears it, and as much at the foot, so that its
    // middle is the viewport's; in a visual's corner the universe is under no strip)
    let strip = if self.layout.corner.is_some() { 0.0 } else { (STRIP * self.scale) as f64 };
    let (rw, rh) = (w, (h - 2.0 * strip).max(1.0));
    let c = 1.0 / self.view.scale.cells_per_px();
    self.view = if l.w as f64 * c <= rw && l.h as f64 * c <= rh {
      ViewState { x: Pos::middle(l.x, l.w), y: Pos::middle(l.y, l.h), scale: self.view.scale }
    } else {
      ViewState::fitting(l.x, l.y, l.w, l.h, w, h, (0.0, strip, rw, rh))
    };
    self.moved_by_hand();
    self.chrome_dirty = true;
  }

  // ---- a padlock dragged onto the cells -----------------------------------------------------------

  /// The padlock taken by the pointer.
  pub(super) fn aim_begin(&mut self, id: PanelId, at: Pos2) {
    if matches!(id, PanelId::Vis(v) if v.locks()) && !self.settings.pointer_off {
      self.aim = Some(Aim { id, from: at, at, over: false });
    }
  }

  /// The pointer with the padlock at `at`, `over` the cells or something else.
  pub(super) fn aim_to(&mut self, at: Pos2, over: bool) {
    if let Some(a) = &mut self.aim {
      (a.at, a.over) = (at, over);
    }
  }

  /// Let go: over the cells the panel is locked there, else nothing has changed.
  pub(super) fn aim_end(&mut self) {
    let cells = self.aim_cells();
    let Some(a) = self.aim.take() else { return };
    if let (PanelId::Vis(v), Some(l)) = (a.id, cells) {
      self.set_lock(v, Some(l));
    }
  }

  /// The word or the tile under a padlock dragged over the cells: where it would lock its panel.
  pub fn aim_cells(&self) -> Option<Lock> {
    let a = self.aim.filter(|a| a.over)?;
    let PanelId::Vis(v) = a.id else { return None };
    let (x, y) = self.cell_under(a.at);
    Some(self.cells_at(v, x, y))
  }

  // ---- the locks of a pattern ---------------------------------------------------------------------

  /// A universe opened: where it is of another pattern than the locks', they are all opened, those
  /// of the kept boards too.
  pub(super) fn locks_opened(&mut self) {
    // (the screensaver opens its own, and leaves the board's to the pattern it comes back to)
    if self.saver.is_some() {
      return;
    }
    let key = pattern_key(&self.doc);
    if self.settings.here.locks_of.as_ref() != Some(&key) {
      for p in &mut self.settings.board.panels {
        p.lock = None;
      }
      for e in self.settings.vis.boards.values_mut().flat_map(|b| b.visuals.iter_mut()) {
        e.lock = None;
      }
      self.settings.here.locks_of = Some(key);
      self.aim = None;
    }
  }

  /// The places framed in the viewport: each open panel's lock once (`true`), but for those another
  /// visual covers, and the cells under a padlock held over them.
  pub fn held_places(&self) -> Vec<(Lock, bool)> {
    let mut v: Vec<(Lock, bool)> = Vec::new();
    let locks = self.padlocked().into_iter().filter(|&v| !self.hidden(PanelId::Vis(v))).filter_map(|v| self.held_cells(v)).map(|l| (l, true));
    for (l, shut) in locks.chain(self.aim_cells().map(|l| (l, false))) {
      if !v.iter().any(|o| o.0 == l) {
        v.push((l, shut));
      }
    }
    v
  }

  /// The padlocks in the panels' heads: each with the place it holds, where it is shut.
  pub fn padlocks(&self) -> Vec<Padlock> {
    self.padlocked().into_iter().filter(|&v| !self.printed(v)).map(|v| Padlock { panel: PanelId::Vis(v), place: self.held_cells(v).map(|l| place_words(v, l)) }).collect()
  }
}

const NO_PADLOCK: &str = "it follows neither the cursor nor the selection";
const WHICH: &str = "The panels that do have a padlock in their heads";

/// A padlock as the chrome draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Padlock {
  pub panel: PanelId,
  /// shut: the place it holds
  pub place: Option<String>,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_place_is_named_by_its_first_cell_and_a_rectangle_by_its_size_too() {
    assert_eq!(place_words(VisId::Word, Lock::word(545, 300)), "x 544, y 300");
    assert_eq!(place_words(VisId::Network, Lock::word(-1, -7)), "x -32, y -7");
    assert_eq!(place_words(VisId::Selection, Lock { x: 486, y: 243, w: 144, h: 88 }), "144 × 88 at 486, 243");
    assert_eq!(place_words(VisId::Selection, Lock { x: -5, y: 0, w: 4096, h: 1 }), "4,096 × 1 at -5, 0");
  }

  #[test]
  fn the_panels_with_a_padlock_are_those_the_specification_names() {
    let with: Vec<&str> = crate::vis::ALL.iter().filter(|i| i.id.locks()).map(|i| i.name).collect();
    assert_eq!(with, ["Network", "Gate rows", "Word", "Bit-planes", "Paths", "Table loads", "Transitions", "Selection", "Lanes"]);
  }

  #[test]
  fn a_lock_at_the_universes_ends_has_its_middle_inside_it() {
    let far = 1i64 << 61;
    for l in [Lock::word(-far, -far), Lock::word(far - 1, far - 1), Lock::tile(-far, far - 1), Lock { x: -far, y: -far, w: 1 << 62, h: 1 << 62 }] {
      let (x, y) = l.middle();
      assert!(x >= l.x && y >= l.y && (x as i128) < l.x as i128 + l.w as i128 && (y as i128) < l.y as i128 + l.h as i128, "{l:?}: {x}, {y}");
    }
  }
}
