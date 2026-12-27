//! What stands over everything for a while: a tip, a window that stands alone, a question that cannot wait, the message row, the letters that
//! name controls; and the head of a window of its own.

use egui::{epaint::Shadow, pos2, text::LayoutJob, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::{
  draw::{self, Cut},
  face, focus_ring,
  icons::Icons,
  id_of, key_job, line, named, progress,
  theme::{self, Ink},
  touch, Badge, Ctl, Pen, Pic, Stand, Tint, Under,
};

/// What a thing is (`.k-tip`): its name and its key; under them what it says of itself, wrapped, and why it cannot be used now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tip<'a> {
  pub name: &'a str,
  pub key: Option<&'a str>,
  pub body: Option<&'a str>,
  pub why: Option<&'a str>,
  /// in the words' own lines, as code: a line cut short elsewhere
  pub mono: bool,
  /// the room after its last line for a figure something else writes there, which changes by itself
  pub live: f32,
}

/// A line of a tip's name.
const NAME: f32 = 16.5;

/// What a tip is laid out to: how large it is, its name, or where it takes more than a line that, and its lines, each part with how high it stands.
struct Parts {
  size: Vec2,
  name: LayoutJob,
  broken: Option<std::sync::Arc<egui::Galley>>,
  lines: Vec<(std::sync::Arc<egui::Galley>, f32)>,
}

/// Where a tip lies, and in it the room for its live figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tipped {
  pub r: Rect,
  pub live: Rect,
}

/// How a tip hangs from its thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hangs {
  /// its upper left corner here: from an edge the thing stands on
  At(Pos2),
  /// its lower left corner here: over something
  Over(Pos2),
  /// led from the thing, by a ring at its corner and a line with one elbow, to wherever there is room
  From(Rect),
}

impl<'a> Tip<'a> {
  pub fn new(name: &'a str) -> Self {
    Tip { name, ..Default::default() }
  }
  pub fn key(mut self, key: Option<&'a str>) -> Self {
    self.key = key;
    self
  }
  pub fn body(mut self, body: Option<&'a str>) -> Self {
    self.body = body.filter(|b| !b.is_empty());
    self
  }
  pub fn why(mut self, why: Option<&'a str>) -> Self {
    self.why = why;
    self
  }
  pub fn mono(mut self) -> Self {
    self.mono = true;
    self
  }
  pub fn live(mut self, w: f32) -> Self {
    self.live = w;
    self
  }

  /// All it says, for a reader of the screen: the name and the key two apart, then its lines.
  pub fn said(&self) -> String {
    let mut t = self.name.to_string();
    if let Some(k) = self.key {
      t = format!("{t}  {k}");
    }
    for l in [self.why, self.body].into_iter().flatten() {
      t = format!("{t}\n{l}");
    }
    t
  }

  /// How wide its lines and its name get, in a window so wide: no wider than leaves it four from the edges.
  fn most(&self, window: f32) -> (f32, f32) {
    let room = (window - 8.0 - 26.0).max(80.0);
    (room.min(if self.mono { 720.0 } else { 326.0 }), room.min(500.0))
  }

  fn parts(&self, p: &Painter, window: f32) -> Parts {
    let (most, most_name) = self.most(window);
    // (a power of two is raised, as on the scales it is read on)
    let name = crate::raised(self.name, face::label600(), Ink::ink());
    let key = self.key.map_or(0.0, |k| 12.0 + line::width(p, &key_job(k, 12.0, false)));
    let one = line::width(p, &name) + key;
    // (one too long for a line, or for the window: on as many as it takes, the key after the last of its words)
    let broken = (one > most_name).then(|| line::wrap(p, NAME, name.clone(), (most_name - key).max(40.0), 14).0);
    let mut w = broken.as_ref().map_or(one, |g| g.size().x.max(end_of(g) + key));
    let mut h = 9.0 + NAME * broken.as_ref().map_or(1, |g| g.rows.len()) as f32;
    let mut lines = Vec::new();
    for (t, c) in [(self.why, Ink::hot()), (self.body, Ink::ink2())] {
      let Some(t) = t else { continue };
      let mut job = LayoutJob::default();
      for (i, l) in t.split('\n').enumerate() {
        if i > 0 {
          job.append("\n", 0.0, egui::TextFormat { font_id: face::body(), color: c, ..Default::default() });
        }
        crate::append(&mut job, if self.mono { face::plain(l, face::mono(), c) } else { crate::raised(l, face::body(), c) });
      }
      let (g, high) = line::wrap(p, 15.0, job, most, 14);
      w = w.max(g.size().x);
      h += 5.0 + high;
      lines.push((g, high));
    }
    if self.live > 0.0 {
      match lines.last() {
        Some((g, _)) => w = w.max(end_of(g) + self.live),
        None => {
          w = w.max(self.live);
          h += 20.0;
        }
      }
    }
    Parts { size: vec2((12.0 + w + 14.0).round(), (h + 10.0).round()), name, broken, lines }
  }

