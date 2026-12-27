//! Phase 4, the engines at work (ui/spec.html, Visuals: the engines at work): each visual's data
//! against the engine's own counts, and its picture at every step of detail at the scene of its
//! drawing (`ui/mock/vis`: squares.rle about generation 20,480), and as the main window's drawing
//! has it where the board ships it.

use crate::common::{self, faults};

use std::time::Duration;

use common::*;
use ghl::{EngineKind, Rect};
use ghl_ui::{
  nodata::{NoData, Part},
  app::{
    vis_eng::{CellsData, EventsData, RunLog},
    vis_epoch::{cone_words, epoch_words, so_far, EpochRecord, EPOCH_LAYER, RECT, START, TILE_ALL, TILE_BITS},
    vis_lanes::{LanesData, OUT, RAN, SKIPPED},
    visuals::Fetch,
    App, AppConfig, Command, PanelCmd, PointerCmd,
  },
  layout::{PanelId, Place, Shown, Side},
  vis::VisId,
};

/// A visual opened from its lamp.
fn open(app: &mut App, v: VisId) {
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(v))));
}

/// The visual's panel placed at `(x, y)` from the top left with `size`.
fn place(app: &mut App, v: VisId, x: f32, y: f32, size: egui::Vec2) {
  app.settings.board.panel_mut(PanelId::Vis(v)).place = Place { ax: Side::Start, ay: Side::Start, dx: x, dy: y, w: size.x, h: size.y };
  app.relayout();
}

/// The squares of the drawings at generation 20,480, its last `singles` generations stepped one at
/// a time, a frame each (as a run at a generation a frame has them), the cursor on the word the
/// drawings show.
fn squares(size: egui::Vec2, singles: u64) -> App {
  squares_on(size, singles, apart(size))
}

/// [`squares`] with the settings given.
fn squares_on(size: egui::Vec2, singles: u64, settings: ghl_ui::settings::Settings) -> App {
  squares_with(size, singles, settings, None, |_| {})
}

/// [`squares_on`], the cursor placed and `open` opened before the last generations: a visual that
/// keeps what it saw along the run has them.
///
/// The run is held on the recursion up to them, and on plain cells from two before them on (their
/// count of a generation takes the two before it): the engines' races fall where the machine's
/// load puts them, and a flight that lands counts a generation of its own in the span it lands in.
/// The hold is let go of at the end.
fn squares_with(size: egui::Vec2, singles: u64, settings: ghl_ui::settings::Settings, open_first: Option<VisId>, prep: fn(&mut App)) -> App {
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  // (the run's first point, at the start)
  wait(&mut a, Duration::from_secs(30), |a, f| f.generation == 0 && a.visuals.run.points.first().is_some_and(|p| p.generation == 0)).expect("the run's first point");
  let start = 20480 - singles - 2;
  hold(&mut a, EngineKind::Host);
  a.apply(Command::value("run.step-n", &start.to_string()));
  // (the frame of each generation taken by the app, its point in the run's log: a frame the app
  // has not ticked with is newer than what the app has seen)
  let logged = |a: &App, g: u64| a.visuals.run.points.last().is_some_and(|p| p.generation == g);
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == start && logged(a, start)).expect("the drawings' generation, but the last few");
  hold(&mut a, EngineKind::HostCells);
  if let Some(v) = open_first {
    a.cursor = Some((545, 300));
    prep(&mut a);
    open(&mut a, v);
    wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some()).expect("the cell under the cursor");
  }
  for g in start + 1..=20480 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == g && logged(a, g)).expect("a generation on");
    if open_first.is_some() || a.visuals.fetching.contains(&Fetch::Cells) {
      // (a fetch a generation: what it keeps along the run is a generation an entry; the board as
      // shipped has visuals open along it too)
      wait(&mut a, Duration::from_secs(10), |a, _| a.visuals.got.get(&Fetch::Cells).is_some_and(|got| got.generation == g)).expect("the generation's data");
    }
  }
  assert_eq!(a.session.status().holder, EngineKind::HostCells, "plain cells hold the squares, as drawn");
  a.session.hold(None);
  wait(&mut a, Duration::from_secs(10), |a, _| a.session.status().held.is_none()).expect("released");
  a.visuals.run_shared = None;
  // the readout's population is the session's, counted a few times a second: the drawings' is
  // this generation's. (The session's count drifts from the universe's while plain cells hold
  // the state, a few cells either way: reported to ghl; the snapshots that show it are flaky
  // until it is mended)
  let truth = a.session.with(|u| u.population());
  if wait(&mut a, Duration::from_secs(2), move |a, _| a.session.status().population == truth).is_none() {
    eprintln!("the session's population is {}, the universe's {truth}", a.session.status().population);
  }
  a.cursor = Some((545, 300));
  a
}

/// Plain cells' data of the generation shown.
fn cells_data(a: &mut App) -> CellsData {
  a.session.settle();
  let g = a.session.status().generation;
  wait(a, Duration::from_secs(10), |a, _| a.visuals.got.get(&Fetch::Cells).is_some_and(|got| got.generation == g && got.data.downcast_ref::<CellsData>().is_some()))
    .expect("plain cells' data of this generation");
  a.visuals.got[&Fetch::Cells].data.downcast_ref::<CellsData>().cloned().expect("plain cells' data")
}

/// What the fetches took, pinned: the foot says it, and a picture of it is not the same twice; and
/// for the squares at the drawings' generation, the log of their run held exact. (Events says what
/// its list took as well: pinned as the data come.)
fn pin(a: &mut App) {
  probed(a);
  let squares = a.doc.path.as_ref().is_some_and(|p| p.file_name().is_some_and(|n| n == "squares.rle"));
  if squares && a.session.status().generation == 20480 {
    pin_squares_run(a);
  } else {
    pin_fetches(a);
  }
  for g in a.visuals.got.values_mut() {
    if let Some(d) = g.data.downcast_ref::<EventsData>() {
      g.data = std::sync::Arc::new(EventsData { took: 2e-6, ..d.clone() });
    }
  }
}

/// spec: viseng.strips
#[test]
fn the_strips_are_the_engines_own_count_a_generation_a_sample() {
  let mut a = squares(egui::vec2(2560.0, 1440.0), 8);
  open(&mut a, VisId::Strips);
  let d = cells_data(&mut a);
  assert_eq!(d.generation, 20480);
  assert!(d.why.is_none(), "plain cells hold the squares: {:?}", d.why);
  // the tiles are the engine's, every one plain cells hold about the live cells
  let bbox = a.session.with(|u| u.bounding_box()).expect("the squares live");
  let around = Rect::new(bbox.x - 64, bbox.y - 64, bbox.w + 128, bbox.h + 128);
  let tiles = a.session.with(move |u| u.cell_tiles(around));
  assert_eq!(d.tiles, tiles, "the tiles as the engine keeps them");
  let (stepped, strips, changed) = d.stepped();
  assert!(stepped > 0 && strips >= stepped && changed <= strips, "{stepped} tiles, {strips} strips, {changed} changed");
  // each tile's live cells counted in the cells read
  for (t, live) in d.tiles.iter().zip(&d.live).take(8) {
    let r = Rect::new(t.x, t.y, 64, 64);
    let cells = a.session.with(move |u| {
      let mut out = vec![0u8; 64 * 64];
      u.read_region(r, &mut out);
      out
    });
    assert_eq!(*live, Some(cells.iter().filter(|&&c| c != 0).count() as u32), "tile {}, {}", t.x, t.y);
  }
  // the run as the app keeps it: a span a generation for the last eight, each the engine's own
  // count, the last that of the tiles' bits
  let log: RunLog = a.visuals.run.clone();
  let spans = log.plain();
  let last: Vec<_> = spans.iter().rev().take(8).collect();
  assert!(last.iter().all(|s| s.ran == 1), "a span a generation: {last:?}");
  let s = last[0];
  assert_eq!(s.generation, 20480);
  assert_eq!((s.strips as u64, s.changed as u64, s.tiles as u64), (strips, changed, stepped), "the engine's count of the last generation is the tiles' own bits");
  // and summed, the engine's count over the run since the first point
  let w = a.session.with(|u| u.work());
  let first = log.points[0].work;
  let sum: f64 = spans.iter().map(|s| s.strips * s.ran as f64).sum();
  assert!((sum - (w.strips - first.strips) as f64).abs() < 0.5, "{sum} against {}", w.strips - first.strips);
}

/// spec: viseng.strips
#[test]
fn strips_say_why_where_plain_cells_hold_nothing() {
  // the recursion alone holds the state
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig {
    open: Some(hutton32("misc/squares.rle")),
    size,
    engines: ghl::Config { regime: Some(ghl::Regime::HostRecursion), ..ghl::Config::cpu() },
    settings: apart(size),
    ..Default::default()
  });
  a.apply(Command::value("run.step-n", "1024"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 1024).expect("a run of the recursion");
  open(&mut a, VisId::Strips);
  let d = cells_data(&mut a);
  assert!(d.tiles.is_empty(), "no tile held");
  assert_eq!((d.why, d.why_strips), (Some(NoData::held_by(EngineKind::Host, Part::Tiles)), Some(NoData::held_by(EngineKind::Host, Part::Strips))));
  // an empty universe
  // (cleared on the session's side: the app asks the box again, as it does after an edit of its own)
  a.session.clear();
  a.session.settle();
  a.bbox = None;
  wait(&mut a, Duration::from_secs(10), |a, _| a.bbox.is_some_and(|(b, _)| b.is_none())).expect("an empty universe's box");
  let d = cells_data(&mut a);
  assert_eq!(d.why, Some(NoData::nothing_alive()));
}

/// spec: viseng.strips
#[test]
fn strips_keep_the_run_plain_cells_had_and_say_who_holds_the_state_since() {
  let mut a = common::vis::squares_on_cells(&[VisId::Strips]);
  common::hold(&mut a, ghl::EngineKind::Host);
  a.apply(Command::value("run.step-n", "8"));
  wait(&mut a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 2056).expect("on the recursion");
  let d = cells_data(&mut a);
  assert_eq!((d.tiles.len(), d.why), (0, Some(NoData::held_by(EngineKind::Host, Part::Tiles))));
  assert!(!a.visuals.run.plain().is_empty(), "guard: a run they had");
  let (mut h, _rs) = common::e2e::harness(a);
  h.run_steps(2);
  let d = h.state().app.visual_draws().into_iter().find(|d| d.id == VisId::Strips).expect("drawn");
  for step in [1, 2, ghl_ui::vis::DRAWN] {
    let d = ghl_ui::app::visuals::VisDraw { step, ..d.clone() };
    let words = common::vis::with_pen(&mut h, |pen| {
      pen.words = Some(Vec::new());
      ghl_ui::compose::vis::draw_body(pen, &d);
      // (a sentence goes on over its lines)
      pen.words.take().unwrap().into_iter().map(|w| w.0).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
    });
    assert!(words.contains("The recursion holds the state") && !words.contains("of 0"), "step {step}: {words}");
  }
  assert_eq!(faults::at_every_size(&mut h, VisId::Strips, "a run plain cells had"), Vec::<String>::new());
}

/// spec: viseng.strips
/// spec: viseng.work
/// spec: viseng.selection
/// spec: vis.rules
#[test]
fn a_rule_the_events_step_has_no_tiles_and_each_visual_of_them_says_so() {
  let mut a = app_with(golly("Turmites/Highway2074575.rle"));
  common::hold(&mut a, ghl::EngineKind::HostCells);
  for g in 1..=3 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |_, f| f.generation == g).expect("stepped");
  }
  for v in [VisId::Strips, VisId::Tiles, VisId::Selection] {
    open(&mut a, v);
  }
  a.cursor = Some((0, 0));
  wait(&mut a, Duration::from_secs(10), |a, _| a.visuals.got.get(&Fetch::Cells).and_then(|g| g.data.downcast_ref::<CellsData>()).is_some_and(|d| d.sel.is_some())).expect("the cursor's tile");
  let d = cells_data(&mut a);
  assert_eq!((d.holder, d.tiles.len(), d.by_events), (Some(ghl::EngineKind::HostCells), 0, true), "guard");
  let rule = a.doc.rule.clone();
  assert_eq!(d.why, Some(NoData::stepped_by_events(&rule, Part::Tiles)));
  for (v, part) in [(VisId::Strips, Part::Strips), (VisId::Tiles, Part::Tiles)] {
    assert_eq!(a.empty_of(v).map(|e| e.why), Some(NoData::stepped_by_events(&rule, part)), "{}", v.name());
  }
  let (mut h, _rs) = common::e2e::harness(a);
  h.run_steps(2);
  // (a sentence goes on over its lines)
  let mut words = |v: VisId| common::vis::written(&mut h, v, ghl_ui::compose::vis::draw_body).replace(" | ", " ");
  let w = words(VisId::Selection);
  assert!(w.to_lowercase().contains("no strips"), "{w}");
}

/// Selection's own data, as they came last.
fn sel_now(a: &App) -> Option<&CellsData> {
  a.visuals.got.get(&Fetch::Cells)?.data.downcast_ref::<CellsData>()
}

/// spec: vis.live
/// spec: viseng.selection
#[test]
fn in_a_slow_run_the_plain_cells_data_are_of_the_generation_shown() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  hold(&mut a, EngineKind::HostCells);
  a.cursor = Some((545, 300));
  open(&mut a, VisId::Selection);
  // from 64 generations a second, six rungs down: one
  (0..6).for_each(|_| ch(&mut a, '['));
  press(&mut a, ghl_ui::keys::Key::Space);
  // made beside the run, they come some milliseconds after their generation's frame, and not with the next one's, a second on
  let mut seen: Vec<u64> = Vec::new();
  let came = wait(&mut a, Duration::from_secs(30), |a, f| {
    if f.generation > 0 && seen.last() != Some(&f.generation) && sel_now(a).is_some_and(|d| d.generation == f.generation) {
      seen.push(f.generation);
    }
    seen.len() == 3
  });
  assert!(came.is_some(), "the data came with their own generation at {seen:?} alone");
}

