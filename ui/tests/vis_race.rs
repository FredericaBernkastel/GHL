//! Phase 4, the session's visuals (ui/spec.html, Visuals: the engines at work): Holder and Races
//! against the session's own status and the universe's records of its races, the Engines panel's
//! rows, Film's rasters and Run lengths' timings on a copy of the universe, and their pictures at
//! every step of detail with the session their drawings play (`ui/mock/vis/data/w.js`:
//! squares.rle at full speed, at its 45th second, and the timing of its run lengths).

use crate::common::{self, session};

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use common::*;
use session::*;
use ghl::{Contender, EngineKind, RaceRecord};
use ghl_ui::{
  app::{
    scene::{Circuit, CircuitEngine},
    vis_lengths::{LengthsView, Phase, Who},
    vis_race::{engine_rows, Family, Race, SesData, SesLog, SES_EVERY},
    visuals::Fetch,
    App, AppConfig, Command, PanelCmd,
  },
  layout::{PanelId, Place, Side},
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

/// Squares as the drawings have it loaded, the universe out of the way, `v` at step `n`, the
/// drawing's session handed to it as it stood at its second `t` (45 for Holder and Races, as their
/// drawings stand still at; 5 for Film).
fn at_step(v: VisId, n: usize, t: f64) -> App {
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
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
  a.visuals.pin = Some(20e-6);
  a.visuals.session_pin = Some(Arc::new(drawings_session(t)));
  wait(&mut a, Duration::from_secs(10), |a, _| a.visuals.got.contains_key(&Fetch::Session)).expect("the session handed to the visual");
  a
}

/// Each step of a session's visual as its drawing has it, at its drawing's second `t`.
fn steps_as_drawn(v: VisId, name: &str, t: f64) {
  use common::e2e::*;
  for n in 0..4 {
    let a = at_step(v, n, t);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_{name}_step{}", n + 1));
  }
}

#[test]
fn holder_at_its_steps_as_its_drawing_has_it() {
  steps_as_drawn(VisId::Holder, "holder", 45.0);
}

#[test]
fn film_at_its_steps_as_its_drawing_has_it() {
  steps_as_drawn(VisId::Film, "film", 5.0);
}

#[test]
fn races_at_their_steps_as_their_drawing_has_them() {
  steps_as_drawn(VisId::Races, "races", 45.0);
}

/// Squares at full speed for `secs` and until the universe held `races` races, on the host's
/// engines: the races of its first seconds.
fn played(secs: f64, races: u64, open_first: &[VisId]) -> App {
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  for &v in open_first {
    open(&mut a, v);
  }
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Engines)));
  a.apply(Command::act("run.max"));
  if !a.session.status().running {
    a.apply(Command::act("run.play"));
  }
  run_for(&mut a, secs);
  // (a machine under load races less often: on until the universe held `races` races, 30 s at most)
  let t0 = Instant::now();
  while a.session.status().races.held < races && t0.elapsed() < Duration::from_secs(30) {
    run_for(&mut a, 0.25);
  }
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(30), |a, _| !a.session.status().running).expect("paused");
  // (the frame the pause came with carries the last records)
  run_for(&mut a, 0.3);
  a
}

/// spec: viseng.holder
#[test]
fn holder_keeps_the_sessions_status_and_every_race_the_universe_held() {
  let a = played(4.5, 2, &[VisId::Holder]);
  let log = a.visuals.session.clone();
  // the status, twenty times a second, along the session
  assert!(log.points.len() >= 60, "{} points in 4.8 s", log.points.len());
  for w in log.points.iter().collect::<Vec<_>>().windows(2) {
    assert!(w[1].at - w[0].at >= SES_EVERY - 1e-6, "a point every 50 ms at the most often: {} after {}", w[1].at, w[0].at);
    assert!(w[1].generation >= w[0].generation, "the generation goes on");
  }
  let st = a.session.status();
  let last = log.points.back().unwrap();
  assert_eq!((last.holder, last.generation, last.held, last.changed), (st.holder, st.generation, st.races.held, st.races.changed), "the newest point is the status");
  assert!((log.began - a.started).abs() < 1e-9, "the session begins when its pattern was loaded");
  // every race the universe recorded, in order, placed in the app's time
  let recs = a.session.read(|u| u.race_records(None));
  assert!(recs.iter().filter(|r| r.held).count() >= 2, "races at a second and three seconds in: {recs:?}");
  assert_eq!(log.races.iter().map(|r| r.rec.clone()).collect::<Vec<_>>(), recs, "the records as the universe keeps them");
  assert_eq!(log.last_seq, recs.last().unwrap().seq);
  let now = Instant::now();
  for r in &log.races {
    let ago = now.saturating_duration_since(r.rec.at).as_secs_f64();
    assert!(((a.now - r.at) - ago).abs() < 0.25, "race {} at {} in the app's time, {ago} s ago", r.rec.seq, r.at);
    assert!(r.at >= log.began && r.at <= a.now, "within the session");
  }
  // Holder is handed the session as kept
  let got = &a.visuals.got[&Fetch::Session];
  let d = got.data.downcast_ref::<SesData>().expect("the session's data");
  assert_eq!(d.log.races.len(), log.races.len());
  assert!(d.log.points.len() + 2 >= log.points.len());
  assert_eq!(d.now_point().map(|p| p.holder), Some(st.holder));
  // its band: the holder of each moment is the holder the status said then
  for p in log.points.iter() {
    assert_eq!(d.log.at(p.at).map(|q| q.holder), Some(p.holder));
  }
  // the rates about a race: before it, and four readings after it where they were read
  let r = d.log.held().next().unwrap();
  let (before, after) = d.rates_about(r);
  assert_eq!(before, d.log.at(r.at - 1e-6).map(|p| p.rate));
  assert_eq!(after, d.log.at(r.at + ghl_ui::app::vis_race::AFTER).map(|p| p.rate));
}

