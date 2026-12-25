//! The Rules window as its drawing has it (ui/spec.html, The Rules window; ui/tools/mock_rules.py): on a float
//! plate its head; at its left the field and the tree of rules; at its right the page of the one chosen, the rule
//! as it was written beside what it amounts to and its circuit; at its foot what the list holds. Smaller, the
//! circuit is left to its words, and at its smallest the list stands alone.

use std::sync::Arc;

use controls::{
  empty, fact, fact_wide, facts_head, line::wrap, map_of, place, well, wires, Badge, Button, Code, CodeLine, End, Field, Hangs, MapRow, Node, Note, Now, Pen, Scroll, Tint, TREE_ROW,
};

use super::*;
use crate::{
  app::{
    rules_window::{Page, Proof, RuleRow, RulesCmd, RulesScene},
    values::group,
  },
  compose::circuit::{self, Laid, Over, Picture, SIZE},
  rules::{self, Form, Kind, Written},
  vis::NetInfo,
};

/// The left column, at the largest step and at the middle one.
const LEFT: [f32; 2] = [320.0, 240.0];
/// The foot: its button of 28, 11 over it and 12 under.
const FOOT: f32 = 51.0;
/// The gutter beside the circuit where the neighbours and the planes are named.
const NAMES: f32 = 20.0;
/// The head of a part of the page, and what lies under it.
const TAG: f32 = 12.0;
const UNDER: f32 = 9.0;
/// A reading's row, and the next one under it.
const ROW: f32 = 15.0;
const APART: f32 = 5.0;

fn cap() -> egui::FontId {
  theme::kit_cap()
}
fn body() -> egui::FontId {
  theme::kit_font("--k-t-body")
}

/// The colour of a piece of a rule's text (`.k-code .is-note`, `.is-head`…).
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

/// `text` in one face: a name keeps its digits in its own.
fn plain(text: &str, font: egui::FontId, color: Color32) -> egui::text::LayoutJob {
  egui::text::LayoutJob::simple_singleline(text.to_string(), font, color)
}

/// The rule's text as a map `high` points high, made once for as long as it is the one shown.
fn plan(ctx: &egui::Context, w: &Arc<Written>, high: f32) -> Arc<Vec<MapRow>> {
  let kept = Id::unique("rules: the text's map");
  let key = (Arc::as_ptr(w) as usize, high as u32);
  if let Some((k, m)) = ctx.data(|d| d.get_temp::<((usize, u32), Arc<Vec<MapRow>>)>(kept)) {
    if k == key {
      return m;
    }
  }
  let of = w.lines.iter().map(|l| {
    let letters = l.pieces.iter().map(|p| p.1.chars().count()).sum();
    // (a line is what its first piece that says something is)
    (letters, l.pieces.iter().find(|p| !p.1.trim().is_empty()).map(|p| ink_of(p.0)))
  });
  let m = Arc::new(map_of(of, high));
  ctx.data_mut(|d| d.insert_temp(kept, (key, m.clone())));
  m
}

