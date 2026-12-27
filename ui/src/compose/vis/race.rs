//! The session's visuals (`viseng.holder`, `viseng.race`): who held the state along the wall's time
//! and what it did to the rate, and every race the universe held, its contenders side by side. As
//! their drawings have them (`ui/tools/vis/eng.js`), from the session as the app keeps it
//! ([`crate::app::vis_race`]).

use egui::{epaint::Shape, pos2, Color32, Rect, Stroke};
use ghl::EngineKind;

use super::{
  marks::Reading,
  plot::{self, Anchor, Axis, Fmt, Plot},
  rgba, FaceId, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::app::{
  values::group,
  vis_race::{engine_colour, engine_does, engine_name, pace, Family, Race, SesPoint, SesData},
};
use crate::compose::theme::Ink;
use crate::nodata::NoData;
use crate::vis_set;
use super::Got;

/// The terms the session's visuals define (`SES_TERMS`).
const HOLDER: (&str, &str) = ("Holder", "The engine that has the universe's state and steps it. Every engine is exact, so which one holds the state changes the speed and nothing else.");
const RACE: (&str, &str) = (
  "Race",
  "The holder against the other engines, all from one state: the first to finish a stride takes the state. Held when a timer runs out (a second at first, doubling to sixteen), when the pace changes twofold, and on asking.",
);
const STRIDE: (&str, &str) = ("Stride", "The generations the holder runs before it looks up: long enough to be fast, short enough for a frame.");
const RATE: (&str, &str) = ("Rate", "Generations a second, as the session measures them over its last strides.");
const COPY: (&str, &str) = (
  "Copy",
  "What a race costs before it starts: the state handed to the engines that do not hold it. A state too large to hand over within the pause a stride may take is a race not held.",
);

/// What the foot of a session's visual says it costs: the status, read twenty times a second (at
/// the first step the part after the ` · `).
pub fn cost_words(step: usize) -> String {
  let every = (1.0 / crate::app::vis_race::SES_EVERY).round();
  if step == 0 {
    format!("read {every:.0} times a second")
  } else {
    format!("the session's status · read {every:.0} times a second")
  }
}

/// A count as the visuals' words write it: in full to a thousand million million, past it its first
/// figures times a power of ten (a rate of a universe the recursion runs far ahead of, an empty
/// one's).
pub fn count_words(v: f64) -> String {
  let v = v.max(0.0);
  if !v.is_finite() {
    return "–".into();
  }
  if v < 1e15 {
    return group(v.round() as u64);
  }
  power_words(v)
}

/// A number as its first two figures and its power of ten.
fn power_words(v: f64) -> String {
  let e = v.log10().floor() as i32;
  let m = v / 10f64.powi(e);
  // (9.96 rounds up to the next power)
  let (m, e) = if (m * 10.0).round() >= 100.0 { (1.0, e + 1) } else { (m, e) };
  format!("{:.1} × 10{}", m, super::plot::raised(e))
}

/// A time as the visuals' words write it (`V.time`; below a millisecond in ms, three places: the
/// words' face has no µ; from an hour on in hours, and from two days on in days).
pub fn time_words(s: f64) -> String {
  let us = s * 1e6;
  let fx = |v: f64, d: i32| {
    let p = 10f64.powi(d);
    format!("{:.*}", d as usize, (v * p).round() / p)
  };
  if us < 999.5 {
    format!("{} ms", fx(us / 1e3, 3))
  } else if us < 9950.0 {
    format!("{} ms", fx(us / 1e3, 1))
  } else if us < 999_500.0 {
    format!("{} ms", group((us / 1e3).round() as u64))
  } else if s < 3600.0 {
    format!("{} s", fx(s, 2))
  } else if s < 2.0 * 86_400.0 {
    format!("{} h", fx(s / 3600.0, 1))
  } else {
    let days = s / 86_400.0;
    format!("{} days", if days < 1000.0 { fx(days, 1) } else { group(days.round() as u64) })
  }
}

/// Seconds as the drawings' tables write them (`V.fx(t, 1)`: a half rounded up, as `toFixed`); from an
/// hour on, as hours, minutes and seconds.
fn secs(t: f64) -> String {
  if t >= 3600.0 {
    let s = t as u64;
    return format!("{}:{:02}:{:02}", group(s / 3600), s / 60 % 60, s % 60);
  }
  format!("{:.1} s", (t.max(0.0) * 10.0).round() / 10.0)
}

/// A stride's tick: its generations in full where the room left of the axis holds them, else as a
/// rate's.
fn stride_tick(v: f64) -> String {
  if v < 1e6 {
    group(v as u64)
  } else {
    short(v)
  }
}

/// A count's tick on a chart whose axis is linear: in full while it is short.
pub(super) fn count_tick(v: f64) -> String {
  if v < 1e4 {
    group(v.round() as u64)
  } else {
    short(v)
  }
}

/// A count in a table's cell: in full up to six figures, then as millions and more ([`short`]).
pub(super) fn brief(n: u64) -> String {
  if n < 1_000_000 {
    group(n)
  } else {
    short(n as f64)
  }
}

/// A rate's tick: thousands as `k`, millions as `M` (`160k`, `2.5M`).
fn short(v: f64) -> String {
  let trim = |x: f64| {
    let s = format!("{x:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
  };
  match v.abs() {
    0.0 => "0".into(),
    // (past the letters: its first figures and its power of ten)
    a if a >= 1e15 => {
      let e = a.log10().floor() as i32;
      format!("{}·10{}", trim((v / 10f64.powi(e) * 10.0).round() / 10.0), super::plot::raised(e))
    }
    a if a >= 1e12 => format!("{}T", trim(v / 1e12)),
    a if a >= 1e9 => format!("{}G", trim(v / 1e9)),
    a if a >= 1e6 => format!("{}M", trim(v / 1e6)),
    a if a >= 1e3 => format!("{}k", trim(v / 1e3)),
    _ => trim(v),
  }
}

/// A linear scale from 0 for values up to `most`, in about `n` steps, each 1, 2, 2.5, 4 or 5 times
/// a power of ten (the drawing's 0 to 160k: by 20k in eight, by 40k in four): its top and its ticks.
pub fn scale(most: f64, n: usize) -> (f64, Vec<f64>) {
  let most = if most.is_finite() && most > 0.0 { most } else { 1.0 };
  let raw = most / n as f64;
  let p = 10f64.powf(raw.log10().floor());
  let step = [1.0, 2.0, 2.5, 4.0, 5.0, 10.0].iter().map(|m| m * p).find(|&s| s >= raw * (1.0 - 1e-9)).unwrap_or(10.0 * p);
  let k = (most / step - 1e-9).ceil().max(1.0) as usize;
  (k as f64 * step, (0..=k).map(|i| i as f64 * step).collect())
}

/// A scale of generations a stride: its step a power of two (the drawing's by 64), about nine of
/// them.
pub fn stride_scale(most: f64) -> (f64, Vec<f64>) {
  let most = most.max(1.0);
  let step = 2f64.powf((most / 9.0).log2().ceil()).max(1.0);
  let k = (most / step - 1e-9).ceil().max(1.0) as usize;
  (k as f64 * step, (0..=k).map(|i| i as f64 * step).collect())
}

/// Where Holder's picture goes, and what it shows.
#[derive(Clone, Copy)]
struct Pic {
  /// the seconds it spans, to now
  span: f64,
  /// a tick every five seconds, the values' scale in eight
  fine: bool,
  /// the races as ticks under the band, and where the state changed hands, who took it
  races: bool,
  /// the band of holders over it
  band: bool,
  /// the stride's generations in place of the rate
  stride: bool,
}

/// Holder's picture (`picture` in its drawing): the band of holders along the last `span` seconds,
/// eight high at eight from the top, its words at its left; under it a series of the session on
/// axes (`l` 44, `r` 10, `t` 40, or 18 with no band, `b` 30). Lit: the series, its newest sample
/// ringed with a spark in the ring; the band's part of now, the engine that holds the run, at the
/// peak.
fn picture(pen: &mut Pen, s: &SesData, x: f32, y: f32, w: f32, h: f32, o: Pic) {
  // (its settings: how far back it goes, the races)
  let o = Pic { span: vis_set::SPANS[pen.opt(&vis_set::SPAN) as usize].unwrap_or(o.span), races: o.races && pen.on(&vis_set::RACE_TICKS), ..o };
  let now = s.now;
  let from = now - o.span;
  let pts: Vec<&SesPoint> = s.log.points.iter().filter(|p| p.at >= from - 1e-9 && p.at <= now + 1e-9).collect();
  let val = |p: &SesPoint| if o.stride { p.stride.0 as f64 } else { p.rate };
  let most = pts.iter().map(|p| val(p)).fold(0.0, f64::max);
  let (top, ticks) = if o.stride { stride_scale(most) } else { scale(most, if o.fine { 8 } else { 4 }) };
  // (a tick every five seconds, or every fifteen; over less than a minute closer, about as many)
  let step = match (o.fine, o.span) {
    (true, s) if s >= 60.0 => 5.0,
    (false, s) if s >= 60.0 => 15.0,
    (true, s) => (s / 10.0).ceil(),
    (false, s) => s / 2.0,
  };
  let n = (o.span / step).round() as usize;
  let xt: Vec<f64> = (0..=n).map(|k| -o.span + k as f64 * step).collect();
  let xw: Vec<String> = xt.iter().map(|&v| if v.abs() < 1e-9 { "now".into() } else { format!("−{:.0} s", -v) }).collect();
  let yw: Vec<String> = ticks.iter().map(|&v| if o.stride { stride_tick(v) } else { short(v) }).collect();
  let xa = Axis::linear(-o.span, 0.0, xt).label("seconds ago").fmt(Fmt::Words(xw));
  // (a rate on a logarithmic axis from the decade under the least there was, but for a run standing)
  let ya = if !o.stride && pen.opt(&vis_set::Y_RATE) == 1 {
    let least = pts.iter().map(|p| p.rate).filter(|&r| r > 0.0).fold(f64::INFINITY, f64::min);
    let lo = if least.is_finite() { 10f64.powi(least.max(1.0).log10().floor() as i32) } else { 1.0 };
    let (major, minor) = plot::decades(lo, super::eng::decade_above(most).max(lo * 10.0));
    // (a run of many decades: a tick every so many of them, no more than eight)
    let every = major.len().div_ceil(8);
    let ticks: Vec<f64> = major.iter().copied().step_by(every).collect();
    let words = ticks.iter().map(|&v| short(v)).collect();
    let hi = major.last().copied().unwrap_or(lo * 10.0);
    Axis { min: lo, max: hi, log: true, ticks, minor: if o.fine && every == 1 { minor } else { Vec::new() }, fmt: Fmt::Words(words), label: Some("generations a second".into()), grid: true, open: false }
  } else {
    Axis::linear(0.0, top, ticks).label(if o.stride { "generations a stride" } else { "generations a second" }).fmt(Fmt::Words(yw))
  };
  let p = Plot::new(x, y, w, h, 44.0, 10.0, if o.band { 40.0 } else { 18.0 }, 30.0, xa, ya);
  p.axes(pen);
  let by = y + 8.0;
  let tx = |t: f64| p.x(t - now);
  if o.band {
    plot::text(pen, "holds", p.left() - 7.0, by + 8.0, Anchor::End, Ink::ink3());
    // the holders' runs: each from its first point to the next run's, the last to now
    let peak = pen.light.at(1.0);
    let mut i = 0;
    while i < pts.len() {
      let mut k = i;
      while k + 1 < pts.len() && pts[k + 1].holder == pts[i].holder {
        k += 1;
      }
      let xa = tx(pts[i].at.max(from));
      let last = k + 1 >= pts.len();
      let xb = if last { tx(now) } else { tx(pts[k + 1].at) };
      let c = rgba(engine_colour(pts[i].holder));
      let (t0, t1) = (pts[i].at.max(from), if last { now } else { pts[k + 1].at });
      let read = || {
        let to = if last { "and holds it now".to_string() } else { format!("to {} ago", secs(now - t1)) };
        Reading::of(engine_name(pts[i].holder), format!("held the state from {} ago {to}", secs(now - t0))).against(format!("{} of the {} shown", secs(t1 - t0), secs(o.span)))
      };
      let w = (xb - xa).max(1.0);
      pen.mark(Rect::from_min_size(pos2(xa, by), egui::vec2(w, 8.0)), read, |ink| ink.fill(xa, by, w, 8.0, c, if last { peak } else { 1.0 }));
      i = k + 1;
    }
  }
  let lit = pen.light.at(0.5);
  let line: Vec<egui::Pos2> = pts.iter().map(|q| pos2(tx(q.at), p.y(val(q)))).collect();
  let read = |i: usize| {
    let (q, last) = (pts[i], pts[pts.len() - 1]);
    let (v, unit) = if o.stride { (group(q.stride.0), "generations a stride") } else { (count_words(q.rate), "generations a second") };
    let r = Reading::of(format!("{v} {unit}"), format!("{} ago, held by {}", secs(now - q.at), engine_name(q.holder)));
    if val(last) > 0.0 && i + 1 < pts.len() { r.against(format!("{:.2}× what it is now", val(q) / val(last))) } else { r }
  };
  pen.series(p.frame(), &line, &read, |ink| {
    ink.polyline(line.clone(), 1.1, rgba(Ink::holo2()), lit);
    if let Some(&l) = line.last() {
      ink.shape(Shape::circle_stroke(l, 3.5, Stroke::new(1.5, Color32::WHITE)), rgba(Ink::hot()), lit);
      ink.spark(l.x, l.y);
    }
  });
  // the races: a stem under the band a race held, the hot one taller where the state changed
  // hands, with who took it (the newest first, a name where it leaves room for it)
  if o.races {
    let mut taken: Vec<(f32, f32)> = Vec::new();
    for r in s.log.held().rev() {
      if r.at > now + 1e-9 || r.at < from {
        continue;
      }
      let rx = tx(r.at).round() + 0.5;
      let mut kept = rgba(Ink::chrome());
      kept[3] *= 0.7;
      let (foot, c) = if r.taken().is_some() { (by + 25.0, rgba(Ink::hot())) } else { (by + 15.0, kept) };
      pen.mark(Rect::from_min_max(pos2(rx - 0.5, by + 9.0), pos2(rx + 0.5, foot)), || race_reading(s, r), |ink| ink.vline(rx, by + 9.0, foot, None, c, false));
      if let Some(to) = r.taken().filter(|_| o.band) {
        let words = format!("{} the state", engine_does(to, "take"));
        let ww = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &words);
        let end = rx > p.right() - 150.0;
        let (a, b) = if end { (rx - 5.0 - ww, rx - 5.0) } else { (rx + 5.0, rx + 5.0 + ww) };
        if !taken.iter().any(|&(l, r)| a < r + 8.0 && b > l - 8.0) {
          plot::text(pen, &words, if end { rx - 5.0 } else { rx + 5.0 }, by + 24.0, if end { Anchor::End } else { Anchor::Start }, Ink::hot());
          taken.push((a, b));
        }
      }
    }
  }
}

/// The engines that may hold the state, as keys: plain cells, the GPU's, the recursion, where the
/// rule and the machine let them run (`legend` in Holder's drawing), the rate's line, and a race's.
fn legend(s: &SesData, races: bool) -> Vec<(Color32, String, Swatch)> {
  let mut v = Vec::new();
  let can = |f: Family| s.circuit.engines.iter().any(|e| Family::of(e.kind) == f && e.off.is_none());
  if can(Family::Tiles) {
    v.push((engine_colour(EngineKind::HostCells), engine_name(EngineKind::HostCells).to_string(), Swatch::Square));
  }
  if can(Family::Gpu) {
    // the GPU's kernel that held the state, or the one it holds with at first
    let k = s.log.points.iter().rev().map(|p| p.holder).find(|k| Family::of(*k) == Family::Gpu).unwrap_or(EngineKind::GpuSharedTile);
    v.push((engine_colour(k), engine_name(k).to_string(), Swatch::Square));
  }
  v.push((engine_colour(EngineKind::Host), engine_name(EngineKind::Host).to_string(), Swatch::Square));
  v.push((Ink::holo2(), "the rate".into(), Swatch::Line));
  if races {
    v.push((Ink::chrome(), "a race held".into(), Swatch::Line));
  }
  v
}

/// Keys as the pen takes them.
fn keys_of(v: &[(Color32, String, Swatch)]) -> Vec<(Color32, &str, Swatch)> {
  v.iter().map(|(c, t, k)| (*c, t.as_str(), *k)).collect()
}

/// A race: who took the state, or kept it; when, and among whom; of one not held, why.
fn race_reading(s: &SesData, r: &Race) -> Reading {
  let end = match r.taken() {
    _ if !r.rec.held => "not held".to_string(),
    Some(w) => format!("{} the state", engine_does(w, "take")),
    None if r.rec.winner.is_some() => format!("{} the state", engine_does(r.rec.king, "keep")),
    None => "undecided".to_string(),
  };
  let among: Vec<&str> = r.rec.contenders.iter().map(|c| engine_name(c.engine)).collect();
  let v = Reading::of(end, format!("race {}, {} into the session, from generation {}", group(r.rec.seq), secs(s.second(r.at)), group(r.rec.from)));
  if let Some(why) = r.unheld() {
    return v.against(why);
  }
  if among.is_empty() { v } else { v.against(format!("among {}; the copy took {}", among.join(", "), time_words(r.rec.copy.as_secs_f64()))) }
}

/// A caption led by a swatch of eight, six before its words (`sw8`), its foot on their baseline;
/// lit as `light` says. Its width.
fn swatched(pen: &mut Pen, c: Color32, words: &str, x: f32, top: f32, light: f32, color: Color32) -> f32 {
  let base = pen.baseline(FaceId::VisCap, top, CAP_LINE);
  pen.plain(Plain::Beside, |ink| ink.fill(x, base - 8.0, 8.0, 8.0, rgba(c), light));
  14.0 + pen.cap(words, x + 14.0, top, color)
}

/// Holder (`viseng.holder`): its one reading; the band and the rate; with the races and the legend;
/// maximized, the numbers it is drawn from, the races as a table, the stride as a series.
pub fn holder(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(s) = got.data.downcast_ref::<SesData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let Some(now) = s.now_point().copied() else { return };
  let who = format!("{} the state", engine_does(now.holder, "hold"));
  let hc = engine_colour(now.holder);
  let rate = count_words(now.rate);
  match step {
    0 => {
      // the reading: the rate, and two lines at its right, the holder's swatch lit at the peak; the
      // rate in full and the words as drawn where they fit, else as a power of ten, and in short
      let bottom = y + (b.height() - 4.0).max(34.0).min(b.height());
      let bottom = bottom.min(y + 34.0 + (b.height() - 34.0).max(0.0));
      let width = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
      let power = if now.rate >= 1e6 { power_words(now.rate) } else { rate.clone() };
      let (long, short) = (("generations a second", who.as_str()), ("gens/s", engine_name(now.holder)));
      let forms = [(&rate, long), (&power, long), (&rate, short), (&power, short)];
      let fits = |pen: &Pen, (n, (a, b2)): (&String, (&str, &str))| pen.width(FaceId::VisRead, n, 0.0) + 10.0 + width(pen, a).max(14.0 + width(pen, b2)) <= b.width();
      let (rate, (per, who)) = forms.into_iter().find(|&f| fits(pen, f)).unwrap_or(forms[3]);
      let nw = pen.big(rate, &format!("{per}\n{who}"), x, bottom - 34.0);
      let wx = x + nw + 10.0;
      let lh = 12.5;
      let t0 = bottom - 3.0 - 2.0 * lh;
      pen.line(FaceId::VisCap, FaceId::VisCapNum, per, wx, t0, lh, rgba(Ink::ink2()), 1.0);
      let base = pen.baseline(FaceId::VisCap, t0 + lh, lh);
      let peak = pen.light.at(1.0);
      pen.plain(Plain::Beside, |ink| ink.fill(wx, base - 8.0, 8.0, 8.0, rgba(hc), peak));
      pen.line(FaceId::VisCap, FaceId::VisCapNum, who, wx + 14.0, t0 + lh, lh, rgba(Ink::ink2()), 1.0);
    }
    1 => {
      let ph = (b.height() - 26.0).max(80.0);
      picture(pen, s, x, y, b.width(), ph, Pic { span: 60.0, fine: false, races: false, band: true, stride: false });
      let cy = y + ph + 8.0;
      swatched(pen, hc, &who, x, cy, 1.0, Ink::ink2());
      let words = format!("{rate} generations a second");
      let ww = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &words);
      pen.cap(&words, b.max.x - ww, cy, Ink::ink2());
    }
    2 => {
      let ph = (b.height() - 30.0).max(120.0);
      picture(pen, s, x, y, b.width(), ph, Pic { span: 60.0, fine: true, races: true, band: true, stride: false });
      let cy = y + ph + 10.0;
      let words = format!("{who} · {rate} generations a second · {} races held", group(now.held));
      let ks = legend(s, pen.on(&vis_set::RACE_TICKS));
      let ks = keys_of(&ks);
      let kw = pen.keys_width(&ks);
      // (the words give way to the keys: cut at their last whole part where both do not fit)
      let room = b.width() - kw - 16.0;
      let words = fit_parts(pen, &words, room - 14.0);
      swatched(pen, hc, &words, x, cy, 1.0, Ink::ink2());
      pen.keys(&ks, b.max.x - kw, cy);
    }
    _ => holder_max(pen, b, s, &now),
  }
}

