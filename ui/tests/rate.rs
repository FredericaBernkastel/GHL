//! How many frames a second a run is drawn with, and what they cost it (ui/spec.html, Viewport: `view.cap`, `view.cap-cost`):
//! the settings' page applied to an app with a session and no window, the outcome read in the session's frames.

use crate::common;

use std::time::{Duration, Instant};

use common::{
  e2e::{harness, snapshot},
  *,
};
use egui::vec2;
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    pages::{Field, Section, Value},
    rate::{Cost, Costs, On, Paced, RateScale, FRAMES, MEASURE, MEASURE_PLAYING, STOP},
    App, Asked, Command, PointerCmd, SettingCmd,
  },
  keys::Key,
  settings::{Fps, FrameCap, Settings},
};

/// The page's settings: the rates on their scale, what the one in force costs, and the button that measures them.
const RATES: usize = 0;
const WORDS: usize = 1;
const MEASURES: usize = 2;

fn at(n: u32) -> FrameCap {
  FrameCap::At(Fps::new(n))
}

/// The scale as the page has it.
fn scale(a: &App) -> RateScale {
  let page = a.page(Section::Frames);
  assert_eq!(page[RATES].name, FRAMES);
  let Field::Rate(s) = &page[RATES].field else { panic!("the rates: {:?}", page[RATES].field) };
  s.clone()
}

/// The names under it that can be chosen.
fn names(a: &App) -> Vec<String> {
  scale(a).stops.into_iter().filter(|t| !t.off).filter_map(|t| t.name).collect()
}

/// The post taken to `fps` on it.
fn drag_to(a: &mut App, fps: u32) {
  let to = scale(a).scale.at(fps);
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, RATES, Value::Num(to))));
}

fn choose(a: &mut App, name: &str) {
  let t = scale(a).stops.into_iter().find(|t| t.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("no rate {name}: {:?}", names(a)));
  drag_to(a, t.fps);
}

/// The app looked at as the window looks at it, until `ready`; `false` where it is not within `most` seconds.
fn until(a: &mut App, most: f64, mut ready: impl FnMut(&App) -> bool) -> bool {
  wait(a, Duration::from_secs_f64(most), |a, _| ready(a)).is_some()
}

/// How many frames a second the session cuts in the next second.
fn cut_a_second(a: &mut App) -> f64 {
  // (what was under way when the pace changed)
  run_for(a, 0.1);
  let (f0, t0) = (a.session.frame(), Instant::now());
  run_for(a, 1.0);
  let (f1, t1) = (a.session.frame(), Instant::now());
  let secs = f1.at.saturating_duration_since(f0.at).as_secs_f64().max((t1 - t0).as_secs_f64() * 0.5);
  (f1.seq - f0.seq) as f64 / secs
}

/// The counter on plain cells, which it is on to no end (the recursion has it at the end of the count in a second), on a display
/// whose driver shows the newest of more frames than it has refreshes.
fn on_cells() -> App {
  let mut a = app();
  a.display.past = true;
  hold(&mut a, ghl::EngineKind::HostCells);
  a
}

/// The same, playing as fast as it can.
fn at_full_speed() -> App {
  let mut a = on_cells();
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  assert!(until(&mut a, 20.0, |a| a.session.frame().generation > 1000), "it plays");
  a
}

/// (The frames the session cuts; those the window draws are `window.rs`'s to count.)
///
/// spec: view.cap
#[test]
fn a_run_has_as_many_frames_a_second_as_is_chosen_and_the_displays_own_as_shipped() {
  let mut a = at_full_speed();
  assert_eq!((a.settings.frames, a.paced()), (FrameCap::Display, Paced::Display), "as shipped");
  let shipped = cut_a_second(&mut a);
  assert!(shipped > 150.0, "{shipped:.0} frames a second for a display of 500 Hz");
  assert_eq!(names(&a), ["30", "60", "120", "240", "500", "750", "1,000", "no cap"]);
  let s = scale(&a);
  assert_eq!((s.fps, s.own, s.beside.as_str()), (500, 500, "the display's"));
  for (name, n) in [("60", 60.0), ("240", 240.0), ("30", 30.0)] {
    choose(&mut a, name);
    let had = cut_a_second(&mut a);
    // (a frame an eighth of its time early is on time, for the session)
    assert!(had <= n * 8.0 / 7.0 + 2.0 && had > n * 0.7, "{name} frames a second chosen, {had:.1} had");
  }
  // more than the display shows: found from the display's own rate on, as many as there can be (how many is the machine's, which has
  // other tests to run beside this one)
  choose(&mut a, "1,000");
  assert!(until(&mut a, 30.0, |a| matches!(a.paced(), Paced::Past(d) if d < Duration::from_millis(2))), "it goes past the display's rate");
  // a cap is on a run: what moves over a universe that stands has every refresh
  choose(&mut a, "60");
  assert_eq!(a.paced(), Paced::Clock(Fps::new(60).every()));
  a.apply(Command::act("run.play"));
  assert_eq!(a.paced(), Paced::Display, "paused");
  a.apply(Command::value("run.step-n", "2^30"));
  run_for(&mut a, 0.1);
  assert_eq!(a.paced(), Paced::Clock(Fps::new(60).every()), "a long step is a run");
  a.apply(Command::act("run.play"));
  a.apply(Command::act("run.play"));
  // and put back as shipped
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, RATES, Value::Shipped)));
  assert_eq!((a.settings.frames, a.paced()), (FrameCap::Display, Paced::Display));
}

