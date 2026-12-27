//! The paper's cases against Golly (`visres.suite`, `visres.xl-ratio`, `visres.xl-rate`), from its logs
//! as the program ships them (`crate::results`), with what is measured here among them: this run as a
//! mark that moves (`visres.here`), and the patterns timed on this machine (`visres.again`).
//!
//! The marks are the paper's: a ring for the CPU alone and a dot with the GPU in the race, joined where
//! they differ, coloured by the engine that finished first and shaped by the kind of rule. A case is one
//! thing in all of them: the case read or picked in one is marked in the others.

use egui::{epaint::Shape, pos2, vec2, Color32, Pos2, Rect, Stroke};

use super::{
  lengths::{decades_of, time_tick},
  marks::{Reading, Thing},
  of,
  plot::{self, raised, Anchor, Axis, Fmt, Plot},
  race::time_words,
  rgba, Datum, FaceId, Got, KvRow, Pen, Plain, CAP_LINE,
};
use crate::app::{
  values::group,
  vis_results::{Here, HereData, LogData, Measured, Phase, Was},
};
use crate::compose::theme::Ink;
use crate::results::{case, outcome, results, xl_id, Case, First, Kind, Log, With};
use crate::vis_set::{self, Decl};

const BENCH_XL: (&str, &str) =
  ("bench-xl", "The paper's widest comparison: every pattern known to its authors under every rule of theirs, each for 65,536 generations or more, in GHL and in Golly 5.1.");
const SUITE_TERM: (&str, &str) =
  ("The suite", "The paper's 56 chosen cases: patterns of von Neumann's family and of Life, and random soups, each for the run length it is known by.");
const AT_ITS_BEST: (&str, &str) = ("Golly at its best", "Each of Golly's algorithms that accepts the rule, at two steps; the fastest of them is what GHL is measured against.");
const FINISHED_FIRST: (&str, &str) = ("Finished first", "GHL races its engines from one state; the one that finished the run is the mark's colour.");
const UPDATES: (&str, &str) = (
  "Cell-updates",
  "The cells of the pattern's box as it is loaded, times the generations run: what stepping every cell of the box would have taken. The recursion leaps over most of them.",
);
const THIS_RUN: (&str, &str) =
  ("This run", "The universe on screen since it was opened or taken back to its start: its generations over the time its strides took, pauses left out.");
const TIMED_HERE: (&str, &str) = ("Timed here", "This pattern run 65,536 generations on a copy, with the CPU alone and with the GPU in the race, as the benchmark did: by the command “Time this pattern as the benchmark does”.");

/// How many times faster, as the paper prints it: `0.97`, `1.25`, `3.5`, `14`, `2,042`.
pub fn ratio_words(x: f64) -> String {
  if x < 1.995 {
    format!("{x:.2}")
  } else if x < 9.95 {
    format!("{x:.1}")
  } else {
    group(x.round() as u64)
  }
}

/// A rate as the numbers' face writes it beside words: `2.2 × 10¹¹`, in full below a million.
pub fn rate_words(v: f64) -> String {
  if !v.is_finite() || v <= 0.0 {
    return "–".into();
  }
  if v < 1e6 {
    return group(v.round() as u64);
  }
  let e = v.log10().floor() as i32;
  let m = v / 10f64.powi(e);
  let (m, e) = if (m * 10.0).round() >= 100.0 { (1.0, e + 1) } else { (m, e) };
  format!("{m:.1} × 10{}", raised(e))
}

/// Golly's configuration as the logs name it (`HashLife 2^16`), its step as a power.
fn config_words(c: &str) -> String {
  match c.split_once("2^") {
    Some((a, k)) => format!("{a}2{}", k.trim().parse().map(raised).unwrap_or_default()),
    None => c.to_string(),
  }
}

fn colour(f: First) -> Color32 {
  Ink::eng(f.colour())
}

/// Where the paper measured, short: its processor and its card.
pub fn machine_words() -> String {
  let m = &results().machine;
  let short = |s: &str| s.trim().trim_start_matches("Intel Core ").trim_start_matches("NVIDIA GeForce ").to_string();
  let parts: Vec<String> = m.split(',').map(short).collect();
  match parts.as_slice() {
    [cpu, _, gpu, ..] => format!("{cpu}, {gpu}"),
    _ => m.clone(),
  }
}

/// What the foot of a visual of the logs says at its left: the day they were measured and the machine, as
/// much of it as there is room for.
pub fn measured_words(pen: &Pen, log: &Log, room: f32) -> String {
  let day = format!("measured {}", log.date);
  let all = [format!("{day} · {}", results().machine), format!("{day} · {}", machine_words()), day.clone()];
  all.into_iter().find(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= room).unwrap_or(day)
}

/// The log a visual's data are from.
pub fn log_of(v: crate::vis::VisId) -> Option<&'static Log> {
  use crate::vis::VisId;
  let id = match v {
    VisId::Suite | VisId::Universes => "suite",
    VisId::XlRatio | VisId::XlRate => "xl",
    VisId::GpuCost => "gpu",
    VisId::Compilation => "batch",
    VisId::Cost => "forms_gpu",
    _ => return None,
  };
  results().logs.get(id)
}

/// The shape of a case's mark, about `at`: a circle, a square, a triangle or a square on its corner for the
/// four kinds of rule, filled, or hollow for the CPU alone.
pub fn mark_shape(at: Pos2, kind: Kind, r: f32, hollow: bool) -> Shape {
  let line = Stroke::new((0.45 * r).clamp(0.9, 1.4), Color32::WHITE);
  let about = |pts: &[(f32, f32)]| pts.iter().map(|&(x, y)| at + vec2(x, y)).collect::<Vec<Pos2>>();
  let pts = match kind {
    Kind::LifeLike if hollow => return Shape::circle_stroke(at, r - 0.3, line),
    Kind::LifeLike => return Shape::circle_filled(at, r, Color32::WHITE),
    Kind::VonNeumann => {
      let q = 0.9 * r;
      about(&[(-q, -q), (q, -q), (q, q), (-q, q)])
    }
    Kind::Table => {
      let h = 1.3 * r;
      about(&[(0.0, -h), (h, 0.75 * h), (-h, 0.75 * h)])
    }
    Kind::Tree => {
      let h = 1.35 * r;
      about(&[(0.0, -h), (h, 0.0), (0.0, h), (-h, 0.0)])
    }
  };
  if hollow {
    Shape::closed_line(pts, line)
  } else {
    Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE)
  }
}

// ---- what a case says ---------------------------------------------------------------------------------

/// A case in words: its pattern, its rule and its run.
fn case_words(c: &Case) -> String {
  format!("{} under {} for {} generations", c.short(), c.rule, group(c.gens))
}

/// Golly's side of a case.
fn golly_words(c: &Case) -> String {
  match c.golly {
    Some(t) => format!("Golly {} ({})", time_words(t), config_words(&c.config)),
    None => "Golly did not finish it".into(),
  }
}

/// A run of a case as a visual draws it: one of the paper's points of data. It stands for its case.
#[derive(Clone, Copy)]
struct Run {
  /// the case, by its place among them all
  id: usize,
  case: &'static Case,
  with: With,
  /// read by its cell-updates a second, and not by how many times faster it was
  rate: bool,
}