/// A column written from its top down for as long as what comes next fits whole: past its foot nothing is drawn.
struct Column<'a> {
  ui: &'a Ui,
  pen: Pen,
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
  fn words(&mut self, gap: f32, t: &str, c: Color32, most: usize) {
    let (g, h) = wrap(&self.pen.p, 14.4, theme::job(t, body(), c), self.r.width(), most);
    if self.has(gap + h) {
      let at = pos2(self.r.min.x, self.y + gap);
      self.pen.p.galley(at, g, Color32::WHITE);
      controls::said(self.ui, Rect::from_min_size(at, vec2(self.r.width(), h)), t);
      self.y += gap + h;
    }
  }
  /// A part's head.
  fn head(&mut self, name: &str) {
    facts_head(self.ui, Rect::from_min_size(pos2(self.r.min.x, self.y), vec2(self.r.width(), TAG)), name, None);
    self.y += TAG + UNDER;
  }
  /// A reading, and under it why it is so: its value under its name where the two are wider than the column.
  fn reading(&mut self, name: &str, value: &str, why: Option<&str>) {
    let (p, w) = (&self.pen.p, self.r.width());
    let wide = controls::line::width(p, &theme::job(value, body(), Color32::WHITE));
    let under = fact_wide(p, name, wide) > w;
    let below = under.then(|| wrap(p, ROW, theme::job(value, body(), Ink::ink()), w - 12.0, 2));
    let small = why.map(|t| {
      let mut j = theme::job(t, theme::kit_font("--k-t-cap"), Ink::ink3());
      j.halign = Align::Max;
      wrap(p, 13.0, j, w, 4)
    });
    let h = ROW + below.as_ref().map_or(0.0, |b| b.1) + small.as_ref().map_or(0.0, |s| s.1 + 2.0);
    if !self.has(h) {
      return;
    }
    let (x, y) = (self.r.min.x, self.y);
    fact(self.ui, Rect::from_min_size(pos2(x, y), vec2(w, ROW)), name, if under { Now::Under } else { Now::Is(value) });
    let mut at = y + ROW;
    if let Some((g, high)) = below {
      self.pen.p.galley(pos2(x + 12.0, at), g, Color32::WHITE);
      controls::said(self.ui, Rect::from_min_size(pos2(x + 12.0, at), vec2(w - 12.0, high)), &format!("{name}: {value}"));
      at += high;
    }
    if let (Some((g, high)), Some(t)) = (small, why) {
      self.pen.p.galley(pos2(x + w, at), g, Color32::WHITE);
      controls::said(self.ui, Rect::from_min_size(pos2(x, at), vec2(w, high)), t);
    }
    self.y += h + APART;
  }
}

