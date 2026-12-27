//! What is read, not set: a table, readings, records, and words as they were written.

use std::ops::Range;

use egui::{pos2, text::LayoutJob, vec2, Align, Color32, Pos2, Rect, Response, Role, Sense, Ui, WidgetInfo};

use crate::{
  face,
  icons::Icons,
  id_of, line, meter,
  theme::{self, Ink},
  touch, Cut, Keycap, Pen, Stand, Under,
};

/// A column of a table: its head, how wide it is, and whether what is in it is numbers, which stand up to the right.
#[derive(Clone, Copy, Debug)]
pub struct Column<'a> {
  pub head: &'a str,
  pub wide: f32,
  pub num: bool,
}

/// What is in a cell of a table.
#[derive(Clone, Copy, Debug)]
pub enum Cell<'a> {
  None,
  Words(&'a str),
  /// fainter: where a thing is, not what
  Dim(&'a str),
  /// an icon and its words
  Named(&'a str, &'a str),
  /// the same, what a search found in the words lit
  Found(&'a str, &'a str, &'a [Range<usize>]),
  Num(&'a str),
  /// a file's name, or a path, in the letters those are in (`.k-file`); and one that is not there
  File(&'a str),
  NoFile(&'a str),
  /// words that cannot be taken
  Wrong(&'a str),
  /// a key, drawn as its caps
  Key(Keycap<'a>),
  /// a share, in marks
  Share(f32, Color32),
}

/// A table (`.k-table`): its heads on a ruler, a longer mark where each column begins, its rows parted by points. One a person works sorts
/// by the head that is pressed, and its rows are pressed.
#[derive(Clone, Copy, Debug)]
pub struct Table<'a> {
  name: &'a str,
  of: &'a [Column<'a>],
  works: bool,
  sorts: bool,
  sorted: Option<usize>,
  line: Option<f32>,
  keys: bool,
}

impl<'a> Table<'a> {
  pub const HEADS: f32 = 26.0;
  const LEFT: f32 = 18.0;

  pub fn new(name: &'a str, of: &'a [Column<'a>]) -> Self {
    Table { name, of, works: false, sorts: false, sorted: None, line: None, keys: true }
  }
  /// One a person works, sorted by a column.
  pub fn sorted(mut self, by: Option<usize>) -> Self {
    (self.works, self.sorts) = (true, true);
    self.sorted = by;
    self
  }
  /// One whose rows are pressed, and stand in an order of their own.
  pub fn worked(mut self) -> Self {
    self.works = true;
    self
  }
  /// Whether the keys are on its rows: the one in hand has its marks then, and is no more than lit while they are elsewhere.
  pub fn keys(mut self, on: bool) -> Self {
    self.keys = on;
    self
  }
  /// Its cells stand in the first `high` of a row, which has more under them.
  pub fn line(mut self, high: f32) -> Self {
    self.line = Some(high);
    self
  }
  pub fn wide(&self) -> f32 {
    self.of.iter().map(|c| c.wide).sum()
  }
  pub fn columns(&self) -> usize {
    self.of.len()
  }
  /// Where what is in the column `i` of a row that begins at `x` lies: from, and to.
  pub fn column(&self, x: f32, i: usize) -> (f32, f32) {
    let x0 = x + self.of.iter().take(i).map(|c| c.wide).sum::<f32>();
    let (l, r) = self.pad(i);
    (x0 + l, x0 + self.of[i].wide - r)
  }

  fn pad(&self, i: usize) -> (f32, f32) {
    (if i == 0 { 10.0 } else { Self::LEFT }, if i + 1 == self.of.len() { 12.0 } else { 0.0 })
  }

  /// Its heads from `r`'s upper left corner: a response each, where it is worked.
  pub fn heads(&self, ui: &Ui, icons: &mut Icons, r: Rect) -> Vec<Response> {
    let pen = Pen::of(ui);
    let wire = pen.mix(Ink::chrome2(), 0.6);
    let foot = r.min.y + Self::HEADS;
    let w = self.wide();
    pen.h(r.min.x, r.min.x + w, foot - 1.0, wire);
    pen.ticks(r.min.x, r.min.x + w, foot - 4.0, 8.0, 3.0, wire);
    let id = id_of(ui, self.name);
    let mut x = r.min.x;
    let mut out = Vec::new();
    for (i, c) in self.of.iter().enumerate() {
      let zone = Rect::from_min_size(pos2(x, r.min.y), vec2(c.wide, Self::HEADS));
      let on = self.sorted == Some(i);
      let mut ink = if on { Ink::ink() } else { Ink::ink3() };
      if self.sorts && !c.head.is_empty() {
        let (resp, under) = touch(ui, zone, id.with(("head", i)), Sense::click(), &Stand::default());
        let name = format!("{}: sort by {}", self.name, c.head);
        resp.widget_info(|| WidgetInfo::selected(Role::ColumnHeader, true, on, &name));
        if under != Under::Rest && !on {
          ink = Ink::ink2();
        }
        out.push(resp);
      }
      if x > r.min.x || i == 0 {
        pen.v(x, foot - 7.0, foot, Ink::glow());
      }
      let mut job = theme::tag_job(c.head);
      job.sections.iter_mut().for_each(|s| s.format.color = ink);
      let mid = foot - 7.0 - 5.0;
      let (l, right) = self.pad(i);
      let at = if c.num { pen.text(zone.max.x - right, Align::Max, (mid, 10.0), job) } else { pen.text(x + l, Align::Min, (mid, 10.0), job) };
      if on {
        let cx = if c.num { at.min.x - 14.0 } else { at.max.x + 4.0 };
        pen.icon(icons, "chevron-down", pos2(cx, mid - 5.0), 10.0, ink);
      }
      x += c.wide;
    }
    out
  }

  /// A row of it in `r`: `on`, the one in hand; `changed`, one that is not as the program ships it.
  #[allow(clippy::too_many_arguments)]
  pub fn row(&self, ui: &Ui, icons: &mut Icons, r: Rect, name: &str, cells: &[Cell], on: bool, changed: bool) -> Response {
    let r = Rect::from_min_size(r.min, vec2(self.wide(), r.height()));
    let (resp, under) = touch(ui, r, id_of(ui, self.name).with(name), if self.works { Sense::click() } else { Sense::hover() }, &Stand::default());
    let role = if self.works { Role::Row } else { Role::Label };
    resp.widget_info(|| WidgetInfo::selected(role, true, on, name));
    let mut pen = Pen::of(ui);
    if on {
      let fill = pen.mix(Ink::chrome(), 0.24);
      pen.rect(r, fill);
      if self.keys {
        pen.brackets(r, 5.0, Ink::glow());
      }
      pen.on = fill;
    } else {
      if self.works && under != Under::Rest {
        let fill = pen.at(Ink::chrome(), "--k-s2");
        pen.rect(r, fill);
        pen.on = fill;
      }
      pen.dashes(r.min.x, r.max.x, r.max.y - 1.0, (1.0, 3.0), pen.mix(Ink::chrome2(), 0.32));
    }
    if changed {
      pen.rect(Rect::from_min_size(r.min, vec2(2.0, r.height())), Ink::hot());
    }
    let mid = r.min.y + self.line.unwrap_or(r.height()) / 2.0;
    let mut x = r.min.x;
    for (i, (c, cell)) in self.of.iter().zip(cells).enumerate() {
      let (l, right) = self.pad(i);
      let (x0, x1) = (x + l, x + c.wide - right);
      let words = |t: &str, ink: Color32| {
        pen.text_in(x0, Align::Min, (mid, 13.8), theme::job(t, face::body(), ink), x1 - x0 - 4.0);
      };
      match cell {
        Cell::None => {}
        Cell::Words(t) => words(t, Ink::ink()),
        Cell::Dim(t) if c.num => drop(pen.text(x1, Align::Max, (mid, 12.0), face::plain(t, face::num(12.0), Ink::ink3()))),
        Cell::Dim(t) => words(t, Ink::ink3()),
        Cell::Named(icon, t) | Cell::Found(icon, t, _) => {
          pen.icon(icons, icon, pos2(x0, (mid - 8.0).round()), 16.0, Ink::holo2());
          let found = if let Cell::Found(.., f) = cell { *f } else { &[] };
          crate::found_text(&pen, x0 + 25.0, (mid, 13.8), t, face::body(), Ink::ink(), found, x1 - x0 - 29.0);
        }
        Cell::Num(t) => drop(pen.text(x1, Align::Max, (mid, 12.0), face::plain(t, face::num(12.0), Ink::ink()))),
        Cell::File(t) | Cell::NoFile(t) => {
          let ink = match cell {
            Cell::NoFile(_) => Ink::warn(),
            _ if on => Ink::ink(),
            _ => Ink::holo2(),
          };
          pen.text_in(x0, Align::Min, (mid, 13.8), face::plain(t, face::mono(), ink), x1 - x0 - 4.0);
        }
        Cell::Wrong(t) => words(t, Ink::warn()),
        Cell::Key(k) => {
          let s = k.size(&pen.p);
          k.draw(&pen, pos2(x0, (mid - s.y / 2.0).round()));
        }
        Cell::Share(k, c) => meter(&pen, Rect::from_min_size(pos2(x0, (mid - 3.0).round()), vec2(72.0, 6.0)), *k, *c),
      }
      x += c.wide;
    }
    resp
  }
}

/// A tag over each few readings that belong together (`.k-facts > .k-tag`), a hairline from it to the edge of `r`; or to `end`, how much there is
/// of it, where that is said.
pub fn facts_head(ui: &Ui, r: Rect, name: &str, end: Option<&str>) {
  let pen = Pen::of(ui);
  let mid = r.center().y;
  let x = pen.text(r.min.x, Align::Min, (mid, 12.0), theme::tag_job(name)).max.x + 9.0;
  let right = end.map_or(r.max.x, |t| pen.text(r.max.x, Align::Max, (mid, 12.0), theme::job(t, face::cap(), Ink::ink3())).min.x - 9.0);
  pen.h(x.round(), right, (mid - 0.5).round(), pen.mix(Ink::chrome2(), 0.3));
  crate::said(ui, r, &end.map_or(name.to_string(), |t| format!("{name}: {t}")));
}

/// Where what a reading is now stands in its row ([`fact`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Now<'a> {
  /// it is this, up to the right edge
  Is(&'a str),
  /// something else writes it, in so much room at the right edge
  Room(f32),
  /// on lines of its own under the name, which has no row of points then: they would lead to nothing
  Under,
}

/// The row of points of a reading whose value something else writes: the next of them after those that are drawn, one each [`Lead::APART`] up to
/// [`Lead::CLEAR`] before the value, wherever in its room that begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lead {
  pub next: Pos2,
  pub ink: Color32,
}

impl Lead {
  pub const APART: f32 = 5.0;
  pub const CLEAR: f32 = 8.0;
}

/// A reading (`.k-facts > div`) in `r`: its name, a row of points, and what it is now up to the right edge.
pub fn fact(ui: &Ui, r: Rect, name: &str, now: Now) -> Lead {
  let pen = Pen::of(ui);
  let mid = r.center().y;
  let left = match now {
    Now::Is(v) => pen.text(r.max.x, Align::Max, (mid, 15.0), theme::job(v, face::body(), Ink::ink())).min.x,
    Now::Room(wide) => r.max.x - wide,
    Now::Under => r.max.x,
  };
  let (at, _) = pen.text_in(r.min.x, Align::Min, (mid, 15.0), theme::job(name, face::body(), Ink::ink2()), left - r.min.x - 10.0);
  let (x0, y, ink) = ((at.max.x + 8.0).round(), (mid + 2.5).floor(), pen.mix(Ink::chrome2(), 0.45));
  let n = if now == Now::Under { 0.0 } else { ((left - Lead::CLEAR - x0) / Lead::APART).ceil().max(0.0) };
  let next = x0 + n * Lead::APART;
  pen.dashes(x0, next, y, (1.0, Lead::APART - 1.0), ink);
  crate::said(ui, r, &if let Now::Is(v) = now { format!("{name}: {v}") } else { name.to_string() });
  Lead { next: pos2(next, y), ink }
}

/// The least room a reading `value` as wide takes with its name: narrower, its value goes under the name.
pub fn fact_wide(p: &egui::Painter, name: &str, value: f32) -> f32 {
  line::width(p, &theme::job(name, face::body(), Color32::WHITE)) + value + 20.0
}

/// A record (`.k-log > div`): when, of what kind, what was done, and what it took.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
  pub when: &'a str,
  pub kind: &'a str,
  pub ink: Color32,
  pub words: &'a str,
  /// milliseconds
  pub took: Option<f32>,
}

impl Record<'_> {
  pub const HIGH: f32 = 17.0;

  /// How far along a scale of equal ratios a time lies, from a tenth of a millisecond to a tenth of a second.
  pub fn share(ms: f32) -> f32 {
    ((ms.max(1e-3).log10() + 1.0) / 3.0).clamp(0.0, 1.0)
  }

  /// What it took, as it is written.
  fn took(&self) -> Option<String> {
    self.took.map(|ms| if ms < 100.0 { format!("{ms:.2} ms") } else { format!("{ms:.0} ms") })
  }
  /// All of it, for where its line cuts it: when and of what kind; and what was done, with what that took.
  pub fn whole(&self) -> (String, String) {
    (format!("{} {}", self.when, self.kind), format!("{}{}", self.words, self.took().map_or(String::new(), |t| format!(", {t}"))))
  }
  /// The same in a line.
  pub fn said(&self) -> String {
    let (what, words) = self.whole();
    format!("{what}: {words}")
  }

  /// It in `r`, on the wire down its left: a junction in the colour of its kind. And whether its words were cut.
  pub fn show(&self, ui: &Ui, r: Rect) -> (Response, bool) {
    let pen = Pen::of(ui);
    let mid = r.center().y;
    pen.v(r.min.x + 4.0, r.min.y, r.max.y, pen.mix(Ink::chrome2(), 0.55));
    let at = pos2(r.min.x + 4.5, mid);
    pen.dot(at, 4.2, pen.on);
    pen.dot(at, 2.4, self.ink);
    let mut x = r.min.x + 9.0 + 11.0;
    // (in a narrow panel the kind gives way first, then what it took)
    let w = r.width();
    let (kind, bar) = (w >= 360.0, w >= 460.0);
    pen.text(x + 46.0, Align::Max, (mid, 11.0), face::plain(self.when, face::num(11.0), Ink::ink3()));
    x += 46.0 + 11.0;
    if kind {
      pen.text_in(x, Align::Min, (mid, 10.0), theme::job(self.kind, face::cap(), self.ink), 70.0);
      x += 70.0 + 11.0;
    }
    let mut right = r.max.x - 12.0;
    if let (Some(ms), Some(t)) = (self.took, self.took()) {
      right = pen.text(right, Align::Max, (mid, 11.0), face::plain(&t, face::num(11.0), Ink::ink2())).min.x.min(right - 46.0) - 11.0;
      if bar {
        let m = Rect::from_min_size(pos2(right - 48.0, (mid - 3.0).round()), vec2(48.0, 6.0));
        meter(&pen, m, Record::share(ms), self.ink);
        right = m.min.x - 11.0;
      }
    }
    let (_, cut) = pen.text_in(x, Align::Min, (mid, 14.4), raised(self.words, face::body(), Ink::ink()), right - x);
    let said = self.said();
    let resp = ui.interact(r, ui.scope_id().with(("record", r.min.y as i32, &said)), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
    (resp, cut)
  }
}

/// `text` with a power after a `^` raised, as the drawings raise one: at 64 % of the size, up by 29 %.
pub fn raised(text: &str, font: egui::FontId, ink: Color32) -> LayoutJob {
  if text.contains('^') {
    sentence(text, font, ink)
  } else {
    theme::job(text, font, ink)
  }
}

/// [`raised`] of a part of what the program says: a number by itself in it stands beside the words before and after it.
pub fn sentence(text: &str, font: egui::FontId, ink: Color32) -> LayoutJob {
  let mut job = LayoutJob::default();
  let mut rest = text;
  while let Some(i) = rest.find('^') {
    crate::append(&mut job, theme::piece(&rest[..i], font.clone(), ink));
    let tail = &rest[i + 1..];
    let n = tail.char_indices().take_while(|(k, c)| c.is_ascii_digit() || (*k == 0 && matches!(c, '-' | '\u{2212}'))).count();
    let power: String = tail.chars().take(n).collect();
    let f = egui::FontId::new(font.size * 0.64 * theme::NUM_SCALE, theme::numbers());
    job.append(&power, 0.0, egui::TextFormat { font_id: f, color: ink, valign: Align::Min, ..Default::default() });
    rest = &tail[power.len()..];
  }
  crate::append(&mut job, theme::piece(rest, font, ink));
  job
}

/// A line of words as they were written: its number, and its pieces, each in the colour of what it is.
#[derive(Clone, Copy, Debug)]
pub struct CodeLine<'a> {
  pub number: usize,
  pub pieces: &'a [(Color32, &'a str)],
}

/// Words as they were written (`.k-code`): lines numbered on a ruler, and at the right all of them as a map, with the stretch that is shown.
#[derive(Clone, Copy, Debug)]
pub struct Code<'a> {
  name: &'a str,
  lines: &'a [CodeLine<'a>],
  /// the first line shown, of how many
  from: usize,
  of: usize,
  map: &'a [MapRow],
}

