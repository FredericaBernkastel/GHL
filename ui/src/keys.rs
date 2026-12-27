//! The keymap, as data: the registry's key table (ui/spec.html, Keys), exported from the
//! specification into `data/keys.json` and held equal to it by a test. An event and the place
//! the focus is in become an action's name here, and nowhere else; no key is written in code.
//!
//! A key is read by character where it is a letter and by place where it is punctuation (the
//! platform does that when it makes a [`Press`]): `O` is whichever key types `o`, `[` is the key
//! in that place on any layout.
//!
//! The table is never changed: a person's keys are kept beside it ([`Keymap::with`], `own.keys`), and a row has both, the one it is on
//! ([`Row::key`]), which is the one printed everywhere, and the one it ships with ([`Row::shipped`]). No two actions have one key in one
//! place: who has it already is asked of the map ([`Keymap::holders`]), and it is a person who says which of them gives way.

use std::{borrow::Cow, collections::BTreeMap};

use serde::Deserialize;

/// The key table as the specification exports it.
pub const TABLE: &str = include_str!("../data/keys.json");
/// The place, as the table names it, of the keys a tool in hand has of its own ([`Place::Hand`]).
const HAND: &str = "a tool in hand";
/// The place of a row without a key, reached by its name; and the one it has with a key.
const BY_NAME: &str = "palette";
const NAMED_WITH_A_KEY: &str = "anywhere but a text field";
/// The menus, in the order the top strip shows them.
pub const MENUS: [&str; 11] = ["File", "Edit", "View", "Run", "Overlays", "Visuals", "Light", "Instruments", "Panel", "Window", "Palette and focus"];

/// One row of the key table.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Row {
  pub action: String,
  pub label: String,
  /// the key it is on
  #[serde(default)]
  pub key: Option<String>,
  /// the key the program ships it with
  #[serde(skip)]
  pub shipped: Option<String>,
  #[serde(rename = "where")]
  pub place: String,
  pub group: String,
  pub item: String,
  pub icon: String,
}

impl Row {
  /// The menu the row is in: the group's name without its keys ("Light (L, then)" is "Light").
  pub fn menu(&self) -> &str {
    self.group.split(" (").next().unwrap_or(&self.group)
  }
  /// Its name, as a list of commands has it: what asks for more before it runs is not marked so there.
  pub fn name(&self) -> &str {
    self.label.trim_end_matches('…')
  }
  /// Whether it has no key and is reached by its name alone.
  pub fn by_name(&self) -> bool {
    self.place == BY_NAME || self.key.is_none()
  }
  /// The key as a person reads it, `None` where the row is reached by name.
  pub fn key_label(&self) -> Option<&str> {
    self.key.as_deref()
  }
  /// Whether it is on another key than the one it ships with.
  pub fn changed(&self) -> bool {
    self.key != self.shipped
  }
  /// It is on `key`, or on none.
  fn give(&mut self, key: Option<&str>) {
    // (its own key again is written as it shipped, and its place is the one it shipped with)
    self.key = match (key, &self.shipped) {
      (Some(k), Some(s)) if same_key(k, s) => Some(s.clone()),
      (k, _) => k.map(str::to_string),
    };
    if self.place == BY_NAME && self.key.is_some() {
      self.place = NAMED_WITH_A_KEY.to_string();
    }
  }
  /// Why its key cannot be another, where it cannot: it stands for more than one, or it is not one that is pressed.
  pub fn stays(&self) -> Option<&'static str> {
    let k = self.shipped.as_deref()?;
    match k {
      "Esc" => Some("Esc backs out of whatever is open"),
      "Alt, held" => Some("Alt, held, is no key that is pressed"),
      _ if k.contains("1–9") => Some("its digits stay"),
      _ if k.contains('←') => Some("the four arrows stay"),
      _ => None,
    }
  }
}

/// A key, as the platform hands it over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
  /// a letter (lower case) or a punctuation key, by the character printed in its place on a US
  /// layout
  Char(char),
  Space,
  Enter,
  Escape,
  Tab,
  Backspace,
  Delete,
  Insert,
  Home,
  End,
  PageUp,
  PageDown,
  Left,
  Right,
  Up,
  Down,
  F(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mods {
  pub ctrl: bool,
  pub shift: bool,
  pub alt: bool,
}

impl Mods {
  pub const NONE: Mods = Mods { ctrl: false, shift: false, alt: false };
  pub const SHIFT: Mods = Mods { ctrl: false, shift: true, alt: false };
  pub const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };
  pub const ALT: Mods = Mods { ctrl: false, shift: false, alt: true };
}

/// A key pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
  pub key: Key,
  pub mods: Mods,
  /// Windows' own repeat of a held key
  pub repeat: bool,
}