/// spec: viseng.holder
#[test]
fn the_engines_panel_at_its_smallest_says_who_holds_who_raced_and_who_is_off() {
  let a = played(4.5, 2, &[]);
  let st = a.session.status();
  let rows = a.visuals.engine_rows.clone();
  assert_eq!(rows.iter().map(|r| r.family).collect::<Vec<_>>(), Family::ALL, "a row a family, in the drawing's order");
  let holder = Family::of(st.holder);
  let log = a.visuals.session.clone();
  for r in &rows {
    if r.family == holder {
      assert_eq!(r.words, "holds the state");
      assert!(r.holds);
    } else if r.family == Family::Gpu {
      // the host's engines alone: the GPU's are off, as the drawing words it
      assert_eq!(r.words, "off: the CPU alone");
    } else {
      let raced = log.held().filter(|x| x.rec.contenders.iter().any(|c| Family::of(c.engine) == r.family) && Family::of(x.rec.king) != r.family).count();
      let took = log.held().filter(|x| x.taken().is_some_and(|w| Family::of(w) == r.family) && Family::of(x.rec.king) != r.family).count();
      assert!(raced >= 1, "the other host engine raced: {:?}", log.races);
      let want = match took {
        0 => format!("raced {raced}×, never took it"),
        1 => format!("raced {raced}×, took the state once"),
        n => format!("raced {raced}×, took the state {n}×"),
      };
      assert_eq!(r.words, want);
    }
  }
  // drawn in the panel at its smallest: the scene hands the rows to the chrome
  let p = a.layout.panels.iter().find(|p| p.id == PanelId::Engines).expect("the Engines panel");
  assert_eq!(p.step, 0);
  assert_eq!(a.scene().engine_rows, rows);
}

/// spec: viseng.holder
#[test]
fn the_engines_rows_follow_what_each_engine_did() {
  // the main window's drawing: the tiles hold, the recursion raced eight times and took the state
  // once, the GPU off
  let mut log = SesLog::default();
  let race = |seq: u64, king: EngineKind, won: EngineKind| {
    Arc::new(Race {
      at: seq as f64,
      rec: RaceRecord {
        seq,
        at: Instant::now(),
        duel: true,
        from: seq * 100,
        king,
        contenders: vec![Contender { engine: king, generations: 64, ran: Duration::from_millis(2) }, Contender { engine: if king == EngineKind::Host { EngineKind::HostCells } else { EngineKind::Host }, generations: 32, ran: Duration::from_millis(2) }],
        copy: Duration::from_micros(300),
        winner: Some(won),
        held: true,
        why: String::new(),
      },
    })
  };
  for s in 1..=8 {
    log.races.push_back(race(s, EngineKind::HostCells, if s == 4 { EngineKind::Host } else { EngineKind::HostCells }));
  }
  // (the state back to the tiles: the recursion holding, raced by the tiles, which won)
  log.races.push_back(race(9, EngineKind::Host, EngineKind::HostCells));
  let off = |k: EngineKind| (Family::of(k) == Family::Gpu).then(|| "no GPU: the universe runs on the host's engines".to_string());
  let circuit = Circuit { engines: ghl::RACE_ENGINES.iter().map(|&k| CircuitEngine { kind: k, off: off(k), member: true }).collect(), held: None, holder: EngineKind::HostCells };
  let rows = engine_rows(&log, &circuit, &ghl::live::GpuState::None);
  let words: Vec<(&str, &str)> = rows.iter().map(|r| (r.family.name(), r.words.as_str())).collect();
  assert_eq!(words, [("CPU tiles", "holds the state"), ("Recursion", "raced 8×, took the state once"), ("GPU", "off: the CPU alone")]);
  // the GPU compiling: said so; left out of the race at its breaker: said so
  let mut c2 = all_on(EngineKind::HostCells);
  let rows = engine_rows(&log, &c2, &ghl::live::GpuState::Compiling);
  assert_eq!(rows[2].words, "its kernels being compiled");
  for e in c2.engines.iter_mut().filter(|e| Family::of(e.kind) == Family::Gpu) {
    e.member = false;
  }
  let rows = engine_rows(&log, &c2, &ghl::live::GpuState::None);
  assert_eq!(rows[2].words, "left out of the race");
  // before any race
  let rows = engine_rows(&SesLog::default(), &all_on(EngineKind::Host), &ghl::live::GpuState::None);
  assert_eq!(rows.iter().map(|r| r.words.as_str()).collect::<Vec<_>>(), ["in the race, not raced yet", "holds the state", "in the race, not raced yet"]);
}

/// The Engines panel at its smallest, at its place on the board as shipped, with the main
/// window's drawing's session pinned: the tiles hold, the recursion raced eight times and took the
/// state once, the GPU is off.
#[test]
fn the_board_ships_the_engines_rows_as_the_main_windows_drawing_has_them() {
  use common::e2e::*;
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
  let p = a.layout.panels.iter().find(|p| p.id == PanelId::Engines).expect("Engines shipped");
  assert_eq!(p.rect, egui::Rect::from_min_size(egui::pos2(2305.0, 432.0), egui::vec2(255.0, 114.0)));
  assert_eq!(p.step, 0);
  // eight races the tiles held against the recursion, the fourth won by the recursion; the ninth
  // the recursion held, and the tiles took the state back
  let mut log = SesLog::default();
  for s in 1..=9u64 {
    let king = if s == 9 { EngineKind::Host } else { EngineKind::HostCells };
    let won = if s == 4 { EngineKind::Host } else { EngineKind::HostCells };
    log.races.push_back(Arc::new(Race {
      at: s as f64,
      rec: RaceRecord {
        seq: s,
        at: Instant::now(),
        duel: true,
        from: s * 100,
        king,
        contenders: vec![Contender { engine: king, generations: 64, ran: Duration::from_millis(2) }, Contender { engine: if king == EngineKind::Host { EngineKind::HostCells } else { EngineKind::Host }, generations: 32, ran: Duration::from_millis(2) }],
        copy: Duration::from_micros(300),
        winner: Some(won),
        held: true,
        why: String::new(),
      },
    }));
  }
  let off = |k: EngineKind| (Family::of(k) == Family::Gpu).then(|| "no GPU: the universe runs on the host's engines".to_string());
  let circuit = Circuit { engines: ghl::RACE_ENGINES.iter().map(|&k| CircuitEngine { kind: k, off: off(k), member: true }).collect(), held: None, holder: EngineKind::HostCells };
  let d = SesData { now: 9.0, log: Arc::new(log), film: Default::default(), lengths: None, circuit, gpu: ghl::live::GpuState::None, not_held: 0 };
  a.visuals.session_pin = Some(Arc::new(d));
  // (the tiles hold, as the rows say, from the first generation they step: the board's other visuals are of them)
  hold(&mut a, EngineKind::HostCells);
  for g in 1..=3 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |_, f| f.generation == g).expect("stepped");
  }
  wait(&mut a, Duration::from_secs(30), |a, _| a.visuals.engine_rows.len() == 3 && a.session.status().holder == EngineKind::HostCells).expect("the rows");
  assert_eq!(a.visuals.engine_rows[1].words, "raced 8×, took the state once");
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "engines_rows_drawn");
}

