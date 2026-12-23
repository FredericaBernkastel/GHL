//! Compilation (`visrule.compile`): how the table of the rule that is running became its network, from the
//! compiler's own logs (the paper's Fig. 3, above): the table's transitions and what simplifying left of
//! them, the ways the network was built, the smallest found by the optimiser; and beside them the
//! optimiser's run on JvN29's table, its smallest network against the seconds it took.

use egui::{pos2, vec2, Color32, Pos2, Rect};

use super::{
  logs::ratio_words,
  marks::Reading,
  plot::{self, Anchor, Axis, Plot},
  rgba, Datum, FaceId, Got, KvRow, Pen, Swatch, CAP_LINE,
};
use crate::app::{
  values::group,
  vis_results::{LogData, RuleNow},
};
use crate::compose::theme::Ink;
use crate::results::{results, same_rule, Compiled, Kind, RunStep, Stages};
use crate::vis_set;

const TRANSITION: (&str, &str) = crate::terms::TRANSITION.pair();
const NODE: (&str, &str) = ("Node", "A gate of two inputs whose inputs may be inverted: what the optimiser counts. The inverters are placed last, and each is a gate of its own.");
const SWEEP: (&str, &str) =
  ("Sweep", "The optimiser tries every node against the others: a constant, another node or one or two new ones in its place, wherever the rule cannot tell them apart.");
const RESTRUCTURE: (&str, &str) = ("Restructuring", "Where no sweep helps, the network is derived anew from its cuts, often a little larger, and the sweeps go on from there.");
const PROVEN: (&str, &str) = ("Checked", "Every network is compared with its table on every neighbourhood there is, or proven equal where they are too many.");

/// What the logs hold of a rule on its way from a table to a network.
struct Way {
  rule: &'static str,
  /// of von Neumann's family: every stage of it
  stages: Option<&'static Stages>,
  /// as the batch compiled it
  batch: Option<&'static Compiled>,
}

fn way_of(rule: &str) -> Option<Way> {
  let r = results();
  let stages = r.compile.rules.iter().find(|(n, _)| same_rule(n, rule));
  let batch = r.batch.iter().find(|b| same_rule(&b.rule, rule));
  let name = stages.map(|s| s.0.as_str()).or(batch.map(|b| b.rule.as_str()))?;
  Some(Way { rule: name, stages: stages.map(|s| s.1), batch })
}

/// The rule drawn: the one running where the logs have its way, else JvN29, with why.
fn drawn(r: &RuleNow) -> (Way, Option<String>) {
  let example = || way_of(&results().compile.run.rule).expect("JvN29 is in the logs");
  match way_of(&r.name) {
    // (one the compiler gave up on: it is in the logs, and no stage of it)
    Some(w) if bars(&w, true).is_empty() => (example(), Some(format!("{}: {}", w.rule, came_to(&w)))),
    Some(w) => (w, None),
    None => (example(), Some(why_not(r))),
  }
}

/// Why the logs hold no compilation of a rule.
fn why_not(r: &RuleNow) -> String {
  match (r.kind, r.network) {
    (Kind::LifeLike, _) => format!("{} is given by counts of live neighbours, not by a table", r.name),
    (Kind::Tree, None) => format!("{} is given as a tree: it has no network", r.name),
    (_, None) => format!("{} is run as a table: it has no network", r.name),
    (_, Some(_)) => format!("the paper's logs hold no compilation of {}", r.name),
  }
}

/// The part of the way a bar is of.
#[derive(Clone, Copy, PartialEq)]
enum Of {
  Table,
  Built,
  Best,
}

/// A stage of the way: one of the logs' points of data.
struct Bar {
  name: String,
  value: u32,
  unit: &'static str,
  of: Of,
  means: String,
  /// the largest network it was built as, which the best are read against
  largest: Option<u32>,
}

impl Bar {
  fn words(&self) -> String {
    format!("{} {}", group(self.value as u64), self.unit)
  }
}