/// spec: view.cap
#[test]
fn while_the_view_is_moved_by_hand_every_refresh_has_its_frame() {
  let mut a = at_full_speed();
  choose(&mut a, "30");
  assert_eq!(a.paced(), Paced::Clock(Fps::new(30).every()));
  type Move = fn(&mut App);
  let hands: [(&str, Move); 6] = [
    ("a drag", |a| a.apply(Command::Pointer(PointerCmd::Drag(vec2(5.0, 0.0))))),
    ("the wheel", |a| a.apply(Command::Pointer(PointerCmd::Wheel(1.0, egui::pos2(400.0, 400.0))))),
    ("a key of the zoom", |a| ch(a, '-')),
    ("a fit", |a| ch(a, '0')),
    ("a cell gone to", |a| a.apply(Command::value("view.goto", "3,4"))),
    ("the window's border", |a| a.apply(Command::Resize(a.size - vec2(8.0, 8.0), 1.0))),
  ];
  for (what, moves) in hands {
    moves(&mut a);
    assert_eq!(a.paced(), Paced::Display, "{what}");
    run_for(&mut a, 0.15);
    assert_eq!(a.paced(), Paced::Display, "{what}, a moment later");
    run_for(&mut a, 0.35);
    assert_eq!(a.paced(), Paced::Clock(Fps::new(30).every()), "{what}, when the hand is off it");
  }
  // an arrow held, for as long as it is
  press(&mut a, Key::Left);
  run_for(&mut a, 0.6);
  assert_eq!(a.paced(), Paced::Display, "an arrow held");
  a.apply(Command::KeyUp(Key::Left));
  run_for(&mut a, 0.4);
  assert_eq!(a.paced(), Paced::Clock(Fps::new(30).every()));
  // the pointer over the window moves nothing
  a.apply(Command::Pointer(PointerCmd::Move(Some(egui::pos2(500.0, 500.0)), true)));
  assert_eq!(a.paced(), Paced::Clock(Fps::new(30).every()), "the pointer");
  // more frames than the display shows are no fewer for a hand
  choose(&mut a, "1,000");
  assert!(until(&mut a, 30.0, |a| a.paced().past()));
  let past = a.paced();
  ch(&mut a, '-');
  assert_eq!(a.paced(), past);
}

/// spec: view.cap
#[test]
fn a_view_that_follows_what_moves_is_moved_by_no_hand() {
  let mut a = app_with(scratch("follows.rle", GLIDER.as_bytes()));
  a.settings.frames = at(30);
  a.apply(Command::act("run.play"));
  run_for(&mut a, 0.6);
  let x0 = a.view.x;
  ch(&mut a, 'w');
  assert!(until(&mut a, 20.0, |a| a.follow.is_some() && a.view.x != x0), "the view goes with the glider");
  for _ in 0..40 {
    run_for(&mut a, 0.02);
    assert_eq!(a.paced(), Paced::Clock(Fps::new(30).every()), "following");
  }
}

/// spec: view.cap
#[test]
fn a_large_frame_sent_in_parts_is_one_frame_to_a_cap() {
  let mut a = at_full_speed();
  choose(&mut a, "30");
  // (the renderer says so: a zoomed-out frame of the host's, a draw a part, takes sixteen refreshes of two milliseconds)
  for (parts, want) in [(8, 30.0), (15, 30.0), (40, 12.5)] {
    a.set_frame_parts(parts);
    let had = cut_a_second(&mut a);
    assert!(had <= want * 8.0 / 7.0 + 2.0 && had > want * 0.6, "in {parts} parts: {had:.1} a second, of {want}");
  }
}

/// spec: view.cap, run.stride
#[test]
fn a_hand_on_the_view_makes_a_run_of_so_many_generations_a_frame_no_faster() {
  let mut a = on_cells();
  a.apply(Command::value("run.stride", "2^3"));
  a.apply(Command::act("run.play"));
  choose(&mut a, "30");
  assert!(until(&mut a, 20.0, |a| a.session.frame().generation > 40));
  let ran = |a: &mut App, moves: bool| {
    let (g0, t0) = (a.session.frame().generation, Instant::now());
    while t0.elapsed() < Duration::from_millis(1200) {
      if moves {
        a.apply(Command::Pointer(PointerCmd::Drag(vec2(1.0, 0.0))));
      }
      run_for(a, 0.05);
    }
    (a.session.frame().generation - g0) as f64 / t0.elapsed().as_secs_f64()
  };
  let (alone, held) = (ran(&mut a, false), ran(&mut a, true));
  // (a machine that is busy may give fewer)
  assert!(alone > 60.0 && alone < 300.0 && held < 300.0, "8 generations a frame, 30 frames a second: {alone:.0} a second alone, {held:.0} while it is dragged");
}

