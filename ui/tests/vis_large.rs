//! The visuals with the counts of a large universe (ui/spec.html, Visuals, in general). What draws them here is
//! mostly small: a count has three figures and a generation five. But a run on the recursion passes generation
//! 2^60 within minutes, and a pattern of a million tiles has counts of eight figures. The data of a small universe
//! with its counts as a large one has them, and a view of four million cells, keep to the room of every panel.

mod common;
#[path = "common/faults.rs"]
mod faults;

use std::{sync::Arc, time::Duration};

use common::{e2e::*, vis::*, *};
use egui::vec2;
use faults::*;
use ghl::{inspect::CellTile, EngineKind, Rect};
use ghl_ui::{
  app::{
    vis_eng::{CellsData, CellsKept, EventsData, RunLog},
    vis_memo::{NodeData, NodeLog, StepData, StepLog, TableData, TableLog},
    vis_results::{EpochCost, EpochWas, HereData},
    visuals::{Fetch, VisDraw},
    App, AppConfig, Command,
  },
  vis::VisId,
};

/// Where a run on the recursion gets to.
const FAR: u64 = 1 << 60;

/// A count of a small universe as a large one has it.
fn up(n: u64) -> u64 {
  n.saturating_mul(100_003)
}

/// An app of 1920 × 1080 on the host's engines with a soup of `side` cells of `rule`.
fn soup(side: u32, rule: &str) -> App {
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(AppConfig { size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("file.soup", &format!("{side} {rule} 7")));
  assert_eq!(a.doc.rule.name(), rule, "{}", said(&a));
  a.cursor = Some((20, 20));
  a
}

fn step(a: &mut App, n: u64) {
  let g = a.session.status().generation + n;
  a.apply(Command::value("run.step-n", &n.to_string()));
  wait(a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == g).expect("stepped");
}

/// The visuals `of` open, their data in: as they are drawn.
fn all_drawn(a: App, of: &[VisId]) -> (H, Vec<VisDraw>) {
  let (h, _, all) = all_drawn_on(a, of);
  (h, all)
}

fn all_drawn_on(a: App, of: &[VisId]) -> (H, egui_wgpu::RenderState, Vec<VisDraw>) {
  let mut a = a;
  for (k, &v) in of.iter().enumerate() {
    open(&mut a, v);
    place(&mut a, v, 60.0 + 300.0 * k as f32, 80.0, v.info().steps[1]);
  }
  // (a step with them open: what they keep of the run has one)
  step(&mut a, 8);
  for &v in of {
    wait(&mut a, Duration::from_secs(60), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some_and(|g| g.took >= 0.0))).unwrap_or_else(|| panic!("{}'s data", v.name()));
  }
  for _ in 0..4 {
    a.session.settle();
    a.tick(a.now + 0.02);
  }
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let all = of.iter().map(|&v| drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} drawn", v.name()))).collect();
  (h, rs, all)
}

/// A visual at every size as far along: as it follows the run, behind it, and held still far from it.
fn far_along(h: &mut H, d: VisDraw, what: &str) -> Vec<String> {
  let mut d = d;
  d.got.as_mut().expect("data").generation = FAR;
  d.viewport = FAR;
  let mut wrong = at_every_size_of(h, &d, what);
  wrong.extend(at_every_size_of(h, &VisDraw { behind: Some(12.3), ..d.clone() }, &format!("{what}, behind")));
  wrong.extend(at_every_size_of(h, &VisDraw { still: true, viewport: FAR + 123_456_789_012, ..d }, &format!("{what}, held still")));
  wrong
}

/// A run as long, its counts a million tiles'.
fn long_run(run: &RunLog) -> RunLog {
  let mut run = run.clone();
  let n = run.points.len() as u64;
  for (k, p) in run.points.iter_mut().enumerate() {
    let k = k as u64 + 1;
    p.generation = FAR - n + k;
    p.work.generations = k;
    p.work.tiles = k * 1_234_567;
    p.work.strips = k * 19_753_072;
    p.work.strips_changed = k * 12_345_678;
    p.work.events = k * 987_654_321;
    p.grid = Some(1 << 42);
    p.ran = 1e6 + k as f64;
  }
  run
}

