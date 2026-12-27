//! What a start begins with (ui/spec.html, Making it one's own; `own.start`, `own.resume`): the pattern named on the command line; else the
//! universe that was open as the program ended last, at its beginning, seen as it was and at the speed it had; else the preset. A window always
//! opens: where neither can be had there is an empty universe, and the message row says what was wrong.

use std::path::Path;

use ghl::{Pattern, Universe};

use super::{universe, view, App, AppConfig, Asked, Doc, Opening, Refusal, Scale, Start, ViewState, START};
use crate::{
  patterns::{self, Opened, RuleAt, Under},
  settings::{Kept, Last, LastCells, Settings},
  work::{Job, Wake},
};

/// What the view is once a pattern is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
  /// all of it, fitted
  Whole,
  /// what it is now
  Same,
  /// what it was before, with its cursor
  As(Kept),
}

/// The universe a start has.
pub(super) struct First {
  pub u: Universe,
  pub doc: Doc,
  /// under another rule than its file's own
  pub other_rule: bool,
  pub seen: Seen,
  pub asked: Asked,
  /// its file is still being read: `u` is an empty universe meanwhile
  pub opening: Option<Opening>,
  /// what was to be opened and could not be: `u` is another
  pub refused: Option<Refusal>,
}

/// The rule of a start with none: Life.
const LIFE: &str = "B3/S23";

impl Doc {
  /// A pattern opened from its file; the box of its cells is known once its universe is made.
  pub(super) fn of(opened: &Opened, tick: Option<u64>) -> Doc {
    Doc {
      path: Some(opened.path.clone()),
      name: patterns::file_name(&opened.path),
      rule: opened.rule.clone(),
      rule_at: opened.rule_at.clone(),
      size: (0, 0),
      tick,
      soup: None,
      start: Start::File(opened.path.clone()),
    }
  }

  /// A universe no file is behind.
  fn made(name: String, (rule, rule_at): (ghl::Rule, RuleAt), start: Start) -> Doc {
    let soup = if let Start::Soup(size, seed) = start { Some((size, seed)) } else { None };
    Doc { path: None, name, rule, rule_at, size: (0, 0), tick: None, soup, start }
  }
  pub(super) fn soup(size: (u32, u32), seed: u64, rule: (ghl::Rule, RuleAt)) -> Doc {
    Doc::made(format!("soup {}×{}, seed {seed}", size.0, size.1), rule, Start::Soup(size, seed))
  }
  /// A soup of the paper's harness, by the name its logs have for it.
  pub(super) fn bench(name: String, side: usize, seed: u32, rule: (ghl::Rule, RuleAt)) -> Doc {
    Doc::made(name, rule, Start::Bench(side, seed))
  }
  pub(super) fn untitled(rule: (ghl::Rule, RuleAt)) -> Doc {
    Doc::made("untitled".into(), rule, Start::Empty)
  }
}

/// The pattern's tick: what the person set for its path, or the counter's own.
pub(super) fn tick_in(settings: &Settings, path: &Path) -> Option<u64> {
  settings.notes(&path.display().to_string()).and_then(|n| n.tick).or_else(|| (path == patterns::counter()).then_some(patterns::COUNTER_TICK))
}

/// A rule as its name or its file brings it back ([`patterns::rule_by`]).
fn rule_word(at: &RuleAt) -> String {
  match at {
    RuleAt::Named(n) => n.clone(),
    RuleAt::File(p) => p.display().to_string(),
  }
}