impl Datum for Bar {
  fn reading(&self) -> Reading {
    let r = Reading::of(self.words(), self.means.clone());
    match self.largest.filter(|&m| self.of == Of::Best && m > self.value) {
      Some(m) => r.against(format!("{}× smaller than the largest it was built as", ratio_words(m as f64 / self.value as f64))),
      None => r,
    }
  }
}

/// A restructuring of the optimiser's run, with the smallest network found by then.
struct Restructured<'a> {
  step: &'a RunStep,
  smallest: u32,
}

impl Datum for Restructured<'_> {
  fn reading(&self) -> Reading {
    Reading::of(format!("{} nodes", self.step.1), format!("the network as it was restructured, {:.1} seconds into the run", self.step.0))
      .against(format!("{}, the smallest found by then", self.smallest))
  }
}

/// The bars of a rule's way, the table's first.
fn bars(w: &Way, ways: bool) -> Vec<Bar> {
  let bar = |name: &str, value: u32, unit: &'static str, of: Of, means: &str| Bar { name: name.into(), value, unit, of, means: means.into(), largest: None };
  let mut v = Vec::new();
  if let Some(s) = w.stages {
    v.push(bar("the table", s.transitions, "transitions", Of::Table, "the rows of the rule's table as its file has them"));
    v.push(bar("simplified", s.simplified, "transitions", Of::Table, "those left once no row says what others say already"));
    if ways {
      for (k, (n, nodes)) in s.built.iter().enumerate() {
        // (one way tried twice: a set of states several transitions ask for tested once, and not)
        let again = s.built[..k].iter().any(|b| b.0 == *n);
        let (name, means) =
          if again { (format!("built: {n}, sets apart"), "the same, each transition testing its sets of states by itself") } else { (format!("built: {n}"), way_means(n)) };
        v.push(bar(&name, *nodes, "nodes", Of::Built, means));
      }
    }
    v.push(bar("optimised", s.nodes, "nodes", Of::Best, "the smallest network the optimiser found"));
    v.push(bar("with inverters", s.gates, "gates", Of::Best, "the network as it is embedded in GHL and runs"));
    return measured(v);
  }
  if let Some(b) = w.batch {
    if let Some(t) = b.transitions {
      v.push(bar("the table", t, "transitions", Of::Table, "the rows of the rule's table as its file has them"));
    }
    if let Some(t) = b.after_simplification {
      v.push(bar("simplified", t, "transitions", Of::Table, "its rows under every symmetry, once no row says what others say already"));
    }
    if let Some(g) = b.built_gates.filter(|_| ways) {
      v.push(bar("built", g, "gates", Of::Built, "the smallest network any way of building it gave"));
    }
    if let Some(g) = b.best_gates {
      v.push(bar("optimised", g, "gates", Of::Best, "the smallest network the optimiser found"));
    }
  }
  measured(v)
}

/// The best networks against the largest built, counted alike.
fn measured(mut v: Vec<Bar>) -> Vec<Bar> {
  let built: Vec<(&'static str, u32)> = v.iter().filter(|b| b.of == Of::Built).map(|b| (b.unit, b.value)).collect();
  for b in v.iter_mut().filter(|b| b.of == Of::Best) {
    b.largest = built.iter().filter(|o| o.0 == b.unit).map(|o| o.1).max();
  }
  v
}

/// What a way of building a network does.
fn way_means(n: &str) -> &'static str {
  match n {
    "fold" => "the rule's turns used: the states with a direction share one table, read through the cell's own",
    "factor" => "a chain per bit of the state, what its conditions share taken out and built once",
    "chain" => "the transitions of one result grouped, and the groups chained, the first that holds deciding",
    "bits" => "a chain per bit of the state, its transitions simplified for that bit alone",
    "flat" => "every transition by itself, firing where it holds and none before it does",
    _ => "a way of building the network from the table",
  }
}

fn colour(of: Of) -> Color32 {
  match of {
    Of::Table => Ink::cool(),
    Of::Built => Ink::holo2(),
    Of::Best => Ink::hot(),
  }
}

