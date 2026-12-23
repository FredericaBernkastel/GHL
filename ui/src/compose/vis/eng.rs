//! The engines at work, as visuals (ui/spec.html, Visuals: the engines at work), as their drawings
//! draw them (`ui/tools/vis/eng.js`): the strips plain cells step, every tile by its work, the
//! selection as a miniature.
//!
//! Their data are what the engine keeps of plain cells (`Universe::cell_tiles`, read at a frame's
//! cut) and the run as the app keeps it (`app::vis_eng::RunLog`: the engines' own counts, read with
//! every frame).

use egui::{epaint::Shape, pos2, Color32, Pos2, Rect, Stroke};

use super::{
  marks::{Reading, Thing},
  plot::{self, Anchor, Axis, Fmt, Plot},
  rgba, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::vis_set;
use crate::{
  app::{
    values::{group, mean, one},
    vis_eng::{CellsData, CellsKept, PlainSpan, RunLog},
    visuals::Got,
  },
  compose::{chrome::FaceId, theme::Ink},
};

/// The terms of plain cells (eng.js `TERMS`).
pub const TILE: (&str, &str) = crate::terms::TILE.pair();
pub const STRIP: (&str, &str) = crate::terms::STRIP.pair();
pub const HELD: (&str, &str) = ("Held", "A tile the engine keeps in memory. A held tile none of whose strips has to be stepped sleeps.");
pub const CHANGED: (&str, &str) = ("Changed", "A strip whose cells after the generation differ from what they were two generations before, which is what it is written over.");
pub const GENERATION: (&str, &str) = ("Generation", "One application of the rule to every cell at once.");

/// A series of Strips (eng.js `SER`): its name, its colour, its light (0.5 lit, 1 the peak) and
/// its value in a span of the run.
struct Series {
  name: &'static str,
  color: Color32,
  lit: f32,
  of: fn(&PlainSpan) -> f64,
}

/// Whether the settings show a series of Strips, by its place in [`series`].
fn shown_series(pen: &Pen, k: usize) -> bool {
  pen.on([&vis_set::S_STEPPED, &vis_set::S_CHANGED, &vis_set::S_TILES][k])
}

/// An axis from 0 in round steps, for values up to `most`, or in decades from 1 to the decade above
/// it, as a setting (`linear`) has it: the counts of a chart.
pub(super) fn count_axis(most: f64, linear: bool, full: bool) -> Axis {
  if !linear {
    return Axis::decades(1.0, decade_above(most), full);
  }
  let (top, step) = nice(most.max(6.0));
  let ticks: Vec<f64> = (0..=((top / step).round() as usize)).map(|k| k as f64 * step).collect();
  let words = ticks.iter().map(|&v| super::race::count_tick(v)).collect();
  Axis::linear(0.0, top, ticks).fmt(Fmt::Words(words))
}

/// What a chart's axes are, in words: along and up.
pub(super) fn axes_words(along_linear: bool, up_linear: bool) -> &'static str {
  match (along_linear, up_linear) {
    (false, false) => "both axes logarithmic: a decade a step, the lines between at 2 to 9",
    (true, false) => "along linear; up logarithmic: a decade a step, the lines between at 2 to 9",
    (false, true) => "along logarithmic: a decade a step, the lines between at 2 to 9; up linear",
    (true, true) => "both axes linear",
  }
}

/// Strips' series, in the drawing's order: the strips stepped, those that changed, the tiles
/// stepped.
fn series() -> [Series; 3] {
  [
    Series { name: "strips stepped", color: Ink::eng("tiles"), lit: 0.5, of: |s| s.strips },
    Series { name: "strips changed", color: Ink::glow(), lit: 1.0, of: |s| s.changed },
    Series { name: "tiles stepped", color: Ink::holo2(), lit: 0.5, of: |s| s.tiles },
  ]
}

/// What Strips draws: the generation shown, the tiles held and what its last generation stepped,
/// and the run so far, a span a frame where plain cells ran (and the generation shown last, where
/// plain cells hold the state).
struct StripsNow {
  held: u64,
  tiles: u64,
  strips: u64,
  changed: u64,
  spans: Vec<PlainSpan>,
  generation: u64,
  /// why no tile is held, where none is: what is drawn is then of the run while there were some
  why: Option<String>,
}

impl StripsNow {
  fn of(d: &CellsData, log: Option<&RunLog>) -> StripsNow {
    let (tiles, strips, changed) = d.stepped();
    let held = d.tiles.len() as u64;
    let mut spans: Vec<PlainSpan> = log.map(|l| l.plain()).unwrap_or_default();
    spans.retain(|s| s.generation <= d.generation);
    // the generation shown is its own sample, exact (a span of the log can be many generations)
    if held > 0 {
      if spans.last().is_some_and(|s| s.generation == d.generation) {
        spans.pop();
      }
      let from = spans.last().map_or(d.generation.saturating_sub(1), |s| s.generation);
      spans.push(PlainSpan { from: from.max(d.generation.saturating_sub(1)), generation: d.generation, ran: 1, strips: strips as f64, changed: changed as f64, tiles: tiles as f64, events: 0.0 });
    }
    let why = (held == 0).then(|| d.why.clone().unwrap_or_else(|| "plain cells hold no tile".into()));
    StripsNow { held, tiles, strips, changed, spans, generation: d.generation, why }
  }
  /// Every strip of the tiles held: the most a generation can step.
  fn all(&self) -> u64 {
    self.held * 16
  }
  /// The reading's words (eng.js `reading`).
  fn words(&self) -> String {
    if let Some(why) = &self.why {
      return format!("strips stepped in this generation\n{why}");
    }
    format!("strips stepped in this generation, of {}\n{} of them changed · {} of {} tiles stepped", group(self.all()), group(self.changed), group(self.tiles), group(self.held))
  }
}

/// The bars of a meter of `n`: the strips stepped, the newest last; a bar a generation where the
/// run has them one by one (every `every`th where that many fit `n`: `every` a power of two up to
/// `most`), else a bar a frame, the mean of its generations. With the words that say which, from
/// which generation to which.
fn bars(spans: &[PlainSpan], n: usize, most: u64) -> (Vec<PlainSpan>, String) {
  if spans.is_empty() || n == 0 {
    return (Vec::new(), String::new());
  }
  // the newest spans of a generation each, back from the last
  let singles = spans.iter().rev().take_while(|s| s.ran == 1 && s.generation == s.from + 1).count();
  if singles >= 2 {
    let mut every = 1u64;
    while every < most && (singles as u64) / (every * 2) >= n as u64 {
      every *= 2;
    }
    let tail = &spans[spans.len() - singles..];
    let pick: Vec<&PlainSpan> = tail.iter().rev().step_by(every as usize).take(n).collect::<Vec<_>>().into_iter().rev().collect();
    let (a, b) = (pick.first().map_or(0, |s| s.generation), pick.last().map_or(0, |s| s.generation));
    let words = if every == 1 { format!("a bar a generation, from {} to {}", group(a), group(b)) } else { format!("a bar a generation · every {}, from {} to {}", ordinal(every), group(a), group(b)) };
    return (pick.into_iter().copied().collect(), words);
  }
  let tail = &spans[spans.len().saturating_sub(n)..];
  let (a, b) = (tail.first().map_or(0, |s| s.from), tail.last().map_or(0, |s| s.generation));
  (tail.to_vec(), format!("a bar a frame, the mean of its generations, from {} to {}", group(a), group(b)))
}