/// Words of parts joined by ` · `, as many of the first as fit `room`.
fn fit_parts(pen: &Pen, words: &str, room: f32) -> String {
  let parts: Vec<&str> = words.split(" · ").collect();
  for n in (1..=parts.len()).rev() {
    let t = parts[..n].join(" · ");
    if n == 1 || pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t) <= room {
      return t;
    }
  }
  words.to_string()
}

/// The races held, the newest first.
fn races_held(s: &SesData, n: usize) -> Vec<&Race> {
  s.log.held().rev().filter(|r| r.at <= s.now + 1e-9).take(n).collect()
}

/// The races, the newest first, as Races has them in its tables: those held, and among them, greyed ([`race_row`]), those that were due or
/// asked for and not held.
fn race_rows(s: &SesData, n: usize) -> Vec<&Race> {
  s.log.races.iter().rev().map(|r| &**r).filter(|r| r.at <= s.now + 1e-9).take(n).collect()
}

/// A race's row: `cells` as they are, or of one that was not held greyed, its engine without a swatch.
fn race_row(r: &Race, cells: Vec<Td>) -> Vec<Td> {
  if r.rec.held {
    return cells;
  }
  cells.into_iter().map(|t| Td { color: Ink::ink3(), swatch: None, ..t }).collect()
}