  /// It, `hangs` as asked, within `window`.
  pub fn draw(&self, p: &Painter, hangs: Hangs, window: Rect) -> Tipped {
    let Parts { size, name, broken, lines } = self.parts(p, window.width());
    let whole = |q: Pos2| pos2(q.x.round(), q.y.round());
    let within = |q: Pos2| pos2(q.x.min(window.max.x - size.x - 4.0).max(window.min.x), q.y.min(window.max.y - size.y - 4.0).max(window.min.y));
    let (at, lead) = match hangs {
      Hangs::At(q) => (within(q), None),
      Hangs::Over(q) => (within(pos2(q.x, q.y - size.y)), None),
      Hangs::From(r) => {
        // under it and to the right; where there is no room, to the left, or over it
        let left = r.center().x + 24.0 + size.x > window.max.x - 4.0;
        let up = r.max.y + 10.0 + size.y > window.max.y - 4.0;
        let ring = pos2(r.center().x, if up { r.min.y - 5.0 } else { r.max.y + 5.0 });
        let (sx, sy) = (if left { -1.0 } else { 1.0 }, if up { -1.0 } else { 1.0 });
        let x = if left { ring.x - 24.0 - size.x } else { ring.x + 24.0 };
        let y = if up { ring.y - 10.0 - size.y } else { ring.y + 10.0 };
        let at = whole(pos2(x.max(window.min.x + 4.0), y.max(window.min.y + 4.0)));
        (at, Some((ring, sx, sy)))
      }
    };
    let r = Rect::from_min_size(whole(at), size);
    let pen = Pen::on(p.clone(), draw::pop());
    if let Some((c, sx, sy)) = lead {
      // the ring where it lands, down at 45°, then on to its edge
      let c = pos2(c.x.floor() + 0.5, c.y.floor() + 0.5);
      let elbow = c + vec2(11.0 * sx, 11.0 * sy);
      let end = pos2(if sx > 0.0 { r.min.x } else { r.max.x }, elbow.y + 11.0 * sy);
      let y = end.y.clamp(r.min.y + 0.5, r.max.y - 0.5);
      pen.p.circle_stroke(c, 3.5, egui::Stroke::new(1.0, Ink::glow()));
      pen.line(c + vec2(2.5 * sx, 2.5 * sy), elbow, Ink::glow());
      pen.line(elbow, pos2(elbow.x, y), Ink::glow());
      pen.line(pos2(elbow.x, y), pos2(end.x, y), Ink::glow());
    }
    pen.rect(r, pen.on);
    pen.edge(r, Cut::NONE, pen.mix(Ink::chrome2(), 0.38));
    pen.h(r.min.x, r.max.x, r.min.y, Ink::glow());
    // the name and the key on one baseline
    let mut top = r.min.y + 9.0;
    let end = match broken {
      None => pen.text(r.min.x + 12.0, Align::Min, (top + NAME / 2.0, NAME), name).max.x,
      Some(g) => {
        let (end, high) = (end_of(&g), NAME * (g.rows.len() - 1) as f32);
        p.galley(pos2(r.min.x + 12.0, top), g, Color32::WHITE);
        top += high;
        r.min.x + 12.0 + end
      }
    };
    if let Some(k) = self.key {
      let ppp = p.ctx().pixels_per_point();
      let base = line::base(&face::label600(), top, NAME, ppp);
      line::put(p, end + 12.0, Align::Min, base, key_job(k, 12.0, false));
    }
    let mut y = top + NAME;
    let mut live = Rect::from_min_size(pos2(r.min.x + 12.0, y + 5.0), vec2(self.live, 15.0));
    for (g, high) in lines {
      y += 5.0 + high;
      live = Rect::from_min_size(pos2(r.min.x + 12.0 + end_of(&g), y - 15.0), vec2(self.live, 15.0));
      p.galley(pos2(r.min.x + 12.0, y - high), g, Color32::WHITE);
    }
    Tipped { r, live }
  }
}

