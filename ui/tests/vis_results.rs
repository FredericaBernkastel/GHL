//! The floor and the results (ui/spec.html, Visuals: the floor and the results; `visres.*`), and the
//! two visuals of what things cost that stand on the paper's logs too (`visrule.cost`,
//! `visrule.compile`, `viseng.cost`).

use crate::common::{self, faults};

use std::{sync::Arc, time::Duration};

use common::{e2e::*, vis::*, *};
use egui::vec2;
use ghl_ui::{
  app::{
    values::group,
    vis_results::{EpochCost, EpochWas, HereData, LogData, OwnRates, RatesNow, RuleNow},
    visuals::{Fetch, Got},
    App, AppConfig, Command, Focus, PanelCmd,
  },
  board::PanelId,
  compose::vis::{
    self,
    marks::{Mark, Thing},
  },
  keys::Key,
  results::{case, results, First, Kind, With},
  vis::{LutData, VisId},
};

/// The visuals of this file, as their pictures are named.
const ALL: [(VisId, &str); 8] = [
  (VisId::Cost, "cost"),
  (VisId::Compilation, "compile"),
  (VisId::GpuCost, "gpu_cost"),
  (VisId::Universes, "universes"),
  (VisId::WhyFloor, "why_floor"),
  (VisId::Suite, "suite"),
  (VisId::XlRatio, "xl_ratio"),
  (VisId::XlRate, "xl_rate"),
];

/// The squares of the drawings at generation 20,480, the engines the host's.
fn squares_at(size: egui::Vec2) -> App {
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("run.step-n", "20480"));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 20480).expect("the drawings' generation");
  a
}

/// Data given to a visual as if they had been fetched.
fn give(a: &mut App, f: Fetch, data: Arc<dyn std::any::Any + Send + Sync>, generation: u64) {
  a.visuals.got.insert(f, Got { data, before: None, generation, at: a.now, took: 0.0, derived: None, aside: None, rhythm: None, stale: 0.0 });
}

/// The run as it might have gone, for a picture: a few generations by the recursion, then the plain cells
/// that overtake it, slower as the squares fill.
fn ran(a: &mut App) {
  let mut points = Vec::new();
  let (mut g, mut t) = (0.0f64, 0.0f64);
  while g < 20480.0 {
    let rate = if t < 0.004 { 3.0e5 * (1.0 + t / 0.001) } else { 1.1e6 - 4.0e5 * (t / 0.03).min(1.0) + 6e4 * (t * 900.0).sin() };
    t += 0.0002 + t * 0.01;
    g += rate * (0.0002 + t * 0.01);
    points.push(ghl_ui::app::vis_eng::RunPoint {
      generation: (g as u64).min(20480),
      work: Default::default(),
      holder: ghl::EngineKind::HostCells,
      plain: None,
      grid: None,
      ran: t,
      at: t,
    });
  }
  a.visuals.run = ghl_ui::app::vis_eng::RunLog { points, begun: a.visuals.run.begun };
  a.visuals.run_shared = None;
  // (made anew from it at the next frame)
  a.visuals.got.remove(&Fetch::Here);
  a.tick(a.now + 0.1);
}

/// The visual `v` open at step `n`, its data in.
fn at_the_step(a: &mut App, v: VisId, n: usize) {
  open(a, v);
  if n < 3 {
    place(a, v, 620.0, 120.0, v.info().steps[n]);
  } else {
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
  }
  let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step).unwrap();
  assert_eq!(step, n, "{}: the panel at the step its size fits", v.name());
  wait(a, Duration::from_secs(30), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{}: its data", v.name()));
  a.session.settle();
  run_for(a, 0.2);
}

/// The squares with the visual `v` open at step `n`, its data in.
fn at_step(v: VisId, n: usize) -> App {
  let mut a = squares_at(vec2(2560.0, 1440.0));
  a.visuals.params.lock().unwrap().area = Some(ghl::Rect::new(-64, -64, 832, 576));
  at_the_step(&mut a, v, n);
  a
}

/// spec: visres.suite
/// spec: vis.detail
#[test]
fn each_at_its_four_steps() {
  let only = std::env::var("ONLY").unwrap_or_default();
  let mut wrong = Vec::new();
  let mut a = squares_at(vec2(2560.0, 1440.0));
  a.visuals.params.lock().unwrap().area = Some(ghl::Rect::new(-64, -64, 832, 576));
  a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
  a.send_view();
  let (mut h, rs) = harness(a);
  for (v, name) in ALL.into_iter().filter(|(_, n)| only.is_empty() || only.split(',').any(|o| o == *n)) {
    for n in 0..4 {
      let a = &mut h.state_mut().app;
      at_the_step(a, v, n);
      pin_fetches(a);
      if v == VisId::GpuCost {
        let before = (0..60).map(|k| EpochWas { generation: 4096 + 272 * k, side: 1200.0 + 6.0 * k as f64, each: 2.6e-6 + 4e-8 * ((k * 7) % 11) as f64 }).collect();
        let e = EpochCost {
          generation: 20480,
          why: None,
          w: 1536,
          h: 1632,
          k: 16,
          gens: 4096,
          took: 4096.0 * 3.21e-6,
          kernel: "hutton32 tiles".into(),
          rule: "Hutton32".into(),
          planes: 5,
          gates: Some(342),
          before,
        };
        give(a, Fetch::Epochs, Arc::new(e), 20480);
      }
      if v == VisId::XlRate {
        ran(a);
      }
      h.run_steps(3);
      let d = drawn(&h.state().app, v).unwrap();
      wrong.extend(faults::faults(&mut h, &d, &format!("{name} step {}", n + 1)));
      if n == 0 || n == 3 {
        wrong.extend(faults::at_every_size(&mut h, v, &format!("{name}, the data of step {}", n + 1)));
      }
      snapshot(&mut h, &rs, &format!("vis_{name}_step{}", n + 1));
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "close")));
  }
  assert_eq!(wrong, Vec::<String>::new());
}

/// Every mark of a visual as it is drawn now.
fn marks_of(h: &mut H, v: VisId) -> Vec<Mark> {
  let d = drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} is drawn", v.name()));
  with_pen(h, |pen| {
    pen.ask_beside(100_000);
    vis::draw_body(pen, &d);
    pen.answers()
  })
}

/// The window with `v` at step `n` of its detail, its data in.
fn window(v: VisId, n: usize) -> H {
  let a = at_step(v, n);
  let (mut h, _) = harness(a);
  h.run_steps(2);
  h
}

/// Every run of the paper's cases among `cases` that both programs finished: the case's place, how it was
/// run, and how many times faster it was.
fn runs(suite: bool) -> Vec<(usize, With, f64)> {
  let r = results();
  let (from, cases) = if suite { (0, &r.suite) } else { (r.suite.len(), &r.xl) };
  cases.iter().enumerate().flat_map(|(k, c)| With::ALL.into_iter().filter_map(move |w| c.ratio(w).map(|x| (from + k, w, x)))).collect()
}

