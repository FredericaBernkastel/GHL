//! A visual as the paper printed it (ui/spec.html, Visuals, in general; `vis.paper`): drawn from the
//! paper's own logs and universes, marked with the figure, their day and their machine, and live again by
//! the same key.

use crate::common::{self, faults};

use std::time::Duration;

use common::{
  e2e::*,
  vis::{cells, click_at, drawn, foot, hover, keys, open, place, said, shows, squares, until, vis as vis_id, with_pen, word_cells, H, WORD},
  *,
};
use egui::vec2;
use ghl_ui::app::saver::By;
use ghl_ui::{
  app::{
    vis_eng::{CellsData, EventsData},
    vis_lanes::LanesData,
    vis_memo::{NodeData, Square, StepData, TableData},
    vis_paper::figure_of,
    vis_results::RatesNow,
    visuals::Fetch,
    App, AppConfig, Command, Focus, Message, PanelCmd,
  },
  board::PanelId,
  compose::vis::{
    self,
    marks::{Mark, Thing},
  },
  vis::{LutData, ViewData, VisId, WordData},
};

/// Every visual the paper has a figure of, as its pictures are named.
const PRINTED: [(VisId, &str); 24] = [
  (VisId::Network, "network"),
  (VisId::GateRows, "rows"),
  (VisId::Word, "word"),
  (VisId::WireShare, "share"),
  (VisId::Paths, "paths"),
  (VisId::TableLoads, "table"),
  (VisId::Transitions, "transitions"),
  (VisId::Cost, "cost"),
  (VisId::Compilation, "compile"),
  (VisId::MemoEntry, "node"),
  (VisId::MemoTable, "memo"),
  (VisId::Floor, "windows"),
  (VisId::Strips, "strips"),
  (VisId::Selection, "selection"),
  (VisId::Events, "events"),
  (VisId::Lanes, "lanes"),
  (VisId::Film, "film"),
  (VisId::RunLengths, "lengths"),
  (VisId::GpuCost, "gpu_cost"),
  (VisId::Universes, "universes"),
  (VisId::WhyFloor, "why_floor"),
  (VisId::Suite, "suite"),
  (VisId::XlRatio, "xl_ratio"),
  (VisId::XlRate, "xl_rate"),
];

/// A window over the squares at generation 2,048, beside the universe: what is printed is not of it.
fn window(size: egui::Vec2) -> App {
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("run.step-n", "2048"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2048).expect("stepped");
  a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
  a.send_view();
  a
}

/// `v` open, with the focus, and F P pressed: printed, and what it is drawn from there.
fn print(a: &mut App, v: VisId) {
  open(a, v);
  a.focus = Focus::Panel(vis_id(v));
  keys(a, "fp");
  assert!(a.printed(v), "{}: {}", v.name(), said(a));
  printed(a, v);
}

/// Until what `v` is drawn from as printed is there.
fn printed(a: &mut App, v: VisId) {
  wait(a, Duration::from_secs(120), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some() && d.print.as_ref().is_some_and(|p| !p.wait)))
    .unwrap_or_else(|| panic!("{}: what the paper drew it from: {}", v.name(), said(a)));
}

/// `v`'s panel at step `n` of its detail, the last maximized.
fn at_step(a: &mut App, v: VisId, n: usize) {
  if n < 3 {
    place(a, v, 620.0, 120.0, v.info().steps[n]);
  } else {
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
  }
  let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step).unwrap();
  assert_eq!(step, n, "{}: the panel at the step its size fits", v.name());
}