/// spec: view.cap
#[test]
fn a_rate_past_the_displays_is_offered_only_where_its_driver_can_show_the_newest_of_them() {
  let mut a = app();
  assert!(!a.display.past, "guard: not known to");
  let says = |a: &App| a.page(Section::Frames).iter().any(|s| s.name.contains("shows no more frames than there are refreshes: 500 a second"));
  assert_eq!((names(&a), scale(&a).most, says(&a)), (["30", "60", "120", "240", "500"].map(String::from).to_vec(), 500, true));
  // one kept from another machine: the display's own is in force
  a.settings.frames = at(1000);
  assert_eq!((a.paced(), scale(&a).fps), (Paced::Display, 500));
  drag_to(&mut a, 2000);
  assert_eq!(a.settings.frames, FrameCap::Display, "and none out of reach is taken");
  a.settings.frames = at(1000);
  a.apply(Command::Display(ghl_ui::app::light::Display { past: true, ..Default::default() }));
  assert_eq!((a.rate_in_force().fps, scale(&a).fps, scale(&a).most, says(&a)), (1000, 1000, 2000, false));
}

/// spec: view.cap
#[test]
fn along_the_scale_any_number_of_frames_is_chosen_and_the_displays_own_is_as_shipped() {
  let mut a = app();
  a.display.past = true;
  a.settings_at(Section::Frames);
  for n in [30, 47, 120, 137, 240, 700, 2000] {
    drag_to(&mut a, n);
    assert_eq!((a.settings.frames, scale(&a).fps), (at(n), n));
  }
  let row = |a: &App| a.page(Section::Frames)[RATES].clone();
  assert_eq!((scale(&a).name.as_str(), row(&a).shipped.as_deref()), ("no cap", Some("the display's own, 500")));
  drag_to(&mut a, 500);
  assert_eq!((a.settings.frames, row(&a).shipped), (FrameCap::Display, None));
  // (two clocks almost alike would miss a refresh now and then)
  drag_to(&mut a, 503);
  assert_eq!(a.settings.frames, FrameCap::Display);
}

/// spec: view.cap
#[test]
fn the_pointer_takes_the_post_along_the_scale_and_a_name_under_it_is_chosen_by_a_click() {
  let mut a = app();
  a.display.past = true;
  a.settings_at(Section::Frames);
  let (mut h, _) = harness(a);
  h.run_steps(3);
  let name = |h: &egui_kittest::Harness<'static, common::e2e::World>, n: &str| h.get_by_label(&format!("{n} frames a second")).rect().center();
  let (p30, p60, p120) = (name(&h, "30"), name(&h, "60"), name(&h, "120"));
  assert!(((p60.x - p30.x) - (p120.x - p60.x)).abs() < 1.0, "twice as many is as far: {p30:?} {p60:?} {p120:?}");
  // pressed on the track over them, dragged to two pixels from 60, on to between two of them, and past its end
  let over = |x: f32| egui::pos2(x, p30.y - 40.0);
  let press = |h: &mut egui_kittest::Harness<'static, common::e2e::World>, x: f32, pressed: bool| {
    h.event(egui::Event::PointerMoved(over(x)));
    h.event(egui::Event::PointerButton { pos: over(x), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
    h.run_steps(3);
  };
  let to = |h: &mut egui_kittest::Harness<'static, common::e2e::World>, x: f32| {
    h.event(egui::Event::PointerMoved(over(x)));
    h.run_steps(3);
    h.state().app.settings.frames
  };
  press(&mut h, p120.x + 1.0, true);
  assert_eq!(h.state().app.settings.frames, at(120), "there at once");
  assert_eq!(to(&mut h, p60.x + 2.0), at(60), "held by the rate it comes by");
  let FrameCap::At(n) = to(&mut h, (p60.x + p30.x) / 2.0) else { panic!() };
  assert!((41..=44).contains(&n.get()), "half way from 30 to 60: {}", n.get());
  assert_eq!(to(&mut h, p30.x - 300.0), at(30), "no further than its end");
  press(&mut h, p30.x - 300.0, false);
  assert_eq!(to(&mut h, p120.x), at(30), "let go of");
  common::e2e::click(&mut h, "240 frames a second");
  assert_eq!(h.state().app.settings.frames, at(240));
}

