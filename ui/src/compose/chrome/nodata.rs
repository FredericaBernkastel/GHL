//! The words of a visual with nothing to show, and the control that would fill it (ui/spec.html,
//! vis.nodata; `V.nodata` of ui/tools/vis/nodata.js): of what kind the reason is, what is missing in a few
//! words, why in a sentence, and the control with its key, in the middle of the visual's room, in the gap of
//! the line the renderer draws through its unlit instrument (`compose::vis::empty`).
//!
//! What gives way as the room gets less, in this order: the size of the words, the instrument, the sentence,
//! the control (where there is none, the kind stands in its place), the line, and where not even the few words
//! have room, the kind stands for them. Nothing is cut but the middle of a name longer than its line.

use std::sync::Arc;

use super::*;
use crate::{
  app::empty::Empty,
  compose::vis::empty::{room, space, spinner, Gap, Space},
  nodata::{Fill, Kind, Name, NoData, Sentence},
  vis::VisId,
};

/// A sentence's line: no longer than is read at a glance, no shorter than holds a few words.
const WIDEST: f32 = 400.0;
const NARROWEST: f32 = 120.0;

/// How the words are set, the fullest first.
#[derive(Clone, Copy)]
struct Say {
  /// 0: the few words at 20; 1: at 15; 2: at 12
  size: usize,
  /// from a word to the contact beside it, the contact's radius, and the least of the line outside it
  side: f32,
  ring: f32,
  lead: f32,
  tag: bool,
  why: bool,
  control: bool,
  /// the kind alone, in place of the few words
  kind: bool,
}

const FULL: Say = Say { size: 0, side: 22.0, ring: 4.0, lead: 22.0, tag: true, why: true, control: true, kind: false };
const SMALL: Say = Say { size: 1, side: 14.0, ring: 3.5, lead: 14.0, tag: true, why: true, control: true, kind: false };
const FEW: Say = Say { size: 1, side: 12.0, ring: 3.5, lead: 8.0, tag: false, why: false, control: true, kind: false };
const ONE: Say = Say { size: 1, side: 10.0, ring: 3.0, lead: 6.0, tag: false, why: false, control: false, kind: false };
const LEAST: Say = Say { size: 2, side: 8.0, ring: 3.0, lead: 4.0, tag: false, why: false, control: false, kind: false };
const BARE: Say = Say { size: 2, side: 0.0, ring: 0.0, lead: 0.0, tag: false, why: false, control: false, kind: false };
const KIND: Say = Say { size: 2, side: 8.0, ring: 3.0, lead: 4.0, tag: false, why: false, control: false, kind: true };
/// The ways to set them, each with its instrument or without.
const ORDER: [(Say, bool); 9] = [(FULL, true), (SMALL, true), (FULL, false), (SMALL, false), (FEW, false), (ONE, false), (LEAST, false), (BARE, false), (KIND, false)];

/// The words laid out, from their own top left.
struct Laid {
  size: Vec2,
  /// each line with its top, all of them centred
  lines: Vec<(Arc<egui::Galley>, f32, f32)>,
  /// the middle of the few words: the line's height
  head: f32,
  control: Option<Rect>,
}

/// A word of a sentence: the letters that stand with no space between, in the faces they are in.
type Word = Vec<(String, Face3)>;
#[derive(Clone, Copy, PartialEq)]
enum Face3 {
  Words,
  Rule,
  File,
}