impl Build<'_> {
  /// The Rules window (`rules.open`) in `rect`, at a step of its detail.
  pub(super) fn rules_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let Some(s) = self.scene.rules.clone() else { return };
    self.plate(ui, PanelId::Rules, rect, Bar::None);
    let head = Rect::from_min_max(pos2(rect.min.x + 22.0, rect.min.y + 14.0), pos2(rect.max.x - 100.0, rect.min.y + 44.0));
    self.kit_head(&mut ui.new_child(egui::UiBuilder::new().max_rect(head).layout(ELayout::top_down(Align::Min))), "file-code", "RULES");
    if rect.height() <= HEAD {
      return; // minimized: its head on its plate, all there is of it
    }
    let body = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 56.0), pos2(rect.max.x, rect.max.y - FOOT));
    let left = if step == 0 { rect.width() } else { LEFT[2 - step.min(2)] };
    // (its thumb stands clear of the band along the window's edge that sizes it)
    self.rules_list(ui, Rect::from_min_size(body.min, vec2(left, body.height())), rect.max.x - crate::layout::GRAB_IN + 2.0, &s);
    if step > 0 {
      let pen = Pen::of(ui);
      pen.v(rect.min.x + left - 1.0, body.min.y, body.max.y, pen.mix(Ink::chrome2(), 0.25));
      let page = Rect::from_min_max(pos2(rect.min.x + left + 22.0, body.min.y), pos2(rect.max.x - 24.0, body.max.y));
      self.rules_page(ui, page, &s, step);
    }
    self.rules_foot(ui, Rect::from_min_max(pos2(rect.min.x, rect.max.y - FOOT), rect.max), &s, step);
  }

  /// The field that finds a rule by its name (`rules.find`), and the tree: a row a folder, and under it a row a rule,
  /// its circuit's gates at its right, or the form it is written in; the tap of the one that runs lit warm.
  fn rules_list(&mut self, ui: &mut Ui, r: Rect, edge: f32, s: &RulesScene) {
    let name = "Find a rule by its name";
    let field = Rect::from_min_size(pos2(r.min.x + 22.0, r.min.y), vec2(r.width() - 35.0, Field::LARGE));
    let left = format!("{} left", group(s.left as u64));
    let mut f = Field::new(name, &s.filter).hint(name).icon("list-filter").large().stand(Stand::default().focus(self.scene.focus == Focus::Panel(PanelId::Rules)));
    if !s.filter.is_empty() {
      f = f.count(&left).clears(true);
    }
    let t = f.show(ui, self.icons, field);
    self.given(&t.resp, name, Command::Panel(PanelCmd::Focus(PanelId::Rules)));
    if let Some(at) = t.at {
      self.out.intents.extend([Command::Panel(PanelCmd::Focus(PanelId::Rules)), Command::Caret(at)]);
    }
    if let Some(b) = &t.clear {
      self.given(b, "Take the words away", Command::Rules(RulesCmd::Clear));
      self.tells(b, &Tip::new("Take the words away").key(Some("Esc")), None);
    }

    let tree = Rect::from_min_max(pos2(r.min.x + 12.0, r.min.y + 42.0), pos2(r.max.x - 1.0, r.max.y - 12.0));
    let none = Rect::from_min_size(tree.min, vec2(tree.width() - 12.0, tree.height().min(180.0)));
    match (s.ready, s.rows.is_empty()) {
      (false, _) => self.waits(ui, none, Await::Rules, "Reading the library's rules", "A moment, each time the window opens"),
      (true, true) if s.filter.is_empty() => drop(empty(ui, self.icons, none, "file-code", "No rules", "The library's folders hold none")),
      (true, true) => {
        let what = format!("No rule's name holds \u{201c}{}\u{201d}", s.filter);
        empty(ui, self.icons, none, "list-filter", &what, "Esc takes the words away");
      }
      _ => {}
    }
    if !s.ready || s.rows.is_empty() {
      return;
    }
    // the rule chosen kept in view as it moves, and as the list is read or narrowed, a third of the list over it
    // where it was far away
    let at = s.rows.iter().position(|r| matches!(r, RuleRow::Rule { chosen: true, .. }));
    let goal = at.filter(|_| self.moved_to("rules-in-view", (at, s.rows.len())));
    let on = wires(s.rows.iter().map(|r| usize::from(matches!(r, RuleRow::Rule { .. }))));
    Scroll::new("the rules").show(ui, tree, Rect::from_min_max(tree.min, pos2(tree.max.x.min(edge), tree.max.y)), |ui, view| {
      ui.set_height(TREE_ROW * s.rows.len() as f32);
      let origin = ui.max_rect().min;
      if let Some(i) = goal {
        let top = TREE_ROW * i as f32;
        let far = top < view.min.y - TREE_ROW || top > view.max.y;
        // (no more round it than the list is high: what does not fit in view counts as in it)
        let spare = ((tree.height() - TREE_ROW) / 2.0).max(0.0);
        let above = if far { tree.height() / 3.0 } else { 2.0 * TREE_ROW };
        let y = origin.y + top;
        ui.scroll_to_rect(Rect::from_min_max(pos2(tree.min.x, y - above.min(spare)), pos2(tree.max.x, y + TREE_ROW + (2.0 * TREE_ROW).min(spare))), None);
      }
      // (only the rows in view are laid out: every rule of the library is in the list)
      let first = (view.min.y / TREE_ROW).floor().max(0.0) as usize;
      for (i, r) in s.rows.iter().enumerate().skip(first).take((view.height() / TREE_ROW).ceil() as usize + 1) {
        let row = Rect::from_min_size(pos2(tree.min.x, origin.y + TREE_ROW * i as f32), vec2(tree.width() - 10.0, TREE_ROW));
        self.rules_row(ui, row, i, r, &s.filter, on[i]);
      }
    });
  }

  /// A row of the tree: a folder with how many rules of it are left; or a rule.
  fn rules_row(&mut self, ui: &Ui, row: Rect, i: usize, r: &RuleRow, filter: &str, wires: u64) {
    match r {
      RuleRow::Folder { title, count, open } => {
        let what = format!("{title}: {count} {}, {}", if *count == 1 { "rule" } else { "rules" }, if *open { "open" } else { "shut" });
        let n = Node { name: &what, nth: i, words: title, can: true, open: *open, end: End::Words(&count.to_string()), ..Default::default() };
        let (resp, _) = n.show(ui, self.icons, row, wires);
        self.given(&resp, &what, Command::Rules(RulesCmd::Row(i)));
      }
      RuleRow::Rule { name, form, chosen, running, .. } => {
        let icon = if matches!(form, Some(Form::Gates(_))) { "circuit-board" } else { "square-function" };
        let words = form.map_or("…".to_string(), Form::words);
        let lit = crate::app::settings_tree::found_in(name, filter).unwrap_or_default();
        let n = Node { name, nth: i, words: name, depth: 1, icon: Some(icon), lit: &lit, end: End::Words(&words), on: *chosen, live: *running, ..Default::default() };
        let (resp, cut) = n.show(ui, self.icons, row, wires);
        if cut || *running {
          self.tells(&resp, &Tip::new(name).body(running.then_some("The rule that runs")), None);
        }
        self.given(&resp, name, Command::Rules(RulesCmd::Row(i)));
      }
    }
  }

  /// The page of the rule chosen: its name with what it is, the words its file opens with, and then its text beside
  /// what it amounts to and its circuit.
  fn rules_page(&mut self, ui: &mut Ui, r: Rect, s: &RulesScene, step: usize) {
    let page = &s.page;
    let pen = Pen::of(ui);
    let mut y = r.min.y + 2.0;
    // where it is from
    let from: Vec<&str> = [page.place.as_str(), page.name.as_str()].into_iter().filter(|t| !t.is_empty()).collect();
    place(ui, self.icons, pos2(r.min.x, y), &from, r.width());
    y += 12.0 + 7.0;
    // its name, what it is, and a soup under it
    let ready = page.read.is_some();
    let words = "A soup under it";
    let b = Button::new(words, words).kind(controls::Kind::Quiet).small().stand(Stand::default().off((!ready).then_some("the rule is being read")));
    let b = b.up_to(ui, self.icons, pos2(r.max.x, y + 0.5));
    if ready {
      self.given(&b, words, Command::Rules(RulesCmd::Soup));
    }
    let what = "A random soup of 512 × 512 cells under this rule, in place of the pattern on screen";
    self.tells(&b, &Tip::new(words).key(Some("Ctrl+Enter")).why((!ready).then_some("The rule is being read")).body(Some(what)), None);
    let gates = page.circuit().map(|c| c.0.gates.len() as u64);
    let mid = y + 12.0;
    pen.icon(self.icons, if gates.is_some() { "circuit-board" } else { "square-function" }, pos2(r.min.x, y + 1.0), 22.0, Ink::holo2());
    // (the badges after the name: it is cut short before they are)
    let states = page.read.as_ref().map(|x| x.rule.states()).or(page.written.as_ref().and_then(|w| w.states));
    let nbhd = page.read.as_ref().map(|x| x.rule.neighbourhood()).or(page.written.as_ref().and_then(|w| w.nbhd));
    let mut badges: Vec<(String, Tint)> = Vec::new();
    badges.extend(states.map(|n| (format!("{n} states"), Tint::Plain)));
    badges.extend(nbhd.map(|n| (rules::neighbourhood(n).to_string(), Tint::Plain)));
    badges.extend(gates.map(|n| (format!("{} gates", group(n)), Tint::Cool)));
    badges.extend(page.written.as_ref().filter(|w| gates.is_none() || w.notation).map(|w| (w.form().words(), Tint::Plain)));
    let laid: Vec<Badge> = badges.iter().map(|(t, c)| Badge::new(t, *c)).collect();
    let taken: f32 = laid.iter().map(|b| b.wide(&pen.p) + 10.0).sum();
    let title = egui::FontId::new(24.0, egui::FontFamily::Proportional);
    let x0 = r.min.x + 32.0;
    let end = b.rect.min.x - 10.0;
    let (at, cut) = pen.text_in(x0, Align::Min, (mid, 24.0), plain(&page.name, title, Ink::glow()), (end - taken - 16.0 - x0).max(60.0));
    let name = ui.interact(Rect::from_min_max(pos2(r.min.x, y), pos2(at.max.x, y + 24.0)), Id::unique("rules-name"), Sense::hover());
    let all = std::iter::once(page.name.clone()).chain(badges.iter().map(|b| b.0.clone())).collect::<Vec<_>>().join(", ");
    name.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &all));
    if cut {
      self.tells(&name, &Tip::new(&page.name), None);
    }
    let mut x = at.max.x + 16.0;
    for b in laid {
      if x + b.wide(&pen.p) > end {
        break;
      }
      x = b.draw(&pen, x, mid).max.x + 10.0;
    }
    y += 24.0;
    if let Some(w) = page.written.as_ref().filter(|w| !w.about.is_empty()) {
      y += 7.0;
      let wide = r.width().min(860.0);
      let (g, h) = wrap(&pen.p, 14.4, theme::job(&w.about, body(), Ink::ink2()), wide, if step == 2 { 3 } else { 1 });
      pen.p.galley(pos2(r.min.x, y), g, Color32::WHITE);
      controls::said(ui, Rect::from_min_size(pos2(r.min.x, y), vec2(wide, h)), &w.about);
      y += h;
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

  /// The rule as it was written (`rules.code`), its lines numbered, from the first one shown, with all of them as a map
  /// beside: how many there is room for.
  fn rules_text(&mut self, ui: &Ui, r: Rect, s: &RulesScene) -> usize {
    let head = Rect::from_min_size(r.min, vec2(r.width(), TAG));
    let b = Rect::from_min_max(pos2(r.min.x, r.min.y + TAG + UNDER), r.max);
    let room = Code::fits(b.height());
    let Some(w) = &s.page.written else {
      facts_head(ui, head, "As written", None);
      well(&Pen::of(ui), b);
      match s.page.failed.as_deref() {
        Some(why) => {
          let n = Note { icon: "triangle-exclamation-point", bold: "Its file cannot be read.", words: why, bar: Tint::Warn };
          let h = n.high(ui.painter(), b.width());
          n.show(ui, self.icons, Rect::from_min_size(b.min, vec2(b.width(), h.min(b.height()))));
        }
        None => self.waits_in_line(ui, (b.min.x + 12.0, b.min.y + 15.0), b.width() - 24.0, Await::Text, "Reading it"),
      }
      return room;
    };
    let n = w.lines.len();
    facts_head(ui, head, "As written", Some(&format!("{} {}", group(n as u64), if n == 1 { "line" } else { "lines" })));
    let from = s.line.min(n.saturating_sub(1));
    let pieces: Vec<Vec<(Color32, &str)>> = w.lines.iter().skip(from).take(room).map(|l| l.pieces.iter().map(|(k, t)| (ink_of(*k), t.as_str())).collect()).collect();
    let lines: Vec<CodeLine> = pieces.iter().enumerate().map(|(k, p)| CodeLine { number: from + k + 1, pieces: p }).collect();
    let map = plan(&self.ctx, w, Code::map_high(b.height()));
    let (cut, to) = Code::new("the rule's text", &lines, from, n, &map).show(ui, b);
    for (k, resp) in cut {
      let (name, text) = (format!("Line {}", from + k + 1), w.lines[from + k].text());
      self.tells(&resp, &Tip::new(&name).body(Some(&text)).mono(), None);
    }
    if let Some(to) = to {
      self.out.intents.push(Command::Rules(RulesCmd::Line(to)));
    }
    if n > room && room > 0 {
      // the wheel turns it a line at a time
      let q = ui.input(|i| i.pointer.latest_pos());
      if q.is_some_and(|q| b.contains(q) && ui.ctx().layer_id_at(q) == Some(ui.layer_id())) {
        let kept = Id::unique("rules-wheel");
        let d = ui.input(|i| i.smooth_scroll_delta.y) + ui.ctx().data(|d| d.get_temp::<f32>(kept)).unwrap_or(0.0);
        let lines = (d / Code::LINE).trunc();
        ui.ctx().data_mut(|m| m.insert_temp(kept, d - lines * Code::LINE));
        if lines != 0.0 {
          let to = (from as f32 - lines).clamp(0.0, (n - room) as f32);
          self.out.intents.push(Command::Rules(RulesCmd::Line(to as usize)));
        }
      }
    }
    room
  }

  /// What the rule amounts to (`rules.stats`), how its circuit was held to it, and how each platform computes it, as
  /// much of that as fits: where it ends.
  fn rules_amounts(&mut self, ui: &Ui, r: Rect, page: &Page) -> f32 {
    let mut c = Column { ui, pen: Pen::of(ui), r, y: r.min.y, over: false };
    c.head("What it amounts to");
    let read = page.read.as_deref();
    if let Some(w) = &page.written {
      for (name, value) in rules::amounts(w, read) {
        c.reading(name, value.as_deref().unwrap_or(if page.failed.is_some() { "not known" } else { "…" }), None);
      }
      c.y -= APART;
    }
    if let (Some(why), Some(_)) = (&page.failed, &page.written) {
      let n = Note { icon: "triangle-exclamation-point", bold: "Not read as a rule.", words: why, bar: Tint::Warn };
      let h = n.high(ui.painter(), r.width());
      if c.has(10.0 + h) {
        n.show(ui, self.icons, Rect::from_min_size(pos2(r.min.x, c.y + 10.0), vec2(r.width(), h)));
        c.y += 10.0 + h;
      }
      return c.y;
    }
    let every = |n: u64| if n == 1 { "the one neighbourhood there is".to_string() } else { format!("all {} neighbourhoods", group(n)) };
    match (page.circuit(), page.proof) {
      (None, _) => {}
      (_, None | Some(Proof::Running)) => {
        if c.has(8.0 + 14.4) {
          self.waits_in_line(ui, (r.min.x, c.y + 8.0 + 7.2), r.width(), Await::Proof, "Holding its circuit to its LUT on every neighbourhood");
          c.y += 8.0 + 14.4;
        }
      }
      (_, Some(Proof::NoLut)) => c.words(8.0, "There is no LUT to hold its circuit to here: it was proven equal to the rule as it was made.", Ink::ink3(), 3),
      (_, Some(Proof::Done(of, 0))) => c.words(8.0, &format!("Held to its LUT here: circuit and rule agree on {}.", every(of)), Ink::ink3(), 3),
      (_, Some(Proof::Done(of, off))) => {
        let words = format!("It differs from its LUT on {} of {} neighbourhoods: what it computes is not the rule.", group(off), group(of));
        let n = Note { icon: "triangle-exclamation-point", bold: "Its circuit is wrong.", words: &words, bar: Tint::Warn };
        let h = n.high(ui.painter(), r.width());
        if c.has(10.0 + h) {
          n.show(ui, self.icons, Rect::from_min_size(pos2(r.min.x, c.y + 10.0), vec2(r.width(), h)));
          c.y += 10.0 + h;
        }
      }
    }
    // (its head with one row under it at the least)
    if !c.has(16.0 + TAG + UNDER + 30.0) {
      return c.y;
    }
    c.y += 16.0;
    c.head("How it is computed");
    for (i, name) in ["on the CPU", "on the GPU"].into_iter().enumerate() {
      let form = read.map(|x| &x.forms[i]);
      c.reading(name, form.map_or("…", |f| f.0.as_str()), form.and_then(|f| f.1));
    }
    c.y - APART
  }

  /// The circuit in full (`rules.circuit`) in what is left of the page, as large as it goes: its inputs at the left,
  /// a group a neighbour, its planes at the right, and under it what it is; its words alone where there is no room for
  /// it, and nothing where there is none for those. The gate under the pointer is named, its wires lit. How many pixels
  /// it is drawn on.
  fn rules_circuit(&mut self, ui: &Ui, r: Rect, page: &Page) -> (u32, u32) {
    let pen = Pen::of(ui);
    let p = &pen.p;
    if page.read.is_none() || r.height() < TAG + UNDER + 48.0 {
      return (0, 0);
    }
    facts_head(ui, Rect::from_min_size(r.min, vec2(r.width(), TAG)), "Its circuit", None);
    let top = r.min.y + TAG + UNDER;
    let Some((net, by)) = page.circuit() else {
      let words = format!("ghl embeds none for {}: it is computed by its LUT or its rule tree, as the rows above say.", page.name);
      let n = Note { icon: "circuit-board", bold: "No circuit.", words: &words, bar: Tint::Plain };
      n.show(ui, self.icons, Rect::from_min_size(pos2(r.min.x, top), vec2(r.width(), n.high(p, r.width()).min(r.max.y - top))));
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
    let (_, high) = wrap(p, 12.0, theme::job(&words, cap(), Ink::ink2()), r.width(), 4);
    let under = 6.0 + high + keys;
    if top + under - 6.0 > r.max.y + 0.5 {
      return (0, 0);
    }
    let caption = |y: f32| {
      let (g, h) = wrap(p, 12.0, theme::job(&words, cap(), Ink::ink2()), r.width(), 4);
      p.galley(pos2(r.min.x, y), g, Color32::WHITE);
      let mut x = r.min.x;
      let y = y + h + 6.0;
      for ((name, op), n) in rules::KINDS.into_iter().zip(by) {
        let mut shape = crate::compose::vis::net::gate_shape(op, x + 6.0, y + 6.0, 1.0);
        egui::epaint::shape_transform::adjust_colors(&mut shape, |c| *c = Ink::hot());
        p.add(shape);
        x = pen.text(x + 16.0, Align::Min, (y + 6.0, 12.0), theme::job(&format!("{} {}", name.to_lowercase(), group(*n as u64)), cap(), Ink::ink2())).max.x + 12.0;
      }
    };
    let h = (r.max.y - top - under).min((r.width() - 2.0 * NAMES) * SIZE.1 as f32 / SIZE.0 as f32).floor();
    let said = format!("The circuit: {words}");
    let tell = |y: f32| drop(controls::said(ui, Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), under)), &said));
    if h < 90.0 {
      caption(top);
      tell(top);
      return (0, 0);
    }
    let b = Rect::from_min_size(pos2(r.min.x, top), vec2(r.width(), h));
    well(&pen, b);
    let ppp = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let at = Rect::from_min_max(pos2(snap(b.min.x + NAMES), snap(b.min.y + 1.0)), pos2(snap(b.max.x - NAMES), snap(b.max.y - 1.0)));
    match (&page.laid, &page.picture) {
      (Some(laid), Some(pic)) => self.circuit_drawn(ui, at, net, laid, pic),
      _ => {
        let t = format!("Laying out {} gates", group(net.gates.len() as u64));
        let w = 15.0 + pen.width(&theme::job(&t, body(), Ink::ink3()));
        self.waits_in_line(ui, ((b.center().x - w / 2.0).round(), b.center().y), w + 2.0, Await::Circuit, &t);
      }
    }
    caption(b.max.y + 6.0);
    tell(b.max.y);
    ((at.width() * ppp).round() as u32, (at.height() * ppp).round() as u32)
  }

  /// The circuit's picture in `r`, its neighbours and its planes named beside it; and what the pointer is over, named
  /// and lit: a gate with its own wires in the warm colour and those of what it is made of in the cool one.
  fn circuit_drawn(&mut self, ui: &Ui, r: Rect, net: &NetInfo, laid: &Laid, pic: &Arc<Picture>) {
    let pen = Pen::of(ui);
    let p = &pen.p;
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
        pen.text(x0, Align::Max, (*y, 12.0), theme::job(t, font.clone(), Ink::ink3()));
      }
    }
    if apart(&right) {
      for (t, y) in &right {
        pen.text(x1, Align::Min, (*y, 12.0), theme::job(t, font.clone(), Ink::ink3()));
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
    self.tells(&resp, &Tip::new(&o.words(net)), Some(Hangs::At(q + vec2(14.0, 18.0))));
  }

  /// The foot: what the list holds, as far as it is read; that the window reads; and Close. At the smallest step, where
  /// the page is not drawn, what the rule chosen is.
  fn rules_foot(&mut self, ui: &Ui, r: Rect, s: &RulesScene, step: usize) {
    let pen = Pen::of(ui);
    pen.h(r.min.x, r.max.x, r.min.y, pen.mix(Ink::chrome2(), 0.25));
    let (x, y) = (r.min.x + 22.0, r.min.y + 11.0);
    let label = "Close the Rules window";
    let b = Button::new(label, "Close").least(96.0).up_to(ui, self.icons, pos2(r.max.x - 18.0, y));
    self.given(&b, label, Command::Panel(PanelCmd::Button(PanelId::Rules, "close")));
    self.tells(&b, &Tip::new(label).key(Some("Esc")), None);
    let (n, places) = s.total;
    let (read, circuits) = s.read;
    let w = b.rect.min.x - 10.0 - x;
    if step == 0 {
      let page = &s.page;
      let states = page.read.as_ref().map(|x| x.rule.states()).or(page.written.as_ref().and_then(|w| w.states));
      let mut v: Vec<String> = states.map(|n| format!("{n} states")).into_iter().collect();
      v.extend(page.circuit().map(|c| format!("{} gates", group(c.0.gates.len() as u64))).or(page.written.as_ref().map(|w| w.form().words())));
      let facts = v.join(" · ");
      pen.text_in(x, Align::Min, (y + 7.2, 14.4), plain(&page.name, body(), Ink::ink()), w);
      pen.text_in(x, Align::Min, (y + 21.6, 14.4), theme::job(&facts, body(), Ink::ink3()), w);
      controls::said(ui, Rect::from_min_size(pos2(x, y), vec2(w, 28.8)), &format!("{}: {facts}", page.name));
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
    let (at, _) = pen.text_in(x, Align::Min, (y + 14.0, 14.4), theme::job(&words, body(), Ink::ink3()), w);
    controls::said(ui, at, &words);
  }
}
