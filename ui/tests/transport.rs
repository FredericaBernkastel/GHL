//! Transport (ui/spec.html, Transport): commands applied to an app with a session and no window,
//! the outcome read in the universe and in the frames.

use crate::common;

use std::time::{Duration, Instant};

use common::*;
use ghl_ui::{
  app::{App, Asked, Command, Message, Refusal},
  keys::Key,
};

/// spec: run.play
#[test]
fn space_plays_and_a_pause_stops_the_generation_within_a_frame() {
  let mut app = app();
  let g0 = generation(&mut app);
  assert_eq!(g0, 0, "guard: the start is paused at generation 0");
  press(&mut app, Key::Space);
  let f = wait(&mut app, Duration::from_secs(30), |_, f| f.generation > 0).expect("generations advance while playing");
  assert!(f.generation > 0);
  assert_eq!(app.asked, Asked::PerSecond(6), "a new run plays at 64 generations a second");
  press(&mut app, Key::Space);
  let t = Instant::now();
  let paused = settle(&mut app).generation;
  assert!(t.elapsed() < Duration::from_millis(50), "the pause is shown at once");
  std::thread::sleep(Duration::from_millis(100));
  assert_eq!(app.session.frame().generation, paused, "after a pause the generation on screen stops changing");
}

/// spec: run.step
#[test]
fn a_dot_steps_exactly_one_generation() {
  let mut app = app();
  let g0 = generation(&mut app);
  ch(&mut app, '.');
  assert_eq!(settle(&mut app).generation, g0 + 1);
  ch(&mut app, '.');
  ch(&mut app, '.');
  assert_eq!(settle(&mut app).generation, g0 + 3, "from whichever engine holds the state");
}

/// spec: run.tick
#[test]
fn t_steps_the_counters_tick_and_the_tick_is_shown() {
  let mut app = app();
  assert_eq!(app.doc.tick, Some(272), "the counter has its tick");
  for _ in 0..3 {
    ch(&mut app, 't');
  }
  let f = settle(&mut app);
  assert_eq!(f.generation, 3 * 272);
  let d = app.dynamic(&f, &app.session.status());
  assert_eq!(d.get(ghl_ui::app::scene::Slot::Ticks), Some("3 ticks + 0"), "the tick count beside the generation");

  // a pattern without one refuses T in a sentence that names the command
  let mut glider = app_with(scratch("glider.rle", GLIDER.as_bytes()));
  ch(&mut glider, 't');
  assert!(matches!(glider.message, Some(Message::Refusal(Refusal::NoTick))));
  assert_eq!(generation(&mut glider), 0, "nothing changed");
  glider.apply(Command::value("run.set-tick", "4"));
  ch(&mut glider, 't');
  assert_eq!(generation(&mut glider), 4, "a tick set by name");
}

/// spec: run.step-n
#[test]
fn a_number_of_generations_then_paused_again_and_a_pause_stops_a_long_step() {
  let mut app = app();
  app.apply(Command::value("run.step-n", "272*16"));
  let f = wait(&mut app, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 4352).expect("the step ends");
  assert_eq!(f.generation, 4352);
  assert!(!app.session.status().running, "paused again");
  // single steps asked after a long step, before its own frame was looked at: the step still
  // ends, and its note goes
  let mut sq = app_with(hutton32("misc/squares.rle"));
  sq.apply(Command::value("run.step-n", "64"));
  settle(&mut sq);
  for _ in 0..3 {
    ch(&mut sq, '.');
    settle(&mut sq);
  }
  let f = wait(&mut sq, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 67).expect("the step ends past its generation");
  assert_eq!(f.generation, 67);
  assert!(!matches!(sq.message, Some(Message::Work { .. })), "no note of a step in flight: {:?}", sq.message.as_ref().map(|m| m.text()));

  // a long step: how far it is in the message row, and the pause stops it where it is
  let mut soup = app_with(scratch("soup.rle", soup_rle(512).as_bytes()));
  soup.apply(Command::value("run.step-n", "2^40"));
  assert!(soup.long.is_some(), "a long step is in flight");
  assert!(matches!(soup.message, Some(Message::Work { .. })), "the message row says what is in flight");
  let shown =
    wait(&mut soup, Duration::from_secs(10), |a, f| f.generation > 0 && matches!(a.message, Some(Message::Work { done, .. }) if done > 0)).expect("how far it is, while it runs");
  assert!(shown.generation > 0, "frames come during the step");
  let text = soup.message.as_ref().unwrap().text();
  assert!(text.contains(" of 1,099,511,627,776") && text.contains("Esc stops it"), "{text}");
  press(&mut soup, Key::Space);
  let g = generation(&mut soup);
  assert!(g < 1 << 40, "stopped where it was: {g}");
  std::thread::sleep(Duration::from_millis(100));
  assert_eq!(generation(&mut soup), g, "and it stays stopped");
}

