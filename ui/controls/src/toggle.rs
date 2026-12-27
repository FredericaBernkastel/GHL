//! What is on or off, and one of a few: a breaker, a cell of the honeycomb, keys side by side, a selector switch.

use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::{
  draw::between,
  face, focus_round,
  icons::Icons,
  id_of, line, pen,
  theme::{self, Ink},
  touch,
  wire::{hidden, Blade, Board, Goes, EDGE, TURN},
  Pen, Stand, Under,
};

/// A switch (`.k-switch`): a breaker through two holes of the page, its wires under it. On, it is closed and carries.
#[derive(Clone, Copy, Debug)]
pub struct Switch<'a> {
  name: &'a str,
  on: bool,
  hangs: bool,
  feeds: bool,
  stand: Stand<'a>,
}

/// How far a breaker's blade is lifted, in degrees: at rest, under the pointer, pressed.
const LIFTED: [f32; 3] = [28.0, 16.0, 6.0];

/// The colour of an open breaker and of one that carries, as the pointer finds them; and how its blade stands.
fn stands(pen: &Pen, on: bool, hot: Color32, under: Under) -> (Color32, Blade) {
  let by = LIFTED[under as usize];
  match (on, under) {
    (true, Under::Rest) => (pen.ink(hot), Blade::Closed),
    (true, Under::Over) => (pen.ink(between(Color32::WHITE, 0.35, hot)), Blade::Closed),
    (true, Under::Down) => (pen.ink(between(Color32::WHITE, 0.35, hot)), Blade::Lifted(by)),
    (false, Under::Rest) => (pen.mix(Ink::chrome2(), 0.9), Blade::Lifted(by)),
    (false, _) => (pen.ink(Ink::glow()), Blade::Lifted(by)),
  }
}

impl<'a> Switch<'a> {
  pub const SIZE: Vec2 = vec2(67.0, 20.0);
  /// Its two holes, from its upper left corner: a wire from another setting comes up at the first, one to others goes down at the second.
  pub const HOLES: [Vec2; 2] = [vec2(21.5, 10.5), vec2(45.5, 10.5)];

  pub fn new(name: &'a str, on: bool) -> Self {
    Switch { name, on, hangs: false, feeds: false, stand: Stand::default() }
  }
  /// Another setting's wire comes up at its first hole, and is drawn by whoever draws both ([`crate::wire::feed`]).
  pub fn hangs(mut self, hangs: bool) -> Self {
    self.hangs = hangs;
    self
  }
  /// Its own goes on from the second to others.
  pub fn feeds(mut self, feeds: bool) -> Self {
    self.feeds = feeds;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  /// It, its upper left corner at `at`: a press asks for the other way.
  pub fn at(self, ui: &Ui, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, Self::SIZE);
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let able = self.stand.off.is_none();
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, able, self.on, self.name));
    let pen = pen(ui, &self.stand);
    let [a, b] = Self::HOLES.map(|v| at + v);
    let wire = if self.on { Ink::hot() } else { Ink::chrome2() };
    if !self.hangs {
      hidden(&pen, &[pos2(a.x - EDGE, a.y), pos2(r.min.x, a.y)], Goes::Up, Goes::Down, wire);
    }
    if !self.feeds {
      hidden(&pen, &[pos2(b.x + EDGE, b.y), pos2(r.max.x, b.y)], Goes::Up, Goes::Down, wire);
    }
    let (ink, blade) = stands(&pen, self.on, Ink::hot(), under);
    Board::PAGE.breaker(&pen, a, b, blade, ink);
    if self.stand.focus {
      focus_round(&pen, r, 3.0);
    }
    resp
  }
}

/// How far a check is on: of a group, some of it can be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum On {
  #[default]
  No,
  Some,
  Yes,
}

impl From<bool> for On {
  fn from(b: bool) -> On {
    if b {
      On::Yes
    } else {
      On::No
    }
  }
}

/// A check and its words (`.k-check`, `.k-pick`): a cell of the console's honeycomb, its core full where it is on.
#[derive(Clone, Copy, Debug)]
pub struct Check<'a> {
  name: &'a str,
  words: &'a str,
  on: On,
  stand: Stand<'a>,
}

