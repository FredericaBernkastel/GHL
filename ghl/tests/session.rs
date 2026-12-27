//! A session driven as a front end drives one: every frame it publishes is the universe at the
//! frame's generation, whatever was played, paused, stepped, edited or rewound before. Times are
//! checked only loosely here (`tests/latency.rs` measures them).

#[path = "support/sources.rs"]
mod sources;

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use ghl::{
  live::{Frame, Layer, LayerFn, Mark, Overlay, Pixels, Session, SessionConfig, Speed, View},
  Config, EngineKind, Grid, Pattern, Rect, Regime, Rule, Universe,
};

fn soup(w: usize, h: usize, states: u32, density: u64, seed: u64) -> Grid {
  let mut g = Grid::new(w, h);
  let mut s = seed | 1;
  for c in g.cells.iter_mut() {
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    *c = if s % 100 < density { 1 + (s >> 32) as u8 % (states as u8 - 1) } else { 0 };
  }
  g
}

fn universe(rule: &Rule, g: &Grid, config: Config) -> Universe {
  let mut u = Universe::new(rule.clone(), config).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u
}

/// Cells set: their places and states.
type Cells = Vec<((i64, i64), u8)>;

/// The recursion alone, by plain steps: what every frame is compared with.
struct Reference {
  u: Universe,
  rule: Rule,
  g: Grid,
  /// the edits made so far, with their generations
  edits: Vec<(u64, Cells)>,
}

impl Reference {
  fn new(rule: &Rule, g: &Grid) -> Reference {
    Reference { u: universe(rule, g, Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() }), rule: rule.clone(), g: g.clone(), edits: Vec::new() }
  }
  /// The universe at `generation`, replayed from the start when that lies behind.
  fn at(&mut self, generation: u64) -> &Universe {
    if generation < self.u.generation() {
      self.u = universe(&self.rule, &self.g, Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() });
      let edits = self.edits.clone();
      for (at, cells) in edits.iter().filter(|e| e.0 <= generation) {
        let d = at - self.u.generation();
        self.u.step(d);
        self.u.set_cells(cells);
      }
    }
    let d = generation - self.u.generation();
    self.u.step(d);
    &self.u
  }
  fn edit(&mut self, generation: u64, cells: &[((i64, i64), u8)]) {
    self.at(generation);
    self.u.set_cells(cells);
    self.edits.push((generation, cells.to_vec()));
  }
  /// Forget the edits made after `generation` (a rewind dropped them).
  fn rewind(&mut self, generation: u64) {
    self.edits.retain(|e| e.0 <= generation);
    self.u = universe(&self.rule, &self.g, Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() });
    self.at(generation);
  }
}

/// The frame shows the reference's cells at its generation.
fn check(frame: &Frame, reference: &mut Reference, what: &str) {
  let u = reference.at(frame.generation);
  let rect = frame.view.rect();
  match &frame.pixels {
    Pixels::Cells(cells) => {
      let mut want = vec![0u8; rect.area() as usize];
      u.read_region(rect, &mut want);
      assert_eq!(cells.len(), want.len(), "{what}: the frame's size");
      if *cells != want {
        let bad = cells.iter().zip(&want).position(|(a, b)| a != b).unwrap();
        panic!("{what}: frame {} at generation {}: cell ({}, {}) shows {} for {} (cut from {:?})", frame.seq, frame.generation, rect.x + (bad as u64 % rect.w) as i64, rect.y + (bad as u64 / rect.w) as i64, cells[bad], want[bad], frame.holder);
      }
    }
    Pixels::Counts(counts) => {
      let mut cells = vec![0u8; rect.area() as usize];
      u.read_region(rect, &mut cells);
      let mut want = vec![0u32; frame.view.pixels()];
      for (i, &c) in cells.iter().enumerate() {
        if c != 0 {
          let (x, y) = (i % rect.w as usize, i / rect.w as usize);
          want[(y >> frame.view.level) * frame.view.w as usize + (x >> frame.view.level)] += 1;
        }
      }
      assert_eq!(*counts, want, "{what}: frame {} at generation {}: live cells per block", frame.seq, frame.generation);
    }
    Pixels::Colours { live, mean } => {
      let mut cells = vec![0u8; rect.area() as usize];
      u.read_region(rect, &mut cells);
      let (n, pal) = (frame.view.pixels(), palette());
      let (mut want, mut sum) = (vec![0u32; n], vec![[0f64; 3]; n]);
      for (i, &c) in cells.iter().enumerate().filter(|e| *e.1 != 0) {
        let (x, y) = (i % rect.w as usize, i / rect.w as usize);
        let k = (y >> frame.view.level) * frame.view.w as usize + (x >> frame.view.level);
        want[k] += 1;
        (0..3).for_each(|ch| sum[k][ch] += pal[c as usize][ch] as f64);
      }
      assert_eq!(*live, want, "{what}: frame {} at generation {}: live cells per block", frame.seq, frame.generation);
      for k in (0..n).filter(|&k| want[k] > 0) {
        let (got, w) = (ghl::blocks::rgb9e5_to_rgb(mean[k]), sum[k].map(|v| v / want[k] as f64));
        assert!((0..3).all(|ch| (got[ch] as f64 - w[ch]).abs() <= 1.0 / 400.0), "{what}: frame {}: block {k}'s colour {got:?} for {w:?}", frame.seq);
      }
    }
  }
}

/// The front end's colours, linear light: one of its own a state.
fn palette() -> Vec<[f32; 3]> {
  (0..32).map(|s| [(s % 7) as f32 / 6.0, (s % 5) as f32 / 4.0, (s % 3) as f32 / 2.0]).collect()
}

/// The frame after everything sent so far was carried out.
fn settled(s: &Session) -> Arc<Frame> {
  s.settle();
  // the frame of the settled state: published with the command that changed it
  let generation = s.status().generation;
  let t = Instant::now();
  loop {
    let f = s.frame();
    if f.seq > 0 && f.generation == generation {
      return f;
    }
    assert!(t.elapsed() < Duration::from_secs(10), "no frame of generation {generation}");
    std::thread::sleep(Duration::from_micros(200));
  }
}

fn rules() -> Vec<(Rule, Grid)> {
  let wire = "@RULE WireWorldT\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\nvar b={0,1,2,3}\nvar c={0,1,2,3}\nvar d={0,1,2,3}\nvar e={0,1,2,3}\nvar f={0,1,2,3}\nvar g={0,1,2,3}\nvar h={0,2,3}\nvar i={0,2,3}\nvar j={0,2,3}\nvar k={0,2,3}\nvar l={0,2,3}\nvar m={0,2,3}\nvar n={0,2,3}\n1,a,b,c,d,e,f,g,h,2\n2,a,b,c,d,e,f,g,h,3\n3,1,h,i,j,k,l,m,n,1\n3,1,1,i,j,k,l,m,n,1\n";
  vec![
    (Rule::named("B3/S23").unwrap(), soup(180, 150, 2, 35, 51)),
    (Rule::named("Hutton32b").unwrap(), soup(120, 100, 32, 25, 52)),
    (Rule::from_rule_text(wire, "WireWorldT", "rule").unwrap(), soup(90, 80, 4, 60, 53)),
  ]
}

/// A look that waits for the recursion to be home is answered while the session plays, with the
/// universe of a generation it has been at, and at once when nothing flies.
#[test]
fn a_look_that_waits_is_answered() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(300, 300, 2, 35, 77);
  let view = View::cells(0, 0, 300, 300);
  let config = Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() };
  let s = Session::new(universe(&rule, &g, config), SessionConfig { view, speed: Speed::Max, frame_interval: Duration::from_millis(4), ..Default::default() });
  let at_rest = s.read_when_home(|u| (u.generation(), u.bounding_box()));
  assert_eq!(at_rest.0, 0);
  assert!(at_rest.1.is_some());
  s.play();
  let mut last = 0;
  let t = Instant::now();
  for _ in 0..20 {
    let (generation, b) = s.read_when_home(|u| (u.generation(), u.bounding_box()));
    assert!(generation >= last, "a look at generation {generation} after one at {last}");
    assert!(b.is_some());
    last = generation;
  }
  assert!(last > 0, "the session played");
  assert!(t.elapsed() < Duration::from_secs(20), "twenty looks took {:?}", t.elapsed());
  s.pause();
  let f = settled(&s);
  let (a, b) = (s.read_when_home(|u| (u.generation(), u.bounding_box())), s.read(|u| (u.generation(), u.bounding_box())));
  assert_eq!(a, b);
  assert_eq!(a.0, f.generation);
}

/// An observer holds the recursion home only while it lives: a look through one made for it, as a
/// panel takes every quarter of a second, leaves the recursion to fly again once it is dropped,
/// and a clone counts as long as it is held.
#[test]
fn an_observer_holds_the_recursion_home_only_while_it_lives() {
  // (Life without death: its edge never comes to rest, so the run never leaps to the end of the
  // count, where nothing flies)
  let rule = Rule::named("B3/S012345678").unwrap();
  let g = soup(200, 200, 2, 35, 79);
  let view = View::cells(0, 0, 200, 200);
  let config = Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() };
  let s = Session::new(universe(&rule, &g, config), SessionConfig { view, speed: Speed::Max, frame_interval: Duration::from_millis(4), ..Default::default() });
  // whether the recursion is seen in flight within `secs`
  let flies = |secs: f64| {
    let t = Instant::now();
    while t.elapsed().as_secs_f64() < secs {
      if s.read(|u| u.flying()) {
        return true;
      }
      std::thread::sleep(Duration::from_millis(2));
    }
    false
  };
  let at = |s: &Session| (s.status().generation, s.status().end);
  s.play();
  assert!(flies(10.0), "the recursion flies while the session plays: {:?}", at(&s));
  // a look through an observer made for it, dropped at once
  let ids = s.read_when_home(|u| {
    let o = u.observer();
    let b = u.bounding_box().unwrap();
    o.ids(b, 6).wait_timeout(Duration::from_secs(5)).expect("the ids, at once while the session waits").len()
  });
  assert!(ids > 0);
  assert!(flies(10.0), "the recursion flies again after a look through an observer: {:?}", at(&s));
  // one kept, and a clone of it: home while either lives
  let o = s.read_when_home(|u| u.observer());
  let kept = o.clone();
  drop(o);
  std::thread::sleep(Duration::from_millis(50));
  assert!(!flies(0.5), "the recursion stays home while a clone of an observer lives");
  drop(kept);
  assert!(flies(10.0), "the recursion flies again once every observer is dropped: {:?}", at(&s));
  s.pause();
}