/// spec: run.speed
#[test]
fn the_brackets_change_the_speed_along_powers_of_two() {
  let mut app = app();
  ch(&mut app, ']');
  ch(&mut app, ']');
  assert_eq!(app.asked, Asked::PerSecond(8), "two rungs up from 64: 256 a second");
  press(&mut app, Key::Space);
  std::thread::sleep(Duration::from_millis(300));
  let (g0, t0) = (app.session.frame().generation, Instant::now());
  std::thread::sleep(Duration::from_millis(1000));
  let (g1, t1) = (app.session.frame().generation, Instant::now());
  let rate = (g1 - g0) as f64 / (t1 - t0).as_secs_f64();
  assert!((rate - 256.0).abs() / 256.0 < 0.05, "kept to the pace asked: {rate:.1} generations a second");
  ch(&mut app, '[');
  assert_eq!(app.asked, Asked::PerSecond(7));
  let words = app.readout_words();
  assert!(words.state.contains("128 gen/s asked"), "the state line shows the speed asked: {}", words.state);
}

/// spec: run.speed
#[test]
fn at_two_generations_a_second_the_universe_plays_on_while_the_window_reads_it() {
  let mut app = app();
  for _ in 0..5 {
    ch(&mut app, '[');
  }
  assert_eq!(app.asked, Asked::PerSecond(1), "five rungs down from 64: 2 a second");
  press(&mut app, Key::Space);
  // the app's clock driven as the window drives it: its own reads of the universe (the box of the
  // live cells, four times a second) go on as they do on screen
  let (g0, t0, base) = (app.session.frame().generation, Instant::now(), app.now);
  while t0.elapsed() < Duration::from_secs(3) {
    app.tick(base + t0.elapsed().as_secs_f64());
    std::thread::sleep(Duration::from_millis(2));
  }
  assert!(app.bbox.is_some_and(|(_, at)| at > base + 2.0), "the window read the box of the live cells in the last second");
  let g = app.session.frame().generation - g0;
  assert!((4..=8).contains(&g), "some 6 generations in 3 s at 2 a second, the window reading all the while: {g}");
  // and below one a second: half a generation a second, one every 2 s
  ch(&mut app, '[');
  ch(&mut app, '[');
  assert_eq!(app.asked, Asked::PerSecond(-1));
  let (g0, t0, base) = (app.session.frame().generation, Instant::now(), app.now);
  while t0.elapsed() < Duration::from_secs(3) {
    app.tick(base + t0.elapsed().as_secs_f64());
    std::thread::sleep(Duration::from_millis(2));
  }
  let g = app.session.frame().generation - g0;
  assert!((1..=2).contains(&g), "one or two generations in 3 s at half a generation a second: {g}");
}