impl Press {
  pub fn new(key: Key, mods: Mods) -> Press {
    Press { key, mods, repeat: false }
  }
  pub fn plain(key: Key) -> Press {
    Press::new(key, Mods::NONE)
  }
  pub fn ch(c: char) -> Press {
    Press::plain(Key::Char(c))
  }
}

/// A direction an arrow names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
  Left,
  Right,
  Up,
  Down,
}

impl Dir {
  pub fn of(key: Key) -> Option<Dir> {
    match key {
      Key::Left => Some(Dir::Left),
      Key::Right => Some(Dir::Right),
      Key::Up => Some(Dir::Up),
      Key::Down => Some(Dir::Down),
      _ => None,
    }
  }
  /// the unit step: x right, y down
  pub fn step(self) -> (i64, i64) {
    match self {
      Dir::Left => (-1, 0),
      Dir::Right => (1, 0),
      Dir::Up => (0, -1),
      Dir::Down => (0, 1),
    }
  }
}

/// Where the focus is, as the key table's `where` column names places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
  Viewport,
  /// the universe with a tool in hand: the tool's own keys, and the viewport's but for those
  Hand,
  /// a panel or a list
  Panel,
  /// a visual's panel: the arrows go from mark to mark of it
  Visual,
  /// a text field: the palette's line
  Text,
  /// the settings window
  Settings,
}

impl Place {
  pub const ALL: [Place; 6] = [Place::Viewport, Place::Hand, Place::Panel, Place::Visual, Place::Text, Place::Settings];
}

/// A group of keys, opened by its first key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
  Overlays,
  Visuals,
  Light,
  Panel,
  Keep,
  Recall,
}

impl Group {
  pub const ALL: [Group; 6] = [Group::Overlays, Group::Visuals, Group::Light, Group::Panel, Group::Keep, Group::Recall];
  /// the key that opens it
  pub fn letter(self) -> char {
    match self {
      Group::Overlays => 'o',
      Group::Visuals => 'f',
      Group::Light => 'l',
      Group::Panel => 'p',
      Group::Keep => 'm',
      Group::Recall => '\'',
    }
  }
  pub fn of_letter(c: char) -> Option<Group> {
    Group::ALL.into_iter().find(|g| g.letter() == c)
  }
  /// that key as it is printed
  pub fn key(self) -> &'static str {
    match self {
      Group::Overlays => "O",
      Group::Visuals => "F",
      Group::Light => "L",
      Group::Panel => "P",
      Group::Keep => "M",
      Group::Recall => "'",
    }
  }
  /// a digit after it: a board's, a set's, a view's keys, which stay
  pub fn digit(self, d: usize) -> String {
    format!("{} {d}", self.key())
  }
  pub fn name(self) -> &'static str {
    match self {
      Group::Overlays => "Overlays",
      Group::Visuals => "Visuals",
      Group::Light => "Light",
      Group::Panel => "Panel",
      Group::Keep => "Keep this view as",
      Group::Recall => "Back to view",
    }
  }
  /// What its keys are of, in the middle of a sentence.
  fn of_what(self) -> &'static str {
    match self {
      Group::Overlays => "the overlays",
      Group::Visuals => "the visuals",
      Group::Light => "the light",
      Group::Panel => "the panel in the focus",
      Group::Keep => "keeping a view",
      Group::Recall => "the views kept",
    }
  }
  /// the place its keys work in: the two of views only over the universe
  pub fn viewport_only(self) -> bool {
    matches!(self, Group::Keep | Group::Recall)
  }
}

/// What a binding hands its action besides its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arg {
  None,
  Dir(Dir),
  Digit(u8),
}

/// A key or chord of the table, parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chord {
  /// one key with its modifiers
  Single(Key, Mods, Arg),
  /// a group's first key, then this key
  Second(Group, Key, Arg),
  /// Alt, held
  HoldAlt,
}

impl Chord {
  /// Whether it is the same key, whatever it hands its action.
  fn is(&self, o: &Chord) -> bool {
    match (self, o) {
      (Chord::Single(k, m, _), Chord::Single(l, n, _)) => (k, m) == (l, n),
      (Chord::Second(g, k, _), Chord::Second(h, l, _)) => (g, k) == (h, l),
      (Chord::HoldAlt, Chord::HoldAlt) => true,
      _ => false,
    }
  }
}

/// An action found for a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit<'a> {
  pub action: &'a str,
  pub arg: Arg,
}

/// What a key did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome<'a> {
  /// an action, with what the key gave it
  Action(Hit<'a>),
  /// a group of keys opened: the keys panel shows its second keys
  Open(Group),
  /// the key means nothing here
  Nothing,
}

