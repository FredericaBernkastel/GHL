//! Palette and keys (ui/spec.html, Palette and keys): every command by name, groups of keys,
//! values, the keys panel, tips, hint letters, repeat, and a run with the pointer switched off.

use std::time::Duration;

use crate::common;

use common::{e2e::*, *};
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    scene::{KeyCap, KeysScene},
    App, Command, Focus, Message, Refusal, ACTIONS,
  },
  keys::{Group, Key, Mods, Press},
};

/// spec: keys.palette
#[test]
fn every_action_is_found_by_a_few_letters_and_runs_on_enter() {
  let mut app = app();
  // every row of the key table is found by the first letters of its words
  for r in app.keymap.rows.clone() {
    app.apply(Command::Key(Press::new(Key::Char('k'), Mods::CTRL)));
    assert!(app.palette.is_some(), "Ctrl+K opens the palette");
    let initials: String = r.label.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.chars().take(2).collect::<String>()).collect::<Vec<_>>().join(" ");
    app.palette.as_mut().unwrap().text = initials.clone().into();
    let rows = app.palette_rows();
    let found = rows.iter().take(8).find(|x| x.action.as_deref() == Some(&r.action));
    assert!(found.is_some(), "{} is found by \"{initials}\"", r.label);
    assert_eq!(found.unwrap().key, r.key, "with its key beside it");
    app.escape();
  }
  // and runs on Enter
  app.apply(Command::Key(Press::new(Key::Char('k'), Mods::CTRL)));
  type_text(&mut app, "step one gen");
  press(&mut app, Key::Enter);
  assert_eq!(generation(&mut app), 1);
  assert!(app.palette.is_none());
  // a command this release does not do is listed dimmed, the reason in its row
  app.apply(Command::Key(Press::new(Key::Char('k'), Mods::CTRL)));
  let later = app.keymap.rows.iter().find(|r| r.action == "own.dressing").expect("a later phase's").label.clone();
  type_text(&mut app, &later);
  let rows = app.palette_rows();
  assert!(rows[0].enabled.as_ref().is_err_and(|w| w.contains("phase 6")), "{:?}", rows[0]);
}

/// spec: keys.prefix
#[test]
fn a_groups_first_key_shows_its_second_keys_until_one_is_pressed() {
  let mut app = app();
  assert!(app.keys_panel().is_none(), "guard: no keys panel at the start");
  ch(&mut app, 'p');
  assert_eq!(app.group, Some(Group::Panel));
  let KeysScene { title, caps, held, .. } = app.keys_panel().expect("the keys panel shows the group's second keys");
  assert!(title.starts_with("Panel") && held == ["P"], "its first key as one that is held: {held:?}");
  for (k, label) in [("S", "The panel's settings"), ("X", "Close the panel"), ("M", "Move and size the panel by keys")] {
    assert!(caps.iter().any(|c| c.key == k && c.label == label), "{k}: {label} on the keys panel");
  }
  press(&mut app, Key::Escape);
  assert!(app.keys_panel().is_none(), "Esc closes it");
  // the second key does what the panel said
  ch(&mut app, 'm');
  ch(&mut app, '2');
  assert!(app.keys_panel().is_none());
  assert!(app.settings.notes(&app.doc.path.clone().unwrap().display().to_string()).is_some_and(|n| n.kept.contains_key(&2)), "M 2 kept the view as 2");
  // and the keys panel is drawn
  let (mut h, _rs) = harness(app);
  apply(&mut h, Command::key(Key::Char('o')));
  assert!(has(&h, "B Bounding box"), "the second keys on the keyboard, each with its label");
}

/// spec: keys.args
#[test]
fn a_value_is_asked_in_the_palette_and_refused_before_it_runs() {
  let mut app = app();
  app.apply(Command::act("run.step-n"));
  assert!(app.palette.is_some(), "the palette asks for the value");
  type_text(&mut app, "1.5");
  press(&mut app, Key::Enter);
  assert!(matches!(&app.message, Some(Message::Refusal(Refusal::Value { why, .. })) if why.contains("fraction")));
  assert_eq!(generation(&mut app), 0, "refused before it runs");
  app.apply(Command::act("run.step-n"));
  type_text(&mut app, "2 ticks");
  press(&mut app, Key::Enter);
  wait(&mut app, std::time::Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 544).expect("2 ticks of 272");
  app.apply(Command::value("view.goto", "-2^61,0"));
  assert!(app.message.is_none() || !matches!(app.message, Some(Message::Refusal(_))), "the universe's edge is a cell");
  app.apply(Command::value("file.rule", "Nonesuch"));
  assert!(matches!(&app.message, Some(Message::Refusal(Refusal::UnknownRule { .. }))), "a name nothing answers to");
}