/// The user, 2026-12-23: every data point of the paper's figures reads under the pointer, or is clicked.
///
/// spec: visres.suite
/// spec: visres.xl-ratio
/// spec: visres.xl-rate
/// spec: vis.hover
#[test]
fn every_run_of_the_papers_cases_is_a_mark_that_reads_its_own_numbers() {
  for (v, n) in [(VisId::Suite, 1), (VisId::Suite, 2), (VisId::Suite, 3), (VisId::XlRatio, 1), (VisId::XlRatio, 3), (VisId::XlRate, 2), (VisId::XlRate, 3)] {
    let mut h = window(v, n);
    let marks = marks_of(&mut h, v);
    let runs = runs(v == VisId::Suite);
    assert_eq!(runs.len(), if v == VisId::Suite { 112 } else { 914 }, "guard: the paper's two runs a case");
    for &(id, w, x) in &runs {
      let c = case(id).unwrap();
      let of: Vec<&Mark> = marks.iter().filter(|m| m.thing == Some(Thing::Case(id)) && m.reading.name.ends_with(w.words())).collect();
      assert_eq!(of.len(), 1, "{}, step {}: {} {}: {of:?}", v.name(), n + 1, c.name, w.words());
      let r = &of[0].reading;
      let value = if v == VisId::XlRate {
        format!("{} cell-updates a second", vis::logs::rate_words(c.rate(w).unwrap()))
      } else {
        format!("{}× as fast as Golly", vis::logs::ratio_words(x))
      };
      assert_eq!(r.value, value, "{}", c.name);
      assert!(r.name.starts_with(&format!("{} under {} for {} generations", c.short(), c.rule, group(c.gens))), "{}", r.name);
      let t = vis::race::time_words(c.run(w).unwrap().0);
      assert!(r.against.as_ref().unwrap().starts_with(&format!("{t} in GHL")), "{r:?}");
    }
    // where they lie: further across for a longer time, higher for a larger ratio or rate
    if v != VisId::Suite {
      let at = |id: usize, w: With| marks.iter().find(|m| m.thing == Some(Thing::Case(id)) && m.reading.name.ends_with(w.words())).unwrap().rect.center();
      let of = |id: usize, w: With| {
        let c = case(id).unwrap();
        if v == VisId::XlRatio {
          (c.golly.unwrap(), c.ratio(w).unwrap())
        } else {
          (c.run(w).unwrap().0, c.rate(w).unwrap())
        }
      };
      for p in runs.windows(2) {
        let ((a, b), (p, q)) = ((of(p[0].0, p[0].1), of(p[1].0, p[1].1)), (at(p[0].0, p[0].1), at(p[1].0, p[1].1)));
        assert!((a.0 <= b.0) == (p.x <= q.x) || (p.x - q.x).abs() < 0.6, "across: {a:?} {b:?}: {p:?} {q:?}");
        assert!((a.1 <= b.1) == (p.y >= q.y) || (p.y - q.y).abs() < 0.6, "up: {a:?} {b:?}: {p:?} {q:?}");
      }
    }
    // and under the pointer, a few of them, each read where it lies (the nearest, where several do)
    for m in marks.iter().filter(|m| matches!(m.thing, Some(Thing::Case(_)))).step_by(marks.len() / 12) {
      hover(&mut h, m.rect.center());
      let got = h.state().app.marks.read.clone().unwrap_or_else(|| panic!("{}: nothing read at {:?}", v.name(), m.rect.center())).mark;
      let near = got.rect.center().distance(m.rect.center());
      assert!(near <= 6.0 && marks.iter().any(|o| o.reading == got.reading && o.rect == got.rect), "{}: {got:?} for {m:?}", v.name());
      let tip = h.state().app.reads(None).tip.expect("a tip at it");
      assert_eq!(tip.reading, got.reading);
    }
  }
}

/// The same of the figures that are not of cases: what the GPU costs, a table's and a network's rates, the
/// compiler's stages and its run, the windows of the floor, the suite's universes.
///
/// spec: viseng.cost
/// spec: visrule.cost
/// spec: visrule.compile
/// spec: visres.floor
/// spec: visres.universes
#[test]
fn every_other_point_of_the_papers_figures_is_a_mark_too() {
  let r = results();
  let date = |id: &str| r.logs[id].date.clone();
  // what the GPU costs: a mark a side of the grid, for each kernel under each rule
  let mut h = window(VisId::GpuCost, 2);
  let marks = marks_of(&mut h, VisId::GpuCost);
  for (rule, s) in &r.gpu.series {
    for (name, pts) in [("the plain kernel", &s.plain), ("the active tiles", &s.tiles)] {
      for p in pts {
        let of = format!("{name} on a grid of {0} × {0} cells: random soup under {rule}", group(p.0 as u64));
        let m: Vec<&Mark> = marks.iter().filter(|m| m.reading.name == of).collect();
        assert_eq!(m.len(), 1, "{of}");
        assert_eq!(m[0].reading.value, format!("{} a generation", vis::price::ns_words(p.1 * 1e-6)));
        assert_eq!(m[0].reading.against.as_deref(), Some(format!("{} cell-updates a second, measured {}", vis::logs::rate_words(p.2), date("gpu")).as_str()));
      }
    }
  }
  assert_eq!(marks.iter().filter(|m| m.reading.name.contains("random soup under")).count(), 28);
  assert_eq!(marks.iter().filter(|m| m.reading.name.starts_with("one dispatch")).count(), 2, "its latency, on each plot");
  // a table and the network: a mark a run, and each cache
  let mut h = window(VisId::Cost, 2);
  let marks = marks_of(&mut h, VisId::Cost);
  for p in [&r.forms.gpu, &r.forms.cpu] {
    for m in &p.marks {
      let of = format!("{}'s table on {}", r.forms.rule, m.1);
      let value = format!("{} cell-updates a second", vis::logs::rate_words(m.3));
      let same = p.marks.iter().filter(|o| o.1 == m.1 && vis::logs::rate_words(o.3) == vis::logs::rate_words(m.3)).count();
      assert_eq!(marks.iter().filter(|k| k.reading.name == of && k.reading.value == value).count(), same, "{m:?}");
    }
    for c in &p.caches {
      assert!(marks.iter().any(|k| k.reading.name == format!("the {}", c.0)), "{c:?}");
    }
    assert!(marks.iter().any(|k| k.reading.against.as_ref().is_some_and(|a| a.starts_with(&format!("{} runs: ", p.network.len())))), "the network's runs, each with its rate");
  }
  assert_eq!(marks.iter().filter(|m| m.reading.value.ends_with("of a table in use")).count(), 2, "the cells in view, on each plot");
  // the compiler: a bar a stage, a mark at every restructuring and wherever the smallest network fell
  let mut h = window(VisId::Compilation, 2);
  let marks = marks_of(&mut h, VisId::Compilation);
  let run = &r.compile.run.steps;
  assert_eq!(marks.iter().filter(|m| m.reading.name.starts_with("the network as it was restructured")).count(), run.iter().filter(|s| s.2 == "restructure").count());
  let (mut best, mut falls) = (u32::MAX, 0);
  for s in run {
    falls += (s.1 < best) as usize;
    best = best.min(s.1);
  }
  assert!(falls > 20, "guard: {falls}");
  assert_eq!(marks.iter().filter(|m| m.reading.name.starts_with("the smallest network of JvN29")).count(), falls);
  let stages = &r.compile.rules["Hutton32"];
  for v in [stages.transitions, stages.simplified]
    .map(|v| format!("{v} transitions"))
    .into_iter()
    .chain(stages.built.iter().map(|b| format!("{} nodes", group(b.1 as u64))))
    .chain([format!("{} nodes", stages.nodes), format!("{} gates", stages.gates)])
  {
    assert!(marks.iter().any(|m| m.reading.value == v), "a bar of {v}");
  }
  // the floor: a mark a window
  let mut h = window(VisId::WhyFloor, 1);
  let marks = marks_of(&mut h, VisId::WhyFloor);
  assert_eq!(marks.iter().filter(|m| m.reading.name.starts_with("what a hit on a window of")).count(), 5);
  // the universes: a picture each, a case each
  for n in 1..4 {
    let mut h = window(VisId::Universes, n);
    let marks = marks_of(&mut h, VisId::Universes);
    let mut of: Vec<usize> = marks.iter().filter_map(|m| if let Some(Thing::Case(k)) = m.thing { Some(k) } else { None }).collect();
    of.sort_unstable();
    assert_eq!(of, ghl_ui::results::suite_patterns(), "step {}", n + 1);
  }
}

