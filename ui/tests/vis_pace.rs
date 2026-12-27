//! What the visuals cost the session, how often their data are fetched, and how close behind the
//! viewport they keep (ui/spec.html, Visuals, in general: its cost and its rate, the generation its
//! data are of).

use crate::common;

use std::time::{Duration, Instant};

use common::{e2e::*, vis::*, *};
use egui::vec2;
use ghl_ui::{
  app::{
    pace::BUDGET,
    visuals::{Fetch, KEEPS_UP},
    App, AppConfig, Command, PanelCmd,
  },
  compose::vis::{
    self,
    marks::{Ask, Mark},
    Light, Pen,
  },
  vis::VisId,
};

/// Each of these measures the wall's time: one at a time.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn alone() -> std::sync::MutexGuard<'static, ()> {
  ALONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A soup of Life `size` cells a side on plain cells, playing as fast as it goes, the session's
/// frames `frame` apart, `opened` over it.
fn soup(size: u32, frame: Duration, opened: &[VisId]) -> App {
  let window = vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { size: window, engines: ghl::Config::cpu(), settings: apart(window), frame_interval: frame, ..Default::default() });
  a.apply(Command::value("file.soup", &format!("{size} B3/S23 7")));
  hold(&mut a, ghl::EngineKind::HostCells);
  for (k, &v) in opened.iter().enumerate() {
    open(&mut a, v);
    place(&mut a, v, 40.0 + 500.0 * (k % 5) as f32, 80.0, v.info().steps[1]);
  }
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  a
}

/// What each visual was behind the viewport by at every tick of `secs`, and how many new data came to
/// each.
fn watched(a: &mut App, of: &[VisId], secs: f64) -> Vec<(VisId, Vec<f64>, u32)> {
  let mut out: Vec<(VisId, Vec<f64>, u32)> = of.iter().map(|&v| (v, Vec::new(), 0)).collect();
  let mut last: Vec<Option<u64>> = vec![None; of.len()];
  let (t0, base) = (Instant::now(), a.now);
  while t0.elapsed().as_secs_f64() < secs {
    a.tick(base + t0.elapsed().as_secs_f64());
    for (k, o) in out.iter_mut().enumerate() {
      let Some(g) = Fetch::of(o.0).and_then(|f| a.visuals.got.get(&f)) else { continue };
      o.1.push(a.visuals.past(g.generation, a.now));
      if last[k].replace(g.generation) != Some(g.generation) {
        o.2 += 1;
      }
    }
    std::thread::sleep(Duration::from_millis(1));
  }
  for o in &mut out {
    o.1.sort_by(f64::total_cmp);
  }
  out
}

fn every(a: &App, v: VisId) -> f64 {
  a.visuals.pace.lock().unwrap().every(Fetch::of(v).unwrap()).as_secs_f64()
}

/// The words of a visual's foot after its generation.
fn cost_words(a: &App, v: VisId) -> String {
  vis::cost_words(drawn(a, v).expect("drawn").got.as_ref().expect("its data"), 1)
}