impl Datum for Run {
  fn reading(&self) -> Reading {
    case_reading(self.case, self.with, self.rate)
  }
  fn thing(&self) -> Option<Thing> {
    Some(Thing::Case(self.id))
  }
}

/// What a case's mark reads: how many times faster it was, or its cell-updates a second.
fn case_reading(c: &Case, with: With, rate: bool) -> Reading {
  let Some(run) = c.run(with) else { return Reading::of("no time", case_words(c)) };
  let value = match (rate, c.rate(with), c.ratio(with)) {
    (true, Some(v), _) => format!("{} cell-updates a second", rate_words(v)),
    (_, _, Some(x)) => format!("{}× as fast as Golly", ratio_words(x)),
    _ => time_words(run.0),
  };
  let compared = if run.2 { "" } else { "; its final state was too large to compare" };
  let beside = match (rate, c.ratio(with)) {
    (true, Some(x)) => format!(", {}× as fast as Golly", ratio_words(x)),
    _ => String::new(),
  };
  Reading::of(value, format!("{}, {}", case_words(c), with.words())).against(format!(
    "{} in GHL, {} finishing first{beside}; {}{compared}",
    time_words(run.0),
    run.1.name(),
    golly_words(c)
  ))
}

/// The rows of a list that say what a case is, for the one picked or, with none picked, read.
fn case_rows(id: Option<usize>, cases: &[usize]) -> Vec<KvRow<'static>> {
  let dash = || "–".to_string();
  let Some(c) = id.and_then(case) else {
    return vec![KvRow::Head("The case picked"), KvRow::Row("a click on a mark picks it", dash(), None), KvRow::Row("Enter on it opens its pattern", dash(), None)];
  };
  let run = |w: With| match (c.run(w), c.ratio(w)) {
    (Some(r), Some(x)) => format!("{}, {}×", time_words(r.0), ratio_words(x)),
    (Some(r), None) => time_words(r.0),
    _ => "no time".into(),
  };
  let mut v = vec![
    KvRow::Head("The case picked"),
    KvRow::Row("pattern", c.short().to_string(), None),
    KvRow::Row("rule", c.rule.clone(), None),
    KvRow::Row("generations", group(c.gens), None),
    KvRow::Row("Golly", c.golly.map_or_else(|| "did not finish".into(), time_words), None),
    KvRow::Row("its configuration", config_words(&c.config), None),
    KvRow::Row("the CPU alone", run(With::Cpu), None),
    KvRow::Row("with the GPU", run(With::Gpu), None),
  ];
  if cases.iter().any(|&k| id.is_some_and(|i| crate::results::same_case(i, k))) {
    v.push(KvRow::Row("this universe is", "its pattern".into(), None));
  }
  v
}

/// The case a list names: the one picked.
fn named_case(pen: &Pen) -> Option<usize> {
  pen.picks.case
}

/// How a set of cases came out, as rows.
fn outcome_rows(cases: &[Case]) -> Vec<KvRow<'static>> {
  let mut v = Vec::new();
  for (w, head) in [(With::Cpu, "With the CPU alone"), (With::Gpu, "With the GPU in the race")] {
    let o = outcome(cases, w);
    v.push(KvRow::Head(head));
    v.push(KvRow::Row("faster than Golly on", format!("{} of {}", o.faster, o.n), None));
    v.push(KvRow::Row("the median", format!("{}×", ratio_words(o.median)), None));
    v.push(KvRow::Row("ten times as fast or more on", group(o.tenfold as u64), None));
  }
  v.push(KvRow::Head("Finished first, CPU alone and with GPU"));
  let first = |w: With, e: First| cases.iter().filter(|c| c.golly.is_some() && c.run(w).is_some_and(|r| r.1 == e)).count() as u64;
  for e in First::ALL {
    v.push(KvRow::Swatch(e.name(), format!("{}, {}", group(first(With::Cpu, e)), group(first(With::Gpu, e))), colour(e)));
  }
  v
}

// ---- the legend, whose entries show and hide -----------------------------------------------------------

/// What stands before an entry of the legend.
#[derive(Clone, Copy)]
enum Sign {
  Engine(First),
  Kind(Kind),
  Way(With),
}

/// The entries of a plot's legend: the two ways a case was run, the engines, the kinds of rule.
fn entries(ways: bool) -> Vec<(Sign, &'static str, &'static Decl)> {
  let mut v: Vec<(Sign, &'static str, &'static Decl)> = Vec::new();
  if ways {
    v.extend(With::ALL.map(|w| (Sign::Way(w), way_name(w), vis_set::with_switch(w))));
  }
  v.extend(First::ALL.map(|e| (Sign::Engine(e), e.name().trim_start_matches("the "), vis_set::first_switch(e))));
  v.extend(Kind::ALL.map(|k| (Sign::Kind(k), kind_name(k), vis_set::kind_switch(k))));
  v
}

fn way_name(w: With) -> &'static str {
  match w {
    With::Cpu => "CPU alone",
    With::Gpu => "with the GPU",
  }
}

fn kind_name(k: Kind) -> &'static str {
  match k {
    Kind::LifeLike => "Life-like",
    Kind::VonNeumann => "von Neumann's",
    Kind::Table => "other tables",
    Kind::Tree => "trees",
  }
}

/// An entry's width: its sign, six, its words.
fn entry_w(pen: &Pen, t: &str) -> f32 {
  16.0 + pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t)
}

/// The legend laid in rows within `w` from `(x, top)`, fourteen between entries and six between rows; an
/// entry shows or hides what it names, picked. Its height; `draw` off, only that.
fn legend(pen: &mut Pen, list: &[(Sign, &'static str, &'static Decl)], x: f32, top: f32, w: f32, draw: bool) -> f32 {
  if !pen.on(&vis_set::KEYS) || list.is_empty() {
    return 0.0;
  }
  let (mut at, mut y) = (x, top);
  // (the kinds of rule begin a line of their own where the line of the engines has no room for them all)
  let whole = |pen: &Pen, l: &[(Sign, &'static str, &'static Decl)]| l.iter().map(|e| entry_w(pen, e.1) + 14.0).sum::<f32>() - 14.0;
  let kinds = list.iter().position(|e| matches!(e.0, Sign::Kind(_)));
  for (k, &(sign, t, d)) in list.iter().enumerate() {
    let ew = entry_w(pen, t);
    let turn = Some(k) == kinds && at + whole(pen, &list[k..]) > x + w;
    if at > x && (turn || at + ew > x + w) {
      (at, y) = (x, y + CAP_LINE + 6.0);
    }
    if draw {
      entry(pen, sign, t, d, at, y);
    }
    at += ew + 14.0;
  }
  y + CAP_LINE - top
}