/// spec: viseng.race
#[test]
fn races_show_each_race_its_contenders_the_copy_and_who_took_the_state() {
  let mut a = played(4.5, 2, &[VisId::Races]);
  wait(&mut a, Duration::from_secs(30), |a, _| a.visuals.got.contains_key(&Fetch::Session)).expect("the session handed to Races");
  let d = a.visuals.got[&Fetch::Session].data.downcast_ref::<SesData>().cloned().expect("the session's data");
  let recs = a.session.read(|u| u.race_records(None));
  let held: Vec<&RaceRecord> = recs.iter().filter(|r| r.held).collect();
  assert!(held.len() >= 2);
  // the races as the visual lists them: the held ones, the newest first, each the universe's record
  let listed: Vec<&Race> = d.log.held().rev().collect();
  assert_eq!(listed.len(), held.len());
  for (r, want) in listed.iter().zip(held.iter().rev()) {
    assert_eq!(&r.rec, *want);
    // its contenders side by side: each engine's generations in its time, the king first where it
    // ran
    assert!(!r.rec.contenders.is_empty(), "race {}: {:?}", r.rec.seq, r.rec);
    if r.rec.contenders.iter().any(|c| c.engine == r.rec.king) {
      assert_eq!(r.rec.contenders[0].engine, r.rec.king, "the king first where it ran");
    }
    assert!(r.rec.contenders.iter().all(|c| c.ran > Duration::ZERO || c.generations == 0), "each engine's time");
    // who took the state: the winner, the king where it kept it; a race cut short (the pause cuts
    // a trial short) is undecided, and says how it ended
    assert_eq!(r.taken(), r.rec.winner.filter(|w| *w != r.rec.king));
    if r.rec.winner.is_none() {
      assert!(!r.rec.why.is_empty(), "how race {} ended", r.rec.seq);
    }
  }
  // the copy each race took is the universe's, and the longest is the visual's
  let longest = held.iter().map(|r| r.copy.as_secs_f64()).fold(0.0, f64::max);
  assert_eq!(d.longest_copy(), Some(longest));
  // the status's count of races is the records'
  let st = a.session.status();
  assert_eq!(st.races.held, held.len() as u64);
  assert_eq!(st.races.changed, held.iter().filter(|r| r.winner.is_some_and(|w| w != r.king)).count() as u64);
}

/// spec: viseng.race
#[test]
fn another_pattern_begins_the_session_again_and_a_rewind_does_not() {
  let mut a = played(2.5, 1, &[VisId::Holder]);
  let before = a.visuals.session.clone();
  assert!(!before.races.is_empty() && !before.points.is_empty());
  // a rewind: the wall's time goes on, and so does the session as kept
  a.apply(Command::act("run.rewind"));
  run_for(&mut a, 0.5);
  let after = a.visuals.session.clone();
  assert!(after.points.len() > before.points.len(), "the status still noted");
  assert_eq!(after.began, before.began);
  assert!(after.races.len() >= before.races.len().min(1));
  // another pattern: a session of its own, begun when it was loaded
  let glider = scratch("glider.rle", GLIDER.as_bytes());
  a.apply(Command::value("file.open", &glider.display().to_string()));
  wait(&mut a, Duration::from_secs(10), |a, _| a.doc.name.contains("glider")).expect("the glider loaded");
  run_for(&mut a, 0.3);
  let fresh = a.visuals.session.clone();
  assert!((fresh.began - a.started).abs() < 1e-9, "begun with the pattern");
  assert!(fresh.points.iter().all(|p| p.at >= a.started), "no status of the session before");
  assert!(fresh.races.iter().all(|r| r.at >= a.started - 0.05), "no race of the universe before: {:?}", fresh.races);
  assert!(fresh.races.len() <= 1);
}

/// A race record: its number, king, winner and contenders.
fn rec(seq: u64, king: EngineKind, winner: Option<EngineKind>, with: &[EngineKind]) -> RaceRecord {
  RaceRecord {
    seq,
    at: Instant::now(),
    duel: true,
    from: 0,
    king,
    contenders: with.iter().map(|&e| Contender { engine: e, generations: 64, ran: Duration::from_millis(3) }).collect(),
    copy: Duration::from_micros(500),
    winner,
    held: true,
    why: String::new(),
  }
}

/// A trial of `x` that was due and not held, and why.
fn untried(seq: u64, king: EngineKind, x: EngineKind, why: &str) -> RaceRecord {
  let contenders = vec![Contender { engine: x, generations: 0, ran: Duration::ZERO }];
  RaceRecord { duel: false, from: 20_480, contenders, winner: Some(king), held: false, why: why.into(), ..rec(seq, king, None, &[]) }
}

/// A race that was asked for and that nobody joined: `king` ran the stride alone.
fn alone(seq: u64, king: EngineKind, generations: u64) -> RaceRecord {
  let contenders = vec![Contender { engine: king, generations, ran: Duration::from_millis(3) }];
  RaceRecord { duel: false, from: 65_536, contenders, winner: Some(king), held: false, why: "not held: it ran alone".into(), ..rec(seq, king, None, &[]) }
}

