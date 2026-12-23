//! Phase 4, the recursion's memo (ui/spec.html, Visuals: the recursion's memo): what each visual shows
//! against what the engine itself says of its quadtree, its tables and its steps, the two that are drawn
//! over the cells, and their pictures at every step of detail.

mod common;
#[path = "common/faults.rs"]
mod faults;

use std::time::Duration;

use common::{e2e::*, vis::*, *};
use ghl::{inspect::Answer, EngineKind, Rect, NONE};
use ghl_ui::{
  app::{
    overlays::Ov,
    vis_memo::{off_home, NodeData, NodeLog, Square, StepData, StepLog, TableData, COMPUTED, FOUND, FRESH, LIVES, MOVED, SHARED, WINDOW},
    visuals::Fetch,
    App, Command,
  },
  compose::vis::marks::Thing,
  vis::VisId,
};

const MEMO: [VisId; 5] = [VisId::MemoEntry, VisId::MemoTable, VisId::Learning, VisId::Waves, VisId::Floor];

/// The squares of the drawings held on the recursion at generation `at`, steps of 2^3 generations, the cell
/// cursor on the word the drawings show, and `opened` open.
fn on_recursion(at: u64, opened: &[VisId]) -> App {
  let size = vec(1920.0, 1080.0);
  let mut a = App::new(ghl_ui::app::AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, EngineKind::Host);
  if at > 0 {
    a.apply(Command::value("run.step-n", &at.to_string()));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == at).expect("stepped");
  }
  a.cursor = Some((545, 300));
  a.settings.overlays.nodes_level = 4;
  let mut x = 700.0;
  for &v in opened {
    open(&mut a, v);
    let s = v.info().steps[1];
    place(&mut a, v, x, 80.0, s);
    x += s.x + 20.0;
  }
  a
}

/// A visual's data once they are of the generation the universe stands at, and `ready`.
fn data<T: Clone + 'static>(a: &mut App, f: Fetch, ready: impl Fn(&T) -> bool) -> T {
  let what = |a: &App| a.visuals.got.get(&f).and_then(|g| g.data.downcast_ref::<T>()).filter(|d| ready(d)).cloned();
  let r = wait(a, Duration::from_secs(20), |a, _| what(a).is_some());
  assert!(r.is_some(), "{f:?}: {:?}", a.visuals.got.get(&f).map(|g| g.generation));
  what(a).expect("its data")
}

/// The steps of eight generations past the one rehearsed at the start (as long as the last the run took: 64
/// generations at the most), whose windows the memo holds before they are asked for.
const PAST: u64 = 9;

/// `n` steps of eight generations taken one by one, the memo's visuals having each.
fn steps(a: &mut App, n: u64) {
  for _ in 0..n {
    let g = a.session.status().generation + 8;
    a.apply(Command::value("run.step-n", "8"));
    wait(a, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == g).expect("a step");
    if a.visuals.fetching.contains(&Fetch::Step) {
      data::<StepData>(a, Fetch::Step, |d| d.generation == g);
    }
    if a.visuals.fetching.contains(&Fetch::Node) {
      data::<NodeData>(a, Fetch::Node, |d| d.generation == g);
    }
  }
}

/// The same pattern in a universe of its own, on plain cells up to generation `g`.
fn stepped(a: &App, g: u64) -> ghl::Universe {
  let mut u = ghl::Universe::new(a.doc.rule.clone(), ghl::Config::cpu()).unwrap();
  u.load(&ghl::Pattern::load(hutton32("misc/squares.rle")).unwrap().pattern, (0, 0)).unwrap();
  u.hold(Some(EngineKind::HostCells)).unwrap();
  u.step(g);
  u
}
fn read(u: &mut ghl::Universe, r: Rect) -> Vec<u8> {
  let mut out = vec![0u8; (r.w * r.h) as usize];
  u.read_region(r, &mut out);
  out
}

