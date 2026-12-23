//! The Rules window as its drawing has it (ui/spec.html, The Rules window; ui/tools/mock_rules.py): on a float
//! plate its head; at its left the field and the list of rules; at its right the page of the one chosen, the rule
//! as it was written beside what it amounts to and its circuit; at its foot what the list holds. Smaller, the
//! circuit is left to its words, and at its smallest the list stands alone.

use std::sync::Arc;

use super::*;
use crate::{
  app::{
    rules_window::{Page, Proof, RuleRow, RulesCmd, RulesScene},
    values::group,
  },
  compose::circuit::{self, Laid, Over, Picture, SIZE},
  rules::{self, Form, Kind},
  vis::NetInfo,
};

/// The left column, at the largest step and at the middle one.
const LEFT: [f32; 2] = [320.0, 240.0];
/// A line of the text, a rule's row and a folder's, and the room over a folder's.
const LINE: f32 = 15.0;
const FOLDER: (f32, f32) = (26.0, 4.0);
/// The foot: its button of 28, 11 over it and 12 under.
const FOOT: f32 = 51.0;
/// The gutter beside the circuit where the neighbours and the planes are named.
const NAMES: f32 = 20.0;

fn cap() -> egui::FontId {
  egui::FontId::new(theme::size("--k-t-cap"), theme::semibold())
}
fn body() -> egui::FontId {
  theme::kit_font("--k-t-body")
}
fn hairline() -> Color32 {
  theme::at(Ink::chrome2(), 0.25)
}

/// The colour of a piece of a rule's text (`.c-note`, `.c-sec`…).
fn ink_of(k: Kind) -> Color32 {
  match k {
    Kind::Note => Ink::ink3(),
    Kind::Section => Ink::hot(),
    Kind::Key | Kind::Text => Ink::ink2(),
    Kind::Value => Ink::ink(),
    Kind::Variable => theme::color("--c-cool2"),
    Kind::Transition => Ink::holo2(),
  }
}

/// A box with its upper right corner cut (`.k-input`, `.k-btn`).
fn cut_box(p: &egui::Painter, r: Rect, cut: f32, fill: Color32) {
  let poly = vec![r.min, pos2(r.max.x - cut, r.min.y), pos2(r.max.x, r.min.y + cut), r.max, pos2(r.min.x, r.max.y)];
  p.add(egui::Shape::convex_polygon(poly, fill, Stroke::NONE));
}

/// The box the text and the circuit stand in (`.r-lines`, `.r-net`).
fn well(p: &egui::Painter, r: Rect) {
  p.rect_filled(r, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s2")));
  p.rect_stroke(r, 0.0, Stroke::new(1.0, theme::at(Ink::chrome2(), 0.22)), StrokeKind::Inside);
}

/// A line of words as CSS sets one, its box `line` high from `y`, cut short at `w`: where it ends, and whether it
/// was cut.
fn put(p: &egui::Painter, (x, y): (f32, f32), line: f32, mut job: egui::text::LayoutJob, w: f32) -> (f32, bool) {
  job.wrap = egui::text::TextWrapping { max_width: w.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
  let g = p.layout_job(job);
  let end = x + g.size().x;
  let cut = g.elided;
  p.galley(pos2(x, css_top(&g, y + line / 2.0, line)), g, Color32::WHITE);
  (end, cut)
}

/// [`put`], up to `x`: where it begins.
fn put_right(p: &egui::Painter, (x, y): (f32, f32), line: f32, job: egui::text::LayoutJob) -> f32 {
  let g = p.layout_job(job);
  let x0 = x - g.size().x;
  p.galley(pos2(x0, css_top(&g, y + line / 2.0, line)), g, Color32::WHITE);
  x0
}

/// Words wrapped at `w`, `line` a line, `most` lines of them, and how high they stand.
fn wrap(p: &egui::Painter, line: f32, mut job: egui::text::LayoutJob, w: f32, most: usize) -> (Arc<egui::Galley>, f32) {
  for s in &mut job.sections {
    s.format.line_height = Some(line);
  }
  job.wrap = egui::text::TextWrapping { max_width: w.max(1.0), max_rows: most, break_anywhere: false, overflow_character: Some('\u{2026}') };
  let g = p.layout_job(job);
  let h = g.rows.len() as f32 * line;
  (g, h)
}

/// [`wrap`], drawn: how high they stand.
fn wrapped(p: &egui::Painter, (x, y): (f32, f32), line: f32, job: egui::text::LayoutJob, w: f32, most: usize) -> f32 {
  let (g, h) = wrap(p, line, job, w, most);
  p.galley(pos2(x, y), g, Color32::WHITE);
  h
}

/// A column written from its top down for as long as what comes next fits whole: past its foot nothing is drawn.
struct Column<'a> {
  p: &'a egui::Painter,
  r: Rect,
  y: f32,
  over: bool,
}

impl Column<'_> {
  /// `h` more, if it fits.
  fn has(&mut self, h: f32) -> bool {
    self.over |= self.y + h > self.r.max.y + 0.5;
    !self.over
  }
  /// `gap` down, words in the column's whole width, for a reader of the screen too.
  fn words(&mut self, ui: &Ui, id: &str, gap: f32, t: &str, c: Color32, most: usize) {
    let (g, h) = wrap(self.p, 14.4, theme::job(t, body(), c), self.r.width(), most);
    if self.has(gap + h) {
      let at = pos2(self.r.min.x, self.y + gap);
      self.p.galley(at, g, Color32::WHITE);
      ui.interact(Rect::from_min_size(at, vec2(self.r.width(), h)), Id::unique(id), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, t));
      self.y += gap + h;
    }
  }
}