/// spec: probe.race, viseng.race
#[test]
fn what_came_of_a_race_is_said_in_a_sentence() {
  use EngineKind::{GpuSharedTile, Host, HostCells};
  let race = |rec: RaceRecord| Race { at: 0.0, rec };
  let ran = |engine, generations, us| Contender { engine, generations, ran: Duration::from_micros(us) };
  // held: who has the state, in what time, and how many times as long the others were at it
  let of = |king, winner| RaceRecord { from: 1024, contenders: vec![ran(Host, 4096, 3100), ran(HostCells, 1024, 3100), ran(GpuSharedTile, 0, 3100)], ..rec(7, king, winner, &[]) };
  assert_eq!(race(of(Host, Some(Host))).went(), "At generation 1,024 recursion keeps the state, first in 3.1 ms; plain cells 4.0× the time, GPU tiles no generation.");
  assert_eq!(race(of(HostCells, Some(Host))).went(), "At generation 1,024 recursion takes the state, first in 3.1 ms; plain cells 4.0× the time, GPU tiles no generation.");
  assert_eq!(race(of(HostCells, None)).went(), "Cut short at generation 1,024: plain cells keep the state.");
  // cut short by a command or a new view: nobody was first, and what ran on has the state all the same
  let cut = race(RaceRecord { why: "cut short: an interrupt".into(), ..of(GpuSharedTile, Some(HostCells)) });
  assert_eq!(cut.went(), "Cut short at generation 1,024: plain cells take the state.");
  assert!(cut.cut_short() && !race(of(Host, Some(Host))).cut_short());
  // not held: asked for, and nobody else took the state; or one the session was to start
  let r = race(alone(8, HostCells, 1 << 20));
  assert_eq!(r.went(), "No race at generation 65,536: plain cells run the stride's 1,048,576 generations alone; no other engine takes this state, or nothing moves in it.");
  assert!(r.asked_for() && r.taken().is_none());
  let r = race(untried(9, Host, GpuSharedTile, "not held: the challenger does not take a state of that size"));
  assert_eq!(r.unheld().as_deref(), Some("GPU tiles: the challenger does not take a state of that size"));
  assert!(!r.asked_for() && r.taken().is_none(), "the session's own");
  assert!(race(of(Host, Some(Host))).asked_for());
  assert!(!race(RaceRecord { duel: false, ..of(Host, Some(Host)) }).asked_for(), "a trial held is the session's own");
}

/// Races at a step of it, over the drawings' session with these races at its end: the window, the words written in it, and what its marks read.
fn races_shown(put: &[(f64, RaceRecord)], n: usize) -> (common::vis::H, egui_wgpu::RenderState, String, Vec<String>) {
  use common::e2e::*;
  let mut log = (*drawings_session(45.0).log).clone();
  let last = log.last_seq;
  log.races.extend(put.iter().zip(1..).map(|((at, r), k)| Arc::new(Race { at: *at, rec: RaceRecord { seq: last + k, ..r.clone() } })));
  let not_held = put.iter().filter(|(_, r)| !r.held).count() as u64;
  let pin = Arc::new(SesData { log: Arc::new(log), not_held, ..drawings_session(45.0) });
  let size = if n < 3 { egui::vec2(900.0, 640.0) } else { egui::vec2(2560.0, 1440.0) };
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  open(&mut a, VisId::Races);
  if n < 3 {
    place(&mut a, VisId::Races, 40.0, 80.0, VisId::Races.info().steps[n]);
  } else {
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Races), "max")));
  }
  a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
  a.send_view();
  a.visuals.pin = Some(20e-6);
  a.visuals.session_pin = Some(pin);
  wait(&mut a, Duration::from_secs(10), |a, _| a.visuals.got.contains_key(&Fetch::Session)).expect("the session handed to the visual");
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let words = common::vis::written(&mut h, VisId::Races, ghl_ui::compose::vis::draw_body);
  let d = common::vis::drawn(&h.state().app, VisId::Races).expect("drawn");
  let marks = common::vis::with_pen(&mut h, |pen| {
    pen.ask_beside(4096);
    ghl_ui::compose::vis::draw_body(pen, &d);
    pen.answers()
  });
  (h, rs, words, marks.iter().map(|m| m.reading.text()).collect())
}

/// Among the races held: a row as theirs, greyed, `not held` in the winner's place, and why under the pointer and among the contenders.
/// spec: viseng.race
#[test]
fn a_race_not_held_is_a_greyed_row_that_says_why() {
  let put = [(43.7, untried(0, EngineKind::HostCells, EngineKind::GpuSharedTile, "not held: the challenger does not take a state of that size")), (44.4, alone(0, EngineKind::Host, 65_536))];
  for n in 1..4 {
    let (mut h, rs, words, mut read) = races_shown(&put, n);
    assert_eq!(words.matches(" | not held").count(), if n < 3 { 2 } else { 3 }, "step {n}: a row each, and at the last step their count: {words}");
    read.retain(|t| t.starts_with("not held"));
    assert_eq!(read.len(), 2, "step {n}: under the pointer: {read:?}");
    assert!(read[0].contains("recursion runs the stride's 65,536 generations alone") && read[1].contains("GPU tiles: the challenger does not take a state of that size"), "{read:?}");
    if n == 3 {
      assert!(words.contains("not held · GPU tiles: the challenger does not take a state of that size"), "{words}");
      assert!(words.contains("not held · recursion runs the stride's 65,536 generations alone"), "{words}");
    }
    if n == 2 {
      common::e2e::snapshot_panel(&mut h, &rs, PanelId::Vis(VisId::Races), "races_not_held", true);
    }
  }
}