/// The cells in view are a mark on each plot at the bytes of a table they use, as the library counts them, up to the
/// line between the paper's runs there; other cells in view are another place. Where a table cannot be had, or nothing
/// lives in view, there is no such mark, and it says why.
///
/// spec: visrule.cost
#[test]
fn the_cells_in_view_stand_on_the_papers_line_at_the_bytes_of_a_table_they_use() {
  let f = &results().forms;
  let mut a = squares_at(vec2(1920.0, 1080.0));
  at_the_step(&mut a, VisId::Cost, 2);
  let (mut h, _) = harness(a);
  let mut before: Vec<f32> = Vec::new();
  // the whole pattern in view, a few cells of it, and none
  for (at, scale) in [(None, "1"), (Some((544, 300)), "32 px"), (Some((-9000, -9000)), "32 px")] {
    let a = &mut h.state_mut().app;
    if let Some((x, y)) = at {
      a.apply(Command::value("view.scale", scale));
      a.apply(Command::value("view.goto", &format!("{x},{y}")));
    }
    let lut = |a: &App| a.visuals.got.get(&Fetch::Lut).and_then(|g| g.data.downcast_ref::<LutData>()).cloned().unwrap_or_default();
    let of = |d: &LutData| match at {
      None => d.w >= 650 && d.h >= 423,
      Some((x, _)) if x < 0 => d.why.is_some(),
      Some((x, y)) => d.w < 200 && (d.x..d.x + d.w as i64).contains(&x) && (d.y..d.y + d.h as i64).contains(&y),
    };
    wait(a, Duration::from_secs(20), |a, _| of(&lut(a))).unwrap_or_else(|| panic!("the entries of the cells in view about {at:?}"));
    let d = lut(a);
    let area = ghl::Rect::new(d.x, d.y, d.w as u64, d.h as u64);
    h.run_steps(2);
    let marks = marks_of(&mut h, VisId::Cost);
    let here: Vec<&Mark> = marks.iter().filter(|m| m.reading.value.ends_with("of a table in use")).collect();
    if d.why.is_some() {
      assert!(here.is_empty(), "nothing lives there: {here:?}");
      assert!(written(&mut h, VisId::Cost, vis::draw).contains("No live cells in view"));
      continue;
    }
    let want = h.state().app.session.with(move |u| u.lut_footprint(area).unwrap());
    let bytes = want.lines * 64;
    assert!(bytes > 0 && bytes < 1 << 25, "guard: {bytes}");
    assert_eq!(here.len(), 2, "one on each plot");
    let mut places = Vec::new();
    for (m, p) in here.iter().zip([&f.gpu, &f.cpu]) {
      assert_eq!(m.reading.value, format!("{} of a table in use", vis::forms::bytes(bytes)));
      assert_eq!(m.reading.name, format!("the cells in view load {} entries on {} cache lines", group(want.entries.len() as u64), group(want.lines)));
      // the paper's runs of the whole table, each where it is drawn on this plot: of those that used less and
      // more, the nearest (several at one place: their middle, both scales logarithmic)
      // (the table's bytes, the rate, and where its mark is)
      type Run = (u64, f64, f32, f32);
      let mut runs: Vec<Run> = Vec::new();
      for r in p.marks.iter().filter(|r| r.0 == "table") {
        let value = format!("{} cell-updates a second", vis::logs::rate_words(r.3));
        let k = marks.iter().find(|k| k.reading.value == value && k.reading.name == format!("{}'s table on {}", f.rule, r.1)).unwrap_or_else(|| panic!("the run {r:?}"));
        runs.push((r.2, r.3, k.rect.center().x, k.rect.center().y));
      }
      runs.sort_by_key(|r| r.0);
      let at = |n: u64| {
        let same: Vec<_> = runs.iter().filter(|r| r.0 == n).collect();
        let mean = |f: &dyn Fn(&Run) -> f64| same.iter().map(|r| f(r)).sum::<f64>() / same.len() as f64;
        (mean(&|r| r.1.ln()), same[0].2 as f64, mean(&|r| r.3 as f64))
      };
      let (less, more) = (runs.iter().rev().find(|r| r.0 <= bytes).map(|r| r.0), runs.iter().find(|r| r.0 > bytes).map(|r| r.0));
      let c = m.rect.center();
      let rate = match (less, more) {
        (Some(l), Some(n)) => {
          let t = (bytes as f64 / l as f64).ln() / (n as f64 / l as f64).ln();
          let (l, n) = (at(l), at(n));
          let on = (l.1 + (n.1 - l.1) * t, l.2 + (n.2 - l.2) * t);
          assert!((c.x as f64 - on.0).abs() < 0.6 && (c.y as f64 - on.1).abs() < 0.6, "{bytes} bytes at {c:?}, the line there at {on:?}");
          (l.0 + (n.0 - l.0) * t).exp()
        }
        (l, n) => {
          let e = at(l.or(n).unwrap());
          assert!((c.y as f64 - e.2).abs() < 0.6, "past the runs, as high as the nearest");
          assert!(if l.is_none() { (c.x as f64) < e.1 } else { c.x as f64 > e.1 }, "{c:?} beside {e:?}");
          e.0.exp()
        }
      };
      let mut net = p.network.clone();
      net.sort_by(f64::total_cmp);
      let net = ghl_ui::results::median(&net);
      let said =
        format!("a table runs at about {} there, the network at {}: {}× as fast", vis::logs::rate_words(rate), vis::logs::rate_words(net), vis::logs::ratio_words(net / rate));
      assert_eq!(m.reading.against.as_deref(), Some(said.as_str()));
      places.push(c.x);
    }
    if !before.is_empty() {
      assert!(places.iter().zip(&before).all(|(a, b)| a < b), "fewer cells load less of it: {places:?} after {before:?}");
    }
    before = places;
  }
  // a rule whose table no index addresses: 256 states on Moore's neighbourhood
  let a = &mut h.state_mut().app;
  a.apply(Command::value("file.soup", "64 Display256 7"));
  assert_eq!(a.doc.rule.name(), "Display256", "{}", said(a));
  wait(a, Duration::from_secs(20), |a, _| {
    drawn(a, VisId::Cost)
      .is_some_and(|d| d.got.as_ref().is_some_and(|g| g.data.downcast_ref::<LutData>().is_some_and(|d| d.why.as_ref().is_some_and(|w| w.line().contains("Display256")))))
  })
  .expect("its data");
  h.run_steps(2);
  assert!(marks_of(&mut h, VisId::Cost).iter().all(|m| !m.reading.value.ends_with("of a table in use")));
  assert!(written(&mut h, VisId::Cost, vis::draw).contains("Its table is too large"));
}

