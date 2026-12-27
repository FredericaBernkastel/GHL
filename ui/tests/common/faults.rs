//! What may be wrong with a visual as it is drawn: a mark out of its panel or its part, words over
//! words.

#![allow(dead_code)]

use std::sync::Arc;

use egui::{pos2, vec2, Rect, Vec2};
use ghl_ui::{
  app::visuals::VisDraw,
  compose::vis::{self, Light, Part, Pen, Wide},
  vis::{VisId, DRAWN},
};

use crate::common::vis::{drawn, with_pen, H};

/// What a pen drew of a visual: its marks, its words (each a rectangle as tall as its small letters),
/// each with the part of the panel it is of, and the rooms of the three parts.
pub struct Drawn {
  pub marks: Vec<(Part, Rect)>,
  pub words: Vec<(String, Rect)>,
  pub wide: Option<Wide>,
  /// the quads whose place is no number
  pub nowhere: usize,
}

pub fn draw_with(h: &mut H, d: &VisDraw) -> Drawn {
  let pics = h.state_mut().app.vis_pics();
  let w = h.state();
  let palette = w.app.settings.palettes.of(&w.app.doc.rule);
  let ppp = w.app.scale;
  let mut pen = Pen::new(&w.faces, ppp, [1024.0, 1024.0], pics.as_deref(), Light { lit: 3.0, peak: 5.0, fall: 0.1 }, w.app.now, &palette);
  pen.words = Some(Vec::new());
  vis::draw(&mut pen, d);
  let rect_of = |q: &vis::VQuad| Rect::from_min_size(pos2(q.rect[0], q.rect[1]) / ppp, vec2(q.rect[2], q.rect[3]) / ppp);
  let mut marks = Vec::new();
  let first = pen.parts.first().map_or(pen.quads().len(), |p| p.1);
  marks.extend(pen.quads()[..first].iter().map(|q| (Part::Panel, rect_of(q))));
  for (k, &(part, from)) in pen.parts.iter().enumerate() {
    let to = pen.parts.get(k + 1).map_or(pen.quads().len(), |p| p.1);
    marks.extend(pen.quads()[from..to].iter().map(|q| (part, rect_of(q))));
  }
  marks.extend(pen.under().iter().map(|q| (Part::Middle, rect_of(q))));
  let nowhere = marks.iter().filter(|m| !m.1.is_finite()).count();
  // (a shape of no points has no bounds)
  if let Some(nr) = pen.net() {
    marks.extend(nr.extra.iter().map(|s| (Part::Middle, s.visual_bounding_rect())));
  }
  marks.retain(|m| m.1.is_finite());
  let words =
    pen.words.take().unwrap().into_iter().filter(|(t, ..)| !t.trim().is_empty()).map(|(t, at, w)| (t, Rect::from_min_max(pos2(at.x, at.y - 5.0), pos2(at.x + w, at.y)))).collect();
  Drawn { marks, words, wide: pen.wide, nowhere }
}

/// Whether words have a number in them that is none: a share of nothing, a rate over no time.
fn no_number(t: &str) -> bool {
  t.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "NaN" | "inf"))
}

/// What is wrong with the readings of a visual drawn as `d`: one of no words, or with a number that is none.
pub fn misread(h: &mut H, d: &VisDraw, at: &str) -> Vec<String> {
  let marks = with_pen(h, |pen| {
    pen.ask_beside(100_000);
    vis::draw_body(pen, d);
    pen.answers()
  });
  let wrong = marks.iter().filter(|m| {
    let r = &m.reading;
    let words = [Some(&r.value), Some(&r.name), r.against.as_ref()];
    !m.rect.is_finite() || words.into_iter().flatten().any(|t| t.trim().is_empty() || no_number(t))
  });
  wrong.take(3).map(|m| format!("{at}: a mark at {:?} reads {:?}", m.rect, m.reading)).collect()
}