/// A session that stands still has no race on: a trial left by the last stride of the steps asked
/// for, or by a command's own strides, ends within a moment though a front end goes on looking, or
/// at once for who waits for the session to settle; its status says so, and the state and the
/// races' count are what they were. The universe goes on from there as any other.
#[test]
fn a_paused_session_has_no_race_on() {
  use ghl::Activity;
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(700, 600, 2, 35, 91);
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view: View::cells(0, 0, 200, 200), ..Default::default() });
  let races = |s: &Session| s.status().background.iter().filter(|a| matches!(a, Activity::Racing { .. })).count();
  // a trial left on by strides of a command's own
  let chase = |s: &Session| {
    s.with(|u| {
      let t = Instant::now();
      while !u.chasing() {
        assert!(t.elapsed() < Duration::from_secs(20), "guard: no trial began");
        u.race_soon();
        u.advance(256);
      }
      (u.generation(), u.races())
    })
  };
  let mut generation = 0;
  for settle in [false, true, false, true] {
    let (at, counted) = chase(&s);
    if settle {
      s.settle();
      assert_eq!((races(&s), s.read(|u| u.chasing())), (0, false), "a session settled is at rest");
    } else {
      let t = Instant::now();
      while s.read(|u| u.chasing()) {
        assert!(t.elapsed() < Duration::from_secs(5), "a trial goes on over a universe that stands: {:?}", s.status().background);
        std::thread::sleep(Duration::from_millis(20));
      }
      s.settle();
      assert_eq!(races(&s), 0);
    }
    let (now, r) = s.read(|u| (u.generation(), u.races()));
    assert_eq!((now, r.held + r.not_held), (at, counted.held + counted.not_held + 1), "the generation stands, and the trial is counted");
    // steps from there
    s.step(100);
    s.settle();
    generation = at + 100;
    assert_eq!((s.read(|u| u.generation()), races(&s)), (generation, 0));
  }
  let mut v = Reference::new(&rule, &g);
  assert_eq!(s.read(|u| u.fingerprint()), v.at(generation).fingerprint());
}

/// A hook given to `on_frame` is called once for every frame the session publishes, by the time
/// the session says it has settled, and beside that at most once for every time the session came to
/// a stand (a race that was on is over).
#[test]
fn a_frame_hook_hears_of_every_frame() {
  use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(120, 120, 2, 35, 78);
  let view = View::cells(0, 0, 120, 120);
  let s = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig { view, speed: Speed::PerSecond(500.0), frame_interval: Duration::from_millis(4), ..Default::default() });
  let before = settled(&s).seq;
  let heard = Arc::new(AtomicU64::new(0));
  let h = heard.clone();
  s.on_frame(Arc::new(move || {
    h.fetch_add(1, SeqCst);
  }));
  for n in [1, 7, 30] {
    s.step(n);
    settled(&s);
  }
  s.play();
  std::thread::sleep(Duration::from_millis(100));
  s.pause();
  settled(&s);
  // (paused and settled: no frame comes, and the last one's hook has had its time)
  std::thread::sleep(Duration::from_millis(50));
  let published = s.frame().seq - before;
  assert!(published > 3, "the session published {published} frames");
  let heard = heard.load(SeqCst);
  assert!((published..=published + 4).contains(&heard), "heard {heard} times of {published} frames and four stops");
}

/// Steps by keypress, playing at a pace, pausing, edits, a rewind, a change of speed: every frame
/// on the way is the universe at its generation.
#[test]
fn a_session_shows_the_universe_it_drives() {
  for (rule, g) in rules() {
    let name = rule.name().to_string();
    let mut reference = Reference::new(&rule, &g);
    let view = View::cells(-20, -20, g.w as u32 + 40, g.h as u32 + 40);
    let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::default() }), SessionConfig { view, speed: Speed::PerSecond(200.0), frame_interval: Duration::from_millis(4), ..Default::default() });
    let f = settled(&s);
    assert_eq!((f.generation, f.view), (0, view));
    check(&f, &mut reference, &format!("{name}: the first frame"));
    // a generation per keypress
    for k in 1..=3u64 {
      s.step(1);
      let f = settled(&s);
      assert_eq!(f.generation, k, "{name}: a step is one generation");
      check(&f, &mut reference, &format!("{name}: step {k}"));
    }
    // playing at 200 generations a second, frame by frame
    s.play();
    let t = Instant::now();
    let mut seq = s.frame().seq;
    let mut frames = 0;
    while t.elapsed() < Duration::from_millis(300) {
      if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
        seq = f.seq;
        frames += 1;
        check(&f, &mut reference, &format!("{name}: playing"));
      }
    }
    s.pause();
    let f = settled(&s);
    let st = s.status();
    assert!(!st.running && st.generation == f.generation);
    // frames came while it played; how many a display gets is measured on an idle machine, by
    // tests/latency.rs, and not asserted here, where the other tests share the cores
    assert!(frames >= 3, "{name}: {frames} frames in 0.3 s of playing");
    assert!((20..=75).contains(&(f.generation - 3)), "{name}: {} generations in 0.3 s at 200 a second", f.generation - 3);
    check(&f, &mut reference, &format!("{name}: paused"));
    // paused means paused
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(s.status().generation, f.generation);
    // an edit shows at once, and the universe goes on from it
    let paused_at = f.generation;
    let cells = vec![((5, 5), 1u8), ((6, 5), 1), ((7, 6), 1), ((200, 3), 1)];
    s.edit(cells.clone());
    reference.edit(paused_at, &cells);
    let f = settled(&s);
    assert_eq!(f.generation, paused_at);
    check(&f, &mut reference, &format!("{name}: after an edit"));
    s.step(40);
    check(&settled(&s), &mut reference, &format!("{name}: 40 generations after an edit"));
    // back to the start: the state the session began with, without the later edit
    s.rewind();
    reference.rewind(0);
    let f = settled(&s);
    assert_eq!(f.generation, 0, "{name}: a rewind");
    check(&f, &mut reference, &format!("{name}: rewound"));
    // an edit at the start changes the start
    let cells = vec![((1, 1), 1u8), ((2, 2), 1), ((3, 1), 0)];
    s.edit(cells.clone());
    reference.edit(0, &cells);
    s.step(17);
    check(&settled(&s), &mut reference, &format!("{name}: from the edited start"));
    s.rewind();
    let f = settled(&s);
    assert_eq!(f.generation, 0);
    check(&f, &mut reference, &format!("{name}: rewound to the edited start"));
    // as fast as it goes, then strides of 64, changed while it plays
    s.set_speed(Speed::Max);
    s.play();
    std::thread::sleep(Duration::from_millis(150));
    let reached = s.status().generation;
    s.set_speed(Speed::Stride(6));
    std::thread::sleep(Duration::from_millis(100));
    s.pause();
    let f = settled(&s);
    // (a soup whose ash is left with gliders leaps to the end of the count in a few steps of the
    // recursion, and stands there)
    assert!(reached > 0 && (f.generation > reached || f.generation == ghl::END), "{name}: it ran at full speed ({reached}) and in strides ({})", f.generation);
    check(&f, &mut reference, &format!("{name}: after a run at two speeds"));
    // a zoomed-out view of the same state: live cells per block
    s.set_view(View { x: -8, y: -8, w: 60, h: 50, level: 3 });
    let f = settled(&s);
    assert_eq!(f.view.level, 3);
    check(&f, &mut reference, &format!("{name}: zoomed out"));
    // and the universe comes back as it is shown
    let generation = f.generation;
    let u = s.close();
    assert_eq!(u.generation(), generation);
    assert_eq!(u.fingerprint(), reference.at(generation).fingerprint(), "{name}: the universe handed back");
  }
}

/// A front end that gives a palette gets zoomed-out frames of a rule of many states with the mean
/// colour of each block's live cells, from the recursion and from plain cells, while it plays and
/// when it zooms; a rule of two states keeps its counts; without the palette, counts again.
#[test]
fn zoomed_out_frames_carry_colours() {
  for (rule, g) in rules() {
    for regime in [Regime::HostRecursion, Regime::PlainCells] {
      let name = format!("{}, {regime:?}", rule.name());
      let mut reference = Reference::new(&rule, &g);
      let view = View { x: -9, y: -7, w: 70, h: 60, level: 2 };
      let config = SessionConfig { view, speed: Speed::PerSecond(300.0), frame_interval: Duration::from_millis(4), palette: Some(palette()), ..Default::default() };
      let s = Session::new(universe(&rule, &g, Config { regime: Some(regime), detect_cycles: false, ..Config::cpu() }), config);
      let colours = rule.states() > 2;
      let f = settled(&s);
      assert_eq!(matches!(f.pixels, Pixels::Colours { .. }), colours, "{name}: the first frame");
      check(&f, &mut reference, &format!("{name}: the first frame"));
      s.play();
      let t = Instant::now();
      let mut seq = f.seq;
      while t.elapsed() < Duration::from_millis(150) {
        if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
          seq = f.seq;
          check(&f, &mut reference, &format!("{name}: playing"));
        }
      }
      s.pause();
      for level in [1, 3, 5, 8] {
        s.set_view(View { x: -3, y: -2, w: 50, h: 40, level });
        let f = settled(&s);
        assert_eq!(matches!(f.pixels, Pixels::Colours { .. }), colours, "{name}: level {level}");
        check(&f, &mut reference, &format!("{name}: at level {level}"));
      }
      s.set_palette(None);
      let f = settled(&s);
      assert!(matches!(f.pixels, Pixels::Counts(_)), "{name}: without the palette");
      check(&f, &mut reference, &format!("{name}: without the palette"));
    }
  }
}

/// A stride that would take hours is cut short by a pause, by a step, by an edit and by a new
/// view, and the universe is where its last finished stride left it.
#[test]
fn commands_interrupt_a_long_stride() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(900, 900, 2, 35, 61);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(300, 300, 200, 200);
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view, speed: Speed::Stride(40), frame_interval: Duration::from_millis(4), view_patience: Duration::from_millis(40), ..Default::default() });
  settled(&s);
  s.play();
  std::thread::sleep(Duration::from_millis(120));
  // a new view arrives although the stride never ends
  let moved = View::cells(100, 500, 220, 180);
  let seq = s.frame().seq;
  s.set_view(moved);
  let t = Instant::now();
  let f = loop {
    let f = s.frame_after(seq, Duration::from_millis(20)).unwrap_or_else(|| s.frame());
    if f.view == moved {
      break f;
    }
    assert!(t.elapsed() < Duration::from_secs(10), "the new view never came");
  };
  check(&f, &mut reference, "a view during a long stride");
  // a pause is obeyed
  let t = Instant::now();
  s.pause();
  s.settle();
  assert!(t.elapsed() < Duration::from_secs(5), "a pause took {:?}", t.elapsed());
  let st = s.status();
  assert!(!st.running && st.interrupts >= 1);
  // what was not finished was not half done either
  let f = settled(&s);
  check(&f, &mut reference, "after an interrupted stride");
  // steps and edits go through as on any paused session
  s.step(2);
  let g2 = settled(&s);
  assert_eq!(g2.generation, f.generation + 2);
  check(&g2, &mut reference, "a step after an interrupted stride");
}