const CELL: Vec2 = vec2(14.0, 16.0);

impl<'a> Check<'a> {
  /// `words`: what stands beside it, or nothing.
  pub fn new(name: &'a str, words: &'a str, on: impl Into<On>) -> Self {
    Check { name, words, on: on.into(), stand: Stand::default() }
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  pub fn size(&self, p: &Painter) -> Vec2 {
    let w = if self.words.is_empty() { 0.0 } else { 7.0 + line::width(p, &theme::job(self.words, face::body(), Color32::WHITE)) };
    vec2((CELL.x + w).ceil(), CELL.y)
  }

  pub fn at(self, ui: &Ui, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, self.size(ui.painter()));
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let able = self.stand.off.is_none();
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, able, self.on == On::Yes, self.name));
    let pen = pen(ui, &self.stand);
    let over = under != Under::Rest;
    let cell = Rect::from_min_size(at, CELL);
    if self.on == On::Yes && able {
      pen.glow(cell.shrink(2.0), Ink::hot(), 0.6);
    }
    let line_ink = match (self.on, over) {
      (On::No, true) => Ink::glow(),
      (On::No, false) => theme::over(theme::at(Ink::chrome2(), 0.9), pen.on),
      (_, true) => Color32::WHITE,
      _ => Ink::hot(),
    };
    pen.hex(cell, 0.6, pen.on);
    let core = cell.shrink(3.0);
    match self.on {
      On::Yes => pen.hex(core, 0.0, pen.ink(Ink::hot())),
      On::No => pen.hex(core, 0.0, pen.at(Ink::chrome(), "--k-s3")),
      On::Some => {
        pen.hex(core, 0.0, pen.at(Ink::chrome(), "--k-s3"));
        pen.rect(Rect::from_center_size(core.center(), vec2(core.width(), 3.0)), pen.ink(Ink::hot()));
      }
    }
    pen.hex_line(cell, 0.6, 1.2, pen.ink(line_ink));
    if !self.words.is_empty() {
      let ink = if self.on != On::No || over { Ink::ink() } else { Ink::ink2() };
      pen.text(at.x + CELL.x + 7.0, Align::Min, (cell.center().y, 14.4), theme::job(self.words, face::body(), ink));
    }
    if self.stand.focus {
      focus_round(&pen, r, 3.0);
    }
    resp
  }
}

/// A choice among a few: its words, an icon or the mark of what is changed before them, a count after them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Choice<'a> {
  pub words: &'a str,
  pub icon: Option<&'a str>,
  pub changed: bool,
  pub count: Option<&'a str>,
}

impl<'a> From<&'a str> for Choice<'a> {
  fn from(words: &'a str) -> Self {
    Choice { words, ..Default::default() }
  }
}

/// A few choices side by side (`.k-seg`), their ends aslant: the chosen one warm.
#[derive(Clone, Copy, Debug)]
pub struct Seg<'a> {
  name: &'a str,
  of: &'a [Choice<'a>],
  on: usize,
  small: bool,
  stand: Stand<'a>,
  /// for a picture of its states: the choice the pointer is on
  seen: Option<usize>,
}

const SLANT: f32 = 7.0;

