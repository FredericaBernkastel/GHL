//! The page of the keys (ui/spec.html, Making it one's own; `own.keys`): every command with the key it is on, sorted as a person likes. A key is
//! given by pressing it; one that another command has in the same place is shown with that command, and neither changes until a person has said
//! which of them gives way.

use super::{
  pages::{Field, Section, Setting},
  settings_window::SettingsWindow,
  *,
};
use crate::{
  keys::{key_text, Group, Keymap, Mods, Row, Settles, MENUS},
  settings::Settings,
};

/// The key of a command, as its row has it.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyField {
  pub action: String,
  pub icon: String,
  /// as the key table writes it; empty where the command is reached by its name alone
  pub key: String,
  /// where it acts
  pub place: String,
  /// why it cannot be another
  pub stays: Option<&'static str>,
}

/// A key that is not given to the command `name`: the next one pressed may be.
fn not_given(name: String, why: String) -> Refusal {
  Refusal::NotDone { tag: "Key not given", what: name, why, next: "Press another".into() }
}

/// What the rows are sorted by, and so what they stand under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
  /// a menu's commands together, in the menu's order
  #[default]
  Command,
  /// what is pressed with a key together: a key that is free is one that is not there
  Key,
  /// the keys of a place together
  Place,
}

impl Sort {
  pub const ALL: [Sort; 3] = [Sort::Command, Sort::Key, Sort::Place];
  /// the head of its column
  pub fn name(self) -> &'static str {
    match self {
      Sort::Command => "command",
      Sort::Key => "key",
      Sort::Place => "where",
    }
  }
}

/// A command waits for its key to be pressed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waiting {
  /// a group's first key was: its second is waited for
  pub after: Option<Group>,
  /// the last one pressed is none to have: it, and why
  pub wrong: Option<String>,
}

/// A key that is another command's already: asked about under the row of the one it was given to.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
  /// the command it was given to, by its place on the page
  pub i: usize,
  pub key: String,
  /// the answer the keys are on
  pub on: usize,
}

/// The question as it is drawn: a change-over switch, the key on its blade.
#[derive(Clone, Debug, PartialEq)]
pub struct ClashScene {
  pub i: usize,
  pub key: String,
  /// `C is taken in the viewport`
  pub title: String,
  /// what has it, and what wants it; and the key that has, which it goes on having until it is answered: "it has W"
  pub has: String,
  pub wants: String,
  pub now: String,
  /// what comes of the answers, in pieces: the names and the keys in it are stronger
  pub then: Vec<(bool, String)>,
  /// each answer's words, and what it does; `None`: all stays as it is
  pub answers: Vec<(&'static str, Option<Settles>)>,
  pub on: usize,
}

const NONE: &str = "Without a key";
/// What the rows sorted by their keys stand under, in this order.
const HELD: [&str; 11] = [
  "By themselves",
  "With Shift",
  "With Ctrl",
  "With Alt",
  "After O, the overlays",
  "After F, the visuals",
  "After L, the light",
  "After P, the panel in the focus",
  "After M, a view to keep",
  "After ', a view kept",
  NONE,
];
/// And those sorted by their places, as the table names each and as its head does.
const PLACES: [(&str, &str); 7] = [
  ("anywhere", "Anywhere"),
  ("anywhere but a text field", "Anywhere but a text field"),
  ("viewport", "The viewport"),
  ("a tool in hand", "A tool in hand"),
  ("a panel", "A panel"),
  ("a visual", "A visual"),
  ("the settings window", "The settings window"),
];

/// Where a command's key acts, as its row says it.
pub fn place_words(k: &KeyField) -> &str {
  if k.key.is_empty() {
    "by its name alone"
  } else {
    &k.place
  }
}

/// Which of [`HELD`] a key stands under.
fn held(key: &str) -> usize {
  let after = |g: Group| key.starts_with(&format!("{} ", g.key()));
  match () {
    _ if key.is_empty() => HELD.len() - 1,
    _ if key.starts_with("Alt") => 3,
    _ if key.starts_with("Ctrl+") => 2,
    _ if key.starts_with("Shift+") => 1,
    _ => Group::ALL.iter().position(|&g| after(g)).map_or(0, |k| 4 + k),
  }
}

/// The key itself, without what is held with it or pressed before it: letters first, then what else is one sign, then the keys with names.
fn by_key(key: &str) -> (u8, String) {
  let last = key.rsplit_once([' ', '+']).filter(|(_, k)| !k.is_empty()).map_or(key, |(_, k)| k);
  let kind = match last.chars().next() {
    Some(c) if last.chars().count() == 1 && c.is_ascii_alphabetic() => 0,
    Some(_) if last.chars().count() == 1 => 1,
    _ => 2,
  };
  (kind, last.to_lowercase())
}

/// The page's rows in the order they are shown, each with what it stands under.
pub(super) fn order(sort: Sort, page: &[Setting]) -> Vec<(usize, &'static str)> {
  let key = |i: usize| if let Field::Key(k) = &page[i].field { k } else { unreachable!("the page of the keys has nothing else") };
  let mut v: Vec<(usize, &'static str)> = (0..page.len()).map(|i| (i, page[i].group)).collect();
  match sort {
    Sort::Command => v.sort_by_key(|&(i, g)| (MENUS.iter().position(|m| *m == g), i)),
    Sort::Key => {
      v.iter_mut().for_each(|r| r.1 = HELD[held(&key(r.0).key)]);
      v.sort_by_cached_key(|&(i, _)| (held(&key(i).key), if key(i).key.is_empty() { Default::default() } else { by_key(&key(i).key) }, i));
    }
    Sort::Place => {
      let at = |i: usize| if key(i).key.is_empty() { PLACES.len() } else { PLACES.iter().position(|p| p.0 == key(i).place).unwrap_or(PLACES.len()) };
      v.iter_mut().for_each(|r| r.1 = PLACES.get(at(r.0)).map_or(NONE, |p| p.1));
      v.sort_by_cached_key(|&(i, _)| (at(i), held(&key(i).key), if key(i).key.is_empty() { Default::default() } else { by_key(&key(i).key) }, i));
    }
  }
  v
}

/// Where two commands would both have a key, as a sentence goes on with it: nothing where that is anywhere.
fn there(of: &Row) -> &'static str {
  match of.place.as_str() {
    "viewport" => " in the viewport",
    "a tool in hand" => " with a tool in hand",
    "a panel" => " in a panel",
    "a visual" => " in a visual",
    "the settings window" => " in the settings window",
    _ => "",
  }
}

impl App {
  /// The settings of the page: a command each, in the key table's order.
  pub(super) fn keys_page(&self, st: &Settings) -> Vec<Setting> {
    let of = |rows: &[Row], key: &dyn Fn(&Row) -> Option<String>| -> Vec<Setting> {
      rows
        .iter()
        .map(|r| {
          let menu = MENUS.iter().find(|m| **m == r.menu()).copied().unwrap_or_default();
          let field = KeyField { action: r.action.clone(), icon: r.icon.clone(), key: key(r).unwrap_or_default(), place: r.place.clone(), stays: r.stays() };
          let stays = field.stays;
          Setting::new(r.name(), "", Field::Key(field)).in_group(menu).unless(stays)
        })
        .collect()
    };
    match () {
      _ if st.keys == self.settings.keys => of(&self.keymap.rows, &|r| r.key.clone()),
      _ if st.keys.is_empty() => of(&self.keymap.rows, &|r| r.shipped.clone()),
      _ => of(&Keymap::with(&st.keys).unwrap_or_default().rows, &|r| r.key.clone()),
    }
  }

