//! The screensaver's settings by themselves (ui/spec.html, Fullscreen and screensaver; `full.scr`): what the program is where Windows asks for
//! them (`/c`), a window with the playlist and nothing else. It works the settings window's page of an entry ([`super::settings_window`]): a
//! table of the entries stands in the tree's place, and with the fields of the one in hand go the list's own buttons. OK keeps the playlist, and
//! of the settings that alone; Cancel keeps nothing; either ends the program.

use std::sync::Arc;

use super::{
  pages::{self, Section, Setting},
  settings_tree::Spot,
  settings_window::{Part, RowScene, SettingCmd, SettingsScene, SettingsWindow},
  App, Focus, Request,
};
use crate::{
  keys::{Key, Mods, Press},
  patterns,
  settings::{Entry, Settings},
};

/// The program as that window.
#[derive(Clone, Debug)]
pub struct Dialog {
  /// the settings as the program began with them
  begun: Settings,
  /// the keys are on OK (`true`) or on Cancel, and neither in the table nor among the fields
  foot: Option<bool>,
  /// OK was pressed: the playlist is being kept, and once it is the program ends
  keeps: bool,
}

impl Dialog {
  /// The settings as they are to be kept: as they were but, after OK, for the playlist as it is now.
  pub(super) fn to_keep(&self, now: &Settings) -> Settings {
    let of = if self.keeps { now } else { &self.begun };
    Settings { screen: of.screen.clone(), ..self.begun.clone() }
  }

  /// Whether anything is: after OK alone.
  pub(super) fn keeps(&self) -> bool {
    self.keeps
  }
}

/// An entry in the table.
#[derive(Clone, Debug, PartialEq)]
pub struct EntryLine {
  pub spot: Spot,
  pub pattern: String,
  pub speed: String,
  pub minutes: u32,
  /// its pattern cannot be had; its speed is none
  pub wrong: (bool, bool),
}

/// It as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogScene {
  /// the settings window's: which setting has the focus, what is typed into it, its list where that is open
  pub settings: Arc<SettingsScene>,
  pub entries: Vec<EntryLine>,
  /// the entry in hand
  pub at: usize,
  /// the keys are in the table; or on OK, or on Cancel
  pub table: bool,
  pub foot: Option<bool>,
  /// the fields of the entry in hand; one more entry; the one in hand taken out; the order of chance: each by its place on the settings' page
  pub fields: Vec<(usize, RowScene)>,
  pub more: (usize, Setting),
  pub out: (usize, Setting),
  pub shuffle: (usize, Setting),
  /// why the playlist cannot be kept
  pub fault: Option<String>,
}

/// What the fields are called in it, and what they take.
const FIELDS: [(&str, &str); 5] = [
  ("Pattern", "A file of the library, or a soup"),
  ("Speed", "Generations a second, a power of two a frame, or max"),
  ("View", ""),
  ("Visuals", "Beside it, taking turns"),
  ("Plays for", ""),
];

/// The `k`th entry's place among the settings.
fn spot(k: usize) -> Spot {
  Spot::Group(Section::Screen, pages::numbered("Entry", k + 1))
}

impl App {
  /// The program begun as that window: the first entry in hand, the keys in the table. Behind it is an empty universe, which nobody sees.
  pub(super) fn dialog_begun(&mut self, begun: Settings) {
    self.clean = true;
    self.settings_window = Some(SettingsWindow::new(Section::Screen, self.settings.clone(), Focus::Universe));
    self.dialog = Some(Box::new(Dialog { begun, foot: None, keeps: false }));
    self.settings_keys_to(Part::Tree);
    self.entry_in_hand(0, None);
  }

  /// Which entry is in hand.
  fn entry_now(&self) -> usize {
    let last = self.settings.screen.entries().len() - 1;
    match self.settings_window.as_ref().map(|w| w.at) {
      Some(Spot::Group(_, name)) => name.rsplit(' ').next().and_then(|n| n.parse::<usize>().ok()).map_or(0, |n| n.saturating_sub(1)).min(last),
      _ => 0,
    }
  }