/// A step that would take hours stops where it is at a pause: nothing of it is left to run, and
/// the universe stays at the generation it reached (plain cells alone, which never cross 2^40
/// generations in a test's time, whatever the memo knows).
#[test]
fn a_pause_drops_what_is_left_of_a_step() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(600, 600, 2, 35, 83);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(200, 200, 200, 200);
  let s = Session::new(
    universe(&rule, &g, Config { regime: Some(Regime::PlainCells), detect_cycles: false, ..Config::cpu() }),
    SessionConfig { view, frame_interval: Duration::from_millis(4), ..Default::default() },
  );
  settled(&s);
  s.step(1 << 40);
  std::thread::sleep(Duration::from_millis(60));
  assert!(s.status().pending_steps > 0, "no step under way: {:?}", s.status());
  let t = Instant::now();
  s.pause();
  // (a settle would wait for the step's end, were what is left of it not dropped)
  while s.status().pending_steps > 0 {
    assert!(t.elapsed() < Duration::from_secs(5), "steps left {:?} after a pause: {:?}", t.elapsed(), s.status());
    std::thread::sleep(Duration::from_millis(1));
  }
  let f = settled(&s);
  assert!(t.elapsed() < Duration::from_secs(5), "a pause of a long step took {:?}", t.elapsed());
  let st = s.status();
  assert!(st.generation > 0 && st.generation < 1 << 40, "the step stopped at {}", st.generation);
  assert_eq!(f.generation, st.generation);
  check(&f, &mut reference, "a long step stopped by a pause");
  // paused means paused
  std::thread::sleep(Duration::from_millis(50));
  assert_eq!(s.status().generation, f.generation, "the step went on after the pause");
  // and a step after it runs as many generations as it asks for, no more
  s.step(3);
  let f3 = settled(&s);
  assert_eq!(f3.generation, f.generation + 3);
  check(&f3, &mut reference, "a step after a pause of a long step");
}

/// A long step shows how far it is: frames come while it runs, their generations rising, and the
/// status follows them, what has run and what is left adding up to the step. A new view is shown
/// meanwhile, a pause stops the step where it is, and a short step after it lands exactly (plain
/// cells alone, whose step of 2^40 generations runs for as long as the test looks).
#[test]
fn a_long_step_shows_how_far_it_is() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(600, 600, 2, 35, 89);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(200, 200, 200, 200);
  let s = Session::new(
    universe(&rule, &g, Config { regime: Some(Regime::PlainCells), detect_cycles: false, ..Config::cpu() }),
    SessionConfig { view, frame_interval: Duration::from_millis(4), ..Default::default() },
  );
  let start = settled(&s).generation;
  let step = 1u64 << 40;
  s.step(step);
  let t = Instant::now();
  let mut seq = s.frame().seq;
  let (mut last, mut rising, mut checked) = (start, 0, 0);
  let mut moved = None;
  while t.elapsed() < Duration::from_millis(400) {
    let st = s.status();
    // (until the step's command is carried out the status is the one before it)
    if st.pending_steps > 0 {
      assert_eq!(st.generation - start + st.pending_steps, step, "what has run and what is left: {st:?}");
    }
    let Some(f) = s.frame_after(seq, Duration::from_millis(100)) else { continue };
    seq = f.seq;
    assert!(f.generation >= last, "frame {} at generation {} after one at {last}", f.seq, f.generation);
    if f.generation > last {
      rising += 1;
    }
    last = f.generation;
    // a few frames of the step against the reference, one of them in a new view
    if rising == 3 && checked == 0 || rising >= 8 && checked == 1 {
      checked += 1;
      check(&f, &mut reference, &format!("frame {} of a long step", f.seq));
      if moved.is_none() {
        let v = View::cells(100, 300, 180, 160);
        s.set_view(v);
        moved = Some(v);
      }
    }
    if moved.is_some_and(|v| f.view == v) && checked == 2 {
      checked += 1;
      check(&f, &mut reference, "a new view during a long step");
    }
  }
  assert!(rising >= 10, "{rising} frames with a new generation in 0.4 s of a long step");
  assert_eq!(checked, 3, "the new view during the step never came");
  s.pause();
  while s.status().pending_steps > 0 {
    assert!(t.elapsed() < Duration::from_secs(5), "steps left after a pause: {:?}", s.status());
    std::thread::sleep(Duration::from_millis(1));
  }
  let f = settled(&s);
  assert!(f.generation >= last && f.generation < start + step);
  check(&f, &mut reference, "a long step stopped by a pause");
  s.step(5);
  let f5 = settled(&s);
  assert_eq!(f5.generation, f.generation + 5);
  check(&f5, &mut reference, "a short step after a long one");
}

/// A step to a generation far ahead ends there exactly, after frames on the way: the recursion's
/// strides grow up to what is left (beyond 2^30), and the last of them make up the odd rest.
#[test]
fn a_far_step_ends_where_it_was_asked() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(256, 256, 2, 35, 97);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(0, 0, 256, 256);
  let s = Session::new(
    universe(&rule, &g, Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() }),
    SessionConfig { view, frame_interval: Duration::from_millis(4), ..Default::default() },
  );
  settled(&s);
  let target = (1u64 << 44) + 12345;
  s.step(target);
  let t = Instant::now();
  let mut seq = s.frame().seq;
  let mut seen = Vec::new();
  let f = loop {
    if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
      seq = f.seq;
      assert!(seen.last().is_none_or(|&g| f.generation >= g) && f.generation <= target, "frame at generation {} after {seen:?}", f.generation);
      seen.push(f.generation);
      if f.generation == target {
        break f;
      }
    }
    assert!(t.elapsed() < Duration::from_secs(60), "the step is at {:?} after a minute (frames at {seen:?})", s.status());
  };
  seen.dedup();
  assert!(seen.len() >= 3, "frames on the way to {target}: {seen:?}");
  // (the status is refreshed just after the frame goes out)
  s.settle();
  let st = s.status();
  assert!(st.pending_steps == 0 && st.generation == target, "{st:?}");
  check(&f, &mut reference, "the end of a far step");
}

/// A step ends where it was asked whoever holds the state on the way: with every engine free to
/// take it (plain cells first, on a circuit this small; the recursion once it has run ahead of
/// them, in flight), no frame shows a generation past the step's end. A recursion that becomes
/// king in flight stands ahead of the universe, and a read between two strides brings it home
/// with generations no stride reported: counted down by the reports, the step ran past its end
/// by that lead (2216 generations on this counter's run to 2^20).
#[test]
fn a_step_ends_where_it_was_asked_whoever_is_king() {
  let path = sources::pattern("presets/hutton32b_8bit_counter.rle");
  let (g, _) = ghl::io::read_rle(&ghl::io::read_text(path).unwrap()).unwrap();
  let rule = Rule::named("Hutton32b").unwrap();
  let view = View::cells(0, 0, g.w as u32, g.h as u32);
  for round in 0..3 {
    let s = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig { view, frame_interval: Duration::from_millis(2), ..Default::default() });
    settled(&s);
    // (some single generations first: plain cells hold the state when the step begins)
    s.step(881);
    let f0 = settled(&s);
    assert_eq!(f0.generation, 881, "round {round}");
    let target = 1u64 << 20;
    s.step(target - 881);
    let t = Instant::now();
    let mut seq = s.frame().seq;
    loop {
      if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
        seq = f.seq;
        assert!(f.generation <= target, "round {round}: a frame at generation {} past the step's end {target}: {:?}", f.generation, s.status());
        if f.generation == target {
          break;
        }
      }
      assert!(t.elapsed() < Duration::from_secs(60), "round {round}: the step is at {:?} after a minute", s.status());
    }
    s.settle();
    let st = s.status();
    assert!(st.pending_steps == 0 && st.generation == target, "round {round}: {st:?}");
  }
}

/// What the engines show of themselves, frame by frame.
#[test]
fn overlays_come_with_the_frames() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(300, 200, 2, 35, 71);
  let view = View::cells(0, 0, 300, 200);
  let custom: LayerFn = Arc::new(|u, v| Layer { name: "custom".into(), marks: vec![Mark { rect: v.rect(), kind: 7, value: u.generation() }], text: vec![format!("{:?}", u.holder())], ..Default::default() });
  let overlays = vec![Overlay::BoundingBox, Overlay::CellTiles, Overlay::Nodes { level: 6 }, Overlay::Events, Overlay::Custom(custom)];
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view, overlays, ..Default::default() });
  s.step(5);
  let f = settled(&s);
  assert_eq!(f.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["bounding box", "cell tiles", "nodes", "events", "custom"]);
  let bbox = &f.layers[0];
  assert_eq!(bbox.marks.len(), 1);
  let b = bbox.marks[0].rect;
  assert!(b.w >= 290 && b.h >= 190, "the soup's bounding box: {b:?}");
  // the soup's tiles: every tile of the view exists, and a soup steps them all
  let tiles = &f.layers[1];
  assert!(tiles.marks.len() >= 5 * 4, "{} tiles", tiles.marks.len());
  assert!(tiles.marks.iter().filter(|m| m.kind == 1 || m.kind == 2).count() >= 12, "tiles stepped in the last generation: {:?}", tiles.text);
  assert!(tiles.marks.iter().all(|m| m.rect.w == 64 && m.rect.x % 64 == 0));
  // a stepped tile's value: the mask of its strips stepped, which add up to the legend's count
  let strips: u32 = tiles.marks.iter().filter(|m| m.kind == 1 || m.kind == 2).map(|m| (m.value & 0xFFFF).count_ones()).sum();
  assert!(tiles.marks.iter().filter(|m| m.kind == 1 || m.kind == 2).all(|m| m.value & 0xFFFF != 0), "a stepped tile with no strip stepped");
  assert!(tiles.text[0].contains(&format!("({strips} strips)")), "{strips} strips in the masks: {:?}", tiles.text);
  // the quadtree's nodes of 64 cells: the view's lattice, each non-empty one with its ID
  let nodes = &f.layers[2];
  assert_eq!(nodes.marks.len(), 5 * 4);
  assert!(nodes.marks.iter().all(|m| m.kind == 1 && m.rect.w == 64));
  // Life has a network: no events
  assert!(f.layers[3].marks.is_empty());
  assert_eq!(f.layers[4].marks[0], Mark { rect: view.rect(), kind: 7, value: 5 });
  // none asked for, none cut
  s.set_overlays(Vec::new());
  s.step(1);
  assert!(settled(&s).layers.is_empty());
  // a rule stepped by events lists the cells it evaluates next
  let wire = rules().remove(2);
  let s = Session::new(universe(&wire.0, &wire.1, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view: View::cells(0, 0, 90, 80), overlays: vec![Overlay::Events], ..Default::default() });
  s.step(3);
  let f = settled(&s);
  assert_eq!(f.holder, EngineKind::HostCells);
  assert!(!f.layers[0].marks.is_empty(), "the events' list: {:?}", f.layers[0].text);
  assert!(f.layers[0].marks.iter().all(|m| Rect::new(0, 0, 90, 80).contains(m.rect.x, m.rect.y)));
}

