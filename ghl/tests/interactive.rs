//! What a front end does to a universe, against a plain run: single generations, strides that
//! stay with one engine, runs within a time budget, edits made where the state is, reads from
//! whatever holds it, kept states and rewinds, interrupts. Every script ends in the state that
//! the recursion alone reaches by the same generations and edits. No timing is asserted here
//! (`tests/latency.rs` does that).

use std::{path::PathBuf, time::Duration};

use ghl::{Config, EngineKind, Grid, Pattern, Rect, Regime, Rule, Universe};


/// A generator of the scripts: the same on every run.
struct Rng(u64);

impl Rng {
  fn next(&mut self) -> u64 {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    self.0
  }
  fn below(&mut self, n: u64) -> u64 {
    self.next() % n
  }
}

fn soup(w: usize, h: usize, states: u32, density: u64, seed: u64) -> Grid {
  let mut g = Grid::new(w, h);
  let mut r = Rng(seed | 1);
  for c in g.cells.iter_mut() {
    *c = if r.below(100) < density { 1 + r.below(states as u64 - 1) as u8 } else { 0 };
  }
  g
}

/// The universe's race records are whole: numbered in order, every held race with its contenders
/// (a duel two or more, the king first where it ran), every winner among them or the king.
fn records_are_whole(u: &Universe, name: &str) -> Vec<ghl::RaceRecord> {
  let records = u.race_records(None);
  for w in records.windows(2) {
    assert!(w[0].seq < w[1].seq && w[0].at <= w[1].at, "{name}: records in order: {:?}", w);
  }
  for r in &records {
    assert!(!r.contenders.is_empty() && (!r.duel || r.contenders.len() >= 2), "{name}: {r:?}");
    assert!(r.held || (!r.duel && r.winner.is_none_or(|w| w == r.king)), "{name}: a race not held leaves the king: {r:?}");
    if r.contenders.iter().any(|c| c.engine == r.king) {
      assert_eq!(r.contenders[0].engine, r.king, "{name}: the king first: {r:?}");
    }
    if let Some(w) = r.winner {
      assert!(w == r.king || r.contenders.iter().any(|c| c.engine == w), "{name}: the winner took part: {r:?}");
    }
  }
  if let Some(last) = records.last() {
    assert!(u.race_records(Some(last.seq)).is_empty());
    assert_eq!(u.race_records(Some(last.seq - 1)).len(), 1);
  }
  // the races counted are those recorded, held or not held as each record says (all of them
  // while the log has not dropped its first)
  let races = u.races();
  assert_eq!(races.held + races.not_held, records.last().map_or(0, |r| r.seq), "{name}: every race recorded is counted: {races:?}");
  if records.first().is_none_or(|r| r.seq == 1) {
    let held = records.iter().filter(|r| r.held).count() as u64;
    assert_eq!((races.held, races.not_held), (held, records.len() as u64 - held), "{name}: the races counted are those recorded: {races:?}");
  }
  records
}

fn patterns() -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/patterns")
}

/// WireWorld as a table of its own wording: a rule without a gate network, stepped by events.
fn wireworld() -> Rule {
  let text = "@RULE WireWorldT\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\nvar b={0,1,2,3}\nvar c={0,1,2,3}\nvar d={0,1,2,3}\nvar e={0,1,2,3}\nvar f={0,1,2,3}\nvar g={0,1,2,3}\nvar h={0,2,3}\nvar i={0,2,3}\nvar j={0,2,3}\nvar k={0,2,3}\nvar l={0,2,3}\nvar m={0,2,3}\nvar n={0,2,3}\n1,a,b,c,d,e,f,g,h,2\n2,a,b,c,d,e,f,g,h,3\n3,1,h,i,j,k,l,m,n,1\n3,1,1,i,j,k,l,m,n,1\n";
  Rule::from_rule_text(text, "WireWorldT", "rule").unwrap()
}

/// Life as a rule tree: no table network, no tiles.
fn life_tree() -> Rule {
  let tree = ghl::rule::RuleTree::from_fn(2, 8, &mut |v: &[u8]| {
    let n: u8 = v[..8].iter().sum();
    (n == 3 || (v[8] == 1 && n == 2)) as u8
  });
  Rule::from_tree("LifeTree", tree, None).unwrap()
}

fn rules() -> Vec<(Rule, Grid)> {
  let mut out = vec![
    (Rule::named("B3/S23").unwrap(), soup(150, 90, 2, 35, 11)),
    (Rule::named("B36/S23").unwrap(), soup(70, 200, 2, 30, 12)),
    // an alternating rule: odd generations follow another rule
    (Rule::named("B03/S23").unwrap(), soup(90, 70, 2, 30, 13)),
    (Rule::named("Hutton32b").unwrap(), soup(80, 60, 32, 20, 14)),
    (wireworld(), soup(60, 50, 4, 60, 15)),
    (life_tree(), soup(64, 64, 2, 35, 16)),
  ];
  // a circuit that computes: mostly quiet, a few signals
  let counter = patterns().join("presets/hutton32b_8bit_counter.rle");
  if let Ok(text) = std::fs::read_to_string(counter) {
    let (g, _) = ghl::io::read_rle(&text).unwrap();
    out.push((Rule::named("Hutton32b").unwrap(), g));
  }
  out
}

/// The same viewport from both universes, and the same generation.
fn same_view(u: &Universe, v: &Universe, rect: Rect, what: &str) {
  assert_eq!(u.generation(), v.generation(), "{what}: generation");
  let n = rect.area() as usize;
  let (mut a, mut b) = (vec![0u8; n], vec![0u8; n]);
  u.read_region(rect, &mut a);
  v.read_region(rect, &mut b);
  if a != b {
    let bad = a.iter().zip(&b).position(|(x, y)| x != y).unwrap();
    panic!("{what}: generation {}: cell ({}, {}) reads {} where the plain run has {} (the state is held by {:?})", u.generation(), rect.x + (bad as u64 % rect.w) as i64, rect.y + (bad as u64 / rect.w) as i64, a[bad], b[bad], u.holder());
  }
}