/// The universe `cfg` asks for.
pub(super) fn first(cfg: &AppConfig, wake: &Wake) -> First {
  let settings = &cfg.settings;
  let last = settings.here.last.as_ref();
  let again = last.filter(|_| cfg.open.is_none());
  // (a rule asked for is for whichever pattern opens)
  let rule = cfg.rule.clone().or_else(|| again.and_then(|l| l.rule.clone()));
  let cells = cfg.open.clone().map(LastCells::File).or_else(|| again.map(|l| l.cells.clone())).unwrap_or_else(|| LastCells::File(patterns::preset()));
  let mut f = First {
    u: Universe::new(ghl::Rule::named(LIFE).expect("a rule by its notation"), ghl::Config::cpu()).expect("an empty universe"),
    doc: Doc::untitled((ghl::Rule::named(LIFE).expect("a rule by its notation"), RuleAt::Named(LIFE.into()))),
    other_rule: rule.is_some(),
    seen: again.map_or(Seen::Whole, |l| Seen::As(l.view)),
    // (as in a sitting, the speed is kept from one pattern to the next)
    asked: cfg.speed.or_else(|| last.and_then(|l| Asked::typed(&l.speed, None).ok().flatten())).unwrap_or(START),
    opening: None,
    refused: None,
  };
  if cfg.dialog {
    return f; // (nobody sees it)
  }
  let got = match cells {
    LastCells::File(path) => {
      let (p, under, dirs) = (path.clone(), rule.map(Under::Named), settings.folders.rules.clone());
      let mut job = Job::spawn(wake, "opening", move |progress| patterns::open_under(&p, under.as_ref(), &dirs, progress));
      let read = match cfg.waits {
        None => job.wait(),
        Some(most) => {
          job.wait_for(most);
          match job.poll() {
            None if !job.lost() => {
              f.opening = Some(Opening { job, of: path, seen: f.seen, note: None, other_rule: f.other_rule, first: true, play: cfg.play });
              return f;
            }
            read => read,
          }
        }
      };
      let read = read.unwrap_or_else(|| Err(lost(&path)));
      read.and_then(|o| universe(&o, &cfg.engines).map(|u| (u, Doc::of(&o, tick_in(settings, &o.path)))))
    }
    cells => patterns::rule_by(rule.as_deref().unwrap_or(LIFE), None, &settings.folders.rules).and_then(|rule| {
      let (doc, pattern) = match cells {
        LastCells::Soup { size, seed } => {
          let grid = patterns::soup(size, rule.0.states(), seed);
          (Doc::soup(size, seed, rule), Pattern::Cells(grid))
        }
        LastCells::Bench { name, side, seed } => (Doc::bench(name, side, seed, rule), Pattern::Cells(crate::results::harness_soup(side, seed))),
        _ => (Doc::untitled(rule), Pattern::Cells(patterns::nothing())),
      };
      let opened = Opened { path: doc.name.clone().into(), pattern, rule: doc.rule.clone(), rule_at: doc.rule_at.clone(), at: (0, 0) };
      Ok((universe(&opened, &cfg.engines)?, doc))
    }),
  };
  match got {
    Ok(got) => (f.u, f.doc) = got,
    Err(why) => {
      (f.refused, f.seen, f.other_rule) = (Some(why), Seen::Whole, false);
      if let Ok(preset) = preset(settings, &cfg.engines) {
        (f.u, f.doc) = preset;
      }
    }
  }
  f
}

/// The preset, under its own rule.
fn preset(settings: &Settings, engines: &ghl::Config) -> Result<(Universe, Doc), Refusal> {
  let o = patterns::open(&patterns::preset(), &settings.folders.rules, &Default::default())?;
  Ok((universe(&o, engines)?, Doc::of(&o, tick_in(settings, &o.path))))
}

/// Nobody has what the file's reader read: it stopped at a fault of its own.
pub(super) fn lost(path: &Path) -> Refusal {
  Refusal::Unreadable { file: patterns::file_name(path), why: "what reads it stopped at a fault of its own".into() }
}

impl App {
  /// The universe that is open, as the next start is to bring it back (`own.resume`): the one the screensaver was started over, while that plays;
  /// `None` where its cells can be had from nowhere again.
  pub(super) fn last_open(&self) -> Option<Last> {
    // (what this start was to bring back is still being read; or it could not be had, and nobody has done anything with what stands in for it)
    let reading = self.opening.iter().chain(&self.meanwhile).any(|o| o.first);
    if reading || self.stands_in && !matches!(self.doc.start, Start::Edited(_)) && self.session.status().generation == 0 {
      return self.settings.here.last.clone();
    }
    let (doc, other_rule, view, asked, cursor) = match &self.saver {
      Some(s) => (&s.before.doc, s.before.other_rule, s.before.view, s.before.asked, s.before.cursor),
      None => (&self.doc, self.saving.other_rule, self.window_view(), self.asked, self.cursor),
    };
    let cells = match (&doc.start, &doc.path, doc.soup) {
      (_, Some(p), _) => LastCells::File(p.clone()),
      (_, _, Some((size, seed))) => LastCells::Soup { size, seed },
      (Start::Bench(side, seed), ..) => LastCells::Bench { name: doc.name.clone(), side: *side, seed: *seed },
      (Start::Empty | Start::Edited(_), ..) => LastCells::Empty,
      (Start::File(_) | Start::Soup(..) | Start::Cells(..), ..) => return None,
    };
    let rule = (other_rule || !matches!(cells, LastCells::File(_))).then(|| rule_word(&doc.rule_at));
    Some(Last { cells, rule, view: kept(view, cursor), speed: asked.written() })
  }

  /// The view a pattern is seen in once it is open, its cells in the box `b`.
  pub(super) fn see(&mut self, seen: Seen, b: Option<ghl::Rect>) {
    match seen {
      Seen::Same => {}
      Seen::Whole => {
        (self.cursor, self.selected) = (None, None);
        if self.doc.start == Start::Empty {
          self.view_of_nothing();
        } else {
          self.fit_now(b);
        }
      }
      Seen::As(k) => {
        (self.cursor, self.selected) = (k.cursor, None);
        self.set_window_view(seen_as(k));
      }
    }
    self.send_view();
  }
}

/// A view and its cursor as they are kept.
pub(super) fn kept(v: ViewState, cursor: Option<(i64, i64)>) -> Kept {
  Kept { cx: v.x.c, cy: v.y.c, fx: v.x.f, fy: v.y.f, scale: v.scale.code(), cursor }
}

/// And as it is shown again.
pub(super) fn seen_as(k: Kept) -> ViewState {
  ViewState { x: view::Pos { c: k.cx, f: k.fx }, y: view::Pos { c: k.cy, f: k.fy }, scale: Scale::from_code(k.scale) }
}