/// spec: keys.help
#[test]
fn alt_held_shows_every_key_for_where_the_focus_is() {
  let mut app = app();
  app.apply(Command::Mods(Mods::ALT));
  let KeysScene { title, caps, .. } = app.keys_panel().expect("the keys panel while Alt is held");
  assert!(title.contains("the viewport"));
  let on = |caps: &[KeyCap], key: &str| caps.iter().find(|c| c.key == key).map(|c| (c.label.clone(), c.faint, c.then));
  assert_eq!(on(&caps, "←"), Some(("Pan".into(), false, None)), "the viewport's own keys");
  assert_eq!(on(&caps, "Space"), Some(("Play or pause".into(), false, None)));
  let (_, faint, then) = on(&caps, "O").expect("the key that opens the overlays'");
  assert!(!faint && then == Some(app.keymap.seconds(Group::Overlays).len()), "and how many keys then follow");
  // every key there is lies on the keyboard as it is drawn, once
  let all = |caps: &[KeyCap]| {
    for (i, c) in caps.iter().enumerate() {
      assert!(controls::Keyboard::has(&c.key) && !caps[..i].iter().any(|o| o.key == c.key), "{} {}", c.key, c.label);
    }
  };
  all(&caps);
  // with Shift or Ctrl held too, the keys that go with those
  let with = |app: &mut App, m: Mods| {
    app.apply(Command::Mods(m));
    app.keys_panel().expect("still there")
  };
  let shift = with(&mut app, Mods { shift: true, ..Mods::ALT });
  assert_eq!((shift.held.as_slice(), on(&shift.caps, "Home")), (["Alt", "Shift"].as_slice(), Some(("Make this generation the start".into(), false, None))), "{:?}", shift.caps);
  all(&shift.caps);
  let ctrl = with(&mut app, Mods { ctrl: true, ..Mods::ALT });
  assert_eq!(on(&ctrl.caps, "K").map(|k| k.1), Some(false));
  all(&ctrl.caps);
  for g in Group::ALL {
    all(&{
      app.group = Some(g);
      app.keys_panel().expect("the group's").caps
    });
  }
  app.group = None;
  app.apply(Command::Mods(Mods::NONE));
  assert!(app.keys_panel().is_none(), "and goes when Alt is let go");
  press(&mut app, Key::Tab);
  app.apply(Command::Mods(Mods::ALT));
  let KeysScene { title, caps, .. } = app.keys_panel().unwrap();
  assert!(title.contains("a panel"), "{title}");
  assert!(caps.iter().filter(|c| c.label == "Pan").all(|c| c.faint), "the viewport's keys mean nothing in a panel, and are faint there");
}

/// spec: keys.tip
#[test]
fn resting_on_a_button_shows_its_name_and_key() {
  let (mut h, rs) = harness(app());
  let play = h.get_by_role_and_label(egui::Role::Button, "Play or pause");
  play.hover();
  // the pointer at rest for 0.4 s
  for _ in 0..40 {
    h.step();
  }
  assert!(has(&h, "Play or pause  Space"), "the action's name and its key");
  snapshot(&mut h, &rs, "tip_play");
}

/// spec: keys.hints
#[test]
fn h_names_every_control_with_letters_and_typing_them_clicks() {
  let (mut h, rs) = harness(app());
  h.run_steps(3);
  apply(&mut h, Command::key(Key::Char('h')));
  assert!(h.state().app.hints.is_some());
  h.run_steps(2);
  snapshot(&mut h, &rs, "hints");
  let i = h.state().app.controls.iter().position(|c| c.label == "Play or pause").expect("the play tool is a control");
  let label = ghl_ui::app::hint_labels(h.state().app.controls.len())[i].clone();
  for c in label.chars() {
    apply(&mut h, Command::key(Key::Char(c)));
  }
  h.run_steps(3);
  assert!(h.state().app.session.status().running || h.state().app.playing, "the letters did what a click would");
}

