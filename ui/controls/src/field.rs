//! A field words are typed into: one line, or as many as they have. The words, the caret and what is selected are an [`Edit`] of the
//! program's; the field draws it, and hands back where the pointer put the caret.

use egui::{pos2, vec2, Align, Color32, FontId, Galley, Painter, Pos2, Rect, Response, Role, Sense, Ui, Vec2};
use std::sync::Arc;

use crate::{
  draw::Cut,
  face, focus_ring,
  icons::Icons,
  id_of, key_job, line, named,
  theme::{self, Ink},
  touch, Edit, Pen, Stand, Under,
};

/// What the pointer did in a field's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
  /// pressed at a place (bytes): the caret goes there, what lies between selected where Shift is held
  Put(usize, bool),
  /// drawn on to a place: what it passed is selected
  To(usize),
  /// pressed twice: the word there
  Word(usize),
}

impl At {
  /// It done to the text.
  pub fn to(self, e: &mut Edit) {
    match self {
      At::Put(i, keep) => e.put(i, keep),
      At::To(i) => e.put(i, true),
      At::Word(i) => e.choose_word(i),
    }
  }
}

/// What a field hands back.
pub struct Typed {
  pub resp: Response,
  /// where the pointer put the caret
  pub at: Option<At>,
  /// the small buttons in it, as far as it has them: to what was found before and after, and to clear it
  pub before: Option<Response>,
  pub after: Option<Response>,
  pub clear: Option<Response>,
}

/// The caret: two points wide, `high` about `mid`, lit.
pub fn caret(pen: &Pen, x: f32, mid: f32, high: f32) {
  let r = Rect::from_min_size(pos2((x + 0.5).round(), (mid - high / 2.0).round()), vec2(2.0, high.round()));
  pen.glow(r, Ink::accent(), 1.0);
  pen.rect(r, pen.ink(Ink::accent()));
}

/// The place in `text` (bytes) of the `x` of a line laid out as `g`, whose letters are `text`'s from `from` on.
fn place(g: &Galley, row: usize, x: f32, text: &str, from: usize) -> usize {
  let Some(row) = g.rows.get(row) else { return from };
  let n = row.row.glyphs.iter().take_while(|gl| gl.pos.x + gl.advance_width / 2.0 <= x - row.pos.x).count();
  text[from..].char_indices().nth(n).map_or(text.len(), |(i, _)| from + i)
}

/// Where the letter at `at` (bytes) of a line laid out as `g` begins.
fn x_of(g: &Galley, row: usize, text: &str, from: usize, at: usize) -> f32 {
  let Some(row) = g.rows.get(row) else { return 0.0 };
  let n = text[from..at.max(from)].chars().count();
  match row.row.glyphs.get(n) {
    Some(gl) => row.pos.x + gl.pos.x,
    None => row.pos.x + row.row.glyphs.last().map_or(0.0, |gl| gl.pos.x + gl.advance_width),
  }
}

/// A field of one line (`.k-input`).
#[derive(Clone, Copy, Debug)]
pub struct Field<'a> {
  name: &'a str,
  text: &'a Edit,
  hint: &'a str,
  icon: Option<&'a str>,
  key: Option<&'a str>,
  count: Option<&'a str>,
  large: bool,
  mono: bool,
  digits: bool,
  wrong: bool,
  steps: bool,
  clears: bool,
  gap: f32,
  typing: Option<bool>,
  stand: Stand<'a>,
}

impl<'a> Field<'a> {
  pub const HIGH: f32 = 23.0;
  pub const LARGE: f32 = 32.0;