/// spec: vis.paper
/// spec: vis.detail
#[test]
fn every_visual_the_paper_has_a_figure_of_is_printed_at_its_four_steps() {
  let only = std::env::var("ONLY").unwrap_or_default();
  assert_eq!(ghl_ui::vis::ALL.iter().filter(|v| figure_of(v.id).is_some()).count(), PRINTED.len());
  let mut wrong = Vec::new();
  let (mut h, rs) = harness(window(vec2(2560.0, 1440.0)));
  for (v, name) in PRINTED.into_iter().filter(|(_, n)| only.is_empty() || only.split(',').any(|o| o == *n)) {
    print(&mut h.state_mut().app, v);
    for n in 0..4 {
      at_step(&mut h.state_mut().app, v, n);
      // (what plays has played out, and what was said of it is gone)
      run_for(&mut h.state_mut().app, if v == VisId::Lanes && n == 0 { 4.5 } else { 0.3 });
      h.state_mut().app.message = None;
      h.run_steps(3);
      let d = drawn(&h.state().app, v).unwrap();
      wrong.extend(faults::faults(&mut h, &d, &format!("{name} step {}", n + 1)));
      if n == 0 || n == 3 {
        wrong.extend(faults::at_every_size(&mut h, v, &format!("{name}, the data of step {}", n + 1)));
      }
      snapshot_panel(&mut h, &rs, PanelId::Vis(v), &format!("paper_{name}_step{}", n + 1), n >= 2);
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "close")));
  }
  assert_eq!(wrong, Vec::<String>::new());
}

/// The generation of its dispatch Lanes shows in the window as it is rendered, by the pictures of its
/// panel: the dispatch plays there, not only in what the panel is drawn from.
///
/// spec: vis.paper
/// spec: viseng.lanes
#[test]
fn a_dispatch_plays_in_the_window_from_its_first_generation_each_time_it_is_printed() {
  let mut a = window(vec2(1920.0, 1080.0));
  print(&mut a, VisId::Lanes);
  at_step(&mut a, VisId::Lanes, 2);
  let (mut h, rs) = harness(a);
  let plays = |h: &H| {
    let d = drawn(&h.state().app, VisId::Lanes).unwrap();
    vis::plays(&d, h.state().app.now).expect("a dispatch").0
  };
  let picture = |h: &mut H| {
    h.run_steps(2);
    let g = plays(h);
    // (as frames of the window's thread between which egui built nothing: the drawing keeps what it may)
    (g, panel_picture(h, &rs, PanelId::Vis(VisId::Lanes), false))
  };
  // to its end, and it stands there
  run_for(&mut h.state_mut().app, 4.5);
  let (g, end) = picture(&mut h);
  assert_eq!(g, 16);
  run_for(&mut h.state_mut().app, 0.5);
  assert!(picture(&mut h).1 == end, "played out, it stands");
  // live, and printed again: from its first
  let a = &mut h.state_mut().app;
  a.focus = Focus::Panel(vis_id(VisId::Lanes));
  keys(a, "fp");
  assert!(!a.printed(VisId::Lanes));
  keys(a, "fp");
  let mut seen = Vec::new();
  for _ in 0..12 {
    let (g, p) = picture(&mut h);
    if seen.last().is_none_or(|(l, _)| *l != g) {
      seen.push((g, p));
    }
    run_for(&mut h.state_mut().app, 0.2);
  }
  assert!(seen[0].0 <= 3 && seen.len() >= 6, "{:?}", seen.iter().map(|s| s.0).collect::<Vec<_>>());
  assert!(seen.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1), "a picture of its own for each generation: {:?}", seen.iter().map(|s| s.0).collect::<Vec<_>>());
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

/// What `v` is drawn from.
fn data<T: 'static + Clone>(a: &App, v: VisId) -> T {
  drawn(a, v).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<T>().cloned()).unwrap_or_else(|| panic!("{}: its data", v.name()))
}

/// `squares.rle` in a universe of its own at a generation.
fn squares_at(g: u64) -> ghl::Universe {
  let p = ghl_ui::patterns::library_path("misc/squares.rle");
  let o = ghl_ui::patterns::open_under(&p, None, &ghl_ui::patterns::known_folders().1, &Default::default()).unwrap();
  let mut u = ghl::Universe::new(o.rule, ghl::Config::cpu()).unwrap();
  u.load(&o.pattern, (0, 0)).unwrap();
  u.step(g);
  u
}

