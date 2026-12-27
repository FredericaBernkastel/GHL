//! What a page of settings is made of: a setting's row, the heads its groups fold under, where the page is, a line about the place, and the
//! marks of what is changed and of what a search found.

use egui::{pos2, text::LayoutJob, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo};
use std::ops::Range;

use crate::{
  face,
  icons::Icons,
  id_of, line, named,
  theme::{self, Ink},
  touch, Button, Cut, Pen, Stand, Under,
};

/// The mark of what is not as the program ships it (`.k-mod`): a warm diamond of seven.
pub fn changed_mark(pen: &Pen, mid: Pos2, c: Color32) {
  let d = 3.5;
  pen.poly(vec![pos2(mid.x, mid.y - d), pos2(mid.x + d, mid.y), pos2(mid.x, mid.y + d), pos2(mid.x - d, mid.y)], pen.ink(c));
}

/// `text` in `font`, what `found` covers of it in teal ([`found_ground`] draws the ground under it). It is laid out as it is with nothing
/// found, its digits in the faces they have there: only colours change. A file's name keeps its digits in its own face.
pub fn found_job(text: &str, font: egui::FontId, ink: Color32, found: &[Range<usize>]) -> LayoutJob {
  let mut job = if font.family == egui::FontFamily::Monospace { face::plain(text, font, ink) } else { theme::job(text, font, ink) };
  if found.is_empty() {
    return job;
  }
  let teal = theme::color("--c-cool2");
  let mut parts = Vec::with_capacity(job.sections.len() + 2 * found.len());
  for s in std::mem::take(&mut job.sections) {
    let (from, to) = (s.byte_range.start.0, s.byte_range.end.0);
    let mut at = from;
    let mut put = |to: usize, c: Color32| {
      if to > at {
        let mut part = s.clone();
        part.byte_range.start.0 = at;
        part.byte_range.end.0 = to;
        part.format.color = c;
        if at > from {
          part.leading_space = 0.0;
        }
        parts.push(part);
        at = to;
      }
    };
    for f in found.iter().filter(|f| f.end > from && f.start < to) {
      put(f.start.max(from), ink);
      put(f.end.min(to), teal);
    }
    put(to, ink);
  }
  job.sections = parts;
  job
}

/// The ground under what a search found (`.k-hl`), of words that begin at `x` on a line box `high` about `mid`: to be drawn before them. What is
/// found lies within the job's text, on its letters' bounds.
pub fn found_ground(pen: &Pen, x: f32, (mid, high): (f32, f32), job: &LayoutJob, found: &[Range<usize>]) {
  if found.is_empty() {
    return;
  }
  let g = pen.p.layout_job(job.clone());
  let Some(row) = g.rows.first() else { return };
  let x_at = |b: usize| {
    let n = job.text.char_indices().take_while(|(i, _)| *i < b).count();
    row.row.glyphs.get(n).map_or(row.row.glyphs.last().map_or(0.0, |gl| gl.pos.x + gl.advance_width), |gl| gl.pos.x)
  };
  for f in found.iter().filter(|f| f.start < f.end) {
    let r = Rect::from_min_max(pos2(x + x_at(f.start), (mid - high / 2.0).round()), pos2(x + x_at(f.end), (mid + high / 2.0).round()));
    pen.rect(r, pen.mix(Ink::cool(), 0.18));
    pen.h(r.min.x, r.max.x, r.max.y - 1.0, pen.ink(Ink::cool()));
  }
}

/// Words with what was found in them lit, on a line box `high` about `mid`, cut short at `room`. Where they lie, and whether they were cut: what was
/// found past the cut is not lit.
#[allow(clippy::too_many_arguments)]
pub fn found_text(pen: &Pen, x: f32, (mid, high): (f32, f32), text: &str, font: egui::FontId, ink: Color32, found: &[Range<usize>], room: f32) -> (Rect, bool) {
  let mut job = found_job(text, font, ink, found);
  let cut = line::cut(&pen.p, &mut job, room.max(0.0));
  match cut {
    Some(kept) => {
      let left: Vec<Range<usize>> = found.iter().map(|f| f.start.min(kept)..f.end.min(kept)).collect();
      found_ground(pen, x, (mid, high), &job, &left);
    }
    None => found_ground(pen, x, (mid, high), &job, found),
  }
  (pen.text(x, Align::Min, (mid, high), job), cut.is_some())
}

