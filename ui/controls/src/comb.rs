//! The console's honeycomb, wherever a thing is a cell of it: the states of a rule, the panels that are closed, the mark of a question, the lamp of
//! an overlay with what its marks mean.

use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo};

use crate::{
  draw::{between, on_colour},
  face, focus_round,
  icons::{Icon, Icons},
  id_of, line,
  list::{footed, headed, plate, FOOT, HEAD, PAD, WIRE},
  named, pen,
  theme::{self, Ink},
  touch, Pen, Stand, Under,
};

/// The states of a rule (`.k-comb`): a cell each in its own colour, with its number; on, it is full; off, its outline alone. Sixteen in a row,
/// every other row half a cell in.
#[derive(Clone, Copy, Debug)]
pub struct Comb<'a> {
  name: &'a str,
  colours: &'a [Color32],
  on: &'a [bool],
  /// the states that cannot be turned
  fixed: &'a [usize],
  /// the one the keys are on
  at: Option<usize>,
  /// they are chosen among, not turned: the one in hand, and those that are changed
  hand: Option<usize>,
  changed: &'a [usize],
  stand: Stand<'a>,
}

impl<'a> Comb<'a> {
  pub const CELL: Vec2 = vec2(30.0, 34.0);
  const DOWN: f32 = 26.0;

  pub fn new(name: &'a str, colours: &'a [Color32], on: &'a [bool]) -> Self {
    Comb { name, colours, on, fixed: &[], at: None, hand: None, changed: &[], stand: Stand::default() }
  }
  pub fn fixed(mut self, fixed: &'a [usize]) -> Self {
    self.fixed = fixed;
    self
  }
  pub fn keys_on(mut self, at: Option<usize>) -> Self {
    self.at = at;
    self
  }
  /// They are chosen among: the one in hand stands between brackets.
  pub fn hand(mut self, hand: usize) -> Self {
    self.hand = Some(hand);
    self
  }
  /// The states whose colour is not as shipped: each has the warm mark.
  pub fn changed(mut self, changed: &'a [usize]) -> Self {
    self.changed = changed;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  /// How many cells a row has in a room `w` wide: sixteen where they fit, else as many as do.
  pub fn per(w: f32, n: usize) -> usize {
    let most = ((w - if n > 1 { 15.0 } else { 0.0 }) / Self::CELL.x).floor().max(1.0) as usize;
    if n <= most {
      n.max(1)
    } else {
      most.min(16)
    }
  }
  pub fn size(n: usize, per: usize) -> Vec2 {
    let rows = n.div_ceil(per.max(1)).max(1);
    vec2(n.min(per) as f32 * Self::CELL.x + if rows > 1 { 15.0 } else { 0.0 }, (rows - 1) as f32 * Self::DOWN + Self::CELL.y)
  }

  /// It from `at`, `per` cells a row: a response a state.
  pub fn at(self, ui: &Ui, at: Pos2, per: usize) -> Vec<Response> {
    let pen = pen(ui, &self.stand);
    let id = id_of(ui, self.name);
    let mut out = Vec::with_capacity(self.colours.len());
    let place = |i: usize| {
      let (row, k) = (i / per, i % per);
      Rect::from_min_size(at + vec2(k as f32 * Self::CELL.x + (row % 2) as f32 * 15.0, row as f32 * Self::DOWN), Self::CELL)
    };
    for (i, &c) in self.colours.iter().enumerate() {
      let r = place(i);
      let fixed = self.fixed.contains(&i);
      let on = self.on.get(i).copied().unwrap_or(false);
      let stand = Stand { off: self.stand.off.or(fixed.then_some("it stays as it is")), ..self.stand };
      // (a cell takes the pointer where no cell of another row lies over it)
      let zone = Rect::from_min_max(r.min + vec2(0.0, 5.0), r.max - vec2(0.0, 5.0));
      let (resp, under) = touch(ui, zone, id.with(i), Sense::click(), &stand);
      let (name, able) = (format!("{}: state {i}", self.name), stand.off.is_none());
      let (role, chosen) = self.hand.map_or((Role::CheckBox, on), |h| (Role::RadioButton, h == i));
      resp.widget_info(|| WidgetInfo::selected(role, able, chosen, &name));
      let pen = if fixed && self.stand.off.is_none() { pen.clone().faded(0.35) } else { pen.clone() };
      let over = under != Under::Rest;
      let ring = match (on, over) {
        (_, true) => Color32::WHITE,
        (true, _) => pen.ink(between(c, 0.8, Color32::WHITE)),
        (false, _) => pen.mix(between(c, 0.55, Ink::chrome2()), 0.55),
      };
      let mut within = pen.clone();
      if on {
        within.on = pen.ink(c);
        pen.hex(r.shrink(3.0), 0.0, within.on);
      }
      pen.hex_line(r, 0.5, 1.0, ring);
      let ink = match (on, over) {
        (true, _) => on_colour(c),
        (false, true) => Ink::ink(),
        _ => Ink::ink3(),
      };
      within.text(r.center().x, Align::Center, (r.center().y, 11.0), face::plain(&i.to_string(), face::num(11.0), ink));
      out.push(resp);
    }
    // (over all the cells: they reach into those beside them)
    for &i in self.changed.iter().filter(|i| **i < self.colours.len()) {
      let mid = place(i).center() + vec2(9.0, -12.0);
      pen.poly(vec![mid + vec2(0.0, -5.7), mid + vec2(5.7, 0.0), mid + vec2(0.0, 5.7), mid + vec2(-5.7, 0.0)], Ink::bg());
      pen.poly(vec![mid + vec2(0.0, -4.25), mid + vec2(4.25, 0.0), mid + vec2(0.0, 4.25), mid + vec2(-4.25, 0.0)], pen.ink(Ink::hot()));
    }
    if let Some(i) = self.hand.filter(|i| *i < self.colours.len()) {
      let r = Rect::from_center_size(place(i).center(), vec2(35.0, 37.0));
      let r = Rect::from_min_size(r.min.floor(), r.size());
      pen.marks(r, crate::Cut::NONE, 7.0, if self.stand.focus { Ink::accent() } else { Ink::glow() });
    } else if let Some(i) = self.at.filter(|_| self.stand.focus).filter(|i| *i < self.colours.len()) {
      pen.hex_line(place(i).expand(2.0), 0.0, 1.5, pen.ink(Ink::accent()));
    } else if self.stand.focus {
      focus_round(&pen, Rect::from_min_size(at, Self::size(self.colours.len(), per)), 3.0);
    }
    out
  }
}

/// A state as it is offered: its colour, the picture the rule gives it (15 a side), and what the rule calls it.
#[derive(Clone, Copy, Debug)]
pub struct State<'a> {
  pub colour: Color32,
  pub picture: Option<Icon>,
  pub name: Option<&'a str>,
}