/// An engine among a table's cells: its swatch and its name.
fn eng_td(k: EngineKind) -> Td {
  Td::swatch(engine_name(k), engine_colour(k))
}

/// Who won a race, among a table's cells: the winner, `keeps it` where it held the state already,
/// `undecided` where the race was cut short, `not held` where there was none.
fn won_td(r: &Race) -> Td {
  match r.rec.winner {
    _ if !r.rec.held => Td::dim("not held"),
    Some(w) if w == r.rec.king => Td::swatch(format!("{} · {} it", engine_name(w), if engine_name(w).ends_with('s') { "keep" } else { "keeps" }), engine_colour(w)),
    Some(w) => Td::swatch(engine_name(w), engine_colour(w)),
    None => Td::dim("undecided"),
  }
}

/// A rate among a table's cells: `–` where it is not known yet.
fn rate_td(v: Option<f64>) -> Td {
  Td::num(v.map_or("–".into(), count_words))
}

/// Holder maximized: at the left the numbers it is drawn from; in the middle its keys, the band and
/// the rate over a minute and a half, the stride under them; at the right its terms, the races so
/// far and where the data are read from.
fn holder_max(pen: &mut Pen, b: Rect, s: &SesData, now: &SesPoint) {
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let lw = parts.left.width();
  pen.part(super::Part::Left);
  let last = s.log.held().next_back();
  let rows = [
    KvRow::Head("Now"),
    KvRow::Row("into the session", secs(s.into()), None),
    KvRow::Row("generation", group(now.generation), None),
    KvRow::Swatch("holds the state", engine_name(now.holder).to_string(), engine_colour(now.holder)),
    KvRow::Row("generations a second", count_words(now.rate), None),
    KvRow::Row("generations a stride", group(now.stride.0), None),
    KvRow::Row("a stride takes", time_words(now.stride.1), None),
    KvRow::Row("frames a second", format!("{:.0}", now.frame_rate), None),
    KvRow::Head("The races"),
    KvRow::Row("races held", group(now.held), None),
    KvRow::Row("won by another engine", group(now.changed), None),
    KvRow::Row("not held", group(s.not_held), None),
    KvRow::Row("the last one", last.map_or("none yet".into(), |r| format!("{} ago", secs(s.now - r.at))), None),
    KvRow::Head("The session"),
    KvRow::Row("recorded", s.log.points.front().map_or("–".into(), |p| secs(s.now - p.at)), None),
    KvRow::Row("the GPU was ready after", s.log.gpu_ready.map_or("no GPU".into(), |t| format!("{t:.2} s")), None),
    KvRow::Row("the longest a race held up a stride", s.longest_copy().map_or("–".into(), time_words), None),
  ];
  pen.kv_list(&rows, x, y, lw);
  // the middle: the keys and what the pictures are; the band and the rate; the stride
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  let ks = legend(s, pen.on(&vis_set::RACE_TICKS));
  let ks = keys_of(&ks);
  pen.keys(&ks, mx, y);
  let note = "the whole session: the band, the rate under it, and the stride the holder runs";
  let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note);
  if pen.keys_width(&ks) + 24.0 + nw <= mw {
    pen.cap(note, mx + mw - nw, y, Ink::ink3());
  }
  let room = (b.max.y - (y + 30.0) - 18.0).max(240.0);
  let f = (room / 940.0).min(1.0);
  let (h1, h2) = ((520.0 * f).floor(), (420.0 * f).floor());
  picture(pen, s, mx, y + 30.0, mw, h1, Pic { span: 90.0, fine: true, races: true, band: true, stride: false });
  picture(pen, s, mx, y + 30.0 + h1 + 18.0, mw, h2, Pic { span: 90.0, fine: true, races: false, band: false, stride: true });
  // the right: the terms, the races so far, where the data are read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let mut ry = y + pen.terms(&[HOLDER, RACE, STRIDE, RATE], rx, y, rw) + 18.0;
  ry += pen.h("The races so far, the newest first", rx, ry, rw) + 8.0;
  // (as many as leave the room for where the data are read from)
  let foot = if pen.on(&vis_set::TERMS) { 18.0 + super::H + 8.0 + pen.wrap(FaceId::VisBody, FaceId::VisBodyNum, crate::app::vis_race::HOLDER_READ, rw).len() as f32 * super::DD_LINE } else { 0.0 };
  let list = races_held(s, super::table_rows(ry, b.max.y, foot).min(16));
  if list.is_empty() {
    ry += pen.note(&NoData::no_race().line(), rx, ry, rw);
  } else {
    let rows: Vec<Vec<Td>> = list
      .iter()
      .map(|r| {
        let (before, after) = s.rates_about(r);
        // (names alone, as Holder's drawing has them: its column is narrow)
        let won = r.rec.winner.map_or(Td::dim("undecided"), |w| Td::new(engine_name(w)));
        vec![Td::num(secs(s.second(r.at))), Td::new(engine_name(r.rec.king)), won, rate_td(before), rate_td(after)]
      })
      .collect();
    ry += table_on_taken(pen, s, &["at", "held by", "won by", "rate before", "after"], &rows, &list, rx, ry, rw);
  }
  ry += 18.0;
  pen.read_from(crate::app::vis_race::HOLDER_READ, rx, ry, rw);
}