/// A row of a text's map: how long the lines it stands for are, of the widest it draws, and the colour of what most of them are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapRow {
  pub share: f32,
  pub ink: Color32,
}

/// A text's map in `high` pixels: a row of two for a stretch of its lines, each `(letters, colour)`; blank lines have no colour.
pub fn map_of(lines: impl ExactSizeIterator<Item = (usize, Option<Color32>)>, high: f32) -> Vec<MapRow> {
  let n = lines.len();
  let rows = ((high / 2.0).floor() as usize).max(1);
  let lines: Vec<_> = lines.collect();
  (0..rows)
    .map(|k| {
      let a = k * n / rows;
      let b = ((k + 1) * n / rows).max(a + 1).min(n);
      let part = lines.get(a..b).unwrap_or_default();
      let mut inks: Vec<(Color32, usize)> = Vec::new();
      for c in part.iter().filter_map(|l| l.1) {
        match inks.iter_mut().find(|i| i.0 == c) {
          Some(i) => i.1 += 1,
          None => inks.push((c, 1)),
        }
      }
      let share = part.iter().map(|l| l.0).sum::<usize>() as f32 / part.len().max(1) as f32 / 60.0;
      match inks.iter().max_by_key(|i| i.1) {
        Some(i) => MapRow { share: share.clamp(0.07, 1.0), ink: i.0 },
        None => MapRow { share: 0.0, ink: Color32::TRANSPARENT },
      }
    })
    .collect()
}

