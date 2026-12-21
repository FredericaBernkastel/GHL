//! The engines at work, as visuals (ui/spec.html, Visuals: the engines at work), as their drawings
//! draw them (`ui/tools/vis/eng.js`): the strips plain cells step, every tile by its work, the
//! selection as a miniature.
//!
//! Their data are what the engine keeps of plain cells (`Universe::cell_tiles`, read at a frame's
//! cut) and the run as the app keeps it (`app::vis_eng::RunLog`: the engines' own counts, read with
//! every frame).

use egui::{epaint::Shape, pos2, Color32, Rect, Stroke};

use super::{
  net::Style,
  plot::{self, Anchor, Axis, Fmt, Plot},
  rgba, Pen, Swatch, Td, CAP_LINE,
};
use crate::{
  app::{
    values::group,
    vis_eng::{CellsData, CellsKept, PlainSpan, RunLog},
    visuals::Got,
  },
  compose::{chrome::FaceId, theme::Ink},
};

/// The terms of plain cells (eng.js `TERMS`).
pub const TILE: (&str, &str) = ("Tile", "A square of 64 × 64 cells. Plain cells keep the universe as the tiles that hold a live cell or lie beside one.");
pub const STRIP: (&str, &str) = ("Strip", "Four rows of a tile, 64 cells wide: sixteen strips a tile. A generation steps a strip only if it, or a strip beside it, changed in the generation before.");
pub const HELD: (&str, &str) = ("Held", "A tile the engine keeps in memory. A held tile none of whose strips has to be stepped sleeps.");
pub const CHANGED: (&str, &str) = ("Changed", "A strip whose cells after the generation differ from its cells before it.");
pub const GENERATION: (&str, &str) = ("Generation", "One application of the rule to every cell at once.");

/// A series of Strips (eng.js `SER`): its name, its colour, its light (0.5 lit, 1 the peak) and
/// its value in a span of the run.
struct Series {
  name: &'static str,
  color: Color32,
  lit: f32,
  of: fn(&PlainSpan) -> f64,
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
    StripsNow { held, tiles, strips, changed, spans, generation: d.generation }
  }
  /// Every strip of the tiles held: the most a generation can step.
  fn all(&self) -> u64 {
    self.held * 16
  }
  /// The reading's words (eng.js `reading`).
  fn words(&self) -> String {
    format!("strips stepped in this generation, of {}\n{} of them changed · {} of {} tiles stepped", group(self.all()), group(self.changed), self.tiles, self.held)
  }
}

/// The bars of a meter of `n`: the strips stepped, the newest last; a bar a generation where the
/// run has them one by one (every `every`th where that many fit `n`: `every` a power of two up to
/// `most`), else a bar a frame, the mean of its generations. With the words that say which, from
/// which generation to which.
fn bars(spans: &[PlainSpan], n: usize, most: u64) -> (Vec<f64>, String) {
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
    return (pick.iter().map(|s| s.strips).collect(), words);
  }
  let tail = &spans[spans.len().saturating_sub(n)..];
  let (a, b) = (tail.first().map_or(0, |s| s.from), tail.last().map_or(0, |s| s.generation));
  (tail.iter().map(|s| s.strips).collect(), format!("a bar a frame, the mean of its generations, from {} to {}", group(a), group(b)))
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

/// Strips' chart (eng.js `axes`): generations run against strips a generation, both logarithmic,
/// from 1 to the decade above the generation shown and above every strip held.
fn axes(x: f32, y: f32, w: f32, h: f32, full: bool, label: bool, s: &StripsNow) -> Plot {
  let xmax = decade_above(s.generation as f64).max(100.0);
  let vmax = s.spans.iter().map(|p| p.strips.max(p.tiles)).fold(s.all() as f64, f64::max);
  let ymax = decade_above(vmax);
  let mut xa = Axis::decades(1.0, xmax, full).label("generations run");
  let mut ya = Axis::decades(1.0, ymax, full);
  if label {
    ya = ya.label("a generation");
  }
  xa.fmt = Fmt::Ten;
  ya.fmt = Fmt::Ten;
  Plot::new(x, y, w, h, 38.0, 10.0, if label { 16.0 } else { 6.0 }, 30.0, xa, ya)
}

