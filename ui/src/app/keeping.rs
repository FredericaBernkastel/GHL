//! What a person made their own, kept as they make it (ui/spec.html, What is kept, and where; `own.settings`): a moment after their hand has come to
//! rest, on a thread of its own, and once more as the program ends. Windows may end it with no word: what was done before the last moment
//! is on the disk then.

use std::{
  path::PathBuf,
  sync::{Arc, Mutex},
};

use super::{arrangements::alike, message::About, rest::ATTENTION, App, Message, Refusal};
use crate::{
  keep::{Keeper, Unread},
  layout::{Board, Shown},
  patterns,
  settings::{Arrangement, Settings},
  work::Job,
};

/// How long after a person last did something it is kept, in seconds: while a hand is at it nothing is written.
pub const KEPT_AFTER: f64 = 0.6;
const _: () = assert!(KEPT_AFTER < ATTENTION);

/// What keeps the settings of a run.
#[derive(Default)]
pub struct Keeping {
  /// `None`: nothing does (a test, a timing run, a screensaver that Windows started)
  keeper: Option<Arc<Mutex<Keeper>>>,
  job: Option<Job<Result<bool, Unread>>>,
  /// when what a person did last is kept
  due: Option<f64>,
  /// what was handed over last
  given: Option<Settings>,
  /// what stands in the way
  pub fault: Option<Unread>,
  /// what this machine remembers could not be read as the program started
  forgot: Option<Unread>,
  /// the lines of the settings' file that are no setting's, with the names they give
  pub strangers: Vec<(usize, String)>,
  /// the settings' file
  pub file: Option<PathBuf>,
}

impl Keeping {
  pub(super) fn of(keeper: Option<Keeper>) -> Keeping {
    let Some(k) = keeper else { return Keeping::default() };
    let (fault, forgot, strangers, file) = (k.unread.clone(), k.forgot.clone(), k.strangers.clone(), Some(k.places.settings.clone()));
    Keeping { keeper: Some(Arc::new(Mutex::new(k))), fault, forgot, strangers, file, ..Default::default() }
  }

  /// Something is being written, or is to be in a moment.
  pub fn writes(&self) -> bool {
    self.job.is_some() || self.due.is_some()
  }
}

/// What is said of a file of settings that could not be read, or written.
fn said(u: &Unread, read: bool) -> Refusal {
  Refusal::NotDone {
    tag: if read { "Not read" } else { "Not kept" },
    what: patterns::file_name(&u.file),
    why: u.to_string(),
    next: if read { "The settings are as shipped until it can be; the file stays as it is" } else { "What you change is of this run alone until it can be" }.into(),
  }
}

impl App {
  /// The settings as the next start is to find them: those in force, the overlays that are on, the universe that is open.
  pub fn to_keep(&self) -> Settings {
    if let Some(d) = &self.dialog {
      return d.to_keep(&self.settings);
    }
    let mut s = self.settings.clone();
    s.overlays_on = self.overlays.list.clone();
    s.here.last = self.last_open();
    // (a board as the program laid it out for this window is no change of a person's: the next window has one laid out for it)
    let bare = |p: &crate::layout::Panel| p.lock.is_none() && (!p.id.is_window() || p.shown == Shown::Closed);
    if self.board_laid.as_ref().is_some_and(|l| alike(l, &s.board)) && s.board.panels.iter().all(bare) {
      (s.board, s.board_as_shipped) = (Board::default(), 0);
    }
    s
  }

  /// A person did something: what it changed is kept in a moment.
  pub(super) fn keep_soon(&mut self) {
    if self.keeping.keeper.is_some() {
      self.keeping.due = Some(self.now + KEPT_AFTER);
    }
  }

  /// The window has another place or size: its rectangle in pixels, and whether it is as large as its display.
  pub fn placed_at(&mut self, window: (i32, i32, u32, u32, bool)) {
    if self.settings.here.window.replace(window) != Some(window) {
      self.keep_soon();
    }
  }