/// spec: run.slow
#[test]
fn the_brackets_go_on_below_one_a_second_to_a_generation_every_sixteen_seconds_and_back() {
  let mut app = app();
  // from 64 a second, six rungs down to 1, then four more: 1/2, 1/4, 1/8, 1/16
  for _ in 0..10 {
    ch(&mut app, '[');
  }
  assert_eq!(app.asked, Asked::PerSecond(-4), "a generation every 16 s");
  ch(&mut app, '[');
  assert_eq!(app.asked, Asked::PerSecond(-4), "the slowest rung: [ goes no further");
  let words = app.readout_words();
  assert!(words.state.contains("1/16 gen/s asked"), "the state line says the fraction, not 0: {}", words.state);
  assert!(words.run.iter().any(|l| l == "asked: 1/16 gen/s asked, a generation every 16 s"), "and the run's step the wait between two: {:?}", words.run);
  ch(&mut app, ']');
  assert_eq!(app.asked, Asked::PerSecond(-3));
  assert!(app.readout_words().state.contains("1/8 gen/s asked"));
  for _ in 0..9 {
    ch(&mut app, ']');
  }
  assert_eq!(app.asked, Asked::PerSecond(6), "back up the same rungs to 64 a second");
  assert!(app.readout_words().run.iter().any(|l| l == "asked: 64 gen/s asked"), "no wait said at a whole number a second");
  // a session asked for a quarter a second is told so, not a rate rounded to a whole one
  for _ in 0..8 {
    ch(&mut app, '[');
  }
  assert_eq!(app.asked.speed(), ghl::live::Speed::PerSecond(0.25));
  settle(&mut app);
  assert_eq!(app.session.status().speed, ghl::live::Speed::PerSecond(0.25));
}

/// spec: run.max
#[test]
fn backslash_lets_go_of_the_ladder() {
  let mut app = app();
  ch(&mut app, '\\');
  assert_eq!(app.asked, Asked::Max);
  press(&mut app, Key::Space);
  // (the counter at full speed comes to the end of the count, 2^62, in about two seconds, and
  // pauses there: under load the rate may be read only then)
  let f = wait(&mut app, Duration::from_secs(30), |a, _| a.session.status().rate > 1e4 || a.session.status().end).expect("every frame's time filled with generations");
  let d = app.dynamic(&f, &app.session.status());
  assert!(d.get(ghl_ui::app::scene::Slot::Had).is_some_and(|s| s.ends_with("had")), "the dial shows the generations a second");
  assert!(app.session.status().engine.is_some(), "and the engine");
}

/// spec: run.stride
#[test]
fn every_frame_is_exactly_two_to_the_k_after_the_one_before() {
  let mut app = app();
  app.apply(Command::value("run.stride", "4096"));
  assert_eq!(app.asked, Asked::Stride(12));
  press(&mut app, Key::Space);
  let mut last = None;
  let mut seen = 0;
  let t0 = Instant::now();
  while seen < 20 && t0.elapsed() < Duration::from_secs(10) {
    if let Some(f) = app.session.frame_after(last.map_or(0, |(s, _)| s), Duration::from_millis(200)) {
      if let Some((_, g)) = last {
        assert_eq!((f.generation - g) % 4096, 0, "a frame a whole number of strides on");
        if f.generation > g {
          seen += 1;
        }
      }
      last = Some((f.seq, f.generation));
    }
  }
  assert!(seen >= 20);
  app.apply(Command::value("run.stride", "1000"));
  assert!(matches!(app.message, Some(Message::Refusal(Refusal::Value { .. }))), "not a power of two: refused before it runs");
}

/// spec: run.rewind
#[test]
fn home_goes_back_to_the_start_with_what_was_learned() {
  let mut app = app();
  app.apply(Command::value("run.step-n", "2^14"));
  wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 1 << 14).expect("the step ends");
  let t_first = Instant::now();
  press(&mut app, Key::Home);
  let f = settle(&mut app);
  assert_eq!(f.generation, 0, "the start's generation");
  assert!(t_first.elapsed() < Duration::from_millis(50), "within a frame or two");
  let (cells, want) = frame_and_universe(&app, &f);
  assert_eq!(cells, want, "the start's cells");
}

