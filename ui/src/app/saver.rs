//! Fullscreen's two further steps (ui/spec.html, Fullscreen and screensaver): the clean view,
//! which keeps only the universe, and the screensaver, which plays a list by itself and moves on
//! from a universe in which nothing happens any more. (The visuals an entry names come and go
//! beside it: [`super::show`].)

use std::collections::HashMap;

use super::{
  save::{ToMake, ToOpen},
  *,
};
use crate::{
  patterns::Under,
  settings::{Entry, EntryView},
};

/// How long a universe may repeat itself before the screensaver moves on, in seconds.
pub const SETTLE: f64 = 10.0;
/// How long the entry's name shows, and how long a key's name shows in the clean view.
pub const NAME_SHOWN: f64 = 5.0;
pub const KEY_SHOWN: f64 = 1.0;
/// How often the screensaver looks at the population and the box.
const SAMPLE: f64 = 0.25;

/// What the screensaver watches of a universe: its population and the box of its live cells.
type Seen = (u128, Option<(i64, i64, u64, u64)>);

/// What was on screen before the screensaver, to come back to.
#[derive(Clone, Debug)]
pub struct Before {
  pub doc: Doc,
  /// under another rule than its file's own
  pub(super) other_rule: bool,
  pub view: ViewState,
  pub asked: Asked,
  pub playing: bool,
  pub fullscreen: bool,
  pub clean: bool,
  /// the test card was on
  pub card: bool,
  /// the cell cursor, and the cells selected: what the visuals beside the universe would follow
  pub cursor: Option<(i64, i64)>,
  pub selected: Option<ghl::Rect>,
}

/// Who started the screensaver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
  /// a person, from the window: what was open before is open again after it
  Hand,
  /// Windows (`/s`): the first input ends it ([`Ends`]), and the program with it
  Windows,
  /// Windows' settings, for the little window they show it in (`/p`): a picture there, which hears nothing
  Preview,
}

/// What the windows of a screensaver that Windows started hear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
  /// a key went down or came up; one that is held is told `again` and again, and one that was held before the window was there is `made_up`
  Key { down: bool, again: bool, made_up: bool },
  Button { down: bool },
  Wheel,
  Touch,
  /// where the pointer is, in pixels of all the displays together
  Pointer(f64, f64),
  /// who has the keyboard, once the window has had it given or taken
  Keyboard(Whose),
}

/// Whose window has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
  /// one of this program's: the screensaver's, or one that Windows puts beside it for its own use
  Ours,
  /// another program's
  Anothers,
  /// none has it: it is on its way from one to the next, or the desktop with the screensaver on it is not the one the keys go to
  Nobodys,
}

/// What ends a screensaver that Windows started: a key or a button pressed, the wheel, a finger, the pointer moved more than a few pixels, or
/// another program's window that took the keyboard. Not a key or a button let go of: with that one it was started, from the settings of Windows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ends {
  /// where the pointer was first
  from: Option<(f64, f64)>,
  /// it has had the keyboard
  had: bool,
}

impl Ends {
  /// How many pixels a pointer goes without a hand on it: a table that shakes moves a mouse by one or two.
  pub const STILL: f64 = 6.0;

  /// Whether that ends it.
  pub fn at(&mut self, heard: Heard) -> bool {
    match heard {
      Heard::Key { down, again, made_up } => down && !again && !made_up,
      Heard::Button { down } => down,
      Heard::Wheel | Heard::Touch => true,
      Heard::Pointer(x, y) => {
        let (x0, y0) = *self.from.get_or_insert((x, y));
        (x - x0).hypot(y - y0) > Self::STILL
      }
      Heard::Keyboard(of) => {
        self.had |= of == Whose::Ours;
        self.had && of == Whose::Anothers
      }
    }
  }
}

