//! What things cost, this universe set on the paper's measurements: a generation on the GPU by the side of
//! its grid (`viseng.cost`, the paper's Fig. 5); a table and the network on the cells in view
//! (`visrule.cost`, its Fig. 2, below); and the rates the engines were calibrated with, from which the
//! recursion's floor follows (`visres.floor`, its Table II).

use egui::{epaint::Shape, pos2, vec2, Color32, Pos2, Rect, Stroke};

use crate::results::{SoupTime, TableRun};

use super::{
  forms::bytes,
  logs::{log_of, rate_words, ratio_words},
  marks::Reading,
  plot::{self, Anchor, Axis, Fmt, Plot},
  race::time_words,
  rgba, Datum, FaceId, Got, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::app::{
  values::group,
  vis_results::{EpochCost, EpochWas, OwnRates, RatesNow},
};
use crate::compose::theme::Ink;
use crate::results::{results, Platform, Series};
use crate::vis::{LutData, VisId};
use crate::vis_set;

const DISPATCH: (&str, &str) = ("Dispatch", "One order to the GPU to run a kernel over the tiles it lists. Chained after another in one pass it costs about 3,000 ns, whatever it covers: so sixteen generations a dispatch pay.");
const PLAIN: (&str, &str) = ("Plain kernel", "Steps the whole grid, a generation a dispatch.");
const ACTIVE: (&str, &str) = ("Active tiles", "Steps only the tiles something changed in, 64 × 48 cells each, sixteen generations a dispatch in the memory of a workgroup.");
const EPOCH: (&str, &str) = ("Epoch", "The dispatches the GPU is handed at once, until it is asked where the live cells lie.");
const TABLE: (&str, &str) = ("Lookup table", "The next state of every neighbourhood, a byte each, addressed by the states of the cell and those round it.");
const NETWORK: (&str, &str) = ("Gate network", "The rule as gates on whole words of 32 cells: it loads nothing, so its rate is the same on every content.");
const IN_USE: (&str, &str) = ("Bytes in use", "The cache lines of 64 bytes the loads of these cells touch. A table's rate falls wherever they outgrow a cache.");
const PROBE: (&str, &str) = ("Probe", "A look into the memo for a window met before.");
const BRUTE: (&str, &str) = ("Brute force", "The cells stepped as they are, with no memo: the rate at which a kernel or a network does that.");
const FLOOR: (&str, &str) =
  ("Floor", "The smallest window the recursion keeps in its memo. Below it a hit would save less than looking for it costs, and the cells are stepped by brute force.");
const SAVES: (&str, &str) =
  ("What a hit saves", "A window twice as wide as its result steps the result's cells for half as many generations as they are wide: that many cell-updates.");

/// A time in nanoseconds, as long as that is told at a glance, else in milliseconds (the words' face has
/// no µ).
pub fn ns_words(s: f64) -> String {
  let ns = s * 1e9;
  if ns < 99_950.0 {
    // (three figures: the last of more would waver)
    let e = (ns.max(1.0).log10().floor() - 2.0).max(0.0);
    let p = 10f64.powf(e);
    format!("{} ns", group(((ns / p).round() * p) as u64))
  } else {
    time_words(s)
  }
}

// ---- a generation on the GPU --------------------------------------------------------------------------------

/// The paper's rule a rule's epochs are set beside: Life for one bit-plane, Hutton32 for more.
fn beside(e: &EpochCost) -> &'static str {
  if e.planes <= 1 {
    "B3/S23"
  } else {
    "Hutton32"
  }
}

fn series_name(rule: &str) -> &'static str {
  if rule == "B3/S23" {
    "Life, one bit-plane"
  } else {
    "Hutton32, five bit-planes"
  }
}

/// A curve's time a generation (seconds) at a side between those measured, on the line between them (both
/// scales logarithmic); none outside them.
fn between(pts: &[(f64, f64, f64)], side: f64) -> Option<f64> {
  let w = pts.windows(2).find(|w| (w[0].0..=w[1].0).contains(&side))?;
  let t = (side / w[0].0).ln() / (w[1].0 / w[0].0).ln();
  Some((w[0].1.ln() + (w[1].1 / w[0].1).ln() * t).exp() * 1e-6)
}

/// A soup stepped on the GPU, one of the paper's points of data: a kernel's time a generation on a grid.
struct Soup<'a> {
  rule: &'a str,
  kernel: &'static str,
  time: SoupTime,
}

impl Datum for Soup<'_> {
  fn reading(&self) -> Reading {
    let t = &self.time;
    let side = group(t.0 as u64);
    Reading::of(format!("{} a generation", ns_words(t.1 * 1e-6)), format!("{} on a grid of {side} × {side} cells: random soup under {}", self.kernel, self.rule)).against(format!(
      "{} cell-updates a second, measured {}",
      rate_words(t.2),
      results().logs["gpu"].date
    ))
  }
}