/// The stages drawn are of the rule that runs, each its log's number; where the logs have none of it, why, and those of
/// the paper's example in their place. Every rule of the batch, those of no transition and the one the compiler gave up
/// on among them, is whole at every size.
///
/// spec: visrule.compile
/// spec: vis.rules
#[test]
fn compilation_is_of_the_rule_running_or_says_why_the_logs_have_none_of_it() {
  let r = results();
  let mut h = window(VisId::Compilation, 2);
  let own = drawn(&h.state().app, VisId::Compilation).expect("drawn");
  let of = |name: &str, kind: Kind, network: Option<(usize, u32)>| faults::changed::<LogData>(&own, |d| d.rule = RuleNow { name: name.into(), kind, states: 8, cells: 5, network });
  let read = |h: &mut H, d: &ghl_ui::app::visuals::VisDraw| {
    let marks = with_pen(h, |pen| {
      pen.ask_beside(100_000);
      vis::draw_body(pen, d);
      pen.answers()
    });
    let words = written_of(h, d, vis::draw).replace(" | ", " ");
    (marks.into_iter().map(|m| m.reading.value).collect::<Vec<_>>(), words)
  };
  let mut wrong = Vec::new();
  let mut empty = 0;
  for b in &r.batch {
    let d = of(&b.rule, Kind::Table, b.best_gates.filter(|&g| g > 0).map(|g| (g as usize, b.best_depth.unwrap_or(1))));
    let (values, words) = read(&mut h, &d);
    let family = r.compile.rules.get(&b.rule);
    if b.status != "done" {
      assert!(words.contains(&format!("{}: its table was too large for the compiler; as the paper's example, JvN29's", b.rule)), "{words}");
      assert!(values.contains(&"102 transitions".to_string()), "{}: the example's stages", b.rule);
    } else {
      assert!(words.contains(&format!("{}: ", b.rule)) && !words.contains("the paper's example"), "{}: {words}", b.rule);
      let mut want = vec![format!("{} transitions", group(b.transitions.unwrap() as u64))];
      match family {
        Some(s) => want.extend([format!("{} transitions", s.simplified), format!("{} nodes", s.nodes), format!("{} gates", s.gates)]),
        None => want.extend([
          format!("{} transitions", group(b.after_simplification.unwrap() as u64)),
          format!("{} gates", group(b.built_gates.unwrap() as u64)),
          format!("{} gates", group(b.best_gates.unwrap() as u64)),
        ]),
      }
      for v in want {
        assert!(values.contains(&v) || v.starts_with("1 "), "{}: {v} in {values:?}", b.rule);
      }
      empty += (b.transitions == Some(0)) as usize;
    }
    wrong.extend(faults::at_every_size_of(&mut h, &d, &b.rule));
  }
  assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
  assert_eq!(empty, 2, "guard: rules of no transition");
  // rules the logs have nothing of: why, and the example
  for (name, kind, network, why) in [
    ("B3/S23", Kind::LifeLike, Some((28, 9)), "B3/S23 is given by counts of live neighbours, not by a table"),
    ("BriansBrain", Kind::Tree, None, "BriansBrain is given as a tree: it has no network"),
    ("MyOwn", Kind::Table, None, "MyOwn is run as a table: it has no network"),
    ("MyOwn", Kind::Table, Some((99, 9)), "the paper's logs hold no compilation of MyOwn"),
  ] {
    let d = of(name, kind, network);
    let (values, words) = read(&mut h, &d);
    assert!(words.contains(&format!("{why}; as the paper's example, JvN29's")), "{words}");
    assert!(values.contains(&"102 transitions".to_string()) && values.contains(&"128 gates".to_string()), "{name}: {values:?}");
    let wrong = faults::at_every_size_of(&mut h, &d, name);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
  }
  // and a rule opened is the one it is of
  let a = &mut h.state_mut().app;
  a.apply(Command::value("file.soup", "64 WireWorld 7"));
  wait(a, Duration::from_secs(20), |a, _| {
    drawn(a, VisId::Compilation).is_some_and(|d| d.got.as_ref().is_some_and(|g| g.data.downcast_ref::<LogData>().is_some_and(|d| d.rule.name == "WireWorld")))
  })
  .expect("its data");
  h.run_steps(2);
  let d = drawn(&h.state().app, VisId::Compilation).unwrap();
  let (values, words) = read(&mut h, &d);
  assert!(words.contains("WireWorld: ") && ["6 transitions", "30 transitions", "85 gates", "41 gates"].iter().all(|v| values.contains(&v.to_string())), "{values:?}, {words}");
}