/// The screensaver, playing.
#[derive(Clone, Debug)]
pub struct Saver {
  pub entries: Vec<Entry>,
  /// the entries' order, and the one playing
  pub order: Vec<usize>,
  pub at: usize,
  pub started: f64,
  /// the entry's view and speed are set: its pattern is open
  pub applied: bool,
  /// the population and the box seen, each with when it was first seen; and when the last new one was
  seen: HashMap<Seen, f64>,
  pub last_new: f64,
  last_sample: f64,
  pub before: Before,
  pub by: By,
  /// why the last entry was left: its minutes, or that it settled
  pub left: Vec<(usize, &'static str)>,
  /// every entry played, in turn: what opened, and for how long
  pub played: Vec<Played>,
  /// the picture of this play is taken (`App::saver_shots`)
  shot: bool,
  /// the visuals of the entry that plays (`vis.show`)
  pub show: show::Show,
}

/// An entry as it played.
#[derive(Clone, Debug)]
pub struct Played {
  pub entry: usize,
  /// the name of what opened, and whether it was the entry's pattern
  pub name: String,
  pub opened: bool,
  pub from: f64,
  /// when and why it was left; `None` while it plays
  pub left: Option<(f64, &'static str)>,
  /// the generation it began at, the one it was left at, and the engine that held it then
  pub generations: (u64, u64),
  pub holder: String,
  /// the visuals that came beside it, in turn
  pub shown: Vec<crate::vis::VisId>,
}

impl Saver {
  pub fn entry(&self) -> &Entry {
    &self.entries[self.order[self.at]]
  }
}

/// An entry's name, as the screensaver shows it for five seconds.
pub fn entry_name(e: &Entry) -> String {
  match Plays::of(&e.pattern) {
    Plays::Counter => patterns::file_name(&patterns::counter()),
    Plays::Soup(_) => e.pattern.trim().to_string(),
    Plays::File(p) => patterns::file_name(std::path::Path::new(p)),
  }
}

/// Why an entry's speed is none, where it is none. (Which pattern its ticks are of is known once that is open.)
pub(super) fn speed_wrong(text: &str) -> Option<String> {
  Asked::typed(text, Some(1)).err()
}

/// What an entry's pattern is, by its words.
enum Plays<'a> {
  /// none named: the counter
  Counter,
  /// a soup of these words
  Soup(&'a str),
  File(&'a str),
}

impl Plays<'_> {
  fn of(text: &str) -> Plays<'_> {
    let p = text.trim();
    match p.split_at_checked(4) {
      _ if p.is_empty() => Plays::Counter,
      // (and not a file in a folder of soups)
      Some((s, of)) if s.eq_ignore_ascii_case("soup") && !of.starts_with(|c: char| c.is_alphabetic() || matches!(c, '/' | '\\' | '.' | '-' | '_')) => Plays::Soup(of.trim()),
      _ => Plays::File(p),
    }
  }
}

/// Which of the files the playlist names there are, each looked for once while the page of the playlist is shown, on a thread of its own: a folder may
/// be on another machine, and that one away.
#[derive(Default)]
pub(super) struct Files {
  there: HashMap<String, bool>,
  looking: Option<Job<Vec<(String, bool)>>>,
}

impl App {
  /// Why an entry's pattern cannot be played: a soup that is none, a file that was looked for and is not there.
  pub(super) fn pattern_wrong(&self, text: &str) -> Option<String> {
    match Plays::of(text) {
      Plays::Counter => None,
      Plays::Soup(of) => values::soup(of).err(),
      Plays::File(p) => (self.playlist_files.there.get(p) == Some(&false)).then(|| "no such file in the library's folders".to_string()),
    }
  }

  /// The files the playlist names that were not looked for yet, that being typed among them.
  fn playlist_unread(&self) -> Vec<String> {
    let Some(w) = self.settings_window.as_ref().filter(|w| w.at.section() == Some(pages::Section::Screen)) else { return Vec::new() };
    let typed = w.typing.as_ref().filter(|_| pages::names_a_pattern(w.focused)).map(|t| t.text().to_string());
    let entries = self.settings.screen.entries().into_iter().map(|e| e.pattern).chain(typed);
    entries.filter_map(|t| if let Plays::File(p) = Plays::of(&t) { Some(p.to_string()) } else { None }).filter(|p| !self.playlist_files.there.contains_key(p)).collect()
  }

  /// Each tick: they are looked for, and those looked for are known.
  pub(super) fn poll_playlist(&mut self) {
    if let Some(found) = self.playlist_files.looking.as_mut().and_then(Job::poll) {
      self.playlist_files.looking = None;
      self.playlist_files.there.extend(found);
      self.chrome_dirty = true;
    }
    if self.settings_window.is_none() {
      // (looked for anew when the window is opened again)
      self.playlist_files.there.clear();
    } else if self.playlist_files.looking.is_none() {
      let new = self.playlist_unread();
      if !new.is_empty() {
        self.playlist_files.looking = Some(Job::spawn(&self.visuals.wake, "the playlist's files", move |_| new.into_iter().map(|p| (patterns::in_library(&p), p)).map(|(is, p)| (p, is)).collect()));
      }
    }
  }

  /// Whether every file the playlist's page names was looked for (for the tests, which wait for it).
  pub fn playlist_ready(&self) -> bool {
    self.playlist_files.looking.is_none() && self.playlist_unread().is_empty()
  }