/// The letters of a control lie on no other: in a list, where the rows are one under the other, and in the honeycomb, each stands on its own.
/// spec: keys.hints
#[test]
fn the_letters_of_a_control_lie_on_no_control_beside_it() {
  let (mut h, _rs) = harness(app());
  wait(&mut h.state_mut().app, Duration::from_secs(60), |a, _| a.library_ready()).expect("the library is read");
  h.run_steps(3);
  apply(&mut h, Command::key(Key::Char('h')));
  h.run_steps(2);
  let rects: Vec<(String, egui::Rect)> = h.state().app.controls.iter().map(|c| (c.label.clone(), c.rect)).collect();
  let near = controls::crowded(&rects.iter().map(|r| r.1).collect::<Vec<_>>());
  let of = |what: &dyn Fn(&str, egui::Rect) -> bool| -> Vec<usize> { (0..rects.len()).filter(|&i| what(&rects[i].0, rects[i].1)).collect() };
  let rows = of(&|_, r| r.height() == controls::TREE_ROW && r.width() > 200.0);
  let lamps = of(&|n, _| n.ends_with(": on") || n.ends_with(": off"));
  assert!(rows.len() > 5 && lamps.len() > 40, "guard: {} rows, {} lamps", rows.len(), lamps.len());
  let apart: Vec<&(String, egui::Rect)> = rows.iter().chain(&lamps).filter(|&&i| !near[i]).map(|&i| &rects[i]).collect();
  assert!(apart.is_empty(), "each on itself: {apart:?}");
  // and wherever a flag stands over its control, nothing else is there
  for (i, (name, r)) in rects.iter().enumerate().filter(|(i, _)| !near[*i]) {
    let flag = egui::Rect::from_min_size(r.min - egui::vec2(3.0, 15.0), egui::vec2(20.0, 14.0)).shrink(1.0);
    if let Some((other, o)) = rects.iter().enumerate().filter(|(j, o)| *j != i && !o.1.contains_rect(*r)).map(|(_, o)| o).find(|o| o.1.intersects(flag)) {
      panic!("the letters of {name} {r:?} lie on {other} {o:?}");
    }
  }
}

/// While the keys panel stays, a key that is down has its bar, and the one whose action was done flashes and is let go of again: a frame is drawn for
/// as long as that lasts, and none after it.
/// spec: keys.help
#[test]
fn a_key_that_does_its_work_flashes_on_the_keys_panel() {
  use ghl_ui::app::scene::{Slot, KEY_FLASH};
  let mut a = app();
  settle(&mut a);
  a.apply(Command::act("keys.help"));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(!h.state().out_slots.iter().any(|s| s.slot == Slot::Hit), "nothing was done yet");
  // (as the platform sends a key: with the letters it types)
  let press = Press::plain(Key::Space);
  let playing = h.state().app.playing;
  apply(&mut h, Command::Typed(Some(press), Some(" ".into())));
  h.run_steps(2);
  assert_ne!(h.state().app.playing, playing, "guard: it did its work");
  let k = h.state().app.keys_panel().expect("still there");
  let name = ghl_ui::keys::key_name(press.key);
  assert_eq!((k.down.as_slice(), k.hit.as_deref()), ([name.clone()].as_slice(), Some(name.as_str())));
  let foot = h.state().out_slots.iter().find(|s| s.slot == Slot::Hit).expect("its flash has a place").rect;
  let cap = h.state().app.scene().keys_panel.expect("the panel").caps.iter().position(|c| c.key == name).expect("on the board");
  assert!(foot.height() == 3.0 && foot.width() > 20.0 && h.state().app.layout.keys_panel.contains_rect(foot), "along a key's foot ({cap}): {foot:?}");
  let left = |a: &App| {
    let (f, st) = a.frame();
    a.dynamic(&f, &st).hit.map(|h| h.0)
  };
  let at = h.state().app.now;
  let mut was = 1.1;
  for i in 0..6 {
    h.state_mut().app.tick(at + i as f64 * 0.1);
    let now = left(&h.state().app).expect("still falling");
    assert!(now < was && now > 0.0, "less and less: {now} after {was}");
    was = now;
  }
  h.state_mut().app.tick(at + KEY_FLASH + 0.1);
  assert_eq!(left(&h.state().app), None, "and over");
  apply(&mut h, Command::KeyUp(press.key));
  let down = |h: &egui_kittest::Harness<'static, World>| h.state().app.keys_panel().expect("still there").down;
  assert!(down(&h).is_empty(), "let go of");
  // two at once, let go of in the order they went down; and the window that loses the keyboard with one of them down
  let (a, b) = (Press::plain(Key::Char('q')), Press::plain(Key::Char('j')));
  for p in [a, b] {
    apply(&mut h, Command::Typed(Some(p), None));
  }
  assert_eq!(down(&h), ["Q", "J"]);
  apply(&mut h, Command::KeyUp(a.key));
  assert_eq!(down(&h), ["J"]);
  h.state_mut().app.chrome_dirty = false;
  h.state_mut().app.apply(Command::KeysUp);
  assert!(down(&h).is_empty() && h.state().app.chrome_dirty, "and drawn so");
  // a key pressed with the pointer does its work, flashes, and is not down once the button is let go of
  h.run_steps(2);
  let playing = h.state().app.playing;
  click_button(&mut h, "Space Play or pause");
  assert_ne!(h.state().app.playing, playing, "the key on the panel is the key");
  let k = h.state().app.keys_panel().expect("still there");
  assert_eq!((k.down.is_empty(), k.hit.as_deref()), (true, Some("Space")));
}