fn job_of(line: &[Word]) -> egui::text::LayoutJob {
  let mut job = egui::text::LayoutJob::default();
  let font = theme::kit_font("--k-t-body");
  for (i, w) in line.iter().enumerate() {
    if i > 0 {
      job.append(" ", 0.0, egui::TextFormat { font_id: font.clone(), color: Ink::ink2(), ..Default::default() });
    }
    for (t, f) in w {
      match f {
        Face3::Words => {
          let j = theme::job(t, font.clone(), Ink::ink2());
          for s in &j.sections {
            job.append(&j.text[s.byte_range.start.0..s.byte_range.end.0], 0.0, s.format.clone());
          }
        }
        // (digits in a name are the name's, not numbers among words)
        Face3::Rule => job.append(t, 0.0, egui::TextFormat { font_id: font.clone(), color: Ink::ink2(), ..Default::default() }),
        Face3::File => job.append(t, 0.0, egui::TextFormat { font_id: egui::FontId::new(11.5, egui::FontFamily::Monospace), color: Ink::holo2(), ..Default::default() }),
      }
    }
  }
  job.wrap.max_width = f32::INFINITY;
  job
}

fn words_of(s: &Sentence, name: Option<&str>) -> Vec<Word> {
  let mut out: Vec<Word> = vec![Vec::new()];
  let mut put = |t: &str, f: Face3, whole: bool| {
    let mut parts = if whole { vec![t] } else { t.split(' ').collect::<Vec<_>>() }.into_iter();
    if let Some(first) = parts.next().filter(|p| !p.is_empty()) {
      out.last_mut().expect("a word").push((first.to_string(), f));
    }
    for p in parts {
      out.push(if p.is_empty() { Vec::new() } else { vec![(p.to_string(), f)] });
    }
  };
  put(&s.before, Face3::Words, false);
  if let (Some(n), Some(t)) = (&s.name, name) {
    put(t, if matches!(n, Name::File(_)) { Face3::File } else { Face3::Rule }, true);
  }
  put(&s.after, Face3::Words, false);
  out.retain(|w| !w.is_empty());
  out
}

/// A name without its middle: rules and files of one family differ at either end.
fn shortened(name: &str, keep: usize) -> String {
  let c: Vec<char> = name.chars().collect();
  if keep >= c.len() {
    return name.to_string();
  }
  let head = (keep as f32 * 0.55).ceil() as usize;
  let tail = keep - head;
  c[..head].iter().chain(['…'].iter()).chain(c[c.len() - tail..].iter()).collect()
}

/// The words of a line no longer than `w`, as many lines as they need.
fn broken(p: &egui::Painter, words: &[Word], w: f32) -> Vec<Vec<Word>> {
  let mut lines: Vec<Vec<Word>> = Vec::new();
  for word in words {
    if let Some(l) = lines.last_mut() {
      l.push(word.clone());
      if p.layout_job(job_of(l)).size().x <= w {
        continue;
      }
      l.pop();
    }
    lines.push(vec![word.clone()]);
  }
  lines
}

/// A sentence in lines of much the same length (`text-wrap: balance`), none longer than `w`.
fn sentence(p: &egui::Painter, s: &Sentence, w: f32) -> Vec<Arc<egui::Galley>> {
  let wide = |t: &str| p.layout_job(job_of(&words_of(&Sentence { before: String::new(), name: s.name.clone(), after: String::new() }, Some(t)))).size().x;
  let name = s.name.as_ref().map(|n| {
    let t = n.text();
    if wide(t) <= w {
      return t.to_string();
    }
    let (mut lo, mut hi) = (4, t.chars().count());
    while hi - lo > 1 {
      let k = (lo + hi) / 2;
      if wide(&shortened(t, k)) <= w {
        lo = k;
      } else {
        hi = k;
      }
    }
    shortened(t, lo)
  });
  let words = words_of(s, name.as_deref());
  let n = broken(p, &words, w).len();
  let (mut lo, mut hi) = (0.0f32, w);
  while hi - lo > 2.0 {
    let m = (lo + hi) / 2.0;
    let l = broken(p, &words, m);
    if l.len() <= n && l.iter().all(|l| p.layout_job(job_of(l)).size().x <= m) {
      hi = m;
    } else {
      lo = m;
    }
  }
  let mut lines = broken(p, &words, hi);
  // (a long name holds the lines as wide as itself: the last has its share of the words before it, and none stands
  // there alone)
  let wide = |l: &[Word]| p.layout_job(job_of(l)).size().x;
  if let [.., prev, last] = lines.as_mut_slice() {
    let mut all = std::mem::take(prev);
    let was = all.len();
    all.append(last);
    let longer = |k: usize| wide(&all[..k]).max(wide(&all[k..]));
    let least = |of: &mut dyn Iterator<Item = usize>| of.map(|k| (longer(k), k)).filter(|c| c.0 <= w).min_by(|a, b| a.0.total_cmp(&b.0));
    let even = least(&mut (1..all.len())).unwrap_or((longer(was), was));
    // (better a little uneven than broken within a phrase)
    let pause = least(&mut (1..all.len()).filter(|&k| all[k - 1].last().is_some_and(|r| r.0.ends_with([',', ';', '.', ':'])))).filter(|p| p.0 <= even.0 * 1.35);
    let tail = all.split_off(pause.unwrap_or(even).1);
    (*prev, *last) = (all, tail);
  }
  lines.iter().map(|l| p.layout_job(job_of(l))).collect()
}

