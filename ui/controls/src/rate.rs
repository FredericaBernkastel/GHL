//! An amount on a scale of equal ratios, held by the rungs it has.

use egui::{pos2, vec2, Align, Color32, Rangef, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo};

use crate::{
  draw::Cut,
  face, focus_ring, id_of, line, pen,
  theme::{self, Ink},
  touch, Seen, Stand, Under,
};

/// A rung of a [`Rate`]: a place of its scale that holds the post as it comes by.
#[derive(Clone, Copy, Debug)]
pub struct Rung<'a> {
  /// where it is on the scale, 0 to 1
  pub at: f32,
  /// its name under the scale, where it is written, and what it costs under that
  pub name: Option<&'a str>,
  pub cost: Option<&'a str>,
  /// what a press on its name does
  pub label: &'a str,
  /// it cannot be chosen here
  pub off: bool,
}

/// Where the post is for a pointer `at` of the scale: at the rung nearest to it, where one is within `near`, else there; `most`, as far as it goes.
pub fn held(rungs: impl Iterator<Item = f32>, most: f32, at: f32, near: f32) -> f32 {
  let at = at.clamp(0.0, most);
  rungs.min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).filter(|r| (r - at).abs() <= near).unwrap_or(at)
}

/// An amount where twice as much is as far everywhere (`.k-rate`): the slider's ticks, each as high as what is left of something there; the value a
/// post, with what there is to say of it over it; one of the amounts marked as the one of its own; under it the rungs by name, with what each costs.
#[derive(Clone, Copy)]
pub struct Rate<'a> {
  name: &'a str,
  value: f64,
  at: f32,
  said: [&'a str; 3],
  own: Option<(f32, &'a str)>,
  most: f32,
  rungs: &'a [Rung<'a>],
  heads: (&'a str, &'a str),
  left: Option<&'a dyn Fn(f32) -> Option<f32>>,
  pale: bool,
  there: Option<&'a dyn Fn(f32) -> Option<String>>,
  stand: Stand<'a>,
}

/// What was done to a [`Rate`].
pub struct Rated {
  pub scale: Response,
  /// where the pointer has the post, while it has it
  pub asked: Option<f32>,
  /// the rungs whose names there was room for, by their place among those given
  pub rungs: Vec<(usize, Response)>,
}

impl<'a> Rate<'a> {
  /// How high it is with what is written over and under it.
  pub const HIGH: f32 = 102.0;
  /// How high a tick is where nothing is lost.
  const TICK: f32 = 36.0;
  /// How near the pointer comes to a rung that holds the post.
  const HOLDS: f32 = 6.0;