/// The strips stepped of the spans a meter draws.
fn strips_of(spans: &[PlainSpan]) -> Vec<f64> {
  spans.iter().map(|s| s.strips).collect()
}

/// The generations a span is of, in words.
fn span_words(s: &PlainSpan) -> String {
  if s.generation == s.from + 1 {
    format!("generation {}", group(s.generation))
  } else {
    format!("generations {} to {}, their mean", group(s.from + 1), group(s.generation))
  }
}

/// A count of a span: a whole number of one generation, a tenth in a mean of several.
fn span_count(v: f64, s: &PlainSpan) -> String {
  if s.generation == s.from + 1 {
    group(v.round() as u64)
  } else {
    mean(v)
  }
}

/// The strips a span stepped, against those of the tiles held.
fn strips_reading(s: &PlainSpan, all: u64) -> Reading {
  let r = Reading::of(format!("{} strips stepped", span_count(s.strips, s)), format!("{} · {} of them changed", span_words(s), span_count(s.changed, s)));
  if all > 0 {
    r.against(format!("of the {} of the tiles held now: {:.1} %", group(all), 100.0 * s.strips / all as f64))
  } else {
    r
  }
}

/// `n` as an ordinal: 2nd, 4th, 64th.
pub fn ordinal(n: u64) -> String {
  let suffix = match (n % 10, n % 100) {
    (1, x) if x != 11 => "st",
    (2, x) if x != 12 => "nd",
    (3, x) if x != 13 => "rd",
    _ => "th",
  };
  format!("{n}{suffix}")
}

/// The decade at or above `v` (10 at least).
pub(super) fn decade_above(v: f64) -> f64 {
  10f64.powi(v.max(10.0).log10().ceil() as i32)
}

/// Strips' chart (eng.js `axes`): generations run against strips a generation, both logarithmic as
/// shipped, from 1 to the decade above the generation shown and above every strip held.
fn axes(pen: &Pen, x: f32, y: f32, w: f32, h: f32, full: bool, label: bool, s: &StripsNow) -> Plot {
  let vmax = s.spans.iter().map(|p| p.strips.max(p.tiles)).fold(s.all() as f64, f64::max);
  let xa = count_axis((s.generation as f64).max(100.0), pen.opt(&vis_set::X_RUN) == 1, full).label("generations run");
  let mut ya = count_axis(vmax, pen.opt(&vis_set::Y_STRIPS) == 1, full);
  if label {
    ya = ya.label("a generation");
  }
  Plot::new(x, y, w, h, 38.0, 10.0, if label { 16.0 } else { 6.0 }, 30.0, xa, ya)
}

/// The lines of the run so far against a plot (eng.js `lines`): each series its lowest and highest
/// value in every pixel column, broken where plain cells did not run; lit, the strips that changed
/// at the peak; a ring at the newest sample. The newest samples, for the sparks in their rings
/// ([`sparks`], over what is drawn after).
fn lines(pen: &mut Pen, p: &Plot, s: &StripsNow, which: &[usize]) -> Vec<Pos2> {
  let mut newest = Vec::new();
  let all = series();
  for &k in which.iter().filter(|&&k| shown_series(pen, k)).collect::<Vec<_>>() {
    let sr = &all[k];
    let (light, lit) = (pen.light.at(sr.lit), pen.light.at(0.5));
    // (as marks: every span a point at its newest generation)
    let pts: Vec<Pos2> = s.spans.iter().map(|sp| pos2(p.x(sp.generation.max(1) as f64), p.y((sr.of)(sp).max(1.0)))).collect();
    pen.series(p.frame(), &pts, &|i| series_reading(&s.spans[i], sr, s), |ink| {
      let mut run: Vec<(f32, f32)> = Vec::new();
      let mut last_gen = None;
      // (a span of many generations is their mean: a level run across them, a step to the next)
      for sp in &s.spans {
        if last_gen.is_some_and(|g| g != sp.from) {
          ink.polyline(columns(&run), 1.0, rgba(sr.color), light);
          run.clear();
        }
        let v = p.y((sr.of)(sp).max(1.0));
        run.push((p.x((sp.from + 1).max(1) as f64), v));
        if sp.generation > sp.from + 1 {
          run.push((p.x(sp.generation as f64), v));
        }
        last_gen = Some(sp.generation);
      }
      ink.polyline(columns(&run), 1.0, rgba(sr.color), light);
      if let Some(&at) = pts.last() {
        ink.shape(Shape::circle_stroke(at, 3.5, Stroke::new(1.5, Color32::WHITE)), rgba(Ink::hot()), lit);
      }
    });
    newest.extend(pts.last());
  }
  newest
}

/// A spark in each of the newest samples' rings.
fn sparks(pen: &mut Pen, at: &[Pos2]) {
  pen.plain(Plain::Over, |ink| at.iter().for_each(|p| ink.spark(p.x, p.y)));
}

/// A series' value in a span: against every strip, or every tile, held.
fn series_reading(sp: &PlainSpan, sr: &Series, s: &StripsNow) -> Reading {
  let v = (sr.of)(sp);
  let r = Reading::of(format!("{} {}", span_count(v, sp), sr.name), span_words(sp));
  let (all, of) = if sr.name.starts_with("tiles") { (s.held, "tiles held now") } else { (s.all(), "strips of the tiles held now") };
  if all > 0 {
    r.against(format!("of the {} {of}: {:.1} %", group(all), 100.0 * v / all as f64))
  } else {
    r
  }
}

/// Points along x as the lowest and the highest value of every pixel column they fall in, in
/// their order (`V.hull`): a long series costs a few points a column.
pub(super) fn columns(pts: &[(f32, f32)]) -> Vec<Pos2> {
  let mut out = Vec::new();
  let mut i = 0;
  while i < pts.len() {
    let cx = pts[i].0.round();
    let (first, mut lo, mut hi) = (pts[i].1, pts[i].1, pts[i].1);
    let mut j = i;
    while j < pts.len() && pts[j].0.round() == cx {
      lo = lo.min(pts[j].1);
      hi = hi.max(pts[j].1);
      j += 1;
    }
    let lastv = pts[j - 1].1;
    if j - i == 1 {
      out.push(pos2(pts[i].0, first));
    } else {
      out.push(pos2(cx, first));
      out.push(pos2(cx, lo));
      out.push(pos2(cx, hi));
      out.push(pos2(cx, lastv));
    }
    i = j;
  }
  out
}