/// The numbers the paper prints under its figures, counted by the engines again for the visuals.
///
/// spec: vis.paper
#[test]
fn what_is_printed_is_what_the_paper_says_of_it() {
  let mut a = window(vec2(1920.0, 1080.0));
  // Fig. 2: the counter's word holds twelve states, a path each; its 32 loads lie on 25 cache lines, and
  // the pattern, tiled, addresses 2,907 entries on 1,298 lines in 64 generations; 317 gates compute it
  print(&mut a, VisId::Paths);
  let d: WordData = data(&a, VisId::Paths);
  let mut states = d.word().to_vec();
  states.sort_unstable();
  states.dedup();
  assert_eq!((states.len(), d.states), (12, 32));
  assert_eq!(d.net.as_ref().map(|n| (n.rule.as_str(), n.gates.len())), Some(("Hutton32b", 317)));
  // (the word where the pattern has it: read from the file as the program opens it)
  let p = ghl_ui::patterns::library_path("presets/hutton32b_8bit_counter.rle");
  let o = ghl_ui::patterns::open_under(&p, None, &ghl_ui::patterns::known_folders().1, &Default::default()).unwrap();
  let mut u = ghl::Universe::new(o.rule.clone(), ghl::Config::cpu()).unwrap();
  u.load(&o.pattern, (0, 0)).unwrap();
  let row = |u: &ghl::Universe, x: i64, y: i64| {
    let mut c = vec![0; 32];
    u.read_region(ghl::Rect::new(x, y, 32, 1), &mut c);
    c
  };
  assert_eq!(d.word(), row(&u, d.x0, d.y), "at x {}, y {}", d.x0, d.y);
  print(&mut a, VisId::TableLoads);
  let l = drawn(&a, VisId::TableLoads).unwrap().also.expect("the pattern's entries");
  let l = l.data.downcast_ref::<LutData>().unwrap();
  assert_eq!((l.entries.len(), l.lines, l.lut_bytes), (2907, 1298, 1 << 25));
  assert!(l.lines * 64 / 1024 == 81, "81 KB of the table");
  // Fig. 1 (3): the step of eight generations from generation 20,480 asked the memo 1,672 times and found 1,106;
  // 337 windows of 16 cells at the floor were new; the node taken apart was not there; the table of the nodes
  // of 16 cells after it
  let m = &ghl_ui::results::results().memo;
  assert_eq!(m.asked.iter().fold((0, 0, 0), |t, l| (t.0 + l.1 + l.2 + l.3, t.1 + l.1, t.2 + l.3)), (1677, 1106, 337));
  print(&mut a, VisId::Floor);
  let d: StepData = data(&a, VisId::Floor);
  assert_eq!((d.rec.generation, d.gens(), d.rehearsed), (20480, 8, false));
  assert_eq!((d.totals()[3], d.rec.num_windows(), d.floor()), (337, 337, (16, 4)));
  // (its run is made again by the engine as it is now, whose root is larger: up to the windows of 64 cells the
  // step asked for what the figure's did)
  for &(l, found, made, computed) in m.asked.iter().filter(|l| l.0 <= 6) {
    let n = d.rec.levels.iter().find(|n| n.level == l).unwrap();
    assert_eq!((n.found + n.again, n.made, n.computed), (found, made, computed), "level {l}");
    assert!(m.tables.iter().any(|t| t.0 == l && (l > 5 || t.3 == n.nodes as u64)), "level {l}: {} nodes", n.nodes);
  }
  print(&mut a, VisId::MemoEntry);
  let n: NodeData = data(&a, VisId::MemoEntry);
  assert_eq!((n.id, n.key, n.result), (151198, Some([293372, 293383, 293373, 293385]), Some(293402)));
  assert_eq!((n.at, n.asked, n.step.and_then(|s| s.answer)), (Some((376, 168)), Some(20480), Some(ghl::inspect::Answer::Made)), "it was not there yet");
  let (Square::Cells(now), Square::Cells(after)) = (&n.now, &n.after) else { panic!("cell by cell") };
  let mut u = squares_at(20480);
  let cells = |u: &ghl::Universe, x: i64, y: i64, side: u64| {
    let mut c = vec![0; (side * side) as usize];
    u.read_region(ghl::Rect::new(x, y, side, side), &mut c);
    c
  };
  assert_eq!(*now, cells(&u, 376, 168, 32));
  u.step(8);
  assert_eq!(*after, cells(&u, 384, 176, 16));
  print(&mut a, VisId::MemoTable);
  let t: TableData = data(&a, VisId::MemoTable);
  assert_eq!((t.level, t.slots, t.points.len(), t.nodes), (4, 1 << 20, 3840, 293712));
  assert_eq!((format!("{:.2}", t.probes()), t.levels.len(), t.levels.iter().map(|l| l.nodes).sum::<u64>()), ("1.20".into(), 9, 737030));
  let shares = [t.slots - t.nodes, t.far[0], t.far[1], t.far[2], t.far[3]].map(|n| (100.0 * n as f64 / t.slots as f64).round() as u64);
  assert_eq!(shares, [72, 24, 3, 1, 0], "empty, in its home slot, one further, two, three or more");
  // Fig. 1 (2): the word of squares.rle, its cells now and one generation on
  print(&mut a, VisId::Network);
  let d: WordData = data(&a, VisId::Network);
  assert_eq!((d.x0, d.y, d.generation), (533, 320, 20480));
  assert_eq!(d.word(), [9, 25, 13, 9, 9, 9, 9, 9, 25, 13, 25, 9, 25, 0, 10, 11, 0, 12, 0, 9, 9, 27, 9, 12, 13, 25, 12, 9, 13, 25, 17, 4]);
  let next: Vec<u8> = (0..32).map(|i| ghl_ui::app::vis_table::next_of(&d, i)).collect();
  assert_eq!(next, [9, 25, 9, 13, 9, 9, 9, 9, 30, 9, 31, 9, 25, 0, 10, 11, 0, 12, 0, 9, 9, 25, 13, 12, 9, 26, 12, 9, 9, 26, 17, 8]);
  assert_eq!(d.word().iter().zip(&next).filter(|(a, b)| a != b).count(), 12);
  // Fig. 1 (4): a dispatch of sixteen generations: 3,430 lanes ran, 602 were skipped, 1,088 lay outside the
  // band; and the tile it writes back is the host's own
  print(&mut a, VisId::Lanes);
  let d: LanesData = data(&a, VisId::Lanes);
  let sum = |v: &[u32]| v.iter().sum::<u32>();
  assert_eq!((d.tile, d.k, sum(&d.ran), sum(&d.skipped), d.k * (d.nw * d.wh()) as u32 - sum(&d.band)), ((25, 52), 16, 3430, 602, 1088));
  assert_eq!(d.differs, Some(0));
  // Fig. 3: JvN29's 102 transitions, and its network on every one of 29⁵ neighbourhoods
  print(&mut a, VisId::Transitions);
  let t = drawn(&a, VisId::Transitions).unwrap().taken.expect("its table");
  assert_eq!((t.table.as_ref().unwrap().rows.len(), t.table.as_ref().unwrap().states, t.of_a_cell()), (102, 29, false));
  print(&mut a, VisId::WireShare);
  every_neighbourhood(&data(&a, VisId::WireShare));
  // Fig. 4: the one tile near the soup still stepped, six of its strips, four of them changed; the turmite's
  // eight cells a generation in a grid of 47,089, 524,285 evaluations in all, 2,875 cells left behind
  print(&mut a, VisId::Selection);
  let d: CellsData = data(&a, VisId::Selection);
  let r = d.sel.as_ref().unwrap().rect;
  let (_, tile) = d.tile_at(r.x, r.y).expect("its tile is held");
  let (stepped, changed) = tile.stepped.unwrap();
  assert_eq!((d.generation, r.w, r.h, (stepped & 0xFFFF).count_ones(), changed.count_ones()), (4096, 64, 64, 6, 4));
  print(&mut a, VisId::Events);
  let d: EventsData = data(&a, VisId::Events);
  let g = d.grid.unwrap();
  assert_eq!((d.generation, d.n, g.w * g.h, d.population), (65_536, Some(8), 47_089, Some(2875)));
  let run = drawn(&a, VisId::Events).unwrap().got.unwrap().derived.unwrap();
  let run = run.downcast_ref::<ghl_ui::app::vis_eng::RunLog>().unwrap();
  assert_eq!(run.points.last().unwrap().work.since(&run.points[0].work).events, 524_285);
  assert_eq!(run.points[0].grid.or(run.points[1].grid), Some(289), "as large as it began");
  // Fig. 1 (5): the floor
  print(&mut a, VisId::WhyFloor);
  let d: RatesNow = data(&a, VisId::WhyFloor);
  assert!(!d.cal.rates.measured, "the paper's machine's, and not this one's");
  assert_eq!(d.floor.iter().find(|f| f.memoized).map(|f| f.window), Some(16));
}