#[derive(Clone, Debug)]
struct Binding {
  row: usize,
  chord: Chord,
}

/// The keymap: the table and its parsed keys.
#[derive(Clone, Debug)]
pub struct Keymap {
  pub rows: Vec<Row>,
  bindings: Vec<Binding>,
  /// the actions whose shipped key a person gave to another, and said nothing of them: they have none (a key given by hand in the
  /// settings' file, or one a later release ships)
  pub gave_way: Vec<String>,
}

fn key_word(w: &str) -> Option<Key> {
  Some(match w {
    "Space" => Key::Space,
    "Enter" => Key::Enter,
    "Esc" => Key::Escape,
    "Tab" => Key::Tab,
    "Home" => Key::Home,
    "End" => Key::End,
    "Delete" | "Del" => Key::Delete,
    "Backspace" => Key::Backspace,
    "Ins" => Key::Insert,
    "PgUp" => Key::PageUp,
    "PgDn" => Key::PageDown,
    "←" => Key::Left,
    "→" => Key::Right,
    "↑" => Key::Up,
    "↓" => Key::Down,
    w if w.len() > 1 && w.starts_with('F') && w[1..].chars().all(|c| c.is_ascii_digit()) => Key::F(w[1..].parse().ok()?),
    w if w.chars().count() == 1 => Key::Char(w.chars().next()?.to_ascii_lowercase()),
    _ => return None,
  })
}

fn parse_mods(s: &str) -> (Mods, &str) {
  let mut m = Mods::NONE;
  let mut rest = s;
  loop {
    if let Some(r) = rest.strip_prefix("Ctrl+") {
      m.ctrl = true;
      rest = r;
    } else if let Some(r) = rest.strip_prefix("Shift+") {
      m.shift = true;
      rest = r;
    } else if let Some(r) = rest.strip_prefix("Alt+") {
      m.alt = true;
      rest = r;
    } else {
      return (m, rest);
    }
  }
}

/// The chords a key column stands for; empty where it names none this module can read.
fn parse_key(text: &str) -> Vec<Chord> {
  let text = text.trim();
  if text == "Alt, held" {
    return vec![Chord::HoldAlt];
  }
  let (mods, rest) = parse_mods(text);
  let words: Vec<&str> = rest.split_whitespace().collect();
  // four arrows: one chord a direction
  if words.len() == 4 && words.iter().all(|w| matches!(*w, "←" | "↑" | "↓" | "→")) {
    return words.iter().filter_map(|w| key_word(w)).map(|k| Chord::Single(k, mods, Arg::Dir(Dir::of(k).unwrap()))).collect();
  }
  if words.len() == 2 && mods == Mods::NONE {
    let first = words[0].chars().next().map(|c| c.to_ascii_lowercase());
    if let Some(g) = first.filter(|_| words[0].chars().count() == 1).and_then(Group::of_letter) {
      // a range of digits: one chord a digit
      if words[1] == "1–9" || words[1] == "1-9" {
        return (1..=9u8).map(|d| Chord::Second(g, Key::Char((b'0' + d) as char), Arg::Digit(d))).collect();
      }
      if let Some(k) = key_word(words[1]) {
        let arg = match k {
          Key::Char(c) if c.is_ascii_digit() => Arg::Digit(c as u8 - b'0'),
          _ => Dir::of(k).map_or(Arg::None, Arg::Dir),
        };
        return vec![Chord::Second(g, k, arg)];
      }
    }
  }
  if words.len() == 1 {
    if let Some(k) = key_word(words[0]) {
      return vec![Chord::Single(k, mods, Arg::None)];
    }
  }
  Vec::new()
}

/// The rows' keys, read.
fn bound(rows: &[Row]) -> Vec<Binding> {
  rows.iter().enumerate().flat_map(|(row, r)| r.key.iter().flat_map(|k| parse_key(k)).map(move |chord| Binding { row, chord })).collect()
}

/// A row as it is once it has a key: one reached by its name has a place for one.
fn with_a_key(r: &Row) -> Row {
  Row { place: if r.place == BY_NAME { NAMED_WITH_A_KEY.to_string() } else { r.place.clone() }, ..r.clone() }
}

/// Whether `g`'s first key opens it with the focus at `place`.
fn opens(g: Group, place: Place) -> bool {
  place != Place::Text && (!g.viewport_only() || matches!(place, Place::Viewport | Place::Hand))
}

/// Whether two keys written are the same key.
pub fn same_key(a: &str, b: &str) -> bool {
  let (a, b) = (parse_key(a), parse_key(b));
  !a.is_empty() && a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.is(b))
}

