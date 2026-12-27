//! The page of the keys (`own.keys`): a command's key changed, one that two want asked about, and every place that prints a key following.

use std::collections::BTreeMap;

use egui::vec2;
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    keys_page::{ClashScene, Sort},
    pages::{Field, Section, Value},
    settings_tree::Spot,
    settings_window::{Hit, Part},
    App, AppConfig, Command, Focus, PanelCmd, SettingCmd,
  },
  board::PanelId,
  keys::{Group, Key, Keymap, Mods, Place, Settles},
  settings::Settings,
};

use crate::common::{self, app, ch, e2e::*, press, press_mods, run_for, type_text};

const KEYS: Section = Section::Keys;

fn cmd(a: &mut App, c: SettingCmd) {
  a.apply(Command::Setting(c));
}

/// The place of a command on the page.
fn row(a: &App, action: &str) -> usize {
  a.keymap.rows.iter().position(|r| r.action == action).unwrap_or_else(|| panic!("{action}"))
}

fn changed(of: &[(&str, &str)]) -> BTreeMap<String, String> {
  of.iter().map(|(a, k)| (a.to_string(), k.to_string())).collect()
}

/// The app of [`app`] with a person's own keys.
fn with_keys(keys: BTreeMap<String, String>) -> App {
  let size = vec2(1920.0, 1080.0);
  App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings: Settings { keys, ..common::apart(size) }, ..Default::default() })
}

/// The page open with the command in hand, its key waited for.
fn wait_for(a: &mut App, action: &str) {
  if a.settings_window.is_none() {
    a.settings_at(KEYS);
  }
  let i = row(a, action);
  cmd(a, SettingCmd::On(KEYS, i));
  press(a, Key::Enter);
  assert!(a.settings_window.as_ref().unwrap().waiting.is_some(), "{action}: {}", a.said());
}

fn clash(a: &App) -> Option<ClashScene> {
  a.scene().settings.and_then(|s| s.clash.clone())
}

fn waits(a: &App) -> bool {
  a.settings_window.as_ref().unwrap().waiting.is_some()
}

/// The names of the commands on the page as they are shown, under their heads.
fn shown(a: &App) -> Vec<(&'static str, Vec<String>)> {
  let s = a.scene().settings.expect("the settings, drawn");
  s.page.groups.iter().map(|g| (g.name, g.rows.iter().map(|r| r.1.setting.name.clone()).collect())).collect()
}