/// A script of a front end's calls on `u`, mirrored on `v` by plain steps of the recursion.
#[expect(clippy::too_many_arguments, reason = "the two universes, the pattern in them, and how long a script of which seed")]
fn script(u: &mut Universe, v: &mut Universe, states: u32, origin: (i64, i64), size: (i64, i64), ops: usize, seed: u64, name: &str) {
  let mut r = Rng(seed);
  let view = |r: &mut Rng| Rect::new(origin.0 - 40 + r.below(60) as i64, origin.1 - 40 + r.below(60) as i64, 90 + r.below(size.0 as u64) , 70 + r.below(size.1 as u64));
  for i in 0..ops {
    let what = match r.below(10) {
      0 | 1 => {
        u.step(1);
        v.step(1);
        "step(1)".to_string()
      }
      2 => {
        let n = 1 + r.below(200);
        let at = u.generation();
        let rep = u.advance(n);
        // (a universe at rest leaps to the end of the count within a budget, and stands there)
        let ended = rep.end && u.generation() == ghl::END;
        assert!(!rep.interrupted && (rep.generations == n || ended), "{name}: advance({n}) from {at}: {rep:?}");
        v.step(n);
        format!("advance({n})")
      }
      3 | 4 => {
        let n = 1u64 << (6 + r.below(4));
        u.advance(n);
        v.step(n);
        format!("advance({n})")
      }
      5 => {
        let n = 1 + r.below(90);
        u.step(n);
        v.step(n);
        format!("step({n})")
      }
      6 => {
        let rep = u.step_for(Duration::from_micros(150 + r.below(400)));
        v.step(rep.generations);
        format!("step_for: {} generations", rep.generations)
      }
      _ => {
        // an edit: a few cells in and around the pattern, some set and some cleared
        let n = 1 + r.below(6) as usize;
        let cells: Vec<((i64, i64), u8)> = (0..n).map(|_| ((origin.0 - 8 + r.below(size.0 as u64 + 16) as i64, origin.1 - 8 + r.below(size.1 as u64 + 16) as i64), r.below(states as u64) as u8)).collect();
        u.set_cells(&cells);
        v.set_cells(&cells);
        format!("edit of {n} cells")
      }
    };
    same_view(u, v, view(&mut r), &format!("{name}, call {i} ({what})"));
    if i % 16 == 15 {
      assert_eq!(u.population(), v.population(), "{name}, call {i}: population");
      assert_eq!(u.population_tracked(), v.population(), "{name}, call {i}: tracked population");
      assert_eq!(u.bounding_box(), v.bounding_box(), "{name}, call {i}: bounding box");
    }
  }
  assert_eq!(u.fingerprint(), v.fingerprint(), "{name}: the final state");
}

fn reference(rule: &Rule) -> Universe {
  Universe::new(rule.clone(), Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() }).unwrap()
}

/// Steps, strides, budgets, edits and reads in every order, on every kind of rule.
#[test]
fn a_front_ends_calls_equal_a_plain_run() {
  for (k, (rule, g)) in rules().into_iter().enumerate() {
    let t = std::time::Instant::now();
    for (seed, origin) in [(0x9E37_79B9_7F4A_7C15u64, (0i64, 0i64)), (0xD1B5_4A32_D192_ED03, (-37, 1000))] {
      let mut u = Universe::new(rule.clone(), Config { detect_cycles: false, ..Config::default() }).unwrap();
      let mut v = reference(&rule);
      u.load(&Pattern::Cells(g.clone()), origin).unwrap();
      v.load(&Pattern::Cells(g.clone()), origin).unwrap();
      let name = format!("{} (pattern {k})", rule.name());
      script(&mut u, &mut v, rule.states(), origin, (g.w as i64, g.h as i64), 120, seed ^ k as u64, &name);
    }
    eprintln!("{} (pattern {k}): two scripts in {:.1} s", rule.name(), t.elapsed().as_secs_f64());
  }
}

/// The same with the GPU's active tiles in the duels: a stride may leave the state on the GPU,
/// where the next stride finds it and a read or an edit takes it from.
#[cfg(feature = "gpu")]
#[test]
fn a_front_ends_calls_equal_a_plain_run_with_the_gpu() {
  if ghl::GpuContext::new().is_err() {
    eprintln!("no GPU, skipping");
    return;
  }
  for (k, (rule, g)) in [(Rule::named("B3/S23").unwrap(), soup(300, 260, 2, 35, 21)), (Rule::named("Hutton32b").unwrap(), soup(200, 180, 32, 25, 22))].into_iter().enumerate() {
    let mut u = Universe::new(rule.clone(), Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }).unwrap();
    let mut v = reference(&rule);
    u.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
    v.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
    // long strides first, so that the GPU gets to win a duel and to be stayed with
    for n in [4096u64, 4096, 2048, 4096] {
      u.advance(n);
      v.step(n);
      same_view(&u, &v, Rect::new(-50, -60, 400, 380), &format!("{}: advance({n})", rule.name()));
    }
    script(&mut u, &mut v, rule.states(), (5, -3), (g.w as i64, g.h as i64), 60, 0xA076_1D64_78BD_642F ^ k as u64, &format!("{} with the GPU", rule.name()));
  }
}

/// The engine stayed with is raced again while the run goes on, the GPU from its own grid: the
/// host takes a copy, everybody runs from the same state, and the state is right whoever wins
/// and wherever it then lies.
#[cfg(feature = "gpu")]
#[test]
fn the_engine_stayed_with_is_raced_again() {
  if ghl::GpuContext::new().is_err() {
    eprintln!("no GPU, skipping");
    return;
  }
  for (rule, g) in [(Rule::named("B3/S23").unwrap(), soup(600, 520, 2, 35, 51)), (Rule::named("Hutton32b").unwrap(), soup(300, 280, 32, 25, 52))] {
    let mut u = Universe::new(rule.clone(), Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }).unwrap();
    let mut v = reference(&rule);
    u.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
    v.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
    let (mut from_gpu, mut stayed, mut races) = (0u32, 0u32, 0u64);
    for i in 0..30usize {
      // (a grid that outgrew what a run of strides keeps on the GPU, 16 MiB, is given back to the
      // host instead: the gliders of a soup make it so within a few thousand generations)
      let words = u.gpu_tiles().map_or(0, |t| (t.w / 32 + 2) * (t.h + 2) * rule.planes() as u64);
      let outgrown = words > 4 << 20;
      let before = u.races();
      let on_gpu = u.holder() == EngineKind::GpuSharedTile && !outgrown;
      let again = i % 3 == 2;
      if again {
        u.race_again();
      }
      let n = [1024u64, 4096, 256, 2048, 64][i % 5];
      let rep = u.advance(n);
      assert!(!rep.interrupted && rep.generations == n);
      v.step(n);
      same_view(&u, &v, Rect::new(-80, -90, 760, 700), &format!("{}: stride {i} of {n}{}", rule.name(), if again { ", raced again" } else { "" }));
      if again {
        races += 1;
        from_gpu += on_gpu as u32;
        stayed += (on_gpu && u.holder() == EngineKind::GpuSharedTile) as u32;
      }
      // (races are held without being asked for as well: strides of another length, an engine
      // nobody stays with; a race asked for after an edit is a first duel again, and counts as none)
      let now = u.races();
      assert!(now.from_gpu >= from_gpu as u64, "{}: the GPU is raced from its own grid: {now:?} after {from_gpu} such races asked for (stride {i}: a grid of {words} words before it, {before:?})", rule.name());
      if i % 7 == 6 {
        // an edit takes the state to the host, whoever held it
        let cells = [((20 + i as i64, 30), 1u8), ((21 + i as i64, 31), 0)];
        u.set_cells(&cells);
        v.set_cells(&cells);
      }
    }
    assert_eq!(u.population(), v.population(), "{}: population", rule.name());
    assert_eq!(u.fingerprint(), v.fingerprint(), "{}: the final state", rule.name());
    assert!(u.races().held >= 4, "{}: races were held: {:?}", rule.name(), u.races());
    eprintln!("{}: {races} races asked for, {:?}; after {stayed} of those from its grid the GPU held the state still", rule.name(), u.races());
  }
}

