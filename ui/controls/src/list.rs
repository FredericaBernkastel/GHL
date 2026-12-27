//! A list that comes up: a menu's, the palette's, a select's, the matches of a name being typed (`.k-list`). It hangs on a bus: a pale line on
//! top with the ruler's ticks, and down its left a wire every row is tapped from.

use egui::{epaint::Shadow, pos2, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};
use std::ops::Range;

use crate::{
  draw::{self, Cut, Tap},
  face, focus_ring, found_text,
  icons::Icons,
  id_of, key_job, line, pen,
  theme::{self, Ink},
  touch, Pen, Stand, Under,
};

/// What stands before a row's words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pic<'a> {
  /// one of the kit's icons
  Icon(&'a str),
  /// a pictogram of its own: its key and its drawing
  Svg(&'a str, &'a str),
}

impl Pic<'_> {
  /// It `side` points a side, its upper left corner at `at`.
  pub fn draw(&self, pen: &Pen, icons: &mut Icons, at: Pos2, side: f32, tint: Color32) {
    match self {
      Pic::Icon(name) => pen.icon(icons, name, at, side, tint),
      Pic::Svg(key, svg) => {
        if let Some(t) = icons.get_svg(pen.p.ctx(), key, svg, side) {
          t.paint(&pen.p, Rect::from_min_size(at, Vec2::splat(side)), pen.ink(tint));
        }
      }
    }
  }
}

/// A row of a list.
#[derive(Clone, Copy, Debug, Default)]
pub struct Row<'a> {
  pub words: &'a str,
  /// what of the words was found
  pub lit: &'a [Range<usize>],
  /// after them, fainter: more of what it is
  pub note: Option<&'a str>,
  pub pic: Option<Pic<'a>>,
  /// where it is from, in capitals
  pub tag: Option<&'a str>,
  pub key: Option<&'a str>,
  /// whether its tap has a contact in it, and how that stands
  pub tap: Tap,
  /// why it cannot be taken now, where it cannot
  pub off: Option<&'a str>,
  /// a path, a file's name
  pub mono: bool,
}

/// How large a list's rows are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
  /// 24 high, icons of 16, the body's words: a menu, a select
  Small,
  /// 30 high, icons of 20, the label's words: the palette
  Large,
}

/// A list, opened.
#[derive(Clone, Copy, Debug)]
pub struct List<'a> {
  name: &'a str,
  rows: &'a [Row<'a>],
  size: Size,
  role: Role,
  /// the row the keys are on
  on: Option<usize>,
  /// the first row shown, of so many
  from: usize,
  most: usize,
  /// a line at its head: what a value is asked for, and what it takes
  head: Option<(&'a str, &'a str)>,
  /// and at its foot: how many there are, and the keys it answers to
  foot: Option<(&'a str, &'a [(&'a str, &'a str)])>,
}

pub(crate) const PAD: f32 = 9.0;
pub(crate) const HEAD: f32 = 26.0;
pub(crate) const FOOT: f32 = 37.0;
/// From the list's left edge to its wire, and to where its rows begin.
pub(crate) const WIRE: f32 = 11.0;
const ROWS: f32 = 31.0;

/// The plate a list is on (`.k-list`), in `r`: its pen, and the colour of its wire.
pub(crate) fn plate(ui: &Ui, name: &str, r: Rect) -> (Pen, Color32) {
  let plate = draw::pop();
  let cut = Cut::br(PAD);
  ui.painter().add(Shadow { offset: [0, 10], blur: 44, spread: 0, color: Color32::from_black_alpha(230) }.as_shape(r.shrink2(vec2(6.0, 6.0)), 0.0));
  let pen = Pen::on(ui.painter().clone(), plate);
  pen.cut(r, cut, plate);
  // (nothing under it takes the pointer)
  ui.interact(r, id_of(ui, name).with("plate"), Sense::click_and_drag());
  let edge = pen.mix(Ink::chrome2(), 0.38);
  pen.edge(r, cut, edge);
  let wire = pen.mix(Ink::chrome2(), 0.65);
  pen.ticks(r.min.x + WIRE, r.max.x - 1.0, r.min.y + 1.0, 8.0, 3.0, wire);
  pen.h(r.min.x, r.max.x, r.min.y, Ink::glow());
  (pen, wire)
}

