//! The instruments that are read as words (ui/spec.html, Probe and instruments): the engines' readings, what the overlays' marks mean, and what the
//! engines did, a record a line.

use controls::{fact, fact_wide, facts_head, Button, Check, Meaning, Now, Pen, Pic, Record, Scroll};

use super::*;
use crate::app::{
  pages::{Section, Value},
  readings::{self, Minute, Whose},
  scene::{ConsoleScene, LegendScene, ReadingScene, RecordScene},
  SettingCmd,
};

/// A reading's row and what lies under it; the tag over a group's, and what lies between the last row of one group and the tag of the next.
const ROW: f32 = 15.0;
const UNDER: f32 = 7.0;
const HEAD_ROW: f32 = 12.0;
const GROUP: f32 = 14.0;
/// The least a column of readings takes across, and what lies between two.
const COLUMN: f32 = 196.0;
const BETWEEN: f32 = 28.0;
/// A chart of the last minutes: the least it is high, its head with what lies under that, and what lies over it.
const CHART: f32 = 40.0;
const CHART_HEAD: f32 = HEAD_ROW + UNDER;
const OVER: f32 = 14.0;
/// The room of the buttons at a panel's foot.
const FOOT: f32 = 10.0 + 23.0;
/// Between two meanings of the legend.
const APART: f32 = 15.0;

/// The frames' numbers at their panel's largest, each with its slot's place ([`Slot::FrameStat`]); `late` letters of what the late ones waited for.
fn frame_readings(late: usize) -> [(ReadingScene, u8); 3] {
  let of = |name: &'static str, room: usize| ReadingScene { group: "", name, rank: 0, room };
  [(of("Half of them within", 8), 1), (of("In the chart", 52), 4), (of("Since the start", late), 5)]
}

/// How a reading stands in a row `w` wide.
#[derive(Clone, Copy)]
struct Stands {
  high: f32,
  /// its value goes under its name, on lines of its own
  under: bool,
}

/// How a reading stands in a row `w` wide, `line` a line of its value as the renderer writes it.
fn stands(p: &egui::Painter, r: &ReadingScene, w: f32, line: f32) -> Stands {
  let value = value_wide(r);
  let under = fact_wide(p, r.name, value) > w;
  let lines = (value / (w - 12.0).max(40.0)).ceil().clamp(1.0, 3.0);
  Stands { high: if under { (ROW + 2.0 + line * lines).ceil() } else { ROW }, under }
}

/// The room a reading's value takes, by how long it is now (its digits are wider than its letters are on average).
fn value_wide(r: &ReadingScene) -> f32 {
  6.2 * r.room as f32 + 4.0
}

/// Groups `high` each in at most `n` columns, in their order, the tallest column as low as can be: the group each column begins with, and how high
/// the tallest is.
fn columns(high: &[f32], n: usize) -> (Vec<usize>, f32) {
  fn part(high: &[f32], i: usize, left: usize, tallest: f32, begins: &mut Vec<usize>, best: &mut (Vec<usize>, f32)) {
    if i == high.len() {
      if tallest < best.1 {
        *best = (begins.clone(), tallest);
      }
      return;
    }
    if left == 0 {
      return;
    }
    begins.push(i);
    let mut h = -GROUP;
    for j in i..high.len() {
      h += GROUP + high[j];
      part(high, j + 1, left - 1, tallest.max(h), begins, best);
    }
    begins.pop();
  }
  let mut best = (Vec::new(), f32::INFINITY);
  part(high, 0, n.max(1), 0.0, &mut Vec::new(), &mut best);
  best
}

