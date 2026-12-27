//! The page of the look and the dressing (ui/spec.html, Making it one's own; `own.look`, `own.dressing`): the accent, how large the chrome is and
//! its light, and what is drawn that is neither a reading nor a control. A colour that means something is not among them.

use egui::Vec2;

use super::{
  light,
  pages::{Field, Setting, Value},
  App, Refusal,
};
use crate::{
  layout::{MIN_H, MIN_W},
  look,
  settings::{Rgb, Settings, Theme},
};

/// Its groups, as the tree has them.
pub const CHROME: &str = "The chrome";
pub const LIGHT: &str = "Its light";
pub const DRESSING: &str = "Dressing";

/// The accent's place on the page: it is the one colour of the chrome that is chosen.
pub(super) const ACCENT: usize = 0;
const SIZE: usize = 1;

impl Theme {
  /// The accent in force.
  pub fn accent_now(&self) -> Rgb {
    self.accent.unwrap_or_else(look::shipped_accent)
  }
}

impl App {
  pub(super) fn look_page(&self, st: &Settings) -> Vec<Setting> {
    let (t, d) = (&st.theme, &st.dressing);
    let percent = |k: f32| (k * 100.0).round();
    // (a small window has no room for the chrome at twice its size)
    let had = percent(chrome_size(self.window.0, t.size));
    let room = if had < percent(t.size) { format!("; this window has room for {had} %") } else { String::new() };
    vec![
      Setting::new("Accent", "The focus, wherever the keys are; the colours that mean something keep theirs", Field::Colour(t.accent_now())).in_group(CHROME),
      Setting::new(
        "Size",
        format!("Words, plates and marks together; a cell stays the pixels it is{room}"),
        Field::Number { value: percent(t.size), min: percent(Theme::SIZE.0), max: percent(Theme::SIZE.1), step: 5.0, unit: "%" },
      )
      .icon("scaling")
      .in_group(CHROME)
      .let_go(),
      Setting::new(
        "Glow",
        "Line work, plates and numbers spread light onto what is around them; the cells never",
        Field::Number { value: t.glow, min: 0.0, max: light::GLOW_MAX, step: 0.2, unit: "×" },
      )
      .icon("sun-dim")
      .ends("none", "the reference's")
      .in_group(LIGHT),
      Setting::new("Halo", "A soft light of the holo blue around the line work, plates, words and numbers; the cells never", Field::Switch(t.halo)).in_group(LIGHT),
      Setting::new("Ground", "Empty cells and the space past the pattern on a ramp of deep navy, as the drawings have it; off, pure black", Field::Switch(t.ground)).in_group(LIGHT),
      Setting::new("Dust", "Motes behind the cells, drifting while the universe plays", Field::Switch(d.dust)).in_group(DRESSING),
      Setting::new("Lattice floor", "A cross at every tile's corner", Field::Switch(d.floor)).in_group(DRESSING),
      Setting::new("Rings", "The three about the cell cursor, turning while the universe plays", Field::Switch(d.rings)).in_group(DRESSING),
      Setting::new("Corner marks", "At the corners of the window", Field::Switch(d.corners)).in_group(DRESSING),
    ]
  }

  pub(super) fn set_look_page(&mut self, i: usize, v: Value) {
    let (t, d) = (&mut self.settings.theme, &mut self.settings.dressing);
    match (i, v) {
      (ACCENT, Value::Colour(c)) => match look::accent_wrong(c) {
        Some(why) => self.refuse(Refusal::NotDone { tag: "Accent not changed", what: c.to_string(), why, next: "Choose another colour".into() }),
        None => t.accent = (c != look::shipped_accent()).then_some(c),
      },
      (SIZE, Value::Num(n)) => {
        t.size = (n.round() / 100.0).clamp(Theme::SIZE.0, Theme::SIZE.1);
        self.sized();
      }
      (2, Value::Num(n)) => t.glow = ((n * 10.0).round() / 10.0).clamp(0.0, light::GLOW_MAX),
      (3, Value::Bool(b)) => t.halo = b,
      (4, Value::Bool(b)) => t.ground = b,
      (5, Value::Bool(b)) => d.dust = b,
      (6, Value::Bool(b)) => d.floor = b,
      (7, Value::Bool(b)) => d.rings = b,
      (8, Value::Bool(b)) => d.corners = b,
      _ => {}
    }
  }

  /// How many times its own size the chrome is drawn now (`own.look`).
  pub fn magnified(&self) -> f32 {
    if self.dialog.is_some() {
      // (its window was made as wide as it is drawn: `saver_dialog::fits`)
      return self.window.0.x / crate::compose::chrome::saver_dialog::WIDE;
    }
    chrome_size(self.window.0, self.settings.theme.size)
  }
}

/// How many times its own size the chrome is drawn in a window of so many points where `asked` is: as asked, and no larger than leaves the window
/// the points its least layout takes ([`MIN_W`], [`MIN_H`]).
pub(super) fn chrome_size(window: Vec2, asked: f32) -> f32 {
  let room = (window.x / MIN_W).min(window.y / MIN_H);
  asked.min(room.max(1.0)).max(asked.min(1.0))
}