  pub fn new(name: &'a str, text: &'a Edit) -> Self {
    Field {
      name,
      text,
      hint: "",
      icon: None,
      key: None,
      count: None,
      large: false,
      mono: false,
      digits: false,
      wrong: false,
      steps: false,
      clears: false,
      gap: 8.0,
      typing: None,
      stand: Stand::default(),
    }
  }
  /// What it says while nothing is in it.
  pub fn hint(mut self, hint: &'a str) -> Self {
    self.hint = hint;
    self
  }
  pub fn icon(mut self, icon: &'a str) -> Self {
    self.icon = Some(icon);
    self
  }
  /// The key that leads into it, at its end while nothing is typed.
  pub fn key(mut self, key: &'a str) -> Self {
    self.key = Some(key);
    self
  }
  /// What there is of what its words name, at its end.
  pub fn count(mut self, count: &'a str) -> Self {
    self.count = Some(count);
    self
  }
  /// Whether letters go into it, where it can have the focus without: only then has it a caret.
  pub fn typing(mut self, typing: bool) -> Self {
    self.typing = Some(typing);
    self
  }
  /// Between its icon and its words.
  pub fn gap(mut self, gap: f32) -> Self {
    self.gap = gap;
    self
  }
  /// 32 high in the label's size: a place's way in.
  pub fn large(mut self) -> Self {
    self.large = true;
    self
  }
  /// A path, a file's name, code.
  pub fn mono(mut self) -> Self {
    self.mono = true;
    self
  }
  /// A value in digits, whatever letters are among them: the numbers' face.
  pub fn digits(mut self) -> Self {
    self.digits = true;
    self
  }
  /// What is in it cannot be taken: [`wrong`] says why under it.
  pub fn wrong(mut self, wrong: bool) -> Self {
    self.wrong = wrong;
    self
  }
  /// The small buttons to what was found before and after.
  pub fn steps(mut self, steps: bool) -> Self {
    self.steps = steps;
    self
  }
  /// And the one that clears it.
  pub fn clears(mut self, clears: bool) -> Self {
    self.clears = clears;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  pub fn high(&self) -> f32 {
    if self.large {
      Self::LARGE
    } else {
      Self::HIGH
    }
  }

  fn font(&self) -> FontId {
    match (self.mono, self.digits, self.large) {
      (true, ..) => face::mono(),
      (_, true, _) => face::num(12.0),
      (_, _, true) => face::label(),
      _ => face::body(),
    }
  }

  pub fn show(self, ui: &Ui, icons: &mut Icons, r: Rect) -> Typed {
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click_and_drag(), &self.stand);
    crate::named_with(&resp, Role::TextInput, &self.stand, self.name, self.text.text());
    let pen = Pen::of(ui);
    let off = self.stand.off.is_some();
    let (pad, cut, side) = if self.large { (12.0, Cut::tr(8.0), 16.0) } else { (10.0, Cut::tr(6.0), 14.0) };
    // (what is in it stands about its middle, wherever that is; its fill is on whole pixels, as a browser paints a box)
    let mid = r.center().y;
    let r = pen.whole(r);
    let fill = pen.at(
      Ink::chrome(),
      if off {
        "--k-s1"
      } else if under == Under::Rest {
        "--k-s3"
      } else {
        "--k-s4"
      },
    );
    pen.cut(r, cut, fill);
    // the hairline it stands on, its first stretch bright; all of it under the pointer
    if !self.stand.focus {
      let bright = if off {
        0.0
      } else if under == Under::Rest {
        16.0
      } else {
        r.width()
      };
      pen.h(r.min.x, r.max.x, r.max.y - 1.0, pen.mix(Ink::chrome2(), 0.4));
      pen.h(r.min.x, r.min.x + bright, r.max.y - 1.0, Ink::chrome2());
    }
    if self.wrong {
      pen.rect(Rect::from_min_size(r.min, vec2(3.0, r.height())), Ink::warn());
    }
    let over = pen.over(fill);
    let mut x = r.min.x + pad;
    if let Some(i) = self.icon {
      over.icon(icons, i, pos2(x, mid - side / 2.0), side, Ink::ink3());
      x += side + self.gap;
    }

    // what stands at its end, from the right
    let mut end = r.max.x - pad;
    let small = |icon: &str, name: &str, end: &mut f32, icons: &mut Icons| {
      let b = Rect::from_min_size(pos2(*end + 4.0 - 18.0, mid - 9.0), Vec2::splat(18.0));
      *end = b.min.x - 8.0;
      let (resp, under) = touch(ui, b, resp.id.with(name), Sense::click(), &Stand::default());
      named(&resp, Role::Button, &Stand::default(), name);
      let on = over.at(Ink::chrome(), if under == Under::Rest { "--k-s2" } else { "--k-s4" });
      over.rect(b, on);
      let ink = if under == Under::Rest { Ink::ink2() } else { Ink::ink() };
      let c = b.center();
      match icon {
        "up" => over.poly(vec![pos2(c.x - 4.0, c.y + 2.0), pos2(c.x, c.y - 2.0), pos2(c.x + 4.0, c.y + 2.0)], ink),
        "down" => over.poly(vec![pos2(c.x - 4.0, c.y - 2.0), pos2(c.x + 4.0, c.y - 2.0), pos2(c.x, c.y + 2.0)], ink),
        i => over.over(on).icon(icons, i, b.min + Vec2::splat(3.0), 12.0, ink),
      }
      resp
    };
    let clear = self.clears.then(|| small("x", "Take the words away", &mut end, icons));
    let after = self.steps.then(|| small("down", "What was found after", &mut end, icons));
    let before = self.steps.then(|| small("up", "What was found before", &mut end, icons));
    if let Some(t) = self.count {
      end = over.text(end, Align::Max, (mid, 10.0), theme::job(t, face::cap(), Ink::ink3())).min.x - 8.0;
    }
    if let Some(k) = self.key {
      end = over.text(end, Align::Max, (mid, 10.0), key_job(k, 10.0, false)).min.x - 8.0;
    }

    // the words: laid out whole, as much of them shown as there is room for, the caret always
    let room = Rect::from_min_max(pos2(x, r.min.y + 1.0), pos2(end.max(x + 1.0), r.max.y - 1.0));
    let font = self.font();
    let ink = match (off, self.stand.changed, self.mono) {
      (true, ..) => Ink::ink3(),
      (_, true, _) => Ink::hot(),
      (_, _, true) => Ink::holo2(),
      _ => Ink::ink(),
    };
    let (focus, typing) = (self.stand.focus, self.typing.unwrap_or(self.stand.focus));
    // how far its words are drawn to the left, kept from pass to pass while it is typed into
    let kept = resp.id.with("scrolled");
    if !typing {
      ui.ctx().data_mut(|d| d.remove::<f32>(kept));
    }
    if self.text.is_empty() {
      over.text_in(
        room.min.x + if typing { 5.0 } else { 0.0 },
        Align::Min,
        (mid, font.size),
        theme::job(self.hint, if self.mono { face::body() } else { font.clone() }, Ink::ink3()),
        room.width() - 5.0,
      );
      if typing {
        caret(&over, room.min.x, mid, font.size * 1.2);
      }
      if focus {
        focus_ring(&pen, r, cut);
      }
      let at = pressed(ui, &resp, |_| 0);
      return Typed { resp, at, before, after, clear };
    }
    let text = self.text.text();
    let job = |ink: Color32| if self.mono || self.digits { face::plain(text, font.clone(), ink) } else { theme::job(text, font.clone(), ink) };
    let g = over.p.layout_job(job(ink));
    if !typing && g.size().x > room.width() {
      over.text_in(room.min.x, Align::Min, (mid, font.size), job(ink), room.width());
      if focus {
        focus_ring(&pen, r, cut);
      }
      let at = pressed(ui, &resp, |q| place(&g, 0, q.x - room.min.x, text, 0));
      return Typed { resp, at, before, after, clear };
    }
    let mut shift = 0.0;
    if typing {
      let at = x_of(&g, 0, text, 0, self.text.caret());
      let most = (g.size().x - room.width() + 6.0).max(0.0);
      shift = scrolled(ui.ctx().data(|d| d.get_temp(kept)).unwrap_or(0.0), at, room.width() - 6.0).min(most);
      ui.ctx().data_mut(|d| d.insert_temp(kept, shift));
    }
    let x0 = room.min.x - shift;
    let within = over.within(Rect::from_min_max(pos2(room.min.x - 1.0, room.min.y), room.max));
    if typing {
      chosen(&within, &g, 0, (x0, mid, font.size), text, 0, self.text);
    }
    within.p.galley(pos2(x0, line::top(&g, mid, font.size)), g.clone(), ink);
    if typing {
      caret(&within, x0 + x_of(&g, 0, text, 0, self.text.caret()), mid, font.size * 1.2);
    }
    if focus {
      focus_ring(&pen, r, cut);
    }
    let at = pressed(ui, &resp, |q| place(&g, 0, q.x - x0, text, 0));
    Typed { resp, at, before, after, clear }
  }
}

