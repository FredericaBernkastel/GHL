//! The universe at its limits: 2^62 cells a side, a population of up to 2^124, the end of the
//! count at generation 2^62. A pattern that fills the plane runs until it comes to the edge and
//! stops there; a pattern or an edit beyond the edge is refused. (The test profile checks every
//! addition for overflow: these run there as well as in release.)

use std::time::{Duration, Instant};

use ghl::{
  io::read_rle,
  live::{Overlay, Session, SessionConfig, Speed, View},
  Config, Pattern, Rect, Rule, Universe, END, TILES_MOST,
};

/// A cell born beside any live one that never dies: a square that grows a cell a side a
/// generation, as fast as anything can.
const FILL: &str = "x = 1, y = 1, rule = B12345678/S012345678\no!\n";
const GLIDER: &str = "x = 3, y = 3, rule = B3/S23\nbo$2bo$3o!\n";

fn universe(rle: &str, config: Config) -> Universe {
  let (g, rule) = read_rle(rle).unwrap();
  let mut u = Universe::new(Rule::named(&rule).unwrap(), config).unwrap();
  u.load(&Pattern::Cells(g), (0, 0)).unwrap();
  u
}

/// The free cells between a box and the edge, the least of its four sides.
fn free(b: Rect, e: Rect) -> u64 {
  let d = [b.x as i128 - e.x as i128, e.x1() as i128 - b.x1() as i128, b.y as i128 - e.y as i128, e.y1() as i128 - b.y1() as i128];
  d.into_iter().min().unwrap() as u64
}

/// The square grows a cell a side a generation, its population exact past 2^64 and its box past
/// 2^32 a side, until it comes to the edge: the run stops at the generation it reaches it, says
/// so, and runs nothing more. The edge is the universe's 2^62 cells a side about the origin.
#[test]
fn a_plane_filling_rule_runs_to_the_edge_and_stops_there() {
  let mut u = universe(FILL, Config::cpu());
  let e = u.edge();
  let half = 1i64 << 61;
  assert!(e.x >= -half && e.y >= -half && e.x1() <= half && e.y1() <= half, "{e:?}: within 2^62 cells a side about the origin");
  assert!(e.w >= (1 << 62) - (1 << 12) && e.h >= (1 << 62) - (1 << 12), "{e:?}: all but the root's few cells off a side");
  let end = free(Rect::new(0, 0, 1, 1), e);
  for k in [20u32, 33, 40, 50, 58, 60] {
    let g = 1u64 << k;
    let r = u.step(g - u.generation());
    assert!(!r.edge && !r.interrupted, "2^{k}: {r:?}");
    assert_eq!(u.generation(), g);
    let side = 2 * g as u128 + 1;
    assert_eq!(u.population(), side * side, "2^{k}: the square's cells");
    assert_eq!(u.bounding_box(), Some(Rect::new(-(g as i64), -(g as i64), side as u64, side as u64)), "2^{k}");
  }
  // to the end of the count in one call: it stops at the edge
  let r = u.step((1 << 62) - u.generation());
  assert!(r.edge && !r.interrupted, "{r:?}");
  assert_eq!(u.generation(), end, "the generation the square reached the edge");
  let b = u.bounding_box().unwrap();
  assert_eq!(free(b, e), 0, "{b:?} at the edge {e:?}");
  let side = 2 * end as u128 + 1;
  assert_eq!(u.population(), side * side);
  assert_eq!(u.edge(), e, "the edge stays where it is");
  // and runs nothing more, however it is asked
  for r in [u.step(1), u.advance(1 << 20), u.step_within(Duration::from_millis(20), 1 << 40), u.step_for(Duration::from_millis(20))] {
    assert!(r.edge && r.generations == 0, "{r:?}");
  }
  assert_eq!(u.generation(), end);
}

/// The same in strides within a time budget, as a front end runs it, with the GPU where there is
/// one: no stride passes the edge.
#[test]
fn a_run_in_strides_stops_at_the_edge() {
  let mut u = universe(FILL, Config::default());
  let e = u.edge();
  let end = free(Rect::new(0, 0, 1, 1), e);
  let t = Instant::now();
  let mut stopped = false;
  while t.elapsed() < Duration::from_secs(60) {
    let r = u.step_within(Duration::from_millis(10), 1 << 62);
    if r.edge {
      stopped = true;
      break;
    }
  }
  assert!(stopped, "at generation {} after {:?}", u.generation(), t.elapsed());
  assert_eq!(u.generation(), end);
  assert_eq!(free(u.bounding_box().unwrap(), e), 0);
}

