//! The marks the controls are made of (ui/kit/kit.css): hairlines of a pixel, boxes with their corners cut and their edges marked as a
//! target's are, contacts and the blades between them, the cells of the honeycomb, and the light round what is lit.
//!
//! A drawing mixes a colour at a strength with the plate under it on sRGB values, as a browser does. A window whose scene is in linear light
//! would mix the two otherwise, and a faint fill or a hairline come out a good deal brighter than it is drawn: so a [`Pen`] knows the colour
//! the plate under it comes to, mixes with it once, and lays the opaque result down ([`Pen::mix`]).

use egui::{epaint::RectShape, pos2, text::LayoutJob, vec2, Align, Color32, Context, Id, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};

use crate::{
  icons::Icons,
  line,
  theme::{self, Ink},
};

/// The colour the plate under `ui`'s controls comes to, from here on ([`Pen::of`]).
pub fn stand_on(ui: &mut Ui, plate: Color32) {
  ui.visuals_mut().panel_fill = plate;
}

fn linear_id() -> Id {
  Id::unique("controls: the target is in linear light")
}

/// Whether what egui draws in `ctx` is blended in linear light, as a window's is, or on sRGB values, as a picture's.
pub fn blends_in_linear(ctx: &Context, is: bool) {
  ctx.data_mut(|d| d.insert_temp(linear_id(), is));
}

/// What a control is drawn with: a painter, the colour the plate under it comes to, and how strong it is drawn (a control that cannot be
/// used now stands at four tenths).
#[derive(Clone)]
pub struct Pen {
  pub p: Painter,
  pub on: Color32,
  fade: f32,
  linear: bool,
}

/// How far each corner of a box is cut.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cut {
  pub tl: f32,
  pub tr: f32,
  pub br: f32,
  pub bl: f32,
}

impl Cut {
  pub const NONE: Cut = Cut { tl: 0.0, tr: 0.0, br: 0.0, bl: 0.0 };
  /// A field's, a tool's: its upper right corner.
  pub const fn tr(c: f32) -> Cut {
    Cut { tl: 0.0, tr: c, br: 0.0, bl: 0.0 }
  }
  /// A button's: two opposite corners.
  pub const fn two(c: f32) -> Cut {
    Cut { tl: 0.0, tr: c, br: 0.0, bl: c }
  }
  /// A list's: its lower right corner.
  pub const fn br(c: f32) -> Cut {
    Cut { tl: 0.0, tr: 0.0, br: c, bl: 0.0 }
  }
  /// The message row's: its two lower ones.
  pub const fn low(c: f32) -> Cut {
    Cut { tl: 0.0, tr: 0.0, br: c, bl: c }
  }
}

/// The corners of `r` with `c` cut off them, from the upper left on clockwise.
pub fn cut_points(r: Rect, c: Cut) -> Vec<Pos2> {
  // (a corner not cut is one point: of two on one another egui sets each in by another way)
  let mut v = Vec::with_capacity(8);
  let mut corner = |cut: f32, a: Pos2, b: Pos2, whole: Pos2| {
    if cut > 0.0 {
      v.extend([a, b]);
    } else {
      v.push(whole);
    }
  };
  let (l, t, rt, b) = (r.min.x, r.min.y, r.max.x, r.max.y);
  corner(c.tl, pos2(l, t + c.tl), pos2(l + c.tl, t), r.min);
  corner(c.tr, pos2(rt - c.tr, t), pos2(rt, t + c.tr), pos2(rt, t));
  corner(c.br, pos2(rt, b - c.br), pos2(rt - c.br, b), r.max);
  corner(c.bl, pos2(l + c.bl, b), pos2(l, b - c.bl), pos2(l, b));
  v
}

/// A cell of the honeycomb in `r`, `d` in from its edges, from the top on clockwise.
pub fn hex_points(r: Rect, d: f32) -> [Pos2; 6] {
  let (w, h, x, y) = (r.width(), r.height(), r.min.x, r.min.y);
  let (up, side) = (d * 1.1547, d * 0.577);
  [
    pos2(x + w / 2.0, y + up),
    pos2(x + w - d, y + h / 4.0 + side),
    pos2(x + w - d, y + h * 0.75 - side),
    pos2(x + w / 2.0, y + h - up),
    pos2(x + d, y + h * 0.75 - side),
    pos2(x + d, y + h / 4.0 + side),
  ]
}