/// spec: vis.live
/// spec: vis.cost
#[test]
fn at_full_speed_a_visual_keeps_a_tenth_of_a_second_behind_the_viewport_and_says_how_often_it_is_fetched() {
  let _alone = alone();
  let of = [VisId::Word, VisId::Strips, VisId::Tiles, VisId::Gate];
  let mut a = soup(512, Duration::from_millis(2), &of);
  wait(&mut a, Duration::from_secs(20), |a, _| of.iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  run_for(&mut a, 0.5);
  // (a machine busy with other work holds its threads up: one of five rounds has it as it is)
  let mut wrong = Vec::new();
  for _ in 0..5 {
    let g0 = a.session.status().generation;
    let secs = 2.0;
    let seen = watched(&mut a, &of, secs);
    let run = a.session.status().generation - g0;
    assert!(run > 200, "guard: it ran {run} generations meanwhile");
    wrong.clear();
    for (v, behind, n) in seen {
      let (half, worst) = (behind[behind.len() / 2], behind[behind.len() * 95 / 100]);
      let e = every(&a, v);
      // (where its cost lets it be fetched so often)
      if e <= 0.05 && (half > KEEPS_UP || worst > 2.0 * KEEPS_UP) {
        wrong.push(format!("{}: {half:.3} s behind at the middle, {worst:.3} s at the worst, fetched every {e:.3} s", v.name()));
      }
      // what it says is how often its data came
      let words = cost_words(&a, v);
      let hz = n as f64 / secs;
      let said: f64 = words.split(" Hz").next().and_then(|w| w.parse().ok()).unwrap_or_else(|| panic!("{}: a rate in \"{words}\"", v.name()));
      if (said - hz).abs() > 0.35 * hz + 3.0 {
        wrong.push(format!("{}: \"{words}\" for {hz:.1} a second", v.name()));
      }
      assert!(hz <= 66.0, "{}: no more often than any is: {hz:.1}", v.name());
    }
    if wrong.is_empty() {
      return;
    }
  }
  panic!("{}", wrong.join("\n"));
}

/// spec: vis.cost
#[test]
fn all_the_visuals_together_keep_to_their_budget_of_the_sessions_thread() {
  // a display of 60 frames a second, and a universe large enough that its tiles and its cells in view
  // cost more than their share of 0.3 ms a frame
  let _alone = alone();
  let of = [VisId::Word, VisId::Tiles, VisId::Selection, VisId::Gate, VisId::TableLoads];
  let frame = Duration::from_micros(16_667);
  let mut a = soup(2048, frame, &of);
  wait(&mut a, Duration::from_secs(60), |a, _| of.iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  run_for(&mut a, 2.0);
  let spent = |a: &App| -> f64 { a.visuals.fetch_costs.values().map(|c| c.session.total).sum::<f64>() / 1e3 };
  let (s0, secs) = (spent(&a), 4.0);
  let seen = watched(&mut a, &of, secs);
  let share = (spent(&a) - s0) / secs;
  let allowed = BUDGET.as_secs_f64() / frame.as_secs_f64();
  let planned = a.visuals.pace.lock().unwrap().share_taken();
  assert!(planned <= allowed * 1.001, "planned {planned:.4} of the thread, {allowed:.4} allowed");
  assert!(share <= allowed * 2.0, "they took {share:.4} of the thread, {allowed:.4} allowed");
  // the dear ones give way, and say so: fewer times a second, and how far behind that leaves them
  let dear: Vec<&(VisId, Vec<f64>, u32)> = seen.iter().filter(|o| every(&a, o.0) > 0.12).collect();
  assert!(!dear.is_empty(), "guard: one costs more than its share: {:?}", of.map(|v| every(&a, v)));
  assert!(every(&a, VisId::Word) < 0.025, "the word's costs little, and is fetched as often as any: {:?}", a.visuals.pace.lock().unwrap());
  let (v, _, n) = dear[0];
  assert!(*n as f64 / secs < 12.0, "{}: {n} times in {secs} s", v.name());
  let words = cost_words(&a, *v);
  let hz: f64 = words.split(" Hz").next().and_then(|w| w.parse().ok()).unwrap_or_else(|| panic!("a rate in \"{words}\""));
  assert!(hz < 12.0, "{words}");
  let behind = drawn(&a, *v).unwrap().behind.expect("it lags for longer than keeping up allows");
  assert!((0.1..5.0).contains(&behind), "{behind}");
  let (mut h, _rs) = harness(a);
  h.run_steps(1);
  let foot = foot(&mut h, *v);
  assert!(foot.starts_with("generation ") && foot.contains(" s behind") && foot.contains(" ms"), "{foot}");
}

/// What a visual reads at a point.
fn read_at(h: &mut H, v: VisId, at: egui::Pos2) -> Option<Mark> {
  let pics = h.state_mut().app.vis_pics();
  let w = h.state();
  let d = drawn(&w.app, v).expect("drawn");
  let palette = w.app.settings.palettes.of(&w.app.doc.rule);
  let mut pen = Pen::new(&w.faces, w.app.scale, [1024.0, 1024.0], pics.as_deref(), Light::NONE, w.app.now, &palette);
  vis::asked(&mut pen, &d, Ask::At(at))
}

/// spec: vis.live
/// spec: vis.cost
#[test]
fn the_foot_says_how_far_behind_a_visual_is_and_reads_in_full() {
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 200.0, vec2(860.0, 480.0));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  // at rest: the viewport's generation, fetched as every frame is made
  assert_eq!(drawn(&h.state().app, VisId::Word).unwrap().behind, None);
  let f = foot(&mut h, VisId::Word);
  assert!(f.starts_with("generation 2,048") && f.contains("fetched every frame · ") && !f.contains("behind"), "{f}");
  // its foot is read as any mark is
  let r = drawn(&h.state().app, VisId::Word).unwrap().rect;
  let left = read_at(&mut h, VisId::Word, r.left_bottom() + vec2(40.0, -20.0)).expect("the generation").reading;
  assert_eq!((left.value.as_str(), left.against.as_deref()), ("generation 2,048", Some("the viewport's, or less than a tenth of a second behind it")));
  let right = read_at(&mut h, VisId::Word, r.right_bottom() + vec2(-40.0, -20.0)).expect("its cost").reading;
  assert!(right.value.ends_with(" ms") && right.name == "of the session's thread, to fetch its data", "{right:?}");
  assert!(right.against.as_deref().unwrap().ends_with("all the visuals together have 0.3 ms a frame"), "{right:?}");
  // running, with data the viewport went past a third of a second ago
  let a = &mut h.state_mut().app;
  a.apply(Command::act("run.play"));
  wait(a, Duration::from_secs(30), |a, _| a.session.status().running).expect("it plays");
  a.visuals.got.get_mut(&Fetch::Word).unwrap().stale = 0.34;
  let d = drawn(a, VisId::Word).unwrap();
  assert_eq!(d.behind, Some(0.4));
  let words = |h: &mut H, d: &ghl_ui::app::visuals::VisDraw| written(h, VisId::Word, |pen, _| vis::draw_foot(pen, d));
  let f = words(&mut h, &d);
  assert!(f.contains(" · 0.4 s behind"), "{f}");
  // where its panel has no room for it, the generation alone
  let mut small = d.clone();
  small.rect = egui::Rect::from_min_size(d.rect.min, vec2(190.0, 104.0));
  small.step = 0;
  let f = words(&mut h, &small);
  assert!(!f.contains("behind") && f.starts_with("generation "), "{f}");
  // held still, it says that and not how late it is
  h.state_mut().app.apply(Command::act("vis.hold"));
  let d = drawn(&h.state().app, VisId::Word).unwrap();
  assert!(d.still && d.behind.is_none());
}

/// spec: vis.live
#[test]
fn how_far_past_a_generation_the_viewport_is_goes_by_when_it_first_was() {
  let v = ghl_ui::app::visuals::Visuals { viewport_log: [(1.0, 10), (1.5, 20), (2.0, 21), (2.25, 40)].into_iter().collect(), ..Default::default() };
  assert_eq!(v.past(40, 3.0), 0.0, "the one it shows");
  assert_eq!(v.past(50, 3.0), 0.0, "one it has not come to");
  assert_eq!(v.past(21, 3.0), 0.75);
  assert_eq!(v.past(20, 3.0), 1.0);
  assert_eq!(v.past(15, 3.0), 1.5, "between two it showed: since the second");
  assert_eq!(v.past(3, 3.0), 2.0);
}

/// spec: vis.cost
#[test]
fn a_panel_closed_gives_its_share_back() {
  let _alone = alone();
  let mut a = soup(2048, Duration::from_micros(16_667), &[VisId::Gate, VisId::Tiles]);
  let of = [VisId::Gate, VisId::Tiles];
  wait(&mut a, Duration::from_secs(60), |a, _| of.iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  run_for(&mut a, 1.5);
  let both = every(&a, VisId::Gate);
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Tiles), "close")));
  run_for(&mut a, 1.0);
  let alone = every(&a, VisId::Gate);
  assert!(alone < both || both <= 0.0167, "{alone} s alone, {both} s beside the other");
}

