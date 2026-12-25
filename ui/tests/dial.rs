//! The dial as a person reads it (ui/spec.html, Probe and instruments: The dial; the main
//! window's drawing, its callout 5): the speed had as a band on one logarithmic scale to 2^40, cut
//! and then max, in the colour of the engine that gives it, the needle across its end and the
//! figure with its power of ten in its middle; the speed asked marked on the scale and named under
//! it; after a rewind, where the first run stood; around the figure, who held the state in each of
//! the last sixty seconds; the ring that turns at the speed of the rate; and under the figure the
//! circuit, which holds the run on an engine or leaves engines out of the race at a click. The
//! dial is a control as well: a press or a drag on its scale asks for a speed, the wheel over it
//! halves or doubles it, and what a click works is lit under the pointer.

use crate::common;

use common::{e2e::*, *};
use egui_kittest::kittest::Queryable;
use ghl::EngineKind;
use ghl_ui::{
  app::{
    light::Display,
    pages::{Section, Value},
    scene::{dial_drawn, dial_engine, dial_figure, dial_share, dial_turn_speed, engine_colour, DialDraw, DialRoom, Slot, DIAL_TOP, HELD_KEPT},
    Asked, CircuitCmd, Command,
  },
  board::{PanelId, Shown},
  compose::dial::{angle, R},
};

/// spec: probe.dial
#[test]
fn the_dial_reads_the_rate_had_and_the_speed_asked_on_one_logarithmic_scale_of_every_speed() {
  // the scale: from the slowest rung, a generation every 16 s, to 2^64 a second, past the end of
  // the count reached in a second
  assert_eq!(dial_share(2f64.powi(-4)), 0.0);
  assert_eq!(dial_share(2f64.powi(40)), DIAL_TOP, "2^40 before the cut");
  assert!((angle(DIAL_TOP) - (405.0 - 24.0)).abs() < 1e-3, "24 degrees before the end");
  assert!((dial_share(2f64.powi(18)) - 0.5 * DIAL_TOP).abs() < 1e-6, "2^18 halfway to 2^40");
  assert_eq!(dial_share(0.0), 0.0, "no rate: at the start");
  assert_eq!(dial_share(2f64.powi(64)), DIAL_TOP, "past 2^40: at 2^40, never past the cut");
  assert_eq!(dial_figure(44_491.0), ("4.45".to_string(), Some(4)));
  assert_eq!(dial_figure(9_996.0), ("1.00".to_string(), Some(4)), "rounded up to the next power");
  assert_eq!(dial_figure(5.0), ("5.00".to_string(), None));
  assert_eq!(dial_figure(0.0), ("0".to_string(), None));
  // the chrome knows of them only the room they take: other digits, and it is not built again
  assert_eq!(DialRoom::of(3.77e4), DialRoom::of(9.81e7));
  assert_eq!(DialRoom::of(4.45e4), DialRoom { rate: 4, power: Some(1) });
  assert_eq!(DialRoom::of(0.0), DialRoom { rate: 1, power: None });
  assert_ne!(DialRoom::of(9.99e9), DialRoom::of(1.0e10), "a sign more in the power of ten");
  let mut app = app_shipped(2560.0, 1440.0);
  assert_eq!(app.layout.panel(PanelId::Dial).map(|b| b.shown), Some(Shown::Open), "on the board as shipped");
  // playing: the band runs to the rate of the status the frame is drawn with, in its engine's
  // colour, and the figure is that rate
  app.apply(Command::act("run.play"));
  run_for(&mut app, 1.5);
  let st = app.session.status();
  assert!(st.running && st.rate > 0.0, "guard: a rate: {} {} at {}", st.running, st.rate, st.generation);
  let d = app.dynamic(&app.session.frame(), &st);
  let dial = d.dial.clone().expect("the dial's moving parts");
  assert_eq!(dial.had, dial_drawn(dial_share(st.rate)), "to a 2048th of the scale");
  assert!((dial.had - dial_share(st.rate)).abs() <= 0.5 / 2048.0);
  let engine = st.engine.unwrap_or(st.holder);
  assert_eq!(dial.engine, engine_colour(engine));
  let (digits, power) = dial_figure(st.rate);
  assert_eq!(d.get(Slot::DialRate).map(str::to_string), Some(power.map_or(digits.clone(), |_| format!("{digits} × 10"))), "the figure and its ten on one line");
  assert_eq!(d.get(Slot::DialPower).map(str::to_string), power.map(|e| e.to_string()), "its power raised after it");
  // the frames a second are those the display presented
  assert_eq!(d.get(Slot::DialFps).map(str::to_string), Some(format!("{:.0}", app.frame_stats().shown_rate)));
  // the engine named over the figure; the speed asked at its rung, at the end for as fast as the
  // frames allow, and none for a speed by frames
  let s = app.scene().dial.expect("the dial's words");
  // (by the name the Engines panel's rows have for it)
  assert_eq!(s.engine, dial_engine(app.session.status().engine.unwrap_or(app.session.status().holder)));
  assert_eq!((s.asked, s.asked_words.as_str()), (Some(dial_share(64.0)), "asked: 2^6"));
  app.apply(Command::act("run.max"));
  let s = app.scene().dial.expect("the dial's words");
  assert_eq!((s.asked, s.asked_words.as_str()), (Some(1.0), "asked: max"));
  app.apply(Command::value("run.stride", "2^8"));
  let s = app.scene().dial.expect("the dial's words");
  assert_eq!((s.asked, s.asked_words.as_str()), (None, "asked: 2^8 a frame"));
  // paused, nothing is had
  app.apply(Command::act("run.play"));
  app.session.settle();
  let st = app.session.status();
  let d = app.dynamic(&app.session.frame(), &st);
  assert_eq!(d.dial.as_ref().map(|d| d.had), Some(0.0));
  assert_eq!(d.get(Slot::DialRate), Some("0"));
}