  /// `value`, which stands `at` the scale, 0 to 1.
  pub fn new(name: &'a str, value: f64, at: f32) -> Self {
    Rate { name, value, at, said: [""; 3], own: None, most: 1.0, rungs: &[], heads: ("", ""), left: None, pale: false, there: None, stand: Stand::default() }
  }
  /// The value in words, what there is to say beside it, and what it costs.
  pub fn said(mut self, value: &'a str, beside: &'a str, cost: &'a str) -> Self {
    self.said = [value, beside, cost];
    self
  }
  /// The amount that is marked, and what it is called.
  pub fn own(mut self, at: f32, name: &'a str) -> Self {
    self.own = Some((at, name));
    self
  }
  /// As far as the post goes: past it the scale is faint.
  pub fn most(mut self, at: f32) -> Self {
    self.most = at;
    self
  }
  /// The rungs, the least first; what their names count, and what their costs are.
  pub fn rungs(mut self, of: &'a [Rung<'a>], names: &'a str, costs: &'a str) -> Self {
    (self.rungs, self.heads) = (of, (names, costs));
    self
  }
  /// What is left at a place of the scale, 0 to 1, where it is known; `pale` where that is of something else than what is at hand.
  pub fn left(mut self, left: &'a dyn Fn(f32) -> Option<f32>, pale: bool) -> Self {
    (self.left, self.pale) = (Some(left), pale);
    self
  }
  /// What stands at a place the pointer is over, in words: none at the value's own.
  pub fn there(mut self, there: &'a dyn Fn(f32) -> Option<String>) -> Self {
    self.there = Some(there);
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  /// It in `r`, [`Rate::HIGH`] high: its figures and its scale from 56 of its left to 24 of its right.
  pub fn show(self, ui: &Ui, r: Rect) -> Rated {
    let (body, cap) = (face::body(), face::cap());
    let (x0, x1) = (r.min.x + 56.0, r.max.x - 24.0);
    let x = |at: f32| x0 + (x1 - x0) * at;
    let (over, top) = (r.min.y + 9.0, r.min.y + 26.0);
    let base = top + Self::TICK;
    let (names, costs) = (base + 17.0, base + 32.0);
    let able = self.stand.off.is_none();
    let ground = Rect::from_min_max(pos2(x0 - 8.0, r.min.y), pos2(x1 + 8.0, base + 8.0));
    let (scale, under) = touch(ui, ground, id_of(ui, self.name), Sense::click_and_drag(), &self.stand);
    scale.widget_info(|| WidgetInfo::slider(able, self.value, self.name));
    if able && under != Under::Rest {
      ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let open = || self.rungs.iter().filter(|t| !t.off).map(|t| t.at);
    let place = |q: egui::Pos2| held(open(), self.most, (q.x - x0) / (x1 - x0), Self::HOLDS / (x1 - x0));
    let down = able && scale.is_pointer_button_down_on();
    let asked = scale.interact_pointer_pos().filter(|_| able && (down || scale.dragged() || scale.clicked())).map(place);

    let pen = pen(ui, &self.stand);
    let faint = pen.mix(Ink::chrome2(), 0.45);
    let lit = if self.pale { pen.mix(Ink::holo2(), 0.5) } else { pen.ink(Ink::holo2()) };
    let warm = if self.stand.changed { Ink::hot() } else { Ink::ink() };
    let mut at = x0;
    while at <= x1 {
      let t = (at - x0) / (x1 - x0);
      let high = self.left.and_then(|l| l(t)).map_or(6.0, |l| (l * Self::TICK).max(2.0));
      let colour = if t > self.most {
        pen.mix(Ink::chrome2(), 0.2)
      } else if t <= self.at {
        lit
      } else {
        faint
      };
      pen.rect(Rect::from_min_max(pos2(at, base - high), pos2(at + 1.4, base)), colour);
      at += 5.8;
    }

    // over the post, what there is to say of the value; over the marked one its name, where there is room
    let clear = |a: Rangef, taken: &[Rangef]| taken.iter().all(|b| a.max + 6.0 <= b.min || b.max + 6.0 <= a.min);
    // (words wider than the scale begin where it does)
    let centred = |x: f32, w: f32| Rangef::point(x.min(r.max.x - w / 2.0).max(r.min.x + w / 2.0)).expand(w / 2.0);
    let mut said = if self.said[1..].iter().all(|t| t.is_empty()) { theme::job(self.said[0], body.clone(), warm) } else { theme::piece(self.said[0], body.clone(), warm) };
    for (text, colour) in [(self.said[1], Ink::ink3()), (self.said[2], warm)] {
      if !text.is_empty() {
        crate::append_after(&mut said, 8.0, theme::piece(text, body.clone(), colour));
      }
    }
    let on = centred(x(self.at), line::width(&pen.p, &said));
    pen.text(on.min, Align::Min, (over, 14.4), said);
    let mut taken = vec![on];
    let mut told: Vec<(f32, String, Color32)> = Vec::new();
    // (under the pointer, what is there to be chosen, with a thin line of its own)
    let over_it = scale.hover_pos().filter(|_| able && !down && self.stand.seen == Seen::Live).map(place);
    if let Some((at, text)) = over_it.and_then(|at| Some((at, self.there.and_then(|t| t(at))?))) {
      pen.v(x(at), top - 2.0, base + 3.0, pen.ink(Ink::ink2()));
      told.push((at, text, Ink::ink2()));
    }
    if let Some((at, name)) = self.own {
      pen.poly(vec![pos2(x(at) - 3.5, top - 8.0), pos2(x(at) + 3.5, top - 8.0), pos2(x(at), top - 3.0)], pen.ink(Ink::ink3()));
      told.push((at, name.to_string(), Ink::ink3()));
    }
    for (at, text, colour) in told {
      let job = theme::job(&text, cap.clone(), colour);
      let on = centred(x(at), line::width(&pen.p, &job));
      if clear(on, &taken) {
        pen.text(on.min, Align::Min, (over, 12.0), job);
        taken.push(on);
      }
    }
    let post = match under {
      Under::Rest if self.stand.changed => Ink::hot(),
      Under::Rest => Ink::glow(),
      _ => Color32::WHITE,
    };
    pen.rect(Rect::from_min_max(pos2(x(self.at) - 1.5, top - 2.0), pos2(x(self.at) + 1.5, base + 3.0)), pen.ink(post));

    // under it the rungs, each with a mark; those with a name, the marked one first, then the value and the ends, where two would stand in one
    // another's way
    let is = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let mut order: Vec<usize> = (0..self.rungs.len()).collect();
    order.sort_by_key(|&k| {
      let t = &self.rungs[k];
      (!self.own.is_some_and(|o| is(o.0, t.at)), !is(self.at, t.at), k != 0 && k + 1 != self.rungs.len())
    });
    let mut taken = Vec::new();
    let mut out = Vec::new();
    for k in order {
      let t = &self.rungs[k];
      let on = is(self.at, t.at);
      let mark = |ink: Color32| pen.p.vline(x(t.at), Rangef::new(base + 3.0, base + if t.name.is_some() { 8.0 } else { 6.0 }), Stroke::new(1.0, ink));
      let Some(name) = t.name else {
        mark(faint);
        continue;
      };
      let wide = centred(x(t.at), line::width(&pen.p, &theme::job(name, body.clone(), Color32::WHITE)));
      if !clear(wide, &taken) {
        mark(pen.ink(Ink::chrome2()));
        continue;
      }
      taken.push(wide);
      let whole = Rect::from_x_y_ranges(wide.expand(4.0), Rangef::new(base + 9.0, r.max.y));
      let stand = Stand { off: self.stand.off.or(t.off.then_some("it cannot be chosen here")), focus: false, changed: false, seen: Seen::Live };
      let (resp, under) = touch(ui, whole, id_of(ui, t.label), Sense::click(), &stand);
      resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, stand.off.is_none(), on, t.label));
      let lit = under != Under::Rest;
      mark(pen.ink(if lit { Ink::glow() } else { Ink::chrome2() }));
      let ink = if t.off {
        Ink::ink3()
      } else if on {
        warm
      } else if lit {
        Ink::ink()
      } else {
        Ink::ink2()
      };
      pen.text(wide.min, Align::Min, (names, 14.4), theme::job(name, body.clone(), ink));
      if let Some(c) = t.cost {
        pen.text(wide.center(), Align::Center, (costs, 12.0), theme::job(c, cap.clone(), if on { warm } else { Ink::ink3() }));
      }
      out.push((k, resp));
    }
    let known = self.rungs.iter().any(|t| t.cost.is_some());
    for (mid, head) in [(names, self.heads.0)].into_iter().chain(known.then_some((costs, self.heads.1))) {
      pen.text(r.min.x, Align::Min, (mid, 12.0), theme::job(head, cap.clone(), Ink::ink3()));
    }
    if self.stand.focus {
      focus_ring(&pen, r.expand2(vec2(4.0, 4.0)), Cut::NONE);
    }
    Rated { scale, asked, rungs: out }
  }
}

#[cfg(test)]
mod tests {
  use super::held;

  #[test]
  fn the_post_is_held_where_it_comes_by_a_rung_and_free_between_them() {
    let rungs = [0.0, 0.4, 0.5, 1.0];
    let to = |most: f32, at: f32| held(rungs.into_iter().filter(|r| *r <= most), most, at, 0.02);
    assert_eq!([to(1.0, 0.39), to(1.0, 0.42), to(1.0, 0.46), to(1.0, 0.49)], [0.4, 0.4, 0.46, 0.5]);
    assert_eq!([to(1.0, -3.0), to(1.0, 7.0), to(0.5, 0.9)], [0.0, 1.0, 0.5], "and no further than the ends");
  }
}