impl Pen {
  /// The pen of `ui`: its painter, and the plate it stands on ([`stand_on`]).
  pub fn of(ui: &Ui) -> Pen {
    Pen::on(ui.painter().clone(), ui.visuals().panel_fill)
  }

  /// A pen over the colour `on`.
  pub fn on(p: Painter, on: Color32) -> Pen {
    let linear = p.ctx().data(|d| d.get_temp(linear_id())).unwrap_or(false);
    Pen { p, on, fade: 1.0, linear }
  }

  /// Everything drawn with it `k` as strong.
  pub fn faded(mut self, k: f32) -> Pen {
    self.fade *= k;
    self
  }

  /// The same pen over a fill laid on the plate: what is drawn on that mixes with it.
  pub fn over(&self, on: Color32) -> Pen {
    Pen { on, ..self.clone() }
  }

  /// The same pen, drawing within `r` alone.
  pub fn within(&self, r: Rect) -> Pen {
    Pen { p: self.p.with_clip_rect(r.intersect(self.p.clip_rect())), ..self.clone() }
  }

  /// The colour `c`, as strong as the pen draws.
  pub fn ink(&self, c: Color32) -> Color32 {
    if self.fade < 1.0 {
      theme::over(theme::at(c, self.fade), self.on)
    } else {
      c
    }
  }

  /// `color-mix(in srgb, c k, transparent)` over the plate: opaque, mixed as the drawings mix it.
  pub fn mix(&self, c: Color32, k: f32) -> Color32 {
    theme::over(theme::at(c, k * self.fade), self.on)
  }

  /// `c` at a strength of the ladder (`--k-s3`) over the plate.
  pub fn at(&self, c: Color32, token: &str) -> Color32 {
    self.mix(c, theme::strength(token))
  }

  /// A colour to lay down where what lies under it is to show through (a light that falls off, a box over the cells), or where a mark on no plate is to
  /// have no more of the halo than it is strong: `c` at `k` as it comes out over the plate on sRGB values, whichever way the target blends.
  pub fn veil(&self, c: Color32, k: f32) -> Color32 {
    let k = k * self.fade;
    if !self.linear {
      return theme::at(c, k);
    }
    // (egui takes a colour with its alpha multiplied into it to linear light as it is, and blends it there: so the light that the plate, seen through it,
    // is short of; and where the mix is darker than what would come through, no more comes through than makes it)
    let ch = |c: Color32| [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0);
    let (on, top) = (ch(self.on), ch(c));
    let want = [0, 1, 2].map(|i| theme::to_linear(on[i] + (top[i] - on[i]) * k));
    let under = on.map(theme::to_linear);
    let a = (0..3).filter(|&i| under[i] > 0.0).map(|i| 1.0 - want[i] / under[i]).fold(k, f32::max).clamp(0.0, 1.0);
    let of = |v: f32| (v * 255.0).round() as u8;
    let [r, g, b] = [0, 1, 2].map(|i| of(theme::from_linear((want[i] - (1.0 - a) * under[i]).max(0.0))));
    Color32::from_rgba_premultiplied(r, g, b, of(a))
  }