/// spec: probe.dial
#[test]
fn after_a_rewind_the_dial_keeps_where_the_first_run_stood_and_its_ring_the_last_minutes_holders() {
  let mut app = app_shipped(2560.0, 1440.0);
  app.apply(Command::act("run.play"));
  run_for(&mut app, 2.5);
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  assert!(d.dial.as_ref().is_some_and(|d| d.first.is_none()), "no notch in the first run");
  // the inner ring: a mark a second, the newest at the end; the seconds before the pattern was
  // opened are none
  let dial = d.dial.clone().expect("the dial");
  assert_eq!(dial.held.len(), HELD_KEPT);
  let seen = app.holders.len();
  assert!((2..=3).contains(&seen), "a holder each second: {seen}");
  assert!(dial.held[..HELD_KEPT - seen].iter().all(Option::is_none), "before the pattern, none");
  let holder = app.session.status().holder;
  assert_eq!(dial.held[HELD_KEPT - 1], Some((engine_colour(holder), true)), "the last second's, what holds it now");
  for (k, h) in app.holders.iter().enumerate() {
    assert_eq!(dial.held[HELD_KEPT - seen + k], Some((engine_colour(*h), *h == holder)));
  }
  // rewound: the first run's last rate is kept, and the dial says where it stood
  app.apply(Command::act("run.rewind"));
  let first = app.first_rate.expect("the first run's rate, kept at the rewind");
  assert!(first > 0.0);
  app.apply(Command::act("run.play"));
  run_for(&mut app, 0.5);
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  assert_eq!(d.dial.as_ref().and_then(|d| d.first), Some(dial_drawn(dial_share(first))));
  // a second rewind keeps the first run's
  app.apply(Command::act("run.rewind"));
  assert_eq!(app.first_rate, Some(first), "the first run's, not the second's");
}

/// spec: probe.dial
#[test]
fn the_needle_is_lit_on_a_display_in_hdr_unless_its_setting_is_off() {
  let mut app = app_shipped(1920.0, 1080.0);
  let light = |app: &ghl_ui::app::App| app.dynamic(&app.session.frame(), &app.session.status()).dial.expect("the dial").light;
  assert_eq!(light(&app), 1.0, "without HDR, as white as paper");
  app.apply(Command::Display(Display::hdr(1000.0, 200.0)));
  assert!(app.levels().hdr, "guard: on a display in HDR");
  assert!(light(&app) > 1.0, "lit past paper white");
  let page = app.page(Section::Panel(PanelId::Dial));
  let i = page.iter().position(|s| s.name == "The needle glows").expect("the dial's setting");
  app.set(Section::Panel(PanelId::Dial), i, Value::Bool(false));
  assert!(!app.settings.dial.needle_glows);
  assert_eq!(light(&app), 1.0, "its setting off: as white as paper");
}

type H = egui_kittest::Harness<'static, World>;

fn px(img: &image::RgbaImage, x: f32, y: f32) -> [u8; 4] {
  img.get_pixel(x.floor().clamp(0.0, img.width() as f32 - 1.0) as u32, y.floor().clamp(0.0, img.height() as f32 - 1.0) as u32).0
}

/// The engines' colours and the glow's, near enough over the dial's dark disc.
fn near(p: [u8; 4], c: [u8; 3], by: i32) -> bool {
  (0..3).all(|k| (p[k] as i32 - c[k] as i32).abs() <= by)
}