/// Where readings stand in a room: the tag of each group, each row by its place among them, how wide a column is, and how high they are all together.
#[derive(Debug, Default)]
struct Rows {
  heads: Vec<(Pos2, &'static str)>,
  rows: Vec<(usize, Pos2)>,
  wide: f32,
  high: f32,
}

/// Readings in a room `w` wide and `room` high from its corner on: as many as there is room for, those most asked after first, in their order under
/// the tag of what they are of, and that in as many columns as it is wide enough for; never one cut. `chart`: the rank from which a chart under
/// them comes before the rest, where it has the least of its room.
fn rows(p: &egui::Painter, of: &[ReadingScene], w: f32, room: f32, line: f32, chart: Option<u8>) -> Rows {
  let mut groups: Vec<&'static str> = Vec::new();
  for r in of {
    if !groups.contains(&r.group) {
      groups.push(r.group);
    }
  }
  let n = (((w + BETWEEN) / (COLUMN + BETWEEN)) as usize).clamp(1, groups.len().max(1));
  let wide = (w - (n - 1) as f32 * BETWEEN) / n as f32;
  let each: Vec<f32> = of.iter().map(|r| stands(p, r, wide, line).high).collect();
  let laid = |shown: &[bool]| {
    let of_group = |g: &str| of.iter().zip(&each).zip(shown).filter(|((r, _), s)| **s && r.group == g).map(|((_, h), _)| UNDER + h).sum::<f32>();
    let there: Vec<(&'static str, f32)> = groups.iter().map(|g| (*g, of_group(g))).filter(|g| g.1 > 0.0).collect();
    let high: Vec<f32> = there.iter().map(|g| HEAD_ROW + g.1).collect();
    let (begins, tallest) = columns(&high, n);
    (there, high, begins, if tallest.is_finite() { tallest } else { 0.0 })
  };
  let mut order: Vec<usize> = (0..of.len()).collect();
  order.sort_by_key(|&i| of[i].rank);
  let least = OVER + CHART_HEAD + CHART;
  let mut shown = vec![false; of.len()];
  let mut high = 0.0;
  for i in order {
    shown[i] = true;
    let kept = if chart.is_some_and(|c| of[i].rank >= c) && high + least <= room { least } else { 0.0 };
    let now = laid(&shown).3;
    if now + kept <= room {
      high = now;
    } else {
      shown[i] = false;
    }
  }
  let (there, highs, begins, high) = laid(&shown);
  let mut out = Rows { wide, high, ..Default::default() };
  for (c, &from) in begins.iter().enumerate() {
    let (x, mut y) = (c as f32 * (wide + BETWEEN), 0.0);
    for g in from..begins.get(c + 1).copied().unwrap_or(there.len()) {
      out.heads.push((pos2(x, y), there[g].0));
      let mut at = y + HEAD_ROW + UNDER;
      for (i, r) in of.iter().enumerate().filter(|(i, r)| shown[*i] && r.group == there[g].0) {
        debug_assert_eq!(r.group, there[g].0);
        out.rows.push((i, pos2(x, at)));
        at += each[i] + UNDER;
      }
      y += highs[g] + GROUP;
    }
  }
  out
}

impl Build<'_> {
  /// The rows of `whose` panel in `r` ([`rows`]), their figures the renderer's. How high they are.
  fn readings(&mut self, ui: &Ui, r: Rect, whose: Whose, chart: Option<u8>) -> f32 {
    let of = self.scene.rows.iter().find(|x| x.whose == whose).map_or(Vec::new(), |x| x.rows.clone());
    let laid = rows(ui.painter(), &of, r.width(), r.height(), self.reading_line(), chart);
    let from = r.min.to_vec2();
    for (at, name) in &laid.heads {
      facts_head(ui, Rect::from_min_size(*at + from, vec2(laid.wide, HEAD_ROW)), name, None);
    }
    for &(i, at) in &laid.rows {
      self.reading(ui, at + from, laid.wide, &of[i], Slot::Reading(whose, of[i].rank));
    }
    laid.high
  }

  /// What went up and down by itself in the last minutes, as far back as there is room for, one under the other in `r`: each its tag with how long that
  /// is, what stands at its head and at its foot, and a mark a quarter of a second, the newest at the right, the renderer's. As many as there is room for.
  fn minutes(&mut self, ui: &Ui, r: Rect, of: &[(Minute, &str)]) {
    let least = OVER + CHART_HEAD + CHART;
    let n = ((r.height() / least) as usize).min(of.len());
    if n == 0 {
      return;
    }
    let high = r.height() / n as f32 - OVER - CHART_HEAD;
    let pen = Pen::of(ui);
    let (cap, ppp) = (self.out.faces[FaceId::VisCap as usize].clone(), ui.ctx().pixels_per_point());
    for (k, (of, name)) in of.iter().take(n).enumerate() {
      let y = r.min.y + OVER + k as f32 * (OVER + CHART_HEAD + high);
      let letters = self.scene.rows.iter().flat_map(|x| &x.charts).find(|c| c.0 == *of).map_or(0, |c| c.1);
      let label = readings::label(letters);
      let long = readings::marks_in(r.width(), letters) as f64 * readings::EVERY;
      facts_head(ui, Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), HEAD_ROW)), name, Some(&format!("{long:.0} s")));
      let (x0, top, foot) = (r.min.x + label, (y + CHART_HEAD + 6.0).round(), (y + CHART_HEAD + high - 5.0).round());
      for (at, slot) in [(top, Slot::Head(*of)), (foot, Slot::Foot(*of))] {
        pen.dashes(x0, r.max.x, at, (2.0, 4.0), pen.mix(Ink::chrome(), 0.28));
        let base = line::on_pixel(at + 4.0, ppp);
        let room = Rect::from_min_size(pos2(r.min.x, base - cap.baseline), vec2(label - 8.0, cap.height));
        self.slot_nums(ui, room, slot, FaceId::VisCap, Some(FaceId::VisCapNum), Ink::ink3(), Align::Max);
      }
      self.slot_at(ui, Rect::from_min_max(pos2(x0, top + 0.5), pos2(r.max.x, foot + 0.5)), Slot::Minute(*of), FaceId::Cap, Ink::holo2(), Align::Min);
    }
  }

  /// The run's instruments (`probe.hud`), from the panel's second step on: on a float plate, the tag head, the readings, the generations and the frames
  /// a second of the last minutes, and at its foot a race asked for and the readings copied.
  pub(super) fn engines_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    if step == 0 {
      self.engine_rows(ui, rect);
      return;
    }
    let inner = self.instrument(ui, PanelId::Engines, rect);
    let room = Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - FOOT));
    let high = self.readings(ui, room, Whose::Engines, (step >= 2).then_some(14));
    if step >= 2 {
      self.minutes(ui, Rect::from_min_max(pos2(room.min.x, room.min.y + high), room.max), &[(Minute::Speed, "Generations a second"), (Minute::Frames, "Frames a second")]);
    }
    let y = inner.max.y - 23.0;
    let race = Button::new("Race the engines now", "Race now").icon("flag").key(self.keys.of("probe.race")).small().at(ui, self.icons, pos2(inner.min.x, y));
    self.given(&race, "Race the engines now", Command::act("probe.race"));
    self.copy_button(ui, pos2(race.rect.max.x + 8.0, y));
  }

  /// An instrument's float plate with its tag head; what is left inside it under that.
  pub(super) fn instrument(&mut self, ui: &mut Ui, id: PanelId, rect: Rect) -> Rect {
    self.plate(ui, id, rect, Bar::Right);
    let inner = Self::inside(rect);
    let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut hui, id.icon(), id.name());
    Rect::from_min_max(pos2(inner.min.x, inner.min.y + 16.0 + 10.0), inner.max)
  }

  /// What is under the cursor (`probe.cell`, `probe.tile`, `probe.node`), as the main window's drawing has it: no plate, a tag head, the cursor and the
  /// state with its swatch side by side, the tile under them; at its largest on a plate, the cursor and the state, and the rest a reading a row.
  pub(super) fn probe_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    if step >= 2 {
      let inner = self.instrument(ui, PanelId::Probe, rect);
      if self.reads_a_mark(ui, rect) {
        return;
      }
      let y = self.cursor_and_state(ui, inner.min, inner.width()) + OVER;
      self.readings(ui, Rect::from_min_max(pos2(inner.min.x, y), pos2(inner.max.x, inner.max.y - FOOT)), Whose::Cursor, None);
      self.copy_button(ui, pos2(inner.min.x, inner.max.y - 23.0));
      return;
    }
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut cui, PanelId::Probe.icon(), PanelId::Probe.name());
    if self.reads_a_mark(&cui, rect) {
      return;
    }
    let foot = self.cursor_and_state(&cui, pos2(rect.min.x, rect.min.y + 26.0), rect.width());
    // (`.fullw`: the tile's 100 under the panel's top)
    let at = pos2(rect.min.x, (foot + 10.0).max(rect.min.y + 100.0));
    if rect.max.y - at.y >= TILE_HIGH {
      self.readout_at(&cui, at, rect.width(), Readout { value: Slot::Probe(2), swatch: false, name: "tile", small: Some(Slot::Probe(3)) });
    }
  }

  /// Whether the cursor is a visual's own: what its mark reads stands in the panel then, which the renderer writes.
  fn reads_a_mark(&mut self, ui: &Ui, rect: Rect) -> bool {
    let is = self.scene.reading.is_some();
    if is {
      ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, crate::compose::gpu::ReadsCallback { probe: true }));
    }
    is
  }

  /// The readouts of the cursor and of the state, side by side in `w` from `at`, eight apart: the state's box as wide as the drawing has it for its swatch
  /// and two digits, the cursor's what that leaves; in a panel narrower than the drawing's the state's gives up what lies after its digits, so that
  /// the cursor's keeps its room. Where they end.
  fn cursor_and_state(&mut self, ui: &Ui, at: Pos2, w: f32) -> f32 {
    let state = (STATE_W - (PROBE_W - w).max(0.0)).max(STATE_LEAST);
    let h = self.readout_at(ui, at, w - state - 8.0, Readout { value: Slot::Probe(0), swatch: false, name: "cursor", small: None });
    self.readout_at(ui, pos2(at.x + w - state, at.y), state, Readout { value: Slot::Probe(1), swatch: true, name: "state", small: None });
    at.y + h
  }

  /// The readout at its largest (`frame.status`): on a float plate, the generation as at the step before, the pattern and its run a reading a row, and the
  /// population of the last minutes.
  pub(super) fn run_panel(&mut self, ui: &mut Ui, rect: Rect) {
    self.plate(ui, PanelId::Readout, rect, Bar::Right);
    let inner = Self::inside(rect);
    let box_ = readout_plate(rect, 2);
    self.generation(ui, box_, true);
    let room = Rect::from_min_max(pos2(inner.min.x, box_.max.y + OVER), inner.max);
    let high = self.readings(ui, room, Whose::Run, Some(8));
    if self.scene.readout.population {
      self.minutes(ui, Rect::from_min_max(pos2(room.min.x, room.min.y + high), room.max), &[(Minute::Population, "Population")]);
    }
  }

  /// A button that hands the reading on screen to the clipboard (`probe.copy`).
  pub(super) fn copy_button(&mut self, ui: &Ui, at: Pos2) -> Rect {
    let r = Button::new("Copy the reading", "Copy").icon("copy").key(self.keys.of("probe.copy")).small().at(ui, self.icons, at);
    self.given(&r, "Copy the reading", Command::act("probe.copy"));
    r.rect
  }

  /// A line of a reading's value, as high as the renderer sets it: its face's own height, in whole pixels of the display.
  fn reading_line(&self) -> f32 {
    self.out.faces.get(FaceId::VisBody as usize).map_or(ROW, |f| f.height.max(ROW))
  }

  /// A reading from `at` in a row `w` wide: its name, a row of points, and the room its value has, which the renderer writes at every frame. How
  /// high it stands.
  fn reading(&mut self, ui: &Ui, at: Pos2, w: f32, r: &ReadingScene, slot: Slot) -> f32 {
    let Stands { high: h, under } = stands(ui.painter(), r, w, self.reading_line());
    let line = Rect::from_min_size(at, vec2(w, ROW));
    let lead = fact(ui, line, r.name, if under { Now::Under } else { Now::Room(value_wide(r)) });
    let (room, align) = if under {
      (Rect::from_min_max(pos2(at.x + 12.0, at.y + ROW + 2.0), pos2(line.max.x, at.y + h)), Align::Min)
    } else {
      (Rect::from_min_max(pos2(line.max.x - value_wide(r), at.y), line.max), Align::Max)
    };
    self.slot_nums(ui, room, slot, FaceId::VisBody, Some(FaceId::VisBodyNum), Ink::ink(), align);
    if let Some(s) = self.out.slots.last_mut().filter(|_| !under) {
      s.lead = Some(lead);
    }
    h
  }

  /// The frames' numbers under their chart, at its largest: the median, how many were late, and what the late ones since the start waited for.
  pub(super) fn frame_facts(&mut self, ui: &mut Ui, r: Rect) {
    let mut y = r.min.y;
    for (f, slot) in frame_readings(self.scene.late_room) {
      y += self.reading(ui, pos2(r.min.x, y), r.width(), &f, Slot::FrameStat(slot)) + UNDER;
    }
  }
  /// How high they stand in a room `w` wide.
  pub(super) fn frame_facts_high(&self, p: &egui::Painter, w: f32) -> f32 {
    let line = self.reading_line();
    frame_readings(self.scene.late_room).iter().map(|(f, _)| stands(p, f, w, line).high + UNDER).sum::<f32>() - UNDER
  }

  // ---- the overlays' legend ---------------------------------------------------------------

  /// The legend of the overlays shown (`overlay.legend`, O L), over the console or beside it: each one's lamp made larger in its cell, its name,
  /// what each of its marks stands for, a tap a part, and the engine's own line. Whether it is drawn.
  pub(super) fn legend_plate(&mut self) -> bool {
    let s = self.scene;
    let c: &ConsoleScene = &s.console;
    if !c.legend_on || c.legend.is_empty() {
      return false;
    }
    let Some(p) = s.layout.panel(PanelId::Console).filter(|p| matches!(p.shown, Shown::Open)) else { return false };
    let measure = self.ctx.debug_painter();
    let highs = |w: f32| -> Vec<f32> { c.legend.iter().map(|l| meaning(l, &strs(l)).high(&measure, w)).collect() };
    let whole = |highs: &[f32]| highs.iter().sum::<f32>() + APART * (highs.len() - 1) as f32;
    let r = legend_place(p.rect, s.size, |w| whole(&highs(w)));
    let w = r.width() - LEGEND_ROUND.x;
    let highs = highs(w);
    let whole = whole(&highs);
    let ctx = self.ctx.clone();
    self.area("legend", r.min, Order::Middle).show(&ctx, |ui| {
      ui.set_min_size(r.size());
      crate::compose::kit::float_plate(ui.painter(), r, true, false, false);
      controls::draw::stand_on(ui, self.under());
      // (it lies over panels whose plates are its own colour: a hairline round it, as a tip has)
      let pen = Pen::of(ui);
      pen.edge(r, controls::Cut { tl: theme::size("--k-cut"), ..controls::Cut::NONE }, pen.mix(Ink::chrome2(), 0.38));
      let inner = Rect::from_min_max(r.min + vec2(18.0, 14.0), r.max - vec2(16.0, 14.0));
      Scroll::new("the legend").show(ui, inner, Rect::from_min_max(inner.min, pos2(r.max.x, inner.max.y)), |ui, _| {
        ui.set_height(whole);
        let mut y = ui.max_rect().min.y;
        for (i, (l, h)) in c.legend.iter().zip(&highs).enumerate() {
          let at = Rect::from_min_size(pos2(inner.min.x, y), vec2(w, *h));
          let of = strs(l);
          let m = meaning(l, &of);
          let parts = m.show(ui, at);
          let lamp = parts.lamp.min + Vec2::splat(2.0);
          l.svg.map_or(Pic::Icon(l.icon), |(key, svg)| Pic::Svg(key, svg)).draw(&Pen::of(ui), self.icons, lamp, 20.0, m.colour);
          for (t, r) in of.iter().zip(&parts.words) {
            self.defined(ui, *r, t, l.among);
          }
          self.slot_nums(ui, parts.now, Slot::Legend(i as u8), FaceId::VisCap, Some(FaceId::VisCapNum), Ink::ink3(), Align::Min);
          y += h + APART;
        }
      });
    });
    true
  }

  /// The paper's terms in words that stand in `r` (`vis.terms`): while the pointer is over the words each term's first use is dotted under, and the
  /// one it is on gives its definition in a tip.
  fn defined(&mut self, ui: &Ui, r: Rect, text: &str, among: crate::terms::Among) {
    controls::said(ui, r, text);
    let (galley, _) = line::wrap(ui.painter(), 15.0, theme::job(text, theme::kit_font("--k-t-body"), Ink::ink2()), r.width(), 6);
    let over = ui.rect_contains_pointer(r);
    let at = |i: usize| galley.pos_from_cursor(egui::text::CCursor::new(text[..i].chars().count()));
    let mut seen: Vec<&str> = Vec::new();
    for (range, term) in crate::terms::find(text, among) {
      // the lines it lies on: a term of two words may be broken between them
      let mut lines: Vec<Rect> = Vec::new();
      for (k, ch) in text[range.clone()].char_indices() {
        let (a, b) = (at(range.start + k), at(range.start + k + ch.len_utf8()));
        let to = if b.min.y > a.min.y + 1.0 { a.min.x } else { b.min.x };
        match lines.last_mut() {
          Some(l) if (l.min.y - a.min.y).abs() < 1.0 => l.max.x = l.max.x.max(to),
          _ => lines.push(Rect::from_min_max(a.min, pos2(to, a.max.y))),
        }
      }
      let first = !seen.contains(&term.name);
      seen.push(term.name);
      for l in lines.iter().map(|l| l.translate(r.min.to_vec2())) {
        if over && first {
          Pen::of(ui).dashes(l.min.x, l.max.x, l.max.y - 1.0, (1.0, 2.0), Ink::chrome2());
        }
        if ui.rect_contains_pointer(l) {
          let p = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("term tip")));
          let tip = Tip::new(term.name).body(Some(term.means)).draw(&p, controls::Hangs::From(l), self.window());
          self.out.term = Some((term.name, tip.r));
        }
      }
    }
  }

  // ---- the log ----------------------------------------------------------------------------

  /// What the engines did (`probe.log`): on a float plate, the tag head, a check a kind of record; a record a line, the newest at the foot.
  pub(super) fn log_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    self.plate(ui, PanelId::Log, rect, Bar::Right);
    let inner = Self::inside(rect);
    let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut hui, "logs", "What the engines did");
    let s = self.scene;
    let mut y = inner.min.y + 16.0 + 10.0;
    if step >= 1 {
      let mut x = inner.min.x;
      for (i, (name, on)) in s.log_kinds.iter().enumerate() {
        let label = format!("Show {name}");
        let check = Check::new(&label, name, *on);
        let size = check.size(ui.painter());
        if x + size.x > inner.max.x && x > inner.min.x {
          x = inner.min.x;
          y += 16.0 + 8.0;
        }
        let resp = check.at(ui, pos2(x, y));
        self.given(&resp, &label, Command::Setting(SettingCmd::Give(Section::Panel(PanelId::Log), i, Value::Bool(!*on))));
        x += size.x + 17.0;
      }
      y += 16.0 + 13.0;
    }
    let room = Rect::from_min_max(pos2(inner.min.x, y), inner.max);
    if room.height() < Record::HIGH {
      return;
    }
    if s.log.is_empty() {
      controls::empty(ui, self.icons, Rect::from_min_size(room.min, vec2(room.width(), room.height().min(160.0))), "logs", "Nothing yet", "The engines' records come as they run");
      return;
    }
    Scroll::new("what the engines did").follow(true).show(ui, room, Rect::from_min_max(room.min, pos2(rect.max.x - 4.0, room.max.y)), |ui, view| {
      ui.set_height(Record::HIGH * s.log.len() as f32);
      let origin = ui.max_rect().min;
      for (i, r) in s.log.iter().enumerate() {
        let y = Record::HIGH * i as f32;
        if y + Record::HIGH >= view.min.y && y <= view.max.y {
          let r = record(r);
          let (resp, cut) = r.show(ui, Rect::from_min_size(origin + vec2(0.0, y), vec2(room.width(), Record::HIGH)));
          if cut {
            let (what, words) = r.whole();
            self.tells(&resp, &Tip::new(&what).body(Some(&words)), None);
          }
        }
      }
    });
  }
}