/// Where the last of a galley's lines ends.
fn end_of(g: &egui::Galley) -> f32 {
  g.rows.last().map_or(0.0, |r| r.pos.x + r.row.size.x)
}

/// Where the flag of `control` stands with nothing over it: on its corner, 15 over it; or `within` it, where another control is over it and the
/// flag would lie on that: the same 12 lower.
fn flag_at(control: Rect, within: bool) -> Pos2 {
  pos2((control.min.x - 3.0).round(), (control.min.y - if within { 3.0 } else { 15.0 }).round())
}

/// Which of `controls` have others so near over or under them that a flag over one lies on another: rows of a list, cells of a honeycomb. Each of
/// those has its flag within it, and so what stands in a row with one of them.
pub fn crowded(controls: &[Rect]) -> Vec<bool> {
  let flag: Vec<Rect> = controls.iter().map(|&r| Rect::from_min_size(flag_at(r, false), vec2(20.0, 14.0))).collect();
  let mut out = vec![false; controls.len()];
  for (i, f) in flag.iter().enumerate() {
    for (j, r) in controls.iter().enumerate() {
      // (one that has the other in it is over it nowhere)
      if i != j && f.shrink(1.0).intersects(*r) && !r.contains_rect(controls[i]) {
        (out[i], out[j]) = (true, true);
      }
    }
  }
  let beside = |a: Rect, b: Rect| (a.min.y - b.min.y).abs() < 1.0 && (a.height() - b.height()).abs() < 1.0 && a.x_range().expand(8.0).intersects(b.x_range());
  let mut from: Vec<usize> = (0..controls.len()).filter(|&i| out[i]).collect();
  while let Some(j) = from.pop() {
    for i in 0..controls.len() {
      if !out[i] && beside(controls[i], controls[j]) {
        out[i] = true;
        from.push(i);
      }
    }
  }
  out
}

/// A flag with the letters that name a control (`.k-hint`), on a stem at its corner, or `within` it ([`crowded`]): `typed` of them are typed
/// already, and warm.
pub fn hint(p: &Painter, control: Rect, letters: &str, typed: usize, window: Rect, within: bool) {
  let mut job = LayoutJob::default();
  let warm = Color32::from_rgb(0xA8, 0x48, 0x1C);
  for (i, c) in letters.to_uppercase().chars().enumerate() {
    let font_id = egui::FontId::new(10.0, theme::bold());
    job.append(&c.to_string(), 0.0, egui::TextFormat { font_id, color: if i < typed { warm } else { Ink::bg() }, extra_letter_spacing: 0.4, ..Default::default() });
  }
  let w = (line::width(p, &job) + 9.0).round();
  // (at the window's top, on it)
  let at = flag_at(control, within);
  let at = pos2(at.x.clamp(window.min.x, window.max.x - w), at.y.max(window.min.y));
  let r = Rect::from_min_size(at, vec2(w, 14.0));
  let pen = Pen::on(p.clone(), Ink::glow());
  pen.v(r.min.x, r.min.y, (r.min.y + 19.0).max(r.max.y), Ink::glow());
  pen.poly(vec![r.min, pos2(r.max.x, r.min.y), pos2(r.max.x - 4.0, r.max.y), pos2(r.min.x, r.max.y)], Ink::glow());
  pen.text(r.min.x + 4.0, Align::Min, (r.center().y, 10.0), job);
}