  /// The `k`th entry in hand, or the last there is; the keys on its `field`, or on the setting of the whole list they are on.
  fn entry_in_hand(&mut self, k: usize, field: Option<usize>) {
    let k = k.min(self.settings.screen.entries().len() - 1);
    let on = self.settings_window.as_ref().map_or(0, |w| w.focused);
    self.settings_go(spot(k), false);
    match field {
      Some(f) => self.settings_focus_on(pages::entry_at(k) + f),
      None if self.settings_rows().contains(&on) => self.settings_focus_on(on),
      None => {}
    }
  }

  /// So many entries on, as far as there are any; the keys on the same field of it.
  fn entry_by(&mut self, by: isize) {
    let k = self.entry_now();
    let on = self.settings_window.as_ref().map_or(0, |w| w.focused);
    let field = pages::of_entry(on).filter(|(of, _)| *of == k).map(|(_, f)| f);
    self.entry_in_hand(k.saturating_add_signed(by), field);
  }

  /// What the keys go through among its fields: those of the entry in hand, one more, the one in hand taken out, the order of chance.
  pub(super) fn dialog_rows(&self) -> Option<Vec<usize>> {
    self.dialog.as_ref()?;
    let (first, more) = (pages::entry_at(self.entry_now()), pages::entry_at(self.settings.screen.entries().len()));
    Some((first..first + pages::OUT).chain([more, first + pages::OUT, pages::SHUFFLE]).collect())
  }

  /// One of its buttons pressed, by its place among the settings: one more entry, whose pattern is to be named; or an entry taken out, and that
  /// which has its place now in hand.
  pub(super) fn dialog_press(&mut self, i: usize) {
    let sc = &mut self.settings.screen;
    if sc.playlist.is_empty() {
      sc.playlist = sc.entries();
    }
    let n = sc.playlist.len();
    match pages::of_entry(i) {
      Some((k, pages::OUT)) if n > 1 && k < n => {
        sc.playlist.remove(k);
        self.entry_in_hand(k, Some(pages::OUT));
      }
      Some((k, 0)) if k == n => {
        sc.playlist.push(Entry::default());
        self.entry_in_hand(n, Some(0));
      }
      _ => {}
    }
    self.chrome_dirty = true;
  }

  /// A key in it. Tab goes round: the table, the fields, OK, Cancel. In the table the arrows go from entry to entry, Enter into the fields of the
  /// one in hand, Delete takes it out; PageUp and PageDown go from entry to entry from the fields as well. In a field it is the settings
  /// window's; and Esc, with nothing typed and no list open, is Cancel.
  pub(super) fn dialog_key(&mut self, p: Press) {
    let (Some(w), Some(d)) = (&self.settings_window, &self.dialog) else { return };
    let (table, foot) = (w.part == Part::Tree, d.foot);
    let (within, plain) = (w.typing.is_some() || w.list.is_some(), p.mods == Mods::NONE);
    self.chrome_dirty = true;
    match p.key {
      Key::Escape if plain => {
        // (held, it leaves the field and not the window with it)
        if !p.repeat && !self.settings_escape() {
          self.setting(SettingCmd::Close(false));
        }
      }
      Key::Tab if !p.mods.ctrl && !p.mods.alt => self.dialog_tab(!p.mods.shift),
      Key::PageUp | Key::PageDown if plain && !within => self.entry_by(if p.key == Key::PageUp { -1 } else { 1 }),
      _ if foot.is_some() && !p.mods.ctrl => self.dialog_foot_key(p),
      _ if table && plain && !within => self.dialog_table_key(p),
      _ => drop(self.settings_key(p)),
    }
  }

  fn dialog_foot_key(&mut self, p: Press) {
    let Some(d) = &mut self.dialog else { return };
    let ok = d.foot == Some(true);
    match (p.key, p.mods) {
      (Key::Enter | Key::Space, Mods::NONE) if !p.repeat => self.setting(SettingCmd::Close(ok)),
      (Key::Left | Key::Right, Mods::NONE) => d.foot = Some(p.key == Key::Left),
      _ => {}
    }
  }

  fn dialog_table_key(&mut self, p: Press) {
    let k = self.entry_now();
    match p.key {
      Key::Up => self.entry_by(-1),
      Key::Down => self.entry_by(1),
      Key::Home => self.entry_in_hand(0, None),
      Key::End => self.entry_in_hand(usize::MAX, None),
      Key::Enter | Key::Right => {
        self.settings_keys_to(Part::Page);
        self.settings_focus_on(pages::entry_at(k));
      }
      Key::Delete if !p.repeat => self.dialog_press(pages::entry_at(k) + pages::OUT),
      _ => {}
    }
  }