/// Every strip of the tiles held, as a dashed warm line across the plot (eng.js `ceiling`): a
/// fixed limit, not lit; and its words over it.
fn ceiling(pen: &mut Pen, p: &Plot, s: &StripsNow, text: bool) {
  if s.held == 0 || !pen.on(&vis_set::CEILING) {
    return;
  }
  let y = p.y(s.all() as f64).round() + 0.5;
  let read = || Reading::of(format!("{} strips", group(s.all())), "every strip of the tiles held: the most a generation can step").against(format!("sixteen in each of {} tiles", group(s.held)));
  pen.mark(Rect::from_min_max(pos2(p.left(), y - 0.5), pos2(p.right(), y + 0.5)), read, |ink| ink.hline(p.left(), p.right(), y, Some((3.0, 3.0)), rgba(Ink::hot()), false));
  if text {
    let t = format!("every strip of the {} tiles held: {}", group(s.held), group(s.all()));
    // (at the right where the line is so high that the axis's name stands over it, clear of the newest
    // sample's ring)
    let ring = s.spans.last().map(|sp| p.x(sp.generation.max(1) as f64) - 10.0);
    let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
    let end = ring.filter(|&r| p.right() - w - 20.0 < r).map_or(p.right(), |r| r.min(p.right()));
    let (at, anchor) = if y - 5.0 - CAP_LINE < p.top() { (end, Anchor::End) } else { (p.left() + 6.0, Anchor::Start) };
    plot::text(pen, &t, at, y - 5.0, anchor, Ink::hot());
  }
}

/// The keys of Strips' series, as a row.
fn keys(pen: &Pen) -> Vec<(Color32, &'static str, Swatch)> {
  series().iter().enumerate().filter(|(k, _)| shown_series(pen, *k)).map(|(_, s)| (s.color, s.name, Swatch::Line)).collect()
}

/// `viseng.strips`: the strips plain cells step, a generation a sample, against the generations
/// run.
pub fn strips(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  if let Some(p) = got.data.downcast_ref::<crate::app::vis_paper::StripsPrinted>() {
    return super::paper::strips(pen, b, step, p);
  }
  let Some(d) = got.data.downcast_ref::<CellsData>() else { return };
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<CellsKept>()).map(|k| &*k.run);
  let s = StripsNow::of(d, log);
  let (x, y) = (b.min.x, b.min.y);
  // plain cells hold nothing, and have stepped nothing, or step no strips under this rule: the
  // reason alone
  if d.by_events || s.held == 0 && s.spans.is_empty() {
    let why = d.why.clone().unwrap_or_else(|| "plain cells hold no tile".into());
    pen.note(&format!("{why}: no strip is stepped"), x, y, b.width());
    return;
  }
  match step {
    0 => {
      let h = (b.height() - 4.0).max(34.0);
      let num = group(s.strips);
      let n = pen.bars_beside(&num, "strips stepped", 150.0, b.width(), (b.width() - 150.0).max(42.0));
      pen.read(&num, "strips stepped", x, y + h, 150.0);
      if n == 0 {
        return;
      }
      let (of, _) = bars(&s.spans, n, 1);
      let vals = strips_of(&of);
      let max = if s.held > 0 { s.all() as f64 } else { vals.iter().copied().fold(1.0, f64::max) };
      pen.meter(&vals, max, b.max.x - n as f32 * 3.0, y, n as f32 * 3.0, h, 3.0, 1.0, false, &|i| strips_reading(&of[i], s.all()));
    }
    crate::vis::DRAWN => drawn(pen, b, &s),
    1 => {
      let y = y + pen.read_top(&group(s.strips), &s.words(), b) - 34.0;
      let p = axes(pen, x, y + 44.0, b.width(), (b.max.y - y - 52.0).max(80.0), false, true, &s);
      p.axes(pen);
      let newest = lines(pen, &p, &s, &[0]);
      ceiling(pen, &p, &s, true);
      sparks(pen, &newest);
    }
    2 => {
      let ks = keys(pen);
      let kw = pen.keys_width(&ks);
      let y = y + pen.read_top(&group(s.strips), &s.words(), Rect::from_min_max(b.min, pos2(b.max.x - kw - 14.0, b.max.y))) - 34.0;
      pen.keys(&ks, b.max.x - kw, y + 34.0 - CAP_LINE);
      let ph = (b.max.y - y - 170.0).max(120.0);
      let p = axes(pen, x, y + 44.0, b.width(), ph, true, true, &s);
      p.axes(pen);
      let newest = lines(pen, &p, &s, &[2, 1, 0]);
      ceiling(pen, &p, &s, true);
      sparks(pen, &newest);
      // the last generations as bars under the chart, as wide as its plot
      let my = y + 44.0 + ph + 10.0;
      let mw = b.width() - 38.0;
      let n = (mw / 4.0).floor() as usize;
      let (of, words) = bars(&s.spans, n, 1);
      let vals = strips_of(&of);
      let max = if s.held > 0 { s.all() as f64 } else { vals.iter().copied().fold(1.0, f64::max) };
      pen.meter(&vals, max, x + 38.0, my, n as f32 * 4.0, 64.0, 4.0, 1.0, false, &|i| strips_reading(&of[i], s.all()));
      pen.cap(&format!("strips stepped, {words}"), x + 38.0, my + 64.0 + 4.0, Ink::ink2());
    }
    _ => strips_max(pen, b, &s, got, log),
  }
}

