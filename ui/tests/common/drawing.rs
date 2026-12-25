//! The moment the main window's drawing shows (ui/spec.html, The main window, drawn), as the program has it: the same pattern at the
//! same generation, the same cells under the cursor, and where the drawing has a run no test can make the engines have at the moment
//! it renders, that run's figures and words put in their places.
#![allow(dead_code, reason = "each test file uses a part of these helpers")]

use std::{sync::Arc, time::Duration};

use egui::vec2;
use egui_kittest::Harness;
use ghl::EngineKind;
use ghl_ui::{
  app::{
    overlays::Ov,
    probe::Presented,
    scene::{dial_engine, dial_share, engine_colour, DialDraw, DialRoom, Scene, Slot, HELD_KEPT},
    view::{Pos, Scale, ViewState},
    App, AppConfig, Command,
  },
};

use super::{e2e::*, *};

/// The app at the drawing's moment: squares.rle at generation 20,480 on plain cells, three pixels a cell with cell 0, 0 at pixel
/// 320, 100, the tiles' overlay on, the cursor on cell 545, 300, the run's log a generation a point as far back as the drawing's
/// bars go, every 64th of the last 4,096, and the frames of the last quarter of a second on a display of 500 Hz.
pub fn drawings_moment() -> App {
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size: vec2(2560.0, 1440.0), engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
  // single generations up to it once plain cells hold the state, so that the generation is the same however the session's own
  // switches fall
  a.apply(Command::value("run.step-n", "20470"));
  settle(&mut a);
  for _ in 0..6 {
    ch(&mut a, '.');
    settle(&mut a);
    if a.session.status().holder == EngineKind::HostCells {
      break;
    }
  }
  while a.session.status().generation < 20479 {
    ch(&mut a, '.');
    settle(&mut a);
  }
  // the last a quarter of a second after the others: the session counts the population at most that often, and the readout's is then
  // the drawing's generation's
  std::thread::sleep(Duration::from_millis(300));
  ch(&mut a, '.');
  settle(&mut a);
  let st = a.session.status();
  assert_eq!((st.generation, st.holder), (20480, EngineKind::HostCells), "the drawing's generation, on plain cells");
  assert_eq!(st.population, a.session.with(|u| u.population()), "the population of that generation");
  a.view = ViewState { x: Pos { c: 320, f: 0.0 }, y: Pos { c: 206, f: 2.0 / 3.0 }, scale: Scale::Px(3) };
  a.send_view();
  a.apply(Command::Overlay(Ov::Tiles));
  a.cursor = Some((545, 300));
  wait(&mut a, Duration::from_secs(20), |a, f| {
    f.layers.iter().any(|l| l.name == "cell tiles" && !l.marks.is_empty()) && a.probe.tile.is_some() && a.under_cursor.is_some_and(|u| u.0 == (545, 300))
  })
  .expect("the tiles and the readings");
  // the drawer's rules, as the drawing has them: read from the files' headers
  wait(&mut a, Duration::from_secs(120), |a, _| a.headers_ready()).expect("the library's headers");
  pin_run(&mut a, squares_run(4096));
  let t0 = a.now - 0.24;
  for k in 0..120u64 {
    let ms = match k {
      40 | 80 => 2.68,
      110 => 3.97,
      _ => 1.84 + ((k * 7919) % 17) as f32 * 0.02,
    };
    a.apply(Command::Presented(Presented { at: t0 + k as f64 * 0.002, late_ms: ms, work_ms: 0.4, held_ms: 0.0, display_ms: 1.0, generation: k, cause: None }));
  }
  a
}

/// The engines' rows with as many races as the drawing's session had, whatever this one's engines made of the run.
pub fn raced(s: &mut Scene) {
  for r in &mut s.engine_rows {
    if r.words.starts_with("raced") || r.words.starts_with("in the race") {
      r.words = "raced 8×, took the state once".into();
    }
  }
}

/// The window at the drawing's moment, with the words and the figures of the drawing's run: at full speed, the second run after a
/// rewind, 44,491 generations a second on the CPU's tiles where the first stood at 34,300, 473 frames a second, the recursion raced.
pub fn drawing() -> (Harness<'static, World>, egui_wgpu::RenderState) {
  let mut a = drawings_moment();
  a.apply(Command::act("run.max"));
  let (mut h, rs) = harness(a);
  let (tiles, recursion) = (engine_colour(EngineKind::HostCells), engine_colour(EngineKind::Host));
  let w = h.state_mut();
  w.pinned = vec![
    (Slot::Background, "racing host recursion · 3 s".into()),
    (Slot::Spin, "0".into()),
    (Slot::DialRate, "4.45 × 10".into()),
    (Slot::DialPower, "4".into()),
    (Slot::DialFps, "473".into()),
  ];
  let held = (0..HELD_KEPT).map(|i| Some(if (21..24).contains(&i) { (recursion, false) } else { (tiles, true) })).collect();
  w.dial = Some(DialDraw { had: dial_share(44_491.0), first: Some(dial_share(34_300.0)), engine: tiles, held, turn: 0.0, light: 1.0, current: None });
  w.scene = Some(Arc::new(|s: &mut Scene| {
    s.readout.state = "full speed · 2nd run, after a rewind".into();
    if let Some(d) = &mut s.dial {
      d.engine = dial_engine(EngineKind::HostCells).into();
      d.engine_colour = engine_colour(EngineKind::HostCells);
      d.room = DialRoom::of(4.45e4);
      d.circuit.held = None;
      d.circuit.holder = EngineKind::HostCells;
      for e in &mut d.circuit.engines {
        e.member = true;
        e.off = e.kind.on_gpu().then(|| "no GPU".to_string());
      }
    }
    raced(s);
    for t in &mut s.tools {
      t.enabled = if matches!(&*t.action, "edit.copy" | "edit.paste" | "edit.undo" | "edit.redo") { Err("nothing is selected".into()) } else { Ok(()) };
      if t.action == "run.play" {
        (t.on, t.icon) = (Some(true), "pause".into());
      }
    }
  }));
  (h, rs)
}