impl<'a> Seg<'a> {
  /// `name`: what the choice is of; each choice is named by its words.
  pub fn new(name: &'a str, of: &'a [Choice<'a>], on: usize) -> Self {
    Seg { name, of, on, small: false, stand: Stand::default(), seen: None }
  }
  /// 20 high, its words the caption's.
  pub fn small(mut self) -> Self {
    self.small = true;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  pub fn seen(mut self, i: usize) -> Self {
    self.seen = Some(i);
    self
  }

  fn high(&self) -> f32 {
    if self.small {
      20.0
    } else {
      23.0
    }
  }
  fn font(&self, on: bool) -> egui::FontId {
    match (self.small, on) {
      (true, true) => face::cap(),
      (true, false) => face::cap500(),
      (false, true) => face::body600(),
      (false, false) => face::body(),
    }
  }

  /// Each choice's place, from `at`.
  fn places(&self, p: &Painter, at: Pos2) -> Vec<Rect> {
    let (n, mut x) = (self.of.len(), at.x);
    let pad = if self.small { 9.0 } else { 8.0 };
    let mut v = Vec::with_capacity(n);
    for (i, c) in self.of.iter().enumerate() {
      let mut w = line::width(p, &theme::job(c.words, self.font(i == self.on), Color32::WHITE));
      w += c.icon.map_or(0.0, |_| 14.0 + 6.0) + if c.changed { 7.0 + 6.0 } else { 0.0 };
      w += c.count.map_or(0.0, |t| 6.0 + line::width(p, &theme::job(t, self.font(false), Color32::WHITE)));
      let left = if i == 0 { pad + 3.0 } else { pad + SLANT };
      let right = if i + 1 == n { pad + 4.0 } else { pad + SLANT };
      let r = Rect::from_min_size(pos2(x, at.y), vec2((left + w + right).round(), self.high()));
      x = r.max.x + 3.0 - SLANT;
      v.push(r);
    }
    v
  }

  pub fn size(&self, p: &Painter) -> Vec2 {
    let v = self.places(p, Pos2::ZERO);
    vec2(v.last().map_or(0.0, |r| r.max.x), self.high())
  }

  /// It from `at`: a response a choice.
  pub fn at(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> Vec<Response> {
    let places = self.places(ui.painter(), at);
    let pen = pen(ui, &self.stand);
    let n = self.of.len();
    let id = id_of(ui, self.name);
    let mut out = Vec::with_capacity(n);
    for (i, (c, r)) in self.of.iter().zip(&places).enumerate() {
      let on = i == self.on;
      // (what takes the pointer ends in the middle of the slants, so that no two take it at once)
      let zone = Rect::from_min_max(pos2(if i == 0 { r.min.x } else { r.min.x + 2.0 }, r.min.y), pos2(if i + 1 == n { r.max.x } else { r.max.x - 2.0 }, r.max.y));
      let (resp, mut under) = touch(ui, zone, id.with(i), Sense::click(), &self.stand);
      if self.seen == Some(i) {
        under = Under::Over;
      }
      let (name, able) = (format!("{}: {}", self.name, c.words), self.stand.off.is_none());
      resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, able, on, &name));
      let s = |last: bool| if last { 0.0 } else { SLANT };
      let (l, rt) = (s(i == 0), s(i + 1 == n));
      let mut v = vec![pos2(r.min.x + l, r.min.y)];
      if i + 1 == n {
        v.extend([pos2(r.max.x - 6.0, r.min.y), pos2(r.max.x, r.min.y + 6.0), r.max]);
      } else {
        v.extend([pos2(r.max.x, r.min.y), pos2(r.max.x - rt, r.max.y)]);
      }
      v.push(pos2(r.min.x, r.max.y));
      let fill = match (on, under) {
        (true, Under::Rest) => pen.ink(Ink::hot()),
        (true, Under::Over) => between(Color32::WHITE, 0.18, Ink::hot()),
        (true, Under::Down) => between(Color32::BLACK, 0.18, Ink::hot()),
        (false, Under::Rest) => pen.mix(Ink::chrome(), 0.18),
        (false, _) => pen.mix(Ink::chrome(), 0.4),
      };
      pen.poly(v, fill);
      let over = pen.over(fill);
      let ink = match (on, under) {
        (true, _) => Ink::bg(),
        (false, Under::Rest) => Ink::ink2(),
        _ => Ink::ink(),
      };
      let mid = r.center().y;
      let pad = if self.small { 9.0 } else { 8.0 };
      let mut x = r.min.x + if i == 0 { pad + 3.0 } else { pad + SLANT };
      if c.changed {
        crate::changed_mark(&over, pos2(x + 3.5, mid), if on { Ink::bg() } else { Ink::hot() });
        x += 13.0;
      }
      if let Some(icon) = c.icon {
        over.icon(icons, icon, pos2(x, mid - 7.0), 14.0, ink);
        x += 20.0;
      }
      let f = self.font(on);
      x = over.text(x, Align::Min, (mid, f.size), theme::job(c.words, f, ink)).max.x;
      if let Some(t) = c.count {
        let f = self.font(false);
        over.text(x + 6.0, Align::Min, (mid, f.size), theme::job(t, f, ink));
      }
      out.push(resp);
    }
    if self.stand.focus {
      let all = places.iter().fold(Rect::NOTHING, |a, r| a.union(*r));
      focus_round(&pen, all, 3.0);
    }
    out
  }
}

/// A choice of a selector: its words, what it does under them, the colour its wire has where the choice is one, and why it cannot be chosen
/// now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Way<'a> {
  pub words: &'a str,
  pub about: Option<&'a str>,
  pub colour: Option<Color32>,
  pub off: Option<&'a str>,
}