/// The network's shares over every neighbourhood, against the rule's table: each input is one as often as
/// its state's bit is, each output as often as the state the table gives has it.
fn every_neighbourhood(d: &ViewData) {
  let rule = ghl::Rule::named("JvN29").unwrap();
  let n = d.net.as_ref().unwrap();
  assert_eq!((d.w, d.every, n.gates.len(), n.depth()), (29usize.pow(5), true, 128, 38));
  assert_eq!([1u8, 2, 3, 0].map(|op| n.gates.iter().filter(|g| g.0 == op).count()), [52, 35, 25, 16], "AND, OR, XOR, NOT");
  for (s, name) in n.names[..n.n_in].iter().enumerate() {
    let k: u32 = name[1..].parse().unwrap();
    let of = (0..29u32).filter(|v| v >> k & 1 == 1).count() * 29usize.pow(4);
    assert_eq!(d.counts[s] as usize, of, "{name}");
  }
  let mut want = [0u64; 5];
  let mut cells = [0u8; 5];
  for i in 0..29usize.pow(5) {
    let mut r = i;
    for c in &mut cells {
      *c = (r % 29) as u8;
      r /= 29;
    }
    let v = rule.next(&cells);
    want.iter_mut().enumerate().for_each(|(k, w)| *w += (v >> k & 1) as u64);
  }
  assert_eq!(n.out.iter().map(|&o| d.counts[o]).collect::<Vec<_>>(), want, "the planes of the next state");
}