/// spec: probe.dial
#[test]
fn the_dial_is_drawn_as_the_main_windows_drawing_has_it() {
  let size = egui::vec2(2560.0, 1440.0);
  let app = app_shipped(size.x, size.y);
  let (mut h, rs): (H, _) = harness(app);
  // the universe away from under it, so that what is not the dial is black
  h.state_mut().app.apply(Command::value("view.goto", "-4000,-4000"));
  let rect = h.state().app.layout.panel(PanelId::Dial).expect("the dial").rect;
  assert_eq!(rect, egui::Rect::from_min_size(egui::pos2(420.0, 58.0), egui::vec2(320.0, 320.0)), "where the drawing has it");
  // the drawing's run: 44,491 generations a second on CPU tiles, the first run at 34,300; CPU
  // tiles held the state but for three seconds of the recursion
  let tiles = engine_colour(EngineKind::HostCells);
  let recursion = engine_colour(EngineKind::Host);
  let held: Vec<Option<([u8; 3], bool)>> = (0..HELD_KEPT).map(|i| Some(if (21..24).contains(&i) { (recursion, false) } else { (tiles, true) })).collect();
  let had = dial_share(44_491.0);
  let first = dial_share(34_300.0);
  h.state_mut().dial = Some(DialDraw { had, first: Some(first), engine: tiles, held, turn: 0.0, light: 1.0, current: None });
  // and its figures, asked for as fast as the frames allow
  h.state_mut().app.apply(Command::act("run.max"));
  h.state_mut().pinned = vec![
    (Slot::DialRate, "4.45 × 10".into()),
    (Slot::DialPower, "4".into()),
    (Slot::DialFps, "473".into()),
  ];
  // what stands as the drawing has it: CPU tiles over 4.45 × 10^4 at 473 FPS, every breaker
  // closed and no hold, plain cells holding the state, the GPU's engines left out by the machine
  h.state_mut().dial_scene = Some(|d| {
    d.engine = dial_engine(EngineKind::HostCells).into();
    d.engine_colour = engine_colour(EngineKind::HostCells);
    d.room = DialRoom::of(4.45e4);
    d.circuit.held = None;
    d.circuit.holder = EngineKind::HostCells;
    for e in &mut d.circuit.engines {
      e.member = true;
      e.off = e.kind.on_gpu().then(|| "no GPU".to_string());
    }
  });
  h.run_steps(3);
  prepare(&mut h, &rs);
  let img = h.render().expect("a render");
  let c = rect.center();
  let on = |r: f32, deg: f32| {
    let (s, k) = deg.to_radians().sin_cos();
    px(&img, c.x + r * k, c.y + r * s)
  };
  // the band on its circle in the engine's colour, from the scale's start to the rate, no further
  let (a0, ah, af) = (angle(0.0), angle(had), angle(first));
  assert!(near(on(R - 9.0, (a0 + ah) / 2.0), tiles, 12), "the band: {:?}", on(R - 9.0, (a0 + ah) / 2.0));
  assert!(!near(on(R - 9.0, ah + 12.0), tiles, 60), "no band past the rate");
  // the notch across it where the first run stood
  assert!(on(R - 9.0, af).iter().take(3).all(|&v| v < 40), "the notch: {:?}", on(R - 9.0, af));
  assert!(near(on(R - 9.0, af - 3.0), tiles, 12), "the band beside the notch: {:?}", on(R - 9.0, af - 3.0));
  // the needle across the band's end and past the scale, in the glow's colour
  let glow = [0xC6, 0xDB, 0xE0];
  assert!(near(on(R + 6.0, ah), glow, 40), "the needle past the scale: {:?}", on(R + 6.0, ah));
  assert!(near(on(R - 20.0, ah), glow, 40), "and inside the band: {:?}", on(R - 20.0, ah));
  // the inner ring: the recursion's three seconds at full, the tiles' at four fifths
  let mid = |i: f32| angle((i + 0.5) / HELD_KEPT as f32);
  assert!(near(on(R - 29.0, mid(22.0)), recursion, 12), "the recursion's second: {:?}", on(R - 29.0, mid(22.0)));
  let t = on(R - 29.0, mid(40.0));
  assert!(t[0] > 150 && t[1] > 100 && t[2] < 40, "a second of the tiles: {t:?}");
  // the scale: a long mark at 2^30, in the chrome's blue; past 2^40 the scale is cut
  let at30 = angle(dial_share(2f64.powi(30)));
  let m = on(R + 6.0, at30);
  assert!(m[2] > m[0] + 20, "the scale's mark at 2^30: {m:?}");
  let gap = on(R, (ghl_ui::compose::dial::CUT.0 + ghl_ui::compose::dial::CUT.1) / 2.0);
  assert!(gap.iter().take(3).all(|&v| v < 40), "no scale in the cut: {gap:?}");
  // the figure and its power of ten on one line, centred under the engine as a whole
  let slots = &h.state().out_slots;
  let figure = slots.iter().find(|s| s.slot == Slot::DialRate).expect("the figure's slot");
  let up = slots.iter().find(|s| s.slot == Slot::DialPower).expect("its power's slot");
  assert!((up.rect.min.x - figure.rect.max.x).abs() < 1.5, "the power right after the figure");
  assert!(up.rect.max.y < figure.rect.max.y, "raised");
  // the circuit: the output lit in plain cells' colour where it rises to the ring
  // (in dashes, as what runs under the disc: half of its height)
  let rise: Vec<_> = (0..12).map(|i| px(&img, c.x + 66.5, c.y + 68.0 + i as f32)).collect();
  let warm = rise.iter().filter(|p| p[0] > 90 && p[0] as i32 > p[2] as i32 + 50).count();
  assert!((5..=8).contains(&warm), "the output's rise: {rise:?}");
  for s in [Slot::DialPower, Slot::DialFps, Slot::Dial] {
    assert!(slots.iter().any(|p| p.slot == s), "{s:?} placed");
  }
  // the picture, beside the drawing's, for the eye
  let crop = image::imageops::crop_imm(&img, rect.min.x as u32, rect.min.y as u32, 320, 320).to_image();
  webp_snapshot(&crop, "dial");
}

