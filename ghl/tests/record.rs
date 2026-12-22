//! What a front end can see of the recursion's memo on a universe that runs: one step recorded
//! window by window, checked against the cells themselves; the step it would take from a state that
//! stands still; its tables, a stretch at a time; and its levels in one walk.

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use ghl::{
  inspect::{Answer, StepRecord},
  live::{Session, SessionConfig, Speed, View},
  Config, EngineKind, Grid, Pattern, Rect, Regime, Rule, Universe, NONE,
};

const LONG: Duration = Duration::from_secs(60);

fn soup(w: usize, h: usize, states: u32, density: u64, seed: u64) -> Grid {
  let mut g = Grid::new(w, h);
  let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
  for c in g.cells.iter_mut() {
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    *c = if s % 100 < density { (1 + (s >> 20) % (states as u64 - 1)) as u8 } else { 0 };
  }
  g
}

fn universe(rule: &Rule, g: &Grid, regime: Regime) -> Universe {
  let mut u = Universe::new(rule.clone(), Config { regime: Some(regime), detect_cycles: false, ..Config::cpu() }).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u
}

fn cells(u: &Universe, r: Rect) -> Vec<u8> {
  let mut out = vec![0; r.area() as usize];
  u.read_region(r, &mut out);
  out
}

/// The record of the step `u` would take from here, against the cells of the same generations
/// stepped one by one: every floor window holds the cells of its place and time and their middle
/// after it, and the map's squares without a window hold no live cell at any time of the step.
fn check(u: &Universe, plain: &mut Universe, step: u32, view: Rect, name: &str) -> Arc<StepRecord> {
  let before = (u.generation(), u.fingerprint());
  let rec = u.rehearse_step(Some(step), LONG).unwrap_or_else(|| panic!("{name}: the recursion holds the state"));
  assert_eq!((u.generation(), u.fingerprint()), before, "{name}: the universe stays where it is");
  assert_eq!((rec.generation, rec.step, rec.asks_left_out, rec.windows_left_out), (before.0, step, 0, 0), "{name}");
  assert_eq!(plain.generation(), before.0);

  let (level, map) = rec.map(view, 0);
  assert_eq!(level, rec.tile - 1, "the finest squares are half a base tile's");
  let (tx, ty, nx, _) = view.tiles(level);
  let side = 1i64 << level;
  let mut computed = vec![0u32; map.len()];
  let (mut seen, mut dead) = (0, 0);
  for t in 0..=1u64 << step {
    for w in (0..rec.num_windows()).map(|i| rec.window(i).unwrap()) {
      let s = w.side as i64;
      if w.t == t {
        assert_eq!(w.cells, cells(plain, Rect::new(w.x, w.y, s as u64, s as u64)), "{name}: a window's cells at {},{} + {t}", w.x, w.y);
        seen += 1;
        for y in (w.y + s / 4..w.y + 3 * s / 4).step_by(side as usize) {
          for x in (w.x + s / 4..w.x + 3 * s / 4).step_by(side as usize) {
            if view.contains(x, y) {
              computed[((y.div_euclid(side) - ty) as usize) * nx + (x.div_euclid(side) - tx) as usize] += 1;
            }
          }
        }
      }
      if w.t + w.generations == t {
        assert_eq!(w.result, cells(plain, Rect::new(w.x + s / 4, w.y + s / 4, s as u64 / 2, s as u64 / 2)), "{name}: its middle after, at {},{} + {t}", w.x, w.y);
      }
    }
    for (i, _) in map.iter().enumerate().filter(|(_, s)| s.answer.is_none()) {
      let (x, y) = ((tx + (i % nx) as i64) * side, (ty + (i / nx) as i64) * side);
      if t > 0 {
        assert!(cells(plain, Rect::new(x, y, side as u64, side as u64)).iter().all(|&c| c == 0), "{name}: live cells at {x},{y} + {t} where the step asked for nothing");
        dead += 1;
      }
    }
    if t < 1 << step {
      plain.step(1);
    }
  }
  assert_eq!(seen, rec.num_windows());
  assert!(dead > 0, "guard: {name}: a view with empty squares");
  for (s, n) in map.iter().zip(&computed) {
    assert_eq!(s.computed, *n, "{name}: the windows computed over a square");
    assert!(*n as u64 <= rec.slices() && (*n == 0) == (s.answer != Some(Answer::Computed)), "{name}: {s:?}, {} slices", rec.slices());
  }

  // by time: the same asks
  let waves = rec.waves();
  for n in &rec.levels {
    let sum = |f: fn(&ghl::inspect::StepWave) -> u64| waves.iter().filter(|w| w.level == n.level).map(f).sum::<u64>();
    assert_eq!((sum(|w| w.found), sum(|w| w.again), sum(|w| w.made), sum(|w| w.computed)), (n.found, n.again, n.made, n.computed), "{name}, level {}", n.level);
  }
  assert_eq!((waves[0].t, waves[0].made), (0, 1), "{name}: the root first");
  rec
}