  /// What was done last kept, once a hand has rested on it: not in the middle of a drag, nor while the settings' window is open, which may be
  /// left with everything as it was.
  pub(super) fn poll_keeping(&mut self) {
    if let Some(over) = self.keeping.job.as_mut().and_then(|j| j.poll().map(Some).or_else(|| j.lost().then_some(None))) {
      self.keeping.job = None;
      let done = matches!(over, Some(Ok(_)));
      let fault = over.and_then(Result::err);
      if fault != self.keeping.fault {
        if let Some(u) = &fault {
          self.refuse(said(u, u.line.is_some()));
        }
        self.keeping.fault = fault;
        self.chrome_dirty = true;
      }
      self.dialog_kept(done);
    }
    let busy = self.keeping.job.is_some() || self.settings_window.is_some() || self.drag.is_some() || self.moving.is_some();
    if busy || self.keeping.due.is_none_or(|at| self.now < at) {
      return;
    }
    self.keeping.due = None;
    if self.keeping.given.as_ref() != Some(&self.to_keep()) {
      self.keep_now();
    }
  }

  /// All of it kept now, on a thread of its own: whether anything keeps it.
  pub(super) fn keep_now(&mut self) -> bool {
    let Some(k) = self.keeping.keeper.clone() else { return false };
    let now = self.to_keep();
    self.keeping.given = Some(now.clone());
    self.keeping.job = Some(Job::spawn(&self.visuals.wake, "keeping", move |_| k.lock().expect("lock poisoned").keep(&now)));
    true
  }

  /// The end: what is not kept yet is. (What stands in the way of that was said as it came up.)
  pub fn keep_last(&mut self) {
    if let Some(j) = self.keeping.job.take() {
      j.wait();
    }
    // (the screensaver's own window, left without OK, keeps nothing, nor what it read from a file of the version before)
    if self.dialog.as_ref().is_some_and(|d| !d.keeps()) {
      return;
    }
    if let Some(k) = &self.keeping.keeper {
      let _ = k.lock().expect("lock poisoned").keep(&self.to_keep());
    }
  }

  /// The settings' file read again, for a person who changed it by hand or put another in its place: all of it is in force.
  pub fn read_settings_again(&mut self) {
    let Some(k) = self.keeping.keeper.clone() else { return };
    let read = k.lock().expect("lock poisoned").again();
    self.chrome_dirty = true;
    match read {
      Ok((s, strangers)) => {
        let but = match strangers.len() {
          0 => String::new(),
          1 => " 1 line of it is no setting's.".into(),
          n => format!(" {n} lines of it are no setting's."),
        };
        (self.keeping.fault, self.keeping.strangers) = (None, strangers);
        self.settings_given(&s);
        self.arranged(&Arrangement { board: s.board, board_as_shipped: s.board_as_shipped, overlays: s.overlays_on, legend: s.overlays.legend });
        (self.settings.patterns, self.settings.frame_costs, self.settings.pointer_off) = (s.patterns, s.frame_costs, s.pointer_off);
        self.message = Some(Message::Note(About::Settings, format!("Read again: the settings are as the file has them.{but}")));
      }
      Err(u) => {
        self.refuse(said(&u, true));
        self.keeping.fault = Some(u);
      }
    }
  }

  /// A new file of settings begun with those in force: the old one, which cannot be read, put beside it.
  pub fn begin_settings_anew(&mut self) {
    let Some(k) = self.keeping.keeper.clone() else { return };
    let begun = k.lock().expect("lock poisoned").anew(&self.to_keep());
    self.chrome_dirty = true;
    match begun {
      Ok(aside) => {
        (self.keeping.fault, self.keeping.strangers) = (None, Vec::new());
        self.message = Some(Message::Note(About::Settings, format!("Begun anew: the old file is beside it as {}.", patterns::file_name(&aside))));
      }
      Err(u) => {
        self.refuse(said(&u, false));
        self.keeping.fault = Some(u);
      }
    }
  }

  /// What was wrong with the files as the program started, said in the message row: of what this machine remembers only where there is nothing
  /// else to say, for a new file of it is begun and a person has lost nothing they made.
  pub(super) fn say_unread(&mut self) {
    if let Some(u) = &self.keeping.fault {
      self.refuse(said(u, true));
    } else if let (None, Some(u)) = (&self.message, &self.keeping.forgot) {
      self.refuse(Refusal::NotDone {
        tag: "Not read",
        what: patterns::file_name(&u.file),
        why: u.to_string(),
        next: "The window and its universe are as at a first start, and the file is begun anew".into(),
      });
    }
  }
}