/// spec: visres.case
/// spec: vis.cross
#[test]
fn a_case_clicked_is_picked_in_every_plot_and_clicked_again_opened_under_its_rule() {
  let mut a = squares_at(vec2(1920.0, 1080.0));
  for (k, v) in [VisId::XlRatio, VisId::XlRate].into_iter().enumerate() {
    open(&mut a, v);
    place(&mut a, v, 100.0 + 800.0 * k as f32, 80.0, vec2(780.0, 560.0));
  }
  wait(&mut a, Duration::from_secs(20), |a, _| [VisId::XlRatio, VisId::XlRate].iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  let (mut h, _) = harness(a);
  h.run_steps(2);
  // a case of another pattern, by itself on the plot: chaotic.rle for 65,536 generations
  let id = (results().suite.len()..).find(|&k| case(k).is_some_and(|c| c.name.ends_with("chaotic.rle"))).unwrap();
  let c = case(id).unwrap();
  let at = |h: &mut H, v: VisId| marks_of(h, v).into_iter().filter(|m| m.thing == Some(Thing::Case(id))).map(|m| m.rect.center()).collect::<Vec<_>>();
  let marks = marks_of(&mut h, VisId::XlRatio);
  let alone = |p: egui::Pos2| marks.iter().filter(|m| m.rect.center().distance(p) < 3.0).all(|m| m.thing == Some(Thing::Case(id)));
  let p = at(&mut h, VisId::XlRatio).into_iter().find(|&p| alone(p)).expect("a mark of it that no other lies on");
  click_at(&mut h, p);
  assert!(h.state().app.picks().has(Thing::Case(id)), "{:?}", h.state().app.picks());
  assert_eq!(h.state().app.doc.name, "squares.rle", "picked, not opened");
  // framed in the other plot as in this one: a ring of the warm colour at each of its marks
  let d = drawn(&h.state().app, VisId::XlRate).unwrap();
  assert!(d.picks.has(Thing::Case(id)));
  // read in one, it is lit in the other
  hover(&mut h, p + vec2(0.5, 0.0));
  assert_eq!(drawn(&h.state().app, VisId::XlRate).unwrap().lit, Some(Thing::Case(id)));
  // clicked again: its pattern, under its rule, as it is loaded
  click_at(&mut h, p);
  let a = &mut h.state_mut().app;
  wait(a, Duration::from_secs(30), |a, _| a.doc.name == "chaotic.rle").unwrap_or_else(|| panic!("opened: {}", said(a)));
  assert_eq!(a.doc.rule.name(), c.rule);
  let b = c.boxed.unwrap();
  assert_eq!((a.doc.size, a.session.status().generation), ((b.0, b.1), 0));
  assert!(said(a).contains("a case of the paper's: 65,536 generations under Hutton32b"), "{}", said(a));
  // and it is this universe's own case now, ringed on both
  wait(a, Duration::from_secs(10), |a, _| a.visuals.logs.as_ref().is_some_and(|l| l.cases.contains(&id))).expect("its own case");
}

/// spec: visres.case
#[test]
fn enter_opens_the_case_read_and_a_file_the_library_has_not_is_named() {
  let mut a = squares_at(vec2(1920.0, 1080.0));
  open(&mut a, VisId::Suite);
  place(&mut a, VisId::Suite, 100.0, 80.0, vec2(780.0, 500.0));
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Suite).is_some_and(|d| d.got.is_some())).expect("its data");
  let (mut h, _) = harness(a);
  h.run_steps(2);
  let a = &mut h.state_mut().app;
  a.focus = Focus::Panel(vis(VisId::Suite));
  // by the arrows alone, to the first case that is a soup
  let mut read = None;
  for _ in 0..140 {
    press(a, Key::Right);
    a.tick(a.now + 0.02);
    read = a.marks.read.as_ref().and_then(|r| r.mark.thing);
    if matches!(read, Some(Thing::Case(k)) if case(k).unwrap().soup().is_some()) {
      break;
    }
  }
  let Some(Thing::Case(k)) = read else { panic!("no case read by the arrows") };
  let c = case(k).unwrap();
  let (side, seed) = c.soup().expect("a soup reached by the arrows");
  press(a, Key::Enter);
  assert_eq!((a.doc.name.as_str(), a.doc.rule.name()), (c.name.as_str(), c.rule.as_str()), "{}", said(a));
  // the very cells of the paper's harness
  let want = ghl_ui::results::harness_soup(side, seed);
  let got = a.session.with(move |u| {
    let mut out = vec![0; side * side];
    u.read_region(ghl::Rect::new(0, 0, side as u64, side as u64), &mut out);
    out
  });
  assert!(got == want.cells, "the soup's cells");
  wait(a, Duration::from_secs(10), |a, _| a.visuals.logs.as_ref().is_some_and(|l| l.cases.iter().any(|&q| case(q).unwrap().name == c.name))).expect("known as its own case");
  // one whose file the library has not: named, and nothing opened
  let gone = (0..).take_while(|&k| case(k).is_some()).find(|&k| case(k).unwrap().file.starts_with("golly@")).expect("a case of another commit of Golly's");
  assert!(!a.open_case(gone));
  assert!(said(a).contains("its file is not in the library") && said(a).contains(&case(gone).unwrap().file), "{}", said(a));
  assert_eq!(a.doc.name, c.name, "the universe on screen is unchanged");
}

/// Every case is one that opens, or names its file.
///
/// spec: visres.case
#[test]
fn every_case_has_a_soup_a_file_in_the_library_or_a_file_to_name() {
  let (mut soups, mut files, mut named) = (0, 0, 0);
  for k in 0.. {
    let Some(c) = case(k) else { break };
    match (c.soup(), c.found()) {
      (Some(_), _) => soups += 1,
      (None, Some(p)) => {
        assert!(matches!(ghl_ui::patterns::kind(&p).0, ghl_ui::patterns::Kind::Rle | ghl_ui::patterns::Kind::Macrocell), "{}", p.display());
        files += 1;
      }
      (None, None) => {
        assert!(!c.file.is_empty(), "{}", c.name);
        named += 1;
      }
    }
  }
  println!("{soups} soups, {files} files, {named} not in the library");
  assert_eq!(soups + files + named, 527);
  assert!(files > 400 && soups >= 10, "guard: {files}, {soups}");
}

/// spec: visres.xl-ratio
#[test]
fn an_entry_of_the_legend_shows_and_hides_what_it_names() {
  let mut h = window(VisId::XlRatio, 2);
  let count = |h: &mut H, k: Kind| marks_of(h, VisId::XlRatio).iter().filter(|m| matches!(m.thing, Some(Thing::Case(c)) if case(c).unwrap().kind == k)).count();
  let entry = |h: &mut H, key: &str| {
    marks_of(h, VisId::XlRatio)
      .into_iter()
      .find(|m| m.thing == Some(Thing::Switch(ghl_ui::vis_set::of(VisId::XlRatio).into_iter().find(|d| d.key == key).unwrap().key)))
      .unwrap_or_else(|| panic!("an entry of {key}"))
  };
  let was: Vec<usize> = Kind::ALL.iter().map(|&k| count(&mut h, k)).collect();
  assert_eq!(was.iter().sum::<usize>(), 914);
  let e = entry(&mut h, "trees");
  assert_eq!(e.reading.value, "shown");
  click_at(&mut h, e.rect.center());
  let now: Vec<usize> = Kind::ALL.iter().map(|&k| count(&mut h, k)).collect();
  assert_eq!(now, [was[0], was[1], was[2], 0], "the trees hidden, and nothing else");
  assert_eq!(entry(&mut h, "trees").reading.value, "hidden");
  // the rings, and an engine
  let e = entry(&mut h, "cpu");
  click_at(&mut h, e.rect.center());
  let e = entry(&mut h, "recursion");
  click_at(&mut h, e.rect.center());
  let left = marks_of(&mut h, VisId::XlRatio);
  let left: Vec<&Mark> = left.iter().filter(|m| matches!(m.thing, Some(Thing::Case(_)))).collect();
  let shown = |m: &Mark| m.reading.name.ends_with(With::Gpu.words()) && !m.reading.against.as_ref().unwrap().contains("the recursion finishing first");
  let not: Vec<&&Mark> = left.iter().filter(|m| !shown(m)).take(3).collect();
  assert!(!left.is_empty() && not.is_empty(), "{} left, some that are hidden: {not:?}", left.len());
  // each again, by the keys: its cursor is where the last click was
  let a = &mut h.state_mut().app;
  a.focus = Focus::Panel(vis(VisId::XlRatio));
  for key in ["recursion", "cpu", "trees"] {
    let d = ghl_ui::vis_set::of(VisId::XlRatio).into_iter().find(|d| d.key == key).unwrap();
    let at = entry(&mut h, key).rect.center();
    hover(&mut h, at);
    press(&mut h.state_mut().app, Key::Enter);
    assert_eq!(h.state().app.settings.vis.get(VisId::XlRatio, d), 1, "{key}");
    h.run_steps(1);
  }
  assert_eq!(Kind::ALL.iter().map(|&k| count(&mut h, k)).collect::<Vec<_>>(), was);
  // all of them hidden: it says so
  for k in Kind::ALL {
    h.state_mut().app.settings.vis.set(VisId::XlRatio, ghl_ui::vis_set::kind_switch(k), 0);
  }
  h.run_steps(1);
  assert!(written(&mut h, VisId::XlRatio, vis::draw).contains("every case is hidden: the legend shows them again"));
}