/// spec: probe.dial
#[test]
fn a_small_dial_shows_the_band_and_the_figure_and_a_large_one_grows_its_picture() {
  use ghl_ui::board::Place;
  let size = egui::vec2(2560.0, 1440.0);
  let (mut h, rs): (H, _) = harness(app_shipped(size.x, size.y));
  h.state_mut().app.apply(Command::value("view.goto", "-4000,-4000"));
  let tiles = engine_colour(EngineKind::HostCells);
  let had = dial_share(44_491.0);
  let place = |h: &mut H, r: egui::Rect| {
    let app = &mut h.state_mut().app;
    let p = app.settings.board.panel_mut(PanelId::Dial);
    p.place = Place::of(r, size);
    p.shown = Shown::Open;
    app.relayout();
    h.state_mut().dial = Some(DialDraw { had, first: None, engine: tiles, held: Vec::new(), turn: 0.0, light: 1.0, current: None });
    h.run_steps(3);
    prepare(h, &rs);
    let img = h.render().expect("a render");
    let b = *h.state().app.layout.panel(PanelId::Dial).expect("the dial");
    (img, b)
  };
  // at its least, 200 × 200: the band and the figure over its unit, no inner ring, no first run
  let (img, b) = place(&mut h, egui::Rect::from_min_size(egui::pos2(900.0, 400.0), egui::vec2(200.0, 200.0)));
  assert_eq!(b.step, 0, "the first step of detail");
  let app = &h.state().app;
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  assert!(d.dial.as_ref().is_some_and(|d| d.held.is_empty()), "no inner ring");
  assert!(!h.state().out_slots.iter().any(|s| s.slot == Slot::DialPower) || d.get(Slot::DialPower).is_some(), "the figure's power where it has one");
  assert!(h.query_by_label_contains("Hold the run on").is_none(), "no circuit at the first step");
  let k = 200.0 / 320.0;
  let c = b.rect.center();
  let on = |img: &image::RgbaImage, r: f32, deg: f32| {
    let (s, cs) = deg.to_radians().sin_cos();
    px(img, c.x + r * cs, c.y + r * s)
  };
  assert!(near(on(&img, (R - 9.0) * k, (angle(0.0) + angle(had)) / 2.0), tiles, 16), "the band, smaller");
  let small = image::imageops::crop_imm(&img, b.rect.min.x as u32, b.rect.min.y as u32, 200, 200).to_image();
  webp_snapshot(&small, "dial_small");
  // larger, its picture grows with the panel's shorter side, centred in it
  let (img, b) = place(&mut h, egui::Rect::from_min_size(egui::pos2(900.0, 300.0), egui::vec2(640.0, 480.0)));
  let k = 480.0 / 320.0;
  let c = b.rect.center();
  let on = |r: f32, deg: f32| {
    let (s, cs) = deg.to_radians().sin_cos();
    px(&img, c.x + r * cs, c.y + r * s)
  };
  assert!(near(on((R - 9.0) * k, (angle(0.0) + angle(had)) / 2.0), tiles, 16), "the band, larger: {:?}", on((R - 9.0) * k, 180.0));
  assert!(!near(on(R - 9.0, 180.0), tiles, 60), "not where it is drawn at 320");
  let large = image::imageops::crop_imm(&img, b.rect.min.x as u32, b.rect.min.y as u32, 640, 480).to_image();
  webp_snapshot(&large, "dial_large");
}

/// spec: probe.dial
#[test]
fn the_ring_turns_at_the_speed_of_the_rate_on_its_logarithm_and_stands_still_while_paused() {
  assert_eq!(dial_turn_speed(0.0), 0.0, "no rate: still");
  assert_eq!(dial_turn_speed(2f64.powi(-4)), 0.0, "the slowest rung: still");
  assert!((dial_turn_speed(2f64.powi(18)) - 15.0).abs() < 1e-9, "halfway up the logarithm, half the speed");
  assert_eq!(dial_turn_speed(2f64.powi(40)), 30.0, "2^40: once round in twelve seconds");
  assert_eq!(dial_turn_speed(2f64.powi(60)), 30.0, "and no faster past it");
  let mut app = app_shipped(2560.0, 1440.0);
  let before = app.dial_turned;
  run_for(&mut app, 0.5);
  assert_eq!(app.dial_turned, before, "paused, the ring stands");
  app.apply(Command::act("run.play"));
  run_for(&mut app, 1.5);
  let st = app.session.status();
  assert!(st.running && st.rate > 0.0, "guard: a rate");
  assert!(app.dial_turned > before, "playing, it turns");
  let d = app.dynamic(&app.session.frame(), &st);
  assert_eq!(d.dial.as_ref().map(|d| d.turn), Some(ghl_ui::app::scene::dial_turn(app.dial_turned)), "drawn where it has turned to");
}

/// The circuit of the dial as the app has it, once the session has answered.
fn circuit(app: &mut ghl_ui::app::App) -> ghl_ui::app::scene::Circuit {
  app.session.settle();
  // (the engines are read on a thread of their own while the dial is shown)
  for _ in 0..50 {
    if app.probe.engines.is_some() && app.probe.engines_job.is_none() {
      break;
    }
    run_for(app, 0.1);
  }
  app.session.settle();
  app.dial_circuit(&app.session.status())
}