/// spec: own.keys
#[test]
fn a_command_answers_to_the_key_it_is_given_and_every_place_that_prints_it_says_so() {
  let mut a = app();
  assert!(a.follow.is_none());
  wait_for(&mut a, "view.follow");
  let s = a.scene().settings.unwrap();
  assert_eq!((s.section, s.part, s.focused), (KEYS, Some(Part::Page), row(&a, "view.follow")));
  ch(&mut a, 'g');
  assert_eq!((waits(&a), &a.settings.keys, clash(&a)), (false, &changed(&[("view.follow", "G")]), None));
  let now = &a.page(KEYS)[row(&a, "view.follow")];
  assert_eq!((now.field.words("").as_str(), now.shipped.as_deref()), ("G", Some("W")), "with its shipped key beside it");
  press_mods(&mut a, Key::Enter, Mods::CTRL);
  assert!(a.settings_window.is_none(), "OK");
  // it does what it did, by its new key, and by the old one no more
  a.focus = Focus::Universe;
  ch(&mut a, 'w');
  assert!(a.follow.is_none());
  ch(&mut a, 'g');
  assert!(a.follow.is_some());
  // the menu, the palette, the tools, the keys held down: all of the one keymap
  a.apply(Command::act("keys.palette"));
  type_text(&mut a, "follow");
  let p = a.scene().palette.unwrap();
  assert_eq!((p.rows[0].label.as_str(), p.rows[0].key.as_deref()), ("Follow what moves", Some("G")));
  press(&mut a, Key::Escape);
  let keys = |a: &App| a.scene().keys_panel.unwrap().caps.into_iter().map(|c| (c.key, c.label)).collect::<Vec<_>>();
  a.apply(Command::Mods(Mods::ALT));
  assert!(keys(&a).contains(&("G".into(), "Follow what moves".into())) && !keys(&a).iter().any(|k| k.0 == "W"), "{:?}", keys(&a));
  a.apply(Command::Mods(Mods::NONE));
  // a key with one held, one of a group's, a named one, and none at all
  for (action, keys, is) in [
    ("run.max", vec![(Key::Char('j'), Mods::CTRL)], "Ctrl+J"),
    ("run.goto", vec![(Key::Char('o'), Mods::NONE), (Key::Char('x'), Mods::NONE)], "O X"),
    ("view.fit", vec![(Key::F(5), Mods::NONE)], "F5"),
    ("panel.close", vec![(Key::Char('p'), Mods::NONE), (Key::Char('q'), Mods::NONE)], "P Q"),
    ("view.zoom-in", vec![(Key::Char('+'), Mods::CTRL)], "Ctrl++"),
  ] {
    wait_for(&mut a, action);
    for (k, m) in keys {
      press_mods(&mut a, k, m);
    }
    assert_eq!((waits(&a), a.keymap.key(action)), (false, Some(is)), "{action}: {}", a.said());
  }
  wait_for(&mut a, "file.new");
  press(&mut a, Key::Delete);
  assert_eq!((waits(&a), a.keymap.key("file.new"), a.settings.keys.get("file.new").map(String::as_str)), (false, None, Some("")), "taken away");
  cmd(&mut a, SettingCmd::Close(true));
  assert_eq!(a.printed.of("panel.close"), Some("P Q"));
  a.focus = Focus::Panel(PanelId::Readout);
  ch(&mut a, 'p');
  assert!(a.scene().keys_panel.is_some_and(|k| k.caps.iter().any(|c| c.key == "Q" && c.label == "Close the panel")), "among the group's");
  ch(&mut a, 'q');
  assert_eq!(a.settings.board.panel(PanelId::Readout).shown, ghl_ui::board::Shown::Closed);
  // and at the next start
  let b = with_keys(common::reopened(&a.settings).keys);
  assert_eq!((b.keymap.key("view.follow"), b.keymap.key("file.new")), (Some("G"), None));
}

/// spec: own.keys
#[test]
fn a_key_another_command_has_there_is_asked_about_and_neither_changes_until_one_gives_way() {
  let mut a = app();
  wait_for(&mut a, "view.follow");
  ch(&mut a, 'c');
  let q = clash(&a).expect("asked");
  assert_eq!((q.title.as_str(), q.has.as_str(), q.wants.as_str()), ("C is taken in the viewport", "Cell cursor on or off", "Follow what moves"));
  assert_eq!(q.answers, [("Change over", Some(Settles::Over)), ("Swap the two", Some(Settles::Swap)), ("Leave it", None)]);
  assert_eq!(q.then.iter().map(|t| t.1.as_str()).collect::<String>(), "Changed over, Cell cursor on or off has no key. Swapped, it has W.");
  let as_it_was = |a: &App| (a.settings.keys.is_empty(), a.keymap.key("view.follow").map(str::to_string), a.keymap.key("view.cursor").map(str::to_string)) == (true, Some("W".into()), Some("C".into()));
  assert!(as_it_was(&a));
  // left as it is, by Esc and by its answer
  press(&mut a, Key::Escape);
  assert!(clash(&a).is_none() && as_it_was(&a) && a.settings_window.is_some());
  wait_for(&mut a, "view.follow");
  ch(&mut a, 'c');
  press(&mut a, Key::Left);
  assert_eq!(clash(&a).unwrap().on, 2, "round to the last");
  press(&mut a, Key::Enter);
  assert!(clash(&a).is_none() && as_it_was(&a));
  // the two have each other's
  wait_for(&mut a, "view.follow");
  ch(&mut a, 'c');
  press(&mut a, Key::Tab);
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.keys, changed(&[("view.follow", "C"), ("view.cursor", "W")]));
  // the shipped key of the one is the other's now: putting it back is the same question, and settled over the other has none
  press(&mut a, Key::Delete);
  let q = clash(&a).expect("asked again");
  assert_eq!((q.title.as_str(), q.has.as_str()), ("W is taken in the viewport", "Cell cursor on or off"));
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.keys, changed(&[("view.cursor", "")]));
  assert_eq!((a.keymap.key("view.follow"), a.keymap.key("view.cursor")), (Some("W"), None));
  // whose own way back is free again; and then nothing is changed
  let i = row(&a, "view.cursor");
  cmd(&mut a, SettingCmd::Set(KEYS, i, Value::Shipped));
  assert!(clash(&a).is_none() && as_it_was(&a));
  // one that is another's in another place is no question: a panel's key is not the viewport's
  wait_for(&mut a, "own.reset");
  ch(&mut a, 'c');
  assert_eq!((clash(&a), a.keymap.key("own.reset")), (None, Some("C")));
  // a key that is everywhere's is wanted from two: the one that has none to give in exchange gives none
  wait_for(&mut a, "run.goto");
  press_mods(&mut a, Key::Char('c'), Mods::CTRL);
  let q = clash(&a).expect("asked");
  assert_eq!((q.title.as_str(), q.has.as_str(), q.answers.len()), ("Ctrl+C is taken in a panel", "Copy the reading, and 1 more", 2), "{q:?}");
  assert!(q.then.iter().map(|t| t.1.as_str()).collect::<String>().starts_with("Changed over, Copy the reading and Copy have no key."), "{:?}", q.then);
  cmd(&mut a, SettingCmd::Settle(Some(Settles::Over)));
  assert_eq!((a.keymap.key("run.goto"), a.keymap.key("probe.copy"), a.keymap.key("edit.copy")), (Some("Ctrl+C"), None, None));
  // Cancel: all as the window found it
  cmd(&mut a, SettingCmd::Close(false));
  assert!(as_it_was(&a) && a.keymap.key("edit.copy") == Some("Ctrl+C") && a.printed.of("run.goto").is_none());
}