/// What is round the legend's words: at its two sides, and over and under them.
const LEGEND_ROUND: Vec2 = vec2(34.0, 28.0);

/// Where the legend lies, by the console in a window of `window` points, its words `high` high at a width: over the console's upper edge while all of
/// it fits there; else at its right or at its left, where there is room; and in a window with none, over the console, as much of it as there is room for.
fn legend_place(console: Rect, window: Vec2, high: impl Fn(f32) -> f32) -> Rect {
  const EDGE: f32 = 6.0;
  let wide = 400.0f32.max(console.width() - LEGEND_ROUND.x) + LEGEND_ROUND.x;
  let size = |w: f32| vec2(w, high(w - LEGEND_ROUND.x) + LEGEND_ROUND.y);
  // (as far to the right as the console, where it would run out of the window)
  let over = size(wide.min(window.x - 2.0 * EDGE));
  let x = console.min.x.min(window.x - EDGE - over.x).max(EDGE);
  let room = console.min.y - EDGE - STRIP - EDGE;
  if over.y <= room {
    return Rect::from_min_size(pos2(x, console.min.y - EDGE - over.y), over);
  }
  let (left, right) = (console.min.x - 8.0 - EDGE, window.x - EDGE - console.max.x - 8.0);
  let foot = window.y - 12.0;
  let most = foot - STRIP - EDGE;
  if left.max(right) >= 280.0 {
    let at_right = right >= wide || right >= left;
    let s = size(wide.min(if at_right { right } else { left }));
    let h = s.y.min(most);
    let x = if at_right { console.max.x + 8.0 } else { console.min.x - 8.0 - s.x };
    return Rect::from_min_size(pos2(x, foot - h), vec2(s.x, h));
  }
  let h = over.y.min(room.max(most / 2.0));
  Rect::from_min_size(pos2(x, (console.min.y - EDGE - h).max(STRIP + EDGE)), vec2(over.x, h))
}