  /// A rectangle filled with `c`.
  pub fn rect(&self, r: Rect, c: Color32) {
    let pixel = 1.0 / self.p.ctx().pixels_per_point();
    if r.width().max(r.height()) <= 2.0 * pixel {
      self.spots(std::iter::once(r), c);
    } else {
      self.p.rect_filled(r, 0.0, c);
    }
  }
  /// Small rectangles of `c`, whole pixels each. (egui takes a rectangle of a pixel or two for a line down its middle, from pixel to pixel: of
  /// one a pixel high nothing is left.)
  fn spots(&self, of: impl Iterator<Item = Rect>, c: Color32) {
    let ppp = self.p.ctx().pixels_per_point();
    let mut m = egui::Mesh::default();
    for r in of.filter(|r| r.is_positive()) {
      let min = (r.min * ppp).round();
      let size = (r.size() * ppp).round().max(Vec2::splat(1.0));
      m.add_colored_rect(Rect::from_min_size(min / ppp, size / ppp), c);
    }
    if !m.is_empty() {
      self.p.add(Shape::mesh(m));
    }
  }
  /// A hairline across, its row of pixels from `y`.
  pub fn h(&self, x0: f32, x1: f32, y: f32, c: Color32) {
    self.rect(Rect::from_min_max(pos2(x0, y), pos2(x1, y + 1.0)), c);
  }
  /// A hairline down, its column of pixels from `x`.
  pub fn v(&self, x: f32, y0: f32, y1: f32, c: Color32) {
    self.rect(Rect::from_min_max(pos2(x, y0), pos2(x + 1.0, y1)), c);
  }
  /// A hairline from middle to middle.
  pub fn line(&self, a: Pos2, b: Pos2, c: Color32) {
    self.p.line_segment([a, b], Stroke::new(1.0, c));
  }
  /// A hairline across in dashes, `on` drawn and `off` left out.
  pub fn dashes(&self, x0: f32, x1: f32, y: f32, (on, off): (f32, f32), c: Color32) {
    let n = ((x1 - x0) / (on + off)).ceil().max(0.0) as usize;
    let at = |i: usize| x0 + i as f32 * (on + off);
    self.spots((0..n).map(|i| Rect::from_min_max(pos2(at(i), y), pos2((at(i) + on).min(x1), y + 1.0))), c);
  }
  /// Points along a line, `apart` one from the next.
  pub fn dots(&self, a: Pos2, b: Pos2, apart: f32, c: Color32) {
    let v = b - a;
    let n = (v.length() / apart).floor() as usize;
    for i in 0..=n {
      let q = a + v.normalized() * (i as f32 * apart);
      self.p.circle_filled(q, 0.6, c);
    }
  }
  /// A contact: a ring of `r` with the ground in it.
  pub fn ring(&self, at: Pos2, r: f32, c: Color32) {
    // (egui draws a circle's stroke outside it, a drawing on it)
    self.p.circle(at, r - 0.5, self.on, Stroke::new(1.0, c));
  }
  /// A junction.
  pub fn dot(&self, at: Pos2, r: f32, c: Color32) {
    self.p.circle_filled(at, r, c);
  }
  /// A polygon of `c`.
  pub fn poly(&self, v: Vec<Pos2>, c: Color32) {
    self.p.add(Shape::convex_polygon(v, c, Stroke::NONE));
  }
  /// `r` with each edge on the device pixel nearest it, from half way the one below: where a browser paints a box that stands between two.
  pub fn whole(&self, r: Rect) -> Rect {
    let ppp = self.p.ctx().pixels_per_point();
    let on = |v: f32| line::on_pixel(v, ppp);
    Rect::from_min_max(pos2(on(r.min.x), on(r.min.y)), pos2(on(r.max.x), on(r.max.y)))
  }
  /// `r` with its corners cut, filled.
  pub fn cut(&self, r: Rect, cut: Cut, c: Color32) {
    if cut == Cut::NONE {
      self.rect(r, c);
    } else {
      self.poly(cut_points(r, cut), c);
    }
  }

  /// The edge of `r` marked as a target's is: at every corner a hairline each way, `m` long, and along a cut the hairline of the cut. As
  /// long as the sides, it is the whole edge.
  pub fn marks(&self, r: Rect, cut: Cut, m: f32, c: Color32) {
    let (l, t, rt, b) = (r.min.x, r.min.y, r.max.x, r.max.y);
    let across = |x0: f32, x1: f32, y: f32| {
      if x1 > x0 {
        self.h(x0, x1, y, c);
      }
    };
    let down = |x: f32, y0: f32, y1: f32| {
      if y1 > y0 {
        self.v(x, y0, y1, c);
      }
    };
    // the arms of each corner that is not cut, no further than the next corner's cut
    if cut.tl == 0.0 {
      across(l, (l + m).min(rt - cut.tr), t);
      down(l, t, (t + m).min(b - cut.bl));
    }
    if cut.br == 0.0 {
      across((rt - m).max(l + cut.bl), rt, b - 1.0);
      down(rt - 1.0, (b - m).max(t + cut.tr), b);
    }
    if cut.tr == 0.0 {
      across((rt - m).max(l + cut.tl), rt, t);
      down(rt - 1.0, t, (t + m).min(b - cut.br));
    }
    if cut.bl == 0.0 {
      across(l, (l + m).min(rt - cut.br), b - 1.0);
      down(l, (b - m).max(t + cut.tl), b);
    }
    self.cuts(r, cut, c);
  }