/// A key pressed as the table writes it, after the first key of the group that is open.
pub fn key_text(p: Press, after: Option<Group>) -> String {
  let mut t = after.map(|g| format!("{} ", key_name(Key::Char(g.letter())))).unwrap_or_default();
  for (held, name) in [(p.mods.ctrl, "Ctrl+"), (p.mods.alt, "Alt+"), (p.mods.shift, "Shift+")] {
    if held {
      t += name;
    }
  }
  t + &key_name(p.key)
}

impl Default for Keymap {
  fn default() -> Self {
    Keymap::from_json(TABLE).expect("the key table exported from ui/spec.html")
  }
}

impl Keymap {
  pub fn from_json(text: &str) -> Result<Keymap, String> {
    let mut rows: Vec<Row> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    for r in &mut rows {
      r.shipped = r.key.clone();
      if let Some(k) = r.key.as_ref().filter(|k| parse_key(k).is_empty()) {
        return Err(format!("the key of {} cannot be read: {k}", r.action));
      }
    }
    Ok(Keymap { bindings: bound(&rows), rows, gave_way: Vec::new() })
  }

  /// The table with the keys a person changed, by their actions: each a key as the table writes one, or none (`""`). A key the table gives to
  /// another action in the same place is taken from that one ([`Keymap::gave_way`]); of two a person gave the same, or one no action can
  /// have, there is no keymap: the action, and what is wrong with its key. (An action this release has not is passed over.)
  pub fn with(changes: &BTreeMap<String, String>) -> Result<Keymap, (String, String)> {
    let mut map = Keymap::default();
    let mut given = Vec::new();
    for (action, key) in changes {
      let Some(i) = map.rows.iter().position(|r| r.action == *action) else { continue };
      if !key.trim().is_empty() {
        if let Some(why) = map.refuses(action, key) {
          return Err((action.clone(), format!("is \"{key}\", and {why}")));
        }
      }
      map.rows[i].give(Some(key.trim()).filter(|k| !k.is_empty()));
      given.push(i);
    }
    for &i in &given {
      let (action, key) = (map.rows[i].action.clone(), map.rows[i].key.clone());
      for held in key.map(|k| map.holders(&action, &k).iter().map(|r| r.action.clone()).collect::<Vec<_>>()).unwrap_or_default() {
        let j = map.rows.iter().position(|r| r.action == held).expect("a row of its own");
        if given.contains(&j) {
          return Err((action, format!("is \"{}\", which {held} has in the same place", map.rows[i].key.as_deref().unwrap_or_default())));
        }
        map.rows[j].give(None);
        map.gave_way.push(held);
      }
    }
    map.bindings = bound(&map.rows);
    Ok(map)
  }

  pub fn row(&self, action: &str) -> Option<&Row> {
    self.rows.iter().find(|r| r.action == action)
  }

  /// The key an action is on, as it is printed.
  pub fn key(&self, action: &str) -> Option<&str> {
    self.row(action).and_then(Row::key_label)
  }

  /// Why `action` cannot have `key`, as the rest of a sentence that begins with the key: no action can, or one has it that keeps its own.
  pub fn refuses(&self, action: &str, key: &str) -> Option<String> {
    let row = self.row(action)?;
    if let Some(why) = row.stays() {
      return Some(why.to_string());
    }
    let chords = parse_key(key);
    let [chord] = chords[..] else {
      return Some(if chords.is_empty() { "is no key this program reads" } else { "stands for more than one key" }.to_string());
    };
    let why = match chord {
      Chord::HoldAlt => Some("opens every key there is, held".to_string()),
      Chord::Second(g, ..) if g.viewport_only() => Some(format!("stands after {}, which takes a view's digit", key_name(Key::Char(g.letter())))),
      Chord::Second(..) => None,
      Chord::Single(k, m, _) => match (k, m) {
        (Key::Escape, Mods::NONE) => Some("backs out of whatever is open".to_string()),
        (Key::F(4) | Key::Tab | Key::Escape | Key::Space, Mods { alt: true, .. }) | (Key::Escape, Mods { ctrl: true, .. }) | (Key::Delete, Mods { ctrl: true, alt: true, .. }) => {
          Some("is Windows' own".to_string())
        }
        (Key::Char(c), Mods::NONE) => {
          let row = with_a_key(row);
          Group::of_letter(c).filter(|g| Place::ALL.into_iter().any(|p| p != Place::Text && opens(*g, p) && self.applies(&row, p))).map(|g| format!("opens the keys of {}", g.of_what()))
        }
        _ => None,
      },
    };
    // (nor one that another action keeps, whatever a person says)
    why.or_else(|| self.holders(action, key).into_iter().find_map(|h| h.stays().map(|why| format!("is of {}, and {why}", h.name()))))
  }