/// Plain cells hold a state whose quadtree is not made within the pause (a table's base tiles
/// are 2×2 cells: 490,000 cells take tens of milliseconds): the GPU takes the state from them as
/// they hold it, and the race is held without the recursion. Then single generations again: the
/// GPU is raced in those as well, from its own grid.
#[cfg(feature = "gpu")]
#[test]
fn the_gpu_joins_a_race_without_the_quadtree() {
  if ghl::GpuContext::new().is_err() {
    eprintln!("no GPU, skipping");
    return;
  }
  let rule = wireworld();
  let g = soup(700, 700, 4, 60, 71);
  let mut u = Universe::new(rule.clone(), Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }).unwrap();
  let mut v = reference(&rule);
  u.load(&Pattern::Cells(g.clone()), (-11, 7)).unwrap();
  v.load(&Pattern::Cells(g.clone()), (-11, 7)).unwrap();
  // single generations: plain cells take the state
  for _ in 0..3 {
    u.advance(1);
  }
  v.step(3);
  assert_eq!(u.holder(), EngineKind::HostCells);
  u.set_race_pause(Duration::from_millis(4));
  let view = Rect::new(-60, -40, 800, 790);
  // strides that can hold a duel, with nobody stayed with and the state with plain cells; then
  // single generations with the state wherever the duels left it, each one raced
  for (i, n) in [256u64, 256, 64, 1, 1, 1, 256, 3, 64].into_iter().enumerate() {
    if n < 64 {
      // (the events take the GPU's 300,000 live cells in some 12 ms: a pause for that)
      u.set_race_pause(Duration::from_millis(60));
      u.race_soon();
    }
    let rep = u.advance(n);
    assert!(!rep.interrupted && rep.generations == n, "call {i}: a stride of {n} ran {} generations", rep.generations);
    v.step(n);
    same_view(&u, &v, view, &format!("call {i}: advance({n})"));
  }
  let races = u.races();
  eprintln!("{races:?}; the state is held by {:?}", u.holder());
  assert!(races.held >= 1, "plain cells and the GPU raced without the quadtree: {races:?}");
  assert_eq!(u.population(), v.population());
  assert_eq!(u.fingerprint(), v.fingerprint(), "the final state");
}

/// The Gosper glider gun: a gun that the recursion runs in leaps, and gliders that plain cells
/// follow cell by cell.
fn glider_gun() -> Grid {
  let text = "x = 36, y = 9, rule = B3/S23\n24bo$22bobo$12b2o6b2o12b2o$11bo3bo4b2o12b2o$2o8bo5bo3b2o$2o8bo3bob2o4bobo$10bo5bo7bo$11bo3bo$12b2o!\n";
  ghl::io::read_rle(text).unwrap().0
}

/// The most a race's own work may hold a stride up here: a few dozen times the slice it keeps to
/// (the tests here run side by side, and a thread waits for a core now and then), an order below
/// what a state's way through a stride cost before (hundreds of milliseconds on the larger of
/// these universes). `tests/latency.rs`, run alone, holds it to twice the slice.
fn hold_bound() -> Duration {
  ghl::RACE_SLICE * 50
}

/// Strides of `strides` in turn on `u`, the same generations by plain steps on `v`, the view
/// compared after every one, until `done(u)` or `seconds` are over. Returns the strides run.
fn strides_until(u: &mut Universe, v: &mut Universe, view: Rect, strides: &[u64], seconds: f64, name: &str, done: &mut dyn FnMut(&mut Universe) -> bool) -> usize {
  let t = std::time::Instant::now();
  let mut i = 0;
  while t.elapsed().as_secs_f64() < seconds {
    let n = strides[i % strides.len()];
    let rep = u.advance(n);
    assert!(!rep.interrupted && rep.generations == n, "{name}: stride {i} of {n} ran {} generations", rep.generations);
    v.step(n);
    same_view(u, v, view, &format!("{name}: stride {i} of {n} (the state held by {:?}, {:?})", u.holder(), u.races()));
    i += 1;
    if done(u) {
      break;
    }
  }
  i
}