/// spec: run.origin
#[test]
fn a_generation_made_the_start_is_where_rewind_goes() {
  let mut app = app();
  ch(&mut app, 't');
  settle(&mut app);
  press_mods(&mut app, Key::Home, ghl_ui::keys::Mods::SHIFT);
  ch(&mut app, 't');
  assert_eq!(generation(&mut app), 544);
  press(&mut app, Key::Home);
  assert_eq!(generation(&mut app), 272, "back to the generation made the start");
}

/// spec: run.goto
#[test]
fn a_run_to_a_generation_stops_there_exactly() {
  let mut app = app();
  app.apply(Command::value("run.goto", "2^12"));
  let f = wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 4096).expect("the run reaches it");
  assert_eq!(f.generation, 4096);
  // and back below it, from the start
  app.apply(Command::value("run.goto", "1000"));
  let f = wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 1000).expect("from the start again");
  assert_eq!(f.generation, 1000);
  press_mods(&mut app, Key::Home, ghl_ui::keys::Mods::SHIFT);
  app.apply(Command::value("run.goto", "10"));
  assert!(matches!(app.message, Some(Message::Refusal(Refusal::BeforeOrigin { .. }))));
}

/// spec: run.leave-one
#[test]
fn one_processor_is_left_for_drawing_from_the_next_pattern_once_the_setting_is_on() {
  use egui_kittest::kittest::Queryable;
  use ghl::live::RaisedCap;
  use ghl_ui::{
    app::{
      pages::{Field, Section, Value, LEAVE_ONE},
      App, AppConfig, SettingCmd,
    },
    settings::Settings,
  };
  // as shipped it is off, and the session's engines have every processor
  let (mut h, rs) = common::e2e::harness(app());
  assert!(!h.state().app.settings.engines.leave_one, "off as shipped");
  assert_eq!(h.state().app.raised_cap, RaisedCap::Off, "no cap on the session as shipped");
  // the settings window has it under Engines, with what it costs said in place
  h.state_mut().app.settings_at(Section::Light);
  h.run_steps(3);
  common::e2e::click_button(&mut h, "Settings: engines");
  common::e2e::snapshot(&mut h, &rs, "settings_engines");
  let page = h.state().app.page(Section::Engines);
  assert_eq!((page.len(), page[0].name.as_str(), &page[0].field), (2, LEAVE_ONE, &Field::Switch(false)));
  for said in ["up to a quarter slower on 4 processors", "a sixteenth on 16", "the recursion alone loses nothing", "when a pattern is opened or read again"] {
    assert!(page[0].about.contains(said), "said in place: {said}: {}", page[0].about);
  }
  assert!(!page[0].about.contains("The one open now"), "nothing waits while the setting is what the session has");
  // a click turns it on: kept, and the pattern open goes on as it was made
  h.get_by_role_and_label(egui::Role::CheckBox, LEAVE_ONE).click();
  h.run_steps(3);
  let app = &mut h.state_mut().app;
  assert!(app.settings.engines.leave_one, "the click turned it on");
  assert_eq!(app.raised_cap, RaisedCap::Off, "the session open now was made without it");
  assert!(app.page(Section::Engines)[0].about.ends_with("The one open now plays without it."), "and the setting says so");
  // the next pattern opened plays with one processor left, and plays
  app.apply(Command::value("file.soup", "64 B3/S23 7"));
  assert_eq!(app.raised_cap, RaisedCap::LeaveOne, "a session made with the setting on leaves one");
  assert!(!app.page(Section::Engines)[0].about.contains("The one open now"));
  ch(app, '.');
  assert_eq!(settle(app).generation, 1, "the session with the cap steps");
  // it is kept with the other settings, and a file from before it has it off
  let kept = Settings::from_json(&app.settings.to_json());
  assert!(kept.engines.leave_one, "kept in the settings' file");
  let mut old: serde_json::Value = serde_json::from_str(&Settings::default().to_json()).expect("the settings as JSON");
  assert!(old.as_object_mut().expect("an object").remove("engines").is_some());
  assert_eq!(Settings::from_json(&old.to_string()).engines, Default::default(), "a file without it: off");
  // turned off again: the pattern open keeps its cap until one is opened
  app.apply(Command::Setting(SettingCmd::Set(Section::Engines, 0, Value::Bool(false))));
  assert_eq!(app.raised_cap, RaisedCap::LeaveOne);
  assert!(app.page(Section::Engines)[0].about.ends_with("The one open now still plays with it."));
  app.apply(Command::value("file.soup", "64 B3/S23 8"));
  assert_eq!(app.raised_cap, RaisedCap::Off, "and the next has every processor again");
  // a program started with it on has it from its first session
  let started = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: egui::vec2(640.0, 360.0), engines: ghl::Config::cpu(), settings: kept, ..Default::default() });
  assert_eq!(started.raised_cap, RaisedCap::LeaveOne, "from the first session of a program started with it on");
}