/// The lines of the run so far against a plot (eng.js `lines`): each series its lowest and highest
/// value in every pixel column, broken where plain cells did not run; lit, the strips that changed
/// at the peak; a ring at the newest sample, and a spark in it.
fn lines(pen: &mut Pen, p: &Plot, s: &StripsNow, which: &[usize], shapes: &mut Vec<Shape>, styles: &mut Vec<Style>, sparks: &mut Vec<(f32, f32)>) {
  let all = series();
  for &k in which {
    let sr = &all[k];
    let light = pen.light.factor(sr.lit, false, 0.0);
    let mut run: Vec<(f32, f32)> = Vec::new();
    let mut last_gen = None;
    let flush = |run: &mut Vec<(f32, f32)>, shapes: &mut Vec<Shape>, styles: &mut Vec<Style>| {
      if run.len() >= 2 {
        plot::polyline(shapes, styles, columns(run), 1.0, rgba(sr.color), light);
      }
      run.clear();
    };
    // (a span of many generations is their mean: a level run across them, a step to the next)
    for sp in &s.spans {
      if last_gen.is_some_and(|g| g != sp.from) {
        flush(&mut run, shapes, styles);
      }
      let v = p.y((sr.of)(sp).max(1.0));
      run.push((p.x((sp.from + 1).max(1) as f64), v));
      if sp.generation > sp.from + 1 {
        run.push((p.x(sp.generation as f64), v));
      }
      last_gen = Some(sp.generation);
    }
    flush(&mut run, shapes, styles);
    if let Some(sp) = s.spans.last() {
      let (cx, cy) = (p.x(sp.generation.max(1) as f64), p.y((sr.of)(sp).max(1.0)));
      shapes.push(Shape::circle_stroke(pos2(cx, cy), 3.5, Stroke::new(1.5, Color32::WHITE)));
      styles.push((rgba(Ink::hot()), pen.light.factor(0.5, false, 0.0)));
      sparks.push((cx, cy));
    }
  }
}

/// Points along x as the lowest and the highest value of every pixel column they fall in, in
/// their order (`V.hull`): a long series costs a few points a column.
pub(super) fn columns(pts: &[(f32, f32)]) -> Vec<egui::Pos2> {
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
  if s.held == 0 {
    return;
  }
  let y = p.y(s.all() as f64).round() + 0.5;
  plot::hline(pen, p.left(), p.right(), y, Some((3.0, 3.0)), rgba(Ink::hot()), false);
  if text {
    let t = format!("every strip of the {} tiles held: {}", s.held, group(s.all()));
    plot::text(pen, &t, p.left() + 6.0, y - 5.0, Anchor::Start, Ink::hot());
  }
}

/// The keys of Strips' series, as a row.
fn keys() -> Vec<(Color32, &'static str, Swatch)> {
  series().iter().map(|s| (s.color, s.name, Swatch::Line)).collect()
}

/// The key of a chart's vector marks: its frame, and what it draws.
fn key_of(p: &Plot, what: &str, s: &StripsNow) -> String {
  format!("strips {what} {:.0},{:.0},{:.0},{:.0} {} {} {}", p.x0, p.y0, p.w, p.h, s.generation, s.spans.len(), s.held)
}

