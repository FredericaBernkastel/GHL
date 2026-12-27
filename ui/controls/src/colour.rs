//! A colour: its cell and how it is written, and, pressed, the hues as a ring with a needle as the dial is, the plane of the one chosen inside it,
//! its three parts on their scales, and the shipped one beside it (`.k-colour`, `.k-colours`).
//!
//! How a colour is read from what is typed and written, and that a grey keeps the hue it was made with, are egui_component's color picker's; the
//! ring and the plane are the kit's.

use egui::{pos2, vec2, Align, Color32, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo};

use crate::{
  draw::{self, Cut},
  face, focus_ring,
  icons::Icons,
  id_of, line, meter, named, pen,
  theme::{self, Ink},
  touch, Button, Edit, Field, Pen, Stand, Typed, Under,
};

/// A colour by its hue (0 to 360), how strong it is and how bright (0 to 1). A grey has a hue too: the one it was made with, so that it comes
/// back as it is made stronger.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsv {
  pub h: f32,
  pub s: f32,
  pub v: f32,
}

impl Hsv {
  /// Of a colour; one without a hue of its own takes `like`'s.
  pub fn of(c: Color32, like: Hsv) -> Hsv {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|x| x as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d <= 0.0 {
      like.h
    } else if hi == r {
      60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if hi == g {
      60.0 * ((b - r) / d + 2.0)
    } else {
      60.0 * ((r - g) / d + 4.0)
    };
    Hsv { h, s: if hi > 0.0 { d / hi } else { like.s }, v: hi }
  }
  pub fn colour(self) -> Color32 {
    let c = self.v * self.s;
    let h = self.h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
      0 => (c, x, 0.0),
      1 => (x, c, 0.0),
      2 => (0.0, c, x),
      3 => (0.0, x, c),
      4 => (x, 0.0, c),
      _ => (c, 0.0, x),
    };
    let f = |k: f32| ((k + self.v - c).clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(f(r), f(g), f(b))
  }
}

/// A colour as it is written: `#5959FF`.
pub fn written(c: Color32) -> String {
  format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// A colour from how it is written: six digits or three, with or without the `#`; else why it is none.
pub fn read(t: &str) -> Result<Color32, String> {
  let hex = t.trim().trim_start_matches('#');
  if let Some(c) = hex.chars().find(|c| !c.is_ascii_hexdigit()) {
    return Err(format!("\u{201c}{c}\u{201d} is no digit of a colour: 0 to 9, A to F"));
  }
  let wide: String = match hex.len() {
    6 => hex.to_string(),
    3 => hex.chars().flat_map(|c| [c, c]).collect(),
    n => return Err(format!("a colour has 6 digits, and this has {n}")),
  };
  let v = u32::from_str_radix(&wide, 16).map_err(|e| e.to_string())?;
  Ok(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// A colour, closed (`.k-colour`): its cell and how it is written; a press asks for the picker.
#[derive(Clone, Copy, Debug)]
pub struct Colour<'a> {
  name: &'a str,
  now: Color32,
  open: bool,
  stand: Stand<'a>,
}

impl<'a> Colour<'a> {
  pub const HIGH: f32 = 23.0;

  pub fn new(name: &'a str, now: Color32) -> Self {
    Colour { name, now, open: false, stand: Stand::default() }
  }
  pub fn open(mut self, open: bool) -> Self {
    self.open = open;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  pub fn size(&self, p: &Painter) -> Vec2 {
    vec2((6.0 + 14.0 + 7.0 + line::width(p, &face::plain(&written(self.now), face::num(12.0), Color32::WHITE)) + 11.0).ceil(), Self::HIGH)
  }
  pub fn at(self, ui: &Ui, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, self.size(ui.painter()));
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let name = format!("{}: {}", self.name, written(self.now));
    named(&resp, Role::ColorWell, &self.stand, &name);
    let pen = pen(ui, &self.stand);
    let cut = Cut::tr(6.0);
    let fill = pen.at(Ink::chrome(), if self.open || under != Under::Rest { "--k-s4" } else { "--k-s3" });
    pen.cut(r, cut, fill);
    let on = pen.over(fill);
    on.hex(Rect::from_min_size(pos2(r.min.x + 6.0, r.center().y - 8.0), vec2(14.0, 16.0)), 0.0, on.ink(self.now));
    on.text(r.min.x + 27.0, Align::Min, (r.center().y, 12.0), face::plain(&written(self.now), face::num(12.0), if self.stand.changed { Ink::hot() } else { Ink::ink() }));
    if self.stand.focus {
      focus_ring(&pen, r, cut);
    }
    resp
  }
}

/// What a picker hands back.
pub struct Picked {
  /// the colour the pointer asks for, on the ring, in the plane or on a part's scale
  pub to: Option<Hsv>,
  /// the field it is written in
  pub typed: Typed,
  pub back: Response,
}

/// A colour's picker, opened (`.k-colours`).
#[derive(Clone, Copy)]
pub struct Colours<'a> {
  name: &'a str,
  now: Hsv,
  shipped: Color32,
  /// what is written in its cells: the state it is of
  of: &'a str,
  /// what is being typed of it, and whether that is no colour
  text: &'a Edit,
  wrong: bool,
  /// the field has the keys
  typing: bool,
  /// the colour with a meaning that one would come too near to, where it would; and whether words can be read in one
  taken: Option<&'a dyn Fn(Color32) -> Option<Color32>>,
  read: Option<&'a dyn Fn(Color32) -> bool>,
  held: &'a [Held<'a>],
}

/// A line under a picker (`.is-held`): what is held of the colour chosen, how it stands to that, and what it is measured against.
#[derive(Clone, Copy, Debug)]
pub struct Held<'a> {
  /// the colour it is about
  pub of: Option<Color32>,
  pub words: &'a str,
  pub figure: &'a str,
  pub rest: &'a str,
  /// it is not as it has to be
  pub wrong: bool,
}