/// Strips as the main window's drawing has it (`ui/tools/mock_main.py`): the strips stepped, large,
/// with what they are of; their bars, a generation each, under it; and what the bars are.
fn drawn(pen: &mut Pen, b: Rect, s: &StripsNow) {
  let (x, y) = (b.min.x, b.min.y);
  // the number (`.k-big`: 50 on a line of 50) and its words twelve to its right, at its foot
  // (where they do not fit beside it: said shorter, and beside a number of the other panels' size)
  let num = group(s.strips);
  let (long, short) = match &s.why {
    Some(why) => (format!("stepped in this generation\n{why}"), format!("stepped\n{why}")),
    None => (format!("stepped in this generation, of {}\n{} of them changed", group(s.all()), group(s.changed)), format!("stepped, of {}\n{} changed", group(s.all()), group(s.changed))),
  };
  let set = |pen: &Pen, face: FaceId, words: &str| {
    let room = b.width() - pen.width(face, &num, 0.0) - 12.0;
    let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, words, room.max(40.0));
    let wide = lines.iter().map(|l| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, l)).fold(0.0, f32::max);
    (wide <= room).then_some((face, lines))
  };
  let forms = [(FaceId::Big, &long, 2), (FaceId::Big, &short, 2), (FaceId::Big, &short, 4), (FaceId::VisRead, &short, 4)];
  let (face, lines) = forms.iter().find_map(|&(f, w, most)| set(pen, f, w).filter(|q| q.1.len() <= most)).unwrap_or((FaceId::VisRead, Vec::new()));
  let nw = pen.width(face, &num, 0.0);
  let read = || {
    let mut r = strips_reading(&PlainSpan { from: s.generation.saturating_sub(1), generation: s.generation, ran: 1, strips: s.strips as f64, changed: s.changed as f64, tiles: s.tiles as f64, events: 0.0 }, s.all());
    r.value = one(&format!("{} strips stepped", group(s.strips))).into_owned();
    r
  };
  pen.mark(Rect::from_min_size(pos2(x, y), egui::vec2(nw, 50.0)), read, |ink| ink.num(face, &num, x, y, 50.0, rgba(Ink::ink()), 1.0));
  let lh = 12.5;
  let top = y + 50.0 - lines.len() as f32 * lh;
  for (k, l) in lines.iter().enumerate() {
    pen.line(FaceId::VisCap, FaceId::VisCapNum, l, x + nw + 12.0, top + k as f32 * lh, lh, rgba(Ink::ink2()), 1.0);
  }
  // the bars (`kit.meter`: 64 of them between 50 and 86 in from the stage's sides, 12 and 8 in from
  // its top and foot), on a stage eight under the number (`.k-stage`), as wide as the body and as
  // tall as the room leaves
  let (sw, sh) = (b.width(), (b.height() - 80.0).max(60.0));
  let sy = y + 50.0 + 8.0;
  let (x0, x1, y0, y1) = (x + 50.0, x + sw - 86.0, sy + 12.0, sy + sh - 8.0);
  let n = 64usize;
  let (of, what) = bars(&s.spans, n, 64);
  let vals = strips_of(&of);
  let top_v = vals.iter().copied().fold(0.0, f64::max).max(1.0);
  let pitch = (x1 - x0) / n as f32;
  let mut grid = rgba(Ink::chrome());
  grid[3] *= 0.28;
  pen.plain(Plain::Axis, |ink| {
    ink.hline(x0, x1, y0, Some((2.0, 4.0)), grid, false);
    ink.hline(x0, x1, y1, Some((2.0, 4.0)), grid, false);
  });
  plot::tag(pen, &super::race::brief(top_v.round() as u64), x0 - 8.0, y0 + 3.5, Anchor::End);
  plot::tag(pen, "0", x0 - 8.0, y1 + 3.5, Anchor::End);
  let start = n - vals.len().min(n);
  let high = |v: f64| ((y1 - y0) as f64 * v / top_v) as f32;
  pen.marks_framed(
    super::marks::Lattice::new(x0 + start as f32 * pitch, y0, pitch, y1 - y0, vals.len(), 1),
    &|i, _| Rect::from_min_max(pos2(x0 + (start + i) as f32 * pitch, y1 - high(vals[i])), pos2(x0 + (start + i + 1) as f32 * pitch - 1.5, y1)),
    &|_, _| None,
    &|i, _| Some(strips_reading(&of[i], s.all())),
    |ink| {
      for (i, &v) in vals.iter().enumerate() {
        let bh = high(v);
        let bx = x0 + (start + i) as f32 * pitch;
        if i + 1 == vals.len() {
          let l = ink.light.at(0.5);
          ink.fill(bx, y1 - bh, pitch - 1.5, bh, rgba(Ink::glow()), l);
        } else {
          let mut c = rgba(Ink::holo2());
          c[3] *= 0.8;
          ink.fill(bx, y1 - bh, pitch - 1.5, bh, c, 1.0);
        }
      }
    },
  );
  if let Some(&v) = vals.last() {
    // the newest value at the right of the bars, at its bar's height, in the glow's colour
    let base = y1 - ((y1 - y0) as f64 * v / top_v) as f32 + 4.0;
    pen.text_at(FaceId::VisCap12, FaceId::VisCap12, &super::race::brief(v.round() as u64), x1 + 10.0, base, false, Ink::glow());
  }
  // (what they are, from which generation to which where that fits)
  let wide = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &what) > b.width();
  pen.cap(if wide { what.split(", from ").next().unwrap_or(&what) } else { &what }, x, sy + sh, Ink::ink3());
}