/// The curves of one rule in `area`, and this universe's epoch among them where it is set beside that rule.
fn gpu_plot(pen: &mut Pen, rule: &str, area: Rect, l: f32, e: &EpochCost, titled: bool, fine: bool) {
  let Some(s): Option<&Series> = results().gpu.series.get(rule) else { return };
  let latency = results().gpu.latency.dispatch * 1e-6;
  let mine = e.why.is_none() && beside(e) == rule;
  let here = e.each().filter(|_| mine).map(|t| (e.side(), t));
  let before: &[EpochWas] = if mine && pen.on(&vis_set::C_BEFORE) { &e.before } else { &[] };
  let all = || before.iter().map(|w| (w.side, w.each)).chain(here);
  let (mut x0, mut x1) = (40.0f64, 12_000.0f64);
  for (side, _) in all() {
    x0 = x0.min(side / 1.5);
    x1 = x1.max(side * 1.5);
  }
  let (y0, y1) = super::lengths::decades_of(all().map(|p| p.1 * 1e9), 100.0, 1e6, 1.0, 1e12);
  // (a tick at each side measured, at every other where they have no room)
  let sides: Vec<f64> = s.plain.iter().map(|p| p.0).collect();
  let pw = area.width() - l - 10.0;
  let ticks: Vec<f64> = if pw < 420.0 { sides.iter().copied().filter(|v| matches!(*v as u64, 64 | 256 | 1024 | 4096)).collect() } else { sides.clone() };
  let xa = Axis {
    min: x0,
    max: x1,
    log: true,
    ticks,
    minor: if fine { sides.clone() } else { Vec::new() },
    fmt: Fmt::Group,
    label: Some("the grid's side, cells".into()),
    grid: true,
    open: true,
  };
  let mut ya = Axis::decades(y0, y1, fine).label(if titled { "" } else { "ns a generation" });
  if titled {
    ya.label = None;
  }
  let p = Plot::new(area.min.x, area.min.y, area.width(), area.height(), l, 10.0, if titled { 32.0 } else { 18.0 }, 30.0, xa, ya);
  if titled {
    pen.tag(series_name(rule), p.left(), area.min.y, if mine || e.why.is_some() { Ink::ink2() } else { Ink::ink3() });
    pen.tag("ns a generation", p.left(), area.min.y + 14.0, Ink::ink3());
  }
  p.axes(pen);
  // one dispatch's latency: under it a generation a dispatch cannot go
  let y = p.y(latency * 1e9).round() + 0.5;
  let c = rgba(Ink::ink2());
  let read = || {
    Reading::of(ns_words(latency), "one dispatch chained after another in a pass").against(format!(
      "a submit {}, a dispatch with a read-back {}",
      ns_words(results().gpu.latency.submit * 1e-6),
      time_words(results().gpu.latency.readback * 1e-6)
    ))
  };
  pen.mark(Rect::from_min_max(pos2(p.left(), y - 2.0), pos2(p.right(), y + 2.0)), read, |ink| ink.hline(p.left(), p.right(), y, Some((5.0, 3.0)), c, false));
  if fine {
    plot::text(pen, &format!("one dispatch: {}", ns_words(latency)), p.right() - 4.0, y + 11.0, Anchor::End, Ink::ink3());
  }
  for (kernel, pts, c, w) in [("the plain kernel", &s.plain, Ink::ink3(), 1.3), ("the active tiles", &s.tiles, Ink::eng("gpu"), 1.6)] {
    let at: Vec<Pos2> = pts.iter().map(|q| pos2(p.x(q.0), p.y(q.1 * 1e3))).collect();
    pen.series(p.frame(), &at, &|i| Soup { rule, kernel, time: pts[i] }.reading(), |ink| {
      ink.polyline(at.clone(), w, rgba(c), 1.0);
      for &q in &at {
        ink.disc(q, 2.2, rgba(c), 1.0);
      }
    });
  }
  // the epochs before, a faint point each, and the last, lit
  for w in before {
    let q = pos2(p.x(w.side), p.y(w.each * 1e9));
    let mut c = rgba(Ink::glow());
    c[3] *= 0.45;
    let read = || {
      let r = Reading::of(
        format!("{} a generation", ns_words(w.each)),
        format!("this universe on the GPU at generation {}, a grid as large as {1} × {1} cells", group(w.generation), group(w.side.round() as u64)),
      );
      match here {
        Some((_, t)) => r.against(format!("{} in its last epoch", ns_words(t))),
        None => r,
      }
    };
    pen.point(q, 1.0, read, |ink| ink.fill(q.x - 1.0, q.y - 1.0, 2.0, 2.0, c, 1.0));
  }
  if let Some((side, t)) = here {
    let q = pos2(p.x(side), p.y(t * 1e9));
    let lit = pen.light.at(0.5);
    pen.mark(
      Rect::from_center_size(q, vec2(12.0, 12.0)),
      || epoch_reading(e, t),
      |ink| {
        ink.ring(q.x, q.y, 5.0, 1.6, rgba(Ink::glow()), lit);
        ink.spark(q.x, q.y);
      },
    );
    if fine {
      let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, "this universe");
      // (over the line of the dispatch's latency, which it is often beside)
      let x = if q.x + 8.0 + w <= p.right() { q.x + 8.0 } else { q.x - 8.0 - w };
      pen.cap("this universe", x, q.y - CAP_LINE - 5.0, Ink::ink());
    }
  }
}

/// How the GPU steps this universe, in words.
fn stepped(e: &EpochCost) -> String {
  match e.k {
    0 => "a generation a dispatch, by the plain kernel".into(),
    k => format!("{k} generations a dispatch, by the active tiles"),
  }
}

fn epoch_reading(e: &EpochCost, t: f64) -> Reading {
  let s = &results().gpu.series[beside(e)];
  let r = Reading::of(format!("{} a generation", ns_words(t)), format!("this universe on the GPU, a grid of {} × {} cells: {}", group(e.w), group(e.h), stepped(e)));
  match between(if e.k == 0 { &s.plain } else { &s.tiles }, e.side()) {
    Some(p) => r.against(format!("the paper's soup of {} took {} on a grid as large", beside(e), ns_words(p))),
    None => r.against(format!("the paper measured grids of {} to {} cells a side", group(s.plain[0].0 as u64), group(s.plain[s.plain.len() - 1].0 as u64))),
  }
}

fn gpu_legend(e: &EpochCost) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(Ink::ink3(), "plain kernel", Swatch::Line), (Ink::eng("gpu"), "active tiles", Swatch::Line), (Ink::ink2(), "one dispatch", Swatch::Line)];
  if e.why.is_none() {
    v.push((Ink::glow(), "this universe", Swatch::Circle));
  }
  v
}