#[test]
fn a_recorded_step_is_the_universes_own_cells() {
  for (rule, states, steps) in [("B3/S23", 2, [5u32, 4, 1]), ("Hutton32b", 32, [4, 3, 0]), ("B2/S34H", 2, [4, 2, 5])] {
    let rule = Rule::named(rule).unwrap();
    let g = soup(100, 70, states, 30, 3);
    let (mut u, mut plain) = (universe(&rule, &g, Regime::HostRecursion), universe(&rule, &g, Regime::PlainCells));
    for step in steps {
      let name = format!("{}, 2^{step}", rule.name());
      let rec = check(&u, &mut plain, step, Rect::new(-70, -70, 240, 210), &name);
      assert!(rec.levels.iter().map(|n| n.computed).sum::<u64>() > 0, "guard: {name}: something was computed");
      // asked again, the answer is the same record; another step's is its own
      assert!(Arc::ptr_eq(&rec, &u.rehearse_step(Some(step), LONG).unwrap()));
      assert!(u.step_record().is_none(), "a rehearsal is no step");
      // the step itself then finds all of it
      assert!(u.record_next_step());
      u.step(1 << step);
      assert_eq!(u.fingerprint(), plain.fingerprint(), "{name}");
      if let Some(r) = u.step_record().filter(|r| r.step == step) {
        assert_eq!((r.generation, r.asks.len(), r.asks[0].answer), (rec.generation, 1, Answer::Found), "{name}: the step rehearsed is found whole");
      }
      // (the next step has something new to compute)
      u.set_cells(&[((3 + step as i64, 5), 1), ((4, 5), 1), ((5, 5), 1)]);
      plain.set_cells(&[((3 + step as i64, 5), 1), ((4, 5), 1), ((5, 5), 1)]);
      assert!(u.step_record().is_none(), "an edit ends the record's course");
    }
    assert!(u.rehearse_step(None, LONG).is_some(), "the length of its last step");
  }
}

/// A step that is not done in its time gives no record and leaves the universe as it was; plain
/// cells hold no memo to look at.
#[test]
fn what_cannot_be_recorded_says_so() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(900, 900, 2, 35, 9);
  let u = universe(&rule, &g, Regime::HostRecursion);
  let before = u.fingerprint();
  assert!(u.rehearse_step(Some(10), Duration::from_millis(5)).is_none());
  assert_eq!((u.generation(), u.fingerprint()), (0, before));
  let mut p = universe(&rule, &g, Regime::PlainCells);
  p.step(64);
  assert_eq!(p.holder(), EngineKind::HostCells);
  assert!(!p.record_next_step() && p.step_record().is_none() && p.rehearse_step(None, LONG).is_none());
  assert!(p.level_infos(LONG).is_empty() && p.memo_part(4, 0..64, LONG).is_none());
  assert_eq!(p.holder(), EngineKind::HostCells, "a look brings no state home");
  // an alternating rule steps from even generations
  let mut a = universe(&Rule::named("B2/S34H").unwrap(), &soup(40, 40, 2, 30, 4), Regime::HostRecursion);
  assert_eq!(a.rehearse_step(Some(0), LONG).map(|r| r.step), (!a.rule().alternates()).then_some(0));
  a.step(1);
  assert_eq!(a.rehearse_step(Some(3), LONG).is_none(), a.rule().alternates());
}

/// A session that plays, its recursion in flight, with a step recorded at every look a front end
/// takes when it is home: the records come, each of one step the flight took, the recursion flies
/// on between them, and the run ends in the state it has without.
#[test]
fn steps_are_recorded_in_flight() {
  // (Life without death: its edge never comes to rest, so the run never leaps to the end of the
  // count, where nothing is stepped. It also grows without end, and after some thousand generations
  // a look waits seconds for a step, recorded or not: a session runs for two seconds at most, and
  // where a busy machine left it too few looks by then, another begins)
  let rule = Rule::named("B3/S012345678").unwrap();
  let g = soup(200, 200, 2, 35, 79);
  let config = SessionConfig { view: View::cells(0, 0, 200, 200), speed: Speed::Max, frame_interval: Duration::from_millis(4), ..Default::default() };
  for _ in 0..8 {
    let s = Session::new(universe(&rule, &g, Regime::HostRecursion), config.clone());
    s.play();
    let (mut records, mut flew): (Vec<Arc<StepRecord>>, bool) = (Vec::new(), false);
    let t = Instant::now();
    while (records.len() < 8 || !flew) && t.elapsed() < Duration::from_secs(2) {
      let (last, asked) = s.read_when_home(|u| (u.step_record(), u.record_next_step()));
      assert!(asked, "the recursion holds the state and no trial is on");
      records.extend(last.filter(|r| records.last().is_none_or(|l| !Arc::ptr_eq(l, r))));
      flew |= s.read(|u| u.flying());
      std::thread::sleep(Duration::from_millis(5));
    }
    s.pause();
    s.settle();
    let (generation, fingerprint) = s.read(|u| (u.generation(), u.fingerprint()));
    for w in records.windows(2) {
      assert!(w[0].generation + (1 << w[0].step) <= w[1].generation, "one step after another");
    }
    for r in &records {
      assert!(r.generation + (1 << r.step) <= generation && r.attempts >= 1 && r.took > Duration::ZERO);
      assert_eq!(r.asks.len() as u64 + r.asks_left_out, r.levels.iter().map(|n| n.asked()).sum::<u64>());
    }
    let mut v = universe(&rule, &g, Regime::HostRecursion);
    v.step(generation);
    assert_eq!(fingerprint, v.fingerprint());
    if records.len() >= 8 && flew {
      assert!(records.iter().any(|r| r.levels.iter().any(|n| n.missed() > 0)), "guard: a step with something new");
      return;
    }
    eprintln!("{} records, flew: {flew}, at generation {generation}", records.len());
  }
  panic!("no session recorded eight steps with the recursion in flight");
}