/// Strips maximized (eng.js step 4): the numbers of this generation, of the run so far and of the
/// engine at the left, with the last generations in a table; the run's chart and the last 256
/// generations in the middle; the terms and where the data are read from at the right.
fn strips_max(pen: &mut Pen, b: Rect, s: &StripsNow, got: &Got, log: Option<&RunLog>) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let lw = parts.left.width();
  // the left: this generation, the run so far, the engine
  pen.part(super::Part::Left);
  let mut ly = y;
  ly += pen.h("This generation", x, ly, lw) + 5.0;
  let share = if s.all() > 0 { format!("{:.1} %", 100.0 * s.strips as f64 / s.all() as f64) } else { "0.0 %".into() };
  let now_rows = [
    ("generation", group(s.generation)),
    ("tiles held", group(s.held)),
    ("tiles stepped", group(s.tiles)),
    ("strips stepped", group(s.strips)),
    ("of every strip held", share),
    ("strips changed", group(s.changed)),
    ("cells stepped", group(s.strips * 256)),
  ];
  for (nm, v) in &now_rows {
    ly += pen.kv(nm, v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("The run so far", x, ly, lw) + 5.0;
  let ran: u64 = s.spans.iter().map(|p| p.ran).sum();
  let on_mean = s.spans.iter().map(|p| p.strips * p.ran as f64).sum::<f64>() / ran.max(1) as f64;
  let lo = s.spans.iter().map(|p| p.strips).fold(f64::INFINITY, f64::min);
  let hi = s.spans.iter().map(|p| p.strips).fold(0.0, f64::max);
  let fmt = |v: f64| if v.is_finite() { group(v.round() as u64) } else { "—".into() };
  for (nm, v) in [("strips a generation, mean", mean(on_mean)), ("fewest", fmt(lo)), ("most", fmt(hi)), ("generations plain cells ran", group(ran))] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("The engine", x, ly, lw) + 5.0;
  // plain cells' own time a generation, over the universe's life
  let plain = log.and_then(|l| l.points.last()).and_then(|p| p.plain).filter(|t| t.generations > 0);
  // (in ms: the words' face has no µ)
  let per = plain.map_or("—".to_string(), |t| format!("{:.3}", t.wall.as_secs_f64() * 1e3 / t.generations as f64));
  ly += pen.kv("a generation takes plain cells, mean", &per, plain.map(|_| "ms"), x, ly, lw) + 5.0;
  ly += pen.kv("this visual's data take", &format!("{:.3}", got.took * 1e3), Some("ms"), x, ly, lw) + 5.0;
  // the last generations, the newest first
  ly += 18.0;
  ly += pen.h("The last generations: what each stepped", x, ly, lw) + 8.0;
  let one = |v: f64, ran: u64| if ran == 1 { group(v.round() as u64) } else { mean(v) };
  let rows: Vec<Vec<Td>> = s
    .spans
    .iter()
    .rev()
    .take(super::table_rows(ly, parts.left.max.y, 0.0).min(14))
    .map(|p| {
      let g = if p.ran == 1 { group(p.generation) } else { format!("{}–{}", group(p.from + 1), group(p.generation)) };
      vec![Td::place(g), Td::num(one(p.tiles, p.ran)), Td::num(one(p.strips, p.ran)), Td::num(one(p.changed, p.ran))]
    })
    .collect();
  pen.table(&["generation", "tiles", "strips", "changed"], &rows, &[0], (x, ly, lw), &|_| None, &|r| strips_reading(&s.spans[s.spans.len() - 1 - r], s.all()));
  // the middle: the keys, the run's chart and the last 256 generations
  pen.part(super::Part::Middle);
  let mw = parts.mid.width().floor();
  let mx = parts.mid.min.x;
  let ks = keys(pen);
  pen.keys(&ks, mx, y);
  let note = axes_words(pen.opt(&vis_set::X_RUN) == 1, pen.opt(&vis_set::Y_STRIPS) == 1);
  let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note);
  pen.cap(note, mx + mw - nw, y, Ink::ink2());
  let room = (b.max.y - (y + CAP_LINE + 18.0) - 18.0).max(200.0);
  let (h1, h2) = ((room * 700.0 / 1080.0).floor(), (room * 380.0 / 1080.0).floor());
  let p = axes(pen, mx, y + CAP_LINE + 18.0, mw, h1, true, true, s);
  p.axes(pen);
  let mut newest = lines(pen, &p, s, &[2, 1, 0]);
  ceiling(pen, &p, s, true);
  // the last 256 generations, on a linear scale
  let qy = p.y0 + h1 + 18.0;
  let recent: Vec<&PlainSpan> = s.spans.iter().filter(|p| p.generation + 256 >= s.generation).collect();
  let vmax = recent.iter().map(|p| p.strips.max(p.changed).max(p.tiles)).fold(s.all() as f64, f64::max).max(10.0);
  let (top, tick) = nice(vmax);
  let ticks: Vec<f64> = (0..=((top / tick).round() as usize)).map(|k| k as f64 * tick).collect();
  let xt: Vec<f64> = (0..=8).map(|k| k as f64 * 32.0).collect();
  let words: Vec<String> = xt.iter().map(|&v| if v == 0.0 { "now − 256".into() } else if v == 256.0 { "now".into() } else { format!("−{}", 256 - v as u32) }).collect();
  let mut xa = Axis::linear(0.0, 256.0, xt).label("generations ago").fmt(Fmt::Words(words));
  xa.open = false;
  let words = ticks.iter().map(|&v| super::race::count_tick(v)).collect();
  let ya = Axis::linear(0.0, top, ticks).label("a generation, the last 256").fmt(Fmt::Words(words));
  let q = Plot::new(mx, qy, mw, h2, 38.0, 10.0, 16.0, 30.0, xa, ya);
  q.axes(pen);
  for (_, sr) in series().iter().enumerate().filter(|(k, _)| shown_series(pen, *k)).collect::<Vec<_>>() {
    let pts: Vec<Pos2> = recent.iter().map(|p| pos2(q.x(256.0 - (s.generation - p.generation) as f64), q.y((sr.of)(p)))).collect();
    let light = pen.light.at(sr.lit);
    pen.series(q.frame(), &pts, &|i| series_reading(recent[i], sr, s), |ink| ink.polyline(pts.clone(), 1.25, rgba(sr.color), light));
    newest.extend(pts.last());
  }
  sparks(pen, &newest);
  // the right: the terms, and where the data are read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let th = pen.terms(&[STRIP, TILE, HELD, CHANGED, GENERATION], rx, y, rw);
  let ry = y + th + 18.0;
  pen.read_from("Every held tile reports the strips its last generation stepped and those that changed (`Universe::cell_tiles`). The run so far is the engines' own count of what they did (`Universe::work`), read with every frame since the pattern was loaded.", rx, ry, rw);
}

/// A linear axis's top and its step for values up to `v`: six steps or so, each 1, 2 or 5 times a
/// power of ten.
pub fn nice(v: f64) -> (f64, f64) {
  let raw = v / 6.0;
  let p = 10f64.powf(raw.log10().floor());
  let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * p).find(|&s| s >= raw).unwrap_or(10.0 * p);
  ((v / step).ceil() * step, step)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn span(g: u64, ran: u64, strips: f64) -> PlainSpan {
    PlainSpan { from: g - ran, generation: g, ran, strips, changed: strips / 2.0, tiles: strips / 8.0, events: 0.0 }
  }

  #[test]
  fn bars_are_a_generation_each_where_the_run_has_them_so() {
    let spans: Vec<PlainSpan> = (1..=300).map(|g| span(g, 1, g as f64)).collect();
    let (v, w) = bars(&spans, 64, 1);
    let v = strips_of(&v);
    assert_eq!(v.len(), 64);
    assert_eq!(*v.last().unwrap(), 300.0);
    assert!(w.starts_with("a bar a generation, from 237 to 300"), "{w}");
    // every 4th where 64 bars of every 4th fit the run's single generations
    let (v, w) = bars(&spans, 64, 64);
    let v = strips_of(&v);
    assert_eq!(*v.last().unwrap(), 300.0);
    assert_eq!(v[62], 296.0);
    assert!(w.contains("every 4th"), "{w}");
    // a run of strides: a bar a frame
    let fast: Vec<PlainSpan> = (1..=10).map(|k| span(k * 100, 100, k as f64)).collect();
    let (v, w) = bars(&fast, 64, 64);
    assert_eq!(v.len(), 10);
    assert!(w.starts_with("a bar a frame"), "{w}");
  }

  #[test]
  fn a_linear_axis_ends_on_a_round_step() {
    assert_eq!(nice(1152.0), (1200.0, 200.0));
    assert_eq!(nice(10.0), (10.0, 2.0));
    assert_eq!(ordinal(64), "64th");
    assert_eq!(ordinal(2), "2nd");
    assert_eq!(decade_above(1152.0), 1e4);
    assert_eq!(decade_above(20_493.0), 1e5);
  }
}

// ---- viseng.work: every tile as a point, by its live cells and the strips the last generation stepped

