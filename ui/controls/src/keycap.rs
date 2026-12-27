//! A key: between brackets among words, as the cap it is on the desk, and the field that waits for one to bind.

use egui::{pos2, text::LayoutJob, vec2, Align, FontId, Painter, Pos2, Rect, Response, Role, Sense, TextFormat, Ui, Vec2};

use crate::{
  draw::Cut,
  face, focus_ring, id_of, line, named,
  theme::{self, Ink},
  touch, Pen, Stand, Under,
};

/// A key in its brackets (`.k-key`): 600 at `size`, the brackets and their spaces in the chrome, the key in the glow; `dark`, on a fill
/// that is lit, all of it in the ground's colour.
pub fn key_job(key: &str, size: f32, dark: bool) -> LayoutJob {
  let f = FontId::new(size, theme::semibold());
  let (edge, ink) = if dark { (Ink::bg(), Ink::bg()) } else { (Ink::chrome(), Ink::glow()) };
  let mut job = LayoutJob::default();
  for (t, color) in [("[ ", edge), (key, ink), (" ]", edge)] {
    job.append(t, 0.0, TextFormat { font_id: f.clone(), color, ..Default::default() });
  }
  job
}

/// What is said of a key by its cap's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Of {
  #[default]
  Plain,
  /// it is not the one the program ships
  Changed,
  /// another action has it in the same place
  Taken,
}

/// A key as it is on the desk (`.k-keycap`): a cap with two corners cut and a hairline round it; the keys of a chord or a chain side by side.
#[derive(Clone, Copy, Debug)]
pub struct Keycap<'a> {
  /// as the key table writes it: `Shift+I`, `O T`
  key: &'a str,
  of: Of,
  large: bool,
}

const HIGH: f32 = 19.0;
const LARGE: Vec2 = vec2(44.0, 40.0);

impl<'a> Keycap<'a> {
  pub fn new(key: &'a str) -> Self {
    Keycap { key, of: Of::Plain, large: false }
  }
  pub fn of(mut self, of: Of) -> Self {
    self.of = of;
    self
  }
  /// The one key a question is about.
  pub fn large(mut self) -> Self {
    self.large = true;
    self
  }

  /// The caps: what is held with a key, then the key; a chain's one after another.
  pub fn caps(&self) -> Vec<&'a str> {
    let mut v = Vec::new();
    for t in self.key.split(' ').filter(|t| !t.is_empty()) {
      match t.len() {
        1 => v.push(t),
        // (a plus is a key too: `Ctrl++`)
        _ => {
          let (held, last) = t.char_indices().rev().skip(1).find(|(_, c)| *c == '+').map_or(("", t), |(i, _)| (&t[..i], &t[i + 1..]));
          v.extend(held.split('+').filter(|h| !h.is_empty()));
          v.push(last);
        }
      }
    }
    v
  }

  fn cap(&self, p: &Painter, t: &str) -> f32 {
    let w = line::width(p, &face::plain(t, self.font(), Ink::glow()));
    if self.large { (w + 12.0).max(LARGE.x) } else { (w + 12.0).max(21.0) }.ceil()
  }

  fn font(&self) -> FontId {
    if self.large {
      theme::kit_font("--k-t-num")
    } else {
      face::cap()
    }
  }

  pub fn size(&self, p: &Painter) -> Vec2 {
    let caps = self.caps();
    let w: f32 = caps.iter().map(|t| self.cap(p, t)).sum();
    vec2(w + 3.0 * caps.len().saturating_sub(1) as f32, if self.large { LARGE.y } else { HIGH })
  }

  /// Its caps from `at` on. Where they lie.
  pub fn draw(&self, pen: &Pen, at: Pos2) -> Rect {
    let size = self.size(&pen.p);
    let mut x = at.x;
    let (edge, ink) = match self.of {
      Of::Plain => (pen.mix(Ink::chrome2(), 0.75), Ink::glow()),
      Of::Changed => (pen.ink(Ink::hot()), Ink::hot()),
      Of::Taken => (pen.ink(Ink::warn()), Ink::warn()),
    };
    for t in self.caps() {
      let r = Rect::from_min_size(pos2(x, at.y), vec2(self.cap(&pen.p, t), size.y));
      let cut = Cut::two(if self.large { 8.0 } else { 4.0 });
      let fill = pen.at(Ink::chrome(), "--k-s3");
      pen.cut(r, cut, fill);
      pen.edge(r, cut, edge);
      let f = self.font();
      pen.over(fill).text(r.center().x, Align::Center, (r.center().y, f.size), face::plain(t, f, ink));
      x = r.max.x + 3.0;
    }
    Rect::from_min_size(at, size)
  }
}