/// What a generation costs on the GPU (`viseng.cost`).
pub fn gpu_cost(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(e) = got.data.downcast_ref::<EpochCost>() else { return };
  let latency = results().gpu.latency.dispatch * 1e-6;
  if step == 0 {
    match (e.each(), &e.why) {
      _ if pen.printed => {
        let n = ns_words(latency);
        let (number, unit) = n.split_once(' ').unwrap_or((&n, ""));
        pen.read_in(number, &format!("{unit} a dispatch takes;\nunder it, a generation"), b);
      }
      (Some(t), None) => {
        let n = ns_words(t);
        let (number, unit) = n.split_once(' ').unwrap_or((&n, ""));
        pen.read_in(number, &format!("{unit} a generation on the GPU,\na grid of {} × {} cells", group(e.w), group(e.h)), b);
      }
      (_, why) => {
        let words = why.as_ref().map_or("the GPU has run nothing yet".into(), |w| w.line().replacen(". ", ".\n", 1));
        pen.read_in("–", &words, b);
      }
    }
    // a decade a division, one dispatch's latency on it and this universe's generation
    let (x, y, w) = (b.min.x, b.min.y + 40.0, b.width());
    let at = |t: f64| x + (((t * 1e9).log10() - 2.0) / 4.0).clamp(0.0, 1.0) as f32 * (w - 1.0);
    pen.plain(Plain::Axis, |ink| {
      let c = rgba(Ink::chrome());
      ink.fill(x, y + 6.0, w, ink.hair(), c, 1.0);
      for k in 0..=4 {
        ink.fill(at(1e-7 * 10f64.powi(k)), y + 3.0, ink.hair(), 3.0, c, 1.0);
      }
    });
    // (as the paper printed it, every soup it stepped on the same scale)
    if pen.printed {
      for (rule, s) in &results().gpu.series {
        for (kernel, pts, c) in [("the plain kernel", &s.plain, Ink::ink3()), ("the active tiles", &s.tiles, Ink::eng("gpu"))] {
          for &time in pts {
            let r = Rect::from_min_size(pos2(at(time.1 * 1e-6), y), vec2(1.0, 6.0));
            pen.mark(r, Soup { rule, kernel, time }, |ink| ink.fill(r.min.x, y, ink.hair(), 6.0, rgba(c), 1.0));
          }
        }
      }
    }
    let read = || Reading::of(ns_words(latency), "one dispatch chained after another in a pass");
    pen.mark(Rect::from_min_size(pos2(at(latency) - 1.0, y), vec2(3.0, 7.0)), read, |ink| ink.fill(at(latency), y, ink.hair(), 7.0, rgba(Ink::ink2()), 1.0));
    if let Some(t) = e.each().filter(|_| e.why.is_none()) {
      let lit = pen.light.at(0.5);
      pen.mark(Rect::from_min_size(pos2(at(t) - 1.0, y), vec2(3.0, 7.0)), || epoch_reading(e, t), |ink| ink.fill(at(t) - 0.5, y, 2.0, 7.0, rgba(Ink::glow()), lit));
    }
    return;
  }
  let keys = gpu_legend(e);
  let note = e.why.as_ref().filter(|_| !pen.printed).map(|w| w.line());
  if step == 1 {
    let area = Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - CAP_LINE - 6.0));
    gpu_plot(pen, beside(e), area, 40.0, e, false, false);
    match &note {
      Some(w) => pen.cap(w, b.min.x + 40.0, b.max.y - CAP_LINE, Ink::ink3()),
      None => pen.keys(&keys, b.min.x + 40.0, b.max.y - CAP_LINE),
    };
    // (whose curves they are, at the right of the axis's name)
    let t = series_name(beside(e));
    let w = pen.tag_width(t);
    pen.tag(t, b.max.x - 10.0 - w, b.min.y, Ink::ink3());
    return;
  }
  let two = |pen: &mut Pen, m: Rect, l: f32| {
    let half = ((m.width() - 24.0) / 2.0).floor();
    let area = |x: f32| Rect::from_min_max(pos2(x, m.min.y), pos2(x + half, m.max.y - CAP_LINE - 8.0));
    gpu_plot(pen, "B3/S23", area(m.min.x), l, e, true, true);
    gpu_plot(pen, "Hutton32", area(m.min.x + half + 24.0), l, e, true, true);
    let w = pen.keys(&keys, m.min.x + l, m.max.y - CAP_LINE);
    if let Some(t) = &note {
      pen.cap(t, m.min.x + l + w + 20.0, m.max.y - CAP_LINE, Ink::ink3());
    }
  };
  if step == 2 {
    two(pen, b, 42.0);
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let dash = || "–".to_string();
  let lat = results().gpu.latency;
  let on = |f: &dyn Fn() -> String| if e.why.is_none() { f() } else { dash() };
  let s = &results().gpu.series[beside(e)];
  let paper = |pts: &[(f64, f64, f64)]| on(&|| between(pts, e.side()).map_or_else(dash, ns_words));
  let orders = [
    KvRow::Head("What an order to the GPU costs"),
    KvRow::Row("a dispatch, chained", ns_words(lat.dispatch * 1e-6), None),
    KvRow::Row("a compute pass", ns_words(lat.pass * 1e-6), None),
    KvRow::Row("a submit", ns_words(lat.submit * 1e-6), None),
    KvRow::Row("a dispatch read back", time_words(lat.readback * 1e-6), None),
  ];
  let of_soups: Vec<(&str, Vec<(String, String)>)> = results().gpu.series.iter().map(|(rule, s)| (series_name(rule), soup_rows(s))).collect();
  let printed = pen.printed;
  let rows = [
    KvRow::Head("This universe on the GPU"),
    KvRow::Row("a generation", e.each().filter(|_| e.why.is_none()).map_or_else(dash, ns_words), None),
    KvRow::Row("cells of its grid", on(&|| format!("{} × {}", group(e.w), group(e.h))), None),
    KvRow::Row("cell-updates a second", e.each().filter(|_| e.why.is_none()).map_or_else(dash, |t| rate_words(e.w as f64 * e.h as f64 / t)), None),
    KvRow::Row("generations a dispatch", on(&|| if e.k == 0 { "1".into() } else { e.k.to_string() }), None),
    KvRow::Row("its last epoch", on(&|| format!("{} generations", group(e.gens))), None),
    KvRow::Row("took", on(&|| time_words(e.took)), None),
    KvRow::Row("kernel", on(&|| e.kernel.clone()), None),
    KvRow::Row("bit-planes of its rule", e.planes.to_string(), None),
    KvRow::Row("gates of its rule", e.gates.map_or_else(dash, |g| group(g as u64)), None),
    KvRow::Head("The paper's soup, a grid as large"),
    KvRow::Row("the plain kernel", paper(&s.plain), None),
    KvRow::Row("the active tiles", paper(&s.tiles), None),
  ];
  let soups = of_soups.iter().flat_map(|(name, rows)| std::iter::once(KvRow::Head(name)).chain(rows.iter().map(|(n, v)| KvRow::Row(n, v.clone(), None))));
  let rows: Vec<KvRow> = if printed { soups.chain(orders).collect() } else { rows.into_iter().chain(orders).collect() };
  pen.kv_list(&rows, parts.left.min.x, parts.left.min.y, parts.left.width());
  pen.part(super::Part::Middle);
  // (as tall as a chart is wide, at the most)
  let m = parts.mid;
  let h = m.height().min(0.62 * m.width()).floor();
  two(pen, Rect::from_min_size(pos2(m.min.x, m.min.y + ((m.height() - h) / 2.0).floor()), vec2(m.width(), h)), 46.0);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let terms: &[(&str, &str)] = if pen.printed { &[DISPATCH, PLAIN, ACTIVE] } else { &[DISPATCH, PLAIN, ACTIVE, EPOCH] };
  let ry = parts.right.min.y + pen.terms(terms, rx, parts.right.min.y, rw) + 18.0;
  let l = log_of(VisId::GpuCost).expect("the log of the GPU's costs");
  pen.read_from(
    &format!(
      "The curves are the paper's, `{}`, measured {} on one machine ({}): {}.{}",
      l.path,
      l.date,
      results().machine,
      l.what,
      if pen.printed { "" } else { " This universe's point is the GPU's own record of its last epoch (`Universe::gpu_epoch`), a few times a second: the epoch's time on the session's thread over its generations." }
    ),
    rx,
    ry,
    rw,
  );
}