/// spec: vismemo.node
#[test]
fn a_node_is_the_cells_of_its_square_and_its_result_what_a_stepped_universe_has_there() {
  let mut a = on_recursion(2048, &[VisId::MemoEntry]);
  steps(&mut a, PAST);
  let g = 2048 + 8 * PAST;
  // where a larger window was found over the cell, none of the side looked at was asked for: which it was is said
  let d = data::<NodeData>(&mut a, Fetch::Node, |d| d.generation == g);
  let rec = a.session.with(|u| u.step_record().expect("recorded"));
  let over = |q: &&ghl::inspect::Ask, (x, y): (i64, i64)| {
    let n = 1i64 << (q.level - 2);
    (q.x + n..q.x + 3 * n).contains(&x) && (q.y + n..q.y + 3 * n).contains(&y)
  };
  let least = rec.asks.iter().filter(|q| q.answer != Answer::Made && over(q, (545, 300))).map(|q| q.level as u32).min();
  assert!(least > Some(4), "guard: {least:?}");
  assert_eq!((d.asked, d.step.and_then(|s| s.within), d.step.and_then(|s| s.answer)), (None, least, None));
  assert_eq!(d.at, Some((544, 288)), "the quadtree's own square there");
  // the window of 16 cells whose result lay over the cursor's cell, the last of the step's moments
  let some = *rec.asks.iter().filter(|q| q.level == 4 && q.answer == Answer::Computed).max_by_key(|q| q.t).expect("one computed");
  let cell = (some.x + 8, some.y + 8);
  a.cursor = Some(cell);
  let d = data::<NodeData>(&mut a, Fetch::Node, |d| d.cell == Some(cell) && d.asked.is_some());
  let ask = *rec.asks.iter().filter(|q| q.level == 4 && over(q, cell)).max_by_key(|q| q.t).expect("the step asked for one");
  assert_eq!((d.level, d.at, d.id, d.asked), (4, Some((ask.x, ask.y)), ask.id, Some(g - 8 + ask.t)));
  // its cells, and its middle some generations on, as a universe that goes there one after another has them
  let (Square::Cells(now), Square::Cells(after)) = (&d.now, &d.after) else { panic!("cell by cell") };
  assert_eq!(d.gens, 4, "a quarter of its side");
  let mut u = stepped(&a, d.asked.unwrap());
  assert_eq!(*now, read(&mut u, Rect::new(ask.x, ask.y, 16, 16)));
  assert_eq!(d.population, now.iter().filter(|&&c| c != 0).count() as u128);
  u.step(4);
  assert_eq!(*after, read(&mut u, Rect::new(ask.x + 4, ask.y + 4, 8, 8)));
  // its key: the four quarters' IDs, by which the engine finds the same node and the same result
  let (key, result) = (d.key.expect("quarters"), d.result);
  let e = a.session.with(move |u| u.observer().memo_lookup(4, key).poll().flatten()).expect("an entry");
  assert_eq!((e.id, e.result), (d.id, result));
  // the tiles of half its side round it, its own quarters in the middle: each the cells that lie there then
  assert_eq!([5, 6, 9, 10].map(|i| d.around[i]), key);
  let mut u = stepped(&a, d.asked.unwrap());
  let mut told = 0;
  for (k, &id) in d.around.iter().enumerate().filter(|(_, &id)| id != NONE) {
    let c = a.session.with(move |u| u.observer().tile(3, id).poll().flatten()).expect("a base tile");
    let ghl::inspect::Tile::Cells { cells, .. } = c else { panic!("{c:?}") };
    assert_eq!(cells[..], read(&mut u, Rect::new(ask.x + 8 * (k as i64 % 4 - 1), ask.y + 8 * (k as i64 / 4 - 1), 8, 8))[..], "{k}");
    told += 1;
  }
  assert!(told > 8, "guard: {told} of them known");
  let at = d.at;
  // the pointer does not move it, whatever it crosses; the cell cursor does
  a.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(Some(egui::pos2(300.0, 500.0)), true)));
  run_for(&mut a, 0.3);
  assert_eq!(data::<NodeData>(&mut a, Fetch::Node, |_| true).at, at);
  a.cursor = Some(OTHER);
  let other = data::<NodeData>(&mut a, Fetch::Node, |d| d.cell == Some(OTHER));
  let (x, y) = other.at.expect("a place");
  assert!((x..x + 16).contains(&OTHER.0) && (y..y + 16).contains(&OTHER.1), "{:?}", other.at);
  a.cursor = None;
  run_for(&mut a, 0.3);
  assert_eq!(data::<NodeData>(&mut a, Fetch::Node, |_| true).at, other.at, "kept with the cursor put away");
}