/// The kind of a badge, by its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tint {
  #[default]
  Plain,
  /// what is changed
  Hot,
  /// what a search found
  Cool,
  Warn,
}

/// A small word on a fill, its ends aslant (`.k-badge`): a count, a kind, a state.
#[derive(Clone, Copy, Debug)]
pub struct Badge<'a> {
  words: &'a str,
  tint: Tint,
}

impl<'a> Badge<'a> {
  pub const HIGH: f32 = 16.0;

  pub fn new(words: &'a str, tint: Tint) -> Self {
    Badge { words, tint }
  }
  fn job(&self) -> LayoutJob {
    let ink = match self.tint {
      Tint::Plain => Ink::ink2(),
      Tint::Hot => Ink::hot(),
      Tint::Cool => theme::color("--c-cool2"),
      Tint::Warn => Ink::warn(),
    };
    let mut j = theme::job(self.words, face::cap(), ink);
    j.sections.iter_mut().for_each(|s| s.format.extra_letter_spacing = 0.3);
    j
  }
  pub fn wide(&self, p: &Painter) -> f32 {
    (line::width(p, &self.job()) + 18.0).round()
  }
  /// It from `x`, about `mid`. Where it lies.
  pub fn draw(&self, pen: &Pen, x: f32, mid: f32) -> Rect {
    let r = Rect::from_min_size(pos2(x.round(), (mid - Self::HIGH / 2.0).round()), vec2(self.wide(&pen.p), Self::HIGH));
    let fill = match self.tint {
      Tint::Plain => pen.mix(Ink::chrome(), 0.24),
      Tint::Hot => pen.mix(Ink::hot(), 0.22),
      Tint::Cool => pen.mix(Ink::cool(), 0.2),
      Tint::Warn => pen.mix(Ink::warn(), 0.2),
    };
    pen.poly(vec![pos2(r.min.x + 5.0, r.min.y), pos2(r.max.x, r.min.y), pos2(r.max.x - 5.0, r.max.y), pos2(r.min.x, r.max.y)], fill);
    pen.over(fill).text(r.min.x + 9.0, Align::Min, (r.center().y, 10.0), self.job());
    r
  }
}

/// How a setting's row stands while a search runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Found {
  /// none runs
  #[default]
  Idle,
  /// it is the one found
  Hit,
  /// it is among the page's others
  Dim,
}

/// A setting's row (`.k-set`): its name and what it changes at the left, its control, and at the right its shipped value where it is
/// changed. It draws the first and the last, and says where the control goes.
#[derive(Clone, Copy, Debug)]
pub struct SettingRow<'a> {
  pub name: &'a str,
  pub about: &'a str,
  pub icon: Option<&'a str>,
  pub found: Found,
  /// what a search found in its name
  pub lit: &'a [Range<usize>],
  /// the shipped value in words, where it is changed
  pub shipped: Option<&'a str>,
  /// its control under its name, as wide as the row
  pub wide: bool,
  /// not the first of its group: a hairline parts it from the one before
  pub after: bool,
  /// in a window that stands alone (`.k-dialog`): no room for an icon before its name, nor for a way back at its end
  pub alone: bool,
}

/// The measures of a row: its pads, over and under it, at its left and at its right; the room of its icon; between its name and what it changes;
/// between two columns; and the column of its way back.
struct Measures {
  pad: f32,
  left: f32,
  right: f32,
  icon: f32,
  under: f32,
  gap: f32,
  back: f32,
}

/// Where the parts of a setting's row lie.
#[derive(Clone, Copy, Debug)]
pub struct RowParts {
  /// where the control goes: from its left, about its middle; or under the words, where the row is wide
  pub control: Rect,
}