/// spec: keys.repeat
#[test]
fn comma_does_the_last_command_again_with_its_value() {
  let mut app = app();
  app.apply(Command::value("run.step-n", "10"));
  wait(&mut app, std::time::Duration::from_secs(30), |a, f| a.long.is_none() && f.generation == 10).unwrap();
  ch(&mut app, ',');
  wait(&mut app, std::time::Duration::from_secs(30), |a, f| a.long.is_none() && f.generation == 20).expect("the step again, with its value");
  ch(&mut app, '=');
  let s = app.view.scale;
  ch(&mut app, ',');
  assert_eq!(app.view.scale, s.zoom_in(), "the last command again");
}

/// spec: keys.pointer-off
#[test]
fn every_action_runs_with_the_pointer_switched_off() {
  let mut app = app();
  app.apply(Command::act("keys.pointer"));
  assert!(app.settings.pointer_off);
  // a pointer gesture does nothing now
  let v = app.view;
  app.apply(Command::Pointer(ghl_ui::app::PointerCmd::Drag(egui::vec2(100.0, 0.0))));
  assert_eq!(app.view, v, "the pointer is switched off");
  // every action of the key table is reached by the palette, and runs or says why not
  for (action, later) in ACTIONS {
    if matches!(*action, "frame.quit" | "keys.pointer" | "full.toggle") {
      continue;
    }
    app.apply(Command::Key(Press::new(Key::Char('k'), Mods::CTRL)));
    let label = app.keymap.row(action).unwrap().label.clone();
    app.palette.as_mut().unwrap().text = label.clone().into();
    let rows = app.palette_rows();
    let i = rows.iter().position(|r| r.action.as_deref() == Some(action)).unwrap_or_else(|| panic!("{action} in the palette"));
    app.palette.as_mut().unwrap().selected = i;
    press(&mut app, Key::Enter);
    if later.is_some() {
      assert!(matches!(app.message, Some(Message::Refusal(Refusal::Later { .. }))), "{action} says what it waits for");
    }
    // back out of anything it opened
    for _ in 0..3 {
      app.escape();
    }
    app.focus = Focus::Universe;
  }
  // the gestures of the pointer each have a key: drag (arrows), wheel (= -), click (C), right
  // button (Ctrl+K)
  for a in ["view.pan", "view.zoom-in", "view.zoom-out", "view.cursor", "keys.palette"] {
    assert!(app.keymap.row(a).and_then(|r| r.key.clone()).is_some(), "{a} has a key");
  }
}

/// The key that opens a field is not typed into it, and the letters that name a control are not typed into the one they open.
/// spec: keys.palette
#[test]
fn the_key_that_opens_a_field_types_nothing_into_it() {
  let mut app = app();
  let typed = |a: &App| a.palette.as_ref().map(|p| p.text.text().to_string());
  ch(&mut app, 'f');
  ch(&mut app, 'f');
  assert_eq!(typed(&app).as_deref(), Some(""), "F F: the finder, empty");
  type_text(&mut app, "holder");
  assert_eq!(typed(&app).as_deref(), Some("holder"));
  press(&mut app, Key::Escape);
  // by its hint letters
  let (mut h, _rs) = harness(app);
  h.run_steps(3);
  let a = &mut h.state_mut().app;
  ch(a, 'h');
  let i = a.controls.iter().position(|c| c.label == "Find a command").expect("the palette's field");
  for c in ghl_ui::app::hint_labels(a.controls.len())[i].clone().chars() {
    ch(a, c);
  }
  assert_eq!(typed(a).as_deref(), Some(""));
}

/// Brought up by its command, the keys panel stays, and goes as it does with Alt: Esc, Alt let go of, a press beside it, its button.
/// spec: keys.help
#[test]
fn the_keys_panel_brought_up_by_its_command_goes_again() {
  let mut a = app();
  a.apply(Command::act("keys.help"));
  assert!(a.keys_panel().is_some_and(|k| k.stays) && a.switch("keys.help") == Some(true));
  press(&mut a, Key::Escape);
  assert!(a.keys_panel().is_none(), "Esc");
  a.apply(Command::act("keys.help"));
  a.apply(Command::Mods(Mods::ALT));
  a.apply(Command::Mods(Mods { shift: true, ..Mods::ALT }));
  assert!(a.keys_panel().is_some());
  a.apply(Command::Mods(Mods::NONE));
  assert!(a.keys_panel().is_none(), "Alt let go of");
  a.apply(Command::act("keys.help"));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  click_button(&mut h, "Close the keys");
  assert!(h.state().app.keys_panel().is_none(), "its button");
  apply(&mut h, Command::act("keys.help"));
  let at = h.state().app.layout.keys_panel.min - egui::vec2(12.0, 12.0);
  h.drag_at(at);
  h.run_steps(1);
  h.drop_at(at);
  h.run_steps(2);
  assert!(h.state().app.keys_panel().is_none(), "a press beside it");
}