/// spec: view.cap
#[test]
fn the_rate_is_chosen_by_the_keys_put_back_by_delete_and_kept() {
  let mut a = app();
  a.display.past = true;
  // (from the strip of the frames as well, by its gear)
  let strip = Section::Panel(ghl_ui::board::PanelId::Frames);
  a.settings_at(strip);
  let to = a.page(strip).iter().position(|s| s.name.starts_with("Frame rate")).expect("the way there");
  a.apply(Command::Setting(SettingCmd::Set(strip, to, Value::Press)));
  assert_eq!(a.settings_window.as_ref().map(|w| (w.section, w.focused)), Some((Section::Frames, RATES)), "opened at its section, the rates have the keys");
  // (from one that holds the post to the next)
  for n in [360, 240, 165] {
    press(&mut a, Key::Left);
    assert_eq!(a.settings.frames, at(n));
  }
  for _ in 0..12 {
    press(&mut a, Key::Left);
  }
  assert_eq!(a.settings.frames, at(30), "the scale has an end");
  for _ in 0..14 {
    press(&mut a, Key::Right);
  }
  assert_eq!(a.settings.frames, at(2000), "and another");
  press(&mut a, Key::Delete);
  assert_eq!((a.settings.frames, a.page(Section::Frames)[RATES].shipped.as_ref()), (FrameCap::Display, None));
  // down from it is the button, past the line of text between them, and below that nothing takes the keys
  let focused = |a: &App| a.settings_window.as_ref().map(|w| w.focused);
  press(&mut a, Key::Down);
  assert_eq!(focused(&a), Some(MEASURES));
  press(&mut a, Key::Down);
  assert_eq!(focused(&a), Some(MEASURES));
  press(&mut a, Key::Up);
  assert_eq!(focused(&a), Some(RATES));
  // kept with the other settings, one outside of what may be asked brought in, and a file from before it as shipped
  a.settings.frames = at(144);
  let kept = Settings::from_json(&a.settings.to_json());
  assert_eq!(kept.frames, at(144));
  let mut file: serde_json::Value = serde_json::from_str(&a.settings.to_json()).expect("the settings as JSON");
  for (n, want) in [(serde_json::json!(7), 30), (serde_json::json!(59.94), 60), (serde_json::json!(-1), 30), (serde_json::json!(5e9), 2000)] {
    file["frames"] = serde_json::json!({ "At": n });
    let read = Settings::from_json(&file.to_string());
    assert_eq!((read.frames, &read.recent), (at(want), &a.settings.recent), "{n}");
  }
  let o = file.as_object_mut().expect("an object");
  assert!(o.remove("frames").is_some() && o.remove("frame_costs").is_some());
  let old = Settings::from_json(&file.to_string());
  assert_eq!((old.frames, old.frame_costs.costs.len()), (FrameCap::Display, 0));
  // Cancel: as it was when the settings opened
  a.apply(Command::Setting(SettingCmd::Close(true)));
  a.settings_at(Section::Frames);
  press(&mut a, Key::Left);
  assert_eq!(a.settings.frames, at(120));
  press(&mut a, Key::Escape);
  assert_eq!((a.settings.frames, a.settings_window.is_none()), (at(144), true));
}

/// spec: view.cap-cost
#[test]
fn what_the_rate_in_force_costs_a_run_at_full_speed_is_measured_while_the_settings_show_it() {
  let mut a = at_full_speed();
  a.settings_at(Section::Frames);
  assert!(a.page(Section::Frames)[WORDS].name.contains("differs from universe to universe"), "{}", a.page(Section::Frames)[WORDS].name);
  // it begins by itself, paces the run by the two rates in turn, says how far it is, and ends
  assert!(until(&mut a, 5.0, |a| a.turns.is_some()), "it begins");
  let g0 = a.session.frame().generation;
  let mut paces = Vec::new();
  let mut said = Vec::new();
  assert!(
    until(&mut a, 20.0, |a| {
      if a.turns.is_some() {
        if paces.last() != Some(&a.paced()) {
          paces.push(a.paced());
        }
        said.push(a.page(Section::Frames)[WORDS].name.clone());
      }
      a.turns.is_none()
    }),
    "and is over"
  );
  let (slow, own) = (Paced::Clock(Fps::new(30).every()), Paced::Display);
  assert_eq!(paces, [slow, own, slow, own, slow], "each in its turn, every second round the other way");
  let turns = said.iter().find(|s| !s.starts_with("The run warms up")).expect("the turns");
  assert!(turns.starts_with("Each rate paces the run in turn: "), "{turns}");
  assert!(a.session.frame().generation > g0 && a.playing && a.asked == Asked::Max, "the run went on");
  assert_eq!(a.paced(), own, "and has its own rate again");
  // (as often as it takes, where other tests beside this one have the machine: nothing is told of a run they make uneven)
  let measured = |a: &mut App| {
    for _ in 0..5 {
      assert!(until(a, 5.0, |a| a.turns.is_some() || a.costs_here().is_some_and(|c| c.at(a.rate_in_force().fps).is_some())), "it begins");
      assert!(until(a, 30.0, |a| a.turns.is_none()), "and ends");
      let force = a.rate_in_force().fps;
      if let Some(c) = a.costs_here().filter(|c| c.at(force).is_some() && c.on.px == (a.window_px().0 as u32, a.window_px().1 as u32)) {
        return c.clone();
      }
      a.settings_at(Section::Light);
      run_for(a, 0.05);
      a.settings_at(Section::Frames);
    }
    panic!("nothing told five times over: {:?}", a.page(Section::Frames)[WORDS].name);
  };
  let of = |c: &Costs| c.costs.iter().map(|c| c.fps).collect::<Vec<_>>();
  let c = measured(&mut a);
  assert_eq!((c.of.as_str(), of(&c)), (a.doc.name.as_str(), vec![30, 500]));
  assert!(c.costs.iter().all(|c| c.speed > 0.0 && c.share > 0.0), "{c:?}");
  assert!(c.at(30).unwrap().drawn < 40.0 && c.at(500).unwrap().drawn > 60.0, "the frames each had: {c:?}");
  let words = a.page(Section::Frames)[WORDS].name.clone();
  assert!(words.starts_with(&format!("{}: ", c.of)) && words.contains(" generations a second at full speed, "), "{words}");
  // once measured it is not measured again unasked; another rate is, and joins these
  run_for(&mut a, 1.0);
  assert!(a.turns.is_none());
  choose(&mut a, "120");
  let c = measured(&mut a);
  // (joined where the run is about as fast as it was)
  assert!([vec![30, 120], vec![30, 120, 500]].contains(&of(&c)), "{c:?}");
  // kept, and not taken back with the settings changed
  press(&mut a, Key::Escape);
  assert_eq!((a.settings.frames, a.settings.frame_costs.clone()), (FrameCap::Display, c));
  // the page opened again measures the one in force anew: what was open then beside the universe is not known. So does another
  // window, and nothing measured in the one before stays beside it
  run_for(&mut a, 0.05);
  a.settings_at(Section::Frames);
  assert!(until(&mut a, 5.0, |a| a.turns.is_some()));
  let on = measured(&mut a).on;
  // (the palette tells a price of this window alone)
  let priced = |a: &mut App| {
    a.apply(Command::act("view.frames"));
    let n = a.palette_rows().iter().filter(|r| r.note.as_deref().is_some_and(|n| n.contains("slower") || n.contains("the fastest"))).count();
    a.palette = None;
    n
  };
  assert!(priced(&mut a) > 0);
  a.apply(Command::Resize(vec2(1600.0, 900.0), 1.0));
  assert_eq!(priced(&mut a), 0);
  run_for(&mut a, 0.1);
  let words = a.page(Section::Frames)[WORDS].name.clone();
  assert!(words.ends_with(&format!(", in a window of {} × {})", on.px.0, on.px.1)), "{words}");
  assert!(until(&mut a, 5.0, |a| a.turns.is_some()));
  let c = measured(&mut a);
  assert_eq!((c.on.px, of(&c)), ((1600, 900), vec![30, 500]));
}