/// The states of a rule to take one of, dropped from a field as a list is (`.k-list`, with `.e-comb` of the drawings of editing): a cell of the
/// honeycomb each in its own colour, with its picture and its number, sixteen a row, a tap of the list's wire to each row. State 0, which erases, has
/// the eraser. The one in use is full, the one the keys are on has the focus's frame.
#[derive(Clone, Copy, Debug)]
pub struct States<'a> {
  pub name: &'a str,
  pub of: &'a [State<'a>],
  pub used: usize,
  pub at: usize,
  pub head: (&'a str, &'a str),
  pub foot: (&'a str, &'a [(&'a str, &'a str)]),
}

impl States<'_> {
  /// How many of them a row has.
  pub const PER: usize = 16;
  const LEFT: f32 = 40.0;
  /// What of its height is no row of cells: what is over the first and under the last, its head and its foot.
  const REST: f32 = 2.0 * PAD + HEAD + FOOT - PAD + 4.0 + 10.0;

  fn rows(&self) -> usize {
    self.of.len().div_ceil(Self::PER).max(1)
  }
  /// How high it is, and no higher than `most`.
  pub fn high(&self, most: f32) -> f32 {
    let rows = ((most - Self::REST - Comb::CELL.y) / Comb::DOWN).floor().max(0.0) as usize + 1;
    Self::REST + (rows.min(self.rows()) - 1) as f32 * Comb::DOWN + Comb::CELL.y
  }

  /// It in `r`: a response each of the states shown, with its number.
  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> Vec<(usize, Response)> {
    let (pen, wire) = plate(ui, self.name, r);
    headed(ui, &pen, r, r.min.y + PAD, self.head);
    let top = r.min.y + PAD + HEAD + 4.0;
    // (as many rows as there is room for, the one the keys are on among them)
    let shown = (((r.height() - Self::REST - Comb::CELL.y) / Comb::DOWN).round().max(0.0) as usize + 1).min(self.rows());
    let first = (self.at / Self::PER + 1).saturating_sub(shown);
    let place = |i: usize| {
      let (row, k) = (i / Self::PER, i % Self::PER);
      Rect::from_min_size(pos2(r.min.x + Self::LEFT + k as f32 * Comb::CELL.x + (row % 2) as f32 * 15.0, top + (row - first) as f32 * Comb::DOWN), Comb::CELL)
    };
    for row in first..first + shown {
      let y = place(row * Self::PER).center().y.floor();
      pen.h(r.min.x + WIRE, r.min.x + if row % 2 == 0 { 35.0 } else { 50.0 }, y, wire);
      if row + 1 == first + shown {
        pen.v(r.min.x + WIRE, r.min.y, y + 1.0, wire);
      }
    }
    let mut out = Vec::new();
    for (i, s) in self.of.iter().enumerate().skip(first * Self::PER).take(shown * Self::PER) {
      let cell = place(i);
      let zone = Rect::from_min_max(cell.min + vec2(0.0, 5.0), cell.max - vec2(0.0, 5.0));
      let stand = Stand::default();
      let (resp, under) = touch(ui, zone, id_of(ui, self.name).with(i), Sense::click(), &stand);
      let name = s.name.map_or(format!("state {i}"), |n| format!("state {i}: {n}"));
      resp.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, i == self.at, &name));
      let (used, on) = (i == self.used, i == self.at || under != Under::Rest);
      // (state 0 has no colour of its own to be known by)
      let colour = if i == 0 { Ink::ink3() } else { s.colour };
      if used {
        pen.hex(cell.shrink(3.0), 0.0, pen.mix(colour, 0.3));
      }
      pen.hex_line(cell, 0.5, 1.0, if used || on { pen.ink(colour) } else { pen.mix(colour, 0.55) });
      let square = Rect::from_min_size(pos2(cell.min.x + 8.0, cell.min.y + 5.0), Vec2::splat(15.0));
      match s.picture {
        _ if i == 0 => pen.icon(icons, "eraser", cell.min + vec2(9.0, 7.0), 12.0, Ink::ink2()),
        Some(p) => p.paint(&pen.p, square, Color32::WHITE),
        None => pen.hex(Rect::from_center_size(pos2(cell.center().x, square.center().y), vec2(11.0, 12.6)), 0.0, pen.ink(colour)),
      }
      let ink = if used || on { Ink::ink() } else { Ink::ink3() };
      let ppp = ui.ctx().pixels_per_point();
      let font = face::num(9.0);
      line::put(&pen.p, cell.center().x, Align::Center, ((cell.min.y + 28.5) * ppp).round() / ppp, face::plain(&i.to_string(), font, ink));
      out.push((i, resp));
    }
    if (first * Self::PER..(first + shown) * Self::PER).contains(&self.at) && self.at < self.of.len() {
      pen.hex_line(place(self.at).expand(2.0), 0.0, 1.5, pen.ink(Ink::accent()));
    }
    if shown < self.rows() {
      // (how much of it there is, and where the part shown lies in it)
      let track = Rect::from_min_max(pos2(r.max.x - 4.0, top), pos2(r.max.x - 1.0, place(first * Self::PER).min.y + (shown - 1) as f32 * Comb::DOWN + Comb::CELL.y));
      let k = |n: usize| n as f32 / self.rows() as f32 * track.height();
      pen.rect(Rect::from_min_size(pos2(track.min.x, track.min.y + k(first)), vec2(3.0, k(shown))), pen.mix(Ink::chrome2(), 0.55));
    }
    footed(&pen, r, self.foot.0, self.foot.1);
    out
  }
}