/// What the panels open over a run cost it where the graphics card holds the state.
///
///     cargo test --release --offline --test alone -- what_open_panels --ignored --nocapture
#[test]
#[ignore = "a diagnosis, by hand: times"]
fn what_open_panels_cost_a_run_on_the_gpu() {
  what_they_cost("misc/squares.rle", &[VisId::Strips, VisId::Selection, VisId::Tiles]);
}

/// The visuals that are worked out from every cell in view, over a pattern that fills the display: on `squares.rle`, a fifth as large, nobody
/// saw that each of them halved the run of this one (2026-12-27).
#[test]
#[ignore = "a diagnosis, by hand: times"]
fn what_the_visuals_of_the_cells_in_view_cost_a_large_run() {
  what_they_cost("32x32 movie/32x32 movie.mc", &[VisId::TableLoads, VisId::Gate, VisId::WireShare, VisId::Transitions]);
}

/// Generations a second with none of some visuals open, each by itself and all together, in turn, and how much of the session's thread
/// their fetches took (`GHL_RATE_OF`: another pattern; `GHL_RATE_OPEN`: other visuals by their names, commas between, each with the
/// place of its rate where it is not as shipped: `Tiles@2`; `GHL_RATE_CURSOR`: with a cell cursor placed).
/// No window: what a frame takes to draw is not in it, and what a stall of the session's thread costs is less than half of what it is there.
fn what_they_cost(pattern: &str, visuals: &[VisId]) {
  const SECS: f64 = 1.5;
  let _alone = alone();
  let size = vec2(2560.0, 1440.0);
  let (_rs, hooks) = gpu_render_state();
  let path = std::env::var("GHL_RATE_OF").map_or_else(|_| hutton32(pattern), std::path::PathBuf::from);
  let of: Vec<(VisId, i32)> = std::env::var("GHL_RATE_OPEN").map_or_else(
    |_| visuals.iter().map(|&v| (v, ghl_ui::vis_set::RATE.shipped)).collect(),
    |s| {
      let one = |n: &str| {
        let (name, rate) = n.trim().split_once('@').map_or((n.trim(), ghl_ui::vis_set::RATE.shipped), |(n, r)| (n, r.parse().expect("a rate's place")));
        (ghl_ui::vis::ALL.iter().map(|i| i.id).find(|v| v.name().eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("a visual: {n}")), rate)
      };
      s.split(',').map(one).collect()
    },
  );
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::default(), settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. })).expect("the GPU's kernels");
  a.apply(Command::value("view.scale", "1"));
  // (the cell cursor on the middle of the live cells, whose tile Selection then reads at every fetch)
  if std::env::var_os("GHL_RATE_CURSOR").is_some() {
    a.cursor = a.session.with(|u| u.bounding_box()).map(|b| (b.x + (b.w / 2) as i64, b.y + (b.h / 2) as i64));
  }
  a.session.hold(Some(ghl::EngineKind::GpuSharedTile));
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  run_for(&mut a, 3.0);
  assert_eq!(a.session.status().holder, ghl::EngineKind::GpuSharedTile, "the run is held on the GPU");
  let mut sets: Vec<Vec<(VisId, i32)>> = vec![Vec::new()];
  sets.extend(of.iter().map(|&v| vec![v]));
  sets.push(of.clone());
  // (a minute and a half of it, whatever is priced)
  let rounds = (45 / sets.len()).max(3);
  let mut rates = vec![Vec::new(); sets.len()];
  let mut shares = vec![Vec::new(); sets.len()];
  let spent = |a: &App| -> f64 { a.visuals.fetch_costs.values().map(|c| c.session.total).sum::<f64>() / 1e3 };
  for round in 0..rounds {
    for k in 0..sets.len() {
      let k = (k + round) % sets.len();
      of.iter().for_each(|&(v, _)| a.apply(Command::Panel(PanelCmd::Button(vis(v), "close"))));
      for &(v, rate) in &sets[k] {
        a.settings.vis.set(v, &ghl_ui::vis_set::RATE, rate);
        open(&mut a, v);
      }
      run_for(&mut a, 0.4);
      let (g0, t0, s0) = (a.session.status().generation, Instant::now(), spent(&a));
      run_for(&mut a, SECS);
      let secs = t0.elapsed().as_secs_f64();
      rates[k].push((a.session.status().generation - g0) as f64 / secs / 1e3);
      shares[k].push(100.0 * (spent(&a) - s0) / secs);
    }
  }
  let middle = |v: &[f64]| {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
  };
  let none = middle(&rates[0]);
  for ((s, r), share) in sets.iter().zip(&rates).zip(&shares) {
    let names: Vec<String> = s.iter().map(|(v, rate)| if *rate == ghl_ui::vis_set::RATE.shipped { v.name().to_string() } else { format!("{}@{rate}", v.name()) }).collect();
    // (against the run with none of the same round, which the machine's other work held up as much)
    let against: Vec<f64> = r.iter().zip(&rates[0]).map(|(x, n)| 100.0 * (x / n - 1.0)).collect();
    println!(
      "{:>8.1}k {:>+6.1} % ({:>+5.1} % by rounds)  {:>5.2} % of the session's thread  {:?}  {}",
      middle(r),
      100.0 * (middle(r) / none - 1.0),
      middle(&against),
      middle(share),
      r.iter().map(|x| x.round()).collect::<Vec<_>>(),
      if names.is_empty() { "no panel".into() } else { names.join(", ") }
    );
  }
}
