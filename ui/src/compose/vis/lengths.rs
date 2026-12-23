//! Run lengths (`viseng.lengths`): each engine alone and the race, timed on a copy of the universe
//! by run length, as its drawing has it (`ui/tools/vis/eng.js`): the timings taken and a bar of
//! how far it is; the times on logarithmic axes with a legend; every mark named, the timing being
//! taken ringed, the bar and what is being timed; maximized, the numbers it is drawn from, the
//! times and the speeds side by side, its terms and where it is read from.

use egui::{pos2, Color32, Pos2, Rect, Shape, Stroke};

use super::{
  marks::Reading,
  plot::{self, raised, Axis, Fmt, Plot},
  race::time_words,
  rgba, FaceId, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::app::{
  values::group,
  vis_lengths::{LengthsView, Phase, Timing, Who, LENGTHS},
  vis_race::{engine_colour, SesData},
};
use crate::compose::theme::Ink;
use crate::vis_set;

/// The terms Run lengths defines.
const RUN_LENGTH: (&str, &str) = (
  "Run length",
  "The generations run from the copy in one go. An engine's speed depends on it: the recursion needs a long run to pay for its memo, the GPU a run long enough to be worth its start.",
);
const ALONE: (&str, &str) = ("Alone", "One engine made to run the whole length, the others off.");
const RACE: (&str, &str) = ("The race", "The engines as a session runs them: racing, the first to finish a stride taking the state.");
const STRIDE: (&str, &str) = crate::terms::STRIDE.pair();

/// `2^k`, its exponent raised.
fn pow2(k: u32) -> String {
  format!("2{}", raised(k as i32))
}

/// Seconds to `small` places below one, `large` from there (`V.fx(v, v < 1 ? small : large)`).
fn secs(v: f64, small: usize, large: usize) -> String {
  format!("{:.*}", if v < 1.0 { small } else { large }, v)
}

/// Who's colour: the engine's, the race in the ink.
fn colour(w: Who) -> Color32 {
  w.kind().map_or(Ink::ink(), engine_colour)
}

/// What the foot says at its left: the timings taken (`gen` in the drawing).
pub fn taken_words(s: &SesData) -> String {
  match &s.lengths {
    Some(v) => format!("{} of {} timings taken", v.done.len(), v.planned()),
    None => format!("0 of {} timings taken", LENGTHS.len() * Who::ALL.len()),
  }
}

/// What the foot says the timing costs: it runs on a copy, and the seconds it took of those it
/// will take (`cost` in the drawing); at the first step only the seconds.
pub fn cost_words(s: &SesData, step: usize) -> String {
  let t = match s.lengths.as_deref() {
    None => "not started: F T times it".to_string(),
    Some(v) => match (v.phase, v.left) {
      (Phase::Timing | Phase::Copying, Some(left)) => format!("{} s of {} s", secs(v.spent, 1, 1), secs(v.spent + left, 1, 1)),
      (Phase::Timing | Phase::Copying, None) => format!("{} s so far", secs(v.spent, 1, 1)),
      (Phase::Done, _) => format!("{} s of {} s", secs(v.spent, 1, 1), secs(v.spent, 1, 1)),
      (Phase::Stopped, _) => format!("{} s, stopped", secs(v.spent, 1, 1)),
      (Phase::Failed, _) => "not timed".to_string(),
    },
  };
  if step == 0 {
    t
  } else {
    format!("on a copy of the universe · {t}")
  }
}

/// The time set for the timing, as a value: `a minute`, `5 minutes`, `30 seconds`.
fn limit_kv(seconds: f64) -> String {
  match crate::app::vis_lengths::limit_words(std::time::Duration::from_secs_f64(seconds.max(0.0))) {
    w if w == "minute" || w == "second" => format!("a {w}"),
    w => w,
  }
}

/// What is being done, in a caption's words (`doing` in the drawing).
fn doing(v: &LengthsView) -> String {
  if let Some(c) = v.current {
    return format!("timing {} on {} generations: {} s so far", c.who.name(), pow2(c.k), secs(c.seconds, 2, 1));
  }
  match v.phase {
    Phase::Copying => "copying the universe".to_string(),
    Phase::Timing => "between two timings".to_string(),
    Phase::Done => "every run length is timed".to_string(),
    Phase::Stopped => v.why.clone().unwrap_or_else(|| "stopped".to_string()),
    Phase::Failed => format!("not timed: {}", v.why.as_deref().unwrap_or("the copy was not made")),
  }
}

/// The legend: each engine's line and the race's, and with `more` the ring of the timing being
/// taken.
fn legend(pen: &Pen, more: bool) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v: Vec<(Color32, &'static str, Swatch)> = shown(pen).into_iter().map(|w| (colour(w), w.name(), Swatch::Line)).collect();
  if pen.printed {
    v.extend(super::paper::beside_keys());
  } else if more {
    v.push((Ink::hot(), "being timed now", Swatch::Ring));
  }
  v
}

/// Whose lines the settings show.
fn shown(pen: &Pen) -> Vec<Who> {
  let of = |w: Who| match w {
    Who::Recursion => &vis_set::L_HOST,
    Who::Cells => &vis_set::L_CELLS,
    Who::Gpu => &vis_set::L_GPU,
    Who::Race => &vis_set::L_RACE,
  };
  Who::ALL.into_iter().filter(|&w| pen.on(of(w))).collect()
}

/// How far the timing is, a bar four high (`bar` in the drawing): its fill lit, a spark at its end.
fn bar(pen: &mut Pen, share: f64, x: f32, y: f32, w: f32) {
  let mut bg = rgba(Ink::chrome());
  bg[3] *= 0.3;
  let read = || Reading::of(format!("{:.0} %", 100.0 * share.clamp(0.0, 1.0)), "of the timing is done").against("by the time it is expected to take");
  let fw = (w as f64 * share.clamp(0.0, 1.0)) as f32;
  pen.mark(Rect::from_min_size(pos2(x, y), egui::vec2(w, 4.0)), read, |ink| {
    ink.fill(x, y, w, 4.0, bg, 1.0);
    if fw > 0.0 {
      let lit = ink.light.at(0.5);
      ink.fill(x, y, fw, 4.0, rgba(Ink::glow()), lit);
    }
    ink.spark((x + fw).clamp(x + 1.6, x + w - 1.6), y + 2.0);
  });
}

/// The decades a logarithmic axis spans: from `lo` to `hi` at the least, wider where a value lies
/// outside them, `floor` to `ceil` at the most.
pub(super) fn decades_of(vals: impl Iterator<Item = f64>, lo: f64, hi: f64, floor: f64, ceil: f64) -> (f64, f64) {
  let (mut a, mut b) = (lo, hi);
  for v in vals.filter(|v| v.is_finite() && *v > 0.0) {
    a = a.min(10f64.powi(v.log10().floor() as i32));
    b = b.max(10f64.powi(v.log10().ceil() as i32));
  }
  (a.max(floor), b.min(ceil))
}

/// A time on the axis, as the drawing writes it: seconds from one, milliseconds below (the words'
/// face has no µ).
pub(super) fn time_tick(v: f64) -> String {
  if v >= 1.0 {
    format!("{} s", group(v.round() as u64))
  } else if v >= 1e-3 * 0.999 {
    format!("{} ms", (v * 1e3).round() as u64)
  } else {
    let ms = v * 1e3;
    let places = (-ms.log10()).ceil().max(1.0) as usize;
    format!("{ms:.places$} ms")
  }
}

/// A timing's value on a chart: its seconds, or (`speed`) its generations a second.
fn value(t: &Timing, speed: bool) -> Option<f64> {
  t.took.as_ref().ok().map(|&s| if speed { 2f64.powi(t.k as i32) / s.max(1e-12) } else { s })
}

/// A chart of the timings (`chart` in the drawing), `w × h` at `(x, y)`: the run length along, on
/// a logarithmic axis at each length timed; up, the seconds (or with `speed` the generations a
/// second) on decades that hold them. Each engine's line and the race's (dashed) through its marks,
/// lit; the timing being taken ringed where it has come to, lit, with a spark in the ring, or with
/// none being taken (and in the chart of speeds, where the ring is not drawn) the spark on the
/// newest mark. `fine`: the lengths between and the values between the decades as minor lines.
#[allow(clippy::too_many_arguments)]
fn chart(pen: &mut Pen, v: &LengthsView, x: f32, y: f32, w: f32, h: f32, speed: bool, fine: bool) {
  let gens = |k: u32| 2f64.powi(k as i32);
  let ks = if v.lengths.is_empty() { LENGTHS.to_vec() } else { v.lengths.clone() };
  let ticks: Vec<f64> = ks.iter().map(|&k| gens(k)).collect();
  let minor: Vec<f64> = if fine { ks.windows(2).filter(|p| p[1] > p[0] + 1).flat_map(|p| (p[0] + 1..p[1]).map(gens)).collect() } else { Vec::new() };
  let (first, last) = (ticks[0], ticks[ticks.len() - 1]);
  let xa = Axis { min: first / 1.5, max: last * 1.5, log: true, ticks, minor, fmt: Fmt::Two, label: Some("generations run".into()), grid: true, open: true };
  let current = v.current.filter(|_| !speed);
  // (as the paper printed it, Golly's times and the race's on the CPU alone beside the engines')
  let beside: Vec<f64> = if pen.printed {
    let r = &crate::results::results().race;
    let up = |g: u64, s: f64| if speed { g as f64 / s } else { s };
    r.rows.iter().flat_map(|w| [up(w.0, w.1.unwrap_or(r.golly_limit)), up(w.0, w.4 .0)]).collect()
  } else {
    Vec::new()
  };
  let ya = if speed {
    let (lo, hi) = decades_of(v.done.iter().filter_map(|t| value(t, true)).chain(beside.iter().copied()), 1e4, 1e6, 1.0, 1e18);
    Axis::decades(lo, hi, true).label("generations a second")
  } else {
    let (lo, hi) = decades_of(v.done.iter().filter_map(|t| value(t, false)).chain(current.map(|c| c.seconds)).chain(beside.iter().copied()), 1e-3, 100.0, 1e-6, 1e5);
    let (major, minor) = plot::decades(lo, hi);
    let words = major.iter().map(|&t| time_tick(t)).collect();
    Axis { min: lo, max: hi, log: true, ticks: major, minor: if fine { minor } else { Vec::new() }, fmt: Fmt::Words(words), label: Some("time".into()), grid: true, open: false }
  };
  let lo = ya.min;
  let p = Plot::new(x, y, w, h, 46.0, 14.0, 18.0, 30.0, xa, ya);
  p.axes(pen);
  let lit = pen.light.at(0.5);
  let mut newest: Option<Pos2> = None;
  for who in shown(pen) {
    let pts: Vec<Pos2> = ks.iter().filter_map(|&k| v.timing(k, who)).filter_map(|t| value(t, speed).map(|val| pos2(p.x(gens(t.k)), p.y(val.max(lo))))).collect();
    let c = rgba(colour(who));
    let of: Vec<&Timing> = ks.iter().filter_map(|&k| v.timing(k, who)).filter(|t| value(t, speed).is_some()).collect();
    let read = |i: usize| {
      let t = of[i];
      let of_t = |t: &Timing| t.took.as_ref().ok().copied();
      let val = value(t, speed).unwrap_or(0.0);
      let r = Reading::of(if speed { format!("{} generations a second", super::race::count_words(val)) } else { time_words(val) }, format!("{} on {} generations", who.name(), group(1u64 << t.k)));
      // (against the fastest of those timed on as many)
      let best = Who::ALL.iter().filter_map(|&w| v.timing(t.k, w).and_then(of_t).map(|s| (w, s))).min_by(|a, b| a.1.total_cmp(&b.1));
      match (best, of_t(t)) {
        (Some((w, _)), _) if w == who => r.against("the fastest of those timed on as many"),
        (Some((w, b)), Some(s)) if b > 0.0 => r.against(format!("{:.2}× the time of {}, the fastest on as many", s / b, w.name())),
        _ => r,
      }
    };
    pen.series(p.frame(), &pts, &read, |ink| {
      if who == Who::Race {
        ink.dashed(&pts, 1.6, (5.0, 3.0), c, lit);
      } else {
        ink.polyline(pts.clone(), 1.1, c, lit);
      }
      for &q in &pts {
        ink.disc(q, 2.6, c, lit);
      }
    });
  }
  if pen.printed {
    // (a chart of a log has no newest)
    return super::paper::beside_engines(pen, &p, speed, &|g, s| p.y(if speed { g as f64 / s } else { s }.max(lo)));
  }
  // the newest mark: the last timing taken that has one
  if let Some(t) = v.done.iter().rev().find(|t| t.took.is_ok()) {
    newest = value(t, speed).map(|val| pos2(p.x(gens(t.k)), p.y(val.max(lo))));
  }
  let ring = current.map(|c| pos2(p.x(gens(c.k)), p.y(c.seconds.max(lo))));
  if let (Some(r), Some(c)) = (ring, current) {
    let read = || Reading::of(format!("{} so far", time_words(c.seconds)), format!("{} on {} generations: being timed", c.who.name(), group(1u64 << c.k)));
    pen.mark(Rect::from_center_size(r, egui::vec2(8.0, 8.0)), read, |ink| ink.shape(Shape::circle_stroke(r, 4.0, Stroke::new(1.5, Color32::WHITE)), rgba(Ink::hot()), lit));
  }
  if let Some(at) = ring.or(newest) {
    pen.plain(Plain::Over, |ink| ink.spark(at.x, at.y));
  }
}

/// A timing not started: no mark on its axes.
fn unstarted() -> LengthsView {
  LengthsView { lengths: LENGTHS.to_vec(), done: Vec::new(), current: None, copy: None, phase: Phase::Copying, spent: 0.0, left: None, why: None, limit: 0.0 }
}

/// What a chart with no timing on it says, and how to start one.
const NOTHING_YET: &str = "nothing timed yet: F T times each engine and the race on a copy of the universe";

/// The reading (`V.read` with room for two digits): the timings taken, at the number's right what
/// they are of and what is being timed.
fn reading(pen: &mut Pen, v: Option<&LengthsView>, x: f32, bottom: f32) {
  let (n, planned) = v.map_or((0, LENGTHS.len() * Who::ALL.len()), |v| (v.done.len(), v.planned()));
  let number = n.to_string();
  let line2 = match v {
    None => "F T times them".to_string(),
    Some(v) => match (v.current, v.phase) {
      (Some(c), _) => format!("{} on {}", c.who.name(), pow2(c.k)),
      (None, Phase::Done) => "all of them".to_string(),
      (None, Phase::Copying) => "copying the universe".to_string(),
      (None, Phase::Timing) => "between two timings".to_string(),
      (None, Phase::Stopped) => "stopped".to_string(),
      (None, Phase::Failed) => "not timed".to_string(),
    },
  };
  let nw = pen.width(FaceId::VisRead, &number, 0.0).max(pen.width(FaceId::VisRead, "00", 0.0));
  pen.big(&number, &format!("timings taken: {line2}\nof {planned}"), x, bottom - 34.0);
  let lh = 12.5;
  let wx = x + nw + 10.0;
  let top = bottom - 3.0 - 2.0 * lh;
  pen.line(FaceId::VisCap, FaceId::VisCapNum, &format!("of {planned} timings taken"), wx, top, lh, rgba(Ink::ink2()), 1.0);
  pen.line(FaceId::VisCap, FaceId::VisCapNum, &line2, wx, top + lh, lh, rgba(Ink::ink2()), 1.0);
}

/// Run lengths (`viseng.lengths`).
pub fn lengths(pen: &mut Pen, b: Rect, step: usize, got: &super::Got) {
  let Some(s) = got.data.downcast_ref::<SesData>() else { return };
  let (x, y, w) = (b.min.x, b.min.y, b.width());
  let v = s.lengths.as_deref();
  match step {
    0 if pen.printed => super::paper::lengths_reading(pen, b),
    0 => {
      reading(pen, v, x, y + 34.0);
      bar(pen, v.map_or(0.0, |v| v.share()), x, y + 40.0, w);
    }
    1 | 2 if v.is_none() => {
      // nothing timed yet: the axes as they will be, and how to start it
      let ph = (b.height() - 24.0).max(80.0);
      chart(pen, &unstarted(), x, y, w, ph, false, step >= 2);
      pen.cap(NOTHING_YET, x, y + ph + 8.0, Ink::ink3());
    }
    1 | 2 if pen.printed => {
      let v = v.expect("a timing");
      let ks = legend(pen, false);
      let rows = pen.keys_rows(&ks, w);
      let ph = (b.height() - 8.0 - rows as f32 * (CAP_LINE + 4.0)).max(80.0);
      chart(pen, v, x, y, w, ph, false, step >= 2);
      pen.keys_in(&ks, x, y + ph + 8.0, w);
    }
    1 => {
      let v = v.expect("a timing");
      let ph = (b.height() - 24.0).max(80.0);
      chart(pen, v, x, y, w, ph, false, false);
      let ks = legend(pen, false);
      pen.keys(&ks, x, y + ph + 8.0);
    }
    2 => {
      let v = v.expect("a timing");
      let ph = (b.height() - 56.0).max(100.0);
      chart(pen, v, x, y, w, ph, false, true);
      let ly = y + ph + 8.0;
      let ks = legend(pen, true);
      pen.keys(&ks, x, ly);
      bar(pen, v.share(), x, ly + CAP_LINE + 8.0, w);
      pen.cap(&doing(v), x, ly + CAP_LINE + 8.0 + 4.0 + 8.0, Ink::ink2());
    }
    _ => lengths_max(pen, b, v),
  }
}

/// Run lengths maximized: at the left the numbers it is drawn from and the seconds as they are
/// measured; in the middle the times and the speeds side by side, the bar and what is being
/// timed; at the right its terms and where it is read from. With nothing timed yet the same, its
/// numbers dashes.
fn lengths_max(pen: &mut Pen, b: Rect, timed: Option<&LengthsView>) {
  let none = unstarted();
  let v = timed.unwrap_or(&none);
  // (as the paper printed it, with a column more: Golly's)
  let parts = pen.wide_terms(b, if pen.printed { 340.0 } else { 300.0 }, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  pen.part(super::Part::Left);
  let dash = || "–".to_string();
  let lw = parts.left.width();
  let (being, on, so_far) = match v.current {
    Some(c) => (c.who.name().to_string(), format!("{} generations", group(1u64 << c.k)), format!("{} s", secs(c.seconds, 2, 2))),
    None => (
      match v.phase {
        _ if timed.is_none() => "nothing yet".to_string(),
        Phase::Done => "nothing: it is done".to_string(),
        Phase::Copying => "nothing yet: the copy".to_string(),
        Phase::Timing => "nothing, between two".to_string(),
        Phase::Stopped => format!("nothing: {}", v.why.as_deref().unwrap_or("stopped")),
        Phase::Failed => "nothing: not timed".to_string(),
      },
      dash(),
      dash(),
    ),
  };
  let log = &crate::results::results().race;
  let mut rows = vec![
    KvRow::Head("The timing"),
    KvRow::Row("timings taken", format!("{} of {}", v.done.len(), v.planned()), None),
    KvRow::Row("time spent", format!("{} s", secs(v.spent, 1, 1)), None),
    KvRow::Row("it will take", v.left.map_or_else(dash, |l| format!("{} s", secs(v.spent + l, 1, 1))), None),
    KvRow::Row("it stops after", timed.map_or_else(dash, |v| limit_kv(v.limit)), None),
    KvRow::Row("being timed", being, None),
    KvRow::Row("on a run of", on, None),
    KvRow::Row("so far", so_far, None),
  ];
  match &v.copy {
    Some(c) => {
      rows.push(KvRow::Row("a copy of", c.name.clone(), None));
      rows.push(KvRow::Row("at generation", group(c.generation), None));
      rows.push(KvRow::Row("its live cells", group(c.population.min(u64::MAX as u128) as u64), None));
    }
    None => rows.push(KvRow::Row("a copy of", dash(), None)),
  }
  if pen.printed {
    rows = vec![
      KvRow::Head("The paper's runs"),
      KvRow::Row("pattern", log.pattern.clone(), None),
      KvRow::Row("rule", log.rule.clone(), None),
      KvRow::Row("run lengths", log.rows.len().to_string(), None),
      KvRow::Row("Golly was given, a configuration", time_words(log.golly_limit), None),
    ];
  }
  rows.push(KvRow::Head("At the longest run timed"));
  let whole = v.longest_whole();
  rows.push(KvRow::Row("generations", whole.map_or_else(dash, |k| group(1u64 << k)), None));
  let alone: Vec<(Who, f64)> = whole.map_or_else(Vec::new, |k| Who::ALL[..3].iter().filter_map(|&w| v.timing(k, w).and_then(|t| t.took.as_ref().ok()).map(|&s| (w, s))).collect());
  let race = whole.and_then(|k| v.timing(k, Who::Race)).and_then(|t| t.took.as_ref().ok().copied());
  match alone.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)) {
    Some((w, s)) => rows.push(KvRow::Swatch("the fastest engine alone", format!("{}, {}", w.name(), time_words(s)), colour(w))),
    None => rows.push(KvRow::Row("the fastest engine alone", dash(), None)),
  }
  rows.push(KvRow::Row("the race", race.map_or_else(dash, time_words), None));
  let slowest = alone.iter().map(|a| a.1).fold(f64::NAN, f64::max);
  rows.push(KvRow::Row(
    "the race against the slowest",
    match race {
      Some(r) if r > 0.0 && slowest.is_finite() => format!("{:.1}× faster", slowest / r),
      _ => dash(),
    },
    None,
  ));
  let mut ly = y + pen.kv_list(&rows, x, y, lw) + 18.0;
  ly += pen.h("Seconds, as they are measured", x, ly, lw) + 8.0;
  let ks = if v.lengths.is_empty() { LENGTHS.to_vec() } else { v.lengths.clone() };
  let on: Vec<usize> = v.current.and_then(|c| ks.iter().position(|&k| k == c.k)).into_iter().collect();
  let golly = |k: u32| log.rows.iter().find(|r| r.0 == 1u64 << k).and_then(|r| r.1);
  let table: Vec<Vec<Td>> = ks
    .iter()
    .map(|&k| {
      let mut row = vec![Td::num(if pen.printed { pow2(k) } else { group(1u64 << k) })];
      if pen.printed {
        row.push(golly(k).map_or_else(|| Td::dim("–"), |s| Td::num(secs(s, 3, 2))));
      }
      for w in Who::ALL {
        row.push(match v.timing(k, w) {
          Some(t) => match &t.took {
            Ok(s) => Td::num(secs(*s, 4, 2)),
            Err(_) => Td::dim("–"),
          },
          None if v.current.is_some_and(|c| c.k == k && c.who == w) => Td::num("…"),
          None => Td::num(""),
        });
      }
      row
    })
    .collect();
  let printed = pen.printed;
  let read = |r: usize| {
    let k = ks[r];
    let took = |w: Who| v.timing(k, w).and_then(|t| t.took.as_ref().ok()).copied();
    let race = took(Who::Race).map_or_else(|| "not timed yet".to_string(), time_words);
    let alone: Vec<String> = Who::ALL.iter().filter(|&&w| w != Who::Race).filter_map(|&w| took(w).map(|s| format!("{} {}", w.name(), time_words(s)))).collect();
    let r = Reading::of(race, format!("the race on {} generations", group(1u64 << k)));
    if alone.is_empty() {
      r
    } else if printed {
      r.against(format!("alone: {}; Golly {}", alone.join(", "), golly(k).map_or_else(|| "did not finish".to_string(), time_words)))
    } else {
      r.against(format!("alone: {}", alone.join(", ")))
    }
  };
  let heads: &[&str] = if pen.printed { &["generations", "Golly", "recursion", "tiles", "GPU", "race"] } else { &["generations", "recursion", "plain cells", "GPU tiles", "the race"] };
  ly += pen.table(heads, &table, &on, (x, ly, lw), &|_| None, &read);
  // the timings not taken, and why: each engine's once
  let mut seen: Vec<Who> = Vec::new();
  for t in &v.done {
    if let (Err(why), false) = (&t.took, seen.contains(&t.who)) {
      seen.push(t.who);
      ly += 6.0 + pen.note(&format!("{} not timed: {why}", t.who.name()), x, ly + 6.0, lw);
    }
  }
  // the middle: the legend and what the axes are; the times and the speeds; the bar and what is
  // being timed
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  let ks_legend = legend(pen, true);
  pen.keys(&ks_legend, mx, y);
  let note = "all axes logarithmic: a decade a step, the dashed lines between at 2 to 9";
  let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note);
  if pen.keys_width(&ks_legend) + 24.0 + nw <= mw {
    pen.cap(note, mx + mw - nw, y, Ink::ink3());
  }
  // the charts as the drawing has them, 760 high, smaller where the room is
  let top = y + 30.0;
  let room = b.max.y - top - (12.0 + 4.0 + 8.0 + CAP_LINE);
  let half = ((mw - 24.0) / 2.0).floor();
  // (as the paper printed it, as tall as the room, to a quarter more than it is wide)
  let ch = if pen.printed { room.min(1.25 * half).max(200.0) } else { room.clamp(200.0, 760.0) }.floor();
  chart(pen, v, mx, top, half, ch, false, true);
  chart(pen, v, mx + half + 24.0, top, half, ch, true, true);
  let by = top + ch + 12.0;
  let terms: &[(&str, &str)] = if pen.printed { &[RUN_LENGTH, ALONE, RACE] } else { &[RUN_LENGTH, ALONE, RACE, STRIDE] };
  if pen.printed {
    pen.cap("a ring: the race on the CPU alone, in the colour of the engine that finished first · an arrow: Golly did not finish in the time it was given", mx, by, Ink::ink2());
  } else {
  bar(pen, timed.map_or(0.0, |v| v.share()), mx, by, mw);
  pen.cap(&timed.map_or_else(|| NOTHING_YET.to_string(), doing), mx, by + 4.0 + 8.0, if timed.is_some() { Ink::ink2() } else { Ink::ink3() });
  }
  // the right: the terms, where it is read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = y + pen.terms(terms, rx, y, rw) + 18.0;
  if pen.printed {
    let l = &crate::results::results().logs["race"];
    pen.read_from(&format!("The paper's own log, `{}`, measured {} on one machine ({}): each engine alone, the race with the GPU in it and on the CPU alone, and Golly at the best of its configurations, each on a run of its own from the pattern as it is loaded. Every final state equals Golly's.", l.path, l.date, crate::results::results().machine), rx, ry, rw);
  } else {
    pen.read_from(crate::app::vis_lengths::LENGTHS_READ, rx, ry, rw);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_times_ticks_are_written_as_the_drawing_writes_them() {
    let w: Vec<String> = [1e-3, 1e-2, 0.1, 1.0, 10.0, 100.0, 1000.0].iter().map(|&v| time_tick(v)).collect();
    assert_eq!(w, ["1 ms", "10 ms", "100 ms", "1 s", "10 s", "100 s", "1,000 s"]);
    assert_eq!(time_tick(1e-4), "0.1 ms");
    assert_eq!(time_tick(1e-6), "0.001 ms");
  }

  #[test]
  fn an_axis_holds_its_values_in_whole_decades_the_drawings_at_the_least() {
    assert_eq!(decades_of([0.006, 38.7].into_iter(), 1e-3, 100.0, 1e-6, 1e5), (1e-3, 100.0));
    assert_eq!(decades_of([2e-5, 380.0].into_iter(), 1e-3, 100.0, 1e-6, 1e5), (1e-5, 1000.0));
    assert_eq!(decades_of([1e-9].into_iter(), 1e-3, 100.0, 1e-6, 1e5), (1e-6, 100.0));
    assert_eq!(decades_of([f64::INFINITY, 0.0, -1.0].into_iter(), 1e4, 1e6, 1.0, 1e18), (1e4, 1e6));
  }
}