fn entry(pen: &mut Pen, sign: Sign, t: &'static str, d: &'static Decl, x: f32, y: f32) {
  let on = pen.on(d);
  let at = pos2(x + 5.0, y + CAP_LINE / 2.0);
  let (shape, c) = match sign {
    Sign::Engine(e) => (mark_shape(at, Kind::LifeLike, 3.5, false), colour(e)),
    Sign::Kind(k) => (mark_shape(at, k, 3.6, false), Ink::ink2()),
    Sign::Way(w) => (mark_shape(at, Kind::LifeLike, 3.6, w == With::Cpu), Ink::ink()),
  };
  let mut c = rgba(c);
  if !on {
    c[3] *= 0.3;
  }
  let words = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
  let r = Rect::from_min_size(pos2(x, y), vec2(16.0 + words, CAP_LINE));
  let read = || Reading::of(if on { "shown" } else { "hidden" }, d.name).against(if on { "a click or Enter hides them" } else { "a click or Enter shows them" });
  pen.mark(r, of(Thing::Switch(d.key), read), |ink| {
    ink.shape(shape, c, 1.0);
    ink.cap(t, x + 16.0, y, if on { Ink::ink2() } else { Ink::ink3() });
    if !on {
      // (struck out, so that it is not told by its shade alone)
      let mut s = rgba(Ink::ink3());
      s[3] *= 0.9;
      ink.hline(x + 15.0, x + 17.0 + words, (y + CAP_LINE / 2.0).floor() + 0.5, None, s, false);
    }
  });
}

// ---- the plots of bench-xl ------------------------------------------------------------------------------

/// Which of the two plots: how many times faster by Golly's time, or the cell-updates a second by GHL's.
#[derive(Clone, Copy, PartialEq)]
enum Which {
  Ratio,
  Rate,
}

/// A run where a plot has it.
struct Dot {
  run: Run,
  at: Pos2,
  first: First,
  compared: bool,
}

/// A plot's ticks, those that stand `apart` points from each other at the least.
fn thinned(ticks: Vec<f64>, len: f32, apart: f32) -> Vec<f64> {
  let n = ticks.len();
  if n < 2 {
    return ticks;
  }
  let pitch = len / (n - 1) as f32;
  let k = (apart / pitch.max(1e-3)).ceil().max(1.0) as usize;
  ticks.into_iter().step_by(k).collect()
}

/// A logarithmic axis of times.
fn times_axis(lo: f64, hi: f64, len: f32, fine: bool) -> Axis {
  let (major, minor) = plot::decades(lo, hi);
  let major = thinned(major, len, 58.0);
  let words = major.iter().map(|&t| time_tick(t)).collect();
  Axis { min: lo, max: hi, log: true, ticks: major, minor: if fine { minor } else { Vec::new() }, fmt: Fmt::Words(words), label: None, grid: true, open: false }
}

/// A logarithmic axis of powers of ten, the least words `apart` points from each other.
fn powers_axis(lo: f64, hi: f64, len: f32, apart: f32, fine: bool) -> Axis {
  let (major, minor) = plot::decades(lo, hi);
  let major = thinned(major, len, apart);
  // (below one, as many places as it takes)
  let words = major.iter().map(|&v| if v < 0.999 { format!("{:.*}", (-v.log10()).round().max(1.0) as usize, v) } else { Fmt::Ten.words(0, v) }).collect();
  Axis { min: lo, max: hi, log: true, ticks: major, minor: if fine { minor } else { Vec::new() }, fmt: Fmt::Words(words), label: None, grid: true, open: false }
}

/// Where a run lies on a plot: across and up.
fn place(which: Which, c: &Case, w: With) -> Option<(f64, f64)> {
  match which {
    // (the paper's marks are of the cases both programs finished, on both plots)
    Which::Ratio => Some((c.golly?, c.ratio(w)?)),
    Which::Rate => c.golly.and(Some((c.run(w)?.0, c.rate(w)?))),
  }
}

/// Where a pattern timed here lies on a plot: on the plot of ratios, where its case has Golly's time.
fn place_timed(which: Which, m: &Measured, of: Option<usize>, w: With) -> Option<(f64, f64)> {
  let (t, _) = m.run(w)?;
  match which {
    Which::Ratio => of.and_then(case).and_then(|c| c.golly).map(|g| (g, g / t)),
    Which::Rate => (m.updates() > 0.0).then(|| (t, m.updates() / t)),
  }
}

/// Whether the settings show a run: its way, the kind of its rule, the engine that finished it.
fn shows(pen: &Pen, w: With, k: Kind, e: First) -> bool {
  pen.on(vis_set::with_switch(w)) && pen.on(vis_set::kind_switch(k)) && pen.on(vis_set::first_switch(e))
}