/// spec: run.memory
#[test]
fn the_memory_for_the_engines_results_is_chosen_in_the_settings_and_holds_at_once() {
  use ghl_ui::{
    app::{
      pages::{Field, Section, Value, HOST_MEMORY},
      App, AppConfig, SettingCmd,
    },
    settings::Settings,
  };
  let limit = |app: &App| app.session.with(|u| u.config().host_memory_limit);
  // under Engines, the library's own as shipped, Golly's among the choices, what it costs said in place
  let mut app = app();
  let page = app.page(Section::Engines);
  assert_eq!(page[1].name, HOST_MEMORY);
  let Field::Choice { index, options } = &page[1].field else { panic!("a choice: {:?}", page[1].field) };
  assert_eq!(options[*index], "8 GB, as shipped");
  assert_eq!(options[0], "512 MB, as Golly has it");
  for said in ["dropped", "made again", "more slowly", "less for other programs", "graphics card's memory has no setting", "from the next step"] {
    assert!(page[1].about.contains(said), "said in place: {said}: {}", page[1].about);
  }
  assert_eq!(limit(&app), 8 << 30, "as shipped");
  // chosen: in force in the universe open now, and in every one made after
  app.apply(Command::Setting(SettingCmd::Set(Section::Engines, 1, Value::Index(1))));
  assert_eq!(app.settings.engines.host_memory_mb, Some(1024));
  assert_eq!(limit(&app), 1 << 30, "the universe open now has it from its next step");
  app.apply(Command::value("file.soup", "64 B3/S23 7"));
  assert_eq!(limit(&app), 1 << 30, "a universe opened after has it");
  ch(&mut app, '.');
  assert_eq!(settle(&mut app).generation, 1, "and steps");
  // kept with the other settings: a program started with it has it from its first universe, and a
  // file from before it has the library's own
  let kept = Settings::from_json(&app.settings.to_json());
  assert_eq!(kept.engines.host_memory_mb, Some(1024), "kept in the settings' file");
  let started = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: egui::vec2(640.0, 360.0), engines: ghl::Config::cpu(), settings: kept, ..Default::default() });
  assert_eq!(limit(&started), 1 << 30, "from the first universe of a program started with it");
  let mut old: serde_json::Value = serde_json::from_str(&Settings::default().to_json()).expect("the settings as JSON");
  assert!(old["engines"].as_object_mut().expect("the engines' settings").remove("host_memory_mb").is_some());
  assert_eq!(Settings::from_json(&old.to_string()).engines.host_memory_mb, None, "a file without it: as shipped");
}

/// A soup of Life as RLE, `side` cells a side.
pub fn soup_rle(side: usize) -> String {
  let g = ghl_ui::patterns::soup((side as u32, side as u32), 2, 0x5EED);
  ghl::io::write_rle(&g, "B3/S23", true)
}