/// A mark in a cell of the honeycomb, 46 by 52 (`.k-hex`): an icon in the colour `c`, lit, in an outline and a fainter one within it.
pub fn hex_mark(pen: &Pen, icons: &mut Icons, at: Pos2, icon: &str, c: Color32) {
  let r = hex_frame(pen, at, c);
  pen.icon(icons, icon, pos2((r.center().x - 10.0).round(), r.center().y - 10.0), 20.0, c);
}

/// The cell alone, for a mark of another kind in it. Where it lies.
pub fn hex_frame(pen: &Pen, at: Pos2, c: Color32) -> Rect {
  let r = Rect::from_min_size(at, vec2(46.0, 52.0));
  pen.glow_line(&crate::draw::hex_points(r, 0.9), true, c, 0.55);
  pen.hex_line(r, 0.9, 1.0, pen.ink(c));
  pen.hex_line(r, 4.6, 1.0, pen.mix(c, 0.35));
  r
}

/// What an overlay's colours mean (`.k-legend`): its lamp made larger, in its cell; its name; what each of its marks stands for, a tap a part;
/// and what is said of it now.
#[derive(Clone, Copy, Debug)]
pub struct Meaning<'a> {
  pub colour: Color32,
  pub name: &'a str,
  pub parts: &'a [&'a str],
  /// how many letters what is said of it now has, for the lines it takes
  pub now: usize,
}

