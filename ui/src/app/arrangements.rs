//! What is on screen beside the universe, kept under a name and brought back by it (ui/spec.html, Making it one's own; `own.layout`): the
//! panels, the visuals, the overlays and the instruments, where they stand and how. What a pattern's cells have to do with it is not in
//! it: a padlock stays as it is.

use super::{message::About, overlays::Ov, palette, palette::PaletteRow, App, Message, Refusal};
use crate::{
  board::SHIPPED,
  layout::{Board, PanelId, Shown},
  settings::Arrangement,
};

/// One of the arrangements that can be brought back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
  AsShipped,
  /// under a name of a person's
  Named(String),
  /// what was on screen before the last was brought back, where nothing else has it
  Before,
}

impl Kept {
  pub fn name(&self) -> &str {
    match self {
      Kept::AsShipped => "As shipped",
      Kept::Named(n) => n,
      Kept::Before => "As it was before",
    }
  }
}

/// Whether two boards look alike: which of two panels was handled last is not asked.
pub(super) fn alike(a: &Board, b: &Board) -> bool {
  let of = |b: &Board| {
    let mut panels: Vec<_> = b.panels.iter().filter(|p| !p.id.is_window()).map(|p| (p.id, p.shown, p.paper, (p.shown != Shown::Closed).then_some(p.place))).collect();
    panels.sort_by_key(|p| p.0);
    let mut links = b.links.clone();
    links.sort();
    (panels, links, b.in_middle())
  };
  of(a) == of(b)
}

impl App {
  /// What is on screen now, as it is kept. The program's own windows are not in it: they are there for a while in any arrangement.
  pub fn arrangement(&self) -> Arrangement {
    let mut board = self.settings.board.clone();
    for p in &mut board.panels {
      p.lock = None;
      if p.id.is_window() {
        p.shown = Shown::Closed;
      }
    }
    board.called = board.called.filter(|c| !c.is_window());
    Arrangement { board, board_as_shipped: SHIPPED, overlays: self.overlays.list.clone(), legend: self.settings.overlays.legend }
  }

  /// The arrangement kept so, where there is one.
  pub fn arrangement_of(&self, k: &Kept) -> Option<Arrangement> {
    match k {
      Kept::AsShipped => Some(Arrangement { board: Board::shipped_in(self.size), board_as_shipped: SHIPPED, ..Default::default() }),
      Kept::Named(n) => self.settings.layouts.get(n).cloned(),
      Kept::Before => self.arranged_from.clone(),
    }
  }

  /// All there are: as shipped, then a person's by their names, then what was on screen before.
  pub fn arrangements(&self) -> Vec<Kept> {
    let own = self.settings.layouts.keys().cloned().map(Kept::Named);
    std::iter::once(Kept::AsShipped).chain(own).chain(self.arranged_from.is_some().then_some(Kept::Before)).collect()
  }

  /// The one of that name; where none has it, one that has it in other letters, large for small.
  pub(super) fn arrangement_named(&self, name: &str) -> Option<Kept> {
    let all = self.arrangements();
    let of = |same: &dyn Fn(&str) -> bool| all.iter().find(|k| same(k.name())).cloned();
    of(&|n| n == name).or_else(|| of(&|n| n.eq_ignore_ascii_case(name)))
  }

  /// The board of `a` as it is on this window: one of an older program has the panels that came since, and panels a smaller window moves apart are
  /// no longer linked.
  pub(super) fn board_here(&self, a: &Arrangement) -> Board {
    let mut board = a.board.clone();
    board.bring_up(a.board_as_shipped, self.size);
    board.complete();
    board.unlink_apart(self.size);
    board
  }

  /// Whether what is on screen is as `a` has it.
  pub fn on_screen(&self, a: &Arrangement) -> bool {
    alike(&self.board_here(a), &self.settings.board) && a.overlays.iter().filter(|o| self.has_overlay(o.ov)).eq(&self.overlays.list) && a.legend == self.settings.overlays.legend
  }

  /// Whether there is such an overlay: one of a person's own may be gone since.
  pub(super) fn has_overlay(&self, ov: Ov) -> bool {
    match ov {
      Ov::Own(k) => (k as usize) < self.settings.overlays.own.len(),
      Ov::Built(k) => (k as usize) < self.overlays.built.len(),
      _ => true,
    }
  }

