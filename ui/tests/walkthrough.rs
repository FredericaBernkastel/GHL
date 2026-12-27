//! A whole job, from nothing (ui/spec.html, A whole job): its first six steps as one scenario, and all of them as another, by
//! keyboard alone. No pointer event is in either: every command is a key or a character typed.

use crate::common;

use std::time::{Duration, Instant};

use common::{e2e::harness, vis::drawn, *};
use ghl::EngineKind;
use ghl_ui::{
  app::{light::Display, overlays::Ov, scene::Slot, view::Scale, visuals::Fetch, App, Asked, Command, Focus, Request},
  board::PanelId,
  compose::vis::marks::Thing,
  keys::{Key, Mods, Press},
  vis::{VisId, WordData},
};

/// spec: frame.start, run.play, run.tick, view.cursor, view.zoom, run.goto, run.max, keys.palette
#[test]
fn steps_one_to_six_of_the_whole_job_with_no_pointer() {
  steps_one_to_six(&mut app());
}

/// The table's first six rows, `app` as a start with the counter's file named has it.
fn steps_one_to_six(app: &mut App) {
  // 1 · start with the 8-bit counter of Hutton32b named: generation 0, paused, fitted
  assert_eq!(app.doc.name, "hutton32b_8bit_counter.rle");
  assert_eq!(app.doc.size, (191, 197));
  assert_eq!(generation(app), 0);
  assert!(!app.session.status().running);

  // 2 · Space: play at the starting speed, 64 generations a second
  press(app, Key::Space);
  assert_eq!(app.asked, Asked::PerSecond(6));
  let f0 = wait(app, Duration::from_secs(30), |_, f| f.generation > 0).expect("it plays");
  let t0 = Instant::now();
  std::thread::sleep(Duration::from_millis(1000));
  let g1 = app.session.frame().generation;
  let rate = (g1 - f0.generation) as f64 / t0.elapsed().as_secs_f64();
  assert!((rate - 64.0).abs() < 64.0 * 0.1, "64 generations a second: {rate:.1}");

  // 3 · Space, then T three times: paused; three ticks of 272
  press(app, Key::Space);
  let paused = generation(app);
  for _ in 0..3 {
    ch(app, 't');
  }
  let f = settle(app);
  assert_eq!(f.generation, paused + 3 * 272, "three ticks of 272 generations");
  let d = app.dynamic(&f, &app.session.status());
  let ticks = d.get(Slot::Ticks).expect("the readout shows the tick count");
  assert!(ticks.ends_with(&format!("+ {}", paused % 272)) && ticks.contains("ticks"), "{ticks}");

  // 4 · C, the arrows, = =: the cell cursor; the scale twice doubled about it; the readings
  // under the cursor give the cell and its state
  ch(app, 'c');
  for k in [Key::Right, Key::Right, Key::Down] {
    press(app, k);
    app.apply(Command::KeyUp(k));
  }
  let c = app.cursor.expect("the cell cursor");
  let s0 = app.view.scale;
  let (w, h) = app.viewport_px();
  let before = app.view.pixel_of(w, h, c.0, c.1);
  ch(app, '=');
  ch(app, '=');
  assert_eq!(app.view.scale, s0.zoom_in().zoom_in(), "the scale, twice doubled");
  let after = app.view.pixel_of(w, h, c.0, c.1);
  assert!((before.0 - after.0).abs() <= 2.0 && (before.1 - after.1).abs() <= 2.0, "about the cursor");
  wait(app, Duration::from_secs(30), |a, _| a.under_cursor.is_some_and(|u| u.0 == c)).expect("the reading under the cursor");
  let state = app.session.with(move |u| {
    let mut out = [0u8; 1];
    u.read_region(ghl::Rect::new(c.0, c.1, 1, 1), &mut out);
    out[0]
  });
  assert_eq!(app.under_cursor, Some((c, state)), "the cell and its state");
  let cell = &app.probe_lines()[0];
  assert!(cell.0 == "Cell" && cell.1.starts_with(&format!("({}, {}): state {state}", c.0, c.1)), "the readings give the cell and its state: {cell:?}");

  // 5 · Ctrl+K, "run to", Enter, 2^20, Enter: stops at generation 1,048,576 exactly
  app.apply(Command::Key(Press::new(Key::Char('k'), Mods::CTRL)));
  type_text(app, "run to");
  press(app, Key::Enter);
  type_text(app, "2^20");
  press(app, Key::Enter);
  let f = wait(app, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 1 << 20).unwrap_or_else(|| {
    let f = app.session.frame();
    let st = app.session.status();
    panic!(
      "the run reaches 2^20: at {} long {} playing {} asked {:?} holder {:?} rate {:.3e} msg {:?}",
      f.generation,
      app.long.is_some(),
      app.playing,
      app.asked,
      st.holder,
      st.rate,
      app.said()
    )
  });
  assert_eq!(f.generation, 1_048_576);
  std::thread::sleep(Duration::from_millis(100));
  assert_eq!(generation(app), 1_048_576, "and stops there");

  // 6 · \: as fast as the frames allow, on the recursion
  ch(app, '\\');
  press(app, Key::Space);
  assert_eq!(app.asked, Asked::Max);
  // (the recursion leaps: the counter comes to the end of the count, 2^62, in about two seconds
  // and pauses there, where the rate may be read last under load)
  let ok = wait(app, Duration::from_secs(20), |a, _| a.session.status().rate > 1e12 || a.session.status().end).is_some();
  let st = app.session.status();
  assert!(ok, "every frame's time filled with generations: {:.3e} a second", st.rate);
  assert_eq!(st.holder, EngineKind::Host, "on the recursion");
  let state = app.readout_words().state;
  let at_end = st.end && state.starts_with("paused · full speed");
  assert!(state.starts_with("full speed") || at_end, "{state}");
}

