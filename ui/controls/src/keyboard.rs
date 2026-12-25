//! The keyboard as it is on the desk (`.k-kb`): ANSI, without the number pad, and on each key what it does now.

use egui::{pos2, vec2, Align, Color32, Pos2, Rect, Response, Sense, Ui, Vec2};
use std::sync::OnceLock;

use crate::{
  draw::Cut,
  face,
  icons::Icons,
  id_of, line, named,
  theme::{self, Ink},
  touch, Pen, Stand, Under,
};

/// What stands on a key of the keyboard now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OnKey<'a> {
  /// the key, by what is printed on it
  pub key: &'a str,
  /// what it does, with its icon
  pub words: &'a str,
  pub icon: Option<&'a str>,
  /// it opens a group: how many keys then take the board's place
  pub then: Option<usize>,
  /// it means nothing where the keys go now
  pub faint: bool,
}

/// The keyboard: what stands on its keys, and which of them are held.
#[derive(Clone, Copy, Debug)]
pub struct Keyboard<'a> {
  pub of: &'a [OnKey<'a>],
  /// the modifiers held, and the key whose group is open: a warm fill
  pub held: &'a [&'a str],
  /// the keys that are down now: a bar of the focus colour along each one's foot
  pub down: &'a [&'a str],
}

/// A key of the board: what is printed on it, its upper left corner and how wide it is, in units.
type Key = (String, f32, f32, f32);

/// The board, as ui/tools/keyboard.py lays it out for the drawings.
fn board() -> &'static [Key] {
  static B: OnceLock<Vec<Key>> = OnceLock::new();
  B.get_or_init(|| serde_json::from_str(include_str!("../../data/keyboard.json")).expect("data/keyboard.json, exported from ui/tools/keyboard.py"))
}

/// Between two keys.
const GAP: f32 = 4.0;

/// A key's place on the board from `at` on, on whole points.
fn cap_at(at: Pos2, unit: f32, (x, y, w): (f32, f32, f32)) -> Rect {
  let r = Rect::from_min_size(at + vec2(x, y) * unit, vec2(w * unit, unit) - Vec2::splat(GAP));
  Rect::from_min_max(r.min.round(), r.max.round())
}

/// The bar along a key's foot, 3 high.
fn foot_of(r: Rect) -> Rect {
  Rect::from_min_max(pos2(r.min.x, r.max.y - 3.0), r.max)
}