  /// The arrangement kept so brought back. What was on screen is had again as well, where nothing keeps it.
  pub fn arrange(&mut self, k: &Kept) -> bool {
    let Some(a) = self.arrangement_of(k) else {
      self.refuse(Refusal::NotDone { tag: "Not arranged", what: k.name().to_string(), why: "no arrangement is kept under that name".into(), next: "What is on screen can be kept as it".into() });
      return false;
    };
    let was = self.arrangement();
    let kept = self.arrangements().iter().filter(|k| **k != Kept::Before).any(|k| self.arrangement_of(k).is_some_and(|a| self.on_screen(&a)));
    self.arranged(&a);
    // (the way back leads there and back again)
    self.arranged_from = (*k == Kept::Before || !kept).then_some(was);
    self.message = Some(Message::Note(About::Arranged, format!("{}: the panels, the visuals and the overlays stand as it has them.", k.name())));
    true
  }

  /// Whether an arrangement can have the name, or why not.
  pub(super) fn name_to_have(name: &str) -> Result<(), &'static str> {
    match name.trim() {
      "" => Err("it has no name"),
      n if [Kept::AsShipped, Kept::Before].iter().any(|k| k.name().eq_ignore_ascii_case(n)) => Err("that name is the program's own"),
      _ => Ok(()),
    }
  }

  /// The names in the palette to keep what is on screen under (`own.layout`): the one typed, then those that have one.
  pub(super) fn arrangement_names(&self, text: &str) -> Vec<PaletteRow> {
    let t = text.trim();
    let replaced = |n: &str| self.settings.layouts.contains_key(n).then(|| "what it has is replaced".to_string());
    // (as the name of a file to save: it is none of those that are there)
    let typed = (!t.is_empty()).then(|| {
      let note = Self::name_to_have(t).is_ok().then(|| replaced(t).unwrap_or("a new one".into()));
      PaletteRow::new(t).icon("floppy-disk").gives(t).if_so(Self::name_to_have(t).map_err(str::to_string)).note(note)
    });
    let there = self.settings.layouts.keys().filter(|n| n.as_str() != t && palette::score(t, n).is_some());
    typed.into_iter().chain(there.map(|n| PaletteRow::new(n).icon("layout-dashboard").gives(n).note(replaced(n)))).collect()
  }

  /// The arrangements in the palette to bring one back (`own.arrange`), each with what it holds.
  pub(super) fn arrangement_rows(&self, text: &str) -> Vec<PaletteRow> {
    let row = |k: Kept| {
      let a = self.arrangement_of(&k)?;
      palette::score(text, k.name())?;
      Some(PaletteRow::new(k.name()).icon("layout-dashboard").gives(k.name()).note(Some(super::arrangements_page::holds(&a))).tag(self.on_screen(&a).then(|| "on screen".to_string())))
    };
    self.arrangements().into_iter().filter_map(row).collect()
  }

  /// What is on screen kept under a name, in place of what that had.
  pub fn keep_arrangement(&mut self, name: &str) -> bool {
    let name = name.trim();
    if let Err(why) = Self::name_to_have(name) {
      self.refuse(Refusal::NotDone { tag: "Not kept", what: name.to_string(), why: why.into(), next: "Give it another".into() });
      return false;
    }
    let anew = self.settings.layouts.insert(name.to_string(), self.arrangement()).is_some();
    self.message = Some(Message::Note(About::Arranged, format!("{} {name}: what is on screen now.", if anew { "Kept anew as" } else { "Kept as" })));
    self.chrome_dirty = true;
    true
  }

  /// The panels, the visuals and the overlays as `a` has them. A window of the program's own stays as it is, and in front; a panel open in both
  /// keeps the cells its padlock holds, which are the pattern's on screen.
  pub(super) fn arranged(&mut self, a: &Arrangement) {
    // (nothing of the board is in hand any more)
    (self.drag, self.moving, self.aim, self.linking) = (None, None, None, false);
    let was = &self.settings.board;
    let mut board = self.board_here(a);
    for p in &mut board.panels {
      let now = was.panel(p.id);
      if p.id.is_window() {
        *p = now.clone();
      } else {
        p.lock = now.lock.filter(|_| now.shown != Shown::Closed);
      }
    }
    board.called = was.called.filter(|c| c.is_window()).or(board.called);
    let windows: Vec<PanelId> = was.back_to_front().into_iter().filter(|p| p.is_window()).collect();
    windows.into_iter().for_each(|w| board.raise(w));
    (self.settings.board, self.settings.board_as_shipped) = (board, SHIPPED);
    self.overlays.list = a.overlays.iter().copied().filter(|o| self.has_overlay(o.ov)).collect();
    self.settings.overlays.legend = a.legend;
    self.relayout();
    self.keep_touching_links();
    self.library.typing &= self.layout.panel(PanelId::Drawer).is_some_and(|b| b.shown != Shown::Closed);
    self.overlays_changed();
  }
}