/// spec: vismemo.node
/// spec: vis.cross
#[test]
fn what_each_step_had_for_the_node_is_what_its_record_says_and_a_quarter_picked_is_the_node_followed() {
  let mut a = on_recursion(2048, &[VisId::MemoEntry]);
  data::<NodeData>(&mut a, Fetch::Node, |d| d.generation == 2048);
  steps(&mut a, PAST);
  // looked at where the last step computed a window, step after step from there
  let last = |a: &App| a.session.with(|u| u.step_record().expect("recorded"));
  let some = *last(&a).asks.iter().filter(|q| q.level == 4 && q.answer == Answer::Computed).max_by_key(|q| q.t).expect("one computed");
  let cell = (some.x + 8, some.y + 8);
  a.cursor = Some(cell);
  data::<NodeData>(&mut a, Fetch::Node, |d| d.cell == Some(cell));
  let mut recs = vec![last(&a)];
  for _ in 0..24 {
    steps(&mut a, 1);
    recs.push(last(&a));
  }
  let g = a.visuals.got[&Fetch::Node].clone();
  let (d, log) = (g.data.downcast_ref::<NodeData>().unwrap(), g.derived.as_ref().and_then(|l| l.downcast_ref::<NodeLog>()).unwrap());
  assert_eq!(
    log.steps.iter().map(|s| s.step.generation).collect::<Vec<_>>(),
    recs.iter().map(|r| r.generation).collect::<Vec<_>>(),
    "a step an entry, from where it was looked at"
  );
  let mut seen = [0; 3];
  for (s, r) in log.steps.iter().zip(&recs) {
    let over = r.asks.iter().filter(|q| q.level == 4 && (q.x + 4..q.x + 12).contains(&cell.0) && (q.y + 4..q.y + 12).contains(&cell.1)).max_by_key(|q| q.t);
    assert_eq!(s.step.answer, over.map(|q| q.answer), "the step from {}", r.generation);
    if let Some(q) = over {
      assert_eq!((s.id, s.step.times), (q.id, r.asks.iter().filter(|o| o.level == 4 && o.id == q.id).count() as u32));
    }
    seen[match s.step.answer {
      None => 0,
      Some(Answer::Found | Answer::Again) => 1,
      _ => 2,
    }] += 1;
  }
  assert!(seen[1] > 0 && seen[2] > 0, "guard: found in some, computed in others: {seen:?}");
  // a quarter picked: its own node is the one looked at, marked in every place it lies at in view
  let quarter = d.key.unwrap()[3];
  a.pick(Thing::Node(3, quarter));
  let p = data::<NodeData>(&mut a, Fetch::Node, |d| d.level == 3 && d.id == quarter);
  assert_eq!(p.at, None, "looked at by its ID");
  let view = a.placed().view.rect();
  let ids = a.session.with(move |u| u.node_ids(view, 3));
  assert_eq!(p.places.n, Some(ids.iter().filter(|&&i| i == quarter).count() as u64));
  assert!(p.places.at.iter().all(|&(x, y)| ids[((y >> 3) - view.tiles(3).1) as usize * view.tiles(3).2 + ((x >> 3) - view.tiles(3).0) as usize] == quarter));
  assert_eq!(a.cell_marks().iter().filter(|m| m.kind == ghl_ui::app::scene::MarkKind::Picked).count(), p.places.at.len(), "each framed in the viewport");
  // the cursor put on another cell: the node there again
  a.cursor = Some(OTHER);
  data::<NodeData>(&mut a, Fetch::Node, |d| d.cell == Some(OTHER));
  assert_eq!(a.marks.picks.node, None);
}

/// spec: vismemo.table
/// spec: vis.cross
#[test]
fn a_table_is_the_engines_own_slot_by_slot_and_the_nodes_a_step_entered_are_marked() {
  let mut a = on_recursion(2048, &[VisId::MemoTable, VisId::Waves]);
  data::<TableData>(&mut a, Fetch::Table, |d| d.generation == 2048 && d.why.is_none());
  steps(&mut a, PAST);
  let g = a.session.status().generation;
  let d = data::<TableData>(&mut a, Fetch::Table, move |d| d.generation == g && d.step.is_some_and(|s| s.0 + 8 == g));
  let (part, rec) = a.session.with(|u| (u.memo_part(4, 0..u64::MAX, Duration::from_secs(5)).expect("the table"), u.step_record().expect("a step")));
  assert_eq!((d.slots, d.nodes, d.bytes, d.per), (part.slots, part.entries, part.bytes, 1));
  assert_eq!(d.points.len() as u64, part.slots);
  let new = rec.levels.iter().find(|l| l.level == 4).map(|l| l.first_new..l.nodes).expect("the floor's");
  let mut far = [0u64; 4];
  let mut fresh = 0;
  for (i, s) in part.part.iter().enumerate() {
    assert_eq!(d.node_in(i), (s.id != NONE).then_some(s.id), "slot {i}");
    assert_eq!(off_home(d.points[i]), (s.id != NONE).then_some(s.displacement.min(3) as u8));
    let is = s.id != NONE && new.contains(&s.id);
    assert_eq!(d.points[i] & FRESH != 0, is, "slot {i}");
    fresh += is as u64;
    if s.id != NONE {
      far[(s.displacement as usize).min(3)] += 1;
    }
  }
  assert!(fresh > 0, "guard: the step made some nodes of that level");
  assert_eq!(d.fresh, fresh);
  assert_eq!((&d.far[..3], d.far[3..].iter().sum::<u64>()), (&far[..3], far[3]));
  assert_eq!(d.results, part.part.iter().filter(|s| s.id != NONE && s.result != NONE).count() as u64);
  // every level's, as the engine counts them
  let infos = a.session.with(|u| u.level_infos(Duration::from_secs(5)));
  assert_eq!(d.levels.iter().map(|l| (l.level, l.nodes)).collect::<Vec<_>>(), infos.iter().map(|l| (l.level, l.entries)).collect::<Vec<_>>());
  for (l, i) in d.levels.iter().zip(&infos) {
    assert!(l.placed.is_none_or(|p| p == (i.nonempty, i.distinct)), "{l:?} {i:?}");
  }
  // a slot picked is its node: the one Memo entry looks at once it is open
  let (slot, id) = part.part.iter().enumerate().find(|(_, s)| s.id != NONE && s.result != NONE).map(|(i, s)| (i, s.id)).expect("a node with a result");
  a.pick(Thing::Node(4, id));
  open(&mut a, VisId::MemoEntry);
  let n = data::<NodeData>(&mut a, Fetch::Node, |n| n.at.is_none() && n.why.is_none());
  assert_eq!((n.id, n.result), (id, Some(part.part[slot].result)));
}