/// spec: vis.live
/// spec: viseng.selection
#[test]
fn a_step_that_lasts_is_read_as_a_run_and_its_end_as_a_universe_that_stands() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  hold(&mut a, EngineKind::HostCells);
  a.cursor = Some((545, 300));
  open(&mut a, VisId::Selection);
  let as_a_run = |a: &App| a.visuals.params.lock().unwrap().running;
  // (some seconds of plain cells' work)
  a.apply(Command::value("run.step-n", "1000000"));
  assert!(!as_a_run(&a));
  wait(&mut a, Duration::from_secs(20), |a, _| as_a_run(a)).expect("its cuts are read as a run's");
  assert!(!a.session.status().running, "which it is not");
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(20), |a, _| a.long.is_none() && !as_a_run(a)).expect("stopped where it is");
  let g = a.session.status().generation;
  assert!((1..1_000_000).contains(&g), "guard: stopped on the way, at {g}");
  assert_eq!(cells_data(&mut a).generation, g);
}

/// Whoever asked for the step: a tick of many generations is one that lasts.
/// spec: run.tick
/// spec: vis.live
#[test]
fn a_tick_that_lasts_is_read_as_a_run() {
  let mut a = app_with(hutton32("misc/squares.rle"));
  hold(&mut a, EngineKind::HostCells);
  open(&mut a, VisId::Selection);
  a.doc.tick = Some(1_000_000);
  a.apply(Command::act("run.tick"));
  wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.params.lock().unwrap().running).expect("its cuts are read as a run's");
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(20), |a, _| !a.session.status().running && a.session.status().pending_steps == 0 || a.session.status().running).expect("on, or stopped");
}

/// A step that lasts while the view follows what it steps: what a visual reads of it comes all the while, though its place is another at
/// every frame.
/// spec: vis.live
/// spec: view.follow
#[test]
fn a_visual_keeps_up_with_a_step_that_lasts_while_the_view_follows() {
  let mut a = app_with(common::scratch("glider-stepped.rle", common::GLIDER.as_bytes()));
  hold(&mut a, EngineKind::HostCells);
  open(&mut a, VisId::Network);
  a.apply(Command::act("view.follow"));
  a.apply(Command::value("run.step-n", "100000000"));
  wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.params.lock().unwrap().running).expect("it lasts");
  let (mut last, mut seen) = (0, 0);
  let came = wait(&mut a, Duration::from_secs(20), |a, _| {
    let g = a.visuals.got.get(&Fetch::Word).map_or(0, |g| g.generation);
    seen += (g != last) as usize;
    last = g;
    seen >= 40
  });
  assert!(came.is_some(), "its data came {seen} times in twenty seconds");
  assert!(a.session.status().pending_steps > 0, "guard: the step goes on");
}

/// spec: viseng.selection
#[test]
fn where_the_selection_lies_is_read_only_at_a_size_that_draws_it() {
  let mut a = squares(egui::vec2(2560.0, 1440.0), 2);
  open(&mut a, VisId::Selection);
  // as the main window's drawing has it, its cells alone
  place(&mut a, VisId::Selection, 620.0, 120.0, egui::vec2(320.0, 260.0));
  let step = |a: &App| a.layout.panel(PanelId::Vis(VisId::Selection)).unwrap().vis_step();
  assert_eq!(step(&a), ghl_ui::vis::DRAWN, "guard");
  let until = |a: &mut App, what: &str, ok: fn(&CellsData) -> bool| {
    wait(a, Duration::from_secs(20), |a, _| sel_now(a).is_some_and(|d| d.sel.is_some() && ok(d))).unwrap_or_else(|| panic!("{what}"));
  };
  until(&mut a, "its cells, and no universe read about them", |d| d.for_selection && d.locator.is_none() && !d.locator_far);
  place(&mut a, VisId::Selection, 620.0, 120.0, VisId::Selection.info().steps[1]);
  assert_eq!(step(&a), 1, "guard");
  until(&mut a, "larger, it says where they lie", |d| d.locator.is_some());
  a.settings.vis.set(VisId::Selection, &ghl_ui::vis_set::SEL_WHERE, 0);
  until(&mut a, "and switched off, nothing is read for it", |d| d.locator.is_none());
}

/// spec: viseng.strips
/// spec: viseng.work
/// spec: vis.live
#[test]
fn a_pattern_that_has_left_the_box_the_app_last_read_has_its_tiles_still() {
  // a glider on plain cells, as fast as they go: the box is of up to a quarter of a second ago
  let mut a = app_with(common::scratch("glider-at-speed.rle", common::GLIDER.as_bytes()));
  common::hold(&mut a, ghl::EngineKind::HostCells);
  open(&mut a, VisId::Strips);
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  let (mut last, mut seen, mut left) = (0, 0, 0);
  wait(&mut a, Duration::from_secs(60), |a, _| {
    let Some(g) = a.visuals.got.get(&Fetch::Cells).filter(|g| g.generation != last) else { return false };
    last = g.generation;
    let d = g.data.downcast_ref::<CellsData>().unwrap();
    assert!(d.why.is_none(), "at generation {last}: {:?}", d.why);
    assert_eq!(d.tiles.iter().map(|t| t.live).sum::<u32>(), 5, "its five cells, at generation {last}: {:?}", d.tiles);
    // (none of its tiles is about the box the app has)
    let b = a.bbox.and_then(|b| b.0).expect("a box");
    let about = Rect::new(b.x - 64, b.y - 64, b.w + 128, b.h + 128);
    left += d.tiles.iter().filter(|t| t.live > 0).all(|t| about.intersect(&Rect::new(t.x, t.y, 64, 64)).is_empty()) as usize;
    seen += 1;
    seen >= 60 && left >= 5
  })
  .unwrap_or_else(|| panic!("{seen} seen, {left} of them out of the box"));
}

/// The visual at each of its steps at the scene of its drawing, and as the board ships it.
fn steps_as_drawn(v: VisId, name: &str) {
  steps_as_drawn_when(v, name, |a| drop(cells_data(a)));
}

/// [`steps_as_drawn`], its data waited for by `ready`; with `first`, the visual opened before the
/// run's last generations.
fn steps_as_drawn_when(v: VisId, name: &str, ready: fn(&mut App)) {
  steps_as_drawn_from(v, name, ready, false, |_| {});
}

/// [`steps_as_drawn_when`]; with `first`, the visual opened (after `prep`) before the run's last
/// generations.
fn steps_as_drawn_from(v: VisId, name: &str, ready: fn(&mut App), first: bool, prep: fn(&mut App)) {
  use common::e2e::*;
  for n in 0..4 {
    let size = egui::vec2(2560.0, 1440.0);
    let mut a = squares_with(size, 300, apart(size), first.then_some(v), prep);
    open(&mut a, v);
    if n < 3 {
      place(&mut a, v, 620.0, 120.0, v.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
    let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step).unwrap();
    assert_eq!(step, n, "the panel at the step its size fits");
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    ready(&mut a);
    pin(&mut a);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_{name}_step{}", n + 1));
  }
}

#[test]
fn strips_at_their_steps_as_their_drawing_has_them() {
  steps_as_drawn(VisId::Strips, "strips");
}

/// spec: vis.detail
#[test]
fn the_board_ships_strips_as_the_main_windows_drawing_has_it() {
  use common::e2e::*;
  let size = egui::vec2(2560.0, 1440.0);
  let mut s = settings();
  s.board = ghl_ui::board::Board::shipped_in(size);
  let mut a = squares_on(size, 300, s);
  // shipped open, at its place in the drawing: drawn as the drawing draws it
  let p = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(VisId::Strips)).expect("Strips shipped");
  assert!(matches!(p.shown, Shown::Open));
  assert_eq!(p.rect, egui::Rect::from_min_size(egui::pos2(2208.0, 1128.0), egui::vec2(352.0, 300.0)));
  assert_eq!(ghl_ui::vis::shown_step(VisId::Strips, p.step, p.rect.size()), ghl_ui::vis::DRAWN);
  cells_data(&mut a);
  pin(&mut a);
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "vis_strips_drawn");
}

/// Each visual maximized, at the two displays every visual is drawn for: its panel inside the
/// window, each part's marks inside its part, and its middle in the middle of its room.
fn fits_maximized(v: VisId, data: fn(&mut App)) {
  use common::e2e::*;
  use ghl_ui::compose::vis::{Light, Part, Pen};
  for size in [egui::vec2(1920.0, 1080.0), egui::vec2(2560.0, 1440.0)] {
    // (the events keep a list of a rule without a network alone)
    let mut a = if v == VisId::Events { turmite(size, 256, 0) } else { squares(size, 64) };
    open(&mut a, v);
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    data(&mut a);
    let (mut h, _rs) = harness(a);
    for _ in 0..3000 {
      if h.state().app.library_ready() {
        break;
      }
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(10));
    }
    h.run_steps(2);
    let pics = h.state_mut().app.vis_pics();
    let w = h.state();
    let at = format!("{v:?} at {} × {}", size.x, size.y);
    let d = w.app.visual_draws().into_iter().find(|d| d.id == v).expect("drawn");
    assert_eq!(d.step, 3, "{at}: maximized");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    assert!(window.contains_rect(d.rect), "{at}: the panel {:?} inside the window", d.rect);
    let palette = w.app.settings.palettes.of(&w.app.doc.rule);
    let ppp = w.app.scale;
    let mut pen = Pen::new(&w.faces, ppp, [1024.0, 1024.0], pics.as_deref(), Light { lit: 1.0, peak: 1.0, fall: 0.1 }, 0.0, &palette);
    ghl_ui::compose::vis::draw(&mut pen, &d);
    let wide = pen.wide.unwrap_or_else(|| panic!("{at}: drawn in its three parts"));
    let rect_of = |q: &ghl_ui::compose::vis::VQuad| egui::Rect::from_min_size(egui::pos2(q.rect[0], q.rect[1]) / ppp, egui::vec2(q.rect[2], q.rect[3]) / ppp);
    let inside = |r: egui::Rect, room: egui::Rect| room.expand(1.0).contains_rect(r);
    for q in pen.quads().iter().chain(pen.under()) {
      assert!(inside(rect_of(q), d.rect), "{at}: a mark at {:?} inside the panel {:?}", rect_of(q), d.rect);
    }
    let mut mid = egui::Rect::NOTHING;
    // (the marks under the vector marks are the middle's charts' grids)
    for q in pen.under() {
      let r = rect_of(q);
      assert!(inside(r, wide.mid), "{at}: a grid's mark {r:?} inside the middle {:?}", wide.mid);
      mid = mid.union(r);
    }
    for (k, &(part, from)) in pen.parts.iter().enumerate() {
      let to = pen.parts.get(k + 1).map_or(pen.quads().len(), |p| p.1);
      let room = match part {
        Part::Left => wide.left,
        Part::Middle => wide.mid,
        Part::Right => wide.right,
        Part::Panel => d.rect,
      };
      for q in &pen.quads()[from..to] {
        let r = rect_of(q);
        assert!(inside(r, room), "{at}: a mark of the {part:?} at {r:?} inside it, {room:?}");
        if part == Part::Middle {
          mid = mid.union(r);
        }
      }
    }
    if let Some(nr) = pen.net() {
      for s in &nr.extra {
        let r = s.visual_bounding_rect();
        assert!(inside(r, wide.mid), "{at}: a curve {r:?} inside the middle {:?}", wide.mid);
        mid = mid.union(r);
      }
    }
    let (l, r) = (mid.min.x - wide.mid.min.x, wide.mid.max.x - mid.max.x);
    assert!((l - r).abs() <= 24.0, "{at}: the middle {mid:?} centred in {:?} ({l:.0} | {r:.0})", wide.mid);
  }
}

/// spec: vis.detail
#[test]
fn maximized_strips_fit_their_middle_between_their_sides() {
  fits_maximized(VisId::Strips, |a| drop(cells_data(a)));
}

/// spec: viseng.work
#[test]
fn every_tile_is_a_point_by_its_live_cells_and_its_strips_and_the_cursors_tile_is_ringed() {
  let mut a = squares(egui::vec2(2560.0, 1440.0), 4);
  open(&mut a, VisId::Tiles);
  // the ring: the tile under the cursor, once the app has the cell under it
  wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some()).expect("the cell under the cursor");
  let d = loop {
    let d = cells_data(&mut a);
    if d.ring.is_some() {
      break d;
    }
    a.tick(a.now + 0.05);
  };
  assert_eq!(d.ring, Some((512, 256)), "the cursor's cell (545, 300) lies on tile 8, 4");
  // every tile held is counted (the squares hold fewer tiles than a frame counts), and each is
  // stepped or asleep as the engine says: its strips stepped are its own bits
  assert!(d.live.iter().all(|l| l.is_some()), "every tile counted");
  let bbox = a.session.with(|u| u.bounding_box()).expect("the squares live");
  let around = Rect::new(bbox.x - 64, bbox.y - 64, bbox.w + 128, bbox.h + 128);
  let tiles = a.session.with(move |u| u.cell_tiles(around));
  let stepped = tiles.iter().filter(|t| t.stepped.is_some()).count();
  assert!(stepped > 0 && stepped < tiles.len(), "some tiles stepped, some asleep: {stepped} of {}", tiles.len());
  assert_eq!(d.tiles, tiles);
  // each tile's live cells, as it reports them, are its cells' own in this generation
  assert_eq!(d.generation, generation(&mut a));
  for (t, l) in d.tiles.iter().zip(&d.live) {
    let n = cells_of(&a, Rect::new(t.x, t.y, 64, 64)).iter().filter(|&&c| c != 0).count() as u32;
    assert_eq!(*l, Some(n), "tile {}, {}: its live cells", t.x, t.y);
  }
  // without a cursor, the ring is on the tile Selection follows, where Selection is open
  a.cursor = None;
  a.under_cursor = None;
  open(&mut a, VisId::Selection);
  a.tick(a.now + 0.05);
  let d = loop {
    let d = cells_data(&mut a);
    if d.sel.is_some() {
      break d;
    }
    a.tick(a.now + 0.05);
  };
  let s = d.sel.expect("the tile followed");
  assert!(s.tile && s.rect.w == 64 && s.rect.h == 64, "a tile: {:?}", s.rect);
  assert_eq!(d.ring, Some((s.rect.x, s.rect.y)), "the ring on the tile followed");
}

#[test]
fn tiles_at_their_steps_as_their_drawing_has_them() {
  steps_as_drawn(VisId::Tiles, "tiles");
}