/// A race of the engine stayed with is a chase: it runs on, stride after stride, while the others
/// take the state of one generation in the background and run after it; one that stands at the
/// generation a stride ended at, faster, takes its place, and one that does not is dropped. Every
/// stride ends in the state of the plain run whoever holds it, and the chase's own work holds no
/// stride up for longer than its slice. Plain cells are chased by the recursion here: on a gun
/// it takes their place, on soups it does not (one of them alternates, one has no gate network).
#[test]
fn a_chase_ends_in_the_exact_state() {
  let cases = [
    (Rule::named("B3/S23").unwrap(), glider_gun(), "a glider gun"),
    (Rule::named("B3/S23").unwrap(), soup(600, 520, 2, 35, 81), "a soup of Life"),
    (Rule::named("B03/S23").unwrap(), soup(90, 70, 2, 30, 82), "a soup of an alternating rule"),
    (wireworld(), soup(200, 180, 4, 60, 83), "a soup of WireWorld, by events"),
  ];
  for (rule, g, name) in cases {
    let mut u = Universe::new(rule.clone(), Config { detect_cycles: false, ..Config::cpu() }).unwrap();
    let mut v = reference(&rule);
    u.load(&Pattern::Cells(g.clone()), (3, -5)).unwrap();
    v.load(&Pattern::Cells(g.clone()), (3, -5)).unwrap();
    // single generations: plain cells take the state, nobody is stayed with (an even number: the
    // recursion runs an alternating rule from even generations)
    for _ in 0..4 {
      u.advance(1);
    }
    v.step(4);
    assert_eq!(u.holder(), EngineKind::HostCells, "{name}");
    // strides of a duel's length and longer: plain cells, which hold the state, are stayed with
    // and chased at once
    let first = if name == "a glider gun" { 1024 } else { 64 };
    u.advance(first);
    v.step(first);
    // (a challenger may have taken their place at the end of that stride already)
    assert!(u.chasing() || u.races().chased >= 1, "{name}: a chase began");
    let view = Rect::new(-60, -70, g.w as u64 + 140, g.h as u64 + 130);
    // (the gun at strides where the recursion's leaps tell: at a few hundred generations the two
    // are of one pace, and nobody takes the other's place)
    let strides: &[u64] = if name == "a glider gun" { &[1024, 4096, 2048] } else { &[256, 64, 512, 128] };
    let mut n = strides_until(&mut u, &mut v, view, strides, 8.0, name, &mut |u| !u.chasing());
    // (the challenger's thread runs below the others' priority: on a machine busy with the tests
    // beside this one it may not have taken the state in time, and the race is asked for again)
    for _ in 0..3 {
      if u.races().chased >= 1 {
        break;
      }
      u.race_soon();
      n += strides_until(&mut u, &mut v, view, strides, 8.0, name, &mut |u| !u.chasing() && u.races().chased >= 1);
    }
    let races = u.races();
    eprintln!("{name}: after {n} strides {races:?}, the state held by {:?}", u.holder());
    assert!(!u.chasing() && races.chased >= 1, "{name}: the chase ended: {races:?}");
    assert!(races.longest_hold <= hold_bound(), "{name}: a chase held a stride up for {:?}", races.longest_hold);
    let records = records_are_whole(&u, name);
    assert!(records.iter().any(|r| !r.duel && r.held && r.king == EngineKind::HostCells), "{name}: the chase of plain cells is recorded: {records:#?}");
    if name == "a glider gun" {
      // (the challenger runs on what the others leave over: on a machine busy with the tests
      // beside this one it may be dropped once; the next race is asked for)
      for _ in 0..2 {
        if u.holder() == EngineKind::Host {
          break;
        }
        let before = u.races().chased;
        u.race_soon();
        strides_until(&mut u, &mut v, view, strides, 6.0, name, &mut |u| !u.chasing() && u.races().chased > before);
      }
      let races = u.races();
      assert!(races.changed >= 1 && u.holder() == EngineKind::Host, "{name}: the recursion took the place of plain cells: {races:?}");
    }
    assert_eq!(u.population(), v.population(), "{name}: population");
    assert_eq!(u.fingerprint(), v.fingerprint(), "{name}: the final state");
  }
}

/// Frames of a front end at full speed on the counter: plain cells, stayed with at the strides
/// that fit a frame, are as fast as the recursion at those strides, and are chased for the
/// recursion's long strides, in which it leaps ahead of them (sixteen times their stride, four
/// times as far again while it is not faster, once more as far where it landed faster); a stride
/// is made to end where it stands, and it takes their place there. Every frame shows the plain
/// run's state at the frame's generation, and no frame is held up by the chase beyond its bound.
#[test]
fn the_recursion_leaps_ahead_of_plain_cells() {
  let Ok(text) = std::fs::read_to_string(patterns().join("presets/hutton32b_8bit_counter.rle")) else { return };
  let (g, _) = ghl::io::read_rle(&text).unwrap();
  let rule = Rule::named("Hutton32b").unwrap();
  let mut u = Universe::new(rule.clone(), Config { detect_cycles: false, ..Config::cpu() }).unwrap();
  let mut v = reference(&rule);
  u.load(&Pattern::Cells(g.clone()), (3, -5)).unwrap();
  v.load(&Pattern::Cells(g.clone()), (3, -5)).unwrap();
  // single generations: plain cells take the state
  for _ in 0..4 {
    u.advance(1);
  }
  v.step(4);
  assert_eq!(u.holder(), EngineKind::HostCells);
  let view = Rect::new(-20, -20, g.w as u64 + 40, g.h as u64 + 40);
  let t = std::time::Instant::now();
  let mut frames = 0;
  // (the first chase for the long strides comes a quarter of a second after plain cells were
  // chosen, the next ones twice as long after each one the recursion did not win; a machine busy
  // with the tests beside this one may make it lose a few)
  while t.elapsed().as_secs_f64() < 20.0 && u.races().leapt == 0 {
    let g0 = u.generation();
    let rep = u.step_within(Duration::from_millis(2), 1 << 24);
    assert_eq!(rep.generation, g0 + rep.generations, "frame {frames}");
    v.step(rep.generations);
    same_view(&u, &v, view, &format!("frame {frames} (generation {}, the state held by {:?}, {:?})", u.generation(), u.holder(), u.races()));
    frames += 1;
  }
  let races = u.races();
  eprintln!("after {frames} frames, generation {}: {races:?}, the state held by {:?}", u.generation(), u.holder());
  assert!(races.leapt >= 1 && u.holder() == EngineKind::Host, "the recursion leapt ahead of plain cells and took their place: {races:?}");
  assert!(races.longest_hold <= hold_bound(), "a chase held a stride up for {:?}", races.longest_hold);
  // the record of that race: the recursion won it from a copy of plain cells, further on than they
  let records = records_are_whole(&u, "the counter");
  let won = records.iter().rev().find(|r| !r.duel && r.winner == Some(EngineKind::Host)).unwrap_or_else(|| panic!("the recursion's win is recorded: {records:#?}"));
  assert_eq!((won.king, won.contenders.len()), (EngineKind::HostCells, 2), "{won:?}");
  let (king, x) = (won.contenders[0], won.contenders[1]);
  assert!(x.engine == EngineKind::Host && x.generations >= king.generations && x.generations > 0 && x.ran > Duration::ZERO, "{won:?}");
  assert!(won.why.starts_with("won"), "{won:?}");
  // and runs on from there, its strides growing
  for _ in 0..20 {
    let rep = u.step_within(Duration::from_millis(2), 1 << 24);
    v.step(rep.generations);
  }
  same_view(&u, &v, view, "after the recursion's own strides");
  assert_eq!(u.population(), v.population(), "population");
  assert_eq!(u.fingerprint(), v.fingerprint(), "the final state");
}