  /// The hairlines along the corners cut off `r`, just inside them.
  fn cuts(&self, r: Rect, cut: Cut, c: Color32) {
    let (l, t, rt, b) = (r.min.x, r.min.y, r.max.x, r.max.y);
    let s = 0.354;
    if cut.tl > 0.0 {
      self.line(pos2(l + s, t + cut.tl + s), pos2(l + cut.tl + s, t + s), c);
    }
    if cut.tr > 0.0 {
      self.line(pos2(rt - cut.tr - s, t + s), pos2(rt - s, t + cut.tr + s), c);
    }
    if cut.br > 0.0 {
      self.line(pos2(rt - s, b - cut.br - s), pos2(rt - cut.br - s, b - s), c);
    }
    if cut.bl > 0.0 {
      self.line(pos2(l + cut.bl + s, b - s), pos2(l + s, b - cut.bl - s), c);
    }
  }

  /// The whole edge of `r`, a hairline inside it: the focus's, a plate's.
  pub fn edge(&self, r: Rect, cut: Cut, c: Color32) {
    let (l, t, rt, b) = (r.min.x, r.min.y, r.max.x, r.max.y);
    self.h(l + cut.tl, rt - cut.tr, t, c);
    self.h(l + cut.bl, rt - cut.br, b - 1.0, c);
    self.v(l, t + cut.tl, b - cut.bl, c);
    self.v(rt - 1.0, t + cut.tr, b - cut.br, c);
    self.cuts(r, cut, c);
  }

  /// Brackets at the two ends of `r`, their arms `n` long.
  pub fn brackets(&self, r: Rect, n: f32, c: Color32) {
    self.v(r.min.x, r.min.y, r.max.y, c);
    self.v(r.max.x - 1.0, r.min.y, r.max.y, c);
    for y in [r.min.y, r.max.y - 1.0] {
      self.h(r.min.x, r.min.x + n, y, c);
      self.h(r.max.x - n, r.max.x, y, c);
    }
  }