  /// The settings of a section in the order its page has them, each with the head it stands under.
  pub(super) fn settings_order(&self, s: Section, page: &[Setting]) -> Vec<(usize, &'static str)> {
    if s == Section::Keys {
      return order(self.settings_folds.sort, page);
    }
    page.iter().enumerate().map(|(i, st)| (i, st.group)).collect()
  }

  /// The keys a person changed are others: what each does is, from the next one pressed.
  pub(super) fn keys_changed(&mut self) {
    if let Ok(k) = Keymap::with(&self.settings.keys) {
      self.printed = Arc::new(k.printed());
      self.keymap = k;
    }
    self.chrome_dirty = true;
  }

  /// A key given to a command, by its place on the page; none, `""`. One that another has there is asked about, and nothing changes.
  pub(super) fn give_key(&mut self, i: usize, key: &str) {
    let Some(row) = self.keymap.rows.get(i) else { return };
    let (action, name) = (row.action.clone(), row.name().to_string());
    if !key.is_empty() {
      if let Some(why) = self.keymap.refuses(&action, key) {
        self.refuse(not_given(name, format!("{key} {why}")));
        return;
      }
      let holders = self.keymap.holders(&action, key);
      if let Some(h) = holders.first() {
        let why = format!("{key} is taken{}: {} has it", there(h), h.name());
        match &mut self.settings_window {
          Some(w) => (w.clash, w.waiting, w.focused) = (Some(Clash { i, key: key.to_string(), on: 0 }), None, i),
          None => self.refuse(not_given(name, why)),
        }
        self.chrome_dirty = true;
        return;
      }
    }
    self.settings.keys = self.keymap.after(&self.settings.keys, &action, key, Settles::Over);
    self.keys_changed();
  }

  /// The question of a key that two want answered.
  pub(super) fn settle_key(&mut self, how: Option<Settles>) {
    let Some(c) = self.settings_window.as_mut().and_then(|w| w.clash.take()) else { return };
    self.chrome_dirty = true;
    if let (Some(how), Some(row)) = (how, self.keymap.rows.get(c.i)) {
      self.settings.keys = self.keymap.after(&self.settings.keys, &row.action, &c.key, how);
      self.keys_changed();
    }
  }