/// The line at a list's head, from `y`: what a value is asked for, and what it takes.
pub(crate) fn headed(ui: &Ui, pen: &Pen, r: Rect, y: f32, (what, takes): (&str, &str)) {
  let mid = y + 3.0 + 7.5;
  let x = pen.text(r.min.x + 40.0, Align::Min, (mid, 15.0), theme::job(what, face::body600(), Ink::ink())).max.x + 9.0;
  pen.text_in(x, Align::Min, (mid, 15.0), theme::job(takes, face::body(), Ink::ink3()), r.max.x - 16.0 - x);
  crate::said(ui, Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), HEAD)), &format!("{what}: {takes}"));
}

/// And at its foot: `n`, as far as there is room for it, and the keys it answers to.
pub(crate) fn footed(pen: &Pen, r: Rect, n: &str, keys: &[(&str, &str)]) {
  let top = r.max.y - 28.0;
  pen.h(r.min.x, r.max.x, top, pen.mix(Ink::chrome2(), 0.3));
  let mid = top + 14.5;
  let mut x = r.max.x - 24.0;
  for (k, says) in keys.iter().rev() {
    x = pen.text(x, Align::Max, (mid, 10.0), theme::job(says, face::cap(), Ink::ink2())).min.x - 3.0;
    x = pen.text(x, Align::Max, (mid, 10.0), key_job(k, 10.0, false)).min.x - 15.0;
  }
  pen.text_in(r.min.x + 40.0, Align::Min, (mid, 10.0), theme::job(n, face::cap(), Ink::ink3()), x - r.min.x - 40.0);
}