/// `viseng.strips`: the strips plain cells step, a generation a sample, against the generations
/// run.
pub fn strips(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<CellsData>() else { return };
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<CellsKept>()).map(|k| &*k.run);
  let s = StripsNow::of(d, log);
  let (x, y) = (b.min.x, b.min.y);
  // plain cells hold nothing, and have stepped nothing: the reason alone
  if s.held == 0 && s.spans.is_empty() {
    let why = d.why.clone().unwrap_or_else(|| "plain cells hold no tile".into());
    pen.note(&format!("{why}: no strip is stepped"), x, y, b.width());
    return;
  }
  match step {
    0 => {
      let h = (b.height() - 4.0).max(34.0);
      let mw = (b.width() - 150.0).max(42.0);
      let n = (mw / 3.0).floor() as usize;
      let num = group(s.strips);
      pen.read(&num, "strips stepped", x, y + h, 150.0);
      let (vals, _) = bars(&s.spans, n, 1);
      let max = if s.held > 0 { s.all() as f64 } else { vals.iter().copied().fold(1.0, f64::max) };
      pen.meter(&vals, max, b.max.x - n as f32 * 3.0, y + h - (b.height() - 4.0).max(34.0), n as f32 * 3.0, (b.height() - 4.0).max(34.0), 3.0, 1.0, false);
    }
    crate::vis::DRAWN => drawn(pen, b, &s),
    1 => {
      let (mut shapes, mut styles, mut sparks) = (Vec::new(), Vec::new(), Vec::new());
      pen.read(&group(s.strips), &s.words(), x, y + 34.0, f32::INFINITY);
      let p = axes(x, y + 44.0, b.width(), (b.height() - 52.0).max(80.0), false, true, &s);
      p.axes(pen);
      lines(pen, &p, &s, &[0], &mut shapes, &mut styles, &mut sparks);
      ceiling(pen, &p, &s, true);
      pen.shapes(&key_of(&p, "1", &s), shapes, styles);
      for (cx, cy) in sparks {
        pen.spark(cx, cy);
      }
    }
    2 => {
      let (mut shapes, mut styles, mut sparks) = (Vec::new(), Vec::new(), Vec::new());
      pen.read(&group(s.strips), &s.words(), x, y + 34.0, f32::INFINITY);
      let ks = keys();
      let kw = pen.keys_width(&ks);
      pen.keys(&ks, b.max.x - kw, y + 34.0 - CAP_LINE);
      let ph = (b.height() - 170.0).max(120.0);
      let p = axes(x, y + 44.0, b.width(), ph, true, true, &s);
      p.axes(pen);
      lines(pen, &p, &s, &[2, 1, 0], &mut shapes, &mut styles, &mut sparks);
      ceiling(pen, &p, &s, true);
      pen.shapes(&key_of(&p, "2", &s), shapes, styles);
      for (cx, cy) in sparks {
        pen.spark(cx, cy);
      }
      // the last generations as bars under the chart, as wide as its plot
      let my = y + 44.0 + ph + 10.0;
      let mw = b.width() - 38.0;
      let n = (mw / 4.0).floor() as usize;
      let (vals, words) = bars(&s.spans, n, 1);
      let max = if s.held > 0 { s.all() as f64 } else { vals.iter().copied().fold(1.0, f64::max) };
      pen.meter(&vals, max, x + 38.0, my, n as f32 * 4.0, 64.0, 4.0, 1.0, false);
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
  let num = group(s.strips);
  let nw = pen.num(FaceId::Big, &num, x, y, 50.0, rgba(Ink::ink()), 1.0);
  let words = format!("stepped in this generation, of {}\n{} of them changed", group(s.all()), group(s.changed));
  let lh = 12.5;
  let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &words, f32::INFINITY);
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
  let (vals, what) = bars(&s.spans, n, 64);
  let top_v = vals.iter().copied().fold(0.0, f64::max).max(1.0);
  let pitch = (x1 - x0) / n as f32;
  let mut grid = rgba(Ink::chrome());
  grid[3] *= 0.28;
  plot::hline(pen, x0, x1, y0, Some((2.0, 4.0)), grid, false);
  plot::hline(pen, x0, x1, y1, Some((2.0, 4.0)), grid, false);
  plot::tag(pen, &group(top_v.round() as u64), x0 - 8.0, y0 + 3.5, Anchor::End);
  plot::tag(pen, "0", x0 - 8.0, y1 + 3.5, Anchor::End);
  let start = n - vals.len().min(n);
  for (i, &v) in vals.iter().enumerate() {
    let bh = ((y1 - y0) as f64 * v / top_v) as f32;
    let bx = x0 + (start + i) as f32 * pitch;
    if i + 1 == vals.len() {
      let l = pen.light.factor(0.5, false, 0.0);
      pen.fill(bx, y1 - bh, pitch - 1.5, bh, rgba(Ink::glow()), l);
    } else {
      let mut c = rgba(Ink::holo2());
      c[3] *= 0.8;
      pen.fill(bx, y1 - bh, pitch - 1.5, bh, c, 1.0);
    }
  }
  if let Some(&v) = vals.last() {
    // the newest value at the right of the bars, at its bar's height, in the glow's colour
    let base = y1 - ((y1 - y0) as f64 * v / top_v) as f32 + 4.0;
    pen.text_at(FaceId::VisCap12, FaceId::VisCap12, &group(v.round() as u64), x1 + 10.0, base, false, Ink::glow());
  }
  pen.cap(&format!("{what}"), x, sy + sh, Ink::ink3());
}