/// The tables read in stretches are the tables: every node of the level in one slot, as far from
/// its home as the whole's statistics say, its result the memo's; and the nodes a step made are
/// those of the IDs its record names.
#[test]
fn a_table_in_stretches_is_the_table() {
  let rule = Rule::named("B3/S23").unwrap();
  let mut u = universe(&rule, &soup(400, 400, 2, 35, 5), Regime::HostRecursion);
  assert!(u.record_next_step());
  u.step(256);
  let rec = u.step_record();
  let obs = u.observer();
  for level in u.base_tile_log2() + 1..u.base_tile_log2() + 6 {
    let whole = obs.memo_stats(level);
    let (mut at, mut ids, mut hist) = (0u64, Vec::new(), vec![0u64; 32]);
    loop {
      // (no time at all: a stretch of a thousand at the least)
      let p = u.memo_part(level, at..u64::MAX, Duration::ZERO).unwrap();
      assert_eq!((p.first, p.slots, p.entries, p.bytes), (at, whole.slots, whole.entries, whole.bytes));
      assert!(p.part.len() >= 1000 || at + p.part.len() as u64 == p.slots);
      for s in p.part.iter().filter(|s| s.id != NONE) {
        ids.push(s.id);
        hist[s.displacement.min(31) as usize] += 1;
      }
      if at == 0 {
        for (s, m) in p.part.iter().zip(obs.memo_map(level, 0..200).poll().unwrap()) {
          assert_eq!((s.id == NONE, s.result, s.displacement), (m.state == ghl::inspect::SlotState::Empty, m.value, m.displacement));
          if s.id != NONE {
            let e = obs.memo_lookup(level, m.key).poll().unwrap().unwrap();
            assert_eq!((e.id, e.result), (s.id, Some(s.result).filter(|&r| r != NONE)));
          }
        }
      }
      at += p.part.len() as u64;
      if at >= p.slots {
        break;
      }
    }
    ids.sort_unstable();
    assert!(ids.iter().copied().eq(0..whole.entries as u32), "level {level}: every node once");
    assert_eq!(hist, whole.displacement);
    if let Some(n) = rec.as_ref().and_then(|r| r.levels.iter().find(|n| n.level == level)) {
      assert!(n.first_new <= n.nodes && n.nodes as u64 <= whole.entries, "{n:?}");
    }
  }
  assert!(u.memo_part(u.base_tile_log2(), 0..64, LONG).is_none(), "base tiles have a store of their own");
}

/// The levels in one walk are the levels one by one; out of time, those left out say so.
#[test]
fn levels_in_one_walk() {
  for (rule, states) in [("B3/S23", 2), ("Hutton32b", 32)] {
    let mut u = universe(&Rule::named(rule).unwrap(), &soup(500, 300, states, 3, 8), Regime::HostRecursion);
    u.step(64);
    let obs = u.observer();
    let all = u.level_infos(LONG);
    assert_eq!(all[0].level, u.base_tile_log2());
    assert!(all.last().is_some_and(|i| i.nonempty == 1 && i.distinct == 1));
    for i in &all {
      assert!(i.counted);
      assert_eq!(*i, obs.level_info(i.level), "{rule}, level {}", i.level);
    }
    let none = u.level_infos(Duration::ZERO);
    assert_eq!(none.len(), all.len());
    assert!(none.iter().any(|i| !i.counted));
    for (i, j) in none.iter().zip(&all) {
      assert_eq!((i.level, i.entries, i.empty), (j.level, j.entries, j.empty));
      assert!(i.counted && i == j || !i.counted && (i.nonempty, i.distinct, i.results) == (0, 0, 0));
    }
  }
}

/// No step is recorded in a duel, in which it would count against the recursion: it waits for one
/// the recursion takes alone.
#[test]
fn a_duel_records_no_step() {
  let rule = Rule::named("B3/S23").unwrap();
  let mut u = Universe::new(rule, Config { detect_cycles: false, ..Config::cpu() }).unwrap();
  u.load(&Pattern::Cells(soup(64, 64, 2, 35, 13)), (0, 0)).unwrap();
  assert!(u.record_next_step());
  u.race_again();
  u.advance(1 << 18);
  let duel = u.race_records(None).into_iter().find(|r| r.duel).expect("a duel");
  assert_eq!((duel.from, duel.winner), (0, Some(EngineKind::Host)), "guard: the recursion took whole steps in it");
  assert!(u.step_record().is_none(), "a step of the duel was recorded");
}