/// What a rule's soups came to, on the smallest grid and on the largest.
fn soup_rows(s: &Series) -> Vec<(String, String)> {
  let mut v = Vec::new();
  for (kernel, pts) in [("the plain kernel", &s.plain), ("the active tiles", &s.tiles)] {
    for q in [pts.first(), pts.last()].into_iter().flatten() {
      let side = group(q.0 as u64);
      v.push((format!("{kernel}, {side} × {side} cells"), ns_words(q.1 * 1e-6)));
    }
    v.push(("cell-updates a second at the most".into(), rate_words(pts.iter().map(|q| q.2).fold(0.0, f64::max))));
  }
  v
}

// ---- a table or the network ----------------------------------------------------------------------------------

/// The bytes of a table the cells in view address: the cache lines of 64 their loads touch, or the whole of a
/// table smaller than that (two states on von Neumann's neighbourhood: 32 bytes).
fn in_use(d: &LutData) -> Option<f64> {
  (d.why.is_none() && d.lines > 0).then_some((d.lines * 64).min(d.lut_bytes) as f64)
}

/// The middle of the network's runs on a platform.
fn network_rate(p: &Platform) -> f64 {
  let mut v = p.network.clone();
  v.sort_by(f64::total_cmp);
  crate::results::median(&v)
}

/// A run of a lookup table, one of the paper's points of data: its rate with so much of it in use.
struct OfTable<'a> {
  rule: &'a str,
  /// the bytes of the whole table
  whole: u64,
  run: &'a TableRun,
}

impl Datum for OfTable<'_> {
  fn reading(&self) -> Reading {
    let r = self.run;
    Reading::of(format!("{} cell-updates a second", rate_words(r.3)), format!("{}'s table on {}", self.rule, r.1)).against(format!(
      "{} of it in use, of {}",
      bytes(r.2),
      bytes(self.whole)
    ))
  }
}

/// A platform's measurements in `area`, and the cells in view among them.
fn forms_plot(pen: &mut Pen, gpu: bool, area: Rect, l: f32, d: &LutData, titled: bool, fine: bool) {
  let f = &results().forms;
  let q = if gpu { &f.gpu } else { &f.cpu };
  let here = in_use(d);
  let x1 = here.map_or(2f64.powi(26), |b| b.max(2f64.powi(26)));
  let ticks: Vec<f64> = [6, 10, 14, 18, 22, 26].map(|k| 2f64.powi(k)).to_vec();
  let words = ticks.iter().map(|&t| bytes(t as u64).replace(".0 ", " ")).collect();
  let minor = if fine { (6..=26).filter(|k| (k - 6) % 4 != 0).map(|k| 2f64.powi(k)).collect() } else { Vec::new() };
  let xa = Axis { min: 2f64.powi(6), max: x1, log: true, ticks, minor, fmt: Fmt::Words(words), label: Some("bytes of the table in use".into()), grid: true, open: false };
  let (y0, y1) = if gpu { (1e10, 1e12) } else { (1e7, 1e10) };
  let mut ya = Axis::decades(y0, y1, fine);
  if !titled {
    ya = ya.label("cell-updates a second");
  }
  let p = Plot::new(area.min.x, area.min.y, area.width(), area.height(), l, 10.0, if titled { 32.0 } else { 18.0 }, 30.0, xa, ya);
  if titled {
    pen.tag(if gpu { "On the GPU" } else { "On one CPU core" }, p.left(), area.min.y, Ink::ink2());
    pen.tag("cell-updates a second", p.left(), area.min.y + 14.0, Ink::ink3());
  }
  p.axes(pen);
  // the caches: a line each where the bytes outgrow it, named at the foot of the plot
  for (name, size) in &q.caches {
    let x = p.x(*size as f64);
    let mut c = rgba(Ink::cool());
    c[3] *= 0.55;
    let read = || Reading::of(bytes(*size).replace(".0 ", " "), format!("the {name}")).against("a table with more of it in use than that is read from further away");
    pen.mark(Rect::from_min_max(pos2(x - 2.0, p.top()), pos2(x + 2.0, p.bottom())), read, |ink| ink.vline(x.floor() + 0.5, p.top(), p.bottom(), Some((1.0, 2.0)), c, false));
    let short = name.split(' ').next().unwrap_or(name);
    plot::text(pen, short, x - 4.0, p.top() + 10.0, Anchor::End, Ink::cool());
  }
  // the network's flat rate: a band from its slowest run to its fastest, and the middle one
  let (lo, hi) = q.network.iter().fold((f64::INFINITY, 0.0f64), |a, &v| (a.0.min(v), a.1.max(v)));
  let mid = network_rate(q);
  let rule = Ink::hot();
  let mut c = rgba(rule);
  c[3] *= 0.16;
  let (ya, yb) = (p.y(hi).min(p.y(mid) - 1.5), p.y(lo).max(p.y(mid) + 1.5));
  let read =
    || Reading::of(format!("{} cell-updates a second", rate_words(mid)), format!("{}'s network of {} gates, on every content", f.rule, f.gates)).against(runs_words(&q.network));
  pen.mark(Rect::from_min_max(pos2(p.left(), ya), pos2(p.right(), yb)), read, |ink| {
    ink.fill(p.left(), ya, p.pw, yb - ya, c, 1.0);
    ink.hline(p.left(), p.right(), p.y(mid).round() + 0.5, None, rgba(rule), false);
  });
  if !q.scalar.is_empty() {
    let mut v = q.scalar.clone();
    v.sort_by(f64::total_cmp);
    let m = crate::results::median(&v);
    let y = p.y(m).round() + 0.5;
    let mut c = rgba(rule);
    c[3] *= 0.7;
    let read = || Reading::of(format!("{} cell-updates a second", rate_words(m)), "the same network a cell at a time, without the word's 32").against(runs_words(&v));
    pen.mark(Rect::from_min_max(pos2(p.left(), y - 2.0), pos2(p.right(), y + 2.0)), read, |ink| ink.hline(p.left(), p.right(), y, Some((4.0, 3.0)), c, false));
  }
  // the table's runs: a line through where the whole table was used, a mark a run; those of smaller tables
  // are hollow
  let table = Ink::holo2();
  let mut at: Vec<(f64, f64)> = q.marks.iter().filter(|m| m.0 == "table").map(|m| (m.2 as f64, q.table_rate(m.2 as f64))).collect();
  at.sort_by(|a, b| a.0.total_cmp(&b.0));
  at.dedup_by(|a, b| a.0 == b.0);
  pen.plain(Plain::Join, |ink| ink.polyline(at.iter().map(|v| pos2(p.x(v.0), p.y(v.1))).collect(), 1.4, rgba(table), 1.0));
  for run in &q.marks {
    let v = pos2(p.x(run.2 as f64), p.y(run.3));
    let shape = if run.0 == "table" { Shape::circle_filled(v, 2.6, Color32::WHITE) } else { Shape::circle_stroke(v, 2.6, Stroke::new(1.1, Color32::WHITE)) };
    pen.point(v, 2.6, OfTable { rule: &f.rule, whole: f.table, run }, |ink| ink.shape(shape, rgba(table), 1.0));
  }
  // the cells in view: their bytes, up to the table's line there
  if let Some(b) = here {
    // (a table smaller than the axis begins with stands at its beginning)
    let v = pos2(p.x(b.max(2f64.powi(6))), p.y(q.table_rate(b)));
    let lit = pen.light.at(0.5);
    pen.plain(Plain::Axis, |ink| ink.vline(v.x.floor() + 0.5, v.y + 5.0, p.bottom(), None, rgba(Ink::glow()), false));
    pen.mark(
      Rect::from_center_size(v, vec2(12.0, 12.0)),
      || here_reading(d, gpu, b),
      |ink| {
        ink.ring(v.x, v.y, 5.0, 1.6, rgba(Ink::glow()), lit);
        ink.spark(v.x, v.y);
      },
    );
    if fine {
      // (left of its line, where the table's falls away to the right; at the plot's edge, right of it)
      let t = format!("in view: {}", bytes(b as u64));
      let w = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
      let x = if v.x - 8.0 - w >= p.left() + 4.0 { v.x - 8.0 - w } else { v.x + 8.0 };
      pen.cap(&t, x, v.y + 12.0, Ink::ink());
    }
  }
}