/// spec: view.cap-cost
#[test]
fn a_universe_that_stands_is_played_for_the_measurement_and_is_then_as_it_was() {
  let mut a = on_cells();
  a.settings_at(Section::Frames);
  run_for(&mut a, 1.0);
  assert!(a.turns.is_none() && a.session.frame().generation == 0, "nothing plays it unasked");
  let page = a.page(Section::Frames);
  assert_eq!(page[MEASURES].name, MEASURE_PLAYING);
  assert!(page[MEASURES].about.ends_with("it is then at its start again"), "{}", page[MEASURES].about);
  assert_eq!(page.last().map(|s| s.name.as_str()), Some("At the speed asked for now, 64 gen/s, the frames cost nothing, as long as it is kept"));
  a.apply(Command::value("run.stride", "2^12"));
  let said = a.page(Section::Frames).last().map(|s| s.name.clone()).unwrap_or_default();
  assert!(said.starts_with("At 2^12 generations a frame") && said.contains("500 a second at most"), "{said}");
  a.asked = ghl_ui::app::START;
  a.session.set_speed(a.asked.speed());
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  assert!(a.playing && a.asked == Asked::Max && a.turns.is_some());
  assert_eq!(a.page(Section::Frames)[MEASURES].name, STOP);
  assert!(until(&mut a, 40.0, |a| a.turns.is_none()), "it ends");
  assert!(!a.playing && a.asked == ghl_ui::app::START, "paused, at the speed it was set to");
  assert_eq!(settle(&mut a).generation, 0, "and at the start again, where it stood");
  let c = a.costs_here().expect("what it found");
  // (beside other tests a rate may have been too uneven to tell)
  let mut every: Vec<u32> = c.costs.iter().map(|c| c.fps).chain(c.uneven.iter().copied()).collect();
  every.sort();
  assert_eq!(every, [30, 60, 120, 240, 500, 750, 1000, 2000], "every rate");
  let s = scale(&a);
  let told: Vec<u32> = s.stops.iter().filter(|t| t.loss.is_some()).map(|t| t.fps).collect();
  assert_eq!(told, c.costs.iter().map(|c| c.fps).collect::<Vec<_>>());
  assert!(s.stops.iter().any(|t| t.loss.as_deref() == Some("0 %")) && !s.elsewhere && s.left(s.scale.at(144)).is_some(), "and what lies between them");
  // from a later generation it stays at a later one, paused; and stopped half way, it is as it was, too
  a.apply(Command::value("run.step-n", "100"));
  assert!(until(&mut a, 10.0, |a| a.long.is_none() && a.session.frame().generation == 100));
  assert!(a.page(Section::Frames)[MEASURES].about.ends_with("it is then paused, at a later generation"));
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  run_for(&mut a, 0.5);
  assert!(a.playing && a.turns.is_some());
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  assert!(!a.playing && a.turns.is_none() && a.asked == ghl_ui::app::START);
  assert!(settle(&mut a).generation > 100);
}

