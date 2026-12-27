//! An arrangement of panels as a small window (`.k-mini`): each panel's outline where it stands in it, with its pictogram; under it its name and
//! what it holds. The one in hand stands between brackets.

use std::ops::Range;

use egui::{pos2, vec2, Align, Color32, Pos2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::{
  face, found_text,
  icons::{Icon, Icons},
  id_of, pen,
  theme::{self, Ink},
  touch, Cut, Stand, Under,
};

/// What a panel of a small window is, by which it is coloured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stands {
  #[default]
  Panel,
  Visual,
  /// the visual that has the middle of the window
  Middle,
}

/// A panel of a small window: where it stands, in the points of the window it is of.
#[derive(Clone, Copy, Debug)]
pub struct MiniPanel {
  pub rect: Rect,
  pub picture: Option<Icon>,
  pub of: Stands,
}

/// A small window, and the words under it.
#[derive(Clone, Copy, Debug)]
pub struct Mini<'a> {
  name: &'a str,
  holds: &'a str,
  /// the window it is of, in points, and how high its strip is; `None`: the place for one more
  window: Option<(Vec2, f32)>,
  /// from back to front
  panels: &'a [MiniPanel],
  hand: bool,
  here: bool,
  lit: &'a [Range<usize>],
  stand: Stand<'a>,
}

impl<'a> Mini<'a> {
  /// The window as it is drawn, and all of it with its words.
  pub const PICTURE: Vec2 = vec2(208.0, 117.0);
  pub const SIZE: Vec2 = vec2(208.0, 117.0 + 5.0 + 18.0 + 5.0 + 12.0);
  /// From one to the next.
  pub const GAP: Vec2 = vec2(14.0, 16.0);
  /// The largest a pictogram is drawn, and the least.
  const PICTURES: (f32, f32) = (12.0, 6.0);