/// A tile as Tiles plots it: its live cells, the strips the last generation stepped of it, whether
/// it stepped, its strips that changed, and its first cell.
#[derive(Clone, Copy, Debug)]
struct Pt {
  live: u32,
  strips: u32,
  stepped: bool,
  changed: u32,
  at: (i64, i64),
}

/// The tiles plain cells hold whose live cells were counted.
fn points(d: &CellsData) -> Vec<Pt> {
  d.tiles
    .iter()
    .zip(&d.live)
    .filter_map(|(t, l)| l.map(|live| Pt { live, strips: t.stepped.map_or(0, |s| (s.0 & 0xFFFF).count_ones()), stepped: t.stepped.is_some(), changed: t.stepped.map_or(0, |s| s.1.count_ones()), at: (t.x, t.y) }))
    .collect()
}

/// A tile's place in words: its column and row of tiles.
fn tile_words(at: (i64, i64)) -> String {
  format!("{}, {}", at.0.div_euclid(64), at.1.div_euclid(64))
}

/// The scatter of Tiles (eng.js `scatter`, the main window's `work`): a point a tile by its live
/// cells across and its strips stepped up, each joined by a fibre to the root of the tiles stepped
/// or of those asleep; the ring tile's fibre in the warm colour, a ring at its point and a spark.
struct Scatter {
  /// live cells at the right end, and the ticks across
  full: f64,
  xt: Vec<f64>,
  yt: Vec<f64>,
  names: bool,
  r: f32,
}

impl Scatter {
  #[allow(clippy::too_many_arguments, reason = "the tiles, and where their chart stands")]
  fn draw(&self, pen: &mut Pen, d: &CellsData, pts: &[Pt], x: f32, y: f32, w: f32, h: f32) {
    // (its settings: the fibres, the tiles asleep, how far the live cells' axis goes)
    let (fibres, asleep) = (pen.on(&vis_set::FIBRES), pen.on(&vis_set::ASLEEP));
    let shown: Vec<Pt> = if asleep { Vec::new() } else { pts.iter().filter(|p| p.stepped).copied().collect() };
    let pts = if asleep { pts } else { &shown[..] };
    let (full, xt) = match pen.opt(&vis_set::X_LIVE) {
      1 => {
        let (top, step) = nice(pts.iter().map(|p| p.live).max().unwrap_or(0).max(6) as f64);
        (top, (0..=((top / step).round() as usize)).map(|k| k as f64 * step).collect())
      }
      _ => (self.full, self.xt.clone()),
    };
    let (x0, x1, y0, y1, root_y) = (x + 30.0, x + w - 12.0, y + if self.names { 40.0 } else { 24.0 }, y + h - 48.0, y + h - 16.0);
    let bx = |p: f64| x0 + (x1 - x0) * (p / full) as f32;
    let by = |k: f64| y1 - (y1 - y0) * (k / 16.0) as f32;
    // the grid at the strips' ticks (from six left of the plot), the ticks of the live cells over it
    let mut grid = rgba(Ink::chrome());
    grid[3] *= 0.28;
    for &k in &self.yt {
      pen.plain(Plain::Axis, |ink| ink.hline(x0 - 6.0, x1, by(k), Some((2.0, 4.0)), grid, true));
      plot::text(pen, &format!("{k}"), x0 - 10.0, by(k) + 3.5, Anchor::End, Ink::ink3());
    }
    let mut tick = rgba(Ink::chrome());
    tick[3] *= 0.8;
    for &p in &xt {
      pen.plain(Plain::Axis, |ink| ink.vline(bx(p), y0 - 5.0, y0, None, tick, false));
      plot::text(pen, &group(p as u64), bx(p), y0 - 9.0, if p == full { Anchor::End } else { Anchor::Middle }, Ink::ink3());
    }
    if self.names {
      plot::tag(pen, "strips stepped, of 16", x, y + 10.0, Anchor::Start);
      let of = if full < 4096.0 { format!("live cells in the tile, up to {} of 4,096", group(full as u64)) } else { format!("live cells in the tile, of {}", group(full as u64)) };
      plot::tag(pen, &of, x1, y + 10.0, Anchor::End);
    }
    let points = |rx: f32, px: f32, py: f32| [pos2(rx, root_y), pos2(rx, root_y - 0.62 * (root_y - py)), pos2(px, py + 0.3 * (root_y - py)), pos2(px, py)];
    let fibre = |rx: f32, px: f32, py: f32| Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(points(rx, px, py), false, Color32::TRANSPARENT, Stroke::new(0.6, Color32::WHITE)));
    let kinds = [(Ink::eng("tiles"), "stepped", 0.3f32, true), (Ink::chrome2(), "asleep", 0.76, false)];
    let lit = pen.light.at(0.5);
    let peak = pen.light.at(1.0);
    let mut roots = [0.0f32; 2];
    for (k, &(colour, name, at, stepped)) in kinds.iter().enumerate().filter(|(_, k)| asleep || k.3) {
      let rx = x0 + (x1 - x0) * at;
      roots[k] = rx;
      let mine: Vec<&Pt> = pts.iter().filter(|p| p.stepped == stepped).collect();
      let light = if stepped { lit } else { 1.0 };
      let at: Vec<Pos2> = mine.iter().map(|p| pos2(bx(p.live as f64), by(p.strips as f64))).collect();
      let tile = |k: usize| Some(Thing::Tile(mine[k].at.0, mine[k].at.1));
      // the fibres (the drawing's `.k-c-fib`: 0.6 wide, at 0.34), then the points: each the tile it is of
      let mut c = rgba(colour);
      c[3] *= 0.34;
      let n = if fibres { mine.len().min(FIBRES_MOST) } else { 0 };
      pen.wires(n, &|k| points(rx, at[k].x, at[k].y), &tile, &|k| Some(tile_reading(mine[k])), |ink| ink.shape(Shape::Vec(at[..n].iter().map(|p| fibre(rx, p.x, p.y)).collect()), c, light));
      pen.points(&at, self.r, &tile, &|k| tile_reading(mine[k]), |ink| ink.discs(&at, self.r, rgba(colour), light));
      // the root, its kind: a ring of 9 in the second chrome at .75, a dot of 2.4 in the kind's colour
      let mut ring = rgba(Ink::chrome2());
      ring[3] *= 0.75;
      let read = || {
        let what = if stepped { "stepped in the last generation" } else { "asleep: the last generation left them out" };
        Reading::of(format!("{} tiles", group(mine.len() as u64)), what).against(format!("of the {} drawn", group(pts.len() as u64)))
      };
      pen.mark(Rect::from_center_size(pos2(rx, root_y), egui::vec2(18.0, 18.0)), read, |ink| {
        ink.shape(Shape::circle_stroke(pos2(rx, root_y), 9.0, Stroke::new(1.0, Color32::WHITE)), ring, 1.0);
        ink.disc(pos2(rx, root_y), 2.4, rgba(colour), if stepped { peak } else { 1.0 });
      });
      // its name and its count, at its left
      let n = mine.len();
      let count = format!(" {}", group(n as u64));
      let cw = pen.width(FaceId::VisCap, &count, 0.0);
      pen.text_at(FaceId::VisCap, FaceId::VisCap, &count, rx - 16.0, root_y + 4.0, true, Ink::ink3());
      pen.text_at(FaceId::VisCap12, FaceId::VisCap12, name, rx - 16.0 - cw, root_y + 4.0, true, if stepped { colour } else { Ink::ink2() });
    }
    // the tile read, its fibre in the focus's colour; the one picked, a frame at its point
    if let Some(p) = pen.lit.filter(|_| fibres).and_then(|t| pts.iter().find(|p| Thing::Tile(p.at.0, p.at.1) == t)) {
      let mut f = fibre(roots[if p.stepped { 0 } else { 1 }], bx(p.live as f64), by(p.strips as f64));
      if let Shape::CubicBezier(b) = &mut f {
        b.stroke = Stroke::new(1.5, Color32::WHITE).into();
      }
      pen.plain(Plain::Over, |ink| ink.shape(f, rgba(Ink::accent()), 1.0));
    }
    if let Some(p) = pts.iter().find(|p| pen.picks.has(Thing::Tile(p.at.0, p.at.1))) {
      pen.picked_frame(Rect::from_center_size(pos2(bx(p.live as f64), by(p.strips as f64)), egui::vec2(11.0, 11.0)));
    }
    // the ring tile: its fibre and a ring of 4.5 in the warm colour, lit, a spark at its point
    if let Some(p) = d.ring.and_then(|r| pts.iter().find(|p| p.at == r)) {
      let (px, py) = (bx(p.live as f64), by(p.strips as f64));
      let rx = roots[if p.stepped { 0 } else { 1 }];
      let mut f = fibre(rx, px, py);
      if let Shape::CubicBezier(b) = &mut f {
        b.stroke = Stroke::new(1.5, Color32::WHITE).into();
      }
      pen.plain(Plain::Over, |ink| {
        if fibres {
          ink.shape(f, rgba(Ink::hot()), lit);
        }
        ink.shape(Shape::circle_stroke(pos2(px, py), 4.5, Stroke::new(1.5, Color32::WHITE)), rgba(Ink::hot()), lit);
        ink.spark(px, py);
      });
    }
  }
}