/// spec: view.cap-cost
#[test]
fn a_measurement_ends_with_the_page_and_belongs_to_the_universe_it_was_made_on() {
  let mut a = at_full_speed();
  a.display.past = false;
  a.settings_at(Section::Frames);
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  // (five rates here: the scale has a speed for each once it has had a turn)
  assert!(until(&mut a, 20.0, |a| scale(a).speed.len() == 5) && a.turns.as_ref().is_some_and(|t| t.all));
  a.apply(Command::Setting(SettingCmd::Close(true)));
  run_for(&mut a, 0.05);
  assert!(a.turns.is_none() && a.playing && a.paced() == Paced::Display, "the settings closed: the run has its own rate");
  // (a round is no measurement)
  assert_eq!(a.settings.frame_costs, Costs::default());
  // what was measured on another pattern is shown as that one's
  let cost = |fps, share: f32| Cost { fps, drawn: fps as f32, speed: 1.6e5 * share as f64, share, spread: 0.01, day: "2026-12-24".into() };
  a.settings.frame_costs = Costs { of: "32x32 movie.mc".into(), rule: "Hutton32b".into(), costs: vec![cost(30, 1.0), cost(500, 0.71)], ..Default::default() };
  assert!(a.costs_here().is_none());
  let words = a.page(Section::Frames)[WORDS].name.clone();
  assert!(words.starts_with("32x32 movie.mc: 114,000 generations a second at full speed, 29 % slower than at 30 (2026-12-24"), "{words}");
  assert!(words.ends_with(&format!(". On {} it is not measured yet", a.doc.name)) && scale(&a).elsewhere, "{words}");
  // a pattern opened while it goes on: what there is by then is the one's before
  let name = a.doc.name.clone();
  a.settings_at(Section::Frames);
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  run_for(&mut a, 0.1);
  assert!(scale(&a).speed.is_empty(), "nothing of the other one is shown without its name");
  let past_two_rounds = |a: &App| a.turns.as_ref().map(|t| t.progress(a.now)).is_some_and(|(done, all)| done > 0.6 * all);
  assert!(until(&mut a, 30.0, past_two_rounds));
  a.apply(Command::value("file.soup", "64 B3/S23 7"));
  assert!(a.turns.is_none() && a.doc.name != name);
  assert_eq!(a.settings.frame_costs.of, name);
}

/// spec: view.cap-cost
#[test]
fn a_measurement_stopped_by_a_person_is_not_begun_again_until_another_rate_is_chosen() {
  let mut a = at_full_speed();
  a.settings_at(Section::Frames);
  // the one begun by itself gives way to the one asked for
  assert!(until(&mut a, 8.0, |a| a.turns.is_some()));
  assert_eq!(a.page(Section::Frames)[MEASURES].name, MEASURE);
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  assert!(a.turns.as_ref().is_some_and(|t| t.all));
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  run_for(&mut a, 1.0);
  assert!(a.turns.is_none() && a.playing, "stopped, and it stays so");
  choose(&mut a, "240");
  assert!(until(&mut a, 5.0, |a| a.turns.is_some()), "another rate chosen is measured by itself");
}

/// spec: view.cap-cost
#[test]
fn sized_meanwhile_the_window_has_them_measured_anew_and_the_universe_is_then_as_it_was_before_the_first_time() {
  let mut a = on_cells();
  a.settings_at(Section::Frames);
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  // (the run is warmed up at the most frames there are, and the first turn is of the fewest)
  let paces = |n: u32| move |a: &App| a.turns.as_ref().is_some_and(|t| t.cap() == at(n));
  assert!(paces(2000)(&a) && until(&mut a, 20.0, paces(30)), "the turns begin");
  a.apply(Command::Resize(vec2(1600.0, 900.0), 1.0));
  assert!(until(&mut a, 10.0, paces(2000)) && a.playing, "how many frames there can be is found anew");
  a.apply(Command::Setting(SettingCmd::Close(true)));
  assert!(until(&mut a, 5.0, |a| a.turns.is_none()));
  assert!(!a.playing && a.asked == ghl_ui::app::START && settle(&mut a).generation == 0, "paused, at its start");
}

/// spec: view.cap-cost
#[test]
fn what_a_person_does_with_the_universe_meanwhile_is_done_with_it_as_it_was() {
  let measuring = |a: &mut App| {
    a.settings_at(Section::Frames);
    a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
    assert!(until(a, 10.0, |a| a.turns.is_some() && a.session.frame().generation > 100));
  };
  // paused, as the strip then says of the button: it stands where it did, and a press more plays it at the speed it had
  let mut a = on_cells();
  measuring(&mut a);
  a.apply(Command::act("run.play"));
  assert!(a.turns.is_none() && !a.playing && a.asked == ghl_ui::app::START);
  assert_eq!(settle(&mut a).generation, 0);
  a.apply(Command::act("run.play"));
  assert!(a.playing);
  a.apply(Command::act("run.play"));
  assert!(settle(&mut a).generation < 64, "from the start");
  // another rule: of the cells that stood
  a.apply(Command::act("run.rewind"));
  let (_, cells) = {
    let f = settle(&mut a);
    frame_and_universe(&a, &f)
  };
  measuring(&mut a);
  a.apply(Command::value("file.rule", "Hutton32"));
  assert!(a.turns.is_none() && a.doc.rule.name() == "Hutton32", "{:?}", a.message.as_ref().map(|m| m.text()));
  let (_, now) = {
    let f = settle(&mut a);
    frame_and_universe(&a, &f)
  };
  assert_eq!(now, cells);
  // the screensaver, and back
  measuring(&mut a);
  a.apply(Command::act("full.saver"));
  a.apply(Command::act("full.saver"));
  assert!(!a.playing && a.asked == ghl_ui::app::START && a.turns.is_none());
}