/// A custom overlay that fetches data for a visual: no marks, a payload computed at the frame's
/// generation, timed like any layer and shared by every copy of the frame.
#[test]
fn a_custom_overlay_carries_data() {
  #[derive(Debug, PartialEq)]
  struct Probe {
    generation: u64,
    population: u128,
  }
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(200, 200, 2, 35, 73);
  let probe = Overlay::Custom(Arc::new(|u: &mut Universe, _: &View| Layer::of("probe", Probe { generation: u.generation(), population: u.population() })));
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view: View::cells(0, 0, 200, 200), overlays: vec![probe], ..Default::default() });
  for n in [3, 7] {
    s.step(n);
    let f = settled(&s);
    let layer = &f.layers[0];
    assert!(layer.marks.is_empty());
    let p = layer.data::<Probe>().expect("the probe's payload");
    assert_eq!(p.generation, f.generation);
    assert_eq!(p.population, s.read(|u| u.population()));
    assert!(layer.data::<u64>().is_none(), "a payload of another type");
    assert!(layer.took > Duration::ZERO);
    // a copy of the layer shares the payload and is equal to it
    let copy = layer.clone();
    assert_eq!(&copy, layer);
    assert!(std::ptr::eq(copy.data::<Probe>().unwrap(), p));
  }
}

/// The engines count what they do: plain cells the tiles and strips of a rule with a gate network
/// (the strips stepped and those that changed, and each tile's live cells) and the cells the events
/// evaluate of one without, the recursion the nodes it makes; summed over the universe's life and
/// carried by every sample, with the events' grid (also read as it stands).
#[test]
fn the_engines_count_their_work() {
  let everywhere = Rect::new(-1 << 20, -1 << 20, 2 << 20, 2 << 20);
  // Life on tiles: a generation's tiles and strips are those the tiles report for it
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(300, 200, 2, 35, 74);
  let mut u = universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() });
  u.hold(Some(EngineKind::HostCells)).unwrap();
  let obs = u.observer();
  u.step(20);
  let w0 = u.work();
  assert!(w0.generations >= 20 && w0.tiles > 0 && w0.strips > 0 && w0.strips <= 16 * w0.tiles && w0.events == 0, "{w0:?}");
  assert!(w0.strips_changed > 0 && w0.strips_changed <= w0.strips, "a soup changes, and only strips stepped change: {w0:?}");
  u.step(1);
  let w1 = u.work();
  let d = w1.since(&w0);
  let stepped: Vec<(u32, u16)> = u.cell_tiles(everywhere).iter().filter_map(|t| t.stepped).collect();
  assert_eq!(d.generations, 1, "{d:?}");
  assert_eq!(d.tiles, stepped.len() as u64);
  assert_eq!(d.strips, stepped.iter().map(|s| s.0.count_ones() as u64).sum::<u64>());
  assert_eq!(d.strips_changed, stepped.iter().map(|s| s.1.count_ones() as u64).sum::<u64>(), "the strips changed are those the tiles report");
  // each tile's live cells are those of its 64×64 cells, of a rule of many planes too
  for (rule, g) in [(rule.clone(), g.clone()), (Rule::named("Hutton32b").unwrap(), soup(200, 150, 32, 25, 76))] {
    let mut u = universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() });
    u.hold(Some(EngineKind::HostCells)).unwrap();
    u.step(7);
    let tiles = u.cell_tiles(everywhere);
    assert!(!tiles.is_empty(), "{}: plain cells hold the state", rule.name());
    let mut cells = vec![0u8; 4096];
    for t in &tiles {
      u.read_region(Rect::new(t.x, t.y, 64, 64), &mut cells);
      assert_eq!(t.live, cells.iter().filter(|&&c| c != 0).count() as u32, "{}: tile ({}, {})", rule.name(), t.x, t.y);
    }
    assert_eq!(tiles.iter().map(|t| t.live as u128).sum::<u128>(), u.population(), "{}: the tiles' live cells add up", rule.name());
  }
  let s = obs.sample();
  assert_eq!(s.work, w1);
  assert!(s.events_grid.is_none());
  assert_eq!(u.events_grid(), None, "tiles keep no events' grid");
  // a rule without a network on events: a generation evaluates the cells listed before it
  let (rule, g) = rules().remove(2);
  let mut u = universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() });
  u.hold(Some(EngineKind::HostCells)).unwrap();
  let obs = u.observer();
  u.step(5);
  let w0 = u.work();
  assert!(w0.generations >= 5 && w0.events > 0 && w0.tiles == 0, "{w0:?}");
  let listed = u.events(everywhere).len() as u64;
  u.step(1);
  let d = u.work().since(&w0);
  assert_eq!((d.generations, d.events), (1, listed));
  let grid = obs.sample().events_grid.expect("the events' grid");
  assert!(grid.w >= 90 && grid.h >= 80 && grid.contains(0, 0), "{grid:?}");
  assert_eq!(u.events_grid(), Some(grid), "read as it stands, the grid of the sample");
  // the recursion counts the nodes it makes
  let rule = Rule::named("B3/S23").unwrap();
  let mut u = universe(&rule, &soup(200, 200, 2, 35, 75), Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() });
  u.step(256);
  let n0 = u.work().nodes;
  u.step(256);
  let w = u.work();
  assert!(n0 > 0 && w.nodes > n0 && w.tiles == 0, "{n0} nodes, then {w:?}");
}

/// The GPU's grid and the flags of its tiles, once a long stride left the state there.
#[cfg(feature = "gpu")]
#[test]
fn the_gpus_tiles_as_an_overlay() {
  if ghl::GpuContext::new().is_err() {
    eprintln!("no GPU, skipping");
    return;
  }
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(700, 600, 2, 35, 81);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(-50, -50, 800, 700);
  let s = Session::new(universe(&rule, &g, Config { engines: ghl::Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }), SessionConfig { view, overlays: vec![Overlay::GpuTiles], ..Default::default() });
  let mut seen = false;
  for _ in 0..6 {
    s.step(4096);
    let f = settled(&s);
    check(&f, &mut reference, "a stride with the GPU in the duel");
    if f.holder.on_gpu() {
      let layer = &f.layers[0];
      assert!(layer.marks.iter().any(|m| m.kind == 0) && layer.marks.iter().any(|m| m.kind == 3), "the grid and its flagged tiles: {:?}", layer.text);
      // every live cell lies in a tile flagged as live
      let Pixels::Cells(cells) = &f.pixels else { unreachable!() };
      let rect = f.view.rect();
      for (i, &c) in cells.iter().enumerate() {
        if c != 0 {
          let (x, y) = (rect.x + (i as u64 % rect.w) as i64, rect.y + (i as u64 / rect.w) as i64);
          assert!(layer.marks.iter().any(|m| m.kind == 3 && m.value & 2 != 0 && m.rect.contains(x, y)), "the live cell ({x}, {y}) lies in no tile flagged live");
        }
      }
      seen = true;
      break;
    }
  }
  if !seen {
    eprintln!("the GPU won no duel on this machine: its overlay was not checked");
  }
}

/// A session that started on the host's engines gets the GPU's while it plays: the kernels are
/// compiled on a thread of their own, frames keep coming meanwhile, and the duels after it have
/// the GPU in them.
#[cfg(feature = "gpu")]
#[test]
fn a_session_gets_its_gpu_while_it_plays() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(700, 600, 2, 35, 91);
  let mut reference = Reference::new(&rule, &g);
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::default() }), SessionConfig { view: View::cells(-50, -50, 800, 700), speed: Speed::PerSecond(100.0), frame_interval: Duration::from_millis(8), ..Default::default() });
  assert_eq!(s.status().gpu, ghl::live::GpuState::None);
  s.play();
  s.attach_gpu(None);
  let t = Instant::now();
  let before = s.frame().seq;
  let state = loop {
    match s.status().gpu {
      ghl::live::GpuState::Compiling => std::thread::sleep(Duration::from_millis(2)),
      other => break other,
    }
    assert!(t.elapsed() < Duration::from_secs(300), "the kernels never got ready");
  };
  if let ghl::live::GpuState::Failed(e) = &state {
    eprintln!("no GPU, skipping: {e}");
    return;
  }
  assert!(matches!(state, ghl::live::GpuState::Ready { .. }));
  // the session did not wait for the compiler
  let waited = t.elapsed().as_secs_f64();
  let frames = s.frame().seq - before;
  // (a session that waited would show none; the pace itself is the latency suite's to hold)
  assert!(frames as f64 >= 10.0 * waited - 2.0, "{frames} frames in the {waited:.2} s the kernels took");
  s.pause();
  s.settle();
  assert!(s.with(|u| u.has_gpu()));
  check(&settled(&s), &mut reference, "after the GPU came");
  for _ in 0..4 {
    s.step(4096);
    check(&settled(&s), &mut reference, "a stride with the GPU that came later");
  }
}