/// A tile's place in the scatter: its live cells and its strips.
fn tile_reading(p: &Pt) -> Reading {
  let what = if p.stepped { format!("{} strips stepped, {} changed", p.strips, p.changed) } else { "asleep: no strip stepped".to_string() };
  Reading::of(format!("{} live cells", group(p.live as u64)), format!("tile {} · {what}", tile_words(p.at))).against("of its 4,096 cells and 16 strips")
}

/// The most fibres a kind draws: past this many tiles, their points alone (a fibre carries no
/// number; thousands of them are a fog).
const FIBRES_MOST: usize = 2048;

/// Which tile the ring is on: the cursor's (the pointer's), or the one Selection follows.
fn ring_words(d: &CellsData) -> &'static str {
  if d.ring.is_none() || d.ring_under {
    "under the cursor"
  } else {
    "shown in Selection"
  }
}

/// The ring tile's words (eng.js `under`).
fn under_words(d: &CellsData, pts: &[Pt]) -> Option<String> {
  let r = d.ring?;
  let p = pts.iter().find(|p| p.at == r)?;
  Some(format!("{}: tile {} · {} live cells · {} strips stepped", ring_words(d), tile_words(p.at), group(p.live as u64), p.strips))
}

/// `viseng.work`: every tile plain cells hold as a point, by its live cells across and by how many
/// of its sixteen strips the last generation stepped up.
pub fn work(pen: &mut Pen, b: Rect, step: usize, got: &Got, still: bool) {
  let Some(d) = got.data.downcast_ref::<CellsData>() else { return };
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<CellsKept>()).map(|k| &*k.run);
  let (x, y) = (b.min.x, b.min.y);
  if d.tiles.is_empty() {
    let why = d.why.clone().unwrap_or_else(|| "plain cells hold no tile".into());
    pen.note(&format!("{why}: no tile to draw"), x, y, b.width());
    return;
  }
  let pts = points(d);
  let held = d.tiles.len();
  let stepped = d.tiles.iter().filter(|t| t.stepped.is_some()).count();
  let left_out = held - pts.len();
  let fine = Scatter { full: 4096.0, xt: (0..=8).map(|k| k as f64 * 512.0).collect(), yt: vec![0.0, 4.0, 8.0, 12.0, 16.0], names: true, r: 1.8 };
  match step {
    0 => {
      let h = (b.height() - 4.0).max(34.0);
      let (num, words) = (group(stepped as u64), format!("of {} tiles stepped", group(held as u64)));
      let ww = 150f32.min(b.width() - pen.width(FaceId::VisRead, &num, 0.0) - 10.0);
      let n = pen.bars_beside(&num, &words, ww, b.width(), (b.width() - 150.0).max(42.0));
      pen.read(&num, &words, x, y + h, ww);
      if n == 0 {
        return;
      }
      let spans: Vec<PlainSpan> = log.map(|l| l.plain()).unwrap_or_default().into_iter().filter(|s| s.generation < d.generation).collect();
      let of = &spans[spans.len() - spans.len().min(n.saturating_sub(1))..];
      let mut vals: Vec<f64> = of.iter().map(|s| s.tiles).collect();
      vals.push(stepped as f64);
      pen.meter(&vals, held as f64, b.max.x - n as f32 * 3.0, y, n as f32 * 3.0, h, 3.0, 1.0, false, &|i| {
        let (v, when) = of.get(i).map_or((group(stepped as u64), format!("generation {}", group(d.generation))), |s| (span_count(s.tiles, s), span_words(s)));
        Reading::of(format!("{v} tiles stepped"), when).against(format!("of the {} held now", group(held as u64)))
      });
    }
    crate::vis::DRAWN => {
      // the main window's drawing: what the axes are, the ring's words in the warm colour, the scatter
      // on a stage eight under them (live cells across to 3,200 where every tile has fewer)
      pen.cap("live cells across · strips stepped up, of 16", x, y - 2.0, Ink::ink2());
      // (it has no foot: held still, this line says so, and from when)
      let ring = d.ring.map(|r| format!("the ring: tile {}", tile_words(r)));
      let words = match (ring, still) {
        (Some(r), false) => format!("{r}, {}", ring_words(d)),
        (None, false) => "no cursor: no tile is ringed".to_string(),
        (r, true) => r.into_iter().chain([format!("held at {}", group(d.generation))]).collect::<Vec<_>>().join(" · "),
      };
      pen.cap(&words, x, y - 2.0 + 12.5, Ink::hot());
      let most = pts.iter().map(|p| p.live).max().unwrap_or(0);
      let full = if most <= 3200 { 3200.0 } else { 4096.0 };
      let sc = Scatter { full, xt: (0..((full as usize).div_ceil(1000))).map(|k| k as f64 * 1000.0).collect(), yt: vec![0.0, 8.0, 16.0], names: false, r: 1.3 };
      // (no foot: the stage reaches 13 from the panel's foot, as drawn)
      let sy = y - 2.0 + 25.0 + 8.0;
      let sh = (b.max.y + CAP_LINE + 8.0 + 14.0 - 13.0 - sy).max(120.0);
      sc.draw(pen, d, &pts, x, sy, b.width(), sh);
    }
    1 => {
      let sc = Scatter { full: 4096.0, xt: (0..=4).map(|k| k as f64 * 1024.0).collect(), yt: vec![0.0, 8.0, 16.0], names: true, r: 1.3 };
      let h = b.height() - 22.0;
      sc.draw(pen, d, &pts, x, y, b.width(), h);
      let words = under_words(d, &pts).unwrap_or_else(|| left_words(held, left_out));
      pen.cap(&words, x, y + h + 6.0, Ink::ink3());
    }
    2 => {
      let h = b.height() - 26.0;
      fine.draw(pen, d, &pts, x, y, b.width(), h);
      let words = under_words(d, &pts).unwrap_or_else(|| left_words(held, left_out));
      pen.cap(&words, x, y + h + 8.0, Ink::ink2());
      let ring = format!("the tile {}", ring_words(d));
      let ks = [(Ink::hot(), ring.as_str(), Swatch::Ring)];
      let kw = pen.keys_width(&ks);
      pen.keys(&ks, b.max.x - kw, y + h + 8.0);
    }
    _ => work_max(pen, b, d, &pts, got),
  }
}