/// spec: vismemo.level
#[test]
fn the_level_is_one_for_all_of_them_named_with_its_side_and_ends_at_the_base_tile_and_the_root() {
  let mut a = on_recursion(2048, &[VisId::MemoEntry, VisId::MemoTable, VisId::Waves]);
  data::<StepData>(&mut a, Fetch::Step, |d| d.why.is_none());
  data::<TableData>(&mut a, Fetch::Table, |d| d.level == 4 && d.why.is_none());
  keys(&mut a, "f=");
  assert_eq!(a.settings.overlays.nodes_level, 5);
  assert!(said(&a).contains("32 cells a side"), "{}", said(&a));
  data::<TableData>(&mut a, Fetch::Table, |d| d.level == 5);
  assert_eq!(data::<NodeData>(&mut a, Fetch::Node, |d| d.level == 5).cell, Some((545, 300)));
  keys(&mut a, "o");
  keys(&mut a, "n");
  let f = wait(&mut a, Duration::from_secs(10), |_, f| f.layers.iter().any(|l| l.name == "nodes" && l.marks.first().is_some_and(|m| m.rect.w == 32)))
    .expect("the overlay at the same level");
  assert!(a.legend(Ov::Nodes, &f)[0].contains("nodes of 32 cells"), "{:?}", a.legend(Ov::Nodes, &f));
  // down to the base tile, which has no entry of its own, and no further
  keys(&mut a, "f-f-");
  assert_eq!(a.settings.overlays.nodes_level, 3);
  let d = data::<NodeData>(&mut a, Fetch::Node, |d| d.level == 3);
  assert_eq!((d.key, d.result), (None, None), "a base tile of 8 cells: its content is its cells");
  keys(&mut a, "f-");
  assert_eq!(a.settings.overlays.nodes_level, 3);
  assert!(said(&a).contains("the base tile"), "{}", said(&a));
  // up to the root, and no further
  let root = a.session.with(|u| u.level_infos(Duration::ZERO).last().expect("a root").level);
  for _ in 3..root {
    keys(&mut a, "f=");
  }
  assert_eq!(a.settings.overlays.nodes_level, root);
  let d = data::<NodeData>(&mut a, Fetch::Node, move |d| d.level == root);
  let all = a.session.with(|u| u.population());
  assert_eq!(d.population, all, "the root's node is the universe");
  let Square::Live(per, live) = &d.now else { panic!("too large to be drawn cell by cell") };
  assert_eq!((live.len(), live.iter().map(|&v| v as u128).sum::<u128>()), (64 * 64, all));
  let (x, y) = d.at.expect("by its place");
  let (i, r) = live.iter().enumerate().find(|(_, v)| **v > 0).map(|(i, v)| (i as i64, *v)).expect("a square with live cells");
  let rect = Rect::new(x + i % 64 * *per as i64, y + i / 64 * *per as i64, *per, *per);
  assert_eq!(cells(&a, ghl_ui::board::Lock::of(rect)).iter().filter(|&&c| c != 0).count() as u64, r);
  keys(&mut a, "f=");
  assert_eq!(a.settings.overlays.nodes_level, root);
  assert!(said(&a).contains("the root"), "{}", said(&a));
}

/// spec: vismemo.waves
/// spec: vismemo.learning
/// spec: vismemo.floor
#[test]
fn a_step_is_the_engines_own_record_of_it_and_the_run_keeps_every_one() {
  let mut a = on_recursion(2048, &[VisId::Learning, VisId::Waves]);
  // standing: the step it would take, said to be that, and none of the run's
  let d = data::<StepData>(&mut a, Fetch::Step, |d| d.why.is_none());
  assert!(d.rehearsed);
  assert_eq!(d.generation, 2048);
  let words = ghl_ui::compose::vis::memo::foot_words(&a.visuals.got[&Fetch::Step]);
  assert!(words.as_deref().is_some_and(|w| w.starts_with("from generation 2,048 · a step of ") && w.ends_with(" to come")), "{words:?}");
  steps(&mut a, PAST);
  let got = a.visuals.got[&Fetch::Step].clone();
  let d = got.data.downcast_ref::<StepData>().unwrap();
  let rec = a.session.with(|u| u.step_record().expect("recorded"));
  assert_eq!((d.rec.generation, d.rec.step, &d.rec.levels), (rec.generation, rec.step, &rec.levels));
  assert_eq!((d.generation, d.gens(), d.rehearsed), (2048 + 8 * PAST, 8, false));
  // the waves come to what the levels count
  for l in &rec.levels {
    let w = d.waves.iter().filter(|w| w.level == l.level).fold([0; 4], |t, w| [t[0] + w.found, t[1] + w.again, t[2] + w.made, t[3] + w.computed]);
    assert_eq!(w, [l.found, l.again, l.made, l.computed], "level {}", l.level);
  }
  let [asked, found, made, computed] = d.totals();
  assert_eq!(asked, found + made + computed);
  assert_eq!(computed, rec.num_windows() as u64);
  // the windows at the floor: each as a universe that goes there one generation after another has it
  let win = rec.window(0).expect("a window computed");
  let (x, y, t, on) = (win.x, win.y, win.t, win.generations);
  let mut u = stepped(&a, rec.generation + t);
  let before = read(&mut u, Rect::new(x, y, 16, 16));
  u.step(on);
  assert_eq!((win.cells, win.result), (before, read(&mut u, Rect::new(x + 4, y + 4, 8, 8))));
  // the log: a step an entry, with the counts of each
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<StepLog>()).expect("the steps kept");
  assert_eq!(log.steps.iter().map(|s| (s.from, s.generation)).collect::<Vec<_>>(), (0..PAST).map(|k| (2048 + 8 * k, 2056 + 8 * k)).collect::<Vec<_>>());
  let last = log.steps.last().unwrap().sum();
  assert_eq!((last.asked, last.missed, last.computed), (asked, made + computed, computed));
  // back at the start of the run the log begins again
  a.apply(Command::act("run.rewind"));
  wait(&mut a, Duration::from_secs(10), |_, f| f.generation == 0).expect("rewound");
  a.apply(Command::value("run.step-n", "8"));
  wait(&mut a, Duration::from_secs(10), |a, _| a.visuals.step_log.steps.first().is_some_and(|s| s.from == 0)).expect("the first step of the run again");
  assert_eq!(a.visuals.step_log.steps.len(), 1);
}