/// The generation the program's universe is at does not touch what is printed; the same key brings the live
/// visual back, at the generation the universe has come to.
///
/// spec: vis.paper
#[test]
fn the_same_key_brings_the_live_one_back() {
  let mut a = squares(&[VisId::Word]);
  a.focus = Focus::Panel(vis_id(VisId::Word));
  assert_eq!(shows(&a, VisId::Word), Some(WORD));
  let sentence = |a: &App| {
    assert!(matches!(&a.message, Some(Message::Note(..))), "{:?}", a.message);
    a.said()
  };
  keys(&mut a, "fp");
  assert_eq!(sentence(&a), "Word as printed: the paper's Fig. 2, above. The same command brings the live one back (F P).");
  printed(&mut a, VisId::Word);
  let before: WordData = data(&a, VisId::Word);
  let d = drawn(&a, VisId::Word).unwrap();
  let p = d.print.clone().unwrap();
  assert_eq!((p.figure, p.of.as_str()), ("Fig. 2, above", "hutton32b_8bit_counter.rle, as it is loaded"));
  // (the counter's rule is another than the squares': its own colours and its own icons)
  let s = p.states.expect("its own states");
  assert!(s.icons.is_some_and(|i| i.any()));
  assert_eq!(s.palette.as_slice(), ghl_ui::app::colours::Palettes::default().of(&ghl::Rule::named("Hutton32b").unwrap()).as_slice());
  // nothing of the universe is fetched for it, and it stays as the universe runs
  assert!(!a.visuals.fetching.contains(&Fetch::Word), "{:?}", a.visuals.fetching);
  for _ in 0..3 {
    a.apply(Command::act("run.step"));
  }
  wait(&mut a, Duration::from_secs(20), |_, f| f.generation == 2051).expect("stepped");
  let after: WordData = data(&a, VisId::Word);
  assert_eq!((after.word(), after.x0, after.generation), (before.word(), before.x0, 0));
  // back
  keys(&mut a, "fp");
  assert_eq!(sentence(&a), "Word is live again.");
  until(&mut a, VisId::Word, WORD);
  assert!(drawn(&a, VisId::Word).unwrap().print.is_none());
  assert_eq!(word_cells(&a, VisId::Word), cells(&a, WORD), "the universe's word at generation 2,051");
}

