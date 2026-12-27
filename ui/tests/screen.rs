//! Fullscreen, the clean view and the screensaver (ui/spec.html, Fullscreen and screensaver).

use crate::common;

use std::time::Duration;

use common::{e2e::*, *};
use ghl_ui::{
  app::{
    light::Display,
    pages::{Field, Section, Value},
    saver::{By, Ends, Heard, Whose},
    App, AppConfig, Command, Request, SettingCmd,
  },
  keep::{self, Keeper, Places},
  keys::Key,
  settings::{Entry, EntryView, Fps, FrameCap, Settings},
  start::Args,
};

/// spec: full.toggle
#[test]
fn f11_goes_fullscreen_and_back_with_the_view_centred_on_the_same_cell() {
  let mut app = app_sized(1280.0, 720.0);
  let (w, h) = app.viewport_px();
  let centre = app.view.cell_at(w, h, w / 2.0, h / 2.0);
  press(&mut app, Key::F(11));
  assert!(app.fullscreen);
  assert!(app.requests.contains(&Request::Fullscreen(true)), "the window covers its display");
  // the display's size: the cell at the centre stays there
  app.apply(Command::Resize(vec(2560.0, 1440.0), 1.0));
  let (w, h) = app.viewport_px();
  assert_eq!(app.view.cell_at(w, h, w / 2.0, h / 2.0), centre);
  press(&mut app, Key::F(11));
  assert!(!app.fullscreen && app.requests.contains(&Request::Fullscreen(false)), "and the same key comes back");
}

/// spec: full.clean
#[test]
fn f10_leaves_nothing_but_the_universe_and_a_key_shows_its_name() {
  let (mut h, _rs) = harness(app());
  assert!(has(&h, "Find a command"));
  apply(&mut h, Command::key(Key::F(10)));
  let a = &h.state().app;
  assert!(a.clean && a.requests.contains(&Request::Pointer(false)), "no pointer");
  assert!(!has(&h, "Find a command") && !has(&h, "Play or pause"), "no strip, no panel");
  assert_eq!(a.layout.free, egui::Rect::from_min_size(egui::Pos2::ZERO, a.size), "the universe has the whole window");
  // the next key does what it does, and says its name for a second
  let s0 = h.state().app.view.scale;
  apply(&mut h, Command::key(Key::Char('=')));
  assert_ne!(h.state().app.view.scale, s0, "zoomed in");
  assert_eq!(h.state().app.scene().key_shown.map(|k| k.0), Some("Zoom in".to_string()));
  let t = h.state().app.now + 1.5;
  h.state_mut().app.tick(t);
  assert!(h.state().app.scene().key_shown.is_none(), "gone after a second");
  // Esc brings everything back
  apply(&mut h, Command::key(Key::Escape));
  assert!(!h.state().app.clean && h.state().app.requests.contains(&Request::Pointer(true)));
  h.run_steps(2);
  assert!(has(&h, "Find a command"));
}

/// spec: full.display
#[test]
fn fullscreen_opens_on_the_display_named() {
  let mut app = app();
  let d = Display { name: "DISPLAY1".into(), all: vec!["DISPLAY1".into(), "DISPLAY2".into()], ..Default::default() };
  app.apply(Command::Display(d));
  let page = app.page(Section::Screen);
  let Field::Choice { index, options } = &page[0].field else { panic!("a choice") };
  assert_eq!((index, options.len()), (&0, 3), "the one the window is on, and each display by name");
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, 0, Value::Index(2))));
  assert_eq!(app.settings.screen.display.as_deref(), Some("DISPLAY2"));
  press(&mut app, Key::F(11));
  assert!(app.requests.contains(&Request::Fullscreen(true)), "the platform opens it on the display the settings name");
}

/// A playlist of two entries: a still block, then a glider.
fn playlist(app: &mut App, minutes: u32) {
  let block = scratch("saver-block.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n");
  let glider = scratch("saver-glider.rle", GLIDER.as_bytes());
  app.settings.screen.playlist = vec![
    Entry { pattern: block.display().to_string(), speed: "64".into(), view: EntryView::Fitted, minutes, ..Entry::default() },
    Entry { pattern: glider.display().to_string(), speed: "64".into(), view: EntryView::Following, minutes, ..Entry::default() },
  ];
}