fn none(wrong: Vec<String>) {
  assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// spec: vis.rules
#[test]
fn the_plain_cells_visuals_with_a_hundred_thousand_tiles() {
  let mut a = soup(64, "Hutton32");
  hold(&mut a, EngineKind::HostCells);
  let (mut h, all) = all_drawn(a, &[VisId::Strips, VisId::Tiles, VisId::Selection]);
  let mut wrong = Vec::new();
  for d in all {
    let d = many_tiles(&d);
    wrong.extend(far_along(&mut h, d, "99,999 tiles"));
  }
  none(wrong);
}

/// A visual of plain cells with 99,999 tiles, every strip of them stepped, far along a run.
fn many_tiles(d: &VisDraw) -> VisDraw {
  let tiles: Vec<CellTile> = (0..99_999i64).map(|k| CellTile { x: k % 333 * 64, y: k / 333 * 64, stepped: Some((0xffff, 0x7fff)), active: true, live: 4096 }).collect();
  let d = changed::<CellsData>(d, |d| {
    assert!(d.why.is_none(), "guard: plain cells hold it: {:?}", d.why);
    d.generation = FAR;
    d.live = vec![Some(4096); tiles.len()];
    d.tiles = tiles;
    d.ring = Some((64 * 320, 64 * 299));
  });
  kept::<CellsKept>(&d, |k| k.run = Arc::new(long_run(&k.run)))
}

/// spec: vis.rules
#[test]
fn the_events_visual_with_a_billion_cells_to_evaluate() {
  let mut a = soup(64, "Display256");
  hold(&mut a, EngineKind::HostCells);
  let (mut h, all) = all_drawn(a, &[VisId::Events]);
  none(far_along(&mut h, many_events(&all[0]), "a billion events"));
}

/// Events with a billion cells to evaluate, far along a run.
fn many_events(d: &VisDraw) -> VisDraw {
  let d = changed::<EventsData>(d, |d| {
    assert!(d.why.is_none(), "guard: the events keep a list: {:?}", d.why);
    d.generation = FAR;
    d.n = Some(1_234_567_890);
    d.population = Some(9_876_543_210);
    d.grid = Some(Rect::new(-(1 << 20), -(1 << 20), 1 << 21, 1 << 21));
  });
  kept::<RunLog>(&d, |run| *run = long_run(run))
}

/// spec: vis.rules
#[test]
fn the_memos_visuals_with_a_hundred_million_nodes() {
  let (mut h, _rs) = with_steps();
  let mut wrong = Vec::new();
  for v in [VisId::MemoEntry, VisId::MemoTable, VisId::Learning, VisId::Waves, VisId::Floor] {
    let d = drawn(&h.state().app, v).expect("drawn");
    let d = large_memo(&d);
    wrong.extend(far_along(&mut h, d, "a large memo"));
  }
  none(wrong);
}

/// The squares on the recursion with the memo's visuals open and some steps recorded.
fn with_steps() -> (H, egui_wgpu::RenderState) {
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, EngineKind::Host);
  step(&mut a, 2048);
  a.cursor = Some((545, 300));
  a.settings.overlays.nodes_level = 4;
  let (mut h, rs, _) = all_drawn_on(a, &[VisId::MemoEntry, VisId::MemoTable, VisId::Learning, VisId::Waves, VisId::Floor]);
  // (some steps more: the logs beside them, the windows that repeat)
  let app = &mut h.state_mut().app;
  for _ in 0..8 {
    step(app, 8);
    let g = app.session.status().generation;
    wait(app, Duration::from_secs(20), |a, _| a.visuals.got.get(&Fetch::Step).and_then(|g| g.data.downcast_ref::<StepData>()).is_some_and(|d| d.generation == g))
      .expect("the step");
  }
  for _ in 0..4 {
    app.session.settle();
    app.tick(app.now + 0.02);
  }
  (h, rs)
}