/// A plot of bench-xl in `area`, its marks `r` in radius.
fn scatter(pen: &mut Pen, which: Which, area: Rect, r: f32, l: f32, d: &LogData, here: Option<&Here>, fine: bool) {
  let xl = &results().xl;
  let (hw, hh) = (area.width() - l - 10.0, area.height() - 48.0);
  // the decades the paper's marks take, wider where this run or a timing lies outside them
  let mine: Vec<(f64, f64)> = {
    let run = here.filter(|_| which == Which::Rate && pen.on(&vis_set::X_HERE)).and_then(|h| h.rate().map(|v| (h.seconds, v)));
    let timed = d.measured.iter().filter(|_| pen.on(&vis_set::X_TIMED)).flat_map(|(m, of)| With::ALL.into_iter().filter_map(move |w| place_timed(which, m, *of, w)));
    run.into_iter().chain(timed).collect()
  };
  // (the quickest run took ten microseconds: a little room before it)
  let x = decades_of(mine.iter().map(|p| p.0), if which == Which::Rate { 6e-6 } else { 1e-5 }, 100.0, 1e-9, 1e9);
  let y = match which {
    Which::Ratio => decades_of(mine.iter().map(|p| p.1), 0.1, 1e4, 1e-4, 1e9),
    Which::Rate => decades_of(mine.iter().map(|p| p.1), 1e4, 1e21, 1.0, 1e60),
  };
  let (xl_label, y_label) = match which {
    Which::Ratio => ("Golly's time at its best", "times as fast as Golly"),
    Which::Rate => ("GHL's time", "cell-updates a second"),
  };
  let xa = times_axis(x.0, x.1, hw, fine).label(xl_label);
  let ya = powers_axis(y.0, y.1, hh, if fine { 15.0 } else { 20.0 }, fine && which == Which::Ratio).label(y_label);
  let p = Plot::new(area.min.x, area.min.y, area.width(), area.height(), l, 10.0, 18.0, 30.0, xa, ya);
  if which == Which::Ratio {
    // where GHL is the faster, a shade lighter; and ten times as fast, a line
    let mut c = rgba(Ink::glow());
    c[3] *= 0.045;
    pen.plain(Plain::Ground, |ink| ink.fill_under(p.left(), p.top(), p.pw, p.y(1.0) - p.top(), c, 1.0));
    let mut c = rgba(Ink::ink3());
    c[3] *= 0.8;
    pen.plain(Plain::Axis, |ink| ink.hline(p.left(), p.right(), p.y(1.0).round() + 0.5, None, c, true));
    if fine {
      let right = p.right() - 6.0;
      for (t, v, off) in [("GHL faster", 1.0, -6.0), ("Golly faster", 1.0, 14.0), ("ten times as fast", 10.0, -6.0)] {
        plot::text(pen, t, right, p.y(v) + off, Anchor::End, Ink::ink3());
      }
    }
  }
  p.axes(pen);
  // the marks, those of the recursion over the others (as the paper draws them)
  let mut dots: Vec<Dot> = Vec::new();
  for (k, c) in xl.iter().enumerate() {
    for w in With::ALL {
      let (Some(run), Some(q)) = (c.run(w), place(which, c, w)) else { continue };
      if shows(pen, w, c.kind, run.1) {
        dots.push(Dot { run: Run { id: xl_id(k), case: c, with: w, rate: which == Which::Rate }, at: pos2(p.x(q.0), p.y(q.1)), first: run.1, compared: run.2 });
      }
    }
  }
  if dots.is_empty() {
    pen.cap("every case is hidden: the legend shows them again", p.left() + 12.0, p.top() + 12.0, Ink::ink3());
  }
  let lit_case = |pen: &Pen, id: usize| matches!(pen.lit, Some(Thing::Case(k)) if crate::results::same_case(k, id));
  // a case's two runs joined where they lie apart
  pen.plain(Plain::Join, |ink| {
    for w in dots.windows(2) {
      if w[0].run.id == w[1].run.id && w[0].at.distance(w[1].at) > 1.4 * r {
        let mut c = rgba(Ink::ink3());
        c[3] *= 0.55;
        let c = if lit_case(ink, w[0].run.id) { rgba(Ink::ink()) } else { c };
        ink.shape(Shape::line_segment([w[0].at, w[1].at], Stroke::new(0.8, Color32::WHITE)), c, 1.0);
      }
    }
  });
  // (a final state too large to compare: a ring of dashes round its mark)
  pen.plain(Plain::Over, |ink| {
    for q in dots.iter().filter(|q| !q.compared) {
      let around: Vec<Pos2> = (0..=32).map(|i| q.at + (r + 3.0) * egui::Vec2::angled(i as f32 / 32.0 * std::f32::consts::TAU)).collect();
      ink.dashed(&around, 0.7, (2.0, 2.0), rgba(Ink::ink3()), 1.0);
    }
  });
  let mut order: Vec<&Dot> = dots.iter().collect();
  order.sort_by_key(|q| (q.run.with == With::Gpu, q.first == First::Recursion));
  for q in &order {
    let mut c = rgba(colour(q.first));
    c[3] *= 0.92;
    let light = pen.light.at(if lit_case(pen, q.run.id) { 1.0 } else { 0.0 });
    pen.point(q.at, r, q.run, |ink| ink.shape(mark_shape(q.at, q.run.case.kind, r, q.run.with == With::Cpu), c, light));
  }
  // the cases of the pattern open are ringed; the case read in another visual, and the one picked
  let ring = |pen: &mut Pen, at: Pos2, wide: f32, c: Color32, lit: f32| {
    let light = pen.light.at(lit);
    pen.plain(Plain::Over, |ink| ink.ring(at.x, at.y, wide, 1.0, rgba(c), light));
  };
  for q in &dots {
    let id = q.run.id;
    if d.cases.iter().any(|&k| crate::results::same_case(k, id)) {
      ring(pen, q.at, r + 4.0, Ink::ink(), 0.0);
    }
    if lit_case(pen, id) {
      ring(pen, q.at, r + 2.5, Ink::ink(), 0.5);
    }
    if pen.picks.has(Thing::Case(id)) {
      ring(pen, q.at, r + 2.5, Ink::hot(), 0.5);
    }
  }
  if pen.on(&vis_set::X_TIMED) {
    timed(pen, which, &p, r, d, &dots);
  }
  if let Some(h) = here.filter(|_| which == Which::Rate && pen.on(&vis_set::X_HERE)) {
    here_mark(pen, &p, r, d, h, fine);
  }
}

/// The patterns timed here: each time as a mark of its own in a ring of the glow, joined to the paper's
/// mark for the same case where that is on the plot.
fn timed(pen: &mut Pen, which: Which, p: &Plot, r: f32, d: &LogData, dots: &[Dot]) {
  for (m, case) in &d.measured {
    for w in With::ALL {
      let (Some((t, first)), Some(q)) = (m.run(w), place_timed(which, m, *case, w)) else { continue };
      if !shows(pen, w, m.kind, first) {
        continue;
      }
      let at = pos2(p.x(q.0), p.y(q.1));
      if let Some(o) = dots.iter().find(|o| Some(o.run.id) == *case && o.run.with == w).filter(|o| o.at.distance(at) > r + 4.0) {
        let mut c = rgba(Ink::glow());
        c[3] *= 0.7;
        pen.plain(Plain::Join, |ink| ink.trace(&[o.at, at], c, 1.0));
      }
      let (c, lit) = (rgba(colour(first)), pen.light.at(0.5));
      pen.point(at, r + 2.0, of(case.map(Thing::Case), || timed_reading(m, *case, w, t, first, which)), |ink| {
        if w == With::Cpu {
          ink.ring(at.x, at.y, r, 1.3, c, lit);
        } else {
          ink.ring(at.x, at.y, r / 2.0, r, c, lit);
        }
        ink.ring(at.x, at.y, r + 3.0, 1.0, rgba(Ink::glow()), lit);
      });
    }
  }
}

/// What a time taken here reads, beside the paper's of the same case.
fn timed_reading(m: &Measured, of: Option<usize>, w: With, t: f64, first: First, which: Which) -> Reading {
  let rate = m.updates() / t;
  let paper = of.and_then(case);
  let x = paper.and_then(|c| c.golly).map(|g| g / t);
  let value = match (which, x) {
    (Which::Ratio, Some(x)) => format!("{}× as fast as Golly", ratio_words(x)),
    _ => format!("{} cell-updates a second", rate_words(rate)),
  };
  let name = format!("{} under {} for {} generations, {}: timed here on {}", m.name, m.rule, group(m.gens), w.words(), m.date);
  let beside = if m.beside { ", the universe running beside it" } else { "" };
  let paper =
    paper.and_then(|c| c.run(w)).map_or("not a case of the paper's".to_string(), |r| format!("the paper's run took {} on {}", time_words(r.0), results().logs["xl"].date));
  Reading::of(value, name).against(format!("{}, {} finishing first{beside}; {paper}", time_words(t), first.name()))
}