impl Keyboard<'_> {
  /// How large it is at `unit` a unit, the side of a letter's key and the gap beside it.
  pub fn size(unit: f32) -> Vec2 {
    let far = board().iter().fold(Vec2::ZERO, |m, (_, x, y, w)| m.max(vec2(x + w, y + 1.0)));
    far * unit - Vec2::splat(GAP)
  }

  /// Whether there is such a key on it.
  pub fn has(key: &str) -> bool {
    board().iter().any(|k| k.0 == key)
  }

  /// Where the foot of `key` lies on the board from `at` on: what flashes there as its action is done.
  pub fn foot(key: &str, at: Pos2, unit: f32) -> Option<Rect> {
    board().iter().find(|k| k.0 == key).map(|(_, x, y, w)| foot_of(cap_at(at, unit, (*x, *y, *w))))
  }

  /// It from `at` on: for each of `of`, in their order, a press on its key.
  pub fn show(&self, ui: &Ui, icons: &mut Icons, at: Pos2, unit: f32) -> Vec<Option<Response>> {
    let mut out: Vec<Option<Response>> = vec![None; self.of.len()];
    for (n, (key, x, y, w)) in board().iter().enumerate() {
      let r = cap_at(at, unit, (*x, *y, *w));
      let on = self.of.iter().position(|o| o.key == key);
      let held = self.held.contains(&key.as_str());
      let resp = self.cap(ui, icons, (n, r), key, on.map(|i| &self.of[i]), held, *w >= 2.0);
      if let Some(i) = on {
        out[i] = Some(resp);
      }
    }
    out
  }

  #[allow(clippy::too_many_arguments)]
  fn cap(&self, ui: &Ui, icons: &mut Icons, (n, r): (usize, Rect), key: &str, on: Option<&OnKey>, held: bool, wide: bool) -> Response {
    let live = on.is_some_and(|o| !o.faint);
    let (resp, under) = touch(ui, r, id_of(ui, "a key of the keyboard").with(n), if live { Sense::click() } else { Sense::hover() }, &Stand::default());
    if let Some(o) = on {
      named(&resp, egui::Role::Button, &Stand::default(), &format!("{key} {}", o.words));
    }
    let mut pen = Pen::of(ui);
    if on.is_some_and(|o| o.faint) {
      pen = pen.faded(0.3);
    }
    let cut = Cut::two(7.0);
    let fill = match (held, on.is_some(), live && under != Under::Rest) {
      (true, ..) => pen.at(Ink::hot(), "--k-s4"),
      (_, _, true) => pen.at(Ink::chrome(), "--k-s4"),
      (_, true, _) => pen.at(Ink::chrome(), "--k-s3"),
      _ => pen.at(Ink::chrome(), "--k-s1"),
    };
    pen.cut(r, cut, fill);
    let edge = if on.is_some() { pen.mix(Ink::holo2(), 0.55) } else { pen.mix(Ink::chrome(), 0.4) };
    pen.edge(r, cut, edge);
    if under == Under::Down && live || self.down.contains(&key) {
      pen.p.with_clip_rect(foot_of(r)).add(egui::Shape::convex_polygon(crate::draw::cut_points(r, cut), Ink::accent(), egui::Stroke::NONE));
    }
    let over = pen.over(fill);
    let then = on.and_then(|o| o.then);
    if then.is_some() {
      pen.rect(Rect::from_min_max(r.min, pos2(r.min.x + 3.0, r.max.y - 7.0)), pen.ink(Ink::hot()));
    }
    let x = r.min.x + 7.0;
    let ink = if on.is_some() || held { Ink::ink() } else { Ink::ink3() };
    let letter = over.text(x, Align::Min, (r.min.y + 10.0, 10.0), face::plain(key, face::cap(), ink));
    let Some(o) = on else { return resp };
    // its icon at its upper right where the letter leaves it room, and under both its name, in two lines at the most
    let mut y = r.min.y + 18.0;
    let icon_x = r.max.x - 6.0 - 16.0;
    if let Some(i) = o.icon.filter(|_| icon_x >= letter.max.x + 3.0) {
      over.icon(icons, i, pos2(icon_x, r.min.y + 5.0), 16.0, Ink::holo2());
      y = r.min.y + 24.0;
    }
    let (font, ink) = if then.is_some() { (face::cap(), Ink::hot()) } else { (face::cap500(), Ink::ink()) };
    let room = r.max.y - 4.0 - y - if then.is_some() { 13.0 } else { 0.0 };
    let most = ((room + 1.0) / 11.5).floor().min(if wide { 1.0 } else { 2.0 });
    let w = r.width() - 9.0;
    if most >= 1.0 {
      let (g, high) = line::wrap(&over.p, 11.5, theme::job(o.words, font, over.ink(ink)), w, most as usize);
      over.p.galley(pos2(x, y), g, Color32::WHITE);
      y += high + 3.0;
    }
    if let Some(n) = then {
      let words = format!("{n} keys");
      over.text_in(x, Align::Min, (y + 5.0, 10.0), theme::job(&words, face::cap500(), Ink::ink3()), w);
    }
    resp
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_board_is_a_keyboard_of_87_keys_that_do_not_lie_on_one_another() {
    let b = board();
    assert_eq!(b.len(), 87);
    let r: Vec<Rect> = b.iter().map(|(_, x, y, w)| Rect::from_min_size(pos2(*x, *y), vec2(*w, 1.0))).collect();
    for (i, a) in r.iter().enumerate() {
      assert!(!r[i + 1..].iter().any(|c| a.shrink(0.01).intersects(*c)), "{}", b[i].0);
    }
    assert_eq!(Keyboard::size(64.0), vec2(18.25 * 64.0 - 4.0, 6.5 * 64.0 - 4.0));
    assert!(Keyboard::has("Space") && Keyboard::has("←") && !Keyboard::has("Num 1"));
  }
}
