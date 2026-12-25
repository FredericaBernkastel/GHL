//! An amount in its range: the scale it stands on, and the figure it is.

use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Ui, WidgetInfo};

use crate::{
  draw::Cut,
  face, focus_ring, id_of, line, pen,
  theme::{self, Ink},
  touch, Edit, Pen, Stand, Under,
};

/// A slider (`.k-slider`): the dial's scale unrolled. A hairline with its ticks, under it a band up to the value in marks as the dial's inner
/// ring is, the value a needle across both, and over the scale a small mark where the program ships it.
#[derive(Clone, Copy, Debug)]
pub struct Slider<'a> {
  name: &'a str,
  value: f32,
  from: f32,
  to: f32,
  step: f32,
  shipped: Option<f32>,
  ends: Option<(&'a str, &'a str)>,
  stand: Stand<'a>,
}

impl<'a> Slider<'a> {
  /// The scale alone, and with the ends of its range written under it (`.k-range`).
  pub const HIGH: f32 = 20.0;
  pub const ENDS: f32 = 6.0 + 20.0 + 4.0 + 10.0;

  pub fn new(name: &'a str, value: f32, from: f32, to: f32) -> Self {
    Slider { name, value, from, to, step: 0.0, shipped: None, ends: None, stand: Stand::default() }
  }
  /// The value it is dragged to is a whole number of these.
  pub fn step(mut self, step: f32) -> Self {
    self.step = step;
    self
  }
  pub fn shipped(mut self, v: Option<f32>) -> Self {
    self.shipped = v;
    self
  }
  pub fn ends(mut self, from: &'a str, to: &'a str) -> Self {
    self.ends = Some((from, to));
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  pub fn high(&self) -> f32 {
    if self.ends.is_some() {
      Self::ENDS
    } else {
      Self::HIGH
    }
  }

  /// A place on the scale (0 to 1) as a value: the nearest whole step, within the range.
  fn value_at(&self, k: f32) -> f32 {
    let v = self.from + (self.to - self.from) * k.clamp(0.0, 1.0);
    // (from the range's own beginning, so that both ends can be reached: the step is from nothing where the beginning is whole steps of it)
    let v = if self.step > 0.0 { (v / self.step).round() * self.step } else { v };
    v.clamp(self.from.min(self.to), self.to.max(self.from))
  }

  /// It in `r` (as high as [`Slider::high`]), and the value the pointer asks for, where it does.
  pub fn show(self, ui: &Ui, r: Rect) -> (Response, Option<f32>) {
    let top = r.min.y + if self.ends.is_some() { 6.0 } else { 0.0 };
    let bar = Rect::from_min_size(pos2(r.min.x, top), vec2(r.width(), Self::HIGH));
    // (the needle can be taken at the very ends)
    let (resp, under) = touch(ui, bar.expand2(vec2(5.0, 1.0)), id_of(ui, self.name), Sense::click_and_drag(), &self.stand);
    let able = self.stand.off.is_none();
    resp.widget_info(|| WidgetInfo::slider(able, self.value as f64, self.name));
    let share = |v: f32| if self.to > self.from { ((v - self.from) / (self.to - self.from)).clamp(0.0, 1.0) } else { 1.0 };
    let pen = pen(ui, &self.stand);
    let (x0, w) = (bar.min.x, bar.width());
    let mut now = self.value;
    let mut asked = None;
    if let Some(q) = resp.interact_pointer_pos().filter(|_| able && (resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked())) {
      let v = self.value_at((q.x - x0) / w);
      if (v - self.value).abs() > 1e-6 {
        asked = Some(v);
        now = v;
      }
    }
    if able && under != Under::Rest {
      ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    // the scale: a tick every six, longer every thirty, on its hairline
    let tick = pen.mix(Ink::chrome2(), 0.55);
    pen.ticks(x0, bar.max.x, top + 6.0, 6.0, 3.0, tick);
    pen.ticks(x0, bar.max.x, top + 2.0, 30.0, 7.0, tick);
    pen.h(x0, bar.max.x, top + 9.0, tick);
    // the band under it, as far as the value
    let band = Rect::from_min_max(pos2(x0, top + 12.0), pos2(bar.max.x, top + 16.0));
    pen.band(band, (4.0, 2.0), pen.at(Ink::chrome(), "--k-s4"));
    let x = x0 + w * share(now);
    let lit = if self.stand.changed { pen.mix(Ink::hot(), 0.75) } else { pen.ink(Ink::holo2()) };
    pen.band(Rect::from_min_max(band.min, pos2(x, band.max.y)), (4.0, 2.0), lit);
    if let Some(s) = self.shipped {
      let sx = x0 + w * share(s);
      pen.poly(vec![pos2(sx - 3.5, top - 5.0), pos2(sx + 3.5, top - 5.0), pos2(sx, top)], pen.ink(Ink::ink3()));
    }
    let ink = match under {
      Under::Rest if self.stand.changed => Ink::hot(),
      Under::Rest => Ink::glow(),
      _ => Color32::WHITE,
    };
    let wide = if under == Under::Down { 4.0 } else { 2.0 };
    let needle = Rect::from_min_size(pos2((x - wide / 2.0).round(), top), vec2(wide, Self::HIGH));
    if able {
      pen.glow(needle, ink, 0.8);
    }
    pen.rect(needle, pen.ink(ink));
    if let Some((a, b)) = self.ends {
      let mid = top + Self::HIGH + 4.0 + 5.0;
      pen.text(x0, Align::Min, (mid, 10.0), theme::job(a, face::cap500(), Ink::ink3()));
      pen.text(bar.max.x, Align::Max, (mid, 10.0), theme::job(b, face::cap500(), Ink::ink3()));
    }
    if self.stand.focus {
      focus_ring(&pen, bar, Cut::NONE);
    }
    (resp, asked)
  }
}

/// What a figure hands back.
pub struct Stepped {
  /// the figure itself: a press on it begins typing
  pub resp: Response,
  pub up: Response,
  pub down: Response,
}

/// A figure with its unit (`.k-number`): a small readout, its four corners marked, and two chevrons that step it.
#[derive(Clone, Copy, Debug)]
pub struct Number<'a> {
  name: &'a str,
  figure: &'a str,
  unit: &'a str,
  typing: Option<&'a Edit>,
  stand: Stand<'a>,
}

impl<'a> Number<'a> {
  pub const HIGH: f32 = 23.0;
  const STEPS: f32 = 16.0;