/// How far what is typed is drawn to the left or up, `was` before, for the caret at `at` to be within `room`: no further than it takes.
fn scrolled(was: f32, at: f32, room: f32) -> f32 {
  was.min(at).max(at - room.max(0.0)).max(0.0)
}

/// What is selected on a line of `g`, its letters `text`'s from `from` on, laid on the focus's colour.
fn chosen(pen: &Pen, g: &Galley, row: usize, (x0, mid, size): (f32, f32, f32), text: &str, from: usize, e: &Edit) {
  let to = text[from..].find('\n').map_or(text.len(), |i| from + i);
  let sel = e.selected();
  let (a, b) = (sel.start.clamp(from, to), sel.end.clamp(from, to));
  if a < b {
    let high = (size * 1.2).round();
    let r = Rect::from_min_max(pos2(x0 + x_of(g, row, text, from, a), (mid - high / 2.0).round()), pos2(x0 + x_of(g, row, text, from, b), (mid + high / 2.0).round()));
    pen.rect(r, pen.mix(Ink::accent(), 0.26));
  }
}

/// What the pointer does in a field's words, `place` the byte at a point.
fn pressed(ui: &Ui, resp: &Response, place: impl Fn(Pos2) -> usize) -> Option<At> {
  let q = resp.interact_pointer_pos()?;
  let keep = ui.input(|i| i.modifiers.shift);
  if resp.double_clicked() {
    Some(At::Word(place(q)))
  } else if resp.drag_started() {
    let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(q);
    Some(At::Put(place(from), keep))
  } else if resp.dragged() {
    Some(At::To(place(q)))
  } else if resp.clicked() {
    Some(At::Put(place(q), keep))
  } else {
    None
  }
}