/// The same with the GPU: the GPU and the recursion chase plain cells, and later whoever holds the
/// state is chased in turn (the GPU from its own grid, read back while it runs on).
#[cfg(feature = "gpu")]
#[test]
fn a_chase_with_the_gpu_ends_in_the_exact_state() {
  // (one device for the whole test: a device made and dropped at once now and then takes the
  // driver's own threads down with it on a busy machine)
  let Ok(ctx) = ghl::GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  for (rule, g) in [(Rule::named("B3/S23").unwrap(), soup(700, 600, 2, 35, 91)), (Rule::named("Hutton32b").unwrap(), soup(300, 280, 32, 25, 92)), (Rule::named("B3/S23").unwrap(), glider_gun())] {
    let name = format!("{} ({}x{})", rule.name(), g.w, g.h);
    let mut u = Universe::with_gpu(rule.clone(), Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }, ctx.clone()).unwrap();
    let mut v = reference(&rule);
    u.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
    v.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
    for _ in 0..3 {
      u.advance(1);
    }
    v.step(3);
    let view = Rect::new(-80, -90, g.w as u64 + 160, g.h as u64 + 180);
    // the first chase is of plain cells; then whoever won is chased in turn, asked for at once
    let mut held = Vec::new();
    for round in 0..3 {
      let before = u.races().chased;
      held.push(u.holder());
      u.race_soon();
      let n = strides_until(&mut u, &mut v, view, &[1024, 256, 64, 2048], 6.0, &name, &mut |u| !u.chasing() && u.races().chased > before);
      eprintln!("{name}, round {round}: {n} strides, {:?}, the state held by {:?}", u.races(), u.holder());
    }
    let races = u.races();
    eprintln!("{name}: held by {held:?} before the three rounds; {races:?}");
    assert!(races.chased >= 2, "{name}: chases were held: {races:?}");
    assert!(races.longest_hold <= hold_bound(), "{name}: a chase held a stride up for {:?}", races.longest_hold);
    assert_eq!(u.population(), v.population(), "{name}: population");
    assert_eq!(u.fingerprint(), v.fingerprint(), "{name}: the final state");
  }
}

/// A chase cut short: by an edit (whoever holds the state takes it; the challengers stop and
/// their engines come back holding nothing), by a rewind, by a read of the quadtree while the
/// recursion chases, and by a run of `step`. The state goes on as the plain run's.
#[test]
fn a_chase_cut_short_ends_cleanly() {
  for (rule, g) in [(Rule::named("B3/S23").unwrap(), soup(400, 380, 2, 35, 101)), (Rule::named("Hutton32b").unwrap(), soup(200, 180, 32, 25, 102)), (wireworld(), soup(150, 150, 4, 60, 103))] {
    let name = rule.name().to_string();
    let mut u = Universe::new(rule.clone(), Config { detect_cycles: false, ..Config::cpu() }).unwrap();
    let mut v = reference(&rule);
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    v.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    let (su, sv) = (u.snapshot(), v.snapshot());
    let view = Rect::new(-40, -40, g.w as u64 + 80, g.h as u64 + 80);
    for (round, cut) in ["an edit", "a rewind", "a read of the quadtree", "a step", "an edit at once"].into_iter().enumerate() {
      // plain cells hold the state, nobody is stayed with: the next long stride is chased
      for _ in 0..2 {
        u.advance(1);
        v.step(1);
      }
      u.advance(256);
      v.step(256);
      // (asked for: the engine stayed with is raced again once the last race rested as long as
      // it took, and the engines of one cut short are back)
      let before = u.races().chased;
      u.race_soon();
      strides_until(&mut u, &mut v, view, &[256], 6.0, &name, &mut |u| u.chasing() || u.races().chased > before);
      assert!(u.chasing() || u.races().chased > before, "{name}, round {round}: a chase began");
      // a few strides into it (the challengers are taking the state, or running), except once
      if cut != "an edit at once" {
        strides_until(&mut u, &mut v, view, &[64, 128], 0.05, &name, &mut |_| false);
      }
      let chasing = u.chasing();
      match cut {
        "an edit" | "an edit at once" => {
          let cells = [((10 + round as i64, 12), 1u8), ((11 + round as i64, 13), 1), ((12, 14 + round as i64), 0)];
          u.set_cells(&cells);
          v.set_cells(&cells);
        }
        "a rewind" => {
          u.restore(&su).unwrap();
          v.restore(&sv).unwrap();
        }
        "a read of the quadtree" => {
          let rect = Rect::new(0, 0, 256, 256);
          assert_eq!(u.node_ids(rect, 6).len(), v.node_ids(rect, 6).len());
        }
        _ => {
          u.step(100);
          v.step(100);
        }
      }
      if cut != "a read of the quadtree" {
        assert!(!u.chasing(), "{name}, round {round}: {cut} ended the chase");
      }
      same_view(&u, &v, view, &format!("{name}, round {round}: after {cut}{}", if chasing { " in a chase" } else { "" }));
      strides_until(&mut u, &mut v, view, &[64, 1, 256], 0.3, &name, &mut |_| false);
      assert_eq!(u.fingerprint(), v.fingerprint(), "{name}, round {round}: after {cut}");
      eprintln!("{name}: {cut}{}; {:?}", if chasing { " cut a chase short" } else { " came after the chase" }, u.races());
    }
  }
}

// Live cells per block against a count of the cells read, from the tiles and from the quadtree.
#[test]
fn coverage_counts_the_cells_of_every_block() {
  for (rule, g) in rules() {
    let mut u = Universe::new(rule.clone(), Config { detect_cycles: false, ..Config::default() }).unwrap();
    u.load(&Pattern::Cells(g.clone()), (-70, 33)).unwrap();
    for round in 0..2 {
      // first from the quadtree, then from what a few generations leave the state in
      if round == 1 {
        u.step(3);
      }
      for level in [0u32, 1, 2, 3, 5, 6, 7, 9] {
        let (bx0, by0, nx, ny) = ((-200i64) >> level, (-150i64) >> level, (600usize >> level) + 2, (500usize >> level) + 2);
        let mut got = vec![0u32; nx * ny];
        u.coverage(bx0, by0, level, nx, ny, &mut got);
        let rect = Rect::new(bx0 << level, by0 << level, (nx as u64) << level, (ny as u64) << level);
        let mut cells = vec![0u8; rect.area() as usize];
        u.read_region(rect, &mut cells);
        let mut want = vec![0u32; nx * ny];
        for (i, &c) in cells.iter().enumerate() {
          if c != 0 {
            let (x, y) = (i % rect.w as usize, i / rect.w as usize);
            want[(y >> level) * nx + (x >> level)] += 1;
          }
        }
        assert_eq!(got, want, "{}: blocks of 2^{level} cells, state held by {:?}", rule.name(), u.holder());
      }
    }
  }
}