fn strs(l: &LegendScene) -> Vec<&str> {
  l.parts.iter().map(String::as_str).collect()
}

fn meaning<'a>(l: &'a LegendScene, parts: &'a [&'a str]) -> Meaning<'a> {
  Meaning { colour: Color32::from_rgb(l.colour[0], l.colour[1], l.colour[2]), name: &l.name, parts, now: l.long }
}

/// A record in its kind's colour, as the drawing has them: the engine's whose work it is, warm what was slow, the warning what was late or wrong.
fn record(r: &RecordScene) -> Record<'_> {
  use ghl::TraceKind as K;
  let (kind, ink) = match r.kind {
    K::Stride => ("strides", Ink::chrome2()),
    K::Race => ("races", Ink::holo2()),
    K::Trial => ("trials", Ink::holo2()),
    K::Flight => ("flight", Ink::eng("recursion")),
    K::Reclaim => ("reclaims", Ink::eng("recursion")),
    K::Gpu => ("the GPU", Ink::eng("gpu")),
    K::Slow => ("slow work", Ink::hot()),
    K::LateFrame => ("late frames", Ink::warn()),
    K::Warning => ("warnings", Ink::warn()),
  };
  Record { when: &r.when, kind, ink, words: &r.words, took: r.took }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Groups go into columns in their order, a group whole in one, the tallest column as low as any way of dividing them has it.
  #[test]
  fn groups_are_divided_as_evenly_as_they_can_be() {
    assert_eq!(columns(&[], 3), (Vec::new(), 0.0));
    assert_eq!(columns(&[100.0, 50.0, 40.0], 1), (vec![0], 190.0 + 2.0 * GROUP));
    assert_eq!(columns(&[100.0, 50.0, 40.0], 2), (vec![0, 1], 90.0 + GROUP));
    assert_eq!(columns(&[40.0, 50.0, 100.0], 2), (vec![0, 2], 90.0 + GROUP));
    assert_eq!(columns(&[110.0, 50.0, 40.0], 7), (vec![0, 1, 2], 110.0), "a column each where there are as many: two in one would leave another empty");
  }

  /// However wide and high the room is and however long the figures are, the readings in it are whole, apart, in their order under the tag of their group,
  /// and of those left out none is asked after sooner than one that is there and takes as little room.
  /// spec: frame.panel-detail
  #[test]
  fn readings_stand_whole_in_the_columns_there_is_room_for_those_most_asked_after_first() {
    let ctx = egui::Context::default();
    theme::install(&ctx, None);
    // (a face is there from the second pass on)
    for _ in 0..2 {
      ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
    }
    let p = ctx.debug_painter();
    let names = ["Generations a second", "Holds the state", "Its ID", "Brought back from the GPU", "Asked", "Reclaims"];
    let mut seen = [0; 3];
    for long in [4, 8, 20, 60] {
      let of: Vec<ReadingScene> = (0..20u8)
        .map(|i| ReadingScene {
          group: ["speed", "engines", "memory", "kernels"][i as usize / 6],
          name: names[i as usize % 6],
          rank: i * 7 % 20,
          room: if i % 3 == 0 { long } else { 4 },
        })
        .collect();
      for w in [150.0, 196.0, 264.0, 420.0, 484.0, 700.0, 1064.0] {
        for h in [20.0, 60.0, 133.0, 221.5, 375.0, 900.0] {
          for chart in [None, Some(8)] {
            let r = rows(&p, &of, w, h, 15.0, chart);
            assert!(r.high <= h, "{} in {w} by {h}", r.high);
            let at = |i: usize, q: Pos2| Rect::from_min_size(q, vec2(r.wide, stands(&p, &of[i], r.wide, 15.0).high));
            let own: Vec<(usize, Rect)> = r.rows.iter().map(|&(i, q)| (i, at(i, q))).collect();
            let heads: Vec<Rect> = r.heads.iter().map(|h| Rect::from_min_size(h.0, vec2(r.wide, HEAD_ROW))).collect();
            let all: Vec<Rect> = own.iter().map(|o| o.1).chain(heads.iter().copied()).collect();
            for (k, a) in all.iter().enumerate() {
              assert!(a.min.x >= 0.0 && a.max.x <= w + 0.01 && a.min.y >= 0.0 && a.max.y <= h, "{a:?} in {w} by {h}");
              assert!(all[..k].iter().all(|b| !b.shrink(0.1).intersects(*a)), "{a:?} on another in {w} by {h}");
            }
            for (i, q) in &own {
              // the tag over it is its group's, the nearest one over it in its column
              let over = r.heads.iter().filter(|t| t.0.x == q.min.x && t.0.y < q.min.y).max_by(|a, b| a.0.y.total_cmp(&b.0.y)).expect("a tag");
              assert_eq!(over.1, of[*i].group);
            }
            assert!(own.windows(2).all(|o| o[0].0 < o[1].0), "in their order");
            // of one group and as high, none left out is asked after sooner than one that is there
            let shown = |i: usize| own.iter().any(|o| o.0 == i);
            for i in (0..of.len()).filter(|&i| !shown(i)) {
              for j in (0..of.len()).filter(|&j| shown(j) && of[j].group == of[i].group) {
                let high = |k: usize| stands(&p, &of[k], r.wide, 15.0).high;
                assert!(of[j].rank < of[i].rank || high(j) < high(i) || chart.is_some(), "{} is there and not {} in {w} by {h}", of[j].name, of[i].name);
              }
            }
            seen[0] += own.len();
            seen[1] += usize::from(r.heads.iter().any(|t| t.0.x > 0.0));
            seen[2] += usize::from(own.is_empty());
          }
        }
      }
    }
    assert!(seen[0] > 2000 && seen[1] > 40 && seen[2] > 5, "guard: rows, more than one column, none at all: {seen:?}");
  }

  /// Wherever the console stands and however large the window is, the legend is in the window, whole where there is room for it anywhere by the
  /// console, and never over it but in a window with no room beside or over it.
  #[test]
  fn the_legend_is_in_the_window_wherever_the_console_stands() {
    let console = vec2(322.0, 228.0);
    for window in [vec2(640.0, 360.0), vec2(1280.0, 720.0), vec2(1920.0, 1080.0), vec2(2560.0, 1440.0)] {
      for words in [90.0, 300.0, 460.0, 1200.0] {
        for (i, j) in (0..=4).flat_map(|i| (0..=4).map(move |j| (i, j))) {
          let at = pos2(6.0 + (window.x - console.x - 12.0) * i as f32 / 4.0, STRIP + 6.0 + (window.y - STRIP - console.y - 12.0) * j as f32 / 4.0);
          let c = Rect::from_min_size(at, console);
          // (narrower, its words take more lines)
          let r = legend_place(c, window, |w| words * (400.0 / w).max(1.0));
          let of = Rect::from_min_max(pos2(0.0, STRIP), window.to_pos2());
          assert!(of.contains_rect(r) && r.width() >= 270.0 && r.height() > 60.0, "{r:?} by {c:?} in {window:?}");
          if window.x >= 1280.0 {
            assert!(!r.intersects(c), "{r:?} over {c:?} in {window:?}");
          }
          let whole = words + LEGEND_ROUND.y;
          let fits = whole <= c.min.y - STRIP - 12.0 || whole <= window.y - STRIP - 18.0 && (c.min.x.max(window.x - c.max.x) >= 448.0);
          assert!(!fits || r.height() >= whole, "{r:?} cuts {whole} by {c:?} in {window:?}");
        }
      }
    }
  }
}