/// How wide [`wrong`] is, in so much room.
pub fn wrong_wide(p: &egui::Painter, why: &str, room: f32) -> f32 {
  (18.0 + crate::line::width(p, &theme::job(why, face::cap500(), Ink::warn()))).ceil().min(room)
}

/// What is wrong with a field's words, under it (`.k-why`): its line's height.
pub fn wrong(ui: &Ui, icons: &mut Icons, at: Pos2, why: &str, w: f32) -> f32 {
  let pen = Pen::of(ui);
  let mid = at.y + 6.0;
  pen.icon(icons, "triangle-exclamation-point", pos2(at.x, at.y), 12.0, Ink::warn());
  let (r, _) = pen.text_in(at.x + 18.0, Align::Min, (mid, 12.0), theme::job(why, face::cap500(), Ink::warn()), w - 18.0);
  crate::said(ui, r, why);
  12.0
}

/// Words of more than a line (`.k-area`): the field, as high as its lines, a ruler of them down its left.
#[derive(Clone, Copy, Debug)]
pub struct Area<'a> {
  name: &'a str,
  text: &'a Edit,
  hint: &'a str,
  stand: Stand<'a>,
}

impl<'a> Area<'a> {
  /// A line of it.
  pub const LINE: f32 = 15.0;

  pub fn new(name: &'a str, text: &'a Edit) -> Self {
    Area { name, text, hint: "", stand: Stand::default() }
  }
  pub fn hint(mut self, hint: &'a str) -> Self {
    self.hint = hint;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  /// As high as its lines are, `least` of them at the least.
  pub fn high(&self, least: usize) -> f32 {
    16.0 + Self::LINE * self.text.split('\n').count().max(least) as f32
  }

  /// It in `r`: the lines that fit, those round the caret.
  pub fn show(self, ui: &Ui, r: Rect) -> Typed {
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click_and_drag(), &self.stand);
    crate::named_with(&resp, Role::MultilineTextInput, &self.stand, self.name, self.text.text());
    let pen = crate::pen(ui, &self.stand);
    let cut = Cut::tr(8.0);
    let fill = pen.at(Ink::chrome(), if under == Under::Rest { "--k-s3" } else { "--k-s4" });
    pen.cut(r, cut, fill);
    let over = pen.over(fill);
    let text = self.text.text();
    let lines: Vec<(usize, &str)> = text.split('\n').scan(0, |at, l| Some((std::mem::replace(at, *at + l.len() + 1), l))).collect();
    let fit = ((r.height() - 16.0 + 0.5) / Self::LINE).floor().max(1.0) as usize;
    let on = lines.iter().rposition(|(from, _)| *from <= self.text.caret()).unwrap_or(0);
    let kept = resp.id.with("scrolled");
    let was = ui.ctx().data(|d| d.get_temp::<f32>(kept)).filter(|_| self.stand.focus).unwrap_or(0.0);
    let first = if self.stand.focus { scrolled(was, on as f32, fit as f32 - 1.0).min(lines.len().saturating_sub(fit) as f32) as usize } else { 0 };
    ui.ctx().data_mut(|d| d.insert_temp(kept, first as f32));
    let tick = over.mix(Ink::chrome2(), 0.6);
    over.v(r.min.x + 14.0, r.min.y + 1.0, r.max.y - 1.0, over.mix(Ink::chrome2(), 0.25));
    let x0 = r.min.x + 24.0;
    let within = over.within(Rect::from_min_max(pos2(x0 - 1.0, r.min.y), pos2(r.max.x - 14.0, r.max.y)));
    let mut laid: Vec<(usize, Arc<Galley>)> = Vec::new();
    for (k, (from, l)) in lines.iter().enumerate().skip(first).take(fit) {
      let mid = r.min.y + 8.0 + ((k - first) as f32 + 0.5) * Self::LINE;
      over.h(r.min.x, r.min.x + 7.0, (mid - 0.5).round(), tick);
      let g = within.p.layout_job(face::plain(l, face::mono(), Ink::ink()));
      if self.stand.focus {
        chosen(&within, &g, 0, (x0, mid, 12.0), text, *from, self.text);
      }
      within.p.galley(pos2(x0, line::top(&g, mid, 11.5)), g.clone(), Color32::WHITE);
      if self.stand.focus && k == on {
        caret(&within, x0 + x_of(&g, 0, text, *from, self.text.caret()), mid, 14.0);
      }
      laid.push((*from, g));
    }
    if text.is_empty() && !self.stand.focus {
      within.text(x0, Align::Min, (r.min.y + 15.5, 12.0), theme::job(self.hint, face::body(), Ink::ink3()));
    }
    if self.stand.focus {
      focus_ring(&pen, r, cut);
    }
    let at = pressed(ui, &resp, |q| {
      let k = (((q.y - r.min.y - 8.0) / Self::LINE).floor().max(0.0) as usize).min(laid.len().saturating_sub(1));
      laid.get(k).map_or(0, |(from, g)| {
        let to = text[*from..].find('\n').map_or(text.len(), |i| from + i);
        place(g, 0, q.x - x0, &text[..to], *from)
      })
    });
    Typed { resp, at, before: None, after: None, clear: None }
  }
}

/// How wide `t` is as a field would write it.
pub fn typed_width(p: &Painter, t: &str) -> f32 {
  line::width(p, &theme::job(t, face::body(), Color32::WHITE))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn what_is_typed_is_scrolled_only_as_far_as_the_caret_needs() {
    // within the room it stays; past its end it follows by as much; back before its beginning too
    assert_eq!([scrolled(0.0, 50.0, 100.0), scrolled(0.0, 130.0, 100.0), scrolled(80.0, 130.0, 100.0), scrolled(80.0, 40.0, 100.0)], [0.0, 30.0, 80.0, 40.0]);
    assert_eq!(scrolled(0.0, 5.0, -3.0), 5.0, "no room at all");
  }
}