/// The bars from `(x, y)` in a column `w` wide, `pitch` apart; their height.
fn draw_bars(pen: &mut Pen, list: &[Bar], x: f32, y: f32, w: f32, pitch: f32) -> f32 {
  let width = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
  let nw = list.iter().map(|b| width(pen, &b.name)).fold(0.0f32, f32::max) + 10.0;
  let vw = list.iter().map(|b| width(pen, &b.words())).fold(0.0f32, f32::max) + 8.0;
  let room = (w - nw - vw).max(20.0);
  let most = list.iter().map(|b| b.value).max().unwrap_or(1).max(1);
  let bh = (0.52 * pitch).floor().clamp(4.0, 34.0);
  for (k, b) in list.iter().enumerate() {
    let ty = y + k as f32 * pitch + ((pitch - CAP_LINE) / 2.0).floor();
    let by = y + k as f32 * pitch + ((pitch - bh) / 2.0).floor();
    let bw = (room * b.value as f32 / most as f32).max(1.0).round();
    let best = b.of == Of::Best;
    pen.cap(&b.name, x, ty, if best { Ink::ink() } else { Ink::ink2() });
    let mut c = rgba(colour(b.of));
    c[3] *= if best { 1.0 } else { 0.75 };
    let light = pen.light.at(if best { 0.5 } else { 0.0 });
    pen.mark_in(Rect::from_min_size(pos2(x, by), vec2(w, bh)), Rect::from_min_size(pos2(x + nw, by), vec2(bw, bh)), b.lent(), |ink| {
      ink.fill(x + nw, by, bw, bh, c, light);
      ink.cap(&b.words(), x + nw + bw + 8.0, ty, if best { Ink::ink() } else { Ink::ink2() });
    });
  }
  list.len() as f32 * pitch
}

/// The optimiser's run on JvN29's table: its smallest network against time, a dot at each restructuring.
fn run_chart(pen: &mut Pen, area: Rect, l: f32, fine: bool) {
  let run = &results().compile.run;
  let (last, most) = (run.steps.last().map_or(1.0, |s| s.0), run.steps.iter().map(|s| s.1).max().unwrap_or(1));
  let least = run.steps.iter().map(|s| s.1).min().unwrap_or(0);
  let x1 = (last / 50.0).ceil() * 50.0;
  let (y0, y1) = ((least / 10 * 10) as f64 - 10.0, (most.div_ceil(10) * 10) as f64);
  let every = |from: f64, to: f64, by: f64| (0..).map(|k| from + by * k as f64).take_while(|v| *v <= to).collect::<Vec<f64>>();
  let xa = Axis::linear(0.0, x1, every(0.0, x1, if fine { 50.0 } else { 100.0 })).label("seconds");
  let ya = Axis::linear(y0, y1, every((y0 / 20.0).ceil() * 20.0, y1, 20.0)).label("nodes of the smallest network");
  let p = Plot::new(area.min.x, area.min.y, area.width(), area.height(), l, 10.0, 18.0, 30.0, xa, ya);
  p.axes(pen);
  // the smallest so far, a step where it falls
  let (mut pts, mut at): (Vec<Pos2>, Vec<(f64, u32)>) = (Vec::new(), Vec::new());
  let mut best = u32::MAX;
  for s in &run.steps {
    if s.1 < best {
      if best != u32::MAX {
        pts.push(pos2(p.x(s.0), p.y(best as f64)));
      }
      best = s.1;
      pts.push(pos2(p.x(s.0), p.y(best as f64)));
      at.push((s.0, best));
    }
  }
  pts.push(pos2(p.x(last), p.y(best as f64)));
  // (a restructuring's size, larger than the smallest it began from)
  let mut faint = rgba(Ink::holo2());
  faint[3] *= 0.5;
  let (r, mut smallest) = (if fine { 1.5 } else { 1.1 }, u32::MAX);
  for step in &run.steps {
    smallest = smallest.min(step.1);
    if step.2 == "restructure" {
      let q = pos2(p.x(step.0), p.y(step.1 as f64));
      pen.point(q, r, Restructured { step, smallest }, |ink| ink.disc(q, r, faint, 1.0));
    }
  }
  let light = pen.light.at(0.5);
  let marks: Vec<Pos2> = at.iter().map(|a| pos2(p.x(a.0), p.y(a.1 as f64))).collect();
  let first = at.first().map_or(0, |a| a.1);
  let read = |i: usize| {
    Reading::of(format!("{} nodes", at[i].1), format!("the smallest network of {} {:.0} seconds into the run", run.rule, at[i].0))
      .against(format!("{first} at its first sweep; {} at its end, {} gates with its inverters", best, run.more.3))
  };
  pen.series(p.frame(), &marks, &read, |ink| ink.polyline(pts, 1.6, rgba(Ink::hot()), light));
  let t = format!("{best} nodes");
  plot::text(pen, &t, p.right() - 2.0, p.y(best as f64) + 13.0, Anchor::End, Ink::hot());
  // (its keys at the left of the line with the seconds' name)
  let keys = [(Ink::hot(), "the smallest so far", Swatch::Line), (Ink::holo2(), "as restructured", Swatch::Dot)];
  if pen.keys_width(&keys) + pen.tag_width("seconds") + 16.0 <= p.pw {
    pen.keys(&keys, p.left(), area.max.y - 1.0 - pen.baseline(FaceId::VisCap, 0.0, CAP_LINE));
  }
}