/// Strips maximized (eng.js step 4): the numbers of this generation, of the run so far and of the
/// engine at the left, with the last generations in a table; the run's chart and the last 256
/// generations in the middle; the terms and where the data are read from at the right.
fn strips_max(pen: &mut Pen, b: Rect, s: &StripsNow, got: &Got, log: Option<&RunLog>) {
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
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
  let mean = s.spans.iter().map(|p| p.strips * p.ran as f64).sum::<f64>() / ran.max(1) as f64;
  let lo = s.spans.iter().map(|p| p.strips).fold(f64::INFINITY, f64::min);
  let hi = s.spans.iter().map(|p| p.strips).fold(0.0, f64::max);
  let fmt = |v: f64| if v.is_finite() { group(v.round() as u64) } else { "—".into() };
  for (nm, v) in [("strips a generation, mean", format!("{mean:.1}")), ("fewest", fmt(lo)), ("most", fmt(hi)), ("generations plain cells ran", group(ran))] {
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
  let one = |v: f64, ran: u64| if ran == 1 { group(v.round() as u64) } else { format!("{v:.1}") };
  let rows: Vec<Vec<Td>> = s
    .spans
    .iter()
    .rev()
    .take(14)
    .map(|p| {
      let g = if p.ran == 1 { group(p.generation) } else { format!("{}–{}", group(p.from + 1), group(p.generation)) };
      vec![Td::num(g), Td::num(one(p.tiles, p.ran)), Td::num(one(p.strips, p.ran)), Td::num(one(p.changed, p.ran))]
    })
    .collect();
  let on = rows.first().map(|_| 0);
  pen.table_on(&["generation", "tiles", "strips", "changed"], &rows, on, x, ly, lw);
  // the middle: the keys, the run's chart and the last 256 generations
  pen.part(super::Part::Middle);
  let mw = parts.mid.width().floor();
  let mx = parts.mid.min.x;
  let ks = keys();
  pen.keys(&ks, mx, y);
  let note = "both axes logarithmic: a decade a step, the lines between at 2 to 9";
  let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note);
  pen.cap(note, mx + mw - nw, y, Ink::ink2());
  let room = (b.max.y - (y + CAP_LINE + 18.0) - 18.0).max(200.0);
  let (h1, h2) = ((room * 700.0 / 1080.0).floor(), (room * 380.0 / 1080.0).floor());
  let (mut shapes, mut styles, mut sparks) = (Vec::new(), Vec::new(), Vec::new());
  let p = axes(mx, y + CAP_LINE + 18.0, mw, h1, true, true, s);
  p.axes(pen);
  lines(pen, &p, s, &[2, 1, 0], &mut shapes, &mut styles, &mut sparks);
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
  let ya = Axis::linear(0.0, top, ticks).label("a generation, the last 256");
  let q = Plot::new(mx, qy, mw, h2, 38.0, 10.0, 16.0, 30.0, xa, ya);
  q.axes(pen);
  for (k, sr) in series().iter().enumerate() {
    let pts: Vec<egui::Pos2> = recent.iter().map(|p| pos2(q.x(256.0 - (s.generation - p.generation) as f64), q.y((sr.of)(p)))).collect();
    let light = pen.light.factor(sr.lit, false, 0.0);
    plot::polyline(&mut shapes, &mut styles, pts.clone(), 1.25, rgba(sr.color), light);
    if let Some(l) = pts.last() {
      sparks.push((l.x, l.y));
    }
    let _ = k;
  }
  pen.shapes(&format!("{} {}", key_of(&p, "4", s), key_of(&q, "4q", s)), shapes, styles);
  for (cx, cy) in sparks {
    pen.spark(cx, cy);
  }
  // the right: the terms, and where the data are read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let th = pen.terms(&[STRIP, TILE, HELD, CHANGED, GENERATION], rx, y, rw);
  let ry = y + th + 18.0;
  let hy = ry + pen.h("Read from", rx, ry, rw) + 8.0;
  pen.para(
    "Every held tile reports the strips its last generation stepped and those that changed (`Universe::cell_tiles`). The run so far is the engines' own count of what they did (`Universe::work`), read with every frame since the pattern was loaded.",
    rx,
    hy,
    rw,
  );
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
    assert_eq!(v.len(), 64);
    assert_eq!(*v.last().unwrap(), 300.0);
    assert!(w.starts_with("a bar a generation, from 237 to 300"), "{w}");
    // every 4th where 64 bars of every 4th fit the run's single generations
    let (v, w) = bars(&spans, 64, 64);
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
  fn draw(&self, pen: &mut Pen, d: &CellsData, pts: &[Pt], x: f32, y: f32, w: f32, h: f32, key: &str) {
    let (x0, x1, y0, y1, root_y) = (x + 30.0, x + w - 12.0, y + if self.names { 40.0 } else { 24.0 }, y + h - 48.0, y + h - 16.0);
    let bx = |p: f64| x0 + (x1 - x0) * (p / self.full) as f32;
    let by = |k: f64| y1 - (y1 - y0) * (k / 16.0) as f32;
    // the grid at the strips' ticks (from six left of the plot), the ticks of the live cells over it
    let mut grid = rgba(Ink::chrome());
    grid[3] *= 0.28;
    for &k in &self.yt {
      plot::hline(pen, x0 - 6.0, x1, by(k), Some((2.0, 4.0)), grid, true);
      plot::text(pen, &format!("{k}"), x0 - 10.0, by(k) + 3.5, Anchor::End, Ink::ink3());
    }
    let mut tick = rgba(Ink::chrome());
    tick[3] *= 0.8;
    for &p in &self.xt {
      plot::vline(pen, bx(p), y0 - 5.0, y0, None, tick, false);
      plot::text(pen, &group(p as u64), bx(p), y0 - 9.0, if p == self.full { Anchor::End } else { Anchor::Middle }, Ink::ink3());
    }
    if self.names {
      plot::tag(pen, "strips stepped, of 16", x, y + 10.0, Anchor::Start);
      plot::tag(pen, &format!("live cells in the tile, of {}", group(self.full as u64)), x1, y + 10.0, Anchor::End);
    }
    let fibre = |rx: f32, px: f32, py: f32| {
      let pts = [pos2(rx, root_y), pos2(rx, root_y - 0.62 * (root_y - py)), pos2(px, py + 0.3 * (root_y - py)), pos2(px, py)];
      Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(0.6, Color32::WHITE)))
    };
    let (mut shapes, mut styles): (Vec<Shape>, Vec<Style>) = (Vec::new(), Vec::new());
    let kinds = [(Ink::eng("tiles"), "stepped", 0.3f32, true), (Ink::chrome2(), "asleep", 0.76, false)];
    let lit = pen.light.factor(0.5, false, 0.0);
    let peak = pen.light.factor(1.0, false, 0.0);
    let mut roots = [0.0f32; 2];
    for (k, &(colour, name, at, stepped)) in kinds.iter().enumerate() {
      let rx = x0 + (x1 - x0) * at;
      roots[k] = rx;
      let mine: Vec<&Pt> = pts.iter().filter(|p| p.stepped == stepped).collect();
      let light = if stepped { lit } else { 1.0 };
      // the fibres (the drawing's `.k-c-fib`: 0.6 wide, at 0.34), then the points
      let mut c = rgba(colour);
      c[3] *= 0.34;
      shapes.push(Shape::Vec(mine.iter().take(FIBRES_MOST).map(|p| fibre(rx, bx(p.live as f64), by(p.strips as f64))).collect()));
      styles.push((c, light));
      shapes.push(Shape::Vec(mine.iter().map(|p| Shape::circle_filled(pos2(bx(p.live as f64), by(p.strips as f64)), self.r, Color32::WHITE)).collect()));
      styles.push((rgba(colour), light));
      // the root: a ring of 9 in the second chrome at .75, a dot of 2.4 in the kind's colour
      let mut ring = rgba(Ink::chrome2());
      ring[3] *= 0.75;
      shapes.push(Shape::circle_stroke(pos2(rx, root_y), 9.0, Stroke::new(1.0, Color32::WHITE)));
      styles.push((ring, 1.0));
      shapes.push(Shape::circle_filled(pos2(rx, root_y), 2.4, Color32::WHITE));
      styles.push((rgba(colour), if stepped { peak } else { 1.0 }));
      // its name and its count, at its left
      let n = mine.len();
      let count = format!(" {n}");
      let cw = pen.width(FaceId::VisCap, &count, 0.0);
      pen.text_at(FaceId::VisCap, FaceId::VisCap, &count, rx - 16.0, root_y + 4.0, true, Ink::ink3());
      pen.text_at(FaceId::VisCap12, FaceId::VisCap12, name, rx - 16.0 - cw, root_y + 4.0, true, if stepped { colour } else { Ink::ink2() });
    }
    // the ring tile: its fibre and a ring of 4.5 in the warm colour, lit, a spark at its point
    let mut spark = None;
    if let Some(p) = d.ring.and_then(|r| pts.iter().find(|p| p.at == r)) {
      let (px, py) = (bx(p.live as f64), by(p.strips as f64));
      let rx = roots[if p.stepped { 0 } else { 1 }];
      let mut f = fibre(rx, px, py);
      if let Shape::CubicBezier(b) = &mut f {
        b.stroke = Stroke::new(1.5, Color32::WHITE).into();
      }
      shapes.push(f);
      styles.push((rgba(Ink::hot()), lit));
      shapes.push(Shape::circle_stroke(pos2(px, py), 4.5, Stroke::new(1.5, Color32::WHITE)));
      styles.push((rgba(Ink::hot()), lit));
      spark = Some((px, py));
    }
    pen.shapes(key, shapes, styles);
    if let Some((px, py)) = spark {
      pen.spark(px, py);
    }
  }
}