/// spec: full.saver
#[test]
fn f9_plays_the_playlist_fullscreen_with_nothing_but_the_universe_and_esc_ends_it() {
  let mut app = app_sized(1280.0, 720.0);
  playlist(&mut app, 10);
  let before = app.doc.name.clone();
  // (a view and a speed of a person's own)
  app.view.zoom_to(ghl_ui::app::view::Scale::Px(3), 100.0, 100.0, 1280.0, 720.0);
  app.send_view();
  press(&mut app, Key::Char(']'));
  let (view, asked) = (app.view, app.asked);
  press(&mut app, Key::F(9));
  assert!(app.saver.is_some() && app.clean && app.fullscreen, "fullscreen, nothing but the universe");
  applied(&mut app);
  assert_eq!(app.doc.name, "saver-block.rle", "its first entry");
  app.session.settle();
  assert!(app.session.status().running, "playing");
  press(&mut app, Key::Escape);
  wait(&mut app, Duration::from_secs(10), |a, _| a.doc.name == before).expect("the pattern before it is back");
  assert!(app.saver.is_none() && !app.clean && !app.fullscreen);
  assert!(app.requests.contains(&Request::Fullscreen(false)));
  assert_eq!((app.view, app.asked), (view, asked), "in the view and at the speed it had");
  // the list's entry is the very pattern that is open: it comes back at its start too, as one read again does
  app.settings.screen.playlist = vec![Entry { pattern: String::new(), ..Entry::shipped()[0].clone() }];
  press(&mut app, Key::F(9));
  applied(&mut app);
  assert_eq!(app.doc.name, before, "guard: the same pattern");
  wait(&mut app, Duration::from_secs(20), |_, f| f.generation > 0).expect("it plays");
  press(&mut app, Key::Escape);
  assert_eq!((generation(&mut app), app.session.status().running), (0, false), "at its start, as it was");
}

/// spec: full.playlist
#[test]
fn the_playlist_has_its_entries_each_with_pattern_speed_view_and_minutes_in_order_or_shuffled() {
  let mut app = app();
  let n0 = app.settings.screen.entries().len();
  assert_eq!(n0, Entry::shipped().len(), "the list as shipped, at first");
  let add = app.page(Section::Screen).iter().position(|s| s.name == "Add the open pattern").expect("a button for one more");
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, add, Value::Press)));
  assert_eq!(app.settings.screen.playlist.len(), n0 + 1);
  // the second entry's fields: pattern, speed, view, visuals, minutes
  let base = 2 + 6;
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, base + 1, Value::Text("2^10 a frame".into()))));
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, base + 2, Value::Index(1))));
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, base + 3, Value::Text("holder".into()))));
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, base + 4, Value::Num(30.0))));
  let e = &app.settings.screen.playlist[1];
  assert_eq!((e.speed.as_str(), e.view, e.visuals.as_str(), e.minutes), ("2^10 a frame", EntryView::Following, "Holder", 30));
  // in order, or shuffled
  playlist(&mut app, 10);
  let first = app.settings.screen.playlist[0].clone();
  app.settings.screen.playlist.extend((0..6).map(|_| first.clone()));
  app.start_saver(By::Hand);
  assert_eq!(app.saver.as_ref().unwrap().order, (0..8).collect::<Vec<_>>());
  app.stop_saver();
  app.apply(Command::Setting(SettingCmd::Set(Section::Screen, 1, Value::Bool(true))));
  app.start_saver(By::Hand);
  let order = app.saver.as_ref().unwrap().order.clone();
  let mut sorted = order.clone();
  sorted.sort();
  assert_eq!(sorted, (0..8).collect::<Vec<_>>(), "every entry once");
  assert_ne!(order, sorted, "in an order of chance");
}

/// spec: full.playlist
#[test]
fn the_list_as_shipped_plays_a_universe_of_each_kind_and_every_entry_opens() {
  let shipped = Entry::shipped();
  assert!(shipped.len() >= 5, "a list, not one universe: {shipped:?}");
  let mut rules = Vec::new();
  for e in &shipped {
    let mut app = app_sized(1280.0, 720.0);
    app.settings.screen.playlist = vec![e.clone()];
    app.start_saver(By::Hand);
    applied(&mut app);
    let s = app.saver.as_ref().unwrap();
    let p = s.played.last().expect("a play");
    assert!(p.opened, "{:?} opens its pattern, not the universe before it: {}", e.pattern, p.name);
    app.session.settle();
    assert!(app.session.status().population > 0, "{:?} has live cells", e.pattern);
    rules.push(app.doc.rule.name().to_string());
    app.stop_saver();
  }
  rules.sort();
  rules.dedup();
  assert!(rules.len() >= 3, "more than one rule: {rules:?}");
}