/// This run among the cases (`visres.here`): a ring of its engine's colour with a spark in it, and the way
/// it came.
fn here_mark(pen: &mut Pen, p: &Plot, r: f32, d: &LogData, h: &Here, named: bool) {
  let Some(rate) = h.rate() else {
    pen.cap(if h.boxed.0 == 0 { "nothing lives in this universe" } else { "this universe has not run yet" }, p.left() + 10.0, p.bottom() - CAP_LINE - 6.0, Ink::ink2());
    return;
  };
  let within = |q: &&Was| (p.xa.min..=p.xa.max).contains(&q.seconds) && (p.ya.min..=p.ya.max).contains(&q.rate);
  let was: Vec<&Was> = h.track.iter().filter(within).collect();
  let way: Vec<Pos2> = was.iter().map(|q| pos2(p.x(q.seconds), p.y(q.rate))).collect();
  let mut c = rgba(Ink::ink());
  c[3] *= 0.55;
  let lit = pen.light.at(0.5);
  pen.plain(Plain::Join, |ink| ink.trace(&way, c, lit));
  for (w, &q) in was.iter().zip(&way) {
    let read = || {
      Reading::of(format!("{} cell-updates a second", rate_words(w.rate)), format!("this run when it had run {} generations", group(w.gens))).against(format!(
        "in {}; {} now",
        time_words(w.seconds),
        rate_words(rate)
      ))
    };
    // (its ink is the line's through it)
    pen.point(q, 1.0, read, |_| {});
  }
  let at = pos2(p.x(h.seconds), p.y(rate));
  if named {
    let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, "this run");
    let right = at.x + r + 8.0 + w <= p.right();
    let x = if right { at.x + r + 8.0 } else { at.x - r - 8.0 - w };
    pen.cap("this run", x, at.y - CAP_LINE / 2.0, Ink::ink());
  }
  let read = || {
    Reading::of(
      format!("{} cell-updates a second", rate_words(rate)),
      format!("this run: {} under {}, {} generations in {}", d.name, d.rule.name, group(h.gens), time_words(h.seconds)),
    )
    .against(format!("{} cells in its box as it began; {} holds the state now", group(h.boxed.0.saturating_mul(h.boxed.1)), h.first.name()))
  };
  pen.mark(Rect::from_center_size(at, vec2(2.0 * r + 6.0, 2.0 * r + 6.0)), read, |ink| {
    ink.ring(at.x, at.y, r + 3.0, 1.6, rgba(colour(h.first)), lit);
    ink.spark(at.x, at.y);
  });
}

/// How a timing in flight stands, in a line; none where none is.
fn again_words(d: &LogData) -> Option<String> {
  let a = d.again.as_ref()?;
  let way = |w: With| match w {
    With::Cpu => "the CPU alone",
    With::Gpu => "the GPU in the race",
  };
  Some(match (a.phase, a.current, &a.failed) {
    (Phase::Timing, Some((w, k, s)), _) => format!("timing {} with {}: run {k}, {s:.1} s", a.what.name, way(w)),
    (Phase::Warming, ..) => format!("timing {}: the GPU's kernels being made ready", a.what.name),
    (Phase::Reading, ..) | (Phase::Timing, None, _) => format!("timing {}: a copy being made", a.what.name),
    (Phase::Stopped, ..) => format!("the timing of {} was stopped", a.what.name),
    (Phase::Failed, _, Some(why)) => format!("{} was not timed: {why}", a.what.name),
    _ => return None,
  })
}

/// The bars of how many of `v` lie in each of so many equal parts of a logarithmic scale, `w` × `h`, with
/// a line at one time as fast.
fn spread_of(pen: &mut Pen, v: &[f64], (lo, hi): (f64, f64), x: f32, y: f32, w: f32, h: f32, mark: Option<f64>) {
  let n = (w / 4.0).floor().max(1.0) as usize;
  let part = |r: f64| ((r / lo).log10() / (hi / lo).log10() * n as f64).floor().clamp(0.0, n as f64 - 1.0) as usize;
  let mut bins = vec![0u32; n];
  for &r in v {
    bins[part(r)] += 1;
  }
  let most = bins.iter().copied().max().unwrap_or(1).max(1);
  let here = mark.map(part);
  for (k, &b) in bins.iter().enumerate() {
    let bh = if b == 0 { 1.0 } else { (h * b as f32 / most as f32).max(2.0) };
    let mut c = rgba(if b == 0 { Ink::chrome() } else { Ink::holo2() });
    c[3] *= if b == 0 { 0.5 } else { 0.85 };
    let (from, to) = (lo * (hi / lo).powf(k as f64 / n as f64), lo * (hi / lo).powf((k + 1) as f64 / n as f64));
    let words = |r: f64| if hi > 1e6 { rate_words(r) } else { ratio_words(r) };
    let column = Rect::from_min_size(pos2(x + 4.0 * k as f32, y), vec2(3.0, h));
    let read = || {
      Reading::of(
        format!("{b} runs"),
        if hi > 1e6 { format!("from {} to {} cell-updates a second", words(from), words(to)) } else { format!("from {} to {} times as fast as Golly", words(from), words(to)) },
      )
    };
    pen.mark(column, read, |ink| {
      ink.fill(x + 4.0 * k as f32, y + h - bh, 3.0, bh, c, 1.0);
      if here == Some(k) {
        let lit = ink.light.at(0.5);
        ink.fill(x + 4.0 * k as f32, y, 3.0, h, rgba(Ink::glow()), lit);
      }
    });
  }
}

/// bench-xl by how many times faster (`visres.xl-ratio`).
pub fn ratio(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<LogData>() else { return };
  if step == 0 {
    let xl = &results().xl;
    let o = outcome(xl, With::Gpu);
    let words = format!("times as fast as Golly at the median\nof bench-xl's {} cases; faster on {}", o.n, o.faster);
    pen.read_in(&ratio_words(o.median), &words, b);
    let v: Vec<f64> = xl.iter().filter_map(|c| c.ratio(With::Gpu)).collect();
    spread_of(pen, &v, (0.1, 1e4), b.min.x, b.min.y + 38.0, b.width(), 9.0, None);
    return;
  }
  plotted(pen, b, step, Which::Ratio, d, None);
}

/// bench-xl by cell-updates a second (`visres.xl-rate`), this run among its cases.
pub fn rate(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(h) = got.data.downcast_ref::<HereData>() else { return };
  if step == 0 {
    let r = h.here.rate();
    let mut v: Vec<f64> = results().xl.iter().filter(|c| c.golly.is_some()).filter_map(|c| c.rate(With::Gpu)).collect();
    v.sort_by(f64::total_cmp);
    if pen.printed {
      let words = "cell-updates a second,\nbench-xl's median case";
      pen.read_in(&rate_words(crate::results::median(&v)).replace(' ', ""), words, b);
    } else {
      let words = match (r, h.here.boxed.0) {
        (Some(_), _) => "cell-updates a second\nof this run so far",
        (None, 0) => "cell-updates a second:\nnothing lives in this universe",
        (None, _) => "cell-updates a second:\nthis universe has not run yet",
      };
      pen.read_in(&r.map_or("–".into(), |v| rate_words(v).replace(' ', "")), words, b);
    }
    spread_of(pen, &v, (1e4, 1e21), b.min.x, b.min.y + 38.0, b.width(), 9.0, r);
    return;
  }
  // (as the paper printed it, its cases alone)
  plotted(pen, b, step, Which::Rate, &h.logs, (!pen.printed).then_some(&h.here));
}