  /// `r` filled with `c`, from `k0` strong at its left to `k1` at its right.
  pub fn falloff(&self, r: Rect, c: Color32, k0: f32, k1: f32) {
    let (a, b) = (self.mix(c, k0), self.mix(c, k1));
    let mut m = egui::Mesh::default();
    for (x, col) in [(r.min.x, a), (r.max.x, b)] {
      m.colored_vertex(pos2(x, r.min.y), col);
      m.colored_vertex(pos2(x, r.max.y), col);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    self.p.add(Shape::mesh(m));
  }

  /// A ruler's ticks down from `y`, one every `step` from `x0`, `tall` high.
  pub fn ticks(&self, x0: f32, x1: f32, y: f32, step: f32, tall: f32, c: Color32) {
    let n = ((x1 - x0) / step).ceil().max(0.0) as usize;
    for x in (0..n).map(|i| x0 + i as f32 * step).filter(|x| *x < x1 - 0.5) {
      self.rect(Rect::from_min_size(pos2(x, y), vec2(1.0, tall)), c);
    }
  }

  /// Marks in a row, `on` wide with `off` between, across `r`: a band, a meter.
  pub fn band(&self, r: Rect, (on, off): (f32, f32), c: Color32) {
    let mut x = r.min.x;
    while x < r.max.x - 0.01 {
      self.rect(Rect::from_min_max(pos2(x, r.min.y), pos2((x + on).min(r.max.x), r.max.y)), c);
      x += on + off;
    }
  }

  /// The light round a lit thing in `r` (`filter: drop-shadow(0 0 3px …)`), where the thing covers `k` of it: a Gaussian of three points, in
  /// steps of a point and a half out from it, each as faint as what they lie on leaves it to be. A thin mark gives little light, as thin as it is.
  pub fn glow(&self, r: Rect, c: Color32, k: f32) {
    let thin = r.width().min(r.height());
    let mut above = 0.0;
    for (out, share) in steps(thin) {
      let at = r.expand(out);
      self.p.add(RectShape::filled(at, out, self.veil(c, (share - above) * k)));
      above = share;
    }
  }

  /// The same round a hairline from point to point.
  pub fn glow_line(&self, v: &[Pos2], closed: bool, c: Color32, k: f32) {
    let mut above = 0.0;
    for (out, share) in steps(1.0) {
      let stroke = Stroke::new(1.0 + 2.0 * out, self.veil(c, (share - above) * k));
      self.p.add(if closed { Shape::closed_line(v.to_vec(), stroke) } else { Shape::line(v.to_vec(), stroke) });
      above = share;
    }
  }

  /// A cell of the honeycomb in `r`, `d` in from its edges, filled.
  pub fn hex(&self, r: Rect, d: f32, c: Color32) {
    self.poly(hex_points(r, d).to_vec(), c);
  }
  /// And its outline, `w` wide.
  pub fn hex_line(&self, r: Rect, d: f32, w: f32, c: Color32) {
    self.p.add(Shape::closed_line(hex_points(r, d).to_vec(), Stroke::new(w, c)));
  }

  /// An icon `side` points a side, its upper left corner at `at`, as a browser draws it there.
  pub fn icon(&self, icons: &mut Icons, name: &str, at: Pos2, side: f32, tint: Color32) {
    let ppp = self.p.ctx().pixels_per_point();
    let (dx, dy) = (at.x * ppp, at.y * ppp);
    if let Some((t, px)) = icons.get_at_offset(self.p.ctx(), name, side, dx - dx.floor(), dy - dy.floor()) {
      let r = Rect::from_min_size(pos2(dx.floor() / ppp, dy.floor() / ppp), vec2(px as f32 / ppp, px as f32 / ppp));
      t.paint(&self.p, r, self.ink(tint));
    }
  }

  /// A line of words on a line box `line` high about `mid`, from `x`, about it or up to it. Where it lies.
  pub fn text(&self, x: f32, align: Align, on: (f32, f32), mut job: LayoutJob) -> Rect {
    if self.fade < 1.0 {
      for s in &mut job.sections {
        s.format.color = self.ink(s.format.color);
      }
    }
    line::set(&self.p, x, align, on, job)
  }

  /// [`Pen::text`] cut short with an ellipsis where it is wider than `room`. Where it lies, and whether it was cut.
  pub fn text_in(&self, x: f32, align: Align, on: (f32, f32), mut job: LayoutJob, room: f32) -> (Rect, bool) {
    let cut = line::cut(&self.p, &mut job, room.max(0.0)).is_some();
    (self.text(x, align, on, job), cut)
  }

  /// Words wrapped at `w`, their first line's box from `at`, `line` high each, `most` of them. How high they stand.
  pub fn words(&self, at: Pos2, line: f32, mut job: LayoutJob, w: f32, most: usize) -> f32 {
    if self.fade < 1.0 {
      for s in &mut job.sections {
        s.format.color = self.ink(s.format.color);
      }
    }
    let (g, h) = line::wrap(&self.p, line, job, w, most);
    self.p.galley(at, g, Color32::WHITE);
    h
  }

  /// How wide `job` is on one line.
  pub fn width(&self, job: &LayoutJob) -> f32 {
    line::width(&self.p, job)
  }
}

/// How much of a mark `thin` points across a Gaussian of three points leaves so far out from its edge, from the outermost step in.
fn steps(thin: f32) -> impl Iterator<Item = (f32, f32)> {
  // the share of a Gaussian under `x` deviations (Abramowitz and Stegun, 26.2.17)
  let under = |x: f32| {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let tail = (-x * x / 2.0).exp() * 0.398_942_3 * t * (0.319_381_53 + t * (-0.356_563_78 + t * (1.781_477_9 + t * (-1.821_255_9 + t * 1.330_274_4))));
    if x >= 0.0 {
      1.0 - tail
    } else {
      tail
    }
  };
  [7.5f32, 6.0, 4.5, 3.0, 1.5, 0.0].into_iter().map(move |out| {
    let d = (out - 0.75).max(-0.75);
    (out, under((d + thin) / 3.0) - under(d / 3.0))
  })
}

/// What of a convex polygon lies on the left of the line from `a` to `b` (as one walks it, y down: on the side of `keep`).
pub fn clipped(v: &[Pos2], a: Pos2, b: Pos2, keep: Pos2) -> Vec<Pos2> {
  let side = |q: Pos2| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
  let s = side(keep).signum();
  let mut out = Vec::with_capacity(v.len() + 1);
  for (i, &p) in v.iter().enumerate() {
    let q = v[(i + 1) % v.len()];
    let (dp, dq) = (side(p) * s, side(q) * s);
    if dp >= 0.0 {
      out.push(p);
    }
    if (dp > 0.0 && dq < 0.0) || (dp < 0.0 && dq > 0.0) {
      out.push(p + (q - p) * (dp / (dp - dq)));
    }
  }
  out
}

/// The way of a contact between two wires: open, its blade lifted; closed; or left out, a dashed wire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tap {
  #[default]
  Plain,
  Open,
  Closed,
  Out,
}