/// The control's height, the room at its sides, the size of its words, and how far under the words it stands.
fn control_of(size: usize) -> (f32, f32, f32, f32) {
  if size == 0 {
    (28.0, 14.0, theme::size("--k-t-body"), 12.0)
  } else {
    (theme::size("--k-field"), 10.0, theme::size("--k-t-cap"), 9.0)
  }
}
fn control_words(p: &egui::Painter, f: Fill, size: usize) -> Arc<egui::Galley> {
  p.layout_no_wrap(f.label().to_string(), egui::FontId::new(control_of(size).2, theme::semibold()), Ink::ink())
}

fn lay(p: &egui::Painter, d: &NoData, key: Option<&str>, say: Say, wide: f32) -> Laid {
  let mut lines: Vec<(Arc<egui::Galley>, f32, f32)> = Vec::new();
  let mut y = 0.0;
  let tag = |y: f32| (p.layout_job(theme::tag_job(d.kind().tag())), y, 12.0);
  if say.tag {
    lines.push(tag(y));
    y += 12.0 + if say.size == 0 { 5.0 } else { 3.0 };
  }
  let (font, line) = match say.size {
    0 => (theme::kit_font("--k-t-num"), 23.0),
    1 => (theme::kit_font("--k-t-label"), 17.0),
    _ => (egui::FontId::new(theme::size("--k-t-body"), theme::semibold()), 14.4),
  };
  let few = if say.kind { d.kind().tag() } else { d.head() };
  lines.push((p.layout_job(theme::job(few, font, Ink::ink())), y, line));
  let head = y + line / 2.0;
  y += line;
  let mut w = 0.0f32;
  if let Some(s) = d.why().filter(|_| say.why) {
    y += if say.size == 0 { 6.0 } else { 4.0 };
    let of = sentence(p, s, wide);
    // (one that needs more than a line has the whole of its room, as the drawing has it: the contacts stand as far
    // apart whatever its lines come to)
    if of.len() > 1 {
      w = wide;
    }
    for g in of {
      lines.push((g, y, 16.2));
      y += 16.2;
    }
  }
  w = lines.iter().map(|l| l.0.size().x).fold(w, f32::max);
  let mut control = None;
  if say.control {
    match d.fill() {
      Some(f) => {
        let (h, pad, size, over) = control_of(say.size);
        let g = control_words(p, f, say.size);
        let k = key.map_or(0.0, |k| 8.0 + p.layout_job(key_job(k, size)).size().x);
        let cw = (pad + 14.0 + 6.0 + g.size().x + k + pad).ceil();
        control = Some(Rect::from_min_size(pos2(0.0, y + over), vec2(cw, h)));
        w = w.max(cw);
        y += over + h;
      }
      None if !say.tag => {
        lines.push(tag(y + 3.0));
        w = w.max(lines.last().expect("the kind").0.size().x);
        y += 15.0;
      }
      None => {}
    }
  }
  let w = w.ceil();
  let control = control.map(|r| r.translate(vec2(((w - r.width()) / 2.0).round(), 0.0)));
  Laid { size: vec2(w, y.ceil()), lines, head, control }
}