/// What ran on may have the state after a race that a command or a new view cut short, but nobody was first in it.
/// spec: viseng.race
#[test]
fn a_race_cut_short_names_nobody_first() {
  use EngineKind::{GpuSharedTile, Host, HostCells};
  let ran = |engine, generations| Contender { engine, generations, ran: Duration::from_micros(400) };
  let cut = |cells, winner| RaceRecord { contenders: vec![ran(GpuSharedTile, 0), ran(HostCells, cells), ran(Host, 0)], why: "cut short: an interrupt".into(), ..rec(0, GpuSharedTile, winner, &[]) };
  let (_, _, words, read) = races_shown(&[(44.4, cut(40, Some(HostCells)))], 2);
  assert!(words.contains("a duel, cut short · the copy took 0.500 ms · plain cells took the state"), "{words}");
  assert!(words.contains("40 generations in 0.400 ms") && !words.contains("first, in"), "{words}");
  let bars: Vec<&String> = read.iter().filter(|t| t.contains(" generations · ")).collect();
  assert!(bars.len() == 3 && bars.iter().all(|t| t.contains("the fastest till the race was cut short")), "{bars:?}");
  let (_, _, words, _) = races_shown(&[(44.4, cut(0, None))], 2);
  assert!(words.contains("a duel, cut short · the copy took 0.500 ms · undecided") && words.contains("no generation in 0.400 ms"), "{words}");
}

#[test]
fn races_merge_in_order_and_begin_again_with_a_new_universe() {
  let mut l = SesLog::default();
  let a = [rec(1, EngineKind::HostCells, Some(EngineKind::HostCells), &[EngineKind::HostCells, EngineKind::Host]), rec(2, EngineKind::HostCells, Some(EngineKind::Host), &[EngineKind::HostCells, EngineKind::Host])];
  l.merge(&a, 10.0, |_| 1.0);
  assert_eq!(l.races.len(), 2);
  assert_eq!(l.races[0].at, 9.0);
  assert!(l.held().count() == 2);
  assert_eq!(l.races[1].taken(), Some(EngineKind::Host));
  // the same records with the next frame, cut before the app had said what it kept, and a new one behind them: none is lost, none kept twice
  let c = rec(3, EngineKind::Host, Some(EngineKind::Host), &[EngineKind::Host, EngineKind::HostCells]);
  l.merge(&a, 11.0, |_| 2.0);
  l.merge(&[a[1].clone(), c], 12.0, |_| 0.0);
  assert_eq!(l.races.iter().map(|r| (r.rec.seq, r.at)).collect::<Vec<_>>(), [(1, 9.0), (2, 9.0), (3, 12.0)]);
  assert_eq!(l.last_seq, 3);
  // another record counted no higher than the newest kept: another universe
  l.merge(&[rec(1, EngineKind::Host, Some(EngineKind::Host), &[EngineKind::Host])], 20.0, |_| 0.0);
  assert_eq!(l.races.len(), 1);
  assert_eq!(l.last_seq, 1);
}

#[test]
fn the_rows_say_who_holds_who_raced_and_who_is_off() {
  let mut l = SesLog::default();
  let mut recs = Vec::new();
  for s in 1..=8 {
    let won = if s == 5 { EngineKind::Host } else { EngineKind::HostCells };
    recs.push(rec(s, EngineKind::HostCells, Some(won), &[EngineKind::HostCells, EngineKind::Host]));
  }
  // (the recursion took the state at the fifth and gave it back at the sixth)
  recs[5] = rec(6, EngineKind::Host, Some(EngineKind::HostCells), &[EngineKind::Host, EngineKind::HostCells]);
  l.merge(&recs, 1.0, |_| 0.0);
  let off = Some("no GPU: the universe runs on the host's engines".to_string());
  let circuit = Circuit {
    engines: ghl::RACE_ENGINES.iter().map(|&k| CircuitEngine { kind: k, off: if Family::of(k) == Family::Gpu { off.clone() } else { None }, member: true }).collect(),
    held: None,
    holder: EngineKind::HostCells,
  };
  let rows = engine_rows(&l, &circuit, &ghl::live::GpuState::None);
  let words: Vec<_> = rows.iter().map(|r| (r.family.name(), r.words.as_str())).collect();
  assert_eq!(words, [("CPU tiles", "holds the state"), ("Recursion", "raced 7×, took the state once"), ("GPU", "off: the CPU alone")]);
}

/// `path` at full speed on the host's engines, Film open, until the run passed `2^k` generations
/// from its origin (30 s at most), then paused, a frame asked for at the generation it paused at,
/// and the strip taken: the app, and the seconds it played.
fn filmed(path: std::path::PathBuf, k: u32) -> (App, f64) {
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  open(&mut a, VisId::Film);
  let played = film_on(&mut a, k);
  (a, played)
}

/// The run played on at full speed until it passed `2^k` generations from its origin, paused, and
/// the strip taken; the seconds it played.
fn film_on(a: &mut App, k: u32) -> f64 {
  a.apply(Command::act("run.max"));
  if !a.session.status().running {
    a.apply(Command::act("run.play"));
  }
  let t0 = Instant::now();
  while {
    let st = a.session.status();
    st.generation - st.origin < 1 << k
  } && t0.elapsed() < Duration::from_secs(30)
  {
    run_for(a, 0.05);
  }
  a.apply(Command::act("run.play"));
  wait(a, Duration::from_secs(30), |a, _| !a.session.status().running).expect("paused");
  let played = t0.elapsed().as_secs_f64();
  // (a frame at the generation the run paused at: the strip is kept a frame at a time)
  a.send_view();
  run_for(a, 0.3);
  played
}

/// The run lengths the strip holds.
fn lengths(a: &App) -> Vec<u32> {
  a.visuals.film.frames.iter().map(|f| f.k).collect()
}

/// The run lengths passed: from `2^10` to the highest power of two the run passed from its origin.
fn lengths_passed(a: &App) -> Vec<u32> {
  let st = a.session.status();
  let length = st.generation - st.origin;
  if length < 1024 {
    return Vec::new();
  }
  (10..=63 - length.leading_zeros()).collect()
}