/// spec: vis.paper
#[test]
fn a_visual_the_paper_has_not_no_visual_and_two_without_the_focus_are_refused() {
  let refusal = |a: &App| match &a.message {
    Some(Message::Refusal(r)) => (r.asked(), r.stopped(), r.next()),
    m => panic!("{m:?}"),
  };
  let mut a = squares(&[]);
  keys(&mut a, "fp");
  assert_eq!(refusal(&a).1, "no visual is open");
  // the only one open, without the focus
  open(&mut a, VisId::BitPlanes);
  a.focus = Focus::Universe;
  keys(&mut a, "fp");
  let r = refusal(&a);
  assert_eq!((r.0.as_str(), r.1.as_str()), ("Bit-planes: not shown as printed", "the paper has no figure of it"));
  assert!(!a.printed(VisId::BitPlanes) && a.print_marks().is_empty());
  // two, and neither has the focus
  open(&mut a, VisId::Suite);
  a.focus = Focus::Universe;
  keys(&mut a, "fp");
  assert_eq!(refusal(&a).1, "2 visuals are open, and none has the focus");
  // the one refused names those of the open ones the paper has
  a.focus = Focus::Panel(vis_id(VisId::BitPlanes));
  keys(&mut a, "fp");
  assert!(refusal(&a).2.contains("Suite"), "{:?}", refusal(&a));
  // every visual is either in the paper or says so
  for v in ghl_ui::vis::ALL.iter().map(|v| v.id) {
    a.settings.board.panel_mut(vis_id(v)).paper = false;
    assert_eq!(a.toggle_paper(v), figure_of(v).is_some(), "{}", v.name());
    a.settings.board.panel_mut(vis_id(v)).paper = false;
  }
}

/// The mark in the head says the figure, and a click on it brings the live one back; what is printed takes
/// no lock, and neither its cells nor the cursor's are marked in one another.
///
/// spec: vis.paper
/// spec: vis.hover
/// spec: vis.cross
#[test]
fn a_printed_visual_is_marked_reads_its_own_cells_and_takes_neither_a_lock_nor_a_pick() {
  let mut a = squares(&[VisId::Word, VisId::Paths]);
  a.focus = Focus::Panel(vis_id(VisId::Word));
  keys(&mut a, "fp");
  printed(&mut a, VisId::Word);
  let (mut h, _) = harness(a);
  h.run_steps(2);
  assert!(has(&h, "As the paper printed it, Fig. 2, above: bring the live one back (Word)"));
  assert!(!has(&h, "Lock (Word)"), "no padlock there");
  let foot = foot(&mut h, VisId::Word);
  assert!(foot.contains("the paper's Fig. 2, above") && foot.contains("a count, the same on any machine"), "{foot}");
  // its first live cell, read where it lies in the paper's pattern
  let d: WordData = data(&h.state().app, VisId::Word);
  let i = d.word().iter().position(|&s| s != 0).unwrap();
  let marks = marks_of(&mut h, VisId::Word);
  let thing = Thing::Cell(d.x0 + i as i64, d.y);
  let m = marks.iter().find(|m| m.thing == Some(thing)).expect("its mark").clone();
  hover(&mut h, m.rect.center());
  let read = h.state().app.marks.read.clone().expect("read");
  assert_eq!(read.mark.reading, m.reading);
  assert!(m.reading.text().contains(&format!("x {}, y {}", d.x0 + i as i64, d.y)), "{:?}", m.reading);
  // no cell of the universe is lit for it, and it is not picked
  assert_eq!(drawn(&h.state().app, VisId::Paths).unwrap().lit, None);
  let cursor = h.state().app.cursor;
  click_at(&mut h, m.rect.center());
  let app = &h.state().app;
  assert_eq!(app.cursor, cursor);
  assert!(said(app).contains("it lies in the paper's universe, not in the one on screen"), "{}", said(app));
  // the cells picked in the live one are not marked in it
  assert_eq!(drawn(app, VisId::Word).unwrap().picks.cells, None);
  // no lock
  let a = &mut h.state_mut().app;
  a.focus = Focus::Panel(vis_id(VisId::Word));
  keys(a, "pk");
  assert!(said(a).contains("it is drawn as the paper printed it, and follows nothing"), "{}", said(a));
  assert_eq!(a.lock_of(VisId::Word), None);
  // the mark clicked: live, and the padlock back
  h.run_steps(1);
  click(&mut h, "As the paper printed it, Fig. 2, above: bring the live one back (Word)");
  h.run_steps(2);
  assert!(!h.state().app.printed(VisId::Word));
  let a = &mut h.state_mut().app;
  until(a, VisId::Word, WORD);
}