/// spec: vis.detail
#[test]
fn the_board_ships_tiles_as_the_main_windows_drawing_has_it() {
  use common::e2e::*;
  let size = egui::vec2(2560.0, 1440.0);
  let mut s = settings();
  s.board = ghl_ui::board::Board::shipped_in(size);
  let mut a = squares_on(size, 64, s);
  let p = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(VisId::Tiles)).expect("Tiles shipped");
  assert!(matches!(p.shown, Shown::Open));
  assert_eq!(p.rect, egui::Rect::from_min_size(egui::pos2(0.0, 844.0), egui::vec2(288.0, 334.0)));
  assert_eq!(ghl_ui::vis::shown_step(VisId::Tiles, p.step, p.rect.size()), ghl_ui::vis::DRAWN);
  wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some()).expect("the cell under the cursor");
  loop {
    if cells_data(&mut a).ring.is_some() {
      break;
    }
    a.tick(a.now + 0.05);
  }
  pin(&mut a);
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "vis_tiles_drawn");
}

/// spec: vis.detail
#[test]
fn maximized_tiles_fit_their_middle_between_their_sides() {
  fits_maximized(VisId::Tiles, |a| drop(cells_data(a)));
}

/// Whether Selection has a size that draws where its rectangle lies, and its locator is read.
fn maps(a: &App) -> bool {
  a.layout.panel(PanelId::Vis(VisId::Selection)).is_some_and(|p| p.vis_step() != ghl_ui::vis::DRAWN)
}

/// Selection at its second step, which draws that, out of the way of the cells the tests point at.
fn with_its_map(a: &mut App) {
  place(a, VisId::Selection, 1900.0, 900.0, VisId::Selection.info().steps[1]);
  assert!(maps(a), "guard");
}

/// Plain cells' data once Selection shows the tile under the cursor, its locator read where it has one.
fn sel_data(a: &mut App) -> CellsData {
  wait(a, Duration::from_secs(10), |a, _| a.under_cursor.is_some()).expect("the cell under the cursor");
  let t = a.cursor.map(|(x, y)| (x.div_euclid(64) * 64, y.div_euclid(64) * 64)).expect("a cursor");
  for _ in 0..400 {
    let d = cells_data(a);
    if d.sel.as_ref().is_some_and(|s| (s.rect.x, s.rect.y) == t) && (d.locator.is_some() || !maps(a)) {
      return d;
    }
    a.tick(a.now + 0.05);
    std::thread::sleep(Duration::from_millis(5));
  }
  panic!("Selection on the cursor's tile");
}

/// The cells of `r` as the engine holds them now.
fn cells_of(a: &App, r: Rect) -> Vec<u8> {
  a.session.with(move |u| {
    let mut out = vec![0u8; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  })
}

/// spec: viseng.selection
#[test]
fn selection_shows_the_cursors_tile_its_strips_and_its_next_generation_as_the_engine_has_them() {
  use ghl_ui::app::vis_eng::{pool, sel_stats};
  let mut a = squares(egui::vec2(2560.0, 1440.0), 8);
  open(&mut a, VisId::Selection);
  with_its_map(&mut a);
  let d = sel_data(&mut a);
  assert_eq!(d.generation, 20480);
  let s = d.sel.clone().expect("the cursor's tile");
  // the tile under the cursor (545, 300), whole: its cells as the engine holds them
  assert_eq!(s.rect, Rect::new(512, 256, 64, 64));
  assert!(s.tile && s.k == 1);
  assert_eq!(s.cells, cells_of(&a, s.rect), "its cells");
  assert_eq!(d.word, Some((544, 300)), "the cursor's word: the 32 cells of its row the engines hold as one");
  // its strips: the tile's own bits, as plain cells report them
  let st = sel_stats(&d);
  let tile = a.session.with(|u| u.cell_tiles(Rect::new(512, 256, 64, 64))).into_iter().find(|t| (t.x, t.y) == (512, 256)).expect("the tile held");
  let (need, chg) = tile.stepped.map_or((0, 0), |(n, c)| ((n & 0xFFFF).count_ones() as u64, c.count_ones() as u64));
  assert_eq!((st.tiles.len(), st.held, st.strips), (1, 1, 16), "one tile, held, its sixteen strips");
  assert_eq!((st.stepped, st.changed), (need, chg), "the strips stepped and changed are the tile's");
  assert_eq!(st.live, s.cells.iter().filter(|&&c| c != 0).count() as u64);
  assert_eq!(st.by.iter().sum::<u64>(), 4096);
  // the universe it lies in, read as the engine holds it: the box of the live cells and the tile,
  // a tile further on every side
  let l = d.locator.clone().expect("the locator");
  assert!(l.frame.contains(512, 256) && l.frame.contains(575, 319), "{:?}", l.frame);
  assert_eq!(l.cells, pool(&cells_of(&a, l.frame), l.frame.w as usize, l.frame.h as usize, l.k as usize));
  // one generation on: the rule's network on the cells read is what the engine steps to
  let next = s.next.clone();
  assert_eq!(next.len(), 4096);
  a.apply(Command::act("run.step"));
  wait(&mut a, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 20481).expect("a generation on");
  assert_eq!(next, cells_of(&a, s.rect), "the next generation as the network has it is the engine's");
  let changes = s.cells.iter().zip(&next).filter(|(a, b)| a != b).count() as u64;
  assert_eq!(st.next, changes);
  // and along the run, a generation an entry, each its counts then
  let d2 = sel_data(&mut a);
  let st2 = sel_stats(&d2);
  let h = a.visuals.sel_hist.clone();
  let last: Vec<_> = h.rows.iter().rev().take(2).collect();
  assert_eq!(last[0].0, 20481);
  assert_eq!(last[0].1, [st2.live, st2.next, st2.stepped, st2.changed]);
  assert_eq!(last[1].0, 20480);
  assert_eq!(last[1].1, [st.live, st.next, st.stepped, st.changed]);
}

/// spec: viseng.selection
#[test]
fn selection_follows_the_busiest_tile_without_a_cursor_and_says_why_where_it_shows_nothing() {
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = squares(size, 4);
  a.cursor = None;
  a.under_cursor = None;
  open(&mut a, VisId::Selection);
  // no cursor: the tile it follows, one plain cells hold that changed
  let d = loop {
    let d = cells_data(&mut a);
    if d.sel.is_some() {
      break d;
    }
    a.tick(a.now + 0.05);
  };
  let s = d.sel.clone().unwrap();
  let t = d.tiles.iter().find(|t| (t.x, t.y) == (s.rect.x, s.rect.y)).expect("a tile plain cells hold");
  assert!(t.stepped.is_some_and(|(_, c)| c != 0), "it changed in the last generation");
  // the recursion alone holds the state: the cursor's tile, its cells, no strips
  let mut a = App::new(AppConfig {
    open: Some(hutton32("misc/squares.rle")),
    size,
    engines: ghl::Config { regime: Some(ghl::Regime::HostRecursion), ..ghl::Config::cpu() },
    settings: apart(size),
    ..Default::default()
  });
  a.apply(Command::value("run.step-n", "1024"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 1024).expect("a run of the recursion");
  open(&mut a, VisId::Selection);
  a.cursor = None;
  a.under_cursor = None;
  let d = cells_data(&mut a);
  assert!(d.sel.is_none(), "nothing to follow where plain cells hold no tile");
  // the pointer over live cells: their tile, whatever engine holds it, and still once it is gone
  let point = |a: &mut App, c: Option<(i64, i64)>| {
    let at = c.map(|c| common::vis::at_cell(a, c));
    a.apply(Command::Pointer(PointerCmd::Move(at, at.is_some())));
  };
  let on = |a: &App, r: Rect| a.visuals.got.get(&Fetch::Cells).and_then(|g| g.data.downcast_ref::<CellsData>()).and_then(|d| d.sel.as_ref()).is_some_and(|s| s.tile && s.rect == r);
  let tile = Rect::new(512, 256, 64, 64);
  assert!(cells_of(&a, tile).iter().any(|&c| c != 0), "guard: something lives in the tile");
  point(&mut a, Some((545, 300)));
  wait(&mut a, Duration::from_secs(10), |a, _| on(a, tile)).expect("the tile under the pointer");
  let d = cells_data(&mut a);
  assert!(d.sel.unwrap().cells == cells_of(&a, tile), "its cells, as the recursion holds them");
  assert_eq!((d.ring, d.ring_under), (Some((512, 256)), false), "ringed as the one shown: plain cells hold none under the pointer");
  point(&mut a, None);
  wait(&mut a, Duration::from_millis(500), |_, _| false);
  assert!(on(&a, tile), "the pointer gone, the same");
  a.cursor = Some((545, 300));
  let d = sel_data(&mut a);
  let s = d.sel.clone().unwrap();
  assert_eq!(s.cells, cells_of(&a, s.rect), "its cells, as the recursion holds them");
  assert!(d.tiles.is_empty());
  let st = ghl_ui::app::vis_eng::sel_stats(&d);
  assert_eq!((st.held, st.strips, st.stepped), (0, 0, 0), "no strips where plain cells hold none");
  // an empty universe: the cursor's tile, empty, in a locator about it
  with_its_map(&mut a);
  a.session.clear();
  a.session.settle();
  a.bbox = None;
  wait(&mut a, Duration::from_secs(10), |a, _| a.bbox.is_some_and(|(b, _)| b.is_none())).expect("an empty universe's box");
  let d = sel_data(&mut a);
  let s = d.sel.clone().unwrap();
  assert!(s.cells.iter().all(|&c| c == 0), "an empty tile");
  assert_eq!(d.why, Some(NoData::nothing_alive()));
  assert!(d.locator.as_ref().is_some_and(|l| l.frame.contains(s.rect.x, s.rect.y)), "the locator about the tile alone");
}

#[test]
fn selection_at_its_steps_as_its_drawing_has_them() {
  steps_as_drawn_from(VisId::Selection, "selection", |a| drop(sel_data(a)), true, |_| {});
}

/// The drawings' rectangle: 144 × 88 cells from 486, 243, on no grid of the engine's.
const DRAWN_RECT: Rect = Rect { x: 486, y: 243, w: 144, h: 88 };

/// Plain cells' data once Selection shows the rectangle selected.
fn selected_data(a: &mut App) -> CellsData {
  let r = a.selected.expect("a rectangle selected");
  for _ in 0..400 {
    let d = cells_data(a);
    if d.sel.as_ref().is_some_and(|s| s.rect == r) && (d.locator.is_some() || d.locator_far || !maps(a)) {
      return d;
    }
    a.tick(a.now + 0.05);
    std::thread::sleep(Duration::from_millis(5));
  }
  panic!("Selection on the rectangle selected");
}

/// spec: viseng.selection
#[test]
fn a_rectangle_selected_is_drawn_whole_with_the_tiles_it_lies_on_and_their_strips_in_it() {
  use ghl_ui::app::vis_eng::{pool, sel_stats};
  let mut a = squares(egui::vec2(2560.0, 1440.0), 4);
  open(&mut a, VisId::Selection);
  with_its_map(&mut a);
  a.selected = Some(DRAWN_RECT);
  let d = selected_data(&mut a);
  let s = d.sel.clone().unwrap();
  assert!(!s.tile && s.k == 1, "every cell of it");
  assert_eq!(s.cells, cells_of(&a, DRAWN_RECT), "its cells");
  // the nine tiles it lies on (x 448 to 639, y 192 to 383), each cut by its sides, with its strips
  // that reach into it: stepped and changed as the tile reports them
  let st = sel_stats(&d);
  assert_eq!(st.tiles.len(), 9);
  let tiles = a.session.with(|u| u.cell_tiles(Rect::new(448, 192, 192, 192)));
  let (mut held, mut strips) = (0, 0);
  for t in &st.tiles {
    let (x0, x1) = (t.at.0.max(486), (t.at.0 + 64).min(630));
    let (y0, y1) = (t.at.1.max(243), (t.at.1 + 64).min(331));
    assert_eq!(t.cells, ((x1 - x0) * (y1 - y0)) as u64, "tile {:?}: its cells in it", t.at);
    assert_eq!((t.s0, t.s1), (((y0 - t.at.1) / 4) as u32, ((y1 - t.at.1 + 3) / 4) as u32), "tile {:?}: its strips that reach into it", t.at);
    let e = tiles.iter().find(|c| (c.x, c.y) == t.at);
    assert_eq!(t.held, e.is_some());
    let (need, chg) = e.and_then(|c| c.stepped).map_or((0u32, 0u32), |(n, c)| (n & 0xFFFF, c as u32));
    let mask = ((1u32 << t.s1) - 1) & !((1u32 << t.s0) - 1);
    assert_eq!((t.ns, t.nc), ((need & mask).count_ones(), (chg & mask).count_ones()), "tile {:?}", t.at);
    if t.held {
      held += 1;
      strips += (t.s1 - t.s0) as u64;
    }
  }
  assert_eq!((st.held, st.strips), (held, strips));
  // where it lies: the locator about it, its frame round the rectangle
  let l = d.locator.clone().expect("the locator");
  assert!(l.frame.contains(486, 243) && l.frame.contains(629, 330));
  // one generation on, as the engine steps it
  let next = s.next.clone();
  a.apply(Command::act("run.step"));
  wait(&mut a, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 20481).expect("a generation on");
  assert_eq!(next, cells_of(&a, DRAWN_RECT), "the next generation as the network has it is the engine's");
  // another rectangle: in the panel in the next frame
  let r2 = Rect::new(-40, 10, 100, 50);
  a.selected = Some(r2);
  let mut frames = 0;
  loop {
    a.tick(a.now + 1.0 / 60.0);
    frames += 1;
    let g = a.visuals.got.get(&Fetch::Cells).and_then(|g| g.data.downcast_ref::<CellsData>().cloned());
    if g.and_then(|d| d.sel).is_some_and(|s| s.rect == r2) {
      break;
    }
    assert!(frames < 120, "the new rectangle in the panel");
    // (frames as the window draws them, sixty a second)
    std::thread::sleep(Duration::from_micros(16_667));
  }
  // (the frame of the change asks for its cells; the next draws them)
  assert!(frames <= 2, "the new rectangle in the panel in the next frame, not {frames} frames on");
  // larger than it is drawn every cell: read at the smallest whole number of cells a pixel
  let big = Rect::new(-1024, -1024, 2048, 2048);
  a.selected = Some(big);
  let d = selected_data(&mut a);
  let s = d.sel.clone().unwrap();
  assert_eq!(s.k, 2, "two cells a pixel's side: a million pixels");
  let all = cells_of(&a, big);
  assert_eq!(s.cells, pool(&all, 2048, 2048, 2));
  assert!(s.next.is_empty(), "no next generation of a pooled rectangle");
  let st = sel_stats(&d);
  assert_eq!(st.live, all.iter().filter(|&&c| c != 0).count() as u64, "its live cells counted exactly, though it is drawn pooled");
  assert_eq!(st.by.iter().sum::<u64>(), 2048 * 2048);
}

#[test]
fn selection_of_the_drawings_rectangle_at_its_steps_as_its_drawing_has_them() {
  steps_as_drawn_from(VisId::Selection, "selection_rect", |a| drop(selected_data(a)), true, |a| a.selected = Some(DRAWN_RECT));
}

#[test]
fn a_rectangle_larger_than_its_panel_is_drawn_at_whole_cells_a_pixel() {
  use common::e2e::*;
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = squares(size, 4);
  open(&mut a, VisId::Selection);
  place(&mut a, VisId::Selection, 620.0, 120.0, VisId::Selection.info().steps[2]);
  a.selected = Some(Rect::new(-256, -256, 1536, 1024));
  a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
  a.send_view();
  selected_data(&mut a);
  pin(&mut a);
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "vis_selection_large");
}

/// spec: vis.detail
#[test]
fn the_board_ships_selection_as_the_main_windows_drawing_has_it() {
  use common::e2e::*;
  let size = egui::vec2(2560.0, 1440.0);
  let mut s = settings();
  s.board = ghl_ui::board::Board::shipped_in(size);
  let mut a = squares_on(size, 64, s);
  let p = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(VisId::Selection)).expect("Selection shipped");
  assert!(matches!(p.shown, Shown::Open));
  assert_eq!(p.rect, egui::Rect::from_min_size(egui::pos2(2272.0, 804.0), egui::vec2(288.0, 256.0)));
  assert_eq!(ghl_ui::vis::shown_step(VisId::Selection, p.step, p.rect.size()), ghl_ui::vis::DRAWN);
  assert_eq!(ghl_ui::vis::above(VisId::Selection, p.step, p.rect.size()), ghl_ui::vis::HEAD_ABOVE);
  sel_data(&mut a);
  // the miniature at the panel's right edge, four points a cell; the tile where the universe shows
  // it, joined to it
  let l = a.sel_lead().expect("drawn as the drawing draws it");
  assert_eq!(l.picture, egui::Rect::from_min_size(egui::pos2(2304.0, 804.0), egui::vec2(256.0, 256.0)));
  let on = l.on_screen.expect("the cursor's tile on the screen");
  assert!(on.max.x < l.picture.min.x && on.width() > 0.0, "{on:?}");
  pin(&mut a);
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "vis_selection_drawn");
}