/// spec: vismemo.tree
#[test]
fn the_nodes_over_the_cells_are_the_engines_ids_and_equal_content_has_one_colour() {
  let mut a = on_recursion(2048, &[]);
  a.apply(Command::Overlay(Ov::Nodes));
  let marks = |a: &mut App, g: u64| {
    let f = wait(a, Duration::from_secs(10), |_, f| f.generation == g && f.layers.iter().any(|l| l.name == "nodes")).expect("the layer");
    f.layers.iter().find(|l| l.name == "nodes").cloned().expect("the layer")
  };
  let l = marks(&mut a, 2048);
  let view = a.session.frame().view.rect();
  let ids = a.session.with(move |u| u.node_ids(view, 4));
  let (tx, ty, nx, _) = view.tiles(4);
  let mut live = std::collections::HashMap::<u64, u64>::new();
  for m in &l.marks {
    let i = ((m.rect.y >> 4) - ty) as usize * nx + ((m.rect.x >> 4) - tx) as usize;
    assert_eq!(ids[i] as u64, m.value);
    let any = cells(&a, ghl_ui::board::Lock::of(m.rect)).iter().any(|&c| c != 0);
    assert_eq!(m.kind & LIVES != 0, any, "{m:?}");
    if any {
      *live.entry(m.value).or_default() += 1;
    }
    if l.marks.len() > 4000 && live.len() > 60 {
      break;
    }
  }
  let all: std::collections::HashMap<u64, u64> = l.marks.iter().filter(|m| m.kind & LIVES != 0).fold(Default::default(), |mut c, m| {
    *c.entry(m.value).or_default() += 1;
    c
  });
  assert!(l.marks.iter().filter(|m| m.kind & LIVES != 0).all(|m| (m.kind & SHARED != 0) == (all[&m.value] > 1)));
  let (distinct, placed) = (all.len(), all.values().sum::<u64>());
  assert!(
    l.text[0].contains(&format!("{} distinct among the {} nodes of 16 cells", ghl_ui::app::values::group(distinct as u64), ghl_ui::app::values::group(placed))),
    "{:?}",
    l.text
  );
  // a step on: those whose ID is another are framed
  a.apply(Command::value("run.step-n", "8"));
  let n = marks(&mut a, 2056);
  let was: std::collections::HashMap<_, _> = l.marks.iter().map(|m| ((m.rect.x, m.rect.y), m.value)).collect();
  let moved = n.marks.iter().filter(|m| m.kind & MOVED != 0).count();
  assert!(moved > 0);
  assert!(n.marks.iter().all(|m| (m.kind & MOVED != 0) == was.get(&(m.rect.x, m.rect.y)).is_some_and(|&w| w != m.value)));
  assert!(n.text[0].contains(&format!("{} changed since generation 2,048", ghl_ui::app::values::group(moved as u64))), "{:?}", n.text);
}