/// The readout's generation as the renderer writes it at this frame.
fn readout_generation(app: &App) -> String {
  let f = app.session.frame();
  let d = app.dynamic(&f, &app.session.status());
  d.slots.iter().find(|(s, _)| *s == ghl_ui::app::scene::Slot::Generation).map(|(_, t)| t.clone()).expect("a generation slot")
}

/// spec: run.end
#[test]
fn the_count_ends_at_2_62_where_the_readout_says_infinity_and_nothing_runs_past_it() {
  const END: u64 = 1 << 62;
  let mut app = app_with(scratch("end-glider.rle", GLIDER.as_bytes()));
  // played toward it at full speed, and at 2^16 generations a frame, the universe stops at the
  // end exactly, paused, and the readout says ∞ (each run from the start: a rewind between)
  for (from, stride) in [(END - (1 << 40), None), (END - (1 << 20), Some("2^16"))] {
    app.apply(Command::value("run.goto", &from.to_string()));
    wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == from).expect("short of the end");
    assert_ne!(readout_generation(&app), "∞");
    match stride {
      None => app.apply(Command::act("run.max")),
      Some(k) => app.apply(Command::value("run.stride", k)),
    }
    press(&mut app, Key::Space);
    let f = wait(&mut app, Duration::from_secs(30), |a, f| a.long.is_none() && !a.playing && f.generation == END && !a.session.status().running).expect("it stops at the end");
    assert_eq!(f.generation, END, "from {from} at {stride:?}: no generation past the end");
    assert_eq!(readout_generation(&app), "∞");
  }
  // at the end, play, a step and a step of a number are refused, with why and what to do
  for (what, asked) in [("play", "Not played"), ("step", "Not stepped")] {
    if what == "play" {
      press(&mut app, Key::Space);
    } else {
      ch(&mut app, '.');
    }
    match &app.message {
      Some(Message::Refusal(r @ Refusal::End { left: 0, .. })) => {
        let s = r.sentence();
        assert!(s.starts_with(&format!("{asked}: the count of generations ends at 2^62 (∞ in the readout)")), "{s}");
        assert!(s.contains("Rewind (Home)"), "what can be done next: {s}");
      }
      m => panic!("{what}: {:?}", m.as_ref().map(|m| m.text())),
    }
  }
  app.apply(Command::value("run.step-n", "1"));
  assert!(matches!(&app.message, Some(Message::Refusal(Refusal::End { left: 0, .. }))));
  std::thread::sleep(Duration::from_millis(100));
  let st = app.session.status();
  assert!(!st.running && st.generation == END, "nothing ran: {}", st.generation);
  assert!(!app.playing);
  // short of it, a step of more than is left is refused and says how many are left; a step of as
  // many as are left ends there
  app.apply(Command::value("run.goto", &(END - 12).to_string()));
  wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == END - 12).expect("back short of the end");
  assert_eq!(readout_generation(&app), "4,611,686,018,427,387,892");
  app.apply(Command::value("run.step-n", "1000"));
  match &app.message {
    Some(Message::Refusal(r @ Refusal::End { left: 12, .. })) => assert_eq!(r.stopped(), "the count of generations ends at 2^62, and 12 generations are left to it"),
    m => panic!("{:?}", m.as_ref().map(|m| m.text())),
  }
  assert_eq!(settle(&mut app).generation, END - 12, "nothing ran");
  app.apply(Command::value("run.step-n", "12"));
  wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == END).expect("a step to the end");
  assert_eq!(readout_generation(&app), "∞");
  // and back: rewound, it plays again
  press(&mut app, Key::Home);
  wait(&mut app, Duration::from_secs(20), |_, f| f.generation == 0).expect("rewound");
  press(&mut app, Key::Space);
  wait(&mut app, Duration::from_secs(30), |_, f| f.generation > 0).expect("it plays again");
}