/// Tab till the focus is there.
fn tab_to(app: &mut App, to: Focus) {
  for _ in 0..16 {
    if app.focus == to {
      return;
    }
    press(app, Key::Tab);
  }
  panic!("Tab comes to {to:?}: {:?}", app.focus);
}

/// The visuals on screen, in the layout's order.
fn visuals(app: &App) -> Vec<VisId> {
  let on = |b: &&ghl_ui::layout::PanelBox| b.shown.on_screen();
  app.layout.panels.iter().filter(on).filter_map(|b| if let PanelId::Vis(v) = b.id { Some(v) } else { None }).collect()
}

fn shown(app: &mut App, v: VisId) {
  wait(app, Duration::from_secs(60), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{} has its data", v.name()));
}

/// The whole table, one sitting: the start as in its first row, and every row after it by its keys alone.
///
/// spec: probe.hud, probe.race, overlay.nodes, vis.boards, vis.cross, visrule.gate, run.rewind, view.zoom
/// spec: file.library, light.hdr, light.activity, full.toggle, full.clean, full.saver
#[test]
fn the_whole_job_from_nothing_with_no_pointer() {
  let mut app = app();
  // (a display in HDR, for step 14)
  app.apply(Command::Display(Display { hdr: true, peak: 1000.0, full_frame: 600.0, sdr_white: 200.0, bits: Some(10), ..Default::default() }));
  steps_one_to_six(&mut app);
  wait(&mut app, Duration::from_secs(60), |a, _| a.session.status().end && !a.playing).expect("the count's end, 2^62, where it pauses");

  // 7 · Home, I; Ctrl+K, "per frame", Enter, 2^10, Enter; X, Space: from the start again, 1,024 generations a frame, the
  // first stride of them a race; the instruments
  press(&mut app, Key::Home);
  assert_eq!(generation(&mut app), 0);
  ch(&mut app, 'i');
  assert!(app.layout.panel(PanelId::Engines).is_some_and(|b| b.shown.on_screen()), "the instruments");
  app.apply(Command::Key(Press::new(Key::Char('k'), Mods::CTRL)));
  type_text(&mut app, "per frame");
  press(&mut app, Key::Enter);
  type_text(&mut app, "2^10");
  press(&mut app, Key::Enter);
  assert_eq!(app.asked, Asked::Stride(10));
  let before = app.session.with(|u| u.race_records(None)).last().map(|r| r.seq);
  ch(&mut app, 'x');
  assert!(app.said().contains("is a race of the engines"), "{}", app.said());
  press(&mut app, Key::Space);
  let race = |a: &App| a.session.with(move |u| u.race_records(before)).into_iter().find(|r| r.duel);
  wait(&mut app, Duration::from_secs(60), |a, _| race(a).is_some()).expect("a race of the engines");
  let r = race(&app).unwrap();
  assert!(r.held && r.winner.is_some() && r.contenders.len() >= 2, "who took part, and who has the state: {r:?}");
  assert!(r.contenders.iter().all(|c| !c.ran.is_zero()), "each one's time: {r:?}");

  // 8 · \, then O N: at full speed again, on the recursion; the quadtree's nodes by ID, at once while that holds the state
  ch(&mut app, '\\');
  wait(&mut app, Duration::from_secs(60), |a, _| a.session.status().end && !a.playing).expect("the count's end");
  assert_eq!(app.session.status().holder, EngineKind::Host);
  ch(&mut app, 'o');
  ch(&mut app, 'n');
  let nodes = |f: &ghl::live::Frame| f.layers.iter().find(|l| l.name == Ov::Nodes.layer_name()).map_or(0, |l| l.marks.len());
  wait(&mut app, Duration::from_secs(20), |_, f| nodes(f) > 1).expect("the nodes, outlined");

  // 9 · F 1: the board of the rule, its gates lit by the 32 cells under the cursor
  ch(&mut app, 'f');
  ch(&mut app, '1');
  assert_eq!(visuals(&app), [VisId::Network, VisId::GateRows, VisId::Word]);
  shown(&mut app, VisId::Network);
  let c = app.cursor.expect("the cell cursor, from step 4");
  let word = |a: &App| a.visuals.got[&Fetch::Word].data.downcast_ref::<WordData>().expect("the word's").clone();
  let w = word(&app);
  assert_eq!((w.x0, w.y), (c.0.div_euclid(32) * 32, c.1), "the word under the cursor");
  let net = w.net.clone().expect("the rule's network");
  assert_eq!(net.gates.len(), 317, "the rule's gates");
  assert_eq!(w.trace.len(), net.n_in + 317, "each with its 32 bits");

  // 10 · Tab to the network, the arrows to a gate, Enter: where in view that gate is a one, marked in the universe
  let (mut h, _rs) = harness(app);
  h.run_steps(3);
  let app = &mut h.state_mut().app;
  tab_to(app, Focus::Panel(PanelId::Vis(VisId::Network)));
  let mut on = None;
  for _ in 0..80 {
    press(app, Key::Right);
    app.tick(app.now + 0.01);
    on = app.marks.read.as_ref().and_then(|r| r.mark.thing).and_then(|t| if let Thing::Gate(g) = t { Some(g) } else { None }).filter(|g| *g >= net.n_in);
    if on.is_some() {
      break;
    }
  }
  let gate = on.expect("a gate under the network's cursor");
  press(app, Key::Enter);
  assert_eq!(app.picks().gate, Some(gate));
  wait(app, Duration::from_secs(20), |a, _| a.gate_mask().is_some()).expect("the cells it gives a one for, marked");

  // 11 · Home, Space: the start within a frame, and the same run in a small part of its first time
  press(app, Key::Home);
  assert_eq!(generation(app), 0);
  press(app, Key::Space);
  wait(app, Duration::from_secs(20), |a, _| a.session.status().end && !a.playing).expect("the end again");

  // 12 · Tab back to the universe, - thirteen times: a pixel for 512 cells a side; the counter is one, lifted by the gain
  // beside the scale
  tab_to(app, Focus::Universe);
  for _ in 0..13 {
    ch(app, '-');
  }
  assert_eq!(app.view.scale, Scale::Cells(9), "a pixel for 512 cells a side");
  let f = wait(app, Duration::from_secs(20), |_, f| f.view.level == 9).expect("a frame of that scale");
  assert_eq!(app.update_gain(&f), 8.0, "as the frame is drawn");
  assert!(app.scale_words().ends_with(" ×8"), "beside the scale: {}", app.scale_words());

  // 13 · Ctrl+L, metapixel-galaxy, Enter: a second universe, under Life; Space: it plays
  wait(app, Duration::from_secs(60), |a, _| a.library_ready()).expect("the library is read");
  app.apply(Command::Key(Press::new(Key::Char('l'), Mods::CTRL)));
  type_text(app, "metapixel-galaxy");
  press(app, Key::Enter);
  wait(app, Duration::from_secs(60), |a, _| a.doc.name == "metapixel-galaxy.mc.gz").expect("the first pattern of the names left is opened");
  assert_eq!(app.doc.rule.name(), "B3/S23");
  assert!(app.picks().gate.is_none(), "another rule: the gate picked is let go");
  press(app, Key::Space);
  wait(app, Duration::from_secs(60), |_, f| f.generation > 0).expect("it plays");

  // 14 · L H, L A: HDR output off and on; the light of what changed
  let (hdr, glow) = (app.settings.light.hdr, app.settings.light.afterglow);
  for (key, now) in [('h', (!hdr, glow)), ('a', (!hdr, !glow)), ('h', (hdr, !glow)), ('a', (hdr, glow))] {
    ch(app, 'l');
    ch(app, key);
    assert_eq!((app.settings.light.hdr, app.settings.light.afterglow), now, "L {key}: {}", app.said());
  }

  // 15 · F 5: the board of the race
  ch(app, 'f');
  ch(app, '5');
  assert_eq!(visuals(app), [VisId::Holder, VisId::Races, VisId::Film]);
  shown(app, VisId::Holder);

  // 16 · F11, F10: fullscreen, and nothing but the universe
  press(app, Key::F(11));
  press(app, Key::F(10));
  assert!(app.fullscreen && app.clean && app.requests.contains(&Request::Fullscreen(true)));
  assert!(app.visual_draws().is_empty(), "no panel");

  // 17 · F9: the playlist, till Esc; what it found comes back
  press(app, Key::F(9));
  applied(app);
  assert_eq!(app.doc.name, "hutton32b_8bit_counter.rle", "the first entry of the list as shipped");
  wait(app, Duration::from_secs(20), |_, f| f.generation > 0).expect("it plays");
  press(app, Key::Escape);
  assert!(app.saver.is_none());
  wait(app, Duration::from_secs(60), |a, _| a.doc.name == "metapixel-galaxy.mc.gz").expect("the pattern it found");
  assert!(app.fullscreen && app.clean, "as it was");
  press(app, Key::Escape);
  press(app, Key::F(11));
  assert!(!app.fullscreen && !app.clean, "and back to the window");
}