/// spec: vismemo.computed
#[test]
fn what_the_last_step_computed_is_told_over_the_cells_from_what_it_found() {
  let mut a = on_recursion(2048, &[]);
  a.apply(Command::Overlay(Ov::Outcomes));
  let layer = |a: &mut App, g: u64| {
    let f =
      wait(a, Duration::from_secs(10), |_, f| f.layers.iter().any(|l| l.name == "outcomes" && l.data::<StepData>().is_some_and(|d| d.generation == g))).expect("the step's layer");
    f.layers.iter().find(|l| l.name == "outcomes").cloned().expect("the layer")
  };
  layer(&mut a, 2048);
  steps(&mut a, PAST);
  let l = layer(&mut a, 2048 + 8 * PAST);
  let d = l.data::<StepData>().expect("the step");
  let view = a.session.frame().view.rect();
  let (level, map) = d.rec.map(view, 2);
  let (tx, ty, nx, _) = view.tiles(level);
  let mut of = vec![None; map.len()];
  for m in l.marks.iter().filter(|m| m.kind != WINDOW) {
    for y in m.rect.y >> level..(m.rect.y + m.rect.h as i64) >> level {
      for x in m.rect.x >> level..(m.rect.x + m.rect.w as i64) >> level {
        let (i, j) = (x - tx, y - ty);
        if (0..nx as i64).contains(&i) && j >= 0 && (j as usize) < map.len() / nx {
          of[j as usize * nx + i as usize] = Some((m.kind == COMPUTED, m.value));
        }
      }
    }
  }
  // (what was found where nothing lives is empty: the base tiles, 8 cells a side, are the finest that is told of)
  let tiles = a.session.with(move |u| u.node_ids(view, 3));
  let lives = |i: usize| {
    let (x, y) = ((tx + (i % nx) as i64) >> (3 - level), (ty + (i / nx) as i64) >> (3 - level));
    let (x0, y0, n, _) = view.tiles(3);
    !matches!(tiles[(y - y0) as usize * n + (x - x0) as usize], 0 | NONE)
  };
  let want: Vec<_> = map.iter().enumerate().map(|(i, s)| s.answer.filter(|&w| w == Answer::Computed || lives(i)).map(|w| (w == Answer::Computed, s.level as u64))).collect();
  assert_eq!(of, want, "a mark a square, as the engine's record maps them");
  assert!(map.iter().enumerate().any(|(i, s)| s.answer == Some(Answer::Found) && !lives(i)), "guard: empty squares within windows found");
  assert!(l.marks.iter().any(|m| m.kind == COMPUTED) && l.marks.iter().any(|m| m.kind == FOUND), "guard: some of both in view");
  // each window computed framed: its middle, once wherever it was computed again
  let mut windows: Vec<(i64, i64)> = d.rec.asks.iter().filter(|q| q.answer == Answer::Computed).map(|q| (q.x + 4, q.y + 4)).collect();
  windows.sort_unstable();
  windows.dedup();
  windows.retain(|&(x, y)| x + 8 > view.x && x < view.x + view.w as i64 && y + 8 > view.y && y < view.y + view.h as i64);
  let mut framed: Vec<(i64, i64)> = l.marks.iter().filter(|m| m.kind == WINDOW).map(|m| (m.rect.x, m.rect.y)).collect();
  framed.sort_unstable();
  assert_eq!(framed, windows);
  let live = d.area.live();
  assert!(live > 0 && l.text[0].contains(&format!("{:.1} % of the live area computed", 100.0 * d.area.computed as f64 / live as f64)), "{:?}", l.text);
}

/// spec: vismemo.node
/// spec: vismemo.table
/// spec: vismemo.waves
#[test]
fn while_another_engine_holds_the_state_they_are_as_they_were_and_say_who_holds_it() {
  let mut a = on_recursion(2048, &MEMO);
  steps(&mut a, 2);
  data::<TableData>(&mut a, Fetch::Table, |d| d.generation == 2064);
  let was = a.visuals.got.clone();
  hold(&mut a, EngineKind::HostCells);
  a.apply(Command::value("run.step-n", "3"));
  wait(&mut a, Duration::from_secs(10), |a, f| f.generation == 2067 && a.session.status().holder == EngineKind::HostCells).expect("on plain cells");
  let s = data::<StepData>(&mut a, Fetch::Step, |d| d.held.is_some());
  let t = data::<TableData>(&mut a, Fetch::Table, |d| d.held.is_some());
  let n = data::<NodeData>(&mut a, Fetch::Node, |d| d.held.is_some());
  assert_eq!((s.generation, t.generation, n.generation), (2064, 2064, 2064), "of the generation the recursion left them at");
  assert_eq!(t.points, was[&Fetch::Table].data.downcast_ref::<TableData>().unwrap().points);
  assert_eq!(n.id, was[&Fetch::Node].data.downcast_ref::<NodeData>().unwrap().id);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  for v in MEMO {
    let f = foot(&mut h, v);
    assert!(f.contains("2,064") && f.contains("plain cells"), "{}: {f}", v.name());
  }
  // and with the state back, they go on
  let w = h.state_mut();
  hold(&mut w.app, EngineKind::Host);
  steps(&mut w.app, 1);
  assert!(data::<StepData>(&mut w.app, Fetch::Step, |d| d.held.is_none()).generation > 2067);
}