/// A visual of the memo with a hundred million nodes, far along a run.
fn large_memo(d: &VisDraw) -> VisDraw {
  match d.id {
    VisId::MemoEntry => {
      let id = |v: u32| if v == 0 { 0 } else { u32::MAX - v % 1000 };
      let d = changed::<NodeData>(d, |d| {
        assert!(d.why.is_none(), "guard: a node: {:?}", d.why);
        d.generation = FAR;
        d.asked = d.asked.map(|_| FAR - 4);
        d.id = id(d.id);
        d.key = d.key.map(|k| k.map(id));
        d.result = d.result.map(id);
        d.population = 1 << 100;
        d.places.n = d.places.n.map(|_| 1_234_567_890);
        d.around.iter_mut().for_each(|v| *v = id(*v));
        if let Some(s) = &mut d.step {
          s.generation = FAR - 8;
          s.times = 123_456_789;
        }
      });
      kept::<NodeLog>(&d, |l| {
        for s in &mut l.steps {
          s.step.generation = FAR - 8;
          s.step.times = 123_456_789;
          s.id = id(s.id);
          s.key = s.key.map(|k| k.map(id));
          s.result = s.result.map(id);
        }
      })
    }
    VisId::MemoTable => {
      let d = changed::<TableData>(d, |d| {
        assert!(d.why.is_none(), "guard: a table: {:?}", d.why);
        d.generation = FAR;
        d.slots = 1 << 30;
        (d.nodes, d.bytes, d.results, d.fresh) = (up(d.nodes), up(d.bytes), up(d.results), up(d.fresh));
        d.far.iter_mut().for_each(|n| *n = up(*n));
        d.further = d.further.map(up);
        d.step = d.step.map(|s| (FAR - 8, s.1, s.2));
        for l in &mut d.levels {
          (l.slots, l.nodes, l.bytes) = (1 << 30, up(l.nodes), up(l.bytes));
          l.placed = l.placed.map(|(n, k)| (up(n), up(k)));
        }
      });
      kept::<TableLog>(&d, |l| {
        let n = l.reads.len() as u64;
        for (k, r) in l.reads.iter_mut().enumerate() {
          r.generation = FAR - 8 * (n - k as u64);
          (r.slots, r.nodes, r.entered) = (1 << 30, up(r.nodes), up(r.entered));
        }
      })
    }
    _ => {
      let d = changed::<StepData>(d, |d| {
        assert!(d.why.is_none(), "guard: a step: {:?}", d.why);
        d.generation = FAR;
        let mut rec = (*d.rec).clone();
        rec.generation = FAR - 8;
        (rec.asks_left_out, rec.windows_left_out) = (1_234_567_890, 123_456_789);
        for l in &mut rec.levels {
          (l.empty, l.found, l.again, l.made, l.computed) = (up(l.empty), up(l.found), up(l.again), up(l.made), up(l.computed));
          (l.first_new, l.nodes) = (u32::MAX - 100_000_000, u32::MAX - 1);
        }
        d.rec = Arc::new(rec);
        for w in &mut d.waves {
          (w.found, w.again, w.made, w.computed) = (up(w.found), up(w.again), up(w.made), up(w.computed));
        }
        (d.area.computed, d.area.found, d.area.empty) = (up(d.area.computed), up(d.area.found), up(d.area.empty));
      });
      kept::<StepLog>(&d, |l| {
        let n = l.steps.len() as u64;
        for (k, s) in l.steps.iter_mut().enumerate() {
          (s.from, s.generation) = (FAR - 8 * (n - k as u64), FAR - 8 * (n - k as u64 - 1));
          for l in &mut s.levels {
            (l.asked, l.missed, l.computed) = (up(l.asked), up(l.missed), up(l.computed));
          }
        }
      })
    }
  }
}

/// The rule's visuals over four million cells in view: their counts are the cells' own.
///
/// spec: vis.rules
#[test]
fn the_rules_visuals_over_four_million_cells_in_view() {
  let mut wrong = Vec::new();
  for rule in ["Hutton32", "B3/S23"] {
    let mut a = soup(2048, rule);
    a.apply(Command::act("view.fit"));
    let mut of = vec![VisId::Gate, VisId::WireShare, VisId::TableLoads, VisId::Network, VisId::Word];
    if rule == "Hutton32" {
      of.push(VisId::Transitions);
    }
    let (mut h, all) = all_drawn(a, &of);
    for d in all {
      wrong.extend(far_along(&mut h, d, &format!("4,194,304 cells of {rule}")));
    }
  }
  none(wrong);
}