  /// The program was given to Windows as its screensaver, or why it was not. (Windows' own settings of them are in front then.)
  pub(super) fn installed(&mut self, done: Result<(), String>) {
    self.installs = false;
    self.chrome_dirty = true;
    match done {
      Ok(()) => self.message = Some(Message::Note(About::Settings, "GHL is Windows' screensaver. How soon it starts is set in Windows' settings, which are open.".into())),
      Err(why) => self.refuse(Refusal::NotDone {
        tag: "Not installed",
        what: "GHL.scr".into(),
        why,
        next: "Where Windows shows it, close that, and install it again".into(),
      }),
    }
  }

  /// The clean view on or off: nothing but the universe, and no pointer.
  pub fn set_clean(&mut self, on: bool) {
    if self.clean == on {
      return;
    }
    self.clean = on;
    self.key_shown = None;
    self.aim = None;
    self.library.typing = false;
    self.requests.push(Request::Pointer(!on));
    self.relayout();
  }

  /// The playlist (F9), fullscreen and clean, from its first entry (shuffled where it is set so).
  pub fn start_saver(&mut self, by: By) {
    self.stop_measuring();
    let entries = self.settings.screen.entries();
    let mut order: Vec<usize> = (0..entries.len()).collect();
    if self.settings.screen.shuffle {
      // Fisher and Yates, on the app's own seed
      for i in (1..order.len()).rev() {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let j = (self.seed >> 33) as usize % (i + 1);
        order.swap(i, j);
      }
    }
    // what was asked or said over the window goes; the panels, the settings among them, are away for as long as it plays, and then as they were
    (self.palette, self.hints, self.group, self.message) = (None, None, None, None);
    (self.linking, self.help) = (false, false);
    self.probe.race_asked = None;
    self.meanwhile = self.opening.take_if(|o| o.first);
    let before = Before {
      doc: self.doc.clone(),
      other_rule: self.saving.other_rule,
      view: self.window_view(),
      asked: self.asked,
      playing: self.playing,
      fullscreen: self.fullscreen,
      clean: self.clean,
      card: std::mem::take(&mut self.card),
      cursor: self.cursor.take(),
      selected: self.selected.take(),
    };
    if by == By::Preview {
      // (it covers nothing, and the pointer over it is that of the settings)
      self.clean = true;
      self.relayout();
    } else {
      if !self.fullscreen {
        self.fullscreen = true;
        self.requests.push(Request::Fullscreen(true));
      }
      self.set_clean(true);
    }
    self.saver = Some(Saver {
      entries,
      order,
      at: 0,
      started: self.now,
      applied: false,
      seen: HashMap::new(),
      last_new: self.now,
      last_sample: 0.0,
      before,
      by,
      left: Vec::new(),
      played: Vec::new(),
      shot: false,
      show: Default::default(),
    });
    self.open_entry();
  }

  /// Leave the screensaver: what was open before, as it was.
  pub fn stop_saver(&mut self) {
    self.show_over();
    let Some(s) = self.saver.take() else { return };
    if s.by != By::Hand {
      self.quit = true;
      self.requests.push(Request::Quit);
      return;
    }
    let b = s.before;
    self.back_to(&b);
    // (visuals held still in it were its own)
    self.visuals.still = None;
    self.set_window_view(b.view);
    self.asked = b.asked;
    self.session.set_speed(self.asked.speed());
    if b.playing {
      self.session.play();
    } else {
      self.session.pause();
    }
    self.playing = b.playing;
    self.follow = None;
    self.window_back(&b);
    if let Some(o) = self.meanwhile.take() {
      self.message = Some(Message::Work { what: format!("Reading {}", patterns::file_name(&o.of)), done: 0, total: 0 });
      self.opening = Some(o);
    }
    self.send_view();
  }