/// spec: visres.here
#[test]
fn this_run_is_a_mark_that_moves_as_it_runs() {
  let mut a = App::new(AppConfig {
    open: Some(hutton32("misc/squares.rle")),
    size: vec2(1920.0, 1080.0),
    engines: ghl::Config::cpu(),
    settings: apart(vec2(1920.0, 1080.0)),
    ..Default::default()
  });
  open(&mut a, VisId::XlRate);
  place(&mut a, VisId::XlRate, 100.0, 80.0, vec2(780.0, 560.0));
  wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.got.contains_key(&Fetch::Here)).expect("handed");
  let of = |a: &App| a.visuals.got[&Fetch::Here].data.downcast_ref::<HereData>().unwrap().clone();
  assert_eq!(of(&a).here.rate(), None, "nothing ran yet");
  assert!(!of(&a).logs.cases.is_empty(), "its cases in the logs");
  let (mut h, _) = harness(a);
  h.run_steps(2);
  assert!(written(&mut h, VisId::XlRate, vis::draw).contains("this universe has not run yet"));
  let mine = |h: &mut H| marks_of(h, VisId::XlRate).into_iter().find(|m| m.reading.name.starts_with("this run: squares.rle under Hutton32"));
  assert!(mine(&mut h).is_none());
  let mut seen: Vec<(u64, f64, egui::Pos2)> = Vec::new();
  for n in [2048u64, 8192, 40960] {
    let a = &mut h.state_mut().app;
    a.apply(Command::value("run.goto", &n.to_string()));
    wait(a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == n).expect("run");
    wait(a, Duration::from_secs(30), |a, _| of(a).here.generation == n).expect("noted");
    h.run_steps(2);
    let d = of(&h.state().app);
    // the box as it was opened, times the generations, over the universe's own clock
    let ran = h.state().app.session.with(|u| u.ran().as_secs_f64());
    assert!((d.here.seconds - ran).abs() < 1e-9, "{} against {ran}", d.here.seconds);
    assert_eq!((d.here.gens, d.here.boxed), (n, (650, 423)));
    let rate = 650.0 * 423.0 * n as f64 / ran;
    assert!((d.here.rate().unwrap() / rate - 1.0).abs() < 1e-9);
    let m = mine(&mut h).expect("this run's mark");
    assert_eq!(m.reading.value, format!("{} cell-updates a second", vis::logs::rate_words(rate)));
    assert!(m.reading.name.contains(&format!("{} generations", group(n))), "{}", m.reading.name);
    seen.push((n, ran, m.rect.center()));
  }
  assert!(seen.windows(2).all(|w| w[1].1 > w[0].1 && w[1].2.x > w[0].2.x), "it moves on with the run's time: {seen:?}");
  // gone back to the start, it has not run again
  let a = &mut h.state_mut().app;
  a.apply(Command::act("run.rewind"));
  wait(a, Duration::from_secs(10), |a, _| of(a).here.rate().is_none()).expect("begun again");
}

/// spec: visres.again
#[test]
fn a_pattern_is_timed_on_a_copy_as_the_benchmark_times_it_and_joins_the_plots() {
  let mut settings = apart(vec2(1920.0, 1080.0));
  settings.measured.clear();
  let hooks = ghl_ui::app::Hooks { today: Some(Arc::new(|| "2026-12-23".to_string())), ..Default::default() };
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/chaotic.rle")), size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), settings, hooks, ..Default::default() });
  a.apply(Command::value("run.step-n", "100"));
  wait(&mut a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 100).expect("stepped");
  keys(&mut a, "fb");
  assert!(a.timing_as_benchmark(), "{}", said(&a));
  assert!(a.vis_on(VisId::XlRate), "the plot it is drawn on opened with it");
  wait(&mut a, Duration::from_secs(120), |a, _| !a.timing_as_benchmark()).expect("timed");
  run_for(&mut a, 0.2);
  assert_eq!(a.session.status().generation, 100, "the universe on screen is as it was");
  let m = a.settings.measured.last().cloned().expect("kept");
  assert_eq!((m.name.as_str(), m.rule.as_str(), m.gens, m.date.as_str()), ("chaotic.rle", "Hutton32b", 65_536, "2026-12-23"));
  assert_eq!(m.boxed, (151, 132), "the pattern as it is opened, not as it had run");
  let (t, first) = m.cpu.expect("with the CPU alone");
  assert!(t > 0.0 && first != First::Gpu);
  assert_eq!(m.gpu, None, "no GPU here");
  assert!(said(&a).contains("with the CPU alone") && said(&a).contains("there is no GPU for the engines here"), "{}", said(&a));
  let id = m.case().expect("a case of bench-xl's");
  // on both plots, joined to the paper's case; with its day in its reading
  open(&mut a, VisId::XlRatio);
  place(&mut a, VisId::XlRatio, 100.0, 80.0, vec2(780.0, 560.0));
  place(&mut a, VisId::XlRate, 900.0, 80.0, vec2(780.0, 560.0));
  wait(&mut a, Duration::from_secs(10), |a, _| [VisId::XlRatio, VisId::XlRate].iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  let (mut h, _) = harness(a);
  h.run_steps(2);
  for v in [VisId::XlRatio, VisId::XlRate] {
    let marks = marks_of(&mut h, v);
    let mine: Vec<&Mark> = marks.iter().filter(|m| m.reading.name.contains("timed here on 2026-12-23")).collect();
    assert_eq!(mine.len(), 1, "{}", v.name());
    assert_eq!(mine[0].thing, Some(Thing::Case(id)));
    let c = case(id).unwrap();
    let want = if v == VisId::XlRatio {
      format!("{}× as fast as Golly", vis::logs::ratio_words(c.golly.unwrap() / t))
    } else {
      format!("{} cell-updates a second", vis::logs::rate_words(c.updates().unwrap() / t))
    };
    assert_eq!(mine[0].reading.value, want);
    assert!(mine[0].reading.against.as_ref().unwrap().contains("the paper's run took"), "{:?}", mine[0].reading);
  }
  // timed again, the newer takes the older's place; stopped, nothing is lost
  let a = &mut h.state_mut().app;
  let n = a.settings.measured.len();
  keys(a, "fb");
  assert!(a.timing_as_benchmark());
  keys(a, "fb");
  wait(a, Duration::from_secs(30), |a, _| !a.timing_as_benchmark()).expect("stopped");
  run_for(a, 0.1);
  assert_eq!(a.settings.measured.len(), n);
  assert!(a.settings.measured.last().unwrap().cpu.is_some());
  // and kept with the settings
  let again = ghl_ui::settings::Settings::from_json(&a.settings.to_json());
  // (a time read back is as it was written to a part in 10^12: JSON's digits are not all of a number's)
  let of = |m: &[ghl_ui::app::vis_results::Measured]| -> Vec<ghl_ui::app::vis_results::Measured> {
    let near = |t: f64| (t * 1e12).round() / 1e12;
    m.iter().cloned().map(|mut m| {
      m.cpu = m.cpu.map(|(t, k)| (near(t), k));
      m.gpu = m.gpu.map(|(t, k)| (near(t), k));
      m
    }).collect()
  };
  assert_eq!(of(&again.measured), of(&a.settings.measured));
}

/// spec: visres.case
#[test]
fn a_case_is_found_by_its_pattern_its_rule_and_its_run_length() {
  let mut a = squares_at(vec2(1920.0, 1080.0));
  keys(&mut a, "fc");
  assert!(a.palette.is_some(), "F C asks which");
  let rows = a.case_rows("chaotic 65536");
  assert_eq!(rows.len(), 1, "{:?}", rows.iter().map(|r| &r.label).collect::<Vec<_>>());
  assert!(rows[0].label.starts_with("chaotic · Hutton32b · 65,536 generations") && rows[0].tag.as_ref().unwrap().ends_with('×'));
  assert!(a.case_rows("no such pattern").is_empty());
  assert_eq!(a.case_rows("").len(), 200);
  type_text(&mut a, "chaotic 65536");
  press(&mut a, Key::Enter);
  let id: usize = rows[0].value.as_ref().unwrap().parse().unwrap();
  assert!(a.picks().has(Thing::Case(id)) && a.vis_on(VisId::XlRatio), "picked, and a plot of it opened");
  assert_eq!(a.focus, Focus::Panel(vis(VisId::XlRatio)));
}

/// `path` with the engines on the device the window draws with, at generation `g`, the GPU's tiles holding
/// the state. None where the machine has no GPU's engines.
fn on_the_gpu(path: std::path::PathBuf, g: u64) -> Option<(App, egui_wgpu::RenderState)> {
  let size = vec2(1920.0, 1080.0);
  let (rs, mut hooks) = gpu_render_state();
  hooks.today = Some(Arc::new(|| "2026-12-23".to_string()));
  let mut settings = apart(size);
  settings.measured.clear();
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::default(), settings, hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_)))
    .expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return None;
  }
  a.session.hold(Some(ghl::EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", &g.to_string()));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == g).expect("the generation");
  assert_eq!(a.session.status().holder, ghl::EngineKind::GpuSharedTile, "the GPU's tiles hold the state");
  Some((a, rs))
}

/// What a generation costs is the GPU's own record of its last epoch, a mark among the paper's soups; the
/// epochs before it stay behind it as the run goes on, and on the host there is none.
///
/// spec: viseng.cost
#[test]
fn this_universes_generation_on_the_gpu_is_its_last_epochs_own_record() {
  let Some((mut a, rs)) = on_the_gpu(hutton32("misc/squares.rle"), 4096) else { return };
  open(&mut a, VisId::GpuCost);
  place(&mut a, VisId::GpuCost, 620.0, 120.0, VisId::GpuCost.info().steps[2]);
  let cost = |a: &App| drawn(a, VisId::GpuCost).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<EpochCost>().cloned());
  wait(&mut a, Duration::from_secs(20), |a, _| cost(a).is_some_and(|e| e.why.is_none())).expect("an epoch");
  let e = cost(&a).unwrap();
  let own = a.session.with(|u| u.gpu_epoch()).expect("the engine's own");
  assert_eq!((e.w, e.h, e.k, e.gens, e.took, e.kernel.as_str()), (own.w, own.h, own.k, own.generations, own.took.as_secs_f64(), own.kernel.as_str()));
  assert!(e.w >= 650 && e.h >= 423, "the grid holds the squares: {} × {}", e.w, e.h);
  assert_eq!((e.rule.as_str(), e.planes, e.gates), ("Hutton32", 5, Some(342)));
  // its mark, among Hutton32's curves
  let (mut h, _) = harness_on(a, rs);
  h.run_steps(2);
  let marks = marks_of(&mut h, VisId::GpuCost);
  let each = e.took / e.gens as f64;
  let mine: Vec<&Mark> = marks.iter().filter(|m| m.reading.name.starts_with("this universe on the GPU, a grid of ")).collect();
  assert_eq!(mine.len(), 1, "on the one plot of its planes");
  assert_eq!(mine[0].reading.value, format!("{} a generation", vis::price::ns_words(each)));
  assert!(mine[0].reading.name.contains(&format!("{} × {} cells", group(e.w), group(e.h))), "{:?}", mine[0].reading);
  // the run goes on: another epoch is the last, and the one before stays
  let a = &mut h.state_mut().app;
  for g in [8192u64, 12_288] {
    a.apply(Command::value("run.step-n", "4096"));
    wait(a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == g).expect("the generation");
    wait(a, Duration::from_secs(10), |a, _| cost(a).is_some_and(|c| c.why.is_none() && c.generation == g)).expect("its epoch");
  }
  let now = cost(a).unwrap();
  assert!(!now.before.is_empty() && now.before.windows(2).all(|w| w[0].generation < w[1].generation), "{:?}", now.before);
  assert!(now.before.iter().all(|b| b.generation < now.generation && b.each > 0.0));
  // the host takes the state: the GPU steps nothing, and it says who does
  a.session.hold(Some(ghl::EngineKind::HostCells));
  a.apply(Command::act("run.step"));
  wait(a, Duration::from_secs(20), |a, _| cost(a).is_some_and(|c| c.why.is_some())).expect("why");
  assert_eq!(cost(a).unwrap().why, Some(ghl_ui::nodata::NoData::held_by(ghl::EngineKind::HostCells, ghl_ui::nodata::Part::GridCost)));
}