/// The kind of what is said, by its bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Said {
  /// a word of the program's
  #[default]
  Word,
  /// work in flight
  Work,
  /// a refusal
  Refused,
}

/// The message row (`.k-toast`): one sentence that comes and goes. Its tag says of what kind it is; a refusal is striped, and says what was
/// asked, what stopped it, and what can be done next; work in flight has how much of it is done.
#[derive(Clone, Copy, Debug, Default)]
pub struct Toast<'a> {
  pub said: Said,
  /// what it is about, in a word or two
  pub tag: &'a str,
  pub icon: &'a str,
  /// what it begins with, stronger; the sentence; and what follows, fainter
  pub bold: &'a str,
  pub words: &'a str,
  pub then: &'a str,
  pub key: Option<&'a str>,
  /// how much of it is done
  pub done: Option<f32>,
}

impl Toast<'_> {
  fn job(&self) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (t, f, c) in [(self.bold, face::body600(), Ink::ink()), (self.words, face::body(), Ink::ink()), (self.then, face::body(), Ink::ink3())] {
      if !t.is_empty() {
        let t = if job.text.is_empty() { t.to_string() } else { format!(" {t}") };
        crate::append(&mut job, crate::sentence(&t, f, c));
      }
    }
    job
  }
  fn top(&self) -> f32 {
    if self.said == Said::Refused {
      14.0
    } else {
      9.0
    }
  }
  /// The tag's room, and the sentence's.
  fn room(&self, p: &Painter, w: f32) -> (f32, f32) {
    let tag = line::width(p, &theme::tag_job(self.tag)) + 21.0;
    let right = self.key.map_or(0.0, |k| 14.0 + line::width(p, &key_job(k, 10.0, false))) + self.done.map_or(0.0, |_| 14.0 + 44.0);
    (tag, w - 18.0 - tag - 14.0 - right - 16.0)
  }

  pub fn high(&self, p: &Painter, w: f32) -> f32 {
    let (_, room) = self.room(p, w);
    let words = line::wrap(p, 16.2, self.job(), room, 4).1;
    let h = self.top() + words.max(16.2) + 9.0 + self.done.map_or(0.0, |_| 17.0);
    h.max(38.0).ceil()
  }

  /// It in `r`, let down from what is over it by two hairlines where `hung`. `text`: all it says, for a reader of the screen. Of work in
  /// flight it draws the spinner's track, and says where: what turns it is the caller's.
  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect, hung: f32, text: &str) -> (Response, Option<Rect>) {
    let pen = Pen::on(ui.painter().clone(), draw::pop());
    let bar = match self.said {
      Said::Word => Ink::chrome2(),
      Said::Work => Ink::hot(),
      Said::Refused => Ink::warn(),
    };
    if hung > 0.0 {
      let c = pen.mix(Ink::chrome2(), 0.7);
      for x in [r.min.x + 30.0, r.max.x - 31.0] {
        pen.v(x, r.min.y - hung, r.min.y, c);
      }
    }
    pen.p.add(Shadow { offset: [0, 8], blur: 30, spread: 0, color: Color32::from_black_alpha(200) }.as_shape(r.shrink(4.0), 0.0));
    let cut = Cut::low(9.0);
    pen.cut(r, cut, pen.on);
    pen.edge(r, cut, pen.mix(bar, 0.45));
    if self.said == Said::Refused {
      stripes(&pen, Rect::from_min_size(r.min, vec2(r.width(), 5.0)), 0.0, bar);
    } else {
      pen.rect(Rect::from_min_size(r.min, vec2(r.width(), 2.0)), bar);
    }
    let (tag, room) = self.room(&pen.p, r.width());
    let (g, words) = line::wrap(&pen.p, 16.2, self.job(), room, 4);
    // (one line stands in the middle of the least it is high)
    let free = r.height() - self.top() - 9.0 - self.done.map_or(0.0, |_| 17.0);
    let mid = r.min.y + self.top() + words.max(free) / 2.0;
    let ink = draw::between(bar, 0.75, Ink::ink());
    let mut spins = None;
    if self.icon.is_empty() {
      let c = pos2(r.min.x + 18.0 + 7.0, mid.round() + 0.5);
      spinner_track(&pen, c);
      spins = Some(Rect::from_center_size(c, Vec2::splat(9.0)));
    } else {
      pen.icon(icons, self.icon, pos2(r.min.x + 18.0, (mid - 7.0).round()), 14.0, ink);
    }
    let mut job = theme::tag_job(self.tag);
    job.sections.iter_mut().for_each(|s| s.format.color = ink);
    pen.text(r.min.x + 39.0, Align::Min, (mid, 12.0), job);
    pen.p.galley(pos2(r.min.x + 18.0 + tag + 14.0, mid - words / 2.0), g, Color32::WHITE);
    let mut x = r.max.x - 16.0;
    if let Some(k) = self.key {
      x = pen.text(x, Align::Max, (mid, 10.0), key_job(k, 10.0, false)).min.x - 14.0;
    }
    if let Some(d) = self.done {
      pen.text(x, Align::Max, (mid, 16.2), theme::job(&format!("{:.0} %", 100.0 * d), face::body(), Ink::ink()));
      progress(&pen, Rect::from_min_max(pos2(r.min.x + 18.0, r.max.y - 17.0), pos2(r.max.x - 16.0, r.max.y - 11.0)), d);
    }
    (crate::said(ui, r, text), spins)
  }
}