  /// What was open before the screensaver, from where its run began. (Edits that no file has went with it: they were asked about as it started.)
  fn back_to(&mut self, b: &Before) {
    let d = &b.doc;
    let start = match (&d.start, &d.path, d.soup) {
      (Start::File(_) | Start::Edited(_), Some(p), _) => Start::File(p.clone()),
      (Start::Edited(_), None, Some((size, seed))) => Start::Soup(size, seed),
      (Start::Edited(_), None, None) => Start::Empty,
      (s, ..) => s.clone(),
    };
    match start {
      // (the screensaver played the same, and is somewhere in its run)
      Start::File(p) if self.doc.path.as_ref() == Some(&p) && self.doc.rule_at == d.rule_at => self.session.rewind(),
      // (its view is the one from before, not fitted anew once it is read)
      Start::File(path) => {
        let under = b.other_rule.then(|| Under::This(d.rule.clone(), d.rule_at.clone()));
        self.read_file(ToOpen { path, under, keep_view: true, note: None });
      }
      start => match start.pattern(d.rule.states(), &self.settings.folders.rules, &Default::default()) {
        Ok(pattern) => {
          let at = if let Start::Cells(_, at) = start { at } else { (0, 0) };
          self.make(ToMake { doc: Doc { start, ..d.clone() }, pattern, at, note: None });
          self.saving.other_rule = b.other_rule;
        }
        Err(why) => self.refuse(Refusal::Unavailable { asked: format!("{} not opened again", d.name), why, next: "Open it from the drawer [frame.left]".into() }),
      },
    }
  }

  /// The window as it was before the screensaver.
  fn window_back(&mut self, b: &Before) {
    (self.cursor, self.selected, self.card) = (b.cursor, b.selected, b.card);
    self.set_clean(b.clean);
    // (laid out anew where the clean view goes on as well: the screensaver's visuals are gone)
    self.relayout();
    if self.fullscreen != b.fullscreen {
      self.fullscreen = b.fullscreen;
      self.requests.push(Request::Fullscreen(b.fullscreen));
    }
    self.chrome_dirty = true;
  }

  /// The engines stopped, and with them the screensaver: one that Windows started ends the program,
  /// a person's leaves the window as it was before it.
  pub(super) fn saver_lost(&mut self) {
    self.show_over();
    let Some(s) = self.saver.take() else { return };
    if s.by != By::Hand {
      self.quit = true;
      self.requests.push(Request::Quit);
      return;
    }
    self.window_back(&s.before);
  }

  /// Open the playing entry's pattern; its view and speed follow once it is open.
  fn open_entry(&mut self) {
    self.show_over();
    let Some(s) = &mut self.saver else { return };
    s.applied = false;
    s.shot = false;
    s.started = self.now;
    s.seen.clear();
    s.last_new = self.now;
    s.last_sample = 0.0;
    let e = s.entry().clone();
    match Plays::of(&e.pattern) {
      Plays::Counter => self.open_path(patterns::counter()),
      Plays::Soup(of) => match values::soup(of) {
        Ok((size, rule, seed)) => {
          self.make_soup(size, rule.as_deref(), seed);
        }
        Err(_) => self.open_path(patterns::counter()),
      },
      Plays::File(p) => self.open_path(patterns::library_path(p)),
    }
    self.chrome_dirty = true;
  }

  /// Whether what is open is the entry's pattern: a file that could not be read leaves the
  /// universe before it on screen.
  fn entry_opened(&self, e: &Entry) -> bool {
    let opened = |p: PathBuf| self.doc.soup.is_none() && self.doc.path.as_deref() == Some(p.as_path());
    match Plays::of(&e.pattern) {
      Plays::Counter => opened(patterns::counter()),
      Plays::Soup(_) => self.doc.soup.is_some(),
      Plays::File(p) => opened(patterns::library_path(p)),
    }
  }

  /// The entry's speed: as it says, else the pattern's tick sixteen times a second, else 64
  /// generations a second.
  fn entry_speed(&self, e: &Entry) -> Asked {
    match (Asked::typed(&e.speed, self.doc.tick), self.doc.tick) {
      (Ok(Some(asked)), _) => asked,
      (_, Some(tick)) => Asked::per_second(tick as f64 * 16.0),
      _ => START,
    }
  }