  /// The other actions that have `key` in a place where `action` would have it.
  pub fn holders(&self, action: &str, key: &str) -> Vec<&Row> {
    let (Some(row), chords) = (self.row(action).map(with_a_key), parse_key(key)) else { return Vec::new() };
    let meet = |o: &Row| {
      // (what a tool in hand has of its own goes before the viewport's: that is what its place is for)
      let apart = [(&row, o), (o, &row)].iter().any(|(a, b)| a.place == HAND && b.place == "viewport");
      !apart && Place::ALL.into_iter().any(|p| self.applies(&row, p) && self.applies(o, p))
    };
    self.rows.iter().filter(|o| o.action != action && meet(o) && o.key.as_ref().is_some_and(|k| parse_key(k).iter().any(|c| chords.iter().any(|d| d.is(c))))).collect()
  }

  /// The keys a person changed, `changed`, with `key` given to `action` (`""`: it has none). What the others that have it lose by that is
  /// for a person to say: `Settles::Over` leaves them without a key, `Settles::Swap` gives the one there is the key this one had.
  pub fn after(&self, changed: &BTreeMap<String, String>, action: &str, key: &str, how: Settles) -> BTreeMap<String, String> {
    let mut of = changed.clone();
    let mut put = |action: &str, key: &str| {
      let shipped = self.row(action).and_then(|r| r.shipped.as_deref()).unwrap_or_default();
      if key == shipped || same_key(key, shipped) {
        of.remove(action);
      } else {
        of.insert(action.to_string(), key.to_string());
      }
    };
    if !key.is_empty() {
      let had = self.key(action).filter(|_| how == Settles::Swap).unwrap_or_default();
      self.holders(action, key).iter().for_each(|h| put(&h.action, had));
    }
    put(action, key);
    of
  }

  /// Whether the one action that has `key`, where `action` would have it, can have the key of `action` in exchange.
  pub fn swaps(&self, action: &str, key: &str) -> bool {
    let (Some(had), [h]) = (self.key(action), &self.holders(action, key)[..]) else { return false };
    self.refuses(&h.action, had).is_none() && self.holders(&h.action, had).iter().all(|o| o.action == action)
  }

  /// The keys a person changed, with those of `actions` as they ship again; and the ones of them that are not, for another action has their
  /// key now, and it is a person who says which of the two gives way.
  pub fn back(changed: &BTreeMap<String, String>, actions: &[String]) -> (BTreeMap<String, String>, Vec<String>) {
    let mut stay: Vec<String> = Vec::new();
    loop {
      let of: BTreeMap<String, String> = changed.iter().filter(|(a, _)| !actions.contains(a) || stay.contains(a)).map(|(a, k)| (a.clone(), k.clone())).collect();
      let more: Vec<String> = Keymap::with(&of).map_or(Vec::new(), |k| k.gave_way).into_iter().filter(|a| actions.contains(a) && !stay.contains(a)).collect();
      if more.is_empty() {
        return (of, stay);
      }
      // (one that stays as it is may have the key of another)
      stay.extend(more);
    }
  }

  /// The keys as they are printed.
  pub fn printed(&self) -> Printed {
    Printed(self.rows.iter().map(|r| (r.action.clone(), (r.key.clone(), r.name().to_string()))).collect())
  }

  /// The menus, in the order the top strip shows them, each with its rows in the table's order.
  pub fn menus(&self) -> Vec<(&str, Vec<&Row>)> {
    let mut by: BTreeMap<usize, (&str, Vec<&Row>)> = BTreeMap::new();
    for r in &self.rows {
      let m = r.menu();
      let at = MENUS.iter().position(|o| *o == m).unwrap_or(MENUS.len());
      by.entry(at).or_insert((m, Vec::new())).1.push(r);
    }
    by.into_values().collect()
  }

  /// Whether a row's key acts with the focus at `place`.
  pub fn applies(&self, row: &Row, place: Place) -> bool {
    match row.place.as_str() {
      "anywhere" => true,
      "anywhere but a text field" => place != Place::Text,
      "viewport" => matches!(place, Place::Viewport | Place::Hand),
      HAND => place == Place::Hand,
      "a panel" => matches!(place, Place::Panel | Place::Visual),
      "a visual" => place == Place::Visual,
      "the settings window" => place == Place::Settings,
      _ => false,
    }
  }

