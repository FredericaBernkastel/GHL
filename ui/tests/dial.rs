//! The dial as a person reads it (ui/spec.html, Probe and instruments: The dial; the main
//! window's drawing, its callout 5): the speed had as a band on one logarithmic scale of every
//! speed, in the colour of the engine that gives it, the needle across its end and the figure in
//! its middle; the speed asked marked on the scale and named under it; after a rewind, where the
//! first run stood; around the figure, who held the state in each of the last sixty seconds.

mod common;

use common::{e2e::*, *};
use ghl::EngineKind;
use ghl_ui::{
  app::{
    light::Display,
    pages::{Section, Value},
    scene::{dial_drawn, dial_figure, dial_share, engine_colour, DialDraw, Slot, HELD_KEPT},
    Command,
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
  assert_eq!(dial_share(2f64.powi(64)), 1.0);
  assert!((dial_share(2f64.powi(30)) - 0.5).abs() < 1e-6, "2^30 a second at the top");
  assert_eq!(dial_share(0.0), 0.0, "no rate: at the start");
  assert_eq!(dial_share(1e300), 1.0, "past the end: at the end");
  assert_eq!(dial_figure(44_491.0), ("4.45".to_string(), Some(4)));
  assert_eq!(dial_figure(9_996.0), ("1.00".to_string(), Some(4)), "rounded up to the next power");
  assert_eq!(dial_figure(5.0), ("5.00".to_string(), None));
  assert_eq!(dial_figure(0.0), ("0".to_string(), None));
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
  assert_eq!(d.get(Slot::DialRate), Some(digits.as_str()));
  assert_eq!(d.get(Slot::DialPower).map(str::to_string), Some(power.map_or("generations a second".to_string(), |e| format!("× 10^{e} generations a second"))));
  // the frames a second are those the display presented
  assert_eq!(d.get(Slot::DialFps).map(str::to_string), Some(format!("{:.0}", app.frame_stats().shown_rate)));
  // the engine named over the figure; the speed asked at its rung, at the end for as fast as the
  // frames allow, and none for a speed by frames
  let s = app.scene().dial.expect("the dial's words");
  assert_eq!(s.engine, app.session.status().engine.unwrap_or(app.session.status().holder).name());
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
  assert!(d.get(Slot::DialFirst).is_none());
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
  let (digits, power) = dial_figure(first);
  assert_eq!(d.get(Slot::DialFirst).map(str::to_string), Some(power.map_or(format!("first run {digits}"), |e| format!("first run {digits} × 10^{e}"))));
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
  h.state_mut().dial = Some(DialDraw { had, first: Some(first), engine: tiles, held, turn: 0.0, light: 1.0 });
  // and its figures, asked for as fast as the frames allow
  h.state_mut().app.apply(Command::act("run.max"));
  h.state_mut().pinned = vec![
    (Slot::DialRate, "4.45".into()),
    (Slot::DialPower, "× 10^4 generations a second".into()),
    (Slot::DialFirst, "first run 3.43 × 10^4".into()),
    (Slot::DialFps, "473".into()),
  ];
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
  // the scale: a long mark at 2^32, in the chrome's blue
  let at32 = angle(36.0 / 68.0);
  let m = on(R + 6.0, at32);
  assert!(m[2] > m[0] + 20, "the scale's mark at 2^32: {m:?}");
  // the figure's lines are the renderer's, centred under the engine
  let slots = &h.state().out_slots;
  let figure = slots.iter().find(|s| s.slot == Slot::DialRate).expect("the figure's slot");
  assert!((figure.rect.center().x - c.x).abs() < 0.5, "centred");
  for s in [Slot::DialPower, Slot::DialFirst, Slot::DialFps, Slot::Dial] {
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
    h.state_mut().dial = Some(DialDraw { had, first: None, engine: tiles, held: Vec::new(), turn: 0.0, light: 1.0 });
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
  assert!(d.get(Slot::DialPower).is_some_and(|t| t.ends_with("gen/s")), "{:?}", d.get(Slot::DialPower));
  assert!(!h.state().out_slots.iter().any(|s| s.slot == Slot::DialFirst), "no first run");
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