/// Every run behind a middle one: `4 runs: 2.9, 3.0, 3.0 and 3.0 × 10¹¹`.
fn runs_words(v: &[f64]) -> String {
  let mut v = v.to_vec();
  v.sort_by(f64::total_cmp);
  let (Some(&lo), n) = (v.first(), v.len()) else { return String::new() };
  let e = lo.max(1.0).log10().floor();
  let each: Vec<String> = v.iter().map(|r| format!("{:.2}", r / 10f64.powf(e))).collect();
  let (last, first) = each.split_last().map_or((String::new(), String::new()), |(l, f)| (l.clone(), f.join(", ")));
  if n == 1 {
    return format!("one run: {last} × 10{}", plot::raised(e as i32));
  }
  format!("{n} runs: {first} and {last} × 10{}", plot::raised(e as i32))
}

/// What a table would run at on the cells in view, against the network.
fn here_reading(d: &LutData, gpu: bool, b: f64) -> Reading {
  let q = if gpu { &results().forms.gpu } else { &results().forms.cpu };
  let (t, n) = (q.table_rate(b), network_rate(q));
  Reading::of(format!("{} of a table in use", bytes(b as u64)), format!("the cells in view load {} entries on {} cache lines", group(d.entries.len() as u64), group(d.lines)))
    .against(format!("a table runs at about {} there, the network at {}: {}× as fast", rate_words(t), rate_words(n), ratio_words(n / t)))
}

fn forms_legend(here: bool) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(Ink::holo2(), "a lookup table", Swatch::Line), (Ink::hot(), "the gate network", Swatch::Line), (Ink::cool(), "a cache's size", Swatch::Line)];
  if here {
    v.push((Ink::glow(), "the cells in view", Swatch::Circle));
  }
  v
}

/// What a table and the network cost on the cells in view (`visrule.cost`).
pub fn table_or_network(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<LutData>() else { return };
  let f = &results().forms;
  let here = in_use(d);
  // (what is read off beside the plots: the cells in view; as the paper printed it, the whole table in use)
  let of = here.or(pen.printed.then_some(f.table as f64));
  let gpu = pen.opt(&vis_set::PLATFORM) == 0;
  let q = if gpu { &f.gpu } else { &f.cpu };
  let on = if gpu { "on the GPU" } else { "on a CPU core" };
  let n = network_rate(q);
  if step == 0 {
    match of {
      Some(b_) => {
        let t = q.table_rate(b_);
        let what = if pen.printed { "with all of it in use" } else { "for the cells in view" };
        pen.read_in(&format!("{}×", ratio_words(n / t)), &format!("the network over a table {on},\n{what}: {}", bytes(b_ as u64)), b);
        // the two rates, a bar each
        let y = b.min.y + 38.0;
        for (i, (v, c, name)) in [(t, Ink::holo2(), "a lookup table"), (n, Ink::hot(), "the gate network")].into_iter().enumerate() {
          let (w, y) = ((b.width() as f64 * v / n.max(t)) as f32, y + 5.0 * i as f32);
          let read = || {
            Reading::of(format!("{} cell-updates a second", rate_words(v)), format!("{name} {on}")).against(format!(
              "measured {} with {}",
              results().logs[if gpu { "forms_gpu" } else { "forms_cpu" }].date,
              f.rule
            ))
          };
          pen.mark(Rect::from_min_size(pos2(b.min.x, y), vec2(w, 4.0)), read, |ink| ink.fill(b.min.x, y, w, 4.0, rgba(c), 1.0));
        }
      }
      None => {
        let why = d.why.as_ref().map_or("no cell is in view".into(), |w| w.line().replacen(". ", ".\n", 1));
        pen.read_in("–", &why, b);
      }
    }
    return;
  }
  let keys = forms_legend(here.is_some());
  let foot = |pen: &mut Pen, x: f32, y: f32, w: f32| {
    let kw = pen.keys(&keys, x, y);
    let t = match &d.why {
      _ if pen.printed => return,
      Some(w) => w.line(),
      None => format!("measured {} with {}", results().logs["forms_gpu"].date, f.rule),
    };
    let tw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &t);
    if kw + 24.0 + tw <= w {
      pen.cap(&t, x + w - tw, y, Ink::ink3());
    }
  };
  if step == 1 {
    let area = Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - CAP_LINE - 6.0));
    forms_plot(pen, gpu, area, 34.0, d, false, false);
    let t = if gpu { "on the GPU" } else { "on one CPU core" };
    let w = pen.tag_width(t);
    pen.tag(t, b.max.x - 10.0 - w, b.min.y, Ink::ink3());
    foot(pen, b.min.x + 34.0, b.max.y - CAP_LINE, b.width() - 44.0);
    return;
  }
  let two = |pen: &mut Pen, m: Rect, l: f32| {
    let half = ((m.width() - 24.0) / 2.0).floor();
    let area = |x: f32| Rect::from_min_max(pos2(x, m.min.y), pos2(x + half, m.max.y - CAP_LINE - 8.0));
    forms_plot(pen, true, area(m.min.x), l, d, true, true);
    forms_plot(pen, false, area(m.min.x + half + 24.0), l, d, true, true);
    foot(pen, m.min.x + l, m.max.y - CAP_LINE, m.width() - l - 10.0);
  };
  if step == 2 {
    two(pen, b, 38.0);
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let dash = || "–".to_string();
  let seen = |f: &dyn Fn() -> String| if d.why.is_none() { f() } else { dash() };
  let mut rows = if pen.printed {
    vec![KvRow::Head("Random states, which use all of a table"), KvRow::Row("bytes in use", of.map_or_else(dash, |b| bytes(b as u64)), None)]
  } else {
    vec![
      KvRow::Head("The cells in view"),
      KvRow::Row("cells", seen(&|| group((d.w * d.h) as u64)), None),
      KvRow::Row("entries of a table they load", seen(&|| group(d.entries.len() as u64)), None),
      KvRow::Row("cache lines of 64 bytes", seen(&|| group(d.lines)), None),
      KvRow::Row("bytes in use", here.map_or_else(dash, |b| bytes(b as u64)), None),
      KvRow::Row("of a table of", seen(&|| bytes(d.lut_bytes)), None),
    ]
  };
  for (gpu, head) in [(true, "On the GPU"), (false, "On one CPU core")] {
    let q = if gpu { &f.gpu } else { &f.cpu };
    let (t, n) = (of.map(|b| q.table_rate(b)), network_rate(q));
    rows.push(KvRow::Head(head));
    rows.push(KvRow::Row("a table there", t.map_or_else(dash, rate_words), None));
    rows.push(KvRow::Row("the network anywhere", rate_words(n), None));
    rows.push(KvRow::Row("the network is faster", t.map_or_else(dash, |t| format!("{}×", ratio_words(n / t))), None));
  }
  rows.push(KvRow::Head("What the paper measured"));
  rows.push(KvRow::Row("the rule", f.rule.clone(), None));
  rows.push(KvRow::Row("its table", bytes(f.table), None));
  rows.push(KvRow::Row("its network", format!("{} gates", f.gates), None));
  pen.kv_list(&rows, parts.left.min.x, parts.left.min.y, parts.left.width());
  pen.part(super::Part::Middle);
  let m = parts.mid;
  let h = m.height().min(0.62 * m.width()).floor();
  two(pen, Rect::from_min_size(pos2(m.min.x, m.min.y + ((m.height() - h) / 2.0).floor()), vec2(m.width(), h)), 46.0);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = parts.right.min.y + pen.terms(&[TABLE, NETWORK, IN_USE], rx, parts.right.min.y, rw) + 18.0;
  let (a, c) = (&results().logs["forms_gpu"], &results().logs["forms_cpu"]);
  pen.read_from(
    &format!(
      "The rates are the paper's, of {}, `{}` and `{}`, measured {} on one machine ({}).{}",
      f.rule,
      a.path,
      c.path,
      a.date,
      results().machine,
      if pen.printed { " Every kernel was compared with the rule's table before it was timed." } else { " The entries are those the cells in view address in this generation (`Universe::lut_footprint`), counted beside the run; a table's rate there lies on the line between the paper's runs." }
    ),
    rx,
    ry,
    rw,
  );
}