/// A table whose rows are races, the rows where the state changed hands marked (`on` in the
/// drawings' tables): its height.
#[allow(clippy::too_many_arguments, reason = "a table, whose races, and where it stands")]
fn table_on_taken(pen: &mut Pen, s: &SesData, head: &[&str], rows: &[Vec<Td>], races: &[&Race], x: f32, top: f32, w: f32) -> f32 {
  let taken: Vec<usize> = races.iter().enumerate().filter(|(_, r)| r.taken().is_some()).map(|(i, _)| i).collect();
  pen.table(head, rows, &taken, (x, top, w), &|_| None, &|i| race_reading(s, races[i]))
}

/// The ticks of a line of time `most` seconds long, about nine, as far apart as a clock and a calendar
/// have them: how many seconds each is at, and its words.
fn time_ticks(most: f64) -> Vec<(f64, String)> {
  const MINUTE: f64 = 60.0;
  const HOUR: f64 = 3600.0;
  const DAY: f64 = 86_400.0;
  let of = [(1.0, "s", &[1.0, 2.0, 5.0, 10.0, 20.0, 30.0][..]), (MINUTE, "min", &[1.0, 2.0, 5.0, 10.0, 15.0, 30.0]), (HOUR, "h", &[1.0, 2.0, 3.0, 6.0, 12.0]), (DAY, "d", &[1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0])];
  let raw = most / 9.0;
  let (unit, name, st) = of.iter().flat_map(|(u, n, m)| m.iter().map(move |m| (*u, *n, u * m))).find(|q| q.2 >= raw).unwrap_or((DAY, "d", 10f64.powf((raw / DAY).log10().ceil()) * DAY));
  let k = (most / st - 1e-9).ceil().max(1.0) as usize;
  (0..=k).map(|i| i as f64 * st).map(|t| (t, format!("{} {name}", group((t / unit).round() as u64)))).collect()
}