  /// Every frame while the screensaver plays, `dt` seconds after the last: the entry's view and speed
  /// once it is open, its minutes, whether its universe has settled, and its visuals' turns.
  pub(super) fn saver_tick(&mut self, dt: f64) {
    let Some(s) = &self.saver else { return };
    if !s.applied {
      if self.opening.is_some() {
        return;
      }
      let e = s.entry().clone();
      self.asked = self.entry_speed(&e);
      self.session.set_speed(self.asked.speed());
      let b = match self.session.try_read(|u| u.bounding_box()) {
        Ok(b) => b,
        Err(e) => {
          self.session_stopped(&e.0);
          return;
        }
      };
      self.bbox = Some((b, self.now));
      // (that no view is kept is said to nobody; that a pattern did not open is, once a person is
      // back)
      let said = self.message.take();
      let kept = matches!(e.view, EntryView::Kept(d) if self.recall_view(d));
      self.message = said;
      // (no cursor: neither the one a kept view brings back, nor one placed while the entry before
      // played)
      self.cursor = None;
      // (no room beside it in a little window)
      let names = if self.saver.as_ref().is_some_and(|s| s.by == By::Preview) { Vec::new() } else { self.visuals_named(&e.visuals).of };
      self.show_begun(names, b.filter(|_| !kept));
      if !kept {
        self.fit_now(b);
      }
      if e.view == EntryView::Following {
        self.follow = Some(Follow::default());
        self.ask_overlays();
      }
      self.session.play();
      self.playing = true;
      let (opened, name, now) = (self.entry_opened(&e), self.doc.name.clone(), self.now);
      if let Some(s) = &mut self.saver {
        s.applied = true;
        s.started = now;
        s.last_new = now;
        let g = self.session.status().generation;
        s.played.push(Played { entry: s.order[s.at], name, opened, from: now, left: None, generations: (g, g), holder: String::new(), shown: Vec::new() });
      }
      self.chrome_dirty = true;
      return;
    }
    let now = self.now;
    let ends = s.started + s.entry().minutes.clamp(1, 240) as f64 * 60.0;
    let over = now >= ends;
    // the population and the box, a few times a second: a value not seen before is news
    let sample = now - s.last_sample >= SAMPLE;
    let pop = self.session.status().population;
    let bbox = self.bbox.and_then(|(b, _)| b).map(|b| (b.x, b.y, b.w, b.h));
    let Some(s) = &mut self.saver else { return };
    if sample {
      s.last_sample = now;
      if let std::collections::hash_map::Entry::Vacant(e) = s.seen.entry((pop, bbox)) {
        e.insert(now);
        s.last_new = now;
      }
      // a growing universe never repeats; its map is kept small
      if s.seen.len() > 4096 {
        s.seen.clear();
      }
    }
    let settled = now - s.last_new >= SETTLE;
    if sample || over || settled {
      let st = self.session.status();
      if let Some(p) = s.played.last_mut() {
        p.generations.1 = st.generation;
        p.holder = st.holder.name().to_string();
      }
    }
    // a picture of the entry once its name is gone, for a timing run to keep
    let shoot = !s.shot && now - s.started >= NAME_SHOWN + 10.0 && self.saver_shots.is_some();
    if shoot {
      s.shot = true;
      let name: String = entry_name(s.entry()).chars().map(|c| if c.is_alphanumeric() || c == '.' || c == ' ' { c } else { '_' }).collect();
      let file = format!("{:02} {name}.png", s.played.len());
      if let Some(dir) = &self.saver_shots {
        self.requests.push(Request::Shot(dir.join(file)));
      }
    }
    let Some(s) = &mut self.saver else { return };
    if over || settled {
      let i = s.order[s.at];
      let why = if over { "its minutes" } else { "settled" };
      s.left.push((i, why));
      if let Some(p) = s.played.last_mut() {
        p.left = Some((now, why));
      }
      s.at = (s.at + 1) % s.order.len();
      self.follow = None;
      self.open_entry();
    } else {
      self.show_tick(dt, ends);
    }
  }

  /// The entry's name, while it shows: its text and how strong (it fades over its last second).
  pub fn saver_name(&self) -> Option<(String, f32)> {
    let s = self.saver.as_ref()?;
    let t = self.now - s.started;
    if !s.applied || t >= NAME_SHOWN || s.by == By::Preview {
      return None;
    }
    Some((entry_name(s.entry()), ((NAME_SHOWN - t) as f32).clamp(0.0, 1.0)))
  }
}

#[cfg(test)]
mod tests {
  use super::Plays;

  #[test]
  fn an_entrys_words_are_the_counter_a_soup_or_a_file() {
    let of = |t: &str| match Plays::of(t) {
      Plays::Counter => "the counter".to_string(),
      Plays::Soup(s) => format!("a soup of {s:?}"),
      Plays::File(f) => format!("the file {f}"),
    };
    for (text, plays) in [
      ("", "the counter"),
      ("  ", "the counter"),
      ("soup", "a soup of \"\""),
      (" Soup 512 B3/S23 7 ", "a soup of \"512 B3/S23 7\""),
      ("soup 5x", "a soup of \"5x\""),
      ("soups/glider.rle", "the file soups/glider.rle"),
      ("soup.rle", "the file soup.rle"),
      ("ミク.rle", "the file ミク.rle"),
      ("a", "the file a"),
    ] {
      assert_eq!(of(text), plays, "{text:?}");
    }
  }
}