/// The one line that says what a way came to.
fn came_to(w: &Way) -> String {
  match (w.stages, w.batch) {
    (Some(s), b) => {
      let secs = b.and_then(|b| b.optimiser_seconds).map_or(String::new(), |s| format!(", {} seconds of optimising", group(s as u64)));
      format!("equal to its table on all {} neighbourhoods{secs}", group(s.checked))
    }
    (None, Some(b)) => {
      let checked = match (b.exhaustive, b.checked) {
        (Some(true), Some(n)) if n < 1e15 => format!("equal to its table on all {} neighbourhoods", group(n as u64)),
        (Some(true), _) | (_, None) => "equal to its table everywhere".to_string(),
        (_, Some(_)) => "proven equal to its table".to_string(),
      };
      match (b.status.as_str(), b.optimiser_seconds) {
        ("done", Some(s)) => format!("{checked}, {} seconds of optimising", group(s as u64)),
        ("done", None) => checked,
        _ => "its table was too large for the compiler".into(),
      }
    }
    _ => String::new(),
  }
}

/// How a rule's table became its network (`visrule.compile`).
pub fn compilation(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<LogData>() else { return };
  let r = &d.rule;
  if step == 0 {
    return one(pen, b, r);
  }
  let (w, why) = drawn(r);
  let list = bars(&w, pen.on(&vis_set::P_WAYS));
  let run = pen.on(&vis_set::P_RUN);
  let head = |pen: &mut Pen, x: f32, y: f32, width: f32| -> f32 {
    let t = match &why {
      Some(t) => format!("{t}; as the paper's example, {}'s", w.rule),
      // (in one line, without how long it took where that does not fit)
      None => {
        let all = format!("{}: {}", w.rule, came_to(&w));
        let short = all.split_once(", ").map_or(all.clone(), |(a, _)| a.to_string());
        if pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &all) <= width {
          all
        } else {
          short
        }
      }
    };
    pen.note(&t, x, y, width) + 8.0
  };
  let run_title = |pen: &mut Pen, x: f32, y: f32| {
    pen.tag(&format!("the optimiser on {}'s table", results().compile.run.rule), x, y, Ink::ink3());
  };
  if step == 1 {
    let h = head(pen, b.min.x, b.min.y, b.width());
    let pitch = ((b.height() - h) / list.len().max(1) as f32).clamp(12.0, 22.0).floor();
    draw_bars(pen, &list, b.min.x, b.min.y + h, b.width(), pitch);
    return;
  }
  if step == 2 {
    let wide = if run { ((b.width() - 28.0) * 0.5).floor() } else { b.width() };
    let h = head(pen, b.min.x, b.min.y, wide);
    let pitch = ((b.height() - h) / list.len().max(1) as f32).clamp(12.0, 30.0).floor();
    draw_bars(pen, &list, b.min.x, b.min.y + h, wide, pitch);
    if run {
      let x = b.min.x + wide + 28.0;
      run_title(pen, x, b.min.y);
      run_chart(pen, Rect::from_min_max(pos2(x, b.min.y + 20.0), b.max), 34.0, true);
    }
    return;
  }
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  pen.kv_list(&numbers(r, &w), parts.left.min.x, parts.left.min.y, parts.left.width());
  pen.part(super::Part::Middle);
  let m = parts.mid;
  let h = head(pen, m.min.x, m.min.y, m.width()) + 6.0;
  let room = m.height() - h;
  if run && m.width() >= 1000.0 {
    // side by side, as tall as they are wide at the most
    let wide = ((m.width() - 40.0) / 2.0).floor();
    let tall = room.min(0.9 * wide);
    let pitch = (tall / list.len().max(1) as f32).clamp(14.0, 96.0).floor();
    draw_bars(pen, &list, m.min.x, m.min.y + h, wide, pitch);
    run_title(pen, m.min.x + wide + 40.0, m.min.y + h);
    run_chart(pen, Rect::from_min_size(pos2(m.min.x + wide + 40.0, m.min.y + h + 20.0), vec2(wide, tall - 20.0)), 40.0, true);
  } else {
    let share = if run { 0.42 } else { 1.0 };
    let pitch = (share * room / list.len().max(1) as f32).clamp(13.0, 34.0).floor();
    let bh = draw_bars(pen, &list, m.min.x, m.min.y + h, m.width(), pitch);
    if run {
      let y = m.min.y + h + bh + 22.0;
      run_title(pen, m.min.x, y);
      run_chart(pen, Rect::from_min_max(pos2(m.min.x, y + 20.0), m.max), 40.0, true);
    }
  }
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = parts.right.min.y + pen.terms(&[TRANSITION, NODE, SWEEP, RESTRUCTURE, PROVEN], rx, parts.right.min.y, rw) + 18.0;
  let l = &results().logs;
  pen.read_from(
    &format!(
      "The compiler's own logs, on the paper's machine: `{}` ({}), `{}` ({}) and, of every rule table at hand, `{}` ({}). The network that runs is the one embedded in GHL.",
      l["compile"].path, l["compile"].date, l["run"].path, l["run"].date, l["batch"].path, l["batch"].date
    ),
    rx,
    ry,
    rw,
  );
}