/// The session along time (`line` in Races' drawing): 44 high, a tick every so many seconds with
/// their words, a stem a race held, the tall hot one where the state changed hands, the line of
/// now; a spark on the newest race's tick (before the first, at the foot of the line of now).
fn session_line(pen: &mut Pen, s: &SesData, x: f32, y: f32, w: f32) {
  let into = s.into();
  // the line's length: the session so far, to a whole number of steps (the drawing's 90 s by 10)
  let ticks = time_ticks(into.max(10.0));
  let len = ticks.last().map_or(10.0, |t| t.0);
  let (x0, x1) = (x + 4.0, x + w - 4.0);
  let at = |t: f64| x0 + (x1 - x0) * (t / len).clamp(0.0, 1.0) as f32;
  let mut tick = rgba(Ink::chrome());
  tick[3] *= 0.8;
  pen.plain(Plain::Axis, |ink| ink.hline(x0, x1, y + 22.5, None, tick, false));
  let mut words = Vec::new();
  for (t, said) in &ticks {
    let tx = at(*t).round() + 0.5;
    pen.plain(Plain::Axis, |ink| ink.vline(tx, y + 22.0, y + 27.0, None, tick, false));
    let anchor = if *t == 0.0 {
      Anchor::Start
    } else if *t == len {
      Anchor::End
    } else {
      Anchor::Middle
    };
    words.push((said.as_str(), at(*t), anchor));
  }
  plot::texts(pen, &words, y + 40.0, Ink::ink3());
  let stem = rgba(Ink::chrome());
  let lit = pen.light.at(0.5);
  let mut newest: Option<(f32, f32)> = None;
  for r in s.log.held() {
    if r.at > s.now + 1e-9 {
      break;
    }
    let rx = at(s.second(r.at)).round() + 0.5;
    let taken = r.taken().is_some();
    let head = y + if taken { 4.0 } else { 10.0 };
    pen.mark(Rect::from_min_max(pos2(rx - 0.75, head), pos2(rx + 0.75, y + 22.0)), || race_reading(s, r), |ink| {
      if taken {
        ink.shape(Shape::line_segment([pos2(rx, head), pos2(rx, y + 22.0)], Stroke::new(1.5, Color32::WHITE)), rgba(Ink::hot()), lit);
      } else {
        ink.vline(rx, head, y + 22.0, None, stem, false);
      }
    });
    newest = Some((rx, head));
  }
  // the line of now (`.k-lead`: the hot colour, one wide, lit)
  let nx = at(into);
  let read = || {
    let v = Reading::of(secs(into), "into the session: now");
    match s.log.held().next_back() {
      Some(r) => v.against(format!("{} since the last race", secs(s.now - r.at))),
      None => v.against("no race held yet"),
    }
  };
  pen.mark(Rect::from_min_max(pos2(nx - 0.5, y + 2.0), pos2(nx + 0.5, y + 26.0)), read, |ink| {
    ink.shape(Shape::line_segment([pos2(nx, y + 2.0), pos2(nx, y + 26.0)], Stroke::new(1.0, Color32::WHITE)), rgba(Ink::hot()), lit);
  });
  let (sx, sy) = newest.unwrap_or((nx, y + 22.5));
  pen.plain(Plain::Over, |ink| ink.spark(sx, sy));
}