/// A quarter of a circle of nine about `c`, on its track (`.k-spin`): work whose end is not known.
pub fn spinner(pen: &Pen, c: Pos2) {
  let at = |a: f32| c + 4.0 * Vec2::angled(a.to_radians());
  spinner_track(pen, c);
  let arc = (0..=6).map(|i| at(-135.0 + 15.0 * i as f32)).collect();
  pen.p.add(egui::Shape::line(arc, egui::Stroke::new(1.0, pen.ink(Ink::hot()))));
}

/// The circle a spinner turns on.
pub fn spinner_track(pen: &Pen, c: Pos2) {
  pen.p.circle_stroke(c, 4.0, egui::Stroke::new(1.0, pen.at(Ink::chrome(), "--k-s4")));
}

/// A warning's stripes across `r`, five and five at 45°, its lower left corner cut by `cut`.
pub fn stripes(pen: &Pen, r: Rect, cut: f32, c: Color32) {
  let (a, b) = (pos2(r.min.x, r.max.y - cut), pos2(r.min.x + cut, r.max.y));
  let within = pen.within(r);
  let lay = |v: Vec<Pos2>, c: Color32| {
    let v = if cut > 0.0 { draw::clipped(&v, a, b, pos2(r.max.x, r.min.y)) } else { v };
    if v.len() > 2 {
      within.poly(v, c);
    }
  };
  lay(draw::cut_points(r, Cut::NONE), pen.mix(c, 0.14));
  let (step, h) = (14.142, r.height());
  let mut x = r.min.x - h - step;
  while x < r.max.x + h {
    lay(vec![pos2(x, r.max.y), pos2(x + h, r.min.y), pos2(x + h + step / 2.0, r.min.y), pos2(x + step / 2.0, r.max.y)], c);
    x += step;
  }
}

/// The frame of a window that stands alone (`.k-dialog`): the panel's plate, its two corners that are not cut framed, a ruler under its head.
/// Its body lies between ([`Dialog::body`]).
#[derive(Clone, Copy, Debug)]
pub struct Dialog<'a> {
  pub title: &'a str,
  pub icon: &'a str,
  pub badges: &'a [&'a str],
  /// what stands at its foot, beside the buttons that end it
  pub foot: &'a str,
}