  /// The keys of a menu put back as shipped, or all of them. One whose key another command has by now stays as it is, and is asked about.
  pub(super) fn keys_back(&mut self, menu: Option<&str>) {
    let of: Vec<String> = self.keymap.rows.iter().filter(|r| menu.is_none_or(|m| r.menu() == m)).map(|r| r.action.clone()).collect();
    let (keys, left) = Keymap::back(&self.settings.keys, &of);
    self.settings.keys = keys;
    self.keys_changed();
    if let Some(i) = left.first().and_then(|a| self.keymap.rows.iter().position(|r| r.action == *a)) {
      let shipped = self.keymap.rows[i].shipped.clone().unwrap_or_default();
      self.give_key(i, &shipped);
    }
  }

  /// Whether a command waits for its key, or a key that two want is asked about: whatever is pressed is of that.
  pub(super) fn awaits_a_key(&self) -> bool {
    self.settings_focused() && self.settings_window.as_ref().is_some_and(|w| w.waiting.is_some() || w.clash.is_some())
  }

  /// A key while a command waits for its own: it is that one's. Delete takes away the one it has.
  pub(super) fn awaited_key(&mut self, p: Press) {
    self.chrome_dirty = true;
    let of = self.settings_focus().and_then(|(_, i, st)| if let Field::Key(k) = st.field { Some((i, k)) } else { None });
    let Some(w) = &mut self.settings_window else { return };
    let (Some(waits), Some((i, k)), false) = (w.waiting.clone(), of, p.repeat) else { return };
    if waits.after.is_none() && p.mods == Mods::NONE {
      if p.key == Key::Delete {
        w.waiting = None;
        return self.give_key(i, "");
      }
      let first = if let Key::Char(c) = p.key { Group::of_letter(c).filter(|g| !g.viewport_only()) } else { None };
      if first.is_some() {
        w.waiting = Some(Waiting { after: first, wrong: None });
        return;
      }
    }
    let key = key_text(p, waits.after);
    match self.keymap.refuses(&k.action, &key) {
      Some(why) => w.waiting = Some(Waiting { after: None, wrong: Some(format!("{key} {why}")) }),
      None => {
        w.waiting = None;
        self.give_key(i, &key);
      }
    }
  }

  /// A key while a key that two want is asked about: the arrows and Tab from answer to answer, Enter the one they are on.
  pub(super) fn clash_key(&mut self, p: Press) {
    let Some(c) = self.clash_scene() else { return };
    let n = c.answers.len();
    let on = match (p.key, p.mods.shift) {
      (Key::Enter, _) => return self.settle_key(c.answers[c.on].1),
      (Key::Right | Key::Down, _) | (Key::Tab, false) => (c.on + 1) % n,
      (Key::Left | Key::Up, _) | (Key::Tab, true) => (c.on + n - 1) % n,
      _ => return,
    };
    if let Some(c) = self.settings_window.as_mut().and_then(|w| w.clash.as_mut()) {
      c.on = on;
      self.chrome_dirty = true;
    }
  }

  /// The question as it is drawn, while it is asked.
  pub(super) fn clash_scene(&self) -> Option<ClashScene> {
    let c = self.settings_window.as_ref().and_then(|w: &SettingsWindow| w.clash.as_ref())?;
    let row = self.keymap.rows.get(c.i)?;
    let by = self.keymap.holders(&row.action, &c.key);
    let first = by.first()?;
    let mut then = vec![(false, "Changed over, ".to_string())];
    for (k, h) in by.iter().enumerate() {
      then.push((false, if k == 0 { "" } else if k + 1 == by.len() { " and " } else { ", " }.to_string()));
      then.push((true, h.name().to_string()));
    }
    then.push((false, format!(" {} no key.", if by.len() > 1 { "have" } else { "has" })));
    let swaps = self.keymap.swaps(&row.action, &c.key);
    if swaps {
      then.extend([(false, " Swapped, it has ".to_string()), (true, row.key.clone().unwrap_or_default()), (false, ".".to_string())]);
    }
    let mut answers = vec![("Change over", Some(Settles::Over))];
    answers.extend(swaps.then_some(("Swap the two", Some(Settles::Swap))));
    answers.push(("Leave it", None));
    let more = if by.len() > 1 { format!(", and {} more", by.len() - 1) } else { String::new() };
    Some(ClashScene {
      i: c.i,
      title: format!("{} is taken{}", c.key, there(first)),
      key: c.key.clone(),
      has: format!("{}{more}", first.name()),
      wants: row.name().to_string(),
      now: row.key.as_ref().map_or_else(|| "it has none".to_string(), |k| format!("it has {k}")),
      then: then.into_iter().filter(|t| !t.1.is_empty()).collect(),
      on: c.on.min(answers.len() - 1),
      answers,
    })
  }

  /// What the keys in the settings' file took from others that it says nothing of, said as the program starts.
  pub(super) fn say_gave_way(&mut self) {
    let none = |a: &String| self.keymap.row(a).map(|r| r.name().to_string());
    let of: Vec<String> = self.keymap.gave_way.iter().filter_map(none).collect();
    if let (Some(first), None) = (of.first(), &self.message) {
      let who = if of.len() > 1 { format!("{first} and {} more have", of.len() - 1) } else { format!("{first} has") };
      self.message = Some(Message::Note(About::Settings, format!("{who} no key: another command has it, by the settings' file.")));
    }
  }
}