/// A case of the paper's plots is picked in the printed one as in the live one: the cases are the paper's.
///
/// spec: vis.paper
/// spec: visres.case
#[test]
fn a_case_of_a_printed_plot_is_picked_in_both() {
  let mut a = squares(&[]);
  for (k, v) in [VisId::XlRatio, VisId::Suite].into_iter().enumerate() {
    open(&mut a, v);
    place(&mut a, v, 100.0 + 800.0 * k as f32, 80.0, vec2(780.0, 560.0));
  }
  a.focus = Focus::Panel(vis_id(VisId::Suite));
  keys(&mut a, "fp");
  printed(&mut a, VisId::Suite);
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::XlRatio).is_some_and(|d| d.got.is_some())).expect("its data");
  let (mut h, _) = harness(a);
  h.run_steps(2);
  let marks = marks_of(&mut h, VisId::Suite);
  let of = |m: &&Mark| matches!(m.thing, Some(Thing::Case(_)));
  assert_eq!(marks.iter().filter(of).count(), 112, "a mark for each of its cases' two runs");
  let alone = |p: egui::Pos2| marks.iter().filter(|m| m.rect.center().distance(p) < 5.0).count() == 1;
  let m = marks.iter().filter(of).find(|m| alone(m.rect.center())).expect("a mark no other lies on").clone();
  click_at(&mut h, m.rect.center());
  let app = &h.state().app;
  assert!(app.picks().has(m.thing.unwrap()), "{:?}: {}", app.picks(), said(app));
  assert!([VisId::Suite, VisId::XlRatio].iter().all(|&v| drawn(app, v).unwrap().picks.has(m.thing.unwrap())));
}

/// Kept on a board and with the settings, printed as it was; the screensaver's visuals are of its own
/// universes.
///
/// spec: vis.paper
/// spec: vis.boards
#[test]
fn a_board_keeps_what_is_printed_and_the_screensaver_prints_nothing() {
  let mut a = squares(&[VisId::Word, VisId::Paths]);
  assert!(a.toggle_paper(VisId::Word));
  printed(&mut a, VisId::Word);
  a.keep_board(7);
  a.toggle_paper(VisId::Word);
  assert!(!a.printed(VisId::Word));
  keys(&mut a, "f7");
  assert_eq!([VisId::Word, VisId::Paths].map(|v| a.printed(v)), [true, false], "brought back as it was kept");
  let back = common::reopened(&a.settings);
  let mut b = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: a.size, engines: ghl::Config::cpu(), settings: back, ..Default::default() });
  printed(&mut b, VisId::Word);
  // (the counter's rule is the one running: the running rule's icons serve)
  assert!(drawn(&b, VisId::Word).unwrap().print.unwrap().states.is_none());
  // the screensaver
  a.start_saver(By::Hand);
  assert!(!a.printed(VisId::Word));
  assert!(!a.toggle_paper(VisId::Paths) && said(&a).contains("the screensaver plays"), "{}", said(&a));
  a.stop_saver();
  assert!(a.printed(VisId::Word), "and it is as it was after it");
}