/// The field a key is bound in (`.k-bind`): the caps of the key an action has; pressed, it waits for another between the marks of a target.
#[derive(Clone, Copy, Debug)]
pub struct Bind<'a> {
  name: &'a str,
  key: &'a str,
  of: Of,
  waiting: bool,
  after: Option<&'a str>,
  stand: Stand<'a>,
}

impl<'a> Bind<'a> {
  pub const HIGH: f32 = 27.0;

  /// `key`: the one the action has, empty where it has none.
  pub fn new(name: &'a str, key: &'a str) -> Self {
    Bind { name, key, of: Of::Plain, waiting: false, after: None, stand: Stand::default() }
  }
  pub fn of(mut self, of: Of) -> Self {
    self.of = of;
    self
  }
  pub fn waiting(mut self, waiting: bool) -> Self {
    self.waiting = waiting;
    self
  }
  /// It waits, and the first of two keys was pressed: that one's cap, and the second is waited for.
  pub fn after(mut self, first: Option<&'a str>) -> Self {
    self.after = first;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  fn words(&self) -> Option<&'static str> {
    match (self.waiting, self.key.is_empty()) {
      (true, _) if self.after.is_some() => Some("then a key"),
      (true, _) => Some("press a key"),
      (false, true) => Some("none"),
      _ => None,
    }
  }

  /// How much of it the first key of two takes, with the space after it.
  fn first(&self, p: &Painter) -> f32 {
    self.after.map_or(0.0, |k| Keycap::new(k).size(p).x + 7.0)
  }

  pub fn size(&self, p: &Painter) -> Vec2 {
    let w = match self.words() {
      Some(t) if self.waiting => self.first(p) + line::width(p, &face::plain(t, face::body(), Ink::ink())) + 24.0 + 8.0,
      Some(t) => line::width(p, &face::plain(t, face::body(), Ink::ink())) + 12.0,
      None => Keycap::new(self.key).size(p).x + 12.0,
    };
    vec2(w.max(64.0).ceil(), Self::HIGH)
  }

  pub fn at(self, ui: &Ui, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, self.size(ui.painter()));
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    named(&resp, Role::Button, &self.stand, self.name);
    let pen = crate::pen(ui, &self.stand);
    let mid = r.center().y;
    if self.waiting {
      let accent = pen.ink(Ink::accent());
      let fill = pen.mix(Ink::accent(), 0.08);
      pen.rect(r, fill);
      pen.marks(r, Cut::NONE, 7.0, accent);
      let over = pen.over(fill);
      if let Some(k) = self.after {
        Keycap::new(k).draw(&over, pos2(r.min.x + 12.0, mid - HIGH / 2.0));
      }
      let words = self.words().unwrap_or_default();
      let end = over.text(r.min.x + 12.0 + self.first(&pen.p), Align::Min, (mid, 12.0), face::plain(words, face::body(), Ink::ink())).max.x;
      crate::caret(&over, end + 7.0, mid, 14.0);
      return resp;
    }
    if under != Under::Rest {
      pen.rect(r, pen.at(Ink::chrome(), "--k-s4"));
    }
    match self.words() {
      Some(t) => drop(pen.text(r.min.x + 6.0, Align::Min, (mid, 12.0), face::plain(t, face::body(), Ink::ink3()))),
      None => drop(Keycap::new(self.key).of(self.of).draw(&pen, pos2(r.min.x + 6.0, mid - HIGH / 2.0))),
    }
    if self.stand.focus {
      focus_ring(&pen, r, Cut::NONE);
    }
    resp
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_chord_is_a_cap_for_each_key_held_and_a_chain_one_after_another() {
    for (key, caps) in [
      ("Shift+I", vec!["Shift", "I"]),
      ("O T", vec!["O", "T"]),
      ("Ctrl+,", vec!["Ctrl", ","]),
      (".", vec!["."]),
      ("Ctrl++", vec!["Ctrl", "+"]),
      ("Space", vec!["Space"]),
      ("F -", vec!["F", "-"]),
    ] {
      assert_eq!(Keycap::new(key).caps(), caps, "{key}");
    }
  }
}