/// spec: vis.detail
#[test]
fn maximized_selection_fits_its_middle_between_its_sides() {
  fits_maximized(VisId::Selection, |a| drop(sel_data(a)));
}

// ---- Events --------------------------------------------------------------------------------------

/// The frame of Events' drawing: the turmite's box at generation 60,000, eight cells about it.
const TURMITE_FRAME: Rect = Rect { x: -19, y: -15, w: 139, h: 131 };

/// The turmite of Events' drawing (`Highway2074575.rle`, Golly's), held on plain cells (its
/// events), at generation `g`: the first `singles` generations a frame each, then by powers of two,
/// with Events open beside it. The run as the app keeps it holds a point at each of those
/// generations and no other (the frames a long run publishes on the way come as the machine
/// times its strides: a picture of them would not be the same twice).
fn turmite(size: egui::Vec2, g: u64, singles: u64) -> App {
  let mut a = App::new(AppConfig { open: Some(golly("Turmites/Highway2074575.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.session.hold(Some(EngineKind::HostCells));
  open(&mut a, VisId::Events);
  // (the run's first point, at the start)
  wait(&mut a, Duration::from_secs(30), |a, f| f.generation == 0 && a.visuals.run.points.first().is_some_and(|p| p.generation == 0)).expect("the run's first point");
  let to = |a: &mut App, at: u64, next: u64| {
    a.apply(Command::value("run.step-n", &(next - at).to_string()));
    wait(a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == next).expect("the generation asked for");
    next
  };
  let mut at = 0;
  let mut asked = vec![0];
  for k in 1..=singles.min(g) {
    at = to(&mut a, at, k);
    asked.push(at);
  }
  let mut next = (at.max(1) * 2).next_power_of_two();
  while next < g {
    at = to(&mut a, at, next);
    asked.push(at);
    next *= 2;
  }
  if at < g {
    to(&mut a, at, g);
    asked.push(g);
  }
  a.visuals.run.points.retain(|p| asked.contains(&p.generation));
  a.visuals.run_shared = None;
  a
}

/// The cells the visuals read held on `r`, the view where it is: the session asked for a frame
/// with them (a universe that stands publishes none by itself).
fn hold_area(a: &mut App, r: Rect) {
  a.visuals.params.lock().unwrap().area = Some(r);
  a.overlays_changed();
}

/// Events' data of the generation shown, of the cells held in view where a test holds them, its
/// picture read where it draws one; with the run as the app keeps it now.
fn events_data(a: &mut App) -> EventsData {
  a.send_view();
  a.session.settle();
  let g = a.session.status().generation;
  let (room, area) = {
    let p = a.visuals.params.lock().unwrap();
    (p.events_room, p.area)
  };
  wait(a, Duration::from_secs(10), move |a, _| {
    let room = a.visuals.params.lock().unwrap().events_room.max(room);
    a.visuals.got.get(&Fetch::Events).and_then(|got| got.data.downcast_ref::<EventsData>()).is_some_and(|d| {
      d.generation == g && area.is_none_or(|r| d.area == r) && (room.0 == 0 || d.view.as_ref().is_some_and(|v| v.w <= room.0 && v.h <= room.1 && (v.w * 2 > room.0 || v.h * 2 > room.1 || v.level == 0)) || d.why.is_some())
    })
  })
  .unwrap_or_else(|| {
    let d = a.visuals.got.get(&Fetch::Events).and_then(|got| got.data.downcast_ref::<EventsData>());
    panic!("the events' data of generation {g} in {area:?} with room {room:?}: got {:?}", d.map(|d| (d.generation, d.area, d.view.as_ref().map(|v| (v.level, v.w, v.h)), &d.why)))
  });
  let run = std::sync::Arc::new(a.visuals.run.clone());
  if let Some(got) = a.visuals.got.get_mut(&Fetch::Events) {
    got.derived = Some(run);
  }
  a.visuals.got[&Fetch::Events].data.downcast_ref::<EventsData>().cloned().expect("the events' data")
}

/// The cells evaluated by a universe of its own, generation by generation from the start: what the
/// engine counts in making each generation, the list it had before it where it had one.
fn evaluated_from_start(gens: u64) -> Vec<u64> {
  let loaded = ghl::Pattern::load(golly("Turmites/Highway2074575.rle")).expect("the turmite");
  let rule = ghl::Rule::load(ghl_ui::files::repo().join("research/golly/Rules").join(format!("{}.rule", loaded.rule))).expect("its rule");
  let mut u = ghl::Universe::new(rule, ghl::Config::cpu()).expect("a universe");
  u.load(&loaded.pattern, (0, 0)).expect("loaded");
  u.hold(Some(EngineKind::HostCells)).expect("held on its plain cells");
  let mut out = Vec::new();
  for g in 0..gens {
    let (before, list) = (u.work().events, u.events_grid().map(|g| u.events(g).len() as u64));
    u.step(1);
    let n = u.work().events - before;
    if g > 0 {
      assert_eq!(list, Some(n), "the list before generation {} is what the engine evaluated", g + 1);
    }
    out.push(n);
  }
  out
}

/// spec: viseng.events
#[test]
fn events_are_the_engines_list_and_grid_and_the_run_is_its_own_count() {
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = turmite(size, 4096, 64);
  place(&mut a, VisId::Events, 620.0, 120.0, VisId::Events.info().steps[2]);
  hold_area(&mut a, TURMITE_FRAME);
  let d = events_data(&mut a);
  assert_eq!(d.generation, 4096);
  assert_eq!(d.holder, Some(EngineKind::HostCells), "held on plain cells");
  assert!(d.why.is_none() && !d.network, "{:?}", d.why);
  assert_eq!(d.name, "Highway2074575.rle");
  // every cell the next generation evaluates, and the grid: the engine's own
  let (grid, all, inside, pop) = a.session.with(|u| {
    let g = u.events_grid().expect("a grid");
    let all = u.events(g);
    (g, all, u.events(TURMITE_FRAME), u.population())
  });
  assert_eq!(d.grid, Some(grid));
  assert_eq!(d.n, Some(all.len() as u64));
  assert!(!all.is_empty(), "a turmite moves on: cells are evaluated");
  assert_eq!(d.events, inside, "those in view, in the engine's order");
  assert_eq!(d.population, Some(pop));
  assert!(d.took > 0.0);
  // the list's first cells with their states
  assert_eq!(d.listed.len(), all.len().min(ghl_ui::app::vis_eng::EVENTS_LISTED));
  for &(x, y, s) in &d.listed {
    let c = a.session.with(move |u| {
      let mut c = [0u8];
      u.read_region(Rect::new(x, y, 1, 1), &mut c);
      c[0]
    });
    assert_eq!(s, c, "the state of ({x}, {y})");
  }
  assert_eq!(d.listed.iter().map(|&(x, y, _)| (x, y)).collect::<Vec<_>>(), all.iter().take(d.listed.len()).copied().collect::<Vec<_>>());
  // the picture: the cells in view fitted into the step's room, each block its live cells and the
  // mean of their colours, as the universe gives them
  let room = ghl_ui::app::vis_eng::EVENTS_ROOM[2];
  let palette = a.linear_palette();
  let want = a.session.with(move |u| ghl_ui::app::vis_film::raster_in(u, TURMITE_FRAME, room, &palette));
  let v = d.view.as_ref().expect("the cells in view read");
  assert_eq!(v, &want);
  assert_eq!((v.level, v.w, v.h), (0, 139, 131), "every cell a pixel: the room holds them");
  // the run so far: a span a generation for the first 64, each the cells the engine evaluated in
  // making it, as a universe of its own counts them generation by generation
  let truth = evaluated_from_start(64);
  let log: RunLog = a.visuals.run.clone();
  let spans: Vec<_> = log.plain().into_iter().filter(|s| s.generation <= 64).collect();
  assert_eq!(spans.len(), 64, "a span a generation: {spans:?}");
  for s in &spans {
    assert_eq!(s.ran, 1);
    assert_eq!(s.events, truth[s.from as usize] as f64, "the cells evaluated in making generation {}", s.generation);
  }
  // and the grid at each point, the engine's
  assert_eq!(log.points.last().and_then(|p| p.grid), Some(grid.w * grid.h));
}

/// spec: viseng.events
#[test]
fn events_say_why_where_they_keep_no_list() {
  // the counter's rule has a gate network: the events step no such rule
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = squares(size, 2);
  open(&mut a, VisId::Events);
  place(&mut a, VisId::Events, 620.0, 120.0, VisId::Events.info().steps[1]);
  let d = events_data(&mut a);
  assert!(d.network);
  assert_eq!(d.why, Some(NoData::stepped_in_strips(&a.doc.rule)));
  assert_eq!((d.n, d.grid, d.events.len()), (None, None, 0));
  assert!(d.view.is_some(), "the cells in view drawn all the same");
  // the turmite on the recursion: its events keep no list while it holds the state
  let mut a = turmite(size, 512, 0);
  a.session.hold(Some(EngineKind::Host));
  a.apply(Command::value("run.step-n", "512"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 1024).expect("a run of the recursion");
  let d = events_data(&mut a);
  assert_eq!(d.holder, Some(EngineKind::Host));
  assert_eq!(d.why, Some(NoData::held_by(EngineKind::Host, Part::Events)));
  assert_eq!(d.n, None);
}

/// spec: viseng.events
#[test]
fn a_view_without_the_events_and_a_universe_died_out_are_drawn_as_they_are() {
  use common::e2e::*;
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = turmite(size, 256, 0);
  place(&mut a, VisId::Events, 620.0, 120.0, VisId::Events.info().steps[1]);
  // the view far from the turmite: nothing in it, the list counted all the same
  let far = Rect::new(1 << 40, 1 << 40, 300, 200);
  hold_area(&mut a, far);
  let d = events_data(&mut a);
  assert!(d.n.is_some_and(|n| n > 0) && d.events.is_empty(), "{:?} {:?}", d.n, d.events);
  let v = d.view.as_ref().expect("read");
  assert!(v.live.iter().all(|&n| n == 0), "nothing lives in view");
  // a universe gone: set whole, the recursion holds it (an empty universe stays with it, the hold
  // notwithstanding); nothing is evaluated, and the events' grid is not of it
  a.session.clear();
  a.session.settle();
  hold_area(&mut a, TURMITE_FRAME);
  let d = events_data(&mut a);
  assert_eq!((d.holder, d.n, d.grid, d.population), (Some(EngineKind::Host), Some(0), None, Some(0)), "{:?}", d.why);
  assert!(d.why.is_none());
  assert!(d.events.is_empty() && d.listed.is_empty());
  pin(&mut a);
  let (mut h, rs) = harness(a);
  for n in 0..4 {
    let v = VisId::Events;
    if n < 3 {
      let app = &mut h.state_mut().app;
      place(app, v, 620.0, 120.0, v.info().steps[n]);
    } else {
      h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
    h.run_steps(4);
    prepare(&mut h, &rs);
    let _ = h.render().expect("drawn");
  }
  snapshot(&mut h, &rs, "vis_events_empty_step4");
}

/// Events at its steps at the scene of its drawing: the turmite at generation 60,000, the cells of
/// the drawing's frame in view.
#[test]
fn events_at_its_steps_as_its_drawing_has_them() {
  use common::e2e::*;
  for n in 0..4 {
    let size = egui::vec2(2560.0, 1440.0);
    let mut a = turmite(size, 60_000, 64);
    if n < 3 {
      place(&mut a, VisId::Events, 620.0, 120.0, VisId::Events.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Events), "max")));
    }
    hold_area(&mut a, TURMITE_FRAME);
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    let d = events_data(&mut a);
    eprintln!("step {n}: {:?} evaluated of a grid of {:?}", d.n, d.grid_cells());
    pin(&mut a);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_events_step{}", n + 1));
  }
}

/// spec: vis.detail
#[test]
fn maximized_events_fit_their_middle_between_their_sides() {
  fits_maximized(VisId::Events, |a| drop(events_data(a)));
}

/// spec: viseng.events
#[test]
fn a_universe_the_gpu_holds_is_not_brought_to_the_host_for_the_picture() {
  let rule = ghl::Rule::named("B3/S23").expect("Life");
  let Ok(mut u) = ghl::Universe::new(rule, ghl::Config { engines: ghl::Engines::Gpu, ..ghl::Config::cpu() }) else {
    eprintln!("no GPU here: nothing to hold");
    return;
  };
  let p = ghl::Pattern::load(scratch("events-gpu-glider.rle", GLIDER.as_bytes())).expect("a glider");
  u.load(&p.pattern, (0, 0)).expect("loaded");
  u.hold(Some(EngineKind::GpuSharedTile)).expect("held on the GPU");
  u.step(64);
  assert!(u.holder().on_gpu(), "{:?}", u.holder());
  let d = ghl_ui::app::vis_eng::events_read(&mut u, "glider", Rect::new(-16, -16, 64, 64), (278, 262), &[[0.0; 3], [1.0; 3]]);
  assert_eq!(d.why, Some(NoData::stepped_in_strips(&u.rule())));
  assert!(d.view.is_none() && d.population.is_none());
  assert!(u.holder().on_gpu(), "still the GPU's: nothing was brought to the host");
}

/// spec: viseng.selection
#[test]
fn a_map_on_the_graphics_cards_queue_is_in_before_it_is_handed_on() {
  use ghl_ui::app::{vis_eng::{CellsRead, Locate}, visuals::Params};
  let Ok(mut u) = ghl::Universe::new(ghl::Rule::named("B3/S23").expect("Life"), ghl::Config { engines: ghl::Engines::Gpu, ..ghl::Config::cpu() }) else {
    eprintln!("no GPU here: nothing on its queue");
    return;
  };
  u.load(&ghl::Pattern::Cells(ghl_ui::results::harness_soup(1024, 1)), (0, 0)).expect("loaded");
  u.hold(Some(EngineKind::GpuSharedTile)).expect("held on the GPU");
  u.step(256);
  // with no tile to show, the map is all there is to wait for: whoever takes it for there waits on the card's whole queue, and
  // holds up the frames meanwhile
  let p = Params { bbox: Some(Rect::new(0, 0, 1024, 1024)), running: true, sel_open: true, sel_map: true, ..Default::default() };
  let waited = (0..20).any(|_| {
    u.step(256);
    let r = CellsRead::ask(&u, &p, &mut Default::default(), Some((None, Locate::Now)), Rect::new(0, 0, 1024, 1024));
    let there = r.ready();
    assert!(r.finish().locator.is_some());
    !there
  });
  assert!(waited, "a map asked for just now was taken for there each time");
}

// ---- Lanes ---------------------------------------------------------------------------------

/// `path` with the GPU's tiles holding the state (the active-tile kernel), at generation `g`, the
/// engines on the device the window draws with; the cursor on `cursor`. None where the machine
/// has no GPU's engines.
fn on_gpu_tiles(path: std::path::PathBuf, size: egui::Vec2, g: u64, cursor: Option<(i64, i64)>) -> Option<(App, egui_wgpu::RenderState)> {
  let (rs, hooks) = common::e2e::gpu_render_state();
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::default(), settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_))).expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return None;
  }
  a.session.hold(Some(EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", &g.to_string()));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == g).expect("the generation");
  assert_eq!(a.session.status().holder, EngineKind::GpuSharedTile, "the GPU's tiles hold the state");
  a.cursor = cursor;
  if cursor.is_some() {
    wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some_and(|(c, _)| Some(c) == cursor)).expect("the cell under the cursor");
  }
  Some((a, rs))
}