/// Either plot from its second step on.
fn plotted(pen: &mut Pen, b: Rect, step: usize, which: Which, d: &LogData, here: Option<&Here>) {
  // the two ways' entries stand over the plot, at the right of the axis's name; the others under it
  let (ways, rest): (Vec<_>, Vec<_>) = entries(true).into_iter().partition(|e| matches!(e.0, Sign::Way(_)));
  let over = |pen: &mut Pen, right: f32, top: f32| {
    let w = ways.iter().map(|e| entry_w(pen, e.1)).sum::<f32>() + 14.0;
    legend(pen, &ways, right - w, top, w + 1.0, true);
  };
  if step < 3 {
    let (r, l) = if step == 1 { (1.7, 34.0) } else { (2.5, 40.0) };
    let note = again_words(d);
    let nh = if note.is_some() { CAP_LINE + 6.0 } else { 0.0 };
    let lh = legend(pen, &rest, b.min.x + l, 0.0, b.width() - l, false);
    let area = Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - lh - nh - 6.0));
    scatter(pen, which, area, r, l, d, here, step >= 2);
    over(pen, area.max.x - 10.0, area.min.y);
    legend(pen, &rest, b.min.x + l, area.max.y + 6.0, b.width() - l, true);
    if let Some(t) = note {
      pen.cap(&t, b.min.x + l, b.max.y - CAP_LINE, Ink::hot());
    }
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let (x, y, lw) = (parts.left.min.x, parts.left.min.y, parts.left.width());
  let rows = match here {
    Some(h) => here_rows(d, h),
    None => {
      let mut v = if which == Which::Rate { median_rows() } else { outcome_rows(&results().xl) };
      v.extend(case_rows(named_case(pen), &d.cases));
      v
    }
  };
  pen.kv_list(&rows, x, y, lw);
  pen.part(super::Part::Middle);
  let m = parts.mid;
  let l = 46.0;
  let lh = legend(pen, &rest, m.min.x + l, 0.0, m.width() - l, false);
  let nh = CAP_LINE + 6.0;
  let area = Rect::from_min_max(m.min, pos2(m.max.x, m.max.y - lh - nh - 8.0));
  let r = (area.height() / 230.0).clamp(2.8, 4.2);
  scatter(pen, which, area, r, l, d, here, true);
  over(pen, area.max.x - 10.0, area.min.y);
  let h = legend(pen, &rest, m.min.x + l, area.max.y + 8.0, m.width() - l, true);
  let left_out = results().xl.iter().filter(|c| c.golly.is_none()).count();
  let (t, c) = again_words(d).map_or_else(|| (format!("{left_out} of the {} cases are left out: Golly did not finish them", results().xl.len()), Ink::ink3()), |t| (t, Ink::hot()));
  pen.cap(&t, m.min.x + l, area.max.y + 8.0 + h + 6.0, c);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let terms: &[(&str, &str)] = match which {
    Which::Ratio if pen.printed => &[BENCH_XL, AT_ITS_BEST, FINISHED_FIRST],
    Which::Rate if pen.printed => &[BENCH_XL, UPDATES, FINISHED_FIRST],
    Which::Ratio => &[BENCH_XL, AT_ITS_BEST, FINISHED_FIRST, TIMED_HERE],
    Which::Rate => &[BENCH_XL, UPDATES, THIS_RUN, FINISHED_FIRST, TIMED_HERE],
  };
  let ry = parts.right.min.y + pen.terms(terms, rx, parts.right.min.y, rw) + 18.0;
  pen.read_from(&read_words("xl", which == Which::Rate), rx, ry, rw);
}

/// Where a visual's numbers are from: the log, its day and its machine, in full.
fn read_words(id: &str, boxes: bool) -> String {
  let r = results();
  let (l, b) = (&r.logs[id], &r.logs["boxes"]);
  let boxes = if boxes { format!(" The boxes of the patterns are those of `{}`, {}.", b.path, b.date) } else { String::new() };
  format!(
    "The paper's own log, `{}`, measured {} on one machine ({}): {}.{boxes} It is shipped with the program, and a test holds the two equal. Golly was not run again here.",
    l.path, l.date, r.machine, l.what
  )
}

/// The left column of the plot of rates: this run, its cases, what was timed here, the cases' medians.
fn here_rows(d: &LogData, h: &Here) -> Vec<KvRow<'static>> {
  let dash = || "–".to_string();
  let ran = h.rate();
  let mut v = vec![
    KvRow::Head("This run"),
    KvRow::Row("pattern", d.name.clone(), None),
    KvRow::Row("rule", d.rule.name.clone(), None),
    KvRow::Row("generations", group(h.gens), None),
    KvRow::Row("time in its strides", if h.seconds > 0.0 { time_words(h.seconds) } else { dash() }, None),
    KvRow::Row("cells of its box", group(h.boxed.0.saturating_mul(h.boxed.1)), None),
    KvRow::Row("cell-updates a second", ran.map_or_else(dash, rate_words), None),
  ];
  v.push(KvRow::Swatch("holds the state", h.first.name().trim_start_matches("the ").to_string(), colour(h.first)));
  v.push(KvRow::Head("Its cases in the paper's logs"));
  // (of the suite and of bench-xl alike: each run length once, bench-xl's before the suite's)
  let mut of: Vec<&Case> = d.cases.iter().rev().filter_map(|&k| case(k)).collect();
  of.sort_by_key(|c| c.gens);
  of.dedup_by_key(|c| c.gens);
  if of.is_empty() {
    v.push(KvRow::Row("none of its pattern", dash(), None));
  }
  for c in of.iter().take(3) {
    let t = |w: With| c.run(w).map_or_else(dash, |r| time_words(r.0));
    v.push(KvRow::Row("generations", group(c.gens), None));
    v.push(KvRow::Row("CPU alone, with the GPU", format!("{}, {}", t(With::Cpu), t(With::Gpu)), None));
  }
  v.push(KvRow::Head("Timed here as the benchmark does"));
  match d.measured.iter().rev().find(|(m, _)| m.name == d.name && crate::results::same_rule(&m.rule, &d.rule.name)) {
    Some((m, _)) => {
      let t = |r: Option<(f64, First)>| r.map_or_else(dash, |r| time_words(r.0));
      v.push(KvRow::Row("on", m.date.clone(), None));
      v.push(KvRow::Row("CPU alone, with the GPU", format!("{}, {}", t(m.cpu), t(m.gpu)), None));
    }
    None => v.push(KvRow::Row("not timed yet", dash(), None)),
  }
  v.extend(median_rows());
  v
}

/// bench-xl's rates at the median case.
fn median_rows() -> Vec<KvRow<'static>> {
  let median = |f: &dyn Fn(&Case) -> Option<f64>| {
    let mut x: Vec<f64> = results().xl.iter().filter(|c| c.golly.is_some()).filter_map(f).collect();
    x.sort_by(f64::total_cmp);
    rate_words(crate::results::median(&x))
  };
  vec![
    KvRow::Head("bench-xl, the median case"),
    KvRow::Row("the CPU alone", median(&|c| c.rate(With::Cpu)), None),
    KvRow::Row("with the GPU", median(&|c| c.rate(With::Gpu)), None),
    KvRow::Row("Golly", median(&|c| Some(c.updates()? / c.golly?)), None),
  ]
}

// ---- the suite --------------------------------------------------------------------------------------------

/// A group of the suite's cases: its name, the short one, and which cases are of it.
type Group = (&'static str, &'static str, fn(&Case) -> bool);

/// The suite's cases in groups by their rules, as the paper's figure has them.
fn suite_groups() -> [Group; 4] {
  [
    ("Hutton32, Hutton32b and Nobili32", "32 states", |c| matches!(c.rule.as_str(), "Hutton32" | "Hutton32b" | "Nobili32")),
    ("JvN29", "JvN29", |c| c.rule == "JvN29"),
    ("Life", "Life", |c| c.rule == "B3/S23"),
    ("other Life-like rules", "Life-like", |c| c.kind == Kind::LifeLike && c.rule != "B3/S23"),
  ]
}