/// The one reading: the gates that compute the rule, and what they were built from.
fn one(pen: &mut Pen, b: Rect, r: &RuleNow) {
  let way = way_of(&r.name);
  let gates = r.network.map(|n| n.0 as u32).or(way.as_ref().and_then(|w| w.batch).and_then(|b| b.best_gates));
  let built = way.as_ref().and_then(|w| w.stages.map(|s| s.raw_gates).or(w.batch.and_then(|b| b.built_gates)));
  let from = way.as_ref().and_then(|w| w.stages.map(|s| s.transitions).or(w.batch.and_then(|b| b.transitions)));
  let words = match (gates, built, from) {
    (Some(0), _, Some(0)) => format!("gates: the table of {} has no transition,\nevery cell stays as it is", r.name),
    (Some(_), Some(g), Some(t)) => format!("gates compute {}: built as {},\nfrom a table of {} transitions", r.name, group(g as u64), group(t as u64)),
    (Some(_), ..) => format!("gates compute {}:\n{}", r.name, why_not(r).trim_start_matches(&format!("{} ", r.name)).replacen("is given", "it is given", 1)),
    _ => why_not(r).replacen(": ", ":\n", 1),
  };
  pen.read_in(&gates.map_or("–".into(), |g| group(g as u64)), &words, b);
  if let (Some(g), Some(n)) = (gates, built.filter(|&n| n > 0)) {
    // what the optimiser took away
    let y = b.min.y + 41.0;
    let mut c = rgba(Ink::holo2());
    c[3] *= 0.45;
    let w = (b.width() * g as f32 / n.max(g) as f32).round();
    let light = pen.light.at(0.5);
    let read =
      || Reading::of(format!("{:.0} %", 100.0 * g as f64 / n as f64), "of the gates it was built as are left").against(format!("{} of {}", group(g as u64), group(n as u64)));
    pen.mark(Rect::from_min_size(pos2(b.min.x, y), vec2(b.width(), 5.0)), read, |ink| {
      ink.fill(b.min.x, y, b.width(), 5.0, c, 1.0);
      ink.fill(b.min.x, y, w, 5.0, rgba(Ink::hot()), light);
    });
  }
}