/// spec: vis.rules
#[test]
fn the_results_visuals_of_a_run_of_months_on_a_grid_of_a_million_a_side() {
  let mut a = soup(64, "B3/S23");
  step(&mut a, 9);
  let (mut h, all) = all_drawn(a, &[VisId::XlRatio, VisId::XlRate, VisId::Suite]);
  let mut wrong = Vec::new();
  for d in all {
    if !d.got.as_ref().is_some_and(|g| g.data.is::<HereData>()) {
      continue;
    }
    let d = changed::<HereData>(&d, |d| {
      (d.here.generation, d.here.gens, d.here.seconds) = (FAR, FAR, 1.234_567e7);
      d.here.boxed = (1 << 40, 1 << 40);
      for w in &mut d.here.track {
        (w.gens, w.seconds, w.rate) = (FAR, w.seconds * 1e6, w.rate * 1e20);
      }
    });
    wrong.extend(far_along(&mut h, d, "a run of months"));
  }
  // the GPU's own price for a grid as large as it holds
  let app = &mut h.state_mut().app;
  open(app, VisId::GpuCost);
  wait(app, Duration::from_secs(20), |a, _| drawn(a, VisId::GpuCost).is_some_and(|d| d.got.is_some())).expect("GPU cost's data");
  let mut d = drawn(app, VisId::GpuCost).expect("drawn");
  let before = (0..60).map(|k| EpochWas { generation: FAR - (60 - k) * 4096, side: 1e6, each: 0.1 + 1e-3 * k as f64 }).collect();
  d.got.as_mut().unwrap().data = Arc::new(EpochCost {
    generation: FAR,
    why: None,
    w: 1 << 20,
    h: 1 << 20,
    k: 16,
    gens: 1 << 40,
    took: 1.1e11,
    kernel: "hutton32 tiles".into(),
    rule: "Hutton32".into(),
    planes: 5,
    gates: Some(342),
    before,
  });
  wrong.extend(far_along(&mut h, d, "a grid of 2^20 a side"));
  none(wrong);
}

/// Those data in the window, at the sizes of every step, as pictures to look at (`large_NAME_stepN.look.png`).
#[test]
#[ignore = "a look"]
fn looks() {
  let look = |h: &mut H, rs: &egui_wgpu::RenderState, d: VisDraw, f: Fetch| {
    let v = d.id;
    for o in ghl_ui::vis::ALL.iter().filter(|o| o.id != v) {
      h.state_mut().app.settings.board.panel_mut(vis(o.id)).shown = ghl_ui::board::Shown::Closed;
    }
    h.state_mut().app.settings.board.panel_mut(vis(v)).shown = ghl_ui::board::Shown::Open;
    for n in 0..4 {
      let app = &mut h.state_mut().app;
      if n < 3 {
        place(app, v, 700.0, 80.0, v.info().steps[n]);
      } else {
        app.settings.board.panel_mut(vis(v)).shown = ghl_ui::board::Shown::Max;
        app.relayout();
      }
      h.run_steps(3);
      let app = &mut h.state_mut().app;
      let mut got = d.got.clone().unwrap();
      got.generation = FAR;
      app.visuals.got.insert(f, got);
      app.visuals.viewport = FAR;
      snapshot_panel(h, rs, vis(v), &format!("large_{}_step{}", v.item().rsplit('.').next().unwrap(), n + 1), false);
    }
  };
  let mut a = soup(64, "Hutton32");
  hold(&mut a, EngineKind::HostCells);
  let (mut h, rs, all) = all_drawn_on(a, &[VisId::Strips, VisId::Tiles, VisId::Selection]);
  for d in all {
    look(&mut h, &rs, many_tiles(&d), Fetch::Cells);
  }
  let mut a = soup(64, "Display256");
  hold(&mut a, EngineKind::HostCells);
  let (mut h, rs, all) = all_drawn_on(a, &[VisId::Events]);
  look(&mut h, &rs, many_events(&all[0]), Fetch::Events);
  let (mut h, rs) = with_steps();
  for (v, f) in [(VisId::MemoEntry, Fetch::Node), (VisId::MemoTable, Fetch::Table), (VisId::Learning, Fetch::Step), (VisId::Waves, Fetch::Step), (VisId::Floor, Fetch::Step)] {
    let d = drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} drawn", v.name()));
    look(&mut h, &rs, large_memo(&d), f);
    for (o, _) in [(VisId::MemoEntry, 0), (VisId::MemoTable, 0), (VisId::Learning, 0), (VisId::Waves, 0), (VisId::Floor, 0)] {
      h.state_mut().app.settings.board.panel_mut(vis(o)).shown = ghl_ui::board::Shown::Open;
    }
    h.state_mut().app.relayout();
    h.run_steps(3);
  }
}