  /// The keys to the next part of it, or the one before: what is typed is taken.
  fn dialog_tab(&mut self, on: bool) {
    self.settings_typed(true);
    let table = self.settings_window.as_ref().is_some_and(|w| w.part == Part::Tree);
    let Some(d) = &mut self.dialog else { return };
    let now = match d.foot {
      Some(ok) => 3 - usize::from(ok),
      None => usize::from(!table),
    };
    let to = (now + if on { 1 } else { 3 }) % 4;
    d.foot = (to >= 2).then_some(to == 2);
    match to {
      0 => self.settings_keys_to(Part::Tree),
      1 => {
        self.settings_keys_to(Part::Page);
        // (into the fields at their first; from OK back, at the last)
        let rows = self.settings_rows();
        self.settings_focus_on(if on { rows.first() } else { rows.last() }.copied().unwrap_or(0));
      }
      _ => {}
    }
  }

  /// A press in it with the pointer: the keys go where that is.
  pub(super) fn dialog_touched(&mut self) {
    if let Some(d) = &mut self.dialog {
      d.foot = None;
    }
  }

  /// Whether the keys are on OK or on Cancel.
  pub(super) fn dialog_foot(&self) -> bool {
    self.dialog.as_ref().is_some_and(|d| d.foot.is_some())
  }

  /// It is left: with OK (`keep`) once the playlist is kept, else at once.
  pub(super) fn dialog_left(&mut self, keep: bool) {
    match &mut self.dialog {
      Some(d) if !d.keeps => d.keeps = keep,
      _ => return,
    }
    if !(keep && self.keep_now()) {
      self.dialog_over();
    }
  }

  /// The playlist was kept, or could not be: it stays open then, and says at its foot why.
  pub(super) fn dialog_kept(&mut self, done: bool) {
    match &mut self.dialog {
      Some(d) if d.keeps && !done => d.keeps = false,
      Some(d) if d.keeps => self.dialog_over(),
      _ => {}
    }
  }

  fn dialog_over(&mut self) {
    self.quit = true;
    self.requests.push(Request::Quit);
  }

  /// It as it is drawn, with the settings window's scene, whose page is that of the entry in hand.
  pub(super) fn dialog_scene(&self, settings: Option<&Arc<SettingsScene>>) -> Option<Arc<DialogScene>> {
    let (d, settings) = (self.dialog.as_ref()?, settings?);
    let at = self.entry_now();
    let of = self.settings.screen.entries();
    let line = |(k, e): (usize, &Entry)| {
      let (pattern, speed) = (e.pattern.trim(), e.speed.trim());
      EntryLine {
        spot: spot(k),
        pattern: if pattern.is_empty() { "the 8-bit counter" } else { pattern }.into(),
        // (that a pattern has a tick is known of the counter alone, before it is read)
        speed: match (speed, pattern) {
          ("", "") => "its tick, 16 a second",
          ("", _) => "its tick, or 64",
          (s, _) => s,
        }
        .into(),
        minutes: e.minutes,
        wrong: (self.pattern_wrong(&e.pattern).is_some(), super::saver::speed_wrong(&e.speed).is_some()),
      }
    };
    let rows = settings.page.groups.iter().flat_map(|g| &g.rows);
    let fields = rows.zip(FIELDS).map(|((i, row), (name, about))| {
      // (there is no way back in it but Cancel)
      let setting = Setting { short: Some(name), about: about.into(), shipped: None, was: None, ..row.setting.clone() };
      (*i, RowScene { setting, ..row.clone() })
    });
    let page = self.page(Section::Screen);
    let one = |i: usize| page.get(i).map(|s| (i, s.clone()));
    Some(Arc::new(DialogScene {
      settings: settings.clone(),
      entries: of.iter().enumerate().map(line).collect(),
      at,
      table: settings.part == Some(Part::Tree),
      foot: d.foot,
      fields: fields.collect(),
      more: one(pages::entry_at(of.len()))?,
      out: one(pages::entry_at(at) + pages::OUT)?,
      shuffle: one(pages::SHUFFLE)?,
      fault: self.keeping.fault.as_ref().map(|u| format!("Not kept: {}: {u}", patterns::file_name(&u.file))),
    }))
  }
}