/// spec: probe.circuit
#[test]
fn the_circuit_shows_which_engines_race_which_holds_the_run_and_lights_the_output_from_the_holder() {
  let mut app = app_shipped(2560.0, 1440.0);
  run_for(&mut app, 0.5);
  let c = circuit(&mut app);
  assert_eq!(c.engines.iter().map(|e| e.kind).collect::<Vec<_>>(), ghl::RACE_ENGINES.to_vec(), "every engine of the race, in its order");
  assert!(c.engines.iter().all(|e| e.member), "as opened, every breaker closed");
  assert_eq!(c.held, None, "no hold: the race's bus is live");
  assert_eq!(c.holder, app.session.status().holder, "the output lit from what holds the state");
  // the engines the rule or the machine leaves out, as the session says, with why
  for (k, r) in app.session.engines() {
    let e = c.engines.iter().find(|e| e.kind == k).expect("the engine");
    assert_eq!(e.off.is_some(), r.is_err(), "{}: {:?}", k.name(), r);
  }
}

/// While the run plays a light leaves the source that feeds once a second, and comes into the inner ring as that takes a mark: each is seen from its
/// source on, goes on as time does, and is there to its end, also when the run is paused meanwhile. Then none leaves.
/// spec: probe.circuit
#[test]
fn a_light_a_second_runs_through_the_circuit_from_its_source_to_its_end() {
  use ghl_ui::compose::dial::circuit::{self as g, Source};
  let mut app = app_shipped(2560.0, 1440.0);
  run_for(&mut app, 0.3);
  let lights = |a: &ghl_ui::app::App| {
    let st = a.session.status();
    a.dynamic(&a.session.frame(), &st).dial.and_then(|d| d.current).map(|c| (c.wiring, c.lights))
  };
  assert_eq!(lights(&app), None, "none in a universe that has not played");
  app.apply(Command::act("run.play"));
  // by the app's own clock, a frame a hundredth of a second: when each was seen first, and how old it was then and is
  wait(&mut app, std::time::Duration::from_secs(10), |a, _| a.session.status().running).expect("it plays");
  let (from, step) = (app.now, 0.01);
  let mut seen: Vec<(f64, f32, f32)> = Vec::new(); // (left at, first seen at the age, last seen at)
  let mut marks: Vec<f64> = Vec::new();
  let mut held = app.holders.len();
  let look = |app: &ghl_ui::app::App, seen: &mut Vec<(f64, f32, f32)>| {
    let Some((wiring, lights)) = lights(app) else { return };
    assert!(wiring.held.is_none() && wiring.engines == app.dial_circuit(&app.session.status()).wiring().engines);
    for (age, source) in lights {
      assert_eq!(source, Source::Race);
      let left = app.now - age as f64;
      match seen.iter_mut().find(|l| (l.0 - left).abs() < 0.1) {
        Some(l) => l.2 = age,
        None => seen.push((left, age, age)),
      }
    }
  };
  for k in 1..=700 {
    app.tick(from + k as f64 * step);
    if app.holders.len() != held {
      held = app.holders.len();
      marks.push(app.now);
    }
    look(&app, &mut seen);
  }
  assert!((5..=8).contains(&seen.len()) && seen.windows(2).all(|w| (w[1].0 - w[0].0 - 1.0).abs() < 0.05), "one a second: {seen:?}");
  assert!(seen.iter().all(|l| l.1 < 0.03), "each is seen as it leaves its source: {seen:?}");
  let runs = g::runs() as f64;
  let come: Vec<f64> = seen.iter().map(|l| l.0 + runs).filter(|t| *t < app.now).collect();
  assert!(come.len() > 2 && come.iter().all(|t| marks.iter().any(|m| (m - t).abs() < 0.05)), "each into the ring as that takes a mark: {come:?}, {marks:?}");
  // paused: what is under way goes on to its end, and no other leaves
  app.apply(Command::act("run.play"));
  wait(&mut app, std::time::Duration::from_secs(10), |a, _| !a.session.status().running).expect("paused");
  let (from, n) = (app.now, seen.len());
  for k in 1..=500 {
    app.tick(from + k as f64 * step);
    look(&app, &mut seen);
  }
  assert_eq!((seen.len(), lights(&app)), (n, None));
  assert!(seen.iter().all(|l| l.2 > g::through() - 0.05), "none is cut off: {seen:?}, {}", g::through());
}

/// spec: probe.hold-switch
#[test]
fn a_click_on_an_engines_switch_holds_the_run_there_and_the_races_source_lets_it_go() {
  let mut app = app_shipped(2560.0, 1440.0);
  run_for(&mut app, 0.5);
  app.apply(Command::Circuit(CircuitCmd::Hold(Some(EngineKind::HostCells))));
  let c = circuit(&mut app);
  assert_eq!(c.held, Some(EngineKind::HostCells), "held on plain cells: its switch closed");
  // another switch moves the hold in one click, whichever engine runs
  app.apply(Command::Circuit(CircuitCmd::Hold(Some(EngineKind::Host))));
  assert_eq!(circuit(&mut app).held, Some(EngineKind::Host));
  // held, the run goes to it
  app.apply(Command::act("run.play"));
  run_for(&mut app, 1.0);
  assert_eq!(app.session.status().holder, EngineKind::Host, "the recursion holds the state");
  // the race's source lets it go
  app.apply(Command::Circuit(CircuitCmd::Hold(None)));
  assert_eq!(circuit(&mut app).held, None, "released: the engines race again");
}