impl Dialog<'_> {
  pub const HEAD: f32 = 52.0;
  pub const FOOT: f32 = 51.0;

  /// What lies between its head and its foot.
  pub fn body(r: Rect) -> Rect {
    Rect::from_min_max(pos2(r.min.x + 22.0, r.min.y + Self::HEAD + 12.0), pos2(r.max.x - 22.0, r.max.y - Self::FOOT - 12.0))
  }

  /// Its plate in `r`, its head and its foot; the colour its body stands on; and its close button.
  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> (Color32, Response) {
    let on = theme::over(theme::at(Ink::chrome(), theme::strength("--k-s2")), Ink::bg());
    let pen = Pen::on(ui.painter().clone(), on);
    pen.p.add(Shadow { offset: [0, 18], blur: 80, spread: 0, color: Color32::BLACK }.as_shape(r, 0.0));
    let cut = Cut { tl: 12.0, tr: 0.0, br: 12.0, bl: 0.0 };
    pen.cut(r, cut, on);
    ui.interact(r, id_of(ui, self.title).with("plate"), Sense::click_and_drag());
    let edge = Ink::chrome2();
    pen.h(r.max.x - 27.0, r.max.x, r.min.y, edge);
    pen.v(r.max.x - 1.0, r.min.y, r.min.y + 27.0, edge);
    pen.h(r.min.x, r.min.x + 27.0, r.max.y - 1.0, edge);
    pen.v(r.min.x, r.max.y - 27.0, r.max.y, edge);
    let mid = r.min.y + 26.0;
    pen.icon(icons, self.icon, pos2(r.min.x + 22.0, mid - 11.0), 22.0, Ink::holo2());
    let title = egui::FontId::new(24.0, egui::FontFamily::Proportional);
    let mut x = r.max.x - 16.0 - 18.0;
    for b in self.badges.iter().rev() {
      let b = Badge::new(b, Tint::Plain);
      x = b.draw(&pen, x - 14.0 - b.wide(&pen.p), mid).min.x;
    }
    pen.text_in(r.min.x + 54.0, Align::Min, (mid, 24.0), theme::job(self.title, title, Ink::glow()), x - 14.0 - r.min.x - 54.0);
    let close = format!("Close {}", self.title);
    let close = Ctl::new(&close, "x").at(ui, icons, pos2(r.max.x - 16.0 - 18.0, mid - 9.0));
    let (w, y) = (pen.mix(Ink::chrome2(), 0.6), r.min.y + Self::HEAD);
    pen.h(r.min.x + 22.0, r.max.x - 22.0, y - 1.0, w);
    pen.ticks(r.min.x + 22.0, r.max.x - 22.0, y - 4.0, 8.0, 3.0, w);
    pen.ticks(r.min.x + 22.0, r.max.x - 22.0, y - 7.0, 40.0, 7.0, w);
    let f = r.max.y - Self::FOOT;
    pen.h(r.min.x, r.max.x, f, pen.mix(Ink::chrome2(), 0.25));
    pen.text(r.min.x + 22.0, Align::Min, (f + 25.5, 14.4), theme::job(self.foot, face::body(), Ink::ink3()));
    (on, close)
  }
}

/// A question that cannot wait (`.k-ask`): a band of the warning's stripes, its mark in a cell of the honeycomb, what is asked and what comes of
/// saying yes. The answers are buttons of the caller's, in the row it leaves for them.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
  pub icon: &'a str,
  pub title: &'a str,
  /// what comes of it: what it begins with is stronger
  pub bold: &'a str,
  pub words: &'a str,
  /// it cannot be taken back
  pub warn: bool,
  /// more to be seen between the words and the answers, so high
  pub more: f32,
  /// what comes of each answer, said under them; `(true, …)` a part of it that is stronger
  pub then: &'a [(bool, &'a str)],
}

/// Where the parts of a question lie.
#[derive(Clone, Copy, Debug)]
pub struct AskParts {
  pub on: Color32,
  pub more: Rect,
  /// the answers' row, 28 high
  pub answers: Rect,
}