/// The suite's cases in the order drawn: in their groups, or in one row, the slowest against Golly first.
fn suite_order(grouped: bool) -> Vec<Vec<usize>> {
  let s = &results().suite;
  let x = |k: &usize| s[*k].ratio(With::Gpu).unwrap_or(0.0);
  let mut of: Vec<Vec<usize>> = if grouped { suite_groups().iter().map(|g| (0..s.len()).filter(|&k| g.2(&s[k])).collect()).collect() } else { vec![(0..s.len()).collect()] };
  for g in &mut of {
    g.sort_by(|a, b| x(a).total_cmp(&x(b)));
  }
  of
}

/// The marks of one case of the suite, its ring at `at(ratio)` and its dot, and the line that joins them.
fn suite_marks(pen: &mut Pen, id: usize, r: f32, at: &dyn Fn(f64) -> Pos2, d: &LogData) {
  let c = &results().suite[id];
  let lit = matches!(pen.lit, Some(Thing::Case(k)) if crate::results::same_case(k, id));
  let runs: Vec<(With, Pos2, First)> = With::ALL.into_iter().filter(|w| pen.on(vis_set::with_switch(*w))).filter_map(|w| Some((w, at(c.ratio(w)?), c.run(w)?.1))).collect();
  if let [a, b] = runs.as_slice() {
    let mut line = rgba(Ink::ink3());
    line[3] *= 0.7;
    let line = if lit { rgba(Ink::ink()) } else { line };
    pen.plain(Plain::Join, |ink| ink.shape(Shape::line_segment([a.1, b.1], Stroke::new(0.8, Color32::WHITE)), line, 1.0));
  }
  let light = pen.light.at(if lit { 1.0 } else { 0.0 });
  for &(with, q, first) in &runs {
    pen.point(q, r, Run { id, case: c, with, rate: false }, |ink| ink.shape(mark_shape(q, c.kind, r, with == With::Cpu), rgba(colour(first)), light));
  }
  let mine = d.cases.iter().any(|&k| crate::results::same_case(k, id));
  let picked = pen.picks.has(Thing::Case(id));
  for &(_, q, _) in &runs {
    for (is, wide, colour, l) in [(mine, r + 4.0, Ink::ink(), 0.0), (picked, r + 2.5, Ink::hot(), 0.5)] {
      if is {
        let light = pen.light.at(l);
        pen.plain(Plain::Over, |ink| ink.ring(q.x, q.y, wide, 1.0, rgba(colour), light));
      }
    }
  }
}

/// The suite against Golly (`visres.suite`).
pub fn suite(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<LogData>() else { return };
  let s = &results().suite;
  if step == 0 {
    let (cpu, gpu) = (outcome(s, With::Cpu), outcome(s, With::Gpu));
    let words = format!("times as fast as Golly at the median\nof {} cases; {} with the CPU alone", gpu.n, ratio_words(cpu.median));
    pen.read_in(&ratio_words(gpu.median), &words, b);
    // a tick a case along a logarithmic scale, in the colour of the engine that finished it
    let (x, y, w) = (b.min.x, b.min.y + 38.0, b.width());
    let mut base = rgba(Ink::chrome());
    base[3] *= 0.5;
    pen.plain(Plain::Axis, |ink| ink.fill(x, y + 8.0, w, ink.hair(), base, 1.0));
    for (k, c) in s.iter().enumerate() {
      let (Some(v), Some(run)) = (c.ratio(With::Gpu), c.gpu) else { continue };
      let cx = x + ((v.log10() / 4.0).clamp(0.0, 1.0) as f32) * (w - 2.0);
      let mut ink_c = rgba(colour(run.1));
      ink_c[3] *= 0.9;
      pen.mark(Rect::from_min_size(pos2(cx - 0.5, y), vec2(2.0, 8.0)), Run { id: k, case: c, with: With::Gpu, rate: false }, |ink| ink.fill(cx, y, ink.hair(), 8.0, ink_c, 1.0));
    }
    return;
  }
  let grouped = pen.opt(&vis_set::SUITE_ORDER) == 0;
  let ways: Vec<_> = entries(true).into_iter().filter(|e| matches!(e.0, Sign::Way(_))).collect();
  if step < 3 {
    let (l, r) = if step == 1 { (34.0, 2.1) } else { (40.0, 3.0) };
    let fine = step >= 2;
    let area = Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - CAP_LINE - 6.0));
    let ya = powers_axis(1.0, 1e4, area.height() - 48.0, 14.0, fine).label("times as fast as Golly");
    let p = Plot::new(area.min.x, area.min.y, area.width(), area.height(), l, 10.0, 18.0, 30.0, Axis::linear(0.0, 1.0, Vec::new()), ya);
    p.axes(pen);
    let groups = suite_order(grouped);
    let n = groups.iter().map(Vec::len).sum::<usize>() + groups.len() - 1;
    let pitch = p.pw / n as f32;
    let mut at = p.left();
    for (g, ids) in groups.iter().enumerate() {
      let w = pitch * ids.len() as f32;
      if g > 0 {
        let mut c = rgba(Ink::chrome());
        c[3] *= 0.5;
        pen.plain(Plain::Rule, |ink| ink.vline((at - pitch / 2.0).floor() + 0.5, p.top(), p.bottom() + 4.0, None, c, true));
      }
      let names = suite_groups()[g];
      let fits = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= w + 0.8 * pitch;
      let t = if !grouped {
        "the 56 cases, the least first"
      } else if fits(pen, names.0) {
        names.0
      } else {
        names.1
      };
      plot::text(pen, t, at + w / 2.0, p.bottom() + 16.0, Anchor::Middle, Ink::ink2());
      for (i, &id) in ids.iter().enumerate() {
        let x = at + (i as f32 + 0.5) * pitch;
        suite_marks(pen, id, r, &|v| pos2(x, p.y(v)), d);
      }
      at += w + pitch;
    }
    let ww = ways.iter().map(|e| entry_w(pen, e.1)).sum::<f32>() + 14.0;
    legend(pen, &ways, area.max.x - 10.0 - ww, area.min.y, ww + 1.0, true);
    engine_keys(pen, b.min.x + l, b.max.y - CAP_LINE);
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let mut rows = outcome_rows(s);
  rows.extend(case_rows(named_case(pen), &d.cases));
  pen.kv_list(&rows, parts.left.min.x, parts.left.min.y, parts.left.width());
  pen.part(super::Part::Middle);
  suite_rows(pen, parts.mid, d, grouped, &ways);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = parts.right.min.y + pen.terms(&[SUITE_TERM, AT_ITS_BEST, FINISHED_FIRST], rx, parts.right.min.y, rw) + 18.0;
  pen.read_from(&read_words("suite", false), rx, ry, rw);
}