/// spec: full.scr
#[test]
fn a_screensaver_that_windows_started_ends_with_the_first_input_and_with_nothing_else() {
  let key = |down, again, made_up| Heard::Key { down, again, made_up };
  let button = |down| Heard::Button { down };
  // what it plays on through: the key and the button that started it from Windows' settings let go of, a key that lies pressed all along, a mouse on a
  // table that shakes
  let mut e = Ends::default();
  let still = Heard::Pointer(700.0, 400.0);
  for h in [key(false, false, false), key(true, true, false), key(true, false, true), button(false), Heard::Keyboard(Whose::Ours), Heard::Keyboard(Whose::Nobodys), Heard::Keyboard(Whose::Ours), still, Heard::Pointer(704.0, 396.0), still] {
    assert!(!e.at(h), "{h:?}");
  }
  // each by itself, after those; the pointer from one display to the next
  for h in [key(true, false, false), button(true), Heard::Wheel, Heard::Touch, Heard::Pointer(700.0, 407.0), Heard::Pointer(-1.0, 400.0), Heard::Keyboard(Whose::Anothers)] {
    assert!(e.clone().at(h), "{h:?}");
  }
  assert!(!Ends::default().at(Heard::Keyboard(Whose::Anothers)), "a window that never had the keyboard has not lost it");
}

/// spec: full.scr
#[test]
fn a_button_makes_it_windows_own_screensaver() {
  let mut app = app();
  app.settings_at(Section::Screen);
  let button = |a: &App| a.page(Section::Screen).into_iter().enumerate().find(|(_, s)| s.name == "Windows' own screensaver").expect("the button");
  let (i, st) = button(&app);
  assert_eq!((st.enabled, st.press), (Ok(()), "Install it"));
  let list = app.settings.screen.clone();
  let press = Command::Setting(SettingCmd::Set(Section::Screen, i, Value::Press));
  app.apply(press.clone());
  assert_eq!((app.requests.as_slice(), &app.settings.screen), ([Request::Install].as_slice(), &list), "asked of the platform, and nothing else done");
  assert_eq!(button(&app).1.enabled, Err("it is being copied".into()), "and not twice at once");
  app.apply(press.clone());
  assert_eq!(app.requests.len(), 1);
  // why not, in a sentence; and it can be tried again
  app.apply(Command::Installed(Err("access is denied".into())));
  let said = app.message.as_ref().map(|m| m.scene(&app.scene().keys).text).unwrap_or_default();
  assert!(said.contains("access is denied") && button(&app).1.enabled.is_ok(), "{said}");
  app.apply(press);
  app.apply(Command::Installed(Ok(())));
  let said = app.message.as_ref().map(|m| m.scene(&app.scene().keys).text).unwrap_or_default();
  assert!(said.starts_with("GHL is Windows' screensaver") && button(&app).1.enabled.is_ok(), "{said}");
}

/// What Windows starts, with a person's files in a folder of its own: its app, and the folder.
fn by_windows(words: &[&str], name: &str, size: egui::Vec2) -> (App, By, std::path::PathBuf) {
  let folder = scratch("screensaver", b"").with_file_name(name);
  let _ = std::fs::remove_dir_all(&folder);
  std::fs::create_dir_all(&folder).expect("a scratch folder");
  let mut mine = app();
  playlist(&mut mine, 10);
  mine.settings.screen.playlist[0].visuals = "Holder".into();
  mine.settings.light.hdr = false;
  let places = || Places::within(&folder);
  Keeper::begun(places(), &keep::read(&places()), &Settings::default()).keep(&mine.settings).expect("written");
  let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
  let args = Args::parse(std::path::Path::new("GHL.scr"), &words).expect("words of Windows'");
  let (app, refused) = App::begin(AppConfig { size, engines: ghl::Config::cpu(), ..args.app(args.begun(places())) });
  assert_eq!(refused, None);
  (app, args.saver_by().expect("a screensaver"), folder)
}