/// spec: own.keys
#[test]
fn a_key_that_is_none_to_have_is_said_so_and_still_waited_for() {
  let mut a = app();
  wait_for(&mut a, "run.play");
  let wrong = |a: &App| a.settings_window.as_ref().unwrap().waiting.as_ref().expect("still waiting").wrong.clone().unwrap_or_default();
  press_mods(&mut a, Key::F(4), Mods::ALT);
  assert_eq!(wrong(&a), "Alt+F4 is Windows' own");
  // a group's letter waits for a second key: a digit of it is a board's for good
  ch(&mut a, 'f');
  assert_eq!(a.settings_window.as_ref().unwrap().waiting.as_ref().unwrap().after, Some(Group::Visuals));
  ch(&mut a, '3');
  assert_eq!(wrong(&a), "F 3 is of Board 1 to 9, and its digits stay");
  press(&mut a, Key::Left);
  assert_eq!(wrong(&a), "\u{2190} is of Pan, and the four arrows stay");
  // the letters of what is kept take a digit: no key by themselves in the viewport, nor before another
  ch(&mut a, 'm');
  assert_eq!(wrong(&a), "M opens the keys of keeping a view");
  assert!(a.settings.keys.is_empty() && clash(&a).is_none());
  // the keys of the window itself are the row's while it waits, and one held down is pressed once
  let find = a.settings_window.as_ref().unwrap().find.clone();
  a.apply(Command::Typed(Some(ghl_ui::keys::Press { repeat: true, ..ghl_ui::keys::Press::ch('j') }), None));
  assert!(waits(&a));
  press(&mut a, Key::Escape);
  wait_for(&mut a, "view.fit");
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  assert_eq!((a.keymap.key("view.fit"), &a.settings_window.as_ref().unwrap().find), (Some("Ctrl+F"), &find), "the viewport's now, and the window's still");
  // Esc leaves it, and closes nothing
  wait_for(&mut a, "run.play");
  press(&mut a, Key::Escape);
  assert!(!waits(&a) && a.settings_window.is_some() && a.keymap.key("run.play") == Some("Space"));
  // Alt held is the beginning of a key: the panel of the keys stays away
  wait_for(&mut a, "run.play");
  a.apply(Command::Mods(Mods::ALT));
  run_for(&mut a, 0.6);
  assert!(a.scene().keys_panel.is_none());
  press_mods(&mut a, Key::Char('p'), Mods::ALT);
  a.apply(Command::Mods(Mods::NONE));
  assert_eq!(a.keymap.key("run.play"), Some("Alt+P"));
  // one whose digits or arrows are its keys has no other: it says so, and does not wait
  let i = row(&a, "vis.board");
  cmd(&mut a, SettingCmd::On(KEYS, i));
  press(&mut a, Key::Enter);
  assert!(!waits(&a));
  assert_eq!(a.page(KEYS)[i].enabled, Err("its digits stay".to_string()));
  cmd(&mut a, SettingCmd::Set(KEYS, i, Value::Key("X".into())));
  assert_eq!(a.keymap.key("vis.board"), Some("F 1\u{2013}9"));
}