/// The words and the control in a room, and the gap they leave in the line.
struct Placed {
  laid: Laid,
  say: Say,
  gap: Gap,
}

/// Where the words of `e` stand in the room `r`: the fullest of [`ORDER`] that has room, none in a room for
/// none.
fn placed(p: &egui::Painter, e: &Empty, r: Rect) -> Option<Placed> {
  ORDER.into_iter().find_map(|(say, lit)| {
    let i = if lit { Some(space(&e.unlit, r.size())?) } else { None };
    let s = i.unwrap_or(Space { side: 0.0, mid: r.height() / 2.0, left: 0.0, right: r.width(), top: 0.0, bottom: r.height(), fans: false });
    let free = s.right - s.left - 2.0 * (say.side + 2.0 * say.ring + say.lead + s.side);
    let wide = free.min(WIDEST);
    if wide <= 0.0 || (say.why && e.why.why().is_some() && wide < NARROWEST) {
      return None;
    }
    let l = lay(p, &e.why, e.key.as_deref(), say, wide);
    if l.size.x > free + 1.0 || l.size.y > s.bottom - s.top {
      return None;
    }
    // the words stand in the middle of the picture, and the line runs at the height of the few that say what is
    // missing; through an instrument whose wires run together the line keeps its middle, and the words hang on it
    let top = if s.fans { s.mid - l.head } else { s.mid - l.size.y / 2.0 }.min(s.bottom - l.size.y).max(s.top);
    let at = pos2((r.min.x + (s.left + s.right - l.size.x) / 2.0).round(), (r.min.y + top).round());
    let words = Rect::from_min_size(at, l.size);
    let y = (at.y + l.head).floor() + 0.5;
    let gap = Gap { y, left: words.min.x - say.side - say.ring, right: words.max.x + say.side + say.ring, ring: say.ring, lead: say.lead, words, lit };
    Some(Placed { laid: l, say, gap })
  })
}