impl<'a> From<&'a str> for Way<'a> {
  fn from(words: &'a str) -> Self {
    Way { words, ..Default::default() }
  }
}

/// One of a few, all in sight (`.k-selector`): one wire, and as many pairs of holes: it is plugged into one of them. The supply comes from above
/// under the page, lit as far as the one chosen, a tap to each; under the pointer, where the wire would go.
#[derive(Clone, Copy, Debug)]
pub struct Selector<'a> {
  name: &'a str,
  of: &'a [Way<'a>],
  on: usize,
  pitch: f32,
  stand: Stand<'a>,
  seen: Option<usize>,
}

/// Where a way's holes lie, whether it is the one chosen, and what is drawn of it.
struct Drawn {
  a: Pos2,
  b: Pos2,
  on: bool,
  under: Under,
  able: bool,
  hot: Color32,
  own: bool,
}

/// A way of a selector: its tap, its tail, its holes and the blade; and the ink of its words.
fn way(pen: &Pen, d: &Drawn, supply: &[Pos2], tail: Pos2) -> Color32 {
  let u = (d.b - d.a).normalized() * EDGE;
  let pen = if d.able || d.on { pen.clone() } else { pen.clone().faded(0.5) };
  let wire = if d.on || d.own { d.hot } else { Ink::chrome2() };
  let mut path = supply.to_vec();
  path.push(d.a - u);
  hidden(&pen, &path, Goes::On, Goes::Up, wire);
  hidden(&pen, &[d.b + u, tail], Goes::Up, Goes::Down, wire);
  let (ink, blade, words) = match (d.on, d.able, d.under) {
    (true, ..) => (pen.ink(d.hot), Blade::Closed, Ink::ink()),
    (_, false, _) => (pen.mix(Ink::chrome2(), 0.9), Blade::Gone, Ink::ink3()),
    (_, _, Under::Rest) => (pen.mix(wire, 0.9), Blade::Gone, Ink::ink2()),
    _ => (pen.ink(Ink::glow()), Blade::Asked(pen.mix(d.hot, 0.6)), Ink::glow()),
  };
  Board::PAGE.breaker(&pen, d.a, d.b, blade, ink);
  words
}

impl<'a> Selector<'a> {
  /// From its left: the supply, the two holes of a way, where the wire on from them is out of sight, and its words.
  const X: [f32; 5] = [4.5, 28.5, 52.5, 72.0, 78.0];