impl Ask<'_> {
  const LEFT: f32 = 30.0 + 46.0 + 16.0;
  /// a line of what comes of the answers
  const THEN: f32 = 13.0;

  fn job(&self) -> LayoutJob {
    let mut job = theme::piece(self.bold, face::body600(), Ink::ink());
    let t = if self.bold.is_empty() { self.words.to_string() } else { format!(" {}", self.words) };
    crate::append(&mut job, crate::sentence(&t, face::body(), Ink::ink2()));
    job
  }

  fn after(&self) -> LayoutJob {
    let mut job = LayoutJob::default();
    for &(strong, t) in self.then {
      crate::append(&mut job, theme::piece(t, face::cap(), if strong { Ink::ink2() } else { Ink::ink3() }));
    }
    job
  }

  fn then_high(&self, p: &Painter, w: f32) -> f32 {
    if self.then.is_empty() { 0.0 } else { 10.0 + line::wrap(p, Self::THEN, self.after(), w - Self::LEFT - 20.0, 4).1 }
  }

  pub fn high(&self, p: &Painter, w: f32) -> f32 {
    let words = if self.words.is_empty() && self.bold.is_empty() { 0.0 } else { 6.0 + line::wrap(p, 16.8, self.job(), w - Self::LEFT - 20.0, 6).1 };
    let more = if self.more > 0.0 { 12.0 + self.more } else { 0.0 };
    (18.0 + 23.0 + words + more + 14.0 + 28.0 + self.then_high(p, w) + 18.0).max(88.0).ceil()
  }

  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> AskParts {
    let c = if self.warn { Ink::warn() } else { Ink::hot() };
    let pen = Pen::on(ui.painter().clone(), draw::pop());
    pen.p.add(Shadow { offset: [0, 14], blur: 60, spread: 0, color: Color32::BLACK }.as_shape(r, 0.0));
    let cut = Cut::two(12.0);
    pen.cut(r, cut, pen.on);
    ui.interact(r, id_of(ui, self.title).with("plate"), Sense::click_and_drag());
    pen.edge(r, cut, pen.mix(c, 0.45));
    // (the band of stripes, cut with the corner)
    stripes(&pen, Rect::from_min_max(r.min, pos2(r.min.x + 10.0, r.max.y)), 12.0, c);
    crate::hex_mark(&pen, icons, pos2(r.min.x + 30.0, r.min.y + 18.0), self.icon, c);
    let x = r.min.x + Self::LEFT;
    let mut y = r.min.y + 18.0;
    pen.text(x, Align::Min, (y + 11.5, 23.0), theme::job(self.title, theme::kit_font("--k-t-num"), Ink::ink()));
    y += 23.0;
    if !(self.words.is_empty() && self.bold.is_empty()) {
      y += 6.0 + pen.words(pos2(x, y + 6.0), 16.8, self.job(), r.max.x - 20.0 - x, 6);
    }
    let then: String = self.then.iter().map(|t| t.1).collect();
    let said = [self.title, self.bold, self.words, &then].join(" ");
    crate::said(ui, Rect::from_min_max(r.min, pos2(r.max.x, y)), said.trim());
    let under = self.then_high(&pen.p, r.width());
    if under > 0.0 {
      pen.words(pos2(x, r.max.y - 18.0 - under + 10.0), Self::THEN, self.after(), r.max.x - 20.0 - x, 4);
    }
    let more = Rect::from_min_size(pos2(x, y + 12.0), vec2(r.max.x - 20.0 - x, self.more));
    let answers = Rect::from_min_size(pos2(x, r.max.y - 18.0 - under - 28.0), vec2(r.max.x - 20.0 - x, 28.0));
    AskParts { on: pen.on, more, answers }
  }
}

/// Windows' three buttons at the right end of a window's head (`.is-win`): minimize, maximize or put back, close, each a drawing of one
/// pixel's line, 46 wide and as high as the head. Under the pointer the one that closes is the warning's.
#[derive(Clone, Copy, Debug)]
pub struct WindowButtons<'a> {
  pub maximized: bool,
  /// what the last one is called: a panel's window it closes, the program it ends
  pub close: &'a str,
}