impl SettingRow<'_> {
  /// The columns of the control and of the way back, and what lies between two columns.
  pub const CONTROL: f32 = 300.0;
  pub const BACK: f32 = 156.0;
  const PAGE: Measures = Measures { pad: 6.0, left: 16.0, right: 12.0, icon: 24.0, under: 3.0, gap: 22.0, back: Self::BACK + 22.0 };
  /// The control of a row in a window that stands alone.
  pub const ALONE: f32 = 270.0;
  const IN_IT: Measures = Measures { pad: 5.0, left: 4.0, right: 14.0, icon: 0.0, under: 0.0, gap: 14.0, back: 0.0 };

  fn measures(&self) -> Measures {
    if self.alone {
      Self::IN_IT
    } else {
      Self::PAGE
    }
  }

  /// The name's column in a row `w` wide.
  fn words_wide(&self, w: f32) -> f32 {
    let m = self.measures();
    let control = if self.alone { Self::ALONE } else { Self::room(w) };
    let rest = m.back + if self.wide { 0.0 } else { control + m.gap };
    (w - m.left - m.right - rest - m.icon).max(80.0)
  }
  /// Where the control beside the name goes in a row `r` of a page.
  pub fn beside(r: Rect) -> Rect {
    Self::column(r, Self::room(r.width()), &Self::PAGE)
  }
  fn column(r: Rect, wide: f32, m: &Measures) -> Rect {
    let x = r.max.x - m.right - m.back - wide;
    Rect::from_min_max(pos2(x, r.min.y + m.pad), pos2(x + wide, r.max.y - m.pad))
  }
  /// The room a control beside the name has in a row `w` wide: its column gives way in a narrow one.
  pub fn room(w: f32) -> f32 {
    Self::CONTROL.min((w * 0.38).max(150.0))
  }

  fn about_high(&self, p: &Painter, w: f32) -> f32 {
    if self.about.is_empty() {
      0.0
    } else {
      self.measures().under + line::wrap(p, 15.6, theme::job(self.about, face::body(), Color32::WHITE), self.words_wide(w), 12).1
    }
  }

  /// How high it is in a row `w` wide, with a control `control` high.
  pub fn high(&self, p: &Painter, w: f32, control: f32) -> f32 {
    let words = 17.25 + self.about_high(p, w);
    let h = if self.wide { words + 8.0 + 4.0 + control } else { words.max(control) };
    (h + 2.0 * self.measures().pad).ceil()
  }

  /// The ground of a row that a search has found, in `r`: before the wires that run under the rows, and before any of them is drawn.
  pub fn ground(ui: &Ui, r: Rect) {
    let pen = Pen::of(ui);
    pen.rect(r, Self::found_on(&pen));
  }
  fn found_on(pen: &Pen) -> Color32 {
    pen.mix(Ink::cool(), 0.07)
  }

  /// It in `r`; one that is found on its ground, which is there already. The way back is a button of the caller's ([`SettingRow::back`]).
  pub fn draw(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> RowParts {
    let mut pen = Pen::of(ui);
    if self.after {
      pen.h(r.min.x, r.max.x, r.min.y, pen.mix(Ink::chrome2(), 0.16));
    }
    match self.found {
      Found::Hit => {
        let ground = Self::found_on(&pen);
        pen.rect(Rect::from_min_max(pos2(r.max.x - 2.0, r.min.y + 9.0), pos2(r.max.x, r.max.y - 9.0)), Ink::cool());
        pen.on = ground;
      }
      Found::Dim => pen = pen.faded(0.4),
      Found::Idle => {}
    }
    if self.shipped.is_some() {
      pen.rect(Rect::from_min_max(pos2(r.min.x, r.min.y + 9.0), pos2(r.min.x + 2.0, r.max.y - 9.0)), pen.ink(Ink::hot()));
    }
    let m = self.measures();
    let pad = m.pad;
    let w = r.width();
    let words_w = self.words_wide(w);
    let about = self.about_high(&pen.p, w);
    let words_h = 17.25 + about;
    // (the name stands in the middle of what the row's first line is high, beside its control)
    let room = if self.wide { words_h } else { r.height() - 2.0 * pad };
    let y = (r.min.y + pad + (room - words_h) / 2.0).round();
    let x = r.min.x + m.left;
    if let Some(i) = self.icon.filter(|_| m.icon > 0.0) {
      pen.icon(icons, i, pos2(x, y - 1.0), 16.0, Ink::holo2());
    }
    let x = x + m.icon;
    found_text(&pen, x, (y + 8.6, 17.25), self.name, face::label600(), Ink::ink(), self.lit, words_w);
    if !self.about.is_empty() {
      pen.words(pos2(x, y + 17.25 + m.under), 15.6, theme::job(self.about, face::body(), Ink::ink3()), words_w, 12);
    }
    crate::said(ui, Rect::from_min_size(pos2(x, y), vec2(words_w, words_h)), format!("{}: {}", self.name, self.about).trim_end_matches(": "));
    let control = match (self.wide, self.alone) {
      (true, _) => Rect::from_min_max(pos2(x, r.min.y + pad + words_h + 12.0), pos2(r.max.x - m.right, r.max.y - pad)),
      (_, true) => Self::column(r, Self::ALONE, &m),
      _ => Self::beside(r),
    };
    RowParts { control }
  }

  /// The way back (`.k-reset`): the shipped value, and the button that puts it back, at the right of the row `r`; `name` the button's.
  pub fn back(&self, ui: &Ui, icons: &mut Icons, r: Rect, name: &str) -> Option<Response> {
    let was = self.shipped?;
    let Measures { pad, right, .. } = Self::PAGE;
    let x1 = r.max.x - right;
    let mid = if self.wide { r.min.y + pad + 10.0 } else { r.center().y };
    let b = Button::new(name, "Put back").low();
    let size = b.size(ui.painter());
    let resp = b.show(ui, icons, Rect::from_min_size(pos2(x1 - size.x, (mid - 10.0).round()), size));
    let mut pen = Pen::of(ui);
    if self.found == Found::Dim {
      pen = pen.faded(0.4);
    }
    let room = Self::BACK - size.x - 8.0;
    let mut job = theme::job(was, face::cap500(), Ink::ink3());
    job.halign = Align::Max;
    let (g, h) = line::wrap(&pen.p, 12.5, job, room, 3);
    pen.p.galley(pos2(x1 - size.x - 8.0, (mid - h / 2.0).round()), g, Color32::WHITE);
    Some(resp)
  }
}