/// The recursion's memo is reclaimed in parts, between the strides of a session at full speed:
/// with a limit far below what the strides create, every frame is still the universe at its
/// generation, edits made between runs and a rewind land on the memo as it was renumbered, and
/// the universe handed back is the reference's.
#[test]
fn a_memo_reclaimed_in_parts_keeps_the_universe() {
  let mut in_parts = 0;
  // (every rule with the engines the universe chooses, and Life once more by the recursion
  // alone: where plain cells run a soup faster the recursion has no memo to reclaim)
  let cases = rules().into_iter().map(|(r, g)| (r, g, None)).chain([(Rule::named("B3/S23").unwrap(), soup(500, 400, 2, 35, 54), Some(Regime::HostRecursion))]);
  for (rule, g, regime) in cases {
    let name = format!("{}{}", rule.name(), if regime.is_some() { ", by the recursion" } else { "" });
    let mut reference = Reference::new(&rule, &g);
    let view = View::cells(-20, -20, g.w as u32 + 40, g.h as u32 + 40);
    // an eighth of this is where a reclaim begins: a few thousand nodes
    let config = Config { regime, detect_cycles: false, host_memory_limit: 16 << 20, ..Config::default() };
    let s = Session::new(universe(&rule, &g, config), SessionConfig { view, speed: Speed::Max, frame_interval: Duration::from_millis(2), ..Default::default() });
    let play = |s: &Session, reference: &mut Reference, what: &str, secs: f64| {
        s.play();
        let t = Instant::now();
        let mut seq = s.frame().seq;
        let mut frames = 0;
        while t.elapsed().as_secs_f64() < secs {
          if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
            seq = f.seq;
            frames += 1;
            check(&f, reference, what);
          }
        }
        s.pause();
        frames
    };
    let frames = play(&s, &mut reference, &format!("{name}: a run at full speed"), 1.0);
    let f = settled(&s);
    // (a universe that came to rest runs to the last generation there is in a few steps of the
    // recursion, some ten milliseconds: no frame follows that one)
    assert!(frames >= 5 || f.generation >= 1 << 62, "{name}: {frames} frames in a second, to generation {}", f.generation);
    check(&f, &mut reference, &format!("{name}: paused"));
    // an edit, and the run goes on from it
    let at = f.generation;
    let cells = vec![((5, 5), 1u8), ((6, 5), 1), ((7, 6), 1)];
    s.edit(cells.clone());
    reference.edit(at, &cells);
    check(&settled(&s), &mut reference, &format!("{name}: after an edit"));
    play(&s, &mut reference, &format!("{name}: a run after an edit"), 0.6);
    // back to the start, and the same run again
    s.rewind();
    reference.rewind(0);
    check(&settled(&s), &mut reference, &format!("{name}: rewound"));
    play(&s, &mut reference, &format!("{name}: a run after a rewind"), 0.6);
    let f = settled(&s);
    let u = s.close();
    assert_eq!(u.generation(), f.generation);
    assert_eq!(u.fingerprint(), reference.at(f.generation).fingerprint(), "{name}: the universe handed back");
    in_parts += u.stats().reclaims_in_parts;
  }
  assert!(in_parts > 0, "the memo was reclaimed in parts");
}

/// The built-in overlay of the last sweep's outcomes marks the tiles in view that are not empty,
/// each a hit or a miss, at the tiles' level; and every layer comes with the time it took.
#[test]
fn the_outcomes_come_as_an_overlay_and_every_layer_with_its_time() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(256, 256, 2, 35, 81);
  let view = View::cells(0, 0, 256, 256);
  let config = Config { regime: Some(Regime::HostRecursion), detect_cycles: false, ..Config::cpu() };
  let s = Session::new(universe(&rule, &g, config), SessionConfig { view, overlays: vec![Overlay::Outcomes, Overlay::BoundingBox], ..Default::default() });
  s.step(64);
  let f = settled(&s);
  assert_eq!(f.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["outcomes", "bounding box"]);
  let o = &f.layers[0];
  assert!(!o.marks.is_empty(), "a soup's tiles are not empty: {:?}", o.text);
  for m in &o.marks {
    assert!(m.kind <= 1, "a hit or a miss: {m:?}");
    assert_eq!((m.rect.w, m.rect.h), (1u64 << m.value, 1u64 << m.value), "a tile of the level it names: {m:?}");
    assert_eq!((m.rect.x % (1 << m.value), m.rect.y % (1 << m.value)), (0, 0));
  }
  assert!(o.text[0].contains("hits"), "{:?}", o.text);
  // the outcomes bring the state into the quadtree: they take time, and the frame's cut has it
  assert!(!o.took.is_zero());
  assert!(f.layers.iter().map(|l| l.took).sum::<Duration>() <= f.render);
}

/// A stride longer than a frame's interval is kept in the status with what it spent its time
/// on: with a memo that has to be reclaimed again and again, a reclaim among them.
#[test]
fn a_long_stride_says_what_made_it_long() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(400, 400, 2, 35, 83);
  let config = Config { regime: Some(Regime::HostRecursion), detect_cycles: false, host_memory_limit: 8 << 20, ..Config::cpu() };
  let s = Session::new(universe(&rule, &g, config), SessionConfig { view: View::cells(0, 0, 400, 400), speed: Speed::Max, frame_interval: Duration::from_millis(2), ..Default::default() });
  s.play();
  let t = Instant::now();
  let mut seen: Vec<ghl::live::LongStride> = Vec::new();
  while t.elapsed() < Duration::from_secs(20) && !seen.iter().any(|l| l.parts.iter().any(|p| p.0 == ghl::Part::Reclaim)) {
    std::thread::sleep(Duration::from_millis(20));
    for l in s.status().long_strides {
      if seen.last().is_none_or(|x| l.seq > x.seq) {
        seen.push(l);
      }
    }
  }
  s.pause();
  assert!(!seen.is_empty(), "no stride took longer than 2 ms");
  assert!(seen.len() <= ghl::live::LONG_STRIDES || seen.windows(2).all(|w| w[1].seq > w[0].seq));
  for l in &seen {
    assert!(l.wall > Duration::from_millis(2), "{l:?}");
    assert!(l.parts.windows(2).all(|w| w[0].1 >= w[1].1), "the longest part first: {l:?}");
  }
  let r = seen.iter().find(|l| l.parts.iter().any(|p| p.0 == ghl::Part::Reclaim)).expect("a long stride with a reclaim in it");
  let took = r.parts.iter().find(|p| p.0 == ghl::Part::Reclaim).unwrap().1;
  assert!(!took.is_zero(), "{r:?}");
}

/// The engines' trace comes as records once a front end asks for them, numbered in order, with
/// their kinds; the lines are printed only where a variable asks for them.
#[test]
fn the_trace_comes_as_records() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(300, 300, 2, 35, 85);
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view: View::cells(0, 0, 300, 300), speed: Speed::Max, ..Default::default() });
  let _ = s.trace();
  s.play();
  let t = Instant::now();
  let mut got = Vec::new();
  while t.elapsed() < Duration::from_secs(10) && !got.iter().any(|r: &ghl::TraceRecord| matches!(r.kind, ghl::TraceKind::Trial | ghl::TraceKind::Stride | ghl::TraceKind::Flight)) {
    std::thread::sleep(Duration::from_millis(50));
    got.extend(s.trace());
  }
  s.pause();
  // (the records are the process's: the other tests go on without them)
  ghl::stop_records();
  assert!(!got.is_empty(), "no record in 10 s of a soup played at full speed");
  assert!(got.windows(2).all(|w| w[1].seq > w[0].seq && w[1].at >= w[0].at), "in order");
  let r = got.iter().find(|r| matches!(r.kind, ghl::TraceKind::Trial | ghl::TraceKind::Stride | ghl::TraceKind::Flight)).expect("a record of the engines' races or strides");
  assert!(!r.text.is_empty() && !r.thread.is_empty(), "{r:?}");
}

/// A race pause set on the session holds across changes of the frame interval; released, the
/// pause follows the interval again.
#[test]
fn a_race_pause_set_on_the_session_holds_across_intervals() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(64, 64, 2, 35, 87);
  let s = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig { view: View::cells(0, 0, 64, 64), frame_interval: Duration::from_millis(2), ..Default::default() });
  let pause = |s: &Session| {
    s.settle();
    s.read(|u| u.race_pause())
  };
  assert_eq!(pause(&s), Duration::from_millis(8), "2 ms frames: the least pause");
  s.set_race_pause(Some(Duration::from_millis(30)));
  assert_eq!(pause(&s), Duration::from_millis(30));
  s.set_frame_interval(Duration::from_millis(16));
  assert_eq!(pause(&s), Duration::from_millis(30), "kept across a change of the interval");
  s.set_race_pause(None);
  assert_eq!(pause(&s), Duration::from_millis(16), "released: a frame's interval");
}

/// A run held on an engine goes to that engine alone, frame after frame the universe at its
/// generation, until the hold is let go of; an engine the universe has not is refused with why.
#[test]
fn a_run_held_on_one_engine_stays_there() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(200, 160, 2, 35, 89);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(-10, -10, 220, 180);
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view, speed: Speed::PerSecond(400.0), frame_interval: Duration::from_millis(4), ..Default::default() });
  let engines = s.engines();
  let ok = |k: EngineKind| engines.iter().find(|e| e.0 == k).map(|e| e.1.is_ok());
  assert_eq!((ok(EngineKind::Host), ok(EngineKind::HostCells)), (Some(true), Some(true)), "{engines:?}");
  assert_eq!(ok(EngineKind::GpuSharedTile), Some(false), "no GPU in this universe: {engines:?}");
  for k in [EngineKind::Host, EngineKind::HostCells] {
    s.hold(Some(k));
    s.play();
    let t = Instant::now();
    let mut seq = settled(&s).seq;
    let mut frames = 0;
    while t.elapsed() < Duration::from_millis(600) {
      let Some(f) = s.frame_after(seq, Duration::from_millis(100)) else { continue };
      seq = f.seq;
      frames += 1;
      assert_eq!(f.holder, k, "frame {} of a run held on {k:?}", f.seq);
      if frames % 10 == 1 {
        check(&f, &mut reference, &format!("held on {k:?}"));
      }
    }
    s.pause();
    let f = settled(&s);
    check(&f, &mut reference, &format!("held on {k:?}, paused"));
    let st = s.status();
    assert_eq!((st.held, st.hold_refused.clone()), (Some(k), None));
    assert!(frames >= 10, "{frames} frames held on {k:?}");
  }
  // an engine it has not: refused with why, and the hold stays
  s.hold(Some(EngineKind::GpuSharedTile));
  settled(&s);
  let st = s.status();
  assert_eq!(st.held, Some(EngineKind::HostCells));
  let (k, why) = st.hold_refused.clone().expect("the hold refused");
  assert_eq!(k, EngineKind::GpuSharedTile);
  assert!(why.contains("GPU"), "{why}");
  // let go of: no hold, and the run goes on from where it stood
  s.hold(None);
  s.step(7);
  let f = settled(&s);
  check(&f, &mut reference, "released");
  assert_eq!((s.status().held, s.status().hold_refused), (None, None));
}