/// A race's contenders side by side (`contend` in Races' drawing): a row each, its swatch and name
/// in 92, a bar of how far it had come when the first finished (its rate against the best's), and its
/// words after it: `first, in …` for the fastest (of a race cut short, where nobody was, what it made), else
/// the generations it made and how many times the first's time it took. The bars have what the longest of the words leaves (as drawn, all but 250);
/// where that is too little for a bar, the words say less. Its height.
fn contenders(pen: &mut Pen, r: &Race, x: f32, y: f32, w: f32) -> f32 {
  let cs = &r.rec.contenders;
  if cs.is_empty() {
    return pen.note(&format!("no engine ran: {}", r.rec.why), x, y, w);
  }
  let rate = pace;
  let best = cs.iter().map(rate).fold(0.0, f64::max);
  let first = |c: &ghl::Contender| best > 0.0 && rate(c) / best >= 1.0 - 1e-9;
  let cut = r.cut_short();
  let said = |form: u32, c: &ghl::Contender| {
    let ran = time_words(c.ran.as_secs_f64());
    let times = |of: &str| format!("{:.1}×{of}", best / rate(c));
    match (first(c), rate(c) > 0.0, form) {
      (true, _, 0) if cut => format!("{} generations in {ran}", group(c.generations)),
      (true, ..) if cut => "the fastest".to_string(),
      (true, _, 0 | 1) => format!("first, in {ran}"),
      (true, ..) => "first".to_string(),
      (_, false, 0) => format!("no generation in {ran}"),
      (_, false, _) => "none".to_string(),
      (.., 0) => format!("{} generations · {}", group(c.generations), times(" the time")),
      (.., 1) => times(" the time"),
      _ => times(""),
    }
  };
  let wide = |pen: &Pen, form: u32| cs.iter().map(|c| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &said(form, c))).fold(0.0, f32::max);
  let left = |words: f32| w - 92.0 - 10.0 - 10.0 - words;
  let form = (0..3).find(|&f| left(wide(pen, f)) >= 60.0).unwrap_or(2);
  let bw = left(wide(pen, form).max(if form == 0 { 138.0 } else { 0.0 })).max(40.0).floor();
  let mut track = rgba(Ink::chrome());
  track[3] *= 0.22;
  let mut yy = y;
  for (k, c) in cs.iter().enumerate() {
    if k > 0 {
      yy += 6.0;
    }
    let col = engine_colour(c.engine);
    let base = pen.baseline(FaceId::VisCap, yy, CAP_LINE);
    pen.plain(Plain::Beside, |ink| ink.fill(x, base - 8.0, 8.0, 8.0, rgba(col), 1.0));
    pen.cap(engine_name(c.engine), x + 14.0, yy, Ink::ink2());
    let bx = x + 92.0 + 10.0;
    pen.plain(Plain::Ground, |ink| ink.fill(bx, yy + 2.0, bw, 8.0, track, 1.0));
    let far = if best > 0.0 { rate(c) / best } else { 0.0 };
    let read = || {
      let v = Reading::of(format!("{} generations", group(c.generations)), format!("{} in {}", engine_name(c.engine), time_words(c.ran.as_secs_f64())));
      let first = cs.iter().max_by(|a, b| rate(a).total_cmp(&rate(b))).map_or("", |f| engine_name(f.engine));
      let what = if cut { "the fastest till the race was cut short" } else { "the first to finish" };
      if far >= 1.0 - 1e-9 { v.against(what) } else { v.against(format!("{:.1} % of the pace of {first}, {what}", 100.0 * far)) }
    };
    let fw = (bw * far as f32).round().max(2.0);
    pen.mark_in(Rect::from_min_size(pos2(bx, yy), egui::vec2(bw, CAP_LINE)), Rect::from_min_size(pos2(bx, yy + 2.0), egui::vec2(fw, 8.0)), read, |ink| ink.fill(bx, yy + 2.0, fw, 8.0, rgba(col), 1.0));
    pen.cap(&said(form, c), bx + bw + 10.0, yy, if first(c) { Ink::ink() } else { Ink::ink2() });
    yy += CAP_LINE;
  }
  yy - y
}