impl std::fmt::Debug for Colours<'_> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Colours").field("name", &self.name).field("now", &self.now).finish_non_exhaustive()
  }
}

impl<'a> Colours<'a> {
  pub const SIZE: Vec2 = vec2(348.0, 212.0);
  /// What the lines under it take, the first of them with the hairline over it, and each one more.
  const HELD: (f32, f32) = (36.0, 16.0);
  const RING: f32 = 92.0;
  const PLANE: f32 = 104.0;

  pub fn new(name: &'a str, now: Hsv, shipped: Color32, text: &'a Edit) -> Self {
    Colours { name, now, shipped, of: "", text, wrong: false, typing: false, taken: None, read: None, held: &[] }
  }
  /// What is written in its cells: the state it is of.
  pub fn of(mut self, of: &'a str) -> Self {
    self.of = of;
    self
  }
  pub fn wrong(mut self, wrong: bool) -> Self {
    self.wrong = wrong;
    self
  }
  pub fn typing(mut self, typing: bool) -> Self {
    self.typing = typing;
    self
  }
  /// The colour with a meaning that a colour comes too near to: each hue at which the one chosen would is marked in that one's colour.
  pub fn taken(mut self, taken: &'a dyn Fn(Color32) -> Option<Color32>) -> Self {
    self.taken = Some(taken);
    self
  }
  /// Whether words can be read in a colour: where they no longer can, a line runs through the plane.
  pub fn read(mut self, read: &'a dyn Fn(Color32) -> bool) -> Self {
    self.read = Some(read);
    self
  }
  /// What is held of the colour chosen, a line each under it.
  pub fn held(mut self, held: &'a [Held<'a>]) -> Self {
    self.held = held;
    self
  }

  pub fn size(&self) -> Vec2 {
    let (first, more) = Self::HELD;
    let under = if self.held.is_empty() { 0.0 } else { first + more * (self.held.len() - 1) as f32 };
    Self::SIZE + vec2(0.0, under)
  }

  /// It, its upper left corner at `at`.
  pub fn at(self, ui: &mut Ui, icons: &mut Icons, at: Pos2) -> Picked {
    let plate = Rect::from_min_size(at, self.size());
    let r = Rect::from_min_size(at, Self::SIZE);
    let pen = Pen::on(ui.painter().clone(), draw::pop());
    pen.p.add(egui::epaint::Shadow { offset: [0, 10], blur: 44, spread: 0, color: Color32::from_black_alpha(230) }.as_shape(plate.shrink(6.0), 0.0));
    pen.rect(plate, pen.on);
    let id = id_of(ui, self.name);
    ui.interact(plate, id.with("plate"), Sense::click_and_drag());
    pen.edge(plate, Cut::NONE, pen.mix(Ink::chrome2(), 0.38));
    let wire = pen.mix(Ink::chrome2(), 0.6);
    pen.ticks(r.min.x, r.max.x, r.min.y + 1.0, 8.0, 3.0, wire);
    pen.h(r.min.x, r.max.x, r.min.y, Ink::glow());
    let c = pos2(r.min.x + 16.0 + Self::RING, r.min.y + 14.0 + Self::RING);
    let now = self.now;
    let mut to = None;

    // the hues: 72 marks round it, a scale outside them, a needle at the one chosen
    let polar = |rr: f32, deg: f32| c + rr * Vec2::angled((deg - 90.0).to_radians());
    for k in 0..72 {
      let a = 5.0 * k as f32;
      let hue = Hsv { h: a, s: 1.0, v: 1.0 }.colour();
      pen.poly(vec![polar(74.0, a - 2.0), polar(84.0, a - 2.0), polar(84.0, a + 2.0), polar(74.0, a + 2.0)], hue);
    }
    for k in 0..36 {
      let a = 10.0 * k as f32;
      pen.line(polar(87.0, a), polar(if k % 3 == 0 { 93.0 } else { 91.0 }, a), wire);
    }
    // (the hues at which the colour, as strong and as bright as it is, would be taken for another)
    if let Some(taken) = self.taken {
      for k in 0..120 {
        let a = 3.0 * k as f32;
        if let Some(of) = taken(Hsv { h: a, ..now }.colour()) {
          pen.poly(vec![polar(85.0, a - 1.6), polar(89.0, a - 1.6), polar(89.0, a + 1.6), polar(85.0, a + 1.6)], of);
        }
      }
    }
    let plane = Rect::from_center_size(c, Vec2::splat(Self::PLANE));
    let whole = Rect::from_center_size(c, Vec2::splat(2.0 * Self::RING));
    let ring = ui.interact(whole, id.with("hue"), Sense::click_and_drag());
    ring.widget_info(|| WidgetInfo::slider(true, now.h as f64, format!("{}: its hue", self.name)));
    if let Some(q) = ring.interact_pointer_pos().filter(|_| ring.is_pointer_button_down_on() || ring.dragged() || ring.clicked()) {
      let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(q);
      // (held from the ring, the needle follows the pointer wherever it goes)
      if (from - c).length() >= 60.0 {
        let h = ((q - c).angle().to_degrees() + 90.0).rem_euclid(360.0);
        to = Some(Hsv { h, ..now });
      }
    }
    pen.glow_line(&[polar(69.0, now.h), polar(92.0, now.h)], false, Color32::WHITE, 1.2);
    pen.p.line_segment([polar(69.0, now.h), polar(92.0, now.h)], Stroke::new(2.0, Color32::WHITE));

    // the plane of the hue chosen: how strong across, how bright up
    gradient(&pen.p, plane, |s, v| Hsv { h: now.h, s, v }.colour());
    let sv = ui.interact(plane, id.with("plane"), Sense::click_and_drag());
    sv.widget_info(|| WidgetInfo::slider(true, now.s as f64, format!("{}: how strong and how bright", self.name)));
    if let Some(q) = sv.interact_pointer_pos().filter(|_| sv.is_pointer_button_down_on() || sv.dragged() || sv.clicked()) {
      let k = (q - plane.min) / Self::PLANE;
      to = Some(Hsv { h: now.h, s: k.x.clamp(0.0, 1.0), v: 1.0 - k.y.clamp(0.0, 1.0) });
    }
    if let Some(read) = self.read {
      let edge: Vec<Pos2> = (0..53)
        .map(|i| {
          let s = i as f32 / 52.0;
          // (the brighter, the better it is read: half way, again and again, to the least that is)
          let (mut lo, mut hi) = (0.0f32, 1.0f32);
          if !read(Hsv { h: now.h, s, v: 1.0 }.colour()) {
            lo = 1.0;
          }
          for _ in 0..8 {
            let v = (lo + hi) / 2.0;
            if read(Hsv { h: now.h, s, v }.colour()) {
              hi = v;
            } else {
              lo = v;
            }
          }
          plane.min + vec2(s, 1.0 - hi) * Self::PLANE
        })
        .collect();
      pen.p.extend(Shape::dashed_line(&edge, Stroke::new(1.0, Color32::from_white_alpha(179)), 3.0, 3.0));
    }
    let at = plane.min + vec2(now.s, 1.0 - now.v) * Self::PLANE;
    let faint = Color32::from_white_alpha(115);
    pen.v(at.x.clamp(plane.min.x, plane.max.x - 1.0).floor(), plane.min.y, plane.max.y, faint);
    pen.h(plane.min.x, plane.max.x, at.y.clamp(plane.min.y, plane.max.y - 1.0).floor(), faint);
    pen.edge(Rect::from_center_size(pos2(at.x.floor() + 0.5, at.y.floor() + 0.5), Vec2::splat(9.0)), Cut::NONE, Color32::WHITE);

    // beside them: it and the shipped one, its three parts, how it is written, the way back
    let (x0, x1) = (r.max.x - 16.0 - 116.0, r.max.x - 16.0);
    let col = now.colour();
    let y = r.min.y + 14.0;
    for (i, k) in [col, self.shipped].into_iter().enumerate() {
      let cell = Rect::from_min_size(pos2(x0 + 24.0 + 34.0 * i as f32, y), vec2(30.0, 34.0));
      let pen = if i == 1 { pen.clone().faded(0.55) } else { pen.clone() };
      let fill = pen.ink(k);
      pen.hex(cell.shrink(3.0), 0.0, fill);
      pen.hex_line(cell, 0.5, 1.0, pen.ink(draw::between(k, 0.8, Color32::WHITE)));
      pen.over(fill).text(cell.center().x, Align::Center, (cell.center().y, 11.0), face::plain(self.of, face::num(11.0), draw::on_colour(k)));
    }
    let parts = [("R", col.r(), Color32::from_rgb(255, 90, 90)), ("G", col.g(), Color32::from_rgb(70, 224, 138)), ("B", col.b(), Color32::from_rgb(111, 141, 255))];
    for (i, (n, v, k)) in parts.into_iter().enumerate() {
      let mid = y + 34.0 + 20.0 + 25.5 * i as f32;
      pen.text(x0, Align::Min, (mid, 10.0), theme::job(n, face::cap(), Ink::ink3()));
      let bar = Rect::from_min_max(pos2(x0 + 17.0, (mid - 3.0).round()), pos2(x1 - 31.0, (mid + 3.0).round()));
      meter(&pen, bar, v as f32 / 255.0, k);
      pen.text(x1, Align::Max, (mid, 12.0), face::plain(&v.to_string(), face::num(12.0), Ink::ink()));
      let s = ui.interact(bar.expand2(vec2(3.0, 7.0)), id.with(n), Sense::click_and_drag());
      s.widget_info(|| WidgetInfo::slider(true, v as f64, format!("{}: {n}", self.name)));
      if let Some(q) = s.interact_pointer_pos().filter(|_| s.is_pointer_button_down_on() || s.dragged() || s.clicked()) {
        let to_v = (((q.x - bar.min.x) / bar.width()).clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut a = [col.r(), col.g(), col.b()];
        a[i] = to_v;
        to = Some(Hsv::of(Color32::from_rgb(a[0], a[1], a[2]), now));
      }
    }
    // what is held of it
    if !self.held.is_empty() {
      pen.h(r.min.x + 16.0, r.max.x - 16.0, r.max.y + 3.0, pen.mix(Ink::chrome2(), 0.3));
      for (i, h) in self.held.iter().enumerate() {
        let mid = r.max.y + 3.0 + 9.0 + 6.0 + Self::HELD.1 * i as f32;
        let ink = if h.wrong { Ink::warn() } else { Ink::ink3() };
        let mut x = r.min.x + 16.0;
        if let Some(of) = h.of {
          pen.rect(Rect::from_min_size(pos2(x, (mid - 4.5).round()), Vec2::splat(9.0)), of);
          x += 15.0;
        }
        let mut job = theme::piece(&format!("{} ", h.words), face::cap500(), ink);
        crate::append(&mut job, theme::piece(h.figure, face::cap(), if h.wrong { Ink::warn() } else { Ink::ink() }));
        crate::append(&mut job, theme::piece(h.rest, face::cap500(), ink));
        let at = pen.text_in(x, Align::Min, (mid, 12.0), job, r.max.x - 16.0 - x).0;
        crate::said(ui, at, &format!("{} {}{}", h.words, h.figure, h.rest));
      }
    }
    let mut below = ui.new_child(egui::UiBuilder::new().max_rect(plate));
    draw::stand_on(&mut below, pen.on);
    let field = format!("{}, as it is written", self.name);
    let typed = Field::new(&field, self.text).digits().wrong(self.wrong).stand(Stand::default().focus(self.typing)).show(
      &below,
      icons,
      Rect::from_min_size(pos2(x0, r.max.y - 14.0 - 23.0 - 14.0 - 23.0), vec2(116.0, 23.0)),
    );
    let back = format!("{}: put back", self.name);
    let same = (col == self.shipped).then_some("it is as shipped");
    let back =
      Button::new(&back, "Put back").small().stand(Stand::default().off(same)).show(&below, icons, Rect::from_min_size(pos2(x0, r.max.y - 14.0 - 23.0), vec2(116.0, 23.0)));
    Picked { to, typed, back }
  }
}