/// spec: view.cap-cost
#[test]
fn a_universe_that_runs_out_before_it_is_measured_says_so_and_is_at_its_start_again() {
  let mut a = app_with(scratch("runs-out.rle", GLIDER.as_bytes()));
  a.settings_at(Section::Frames);
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  assert!(until(&mut a, 60.0, |a| a.turns.is_none()), "it ends");
  assert_eq!((settle(&mut a).generation, a.playing, a.asked), (0, false, ghl_ui::app::START));
  let words = a.page(Section::Frames)[WORDS].name.clone();
  assert!(words.starts_with("runs-out.rle comes to the "), "{words}");
  assert_eq!(a.settings.frame_costs, Costs::default());
  // from where it can go no further it is not played, which the page says
  a.apply(Command::value("run.goto", "2^62"));
  assert!(until(&mut a, 60.0, |a| a.long.is_none() && (a.session.status().end || a.session.status().edge.is_some())), "at its end");
  a.apply(Command::Setting(SettingCmd::Set(Section::Frames, MEASURES, Value::Press)));
  assert!(a.turns.is_none() && a.page(Section::Frames)[WORDS].name.contains("can run no further"), "{}", a.page(Section::Frames)[WORDS].name);
  // (no longer once it has gone back)
  a.apply(Command::value("run.goto", "10"));
  assert!(until(&mut a, 60.0, |a| a.long.is_none()) && !a.page(Section::Frames)[WORDS].name.contains("can run no further"));
  // another universe has nothing to do with it
  a.apply(Command::value("file.soup", "64 B3/S23 7"));
  assert!(a.page(Section::Frames)[WORDS].name.contains("differs from universe to universe"));
}

/// spec: view.cap
/// spec: keys.palette
#[test]
fn a_rate_typed_in_the_palette_is_in_force_and_one_that_cannot_be_is_refused_with_why() {
  let mut a = app();
  a.apply(Command::act("view.frames"));
  let labels = |a: &App| a.palette_rows().iter().map(|r| r.label.clone()).collect::<Vec<_>>();
  assert_eq!(labels(&a), ["30 a second", "60 a second", "120 a second", "240 a second", "500 a second, the display's", "750 a second", "1,000 a second", "No cap"]);
  let rows = a.palette_rows();
  assert!(rows[4].enabled.is_err() && rows[6].enabled.is_err() && rows[3].enabled.is_ok(), "what is in force and what is out of reach are dimmed: {rows:?}");
  // a number of one's own has a row, and the row that is lit is the one taken
  type_text(&mut a, "144");
  assert_eq!(labels(&a), ["144 a second"]);
  press(&mut a, Key::Enter);
  assert_eq!((a.settings.frames, a.palette.is_none()), (at(144), true));
  assert_eq!(scale(&a).fps, 144, "it has its place on the page");
  let said = a.message.as_ref().map(|m| m.text()).unwrap_or_default();
  assert!(said.starts_with("At most 144 frames a second while a universe plays") && said.contains("Frame rate"), "{said}");
  for (typed, first, want) in [("24", "240 a second", at(240)), ("75", "75 a second", at(75)), ("dis", "500 a second, the display's", FrameCap::Display)] {
    a.apply(Command::act("view.frames"));
    type_text(&mut a, typed);
    assert_eq!(labels(&a)[0], first, "{typed:?} typed");
    press(&mut a, Key::Enter);
    assert_eq!(a.settings.frames, want, "{typed:?} typed");
  }
  // by the arrows, from the rows
  a.apply(Command::act("view.frames"));
  press(&mut a, Key::Down);
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.frames, at(60));
  for (typed, why) in
    [("7", "from 30 to 2,000"), ("5000", "from 30 to 2,000"), ("fast", "from 30 to 2,000"), ("", "from 30 to 2,000"), ("1,000", "no more frames than the display has")]
  {
    a.apply(Command::value("view.frames", typed));
    let said = a.message.as_ref().map(|m| m.text()).unwrap_or_default();
    assert!(said.contains(why), "{typed:?}: {said}");
    assert_eq!(a.settings.frames, at(60), "{typed:?} changes nothing");
  }
  a.apply(Command::value("view.frames", "display"));
  assert_eq!(a.settings.frames, FrameCap::Display);
  a.display.past = true;
  a.apply(Command::value("view.frames", "1,000"));
  assert_eq!(a.settings.frames, at(1000));
}