/// A race in words over its contenders: its number, the generation it ran from, a duel or a trial,
/// what the copy took, who took the state; of one not held, why.
fn race_words(s: &SesData, r: &Race) -> String {
  let which = format!("race {} at {} · generation {}", group(r.rec.seq), secs(s.second(r.at)), group(r.rec.from));
  if let Some(why) = r.unheld() {
    return format!("{which} · not held · {why}");
  }
  let kind = if r.rec.duel { "a duel" } else { "a trial" };
  let cut = if r.cut_short() { ", cut short" } else { "" };
  let end = match r.taken() {
    Some(w) => format!("{} took the state", engine_name(w)),
    None if r.rec.winner.is_some() => format!("{} kept it", engine_name(r.rec.king)),
    None => "undecided".into(),
  };
  format!("{which} · {kind}{cut} · the copy took {} · {end}", time_words(r.rec.copy.as_secs_f64()))
}

/// The stride the holder ran before a race (as the session last said it).
fn stride_before(s: &SesData, r: &Race) -> Option<u64> {
  s.log.at(r.at - 1e-6).map(|p| p.stride.0)
}

/// Races (`viseng.race`): the races held and how often the state changed hands; the session along
/// time with the last races; with the last race's contenders side by side; maximized, every race
/// as a row and the last races' contenders.
pub fn races(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(s) = got.data.downcast_ref::<SesData>() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let Some(now) = s.now_point().copied() else { return };
  let changed = match now.changed {
    0 => "the state never changed hands".to_string(),
    1 => "the state changed hands once".to_string(),
    n => format!("the state changed hands {}×", group(n)),
  };
  match step {
    0 => {
      let bottom = y + 34.0;
      let number = group(now.held);
      let words = [format!("races held\n{changed}"), format!("races held\nchanged hands {}×", group(now.changed)), "races held".to_string()];
      let t = words.iter().find(|t| pen.fits_beside(&number, t, b.width())).unwrap_or(&words[2]);
      pen.read(&number, t, x, bottom, f32::INFINITY);
    }
    1 => {
      pen.cap(&format!("{} races held in {} · a tick a race", group(now.held), secs(s.into())), x, y, Ink::ink2());
      session_line(pen, s, x, y + CAP_LINE + 8.0, b.width());
      let ty = y + CAP_LINE + 8.0 + 44.0 + 8.0;
      let list = race_rows(s, 5);
      let rows: Vec<Vec<Td>> = list.iter().map(|r| race_row(r, vec![Td::num(secs(s.second(r.at))), eng_td(r.rec.king), won_td(r)])).collect();
      table_on_taken(pen, s, &["at", "held by", "won by"], &rows, &list, x, ty, b.width());
    }
    2 => {
      pen.cap(&format!("{} races held in {} · a tick a race, the tall one where the state changed hands", group(now.held), secs(s.into())), x, y, Ink::ink2());
      session_line(pen, s, x, y + CAP_LINE + 10.0, b.width());
      let mut ty = y + CAP_LINE + 10.0 + 44.0 + 10.0;
      let list = race_rows(s, 7);
      let rows: Vec<Vec<Td>> = list
        .iter()
        .map(|r| {
          let (before, after) = s.rates_about(r);
          let cells = vec![
            Td::num(secs(s.second(r.at))),
            Td::place(group(r.rec.from)),
            Td::num(stride_before(s, r).map_or("–".into(), group)),
            eng_td(r.rec.king),
            won_td(r),
            rate_td(before),
            rate_td(after),
          ];
          race_row(r, cells)
        })
        .collect();
      ty += table_on_taken(pen, s, &["at", "generation", "stride then", "held by", "won by", "rate before", "after"], &rows, &list, x, ty, b.width()) + 10.0;
      if let Some(r) = races_held(s, 1).first().filter(|_| pen.on(&vis_set::CONTENDERS)) {
        ty += pen.h("The last race: its contenders side by side", x, ty, b.width()) + 8.0;
        ty += pen.note(&race_words(s, r), x, ty, b.width()) + 6.0;
        contenders(pen, r, x, ty, b.width());
      }
    }
    _ => races_max(pen, b, s, &now),
  }
}