impl<'a> Code<'a> {
  pub const LINE: f32 = 15.0;
  const MAP: f32 = 36.0;

  /// `lines`: those shown, the first of them `from` of `of`; `map`: all of them ([`map_of`]).
  pub fn new(name: &'a str, lines: &'a [CodeLine<'a>], from: usize, of: usize, map: &'a [MapRow]) -> Self {
    Code { name, lines, from, of, map }
  }
  /// How many lines a box `high` high shows.
  pub fn fits(high: f32) -> usize {
    ((high - 12.0) / Self::LINE).floor().max(0.0) as usize
  }
  /// How high a map in it is.
  pub fn map_high(high: f32) -> f32 {
    (high - 12.0).max(0.0)
  }

  /// It in `r`; the lines cut short, each with its place; and, where the map is pressed or dragged, the line that is to come first.
  pub fn show(self, ui: &Ui, r: Rect) -> (Vec<(usize, Response)>, Option<usize>) {
    let mut pen = Pen::of(ui);
    let fill = pen.at(Ink::chrome(), "--k-s2");
    pen.rect(r, fill);
    pen.on = fill;
    let said = format!("{}, lines {} to {} of {}", self.name, self.from + 1, (self.from + self.lines.len()).min(self.of), self.of);
    crate::said(ui, r, &said);
    let mapped = self.of > self.lines.len();
    let right = r.max.x - 8.0 - if mapped { Self::MAP + 12.0 } else { 0.0 };
    let tick = pen.mix(Ink::chrome2(), 0.45);
    let mut cut = Vec::new();
    for (k, l) in self.lines.iter().enumerate() {
      let mid = r.min.y + 6.0 + (k as f32 + 0.5) * Self::LINE;
      pen.h(r.min.x, r.min.x + 4.0, (mid - 0.5).round(), tick);
      pen.text(r.min.x + 38.0, Align::Max, (mid, Self::LINE), face::plain(&l.number.to_string(), face::num(10.5), Ink::ink3()));
      let mut job = LayoutJob::default();
      for (c, t) in l.pieces {
        job.append(t, 0.0, egui::TextFormat { font_id: face::mono(), color: *c, ..Default::default() });
      }
      let x = r.min.x + 48.0;
      if pen.text_in(x, Align::Min, (mid, Self::LINE), job, right - x).1 {
        let zone = Rect::from_min_max(pos2(x, mid - Self::LINE / 2.0), pos2(right, mid + Self::LINE / 2.0));
        cut.push((k, ui.interact(zone, id_of(ui, self.name).with(("line", k)), Sense::hover())));
      }
    }
    let mut to = None;
    if mapped {
      let m = Rect::from_min_max(pos2(r.max.x - 8.0 - Self::MAP + 3.0, r.min.y + 6.0), pos2(r.max.x - 8.0 - 3.0, r.max.y - 6.0));
      for (k, row) in self.map.iter().enumerate().filter(|(_, w)| w.share > 0.0) {
        let y = m.min.y + 2.0 * k as f32;
        if y < m.max.y {
          pen.h(m.min.x, m.min.x + (m.width() * row.share).max(2.0), y, pen.mix(row.ink, 0.75));
        }
      }
      let resp = ui.interact(m.expand2(vec2(6.0, 4.0)), id_of(ui, self.name).with("map"), Sense::click_and_drag());
      let name = format!("Turn {}", self.name);
      resp.widget_info(|| WidgetInfo::labeled(Role::ScrollBar, true, &name));
      let k = |n: usize| n as f32 / self.of as f32 * m.height();
      let high = k(self.lines.len()).max(5.0);
      let on = resp.hovered() || resp.dragged();
      let top = m.min.y + k(self.from);
      let b = Rect::from_min_max(pos2(m.min.x - 4.0, (top - 1.0).round()), pos2(m.max.x + 4.0, (top + high + 1.0).round()));
      pen.brackets(b, 4.0, if on { Color32::WHITE } else { Ink::glow() });
      if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let most = self.of.saturating_sub(self.lines.len());
        to = Some((((q.y - m.min.y - high / 2.0) / m.height() * self.of as f32).round().max(0.0) as usize).min(most));
      }
    }
    (cut, to)
  }
}