impl Build<'_> {
  /// The Rules window (`rules.open`) in `rect`, at a step of its detail.
  pub(super) fn rules_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let Some(s) = self.scene.rules.clone() else { return };
    crate::compose::kit::float_plate(ui.painter(), rect, true, true, false);
    let mut hui = ui.new_child(
      egui::UiBuilder::new()
        .max_rect(Rect::from_min_max(pos2(rect.min.x + 22.0, rect.min.y + 14.0), pos2(rect.max.x - 100.0, rect.min.y + 44.0)))
        .layout(ELayout::top_down(Align::Min)),
    );
    self.kit_head(&mut hui, "file-code", "RULES");
    let body = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 56.0), pos2(rect.max.x, rect.max.y - FOOT));
    let left = if step == 0 { rect.width() } else { LEFT[2 - step.min(2)] };
    self.rules_list(ui, Rect::from_min_size(body.min, vec2(left, body.height())), &s);
    if step > 0 {
      ui.painter().vline(rect.min.x + left - 0.5, body.y_range(), Stroke::new(1.0, hairline()));
      let page = Rect::from_min_max(pos2(rect.min.x + left + 22.0, body.min.y), pos2(rect.max.x - 24.0, body.max.y));
      self.rules_page(ui, page, &s, step);
    }
    self.rules_foot(ui, Rect::from_min_max(pos2(rect.min.x, rect.max.y - FOOT), rect.max), &s, step);
  }

  /// The field that finds a rule by its name (`rules.find`), and the list: a row a folder, a row a rule, its
  /// circuit's gates at its right, or the form it is written in.
  fn rules_list(&mut self, ui: &mut Ui, r: Rect, s: &RulesScene) {
    let focused = self.scene.focus == Focus::Panel(PanelId::Rules);
    let field = Rect::from_min_size(pos2(r.min.x + 22.0, r.min.y), vec2(r.width() - 35.0, 32.0));
    let resp = ui.interact(field, Id::unique("rules-field"), Sense::click());
    if resp.clicked() {
      self.out.intents.push(Command::Panel(PanelCmd::Focus(PanelId::Rules)));
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Find a rule by its name"));
    let p = ui.painter().clone();
    cut_box(&p, field, 8.0, theme::at(Ink::chrome(), theme::strength("--k-s3")));
    let mid = field.center().y;
    if let Some(t) = self.icon("list-filter") {
      egui::Image::new(egui::load::SizedTexture::new(t, vec2(16.0, 16.0)))
        .tint(Ink::ink3())
        .paint_at(ui, Rect::from_min_size(pos2(field.min.x + 12.0, mid - 8.0), vec2(16.0, 16.0)));
    }
    let font = theme::kit_font("--k-t-label");
    let x = field.min.x + 36.0;
    let mut end = field.max.x - 12.0;
    if !s.filter.is_empty() {
      // (the × takes the words away; before it, how many rules they leave)
      let b = Rect::from_center_size(pos2(field.max.x - 17.0, mid), vec2(18.0, 18.0));
      let r = ui.interact(b, Id::unique("rules-clear"), Sense::click()).on_hover_text("Take the words away  Esc");
      p.rect_filled(b, 0.0, theme::at(Ink::chrome(), theme::strength(if r.hovered() { "--k-s4" } else { "--k-s2" })));
      if let Some(t) = self.icon_at("x", 12.0) {
        egui::Image::new(egui::load::SizedTexture::new(t, vec2(12.0, 12.0))).tint(Ink::ink2()).paint_at(ui, Rect::from_center_size(b.center(), vec2(12.0, 12.0)));
      }
      self.control(&r, "Take the words away", Command::Rules(RulesCmd::Clear));
      end = put_right(&p, (b.min.x - 8.0, field.min.y), 32.0, theme::job(&format!("{} left", group(s.left as u64)), cap(), Ink::ink3())) - 8.0;
    }
    let hint = s.filter.is_empty();
    // (words longer than the field show their end, where they are typed)
    let g = p.layout_job(theme::job(if hint { "Find a rule by its name" } else { &s.filter }, font.clone(), if hint { Ink::ink3() } else { Ink::ink() }));
    let w = if hint { 0.0 } else { g.size().x };
    let shift = (w - (end - x - 2.0)).max(0.0);
    let clip = p.with_clip_rect(Rect::from_min_max(pos2(x - 1.0, field.min.y), pos2(end, field.max.y)).intersect(ui.clip_rect()));
    let after = if hint && focused { 5.0 } else { 0.0 };
    clip.galley(pos2(x - shift + after, css_top(&g, mid, font.size)), g, Color32::WHITE);
    if focused {
      clip.rect_filled(Rect::from_min_size(pos2(x - shift + w + 1.0, mid - 8.5), vec2(1.0, 17.0)), 0.0, Ink::accent());
    }

    let list = Rect::from_min_max(pos2(r.min.x + 12.0, r.min.y + 42.0), pos2(r.max.x - 1.0, r.max.y - 12.0));
    let say = match (s.ready, s.rows.is_empty()) {
      (false, _) => Some("Reading the library's rules…".to_string()),
      (true, true) if hint => Some("The library's folders hold no rules.".to_string()),
      (true, true) => Some(format!("No rule's name holds \u{201c}{}\u{201d}.", s.filter)),
      _ => None,
    };
    if let Some(t) = say {
      wrapped(&p, (list.min.x + 10.0, list.min.y + 6.0), 14.4, theme::job(&t, body(), Ink::ink3()), list.width() - 30.0, 3);
      return;
    }
    let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(list).layout(ELayout::top_down(Align::Min)));
    tui.set_clip_rect(list.intersect(ui.clip_rect()));
    tui.spacing_mut().item_spacing = Vec2::ZERO;
    // the rule chosen kept in view as it moves, and as the list is read or narrowed, a third of the list over it
    // where it was far away
    let at = s.rows.iter().position(|r| matches!(r, RuleRow::Rule { chosen: true, .. }));
    let height = |r: &RuleRow| if matches!(r, RuleRow::Folder { .. }) { FOLDER.0 + FOLDER.1 } else { TREE_ROW };
    let seen = Id::unique("rules-in-view");
    let now = (at, s.rows.len());
    let moved = self.ctx.data(|d| d.get_temp::<(Option<usize>, usize)>(seen)) != Some(now);
    self.ctx.data_mut(|d| d.insert_temp(seen, now));
    let goal = at.filter(|_| moved).map(|i| {
      let top: f32 = s.rows[..i].iter().map(height).sum();
      Rect::from_min_size(pos2(0.0, top), vec2(1.0, TREE_ROW))
    });
    let out = egui::ScrollArea::vertical()
      .id_salt("rules-tree")
      .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
      .auto_shrink([false, false])
      .show_viewport(&mut tui, |ui, view| {
        let origin = ui.max_rect().min;
        let whole: f32 = s.rows.iter().map(height).sum();
        ui.set_height(whole);
        if let Some(g) = goal {
          let g = g.translate(origin.to_vec2());
          let far = g.min.y - origin.y < view.min.y - TREE_ROW || g.max.y - origin.y > view.max.y + TREE_ROW;
          let above = if far { list.height() / 3.0 } else { 2.0 * TREE_ROW };
          ui.scroll_to_rect(Rect::from_min_max(pos2(g.min.x, g.min.y - above), pos2(g.max.x, g.max.y + 2.0 * TREE_ROW)), None);
        }
        let mut y = origin.y;
        for (i, r) in s.rows.iter().enumerate() {
          let h = height(r);
          let row = Rect::from_min_size(
            pos2(list.min.x, y + h - if h > TREE_ROW { FOLDER.0 } else { TREE_ROW }),
            vec2(list.width() - 10.0, if h > TREE_ROW { FOLDER.0 } else { TREE_ROW }),
          );
          y += h;
          // (only the rows in view are laid out: every rule of the library is in the list)
          if row.max.y - origin.y >= view.min.y - TREE_ROW && row.min.y - origin.y <= view.max.y + TREE_ROW {
            self.rules_row(ui, row, i, r);
          }
        }
      });
    let (view, whole) = (out.inner_rect.height(), out.content_size.y);
    if whole > view + 0.5 {
      let top = list.min.y + out.state.clamped_offset().y / whole * view;
      p.rect_filled(Rect::from_min_size(pos2(list.max.x - 5.0, top), vec2(3.0, view * view / whole)), 0.0, theme::at(Ink::chrome2(), 0.55));
    }
  }

  /// A row of the list: a folder's (`.r-grp`) with its chevron and how many rules of it are left; or a rule's, the
  /// one that runs with a warm mark before it.
  fn rules_row(&mut self, ui: &Ui, row: Rect, i: usize, r: &RuleRow) {
    let resp = ui.interact(row, Id::unique(("rules-row", i)), Sense::click());
    let p = ui.painter();
    let x = row.min.x + 8.0;
    let right = row.max.x - 10.0;
    let icon = |b: &mut Self, name: &str, at: Pos2, side: f32, tint: Color32| {
      if let Some(t) = b.icon_at(name, side) {
        egui::Image::new(egui::load::SizedTexture::new(t, vec2(side, side))).tint(tint).paint_at(ui, Rect::from_min_size(pos2(at.x, at.y - side / 2.0), vec2(side, side)));
      }
    };
    let mid = row.center().y;
    match r {
      RuleRow::Folder { title, count, open } => {
        if resp.hovered() {
          p.rect_filled(row, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s1")));
        }
        icon(self, if *open { "chevron-down" } else { "chevron-right" }, pos2(x, mid), 12.0, Ink::ink3());
        let n = put_right(p, (right, row.min.y), row.height(), theme::job(&count.to_string(), cap(), Ink::ink3()));
        put(p, (x + 18.0, row.min.y), row.height(), theme::tag_job(title), n - 6.0 - x - 18.0);
        let what = format!("{title}: {count} {}, {}", if *count == 1 { "rule" } else { "rules" }, if *open { "open" } else { "shut" });
        self.control(&resp, &what, Command::Rules(RulesCmd::Row(i)));
      }
      RuleRow::Rule { name, form, chosen, running, .. } => {
        if *chosen {
          p.rect_filled(row, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s4")));
          p.rect_filled(Rect::from_min_size(row.min, vec2(3.0, row.height())), 0.0, Ink::hot());
        } else if resp.hovered() {
          p.rect_filled(row, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s1")));
        }
        if *running {
          p.rect_filled(Rect::from_center_size(pos2(x + 6.0, mid.round()), vec2(4.0, 4.0)), 0.0, Ink::hot());
        }
        let gates = matches!(form, Some(Form::Gates(_)));
        icon(self, if gates { "circuit-board" } else { "square-function" }, pos2(x + 18.0, mid), 16.0, Ink::holo2());
        let words = form.map_or("…".to_string(), Form::words);
        let n = put_right(p, (right, row.min.y), row.height(), theme::job(&words, cap(), Ink::ink3()));
        let (_, cut) = put(p, (x + 40.0, row.min.y), row.height(), one_line(name, body(), Ink::ink(), 1.0), n - 6.0 - x - 40.0);
        let resp = match (cut, running) {
          (true, true) => resp.on_hover_text(format!("{name}, the rule that runs")),
          (true, false) => resp.on_hover_text(name),
          (false, true) => resp.on_hover_text("The rule that runs"),
          _ => resp,
        };
        self.control(&resp, name, Command::Rules(RulesCmd::Row(i)));
      }
    }
  }

  /// The page of the rule chosen: its name with what it is, the words its file opens with, and then its text beside
  /// what it amounts to and its circuit.
  fn rules_page(&mut self, ui: &mut Ui, r: Rect, s: &RulesScene, step: usize) {
    let page = &s.page;
    let p = ui.painter().clone();
    let mut y = r.min.y + 2.0;
    // where it is from
    let mut x = r.min.x;
    if !page.place.is_empty() {
      x = put(&p, (x, y), 12.0, theme::job(&page.place, body(), Ink::ink3()), r.width() / 2.0).0;
      self.icon_crisp(ui, "chevron-right", pos2(x + 5.0, y + 1.0), 10.0, Ink::chrome2());
      x += 20.0;
    }
    put(&p, (x, y), 12.0, one_line(&page.name, body(), Ink::ink(), 1.0), r.max.x - x);
    y += 12.0 + 7.0;
    // its name, what it is, and a soup under it
    let ready = page.read.is_some();
    let words = "A soup under it";
    let g = p.layout_job(theme::job(words, cap(), Ink::ink2()));
    let b = Rect::from_min_size(pos2(r.max.x - g.size().x - 20.0, y + 0.5), vec2(g.size().x + 20.0, theme::size("--k-field")));
    let resp = ui.interact(b, Id::unique("rules-soup"), if ready { Sense::click() } else { Sense::hover() });
    if resp.hovered() && ready {
      cut_box(&p, b, 6.0, theme::at(Ink::chrome(), theme::strength("--k-s3")));
    }
    let tint = if ready { Color32::WHITE } else { Color32::WHITE.gamma_multiply(0.4) };
    p.with_clip_rect(ui.clip_rect())
      .add(egui::epaint::TextShape::new(pos2(b.min.x + 10.0, css_top(&g, b.center().y, cap().size)), g, Color32::WHITE).with_opacity_factor(tint.a() as f32 / 255.0));
    let resp = resp.on_hover_text("A random soup of 512 × 512 cells under this rule, in place of the pattern on screen  Ctrl+Enter");
    if ready {
      self.control(&resp, words, Command::Rules(RulesCmd::Soup));
    }
    let gates = page.circuit().map(|c| c.0.gates.len() as u64);
    self.icon_crisp(ui, if gates.is_some() { "circuit-board" } else { "square-function" }, pos2(r.min.x, y + 1.0), 22.0, Ink::holo2());
    // (the badges after the name: it is cut short before they are)
    let states = page.read.as_ref().map(|x| x.rule.states()).or(page.written.as_ref().and_then(|w| w.states));
    let nbhd = page.read.as_ref().map(|x| x.rule.neighbourhood()).or(page.written.as_ref().and_then(|w| w.nbhd));
    let mut badges: Vec<(String, bool)> = Vec::new();
    badges.extend(states.map(|n| (format!("{n} states"), false)));
    badges.extend(nbhd.map(|n| (rules::neighbourhood(n).to_string(), false)));
    badges.extend(gates.map(|n| (format!("{} gates", group(n)), true)));
    badges.extend(page.written.as_ref().filter(|w| gates.is_none() || w.notation).map(|w| (w.form().words(), false)));
    let spaced = |t: &str, c: Color32| {
      let mut j = theme::job(t, cap(), c);
      j.sections.iter_mut().for_each(|s| s.format.extra_letter_spacing = 0.3);
      j
    };
    let laid: Vec<_> = badges.iter().map(|(t, cool)| (p.layout_job(spaced(t, if *cool { theme::color("--c-cool2") } else { Ink::ink2() })), *cool)).collect();
    let taken: f32 = laid.iter().map(|(g, _)| g.size().x + 12.0 + 10.0).sum();
    let title = egui::FontId::new(24.0, egui::FontFamily::Proportional);
    let x0 = r.min.x + 32.0;
    let (end, cut) = put(&p, (x0, y), 24.0, one_line(&page.name, title, Ink::glow(), 1.0), (b.min.x - 10.0 - taken - 16.0 - x0).max(60.0));
    let name = ui.interact(Rect::from_min_max(pos2(r.min.x, y), pos2(end, y + 24.0)), Id::unique("rules-name"), Sense::hover());
    let name = if cut { name.on_hover_text(&page.name) } else { name };
    let all = std::iter::once(page.name.clone()).chain(badges.iter().map(|b| b.0.clone())).collect::<Vec<_>>().join(", ");
    name.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &all));
    let mut x = end + 16.0;
    for (g, cool) in laid {
      let w = g.size().x + 12.0;
      let r = Rect::from_min_size(pos2(x, y + 4.0), vec2(w, 16.0));
      if r.max.x > b.min.x - 10.0 {
        break;
      }
      p.rect_filled(r, 0.0, if cool { theme::at(Ink::cool(), 0.18) } else { theme::at(Ink::chrome(), theme::strength("--k-s3")) });
      p.galley(pos2(x + 6.0, css_top(&g, r.center().y, cap().size)), g, Color32::WHITE);
      x += w + 10.0;
    }
    y += 24.0;
    if let Some(w) = page.written.as_ref().filter(|w| !w.about.is_empty()) {
      y += 7.0;
      y += wrapped(&p, (r.min.x, y), 14.4, theme::job(&w.about, body(), Ink::ink2()), r.width().min(860.0), if step == 2 { 3 } else { 1 });
    }
    y += 12.0;

    let cols = Rect::from_min_max(pos2(r.min.x, y), pos2(r.max.x, r.max.y - 12.0));
    // the text's column 410 of the drawing's 914, no more than its lines need however wide the window
    let w = (cols.width() * 410.0 / 914.0).clamp(200.0, 620.0).floor();
    let room = self.rules_text(ui, Rect::from_min_size(cols.min, vec2(w, cols.height())), s);
    let rest = Rect::from_min_max(pos2(cols.min.x + w + 22.0, cols.min.y), cols.max);
    let y = self.rules_amounts(ui, rest, page);
    let net = self.rules_circuit(ui, Rect::from_min_max(pos2(rest.min.x, y + 16.0), rest.max), page);
    if s.room != (room, net) {
      self.out.intents.push(Command::Rules(RulesCmd::Room(room, net)));
    }
  }

  /// The rule as it was written (`rules.code`), its lines numbered, from the first one shown: how many there is room
  /// for.
  fn rules_text(&mut self, ui: &Ui, r: Rect, s: &RulesScene) -> usize {
    let p = ui.painter();
    put(p, (r.min.x, r.min.y), 18.0, theme::job("As written", theme::kit_font("--k-t-label"), Ink::ink()), r.width());
    let b = Rect::from_min_max(pos2(r.min.x, r.min.y + 24.0), r.max);
    well(p, b);
    let inner = Rect::from_min_max(pos2(b.min.x, b.min.y + 6.0), pos2(b.max.x - 10.0, b.max.y - 6.0));
    let room = (inner.height() / LINE).floor().max(0.0) as usize;
    let Some(w) = &s.page.written else {
      let t = s.page.failed.as_deref().unwrap_or("Reading it…");
      wrapped(p, (b.min.x + 12.0, b.min.y + 8.0), 14.4, theme::job(t, body(), if s.page.failed.is_some() { Ink::warn() } else { Ink::ink3() }), b.width() - 24.0, 8);
      return room;
    };
    let n = w.lines.len();
    put_right(p, (r.max.x, r.min.y + 3.0), 15.0, theme::job(&format!("{} {}", group(n as u64), if n == 1 { "line" } else { "lines" }), cap(), Ink::ink3()));
    let mono = egui::FontId::new(11.5, egui::FontFamily::Monospace);
    let numbers = egui::FontId::new(10.5, theme::numbers());
    let from = s.line.min(n.saturating_sub(1));
    let area = ui.interact(b, Id::unique("rules-text"), Sense::hover());
    let said = format!("As written, lines {} to {} of {n}", from + 1, (from + room).min(n));
    area.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    for (k, line) in w.lines.iter().enumerate().skip(from).take(room) {
      let y = inner.min.y + (k - from) as f32 * LINE;
      put_right(p, (inner.min.x + 38.0, y), LINE, one_line(&(k + 1).to_string(), numbers.clone(), Ink::ink3(), 38.0));
      let mut job = egui::text::LayoutJob::default();
      for (kind, t) in &line.pieces {
        job.append(t, 0.0, egui::TextFormat { font_id: mono.clone(), color: ink_of(*kind), ..Default::default() });
      }
      let x = inner.min.x + 48.0;
      let (_, cut) = put(p, (x, y), LINE, job, inner.max.x - x);
      if cut {
        let l = Rect::from_min_max(pos2(x, y), pos2(inner.max.x, y + LINE));
        ui.interact(l, Id::unique(("rules-line", k - from)), Sense::hover()).on_hover_ui(|ui| {
          ui.set_max_width(720.0);
          ui.label(egui::RichText::new(line.text()).font(mono.clone()).color(Ink::ink()));
        });
      }
    }
    if n > room && room > 0 {
      // the wheel turns it a line at a time, and its bar is dragged
      let track = Rect::from_min_max(pos2(b.max.x - 12.0, b.min.y), b.max);
      let thumb = (b.height() * room as f32 / n as f32).max(12.0);
      let most = (n - room) as f32;
      let at = |line: f32| b.min.y + (b.height() - thumb) * (line / most).clamp(0.0, 1.0);
      let bar = ui.interact(track, Id::unique("rules-bar"), Sense::click_and_drag());
      bar.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ScrollBar, true, "Turn the rule's text"));
      let on = bar.hovered() || bar.dragged();
      let w = if on { 5.0 } else { 3.0 };
      p.rect_filled(Rect::from_min_size(pos2(b.max.x - 3.0 - w, at(from as f32)), vec2(w, thumb)), 0.0, theme::at(Ink::chrome2(), if on { 0.85 } else { 0.55 }));
      if let Some(q) = bar.interact_pointer_pos().filter(|_| bar.dragged() || bar.clicked()) {
        let to = ((q.y - thumb / 2.0 - b.min.y) / (b.height() - thumb).max(1.0)).clamp(0.0, 1.0) * most;
        self.out.intents.push(Command::Rules(RulesCmd::Line(to.round() as usize)));
      }
      let over = ui.input(|i| i.pointer.latest_pos()).is_some_and(|q| b.contains(q))
        && ui.ctx().layer_id_at(ui.input(|i| i.pointer.latest_pos()).unwrap_or_default()) == Some(ui.layer_id());
      if over {
        let kept = Id::unique("rules-wheel");
        let d = ui.input(|i| i.smooth_scroll_delta.y) + ui.ctx().data(|d| d.get_temp::<f32>(kept)).unwrap_or(0.0);
        let lines = (d / LINE).trunc();
        ui.ctx().data_mut(|m| m.insert_temp(kept, d - lines * LINE));
        if lines != 0.0 {
          let to = (from as f32 - lines).clamp(0.0, most);
          self.out.intents.push(Command::Rules(RulesCmd::Line(to as usize)));
        }
      }
    }
    room
  }

  /// What the rule amounts to (`rules.stats`), how its circuit was held to it, and how each platform computes it, as
  /// much of that as fits: where it ends.
  fn rules_amounts(&mut self, ui: &Ui, r: Rect, page: &Page) -> f32 {
    let p = ui.painter();
    put(p, (r.min.x, r.min.y), 18.0, theme::job("What it amounts to", theme::kit_font("--k-t-label"), Ink::ink()), r.width());
    let mut c = Column { p, r, y: r.min.y + 24.0, over: false };
    let read = page.read.as_deref();
    // (the names' column 150, in a narrow page no wider than the longest of them)
    let names = 150.0f32.min(r.width() - 150.0).max(114.0);
    let (x1, w1) = (r.min.x + names + 12.0, r.width() - names - 12.0);
    let row = |c: &mut Column, id: Id, name: &str, value: egui::text::LayoutJob, why: Option<&str>, said: String| {
      let (g, h) = wrap(p, 15.0, value, w1, 2);
      let small = why.map(|t| wrap(p, 13.0, theme::job(t, theme::kit_font("--k-t-cap"), Ink::ink3()), w1, 4));
      let all = h + small.as_ref().map_or(0.0, |s| 2.0 + s.1);
      if !c.has(all) {
        return;
      }
      put(p, (r.min.x, c.y), 15.0, theme::job(name, body(), Ink::ink2()), names);
      p.galley(pos2(x1, c.y), g, Color32::WHITE);
      if let Some((g, _)) = small {
        p.galley(pos2(x1, c.y + h + 2.0), g, Color32::WHITE);
      }
      ui.interact(Rect::from_min_size(pos2(r.min.x, c.y), vec2(r.width(), all)), id, Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
      c.y += all + 5.0;
    };
    let wait = |t: &str| theme::job(t, body(), Ink::ink3());
    if let Some(w) = &page.written {
      let numbers = egui::FontId::new(theme::size("--k-t-body"), theme::numbers());
      for (name, value) in rules::amounts(w, read) {
        let job = match &value {
          Some(v) => egui::text::LayoutJob::single_section(v.clone(), egui::TextFormat { font_id: numbers.clone(), color: Ink::ink(), ..Default::default() }),
          None => wait(if page.failed.is_some() { "not known" } else { "…" }),
        };
        let said = format!("{name}: {}", value.as_deref().unwrap_or("not read yet"));
        row(&mut c, Id::unique(("rules-amount", name)), name, job, None, said);
      }
      c.y -= 5.0;
    }
    if let (Some(why), Some(_)) = (&page.failed, &page.written) {
      c.words(ui, "rules-failed", 8.0, &format!("Not read as a rule: {why}"), Ink::warn(), 6);
      return c.y;
    }
    let every = |n: u64| if n == 1 { "the one neighbourhood there is".to_string() } else { format!("all {} neighbourhoods", group(n)) };
    let proof = match (page.circuit(), page.proof) {
      (None, _) => None,
      (_, None | Some(Proof::Running)) => Some(("Holding its circuit to its LUT on every neighbourhood…".to_string(), Ink::ink3())),
      (_, Some(Proof::NoLut)) => Some(("There is no LUT to hold its circuit to here: it was proven equal to the rule as it was made.".to_string(), Ink::ink3())),
      (_, Some(Proof::Done(of, 0))) => Some((format!("Held to its LUT here: circuit and rule agree on {}.", every(of)), Ink::ink3())),
      (_, Some(Proof::Done(of, off))) => Some((format!("Its circuit differs from its LUT on {} of {} neighbourhoods.", group(off), group(of)), Ink::warn())),
    };
    if let Some((t, ink)) = proof {
      c.words(ui, "rules-proof", 8.0, &t, ink, 3);
    }
    // (its head with one row under it at the least)
    if !c.has(12.0 + 10.0 + 24.0 + 30.0) {
      return c.y;
    }
    c.y += 12.0;
    p.hline(r.x_range(), c.y + 0.5, Stroke::new(1.0, hairline()));
    c.y += 10.0;
    put(p, (r.min.x, c.y), 18.0, theme::job("How it is computed", theme::kit_font("--k-t-label"), Ink::ink()), r.width());
    c.y += 24.0;
    for (i, name) in ["on the CPU", "on the GPU"].into_iter().enumerate() {
      let form = read.map(|x| &x.forms[i]);
      let said = format!("{name}: {}", form.map_or("not read yet".into(), |f| f.1.map_or(f.0.clone(), |w| format!("{}, {w}", f.0))));
      row(&mut c, Id::unique(("rules-form", i)), name, form.map_or(wait("…"), |f| theme::job(&f.0, body(), Ink::ink())), form.and_then(|f| f.1), said);
    }
    c.y - 5.0
  }

  /// The circuit in full (`rules.circuit`) in what is left of the page, as large as it goes: its inputs at the left,
  /// a group a neighbour, its planes at the right, and under it what it is; its words alone where there is no room for
  /// it, and nothing where there is none for those. The gate under the pointer is named, its wires lit. How many pixels
  /// it is drawn on.
  fn rules_circuit(&mut self, ui: &Ui, r: Rect, page: &Page) -> (u32, u32) {
    let p = ui.painter();
    if page.read.is_none() || r.height() < 24.0 + 48.0 {
      return (0, 0);
    }
    put(p, (r.min.x, r.min.y), 18.0, theme::job("Its circuit", theme::kit_font("--k-t-label"), Ink::ink()), r.width());
    let top = r.min.y + 24.0;
    let Some((net, by)) = page.circuit() else {
      let b = Rect::from_min_size(pos2(r.min.x, top), vec2(r.width(), 48.0f32.min(r.max.y - top)));
      p.rect_filled(b, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s1")));
      p.rect_filled(Rect::from_min_size(b.min, vec2(4.0, b.height())), 0.0, Ink::chrome2());
      self.icon_crisp(ui, "circuit-board", pos2(b.min.x + 14.0, b.min.y + 8.0), 16.0, Ink::holo2());
      let t = format!("No circuit. ghl embeds none for {}: it is computed by its LUT or its rule tree, as the rows above say.", page.name);
      wrapped(p, (b.min.x + 40.0, b.min.y + 8.0), 15.6, theme::job(&t, body(), Ink::ink2()), b.width() - 52.0, 2);
      ui.interact(b, Id::unique("rules-none"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &t));
      return (0, 0);
    };
    // its words, laid out first: the picture has what they leave
    let groups = circuit::neighbours(net);
    let of = if page.read.as_ref().is_some_and(|r| r.rule.alternates()) { "The even generations': " } else { "" };
    let words = format!(
      "{of}{} gates in {} columns; at the left the inputs, {} of them, a group a cell of the neighbourhood ({}); at the right the {} of the next state",
      group(net.gates.len() as u64),
      net.depth(),
      net.n_in,
      groups.join(", "),
      if net.out.len() == 1 { "one plane".to_string() } else { format!("{} planes", net.out.len()) }
    );
    let keys = 6.0 + 12.0;
    let lines = {
      let mut j = theme::job(&words, cap(), Ink::ink2());
      j.wrap.max_width = r.width();
      p.layout_job(j).rows.len() as f32
    };
    let under = 6.0 + 12.0 * lines + keys;
    if top + under - 6.0 > r.max.y + 0.5 {
      return (0, 0);
    }
    let caption = |y: f32| {
      let h = wrapped(p, (r.min.x, y), 12.0, theme::job(&words, cap(), Ink::ink2()), r.width(), 4);
      let mut x = r.min.x;
      let y = y + h + 6.0;
      for ((name, op), n) in rules::KINDS.into_iter().zip(by) {
        let mut shape = crate::compose::vis::net::gate_shape(op, x + 6.0, y + 6.0, 1.0);
        egui::epaint::shape_transform::adjust_colors(&mut shape, |c| *c = Ink::hot());
        p.add(shape);
        x = put(p, (x + 16.0, y), 12.0, theme::job(&format!("{} {}", name.to_lowercase(), group(*n as u64)), cap(), Ink::ink2()), 120.0).0 + 12.0;
      }
    };
    let h = (r.max.y - top - under).min((r.width() - 2.0 * NAMES) * SIZE.1 as f32 / SIZE.0 as f32).floor();
    let said = format!("The circuit: {words}");
    let tell = |y: f32| {
      ui.interact(Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), under)), Id::unique("rules-circuit-words"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    };
    if h < 90.0 {
      caption(top);
      tell(top);
      return (0, 0);
    }
    let b = Rect::from_min_size(pos2(r.min.x, top), vec2(r.width(), h));
    well(p, b);
    let ppp = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let at = Rect::from_min_max(pos2(snap(b.min.x + NAMES), snap(b.min.y + 1.0)), pos2(snap(b.max.x - NAMES), snap(b.max.y - 1.0)));
    match (&page.laid, &page.picture) {
      (Some(laid), Some(pic)) => self.circuit_drawn(ui, at, net, laid, pic),
      _ => {
        let t = format!("Laying out {} gates…", group(net.gates.len() as u64));
        let g = p.layout_job(theme::job(&t, body(), Ink::ink3()));
        p.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
      }
    }
    caption(b.max.y + 6.0);
    tell(b.max.y);
    ((at.width() * ppp).round() as u32, (at.height() * ppp).round() as u32)
  }

  /// The circuit's picture in `r`, its neighbours and its planes named beside it; and what the pointer is over, named
  /// and lit: a gate with its own wires in the warm colour and those of what it is made of in the cool one.
  fn circuit_drawn(&mut self, ui: &Ui, r: Rect, net: &NetInfo, laid: &Laid, pic: &Arc<Picture>) {
    let p = ui.painter();
    let kept = Id::unique("rules-circuit-picture");
    let have: Option<(u64, egui::TextureHandle)> = self.ctx.data(|d| d.get_temp(kept));
    let t = match have {
      Some((id, t)) if id == pic.id => t,
      _ => {
        let image = egui::ColorImage::from_rgba_unmultiplied([pic.size.0, pic.size.1], &pic.rgba);
        let t = self.ctx.load_texture("a rule's circuit", image, egui::TextureOptions::LINEAR);
        self.ctx.data_mut(|d| d.insert_temp(kept, (pic.id, t.clone())));
        t
      }
    };
    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let (s, (ox, oy)) = circuit::fit((r.width(), r.height()));
    let at = |(x, y): (f32, f32)| pos2(r.min.x + ox + x * s, r.min.y + oy + y * s);
    // the neighbours' letters each in the middle of its inputs' rows; the planes' numbers each at its row, where
    // there is room for all of them
    let font = cap();
    let ys = |g: &str| {
      let v: Vec<f32> = (0..net.n_in).filter(|&i| circuit::neighbour(&net.names[i]) == g).map(|i| laid.pos[i].1).collect();
      v.iter().sum::<f32>() / v.len().max(1) as f32
    };
    let left: Vec<(String, f32)> = circuit::neighbours(net).into_iter().map(|g| (g.to_string(), at((0.0, ys(g))).y)).collect();
    let right: Vec<(String, f32)> = laid.out_y.iter().enumerate().map(|(k, &y)| (k.to_string(), at((0.0, y)).y)).collect();
    let apart = |v: &[(String, f32)]| {
      let mut y: Vec<f32> = v.iter().map(|x| x.1).collect();
      y.sort_by(f32::total_cmp);
      y.windows(2).all(|w| w[1] - w[0] >= 9.0)
    };
    let (x0, x1) = (at((14.0, 0.0)).x - 4.0, at((SIZE.0 as f32 - 14.0, 0.0)).x + 4.0);
    if apart(&left) {
      for (t, y) in &left {
        put_right(p, (x0, y - 6.0), 12.0, theme::job(t, font.clone(), Ink::ink3()));
      }
    }
    if apart(&right) {
      for (t, y) in &right {
        put(p, (x1, y - 6.0), 12.0, theme::job(t, font.clone(), Ink::ink3()), 20.0);
      }
    }
    // (over the names too: an input and a plane are read by their rows)
    let all = Rect::from_min_max(pos2(r.min.x - NAMES, r.min.y), pos2(r.max.x + NAMES, r.max.y));
    let resp = ui.interact(all, Id::unique("rules-circuit"), Sense::hover());
    let Some(q) = resp.hover_pos() else { return };
    let to = ((q.x - r.min.x - ox) / s, (q.y - r.min.y - oy) / s);
    let Some(o) = circuit::over(net, laid, to, 6.0 / s) else { return };
    let (own, of) = o.signals(net);
    for (sig, c) in own.iter().map(|&x| (x, Ink::hot())).chain(of.iter().map(|&x| (x, Ink::cool()))) {
      for &(_, a, b) in laid.wires.iter().filter(|w| w.0 == sig) {
        let (a, b) = (at(a), at(b));
        let m = (b.x - a.x) / 2.0;
        p.add(egui::epaint::CubicBezierShape::from_points_stroke([a, pos2(a.x + m, a.y), pos2(b.x - m, b.y), b], false, Color32::TRANSPARENT, Stroke::new(1.0, c)));
      }
    }
    if let Over::Gate(g) = o {
      p.circle_stroke(at(laid.pos[g]), laid.gate_at(s) + 2.5, Stroke::new(1.0, Ink::hot()));
    }
    resp.on_hover_text_at_pointer(o.words(net));
  }

  /// The foot: what the list holds, as far as it is read; that the window reads; and Close. At the smallest step, where
  /// the page is not drawn, what the rule chosen is.
  fn rules_foot(&mut self, ui: &Ui, r: Rect, s: &RulesScene, step: usize) {
    let p = ui.painter();
    p.hline(r.min.x..=r.max.x, r.min.y + 0.5, Stroke::new(1.0, hairline()));
    let b = Rect::from_min_size(pos2(r.max.x - 18.0 - 96.0, r.min.y + 11.0), vec2(96.0, 28.0));
    let resp = ui.interact(b, Id::unique("rules-close"), Sense::click()).on_hover_text("Close the window  Esc");
    cut_box(p, b, 7.0, theme::at(Ink::chrome(), theme::strength(if resp.hovered() { "--k-s5" } else { "--k-s4" })));
    let g = p.layout_job(theme::job("Close", egui::FontId::new(theme::size("--k-t-body"), theme::semibold()), Ink::ink()));
    p.galley(pos2(b.center().x - g.size().x / 2.0, css_top(&g, b.center().y, 12.0)), g, Color32::WHITE);
    self.control(&resp, "Close the Rules window", Command::Panel(PanelCmd::Button(PanelId::Rules, "close")));
    let (n, places) = s.total;
    let (read, circuits) = s.read;
    let w = b.min.x - 10.0 - r.min.x - 22.0;
    if step == 0 {
      let page = &s.page;
      let states = page.read.as_ref().map(|x| x.rule.states()).or(page.written.as_ref().and_then(|w| w.states));
      let mut v: Vec<String> = states.map(|n| format!("{n} states")).into_iter().collect();
      v.extend(page.circuit().map(|c| format!("{} gates", group(c.0.gates.len() as u64))).or(page.written.as_ref().map(|w| w.form().words())));
      let facts = v.join(" · ");
      put(p, (r.min.x + 22.0, b.min.y), 14.4, one_line(&page.name, body(), Ink::ink(), 1.0), w);
      put(p, (r.min.x + 22.0, b.min.y + 14.4), 14.4, theme::job(&facts, body(), Ink::ink3()), w);
      let said = format!("{}: {facts}", page.name);
      ui.interact(Rect::from_min_size(pos2(r.min.x + 22.0, b.min.y), vec2(w, 28.8)), Id::unique("rules-foot"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
      return;
    }
    let words = if !s.ready {
      "Reading the library's rules…".to_string()
    } else {
      let held = if read < n { format!("{circuits} of the {read} read so far with a circuit") } else { format!("{circuits} of them with a circuit") };
      format!(
        "{n} {} in {places} {}; {held}. The window reads: choosing a rule changes nothing on screen.",
        if n == 1 { "rule" } else { "rules" },
        if places == 1 { "place" } else { "places" }
      )
    };
    let (end, _) = put(p, (r.min.x + 22.0, b.min.y), 28.0, theme::job(&words, body(), Ink::ink3()), w);
    ui.interact(Rect::from_min_max(pos2(r.min.x + 22.0, b.min.y), pos2(end, b.max.y)), Id::unique("rules-foot"), Sense::hover())
      .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
  }
}