/// spec: viseng.film
#[test]
fn film_keeps_the_universe_at_each_run_length_the_run_passed() {
  let (mut a, played) = filmed(hutton32("misc/squares.rle"), 15);
  let st = a.session.status();
  assert!(st.generation - st.origin >= 1 << 15, "the run passed 2^15: {}", st.generation);
  assert_eq!(lengths(&a), lengths_passed(&a), "a raster for every power of two the run passed, none twice");
  let film = a.visuals.film.clone();
  for f in &film.frames {
    let r = &f.raster;
    assert!(f.generation - st.origin >= 1 << f.k, "2^{} kept at generation {}: past it", f.k, f.generation);
    // the whole universe in one raster: every live cell in a block of it
    assert_eq!(r.live.iter().map(|&n| n as u64).sum::<u64>(), f.population, "2^{}: the raster's blocks hold every live cell", f.k);
    assert!(f.population > 0);
    assert!(r.w > 0 && r.h > 0 && r.w <= 320 && r.h <= 320, "2^{}: {} × {} blocks", f.k, r.w, r.h);
    assert_eq!((r.rect.w, r.rect.h), ((r.w as u64) << r.level, (r.h as u64) << r.level), "whole blocks");
    // a block with live cells has their colour (squares: every state lit)
    let lit = r.live.iter().zip(r.srgb()).filter(|(n, c)| **n > 0 && c.iter().any(|&v| v > 0)).count();
    assert!(lit * 10 >= r.live.iter().filter(|&&n| n > 0).count() * 9, "2^{}: blocks with live cells have their colour", f.k);
    assert!(matches!(f.engine, EngineKind::Host | EngineKind::HostCells), "2^{}: held by {:?}", f.k, f.engine);
  }
  for w in film.frames.windows(2) {
    assert!(
      w[0].generation <= w[1].generation && w[0].seconds <= w[1].seconds,
      "in the order the run passed them: 2^{} at {} in {} s, 2^{} at {} in {} s",
      w[0].k,
      w[0].generation,
      w[0].seconds,
      w[1].k,
      w[1].generation,
      w[1].seconds
    );
  }
  let last = film.newest().expect("kept");
  assert!(last.seconds > 0.0 && last.seconds <= played + 0.1, "2^{} reached in {} s of {played} s played", last.k, last.seconds);
  // handed to the visual: the strip it draws is the one kept
  wait(&mut a, Duration::from_secs(30), |a, _| a.visuals.got.get(&Fetch::Session).and_then(|g| g.data.downcast_ref::<SesData>()).is_some_and(|d| d.film.frames.len() == film.frames.len()))
    .expect("the strip handed to Film");
}

/// spec: viseng.film
#[test]
fn a_rewind_or_another_pattern_begins_the_strip_afresh() {
  let (mut a, _) = filmed(hutton32("misc/squares.rle"), 13);
  assert!(lengths(&a).len() >= 4, "{:?}", lengths(&a));
  // a pause keeps it
  run_for(&mut a, 0.3);
  assert_eq!(lengths(&a), lengths_passed(&a));
  // a rewind: back to the origin, the strip afresh, then kept again from 2^10 as the run passes it
  a.apply(Command::act("run.rewind"));
  wait(&mut a, Duration::from_secs(30), |a, _| a.visuals.film.frames.is_empty()).expect("a rewind begins the strip afresh");
  film_on(&mut a, 11);
  assert_eq!(lengths(&a), lengths_passed(&a), "kept again, counted from the origin");
  assert!(lengths(&a).len() >= 2);
  // another pattern: its own strip
  a.apply(Command::value("file.open", &scratch("film-glider.rle", GLIDER.as_bytes()).display().to_string()));
  wait(&mut a, Duration::from_secs(30), |a, _| a.doc.rule.states() == 2).expect("the glider opened");
  run_for(&mut a, 0.2);
  assert!(a.visuals.film.frames.is_empty(), "another pattern begins the strip afresh");
  film_on(&mut a, 10);
  let f = &a.visuals.film.frames[0];
  assert_eq!((f.k, f.population), (10, 5), "the glider at 2^10: its five cells");
  assert_eq!(f.raster.live.iter().sum::<u32>(), 5);
  assert_eq!((f.raster.level, f.raster.w * f.raster.h > 0), (0, true), "a small universe a cell a block");
}

/// spec: viseng.film
#[test]
fn a_universe_that_died_out_is_kept_as_an_empty_raster_and_drawn_at_every_step() {
  use common::e2e::*;
  // two cells: gone at the first generation
  let (mut a, _) = filmed(scratch("film-dies.rle", b"x = 2, y = 1, rule = B3/S23\n2o!\n"), 12);
  let film = a.visuals.film.clone();
  assert!(!film.frames.is_empty());
  for f in &film.frames {
    assert_eq!((f.population, f.raster.w, f.raster.h), (0, 0, 0), "2^{}: nothing to fit", f.k);
  }
  // drawn at each step, the strip as long as the run made it (an empty universe runs far)
  a.visuals.pin = Some(20e-6);
  let (mut h, rs) = harness(a);
  for n in 0..4 {
    let v = VisId::Film;
    if n < 3 {
      let app = &mut h.state_mut().app;
      place(app, v, 620.0, 120.0, v.info().steps[n]);
    } else {
      h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
    h.run_steps(4);
    prepare(&mut h, &rs);
    let _ = h.render().expect("drawn");
    let step = h.state().app.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step);
    assert_eq!(step, Some(n));
  }
}

#[test]
fn run_lengths_at_its_steps_as_its_drawing_has_it() {
  // the drawing stands still at its 96th second: every run length timed
  steps_as_drawn(VisId::RunLengths, "lengths", 96.0);
}

/// Run lengths with a timing being taken, at the step that draws everything about it: the ring
/// where the timing has come to, the bar, what is being timed.
#[test]
fn run_lengths_while_it_times_is_drawn_with_its_ring_and_its_bar() {
  use common::e2e::*;
  for n in [2, 3] {
    let a = at_step(VisId::RunLengths, n, 45.0);
    let s = a.visuals.got[&Fetch::Session].data.clone();
    let v = s.downcast_ref::<SesData>().and_then(|d| d.lengths.clone()).expect("the timing handed to it");
    let c = v.current.expect("a timing being taken at the 45th second");
    assert!(v.done.len() < v.planned() && c.seconds > 0.0, "{c:?}");
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_lengths_timing_step{}", n + 1));
  }
}