/// A glider runs to the end of the count, 2^60 cells away, well within the edge.
#[test]
fn a_glider_runs_to_the_end_of_the_count() {
  let mut u = universe(GLIDER, Config::cpu());
  let r = u.step(1 << 62);
  assert!(!r.edge && !r.interrupted, "{r:?}");
  assert_eq!(u.generation(), 1 << 62);
  assert_eq!(u.population(), 5);
  let d = 1i64 << 60;
  assert_eq!(u.bounding_box(), Some(Rect::new(d, d, 3, 3)));
}

/// A pattern beyond the edge is refused and pastes nothing; cells set beyond it are left out;
/// the cells within it, to its last one, are taken.
#[test]
fn a_pattern_or_an_edit_beyond_the_edge_is_refused() {
  let (g, rule) = read_rle(GLIDER).unwrap();
  let mut u = Universe::new(Rule::named(&rule).unwrap(), Config::cpu()).unwrap();
  let half = 1i64 << 61;
  assert!(u.load(&Pattern::Cells(g.clone()), (half - 2, 0)).is_err(), "a glider across the edge");
  assert!(u.load(&Pattern::Cells(g.clone()), (i64::MAX - 1, i64::MAX - 1)).is_err(), "a glider past the coordinates");
  assert_eq!(u.population(), 0, "nothing pasted");
  u.load(&Pattern::Cells(g.clone()), (half - 3, -half)).unwrap();
  assert_eq!(u.population(), 5);
  let e = u.edge();
  let (x1, y1) = (e.x1() - 1, e.y1() - 1);
  u.set_cells(&[((e.x, e.y), 1), ((x1, y1), 1), ((e.x - 1, 0), 1), ((0, y1 + 1), 1), ((i64::MIN, i64::MIN), 1), ((i64::MAX, 0), 1)]);
  assert_eq!(u.population(), 7, "the two cells within the edge");
  let b = u.bounding_box().unwrap();
  assert!(e.contains(b.x, b.y) && e.contains(b.x1() - 1, b.y1() - 1), "{b:?} within {e:?}");
  // at the edge already: a run stops at once
  let r = u.step(4);
  assert!(r.edge && r.generations == 0, "{r:?}");
  assert!(u.load(&Pattern::Sparse(vec![((0, 0), 1), ((1 << 62, 0), 1)]), (0, 0)).is_err());
}

/// A session's run stops at the edge as a pause stops it, says at which generation, and drops the
/// steps it was asked for; its thread goes on.
#[test]
fn a_session_stops_at_the_edge_and_says_so() {
  let u = universe(FILL, Config::cpu());
  let end = free(Rect::new(0, 0, 1, 1), u.edge());
  let s = Session::new(u, SessionConfig { speed: Speed::Max, ..Default::default() });
  s.step(1 << 62);
  let t = Instant::now();
  let st = loop {
    let st = s.status();
    if st.edge.is_some() || t.elapsed() > Duration::from_secs(60) {
      break st;
    }
    std::thread::sleep(Duration::from_millis(20));
  };
  assert_eq!(st.edge, Some(end), "{st:?}");
  assert!(!st.running && st.pending_steps == 0, "{st:?}");
  assert_eq!(s.try_read(|u| u.generation()), Ok(end));
  assert!(s.stopped().is_none());
}