/// Every point of a printed chart reads: Golly's time and the race's on the CPU alone beside the engines'
/// (Fig. 6), the strips of both runs in every generation drawn (Fig. 4).
///
/// spec: vis.paper
/// spec: vis.hover
#[test]
fn every_point_the_paper_adds_reads_its_own_numbers() {
  let mut a = window(vec2(2560.0, 1440.0));
  print(&mut a, VisId::RunLengths);
  at_step(&mut a, VisId::RunLengths, 2);
  let (mut h, _) = harness(a);
  h.run_steps(2);
  let marks = marks_of(&mut h, VisId::RunLengths);
  let race = &ghl_ui::results::results().race;
  let find = |name: &str| marks.iter().filter(|m| m.reading.name == name).collect::<Vec<_>>();
  for r in &race.rows {
    let g = ghl_ui::app::values::group(r.0);
    let t = vis::race::time_words;
    let golly = match r.1 {
      Some(s) => find(&format!("Golly on {g} generations")).into_iter().map(|m| (m.reading.value.clone(), t(s))).collect::<Vec<_>>(),
      None => find(&format!("Golly on {g} generations: it was stopped there")).into_iter().map(|m| (m.reading.value.clone(), format!("over {}", t(race.golly_limit)))).collect(),
    };
    assert!(golly.len() == 1 && golly[0].0 == golly[0].1, "{g}: {golly:?}");
    let alone = find(&format!("the race on the CPU alone, {g} generations"));
    assert!(alone.len() == 1 && alone[0].reading.value == t(r.4 .0) && alone[0].reading.against.as_ref().unwrap().contains(r.4 .1.name()), "{alone:?}");
    for (who, s) in [("the recursion", r.5), ("plain cells", r.6), ("GPU tiles", r.7), ("the race", r.3 .0)] {
      let who = who.trim_start_matches("the ").to_string();
      let of: Vec<&Mark> = marks.iter().filter(|m| m.reading.name.ends_with(&format!("{who} on {g} generations"))).collect();
      assert!(of.len() == 1 && of[0].reading.value == t(s), "{who}, {g}: {of:?}");
    }
  }
  // the strips
  let a = &mut h.state_mut().app;
  a.apply(Command::Panel(PanelCmd::Button(vis_id(VisId::RunLengths), "close")));
  print(a, VisId::Strips);
  at_step(a, VisId::Strips, 1);
  h.run_steps(2);
  let marks = marks_of(&mut h, VisId::Strips);
  let runs = &ghl_ui::results::paper_runs().strips;
  for (r, name) in runs.iter().zip(["soup:256:1 under Life", "squares.rle under Hutton32"]) {
    // (the first generations, a column of the chart each)
    for g in [1usize, 2, 4] {
      let of = marks.iter().find(|m| m.reading.name == format!("{name}, generation {g}")).unwrap_or_else(|| panic!("{name}, {g}"));
      assert_eq!(
        (of.reading.value.as_str(), of.reading.against.as_deref()),
        (format!("{} strips stepped", ghl_ui::app::values::group(r.of[g - 1][0] as u64)).as_str(), Some(format!("in {} tiles", r.of[g - 1][2]).as_str()))
      );
    }
    // the last column: the mean of its generations, and between what they lie
    let of: Vec<&Mark> = marks.iter().filter(|m| m.reading.name.starts_with(&format!("{name}, the mean of generations ")) && m.reading.name.ends_with("to 65,536")).collect();
    assert_eq!(of.len(), 1, "{of:?}");
    let from: usize = of[0].reading.name.split(" generations ").nth(1).unwrap().split(' ').next().unwrap().replace(',', "").parse().unwrap();
    let part: Vec<u64> = r.of[from - 1..].iter().map(|v| v[0] as u64).collect();
    let mean = part.iter().sum::<u64>() as f64 / part.len() as f64;
    assert_eq!(of[0].reading.value, format!("{mean:.1} strips stepped a generation"));
    assert_eq!(of[0].reading.against.as_deref(), Some(format!("the least of them {}, the most {}", part.iter().min().unwrap(), part.iter().max().unwrap()).as_str()));
  }
}