/// A session whose thread stops on a panic says so and why, and what waits on it gets an answer:
/// `try_` calls an `Err`, the status the message, frames the last one; dropping it ends at once.
#[test]
fn a_session_that_stopped_says_so() {
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(64, 64, 2, 35, 93);
  let view = View::cells(0, 0, 64, 64);
  let boom: LayerFn = Arc::new(|u, _| {
    if u.generation() >= 3 {
      panic!("an overlay that fails at generation {}", u.generation());
    }
    Layer::default()
  });
  let s = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig { view, overlays: vec![Overlay::Custom(boom)], ..Default::default() });
  let before = settled(&s).seq;
  let heard = Arc::new(std::sync::atomic::AtomicU64::new(0));
  let h = heard.clone();
  s.on_frame(Arc::new(move || {
    h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
  }));
  assert_eq!(s.try_read(|u| u.generation()), Ok(0));
  assert!(s.stopped().is_none());
  s.step(5);
  let t = Instant::now();
  while s.stopped().is_none() {
    assert!(t.elapsed() < Duration::from_secs(10), "the session did not stop");
    std::thread::sleep(Duration::from_millis(2));
  }
  let why = s.stopped().unwrap();
  assert!(why.contains("an overlay that fails"), "{why}");
  assert_eq!(s.try_read(|u| u.generation()), Err(ghl::live::Stopped(why.clone())));
  assert!(s.try_with(|u| u.generation()).is_err());
  assert!(s.try_settle().is_err());
  // (the status is set after the answer to `stopped`, and the front end is told after that: once more
  // than there were frames)
  while heard.load(std::sync::atomic::Ordering::SeqCst) != s.frame().seq - before + 1 {
    assert!(t.elapsed() < Duration::from_secs(20), "the front end was not told");
    std::thread::sleep(Duration::from_millis(2));
  }
  // nothing goes on in a session that stopped with steps to run
  let st = s.status();
  assert_eq!((st.stopped, st.running, st.pending_steps, st.background.len()), (Some(why), false, 0, 0));
  let _ = s.frame();
  assert!(s.frame_after(u64::MAX - 1, Duration::from_millis(10)).is_none());
  drop(s);
}

/// The engines that ran a run of calls, each call a stride of `step`; every kind in a set.
fn engines_of(u: &mut Universe, calls: usize, step: impl Fn(&mut Universe) -> ghl::StepReport) -> Vec<EngineKind> {
  let mut seen = Vec::new();
  for _ in 0..calls {
    let r = step(u);
    for (k, t) in &r.by_engine {
      if t.generations > 0 && !seen.contains(k) {
        seen.push(*k);
      }
    }
  }
  seen
}

/// A race among the engines chosen goes to them alone, by strides and within a time budget,
/// whatever the content suits: the recursion alone where it is left alone, plain cells alone where
/// they are; a set that cannot be raced among is refused with why and changes nothing; the hold
/// stays apart (a run is held on an engine left out of the race, and let go of it races among the
/// set again); every engine given back, the universe races them all; the state is the recursion's
/// throughout.
#[test]
fn the_race_goes_only_to_the_engines_left_in_it() {
  use ghl::{LEFT_OUT, RACE_ENGINES};
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(300, 200, 2, 35, 97);
  let mut u = universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() });
  let mut reference = Reference::new(&rule, &g);
  let state = |u: &Universe, reference: &mut Reference, what: &str| {
    let r = reference.at(u.generation());
    assert_eq!(u.fingerprint(), r.fingerprint(), "{what}: the state at generation {}", u.generation());
  };
  let ok = |u: &Universe, k: EngineKind| u.engines().into_iter().find(|e| e.0 == k).unwrap().1;
  assert!(ok(&u, EngineKind::Host).is_ok() && ok(&u, EngineKind::HostCells).is_ok());
  // what cannot be raced among: refused, and nothing changes
  assert!(u.race_among(&[]).unwrap_err().contains("at least one"));
  assert!(u.race_among(&[EngineKind::GpuMemoHost]).unwrap_err().contains("not one of the race's engines"));
  let why = u.race_among(&[EngineKind::GpuSharedTile, EngineKind::GpuMemo]).unwrap_err();
  assert!(why.contains("none of the engines given can run") && why.contains("GPU"), "{why}");
  assert!(u.left_out().is_empty());
  // the recursion alone: no stride or trial goes to plain cells, though the content suits them
  u.race_among(&[EngineKind::Host]).unwrap();
  assert_eq!(u.left_out(), vec![EngineKind::HostCells, EngineKind::GpuPlain, EngineKind::GpuSharedTile, EngineKind::GpuMemo]);
  assert_eq!(u.held(), None, "a race of one is not a hold");
  assert_eq!(ok(&u, EngineKind::HostCells), Err(LEFT_OUT.to_string()));
  assert!(ok(&u, EngineKind::GpuPlain).unwrap_err().contains("GPU"), "the machine's reason comes first");
  assert!(ok(&u, EngineKind::Host).is_ok());
  let ran = engines_of(&mut u, 24, |u| u.advance(64));
  assert_eq!(ran, vec![EngineKind::Host], "strides of the recursion alone");
  let ran = engines_of(&mut u, 30, |u| u.step_within(Duration::from_millis(4), 256));
  assert_eq!(ran, vec![EngineKind::Host], "a time budget of the recursion alone");
  state(&u, &mut reference, "the recursion alone");
  // held on plain cells, left out of the race: the hold takes; let go of, the recursion alone again
  u.hold(Some(EngineKind::HostCells)).unwrap();
  assert_eq!(u.held(), Some(EngineKind::HostCells));
  let ran = engines_of(&mut u, 8, |u| u.advance(64));
  assert_eq!(ran, vec![EngineKind::HostCells], "held on plain cells");
  state(&u, &mut reference, "held on plain cells");
  u.hold(None).unwrap();
  let ran = engines_of(&mut u, 8, |u| u.advance(64));
  assert_eq!(ran, vec![EngineKind::Host], "the hold let go of: the race among the set");
  // plain cells alone: they take the state, and the recursion runs none of it
  u.race_among(&[EngineKind::HostCells, EngineKind::GpuMemo]).unwrap();
  assert_eq!(u.left_out(), vec![EngineKind::Host, EngineKind::GpuPlain, EngineKind::GpuSharedTile]);
  let ran = engines_of(&mut u, 16, |u| u.advance(64));
  assert_eq!(ran, vec![EngineKind::HostCells], "strides of plain cells alone");
  let ran = engines_of(&mut u, 20, |u| u.step_within(Duration::from_millis(4), 256));
  assert_eq!(ran, vec![EngineKind::HostCells], "a time budget of plain cells alone");
  assert_eq!(u.holder(), EngineKind::HostCells);
  state(&u, &mut reference, "plain cells alone");
  // the recursion alone again: plain cells hold the state and are left out, so it comes home
  u.race_among(&[EngineKind::Host]).unwrap();
  assert_eq!(u.holder(), EngineKind::Host, "the state came home");
  let ran = engines_of(&mut u, 8, |u| u.advance(64));
  assert_eq!(ran, vec![EngineKind::Host]);
  // every engine given back: none is left out, and the universe races as one never told
  u.race_among(&RACE_ENGINES).unwrap();
  assert!(u.left_out().is_empty());
  assert!(u.engines().iter().take(2).all(|e| e.1.is_ok()));
  engines_of(&mut u, 20, |u| u.step_within(Duration::from_millis(4), 256));
  state(&u, &mut reference, "every engine again");
}

/// A session races among the engines chosen: its status says which are left out, or why a choice
/// was refused; frames come from the engines of the race alone, each the universe at its
/// generation; every engine given back, none is left out.
#[test]
fn a_session_races_among_the_engines_chosen() {
  use ghl::{LEFT_OUT, RACE_ENGINES};
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(200, 160, 2, 35, 99);
  let mut reference = Reference::new(&rule, &g);
  let view = View::cells(-10, -10, 220, 180);
  let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view, speed: Speed::PerSecond(400.0), frame_interval: Duration::from_millis(4), ..Default::default() });
  assert!(s.status().left_out.is_empty());
  for (among, k) in [(EngineKind::Host, EngineKind::HostCells), (EngineKind::HostCells, EngineKind::Host)] {
    s.race_among(&[among]);
    settled(&s);
    let st = s.status();
    assert!(st.left_out.contains(&k) && !st.left_out.contains(&among), "{:?}", st.left_out);
    assert_eq!((st.held, st.among_refused.clone()), (None, None));
    let engines = s.engines();
    assert_eq!(engines.iter().find(|e| e.0 == k).unwrap().1, Err(LEFT_OUT.to_string()), "{engines:?}");
    s.play();
    let t = Instant::now();
    let mut seq = settled(&s).seq;
    let mut frames = 0;
    while t.elapsed() < Duration::from_millis(500) {
      let Some(f) = s.frame_after(seq, Duration::from_millis(100)) else { continue };
      seq = f.seq;
      frames += 1;
      assert_eq!(f.holder, among, "frame {} of a race among {among:?}", f.seq);
      if frames % 10 == 1 {
        check(&f, &mut reference, &format!("a race among {among:?}"));
      }
    }
    s.pause();
    check(&settled(&s), &mut reference, &format!("a race among {among:?}, paused"));
    assert!(frames >= 10, "{frames} frames of a race among {among:?}");
  }
  // refused: why, and the choice in force stays
  s.race_among(&[]);
  settled(&s);
  let st = s.status();
  assert!(st.among_refused.as_deref().is_some_and(|w| w.contains("at least one")), "{:?}", st.among_refused);
  assert_eq!(st.left_out.first(), Some(&EngineKind::Host));
  // every engine given back
  s.race_among(&RACE_ENGINES);
  s.step(9);
  let f = settled(&s);
  check(&f, &mut reference, "every engine again");
  let st = s.status();
  assert_eq!((st.left_out.clone(), st.among_refused.clone()), (Vec::new(), None));
}


/// The population in the status is that of the state the session rests on: counted again once a
/// run's last strides or an edit come within a quarter of a second of the last count, though
/// nothing reports after them (squares.rle stepped to generation 20,480 once said 94,857 of
/// 94,849 cells for good).
#[test]
fn the_status_counts_the_population_it_rests_on() {
  let text = ghl::io::read_text(sources::pattern("hutton32-computer/misc/squares.rle")).unwrap();
  let (g, rule) = ghl::io::read_rle(&text).unwrap();
  let rule = Rule::named(if rule.is_empty() { "Hutton32b" } else { &rule }).unwrap();
  let s = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig { view: View::cells(0, 0, 256, 256), ..Default::default() });
  let at_rest = |s: &Session, what: &str| {
    settled(s);
    let st = s.status();
    let exact = s.read(|u| u.population());
    assert_eq!(st.population, exact, "{what}: the status's population at generation {}", st.generation);
  };
  for n in [20480, 1, 63, 4096] {
    s.step(n);
    at_rest(&s, &format!("a step of {n}"));
  }
  // an edit right after a count
  s.step(1);
  settled(&s);
  s.edit(vec![((10, 10), 1), ((11, 10), 1), ((12, 10), 1)]);
  at_rest(&s, "an edit");
  s.rewind();
  at_rest(&s, "a rewind");
}