/// spec: probe.race-among
#[test]
fn a_click_on_a_breaker_leaves_its_engine_out_of_the_race_and_another_takes_it_back() {
  let mut app = app_shipped(2560.0, 1440.0);
  run_for(&mut app, 0.5);
  app.apply(Command::Circuit(CircuitCmd::Breaker(EngineKind::HostCells)));
  let c = circuit(&mut app);
  assert!(!c.engines[1].member, "plain cells' breaker open");
  assert_eq!(app.session.status().left_out, vec![EngineKind::HostCells], "left out of the race");
  // playing, no stride goes to it
  app.apply(Command::act("run.play"));
  run_for(&mut app, 1.0);
  assert_ne!(app.session.status().engine, Some(EngineKind::HostCells), "no stride on plain cells");
  // the choice is the pattern's: a rewind keeps it, another pattern opened has every engine race
  app.apply(Command::act("run.rewind"));
  assert!(!circuit(&mut app).engines[1].member, "kept through a rewind");
  // closed again, it races
  app.apply(Command::Circuit(CircuitCmd::Breaker(EngineKind::HostCells)));
  let c = circuit(&mut app);
  assert!(c.engines.iter().all(|e| e.member) && app.session.status().left_out.is_empty(), "every breaker closed");
  // the last breaker of an engine that can run stays closed
  let runs: Vec<EngineKind> = c.engines.iter().filter(|e| e.off.is_none()).map(|e| e.kind).collect();
  for k in &runs[1..] {
    app.apply(Command::Circuit(CircuitCmd::Breaker(*k)));
  }
  let c = circuit(&mut app);
  assert_eq!(c.engines.iter().filter(|e| e.member && e.off.is_none()).count(), 1, "one left: {:?}", app.session.status().left_out);
  app.apply(Command::Circuit(CircuitCmd::Breaker(runs[0])));
  let c = circuit(&mut app);
  assert!(c.engines.iter().find(|e| e.kind == runs[0]).is_some_and(|e| e.member), "the last stays in");
  assert!(app.message.as_ref().is_some_and(|m| m.text().contains("stays in the race")), "and says so: {:?}", app.message);
}

/// A light is on the dashes it has come to and on no other, on the pixels they have, wherever it is and at every scale of the display: along the bus and
/// down the breakers that are closed, and out of the engine that holds the state into the ring.
/// spec: probe.circuit
#[test]
fn the_light_is_on_the_dashes_it_has_come_to_and_on_no_other() {
  use ghl_ui::{
    app::scene::Current,
    compose::dial::circuit::{self as g, Of, Source, Wiring},
  };
  for scale in [1.0f32, 1.25, 1.5, 2.0] {
    let size = egui::vec2(1500.0, 900.0);
    let settings = common::apart(size);
    let mut a = ghl_ui::app::App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size, scale, engines: ghl::Config::cpu(), settings, ..Default::default() });
    let p = a.settings.board.panel_mut(PanelId::Dial);
    (p.shown, p.place) = (ghl_ui::board::Shown::Open, ghl_ui::board::Place::of(egui::Rect::from_min_size(egui::pos2(500.0, 200.0), egui::vec2(320.0, 320.0)), size));
    a.apply(Command::Panel(ghl_ui::app::PanelCmd::Focus(PanelId::Dial)));
    a.apply(Command::value("view.goto", "-4000,-4000"));
    let rect = a.layout.panel(PanelId::Dial).expect("the dial").rect;
    let (mut h, rs): (H, _) = harness(a);
    let tiles = engine_colour(EngineKind::HostCells);
    h.state_mut().dial_scene = Some(|d| {
      d.circuit.held = None;
      d.circuit.holder = EngineKind::HostCells;
      for e in &mut d.circuit.engines {
        e.member = true;
        e.off = e.kind.on_gpu().then(|| "no GPU".to_string());
      }
    });
    let wiring = Wiring { engines: vec![Some(true), Some(true), None, None, None], held: None, holder: 1 };
    let draw = |h: &mut H, lights: Vec<(f32, Source)>| {
      let current = (!lights.is_empty()).then(|| Current { wiring: wiring.clone(), colour: tiles, lights, light: 1.0 });
      h.state_mut().dial = Some(DialDraw { had: dial_share(44_491.0), first: None, engine: tiles, held: vec![Some((tiles, true)); HELD_KEPT], turn: 0.0, light: 1.0, current });
      h.run_steps(3);
      prepare(h, &rs);
      h.render().expect("a render")
    };
    let still = draw(&mut h, Vec::new());
    let wires = g::wires(&wiring);
    let mut looked = [0; 3];
    for age in (0..=15).map(|i| g::through() * i as f32 / 15.0) {
      let lights = vec![(age, Source::Race)];
      let img = draw(&mut h, lights);
      for (d, of) in &wires {
        let (a, b) = g::placed(d.a, d.b, rect.center(), 1.0, scale);
        let mid = (a + b.to_vec2()) / 2.0 * scale;
        let (x, y) = (mid.x.floor() as i32, mid.y.floor() as i32);
        // (the brightest of the pixels about its middle, as a light there would leave them)
        let bright = |img: &image::RgbaImage| (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))).map(|(i, j)| img.get_pixel((x + i) as u32, (y + j) as u32).0[2] as i32).max().unwrap();
        // (the rail goes behind the plates of the engines it passes)
        let hidden = *of == Of::Output && a.y == b.y && (0..5).any(|i| (((d.a.x + d.b.x) / 2.0) - g::x(i)).abs() < g::PLATE / 2.0 + 1.0);
        let should = if matches!(of, Of::Live(_) | Of::Output) { g::lit(d, age) } else { 0.0 };
        let more = bright(&img) - bright(&still);
        if hidden || (d.b - d.a).length() < 2.0 {
          continue;
        }
        if should > 0.35 {
          assert!(more > 10, "no light at {age} s, {scale}, on {d:?}: {more}");
          looked[if *of == Of::Output { 1 } else { 0 }] += 1;
        } else if should == 0.0 && !wires.iter().any(|(o, _)| g::lit(o, age) > 0.02 && ((o.a + o.b.to_vec2()) - (d.a + d.b.to_vec2())).length() < 10.0) {
          assert!(more.abs() <= 2, "light at {age} s, {scale}, on {d:?} of {of:?}: {more}");
          looked[2] += 1;
        }
      }
    }
    assert!(looked[0] >= 4 && looked[1] >= 4 && looked[2] > 60, "guard: dashes with light and without: {looked:?}");
  }
}