/// Where a page is (`.k-crumbs`): the places it lies under, from the top, each a way there, and its own name last.
pub fn crumbs(ui: &Ui, icons: &mut Icons, at: Pos2, of: &[&str], room: f32) -> Vec<Response> {
  path(ui, icons, at, of, room, true)
}

/// The same of a thing whose places are no pages: where it is from, in words.
pub fn place(ui: &Ui, icons: &mut Icons, at: Pos2, of: &[&str], room: f32) {
  path(ui, icons, at, of, room, false);
  crate::said(ui, Rect::from_min_size(at, vec2(room, 12.0)), &of.join(", "));
}

fn path(ui: &Ui, icons: &mut Icons, at: Pos2, of: &[&str], room: f32, links: bool) -> Vec<Response> {
  let pen = Pen::of(ui);
  let mut x = at.x;
  let mid = at.y + 6.0;
  let mut out = Vec::new();
  for (i, t) in of.iter().enumerate() {
    if i > 0 {
      pen.icon(icons, "chevron-right", pos2(x + 5.0, at.y + 1.0), 10.0, Ink::chrome2());
      x += 20.0;
    }
    let job = |c: Color32| theme::job(t, face::body(), c);
    let left = at.x + room - x;
    if i + 1 == of.len() {
      x = pen.text_in(x, Align::Min, (mid, 12.0), job(Ink::ink()), left).0.max.x;
      continue;
    }
    if !links {
      x = pen.text_in(x, Align::Min, (mid, 12.0), job(Ink::ink3()), left / 2.0).0.max.x;
      continue;
    }
    let r = Rect::from_min_size(pos2(x, at.y), vec2(pen.width(&job(Color32::WHITE)).min(left).max(0.0), 12.0));
    let name = format!("Up to {t}");
    let (resp, under) = zone(ui, r.expand2(vec2(0.0, 4.0)), &name, Role::Link, Stand::default());
    if under != Under::Rest {
      ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    x = pen.text_in(x, Align::Min, (mid, 12.0), job(if under == Under::Rest { Ink::ink3() } else { Ink::glow() }), left).0.max.x;
    out.push(resp);
  }
  out
}

/// The head of a group within a page (`.k-fold`): a press folds it; a wire runs from it to the edge.
#[derive(Clone, Copy, Debug)]
pub struct Fold<'a> {
  name: &'a str,
  words: &'a str,
  count: usize,
  open: bool,
  stand: Stand<'a>,
}