/// A universe clocks its strides: each call's wall time adds up, a pause between calls and an
/// edit keep the clock, and a restore or a clear sets it back to zero.
#[test]
fn a_universe_clocks_its_strides() {
  let rule = Rule::named("B3/S23").unwrap();
  let mut u = universe(&rule, &soup(200, 200, 2, 35, 75), Config::cpu());
  assert_eq!(u.ran(), Duration::ZERO, "a new universe");
  let kept = u.snapshot();
  let mut calls = Duration::ZERO;
  let t = Instant::now();
  u.step(64);
  calls += t.elapsed();
  let stepped = u.ran();
  assert!(stepped > Duration::ZERO && stepped <= calls, "{stepped:?} of {calls:?}");
  std::thread::sleep(Duration::from_millis(50));
  u.set_cells(&[((5, 5), 1), ((6, 5), 1), ((7, 5), 1)]);
  assert_eq!(u.ran(), stepped, "a pause and an edit keep the clock");
  let t = Instant::now();
  u.advance(256);
  calls += t.elapsed();
  let t = Instant::now();
  u.step_within(Duration::from_millis(20), 1 << 20);
  calls += t.elapsed();
  let ran = u.ran();
  assert!(ran > stepped && ran <= calls && calls - ran < Duration::from_millis(5), "{ran:?} of {calls:?}");
  u.restore(&kept).unwrap();
  assert_eq!(u.ran(), Duration::ZERO, "a restore");
  u.step(1);
  assert!(u.ran() > Duration::ZERO);
  u.clear();
  assert_eq!(u.ran(), Duration::ZERO, "a clear");
}

/// Plain cells out on a race's trial are still the universe's: they can run here, and a hold on
/// them is taken (the trial ends and they come home), as is a race among them. (While a trial
/// had their tiles, they were said to be no plain cells for the rule, and the hold was refused.)
#[test]
fn plain_cells_out_on_a_trial_can_be_held() {
  let text = ghl::io::read_text(sources::pattern("hutton32-computer/misc/squares.rle")).unwrap();
  let (g, rule) = ghl::io::read_rle(&text).unwrap();
  let rule = Rule::named(if rule.is_empty() { "Hutton32b" } else { &rule }).unwrap();
  let mut u = universe(&rule, &g, Config::cpu());
  let mut reference = universe(&rule, &g, Config::cpu());
  // strides until plain cells are out on a trial: what the universe says of its engines then
  let on_trial = |u: &mut Universe| {
    let t = Instant::now();
    loop {
      assert!(t.elapsed() < Duration::from_secs(20), "no trial of plain cells came");
      u.race_soon();
      u.advance(64);
      if u.background().iter().any(|a| matches!(a, ghl::Activity::Racing { challengers, .. } if challengers.contains(&EngineKind::HostCells))) {
        let engines = u.engines();
        assert!(engines.iter().any(|e| e.0 == EngineKind::HostCells && e.1.is_ok()), "plain cells on a trial: {engines:?}");
        return;
      }
    }
  };
  let held_by_plain_cells = |u: &mut Universe, reference: &mut Universe, what: &str| {
    for _ in 0..4 {
      u.advance(64);
    }
    assert_eq!(u.holder(), EngineKind::HostCells, "{what}");
    reference.step(u.generation() - reference.generation());
    assert_eq!(u.fingerprint(), reference.fingerprint(), "{what}: the state at generation {}", u.generation());
  };
  on_trial(&mut u);
  u.hold(Some(EngineKind::HostCells)).expect("a hold on plain cells out on a trial");
  assert!(u.background().is_empty(), "the trial ended: {:?}", u.background());
  held_by_plain_cells(&mut u, &mut reference, "held");
  // a race among plain cells alone, chosen while they are out on a trial
  u.hold(None).unwrap();
  on_trial(&mut u);
  u.race_among(&[EngineKind::HostCells]).expect("a race among plain cells out on a trial");
  held_by_plain_cells(&mut u, &mut reference, "racing among plain cells alone");
}

/// The engines a session's run can be held on here, by the universe itself.
fn holdable(rule: &Rule, config: &Config) -> Vec<EngineKind> {
  let mut u = Universe::new(rule.clone(), config.clone()).unwrap();
  [EngineKind::Host, EngineKind::HostCells, EngineKind::GpuSharedTile, EngineKind::GpuPlain, EngineKind::GpuMemo].into_iter().filter(|&e| u.hold(Some(e)).is_ok()).collect()
}

/// The reference goes back (or forward) to a state of its own, by the recursion's snapshots.
fn back(reference: &mut Reference, to: &ghl::Snapshot) {
  reference.u.restore(to).unwrap();
}

/// A session with a GPU where there is one.
fn gpu_config() -> Config {
  #[cfg(feature = "gpu")]
  if ghl::GpuContext::new().is_ok() {
    return Config { engines: ghl::Engines::Gpu, calibrate: false, ..Config::default() };
  }
  Config::cpu()
}

/// A race asked for through a session is held whatever drives it: a pace of its own, full speed, a
/// run of steps; from the start of a run after a rewind, and later on.
#[test]
fn a_race_asked_for_is_held_at_every_speed() {
  let path = sources::pattern("presets/hutton32b_8bit_counter.rle");
  let (counter, _) = ghl::io::read_rle(&ghl::io::read_text(path).unwrap()).unwrap();
  // (the counter is the recursion's, the soup plain cells')
  let cases = [("the counter", Rule::named("Hutton32b").unwrap(), counter, EngineKind::Host), ("a soup", Rule::named("B3/S23").unwrap(), soup(900, 900, 2, 35, 97), EngineKind::HostCells)];
  for (name, rule, g, king) in cases {
    let s = Session::new(universe(&rule, &g, Config { detect_cycles: false, ..Config::cpu() }), SessionConfig { view: View::cells(0, 0, 200, 200), frame_interval: Duration::from_millis(4), ..Default::default() });
    let ask = |s: &Session| {
      s.with(|u| {
        u.race_again();
        u.race_records(None).last().map_or(0, |r| r.seq)
      })
    };
    let held = |s: &Session, seq: u64, what: &str| {
      let t = Instant::now();
      loop {
        if let Some(d) = s.read(move |u| u.race_records(Some(seq))).into_iter().find(|r| r.duel) {
          return d;
        }
        assert!(t.elapsed() < Duration::from_secs(10), "{name}, {what}: a race was asked for, and none was held: {:?}", s.status());
        std::thread::sleep(Duration::from_millis(5));
      }
    };
    for speed in [Speed::Stride(8), Speed::Max] {
      s.set_speed(speed);
      s.rewind();
      let seq = ask(&s);
      s.play();
      held(&s, seq, &format!("{speed:?}, from the start"));
      // while it plays, once the engine that is king of such content holds the state
      let t = Instant::now();
      while speed == Speed::Max && s.read(|u| u.holder()) != king {
        assert!(t.elapsed() < Duration::from_secs(20), "guard: {name}: {:?}", s.status());
        std::thread::sleep(Duration::from_millis(5));
      }
      let seq = ask(&s);
      held(&s, seq, &format!("{speed:?}, while it plays"));
      s.pause();
      s.settle();
    }
    s.rewind();
    let seq = ask(&s);
    s.step(5000);
    s.settle();
    assert!(s.read(move |u| u.race_records(Some(seq))).iter().any(|r| r.duel), "{name}: a race asked for before 5,000 steps");
    let mut v = Reference::new(&rule, &g);
    assert_eq!(s.read(|u| (u.generation(), u.fingerprint())), (5000, v.at(5000).fingerprint()), "{name}");
  }
}

/// Strokes made while the universe plays, each between two kept states, and every one of the
/// states come back to afterwards, backwards and forwards and then in no order, whichever engine
/// holds the state: the frame after each is the reference's at the state's generation, with the
/// edits made before it and none made after.
#[test]
fn kept_states_come_back_whoever_holds_the_state() {
  let config = gpu_config();
  for (rule, g) in rules() {
    for engine in holdable(&rule, &config) {
      let what = format!("{} on {engine:?}", rule.name());
      let view = View { x: -40, y: -40, w: 260, h: 220, level: 0 };
      let s = Session::new(universe(&rule, &g, config.clone()), SessionConfig { view, frame_interval: Duration::from_millis(4), ..Default::default() });
      s.hold(Some(engine));
      let mut reference = Reference::new(&rule, &g);
      // (a kept state, and the reference's own)
      let mut kept: Vec<(ghl::Kept, ghl::Snapshot)> = Vec::new();
      let states = rule.states() as u8;
      s.play();
      for stroke in 0..4i64 {
        // (on from the generation of the last stroke)
        let (from, t) = (s.status().generation, Instant::now());
        while s.status().generation < from + 20 && t.elapsed() < Duration::from_secs(5) {
          std::thread::sleep(Duration::from_millis(1));
        }
        assert!(s.status().generation > from, "{what}: the session stands at {from}");
        let before = s.keep();
        // two parts of a stroke, at whatever generations the session has come to; the second sets a
        // cell of the first again, and one far from the rest
        let first: Cells = (0..9).map(|i| ((30 + 7 * i, 20 + 11 * stroke), 1 + (i as u8 + stroke as u8) % (states - 1))).collect();
        let second: Cells = vec![((30, 20 + 11 * stroke), 0), ((-300 - stroke, 7), states - 1), ((31, 21 + 11 * stroke), 1)];
        let mut at = [0; 2];
        for (k, cells) in [&first, &second].into_iter().enumerate() {
          let cells = cells.clone();
          at[k] = s.with(move |u| {
            u.set_cells(&cells);
            u.generation()
          });
        }
        let after = s.keep();
        s.pause();
        s.settle();
        for (k, edits) in [(before, [(at[0], first), (at[1], second)]), (after, Default::default())] {
          reference.at(k.generation().unwrap());
          kept.push((k, reference.u.snapshot()));
          for (at, cells) in edits.into_iter().filter(|e| !e.1.is_empty()) {
            reference.at(at);
            reference.u.set_cells(&cells);
          }
        }
        check(&settled(&s), &mut reference, &format!("{what}, after stroke {stroke}"));
        s.play();
      }
      s.pause();
      s.settle();
      let n = kept.len();
      let order: Vec<usize> = (0..n).rev().chain(0..n).chain([3, 7, 0, 5, 5, 2]).collect();
      for i in order {
        let (k, state) = &kept[i];
        s.go_to(k);
        let f = settled(&s);
        assert_eq!(Some(f.generation), k.generation(), "{what}: state {i}");
        assert!(!k.is_gone());
        back(&mut reference, state);
        check(&f, &mut reference, &format!("{what}, back at state {i}"));
        // and on from there
        s.step(7);
        check(&settled(&s), &mut reference, &format!("{what}, on from state {i}"));
      }
    }
  }
}