impl Build<'_> {
  /// A visual with nothing to show: its words and its control, in the panel's `rect`.
  pub(super) fn no_data(&mut self, ui: &mut Ui, v: VisId, rect: Rect, step: usize, e: &Empty) {
    let corner = self.scene.layout.corner.filter(|c| c.id == PanelId::Vis(v));
    let r = room(v, corner.map_or(rect, |c| c.visual), step, corner.map(|c| c.cells));
    let p = ui.painter().clone();
    let Some(Placed { laid, say, gap }) = placed(&p, e, r) else { return };
    let at = gap.words.min;
    for (g, dy, line) in &laid.lines {
      let x = (gap.words.center().x - g.size().x / 2.0).round();
      p.galley(pos2(x, css_top(g, at.y + dy + line / 2.0, *line)), g.clone(), Color32::WHITE);
    }
    // (for a reader of the screen: all of it, whatever of it has room)
    let said = ui.interact(gap.words, Id::unique(("no data", v)), Sense::hover());
    let all = e.why.said();
    said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &all));
    if let (Some(f), Some(c)) = (e.why.fill(), laid.control) {
      let command = Command::Panel(PanelCmd::Fill(PanelId::Vis(v), f));
      self.fill_button(ui, Id::unique(("fill", v)), command, c.translate(at.to_vec2()), f, e.key.as_deref(), say.size);
    }
    if e.why.kind() == Kind::Coming && say.ring > 0.0 {
      let side = spinner(say.ring);
      self.slot_at(ui, Rect::from_center_size(pos2(gap.left, gap.y), vec2(side, side)), Slot::Waits(v), FaceId::Cap, Ink::hot(), Align::Min);
    }
    self.out.gaps.push((v, gap));
  }

  /// A view with no live cell in it (`view.lost`): the words and the control of a visual with nothing to show, on the universe itself, under
  /// the reticle in the middle of what no panel covers. The line under the few words says how far off the pattern is, which changes as it
  /// runs: the renderer's ([`Slot::Lost`]).
  pub(super) fn nothing(&mut self, ui: &mut Ui) {
    let Some(n) = &self.scene.nothing else { return };
    let (free, p) = (self.scene.layout.free, ui.painter().clone());
    let mut ways = [FULL, SMALL, FEW, ONE].into_iter().map(|s| (s, lay(&p, &n.why, n.key.as_deref(), s, WIDEST)));
    let Some((say, laid)) = ways.find(|(_, l)| l.size.x <= free.width() && l.size.y <= free.height()) else { return };
    let words = self.scene.layout.nothing(n.about.0, n.about.1, laid.size);
    let (mid, half) = (words.center().x, (words.center().x - free.min.x).min(free.max.x - words.center().x));
    let far = usize::from(say.tag) + 1;
    for (k, (g, dy, line)) in laid.lines.iter().enumerate() {
      let top = words.min.y + dy;
      if say.why && k >= far {
        self.slot_on_line(ui, Slot::Lost, FaceId::VisBody, Some(FaceId::VisBodyNum), (mid - half, mid + half), top, *line, Ink::ink2(), Align::Center);
      } else {
        p.galley(pos2((words.center().x - g.size().x / 2.0).round(), css_top(g, top + line / 2.0, *line)), g.clone(), Color32::WHITE);
      }
    }
    let said = n.why.said();
    ui.interact(words, Id::unique("nothing in view"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    if let (Some(f), Some(item), Some(c)) = (n.why.fill(), n.why.fill().and_then(Fill::item), laid.control) {
      self.fill_button(ui, Id::unique("fill the view"), Command::act(item), c.translate(words.min.to_vec2()), f, n.key.as_deref(), say.size);
    }
  }

  /// The control of a visual with nothing to show (`.k-btn`): its icon, its words, its key.
  #[allow(clippy::too_many_arguments)]
  fn fill_button(&mut self, ui: &mut Ui, id: Id, command: Command, r: Rect, f: Fill, key: Option<&str>, size: usize) {
    let resp = ui.interact(r, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let (_, pad, words, _) = control_of(size);
    let lit = resp.hovered() || resp.has_focus();
    let p = ui.painter();
    rules::cut_box(p, r, if size == 0 { 7.0 } else { 6.0 }, theme::at(Ink::chrome(), theme::strength(if lit { "--k-s5" } else { "--k-s4" })));
    let mid = r.center().y;
    let mut x = r.min.x + pad;
    if let Some(t) = self.icon_at(f.icon(), 14.0) {
      t.image(14.0).tint(Ink::ink()).paint_at(ui, Rect::from_center_size(pos2(x + 7.0, mid.round()), vec2(14.0, 14.0)));
    }
    x += 14.0 + 6.0;
    let p = ui.painter();
    let g = control_words(p, f, size);
    let w = g.size().x;
    p.galley(pos2(x, css_top(&g, mid, words)), g, Color32::WHITE);
    if let Some(k) = key {
      let g = p.layout_job(key_job(k, words));
      p.galley(pos2(x + w + 8.0, css_top(&g, mid, words)), g, Color32::WHITE);
    }
    self.control(&resp, f.label(), command);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::app::empty::Unlit;

  fn painter() -> egui::Painter {
    let ctx = egui::Context::default();
    theme::install(&ctx, None);
    // (a face is there from the second pass on)
    for _ in 0..2 {
      ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
    }
    ctx.debug_painter()
  }

  fn rules() -> (ghl::Rule, ghl::Rule) {
    let name = format!("Turmite_{}", "6110".repeat(37));
    let table = format!("@RULE {name}\n@TABLE\nn_states:2\nneighborhood:vonNeumann\nsymmetries:rotate4\n0,1,0,0,0,1\n");
    let turmite = ghl::Rule::from_rule_text(&table, &name, "rule").expect("a rule of two states");
    assert_eq!(turmite.name().len(), 156, "a name as long as the longest of the library");
    (turmite, ghl::Rule::named("B3/S23").expect("Life"))
  }

  #[test]
  fn every_reason_has_room_in_every_panel() {
    let p = painter();
    let (turmite, life) = rules();
    let unlit = [
      Unlit::Wires { near: vec!["cell", "N", "E", "S", "W"], planes: 4 },
      Unlit::Wires { near: vec!["cell", "N", "NE", "E", "SE", "S", "SW", "W", "NW"], planes: 8 },
      Unlit::Lanes,
      Unlit::Entry(1 << 40),
      Unlit::Slots,
      Unlit::Tiles,
      Unlit::Corners,
      Unlit::Blocks,
      Unlit::Field,
      Unlit::Columns(vec!["cell", "N", "E", "S", "W", "gives"]),
      Unlit::Timeline,
      Unlit::Pictures,
      Unlit::Bars,
      Unlit::Windows,
      Unlit::Frame,
    ];
    let mut bad = Vec::new();
    let sides = |from: f32, to: f32, by: f32| std::iter::successors(Some(from), move |v| Some((v * by).ceil())).take_while(move |v| *v <= to);
    for why in crate::nodata::every(&turmite, &life) {
      for u in &unlit {
        let e = Empty { key: why.fill().and_then(|f| f.item()).map(|_| "Ctrl+L".to_string()), why: why.clone(), unlit: u.clone() };
        for w in sides(172.0, 2500.0, 1.5) {
          for h in sides(26.0, 1300.0, 1.7) {
            let r = Rect::from_min_size(pos2(20.0, 54.0), vec2(w, h));
            let Some(q) = placed(&p, &e, r) else {
              bad.push(format!("{}: nothing fits {w} x {h}", why.head()));
              continue;
            };
            let g = q.gap;
            let own = g.words;
            if !r.expand(0.6).contains_rect(own) {
              bad.push(format!("{} in {w} x {h}: the words leave the room: {own:?}", why.head()));
            }
            if g.ring > 0.0 && (g.left - g.ring < r.min.x || g.right + g.ring > r.max.x) {
              bad.push(format!("{} in {w} x {h}: a contact leaves the room", why.head()));
            }
            for (k, (t, y, line)) in q.laid.lines.iter().enumerate() {
              if t.size().x > own.width() + 1.0 || y + line > own.height() + 1.0 {
                bad.push(format!("{} in {w} x {h}: line {k} is cut", why.head()));
              }
              if let Some((_, below, _)) = q.laid.lines.get(k + 1) {
                if y + line > below + 0.5 {
                  bad.push(format!("{} in {w} x {h}: lines {k} and {} cross", why.head(), k + 1));
                }
              }
              if q.laid.control.is_some_and(|c| y + line > c.min.y) {
                bad.push(format!("{} in {w} x {h}: the control is on line {k}", why.head()));
              }
            }
          }
        }
      }
    }
    assert!(bad.is_empty(), "{} faults, the first: {:#?}", bad.len(), &bad[..bad.len().min(12)]);
  }

  #[test]
  fn a_name_longer_than_its_line_loses_its_middle_and_nothing_else_is_cut() {
    assert_eq!(shortened("AbsoluteTurmite_1N10S11S30N21W01N11S20E1", 12), "Absolut…S20E1");
    assert_eq!(shortened("Life", 12), "Life");
    let p = painter();
    let s = Sentence { before: String::new(), name: Some(Name::Rule("x".repeat(155))), after: " is run from its decision tree, one cell at a time.".into() };
    let lines = sentence(&p, &s, 200.0);
    let text: Vec<String> = lines.iter().map(|g| g.job.text.clone()).collect();
    assert!(lines.iter().all(|g| g.size().x <= 200.5), "{text:?}");
    assert!(text.join(" ").ends_with("is run from its decision tree, one cell at a time."), "{text:?}");
    // lines of much the same length: none holds a word alone
    assert!(text.iter().all(|l| l.contains(' ') || l.contains('…')), "{text:?}");
  }
}