/// The head of a group that cannot be folded: a [`Fold`]'s without its chevron, in `r`; `of` how many it is among how many, in small after its name.
pub fn fold_head(ui: &Ui, r: Rect, name: &str, of: &str) {
  let pen = Pen::of(ui);
  let mid = r.center().y;
  let x = pen.text(r.min.x + 4.0, Align::Min, (mid, 15.0), theme::job(name, face::label600(), Ink::glow())).max.x + 8.0;
  let x = pen.text(x, Align::Min, (mid, 10.0), theme::job(of, face::cap(), Ink::ink3())).max.x + 8.0;
  Fold::wire(&pen, x, r.max.x, mid);
  ui.interact(r, id_of(ui, name), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::Heading, true, format!("{name} {of}")));
}

impl<'a> Fold<'a> {
  pub const HIGH: f32 = 26.0;

  /// The hairline from a head's name to the end of its row, and the mark it ends at.
  fn wire(pen: &Pen, from: f32, to: f32, mid: f32) {
    let wire = pen.mix(Ink::chrome2(), 0.42);
    let y = (mid - 0.5).round();
    pen.h(from.round(), to, y, wire);
    pen.v(to - 1.0, y - 3.0, y + 4.0, wire);
  }

  pub fn new(name: &'a str, words: &'a str, count: usize, open: bool) -> Self {
    Fold { name, words, count, open, stand: Stand::default() }
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  pub fn show(self, ui: &Ui, icons: &mut Icons, r: Rect) -> Response {
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let (able, open) = (self.stand.off.is_none(), self.open);
    resp.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, able, open, self.name));
    let pen = Pen::of(ui);
    let mid = r.center().y;
    pen.icon(icons, if self.open { "chevron-down" } else { "chevron-right" }, pos2(r.min.x, mid - 6.0), 12.0, if under == Under::Rest { Ink::ink3() } else { Ink::ink() });
    let mut x = pen.text(r.min.x + 20.0, Align::Min, (mid, 15.0), theme::job(self.words, face::label600(), Ink::glow())).max.x + 8.0;
    x = pen.text(x, Align::Min, (mid, 10.0), theme::job(&self.count.to_string(), face::cap(), Ink::ink3())).max.x + 8.0;
    Self::wire(&pen, x, r.max.x, mid);
    if self.stand.focus {
      crate::focus_ring(&pen, r, Cut::NONE);
    }
    resp
  }
}

/// Pages of one place (`.k-tabs`): the one shown has a warm line under its name.
#[derive(Clone, Copy, Debug)]
pub struct Tabs<'a> {
  name: &'a str,
  of: &'a [(&'a str, Option<&'a str>)],
  on: usize,
  stand: Stand<'a>,
}

impl<'a> Tabs<'a> {
  pub const HIGH: f32 = 30.0;

