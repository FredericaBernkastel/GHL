//! Holding the visuals still (ui/spec.html, vis.freeze; F H). The universe runs on, and so does
//! what is fetched of it and what the visuals keep of the run; what they are drawn from is what
//! they had when they were held. So a history has no gap, and let go they show the generation the
//! universe has come to in the next frame.

use std::{collections::HashMap, sync::Arc};

use super::{
  values::group,
  vis_eng::CellsData,
  vis_lanes::LanesData,
  visuals::{Fetch, Got},
  App, Message, Refusal,
};
use crate::vis::{ViewData, VisId, WordData};

/// What a visual is drawn from: the data of its fetch, and of its second part (`Fetch::also`).
pub type Shown = (Option<Got>, Option<Got>);

/// The visuals held still.
#[derive(Default)]
pub struct Still {
  /// what had come with each fetch at that moment, or what came first since: a visual opened later
  /// is of the same moment as the others where its data are
  got: HashMap<Fetch, Got>,
  /// what each visual open since then shows
  shown: HashMap<VisId, Shown>,
}

/// Data as they are held: Lanes', which play a dispatch, at the generation they had come to.
fn at_rest(g: &Got, now: f64, speed: i32) -> Got {
  let mut g = g.clone();
  if let Some(d) = g.data.downcast_ref::<LanesData>() {
    if d.why.is_none() {
      let gi = d.shown(now - g.at, speed);
      // (played to its end, whenever that is asked: what changed in it has long stopped glowing)
      (g.generation, g.at) = (d.generation + gi as u64, f64::MIN / 4.0);
      g.data = Arc::new(d.played_to(gi));
    }
  }
  g
}

impl App {
  /// What a visual is drawn from: its newest data, or where the visuals are held still, those it
  /// had.
  /// (One drawn as the paper printed it shows nothing of this universe: [`App::print_of`].)
  pub fn shown_of(&self, v: VisId) -> (Option<&Got>, Option<&Got>) {
    if self.printed(v) {
      return (None, None);
    }
    if let Some(s) = &self.visuals.still {
      return s.shown.get(&v).map_or((None, None), |(got, also)| (got.as_ref(), also.as_ref()));
    }
    let of = |f: Option<Fetch>| f.and_then(|f| self.visuals.got.get(&f));
    (of(self.fetch_of(v)), of(Fetch::also(v)))
  }

  /// F H: every visual held still on what it shows, or all of them let go on with the run.
  pub(super) fn hold_visuals(&mut self) -> bool {
    self.chrome_dirty = true;
    if self.visuals.still.take().is_some() {
      self.message = Some(Message::Note(super::About::Visuals, "The visuals go on with the run.".into()));
      return true;
    }
    if self.open_visuals().is_empty() {
      self.refuse(Refusal::Unavailable {
        asked: "Not held still".into(),
        why: "no visual is open".into(),
        next: "Open one [vis.find], or a board of them [vis.board]; what is drawn over the cells goes on with the cells".into(),
      });
      return false;
    }
    let speed = self.lanes_speed();
    let got = self.visuals.got.iter().map(|(f, g)| (*f, at_rest(g, self.now, speed))).collect();
    self.visuals.still = Some(Still { got, shown: HashMap::new() });
    self.still_filled();
    self.message = Some(Message::Note(super::About::Still, "The visuals are held still; the universe goes on. The same command lets them go on too [vis.hold].".into()));
    true
  }

  /// The visuals opened since they were held: each takes what was held of its data, or the first
  /// that came since, and keeps it. So does one asked for something else than it shows (its padlock
  /// let go over other cells, another gate picked in it): it goes on showing what it has until the
  /// first data of that are in, and is held on those.
  pub(super) fn still_filled(&mut self) {
    let Some(mut s) = self.visuals.still.take() else { return };
    let mut began = false;
    for v in self.open_visuals() {
      let e = s.shown.entry(v).or_default();
      for (part, f) in [(&mut e.0, self.fetch_of(v)), (&mut e.1, Fetch::also(v))] {
        let Some(f) = f.filter(|_| part.as_ref().is_none_or(|g| !self.as_asked(v, g))) else { continue };
        let new = self.visuals.got.get(&f);
        let g = match s.got.get(&f).filter(|g| self.as_asked(v, g)) {
          Some(g) => g.clone(),
          None => match new.filter(|g| self.as_asked(v, g)) {
            Some(g) => {
              let g = at_rest(g, self.now, self.settings.vis.get(VisId::Lanes, &crate::vis_set::SPEED));
              s.got.entry(f).or_insert_with(|| g.clone());
              g
            }
            // (nothing yet of what it is asked for: what there is, where it shows nothing)
            None => match new.filter(|_| part.is_none()) {
              Some(g) => g.clone(),
              None => continue,
            },
          },
        };
        *part = Some(g);
        began = true;
      }
    }
    self.visuals.still = Some(s);
    // (its head says from which generation it is held)
    self.chrome_dirty |= began;
  }

  /// Whether data are what a visual is asked to show now: the cells its padlock is shut on, the
  /// gate picked, and for Selection, whose rectangle is read only while it is open, all it draws.
  fn as_asked(&self, v: VisId, g: &Got) -> bool {
    let lock = self.lock_of(v);
    let d = &g.data;
    if let Some(d) = d.downcast_ref::<WordData>() {
      return lock.is_none_or(|l| (l.x, l.y) == (d.x0, d.y));
    }
    if let Some(d) = d.downcast_ref::<CellsData>().filter(|_| v == VisId::Selection) {
      let shows = d.sel.as_ref().map(|s| s.rect).or(d.sel_too_large);
      return d.for_selection && lock.is_none_or(|l| shows == Some(l.rect()));
    }
    if let Some(d) = d.downcast_ref::<LanesData>() {
      return lock.is_none_or(|l| d.locked == Some(l.middle()));
    }
    if let Some(d) = d.downcast_ref::<ViewData>().filter(|_| v == VisId::Gate) {
      let picked = self.marks.picks.gate;
      return d.why.is_some() || picked.is_none_or(|p| p == d.gate || p >= d.counts.len());
    }
    true
  }

  /// The visuals' panels that are held, each with the generation it is held at (none where it shows
  /// nothing of a generation).
  pub fn stills(&self) -> Vec<StillMark> {
    let Some(s) = &self.visuals.still else { return Vec::new() };
    let panels = self.layout.there().iter().filter(|p| p.shown != crate::board::Shown::Closed);
    panels
      .filter_map(|p| match p.id {
        crate::board::PanelId::Vis(v) if !self.printed(v) => {
          let generation = s.shown.get(&v).and_then(|x| x.0.as_ref()).and_then(|g| super::visuals::generation_of(v, g));
          Some(StillMark { panel: p.id, generation: generation.map(group) })
        }
        _ => None,
      })
      .collect()
  }
}

/// A held panel's mark as the chrome draws it: a snowflake in its head.
#[derive(Clone, Debug, PartialEq)]
pub struct StillMark {
  pub panel: crate::board::PanelId,
  /// the generation it is held at
  pub generation: Option<String>,
}