/// `r` in the colours of `f` across and up: a mesh, each of its squares as it is at its corners.
fn gradient(p: &Painter, r: Rect, f: impl Fn(f32, f32) -> Color32) {
  const N: u32 = 13;
  let mut m = Mesh::default();
  for j in 0..=N {
    for i in 0..=N {
      let (x, y) = (i as f32 / N as f32, j as f32 / N as f32);
      m.colored_vertex(r.min + vec2(x * r.width(), y * r.height()), f(x, 1.0 - y));
    }
  }
  for j in 0..N {
    for i in 0..N {
      let a = j * (N + 1) + i;
      m.add_triangle(a, a + 1, a + N + 1);
      m.add_triangle(a + 1, a + N + 2, a + N + 1);
    }
  }
  p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_colour_goes_to_its_hue_and_back() {
    for c in [[89u8, 89, 255], [255, 0, 0], [0, 255, 128], [1, 2, 3], [255, 255, 255], [0, 0, 0], [22, 132, 130]] {
      let c = Color32::from_rgb(c[0], c[1], c[2]);
      assert_eq!(Hsv::of(c, Hsv::default()).colour(), c, "{c:?}");
    }
    assert_eq!(Hsv::of(Color32::from_rgb(89, 89, 255), Hsv::default()).h.round(), 240.0);
  }

  #[test]
  fn a_grey_keeps_the_hue_it_was_made_with() {
    let was = Hsv { h: 210.0, s: 0.8, v: 0.9 };
    assert_eq!(Hsv::of(Color32::from_rgb(128, 128, 128), was).h, 210.0);
    let black = Hsv::of(Color32::BLACK, was);
    assert_eq!((black.h, black.s, black.v), (210.0, 0.8, 0.0));
  }

  #[test]
  fn a_colour_is_read_as_it_is_written_and_what_is_none_says_why() {
    assert_eq!(read("#5959ff"), Ok(Color32::from_rgb(89, 89, 255)));
    assert_eq!(read(" 5959FF "), Ok(Color32::from_rgb(89, 89, 255)));
    assert_eq!(read("f80"), Ok(Color32::from_rgb(255, 136, 0)));
    assert_eq!(written(Color32::from_rgb(89, 89, 255)), "#5959FF");
    assert!(read("5959f").unwrap_err().contains("this has 5"));
    assert!(read("#12345g").unwrap_err().contains('g'));
  }
}