/// Each of the memo's visuals at each of its steps, with nothing out of place in any; its picture kept under
/// `name` where `keep`, else left to be looked at.
fn at_every_step(a: App, name: &str, keep: bool) -> H {
  let (mut h, rs) = harness(a);
  let mut bad = Vec::new();
  for v in MEMO {
    let item = v.item().rsplit('.').next().unwrap();
    for step in 0..4 {
      let w = h.state_mut();
      for o in MEMO {
        w.app.settings.board.panel_mut(vis(o)).shown = if o == v { ghl_ui::board::Shown::Open } else { ghl_ui::board::Shown::Closed };
      }
      if step == 3 {
        w.app.settings.board.panel_mut(vis(v)).shown = ghl_ui::board::Shown::Max;
        w.app.relayout();
      } else {
        place(&mut w.app, v, 700.0, 80.0, v.info().steps[step]);
      }
      h.run_steps(4);
      let d = drawn(&h.state().app, v).expect("drawn");
      assert_eq!(d.step, step, "{}", v.name());
      bad.extend(faults::faults(&mut h, &d, &format!("{name} {item} step {}", step + 1)));
      if step == 0 || step == 3 {
        bad.extend(faults::at_every_size(&mut h, v, &format!("{name}, the data of step {}", step + 1)));
      }
      snapshot_panel(&mut h, &rs, vis(v), &format!("vis_memo_{name}{item}_step{}", step + 1), keep);
    }
  }
  assert!(bad.is_empty(), "{bad:#?}");
  h
}

/// The middle of a window of `2^level` cells the last step asked for, one it had to make where there is one.
fn asked_cell(a: &App, level: u8) -> (i64, i64) {
  let rec = a.session.with(|u| u.step_record().expect("recorded"));
  let of = || rec.asks.iter().filter(|q| q.level == level);
  let q = *of().find(|q| matches!(q.answer, Answer::Made | Answer::Computed)).or(of().next()).expect("a window of that side");
  let half = 1i64 << (level - 1);
  (q.x + half, q.y + half)
}

/// spec: vismemo.node
/// spec: vismemo.table
/// spec: vismemo.learning
/// spec: vismemo.waves
/// spec: vismemo.floor
#[test]
fn the_memos_visuals_at_their_steps() {
  // (in steps of eight from the start: strides cut by the clock leave another memo in every run)
  let mut a = on_recursion(0, &[]);
  a.settings.overlays.nodes_level = 5;
  steps(&mut a, 256);
  for v in MEMO {
    open(&mut a, v);
  }
  data::<StepData>(&mut a, Fetch::Step, |d| d.rehearsed);
  steps(&mut a, 20);
  a.cursor = Some(asked_cell(&a, 5));
  steps(&mut a, 40);
  let g = a.session.status().generation;
  data::<TableData>(&mut a, Fetch::Table, move |d| d.generation == g);
  pin_fetches(&mut a);
  let d = a.visuals.got[&Fetch::Step].data.downcast_ref::<StepData>().unwrap().pinned(2e-5);
  a.visuals.got.get_mut(&Fetch::Step).unwrap().data = std::sync::Arc::new(d);
  at_every_step(a, "", true);
}

/// A pattern of Golly's under its own rule held on the recursion, taken to generation `at` in one go, then so
/// many steps of eight.
fn pattern_on_recursion(path: std::path::PathBuf, at: u64, then: u64) -> App {
  let size = vec(1920.0, 1080.0);
  let mut a = App::new(ghl_ui::app::AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, EngineKind::Host);
  for v in MEMO {
    open(&mut a, v);
  }
  if at > 0 {
    a.apply(Command::value("run.step-n", &at.to_string()));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == at).expect("stepped");
  }
  steps(&mut a, then);
  a
}

/// spec: vismemo.node
/// spec: vismemo.table
/// spec: vismemo.learning
/// spec: vismemo.waves
/// spec: vismemo.floor
#[test]
fn the_hard_cases_have_nothing_out_of_place() {
  let ready = |a: &mut App| {
    data::<TableData>(a, Fetch::Table, |_| true);
    data::<StepData>(a, Fetch::Step, |_| true);
    data::<NodeData>(a, Fetch::Node, |_| true);
    pin_fetches(a);
  };
  // standing at the start of a run: a step to come, no history
  let mut a = on_recursion(0, &MEMO);
  a.settings.overlays.nodes_level = 5;
  ready(&mut a);
  at_every_step(a, "rest_", false);
  // the base tile, which has no entry, and no table of results
  let mut a = on_recursion(2048, &MEMO);
  steps(&mut a, PAST);
  a.settings.overlays.nodes_level = 3;
  data::<NodeData>(&mut a, Fetch::Node, |d| d.level == 3);
  data::<TableData>(&mut a, Fetch::Table, |d| d.level == 3);
  pin_fetches(&mut a);
  let h = at_every_step(a, "base_", false);
  // the root, drawn as squares of many cells; and one of its quarters by its ID
  let mut a = on_recursion(2048, &MEMO);
  steps(&mut a, PAST);
  let root = a.session.with(|u| u.level_infos(Duration::ZERO).last().expect("a root").level);
  a.settings.overlays.nodes_level = root;
  data::<TableData>(&mut a, Fetch::Table, move |d| d.level == root);
  let key = data::<NodeData>(&mut a, Fetch::Node, move |d| d.level == root).key.expect("quarters");
  pin_fetches(&mut a);
  at_every_step(a, "root_", false);
  drop((h, key));
  let mut a = on_recursion(2048, &MEMO);
  steps(&mut a, PAST);
  let id = a.session.with(|u| u.step_record().expect("recorded").asks.iter().rfind(|q| q.level == 5).expect("one of 32").id);
  a.pick(Thing::Node(5, id));
  data::<NodeData>(&mut a, Fetch::Node, |d| d.at.is_none());
  pin_fetches(&mut a);
  at_every_step(a, "picked_", false);
  // plain cells hold the state: as it was, and with nothing read before
  let mut a = on_recursion(2048, &MEMO);
  steps(&mut a, PAST);
  data::<TableData>(&mut a, Fetch::Table, |d| d.generation == 2048 + 8 * PAST);
  hold(&mut a, EngineKind::HostCells);
  a.apply(Command::value("run.step-n", "3"));
  data::<TableData>(&mut a, Fetch::Table, |d| d.held.is_some());
  data::<NodeData>(&mut a, Fetch::Node, |d| d.held.is_some());
  data::<StepData>(&mut a, Fetch::Step, |d| d.held.is_some());
  pin_fetches(&mut a);
  at_every_step(a, "held_", false);
  let mut a = squares_on_cells(&[]);
  for v in MEMO {
    open(&mut a, v);
  }
  ready(&mut a);
  at_every_step(a, "none_", false);
}