/// Life with oscillators of periods 2, 3 and 15 well apart, nothing leaving their box: its
/// population at a run length tells whether an engine ran exactly that many generations.
fn oscillators() -> std::path::PathBuf {
  let pulsar = ["..OOO...OOO..", "", "O....O.O....O", "O....O.O....O", "O....O.O....O", "..OOO...OOO..", "", "..OOO...OOO..", "O....O.O....O", "O....O.O....O", "O....O.O....O", "", "..OOO...OOO.."];
  let (w, h) = (60usize, 19usize);
  let mut g = vec![vec![false; w]; h];
  let mut put = |rows: &[&str], x0: usize, y0: usize| {
    for (y, r) in rows.iter().enumerate() {
      for (x, c) in r.chars().enumerate() {
        g[y0 + y][x0 + x] = c == 'O';
      }
    }
  };
  put(&pulsar, 1, 3);
  put(&["..O....O..", "OO.OOOO.OO", "..O....O.."], 28, 8);
  put(&["OOO"], 52, 9);
  let rows: Vec<String> = g
    .iter()
    .map(|r| {
      let mut out = String::new();
      let mut i = 0;
      let last = r.iter().rposition(|&c| c).map_or(0, |p| p + 1);
      while i < last {
        let mut n = 1;
        while i + n < last && r[i + n] == r[i] {
          n += 1;
        }
        if n > 1 {
          out += &n.to_string();
        }
        out.push(if r[i] { 'o' } else { 'b' });
        i += n;
      }
      out
    })
    .collect();
  scratch("lengths-oscillators.rle", format!("x = {w}, y = {h}, rule = B3/S23\n{}!\n", rows.join("$")).as_bytes())
}

/// An app on `path`, paused at generation 0, whose copies may use a GPU of their own where the
/// machine has one.
fn timing_app(path: std::path::PathBuf) -> App {
  let ctx = ghl::GpuContext::new().ok();
  let hooks = ghl_ui::app::Hooks { gpu: Some(Arc::new(move || ctx.clone())), ..Default::default() };
  let size = egui::vec2(2560.0, 1440.0);
  App::new(AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: apart(size), hooks, ..Default::default() })
}

/// The timing as the app keeps it, read now.
fn lengths_now(a: &App) -> LengthsView {
  a.visuals.lengths.as_ref().expect("a timing").view()
}

/// Until the timing is over, ticking the app.
fn timed_out(a: &mut App, secs: u64) -> LengthsView {
  wait(a, Duration::from_secs(secs), |a, _| a.visuals.lengths.as_ref().is_some_and(|l| l.over())).expect("the timing over");
  lengths_now(a)
}

/// The population of `path`'s pattern after `n` generations, by a universe of the host's own.
fn population_after(path: &std::path::Path, n: u64) -> u128 {
  let loaded = ghl::Pattern::load(path).expect("the pattern");
  let rule = ghl::Rule::named(&loaded.rule).expect("its rule");
  let mut u = ghl::Universe::new(rule, ghl::Config::cpu()).expect("a universe");
  u.load(&loaded.pattern, (0, 0)).expect("loaded");
  let rep = u.step(n);
  assert_eq!(rep.generations, n);
  u.population()
}

/// spec: viseng.lengths
#[test]
fn run_lengths_times_each_engine_and_the_race_on_a_copy_at_every_run_length() {
  let path = oscillators();
  let mut a = timing_app(path.clone());
  settle(&mut a);
  assert!(!a.session.status().running && a.session.status().generation == 0, "paused at its start");
  assert!(a.act("vis.time", ghl_ui::keys::Arg::None), "F T starts it");
  assert!(a.open_visuals().contains(&VisId::RunLengths), "its visual opened with it");
  let v = timed_out(&mut a, 600);
  assert_eq!(v.phase, Phase::Done, "{:?}", v.why);
  let copy = v.copy.clone().expect("the copy");
  assert_eq!((copy.generation, copy.name.as_str()), (0, "lengths-oscillators.rle"));
  assert_eq!(copy.population, population_after(&path, 0));
  // each length, the shortest first, each engine and then the race
  let order: Vec<(u32, Who)> = v.done.iter().map(|t| (t.k, t.who)).collect();
  let plan: Vec<(u32, Who)> = ghl_ui::app::vis_lengths::LENGTHS.iter().flat_map(|&k| Who::ALL.iter().map(move |&w| (k, w))).collect();
  assert_eq!(order, plan);
  for t in &v.done {
    let n = 1u64 << t.k;
    match (&t.took, t.who) {
      (Ok(s), _) => {
        assert!(*s > 0.0 && s.is_finite(), "{:?} on 2^{}: {s} s", t.who, t.k);
        // exact: the generations the length asks for, whichever engine ran them
        assert_eq!(t.population, population_after(&path, n), "{:?} on 2^{}: the population after {n} generations", t.who, t.k);
      }
      // a GPU the machine does not have is said, never taken
      (Err(why), Who::Gpu) => assert!(!why.is_empty(), "why the GPU's engine was not timed"),
      (Err(why), w) => panic!("{w:?} on 2^{} not timed: {why}", t.k),
    }
  }
  eprintln!("timed in {:.1} s: {:?}", v.spent, v.done.iter().map(|t| (t.k, t.who, t.took.clone())).collect::<Vec<_>>());
  assert!(v.spent > 0.0 && v.left == Some(0.0) && v.current.is_none());
  // handed to the visual as it is, its foot the timings taken
  wait(&mut a, Duration::from_secs(30), |a, _| {
    a.visuals.got.get(&Fetch::Session).and_then(|g| g.data.downcast_ref::<SesData>()).and_then(|d| d.lengths.clone()).is_some_and(|l| l.done.len() == 24)
  })
  .expect("the timing handed to the visual");
}