/// spec: view.cap
#[test]
fn the_wheel_goes_past_the_setting_that_has_the_keys_and_stays_there() {
  let mut a = app();
  a.apply(Command::Resize(vec2(900.0, 480.0), 1.0));
  a.settings_at(Section::Light);
  let page = a.page(Section::Light);
  let name = |i: Option<usize>| page[i.expect("a setting")].name.clone();
  let (first, last) = (name(page.iter().position(|s| s.field != Field::Note)), name(page.iter().rposition(|s| s.field != Field::Note)));
  a.settings_window.as_mut().unwrap().focused = page.iter().position(|s| s.field != Field::Note).unwrap();
  let (mut h, _) = harness(a);
  h.run_steps(3);
  let seen = |h: &egui_kittest::Harness<'static, common::e2e::World>, n: &str| h.query_all_by_label(n).any(|w| w.rect().min.y > 90.0 && w.rect().max.y < 400.0);
  assert!(seen(&h, &first) && !seen(&h, &last), "guard: {last:?} is further down than the window is high");
  h.event(egui::Event::PointerMoved(egui::pos2(600.0, 250.0)));
  for _ in 0..30 {
    h.event(egui::Event::MouseWheel {
      unit: egui::MouseWheelUnit::Point,
      delta: vec2(0.0, -120.0),
      phase: egui::TouchPhase::Move,
      source: egui::MouseWheelSource::Unknown,
      modifiers: Default::default(),
    });
    h.run_steps(2);
  }
  assert!(seen(&h, &last), "the last of the settings");
  h.state_mut().app.chrome_dirty = true;
  h.run_steps(8);
  assert!(seen(&h, &last), "and it stays in view while the first has the keys");
  // the keys bring what they come to into view
  common::press(&mut h.state_mut().app, Key::Down);
  h.run_steps(30);
  assert!(!seen(&h, &last), "the second of them");
}

/// spec: view.cap-cost
#[test]
fn the_page_shows_the_rates_on_a_scale_with_what_each_costs() {
  let mut a = app();
  a.display.past = true;
  // squares.rle as it was measured in a maximized window on 2026-12-24
  let cost = |fps, drawn, share: f32| Cost { fps, drawn, speed: 368_000.0 * share as f64, share, spread: 0.01, day: "2026-12-24".into() };
  let costs = vec![
    cost(30, 30.0, 1.0),
    cost(60, 60.0, 1.0),
    cost(120, 120.0, 0.96),
    cost(240, 239.0, 0.9),
    cost(500, 494.0, 0.79),
    cost(750, 690.0, 0.55),
    cost(1000, 709.0, 0.48),
    cost(2000, 722.0, 0.47),
  ];
  let on = On { px: (a.window_px().0 as u32, a.window_px().1 as u32), ..Default::default() };
  a.settings.frame_costs =
    Costs { of: a.doc.name.clone(), file: a.doc.path.as_ref().map(|p| p.display().to_string()), rule: a.doc.rule.name().to_string(), on, costs, uneven: Vec::new() };
  a.settings.frames = at(240);
  a.settings_at(Section::Frames);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  snapshot(&mut h, &rs, "settings_frame_rate");
}

/// spec: view.cap
#[test]
fn where_the_window_draws_no_more_than_the_display_shows_the_display_paces_it_again() {
  use ghl_ui::app::probe::Presented;
  let past = |a: &App| matches!(a.paced(), Paced::Past(_));
  // the window presents `n` frames a second for so long, looked at as the window looks at it; whether the display did not pace it at
  // some time
  let presents = |a: &mut App, n: f64, secs: f64| {
    let (t0, from, mut had, mut went) = (Instant::now(), a.now, 0u64, false);
    while t0.elapsed().as_secs_f64() < secs {
      let t = t0.elapsed().as_secs_f64();
      a.tick(from + t);
      went |= past(a);
      while (had as f64) < n * t {
        had += 1;
        a.apply(Command::Presented(Presented { at: a.now, late_ms: 1.0, work_ms: 0.5, held_ms: 0.0, display_ms: 0.1, generation: 0, cause: None }));
      }
      std::thread::sleep(Duration::from_millis(1));
    }
    went
  };
  // one that draws as many as there are
  let mut a = at_full_speed();
  choose(&mut a, "1,000");
  presents(&mut a, 2000.0, 5.0);
  // (at the step it has come to, which a machine as busy as a test's may hold it at)
  assert!(past(&a), "{:?}", a.paced());
  // another size of it: found anew, from the display's own rate
  a.apply(Command::Resize(vec2(1600.0, 900.0), 1.0));
  presents(&mut a, 2000.0, 0.05);
  assert_eq!(a.paced(), Paced::Display);
  // one the driver holds at a rate, whatever is asked: tried, and given up. (Few frames, so that the session has as many beside other
  // tests as well, and just enough of them for more to be tried)
  let mut a = at_full_speed();
  choose(&mut a, "1,000");
  // (as soon as the session has frames enough for the display's own pace, which beside other tests may take it a while)
  assert!((0..20).any(|_| presents(&mut a, 305.0, 1.0)), "it is tried");
  presents(&mut a, 305.0, 1.0);
  assert_eq!(a.paced(), Paced::Display);
}