/// Edits of a paused universe through the session's own command, kept between: each state is the
/// one before it with its edits; two kept with nothing between are one; and an edit undone at the
/// generation a rewind goes to is undone for the rewind too.
#[test]
fn kept_states_of_a_paused_session() {
  let config = gpu_config();
  let (rule, g) = rules().remove(1);
  for engine in holdable(&rule, &config) {
    let what = format!("{} on {engine:?}", rule.name());
    let view = View { x: -40, y: -40, w: 260, h: 220, level: 0 };
    let s = Session::new(universe(&rule, &g, config.clone()), SessionConfig { view, ..Default::default() });
    s.hold(Some(engine));
    s.step(64);
    s.settle();
    s.set_origin();
    let mut reference = Reference::new(&rule, &g);
    reference.at(64);
    let mut kept = vec![(s.keep(), reference.u.snapshot())];
    for i in 0..5i64 {
      let cells: Cells = vec![((i * 13, 9), 1), ((i * 13 + 1, 9), 1), ((i * 13, 9), (i % 2) as u8), ((-9, i), 200)];
      s.edit(cells.clone());
      let clean: Cells = cells.into_iter().map(|(p, v)| (p, if v == 200 { 0 } else { v })).collect();
      reference.u.set_cells(&clean);
      kept.push((s.keep(), reference.u.snapshot()));
      kept.push((s.keep(), reference.u.snapshot()));
    }
    let order: Vec<usize> = (0..kept.len()).rev().chain(0..kept.len()).collect();
    for i in order {
      s.go_to(&kept[i].0);
      back(&mut reference, &kept[i].1);
      check(&settled(&s), &mut reference, &format!("{what}, state {i}"));
      // (the state gone to is what the rewind brings back)
      s.step(5);
      s.settle();
      s.rewind();
      let f = settled(&s);
      assert_eq!(f.generation, 64);
      check(&f, &mut reference, &format!("{what}, rewound to state {i}"));
    }
    // a handle dropped, and one of another session, which this one does not know
    let last = kept.pop().unwrap().0;
    kept.clear();
    let other = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig::default());
    other.go_to(&last);
    other.settle();
    assert_eq!(other.status().generation, 0);
    s.go_to(&last);
    s.settle();
    assert_eq!(s.status().generation, 64);
  }
}

/// States kept as fast as a front end can ask for them while the engines race for a universe at
/// full speed, some let go of at once: `keep` never waits, each state that is left comes back as
/// the reference has it, and with room for a few only the oldest are gone and say so.
#[test]
fn kept_states_of_a_race_within_their_room() {
  let base = gpu_config();
  let roomy = ghl::Tuning::default().memory.kept_share;
  // (the engine held, the memory of the universe, the share of it for what is kept)
  let cases = [(None, 1u64 << 30, roomy, false), (Some(EngineKind::HostCells), 64 << 20, 0.004, true), (Some(EngineKind::Host), 3 << 18, roomy, true)];
  for (engine, limit, share, tight) in cases {
    let what = format!("{engine:?} within {limit} bytes");
    let rule = Rule::named("B3/S23").unwrap();
    let g = soup(260, 220, 2, 35, 77);
    let mut config = Config { host_memory_limit: limit, ..base.clone() };
    config.tuning.memory.kept_share = share;
    let view = View { x: -100, y: -100, w: 460, h: 420, level: 0 };
    let s = Session::new(universe(&rule, &g, config), SessionConfig { view, frame_interval: Duration::from_millis(2), ..Default::default() });
    s.hold(engine);
    s.set_speed(Speed::PerSecond(3000.0));
    s.play();
    let mut kept = Vec::new();
    let mut slowest = Duration::ZERO;
    for i in 0..90 {
      std::thread::sleep(Duration::from_millis(6));
      let t = Instant::now();
      let k = s.keep();
      slowest = slowest.max(t.elapsed());
      if i % 5 != 4 {
        kept.push(k);
      }
    }
    s.pause();
    s.settle();
    assert!(slowest < Duration::from_millis(50), "{what}: a call to keep took {slowest:?}");
    let mut reference = Reference::new(&rule, &g);
    let mut gone = 0;
    for (i, k) in kept.iter().enumerate() {
      let at = k.generation().expect("its turn has come");
      let before = s.status().generation;
      s.go_to(k);
      let f = settled(&s);
      if k.is_gone() {
        assert_eq!(f.generation, before, "{what}: state {i} is gone and nothing changes");
        gone += 1;
      } else {
        assert_eq!(f.generation, at, "{what}: state {i}");
        check(&f, &mut reference, &format!("{what}: state {i}"));
      }
    }
    assert!(!kept[kept.len() - 1].is_gone(), "{what}: the newest");
    assert_eq!(gone > 0, tight, "{what}: {gone} gone");
    // (the oldest go first)
    let first = kept.iter().position(|k| !k.is_gone()).unwrap();
    assert!(kept[first..].iter().filter(|k| k.is_gone()).count() == 0 || engine == Some(EngineKind::Host), "{what}");
  }
}

/// A kept state as a universe of its own, asked for on another thread while the session plays,
/// steps and stands, whichever engine holds the state: it is the reference's at that generation, it
/// runs on and is saved by itself, and the session goes on as if nobody had asked.
#[test]
fn a_kept_state_becomes_a_universe_of_its_own() {
  let config = gpu_config();
  for (rule, g) in rules().into_iter().take(2) {
    let engines: Vec<Option<EngineKind>> = holdable(&rule, &config).into_iter().map(Some).chain([None]).collect();
    for engine in engines {
      let what = format!("{} on {engine:?}", rule.name());
      let s = Session::new(universe(&rule, &g, config.clone()), SessionConfig { frame_interval: Duration::from_millis(2), ..Default::default() });
      s.hold(engine);
      let mut reference = Reference::new(&rule, &g);
      let mut look = |s: &Session, k: &ghl::Kept, when: &str| {
        let mut u = s.copy_of(k).unwrap();
        assert_eq!(Some(u.generation()), k.generation(), "{what}, {when}");
        let r = reference.at(u.generation());
        assert_eq!((u.fingerprint(), u.population(), u.bounding_box()), (r.fingerprint(), r.population(), r.bounding_box()), "{what}, {when}: the copy");
        assert_eq!(u.rule(), rule);
        let mut text = Vec::new();
        u.save(ghl::Format::Macrocell, &mut text).unwrap();
        assert!(text.starts_with(b"[M2]"));
        let at = u.generation();
        u.step(17);
        assert_eq!(u.fingerprint(), reference.at(at + 17).fingerprint(), "{what}, {when}: the copy runs on");
      };
      let start = s.keep();
      look(&s, &start, "at the start");
      s.play();
      while s.status().generation < 30 {
        std::thread::sleep(Duration::from_millis(1));
      }
      let mid = s.keep();
      let t = Instant::now();
      look(&s, &mid, "while it plays");
      assert!(t.elapsed() < Duration::from_secs(20), "{what}: {:?}", t.elapsed());
      s.pause();
      s.settle();
      // (steps asked for are run to their end, whoever asks for a copy meanwhile)
      let from = s.status().generation;
      s.step(3000);
      let k = s.keep();
      look(&s, &k, "while it steps");
      s.settle();
      let st = s.status();
      assert_eq!((st.generation, st.origin, st.running, st.pending_steps), (from + 3000, 0, false, 0), "{what}");
      let last = s.keep();
      let copy = s.copy_of(&last).unwrap();
      assert_eq!(s.read(|u| u.fingerprint()), copy.fingerprint(), "{what}, at rest");
      // a rewind and a state gone to are the session's own, not the copy's
      s.go_to(&mid);
      s.settle();
      assert_eq!(copy.generation(), from + 3000);
      let other = Session::new(universe(&rule, &g, Config::cpu()), SessionConfig::default());
      assert!(other.copy_of(&mid).is_err_and(|e| e.to_string().contains("gone")), "{what}: another session's");
    }
  }
}

/// A state of a universe far too large for its cells to be written out, in the quadtree: its nodes
/// are what is copied. And a memo that is reclaimed again and again while a state is read out of it.
#[test]
fn a_copy_of_a_state_is_its_nodes() {
  let mc = "[M2] (golly)\n#R B3/S23\n$..**$..**$\n".to_string() + &(1..50).map(|l| format!("{} {l} {l} {l} {l}\n", l + 3)).collect::<String>();
  let mut u = Universe::new(Rule::named("B3/S23").unwrap(), Config::cpu()).unwrap();
  u.load(&Pattern::Macrocell(ghl::Macrocell::parse(&mc).unwrap()), (0, 0)).unwrap();
  // (told by the file it is saved as: a fingerprint goes through its cells)
  let saved = |u: &Universe| {
    let mut text = Vec::new();
    u.save(ghl::Format::Macrocell, &mut text).unwrap();
    text
  };
  let want = (saved(&u), u.population(), u.bounding_box());
  let s = Session::new(u, SessionConfig::default());
  let k = s.keep();
  let t = Instant::now();
  let copy = s.copy_of(&k).unwrap();
  assert!((saved(&copy), copy.population(), copy.bounding_box()) == want);
  assert_eq!(copy.population(), 4u128 << (2 * 49));
  assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());

  // (large enough to be read out over several strides, in a memory that a few of them fill)
  let g = soup(900, 900, 2, 35, 5);
  let rule = Rule::named("B3/S23").unwrap();
  let config = Config { host_memory_limit: 24 << 20, ..Config::cpu() };
  let s = Session::new(universe(&rule, &g, config), SessionConfig { frame_interval: Duration::from_millis(2), ..Default::default() });
  s.hold(Some(EngineKind::Host));
  s.play();
  let mut reference = Reference::new(&rule, &g);
  for _ in 0..4 {
    let (from, t) = (s.status().generation, Instant::now());
    while s.status().generation < from + 64 && t.elapsed() < Duration::from_secs(3) {
      std::thread::sleep(Duration::from_millis(1));
    }
    let k = s.keep();
    let copy = s.copy_of(&k).unwrap();
    assert_eq!(copy.fingerprint(), reference.at(copy.generation()).fingerprint(), "at generation {}", copy.generation());
  }
  assert!(s.read(|u| u.stats().reclaims) > 0);
}