/// The left column: the rule running, and every number of the rule drawn.
fn numbers(r: &RuleNow, w: &Way) -> Vec<KvRow<'static>> {
  let dash = || "–".to_string();
  let n = |v: Option<u32>| v.map_or_else(dash, |v| group(v as u64));
  let mut v = vec![
    KvRow::Head("The rule running"),
    KvRow::Row("rule", r.name.clone(), None),
    KvRow::Row("states", r.states.to_string(), None),
    KvRow::Row("cells it reads", r.cells.to_string(), None),
    KvRow::Row("gates of its network", r.network.map_or_else(dash, |n| group(n.0 as u64)), None),
    KvRow::Row("the longest way through it", r.network.map_or_else(dash, |n| format!("{} gates", n.1)), None),
    KvRow::Head("Its way, as the compiler logged it"),
    KvRow::Row("rule", w.rule.to_string(), None),
  ];
  let b = w.batch;
  match w.stages {
    Some(s) => {
      v.push(KvRow::Row("neighbourhoods checked", group(s.checked), None));
      v.push(KvRow::Row("transitions, simplified", format!("{}, {}", group(s.transitions as u64), group(s.simplified as u64)), None));
      v.push(KvRow::Row(
        "the same under a turn of",
        if s.turn == 4 {
          "a quarter".into()
        } else if s.turn > 1 {
          format!("1/{}", s.turn)
        } else {
          "none".into()
        },
        None,
      ));
      v.push(KvRow::Row("states that turn with it", group(s.oriented as u64), None));
      v.push(KvRow::Row("transitions that serve all turns", group(s.folded as u64), None));
      v.push(KvRow::Row("gates as built, their depth", format!("{}, {}", group(s.raw_gates as u64), group(s.raw_depth as u64)), None));
      v.push(KvRow::Row("gates embedded, their depth", format!("{}, {}", group(s.gates as u64), group(s.depth as u64)), None));
    }
    None => {
      v.push(KvRow::Row("neighbourhoods", b.map_or_else(dash, |b| super::logs::rate_words(b.neighbourhoods)), None));
      v.push(KvRow::Row("symmetries of its table", b.and_then(|b| b.symmetries.clone()).unwrap_or_else(dash), None));
      v.push(KvRow::Row("gates as built, their depth", format!("{}, {}", n(b.and_then(|b| b.built_gates)), n(b.and_then(|b| b.built_depth))), None));
      v.push(KvRow::Row("gates at best, their depth", format!("{}, {}", n(b.and_then(|b| b.best_gates)), n(b.and_then(|b| b.best_depth))), None));
    }
  }
  if let Some(b) = b {
    v.push(KvRow::Row("and, or, xor, not", [b.best_and, b.best_or, b.best_xor, b.best_not].map(n).join(", "), None));
    v.push(KvRow::Row("the optimiser ran", b.optimiser_seconds.map_or_else(dash, |s| format!("{} s", group(s as u64))), None));
  }
  let all = &results().batch;
  let done = all.iter().filter(|b| b.status == "done");
  let mut cut: Vec<f64> = done.clone().filter_map(|b| Some(b.built_gates? as f64 / b.best_gates?.max(1) as f64)).collect();
  cut.sort_by(f64::total_cmp);
  v.push(KvRow::Head("Every rule table at hand"));
  v.push(KvRow::Row("compiled", format!("{} of {}", done.count(), all.len()), None));
  v.push(KvRow::Row("the optimiser's cut, the median", format!("{}×", ratio_words(crate::results::median(&cut))), None));
  v
}