/// The middle of the universe's live cells.
fn live_middle(a: &App) -> (i64, i64) {
  let b = a.session.with(|u| u.bounding_box()).expect("live cells");
  (b.x + (b.w / 2) as i64, b.y + (b.h / 2) as i64)
}

/// The drawing's scene on the GPU: the squares at generation 20,480, their last dispatch the
/// active-tile kernel's of the drawing's shape (tiles of 64 × 48 cells, 16 generations a
/// dispatch). The run to 20,464 on the host, the last 16 generations a dispatch of the GPU's:
/// the grid laid out at a moment the run decides (the GPU's grid is laid out by the epochs the
/// engines' timing chooses, and its kernel's variants tried by their times, on a run of its own).
fn drawings_gpu(size: egui::Vec2) -> Option<(App, egui_wgpu::RenderState)> {
  let (rs, hooks) = common::e2e::gpu_render_state();
  let mut engines = ghl::Config::default();
  engines.tuning.gpu.tile_shape = Some((2, 48, 16));
  engines.tuning.gpu.k12 = false;
  engines.tuning.gpu.variant_trials = false;
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines, settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_))).expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return None;
  }
  a.session.hold(Some(EngineKind::Host));
  a.apply(Command::value("run.step-n", "20464"));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 20464).expect("the drawings' generation, but a dispatch");
  a.session.hold(Some(EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", "16"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 20480).expect("the drawings' generation");
  assert_eq!(a.session.status().holder, EngineKind::GpuSharedTile, "the GPU's tiles hold the state");
  a.cursor = Some((545, 300));
  wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some_and(|(c, _)| c == (545, 300))).expect("the cell under the cursor");
  Some((a, rs))
}

/// Lanes' data of the generation the universe stands at, of the seq after `after`.
fn lanes_data(a: &mut App, after: u64) -> LanesData {
  a.session.settle();
  let g = a.session.status().generation;
  let got = |a: &App| a.visuals.got.get(&Fetch::Lanes).and_then(|got| got.data.downcast_ref::<LanesData>()).cloned();
  wait(a, Duration::from_secs(60), |a, _| got(a).is_some_and(|d| d.generation == g && d.seq > after)).unwrap_or_else(|| {
    let d = got(a);
    panic!("Lanes' data of generation {g}: got {:?}", d.map(|d| (d.generation, d.seq, d.why)))
  });
  got(a).expect("Lanes' data")
}

/// The universe's cells of `r`.
fn cells_in(a: &App, r: Rect) -> Vec<u8> {
  a.session.with(move |u| {
    let mut out = vec![0u8; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  })
}

/// A soup of Life, 192 × 160 cells at a third, the same every run.
fn life_soup() -> std::path::PathBuf {
  let (w, h) = (192usize, 160usize);
  let mut x = 0x2545_f491_u32;
  let mut rows = Vec::new();
  for _ in 0..h {
    let mut row = String::new();
    for _ in 0..w {
      x ^= x << 13;
      x ^= x >> 17;
      x ^= x << 5;
      row.push(if x.is_multiple_of(3) { 'o' } else { 'b' });
    }
    rows.push(row);
  }
  let rle = format!("x = {w}, y = {h}, rule = B3/S23\n{}!\n", rows.join("$"));
  scratch("lanes-life-soup.rle", rle.as_bytes())
}

/// What a dispatch drawn holds against the universe: its window as loaded is the universe's cells
/// (within the GPU's grid), the band of every generation is the universe's at that generation
/// (the cells a generation can reach from outside the window left out), the tile it writes back
/// is the universe's after the dispatch, and every lane is skipped where the words its cells read
/// are empty and runs where they are not.
fn lanes_hold_against_the_universe(a: &mut App, d: &LanesData, what: &str) {
  assert!(d.why.is_none(), "{what}: {:?}", d.why);
  let (ww, wh, nw, k) = (d.ww(), d.wh(), d.nw, d.k as usize);
  assert!(k > 0 && nw * 32 == ww && wh == d.tile_cells.1 as usize + 2 * k, "{what}: the window of a tile ({ww} × {wh}, k {k})");
  assert_eq!((d.window.w as u32, d.window.h as u32), (d.tile_cells.0 + 64, d.tile_cells.1 + 2 * d.k), "{what}: a lane more either side, k rows above and below");
  assert_eq!(d.frames.len(), k + 1, "{what}");
  assert_eq!(d.differs, Some(0), "{what}: the tile written back is the host's");
  let g0 = d.generation;
  assert_eq!(generation(a), g0, "{what}: the universe stands where the window was read");
  let loaded = cells_in(a, d.window);
  let inside = |r: usize, x: usize| d.lanes[0][r * nw + x / 32] != OUT;
  for r in 0..wh {
    for x in 0..ww {
      let want = if inside(r, x) { loaded[r * ww + x] } else { 0 };
      assert_eq!(d.frames[0][r * ww + x], want, "{what}: the window as loaded at ({x}, {r})");
    }
  }
  for g in 1..=k {
    // what a lane did, from the generation before as drawn
    let before = &d.frames[g - 1];
    let lane = &d.lanes[g];
    let (mut ran, mut skipped) = (0u32, 0u32);
    for r in 0..wh {
      for q in 0..nw {
        let s = lane[r * nw + q];
        if r < g || r >= wh - g {
          assert_eq!(s, OUT, "{what}: generation {g}, row {r} outside the band");
          continue;
        }
        if s == OUT {
          continue;
        }
        // (the words a cell of Hutton32 or Life reads: those above and below, those beside)
        let word = |rr: usize, qq: i64| (0..nw as i64).contains(&qq) && before[rr * ww + qq as usize * 32..rr * ww + qq as usize * 32 + 32].iter().any(|&c| c != 0);
        let q = q as i64;
        let mut any = word(r, q) || word(r - 1, q) || word(r + 1, q) || word(r, q - 1) || word(r, q + 1);
        if d.words == 8 {
          any = any || word(r - 1, q - 1) || word(r - 1, q + 1) || word(r + 1, q - 1) || word(r + 1, q + 1);
        }
        assert_eq!(s, if any { RAN } else { SKIPPED }, "{what}: generation {g}, row {r}, lane {q}");
        if any {
          ran += 1;
        } else {
          skipped += 1;
        }
      }
    }
    assert_eq!((d.ran[g - 1], d.skipped[g - 1]), (ran, skipped), "{what}: generation {g}'s counts");
    assert_eq!(ran + skipped, d.band[g - 1], "{what}: generation {g}");
  }
  // the universe a generation at a time through the dispatch: the band's cells that nothing from
  // outside the window reaches are the universe's
  for g in 1..=k {
    a.apply(Command::act("run.step"));
    wait(a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == g0 + g as u64).expect("a generation on");
    let now = cells_in(a, d.window);
    for r in g..wh - g {
      for x in g..ww - g {
        if inside(r, x) {
          assert_eq!(d.frames[g][r * ww + x], now[r * ww + x], "{what}: generation {} at ({x}, {r}) of the window", g0 + g as u64);
        }
      }
    }
  }
  // the tile it writes back is the universe's after the dispatch
  let (tw, th) = (d.tile_cells.0 as usize, d.tile_cells.1 as usize);
  let tile = cells_in(a, Rect::new(d.window.x + 32, d.window.y + k as i64, tw as u64, th as u64));
  for y in 0..th {
    for x in 0..tw {
      assert_eq!(d.frames[k][(y + k) * ww + 32 + x], tile[y * tw + x], "{what}: the tile written back at ({x}, {y})");
    }
  }
}

/// The fibres of a kind are one stroke, as the kit has a fan (`.k-c-fib`: 0.6 wide, at a third strength): where many of them run
/// together no pixel is brighter than under one alone, and it is the browser's composite, on the window's target in linear light as
/// on one of sRGB values.
/// spec: viseng.work
#[test]
fn the_fibres_of_a_fan_are_no_brighter_where_they_run_together_on_either_target() {
  use common::{
    e2e::*,
    vis::{drawn, squares_on_cells},
  };
  use ghl_ui::compose::theme::{from_linear, Ink};
  for hdr in [false, true] {
    let mut a = squares_on_cells(&[VisId::Tiles]);
    if hdr {
      a.apply(Command::Display(ghl_ui::app::light::Display::hdr(1000.0, 200.0)));
    }
    a.cursor = None;
    // (or the cells that changed would glow through the plate in the first picture and not in the second)
    a.settings.light.afterglow = false;
    place(&mut a, VisId::Tiles, 900.0, 300.0, egui::vec2(760.0, 520.0));
    wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Tiles).is_some_and(|d| d.got.is_some())).expect("the tiles");
    let (mut h, rs) = if hdr { harness_hdr(a) } else { harness(a) };
    h.run_steps(4);
    // a picture of the window, each pixel as a browser has it, 0 to 255
    type Pixels = Box<dyn Fn(f32, f32) -> [f32; 3]>;
    let picture = |h: &mut egui_kittest::Harness<'static, World>| -> Pixels {
      if hdr {
        let p = nits(h, &rs);
        return Box::new(move |x, y| [0, 1, 2].map(|k| 255.0 * from_linear(p.at(x as u32, y as u32)[k] / (200.0 / 80.0))));
      }
      prepare(h, &rs);
      let p = h.render().expect("the window rendered");
      Box::new(move |x, y| [0, 1, 2].map(|k| p.get_pixel(x as u32, y as u32).0[k] as f32))
    };
    let with = picture(&mut h);
    let d = drawn(&h.state().app, VisId::Tiles).unwrap();
    h.state_mut().app.settings.vis.set(VisId::Tiles, &ghl_ui::vis_set::FIBRES, 0);
    h.run_steps(4);
    let without = picture(&mut h);
    let palette = h.state().app.settings.palettes.of(&h.state().app.doc.rule);
    let mut pen = ghl_ui::compose::vis::Pen::new(&[], 1.0, [1024.0, 1024.0], None, ghl_ui::compose::vis::Light { lit: 1.0, peak: 1.0, fall: 0.1 }, d.got.as_ref().unwrap().at + 10.0, &palette);
    ghl_ui::compose::vis::draw(&mut pen, &d);
    let nr = pen.net().expect("its vector marks");
    let fans: Vec<Vec<[egui::Pos2; 4]>> = nr
      .hairs
      .iter()
      .map(|&k| match &nr.extra[k] {
        egui::Shape::Vec(v) => v.iter().map(|s| if let egui::Shape::CubicBezier(b) = s { b.points } else { panic!("a curve: {s:?}") }).collect(),
        s => panic!("the fibres of a kind at once: {s:?}"),
      })
      .collect();
    let [stepped, asleep] = &fans[..] else { panic!("two kinds: {}", fans.len()) };
    assert!(stepped.len() > 30, "guard: {} and {}", stepped.len(), asleep.len());
    // (at some generations none sleeps, or a few whose fibres hardly meet)
    for (fan, c) in [(stepped, Ink::eng("tiles")), (asleep, Ink::chrome2())].into_iter().filter(|f| f.0.len() > 10) {
      let root = fan[0][0];
      let c = [c.r(), c.g(), c.b()].map(f32::from);
      let mut full = 0;
      // over the ring about the root, where all of them are within a few pixels
      for dy in 11..20 {
        for dx in -9..=9 {
          let (x, y) = (root.x + dx as f32, root.y - dy as f32);
          let (got, under) = (with(x, y), without(x, y));
          let one: [f32; 3] = std::array::from_fn(|k| 0.34 * c[k] + 0.66 * under[k]);
          for k in 0..3 {
            let (low, high) = (one[k].min(under[k]) - 4.0, one[k].max(under[k]) + 4.0);
            assert!((low..=high).contains(&got[k]), "in HDR {hdr}, at {x}, {y}: {got:?} where they run together, {one:?} under one, {under:?} without");
          }
          full += ((got[1] - one[1]).abs() < 5.0) as usize;
        }
      }
      assert!(full >= 9, "in HDR {hdr}: a pixel in each row under them whole: {full}");
    }
  }
}