// ---- why the floor is where it is ----------------------------------------------------------------------------

/// Whether the rates are this machine's, in words, and when it was measured.
pub fn whose(r: &RatesNow) -> String {
  match &r.here {
    OwnRates::Measured { date, .. } if date.is_empty() => "measured here".into(),
    OwnRates::Measured { date, .. } => format!("measured here, {date}"),
    OwnRates::Measuring => "as the paper measured them; this machine is being measured".into(),
    _ if r.cal.rates.measured => "measured here at the start".into(),
    _ => "as the paper measured them".into(),
  }
}

/// What the engines run with, where that is not the rates drawn; and why this machine's own are not there.
/// `engines`: the rates as the engines have them.
fn whose_note(engines: &RatesNow) -> Option<String> {
  let with = "the paper's, shipped with the library";
  match &engines.here {
    _ if engines.cal.rates.measured => None,
    OwnRates::Measured { .. } => {
      let floor = floor_of(engines).map_or(String::new(), |f| format!(": by those the floor is a window of {0} × {0}", f.window));
      Some(format!("Measured beside the universe, which nothing of it changed. The engines run with {with}{floor}."))
    }
    OwnRates::Measuring => Some(format!("The engines run with these, {with}. This machine's own are being measured: two or three seconds.")),
    OwnRates::Once(what) => Some(format!("The engines run with these, {with}. This machine's own are measured once {what}.")),
    OwnRates::Not(why) if why.is_empty() => Some(format!("The engines run with these, {with}.")),
    OwnRates::Not(why) => Some(format!("The engines run with these, {with}. This machine's own are not measured: {why}.")),
  }
}

/// The windows drawn: every one of the table, or those from the floor up.
fn windows(pen: &Pen, r: &RatesNow) -> Vec<ghl::sched::FloorRow> {
  let all = pen.on(&vis_set::F_BOTH);
  r.floor.iter().filter(|f| all || f.memoized).cloned().collect()
}

/// The smallest window whose hit pays for its probe.
fn floor_of(r: &RatesNow) -> Option<&ghl::sched::FloorRow> {
  r.floor.iter().find(|f| f.memoized)
}

/// A window of the recursion, as a point of data: what a hit on it saves against what a probe costs.
struct Window<'a> {
  row: &'a ghl::sched::FloorRow,
  rates: &'a RatesNow,
}

impl Datum for Window<'_> {
  fn reading(&self) -> Reading {
    window_reading(self.row, self.rates)
  }
}

fn window_reading(f: &ghl::sched::FloorRow, r: &RatesNow) -> Reading {
  let value = if f.v_over_rho >= 1.0 { format!("{} probes", ratio_words(f.v_over_rho)) } else { format!("{} of a probe", ratio_words(f.v_over_rho)) };
  Reading::of(value, format!("what a hit on a window of {0} × {0} cells saves", f.window)).against(format!(
    "{} cell-updates: its {1} × {1} middle, {2} generations on; a probe costs {3}{4}",
    group(f.v as u64),
    f.tile,
    f.generations,
    group(r.cal.rho.round() as u64),
    if f.memoized { ": kept in the memo" } else { ": not kept" }
  ))
}