impl WindowButtons<'_> {
  const BUTTON: f32 = 46.0;
  /// The three of them.
  pub const WIDE: f32 = 3.0 * Self::BUTTON;

  pub fn names(&self) -> [&str; 3] {
    ["Minimize the window", if self.maximized { "Restore the window" } else { "Maximize the window" }, self.close]
  }

  /// The three at the right end of `head`, minimize first.
  pub fn show(&self, ui: &Ui, head: Rect) -> [Response; 3] {
    let pen = Pen::of(ui);
    let x0 = head.max.x - Self::WIDE;
    let names = self.names();
    [0, 1, 2].map(|i| {
      let b = Rect::from_min_size(pos2(x0 + i as f32 * Self::BUTTON, head.min.y), vec2(Self::BUTTON, head.height()));
      let (resp, under) = touch(ui, b, id_of(ui, names[i]), Sense::click(), &Stand::default());
      named(&resp, Role::Button, &Stand::default(), names[i]);
      let mut c = Ink::chrome2();
      if under != Under::Rest {
        pen.rect(b, if i == 2 { Ink::warn() } else { pen.at(Ink::chrome(), "--k-s4") });
        c = if i == 2 { Ink::bg() } else { Ink::ink() };
      }
      let (cx, cy) = (b.center().x.floor(), b.center().y.floor());
      match i {
        0 => pen.h(cx - 5.0, cx + 5.0, cy, c),
        1 if self.maximized => {
          pen.edge(Rect::from_min_size(pos2(cx - 5.0, cy - 3.0), Vec2::splat(9.0)), Cut::NONE, c);
          pen.h(cx - 3.0, cx + 6.0, cy - 5.0, c);
          pen.v(cx + 5.0, cy - 5.0, cy + 4.0, c);
        }
        1 => pen.edge(Rect::from_min_size(pos2(cx - 5.0, cy - 5.0), Vec2::splat(11.0)), Cut::NONE, c),
        _ => {
          pen.line(pos2(cx - 4.5, cy - 4.5), pos2(cx + 5.5, cy + 5.5), c);
          pen.line(pos2(cx + 5.5, cy - 4.5), pos2(cx - 4.5, cy + 5.5), c);
        }
      }
      resp
    })
  }
}

/// The head of a panel in a window of its own (`.k-titlebar`): its icon and its name, the way back onto the board, and Windows' three buttons.
#[derive(Clone, Copy, Debug)]
pub struct TitleBar<'a> {
  pub pic: Pic<'a>,
  pub title: &'a str,
  /// what the way back is called
  pub back: &'a str,
  pub maximized: bool,
  /// the window has the keyboard
  pub stand: Stand<'a>,
}

/// What a window's head hands back: a press on it drags the window, two make it larger or put it back.
pub struct Titled {
  pub bar: Response,
  pub back: Response,
  pub minimize: Response,
  pub maximize: Response,
  pub close: Response,
}

impl TitleBar<'_> {
  pub const HIGH: f32 = 32.0;

  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> Titled {
    let on = draw::pop();
    let pen = Pen::on(ui.painter().clone(), on);
    pen.rect(r, on);
    let bar = ui.interact(r, id_of(ui, "title bar"), Sense::click_and_drag());
    let title = self.title;
    bar.widget_info(|| WidgetInfo::labeled(Role::TitleBar, true, title));
    let mid = r.center().y;
    self.pic.draw(&pen, icons, pos2(r.min.x + 12.0, mid - 8.0), 16.0, Ink::holo2());
    let x0 = r.max.x - WindowButtons::WIDE;
    let back = Ctl::new(self.back, "external-link").at(ui, icons, pos2(x0 - 19.0 - 18.0, mid - 9.0));
    pen.text_in(r.min.x + 37.0, Align::Min, (mid, 15.0), theme::job(title, face::label(), Ink::glow()), x0 - 47.0 - r.min.x - 37.0);
    let [minimize, maximize, close] = WindowButtons { maximized: self.maximized, close: "Close the window" }.show(ui, r);
    if self.stand.focus {
      focus_ring(&pen, r, Cut::NONE);
    }
    Titled { bar, back, minimize, maximize, close }
  }
}