impl Pen {
  /// A row's tap off a list's wire (`.k-list > div::before`), the wire at `x`, about `mid`: a junction, then a hairline 17 long, with a
  /// contact in it where the row can be on.
  pub fn tap(&self, x: f32, mid: f32, tap: Tap, c: Color32) {
    let y = mid - 0.5;
    let at = |dx: f32| x + 0.5 + dx;
    self.dot(pos2(at(0.0), mid), 2.0, c);
    match tap {
      Tap::Plain => self.h(at(0.0), at(16.5), y, c),
      Tap::Out => self.dashes(at(2.5), at(16.5), y, (2.0, 2.2), c),
      Tap::Open | Tap::Closed => {
        self.h(at(0.0), at(4.0), y, c);
        self.h(at(16.5), at(19.5), y, c);
        if tap == Tap::Closed {
          self.h(at(8.0), at(12.5), y, c);
        } else {
          self.line(pos2(at(7.8), mid - 1.1), pos2(at(14.5), mid - 5.8), c);
        }
        self.ring(pos2(at(6.0), mid), 2.0, c);
        self.ring(pos2(at(14.5), mid), 2.0, c);
      }
    }
  }
}

/// The ink for a number on a state's colour: dark on a light one.
pub fn on_colour(c: Color32) -> Color32 {
  let l = |v: u8| (v as f32 / 255.0).powf(2.2);
  if 0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b()) > 0.22 {
    Color32::from_rgb(4, 18, 26)
  } else {
    Color32::WHITE
  }
}