/// The dial on the shipped board, its middle, and the engines read for its circuit.
fn dial_harness() -> (H, egui_wgpu::RenderState, egui::Rect) {
  let size = egui::vec2(2560.0, 1440.0);
  let (mut h, rs): (H, _) = harness(app_shipped(size.x, size.y));
  h.state_mut().app.apply(Command::value("view.goto", "-4000,-4000"));
  for _ in 0..200 {
    h.run_steps(1);
    let a = &h.state().app;
    if a.probe.engines.is_some() && a.probe.engines_job.is_none() {
      break;
    }
    std::thread::sleep(std::time::Duration::from_millis(10));
  }
  h.run_steps(2);
  let rect = h.state().app.layout.panel(PanelId::Dial).expect("the dial").rect;
  (h, rs, rect)
}

/// Where the scale is at a speed of 2^e a second (`None`: as fast as the frames allow, past the cut).
fn on_scale(rect: egui::Rect, e: Option<i32>, r: f32) -> egui::Pos2 {
  use ghl_ui::compose::dial::{A1, CUT};
  let a = e.map_or((CUT.1 + A1) / 2.0, |e| angle(dial_share(2f64.powi(e))));
  let (s, k) = a.to_radians().sin_cos();
  rect.center() + egui::vec2(r * k, r * s)
}

fn press(h: &mut H, at: egui::Pos2) {
  h.hover_at(at);
  h.run_steps(2);
  h.drag_at(at);
  h.run_steps(2);
}

fn let_go(h: &mut H, at: egui::Pos2) {
  h.drop_at(at);
  h.run_steps(2);
  h.hover_at(egui::pos2(10.0, 700.0));
  h.run_steps(2);
}

fn cursor(h: &H) -> egui::CursorIcon {
  h.output().platform_output.cursor_icon
}

/// spec: probe.dial-set
#[test]
fn a_press_on_the_dials_scale_asks_for_its_rung_and_a_drag_takes_the_speed_asked_along() {
  let (mut h, _rs, rect) = dial_harness();
  // a press at 2^12 asks for it at once: the words under the scale and the run say so
  let at = on_scale(rect, Some(12), R);
  press(&mut h, at);
  assert_eq!(h.state().app.asked, Asked::PerSecond(12), "asked at the press");
  assert_eq!(h.state().app.scene().dial.expect("the dial").asked_words, "asked: 2^12");
  // held, the mark follows the pointer from rung to rung, each asked as it is reached, and stays
  // where it is let go; the dial stays where it is
  for e in [16, 22, 27, 30] {
    h.hover_at(on_scale(rect, Some(e), R + 4.0));
    h.run_steps(2);
    assert_eq!(h.state().app.asked, Asked::PerSecond(e), "asked at 2^{e} as the mark reached it");
  }
  let_go(&mut h, on_scale(rect, Some(30), R + 4.0));
  assert_eq!(h.state().app.asked, Asked::PerSecond(30), "kept where it was let go");
  assert_eq!(h.state().app.layout.panel(PanelId::Dial).expect("the dial").rect, rect, "a press on the scale moves no dial");
  // past the cut, as fast as the frames allow
  let at = on_scale(rect, None, R);
  press(&mut h, at);
  let_go(&mut h, at);
  assert_eq!(h.state().app.asked, Asked::Max, "past the cut: max");
  // a speed by frames gives way to the speed a second pressed
  h.state_mut().app.apply(Command::value("run.stride", "4096"));
  assert!(matches!(h.state().app.asked, Asked::Stride(_)), "a speed by frames: {:?}", h.state().app.asked);
  let at = on_scale(rect, Some(6), R);
  press(&mut h, at);
  let_go(&mut h, at);
  assert_eq!(h.state().app.asked, Asked::PerSecond(6), "the speed a second at the rung pressed");
  // a press anywhere else on the dial still moves it
  let corner = rect.min + egui::vec2(12.0, 12.0);
  press(&mut h, corner);
  for i in 1..=4 {
    h.hover_at(corner + egui::vec2(0.0, 40.0) * (i as f32 / 4.0));
    h.run_steps(1);
  }
  let_go(&mut h, corner + egui::vec2(0.0, 40.0));
  assert_eq!(h.state().app.asked, Asked::PerSecond(6), "moving the dial asks for nothing");
  let moved = h.state().app.layout.panel(PanelId::Dial).expect("the dial").rect;
  assert!(moved.min.y > rect.min.y + 20.0, "the dial moved: {moved:?}");
}