/// spec: own.keys
#[test]
fn a_menus_keys_or_all_of_them_are_put_back_and_a_clash_of_that_is_asked_about() {
  let mut a = with_keys(changed(&[("view.follow", "C"), ("view.cursor", "W"), ("run.max", "J"), ("run.step", "\\")]));
  assert_eq!(a.keymap.key("view.follow"), Some("C"));
  a.settings_at(KEYS);
  let counts = |a: &App| a.scene().settings.unwrap().page.counts;
  assert_eq!(counts(&a), (a.keymap.rows.len(), 4, 0));
  // a menu's: the two of it had each other's, and have their own again
  cmd(&mut a, SettingCmd::Go(Spot::Group(KEYS, "View")));
  assert_eq!(counts(&a).1, 2);
  cmd(&mut a, SettingCmd::Back);
  assert_eq!(a.settings.keys, changed(&[("run.max", "J"), ("run.step", "\\")]));
  assert_eq!(a.keymap.key("view.cursor"), Some("C"));
  // one of the other menu: its key is another's, which a person took it for
  let i = row(&a, "run.max");
  cmd(&mut a, SettingCmd::Set(KEYS, i, Value::Shipped));
  let q = clash(&a).expect("asked");
  assert_eq!((q.title.as_str(), q.has.as_str(), q.answers.len()), ("\\ is taken", "Step one generation", 3));
  cmd(&mut a, SettingCmd::Settle(Some(Settles::Swap)));
  assert_eq!(a.settings.keys, changed(&[("run.step", "J")]));
  // all of them, and Cancel has them again
  cmd(&mut a, SettingCmd::All(true));
  assert!(a.settings.keys.is_empty() && a.keymap.key("run.step") == Some("."));
  cmd(&mut a, SettingCmd::Close(false));
  assert_eq!((a.settings.keys.len(), a.keymap.key("run.step")), (4, Some("\\")));
}