  pub fn new(name: &'a str, of: &'a [Way<'a>], on: usize) -> Self {
    let pitch = if of.iter().any(|w| w.about.is_some()) { 38.0 } else { 24.0 };
    Selector { name, of, on, pitch, stand: Stand::default(), seen: None }
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  pub fn seen(mut self, i: usize) -> Self {
    self.seen = Some(i);
    self
  }

  /// The two holes of a way, from its upper left corner.
  fn holes(&self, i: usize) -> [Vec2; 2] {
    let y = (i as f32 + 0.5) * self.pitch + 0.5;
    [vec2(Self::X[1], y), vec2(Self::X[2], y)]
  }

  pub fn size(&self, p: &Painter) -> Vec2 {
    let words = self
      .of
      .iter()
      .map(|w| {
        let a = line::width(p, &theme::job(w.words, face::body(), Color32::WHITE));
        a.max(w.about.map_or(0.0, |t| line::width(p, &theme::job(t, face::cap500(), Color32::WHITE))))
      })
      .fold(0.0, f32::max);
    vec2((Self::X[4] + words).ceil(), self.pitch * self.of.len() as f32)
  }

  /// It from `at`: a response a choice, its row the place.
  pub fn at(self, ui: &Ui, at: Pos2) -> Vec<Response> {
    let size = self.size(ui.painter());
    let pen = pen(ui, &self.stand);
    let id = id_of(ui, self.name);
    let n = self.of.len();
    let bus = at.x + Self::X[0];
    let y = |i: usize| at.y + self.holes(i)[0].y;
    if self.on + 1 < n {
      hidden(&pen, &[pos2(bus, y(self.on) - TURN), pos2(bus, y(n - 1) - TURN)], Goes::On, Goes::On, Ink::chrome2());
    }
    let mut out = Vec::with_capacity(n);
    for (i, w) in self.of.iter().enumerate() {
      let row = Rect::from_min_size(pos2(at.x, at.y + i as f32 * self.pitch), vec2(size.x, self.pitch));
      let stand = Stand { off: self.stand.off.or(w.off), ..self.stand };
      let (resp, mut under) = touch(ui, row, id.with(i), Sense::click(), &stand);
      if self.seen == Some(i) {
        under = Under::Over;
      }
      let on = i == self.on;
      let (name, able) = (format!("{}: {}", self.name, w.words), stand.off.is_none());
      resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, able, on, &name));
      let [a, b] = self.holes(i).map(|v| at + v);
      let d = Drawn { a, b, on, under, able: w.off.is_none(), hot: w.colour.unwrap_or(Ink::hot()), own: w.colour.is_some() };
      let tap = [pos2(bus, at.y), pos2(bus, a.y - TURN), pos2(bus + TURN, a.y)];
      let words = way(&pen, &d, if on { &tap } else { &tap[1..] }, pos2(at.x + Self::X[3], a.y));
      let (x, mid) = (at.x + Self::X[4], row.center().y);
      match w.about {
        None => drop(pen.text(x, Align::Min, (mid, 14.4), theme::job(w.words, face::body(), words))),
        Some(t) => {
          pen.text(x, Align::Min, (mid - 7.0, 14.4), theme::job(w.words, face::body(), words));
          pen.text(x, Align::Min, (mid + 7.0, 12.0), theme::job(t, face::cap500(), Ink::ink3()));
        }
      }
      out.push(resp);
    }
    if self.stand.focus {
      focus_round(&pen, Rect::from_min_size(at, size), 5.0);
    }
    out
  }
}

/// Choices in an order, with short names, in a row (`.k-selector.is-row`): the same, its supply along the top and the ways down from it.
#[derive(Clone, Copy, Debug)]
pub struct Taps<'a> {
  name: &'a str,
  of: &'a [Way<'a>],
  on: usize,
  wide: f32,
  unit: &'a str,
  stand: Stand<'a>,
  seen: Option<usize>,
}

impl<'a> Taps<'a> {
  /// From its top: the supply, the two holes of a way, where the wire on from them is out of sight, and the middle of its words.
  const Y: [f32; 5] = [3.5, 15.5, 31.5, 41.0, 49.0];
  pub const HIGH: f32 = 57.0;
  /// The middle of its words, for what is written beside them.
  pub const WORDS: f32 = Self::Y[4];