/// spec: probe.dial-wheel
#[test]
fn the_wheel_over_the_dial_halves_and_doubles_the_speed_asked_and_leaves_the_universe_as_it_is() {
  let (mut h, _rs, rect) = dial_harness();
  let at = on_scale(rect, Some(10), R);
  press(&mut h, at);
  let_go(&mut h, at);
  assert_eq!(h.state().app.asked, Asked::PerSecond(10));
  let scale = h.state().app.view.scale;
  let centre = h.state().app.view.clone();
  let wheel = |h: &mut H, notches: f32| {
    h.hover_at(rect.center() + egui::vec2(0.0, -60.0));
    h.run_steps(1);
    h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, notches), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
  };
  wheel(&mut h, 1.0);
  assert_eq!(h.state().app.asked, Asked::PerSecond(11), "a notch up: twice the speed");
  wheel(&mut h, -1.0);
  wheel(&mut h, -1.0);
  assert_eq!(h.state().app.asked, Asked::PerSecond(9), "two notches down: a quarter");
  assert_eq!(h.state().app.view.scale, scale, "the universe under the dial does not zoom");
  assert_eq!(format!("{:?}", h.state().app.view), format!("{centre:?}"), "nor move");
}

/// spec: probe.dial-hover
#[test]
fn what_a_click_works_on_the_dial_is_lit_under_the_pointer_and_the_pointer_becomes_a_hand() {
  use ghl_ui::compose::dial::circuit as g;
  let (mut h, rs, rect) = dial_harness();
  let c = rect.center();
  // away from every control: the arrow
  h.hover_at(c + egui::vec2(0.0, -20.0));
  h.run_steps(3);
  assert_eq!(cursor(&h), egui::CursorIcon::Default, "over the figure: the arrow");
  prepare(&mut h, &rs);
  let before = h.render().expect("a render");
  // over the scale at 2^12: a hand, the scale lit in the accent, a tip that names the speed
  let at = on_scale(rect, Some(12), R + 2.0);
  h.hover_at(at);
  for _ in 0..40 {
    h.step();
  }
  assert_eq!(cursor(&h), egui::CursorIcon::PointingHand, "over the scale: a hand");
  assert!(has(&h, "2^12 generations a second"), "the tip names the speed a press asks for");
  prepare(&mut h, &rs);
  let lit = h.render().expect("a render");
  // (the scale's fine arc between two marks, on its right, clear of the tip over its top)
  let mid = on_scale(rect, Some(35), R);
  let (b, l) = (px(&before, mid.x, mid.y), px(&lit, mid.x, mid.y));
  assert!(l[1] as i32 > b[1] as i32 + 25, "the scale in the accent: {b:?} then {l:?}");
  // held: a closed hand
  h.drag_at(at);
  h.run_steps(2);
  assert_eq!(cursor(&h), egui::CursorIcon::Grabbing, "the mark held: a closed hand");
  let_go(&mut h, at);
  // over an engine's pictogram, its breaker, its switch and the sources: a hand
  let unit = |x: f32, y: f32| c + egui::vec2(x - 160.0, y - 160.0);
  for (what, p) in [("the pictogram", unit(g::x(1), g::CY)), ("the breaker", unit(g::x(1), g::CY - g::FAR + 4.0)), ("the switch", unit(g::x(1), g::CY + g::FAR - 4.0)), ("the pin", unit(g::SX, g::YH))] {
    h.hover_at(p);
    h.run_steps(3);
    assert_eq!(cursor(&h), egui::CursorIcon::PointingHand, "over {what}: a hand");
  }
  // the accent's corners round the pictogram under the pointer
  h.hover_at(unit(g::x(1), g::CY));
  h.run_steps(3);
  prepare(&mut h, &rs);
  let over = h.render().expect("a render");
  let corner = unit(g::x(1) - 9.5, g::CY - 9.5);
  let (b, o) = (px(&before, corner.x, corner.y + 1.5), px(&over, corner.x, corner.y + 1.5));
  assert!(o[1] as i32 > b[1] as i32 + 40, "a corner in the accent: {b:?} then {o:?}");
  // the pictures, beside the drawing's states, for the eye
  let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
  for (img, name) in [(&lit, "dial_over_scale.png"), (&over, "dial_over_engine.png")] {
    let crop = image::imageops::crop_imm(img, rect.min.x as u32, rect.min.y as u32 - 40, 420, 420).to_image();
    crop.save(dir.join(name)).expect("the picture");
  }
}

/// spec: probe.race-among
#[test]
fn a_click_on_an_engines_pictogram_works_its_breaker() {
  use ghl_ui::compose::dial::circuit as g;
  let (mut h, _rs, rect) = dial_harness();
  let at = rect.center() + egui::vec2(g::x(1) - 160.0, g::CY - 160.0);
  press(&mut h, at);
  let_go(&mut h, at);
  assert_eq!(h.state().app.session.status().left_out, vec![EngineKind::HostCells], "plain cells left out of the race");
  press(&mut h, at);
  let_go(&mut h, at);
  assert!(h.state().app.session.status().left_out.is_empty(), "and taken back");
}
