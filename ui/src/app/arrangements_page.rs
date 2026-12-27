//! The page of the arrangements (ui/spec.html, Making it one's own; `own.layout`): each as a small window with the panels where they stand, one more
//! place for what is on screen, and what can be done with the one in hand.

use std::sync::Arc;

use egui::{Rect, Vec2};

use super::{
  arrangements::Kept,
  pages::{Field, Section, Setting, Value},
  App, Refusal,
};
use crate::{
  layout::{self, PanelId, Shown},
  settings::{Arrangement, Settings},
};

/// An arrangement on its page, or the place for one more.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
  /// `None`: one more
  pub kept: Option<Kept>,
  /// what is on screen is as it has it
  pub here: bool,
}

/// An arrangement laid out in this window: where its panels stand, from back to front, each with whether it has the window's middle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
  pub window: Vec2,
  pub panels: Vec<(PanelId, Rect, bool)>,
}

/// The arrangements laid out, while the page is shown, and what they were made of.
#[derive(Default)]
pub(super) struct Minis {
  of: Option<(Vec2, Vec<Arrangement>)>,
  pub made: Arc<Vec<Laid>>,
}

/// What was on screen, and what the way back from that led to, before an arrangement was brought back.
#[derive(Clone, Debug, PartialEq)]
pub struct Undone {
  on_screen: Arrangement,
  from: Option<Arrangement>,
}

/// What can be done with the tile in hand, after the tiles: each by its place among these.
pub const DONE: [&str; 4] = ["Its name", "Bring it back", "Keep what is on screen as it", "Remove it"];

/// "8 panels, 4 visuals, 1 overlay".
pub(super) fn holds(a: &Arrangement) -> String {
  let open = |vis: bool| a.board.panels.iter().filter(|p| p.shown != Shown::Closed && !p.id.is_window() && matches!(p.id, PanelId::Vis(_)) == vis).count();
  let words = |n: usize, one: &str| (n > 0).then(|| format!("{n} {one}{}", if n == 1 { "" } else { "s" }));
  let v: Vec<String> = [words(open(false), "panel"), words(open(true), "visual"), words(a.overlays.len(), "overlay")].into_iter().flatten().collect();
  if v.is_empty() {
    "the universe alone".into()
  } else {
    v.join(", ")
  }
}

impl App {
  /// The arrangement in hand on the page, or `None` for the place of one more.
  fn tile_in_hand(&self) -> Option<Kept> {
    let k = self.settings_window.as_ref().map_or(0, |w| w.tile);
    self.arrangements().get(k).cloned()
  }

  /// How many tiles the page has, that of one more among them.
  pub(super) fn tiles(&self) -> usize {
    self.arrangements().len() + 1
  }

  pub(super) fn arrangements_page(&self, st: &Settings) -> Vec<Setting> {
    let all = self.arrangements();
    let mut v: Vec<Setting> = Vec::with_capacity(all.len() + 1 + DONE.len());
    for k in all {
      let of = match &k {
        Kept::Named(n) => st.layouts.get(n).cloned(),
        k => self.arrangement_of(k),
      };
      let of = of.unwrap_or_default();
      let name = k.name().to_string();
      v.push(Setting::new(name, holds(&of), Field::Tile(Tile { here: self.on_screen(&of), kept: Some(k) })));
    }
    v.push(Setting::new("One more", "What is on screen, under a name", Field::Tile(Tile { kept: None, here: false })));
    let on = self.tile_in_hand();
    let here = on.as_ref().and_then(|k| self.arrangement_of(k)).is_some_and(|a| self.on_screen(&a));
    let own = matches!(on, Some(Kept::AsShipped | Kept::Before)).then_some("it is the program's own");
    let none = on.is_none().then_some("nothing is kept there yet");
    let there = here.then_some("it is on screen");
    let name = on.as_ref().map_or("", Kept::name);
    let says = if on.is_none() { "What is on screen is kept under the name typed" } else { "Typed anew, it has another" };
    v.push(Setting::new(DONE[0], says, Field::Text(name.into())).where_empty("a name").unless(own));
    v.push(Setting::new(DONE[1], "The panels, the visuals and the overlays stand as it has them", Field::Button).press(DONE[1]).unless(none.or(there)));
    v.push(Setting::new(DONE[2], "In place of what it has", Field::Button).press(DONE[2]).unless(own.or(none).or(there)));
    v.push(Setting::new(DONE[3], "What is on screen stays as it is", Field::Button).press(DONE[3]).unless(own.or(none)));
    v
  }