/// A kept state comes back cell for cell after runs, edits and reclaims; several are kept at once.
#[test]
fn kept_states_come_back() {
  for (rule, g) in rules() {
    // a memory limit that makes the recursion reclaim again and again
    let mut u = Universe::new(rule.clone(), Config { host_memory_limit: 6 << 20, detect_cycles: false, ..Config::default() }).unwrap();
    u.load(&Pattern::Cells(g.clone()), (3, 3)).unwrap();
    let start = (u.fingerprint(), u.generation());
    let s0 = u.snapshot();
    u.advance(700);
    u.set_cells(&[((10, 10), 1), ((11, 10), 1), ((12, 11), 1)]);
    let mid = (u.fingerprint(), u.generation());
    let s1 = u.snapshot();
    assert_eq!(s1.generation, 700);
    // (a B0 soup fills the plane at the speed of light: shorter runs for it)
    let (rounds, len) = if rule.alternates() { (3, 1u64 << 8) } else { (6, 1 << 12) };
    for _ in 0..rounds {
      u.step(len);
      u.step(1);
    }
    u.restore(&s0).unwrap();
    assert_eq!((u.fingerprint(), u.generation()), start, "{}: the first kept state", rule.name());
    u.advance(300);
    u.restore(&s1).unwrap();
    assert_eq!((u.fingerprint(), u.generation()), mid, "{}: the second kept state", rule.name());
    // a run from a kept state is the run it was
    let mut v = reference(&rule);
    v.load(&Pattern::Cells(g.clone()), (3, 3)).unwrap();
    v.step(700);
    v.set_cells(&[((10, 10), 1), ((11, 10), 1), ((12, 11), 1)]);
    v.step(1000);
    u.advance(1000);
    assert_eq!(u.fingerprint(), v.fingerprint(), "{}: a run from a kept state", rule.name());
    u.release(s1);
    assert!(u.restore(&s1).is_err(), "a released state is gone");
    u.restore(&s0).unwrap();
    assert_eq!((u.fingerprint(), u.generation()), start);
  }
}

/// Windows the recursion brute-forced so far: the misses at its floor, the level above the base
/// tile.
fn brute_forced(u: &mut Universe) -> u64 {
  u.with_host(|e, _| e.levels[e.a + 1].stats.misses)
}

/// What the recursion learned is there after a rewind, and after single generations between two
/// long runs: nothing below the step is computed a second time.
#[test]
fn a_rewind_and_single_steps_keep_the_memo() {
  let path = patterns().join("presets/hutton32b_8bit_counter.rle");
  let Ok(text) = std::fs::read_to_string(path) else { return };
  let (g, _) = ghl::io::read_rle(&text).unwrap();
  let rule = Rule::named("Hutton32b").unwrap();
  let mut u = Universe::new(rule, Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() }).unwrap();
  u.load(&Pattern::Cells(g), (0, 0)).unwrap();
  let start = u.snapshot();
  for _ in 0..4 {
    u.advance(1024);
  }
  let learned = brute_forced(&mut u);
  assert!(learned > 1000, "the first run learns: {learned} windows");
  let end = u.fingerprint();
  // the same run again: every window is found
  u.restore(&start).unwrap();
  for _ in 0..4 {
    u.advance(1024);
  }
  assert_eq!(u.fingerprint(), end);
  assert_eq!(brute_forced(&mut u), learned, "a rewind keeps the memo");
  // single generations in between ask for slow results, which are computed once
  u.restore(&start).unwrap();
  for _ in 0..3 {
    u.step(1);
  }
  let after_singles = brute_forced(&mut u);
  u.restore(&start).unwrap();
  for _ in 0..4 {
    u.advance(1024);
  }
  assert_eq!(u.fingerprint(), end);
  assert_eq!(brute_forced(&mut u), after_singles, "long steps after single generations find their results");
  // and the single generations find theirs
  u.restore(&start).unwrap();
  for _ in 0..3 {
    u.step(1);
  }
  assert_eq!(brute_forced(&mut u), after_singles, "single generations after long steps find their results");
}

/// An interrupt ends a step that would run for hours; the universe is at a generation it reached
/// by whole steps, in the state a plain run has there, and goes on from it.
#[test]
fn an_interrupt_ends_a_step() {
  for (rule, g, only) in [
    (Rule::named("B3/S23").unwrap(), soup(1500, 1500, 2, 35, 31), None),
    (Rule::named("B3/S23").unwrap(), soup(600, 600, 2, 35, 32), Some(Regime::HostRecursion)),
    (Rule::named("B3/S23").unwrap(), soup(600, 600, 2, 35, 33), Some(Regime::PlainCells)),
    (wireworld(), soup(300, 300, 4, 60, 34), None),
  ] {
    let mut u = Universe::new(rule.clone(), Config { regime: only, detect_cycles: false, ..Config::cpu() }).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    let flag = u.interrupt();
    let raiser = std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(60));
      flag.raise();
    });
    let t = std::time::Instant::now();
    let rep = u.step(1 << 40);
    let took = t.elapsed();
    raiser.join().unwrap();
    assert!(rep.interrupted && rep.generations < 1 << 40, "{}: the step was cut short", rule.name());
    assert!(took < Duration::from_secs(20), "{}: the interrupt was seen after {took:?}", rule.name());
    assert_eq!(u.generation(), rep.generations);
    assert!(!u.interrupt().is_raised(), "the flag is down when the call returns");
    let mut v = reference(&rule);
    v.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    v.step(rep.generations);
    assert_eq!(u.fingerprint(), v.fingerprint(), "{} ({only:?}): the state after an interrupt at generation {}", rule.name(), rep.generations);
    // and it goes on
    u.advance(100);
    v.step(100);
    assert_eq!(u.fingerprint(), v.fingerprint(), "{} ({only:?}): a run after an interrupt", rule.name());
  }
}

/// An interrupt ends a step within which the memo was reclaimed (a memory limit far below what
/// the step creates): the nodes were renumbered meanwhile, and the universe is still in the state
/// of the generation it stands at, and goes on from it. (The universe has run before: the nodes of
/// its state are not the memo's first, which a reclaim leaves their numbers.)
#[test]
fn an_interrupt_after_a_reclaim_within_the_step_keeps_the_state() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(1000, 1000, 2, 35, 51);
  let (mut reclaims, mut interrupted) = (0, 0);
  for ms in [15, 30, 60, 120, 240, 480] {
    let mut u = Universe::new(rule.clone(), Config { regime: Some(Regime::HostRecursion), detect_cycles: false, host_memory_limit: 8 << 20, ..Config::cpu() }).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.advance(200);
    let flag = u.interrupt();
    let raiser = std::thread::spawn(move || {
      std::thread::sleep(Duration::from_millis(ms));
      flag.raise();
    });
    let rep = u.step(1 << 30);
    raiser.join().unwrap();
    // (a soup that settled is stepped to the end in less than the longer waits: the memo keeps
    // the results of its upper levels through a reclaim)
    assert!(rep.interrupted || rep.generations == 1 << 30, "after {ms} ms: the step was cut short, or ran to its end");
    interrupted += rep.interrupted as u32;
    assert_eq!(u.generation(), 200 + rep.generations);
    let mut v = reference(&rule);
    v.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    v.step(200 + rep.generations);
    assert_eq!(u.fingerprint(), v.fingerprint(), "after {ms} ms: the state after an interrupt at generation {}", u.generation());
    if rep.interrupted {
      reclaims += u.stats().reclaims;
    }
    u.advance(100);
    v.step(100);
    assert_eq!(u.fingerprint(), v.fingerprint(), "after {ms} ms: a run after an interrupt");
  }
  assert!(interrupted >= 3 && reclaims > 0, "{interrupted} steps were interrupted, after {reclaims} reclaims");
}