  /// `wide`: from one choice to the next.
  pub fn new(name: &'a str, of: &'a [Way<'a>], on: usize, wide: f32) -> Self {
    Taps { name, of, on, wide, unit: "", stand: Stand::default(), seen: None }
  }
  /// What the short names count, said to a reader of the screen with each.
  pub fn unit(mut self, unit: &'a str) -> Self {
    self.unit = unit;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  pub fn seen(mut self, i: usize) -> Self {
    self.seen = Some(i);
    self
  }
  pub fn size(&self) -> Vec2 {
    vec2(13.0 + self.wide * self.of.len() as f32, Self::HIGH)
  }

  pub fn at(self, ui: &Ui, at: Pos2) -> Vec<Response> {
    let pen = pen(ui, &self.stand);
    let id = id_of(ui, self.name);
    let n = self.of.len();
    let x = |i: usize| at.x + 12.0 + (self.wide * (i as f32 + 0.5)).round() + 0.5;
    let bus = at.y + Self::Y[0];
    if self.on + 1 < n {
      hidden(&pen, &[pos2(x(self.on) - TURN, bus), pos2(x(n - 1) - TURN, bus)], Goes::On, Goes::On, Ink::chrome2());
    }
    let mut out = Vec::with_capacity(n);
    for (i, w) in self.of.iter().enumerate() {
      let zone = Rect::from_min_size(pos2(x(i) - self.wide / 2.0, at.y), vec2(self.wide, Self::HIGH));
      let stand = Stand { off: self.stand.off.or(w.off), ..self.stand };
      let (resp, mut under) = touch(ui, zone, id.with(i), Sense::click(), &stand);
      if self.seen == Some(i) {
        under = Under::Over;
      }
      let on = i == self.on;
      let (name, able) = (format!("{}: {} {}", self.name, w.words, self.unit), stand.off.is_none());
      resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, able, on, name.trim_end()));
      let (a, b) = (pos2(x(i), at.y + Self::Y[1]), pos2(x(i), at.y + Self::Y[2]));
      let d = Drawn { a, b, on, under, able: w.off.is_none(), hot: w.colour.unwrap_or(Ink::hot()), own: w.colour.is_some() };
      let tap = [pos2(at.x, bus), pos2(a.x - TURN, bus), pos2(a.x, bus + TURN)];
      let words = way(&pen, &d, if on { &tap } else { &tap[1..] }, pos2(a.x, at.y + Self::Y[3]));
      pen.text(a.x, Align::Center, (at.y + Self::Y[4], 14.4), theme::job(w.words, face::body(), words));
      out.push(resp);
    }
    if self.stand.focus {
      focus_round(&pen, Rect::from_min_size(at, self.size()), 5.0);
    }
    out
  }
}

/// Two things that want one (`.k-over`): a change-over switch, its blade in the hole of the one that has it, the way it would go to the other in
/// dashes. From where the thing they want ends to the end of its words, 58 high about `mid`.
pub fn change_over(pen: &Pen, x: f32, mid: f32, has: &str, wants: &str) {
  let (hot, idle) = (Ink::hot(), pen.mix(Ink::chrome2(), 0.9));
  let mid = mid.floor() + 0.5;
  let (a, up, low) = (pos2(x.floor() + 33.5, mid), pos2(x.floor() + 76.5, mid - 16.0), pos2(x.floor() + 76.5, mid + 16.0));
  hidden(pen, &[pos2(x, mid), pos2(a.x - EDGE, mid)], Goes::On, Goes::Up, hot);
  Board::PAGE.hole(pen, low, idle);
  let (way, u) = (a.distance(low) - 2.0 * (EDGE + 1.0), (low - a).normalized());
  let mut at = 0.0;
  while at < way {
    let q = |k: f32| a + u * (EDGE + 1.0 + k);
    pen.line(q(at), q((at + 2.0).min(way)), pen.mix(hot, 0.75));
    at += 5.0;
  }
  Board::PAGE.breaker(pen, a, up, Blade::Closed, hot);
  for (q, wire, ink, words) in [(up, hot, Ink::ink(), has), (low, Ink::chrome2(), Ink::ink2(), wants)] {
    hidden(pen, &[pos2(q.x + EDGE, q.y), pos2(q.x + EDGE + 18.0, q.y)], Goes::Up, Goes::Down, wire);
    pen.text(q.x + 28.5, Align::Min, (q.y, 14.4), theme::job(words, face::body600(), ink));
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_selectors_holes_lie_in_their_rows_two_a_way_on_whole_pixels() {
    for (n, about) in [(2, false), (4, false), (3, true)] {
      let ways: Vec<Way> = (0..n).map(|_| Way { words: "a", about: about.then_some("b"), ..Default::default() }).collect();
      let s = Selector::new("a choice", &ways, 0);
      for i in 0..n {
        let [a, b] = s.holes(i);
        assert!(a.y == b.y && a.y.fract() == 0.5 && a.x.fract() == 0.5, "{a:?}, {b:?}");
        assert!((a.y - (i as f32 + 0.5) * s.pitch).abs() <= 0.5, "{n}: way {i} in its row");
      }
    }
  }
}