impl<'a> List<'a> {
  pub fn new(name: &'a str, rows: &'a [Row<'a>]) -> Self {
    List { name, rows, size: Size::Small, role: Role::ListBoxOption, on: None, from: 0, most: usize::MAX, head: None, foot: None }
  }
  pub fn size_of(mut self, size: Size) -> Self {
    self.size = size;
    self
  }
  /// What its rows are to a reader of the screen: a menu's, or choices.
  pub fn role(mut self, role: Role) -> Self {
    self.role = role;
    self
  }
  pub fn on(mut self, on: Option<usize>) -> Self {
    self.on = on;
    self
  }
  /// `most` rows of it at once, the one the keys are on among them with the two after it.
  pub fn most(mut self, most: usize) -> Self {
    self.most = most.max(1);
    let after = 2.min(self.most / 3);
    self.from = self.on.map_or(0, |on| (on + 1 + after).saturating_sub(self.most)).min(self.rows.len().saturating_sub(self.most));
    self
  }
  pub fn head(mut self, head: Option<(&'a str, &'a str)>) -> Self {
    self.head = head;
    self
  }
  pub fn foot(mut self, foot: Option<(&'a str, &'a [(&'a str, &'a str)])>) -> Self {
    self.foot = foot;
    self
  }

  /// A row's height.
  pub fn row(&self) -> f32 {
    match self.size {
      Size::Small => 24.0,
      Size::Large => 30.0,
    }
  }
  fn shown(&self) -> usize {
    self.rows.len().min(self.most)
  }
  /// How many rows fit where it can be `high` high.
  pub fn fits(&self, high: f32) -> usize {
    let rest = 2.0 * PAD + self.head.map_or(0.0, |_| HEAD) + self.foot.map_or(0.0, |_| FOOT - PAD);
    ((high - rest) / self.row()).floor().max(1.0) as usize
  }
  /// How high a small one of so many rows is.
  pub fn high_of(rows: usize) -> f32 {
    2.0 * PAD + 24.0 * rows as f32
  }
  pub fn high(&self) -> f32 {
    2.0 * PAD + self.head.map_or(0.0, |_| HEAD) + self.foot.map_or(0.0, |_| FOOT - PAD) + self.row() * self.shown() as f32
  }

  fn fonts(&self) -> (egui::FontId, f32) {
    match self.size {
      Size::Small => (face::body(), 16.0),
      Size::Large => (face::label(), 20.0),
    }
  }
  fn note(r: &Row) -> Option<String> {
    match (r.off, r.note) {
      (Some(why), _) => Some(why.to_string()),
      (_, Some(n)) => Some(n.to_string()),
      _ => None,
    }
  }

  /// How large it is by itself: as wide as its widest row, and no narrower than `least`.
  pub fn size(&self, p: &Painter, least: f32) -> Vec2 {
    let (font, side) = self.fonts();
    let w = self
      .rows
      .iter()
      .map(|r| {
        let words = if r.mono { face::plain(r.words, face::mono(), Color32::WHITE) } else { theme::job(r.words, font.clone(), Color32::WHITE) };
        let note = Self::note(r).map_or(0.0, |n| 8.0 + line::width(p, &theme::job(&n, face::cap(), Color32::WHITE)));
        let key = r.key.map_or(0.0, |k| 24.0 + line::width(p, &key_job(k, 10.0, false)));
        let tag = r.tag.map_or(0.0, |t| 24.0 + line::width(p, &theme::tag_job(t)));
        ROWS + 8.0 + r.pic.map_or(0.0, |_| side + 8.0) + line::width(p, &words) + note + key + tag + 16.0
      })
      .fold(least.max(150.0), f32::max);
    vec2(w.ceil(), self.high())
  }

  /// It in `r`: a response each of the rows shown, with its place among all of them.
  pub fn show(self, ui: &Ui, icons: &mut Icons, r: Rect) -> Vec<(usize, Response)> {
    let (pen, wire) = plate(ui, self.name, r);
    let mut y = r.min.y + PAD;
    if let Some(head) = self.head {
      headed(ui, &pen, r, y, head);
      y += HEAD;
    }
    let row = self.row();
    let shown = self.shown();
    if shown > 0 {
      pen.v(r.min.x + WIRE, r.min.y, y + row * (shown as f32 - 0.5) + 1.0, wire);
    }
    let (font, side) = self.fonts();
    let keyed = self.rows.iter().any(|r| r.key.is_some());
    let mut out = Vec::with_capacity(shown);
    for (i, l) in self.rows.iter().enumerate().skip(self.from).take(shown) {
      let zone = Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), row));
      y += row;
      let stand = Stand::default().off(l.off);
      let (resp, under) = touch(ui, zone, id_of(ui, self.name).with(i), Sense::click(), &stand);
      let (able, closed) = (l.off.is_none(), l.tap == Tap::Closed);
      let role = self.role;
      resp.widget_info(|| if l.tap == Tap::Plain { WidgetInfo::labeled(role, able, l.words) } else { WidgetInfo::selected(role, able, closed, l.words) });
      let on = self.on == Some(i) || under != Under::Rest;
      let mid = zone.center().y;
      let mut over = pen.clone();
      if on {
        let hand = Rect::from_min_max(pos2(r.min.x + ROWS, zone.min.y + 1.0), pos2(r.max.x - 5.0, zone.max.y - 1.0));
        pen.falloff(hand, Ink::chrome(), 0.45, 0.12);
        pen.brackets(hand, 4.0, Ink::glow());
        over.on = pen.mix(Ink::chrome(), 0.3);
      }
      let (tap, c) = match (l.off.is_some(), l.tap) {
        (true, _) => (Tap::Out, wire),
        (_, Tap::Closed) => (Tap::Closed, Ink::hot()),
        (_, t) => (t, if on { Ink::glow() } else { wire }),
      };
      if tap == Tap::Closed {
        pen.glow(Rect::from_min_max(pos2(r.min.x + WIRE, mid - 0.5), pos2(r.min.x + ROWS, mid + 0.5)), c, 0.6);
      }
      pen.tap(r.min.x + WIRE, mid, tap, c);
      let ink = if able { Ink::ink() } else { Ink::ink3() };
      let mut x = r.min.x + ROWS + 8.0;
      if let Some(pic) = l.pic {
        let tint = if !able {
          Ink::ink3()
        } else if on {
          Ink::glow()
        } else {
          Ink::holo2()
        };
        let at = pos2(x, (mid - side / 2.0).round());
        pic.draw(&over, icons, at, side, tint);
        x += side + 8.0;
      }
      // from the right: its key, where it is from
      let mut end = r.max.x - 16.0;
      if let Some(k) = l.key {
        let mut job = key_job(k, 10.0, false);
        if !able {
          // (the letters; the brackets are as faint already)
          job.sections[1].format.color = Ink::ink3();
        }
        let at = over.text(end, Align::Max, (mid, 10.0), job).min.x;
        end = at - 14.0;
      }
      if let Some(t) = l.tag {
        // (where some have keys the palette's tags stand in a column of their own, before the longest)
        let right = if self.size == Size::Large && keyed { end.min(r.max.x - 16.0 - 86.0 - 9.0) } else { end };
        end = over.text_in(right, Align::Max, (mid, 12.0), theme::tag_job(t), r.width() / 3.0).0.min.x - 14.0;
      }
      // why it cannot be chosen is written whole where it can be: the words give way to it, down to half of what there is
      let note = Self::note(l).map(|n| theme::job(&n, face::cap(), Ink::ink3()));
      let right = end;
      let end = right - note.as_ref().map_or(0.0, |n| (over.width(n) + 9.0).min((right - x) / 2.0));
      let end = if l.mono {
        let c = match (able, on) {
          (false, _) => Ink::ink3(),
          (_, true) => Ink::ink(),
          _ => Ink::holo2(),
        };
        over.text_in(x, Align::Min, (mid, 14.0), face::plain(l.words, face::mono(), c), end - x).0.max.x
      } else {
        found_text(&over, x, (mid, font.size * 1.2), l.words, font.clone(), ink, l.lit, end - x).0.max.x
      }
      .max(x);
      if let Some(n) = note {
        over.text_in(end + 8.0, Align::Min, (mid, 10.0), n, right - end - 8.0);
      }
      out.push((i, resp));
    }
    if shown < self.rows.len() {
      // (how much of it there is, and where the part shown lies in it)
      let track = Rect::from_min_max(pos2(r.max.x - 5.0, y - row * shown as f32), pos2(r.max.x, y));
      let k = |n: usize| n as f32 / self.rows.len() as f32 * track.height();
      pen.rect(Rect::from_min_size(pos2(r.max.x - 4.0, track.min.y + k(self.from)), vec2(3.0, k(shown))), pen.mix(Ink::chrome2(), 0.55));
    }
    if let Some((n, keys)) = self.foot {
      footed(&pen, r, n, keys);
    }
    out
  }
}