  /// What `press` does with the focus at `place` and the group `open` (if one is open).
  ///
  /// In a text field only the field's own keys, Enter and Esc and the keys of `anywhere` with a
  /// modifier act; with a group open only its second keys do (and Esc, which the caller handles).
  pub fn lookup(&self, press: Press, place: Place, open: Option<Group>) -> Outcome<'_> {
    if let Some(g) = open {
      for b in &self.bindings {
        if let Chord::Second(bg, k, arg) = b.chord {
          if bg == g && k == press.key && !press.mods.ctrl {
            return Outcome::Action(Hit { action: &self.rows[b.row].action, arg });
          }
        }
      }
      return Outcome::Nothing;
    }
    // in a text field nothing fires but the field's own keys, Enter and Esc: only a chord with
    // Ctrl or Alt, or a function key, reaches the keymap
    if place == Place::Text && !press.mods.ctrl && !press.mods.alt && !matches!(press.key, Key::F(_)) {
      return Outcome::Nothing;
    }
    // (the tool in hand has its own meaning for some of the viewport's keys)
    let of = |b: &Binding, own: bool| match b.chord {
      Chord::Single(k, m, arg) if k == press.key && m == press.mods => {
        let row = &self.rows[b.row];
        ((row.place == HAND) == own && self.applies(row, place)).then_some(Hit { action: &row.action, arg })
      }
      _ => None,
    };
    if let Some(hit) = [true, false].into_iter().find_map(|own| self.bindings.iter().find_map(|b| of(b, own))) {
      return Outcome::Action(hit);
    }
    // a group's first key: a letter without modifiers, out of a text field
    if let (Key::Char(c), Mods::NONE) = (press.key, press.mods) {
      if place != Place::Text {
        if let Some(g) = Group::of_letter(c).filter(|g| opens(*g, place)) {
          return Outcome::Open(g);
        }
      }
    }
    Outcome::Nothing
  }

  /// The second keys of a group, as the keys panel shows them: the key, the action, its label.
  pub fn seconds(&self, g: Group) -> Vec<(Key, Arg, &Row)> {
    self
      .bindings
      .iter()
      .filter_map(|b| match b.chord {
        Chord::Second(bg, k, arg) if bg == g => Some((k, arg, &self.rows[b.row])),
        _ => None,
      })
      .collect()
  }

  /// What each key does with `mods` held, as the keys panel shows it: at `place`; or, of a key that means nothing there,
  /// elsewhere, and that it does not here.
  pub fn board(&self, place: Place, mods: Mods) -> Vec<(Key, &Row, bool)> {
    let mut v: Vec<(Key, &Row, bool)> = Vec::new();
    for b in &self.bindings {
      let Chord::Single(k, m, _) = b.chord else { continue };
      if (m.ctrl, m.shift) != (mods.ctrl, mods.shift) {
        continue;
      }
      let (row, here) = (&self.rows[b.row], self.applies(&self.rows[b.row], place));
      match v.iter_mut().find(|x| x.0 == k) {
        // (the hand's own key in place of the viewport's)
        Some(x) if here && (!x.2 || row.place == HAND) => *x = (k, row, here),
        Some(_) => {}
        None => v.push((k, row, here)),
      }
    }
    v
  }

  /// The row Alt held opens.
  pub fn hold_alt(&self) -> Option<&Row> {
    self.bindings.iter().find(|b| b.chord == Chord::HoldAlt).map(|b| &self.rows[b.row])
  }

  /// The key that opens group `g`'s rows, for a row reached through it.
  pub fn group_of(&self, action: &str) -> Option<Group> {
    self.bindings.iter().find_map(|b| match b.chord {
      Chord::Second(g, _, _) if self.rows[b.row].action == action => Some(g),
      _ => None,
    })
  }
}

/// How a key that another action has already is settled, by a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settles {
  /// what has it has none from then on
  Over,
  /// the two have each other's
  Swap,
}

/// The keys as they are printed, by their actions, each with what the action is called: all that the chrome and the program's sentences have of
/// the keymap. No key is written among their words, for a person may have changed it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Printed(BTreeMap<String, (Option<String>, String)>);

impl Printed {
  /// The key an action is on.
  pub fn of(&self, action: &str) -> Option<&str> {
    self.0.get(action).and_then(|r| r.0.as_deref())
  }