  pub fn new(name: &'a str, holds: &'a str, window: Vec2, strip: f32, panels: &'a [MiniPanel]) -> Self {
    Mini { name, holds, window: Some((window, strip)), panels, hand: false, here: false, lit: &[], stand: Stand::default() }
  }
  /// The place for one more.
  pub fn more(name: &'a str, holds: &'a str) -> Self {
    Mini { name, holds, window: None, panels: &[], hand: false, here: false, lit: &[], stand: Stand::default() }
  }
  pub fn hand(mut self, hand: bool) -> Self {
    self.hand = hand;
    self
  }
  /// What is on screen is as it has it.
  pub fn here(mut self, here: bool) -> Self {
    self.here = here;
    self
  }
  /// What a search found in its name.
  pub fn lit(mut self, lit: &'a [Range<usize>]) -> Self {
    self.lit = lit;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  /// How large the window is in its picture, and where from the picture's corner.
  fn fit(window: Vec2) -> (f32, Vec2) {
    let k = (Self::PICTURE.x / window.x.max(1.0)).min(Self::PICTURE.y / window.y.max(1.0));
    (k, ((Self::PICTURE - window * k) / 2.0).floor())
  }

  /// A panel's outline in the picture: on whole points and a half, as its hairline is drawn.
  fn outline(window: Vec2, r: Rect) -> Rect {
    let (k, at) = Self::fit(window);
    let on = |v: f32, by: f32| (v * k).round() + by;
    Rect::from_min_max(pos2(on(r.min.x, at.x), on(r.min.y, at.y)), pos2(on(r.max.x, at.x), on(r.max.y, at.y)))
  }

  /// The side of a panel's pictogram, where there is room for one.
  pub fn side(window: Vec2, r: Rect) -> Option<f32> {
    let o = Self::outline(window, r);
    let side = (o.width() - 5.0).min(o.height() - 4.0).min(Self::PICTURES.0).floor();
    (side >= Self::PICTURES.1).then_some(side)
  }

  /// How many stand in a row `w` wide.
  pub fn per(w: f32) -> usize {
    (((w + Self::GAP.x) / (Self::SIZE.x + Self::GAP.x)).floor() as usize).max(1)
  }
  /// Where the `i`th of them is, `per` a row, from the first's corner.
  pub fn place(i: usize, per: usize) -> Vec2 {
    let step = Self::SIZE + Self::GAP;
    vec2((i % per) as f32 * step.x, (i / per) as f32 * step.y)
  }

  /// It from `at`; and whether its name was cut short.
  pub fn at(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> (Response, bool) {
    let r = Rect::from_min_size(at, Self::SIZE);
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let said = format!("{}: {}{}", self.name, self.holds, if self.here { ", on screen" } else { "" });
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, self.stand.off.is_none(), self.hand, &said));
    let pen = pen(ui, &self.stand);
    let box_ = Rect::from_min_size(at, Self::PICTURE);
    let over = under != Under::Rest;
    let edge = if over { pen.ink(Ink::holo2()) } else { pen.mix(Ink::chrome2(), 0.45) };
    match self.window {
      Some((window, strip)) => {
        pen.rect(box_, Color32::BLACK);
        let inside = pen.over(Color32::BLACK).within(box_);
        let (k, from) = Self::fit(window);
        let of = Rect::from_min_size(at + from, (window * k).round());
        inside.h(of.min.x, of.max.x, of.min.y + (strip * k).round(), inside.mix(Ink::chrome2(), 0.5));
        for p in self.panels {
          let o = Self::outline(window, p.rect).translate(at.to_vec2());
          let (ink, fill) = match p.of {
            Stands::Panel => (Ink::chrome2(), 0.10),
            Stands::Visual => (Ink::holo(), 0.10),
            Stands::Middle => (Ink::hot(), 0.08),
          };
          // (what stands behind it does not show through)
          let ground = inside.mix(ink, fill);
          inside.rect(o, ground);
          inside.edge(o, Cut::NONE, inside.mix(ink, 0.8));
          if let (Some(p), Some(side)) = (p.picture, Self::side(window, p.rect)) {
            let r = Rect::from_min_size((o.center() - Vec2::splat(side / 2.0)).round(), Vec2::splat(side));
            p.paint(&inside.p, r, inside.ink(ink));
          }
        }
        if !self.hand {
          pen.edge(box_.expand(1.0), Cut::NONE, edge);
        }
      }
      None => {
        // (its edge in dashes, and a cross in the middle)
        let c = if over { pen.ink(Ink::holo2()) } else { pen.mix(Ink::chrome2(), 0.7) };
        for y in [box_.min.y, box_.max.y - 1.0] {
          pen.dashes(box_.min.x, box_.max.x, y, (3.0, 3.0), c);
        }
        let n = (box_.height() / 6.0).ceil() as usize;
        for y in (0..n).map(|i| box_.min.y + 6.0 * i as f32) {
          for x in [box_.min.x, box_.max.x - 1.0] {
            pen.v(x, y, (y + 3.0).min(box_.max.y), c);
          }
        }
        let c = if over { Color32::WHITE } else { pen.ink(Ink::chrome2()) };
        let mid = box_.center().floor();
        pen.h(mid.x - 10.0, mid.x + 11.0, mid.y, c);
        pen.v(mid.x, mid.y - 10.0, mid.y + 11.0, c);
      }
    }
    if self.hand {
      pen.marks(box_, Cut::NONE, 9.0, pen.ink(if self.stand.focus { Ink::accent() } else { Ink::glow() }));
    }
    // its name with what it is, and what it holds
    let mid = box_.max.y + 5.0 + 9.0;
    let mut end = r.max.x;
    if self.here {
      let job = theme::job("on screen", face::cap(), Ink::glow());
      let words = pen.text(end, Align::Max, (mid, 12.0), job);
      pen.icon(icons, "check", pos2(words.min.x - 4.0 - 11.0, mid - 5.5), 11.0, Ink::glow());
      end = words.min.x - 4.0 - 11.0 - 8.0;
    }
    let ink = if self.hand || over { Ink::ink() } else { Ink::ink2() };
    let (_, cut) = found_text(&pen, r.min.x, (mid, 18.0), self.name, face::label600(), ink, self.lit, end - r.min.x);
    pen.text_in(r.min.x, Align::Min, (r.max.y - 6.0, 12.0), theme::job(self.holds, face::cap500(), Ink::ink3()), r.width());
    (resp, cut)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn four_of_them_stand_on_a_page_as_wide_as_the_drawings_and_one_in_the_narrowest() {
    assert_eq!((Mini::per(882.0), Mini::per(873.0), Mini::per(370.0), Mini::per(100.0)), (4, 3, 1, 1));
    assert_eq!(Mini::place(5, 4), vec2(222.0, 173.0));
  }

  #[test]
  fn a_window_of_any_shape_fits_into_its_picture() {
    for window in [vec2(2560.0, 1440.0), vec2(3440.0, 1440.0), vec2(1080.0, 1920.0), vec2(640.0, 360.0)] {
      let all = Mini::outline(window, Rect::from_min_size(Pos2::ZERO, window));
      assert!(all.min.x >= 0.0 && all.min.y >= 0.0 && all.max.x <= 208.0 && all.max.y <= 117.0, "{window:?}: {all:?}");
      assert!((all.width() - 208.0).abs() < 1.5 || (all.height() - 117.0).abs() < 1.5, "{window:?}: as large as it can be: {all:?}");
    }
    let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(60.0, 40.0));
    assert_eq!(Mini::side(vec2(2560.0, 1440.0), small), None, "no pictogram where there is no room for one");
    assert_eq!(Mini::side(vec2(2560.0, 1440.0), Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), Some(12.0));
  }
}