/// Where the parts of a meaning lie.
#[derive(Clone, Debug)]
pub struct MeaningParts {
  /// where its lamp's pictogram goes: 24 square in its cell
  pub lamp: Rect,
  /// each part's words
  pub words: Vec<Rect>,
  /// the line of what is said of it now
  pub now: Rect,
}

impl Meaning<'_> {
  const LEFT: f32 = 46.0 + 12.0 + 14.0;
  /// A line of what is said of it now.
  const LINE: f32 = 13.5;

  /// How high what is said of it now is in `w`: two lines at the least, so that it seldom changes.
  fn now_high(&self, w: f32) -> f32 {
    // (a caption's letter is 4.9 wide among many, and a line ends at a word)
    let letters = ((w - Self::LEFT) / 4.9 * 0.94).max(8.0);
    Self::LINE * (self.now as f32 / letters).ceil().clamp(2.0, 6.0)
  }

  fn wrapped(&self, p: &Painter, w: f32) -> Vec<(std::sync::Arc<egui::Galley>, f32)> {
    self.parts.iter().map(|t| line::wrap(p, 15.0, theme::job(t, face::body(), Ink::ink2()), w - Self::LEFT, 6)).collect()
  }

  pub fn high(&self, p: &Painter, w: f32) -> f32 {
    let parts: f32 = self.wrapped(p, w).iter().map(|(_, h)| h + 4.0).sum();
    (18.0 + parts + self.now_high(w)).max(52.0).ceil()
  }

  pub fn show(&self, ui: &Ui, r: Rect) -> MeaningParts {
    let pen = Pen::of(ui);
    let cell = hex_frame(&pen, r.min, self.colour);
    let x = r.min.x + Self::LEFT;
    pen.text_in(x, Align::Min, (r.min.y + 9.0, 18.0), theme::job(self.name, face::label600(), Ink::ink()), r.max.x - x);
    crate::said(ui, Rect::from_min_size(r.min, vec2(r.width(), 18.0)), self.name);
    let wire = pen.mix(self.colour, 0.7);
    let mut y = r.min.y + 18.0;
    let wx = r.min.x + 46.0 + 12.0 - 10.0 + 11.0;
    let mut words = Vec::new();
    let mut last: Option<f32> = None;
    for (i, (g, h)) in self.wrapped(&pen.p, r.width()).into_iter().enumerate() {
      let mid = y + 7.5;
      if i == 0 {
        // out of the cell's side to the first part
        pen.h(cell.max.x - 1.0, wx, (mid - 0.5).round(), wire);
      }
      if let Some(from) = last {
        pen.v(wx, from, mid, wire);
      }
      pen.dot(pos2(wx + 0.5, (mid - 0.5).round() + 0.5), 2.5, self.colour);
      last = Some(mid);
      pen.p.galley(pos2(x, y), g, Color32::WHITE);
      words.push(Rect::from_min_size(pos2(x, y), vec2(r.max.x - x, h)));
      y += h + 4.0;
    }
    MeaningParts { lamp: Rect::from_center_size(cell.center(), Vec2::splat(24.0)), words, now: Rect::from_min_size(pos2(x, y), vec2(r.max.x - x, self.now_high(r.width()))) }
  }
}