/// What a reading of Tiles says where no tile is ringed: how many tiles had their cells counted.
fn left_words(held: usize, left_out: usize) -> String {
  if left_out == 0 {
    "no cursor: no tile is ringed".into()
  } else {
    format!("the {} tiles nearest the view's middle of {} counted; the rest are not drawn", group((held - left_out) as u64), group(held as u64))
  }
}

/// Tiles maximized (eng.js step 4): this generation's counts, the ring tile's and the tiles that
/// stepped most at the left; the scatter at its largest in the middle; the terms at the right.
fn work_max(pen: &mut Pen, b: Rect, d: &CellsData, pts: &[Pt], got: &Got) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let lw = parts.left.width();
  pen.part(super::Part::Left);
  let stepped = d.tiles.iter().filter(|t| t.stepped.is_some()).count();
  let (_, strips, _) = d.stepped();
  let live: u64 = pts.iter().map(|p| p.live as u64).sum();
  let mut ly = y;
  ly += pen.h("This generation", x, ly, lw) + 5.0;
  let counted = if pts.len() < d.tiles.len() { format!("{} (of {} tiles counted)", group(live), group(pts.len() as u64)) } else { group(live) };
  for (nm, v) in [
    ("generation", group(d.generation)),
    ("tiles held", group(d.tiles.len() as u64)),
    ("tiles stepped", group(stepped as u64)),
    ("tiles asleep", group((d.tiles.len() - stepped) as u64)),
    ("strips stepped", group(strips)),
    ("live cells in the tiles held", counted),
  ] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h(if d.ring.is_none() || d.ring_under { "Under the cursor" } else { "Shown in Selection" }, x, ly, lw) + 5.0;
  let ring = d.ring.and_then(|r| pts.iter().find(|p| p.at == r));
  for (nm, v) in [
    ("tile", ring.map_or("—".into(), |p| tile_words(p.at))),
    ("live cells", ring.map_or("—".into(), |p| group(p.live as u64))),
    ("strips stepped", ring.map_or("—".into(), |p| format!("{} of 16", p.strips))),
  ] {
    ly += pen.kv(nm, &v, None, x, ly, lw) + 5.0;
  }
  ly += 10.0;
  ly += pen.h("The engine", x, ly, lw) + 5.0;
  ly += pen.kv("this visual's data take", &format!("{:.3}", got.took * 1e3), Some("ms"), x, ly, lw) + 5.0;
  ly += 18.0;
  ly += pen.h("The tiles that stepped most", x, ly, lw) + 8.0;
  let mut most: Vec<&Pt> = pts.iter().collect();
  most.sort_by(|a, b| b.strips.cmp(&a.strips).then(b.live.cmp(&a.live)));
  let most: Vec<&Pt> = most.into_iter().take(super::table_rows(ly, parts.left.max.y, 0.0).min(18)).collect();
  let on: Vec<usize> = d.ring.and_then(|r| most.iter().position(|p| p.at == r)).into_iter().collect();
  let rows: Vec<Vec<Td>> = most.iter().map(|p| vec![Td::place(tile_words(p.at)), Td::num(group(p.live as u64)), Td::num(p.strips.to_string()), Td::num(p.changed.to_string())]).collect();
  pen.table(&["tile", "live cells", "strips", "changed"], &rows, &on, (x, ly, lw), &|r| Some(Thing::Tile(most[r].at.0, most[r].at.1)), &|r| tile_reading(most[r]));
  // the middle: the scatter as tall as the room leaves for its keys
  pen.part(super::Part::Middle);
  let mw = parts.mid.width().floor();
  let mx = parts.mid.min.x;
  let h = (b.height() - 8.0 - CAP_LINE).floor();
  let sc = Scatter { full: 4096.0, xt: (0..=8).map(|k| k as f64 * 512.0).collect(), yt: vec![0.0, 4.0, 8.0, 12.0, 16.0], names: true, r: 3.0 };
  sc.draw(pen, d, pts, mx, y, mw, h);
  let ring = format!("the tile {}", ring_words(d));
  let mut ks = vec![(Ink::hot(), ring.as_str(), Swatch::Ring), (Ink::eng("tiles"), "a tile the generation stepped", Swatch::Dot)];
  if pen.on(&vis_set::ASLEEP) {
    ks.push((Ink::chrome2(), "a tile asleep", Swatch::Dot));
  }
  pen.keys(&ks, mx, y + h + 8.0);
  // the right: the terms, and where the data are read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let th = pen.terms(
    &[
      TILE,
      STRIP,
      HELD,
      ("Asleep", "A held tile the generation left out: none of its strips had to be stepped."),
      ("Fibre", "A line from a tile to the root of its kind, stepped or asleep: it carries no number, it shows at a glance how the tiles divide."),
    ],
    rx,
    y,
    rw,
  );
  let ry = y + th + 18.0;
  pen.read_from("The strips are each held tile's own report (`Universe::cell_tiles`); a tile's live cells are counted in its cells as the engine holds them, the tiles nearest the view's middle first.", rx, ry, rw);
}