/// Races maximized: at the left the numbers they are drawn from; in the middle the session along
/// time, every race as a row and the last races' contenders beside them; at the right the terms and
/// where the data are read from.
fn races_max(pen: &mut Pen, b: Rect, s: &SesData, now: &SesPoint) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let lw = parts.left.width();
  pen.part(super::Part::Left);
  let last = s.log.held().next_back();
  let duels = s.log.held().filter(|r| r.rec.duel).count();
  let rows = [
    KvRow::Head("Now"),
    KvRow::Row("into the session", secs(s.into()), None),
    KvRow::Row("generation", group(now.generation), None),
    KvRow::Swatch("holds the state", engine_name(now.holder).to_string(), engine_colour(now.holder)),
    KvRow::Row("generations a second", count_words(now.rate), None),
    KvRow::Head("The races"),
    KvRow::Row("races held", group(now.held), None),
    KvRow::Row("won by another engine", group(now.changed), None),
    KvRow::Row("the holder kept the state", group(now.held.saturating_sub(now.changed)), None),
    KvRow::Row("duels, of those kept here", format!("{} of {}", group(duels as u64), group(s.log.held().count() as u64)), None),
    KvRow::Row("not held", group(s.not_held), None),
    KvRow::Row("the last one", last.map_or("none yet".into(), |r| format!("at {}", secs(s.second(r.at)))), None),
    KvRow::Row("since then", last.map_or("–".into(), |r| secs(s.now - r.at)), None),
    KvRow::Head("The session"),
    KvRow::Row("the GPU was ready after", s.log.gpu_ready.map_or("no GPU".into(), |t| format!("{t:.2} s")), None),
    KvRow::Row("the longest a race held up a stride", s.longest_copy().map_or("–".into(), time_words), None),
  ];
  pen.kv_list(&rows, x, y, lw);
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  pen.cap("the session along time: a tick a race, the tall one where the state changed hands", mx, y, Ink::ink2());
  session_line(pen, s, mx, y + CAP_LINE + 10.0, mw);
  let ty = y + CAP_LINE + 10.0 + 44.0 + 18.0;
  // the table at the left, the contenders in 760 at the right, 36 apart
  let contend = pen.on(&vis_set::CONTENDERS);
  let cw = if contend { 760f32.min((mw - 36.0) * 0.45).floor() } else { 0.0 };
  let tw = if contend { mw - 36.0 - cw } else { mw };
  let room = ((b.max.y - ty - H_BLOCK) / (super::TD_LINE + 4.0)).floor().max(1.0) as usize;
  let list = race_rows(s, room.min(26));
  let hy = ty + pen.h("The races, the newest first", mx, ty, tw) + 8.0;
  if !list.is_empty() {
    let rows: Vec<Vec<Td>> = list
      .iter()
      .map(|r| {
        let (before, after) = s.rates_about(r);
        let cells = vec![
          Td::num(group(r.rec.seq)),
          Td::num(secs(s.second(r.at))),
          Td::place(group(r.rec.from)),
          Td::num(stride_before(s, r).map_or("–".into(), group)),
          eng_td(r.rec.king),
          Td::num(time_words(r.rec.copy.as_secs_f64())),
          won_td(r),
          rate_td(before),
          rate_td(after),
        ];
        race_row(r, cells)
      })
      .collect();
    // (in a window too narrow for all of them, the columns that say least of a race are left out)
    let mut head = vec!["race", "at", "generation", "stride then", "held by", "copy", "won by", "rate before", "after"];
    let mut rows = rows;
    for out in ["copy", "stride then", "generation", "race", "after", "rate before"] {
      if pen.table_width(&head, &rows) <= tw {
        break;
      }
      let k = head.iter().position(|h| *h == out).expect("a column of it");
      head.remove(k);
      rows.iter_mut().for_each(|r| {
        r.remove(k);
      });
    }
    table_on_taken(pen, s, &head, &rows, &list, mx, hy, tw);
  }
  if contend {
    let cx = mx + tw + 36.0;
    let mut cy = ty + pen.h("The last races: their contenders side by side", cx, ty, cw) + 8.0;
    for r in race_rows(s, 6) {
      if cy + CAP_LINE * 2.0 + 16.0 > b.max.y {
        break;
      }
      cy += 10.0;
      cy += pen.note(&race_words(s, r), cx, cy, cw) + 6.0;
      // (one that was not held has no contenders to show)
      if r.rec.held {
        cy += contenders(pen, r, cx, cy, cw);
      }
    }
  }
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = y + pen.terms(&[RACE, HOLDER, STRIDE, COPY], rx, y, rw) + 18.0;
  pen.read_from(crate::app::vis_race::RACES_READ, rx, ry, rw);
}

/// A block's head and the gap under it, and the table's heads (`h` 17, 8, a tag's line and 5).
const H_BLOCK: f32 = 17.0 + 8.0 + CAP_LINE + 5.0;

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_rate_scale_is_the_drawings() {
    assert_eq!(scale(146_000.0, 8), (160_000.0, (0..=8).map(|k| k as f64 * 20_000.0).collect()));
    assert_eq!(scale(146_000.0, 4), (160_000.0, (0..=4).map(|k| k as f64 * 40_000.0).collect()));
    assert_eq!(scale(0.0, 4).0, 1.0);
    assert_eq!(stride_scale(448.0).0, 448.0);
    assert_eq!(stride_scale(448.0).1[1], 64.0);
    assert_eq!(short(160_000.0), "160k");
    assert_eq!(short(2_500_000.0), "2.5M");
    assert_eq!(short(0.0), "0");
    assert_eq!(short(72_057_594_037_927_936.0), "7.2·10¹⁶");
    assert_eq!(short(2e21), "2·10²¹");
    assert_eq!(stride_tick(448.0), "448");
    assert_eq!(stride_tick(8_388_608.0), "8.39M");
    assert_eq!(time_words(0.000_414), "0.414 ms");
    assert_eq!(time_words(0.0013), "1.3 ms");
    assert_eq!(time_words(0.0056), "5.6 ms");
    assert_eq!(time_words(0.108), "108 ms");
    assert_eq!(time_words(3.35), "3.35 s");
    assert_eq!([3599.0, 5400.0, 172_799.0, 3_345_880.0, 1e9].map(time_words), ["3599.00 s", "1.5 h", "48.0 h", "38.7 days", "11,574 days"]);
    assert_eq!([0.04, 43.65, 3599.9, 3600.0, 93_784.0].map(secs), ["0.0 s", "43.7 s", "3599.9 s", "1:00:00", "26:03:04"]);
    assert_eq!([0, 999_999, 1_234_567, 4_398_046_511_104].map(brief), ["0", "999,999", "1.23M", "4.4T"]);
    // a line of time: the drawing's 90 s by 10, then by what a clock has, then by days
    let of = |most: f64| (time_ticks(most).len() - 1, time_ticks(most)[1].1.clone(), time_ticks(most).last().unwrap().1.clone());
    let want = |n: usize, a: &str, b: &str| (n, a.to_string(), b.to_string());
    assert_eq!(of(10.0), want(5, "2 s", "10 s"));
    assert_eq!(of(45.0), want(9, "5 s", "45 s"));
    assert_eq!(of(90.0), want(9, "10 s", "90 s"));
    assert_eq!(of(400.0), want(7, "1 min", "7 min"));
    assert_eq!(of(5000.0), want(9, "10 min", "90 min"));
    assert_eq!(of(259_200.0), want(6, "12 h", "72 h"));
    assert_eq!(of(3e6), want(7, "5 d", "35 d"));
    assert_eq!(of(1e10), want(2, "100,000 d", "200,000 d"));
    assert_eq!(count_words(133_000.4), "133,000");
    assert_eq!(count_words(2.0e21), "2.0 × 10²¹");
    assert_eq!(count_words(9.97e17), "1.0 × 10¹⁸");
    assert_eq!(count_words(f64::INFINITY), "–");
  }
}