/// What a hit saves, a column a window, on a logarithmic scale with a probe's price across it.
fn floor_plot(pen: &mut Pen, r: &RatesNow, area: Rect, l: f32, fine: bool) {
  let rows = windows(pen, r);
  if rows.is_empty() {
    return;
  }
  let (lo, hi) = super::lengths::decades_of(rows.iter().map(|f| f.v_over_rho), 0.1, 10.0, 1e-6, 1e9);
  let p = Plot::new(
    area.min.x,
    area.min.y,
    area.width(),
    area.height(),
    l,
    10.0,
    18.0,
    30.0,
    Axis::linear(0.0, rows.len() as f64, Vec::new()).label("windows of the recursion, cells"),
    Axis::decades(lo, hi, fine).fmt(Fmt::Words(plot::decades(lo, hi).0.iter().map(|&v| ratio_tick(v)).collect())).label("what a hit saves, in probes"),
  );
  p.axes(pen);
  let pitch = p.pw / rows.len() as f32;
  let bw = (0.56 * pitch).min(90.0).floor();
  let one = p.y(1.0).round() + 0.5;
  for (k, f) in rows.iter().enumerate() {
    let x = (p.left() + (k as f32 + 0.5) * pitch - bw / 2.0).floor();
    let y = p.y(f.v_over_rho);
    let (from, to) = (y.min(one), y.max(one));
    let at = Rect::from_min_max(pos2(x, from), pos2(x + bw, to.max(from + 1.0)));
    let floor = f.memoized && !rows[..k].iter().any(|o| o.memoized);
    let mut c = rgba(if f.memoized { Ink::eng("recursion") } else { Ink::ink3() });
    c[3] *= if f.memoized { 0.8 } else { 0.45 };
    let light = pen.light.at(if floor { 0.5 } else { 0.0 });
    pen.mark_in(Rect::from_min_max(pos2(x - 6.0, p.top()), pos2(x + bw + 6.0, p.bottom())), at, Window { row: f, rates: r }, |ink| {
      ink.fill(at.min.x, at.min.y, bw, at.height(), c, light);
      if floor {
        ink.fill(at.min.x, at.min.y, bw, 2.0, rgba(Ink::glow()), light);
      }
    });
    let mid = x + bw / 2.0;
    plot::text(pen, &format!("{0} × {0}", f.window), mid, p.bottom() + 15.0, Anchor::Middle, if f.memoized { Ink::ink() } else { Ink::ink3() });
    let t = ratio_words(f.v_over_rho);
    plot::text(pen, &t, mid, if f.v_over_rho >= 1.0 { from - 5.0 } else { to + 11.0 }, Anchor::Middle, if f.memoized { Ink::ink() } else { Ink::ink3() });
    if fine && floor {
      plot::text(pen, "the floor", mid, from - 18.0, Anchor::Middle, Ink::glow());
    }
  }
  let rho = r.cal.rho;
  let t = format!("a probe's price: {} cell-updates", group(rho.round() as u64));
  let read = || {
    Reading::of(format!("{} cell-updates", group(rho.round() as u64)), "the price of one probe").against(format!(
      "{} cell-updates a second by brute force over {} probes a second; {}",
      rate_words(r.cal.rates.r_b),
      rate_words(r.cal.rates.r_p),
      whose(r)
    ))
  };
  pen.mark(Rect::from_min_max(pos2(p.left(), one - 2.0), pos2(p.right(), one + 2.0)), read, |ink| ink.hline(p.left(), p.right(), one, None, rgba(Ink::ink()), false));
  plot::text(pen, &t, p.right() - 4.0, one + 12.0, Anchor::End, Ink::ink2());
}

/// A tick of the axis of what a hit saves.
fn ratio_tick(v: f64) -> String {
  if v >= 1.0 {
    Fmt::Ten.words(0, v)
  } else {
    format!("{v}")
  }
}