/// Every overlay at every scale, from a cell to 2^62 cells a pixel, at the origin and at the
/// universe's corners: each frame comes within seconds, with a layer per overlay; a map of more
/// tiles than [`TILES_MOST`] says it is too many to mark instead of marking them.
#[test]
fn every_overlay_at_every_scale_and_corner_stays_bounded() {
  let mut u = universe(FILL, Config::default());
  u.step(1 << 20);
  let overlays = vec![Overlay::BoundingBox, Overlay::CellTiles, Overlay::Events, Overlay::Nodes { level: 3 }, Overlay::Nodes { level: 24 }, Overlay::GpuTiles, Overlay::Outcomes];
  let s = Session::new(u, SessionConfig { view: View::cells(0, 0, 64, 64), overlays: overlays.clone(), ..Default::default() });
  let (w, h) = (1920u32, 1080u32);
  for level in [0u32, 8, 16, 24, 32, 40, 48, 56, 62] {
    for (cx, cy) in [(0i64, 0i64), (-(1 << 61), -(1 << 61)), ((1 << 61) - 1, (1 << 61) - 1), ((1 << 61) - 1, 0)] {
      // the view's centre at the cell `(cx, cy)`, in pixels of 2^level cells
      let view = View { x: (cx >> level) - w as i64 / 2, y: (cy >> level) - h as i64 / 2, w, h, level };
      let t = Instant::now();
      s.set_view(view);
      s.try_settle().unwrap();
      let f = s.frame();
      assert!(t.elapsed() < Duration::from_secs(20), "level {level} at ({cx}, {cy}): {:?}", t.elapsed());
      assert_eq!(f.view, view);
      assert_eq!(f.layers.len(), overlays.len(), "level {level} at ({cx}, {cy})");
      for l in &f.layers {
        assert!(l.marks.len() <= TILES_MOST, "{}: {} marks", l.name, l.marks.len());
      }
    }
  }
  let r = View { x: -(1 << 30), y: -(1 << 30), w: 1 << 31, h: 1 << 31, level: 62 }.rect();
  assert_eq!((r.x, r.y, r.x1(), r.y1()), (i64::MIN, i64::MIN, i64::MAX, i64::MAX), "a view past the coordinates is cut at their ends");
  assert!(s.stopped().is_none());
}

/// The count ends at generation 2^62: a call asked for more runs to it exactly, says so, and runs
/// nothing more, however it is asked; a rewind goes back from there, and running to the end again
/// and again counts past 2^64 generations an engine without overflowing.
#[test]
fn the_count_ends_at_2_62() {
  let mut u = universe(GLIDER, Config::cpu());
  let start = u.snapshot();
  let r = u.step(END + 12);
  assert!(r.end && !r.edge && !r.interrupted, "{r:?}");
  assert_eq!(u.generation(), END);
  for r in [u.step(1), u.advance(1 << 20), u.step_within(Duration::from_millis(20), 1 << 40), u.step_for(Duration::from_millis(20))] {
    assert!(r.end && r.generations == 0, "{r:?}");
  }
  for _ in 0..5 {
    u.restore(&start).unwrap();
    let r = u.step(END);
    assert!(!r.end && !r.interrupted && r.generations == END, "{r:?}");
  }
  assert_eq!(u.generation(), END);
  let total: u64 = u.stats().engines.iter().map(|e| e.1.generations).fold(0u64, |a, g| a.saturating_add(g));
  assert!(total >= u64::MAX / 2, "{total}: the engines' counts saturate");
  assert_eq!(u.bounding_box(), Some(Rect::new(1 << 60, 1 << 60, 3, 3)));
}

/// A session plays to the end of the count and pauses there exactly, as at the edge; play runs
/// nothing more.
#[test]
fn a_session_plays_to_the_end_of_the_count_and_pauses_there() {
  let mut u = universe(GLIDER, Config::cpu());
  u.step(END - (1 << 20));
  let s = Session::new(u, SessionConfig { speed: Speed::Max, ..Default::default() });
  s.play();
  let t = Instant::now();
  let st = loop {
    let st = s.status();
    if st.end || t.elapsed() > Duration::from_secs(60) {
      break st;
    }
    std::thread::sleep(Duration::from_millis(10));
  };
  s.try_settle().unwrap();
  let st2 = s.status();
  assert!(st.end && st2.end && !st2.running && st2.generation == END, "{st:?}");
  s.play();
  s.try_settle().unwrap();
  assert_eq!(s.try_read(|u| u.generation()), Ok(END));
  assert!(!s.status().running && s.stopped().is_none());
}