/// spec: viseng.lanes
#[test]
fn lanes_are_the_workgroups_own_and_end_on_the_engines_tile() {
  let size = egui::vec2(2560.0, 1440.0);
  // the counter, and a soup of Life, each with the cursor on a busy tile of the GPU's grid
  for (what, path, g, at_middle) in [("the counter", ghl_ui::patterns::counter(), 2 * ghl_ui::patterns::COUNTER_TICK, false), ("a soup of Life", life_soup(), 64, true)] {
    let Some((mut a, _rs)) = on_gpu_tiles(path, size, g, None) else { return };
    let cursor = at_middle.then(|| live_middle(&a));
    a.cursor = cursor;
    if cursor.is_some() {
      wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some_and(|(c, _)| Some(c) == cursor)).expect("the cell under the cursor");
    }
    open(&mut a, VisId::Lanes);
    let d = lanes_data(&mut a, 0);
    assert_eq!(d.holder, Some(EngineKind::GpuSharedTile), "{what}");
    assert_eq!(d.named, cursor.is_some(), "{what}: the tile is the cursor's where one is placed, else the busiest");
    if let Some((cx, cy)) = cursor {
      let (tx, ty) = (d.window.x + 32, d.window.y + d.k as i64);
      assert!((tx..tx + d.tile_cells.0 as i64).contains(&cx) && (ty..ty + d.tile_cells.1 as i64).contains(&cy), "{what}: the cursor's cell in the tile");
    } else {
      assert!(d.stepped.is_some_and(|(n, _)| n > 0), "{what}: the busiest tile was stepped in the last epoch: {:?}", d.stepped);
    }
    assert!(d.ran.iter().sum::<u32>() > 0, "{what}: lanes ran");
    eprintln!("{what}: tile {:?} of {:?}, window {:?}, ran {} and skipped {} of {} lanes, {:.1} ms", d.tile, d.tiles, d.window, d.ran.iter().sum::<u32>(), d.skipped.iter().sum::<u32>(), d.band.iter().sum::<u32>(), d.took * 1e3);
    lanes_hold_against_the_universe(&mut a, &d, what);
  }
}

/// Whether the app wants a frame once everything it has was drawn: something in it moves by itself.
fn moves(a: &mut App) -> bool {
  a.chrome_dirty = false;
  a.drawn();
  let (f, st) = a.frame();
  a.stirs(&st, f.seq, f.seq).draws(false)
}

/// spec: viseng.lanes
#[test]
fn lanes_follow_the_cursor_from_tile_to_tile_and_say_why_where_no_workgroup_holds_the_state() {
  let size = egui::vec2(2560.0, 1440.0);
  let Some((mut a, _rs)) = on_gpu_tiles(hutton32("misc/squares.rle"), size, 512, Some((545, 300))) else { return };
  open(&mut a, VisId::Lanes);
  let d = lanes_data(&mut a, 0);
  assert!(d.named && d.why.is_none(), "{:?}", d.why);
  // the universe stands, and the window is drawn again while the dispatch plays, a generation a
  // sixth of a second; then no more
  assert!(moves(&mut a), "a frame while the dispatch plays");
  let plays = ghl_ui::app::vis_lanes::plays(d.k, 6) + 1.0;
  wait(&mut a, Duration::from_secs_f64(plays), |_, _| false);
  assert!(!moves(&mut a), "no frame once it has played, and the universe stands");
  // the cursor a tile to the right: the window read again, of that tile
  a.cursor = Some((545 + d.tile_cells.0 as i64, 300));
  let e = lanes_data(&mut a, d.seq);
  assert_eq!((e.tile.0, e.tile.1), (d.tile.0 + 1, d.tile.1), "the next tile");
  assert_eq!(e.window.x, d.window.x + d.tile_cells.0 as i64);
  // within the same tile: nothing read again
  a.cursor = Some((546 + d.tile_cells.0 as i64, 301));
  let seq = e.seq;
  wait(&mut a, Duration::from_millis(600), |_, _| false);
  let same = a.visuals.got[&Fetch::Lanes].data.downcast_ref::<LanesData>().cloned().unwrap();
  assert_eq!(same.seq, seq, "the same tile: the dispatch plays on");
  // off the grid: the busiest tile of the last epoch
  a.cursor = Some((-1_000_000, -1_000_000));
  let f = lanes_data(&mut a, seq);
  assert!(!f.named && f.why.is_none(), "{:?}", f.why);
  // a tile at the grid's corner: its window's lanes and rows outside the grid are never stepped
  let (gx, gy) = a.session.with(|u| u.gpu_epoch().map(|e| (e.x, e.y))).expect("the GPU's grid");
  a.cursor = Some((gx, gy));
  let c = lanes_data(&mut a, f.seq);
  assert_eq!(c.tile, (0, 0), "the corner's tile");
  assert!(c.lanes[0][0] == OUT && c.lanes[0][(c.wh() - 1) * c.nw + 1] != OUT, "the corner lane outside the grid, those under it within");
  lanes_hold_against_the_universe(&mut a, &c, "the grid's corner");
  // a step by hand where the universe stands: the dispatch of the new generation at once, not when
  // the one shown has played (no frame of the session's comes after to ask in)
  let g = generation(&mut a);
  let last = a.visuals.got[&Fetch::Lanes].data.downcast_ref::<LanesData>().map_or(0, |d| d.seq);
  wait(&mut a, Duration::from_secs_f64(ghl_ui::app::vis_lanes::plays(16, 6)), |_, _| false);
  a.apply(Command::act("run.step"));
  let lanes = |a: &App| a.visuals.got.get(&Fetch::Lanes).and_then(|x| x.data.downcast_ref::<LanesData>()).cloned();
  let r = wait(&mut a, Duration::from_secs(2), |a, _| lanes(a).is_some_and(|d| d.generation == g + 1 && d.seq > last));
  assert!(r.is_some(), "a step by hand: its dispatch at once: {:?}", lanes(&a).map(|d| (d.generation, d.seq)));
  wait(&mut a, Duration::from_secs(1), |_, _| false);
  a.apply(Command::act("run.step"));
  let r = wait(&mut a, Duration::from_secs(2), |a, _| lanes(a).is_some_and(|d| d.generation == g + 2));
  assert!(r.is_some(), "and the next, while the one before plays: {:?}", lanes(&a).map(|d| (d.generation, d.seq)));
  // the universe running: a window read as the dispatch shown has played, at a cut of the run, and
  // stepped beside it
  a.cursor = Some((545, 300));
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(10), |a, _| a.session.status().running).expect("running");
  let before = c.seq;
  let r = wait(&mut a, Duration::from_secs(30), |a, _| a.visuals.got.get(&Fetch::Lanes).and_then(|g| g.data.downcast_ref::<LanesData>()).is_some_and(|d| d.seq > before + 1 && d.generation > c.generation));
  assert!(r.is_some(), "a dispatch read while the universe runs");
  let run = a.visuals.got[&Fetch::Lanes].data.downcast_ref::<LanesData>().cloned().unwrap();
  assert!(run.why.is_none() && run.named && run.frames.len() == run.k as usize + 1 && run.differs == Some(0), "{:?}", run.why);
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(10), |a, _| !a.session.status().running).expect("stood again");
  // the GPU's plain kernel: a dispatch a generation, no window of a workgroup's own
  a.session.hold(Some(EngineKind::GpuPlain));
  a.apply(Command::value("run.step-n", "8"));
  settle(&mut a);
  let p = lanes_data(&mut a, run.seq);
  assert_eq!(a.session.status().holder, EngineKind::GpuPlain);
  assert_eq!(p.why, Some(NoData::epoch_without_tiles(true)));
  // the GPU's memo: nodes of the recursion, no grid
  a.session.hold(Some(EngineKind::GpuMemo));
  a.apply(Command::value("run.step-n", "64"));
  settle(&mut a);
  let m = lanes_data(&mut a, p.seq);
  if a.session.status().holder == EngineKind::GpuMemo {
    assert_eq!(m.why, Some(NoData::held_by(EngineKind::GpuMemo, Part::Workgroups)));
  } else {
    eprintln!("the GPU's memo did not take the state here: {:?}", a.session.status().holder);
  }
  // the run released to the host's engines: no workgroup, and Lanes says so
  a.session.hold(Some(EngineKind::Host));
  a.apply(Command::act("run.step"));
  settle(&mut a);
  let h = lanes_data(&mut a, m.seq);
  assert_eq!(h.why, Some(NoData::held_by(EngineKind::Host, Part::Workgroups)));
  assert!(h.frames.is_empty());
}

/// With no cell cursor placed, Lanes shows the tile under the pointer where something lives in it;
/// the pointer elsewhere, the same for as long as the GPU steps it, then the busiest.
/// spec: viseng.lanes
#[test]
fn lanes_follow_the_pointer_to_tiles_that_live_and_stay_while_the_gpu_steps_them() {
  let size = egui::vec2(2560.0, 1440.0);
  let Some((mut a, _rs)) = on_gpu_tiles(hutton32("misc/squares.rle"), size, 512, None) else { return };
  a.apply(Command::act("view.fit"));
  open(&mut a, VisId::Lanes);
  let d = lanes_data(&mut a, 0);
  assert!(!d.named && d.why.is_none(), "the busiest: {:?}", d.why);
  // the grid's tiles as the last epoch stepped them, and whether something lives in each
  let point = |a: &mut App, c: Option<(i64, i64)>| {
    let at = c.map(|c| common::vis::at_cell(a, c));
    a.apply(Command::Pointer(PointerCmd::Move(at, at.is_some())));
  };
  let now = |a: &App| a.visuals.got[&Fetch::Lanes].data.downcast_ref::<LanesData>().cloned().unwrap();
  let tiles = |a: &App| -> Vec<((u32, u32), Rect, bool, bool)> {
    let e = a.session.with(|u| u.gpu_epoch()).expect("the GPU's epoch");
    let (w, h) = (e.tile.0 as u64, e.tile.1 as u64);
    let at = |i: usize| (i as u32 % e.nx, i as u32 / e.nx);
    let rect = |(x, y): (u32, u32)| Rect::new(e.x + (x as u64 * w) as i64, e.y + (y as u64 * h) as i64, w, h);
    (0..e.stepped.len()).map(|i| (at(i), rect(at(i)), e.stepped[i] > 0, cells_in(a, rect(at(i))).iter().any(|&c| c != 0))).collect()
  };
  let middle = |r: &Rect| (r.x + r.w as i64 / 2, r.y + r.h as i64 / 2);
  let all = tiles(&a);
  let busy = all.iter().find(|t| t.0 != d.tile && t.2 && t.3).expect("another tile stepped");
  let empty = all.iter().find(|t| !t.3).expect("a tile where nothing lives");
  point(&mut a, Some(middle(&busy.1)));
  let e = lanes_data(&mut a, d.seq);
  assert_eq!((e.named, e.tile), (true, busy.0), "the pointer's");
  // over an empty tile, and gone: nothing is read again
  for c in [Some(middle(&empty.1)), None] {
    point(&mut a, c);
    wait(&mut a, Duration::from_millis(500), |_, _| false);
    assert_eq!(now(&a).seq, e.seq, "{c:?}: as it was");
  }
  // stepped by hand, the pointer gone: the same tile. (Sixteen generations: one runs on the plain
  // kernel, of which no tile's steps are known)
  a.apply(Command::value("run.step-n", "16"));
  let f = lanes_data(&mut a, e.seq);
  assert_eq!((f.generation, f.named, f.tile, &f.why), (e.generation + 16, true, busy.0, &None));
  // one that lives and that the GPU steps no more: shown under the pointer, given up after
  let all = tiles(&a);
  if let Some(asleep) = all.iter().find(|t| !t.2 && t.3 && t.0 != busy.0) {
    point(&mut a, Some(middle(&asleep.1)));
    let g = lanes_data(&mut a, f.seq);
    assert_eq!((g.named, g.tile), (true, asleep.0), "at rest, under the pointer");
    point(&mut a, None);
    a.apply(Command::value("run.step-n", "16"));
    let b = lanes_data(&mut a, g.seq);
    assert_eq!((b.named, b.tile), (true, asleep.0), "stepped by hand, the same");
    a.apply(Command::act("run.play"));
    wait(&mut a, Duration::from_secs(20), |a, _| {
      let d = now(a);
      d.seq > b.seq && !d.named && d.why.is_none()
    })
    .expect("running, the busiest");
  } else {
    panic!("guard: a live tile at rest in this grid of {}", all.len());
  }
}

/// Lanes where no workgroup holds the state, at its steps: the window it would draw, dark, and
/// why.
#[test]
fn lanes_say_why_at_their_steps() {
  use common::e2e::*;
  for n in 0..4 {
    let size = egui::vec2(2560.0, 1440.0);
    let Some((mut a, rs)) = drawings_gpu(size) else { return };
    a.session.hold(Some(EngineKind::Host));
    a.apply(Command::act("run.step"));
    settle(&mut a);
    open(&mut a, VisId::Lanes);
    if n < 3 {
      place(&mut a, VisId::Lanes, 620.0, 120.0, VisId::Lanes.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Lanes), "max")));
    }
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    let d = lanes_data(&mut a, 0);
    assert!(d.why.is_some());
    pin(&mut a);
    crate::common::opened_long_ago(&mut a);
    let (mut h, rs) = harness_on(a, rs);
    snapshot(&mut h, &rs, &format!("vis_lanes_why_step{}", n + 1));
  }
}