/// The least a part of [`lanes`] is wide, as far as there is room: it can be pressed.
const LANE: f32 = 12.0;

/// How wide each of `of` is, together `wide`: by what it is of them all, and none under [`LANE`], or under an even share where that is less.
fn shares(of: &[f32], wide: f32) -> Vec<f32> {
  let least = LANE.min(wide / of.len().max(1) as f32);
  let mut narrow = vec![false; of.len()];
  loop {
    let rest: f32 = of.iter().zip(&narrow).filter(|n| !n.1).map(|n| n.0.max(0.0)).sum();
    let left = wide - least * narrow.iter().filter(|n| **n).count() as f32;
    let share = |n: f32| if rest > 0.0 { left * n.max(0.0) / rest } else { least };
    let more: Vec<usize> = (0..of.len()).filter(|&i| !narrow[i] && share(of[i]) < least).collect();
    if more.is_empty() {
      return of.iter().zip(&narrow).map(|(n, narrow)| if *narrow { least } else { share(*n) }).collect();
    }
    more.into_iter().for_each(|i| narrow[i] = true);
  }
}

/// A stretch of time in its parts (`.k-lanes`), one after another across `r`, each by its name and as long as it lasts: its number where there is
/// room for it, and the one that is on. Each is pressed.
pub fn lanes(ui: &Ui, r: Rect, of: &[(&str, f32)], on: Option<usize>) -> Vec<Response> {
  let pen = &Pen::of(ui);
  let n = of.len().max(1) as f32;
  let gap = 2.0f32.min(r.width() / n / 4.0);
  let mut x = r.min.x;
  let mut out = Vec::with_capacity(of.len());
  let lasts: Vec<f32> = of.iter().map(|o| o.1).collect();
  for (i, w) in shares(&lasts, r.width() - gap * (n - 1.0)).into_iter().enumerate() {
    let (l, t, b) = (x, r.min.y, r.max.y);
    let e = x + w;
    let mid = r.center().y;
    let tip = 5.0f32.min(w / 3.0);
    let (resp, under) = touch(ui, Rect::from_min_max(pos2(l, t), pos2(e, b)), id_of(ui, "lanes").with(i), Sense::click(), &Stand::default());
    resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, on == Some(i), of[i].0));
    let fill = match on == Some(i) {
      true => pen.ink(Ink::hot()),
      false => pen.mix(Ink::chrome(), if under == Under::Rest { 0.34 } else { 0.5 }),
    };
    // (a part is an arrow: the notch at its start as deep as the one before is pointed. It is not convex, but filled from its first corner out,
    // and all of it is seen from the notch)
    pen.poly(vec![pos2(l + tip, mid), pos2(l, t), pos2(e - tip, t), pos2(e, mid), pos2(e - tip, b), pos2(l, b)], fill);
    let ink = if on == Some(i) { Ink::bg() } else { Ink::ink2() };
    let job = face::plain(&(i + 1).to_string(), face::num(11.0), ink);
    if line::width(&pen.p, &job) + 12.0 <= w {
      pen.over(fill).text(l + 7.0, Align::Min, (mid, 11.0), job);
    }
    out.push(resp);
    x = e + gap;
  }
  out
}