/// The rates say whose they are: the engines' own as they run in the program, which are the paper's until
/// this machine's are measured; and those measured here, of a universe made with its GPU.
///
/// spec: visres.floor
#[test]
fn the_floors_rates_say_whether_they_are_this_machines() {
  let Some((mut a, rs)) = on_the_gpu(hutton32("misc/squares.rle"), 1024) else { return };
  open(&mut a, VisId::WhyFloor);
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::WhyFloor), "max")));
  let rates = |a: &App| drawn(a, VisId::WhyFloor).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<RatesNow>().cloned());
  wait(&mut a, Duration::from_secs(20), |a, _| rates(a).is_some()).expect("the engines' rates");
  let r = rates(&a).unwrap();
  assert!(!matches!(r.here, OwnRates::Measured { .. }));
  let own = a.session.with(|u| (u.observer().calibration(), u.observer().floor_table()));
  assert_eq!((&r.cal.rates, r.cal.rho, &r.floor), (&own.0.rates, own.0.rho, &own.1));
  // this machine's own: as a universe made with the GPU measures them at its start
  let ctx = ghl::GpuContext::from_device(rs.device.clone(), rs.queue.clone(), rs.adapter.get_info());
  let mut u = ghl::Universe::with_gpu(ghl::Rule::named("Hutton32").unwrap(), ghl::Config { engines: ghl::Engines::Gpu, ..Default::default() }, ctx).expect("a universe on it");
  u.step(1);
  let o = u.observer();
  let here = RatesNow { generation: 0, rule: "Hutton32".into(), cal: o.calibration(), floor: o.floor_table(), here: OwnRates::Not(String::new()) };
  assert!(here.cal.rates.measured && here.cal.rates.r_b > 1e9 && here.cal.rates.r_p > 1e7, "{:?}", here.cal.rates);
  // a probe's price is the one rate over the other; the windows kept are those from the floor up, which is the
  // engine's choice and not this measurement's (made beside other work, its price may come out at anything)
  assert!((here.cal.rho - here.cal.rates.r_b / here.cal.rates.r_p).abs() <= 1e-6 * here.cal.rho, "{:?}", here.cal.rates);
  assert!(here.floor.windows(2).all(|w| w[0].memoized <= w[1].memoized), "{:?}", here.floor);
  assert!(!here.floor[0].memoized && here.floor.iter().any(|f| f.memoized), "{:?}", here.floor);
  let (mut h, _) = harness_on(a, rs);
  for r in [&r, &here] {
    let (head, end) = if r.cal.rates.measured {
      ("What this machine does a second", "measured here at the start")
    } else {
      ("What the paper's machine does a second", "as the paper measured them")
    };
    let mut d = drawn(&h.state().app, VisId::WhyFloor).unwrap();
    d.got.as_mut().unwrap().data = Arc::new(r.clone());
    let text = with_pen(&mut h, |pen| {
      pen.words = Some(Vec::new());
      vis::draw_body(pen, &d);
      pen.words.take().unwrap().into_iter().map(|w| w.0).collect::<Vec<_>>().join(" ")
    });
    assert!(text.contains(&head.to_uppercase()), "{text}");
    assert_eq!(text.contains("The engines run with these, the paper's, shipped with the library."), !r.cal.rates.measured, "{text}");
    let price = with_pen(&mut h, |pen| {
      pen.ask_beside(1000);
      vis::draw_body(pen, &d);
      pen.answers()
    });
    let price = price.iter().find(|m| m.reading.name == "the price of one probe").expect("the line of a probe's price");
    assert_eq!(price.reading.value, format!("{} cell-updates", group(r.cal.rho.round() as u64)));
    // (whose they are; and where this machine's own are being measured by then, that)
    assert!(price.reading.against.as_ref().unwrap().contains(end), "{:?}", price.reading);
  }
}