/// Lanes' dispatch held at its twelfth generation, as its drawing's picture has it.
fn lanes_at_twelve(a: &mut App) {
  a.visuals.lanes_at = Some(12);
  let d = lanes_data(a, 0);
  assert!(d.why.is_none(), "{:?}", d.why);
  wait(a, Duration::from_secs(30), |a, _| a.visuals.got[&Fetch::Lanes].data.downcast_ref::<LanesData>().is_some_and(|d| d.frames.len() == 13)).expect("the dispatch held at its twelfth generation");
}

#[test]
fn lanes_at_its_steps_as_its_drawing_has_them() {
  use common::e2e::*;
  for n in 0..4 {
    let size = egui::vec2(2560.0, 1440.0);
    let Some((mut a, rs)) = drawings_gpu(size) else { return };
    open(&mut a, VisId::Lanes);
    if n < 3 {
      place(&mut a, VisId::Lanes, 620.0, 120.0, VisId::Lanes.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Lanes), "max")));
    }
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    lanes_at_twelve(&mut a);
    let d = a.visuals.got[&Fetch::Lanes].data.downcast_ref::<LanesData>().cloned().unwrap();
    // the drawing's: a window of 128 × 80 cells, 4 × 80 lanes, about the cells 512 to 576 and
    // 272 to 320 (its tile 25, 29 of a grid from -1,088, -1,120)
    eprintln!("Lanes: tile {:?} window {:?} of {:?} tiles; ran {:?}", d.tile, d.window, d.tiles, d.ran);
    assert_eq!((d.window.w, d.window.h, d.k), (128, 80, 16), "the drawing's shape");
    pin(&mut a);
    // (the readout's line of the GPU made ready, in the first ten seconds, says how long it took:
    // never the same twice)
    crate::common::opened_long_ago(&mut a);
    let (mut h, rs) = harness_on(a, rs);
    if n == 0 || n == 3 {
      assert_eq!(faults::at_every_size(&mut h, VisId::Lanes, &format!("the data of step {}", n + 1)), Vec::<String>::new());
      // (and far along a run, a tile among those of a grid of millions of cells a side)
      let d = h.state().app.visual_draws().into_iter().find(|d| d.id == VisId::Lanes).expect("drawn");
      let d = faults::changed::<LanesData>(&d, |d| {
        d.generation = 1 << 60;
        (d.tile, d.tiles, d.stepped) = ((123_456, 234_567), (262_144, 349_525), Some((1_234_567, 9_876_543)));
        (d.window.x, d.window.y) = (-(1 << 35), 1 << 35);
      });
      assert_eq!(faults::at_every_size_of(&mut h, &d, "a tile far away"), Vec::<String>::new());
    }
    if n == 3 {
      // the switches of its legend, its cost and its terms: each takes words away, and brings them back (those of the other
      // visuals are tried where no GPU is, `vis_settings.rs`)
      let words = |h: &mut egui_kittest::Harness<'static, World>| common::vis::written(h, VisId::Lanes, ghl_ui::compose::vis::draw);
      let whole = words(&mut h);
      for s in [&ghl_ui::vis_set::KEYS, &ghl_ui::vis_set::COST, &ghl_ui::vis_set::TERMS] {
        h.state_mut().app.settings.vis.set(VisId::Lanes, s, 0);
        let less = words(&mut h);
        assert!(less.len() < whole.len(), "\"{}\" off: {less}", s.name);
        h.state_mut().app.settings.vis.set(VisId::Lanes, s, s.shipped);
        assert_eq!(words(&mut h), whole, "\"{}\" on again", s.name);
      }
    }
    snapshot(&mut h, &rs, &format!("vis_lanes_step{}", n + 1));
  }
}

/// spec: vis.detail
#[test]
fn maximized_lanes_fit_their_middle_between_their_sides() {
  use common::e2e::*;
  use ghl_ui::compose::vis::{Light, Part, Pen};
  for size in [egui::vec2(1920.0, 1080.0), egui::vec2(2560.0, 1440.0)] {
    let Some((mut a, rs)) = drawings_gpu(size) else { return };
    open(&mut a, VisId::Lanes);
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Lanes), "max")));
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    lanes_at_twelve(&mut a);
    let (mut h, _rs) = harness_on(a, rs);
    for _ in 0..3000 {
      if h.state().app.library_ready() {
        break;
      }
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(10));
    }
    h.run_steps(2);
    let pics = h.state_mut().app.vis_pics();
    let w = h.state();
    let at = format!("Lanes at {} × {}", size.x, size.y);
    let d = w.app.visual_draws().into_iter().find(|d| d.id == VisId::Lanes).expect("drawn");
    assert_eq!(d.step, 3, "{at}: maximized");
    let palette = w.app.settings.palettes.of(&w.app.doc.rule);
    let ppp = w.app.scale;
    let mut pen = Pen::new(&w.faces, ppp, [1024.0, 1024.0], pics.as_deref(), Light { lit: 1.0, peak: 1.0, fall: 0.1 }, 0.0, &palette);
    ghl_ui::compose::vis::draw(&mut pen, &d);
    let wide = pen.wide.unwrap_or_else(|| panic!("{at}: drawn in its three parts"));
    let rect_of = |q: &ghl_ui::compose::vis::VQuad| egui::Rect::from_min_size(egui::pos2(q.rect[0], q.rect[1]) / ppp, egui::vec2(q.rect[2], q.rect[3]) / ppp);
    let inside = |r: egui::Rect, room: egui::Rect| room.expand(1.0).contains_rect(r);
    let mut mid = egui::Rect::NOTHING;
    for (k, &(part, from)) in pen.parts.iter().enumerate() {
      let to = pen.parts.get(k + 1).map_or(pen.quads().len(), |p| p.1);
      let room = match part {
        Part::Left => wide.left,
        Part::Middle => wide.mid,
        Part::Right => wide.right,
        Part::Panel => d.rect,
      };
      for q in &pen.quads()[from..to] {
        let r = rect_of(q);
        assert!(inside(r, room), "{at}: a mark of the {part:?} at {r:?} inside it, {room:?}");
        if part == Part::Middle {
          mid = mid.union(r);
        }
      }
    }
    let (l, r) = (mid.min.x - wide.mid.min.x, wide.mid.max.x - mid.max.x);
    assert!((l - r).abs() <= 24.0, "{at}: the middle {mid:?} centred in {:?} ({l:.0} | {r:.0})", wide.mid);
  }
}

// ---- Epoch and Light cone ------------------------------------------------------------------