/// spec: vismemo.node
/// spec: vismemo.table
/// spec: vismemo.learning
/// spec: vismemo.waves
/// spec: vismemo.floor
#[test]
fn a_rule_of_two_states_a_long_step_and_cells_far_away_have_nothing_out_of_place() {
  // Life: windows of 32 cells at the floor, a plane each
  let mut a = pattern_on_recursion(golly("Life/Methuselahs/iwona.rle"), 64, 24);
  assert_eq!(a.doc.rule.name(), "B3/S23");
  // (its base tile is 16 cells a side, whose windows leap eight generations: a step of eight is computed at
  // the floor in windows of twice that)
  a.settings.overlays.nodes_level = 6;
  a.cursor = Some(asked_cell(&a, 6));
  steps(&mut a, 2);
  data::<TableData>(&mut a, Fetch::Table, |d| d.level == 6 && d.why.is_none());
  let d = data::<StepData>(&mut a, Fetch::Step, |d| d.why.is_none());
  assert_eq!((d.rec.tile, d.floor()), (4, (64, 8)));
  assert!((0..d.rec.num_windows()).all(|i| d.rec.window(i).is_some_and(|w| (w.side, w.generations) == (64, 8))));
  pin_fetches(&mut a);
  at_every_step(a, "life_", false);
  // one step of a million generations: thousands of waves; and a glider far out
  let mut a = pattern_on_recursion(scratch("memo-glider.rle", b"x = 3, y = 3, rule = B3/S23\nbo$2bo$3o!\n"), 0, 0);
  a.settings.overlays.nodes_level = 5;
  for k in [40, 30, 20] {
    let g = a.session.status().generation + (1 << k);
    a.apply(Command::value("run.step-n", &(1u64 << k).to_string()));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == g).expect("stepped");
  }
  let g = a.session.status().generation;
  data::<StepData>(&mut a, Fetch::Step, move |d| d.generation == g || d.rehearsed);
  data::<TableData>(&mut a, Fetch::Table, move |d| d.generation == g);
  let b = a.session.with(|u| u.bounding_box()).expect("the glider");
  assert!(b.x > 1 << 37, "guard: far out: {b:?}");
  a.cursor = Some((b.x + 1, b.y + 1));
  data::<NodeData>(&mut a, Fetch::Node, move |d| d.cell == Some((b.x + 1, b.y + 1)));
  pin_fetches(&mut a);
  at_every_step(a, "far_", false);
}

/// spec: vismemo.tree
/// spec: vismemo.computed
#[test]
fn the_two_over_the_cells_as_they_look() {
  for (v, ov, name) in [(VisId::Quadtree, Ov::Nodes, "vis_memo_tree"), (VisId::Computed, Ov::Outcomes, "vis_memo_computed")] {
    // (in steps of eight from the start: strides cut by the clock leave another memo in every run)
    let mut a = on_recursion(0, &[]);
    steps(&mut a, 256);
    a.cursor = None;
    // opened by its name, as every visual is: its overlay on, with no panel of its own
    open(&mut a, v);
    assert!(a.overlays.on(ov) && a.vis_on(v), "{}", v.name());
    steps(&mut a, PAST);
    let g = a.session.status().generation;
    wait(&mut a, Duration::from_secs(10), move |_, f| {
      f.generation == g && f.layers.iter().any(|l| l.name == ov.layer_name() && (v == VisId::Quadtree || l.data::<StepData>().is_some_and(|d| d.generation == g)))
    })
    .expect("its layer");
    // (the IDs' tints by where each content is first met in view)
    pin_fetches(&mut a);
    a.overlays_changed();
    let seq = a.session.frame().seq;
    wait(&mut a, Duration::from_secs(10), move |_, f| f.seq > seq && f.layers.iter().any(|l| l.name == ov.layer_name())).expect("its layer again");
    let (mut h, rs) = harness(a);
    h.run_steps(4);
    snapshot(&mut h, &rs, name);
  }
}