/// This machine's own rates are measured while the visual is open, beside the universe and once the GPU has nothing
/// to step; the engines keep theirs.
///
/// spec: visres.floor
#[test]
fn this_machines_rates_are_measured_beside_the_universe_once_the_gpu_rests() {
  let Some((mut a, rs)) = on_the_gpu(hutton32("misc/squares.rle"), 1024) else { return };
  let rates = |a: &App| drawn(a, VisId::WhyFloor).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<RatesNow>().cloned());
  // while the GPU runs the universe its epochs would be in the measurement: it waits, and says what for
  a.apply(Command::act("run.play"));
  open(&mut a, VisId::WhyFloor);
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::WhyFloor), "max")));
  wait(&mut a, Duration::from_secs(20), |a, _| rates(a).is_some()).expect("the engines' rates");
  run_for(&mut a, 1.5);
  assert_eq!(rates(&a).unwrap().here, OwnRates::Once("the GPU has nothing to step"));
  a.apply(Command::act("run.play"));
  a.session.settle();
  let cells = |a: &App| {
    a.session.with(|u| {
      let r = u.bounding_box().unwrap();
      let mut v = vec![0u8; (r.w * r.h) as usize];
      u.read_region(r, &mut v);
      (u.generation(), r, v)
    })
  };
  let before = cells(&a);
  wait(&mut a, Duration::from_secs(30), |a, _| rates(a).unwrap().here == OwnRates::Measuring).expect("the GPU rests: it is measured");
  wait(&mut a, Duration::from_secs(120), |a, _| rates(a).unwrap().here != OwnRates::Measuring).expect("measured");
  let r = rates(&a).unwrap();
  let own = r.own().unwrap_or_else(|| panic!("{:?}", r.here));
  assert!(own.cal.rates.measured && own.cal.rates.r_b > 1e9 && own.cal.rates.r_p > 1e7 && !own.cal.r_b.is_empty() && !own.cal.r_p.is_empty(), "{:?}", own.cal);
  assert!((own.cal.rho - own.cal.rates.r_b / own.cal.rates.r_p).abs() <= 1e-6 * own.cal.rho);
  assert!(own.floor.iter().all(|f| f.memoized == (f.window >= own.cal.floor_window)) && own.floor == own.cal.floor_table(), "{:?}", own.floor);
  // the universe and the engines are as they were
  assert!(cells(&a) == before, "not a cell nor a generation of the universe has changed");
  assert_eq!(a.session.with(|u| u.observer().calibration()), r.cal, "the engines run with the rates they had");
  assert!(!r.cal.rates.measured);
  // it says so: whose the rates are, when they were measured, and what the engines run with
  let (mut h, rs) = harness_on(a, rs);
  h.run_steps(3);
  snapshot_panel(&mut h, &rs, vis(VisId::WhyFloor), "vis_why_floor_here", false);
  let d = drawn(&h.state().app, VisId::WhyFloor).unwrap();
  let text = with_pen(&mut h, |pen| {
    pen.words = Some(Vec::new());
    vis::draw_body(pen, &d);
    pen.words.take().unwrap().into_iter().map(|w| w.0).collect::<Vec<_>>().join(" ")
  });
  for t in ["WHAT THIS MACHINE DOES A SECOND", "Measured beside the universe", "by those the floor is a window of"] {
    assert!(text.contains(t), "{t}: {text}");
  }
  assert!(foot(&mut h, VisId::WhyFloor).starts_with("measured here, 2026-12-23"), "{}", foot(&mut h, VisId::WhyFloor));
  // once a rule: closed and opened again it is the measurement there was, and another rule's is its own
  let a = &mut h.state_mut().app;
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::WhyFloor), "close")));
  open(a, VisId::WhyFloor);
  wait(a, Duration::from_secs(20), |a, _| rates(a).is_some_and(|n| n.own().is_some())).expect("there");
  assert_eq!(rates(a).unwrap().own().unwrap().cal, own.cal);
  a.apply(Command::value("file.soup", "128 B3/S23 7"));
  wait(a, Duration::from_secs(120), |a, _| rates(a).is_some_and(|n| n.rule == "B3/S23" && n.own().is_some())).unwrap_or_else(|| panic!("{:?}", rates(a).map(|r| (r.rule, r.here))));
  assert_ne!(rates(a).unwrap().own().unwrap().cal, own.cal);
}

/// Timed with the GPU in the race too: two times of the one pattern, two marks.
///
/// spec: visres.again
#[test]
fn a_pattern_is_timed_with_the_gpu_in_the_race_too() {
  let Some((mut a, rs)) = on_the_gpu(hutton32("misc/chaotic.rle"), 128) else { return };
  keys(&mut a, "fb");
  assert!(a.timing_as_benchmark(), "{}", said(&a));
  wait(&mut a, Duration::from_secs(300), |a, _| !a.timing_as_benchmark()).expect("timed");
  run_for(&mut a, 0.2);
  assert_eq!(a.session.status().generation, 128, "the universe on screen is as it was");
  let m = a.settings.measured.last().cloned().expect("kept");
  let ((cpu, first), (gpu, _)) = (m.cpu.expect("with the CPU alone"), m.gpu.expect("with the GPU"));
  assert!(cpu > 0.0 && gpu > 0.0 && first != First::Gpu, "{m:?}");
  wait(&mut a, Duration::from_secs(10), |a, _| drawn(a, VisId::XlRate).is_some_and(|d| d.got.is_some())).expect("its data");
  place(&mut a, VisId::XlRate, 620.0, 120.0, VisId::XlRate.info().steps[2]);
  let (mut h, _) = harness_on(a, rs);
  h.run_steps(2);
  let marks = marks_of(&mut h, VisId::XlRate);
  for (w, t) in [(With::Cpu, cpu), (With::Gpu, gpu)] {
    let mine: Vec<&Mark> = marks.iter().filter(|k| k.reading.name.contains(&format!("{}: timed here on 2026-12-23", w.words()))).collect();
    assert_eq!(mine.len(), 1, "{}", w.words());
    assert_eq!(mine[0].reading.value, format!("{} cell-updates a second", vis::logs::rate_words(m.updates() / t)));
  }
}
