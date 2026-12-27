//! What the states of a rule are drawn in, wherever cells are drawn (ui/spec.html, Making it one's own; `own.colours`): the rule's own colours, but
//! for those a person gave it, under its name. A rule's own are read here and nowhere else.

use std::{collections::BTreeMap, sync::Arc};

use ghl::Rule;
use serde::{Deserialize, Serialize};

use super::{pages::Field, pages::Setting, App};
use crate::settings::{Rgb, Settings};

/// The colours a person gave the states of the rules, by a rule's name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Palettes(pub BTreeMap<String, BTreeMap<u8, Rgb>>);

/// What a cell of no colour of its own is drawn in.
const WHITE: [u8; 3] = [255; 3];

impl Palettes {
  /// The colour of each state of `rule`, in sRGB; the empty one's is the dark of the universe, whatever the rule has for it.
  pub fn of(&self, rule: &Rule) -> Vec<[u8; 4]> {
    let given = self.0.get(rule.name());
    (0..=255).map(|s| colour(rule, given, s)).collect()
  }

  /// The colour of one state.
  pub fn one(&self, rule: &Rule, state: u8) -> [u8; 4] {
    colour(rule, self.0.get(rule.name()), state)
  }

  /// Those of the states a rule has in linear light, as the engines average them.
  pub fn linear(&self, rule: &Rule) -> Vec<[f32; 3]> {
    let light = |u: u8| crate::compose::theme::to_linear(u as f32 / 255.0);
    self.of(rule).iter().take(rule.states().min(256) as usize).map(|c| [light(c[0]), light(c[1]), light(c[2])]).collect()
  }

  /// A colour given to a state of `rule`: its own is none that is given.
  pub fn give(&mut self, rule: &Rule, state: u8, to: Rgb) {
    let own = colour(rule, None, state);
    let given = self.0.entry(rule.name().to_string()).or_default();
    if state == 0 || to.0 == own[..3] {
      given.remove(&state);
    } else {
      given.insert(state, to);
    }
    if given.is_empty() {
      self.0.remove(rule.name());
    }
  }
}

fn colour(rule: &Rule, given: Option<&BTreeMap<u8, Rgb>>, s: u8) -> [u8; 4] {
  let [r, g, b] = match (s, given.and_then(|g| g.get(&s))) {
    (0, _) => [0; 3],
    (_, Some(c)) => c.0,
    _ => rule.palette().get(s as usize).map_or(WHITE, |c| [c[0], c[1], c[2]]),
  };
  [r, g, b, 255]
}

impl App {
  /// The colours of this universe's states, one list for as long as they are the same: the renderer sends on what is another. A rule is not known
  /// by its name alone here: its file read again may have others.
  pub fn palette(&mut self) -> Arc<Vec<[u8; 4]>> {
    let p = self.palette_now();
    self.colours = Some((self.epoch, p.clone()));
    p
  }

  /// The same, where nothing is to be kept of it.
  pub(super) fn palette_now(&self) -> Arc<Vec<[u8; 4]>> {
    match &self.colours {
      Some((of, p)) if *of == self.epoch => p.clone(),
      _ => Arc::new(self.settings.palettes.of(&self.doc.rule)),
    }
  }

  /// The colour of a state here.
  pub(super) fn colour_of(&self, state: u8) -> [u8; 3] {
    let [r, g, b, _] = self.settings.palettes.one(&self.doc.rule, state);
    [r, g, b]
  }

  /// The colours of this universe's states in linear light, for the engine's zoomed-out frames of a rule of more than two states.
  pub fn linear_palette(&self) -> Vec<[f32; 3]> {
    self.settings.palettes.linear(&self.doc.rule)
  }

  /// The colours of the rules are others: what was made in the old ones is made again. (Film's frames are of moments that are over: those it has
  /// stay as they were taken.)
  pub(super) fn colours_changed(&mut self) {
    self.colours = None;
    self.session.set_palette((self.doc.rule.states() > 2).then(|| self.linear_palette()));
    // (the session's thread averages blocks for Film and Events, in the colours it was given)
    self.ask_overlays();
    self.visuals.pics = None;
    self.prints_recoloured();
    self.chrome_dirty = true;
  }

  /// The colour of a state of the open rule, given by a person: in force wherever its cells are drawn, now and in every later run.
  pub(super) fn give_colour(&mut self, state: u8, to: Rgb) {
    self.settings.palettes.give(&self.doc.rule, state, to);
    self.colours_changed();
  }

  /// The open rule's own colours again, all of them.
  pub(super) fn own_colours_back(&mut self) {
    if self.settings.palettes.0.remove(self.doc.rule.name()).is_some() {
      self.colours_changed();
    }
  }

  /// The page of the colours: a setting for each state of the open rule but the empty one, which is the dark of the universe. The `i`th is state
  /// `i + 1`.
  pub(super) fn colours_page(&self, st: &Settings) -> Vec<Setting> {
    let names = self.doc.rule.state_names().unwrap_or(&[]);
    let c = st.palettes.of(&self.doc.rule);
    let states = self.doc.rule.states().min(256) as usize;
    (1..states)
      .map(|s| {
        let said = names.get(s).filter(|n| !n.is_empty()).cloned().unwrap_or_default();
        Setting::new(format!("State {s}"), said, Field::Colour(Rgb([c[s][0], c[s][1], c[s][2]])))
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_states_colour_is_the_rules_own_until_one_is_given_and_the_empty_one_stays_dark() {
    let rule = Rule::named("Hutton32").expect("a rule by its name");
    let mut p = Palettes::default();
    let own = p.of(&rule);
    assert_eq!((own.len(), own[0]), (256, [0, 0, 0, 255]));
    let (red, blue) = (Rgb([200, 10, 10]), Rgb([10, 10, 200]));
    p.give(&rule, 9, red);
    p.give(&rule, 0, blue);
    assert_eq!((p.one(&rule, 9), p.of(&rule)[9], p.of(&rule)[0], p.of(&rule)[10]), ([200, 10, 10, 255], [200, 10, 10, 255], [0, 0, 0, 255], own[10]));
    assert_eq!(p.linear(&rule).len(), rule.states() as usize);
    let other = Rule::named("B3/S23").expect("Life");
    assert_eq!(p.of(&other), Palettes::default().of(&other), "another rule has none of it");
    p.give(&rule, 9, Rgb([own[9][0], own[9][1], own[9][2]]));
    assert_eq!(p, Palettes::default(), "its own colour given is none given");
  }
}