/// spec: viseng.lengths
#[test]
fn a_timing_stopped_keeps_what_it_took_and_started_again_times_the_universe_as_it_then_is() {
  let mut a = timing_app(hutton32("misc/squares.rle"));
  settle(&mut a);
  a.act("vis.time", ghl_ui::keys::Arg::None);
  wait(&mut a, Duration::from_secs(120), |a, _| lengths_now(a).done.len() >= 2).expect("two timings taken");
  // F T again: stopped between two strides, what it took kept
  a.act("vis.time", ghl_ui::keys::Arg::None);
  let v = timed_out(&mut a, 60);
  assert_eq!((v.phase, v.why.as_deref()), (Phase::Stopped, Some("stopped")));
  assert!(v.done.len() >= 2 && v.done.len() < v.planned(), "{}", v.done.len());
  assert!(v.done.iter().all(|t| t.took.is_ok() || t.who == Who::Gpu), "a timing the stop cut short is not one: {:?}", v.done);
  // the universe moves on; F T times it as it then is
  a.apply(Command::value("run.step-n", "100"));
  settle(&mut a);
  let g = a.session.status().generation;
  assert_eq!(g, 100);
  a.act("vis.time", ghl_ui::keys::Arg::None);
  wait(&mut a, Duration::from_secs(60), |a, _| lengths_now(a).copy.is_some()).expect("the copy made");
  let v = lengths_now(&a);
  assert_eq!(v.copy.as_ref().map(|c| c.generation), Some(100), "the copy is of the universe as it then is");
  assert!(v.done.len() < 2, "begun afresh: {}", v.done.len());
  // closing the visual stops it, and what it took is kept
  a.focus = ghl_ui::app::Focus::Panel(PanelId::Vis(VisId::RunLengths));
  a.act("panel.close", ghl_ui::keys::Arg::None);
  let v = timed_out(&mut a, 60);
  assert_eq!(v.phase, Phase::Stopped);
  assert!(!a.open_visuals().contains(&VisId::RunLengths));
}

/// spec: viseng.lengths
#[test]
fn the_time_set_for_the_timing_stops_it_and_its_setting_reaches_one_in_flight() {
  let mut a = timing_app(hutton32("misc/squares.rle"));
  settle(&mut a);
  // its settings: the minutes as shipped, five; changed while one runs, the one in flight has them
  a.act("vis.time", ghl_ui::keys::Arg::None);
  assert_eq!(lengths_now(&a).limit, 300.0);
  let section = ghl_ui::app::pages::Section::Panel(PanelId::Vis(VisId::RunLengths));
  let row = a.page(section).iter().position(|s| s.name == "Stop the timing after").expect("its setting");
  a.set(section, row, ghl_ui::app::pages::Value::Index(0));
  assert_eq!(a.settings.vis.lengths_minutes, 1);
  assert_eq!(lengths_now(&a).limit, 60.0, "the timing in flight takes the time set");
  a.act("vis.time", ghl_ui::keys::Arg::None);
  timed_out(&mut a, 60);
  // a timing given a second: stopped at it, with what it took by then
  let l = ghl_ui::app::vis_lengths::Lengths::start(&a.visuals.wake, a.session.clone(), "squares.rle".into(), None, Duration::from_secs(1), &ghl_ui::app::vis_lengths::LENGTHS);
  let t0 = Instant::now();
  while !l.over() {
    assert!(t0.elapsed() < Duration::from_secs(60), "stopped at the time set");
    std::thread::sleep(Duration::from_millis(20));
  }
  let v = l.view();
  assert_eq!((v.phase, v.why.as_deref()), (Phase::Stopped, Some("stopped at the second set for it")));
  assert!(v.spent >= 1.0 && v.spent < 30.0, "{}", v.spent);
}

/// spec: viseng.lengths
#[test]
fn a_universe_that_died_out_is_timed_at_every_length_and_drawn_at_every_step() {
  use common::e2e::*;
  // two cells: gone at the first generation; no GPU for the copies
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { open: Some(scratch("lengths-dies.rle", b"x = 2, y = 1, rule = B3/S23\n2o!\n")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  settle(&mut a);
  a.act("vis.time", ghl_ui::keys::Arg::None);
  let v = timed_out(&mut a, 300);
  assert_eq!(v.phase, Phase::Done, "{:?}", v.why);
  for t in &v.done {
    match t.who {
      // with no GPU for the copies, the GPU's engine is said to be left out, and never ran
      Who::Gpu => assert!(t.took.is_err(), "no GPU: {:?}", t.took),
      _ => {
        assert!(t.took.as_ref().is_ok_and(|s| *s >= 0.0), "{:?}", t);
        assert_eq!(t.population, 0, "{:?} on 2^{}: nothing left", t.who, t.k);
      }
    }
  }
  a.visuals.pin = Some(20e-6);
  wait(&mut a, Duration::from_secs(30), |a, _| a.visuals.got.contains_key(&Fetch::Session)).expect("handed to the visual");
  // the times measured held for the picture (they are not the same twice): each engine's own
  // multiple of a tenth of a millisecond, twice as long for each length four times as long
  let got = a.visuals.got[&Fetch::Session].data.downcast_ref::<ghl_ui::app::vis_race::SesData>().cloned().expect("the session's data");
  let mut held = v.clone();
  for t in &mut held.done {
    if t.took.is_ok() {
      t.took = Ok(1e-4 * (t.who as u32 as f64 + 1.0) * 2f64.powi(t.k as i32 / 2));
    }
  }
  held.spent = held.done.iter().filter_map(|t| t.took.as_ref().ok()).sum();
  a.visuals.session_pin = Some(std::sync::Arc::new(ghl_ui::app::vis_race::SesData { lengths: Some(std::sync::Arc::new(held)), ..got }));
  let (mut h, rs) = harness(a);
  for n in 0..4 {
    let v = VisId::RunLengths;
    if n < 3 {
      let app = &mut h.state_mut().app;
      place(app, v, 620.0, 120.0, v.info().steps[n]);
    } else {
      h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
    h.run_steps(4);
    prepare(&mut h, &rs);
    let _ = h.render().expect("drawn");
    let step = h.state().app.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step);
    assert_eq!(step, Some(n));
  }
  snapshot(&mut h, &rs, "vis_lengths_died_out_step4");
}