  pub(super) fn set_arrangements_page(&mut self, i: usize, v: Value) {
    let n = self.tiles();
    let on = self.tile_in_hand();
    match (i.checked_sub(n), v, on) {
      // (of a tile: it is brought back; that of one more waits for its name)
      (None, Value::Press, _) => {
        if let Some(k) = self.arrangements().get(i).cloned() {
          self.bring_back_arrangement(&k);
        }
      }
      (Some(0), Value::Text(t), None) if !t.trim().is_empty() => {
        if self.keep_arrangement(&t) {
          self.tile_to(&Kept::Named(t.trim().to_string()), None);
        }
      }
      (Some(0), Value::Text(t), Some(Kept::Named(was))) => {
        if self.rename_arrangement(&was, &t) {
          self.tile_to(&Kept::Named(t.trim().to_string()), Some(n));
        }
      }
      (Some(1), Value::Press, Some(k)) => self.bring_back_arrangement(&k),
      (Some(2), Value::Press, Some(Kept::Named(name))) => drop(self.keep_arrangement(&name)),
      (Some(3), Value::Press, Some(Kept::Named(name))) => {
        self.settings.layouts.remove(&name);
        self.tile_to(&Kept::AsShipped, Some(n));
      }
      _ => {}
    }
  }

  /// An arrangement brought back from the page: Cancel takes that back too.
  fn bring_back_arrangement(&mut self, k: &Kept) {
    let (n, was) = (self.tiles(), Undone { on_screen: self.arrangement(), from: self.arranged_from.clone() });
    if !self.arrange(k) {
      return;
    }
    if let Some(w) = &mut self.settings_window {
      w.arranged.get_or_insert(Box::new(was));
    }
    // (what was on screen may have a tile now, or have none any more)
    let on = if self.arrangement_of(k).is_some() { k.clone() } else { Kept::AsShipped };
    self.tile_to(&on, Some(n));
  }

  /// What was on screen before the window's first arrangement was brought back, again.
  pub(super) fn undo_arranging(&mut self, u: Undone) {
    self.arranged(&u.on_screen);
    self.arranged_from = u.from;
  }

  /// The tile of `k` in hand. The keys stay on what they were on, a tile or one of the settings after them, where there were `was` tiles; or they
  /// are on it, whatever they were on (one more, named).
  fn tile_to(&mut self, k: &Kept, was: Option<usize>) {
    let (at, n) = (self.arrangements().iter().position(|a| a == k).unwrap_or(0), self.tiles());
    if let Some(w) = self.settings_window.as_mut().filter(|w| w.at.section() == Some(Section::Arrangements)) {
      w.tile = at;
      w.focused = was.filter(|was| w.focused >= *was).map_or(at, |was| w.focused - was + n);
      w.seek += 1;
    }
    self.chrome_dirty = true;
  }

  /// An arrangement under another name, where that is not another's.
  fn rename_arrangement(&mut self, was: &str, to: &str) -> bool {
    let to = to.trim();
    if to == was {
      return false;
    }
    if let Some(why) = self.arrangement_name_wrong(to).or(to.is_empty().then(|| "it has no name".to_string())) {
      self.refuse(Refusal::NotDone { tag: "Not named", what: if to.is_empty() { was } else { to }.to_string(), why, next: "Give it another".into() });
      return false;
    }
    let Some(a) = self.settings.layouts.remove(was) else { return false };
    self.settings.layouts.insert(to.to_string(), a);
    true
  }

  /// Why the arrangement in hand cannot have the name typed.
  pub(super) fn arrangement_name_wrong(&self, text: &str) -> Option<String> {
    let to = text.trim();
    let same = self.tile_in_hand().is_some_and(|k| k.name() == to);
    if to.is_empty() || same {
      return None;
    }
    let taken = self.settings.layouts.contains_key(to).then(|| "another arrangement has that name".to_string());
    Self::name_to_have(to).err().map(str::to_string).or(taken)
  }

  /// Each tick: the arrangements laid out for the page, while it is shown, and anew where they or the window are others.
  pub(super) fn poll_minis(&mut self) {
    if self.settings_section() != Some(Section::Arrangements) {
      self.minis = Minis::default();
      return;
    }
    let of: Vec<Arrangement> = self.arrangements().iter().filter_map(|k| self.arrangement_of(k)).collect();
    if self.minis.of.as_ref().is_some_and(|(size, was)| *size == self.size && *was == of) {
      return;
    }
    let made = Arc::new(of.iter().map(|a| self.laid(a)).collect());
    self.minis = Minis { of: Some((self.size, of)), made };
    self.chrome_dirty = true;
  }

  fn laid(&self, a: &Arrangement) -> Laid {
    let l = layout::layout(self.size, self.scale, &self.board_here(a), &self.menu_names(), self.settings.panels.overlap);
    Laid { window: self.size, panels: l.drawn().into_iter().filter(|b| !b.id.is_window() && b.shown != Shown::Undocked).map(|b| (b.id, b.rect, b.middle)).collect() }
  }
}