  /// `of`: each page's name, and what there is on it, where that is to be said.
  pub fn new(name: &'a str, of: &'a [(&'a str, Option<&'a str>)], on: usize) -> Self {
    Tabs { name, of, on, stand: Stand::default() }
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  /// It across `r`: a response a page.
  pub fn show(self, ui: &Ui, r: Rect) -> Vec<Response> {
    let pen = Pen::of(ui);
    pen.h(r.min.x, r.max.x, r.max.y - 1.0, pen.mix(Ink::chrome2(), 0.3));
    let id = id_of(ui, self.name);
    let mid = r.center().y;
    let mut x = r.min.x;
    let mut out = Vec::new();
    for (i, (t, n)) in self.of.iter().enumerate() {
      let on = i == self.on;
      let w = pen.width(&theme::job(t, face::label600(), Color32::WHITE)) + n.map_or(0.0, |n| 6.0 + Badge::new(n, Tint::Plain).wide(&pen.p));
      let zone = Rect::from_min_size(pos2(x, r.min.y), vec2(w, r.height()));
      let (resp, under) = touch(ui, zone, id.with(i), Sense::click(), &self.stand);
      let name = format!("{}: {t}", self.name);
      resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, &name));
      let ink = if on {
        Ink::ink()
      } else if under == Under::Rest {
        Ink::ink3()
      } else {
        Ink::ink2()
      };
      let end = pen.text(x, Align::Min, (mid, 15.0), theme::job(t, face::label600(), ink)).max.x;
      if let Some(n) = n {
        Badge::new(n, Tint::Plain).draw(&pen, end + 6.0, mid);
      }
      if on {
        pen.rect(Rect::from_min_size(pos2(x, r.max.y - 2.0), vec2(w, 2.0)), if self.stand.focus { Ink::accent() } else { Ink::hot() });
      }
      x += w + 20.0;
      out.push(resp);
    }
    out
  }
}

/// A line of words about the place (`.k-note`): what the display is, why a thing cannot be set here. `bold`: what it begins with.
#[derive(Clone, Copy, Debug)]
pub struct Note<'a> {
  pub icon: &'a str,
  pub bold: &'a str,
  pub words: &'a str,
  pub bar: Tint,
}

impl Note<'_> {
  fn job(&self) -> LayoutJob {
    let mut job = crate::sentence(self.bold, face::body600(), Ink::ink());
    let ink = if self.bar == Tint::Hot { Ink::ink() } else { Ink::ink2() };
    let rest = crate::sentence(&if self.bold.is_empty() { self.words.to_string() } else { format!(" {}", self.words) }, face::body(), ink);
    append(&mut job, rest);
    job
  }
  const LINE: f32 = 15.6;

  pub fn high(&self, p: &Painter, w: f32) -> f32 {
    (16.0 + line::wrap(p, Self::LINE, self.job(), w - 14.0 - 26.0 - 12.0, 6).1.max(16.0)).ceil()
  }

  pub fn show(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> Response {
    let pen = Pen::of(ui);
    let fill = pen.at(Ink::chrome(), "--k-s1");
    pen.rect(r, fill);
    let bar = match self.bar {
      Tint::Hot => Ink::hot(),
      Tint::Warn => Ink::warn(),
      Tint::Cool => Ink::cool(),
      Tint::Plain => Ink::chrome2(),
    };
    pen.rect(Rect::from_min_size(r.min, vec2(4.0, r.height())), bar);
    let on = pen.over(fill);
    on.icon(icons, self.icon, pos2(r.min.x + 14.0, r.center().y - 8.0), 16.0, Ink::holo2());
    let w = r.width() - 14.0 - 26.0 - 12.0;
    let (g, h) = line::wrap(&on.p, Self::LINE, self.job(), w, 6);
    on.p.galley(pos2(r.min.x + 40.0, r.center().y - h / 2.0), g, Color32::WHITE);
    let said = format!("{} {}", self.bold, self.words);
    crate::said(ui, r, said.trim())
  }
}

/// `b` after `a`, as one job.
pub fn append(a: &mut LayoutJob, b: LayoutJob) {
  append_after(a, 0.0, b);
}