/// A universe full of live cells, its root off the lattice of a zoomed-out view's blocks, so that
/// every node smaller than a block lies across their borders: the blocks are counted in a moment
/// at every scale, each as many cells as it holds, and a session at the edge shows every view it
/// is given.
#[test]
fn a_full_universe_draws_at_every_scale() {
  let mut u = universe(FILL, Config::default());
  let r = u.step(1 << 62);
  assert!(r.edge, "{r:?}");
  let e = u.edge();
  // (the square reached the nearer edge; the far one is the root's few cells further)
  let sq = u.bounding_box().unwrap();
  let (w, h) = (1920usize, 1080usize);
  let pal: Vec<[f32; 3]> = vec![[0.0; 3], [0.25, 0.5, 1.0]];
  for level in [0u32, 5, 12, 13, 20, 33, 40, 61, 62] {
    for (cx, cy) in [(0i64, 0i64), (e.x, e.y), (e.x1() - 1, e.y1() - 1)] {
      let (bx0, by0) = ((cx >> level) - w as i64 / 2, (cy >> level) - h as i64 / 2);
      let t = Instant::now();
      let mut counts = vec![0u32; w * h];
      u.coverage(bx0, by0, level, w, h, &mut counts);
      let (mut live, mut mean) = (vec![0u32; w * h], vec![0u32; w * h]);
      u.colours(bx0, by0, level, w, h, &pal, &mut live, &mut mean);
      assert!(t.elapsed() < Duration::from_secs(5), "level {level} at ({cx}, {cy}): {:?}", t.elapsed());
      assert_eq!(counts, live, "level {level} at ({cx}, {cy})");
      // each block holds its cells within the square
      for (k, &n) in counts.iter().enumerate() {
        let (bx, by) = ((bx0 + (k % w) as i64) as i128, (by0 + (k / w) as i64) as i128);
        let span = |b: i128, lo: i64, hi: i64| ((b + 1) << level).min(hi as i128) - (b << level).max(lo as i128);
        let cells = span(bx, sq.x, sq.x1()).max(0) * span(by, sq.y, sq.y1()).max(0);
        assert_eq!(n as i128, cells.min(u32::MAX as i128), "level {level} at ({cx}, {cy}), block {k}");
      }
    }
  }
  let s = Session::new(u, SessionConfig { speed: Speed::Max, ..Default::default() });
  for (i, level) in [0u32, 20, 50, 61, 62].into_iter().enumerate() {
    let view = View { x: -960 - i as i64, y: -540, w: 1920, h: 1080, level };
    let t = Instant::now();
    s.set_view(view);
    s.try_settle().unwrap();
    assert_eq!(s.frame().view, view);
    assert!(t.elapsed() < Duration::from_secs(5), "a frame at level {level}: {:?}", t.elapsed());
  }
}

/// An alternating rule's replicator (B0 without S8, run two generations at a time) grows at half
/// a cell a generation and comes to the edge a little before the end of the count. The room the
/// edge leaves is reckoned at a cell a generation, so it shrinks run by run; a room of one odd
/// generation was a pass of plain cells over 2^61 by 2^60 cells, which never ended (bench-ui,
/// 2026-12-16). Every run now ends on an even generation, and the last stops at the edge.
#[test]
fn an_alternating_rule_comes_to_the_edge_in_runs_of_even_generations() {
  // Golly's Patterns/Life-Like/knightwise-linear-replicator.rle
  const REPLICATOR: &str = "x = 2, y = 3, rule = B02346/S023\nbo2$o!\n";
  let (done, got) = std::sync::mpsc::channel();
  std::thread::spawn(move || {
    let mut u = universe(REPLICATOR, Config::cpu());
    let e = u.edge();
    let r = u.step(1 << 62);
    let g = u.generation();
    let b = u.bounding_box().unwrap();
    let again = [u.step(2), u.advance(1 << 20), u.step_within(Duration::from_millis(20), 1 << 40)];
    let _ = done.send((r, g, b, e, again, u.generation()));
  });
  // (a room of an odd generation ran without end: the test fails instead)
  let (r, g, b, e, again, after) = got.recv_timeout(Duration::from_secs(120)).expect("the run to the edge ended");
  assert!(r.edge && !r.end && !r.interrupted, "{r:?}");
  assert_eq!(g % 2, 0, "{g}: an even generation");
  assert!(g > (1 << 62) - (1 << 20) && g < 1 << 62, "{g}: a little before the end of the count");
  assert!(free(b, e) <= 1, "{b:?} at the edge {e:?}");
  for r in again {
    assert!(r.edge && r.generations == 0, "{r:?}");
  }
  assert_eq!(after, g);
}