/// Duels interrupted at any moment, before either side made a generation among them, are counted
/// as they are recorded: held, undecided where nobody ran a generation, and the state is the one
/// a plain run has at the generation reached.
#[test]
fn interrupted_duels_are_counted_as_recorded() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(2000, 2000, 2, 35, 61);
  let mut u = Universe::new(rule.clone(), Config { detect_cycles: false, ..Config::cpu() }).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  let mut cut = 0u32;
  for i in 0..48u64 {
    let wait = Duration::from_micros([200, 500, 1000, 2000, 4000, 8000][i as usize % 6]);
    u.race_again();
    let flag = u.interrupt();
    let raiser = std::thread::spawn(move || {
      std::thread::sleep(wait);
      flag.raise();
    });
    let rep = u.advance(1 << 12);
    raiser.join().unwrap();
    cut += rep.interrupted as u32;
    records_are_whole(&u, &format!("round {i}, interrupt after {wait:?}"));
  }
  let undecided = u.race_records(None).iter().filter(|r| r.duel && r.winner.is_none()).count() as u32;
  let mut v = reference(&rule);
  v.load(&Pattern::Cells(g), (0, 0)).unwrap();
  v.step(u.generation());
  assert_eq!(u.fingerprint(), v.fingerprint(), "the state after the interrupted duels, at generation {}", u.generation());
  eprintln!("{cut} of 48 strides interrupted, {undecided} duels undecided; {:?}", u.races());
  assert!(cut > 0, "some strides were interrupted");
}

/// A race asked for is held in the next call of a run within a time budget, as it is in a stride,
/// whoever holds the state (the recursion, at home between the calls or in flight across them, plain
/// cells, the GPU), and decided; the calls' reports have every generation, those a flight landed
/// before it came home for the race among them; the state is a plain run's.
#[test]
fn a_race_asked_for_is_held_in_a_run_within_a_budget() {
  let counter = std::fs::read_to_string(patterns().join("presets/hutton32b_8bit_counter.rle")).unwrap();
  let counter = (Rule::named("Hutton32b").unwrap(), ghl::io::read_rle(&counter).unwrap().0);
  let life = (Rule::named("B3/S23").unwrap(), soup(700, 600, 2, 35, 81));
  // (an alternating rule: the recursion flies from even generations alone; what it makes of a soup
  // fills the plane at a cell a generation, so that its steps are few)
  let b0 = (Rule::named("B03/S23").unwrap(), soup(60, 50, 2, 30, 82));
  let cpu = Config { detect_cycles: false, ..Config::cpu() };
  let mut cases = vec![("the counter", &counter, cpu.clone(), Some(EngineKind::Host)), ("a soup", &life, cpu.clone(), Some(EngineKind::HostCells)), ("a soup of B0", &b0, cpu, None)];
  #[cfg(feature = "gpu")]
  if ghl::GpuContext::new().is_ok() {
    let gpu = Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() };
    cases.extend([("the counter, with the GPU", &counter, gpu.clone(), None), ("a soup, with the GPU", &life, gpu.clone(), Some(EngineKind::GpuSharedTile)), ("a soup of B0, with the GPU", &b0, gpu, None)]);
  }
  let budget = Duration::from_millis(4);
  // who held the state when a race was asked for
  let mut kings: Vec<EngineKind> = Vec::new();
  let expected: Vec<EngineKind> = cases.iter().filter_map(|c| c.3).collect();
  for (name, (rule, g), config, wanted) in cases {
    for (across, steps) in [(false, false), (true, false), (false, true), (true, true)] {
      if rule.alternates() && !steps {
        continue;
      }
      let name = format!("{name}, {}{}", if steps { "steps" } else { "full speed" }, if across { ", a flight across the calls" } else { "" });
      let mut u = Universe::new(rule.clone(), config.clone()).unwrap();
      u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      u.set_flight_across_calls(across);
      let mut told = 0;
      let mut go = |u: &mut Universe| {
        let rep = if steps { u.step_within(budget, if rule.alternates() { 1 << 8 } else { 1 << 14 }) } else { u.step_for(budget) };
        told += rep.generations;
        assert_eq!((rep.interrupted, rep.generation), (false, told), "{name}: the reports have every generation: {rep:?}");
      };
      // (at the start of a run, and once the run has gone on for a while)
      'rounds: for round in 0..3 {
        let t = std::time::Instant::now();
        while round > 0 && (u.generation() < 200 * round || (steps && wanted.is_some_and(|w| u.holder() != w))) {
          assert!(t.elapsed() < Duration::from_secs(20), "guard: {name}: the state is held by {:?} at generation {}, {:?}", u.holder(), u.generation(), u.races());
          if wanted != Some(EngineKind::Host) && u.holder() == EngineKind::Host && u.generation() > 1 << 17 {
            // (the soup has settled, and the recursion does not give the state back)
            break 'rounds;
          }
          go(&mut u);
        }
        if u.generation() > 1 << 40 {
          // (at full speed the recursion leaps, and there may be nothing left to race for)
          break;
        }
        let (king, seq) = (u.holder(), u.race_records(None).last().map_or(0, |r| r.seq));
        u.race_again();
        go(&mut u);
        let records = records_are_whole(&u, &name);
        let duel = records.iter().find(|r| r.seq > seq && r.duel).unwrap_or_else(|| panic!("{name}, round {round}: a race was asked for at generation {}, and none was held: {records:#?}", u.generation()));
        // (a flight or a trial that ended with the call before may have handed the state on)
        if !across && !cfg!(feature = "gpu") {
          assert_eq!(duel.king, king, "{name}: {duel:?}");
        }
        kings.push(duel.king);
        assert!(duel.held && duel.winner.is_some() && duel.contenders.iter().any(|c| c.generations >= 64), "{name}, round {round}: {duel:?}");
        // the wish is fulfilled: no second duel comes of it
        for _ in 0..3 {
          go(&mut u);
        }
        assert_eq!(u.race_records(Some(seq)).iter().filter(|r| r.duel).count(), 1, "{name}, round {round}");
      }
      u.rest();
      let mut v = reference(rule);
      v.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      v.step(u.generation());
      assert_eq!((u.population(), u.fingerprint()), (v.population(), v.fingerprint()), "{name}: the state at generation {}", u.generation());
    }
  }
  assert!(expected.iter().all(|k| kings.contains(k)), "a race was asked for of each of {expected:?}: {kings:?}");
}