  /// `words` with the keys of the actions that are named in them: `Open a pattern [file.open]` ends with "(Ctrl+O)", and with nothing where
  /// that has no key; `Select [edit.select, then the arrows]` with "(S, then the arrows)". And `<file.save>` is the key alone, or where there
  /// is none what the command is called, by which the palette finds it.
  pub fn said<'a>(&self, words: &'a str) -> Cow<'a, str> {
    if !words.contains(['[', '<']) {
      return Cow::Borrowed(words);
    }
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while let Some(i) = rest.find(['[', '<']) {
      let (before, at) = rest.split_at(i);
      out.push_str(before);
      let ends = if at.starts_with('[') { ']' } else { '>' };
      let named = at[1..].split_once(ends).and_then(|(t, after)| {
        let (action, more) = t.split_once(',').map_or((t, ""), |(a, m)| (a, m));
        self.0.get(action).map(|r| (r, more, after))
      });
      // (a bracket that names no action is one)
      let Some(((key, name), more, after)) = named else {
        out.push_str(&at[..1]);
        rest = &at[1..];
        continue;
      };
      match (key, ends) {
        (Some(k), ']') => out.push_str(&format!("({k}{}{more})", if more.is_empty() { "" } else { "," })),
        (None, ']') => out.truncate(out.trim_end().len()),
        (Some(k), _) => out.push_str(k),
        (None, _) => out.push_str(&format!("\u{201c}{name}\u{201d}")),
      }
      rest = after;
    }
    out.push_str(rest);
    Cow::Owned(out)
  }
}