/// A box something is drawn in: a fill and a hairline.
pub fn well(pen: &Pen, r: Rect) -> Color32 {
  let fill = pen.at(Ink::chrome(), "--k-s2");
  pen.rect(r, fill);
  pen.edge(r, Cut::NONE, pen.mix(Ink::chrome2(), 0.22));
  fill
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_parts_of_a_stretch_of_time_are_as_long_as_they_last_and_never_too_narrow_to_press() {
    let near = |a: Vec<f32>, b: &[f32]| assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3), "{a:?}, not {b:?}");
    near(shares(&[10.0, 10.0, 10.0, 10.0, 5.0], 450.0), &[100.0, 100.0, 100.0, 100.0, 50.0]);
    near(shares(&[240.0, 1.0, 1.0], 200.0), &[176.0, 12.0, 12.0]);
    // (one that is wide enough by itself is not once the narrow ones have theirs)
    near(shares(&[1.0, 7.0, 100.0], 175.0), &[12.0, 12.0, 151.0]);
    near(shares(&[10.0; 100], 200.0), &[2.0; 100]);
    near(shares(&[0.0, 0.0], 100.0), &[12.0, 12.0]);
    assert!(shares(&[], 100.0).is_empty());
  }

  #[test]
  fn a_records_time_stands_a_third_further_for_ten_times_as_long() {
    let s = Record::share;
    assert!((s(0.1) - 0.0).abs() < 1e-6 && (s(1.0) - 1.0 / 3.0).abs() < 1e-5 && (s(10.0) - 2.0 / 3.0).abs() < 1e-5 && s(100.0) == 1.0 && s(5000.0) == 1.0);
  }

  #[test]
  fn a_texts_map_has_every_stretch_of_it_in_the_colour_of_what_most_of_it_is() {
    let (a, b) = (Color32::RED, Color32::BLUE);
    let lines: Vec<(usize, Option<Color32>)> = (0..100)
      .map(|i| {
        if i < 50 {
          (30, Some(a))
        } else if i < 60 {
          (0, None)
        } else {
          (60, Some(b))
        }
      })
      .collect();
    let m = map_of(lines.into_iter(), 20.0);
    assert_eq!(m.len(), 10);
    assert!(m[..5].iter().all(|r| r.ink == a && (r.share - 0.5).abs() < 1e-6), "{m:?}");
    assert_eq!(m[5].share, 0.0);
    assert!(m[6..].iter().all(|r| r.ink == b && r.share == 1.0));
    // fewer lines than rows: every line still there
    let m = map_of([(60, Some(a)), (60, Some(b))].into_iter(), 20.0);
    assert!(m.iter().filter(|r| r.ink == a).count() == 5 && m.iter().filter(|r| r.ink == b).count() == 5);
  }

  #[test]
  fn a_power_is_raised_out_of_its_words() {
    let j = raised("2^11 generations to 8,128; next 2^8", face::body(), Color32::WHITE);
    assert_eq!(j.text, "211 generations to 8,128; next 28");
    let small: Vec<&str> = j.sections.iter().filter(|s| s.format.font_id.size < 9.0).map(|s| &j.text[s.byte_range.start.0..s.byte_range.end.0]).collect();
    assert_eq!(small, ["11", "8"]);
  }
}