/// A choice of one among many, closed (`.k-select`): what is chosen, which of how many it is, and a chevron in a cell of its own. A press asks
/// for its list; while that is typed into, the field takes its place ([`crate::Field`]).
#[derive(Clone, Copy, Debug)]
pub struct Select<'a> {
  name: &'a str,
  now: &'a str,
  of: (usize, usize),
  open: bool,
  stand: Stand<'a>,
}

impl<'a> Select<'a> {
  pub const HIGH: f32 = 23.0;

  /// `of`: the place of what is chosen among them, from 0, and how many there are.
  pub fn new(name: &'a str, now: &'a str, of: (usize, usize)) -> Self {
    Select { name, now, of, open: false, stand: Stand::default() }
  }
  pub fn open(mut self, open: bool) -> Self {
    self.open = open;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  fn count(&self) -> String {
    format!("{}/{}", self.of.0 + 1, self.of.1)
  }
  pub fn size(&self, p: &Painter, least: f32) -> Vec2 {
    let w = line::width(p, &theme::job(self.now, face::body(), Color32::WHITE)) + line::width(p, &face::plain(&self.count(), face::num(10.0), Color32::WHITE));
    vec2((10.0 + w + 10.0 + 20.0 + 12.0 + 7.0).max(least).ceil(), Self::HIGH)
  }

  pub fn show(self, ui: &Ui, icons: &mut Icons, r: Rect) -> Response {
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let able = self.stand.off.is_none();
    let (now, name) = (self.now, self.name);
    resp.widget_info(|| {
      let mut w = WidgetInfo::labeled(Role::ComboBox, able, name);
      w.current_text_value = Some(now.to_string());
      w
    });
    let pen = pen(ui, &self.stand);
    let cut = Cut::tr(6.0);
    let over = under != Under::Rest || self.open;
    let fill = pen.at(Ink::chrome(), if over { "--k-s4" } else { "--k-s3" });
    pen.cut(r, cut, fill);
    let on = pen.over(fill);
    let mid = r.center().y;
    on.icon(icons, "chevron-down", pos2(r.max.x - 19.0, mid - 6.0), 12.0, if over { Ink::ink2() } else { Ink::ink3() });
    on.v(r.max.x - 26.0, r.min.y + 5.0, r.min.y + 18.0, on.mix(Ink::chrome2(), 0.3));
    let end = on.text(r.max.x - 39.0, Align::Max, (mid, 10.0), face::plain(&self.count(), face::num(10.0), Ink::ink3())).min.x - 10.0;
    let ink = if self.stand.changed { Ink::hot() } else { Ink::ink() };
    on.text_in(r.min.x + 10.0, Align::Min, (mid, 12.0), theme::job(self.now, face::body(), ink), end - r.min.x - 10.0);
    if self.stand.focus {
      focus_ring(&pen, r, cut);
    }
    resp
  }
}

/// A menu's title (`.k-menu > span`), 28 high from `at`: while its menu is open, on a fill, and under the pointer on a fainter one. How wide it is.
pub fn menu_title(ui: &Ui, at: Pos2, name: &str, open: bool) -> (Rect, Response) {
  let font = face::label();
  let w = line::width(ui.painter(), &face::plain(name, font.clone(), Color32::WHITE)) + 20.0;
  let r = Rect::from_min_size(at, vec2(w, 28.0));
  let (resp, under) = touch(ui, r, id_of(ui, name).with("menu"), Sense::click(), &Stand::default());
  resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
  let pen = Pen::of(ui);
  let over = under != Under::Rest;
  if open || over {
    pen.rect(r, pen.at(Ink::chrome(), if open { "--k-s4" } else { "--k-s3" }));
  }
  pen.text(r.min.x + 10.0, Align::Min, (r.center().y, font.size), face::plain(name, font, if open || over { Ink::glow() } else { Ink::ink() }));
  (r, resp)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_long_list_shows_the_part_the_keys_are_in() {
    let rows = vec![Row::default(); 20];
    let at = |on: usize| List::new("a list", &rows).on(Some(on)).most(8).from;
    assert_eq!([at(0), at(5), at(6), at(19)], [0, 0, 1, 12]);
    let l = List::new("a list", &rows).size_of(Size::Large).foot(Some(("20", &[])));
    let n = l.fits(300.0);
    assert!(l.most(n).high() <= 300.0 && l.most(n + 1).high() > 300.0, "as many as fit, and no more");
  }
}