/// `color-mix(in srgb, a k, b)`.
pub fn between(a: Color32, k: f32, b: Color32) -> Color32 {
  let f = |x: u8, y: u8| (x as f32 * k + y as f32 * (1.0 - k)).round() as u8;
  Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// A float plate's fill (`.k-plate.k-float.k-s2`): the chrome at a tenth over the ground at 82 %, composited once as a drawing composites them, and one
/// colour. What lies behind it shows through.
pub fn float() -> Color32 {
  theme::over(theme::at(Ink::chrome(), theme::strength("--k-s2")), theme::at(Ink::bg(), 0.82))
}

/// The plate of what comes up over the rest (a list, a tip, a question, the message row): the ground with the chrome at 15 %.
pub fn pop() -> Color32 {
  theme::over(theme::at(Ink::chrome(), theme::strength("--k-s3")), Ink::bg())
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A faint colour over a plate comes out the drawing's mix of the two, on a target that blends on sRGB values and on one that does in linear light,
  /// as egui's shader does either; and half of what lies behind a half of it shows through.
  #[test]
  fn a_veil_comes_out_as_it_is_drawn_whichever_way_the_target_blends() {
    let ctx = Context::default();
    let p = ctx.debug_painter();
    let [ground, plate, light] = [Color32::from_rgb(3, 8, 13), Color32::from_rgb(20, 29, 48), Color32::from_rgb(130, 190, 233)];
    for (on, c) in [(ground, light), (plate, light), (plate, ground), (light, ground), (ground, ground)] {
      for k in [0.02, 0.05, 0.1, 0.35, 0.8, 1.0] {
        for linear in [false, true] {
          let v = Pen { p: p.clone(), on, fade: 1.0, linear }.veil(c, k);
          let a = v.a() as f32 / 255.0;
          for (v, on, c) in [(v.r(), on.r(), c.r()), (v.g(), on.g(), c.g()), (v.b(), on.b(), c.b())].map(|t| (t.0 as f32 / 255.0, t.1 as f32 / 255.0, t.2 as f32 / 255.0)) {
            let got = if linear { theme::from_linear(theme::to_linear(v) + (1.0 - a) * theme::to_linear(on)) } else { v + (1.0 - a) * on };
            assert!((got - (on + (c - on) * k)).abs() < 1.6 / 255.0, "{c} at {k} over {on}, linear {linear}: {got}");
          }
          assert!(k > 0.5 || a < 0.75, "what is behind shows through: {a} at {k}");
        }
      }
    }
  }

  #[test]
  fn a_box_has_a_point_a_corner_and_two_where_one_is_cut() {
    let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(40.0, 20.0));
    assert_eq!(cut_points(r, Cut::NONE).len(), 4);
    let two = cut_points(r, Cut::two(7.0));
    assert_eq!(two.len(), 6);
    assert!(two.contains(&pos2(33.0, 0.0)) && two.contains(&pos2(40.0, 7.0)) && two.contains(&pos2(7.0, 20.0)) && two.contains(&pos2(0.0, 13.0)));
  }

  #[test]
  fn a_mix_over_the_plate_is_the_browsers_on_srgb_values() {
    let on = Color32::from_rgb(10, 20, 30);
    // color-mix(in srgb, #c86432 25%, transparent) over #0a141e: a quarter of the way there in each channel
    let m = theme::over(theme::at(Color32::from_rgb(200, 100, 50), 0.25), on);
    for (got, want) in [(m.r(), 57.5), (m.g(), 40.0), (m.b(), 35.0)] {
      assert!((got as f32 - want).abs() <= 1.5, "{m:?}");
    }
    assert_eq!(m.a(), 255, "opaque: the target's way of blending has no say in it");
  }

  #[test]
  fn the_light_round_a_thing_falls_off_from_it_and_a_thin_thing_gives_little() {
    let of = |thin: f32| steps(thin).map(|s| s.1).collect::<Vec<_>>();
    let (hair, wide) = (of(1.0), of(40.0));
    assert!(hair.windows(2).all(|w| w[0] < w[1]) && wide.windows(2).all(|w| w[0] < w[1]), "stronger step by step inwards");
    assert!((hair[5] - 0.13).abs() < 0.02, "a hairline at its middle: {hair:?}");
    assert!((wide[5] - 0.6).abs() < 0.05 && wide[0] < 0.02, "the edge of something wide: {wide:?}");
  }

  #[test]
  fn a_polygon_is_cut_along_a_line() {
    let q = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
    let c = clipped(&q, pos2(0.0, 4.0), pos2(6.0, 10.0), pos2(9.0, 1.0));
    assert_eq!(c.len(), 5);
    assert!(c.contains(&pos2(0.0, 4.0)) && c.contains(&pos2(6.0, 10.0)) && !c.contains(&pos2(0.0, 10.0)));
    assert!(clipped(&q, pos2(20.0, 0.0), pos2(20.0, 10.0), pos2(30.0, 0.0)).is_empty());
  }

  #[test]
  fn a_number_is_dark_on_a_light_state_and_white_on_a_dark_one() {
    assert_eq!(on_colour(Color32::from_rgb(255, 255, 0)), Color32::from_rgb(4, 18, 26));
    assert_eq!(on_colour(Color32::from_rgb(89, 89, 255)), Color32::WHITE);
  }
}