/// A row that is pressed is the one that is taken, the first as any other; Enter takes the row in hand, but for a path or a rule typed whole; and
/// where no row is left there is nothing to take.
/// spec: file.open
/// spec: file.recent
#[test]
fn a_row_of_the_palette_is_taken_by_a_press_and_by_enter() {
  let mut a = app();
  // (a folder with this file alone in it, whatever an earlier run left beside it)
  let dir = scratch("beside.rle", GLIDER.as_bytes()).with_file_name("one file");
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).expect("a folder");
  std::fs::write(dir.join("one-pattern.rle"), GLIDER).expect("its file");
  let folder = format!("{}\\", dir.display());
  let opened = |a: &mut App| {
    wait(a, std::time::Duration::from_secs(30), |a, _| !matches!(a.message, Some(Message::Work { .. }))).expect("read");
    a.doc.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
  };
  for (text, press_it) in [("", true), ("one", true), ("", false), ("one", false)] {
    a.apply(Command::value("file.open", &ghl_ui::patterns::counter().display().to_string()));
    opened(&mut a);
    a.apply(Command::act("file.open"));
    a.palette.as_mut().unwrap().text = format!("{folder}{text}").into();
    assert_eq!(a.palette_rows().len(), 1, "guard: one file in it");
    if press_it {
      a.apply(Command::PaletteRow(0));
    } else {
      press(&mut a, Key::Enter);
    }
    assert_eq!(opened(&mut a).as_deref(), Some("one-pattern.rle"), "{text:?}, pressed: {press_it}");
  }
  // a rule: the row in hand, or the name where it is one by itself
  for (text, press_it, rule) in [("hutton32", true, "Hutton32"), ("B36/S23", false, "B36/S23")] {
    a.apply(Command::act("file.rule"));
    a.palette.as_mut().unwrap().text = text.into();
    if press_it {
      a.apply(Command::PaletteRow(0));
    } else {
      press(&mut a, Key::Enter);
    }
    assert!(!matches!(a.message, Some(Message::Refusal(_))), "{:?}", a.message);
    assert!(a.doc.rule.name().starts_with(rule), "{text}: {}", a.doc.rule.name());
  }
  // no recent pattern has these letters: nothing is opened, and Enter is not offered
  let before = a.doc.path.clone();
  a.apply(Command::act("file.recent"));
  type_text(&mut a, "zzqqxx");
  assert_eq!(a.scene().palette.unwrap().enter, None);
  press(&mut a, Key::Enter);
  assert!(a.palette.is_some() && a.message.is_none() && a.doc.path == before, "{:?}", a.message);
}

/// In the clean view the palette brings its line with it: what is typed is seen, and there for a reader of the screen.
/// spec: keys.palette
/// spec: full.clean
#[test]
fn the_palette_has_its_line_in_the_clean_view() {
  let mut a = app();
  a.apply(Command::act("full.clean"));
  a.apply(Command::act("run.goto"));
  type_text(&mut a, "65536");
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let line = h.get_by_role_and_label(egui::Role::TextInput, "The palette's line");
  assert_eq!(line.value().as_deref(), Some("65536"));
  let r = line.rect();
  assert!(r.width() > 300.0 && r.min.y >= 0.0 && r.max.y <= ghl_ui::layout::STRIP, "over the list, where the strip would be: {r:?}");
}

/// A row that cannot be taken says why in its tip, whole, where the row has cut it.
/// spec: keys.tip
#[test]
fn a_row_that_cannot_be_taken_says_why_in_its_tip() {
  let mut a = app();
  a.apply(Command::act("keys.palette"));
  type_text(&mut a, "undo");
  let why = a.palette_rows()[0].enabled.clone().expect_err("guard: nothing was done yet");
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  let label = h.state().app.palette_rows()[0].label.clone();
  h.get_by_role_and_label(egui::Role::ListBoxOption, &label).hover();
  for _ in 0..40 {
    h.step();
  }
  assert!(has(&h, &why), "{why}");
}