/// spec: full.scr
#[test]
fn windows_starts_it_over_its_display_and_it_takes_the_program_with_it() {
  let (mut app, by, folder) = by_windows(&["/s"], "screensaver-s", vec(1280.0, 720.0));
  let written = |f: &str| std::fs::read(folder.join(f)).expect("a person's file");
  let (settings, session) = (written("settings.toml"), written("session.toml"));
  assert!(app.fullscreen, "its window has the display whole as it is made");
  app.start_saver(by);
  assert_eq!(app.requests, [Request::Pointer(false)], "and nothing of it is asked for again");
  applied(&mut app);
  assert_eq!(app.doc.name, "saver-block.rle", "the person's own list");
  app.stop_saver();
  assert!(app.quit && app.requests.last() == Some(&Request::Quit), "nothing was open before it");
  app.keep_last();
  assert!(written("settings.toml") == settings && written("session.toml") == session, "no setting is written");
}

/// spec: full.scr
#[test]
fn in_the_little_window_of_windows_settings_it_is_a_picture_alone() {
  let (app, by, _) = by_windows(&["/p", "1234"], "screensaver-p", vec(152.0, 112.0));
  assert_eq!(app.settings.frames, FrameCap::At(Fps::new(60)), "no more frames than any display shows");
  let (mut h, rs) = harness(app);
  let a = &mut h.state_mut().app;
  a.start_saver(by);
  applied(a);
  assert!(a.clean && !a.fullscreen && a.requests.is_empty(), "it covers nothing, and the pointer stays the settings': {:?}", a.requests);
  h.run_steps(2);
  let scene = h.state().app.scene();
  assert!(scene.clean && scene.saver_name.is_none(), "no name over so small a picture");
  let lit = |h: &mut egui_kittest::Harness<'static, World>| {
    prepare(h, &rs);
    let p = drawn_again(h, &rs);
    assert_eq!(p.dimensions(), (152, 112));
    p.pixels().filter(|p| p.0[..3].iter().all(|&c| c > 100)).count()
  };
  assert!(lit(&mut h) > 1000, "its universe, fitted into the little window");
  let a = &mut h.state_mut().app;
  run_clock(a, 9.0, 0.25);
  assert!(a.saver.as_ref().unwrap().show.turns.is_empty(), "nor a visual beside it");
  run_clock(a, 2.0, 0.25);
  applied(a);
  assert_eq!(a.doc.name, "saver-glider.rle", "one entry after the other");
}

/// spec: full.settle
#[test]
fn a_universe_that_stands_still_is_left_after_ten_seconds_and_one_that_moves_plays_on() {
  let mut app = app_sized(1280.0, 720.0);
  playlist(&mut app, 1);
  app.start_saver(By::Hand);
  applied(&mut app);
  assert_eq!(app.doc.name, "saver-block.rle");
  run_clock(&mut app, 9.0, 0.25);
  assert_eq!(app.saver.as_ref().unwrap().at, 0, "nine seconds of a block: still on it");
  run_clock(&mut app, 2.0, 0.25);
  let s = app.saver.as_ref().unwrap();
  assert_eq!((s.at, s.left.last().copied()), (1, Some((0, "settled"))), "left after ten seconds of nothing new");
  applied(&mut app);
  assert_eq!(app.doc.name, "saver-glider.rle");
  run_clock(&mut app, 15.0, 0.5);
  assert_eq!(app.saver.as_ref().unwrap().at, 1, "a glider moves on: it is not left");
  // and its minutes end it
  run_clock(&mut app, 50.0, 0.5);
  assert_eq!(app.saver.as_ref().unwrap().left.last().copied(), Some((1, "its minutes")));
}

/// spec: full.still
#[test]
fn nothing_the_interface_draws_stays_on_the_same_pixels_in_the_screensaver() {
  let (mut h, _rs) = harness(app());
  playlist(&mut h.state_mut().app, 10);
  h.state_mut().app.start_saver(By::Hand);
  applied(&mut h.state_mut().app);
  h.run_steps(2);
  let scene = h.state().app.scene();
  assert!(scene.clean, "no strip, no panel, no pointer");
  assert!(scene.saver_name.as_ref().is_some_and(|n| n.0 == "saver-block.rle"), "the entry's name");
  assert!(!has(&h, "Find a command"));
  // five and a half seconds after the entry began (the harness's clock and the one `applied`
  // moved on are apart by however long the opening took)
  let started = h.state().app.saver.as_ref().unwrap().started;
  let t = started.max(h.state().app.now) + 5.5;
  h.state_mut().app.tick(t);
  h.state_mut().t = t;
  h.run_steps(2);
  assert!(h.state().app.scene().saver_name.is_none(), "the name is gone after five seconds, and nothing of the interface is left");
}