/// spec: own.keys
#[test]
fn the_commands_are_sorted_by_menu_key_or_place_and_the_arrows_follow() {
  let mut a = app();
  a.settings_at(KEYS);
  let menus: Vec<&str> = shown(&a).iter().map(|g| g.0).collect();
  assert_eq!(menus, a.menu_names(), "a menu each, in the strip's order");
  assert_eq!(shown(&a).iter().map(|g| g.1.len()).sum::<usize>(), a.keymap.rows.len());
  let on = |a: &App| {
    let w = a.settings_window.as_ref().unwrap();
    a.page(KEYS)[w.focused].name.clone()
  };
  press_mods(&mut a, Key::Tab, Mods::SHIFT);
  assert_eq!(a.settings_window.as_ref().unwrap().part, Part::Tree);
  press(&mut a, Key::Tab);
  assert_eq!((a.settings_window.as_ref().unwrap().part, on(&a)), (Part::Page, shown(&a)[0].1[0].clone()), "from the tree onto its first row");
  press(&mut a, Key::Down);
  assert_eq!(on(&a), shown(&a)[0].1[1]);
  // by the key: what is free is what is not there
  cmd(&mut a, SettingCmd::Sort(Sort::Key));
  let by = shown(&a);
  assert_eq!(by.iter().map(|g| g.0).collect::<Vec<_>>()[..4], ["By themselves", "With Shift", "With Ctrl", "With Alt"]);
  assert_eq!(by.last().unwrap().0, "Without a key");
  assert_eq!(by[0].1[..4], ["Cell cursor on or off", "Draw", "Choose the state to draw", "Name every control with a letter"], "C, D, E, H");
  // a head folded leaves its rows out of the way, there and for the arrows
  cmd(&mut a, SettingCmd::Fold(KEYS, "By themselves"));
  assert!(shown(&a)[0].1.is_empty() && a.scene().settings.unwrap().page.groups[0].count > 20);
  cmd(&mut a, SettingCmd::Fold(KEYS, "By themselves"));
  let i = row(&a, "view.cursor");
  cmd(&mut a, SettingCmd::On(KEYS, i));
  press(&mut a, Key::Down);
  assert_eq!(on(&a), "Draw", "the next as they are shown");
  cmd(&mut a, SettingCmd::Sort(Sort::Place));
  let by: Vec<&str> = shown(&a).iter().map(|g| g.0).collect();
  assert_eq!(by, ["Anywhere", "Anywhere but a text field", "The viewport", "A tool in hand", "A panel", "A visual", "The settings window", "Without a key"]);
  assert_eq!(on(&a), "Draw", "the one in hand stays in hand");
  // the order is kept while the program runs, and a menu's own page has it too
  cmd(&mut a, SettingCmd::Close(true));
  a.settings_at(KEYS);
  assert_eq!(a.scene().settings.unwrap().sort, Sort::Place);
  cmd(&mut a, SettingCmd::Go(Spot::Group(KEYS, "Run")));
  assert_eq!(shown(&a).len(), 1);
}

/// spec: own.keys
#[test]
fn a_command_is_found_by_its_name_and_by_its_key() {
  let mut a = app();
  a.settings_at(KEYS);
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  type_text(&mut a, "ctrl+k");
  let s = a.scene().settings.unwrap();
  assert_eq!(s.found, Some((1, 1)), "{:?}", s.tree.iter().map(|t| t.name).collect::<Vec<_>>());
  let hit: Vec<&str> = s.page.groups.iter().flat_map(|g| &g.rows).filter(|r| r.1.found == Some(Hit::This)).map(|r| r.1.setting.name.as_str()).collect();
  assert_eq!(hit, ["Find a command"]);
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  press_mods(&mut a, Key::Char('a'), Mods::CTRL);
  type_text(&mut a, "x");
  let s = a.scene().settings.unwrap();
  let of = |s: &ghl_ui::app::settings_window::SettingsScene, hit| s.page.groups.iter().flat_map(|g| &g.rows).filter(|r| r.1.found.is_some_and(|h| (h == Hit::Not) != hit)).map(|r| r.1.setting.name.clone()).collect::<Vec<_>>();
  assert!(of(&s, true).contains(&"Race the engines now".to_string()) || s.found.unwrap().1 > 1, "a letter alone is a key as well as a letter of a name");
}

/// Every command that may have another key has it from the next one pressed on, in its place; and every one of them says its key wherever a
/// control of the chrome does the same.
/// spec: own.keys
#[test]
fn every_key_is_a_persons_to_change() {
  let shipped = Keymap::default();
  let mut n = 0;
  for r in shipped.rows.iter().filter(|r| r.stays().is_none()) {
    let k = Keymap::with(&changed(&[(&r.action, "Ctrl+Shift+F7")])).unwrap_or_else(|(a, why)| panic!("{a}: {why}"));
    assert_eq!((k.key(&r.action), k.gave_way.len()), (Some("Ctrl+Shift+F7"), 0));
    let p = ghl_ui::keys::Press::new(Key::F(7), Mods { ctrl: true, shift: true, alt: false });
    let places: Vec<Place> = Place::ALL.into_iter().filter(|p| k.applies(k.row(&r.action).unwrap(), *p)).collect();
    assert!(!places.is_empty(), "{}", r.action);
    for at in places {
      assert!(matches!(k.lookup(p, at, None), ghl_ui::keys::Outcome::Action(h) if h.action == r.action), "{} in {at:?}", r.action);
    }
    n += 1;
  }
  assert!(n > 100, "{n}");
}