/// `b` `gap` after `a`, on one line with it.
pub fn append_after(a: &mut LayoutJob, gap: f32, mut b: LayoutJob) {
  if let Some(first) = b.sections.first_mut() {
    first.leading_space += gap;
  }
  let at = a.text.len();
  a.text.push_str(&b.text);
  for mut s in b.sections {
    s.byte_range = (s.byte_range.start + at)..(s.byte_range.end + at);
    a.sections.push(s);
  }
}

/// Nothing found (`.k-empty`): what was looked for, and the way out, in the middle of `r`.
pub fn empty(ui: &Ui, icons: &mut Icons, r: Rect, icon: &str, what: &str, way: &str) -> Response {
  let (resp, at) = nothing_yet(ui, r, 40.0, what, way);
  if let Some(at) = at {
    Pen::of(ui).icon(icons, icon, at.min, 40.0, Ink::chrome2());
  }
  resp
}

/// Work in flight where what it brings will stand (`.k-empty.is-work`): what is done, and how long that takes, under a spinner of 16. Where the
/// spinner is: what turns it is the caller's.
pub fn working(ui: &Ui, r: Rect, what: &str, way: &str) -> Option<Rect> {
  let (_, at) = nothing_yet(ui, r, 16.0, what, way);
  if let Some(at) = at {
    Pen::of(ui).p.circle_stroke(at.center(), 7.5, Stroke::new(1.0, Pen::of(ui).at(Ink::chrome(), "--k-s3")));
  }
  at
}

/// The same in a line of words (`.k-body > .k-spin`): a spinner of 9 from `x` on, the words after it. Where the spinner is.
pub fn doing(ui: &Ui, x: f32, mid: f32, words: &str, room: f32) -> Rect {
  let pen = Pen::of(ui);
  let c = pos2(x + 4.5, mid.floor() + 0.5);
  crate::spinner_track(&pen, c);
  let (r, _) = pen.text_in(x + 15.0, Align::Min, (mid, 14.4), theme::job(words, face::body(), Ink::ink3()), room - 15.0);
  crate::said(ui, r, words);
  Rect::from_center_size(c, Vec2::splat(9.0))
}

/// What stands in the middle of `r` in place of what is not there: words under a picture `side` large, and where that goes.
fn nothing_yet(ui: &Ui, r: Rect, side: f32, what: &str, way: &str) -> (Response, Option<Rect>) {
  let pen = Pen::of(ui);
  let c = r.center();
  let w = (r.width() - 32.0).max(60.0);
  let mut a = theme::job(what, face::label600(), Ink::ink());
  let mut b = theme::job(way, face::body(), Ink::ink3());
  (a.halign, b.halign) = (Align::Center, Align::Center);
  let ((a, ah), (b, bh)) = (line::wrap(&pen.p, 18.0, a, w, 4), line::wrap(&pen.p, 15.6, b, w, 4));
  // (in a small room what was looked for has it to itself, then with the way out, then with the picture)
  let pic = side + 8.0;
  let (picture, way_out) = (r.height() >= pic + ah + 8.0 + bh, r.height() >= ah + 8.0 + bh);
  let high = ah + if way_out { 8.0 + bh } else { 0.0 } + if picture { pic } else { 0.0 };
  let lead = ((r.height() - high) / 2.0).clamp(0.0, 28.0);
  let mut y = (c.y - high / 2.0).max(r.min.y + lead).round();
  let at = picture.then(|| Rect::from_min_size(pos2((c.x - side / 2.0).round(), y), Vec2::splat(side)));
  if picture {
    y += pic;
  }
  pen.p.galley(pos2(c.x, y), a, Color32::WHITE);
  if way_out {
    pen.p.galley(pos2(c.x, y + ah + 8.0), b, Color32::WHITE);
  }
  let said = format!("{what}. {way}");
  (crate::said(ui, r, &said), at)
}

/// A press anywhere on `r` for a thing the caller draws: named, with what the pointer does.
pub fn zone(ui: &Ui, r: Rect, name: &str, role: Role, stand: Stand) -> (Response, Under) {
  let (resp, under) = touch(ui, r, id_of(ui, name), Sense::click(), &stand);
  named(&resp, role, &stand, name);
  (resp, under)
}