/// Why the floor is where it is (`visres.floor`).
pub fn why_floor(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(engines) = got.data.downcast_ref::<RatesNow>() else { return };
  // (this machine's own rates in the engines' place, once they are measured)
  let own = engines.own();
  let r = own.as_ref().unwrap_or(engines);
  let note = whose_note(engines).filter(|_| !pen.printed);
  let rho = group(r.cal.rho.round() as u64);
  let floor = floor_of(r);
  if step == 0 {
    let words = match floor {
      Some(f) => format!("cell-updates cost what a probe costs:\nthe floor is a window of {0} × {0}", f.window),
      None => "cell-updates cost what a probe costs:\nno window's hit would pay for it".into(),
    };
    pen.read_in(&rho, &words, b);
    // the windows as columns, those kept lit
    let n = r.floor.len().max(1);
    let w = (b.width() / n as f32).floor();
    for (k, f) in r.floor.iter().enumerate() {
      let h = ((f.v_over_rho.log10() + 2.0) / 5.0).clamp(0.1, 1.0) as f32 * 9.0;
      let at = Rect::from_min_size(pos2(b.min.x + k as f32 * w, b.min.y + 47.0 - h), vec2(w - 2.0, h));
      let mut c = rgba(if f.memoized { Ink::eng("recursion") } else { Ink::ink3() });
      c[3] *= if f.memoized { 0.9 } else { 0.4 };
      pen.mark(at, Window { row: f, rates: r }, |ink| ink.fill(at.min.x, at.min.y, w - 2.0, h, c, 1.0));
    }
    return;
  }
  let keys = [(Ink::eng("recursion"), "kept in the memo", Swatch::Square), (Ink::ink3(), "stepped by brute force", Swatch::Square)];
  if step == 1 {
    let area = Rect::from_min_max(b.min, pos2(b.max.x, b.max.y - CAP_LINE - 6.0));
    floor_plot(pen, r, area, 38.0, false);
    pen.keys(&keys, b.min.x + 38.0, b.max.y - CAP_LINE);
    return;
  }
  let rates = [
    KvRow::Head(if r.cal.rates.measured { "What this machine does a second" } else { "What the paper's machine does a second" }),
    KvRow::Row("cell-updates by brute force", rate_words(r.cal.rates.r_b), None),
    KvRow::Row("probes of the memo", rate_words(r.cal.rates.r_p), None),
    KvRow::Row("inserts into it", rate_words(r.cal.rates.r_i), None),
    KvRow::Row(if own.is_some() { "on one thread, the paper's" } else { "cell-updates on one thread" }, rate_words(r.cal.rates.host_r_b), None),
    KvRow::Head("What follows"),
    KvRow::Row("a probe's price, cell-updates", rho.clone(), None),
    KvRow::Row("the floor, a window of", floor.map_or("–".into(), |f| format!("{0} × {0}", f.window)), None),
    KvRow::Row("its hit saves, cell-updates", floor.map_or("–".into(), |f| group(f.v as u64)), None),
  ];
  if step == 2 {
    let left = 250.0;
    let area = Rect::from_min_max(pos2(b.min.x + left + 28.0, b.min.y), pos2(b.max.x, b.max.y - CAP_LINE - 8.0));
    let h = pen.kv_list(&rates, b.min.x, b.min.y, left);
    if let Some(t) = &note {
      pen.note(t, b.min.x, b.min.y + h + 10.0, left);
    }
    floor_plot(pen, r, area, 42.0, true);
    pen.keys(&keys, area.min.x + 42.0, b.max.y - CAP_LINE);
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let (x, w) = (parts.left.min.x, parts.left.width());
  let mut y = parts.left.min.y + pen.kv_list(&rates, x, parts.left.min.y, w) + 16.0;
  if let Some(t) = &note {
    y += pen.note(t, x, y - 8.0, w) + 8.0;
  }
  let l = &r.cal.rates;
  let orders = [
    KvRow::Head("What an order to the GPU costs"),
    KvRow::Row("a dispatch, chained", ns_words(l.dispatch_s), None),
    KvRow::Row("a compute pass", ns_words(l.pass_s), None),
    KvRow::Row("a submit", time_words(l.submit_s), None),
    KvRow::Row("a dispatch read back", time_words(l.readback_s), None),
  ];
  y += pen.kv_list(&orders, x, y, w) + 16.0;
  // the rates by kernel and by the table's size, as many as there is room for
  let room = super::table_rows(y, parts.left.max.y, H_TABLE);
  let kernels = r.cal.r_b.iter().map(|(k, v)| (k.clone(), *v, "cells a second"));
  let probes = r.cal.r_p.iter().map(|(b, v)| (format!("probes, a table of {}", bytes(*b)), *v, "probes a second"));
  let per: Vec<(String, f64, &str)> = kernels.chain(probes).take(room).collect();
  if !per.is_empty() {
    let rows: Vec<Vec<Td>> = per.iter().map(|(what, v, _)| vec![Td::new(what.clone()), Td::num(rate_words(*v))]).collect();
    let whose = if r.cal.rates.measured { "measured on this machine" } else { "the shipped measurement" };
    pen.table(&["measured", "a second"], &rows, &[], (x, y, w), &|_| None, &|k| Reading::of(format!("{} {}", rate_words(per[k].1), per[k].2), per[k].0.clone()).against(whose));
  }
  pen.part(super::Part::Middle);
  floor_wide(pen, r, parts.mid, &keys);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = parts.right.min.y + pen.terms(&[FLOOR, PROBE, BRUTE, SAVES], rx, parts.right.min.y, rw) + 18.0;
  let whose = match (pen.printed || !r.cal.rates.measured, own.is_some()) {
    (true, _) => "The rates are those of the paper's machine, shipped with the library (`Observer::calibration`)",
    (_, true) => "The rates are measured beside the universe while the GPU steps nothing (`ghl::gpu::measure`)",
    _ => "The rates are measured as the engines start (`Observer::calibration`)",
  };
  pen.read_from(&format!("{whose}: each kernel on a grid, probes and inserts on tables of growing size. A probe's price is the first over the second, and a window is kept where its hit saves more, none smaller than the engines' smallest tile gives (`Observer::floor_table`, the paper's Table II)."), rx, ry, rw);
}

/// The room under a table of the left column.
const H_TABLE: f32 = 4.0;

/// The floor maximized: the windows drawn to one scale, each with the middle its hit gives, over what a hit
/// saves.
fn floor_wide(pen: &mut Pen, r: &RatesNow, m: Rect, keys: &[(Color32, &str, Swatch)]) {
  let rows = windows(pen, r);
  if rows.is_empty() {
    return;
  }
  let l = 46.0;
  let pitch = (m.width() - l - 10.0) / rows.len() as f32;
  // the largest window as large as its column leaves it, in whole points a cell or a half
  let most = rows.iter().map(|f| f.window).max().unwrap_or(128) as f32;
  let scale = ((0.86 * pitch / most).min(0.36 * m.height() / most) * 4.0).floor().max(1.0) / 4.0;
  let band = most * scale;
  let y0 = m.min.y + H_HEAD;
  pen.tag("a window, and the middle its hit gives", m.min.x + l, m.min.y, Ink::ink3());
  for (k, f) in rows.iter().enumerate() {
    let (cx, cy) = (m.min.x + l + (k as f32 + 0.5) * pitch, y0 + band / 2.0);
    let (win, mid) = (f.window as f32 * scale, f.tile as f32 * scale);
    let at = |s: f32| Rect::from_center_size(pos2(cx.round(), cy.round()), vec2(s, s));
    let c = if f.memoized { Ink::eng("recursion") } else { Ink::ink3() };
    let mut fill = rgba(c);
    fill[3] *= if f.memoized { 0.28 } else { 0.14 };
    let (a, q, z) = (at(win), at(mid), rgba(c));
    let mut inner = z;
    inner[3] *= 0.8;
    pen.mark(a, Window { row: f, rates: r }, |ink| {
      ink.fill(q.min.x, q.min.y, mid, mid, fill, 1.0);
      ink.frame(a.min.x, a.min.y, win, win, z, 1.0);
      ink.frame(q.min.x, q.min.y, mid, mid, inner, 1.0);
      // (its cells, where they are four points or more)
      if scale >= 4.0 {
        let mut g = rgba(super::rule::GRID);
        g[3] *= 0.8;
        for i in 1..f.window {
          let o = i as f32 * scale;
          ink.fill(a.min.x + o, a.min.y, ink.hair(), win, g, 1.0);
          ink.fill(a.min.x, a.min.y + o, win, ink.hair(), g, 1.0);
        }
      }
    });
    plot::text(
      pen,
      &format!("{0} × {0} cells, {1} generations on", f.tile, f.generations),
      cx,
      y0 + band + 16.0,
      Anchor::Middle,
      if f.memoized { Ink::ink2() } else { Ink::ink3() },
    );
  }
  let area = Rect::from_min_max(pos2(m.min.x, y0 + band + 34.0), pos2(m.max.x, m.max.y - CAP_LINE - 8.0));
  floor_plot(pen, r, area, l, true);
  pen.keys(keys, m.min.x + l, m.max.y - CAP_LINE);
}

/// The heading over the windows.
const H_HEAD: f32 = CAP_LINE + 10.0;

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_time_is_in_nanoseconds_as_far_as_that_is_read_at_a_glance() {
    let w: Vec<String> = [4.2e-10, 6.7e-7, 3.09e-6, 1.31744e-5, 9.99e-5, 2.315e-4].iter().map(|&s| ns_words(s)).collect();
    assert_eq!(w, ["0 ns", "670 ns", "3,090 ns", "13,200 ns", "99,900 ns", "0.232 ms"]);
  }

  #[test]
  fn a_time_between_two_sides_lies_on_the_line_between_them() {
    let pts = [(64.0, 1.0, 0.0), (256.0, 4.0, 0.0), (1024.0, 4.0, 0.0)];
    assert!((between(&pts, 128.0).unwrap() - 2e-6).abs() < 1e-12);
    assert!((between(&pts, 512.0).unwrap() - 4e-6).abs() < 1e-12);
    assert_eq!((between(&pts, 32.0), between(&pts, 2048.0)), (None, None));
  }
}