/// The page as it is drawn: a menu's commands with a key waited for and one changed.
pub fn drawn() -> App {
  let size = vec2(1440.0, 1060.0);
  let settings = Settings { keys: changed(&[("view.follow", "G")]), ..common::settings() };
  let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::preset()), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  a.settings_at(KEYS);
  for m in ["File", "Edit"] {
    cmd(&mut a, SettingCmd::Fold(KEYS, m));
  }
  wait_for(&mut a, "view.cursor");
  a
}

/// And then the question of a key that two want.
pub fn two_want_one(a: &mut App) {
  press(a, Key::Escape);
  let i = row(a, "view.follow");
  cmd(a, SettingCmd::Set(KEYS, i, Value::Shipped));
  wait_for(a, "view.follow");
  ch(a, 'c');
}

/// spec: own.keys
#[test]
fn the_page_of_the_keys_as_drawn() {
  let (mut h, rs) = harness(drawn());
  h.run_steps(4);
  snapshot(&mut h, &rs, "keys_drawn");
  two_want_one(&mut h.state_mut().app);
  assert_eq!(clash(&h.state().app).unwrap().now, "it has W");
  h.run_steps(4);
  snapshot(&mut h, &rs, "keys_two_want_one");
  // its answers are controls with their names, and a press on one is the answer
  h.get_by_label("Swap the two").click();
  h.run_steps(3);
  let a = &mut h.state_mut().app;
  assert_eq!(a.settings.keys, changed(&[("view.follow", "C"), ("view.cursor", "W")]));
  // a head is pressed, and a key: it waits
  h.get_by_label("Keys: sort by key").click();
  h.run_steps(3);
  assert_eq!(h.state().app.scene().settings.unwrap().sort, Sort::Key);
  h.get_by_label("Cell cursor on or off: its key, W").click();
  h.run_steps(3);
  assert!(waits(&h.state().app));
  assert_eq!(h.state().app.settings_window.as_ref().unwrap().focused, row(&h.state().app, "view.cursor"));
}

/// spec: own.keys
#[test]
fn the_page_of_the_keys_holds_at_every_size() {
  for (w, hh) in [(420.0, 300.0), (760.0, 360.0), (900.0, 700.0), (1080.0, 560.0), (1200.0, 900.0)] {
    let mut a = with_keys(changed(&[("view.follow", "G")]));
    a.settings_at(KEYS);
    wait_for(&mut a, "view.cursor");
    press_mods(&mut a, Key::F(4), Mods::ALT);
    a.apply(Command::Panel(PanelCmd::Button(PanelId::Settings, "undock")));
    let (mut h, rs) = harness_window(a, PanelId::Settings, vec2(w, hh));
    h.run_steps(4);
    look(&mut h, &rs, &format!("keys_{w}x{hh}"));
    let a = &mut h.state_mut().app;
    ch(a, 'g');
    h.run_steps(3);
    look(&mut h, &rs, &format!("keys_{w}x{hh}_asked"));
    // the question whole in the window, its answers in it
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(w, hh));
    for label in ["Change over", "Swap the two", "Leave it"] {
      let r = h.get_by_label(label).rect();
      assert!(window.contains_rect(r), "{w} x {hh}: {label} at {r:?}");
    }
  }
}

/// The keys of the settings' file: what they took from others is said as the program starts, and those are found without a key.
/// spec: own.keys
#[test]
fn what_a_files_keys_took_from_others_is_said() {
  let mut a = with_keys(changed(&[("view.follow", "C")]));
  assert_eq!((a.keymap.key("view.follow"), a.keymap.key("view.cursor")), (Some("C"), None));
  assert_eq!(a.said(), "Cell cursor on or off has no key: another command has it, by the settings' file.");
  a.settings_at(KEYS);
  let i = row(&a, "view.cursor");
  let s = &a.page(KEYS)[i];
  assert!(matches!(&s.field, Field::Key(k) if k.key.is_empty()));
  assert_eq!(s.shipped.as_deref(), Some("C"));
}