/// The most fibres a kind draws: past this many tiles, their points alone (a fibre carries no
/// number; thousands of them are a fog).
const FIBRES_MOST: usize = 2048;

/// The ring tile's words (eng.js `under`).
fn under_words(d: &CellsData, pts: &[Pt]) -> Option<String> {
  let r = d.ring?;
  let p = pts.iter().find(|p| p.at == r)?;
  Some(format!("under the cursor: tile {}, {} live cells, {} strips stepped", tile_words(p.at), group(p.live as u64), p.strips))
}

/// The key of Tiles' vector marks: their frame and the data they are of.
fn work_key(d: &CellsData, x: f32, y: f32, w: f32, h: f32, what: &str) -> String {
  format!("work {what} {x:.0},{y:.0},{w:.0},{h:.0} {} {} {:?} {}", d.generation, d.tiles.len(), d.ring, d.live.iter().flatten().count())
}

/// `viseng.work`: every tile plain cells hold as a point, by its live cells across and by how many
/// of its sixteen strips the last generation stepped up.
pub fn work(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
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
      let mw = (b.width() - 150.0).max(42.0);
      let n = (mw / 3.0).floor() as usize;
      pen.read(&stepped.to_string(), &format!("of {held} tiles stepped"), x, y + h, 150.0);
      let spans: Vec<PlainSpan> = log.map(|l| l.plain()).unwrap_or_default().into_iter().filter(|s| s.generation < d.generation).collect();
      let mut vals: Vec<f64> = spans.iter().rev().take(n.saturating_sub(1)).map(|s| s.tiles).collect::<Vec<_>>().into_iter().rev().collect();
      vals.push(stepped as f64);
      pen.meter(&vals, held as f64, b.max.x - n as f32 * 3.0, y, n as f32 * 3.0, h, 3.0, 1.0, false);
    }
    crate::vis::DRAWN => {
      // the main window's drawing: what the axes are, the ring's words in the warm colour, the scatter
      // on a stage eight under them (live cells across to 3,200 where every tile has fewer)
      pen.cap("live cells across · strips stepped up, of 16", x, y - 2.0, Ink::ink2());
      let words = d.ring.map_or_else(|| "no cursor: no tile is ringed".to_string(), |r| format!("the ring: tile {}, under the cursor", tile_words(r)));
      pen.cap(&words, x, y - 2.0 + 12.5, Ink::hot());
      let most = pts.iter().map(|p| p.live).max().unwrap_or(0);
      let full = if most <= 3200 { 3200.0 } else { 4096.0 };
      let sc = Scatter { full, xt: (0..((full as usize).div_ceil(1000))).map(|k| k as f64 * 1000.0).collect(), yt: vec![0.0, 8.0, 16.0], names: false, r: 1.3 };
      // (no foot: the stage reaches 13 from the panel's foot, as drawn)
      let sy = y - 2.0 + 25.0 + 8.0;
      let sh = (b.max.y + CAP_LINE + 8.0 + 14.0 - 13.0 - sy).max(120.0);
      sc.draw(pen, d, &pts, x, sy, b.width(), sh, &work_key(d, x, sy, b.width(), sh, "drawn"));
    }
    1 => {
      let sc = Scatter { full: 4096.0, xt: (0..=4).map(|k| k as f64 * 1024.0).collect(), yt: vec![0.0, 8.0, 16.0], names: true, r: 1.3 };
      let h = b.height() - 22.0;
      sc.draw(pen, d, &pts, x, y, b.width(), h, &work_key(d, x, y, b.width(), h, "1"));
      let words = under_words(d, &pts).unwrap_or_else(|| left_words(held, left_out));
      pen.cap(&words, x, y + h + 6.0, Ink::ink3());
    }
    2 => {
      let h = b.height() - 26.0;
      fine.draw(pen, d, &pts, x, y, b.width(), h, &work_key(d, x, y, b.width(), h, "2"));
      let words = under_words(d, &pts).unwrap_or_else(|| left_words(held, left_out));
      pen.cap(&words, x, y + h + 8.0, Ink::ink2());
      let ks = [(Ink::hot(), "the tile under the cursor", Swatch::Ring)];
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
    format!("the {} tiles nearest the view's middle of {held} counted; the rest are not drawn", group((held - left_out) as u64))
  }
}