/// A key as the keys panel and the menus print it.
pub fn key_name(k: Key) -> String {
  match k {
    Key::Char(' ') | Key::Space => "Space".into(),
    Key::Char(c) => c.to_ascii_uppercase().to_string(),
    Key::Enter => "Enter".into(),
    Key::Escape => "Esc".into(),
    Key::Tab => "Tab".into(),
    Key::Backspace => "Backspace".into(),
    Key::Delete => "Del".into(),
    Key::Insert => "Ins".into(),
    Key::Home => "Home".into(),
    Key::End => "End".into(),
    Key::PageUp => "PgUp".into(),
    Key::PageDown => "PgDn".into(),
    Key::Left => "←".into(),
    Key::Right => "→".into(),
    Key::Up => "↑".into(),
    Key::Down => "↓".into(),
    Key::F(n) => format!("F{n}"),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_key_of_the_table_is_read() {
    let k = Keymap::default();
    assert_eq!(k.lookup(Press::plain(Key::Space), Place::Viewport, None), Outcome::Action(Hit { action: "run.play", arg: Arg::None }));
    assert_eq!(k.lookup(Press::new(Key::Home, Mods::SHIFT), Place::Panel, None), Outcome::Action(Hit { action: "run.origin", arg: Arg::None }));
    assert_eq!(k.lookup(Press::ch('o'), Place::Viewport, None), Outcome::Open(Group::Overlays));
    assert_eq!(k.lookup(Press::ch('b'), Place::Viewport, Some(Group::Overlays)), Outcome::Action(Hit { action: "overlay.bbox", arg: Arg::None }));
    assert_eq!(k.lookup(Press::ch('3'), Place::Viewport, Some(Group::Keep)), Outcome::Action(Hit { action: "view.keep", arg: Arg::Digit(3) }));
    assert_eq!(k.lookup(Press::plain(Key::Left), Place::Viewport, None), Outcome::Action(Hit { action: "view.pan", arg: Arg::Dir(Dir::Left) }));
    assert_eq!(k.lookup(Press::plain(Key::Left), Place::Panel, None), Outcome::Nothing);
    assert_eq!(k.lookup(Press::ch('k'), Place::Text, None), Outcome::Nothing);
    assert_eq!(k.lookup(Press::new(Key::Char('k'), Mods::CTRL), Place::Text, None), Outcome::Action(Hit { action: "keys.palette", arg: Arg::None }));
    assert_eq!(k.lookup(Press::plain(Key::Up), Place::Panel, Some(Group::Panel)), Outcome::Action(Hit { action: "panel.max", arg: Arg::Dir(Dir::Up) }));
  }

  fn changed(of: &[(&str, &str)]) -> BTreeMap<String, String> {
    of.iter().map(|(a, k)| (a.to_string(), k.to_string())).collect()
  }

  #[test]
  fn a_key_given_to_an_action_is_kept_as_what_differs_from_the_table() {
    let k = Keymap::default();
    let none = BTreeMap::new();
    // a free one, the shipped one again, and none
    assert_eq!(k.after(&none, "view.follow", "G", Settles::Over), changed(&[("view.follow", "G")]));
    assert_eq!(k.after(&changed(&[("view.follow", "G")]), "view.follow", "w", Settles::Over), none);
    assert_eq!(k.after(&none, "view.follow", "", Settles::Over), changed(&[("view.follow", "")]));
    // one that another has: it gives way, or has this one's
    assert_eq!(k.holders("view.follow", "C").iter().map(|r| r.action.as_str()).collect::<Vec<_>>(), ["view.cursor"]);
    let over = k.after(&none, "view.follow", "C", Settles::Over);
    assert_eq!(over, changed(&[("view.follow", "C"), ("view.cursor", "")]));
    let swap = k.after(&none, "view.follow", "C", Settles::Swap);
    assert_eq!((k.swaps("view.follow", "C"), &swap), (true, &changed(&[("view.follow", "C"), ("view.cursor", "W")])));
    // and the way back of one of them is a question again, that of the two is none
    let now = Keymap::with(&swap).unwrap();
    assert_eq!((now.key("view.follow"), now.key("view.cursor"), now.gave_way.len()), (Some("C"), Some("W"), 0));
    assert_eq!(now.holders("view.follow", "W").len(), 1);
    assert_eq!(Keymap::back(&swap, &["view.follow".into()]), (swap.clone(), vec!["view.follow".to_string()]));
    assert_eq!(Keymap::back(&swap, &["view.follow".into(), "view.cursor".into()]), (none.clone(), vec![]));
    // what has no key has nothing to give in exchange; nor do two
    assert!(!k.swaps("run.goto", "C") && !k.swaps("run.step", "Ctrl+C") && k.holders("run.step", "Ctrl+C").len() == 2);
    // the same key in another place is no clash
    assert!(k.holders("probe.copy", "C").is_empty() && k.holders("edit.set", "C").is_empty());
  }

  #[test]
  fn some_keys_are_no_actions_to_have_and_it_is_said_why() {
    let k = Keymap::default();
    for (action, key, why) in [
      ("run.play", "Esc", "backs out of whatever is open"),
      ("run.play", "Alt+F4", "is Windows' own"),
      ("run.play", "O", "opens the keys of the overlays"),
      ("view.fit", "M", "opens the keys of keeping a view"),
      ("run.play", "M 3", "stands after M, which takes a view's digit"),
      ("run.play", "F 3", "is of Board 1 to 9, and its digits stay"),
      ("run.play", "\u{2190}", "is of Pan, and the four arrows stay"),
      ("run.play", "Hyper+X", "is no key this program reads"),
      ("run.play", "O 1\u{2013}9", "stands for more than one key"),
      ("view.pan", "X", "the four arrows stay"),
    ] {
      assert_eq!(k.refuses(action, key).as_deref(), Some(why), "{action} on {key}");
    }
    for (action, key) in [("run.play", "F5"), ("run.play", "Alt+P"), ("probe.copy", "M"), ("own.ok", "\u{2190}"), ("run.goto", "F G"), ("run.play", "Ctrl++")] {
      assert_eq!(k.refuses(action, key), None, "{action} on {key}");
    }
  }

  #[test]
  fn a_sentence_has_the_keys_as_they_are_now() {
    let k = Keymap::default().printed();
    assert_eq!(k.said("Open a pattern [file.open]"), "Open a pattern (Ctrl+O)");
    assert_eq!(k.said("Select [edit.select, then the arrows], or all [edit.all]."), "Select (S, then the arrows), or all (Ctrl+A).");
    assert_eq!(k.said("Go on [run.goto] from there"), "Go on from there", "one without a key is not named");
    assert_eq!(k.said("Press <file.save> or <run.goto>"), "Press Ctrl+S or \u{201c}Run to a generation\u{201d}");
    assert_eq!(k.said("a [b] c < d [no.action] <e>"), "a [b] c < d [no.action] <e>");
    let other = Keymap::with(&changed(&[("file.open", "F2"), ("edit.all", "")])).unwrap().printed();
    assert_eq!(other.said("Open a pattern [file.open], or all of it [edit.all]"), "Open a pattern (F2), or all of it");
  }

  /// spec: edit.draw
  #[test]
  fn a_tool_in_hand_has_keys_of_its_own_and_leaves_the_viewport_the_others() {
    let k = Keymap::default();
    let of = |key, mods, place| match k.lookup(Press::new(key, mods), place, None) {
      Outcome::Action(h) => Some(h.action.to_string()),
      _ => None,
    };
    let (shift, none) = (Mods::SHIFT, Mods::NONE);
    assert_eq!((of(Key::Left, shift, Place::Viewport), of(Key::Left, shift, Place::Hand)), (Some("view.page".into()), Some("edit.stroke".into())));
    assert_eq!((of(Key::Enter, none, Place::Viewport), of(Key::Enter, none, Place::Hand)), (None, Some("edit.set".into())));
    assert_eq!((of(Key::Left, none, Place::Hand), of(Key::Space, none, Place::Hand)), (Some("view.pan".into()), Some("run.play".into())));
    assert_eq!(k.lookup(Press::ch('m'), Place::Hand, None), Outcome::Open(Group::Keep));
    let on = |place| k.board(place, shift).into_iter().find(|b| b.0 == Key::Left).map(|b| (b.1.action.clone(), b.2));
    assert_eq!((on(Place::Viewport), on(Place::Hand)), (Some(("view.page".into(), true)), Some(("edit.stroke".into(), true))));
  }
}