/// The engines' colours, a dot each.
fn engine_keys(pen: &mut Pen, x: f32, y: f32) {
  if !pen.on(&vis_set::KEYS) {
    return;
  }
  let mut at = x;
  // (those that finished a case of the suite: its rules all have a gate network, and none runs on events)
  for e in First::ALL.into_iter().filter(|&e| results().suite.iter().any(|c| With::ALL.iter().any(|&w| c.run(w).is_some_and(|r| r.1 == e)))) {
    pen.plain(Plain::Key, |ink| ink.shape(mark_shape(pos2(at + 5.0, y + CAP_LINE / 2.0), Kind::LifeLike, 3.5, false), rgba(colour(e)), 1.0));
    at += 16.0 + pen.cap(e.name(), at + 16.0, y, Ink::ink2()) + 14.0;
  }
  pen.cap("finished first", at, y, Ink::ink3());
}

/// The suite maximized, a row a case: its pattern, its rule and its run length, its two marks on a
/// logarithmic scale, and Golly's own time.
fn suite_rows(pen: &mut Pen, m: Rect, d: &LogData, grouped: bool, ways: &[(Sign, &'static str, &'static Decl)]) {
  let s = &results().suite;
  let groups = suite_order(grouped);
  let heads = if grouped { groups.len() } else { 0 };
  let (top, foot) = (30.0, 32.0 + CAP_LINE + 8.0);
  let lines = groups.iter().map(Vec::len).sum::<usize>() + heads;
  let pitch = ((m.height() - top - foot) / lines as f32).clamp(9.0, 20.0);
  let h = pitch * lines as f32;
  let y0 = m.min.y + top + ((m.height() - top - foot - h) / 2.0).max(0.0).floor();
  // the columns: the names as wide as the widest, the plot what is left
  let width = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
  let widest = |pen: &Pen, f: &dyn Fn(&Case) -> String| s.iter().map(|c| width(pen, &f(c))).fold(0.0f32, f32::max);
  let golly = |c: &Case| c.golly.map_or("–".to_string(), time_words);
  let (nw, rw, gw, tw) =
    (widest(pen, &|c| c.short().to_string()), widest(pen, &|c| c.rule.clone()), widest(pen, &|c| group(c.gens)), widest(pen, &golly).max(pen.tag_width("Golly")));
  let gw = gw.max(pen.tag_width("generations"));
  let x_rule = m.min.x + nw + 16.0;
  let x_gens = x_rule + rw + 16.0 + gw;
  let px0 = x_gens + 22.0;
  let px1 = m.max.x - tw - 22.0;
  let xa = powers_axis(1.0, 1e4, px1 - px0, 40.0, true).label("times as fast as Golly");
  let p = Plot::new(px0, y0 - 6.0, px1 - px0, h + 6.0 + 32.0, 0.0, 0.0, 0.0, 32.0, xa, Axis::linear(0.0, 1.0, Vec::new()));
  p.axes(pen);
  let hy = y0 - CAP_LINE - 8.0;
  pen.tag("case", m.min.x, hy, Ink::ink3());
  pen.tag("rule", x_rule, hy, Ink::ink3());
  let w = pen.tag_width("generations");
  pen.tag("generations", x_gens - w, hy, Ink::ink3());
  let w = pen.tag_width("Golly");
  pen.tag("Golly", m.max.x - w, hy, Ink::ink3());
  let ww = ways.iter().map(|e| entry_w(pen, e.1)).sum::<f32>() + 14.0;
  legend(pen, ways, px1 - ww, hy, ww + 1.0, true);
  let r = (0.3 * pitch).clamp(2.6, 4.0);
  let mut y = y0;
  for (g, ids) in groups.iter().enumerate() {
    if grouped {
      pen.tag(suite_groups()[g].0, m.min.x, y + (pitch - CAP_LINE) / 2.0, Ink::ink3());
      let mut c = rgba(Ink::chrome());
      c[3] *= 0.4;
      pen.plain(Plain::Rule, |ink| ink.fill(m.min.x, y + pitch - 1.0, x_gens - m.min.x, ink.hair(), c, 1.0));
      y += pitch;
    }
    for &id in ids {
      let c = &s[id];
      let (ty, mid) = (y + (pitch - CAP_LINE) / 2.0, y + pitch / 2.0);
      let on = pen.picks.has(Thing::Case(id));
      if on {
        let mut c = rgba(Ink::chrome());
        c[3] *= crate::compose::theme::strength("--k-s3");
        pen.plain(Plain::Over, |ink| ink.fill(m.min.x - 4.0, y, m.width() + 8.0, pitch, c, 1.0));
      }
      let mine = d.cases.iter().any(|&k| crate::results::same_case(k, id));
      let read = || {
        let x = |w: With| c.ratio(w).map_or("no time".into(), |x| format!("{}×", ratio_words(x)));
        Reading::of(case_words(c), "a case of the suite: Enter opens its pattern").against(format!(
          "{} with the CPU alone, {} with the GPU; {}",
          x(With::Cpu),
          x(With::Gpu),
          golly_words(c)
        ))
      };
      let gens = group(c.gens);
      let w = width(pen, &gens);
      pen.mark(Rect::from_min_max(pos2(m.min.x, ty), pos2(x_gens, ty + CAP_LINE)), of(Thing::Case(id), read), |ink| {
        ink.cap(c.short(), m.min.x, ty, if on || mine { Ink::ink() } else { Ink::ink2() });
        ink.cap(&c.rule, x_rule, ty, Ink::ink3());
        ink.cap(&gens, x_gens - w, ty, Ink::ink2());
      });
      let t = golly(c);
      let w = width(pen, &t);
      let read = || Reading::of(golly(c), format!("Golly's time for {}", case_words(c))).against(format!("its fastest configuration: {}", config_words(&c.config)));
      pen.mark(Rect::from_min_size(pos2(m.max.x - w, ty), vec2(w, CAP_LINE)), of(Thing::Case(id), read), |ink| ink.cap(&t, m.max.x - w, ty, Ink::ink2()));
      suite_marks(pen, id, r, &|v| pos2(p.x(v), mid), d);
      y += pitch;
    }
  }
  engine_keys(pen, px0, y0 + h + 32.0 + 8.0);
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_ratio_is_written_as_the_paper_prints_it() {
    let w: Vec<String> = [0.273, 0.966, 1.0, 1.2516, 2.04, 3.46, 9.96, 13.7, 2138.77].iter().map(|&x| ratio_words(x)).collect();
    assert_eq!(w, ["0.27", "0.97", "1.00", "1.25", "2.0", "3.5", "10", "14", "2,139"]);
    let w: Vec<String> = [25_132.1, 9.99e8, 2.2e11, 3.236e20].iter().map(|&x| rate_words(x)).collect();
    assert_eq!(w, ["25,132", "1.0 × 10⁹", "2.2 × 10¹¹", "3.2 × 10²⁰"]);
    assert_eq!((config_words("HashLife 2^16"), config_words("")), ("HashLife 2¹⁶".to_string(), String::new()));
  }

  #[test]
  fn every_case_of_the_suite_is_in_one_group() {
    let n: usize = suite_order(true).iter().map(Vec::len).sum();
    assert_eq!((n, suite_order(false)[0].len()), (56, 56));
    assert!(suite_order(true).iter().all(|g| !g.is_empty()));
  }
}