/// The panels that are closed (`.k-shelf`): one more island of the honeycomb, a cell a panel, muted, for they are off.
#[derive(Clone, Copy, Debug)]
pub struct Shelf<'a> {
  /// each panel's name, what a press does, and its icon
  pub of: &'a [(&'a str, &'a str)],
}

impl Shelf<'_> {
  const CELL: f32 = 22.0;
  /// The cells its word takes.
  const WORD: usize = 3;

  pub fn size(n: usize) -> Vec2 {
    vec2((n + Self::WORD) as f32 * Self::CELL, 36.0)
  }

  /// It from `at`: a response a panel.
  pub fn at(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> Vec<Response> {
    let pen = Pen::of(ui);
    let n = self.of.len() + Self::WORD;
    // the outline of a row of cells: up and down over each along its top, and back along its foot
    let q = |x: f32, y: f32| at + vec2(x, y);
    let mut v = vec![q(0.0, 8.0)];
    for k in 0..n {
      let x = k as f32 * Self::CELL;
      v.extend([q(x + 11.0, 2.0), q(x + 22.0, 8.0)]);
    }
    v.push(q(n as f32 * Self::CELL, 28.0));
    for k in (0..n).rev() {
      let x = k as f32 * Self::CELL;
      v.extend([q(x + 11.0, 34.0), q(x, 28.0)]);
    }
    pen.p.add(Shape::closed_line(v, Stroke::new(1.0, pen.mix(Ink::chrome(), 0.6))));
    pen.text(at.x + 12.0, Align::Min, (at.y + 18.0, 12.0), theme::tag_job("closed"));
    let muted = pen.mix(Ink::glow(), 0.46);
    self
      .of
      .iter()
      .enumerate()
      .map(|(i, (name, icon))| {
        let r = Rect::from_min_size(at + vec2((Self::WORD + i) as f32 * Self::CELL + 1.0, 8.0), Vec2::splat(20.0));
        let (resp, under) = touch(ui, r, id_of(ui, name), Sense::click(), &Stand::default());
        named(&resp, Role::Button, &Stand::default(), name);
        let c = if under == Under::Rest { muted } else { Ink::ink() };
        if under != Under::Rest {
          pen.glow(r.shrink(3.0), Ink::holo2(), 0.35);
        }
        pen.icon(icons, icon, r.min + Vec2::splat(2.0), 16.0, c);
        resp
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_rules_states_stand_sixteen_a_row_where_there_is_room_and_fewer_where_there_is_not() {
    assert_eq!((Comb::per(900.0, 32), Comb::size(32, 16)), (16, vec2(495.0, 60.0)));
    assert_eq!(Comb::per(900.0, 2), 2);
    assert_eq!(Comb::per(300.0, 32), 9);
    assert_eq!(Comb::size(2, 2), vec2(60.0, 34.0));
    assert_eq!(Comb::size(256, 16).y, 15.0 * 26.0 + 34.0);
  }

  #[test]
  fn the_states_offered_are_as_high_as_they_are_or_as_there_is_room_for() {
    let states = [State { colour: Color32::RED, picture: None, name: None }; 256];
    let of = |n: usize| States { name: "states", of: &states[..n], used: 1, at: 0, head: ("", ""), foot: ("", &[]) };
    // (the drawing's two rows: 9, a head of 26, 4, 60 of cells, 10, a foot of 28, 9)
    assert_eq!((of(32).high(1000.0), of(2).high(1000.0), of(17).high(1000.0)), (146.0, 120.0, 146.0));
    assert_eq!(of(256).high(1000.0), 146.0 + 14.0 * 26.0);
    let low = of(256).high(300.0);
    assert!(low <= 300.0 && low > 300.0 - 26.0, "{low}");
    assert_eq!(of(256).high(10.0), 120.0, "a row at the least");
  }
}