/// Tiles maximized (eng.js step 4): this generation's counts, the ring tile's and the tiles that
/// stepped most at the left; the scatter at its largest in the middle; the terms at the right.
fn work_max(pen: &mut Pen, b: Rect, d: &CellsData, pts: &[Pt], got: &Got) {
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let lw = parts.left.width();
  pen.part(super::Part::Left);
  let stepped = d.tiles.iter().filter(|t| t.stepped.is_some()).count();
  let (_, strips, _) = d.stepped();
  let live: u64 = pts.iter().map(|p| p.live as u64).sum();
  let mut ly = y;
  ly += pen.h("This generation", x, ly, lw) + 5.0;
  let counted = if pts.len() < d.tiles.len() { format!("{} (of {} tiles counted)", group(live), pts.len()) } else { group(live) };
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
  ly += pen.h("Under the cursor", x, ly, lw) + 5.0;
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
  let most: Vec<&Pt> = most.into_iter().take(18).collect();
  let on = d.ring.and_then(|r| most.iter().position(|p| p.at == r));
  let rows: Vec<Vec<Td>> = most.iter().map(|p| vec![Td::num(tile_words(p.at)), Td::num(group(p.live as u64)), Td::num(p.strips.to_string()), Td::num(p.changed.to_string())]).collect();
  pen.table_on(&["tile", "live cells", "strips", "changed"], &rows, on, x, ly, lw);
  // the middle: the scatter as tall as the room leaves for its keys
  pen.part(super::Part::Middle);
  let mw = parts.mid.width().floor();
  let mx = parts.mid.min.x;
  let h = (b.height() - 8.0 - CAP_LINE).floor();
  let sc = Scatter { full: 4096.0, xt: (0..=8).map(|k| k as f64 * 512.0).collect(), yt: vec![0.0, 4.0, 8.0, 12.0, 16.0], names: true, r: 3.0 };
  sc.draw(pen, d, pts, mx, y, mw, h, &work_key(d, mx, y, mw, h, "4"));
  let ks = [(Ink::hot(), "the tile under the cursor", Swatch::Ring), (Ink::eng("tiles"), "a tile the generation stepped", Swatch::Dot), (Ink::chrome2(), "a tile asleep", Swatch::Dot)];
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
  let hy = ry + pen.h("Read from", rx, ry, rw) + 8.0;
  pen.para("The strips are each held tile's own report (`Universe::cell_tiles`); a tile's live cells are counted in its cells as the engine holds them, the tiles nearest the view's middle first.", rx, hy, rw);
}