/// [`on_gpu_tiles`] with the engines' configuration given.
fn on_gpu_with(path: std::path::PathBuf, size: egui::Vec2, g: u64, engines: ghl::Config) -> Option<(App, egui_wgpu::RenderState)> {
  let (rs, hooks) = common::e2e::gpu_render_state();
  let mut a = App::new(AppConfig { open: Some(path), size, engines, settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_))).expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return None;
  }
  a.session.hold(Some(EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", &g.to_string()));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == g).expect("the generation");
  assert_eq!(a.session.status().holder, EngineKind::GpuSharedTile, "the GPU's tiles hold the state: engines {:?}", a.session.engines());
  Some((a, rs))
}

/// The epochs' record the newest frame carries, of a seq after `after`, at the generation the
/// universe stands at.
fn epoch_record(a: &mut App, after: u64) -> EpochRecord {
  a.session.settle();
  let g = a.session.status().generation;
  let got = |f: &ghl::live::Frame| f.layers.iter().find(|l| l.name == EPOCH_LAYER).and_then(|l| l.data::<EpochRecord>()).cloned();
  wait(a, Duration::from_secs(30), |_, f| got(f).is_some_and(|r| r.generation == g && r.seq > after)).unwrap_or_else(|| {
    let f = a.session.frame();
    panic!("the epoch's record of generation {g}: got {:?}", got(&f).map(|r| (r.generation, r.seq, r.why)))
  });
  got(&a.session.frame()).expect("the epoch's record")
}

/// The tiles of a record in a rectangle of cells, as the layer marks them: (rect, bits, count).
fn tiles_in(rec: &EpochRecord, v: Rect) -> Vec<(Rect, u64, u64)> {
  let mut out = Vec::new();
  for ty in 0..rec.ny as i64 {
    for tx in 0..rec.nx as i64 {
      let r = Rect::new(rec.x + tx * rec.tile.0 as i64, rec.y + ty * rec.tile.1 as i64, rec.tile.0 as u64, rec.tile.1 as u64);
      let i = (ty * rec.nx as i64 + tx) as usize;
      let meets = r.x < v.x + v.w as i64 && v.x < r.x + r.w as i64 && r.y < v.y + v.h as i64 && v.y < r.y + r.h as i64;
      if meets && rec.stepped[i] > 0 {
        out.push((r, rec.stepped_by[i], rec.stepped[i] as u64));
      }
    }
  }
  out
}

/// spec: viseng.epoch
/// spec: viseng.cone
#[test]
fn epoch_and_cone_are_the_gpus_record_of_its_last_epoch_over_the_cells_in_view() {
  use ghl_ui::app::{overlays::Ov, view::{Scale, ViewState}};
  let size = egui::vec2(2560.0, 1440.0);
  for (what, path, g) in [("the counter", ghl_ui::patterns::counter(), 2 * ghl_ui::patterns::COUNTER_TICK), ("a soup of Life", life_soup(), 1024)] {
    let Some((mut a, _rs)) = on_gpu_tiles(path, size, g, None) else { return };
    // opened by name, each is an overlay over the cells, with no panel
    open(&mut a, VisId::Epoch);
    open(&mut a, VisId::LightCone);
    assert!(a.overlays.on(Ov::Epoch) && a.overlays.on(Ov::Cone), "{what}: the overlays on");
    assert!(a.open_visuals().iter().all(|v| !matches!(v, VisId::Epoch | VisId::LightCone)), "{what}: no panel");
    assert!(a.layout.panels.iter().filter(|p| matches!(p.id, PanelId::Vis(VisId::Epoch | VisId::LightCone))).all(|p| !p.shown.on_screen()), "{what}: none on the screen");
    // the view on the live cells, a pixel a cell
    let (cx, cy) = live_middle(&a);
    a.view = ViewState::centred(cx, cy, Scale::Px(1));
    a.send_view();
    let rec = epoch_record(&mut a, 0);
    assert!(rec.why.is_none(), "{what}: {:?}", rec.why);
    // the record is the engine's own
    let e = a.session.with(|u| u.gpu_epoch()).expect("the GPU's epoch");
    assert_eq!((rec.x, rec.y, rec.tile, rec.nx, rec.ny, rec.k, rec.start), (e.x, e.y, e.tile, e.nx, e.ny, e.k, e.start), "{what}: the grid");
    assert_eq!((rec.generations, rec.end, &rec.dispatches, &rec.stepped, &rec.stepped_by), (e.generations, e.generation, &e.dispatches, &e.stepped, &e.stepped_by), "{what}: the epoch");
    assert!(rec.k > 0 && !rec.dispatches.is_empty(), "{what}: dispatches of the active tiles");
    assert_eq!(rec.tiles_stepped, e.stepped.iter().map(|&n| n as u64).sum::<u64>(), "{what}: the tile-dispatches, each tile's count summed");
    for d in 0..rec.recorded() {
      assert_eq!(rec.per[d] as usize, e.stepped_by.iter().filter(|&&b| (b >> d) & 1 == 1).count(), "{what}: the tiles dispatch {d} stepped");
      let q = rec.dispatches[d];
      for (i, &bits) in e.stepped_by.iter().enumerate() {
        let (tx, ty) = (i as u32 % e.nx, i as u32 / e.nx);
        if (bits >> d) & 1 == 1 {
          assert!((q.rect.0..q.rect.2).contains(&tx) && (q.rect.1..q.rect.3).contains(&ty), "{what}: tile {tx}, {ty} stepped by dispatch {d} lies in its rectangle {:?}", q.rect);
        }
      }
      // each rectangle the start's box wider by the generations of a dispatch each way, rounded
      // out to tiles, within the grid (but the first after the grid was laid, which holds more)
      if let (Some((x0, y0, x1, y1)), true) = (rec.start, d > 0) {
        let gr = rec.grown(d) as i64;
        let t = |c: i64, o: i64, s: u32, n: u32| (c - o).div_euclid(s as i64).clamp(0, n as i64) as u32;
        let t1 = |c: i64, o: i64, s: u32, n: u32| ((c - o) + s as i64 - 1).div_euclid(s as i64).clamp(0, n as i64) as u32;
        let want = (t(x0 - gr, e.x, e.tile.0, e.nx), t(y0 - gr, e.y, e.tile.1, e.ny), t1(x1 + gr, e.x, e.tile.0, e.nx), t1(y1 + gr, e.y, e.tile.1, e.ny));
        assert_eq!(q.rect, want, "{what}: dispatch {d}'s rectangle is the cone's");
      }
    }
    // the frame's marks: the tiles in view the epoch stepped, every recorded rectangle, the box
    let f = a.session.frame();
    let l = f.layers.iter().find(|l| l.name == EPOCH_LAYER).expect("the layer");
    let v = f.view.rect();
    let want = tiles_in(&rec, v);
    assert!(!want.is_empty(), "{what}: tiles in view");
    let bits: Vec<(Rect, u64)> = l.marks.iter().filter(|m| m.kind == TILE_BITS).map(|m| (m.rect, m.value)).collect();
    let all: Vec<(Rect, u64)> = l.marks.iter().filter(|m| m.kind == TILE_ALL).map(|m| (m.rect, m.value)).collect();
    assert_eq!(bits, want.iter().filter(|t| t.1 != 0).map(|t| (t.0, t.1)).collect::<Vec<_>>(), "{what}: the tiles' dispatches");
    assert_eq!(all, want.iter().map(|t| (t.0, t.2)).collect::<Vec<_>>(), "{what}: the tiles' counts");
    let rects: Vec<Rect> = l.marks.iter().filter(|m| m.kind == RECT).map(|m| m.rect).collect();
    assert_eq!(rects, rec.dispatches.iter().take(rec.recorded()).map(|q| rec.cells(q.rect)).collect::<Vec<_>>(), "{what}: the rectangles in cells");
    assert_eq!(l.marks.iter().filter(|m| m.kind == START).count(), rec.start.is_some() as usize);
    // the legend at a dispatch held: its count is the record's
    let d = (rec.recorded() - 1).min(2);
    a.visuals.epoch_at = Some(Some(d));
    let leg = a.legend(Ov::Epoch, &f);
    assert_eq!(leg[1], epoch_words(&rec, Some(d)), "{what}");
    assert!(leg[1].starts_with(&format!("dispatch {} of {}", d + 1, rec.dispatches.len())), "{what}: {}", leg[1]);
    assert_eq!(a.legend(Ov::Cone, &f)[1], cone_words(&rec, Some(d)), "{what}");
    // drawn: at the dispatch held, a tile shaded for each in view stepped so far, and a frame of
    // four for each it steps; the whole epoch, each tile stepped shaded once
    let (w, h) = a.viewport_px();
    let placed = a.view.placed(w, h);
    let drawn = |a: &App| {
      let rs = ghl_ui::compose::overlay::rects(&f, &placed, &a.overlay_draws(), [w as u32, h as u32], &mut |_, _, _, _| {});
      rs.into_iter().find(|(o, _)| *o == Ov::Epoch).map(|(_, r)| r).unwrap_or_default()
    };
    let tile_px = (rec.tile.0 as f32, rec.tile.1 as f32);
    let fills = |r: &[ghl_ui::compose::overlay::Rect4]| r.iter().filter(|q| (q.w, q.h) == tile_px).count();
    let on_screen = |t: &&(Rect, u64, u64)| {
      let (x, y) = ((t.0.x - placed.view.x) as f64 * placed.cell_px + placed.px0, (t.0.y - placed.view.y) as f64 * placed.cell_px + placed.py0);
      x + tile_px.0 as f64 > 0.0 && y + tile_px.1 as f64 > 0.0 && x < w && y < h
    };
    let r = drawn(&a);
    assert_eq!(fills(&r), want.iter().filter(on_screen).filter(|t| so_far(t.1, d) > 0).count(), "{what}: the tiles stepped so far shaded");
    let framed = want.iter().filter(on_screen).filter(|t| (t.1 >> d) & 1 == 1).count();
    assert!(r.len() >= fills(&r) + 4 * framed, "{what}: those of dispatch {d} framed");
    a.visuals.epoch_at = Some(None);
    assert_eq!(fills(&drawn(&a)), want.iter().filter(on_screen).count(), "{what}: the whole epoch, every tile it stepped");
    assert!(a.legend(Ov::Epoch, &f)[1].starts_with("the whole epoch: "), "{what}");
    // the replay at its pace: three dispatches a second from when the record was first seen, then
    // the whole epoch
    a.visuals.epoch_at = None;
    assert_eq!(a.visuals.epoch_seen.map(|s| s.0), Some(rec.seq), "{what}: the record seen");
    a.visuals.epoch_seen = Some((rec.seq, a.now - 0.4));
    assert_eq!(a.epoch_shown(&rec), if rec.recorded() > 1 { Some(1) } else { None }, "{what}: 0.4 s in");
    a.visuals.epoch_seen = Some((rec.seq, a.now - rec.recorded() as f64 / 3.0 - 0.01));
    assert_eq!(a.epoch_shown(&rec), None, "{what}: played");
    // closed, each is off, and the session asked for its layer no more
    a.overlay_off(Ov::Epoch);
    assert!(!a.overlays.on(Ov::Epoch) && a.overlays.on(Ov::Cone), "{what}: Epoch closed, Light cone still on");
  }
}

/// spec: viseng.epoch
/// spec: viseng.cone
#[test]
fn epochs_longer_than_their_record_and_states_no_epoch_holds_say_so() {
  use ghl_ui::app::{overlays::Ov, view::{Scale, ViewState}};
  let size = egui::vec2(2560.0, 1440.0);
  // an epoch of 2,048 generations, 128 dispatches of 16: the first 64 replayed, the whole held
  // after
  let mut engines = ghl::Config::default();
  engines.tuning.gpu.epoch_start = Some(2048);
  engines.tuning.gpu.epoch_band = 1e9;
  engines.tuning.gpu.k12 = false;
  engines.tuning.gpu.variant_trials = false;
  let Some((mut a, _rs)) = on_gpu_with(life_soup(), size, 2048, engines) else { return };
  open(&mut a, VisId::Epoch);
  let (cx, cy) = live_middle(&a);
  a.view = ViewState::centred(cx, cy, Scale::Px(1));
  a.send_view();
  let rec = epoch_record(&mut a, 0);
  assert!(rec.why.is_none(), "{:?}", rec.why);
  eprintln!("a long epoch: {} dispatches of {} generations, {} recorded", rec.dispatches.len(), rec.k, rec.recorded());
  assert!(rec.dispatches.len() > 64 && rec.recorded() == 64, "longer than its record: {} dispatches", rec.dispatches.len());
  assert!(rec.dispatches[64..].iter().all(|q| q.changed.is_none() && q.live.is_none()), "past the record, no counts");
  assert!(rec.stepped_by.iter().all(|&b| b == 0 || b.leading_zeros() < 64), "bits of the first 64 alone");
  let f = a.session.frame();
  a.visuals.epoch_at = Some(Some(63));
  let leg = a.legend(Ov::Epoch, &f)[1].clone();
  assert!(leg.starts_with(&format!("dispatch 64 of {} (64 replayed): ", rec.dispatches.len())), "{leg}");
  a.visuals.epoch_at = Some(Some(64));
  assert!(a.legend(Ov::Epoch, &f)[1].starts_with("the whole epoch: "), "past the record, the whole epoch");
  // the counts of the whole epoch count every dispatch, the record's and those past it
  assert!(rec.stepped.iter().zip(&rec.stepped_by).any(|(&n, &b)| n > b.count_ones()), "a tile stepped past the record is counted");
  assert!(rec.stepped.iter().zip(&rec.stepped_by).all(|(&n, &b)| n >= b.count_ones()), "and no count is under its bits");
  // the GPU's plain kernel: no dispatches of tiles
  a.visuals.epoch_at = None;
  a.session.hold(Some(EngineKind::GpuPlain));
  a.apply(Command::value("run.step-n", "8"));
  settle(&mut a);
  let p = epoch_record(&mut a, rec.seq);
  assert_eq!(a.session.status().holder, EngineKind::GpuPlain);
  assert_eq!(p.why, Some(NoData::epoch_without_tiles(true)));
  let f = a.session.frame();
  assert_eq!(a.legend(Ov::Epoch, &f)[1], p.why.clone().unwrap().line(), "the legend says why");
  assert!(f.layers.iter().find(|l| l.name == EPOCH_LAYER).is_some_and(|l| l.marks.is_empty()), "and marks nothing");
  // the GPU's memo
  a.session.hold(Some(EngineKind::GpuMemo));
  a.apply(Command::value("run.step-n", "64"));
  settle(&mut a);
  let m = epoch_record(&mut a, p.seq);
  if a.session.status().holder == EngineKind::GpuMemo {
    assert_eq!(m.why, Some(NoData::held_by(EngineKind::GpuMemo, Part::Epochs)));
  } else {
    eprintln!("the GPU's memo did not take the state here: {:?}", a.session.status().holder);
  }
  // the recursion
  a.session.hold(Some(EngineKind::Host));
  a.apply(Command::act("run.step"));
  settle(&mut a);
  let h = epoch_record(&mut a, m.seq);
  assert_eq!(h.why, Some(NoData::held_by(EngineKind::Host, Part::Epochs)));
  // a step by hand where the universe stands: a record of it at once
  let g = generation(&mut a);
  a.apply(Command::act("run.step"));
  let r = wait(&mut a, Duration::from_secs(2), |_, f| f.layers.iter().find(|l| l.name == EPOCH_LAYER).and_then(|l| l.data::<EpochRecord>()).is_some_and(|r| r.generation == g + 1));
  assert!(r.is_some(), "a step by hand: its record at once");
  // closed: off, and its layer no longer made
  a.overlay_off(Ov::Epoch);
  assert!(!a.overlays.on(Ov::Epoch));
  a.apply(Command::act("run.step"));
  let f = wait(&mut a, Duration::from_secs(30), |_, f| f.generation == g + 2).expect("a frame");
  assert!(f.layers.iter().all(|l| l.name != EPOCH_LAYER), "no layer once closed");
}

/// The drawings' scene of the GPU's epoch: the squares, their last 512 generations to 20,480 one
/// epoch of 32 dispatches of the active tiles of 64 × 48 cells (the drawings' pack `c`). The run
/// to 19,968 on the host.
fn drawings_epoch(size: egui::Vec2) -> Option<(App, egui_wgpu::RenderState)> {
  let (rs, hooks) = common::e2e::gpu_render_state();
  let mut engines = ghl::Config::default();
  engines.tuning.gpu.tile_shape = Some((2, 48, 16));
  engines.tuning.gpu.k12 = false;
  engines.tuning.gpu.variant_trials = false;
  engines.tuning.gpu.epoch_start = Some(512);
  engines.tuning.gpu.epoch_band = 1e9;
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines, settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_))).expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return None;
  }
  a.session.hold(Some(EngineKind::Host));
  a.apply(Command::value("run.step-n", "19968"));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 19968).expect("the drawings' generation, but an epoch");
  a.session.hold(Some(EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", "512"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 20480).expect("the drawings' generation");
  assert_eq!(a.session.status().holder, EngineKind::GpuSharedTile, "the GPU's tiles hold the state");
  Some((a, rs))
}

/// spec: viseng.epoch
/// spec: viseng.cone
#[test]
fn epoch_and_cone_over_the_cells_as_their_drawings_have_them() {
  use common::e2e::*;
  use ghl_ui::app::{overlays::Ov, view::{Scale, ViewState}};
  // the drawings' dispatch: 5 of 32 for Epoch, 11 for Light cone
  for (v, ov, name, d) in [(VisId::Epoch, Ov::Epoch, "epoch", 4usize), (VisId::LightCone, Ov::Cone, "cone", 10)] {
    let size = egui::vec2(2560.0, 1440.0);
    let Some((mut a, rs)) = drawings_epoch(size) else { return };
    open(&mut a, v);
    // two cells a pixel, a tile 32 × 24 pixels, on the middle of the live cells
    let (cx, cy) = live_middle(&a);
    a.view = ViewState::centred(cx, cy, Scale::Cells(1));
    a.send_view();
    let rec = epoch_record(&mut a, 0);
    eprintln!("{name}: {} dispatches of {}, tiles {:?}, grid {} × {} from {}, {}; start {:?}", rec.dispatches.len(), rec.k, rec.tile, rec.nx, rec.ny, rec.x, rec.y, rec.start);
    assert!(rec.why.is_none(), "{:?}", rec.why);
    assert_eq!((rec.dispatches.len(), rec.k, rec.tile), (32, 16, (64, 48)), "the drawings' epoch");
    a.visuals.epoch_at = Some(Some(d));
    // the legend shown over the console, the overlay's line in it
    a.settings.overlays.legend = true;
    a.chrome_dirty = true;
    let f = a.session.frame();
    let line = a.legend(ov, &f)[1].clone();
    assert!(line.starts_with(&format!("dispatch {} of 32: ", d + 1)), "{line}");
    pin(&mut a);
    crate::common::opened_long_ago(&mut a);
    let (mut h, rs) = harness_on(a, rs);
    snapshot(&mut h, &rs, &format!("vis_{name}_over_cells"));
  }
}


/// spec: vis.settings
#[test]
fn lanes_play_at_the_pace_set_and_say_it_and_their_tint_is_put_away() {
  use ghl_ui::{
    app::pages::{Section, Value},
    vis_set,
  };
  let size = egui::vec2(2560.0, 1440.0);
  let Some((mut a, _rs)) = on_gpu_tiles(hutton32("misc/squares.rle"), size, 512, Some((545, 300))) else { return };
  open(&mut a, VisId::Lanes);
  let d = lanes_data(&mut a, 0);
  let give = |a: &mut App, d: &vis_set::Decl, v: Value| {
    let s = Section::Panel(PanelId::Vis(VisId::Lanes));
    let row = a.page(s).iter().position(|r| r.name == d.name).expect("in its section");
    a.apply(Command::Setting(ghl_ui::app::SettingCmd::Set(s, row, v)));
  };
  let playing = moves;
  // thirty a second: a dispatch of 16 is over in little more than half a second, where six a second
  // take nearly three
  give(&mut a, &vis_set::SPEED, Value::Num(30.0));
  a.cursor = Some((545 + d.tile_cells.0 as i64, 300));
  let e = lanes_data(&mut a, d.seq);
  assert!(playing(&mut a), "it plays");
  wait(&mut a, Duration::from_secs_f64((e.k as f64 + 1.0) / 30.0 + 0.4), |_, _| false);
  assert!(!playing(&mut a), "and is over");
  give(&mut a, &vis_set::SPEED, Value::Shipped);
  let words = |a: &App| {
    let v = a.visual_draws().into_iter().find(|v| v.id == VisId::Lanes).expect("drawn");
    ghl_ui::compose::vis::lanes::cost_words(1, true, v.own.get(&vis_set::SPEED))
  };
  assert!(words(&a).starts_with("6 generations a second"));
  // while the universe runs the next window is read once this one has played: more of them in a time
  let windows = |a: &mut App| {
    let seq = |a: &App| a.visuals.got.get(&Fetch::Lanes).and_then(|g| g.data.downcast_ref::<LanesData>()).map(|d| d.seq);
    let mut seen = std::collections::BTreeSet::new();
    wait(a, Duration::from_secs(6), |a, _| {
      seen.extend(seq(a));
      false
    });
    seen.len()
  };
  a.apply(Command::act("run.play"));
  give(&mut a, &vis_set::SPEED, Value::Num(30.0));
  let fast = windows(&mut a);
  give(&mut a, &vis_set::SPEED, Value::Num(4.0));
  let slow = windows(&mut a);
  assert!(fast >= 4 && slow <= 3, "{fast} windows in six seconds at thirty a second, {slow} at four");
  a.apply(Command::act("run.play"));
  give(&mut a, &vis_set::SPEED, Value::Shipped);
  // the tint of the lanes that ran, over the cells: on as shipped, and put away
  let (mut h, _rs) = common::e2e::harness(a);
  h.run_steps(2);
  let tinted = |h: &mut common::vis::H| {
    let d = h.state().app.visual_draws().into_iter().find(|v| v.id == VisId::Lanes).expect("drawn");
    common::vis::with_pen(h, |pen| {
      // (as it stands at its third generation)
      if let Some(g) = &d.got {
        pen.now = g.at + 3.5 / 6.0;
      }
      ghl_ui::compose::vis::draw_body(pen, &d);
      pen.quads().iter().filter(|q| (q.color[3] - 0.14).abs() < 0.001).count()
    })
  };
  assert!(tinted(&mut h) > 0);
  give(&mut h.state_mut().app, &vis_set::TINT, Value::Bool(false));
  assert_eq!(tinted(&mut h), 0);
}