/// What is wrong with a visual drawn as `d`: a mark or words out of its panel or its part, words on words.
pub fn faults(h: &mut H, d: &VisDraw, at: &str) -> Vec<String> {
  let m = draw_with(h, d);
  let mut out = Vec::new();
  let panel = d.rect.expand(1.0);
  // (drawn on no plate, its head is over its top edge and its key under its foot)
  let panel = if d.step == DRAWN && d.id.drawn().is_some_and(|dr| !dr.plate) {
    Rect::from_min_max(panel.min - vec2(0.0, ghl_ui::vis::HEAD_ABOVE), panel.max + vec2(0.0, ghl_ui::vis::BELOW))
  } else {
    panel
  };
  let outside: Vec<&(Part, Rect)> = m.marks.iter().filter(|(_, r)| !panel.contains_rect(*r)).collect();
  if !outside.is_empty() {
    out.push(format!("{at}: {} marks out of the panel {:?}, as {:?}", outside.len(), d.rect, &outside[..outside.len().min(3)]));
  }
  if m.nowhere > 0 {
    out.push(format!("{at}: {} marks whose place is no number", m.nowhere));
  }
  if let Some((t, _)) = m.words.iter().find(|(t, _)| no_number(t)) {
    out.push(format!("{at}: \"{t}\" has a number that is none"));
  }
  let past: Vec<&(String, Rect)> = m.words.iter().filter(|(_, r)| !panel.contains_rect(*r)).collect();
  if !past.is_empty() {
    out.push(format!("{at}: words out of the panel {:?}, as {:?}", d.rect, &past[..past.len().min(3)]));
  }
  if let Some(w) = &m.wide {
    let room = |p: Part| match p {
      Part::Left => Some(w.left),
      Part::Middle => Some(w.mid),
      Part::Right => Some(w.right),
      Part::Panel => None,
    };
    let b = vis::body(d.rect, d.step);
    for p in [Part::Left, Part::Middle, Part::Right] {
      let r = room(p).unwrap().expand2(vec2(9.0, 2.0));
      let bad: Vec<Rect> = m.marks.iter().filter(|x| x.0 == p && !(r.min.x <= x.1.min.x && x.1.max.x <= r.max.x && x.1.max.y <= b.max.y + 2.0)).map(|x| x.1).collect();
      if !bad.is_empty() {
        out.push(format!("{at}: {} marks of its {p:?} out of {r:?}, as {:?}", bad.len(), &bad[..bad.len().min(3)]));
      }
    }
  }
  // words over one another: two runs that share more than a point across and down (as high as their letters
  // are with what stands over and hangs under the small ones)
  let mut over = Vec::new();
  let tall: Vec<(String, Rect)> = m.words.iter().map(|(t, r)| (t.clone(), r.expand2(vec2(0.0, 1.75)))).collect();
  let mut sorted: Vec<&(String, Rect)> = tall.iter().collect();
  sorted.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y));
  for (k, a) in sorted.iter().enumerate() {
    for b in sorted[k + 1..].iter().take_while(|b| b.1.min.y < a.1.max.y - 1.0) {
      let c = a.1.intersect(b.1);
      if c.width() > 1.5 && c.height() > 1.0 {
        over.push(format!("\"{}\" and \"{}\" at {:?}", a.0, b.0, c.min));
      }
    }
  }
  if !over.is_empty() {
    out.push(format!("{at}: {} words on others: {}", over.len(), over[..over.len().min(4)].join("; ")));
  }
  out
}

/// The sizes a visual is drawn at: each step's least, wider, taller, and between it and the next; at
/// the last, a display's whole.
pub fn sizes(v: VisId) -> Vec<Vec2> {
  let s = v.info().steps;
  let mut out: Vec<Vec2> = s.to_vec();
  for k in 1..s.len() {
    out.push(((s[k - 1] + s[k]) / 2.0).round());
    out.push(vec2(s[k].x - 1.0, s[k].y * 1.2).round());
    out.push(vec2(s[k].x * 1.2, s[k].y - 1.0).round());
  }
  // (and the least at which it is drawn as the main window's drawing has it)
  if let Some(d) = v.drawn() {
    out.push(vec2(s[0].x.max(d.at.1.x), d.at.1.y));
    out.push(vec2(s[0].x.max(d.at.1.x), d.at.1.y - 1.0));
  }
  out.push(vec2(s[0].x, 420.0));
  out.push(vec2(1200.0, s[0].y));
  out.push(vec2(1920.0, 1012.0));
  out.push(vec2(2560.0, 1372.0));
  out
}

/// What is wrong with a visual at every one of [`sizes`], drawn from the data it has now.
pub fn at_every_size(h: &mut H, v: VisId, what: &str) -> Vec<String> {
  let d = drawn(&h.state().app, v).expect("drawn");
  at_every_size_of(h, &d, what)
}

/// The same of a visual drawn as `d`.
pub fn at_every_size_of(h: &mut H, d: &VisDraw, what: &str) -> Vec<String> {
  let v = d.id;
  let mut wrong = Vec::new();
  for size in sizes(v) {
    let rect = Rect::from_min_size(pos2(100.0, 100.0), size);
    let step = ghl_ui::vis::shown_step(v, ghl_ui::layout::step_for(ghl_ui::board::PanelId::Vis(v), size), size);
    let d = VisDraw { rect, step, corner: None, head: rect.max.x, ..d.clone() };
    let at = format!("{what}: {} at {} × {} (step {})", v.name(), size.x, size.y, step + 1);
    wrong.extend(faults(h, &d, &at));
    // (what its marks read is of the step, not of the size)
    if v.info().steps.contains(&size) {
      wrong.extend(misread(h, &d, &at));
    }
  }
  wrong
}

/// `d` with its data as `change` makes them.
pub fn changed<T: Clone + Send + Sync + 'static>(d: &VisDraw, change: impl FnOnce(&mut T)) -> VisDraw {
  let mut d = d.clone();
  let got = d.got.as_mut().expect("its data");
  let mut data = got.data.downcast_ref::<T>().unwrap_or_else(|| panic!("{}: its data are no {}", d.id.name(), std::any::type_name::<T>())).clone();
  change(&mut data);
  got.data = Arc::new(data);
  d
}

/// `d` with what the app keeps of the run beside its data as `change` makes it.
pub fn kept<T: Clone + Send + Sync + 'static>(d: &VisDraw, change: impl FnOnce(&mut T)) -> VisDraw {
  let mut d = d.clone();
  let got = d.got.as_mut().expect("its data");
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<T>()).unwrap_or_else(|| panic!("{}: beside its data is no {}", d.id.name(), std::any::type_name::<T>()));
  let mut log = log.clone();
  change(&mut log);
  got.derived = Some(Arc::new(log));
  d
}