/// A race that was asked for waits for a stride that can hold it: not in fewer than 64 generations,
/// not while the run is held on one engine or one is left in the race, not in a stride that was
/// interrupted before it began.
#[test]
fn a_race_asked_for_waits_for_its_stride() {
  let budget = Duration::from_millis(4);
  let mut u = Universe::new(Rule::named("B3/S23").unwrap(), Config { detect_cycles: false, ..Config::cpu() }).unwrap();
  u.load(&Pattern::Cells(soup(300, 300, 2, 35, 83)), (0, 0)).unwrap();
  let duels = |u: &Universe| u.race_records(None).iter().filter(|r| r.duel).count();
  u.race_again();
  for _ in 0..3 {
    u.step_within(budget, 40);
    u.advance(32);
  }
  assert_eq!(duels(&u), 0, "a race within fewer than 64 generations");
  u.step_within(budget, 64);
  assert_eq!(duels(&u), 1);
  for engine in [EngineKind::Host, EngineKind::HostCells] {
    let before = duels(&u);
    u.hold(Some(engine)).unwrap();
    u.race_again();
    u.step_for(budget);
    u.advance(256);
    assert_eq!(duels(&u), before, "a race while the run is held on {engine:?}");
    u.hold(None).unwrap();
    u.step_for(budget);
    assert_eq!(duels(&u), before + 1, "let go of {engine:?}, the race is held");
    u.race_among(&[engine]).unwrap();
    u.race_again();
    u.step_for(budget);
    u.advance(256);
    assert_eq!(duels(&u), before + 1, "a race with {engine:?} alone left in it");
    u.race_among(&ghl::RACE_ENGINES).unwrap();
    u.step_for(budget);
    assert_eq!(duels(&u), before + 2, "every engine back, the race is held");
  }
  for within in [false, true] {
    let before = duels(&u);
    u.race_again();
    u.interrupt().raise();
    let go = |u: &mut Universe| if within { u.step_for(budget) } else { u.advance(256) };
    go(&mut u);
    go(&mut u);
    assert_eq!(duels(&u), before + 1, "after an interrupt (within a budget: {within}): {:?}", u.races());
  }
  records_are_whole(&u, "a soup of Life");
}

/// A race that was asked for and that no other engine can join is not passed over in silence: its
/// record says that it was not held, and the run goes on.
#[test]
fn a_race_asked_for_that_nobody_joins_is_recorded() {
  let mut u = Universe::new(Rule::named("B3/S23").unwrap(), Config { detect_cycles: false, ..Config::cpu() }).unwrap();
  // two guns, too far apart for plain cells
  for x in [0, 1i64 << 45] {
    u.load(&Pattern::Cells(glider_gun()), (x, 0)).unwrap();
  }
  for within in [false, true] {
    let seq = u.race_records(None).last().map_or(0, |r| r.seq);
    u.race_again();
    let rep = if within { u.step_for(Duration::from_millis(4)) } else { u.advance(1024) };
    assert!(rep.generations > 0);
    let records = u.race_records(Some(seq));
    let r = records.first().unwrap_or_else(|| panic!("no record of the race asked for (within a budget: {within})"));
    assert_eq!((r.held, r.duel, r.king, r.winner), (false, false, EngineKind::Host, Some(EngineKind::Host)), "{r:?}");
    assert!(r.contenders[0].generations >= 64 && r.why.starts_with("not held"), "{r:?}");
  }
  records_are_whole(&u, "two guns far apart");
}

/// With the GPU, a race that was asked for is held where the recursion would be done with the stride
/// before the GPU has the state: it gets no start of its own in it.
#[cfg(feature = "gpu")]
#[test]
fn a_race_asked_for_gives_the_recursion_no_start() {
  if ghl::GpuContext::new().is_err() {
    eprintln!("no GPU, skipping");
    return;
  }
  let mut u = Universe::new(Rule::named("B3/S23").unwrap(), Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }).unwrap();
  u.load(&Pattern::Cells(glider_gun()), (0, 0)).unwrap();
  // (the memo knows the gun by now)
  u.step(1 << 12);
  for i in 0..6 {
    let seq = u.race_records(None).last().map_or(0, |r| r.seq);
    u.race_again();
    u.advance(64);
    let duel = u.race_records(Some(seq)).into_iter().find(|r| r.duel).unwrap_or_else(|| panic!("race {i}: none was held: {:?}", u.races()));
    assert!(duel.contenders.iter().any(|c| c.engine == EngineKind::GpuSharedTile), "race {i}: {duel:?}");
  }
}

/// Strides stay with an engine: after a duel the following strides are run by its winner alone.
#[test]
fn strides_stay_with_the_engine_of_the_last_duel() {
  let rule = Rule::named("B3/S23").unwrap();
  let mut u = Universe::new(rule, Config { detect_cycles: false, ..Config::cpu() }).unwrap();
  u.load(&Pattern::Cells(soup(700, 700, 2, 35, 41)), (0, 0)).unwrap();
  u.race_again();
  let first = u.advance(256);
  let winner = first.by_engine.iter().max_by_key(|e| e.1.generations).unwrap().0;
  assert!(matches!(winner, EngineKind::Host | EngineKind::HostCells));
  // the duel's record: both sides, how far each got and in what time, and who took the state
  let records = records_are_whole(&u, "a soup of Life");
  let duel = records.iter().find(|r| r.duel).unwrap_or_else(|| panic!("the duel is recorded: {records:#?}"));
  assert_eq!(duel.winner, Some(winner), "{duel:?}");
  let engines: Vec<EngineKind> = duel.contenders.iter().map(|c| c.engine).collect();
  assert!(engines.contains(&EngineKind::Host) && engines.contains(&EngineKind::HostCells), "{duel:?}");
  let w = duel.contenders.iter().find(|c| c.engine == winner).unwrap();
  assert!(w.generations > 0 && duel.contenders.iter().all(|c| c.generations <= w.generations) && w.ran > Duration::ZERO, "{duel:?}");
  for _ in 0..5 {
    let rep = u.advance(256);
    assert_eq!(rep.by_engine.len(), 1);
    assert_eq!(rep.by_engine[0].0, winner, "the stride went to the duel's winner");
    // a soup is the tiles': the state stays with them, and a read takes it from there
    if winner == EngineKind::HostCells {
      assert_eq!(u.holder(), EngineKind::HostCells);
    }
  }
}