  pub fn new(name: &'a str, figure: &'a str, unit: &'a str) -> Self {
    Number { name, figure, unit, typing: None, stand: Stand::default() }
  }
  /// While it is typed: what was typed so far, in its place.
  pub fn typing(mut self, e: Option<&'a Edit>) -> Self {
    self.typing = e;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  fn font() -> egui::FontId {
    face::num(14.0)
  }

  /// The figure's room and the unit's.
  fn parts(&self, p: &Painter) -> (f32, f32) {
    let text = self.typing.map_or(self.figure, |e| e.text());
    let four = line::width(p, &face::plain("0000", Self::font(), Color32::WHITE));
    let w = line::width(p, &face::plain(text, Self::font(), Color32::WHITE)) + if self.typing.is_some() { 4.0 } else { 0.0 };
    let unit = if self.unit.is_empty() { 5.0 } else { line::width(p, &theme::job(self.unit, face::body(), Color32::WHITE)) + 9.0 };
    (10.0 + w.max(four) + 4.0, unit)
  }

  pub fn size(&self, p: &Painter) -> egui::Vec2 {
    let (b, u) = self.parts(p);
    vec2((b + u + Self::STEPS).ceil(), Self::HIGH)
  }

  pub fn at(self, ui: &Ui, at: Pos2) -> Stepped {
    let size = self.size(ui.painter());
    let r = Rect::from_min_size(at, size);
    let steps = Rect::from_min_max(pos2(r.max.x - Self::STEPS, r.min.y), r.max);
    let body = Rect::from_min_max(r.min, pos2(steps.min.x, r.max.y));
    let id = id_of(ui, self.name);
    let (resp, under) = touch(ui, body, id, Sense::click(), &self.stand);
    let able = self.stand.off.is_none();
    let text = self.typing.map_or(self.figure, |e| e.text()).to_string();
    let said = format!("{}: {text} {}", self.name, self.unit);
    resp.widget_info(|| WidgetInfo::labeled(Role::SpinButton, able, said.trim_end()));
    let pen = pen(ui, &self.stand);
    let half = steps.height() / 2.0;
    let zones = [Rect::from_min_size(steps.min, vec2(Self::STEPS, half)), Rect::from_min_size(steps.min + vec2(0.0, half), vec2(Self::STEPS, half))];
    let [(up, on_up), (down, on_down)] = [("more", zones[0]), ("less", zones[1])].map(|(w, z)| {
      let (resp, under) = touch(ui, z, id.with(w), Sense::click(), &self.stand);
      let name = format!("{}: {w}", self.name);
      resp.widget_info(|| WidgetInfo::labeled(Role::Button, able, &name));
      (resp, under != Under::Rest)
    });
    let over = under != Under::Rest || on_up || on_down;
    let fill = pen.at(Ink::chrome(), if over { "--k-s4" } else { "--k-s2" });
    pen.rect(r, fill);
    let points = match (self.stand.changed, over) {
      (true, _) => Ink::hot(),
      (false, true) => Ink::glow(),
      _ => Ink::chrome2(),
    };
    for (x, y) in [(r.min.x, r.min.y), (r.max.x - 2.0, r.min.y), (r.min.x, r.max.y - 2.0), (r.max.x - 2.0, r.max.y - 2.0)] {
      pen.rect(Rect::from_min_size(pos2(x, y), vec2(2.0, 2.0)), pen.ink(points));
    }
    let on = pen.over(fill);
    let mid = r.center().y;
    let (b, _) = self.parts(&pen.p);
    let ink = if self.stand.changed { Ink::hot() } else { Ink::ink() };
    let x1 = r.min.x + b - 4.0;
    match self.typing {
      None => drop(on.text(x1, Align::Max, (mid, 14.0), face::plain(self.figure, Self::font(), ink))),
      Some(e) => {
        let job = |t: &str| face::plain(t, Self::font(), Ink::ink());
        let w = on.width(&job(&text));
        let x = x1 - 2.0 - w;
        let sel = e.selected();
        if !sel.is_empty() {
          let (a, z) = (on.width(&job(&text[..sel.start])), on.width(&job(&text[..sel.end])));
          on.rect(Rect::from_min_max(pos2(x + a, mid - 8.0), pos2(x + z, mid + 8.0)), on.mix(Ink::accent(), 0.26));
        }
        on.text(x, Align::Min, (mid, 14.0), job(&text));
        crate::caret(&on, x + on.width(&job(&text[..e.caret()])), mid, 16.0);
      }
    }
    if !self.unit.is_empty() {
      on.text(r.min.x + b, Align::Min, (mid, 12.0), theme::job(self.unit, face::body(), if over { Ink::ink2() } else { Ink::ink3() }));
    }
    on.v(steps.min.x, r.min.y, r.max.y, on.mix(Ink::chrome2(), 0.3));
    let cx = steps.min.x + 8.5;
    for (apex, foot, lit) in [(r.min.y + 6.2, r.min.y + 9.4, on_up), (r.max.y - 5.2, r.max.y - 8.4, on_down)] {
      let c = on.ink(if lit { Ink::ink() } else { Ink::ink3() });
      on.p.add(egui::Shape::line(vec![pos2(cx - 3.2, foot), pos2(cx, apex), pos2(cx + 3.2, foot)], egui::Stroke::new(1.0, c)));
    }
    if self.stand.focus {
      focus_ring(&pen, r, Cut::NONE);
    }
    Stepped { resp, up, down }
  }
}

/// A share or a time in a row of marks (`.k-meter`): `k` of `r` filled with `c`.
pub fn meter(pen: &Pen, r: Rect, k: f32, c: Color32) {
  pen.band(r, (2.0, 1.0), pen.mix(Ink::chrome(), 0.35));
  pen.band(Rect::from_min_max(r.min, pos2(r.min.x + r.width() * k.clamp(0.0, 1.0), r.max.y)), (2.0, 1.0), pen.ink(c));
}

/// How far work in flight is (`.k-prog`): a mark at each end, a tick every 5.8 between them, and what is done with a lit head.
pub fn progress(pen: &Pen, r: Rect, k: f32) {
  let end = pen.ink(Ink::chrome2());
  pen.rect(Rect::from_min_size(r.min, vec2(5.0, r.height())), end);
  pen.rect(Rect::from_min_size(pos2(r.max.x - 5.0, r.min.y), vec2(5.0, r.height())), end);
  let within = Rect::from_min_max(pos2(r.min.x + 9.0, r.min.y), pos2(r.max.x - 9.0, r.max.y));
  pen.band(within, (1.4, 4.4), pen.at(Ink::chrome(), "--k-s4"));
  let done = Rect::from_min_size(within.min, vec2(within.width() * k.clamp(0.0, 1.0), within.height()));
  if done.width() > 0.0 {
    pen.rect(done, pen.ink(Ink::holo2()));
    pen.rect(Rect::from_min_max(pos2((done.max.x - 2.0).max(done.min.x), done.min.y), done.max), pen.ink(Ink::glow()));
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_slider_gives_whole_steps_and_reaches_both_its_ends() {
    let s = Slider::new("Paper white", 200.0, 80.0, 400.0).step(10.0);
    assert_eq!([s.value_at(0.0), s.value_at(1.0), s.value_at(0.5), s.value_at(-3.0), s.value_at(9.0)], [80.0, 400.0, 240.0, 80.0, 400.0]);
    // a range that is no whole number of steps still ends where it ends
    let s = Slider::new("Fall", 0.1, 0.05, 1.02).step(0.05);
    assert!((s.value_at(1.0) - 1.0).abs() < 1e-5 && (s.value_at(0.0) - 0.05).abs() < 1e-6);
  }
}
