//! The settings window: its tree, what finds a setting in it, the changed ones alone, the ways back, OK and Cancel; and its drawing.

use egui::vec2;
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    light::Display,
    overlays::Ov,
    pages::{Field, Section, Value},
    settings_tree::Spot,
    settings_window::Part,
    App, AppConfig, Command, Focus, PanelCmd, Request, SettingCmd,
  },
  board::{Place, Shown},
  keys::{Key, Mods},
  layout::PanelId,
  settings::Settings,
  vis::VisId,
};

use crate::common::{self, app, app_shipped, app_sized, e2e::*, press, press_mods, type_text, vis::control};

const SETTINGS: PanelId = PanelId::Settings;

fn cmd(a: &mut App, c: SettingCmd) {
  a.apply(Command::Setting(c));
}

fn shown(a: &App) -> Shown {
  a.settings.board.panel(SETTINGS).shown
}

fn at(a: &App) -> Spot {
  a.settings_window.as_ref().expect("the settings, open").at
}

fn part(a: &App) -> Part {
  a.settings_window.as_ref().expect("the settings, open").part
}

/// The name of the setting with the focus.
fn on(a: &App) -> String {
  let w = a.settings_window.as_ref().expect("the settings, open");
  a.page(w.section)[w.focused].name.clone()
}

/// The names of the tree as it is shown, each with how deep it is.
fn tree(a: &App) -> Vec<(&'static str, usize)> {
  a.scene().settings.expect("the settings, drawn").tree.iter().map(|t| (t.name, t.depth)).collect()
}

/// The window as its drawing has it: over squares.rle, on a display as the drawing's.
fn drawn() -> App {
  let size = vec2(1440.0, 1060.0);
  let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::preset()), size, engines: ghl::Config::cpu(), settings: common::settings(), ..Default::default() });
  let mut d = Display::hdr(1037.51, 280.0);
  d.full_frame = 329.2;
  d.bits = Some(10);
  a.apply(Command::Display(d));
  a.settings.light.paper = Some(240.0);
  a.settings.light.dark_states.insert("Hutton32".into(), vec![13, 14, 15, 16]);
  a
}

/// spec: own.window
#[test]
fn it_opens_over_the_universe_which_plays_on_and_a_change_is_in_force_at_once() {
  let mut a = app();
  a.apply(Command::act("run.play"));
  press_mods(&mut a, Key::Char(','), Mods::CTRL);
  assert_eq!((shown(&a), a.focus, at(&a)), (Shown::Open, Focus::Panel(SETTINGS), Spot::Page(Section::Light)));
  let r = a.layout.panel(SETTINGS).unwrap().rect;
  assert!((r.center().x - 960.0).abs() < 1.0 && r.width() == 1280.0, "in the middle of the window, as large as its drawing: {r:?}");
  let g = a.session.status().generation;
  common::wait(&mut a, std::time::Duration::from_secs(20), |a, _| a.session.status().generation > g).expect("the universe plays on beneath it");
  // the four groups of all of them, and theirs under those that are open
  let top: Vec<&str> = tree(&a).iter().filter(|t| t.1 == 0).map(|t| t.0).collect();
  assert_eq!(top, ["The program", "Panels", "Visuals", "Overlays"]);
  assert!(tree(&a).contains(&("Light", 1)) && tree(&a).contains(&("What changed", 2)), "{:?}", tree(&a));
  // a change: in force with the next frame, and its shipped value beside it
  cmd(&mut a, SettingCmd::Set(Section::Scale, 0, Value::Bool(false)));
  assert!(!a.settings.scale.grid);
  assert_eq!(a.page(Section::Scale)[0].shipped.as_deref(), Some("on"));
  assert_eq!(a.scene().settings.unwrap().made, 1, "said at its foot");
  // from the palette and the menu by the same row; open already, it comes forward as it is
  a.focus = Focus::Universe;
  a.apply(Command::act("own.window"));
  assert_eq!((a.focus, shown(&a)), (Focus::Panel(SETTINGS), Shown::Open));
  assert!(a.menu_names().contains(&"Window") && a.keymap.row("own.window").is_some_and(|r| r.menu() == "Window"));
  // a panel like any other: moved by its head, made as large as the window, away to a window of its own, its board without a lamp for it
  for (w, s) in [("max", Shown::Max), ("max", Shown::Open), ("min", Shown::Min), ("min", Shown::Open), ("undock", Shown::Undocked), ("undock", Shown::Open)] {
    a.apply(Command::Panel(PanelCmd::Button(SETTINGS, w)));
    assert_eq!(shown(&a), s, "{w}");
    assert!(a.settings_window.is_some(), "{w}: its page as it was");
  }
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "close")));
  assert!(a.settings_window.is_none() && !a.layout.closed().any(|p| p == SETTINGS));
  assert!(!a.settings.scale.grid, "its own close button keeps what was changed");
}

/// A board kept with the window open opens with it, at a page.
/// spec: own.window
#[test]
fn a_board_kept_with_the_window_open_has_its_page() {
  let mut a = app();
  a.settings_at(Section::Scale);
  let kept = common::reopened(&a.settings);
  let mut b = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), settings: kept, ..Default::default() });
  b.tick(0.1);
  assert_eq!((shown(&b), at(&b)), (Shown::Open, Spot::Page(Section::Light)));
  assert!(b.scene().settings.is_some());
}

/// spec: own.find
#[test]
fn a_setting_is_found_by_its_name_and_the_words_change_nothing() {
  let mut a = app();
  let was = a.settings.clone();
  a.settings_at(Section::Scale);
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  assert_eq!((part(&a), a.place()), (Part::Find, ghl_ui::keys::Place::Text));
  type_text(&mut a, "glow");
  // only the groups that hold one are left, all open, each with its count
  let s = a.scene().settings.unwrap();
  let rows: Vec<(&str, usize)> = s.tree.iter().map(|t| (t.name, if let ghl_ui::app::settings_window::RowEnd::Found(n) = t.end { n } else { 0 })).collect();
  assert_eq!(rows[..4], [("The program", 4), ("Light", 1), ("What changed", 1), ("Keys", 2)], "{rows:?}");
  assert!(rows.contains(&("Look and dressing", 1)) && rows.contains(&("Its light", 1)), "{rows:?}");
  assert!(rows.contains(&("Visuals", 1)) && rows.contains(&("Network", 1)) && rows.contains(&("Colours", 1)), "as deep as the settings go: {rows:?}");
  let n = s.found.unwrap().1;
  assert_eq!((s.found, on(&a).as_str()), (Some((1, n)), "Which states glow"), "the first of them shown at once");
  // on its page: the words lit, the others there and dimmed
  let of = |a: &App| {
    let s = a.scene().settings.unwrap();
    let rows: Vec<_> = s.page.groups.iter().flat_map(|g| &g.rows).map(|(_, r)| (r.setting.name.clone(), r.found, r.lit.clone())).collect();
    rows
  };
  use ghl_ui::app::settings_window::Hit;
  let page = of(&a);
  assert_eq!(page.len(), 5, "{page:?}");
  assert_eq!((page[2].1, page[2].2.as_slice(), page[0].1), (Some(Hit::This), std::slice::from_ref(&(13..17)), Some(Hit::Not)), "{page:?}");
  // Enter to the next in the tree's order, Shift+Enter back, round and round
  let mut seen = vec![on(&a)];
  for _ in 1..n {
    press(&mut a, Key::Enter);
    seen.push(on(&a));
  }
  assert!(seen.iter().any(|s| s == "Glow"), "{seen:?}");
  assert_eq!(seen.last().map(String::as_str), Some("The wires that glow"), "{seen:?}");
  assert_eq!(at(&a), Spot::Group(Section::Panel(PanelId::Vis(VisId::Network)), "Colours"));
  press(&mut a, Key::Enter);
  assert_eq!(on(&a), seen[0]);
  press_mods(&mut a, Key::Enter, Mods::SHIFT);
  assert_eq!(on(&a), *seen.last().unwrap());
  // words nothing holds: said so, the tree empty
  type_text(&mut a, "worm");
  let s = a.scene().settings.unwrap();
  assert_eq!((s.found, s.tree.len()), (Some((0, 0)), 0));
  let (mut h, _) = harness(a);
  h.run_steps(3);
  assert!(has(&h, "No setting has \u{201c}glowworm\u{201d} in its name. Esc takes the words away"));
  // Esc clears the field: the page it led to stays; and nothing was changed
  let a = &mut h.state_mut().app;
  press(a, Key::Escape);
  assert!(a.settings_window.as_ref().unwrap().find.is_empty());
  assert!(tree(a).len() > 10);
  let mut now = a.settings.clone();
  now.take_declared(&was);
  assert!(a.settings == now, "finding changes nothing");
}

/// spec: own.changed
#[test]
fn the_changed_ones_alone_each_with_its_shipped_value() {
  let mut a = app();
  a.settings.scale.icons = !a.settings.scale.icons;
  a.settings.light.mean = 400.0;
  a.settings.vis.set(VisId::Word, &ghl_ui::vis_set::NEXT, 0);
  a.settings_at(Section::Light);
  let s = a.scene().settings.unwrap();
  assert_eq!(s.changed, 3);
  cmd(&mut a, SettingCmd::Only(true));
  let names: Vec<&str> = tree(&a).iter().map(|t| t.0).collect();
  assert_eq!(names, ["The program", "Light", "The display", "Scale", "Visuals", "The rule as a circuit", "Word", "What it shows"]);
  let page = |a: &App| a.scene().settings.unwrap().page.groups.iter().flat_map(|g| &g.rows).map(|(_, r)| (r.setting.name.clone(), r.setting.shipped.clone())).collect::<Vec<_>>();
  assert_eq!(page(&a), [("Mean limit".to_string(), Some("250 nits".to_string()))]);
  // the keys go to it alone, and its way back takes it off the list, the page on to what is left
  assert_eq!(on(&a), "Mean limit");
  press(&mut a, Key::Delete);
  assert_eq!(a.settings.light.mean, Settings::default().light.mean);
  cmd(&mut a, SettingCmd::Go(Spot::Page(Section::Scale)));
  assert_eq!(page(&a).len(), 1);
  // the rest back
  cmd(&mut a, SettingCmd::Only(false));
  assert_eq!((page(&a).len(), a.scene().settings.unwrap().changed), (3, 2));
}

/// spec: own.tree
#[test]
fn the_keys_walk_the_tree_to_its_depth_and_into_a_page() {
  let mut a = app();
  a.settings_at(Section::Light);
  press_mods(&mut a, Key::Tab, Mods::SHIFT);
  assert_eq!(part(&a), Part::Tree);
  press(&mut a, Key::Down);
  assert_eq!(at(&a), Spot::Group(Section::Light, "The display"), "the page is the group the keys are on");
  press(&mut a, Key::Left);
  assert_eq!(at(&a), Spot::Page(Section::Light), "Left: the group it is in");
  press(&mut a, Key::Left);
  assert!(!tree(&a).contains(&("The display", 2)), "and that one closed");
  press(&mut a, Key::Left);
  assert_eq!(at(&a), Spot::Head("The program"));
  press(&mut a, Key::End);
  assert_eq!(at(&a), Spot::Page(Section::Overlays));
  // a letter to the next that begins with it, round
  press(&mut a, Key::Char('v'));
  assert_eq!(at(&a), Spot::Head("View"));
  press(&mut a, Key::Char('v'));
  assert_eq!(at(&a), Spot::Page(Section::Visuals));
  // Right opens, then goes in, four levels down
  for _ in 0..2 {
    press(&mut a, Key::Right);
  }
  assert_eq!(at(&a), Spot::Head("The rule as a circuit"));
  for _ in 0..2 {
    press(&mut a, Key::Right);
  }
  let first = at(&a);
  assert!(matches!(first, Spot::Page(Section::Panel(PanelId::Vis(_)))), "{first:?}");
  for _ in 0..2 {
    press(&mut a, Key::Right);
  }
  assert!(matches!(at(&a), Spot::Group(Section::Panel(PanelId::Vis(_)), _)), "{:?}", at(&a));
  // Enter into the page at its first setting, Shift+Tab back to the tree, Tab in again
  press(&mut a, Key::Enter);
  let w = a.settings_window.clone().unwrap();
  assert_eq!((w.part, Some(&w.focused)), (Part::Page, a.settings_rows().first()));
  press_mods(&mut a, Key::Tab, Mods::SHIFT);
  press(&mut a, Key::Home);
  assert_eq!((part(&a), at(&a)), (Part::Tree, Spot::Head("The program")));
  press(&mut a, Key::Tab);
  assert_eq!(part(&a), Part::Page);
  // a place without settings: its groups are gone through, and into
  press(&mut a, Key::Down);
  press(&mut a, Key::Enter);
  assert_eq!(at(&a), Spot::Head("View"));
  // every place of it can be come to by the arrows alone
  press_mods(&mut a, Key::Tab, Mods::SHIFT);
  press(&mut a, Key::Home);
  let all = a.settings_tree().nodes;
  let mut seen = vec![at(&a)];
  for _ in 0..3 * all.len() {
    press(&mut a, Key::Right);
    if seen.last() == Some(&at(&a)) {
      press(&mut a, Key::Down);
    }
    if seen.last() != Some(&at(&a)) {
      seen.push(at(&a));
    }
  }
  assert_eq!(seen.len(), all.len(), "each once, in the tree's order");
  assert!(seen.iter().zip(&all).all(|(a, b)| *a == b.spot));
  // Tab past the page: on to the next region, and the window stays
  a.settings_at(Section::Light);
  press(&mut a, Key::Tab);
  assert!(a.focus != Focus::Panel(SETTINGS) && a.settings_window.is_some());
}

/// spec: own.ok
#[test]
fn ok_keeps_what_was_changed_and_the_file_has_it() {
  let mut a = app();
  a.focus = Focus::Panel(PanelId::Readout);
  a.settings_at(Section::Light);
  press(&mut a, Key::End);
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  cmd(&mut a, SettingCmd::Set(Section::Light, 4, Value::Num(400.0)));
  // wherever in the window the keys are, in its field too
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  type_text(&mut a, "x");
  press_mods(&mut a, Key::Enter, Mods::CTRL);
  assert_eq!((shown(&a), a.settings_window.is_none(), a.settings.light.mean), (Shown::Closed, true, 400.0));
  assert_eq!(a.focus, Focus::Panel(PanelId::Readout), "what had the keys has them again");
  assert_eq!(common::reopened(&a.settings).light.mean, 400.0);
  // by its button
  a.settings_at(Section::Light);
  let (mut h, _) = harness(a);
  h.run_steps(3);
  click_button(&mut h, "OK: close the settings and keep what was changed");
  assert!(h.state().app.settings_window.is_none() && h.state().app.settings.light.mean == 400.0);
}

/// spec: own.cancel
#[test]
fn cancel_takes_back_every_change_since_it_opened_and_nothing_else() {
  let mut a = app();
  a.settings.light.fall = 0.5;
  a.settings.vis.set(VisId::Word, &ghl_ui::vis_set::NEXT, 0);
  let was = a.settings.clone();
  a.settings_at(Section::Light);
  let limit = |a: &App| a.session.with(|u| u.config().host_memory_limit);
  let memory = limit(&a);
  // changed here; the shipped value put back; changed and set back by hand; and one by its key while the window is open
  cmd(&mut a, SettingCmd::Set(Section::Light, 4, Value::Num(500.0)));
  cmd(&mut a, SettingCmd::Set(Section::Light, 6, Value::Shipped));
  assert!(a.settings.light.fall != 0.5);
  cmd(&mut a, SettingCmd::Set(Section::Scale, 1, Value::Bool(!was.scale.icons)));
  cmd(&mut a, SettingCmd::Set(Section::Scale, 1, Value::Bool(was.scale.icons)));
  cmd(&mut a, SettingCmd::Set(Section::Engines, 1, Value::Index(0)));
  cmd(&mut a, SettingCmd::Set(Section::Overlay(Ov::Tiles), 1, Value::Num(0.6)));
  assert_eq!((a.scene().settings.unwrap().made, limit(&a)), (4, 512 << 20), "one set back by hand is none");
  // the board, and what else the window does not show, is as it is now
  a.settings.board.panel_mut(PanelId::Dial).place.dx += 40.0;
  let board = a.settings.board.panel(PanelId::Dial).place;
  // Esc: of words in the field, those first; then all of it
  press_mods(&mut a, Key::Char('f'), Mods::CTRL);
  type_text(&mut a, "mean");
  press(&mut a, Key::Escape);
  assert!(a.settings_window.is_some() && a.settings.light.mean == 500.0);
  press(&mut a, Key::Escape);
  assert!(a.settings_window.is_none() && shown(&a) == Shown::Closed);
  assert_eq!((&a.settings.light, &a.settings.scale, &a.settings.engines, &a.settings.vis), (&was.light, &was.scale, &was.engines, &was.vis));
  assert_eq!((limit(&a), a.settings.overlays.style(Ov::Tiles)), (memory, was.overlays.style(Ov::Tiles)), "in force, as each is");
  assert_eq!(a.settings.board.panel(PanelId::Dial).place, board);
  // by its button
  a.settings_at(Section::Light);
  let (mut h, _) = harness(a);
  apply(&mut h, Command::Setting(SettingCmd::Set(Section::Light, 4, Value::Num(500.0))));
  h.run_steps(3);
  click_button(&mut h, "Cancel: take back what was changed since the settings opened");
  assert_eq!(h.state().app.settings.light, was.light);
}

/// spec: own.reset
#[test]
fn one_setting_a_page_of_them_or_all_are_put_back_as_shipped() {
  let mut a = app();
  a.apply(Command::Display(Display::hdr(1037.0, 280.0)));
  // of every section, each setting that can be changed: changed it is said so, and put back it is as it was shipped
  for s in Section::all() {
    let page = a.page(s);
    for (i, st) in page.iter().enumerate().filter(|(_, st)| st.enabled.is_ok()) {
      let v = match &st.field {
        Field::Switch(b) => Value::Bool(!b),
        Field::Number { value, min, max, .. } => Value::Num(if (max - value).abs() > (value - min).abs() { *max } else { *min }),
        Field::Choice { index, options } if options.len() > 1 => Value::Index((index + 1) % options.len()),
        Field::States(_) => Value::Toggle(1),
        _ => continue,
      };
      if s == Section::Light && st.name == "Test card" {
        continue; // (the test card is no setting that is kept)
      }
      a.set(s, i, v);
      let now = a.page(s)[i].clone();
      assert!(now.shipped.is_some(), "{s:?}: {} is changed: {:?}", st.name, now.field);
      a.set(s, i, Value::Shipped);
      let back = a.page(s)[i].clone();
      assert!(back.shipped.is_none() && back.field == st.field, "{s:?}: {}: {:?}, as shipped {:?}", st.name, back.field, st.field);
    }
  }
  assert_eq!(a.scene().settings, None);
  // a page of them, and a group of one
  a.settings_at(Section::Light);
  assert_eq!(a.page(Section::Light)[9].name, "Keep large areas from flashing", "guard");
  for (i, v) in [(2, Value::Num(200.0)), (4, Value::Num(500.0)), (9, Value::Bool(false))] {
    cmd(&mut a, SettingCmd::Set(Section::Light, i, v));
  }
  cmd(&mut a, SettingCmd::Go(Spot::Group(Section::Light, "The display")));
  cmd(&mut a, SettingCmd::Back);
  assert_eq!((a.settings.light.paper, a.settings.light.mean, a.settings.light.flash_guard), (None, 250.0, false), "the group's alone");
  cmd(&mut a, SettingCmd::Go(Spot::Page(Section::Light)));
  cmd(&mut a, SettingCmd::Back);
  assert_eq!(a.settings.light, Settings::default().light);
  // the screensaver's list with its section
  let add = a.page(Section::Screen).iter().position(|s| s.name == "Add the open pattern").expect("a button for one more");
  cmd(&mut a, SettingCmd::Set(Section::Screen, add, Value::Press));
  assert!(!a.settings.screen.playlist.is_empty());
  cmd(&mut a, SettingCmd::Section(Section::Screen));
  cmd(&mut a, SettingCmd::Back);
  assert_eq!(a.settings.screen, Settings::default().screen);
  // all of them, once it is asked: No leaves them, Yes puts every one back, and Cancel still takes that back
  a.settings.scale.grid = false;
  a.settings.vis.set(VisId::Word, &ghl_ui::vis_set::NEXT, 0);
  cmd(&mut a, SettingCmd::Close(true));
  a.settings_at(Section::Scale);
  cmd(&mut a, SettingCmd::AskAll);
  press(&mut a, Key::Escape);
  assert!(a.settings_window.is_some() && !a.settings.scale.grid);
  cmd(&mut a, SettingCmd::AskAll);
  press(&mut a, Key::Enter);
  let mut now = a.settings.clone();
  let shipped = Settings::default();
  now.take_declared(&shipped);
  assert!(a.settings == now, "every setting there is");
  assert_eq!(a.scene().settings.unwrap().changed, 0);
  cmd(&mut a, SettingCmd::Close(false));
  assert!(!a.settings.scale.grid);
}

/// What is typed into a figure or a text: the caret goes where it is put, Enter or a press elsewhere takes it, Esc does not.
/// spec: own.window
#[test]
fn figures_and_words_are_typed_with_the_caret_and_the_clipboard() {
  let mut a = app();
  a.settings_at(Section::Light);
  cmd(&mut a, SettingCmd::Type(Section::Light, 4));
  type_text(&mut a, "4x7y5");
  assert_eq!(a.settings_window.as_ref().unwrap().typing.as_ref().unwrap().text(), "475", "a figure's characters alone");
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.light.mean, 475.0);
  // more than it can be: the most there is
  press(&mut a, Key::Enter);
  type_text(&mut a, "99999");
  press(&mut a, Key::Down);
  assert_eq!(a.settings.light.mean, 475.0, "Up and Down are the field's while it is typed into");
  press(&mut a, Key::Tab);
  assert_eq!(a.settings.light.mean, 1000.0);
  a.settings_at(Section::Light);
  cmd(&mut a, SettingCmd::Type(Section::Light, 4));
  type_text(&mut a, "300");
  press(&mut a, Key::Escape);
  assert!(a.settings.light.mean == 1000.0 && a.settings_window.is_some());
  // a text: edited where the caret is, copied, cut and pasted
  cmd(&mut a, SettingCmd::Section(Section::Screen));
  let row = a.page(Section::Screen).iter().position(|s| s.name == "1: speed").unwrap();
  cmd(&mut a, SettingCmd::Type(Section::Screen, row));
  type_text(&mut a, "2^10");
  press(&mut a, Key::Home);
  press(&mut a, Key::Delete);
  type_text(&mut a, "4");
  press_mods(&mut a, Key::End, Mods::SHIFT);
  press_mods(&mut a, Key::Char('c'), Mods::CTRL);
  assert_eq!(a.requests.last(), Some(&Request::Copy("^10".into())));
  press_mods(&mut a, Key::Char('v'), Mods::CTRL);
  assert_eq!(a.requests.last(), Some(&Request::Paste));
  a.apply(Command::Paste("^12\r\n".into()));
  cmd(&mut a, SettingCmd::Leave);
  assert_eq!(a.settings.screen.playlist[0].speed, "4^12", "a press beside it takes it");
  // and one in the field a key goes to elsewhere: the universe clicked
  cmd(&mut a, SettingCmd::Type(Section::Screen, row));
  type_text(&mut a, "!");
  a.focus = Focus::Universe;
  a.tick(a.now + 0.02);
  assert_eq!((a.settings.screen.playlist[0].speed.as_str(), a.settings_window.as_ref().unwrap().typing.is_none()), ("4^12!", true));
}

/// What is typed into a field and cannot be taken for what it is asks says so under it, as it is typed and for as long as it stands there: a pattern
/// that is no file, a soup that is none, a speed, a visual, a figure; Enter takes no such figure, and Esc leaves it.
/// spec: own.window, full.playlist
#[test]
fn a_field_says_under_it_what_is_wrong_with_its_words() {
  let mut a = app_sized(1920.0, 1080.0);
  a.settings_at(Section::Screen);
  let row = |a: &App, name: &str| a.page(Section::Screen).iter().position(|s| s.name == name).unwrap_or_else(|| panic!("the setting {name}"));
  let wrong = |a: &mut App, i: usize| {
    // (a file is looked for beside the window's thread)
    common::wait(a, std::time::Duration::from_secs(20), |a, _| a.playlist_ready()).expect("looked for");
    let s = a.scene().settings.expect("the window");
    s.page.groups.iter().flat_map(|g| &g.rows).find(|r| r.0 == i).expect("the row").1.wrong.clone()
  };
  let typed = |a: &mut App, i: usize, t: &str| {
    cmd(a, SettingCmd::Type(Section::Screen, i));
    press_mods(a, Key::Char('a'), Mods::CTRL);
    if t.is_empty() {
      press(a, Key::Delete);
    } else {
      type_text(a, t);
    }
  };
  let squares = ghl_ui::patterns::preset().display().to_string();
  for (name, text, why) in [
    ("1: pattern", "16x16 movi", Some("no such file in the library's folders")),
    ("1: pattern", squares.as_str(), None),
    ("1: pattern", "soup 5x", Some("no count was given")),
    ("1: pattern", "soup 512 B3/S23 7", None),
    ("1: pattern", "", None),
    ("1: speed", "4,09x", Some("4,09x")),
    ("1: speed", "3 a frame", Some("3 is not a power of two")),
    ("1: speed", "2^10 a frame", None),
    ("1: speed", "16 ticks", None),
    ("1: speed", "max", None),
    ("1: speed", "1/4", None),
    ("1: visuals", "holder, gaet", Some("gaet")),
    ("1: visuals", "holder", None),
  ] {
    let i = row(&a, name);
    typed(&mut a, i, text);
    let says = |w: Option<String>| match why {
      Some(y) => assert!(w.as_ref().is_some_and(|w| w.contains(y)), "{name}, {text}: {w:?}"),
      None => assert_eq!(w, None, "{name}, {text}"),
    };
    says(wrong(&mut a, i));
    press(&mut a, Key::Enter);
    assert!(a.settings_window.as_ref().unwrap().typing.is_none(), "words are kept as they were typed");
    says(wrong(&mut a, i));
  }
  // a figure
  let i = row(&a, "1: minutes");
  let was = a.settings.screen.entries()[0].minutes;
  typed(&mut a, i, "4.5.6");
  assert!(wrong(&mut a, i).is_some_and(|w| w.starts_with("no number; 1 to 240")), "{:?}", wrong(&mut a, i));
  press(&mut a, Key::Enter);
  assert!(a.settings_window.as_ref().unwrap().typing.is_some(), "not taken, and typed on");
  press(&mut a, Key::Escape);
  assert!(wrong(&mut a, i).is_none() && a.settings.screen.entries()[0].minutes == was, "left as it was");
  // drawn: the field with its warning's line, the sentence under it, the rows under that lower by as much
  let i = row(&a, "1: speed");
  let place = |h: &egui_kittest::Harness<'static, World>, name: &str| h.state().app.controls.iter().find(|c| c.label == name).expect("in view").rect;
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let (speed, view) = (place(&h, "1: speed"), place(&h, "1: visuals"));
  apply(&mut h, Command::Setting(SettingCmd::Set(Section::Screen, i, Value::Text("4,09x".into()))));
  h.run_steps(3);
  assert_eq!(place(&h, "1: speed").size(), speed.size());
  let speed = place(&h, "1: speed");
  assert!(place(&h, "1: visuals").min.y >= view.min.y, "nothing under it is covered");
  let said: Vec<_> = h.query_all_by_label_contains("4,09x").map(|n| n.rect()).collect();
  assert!(said.iter().any(|r| r.min.y >= speed.max.y && r.min.y < speed.max.y + 12.0), "right under the field {speed:?}: {said:?}");
  snapshot_panel(&mut h, &rs, SETTINGS, "settings_wrong", true);
}

/// Opened in a small window a page begins at its beginning, and stays there as the window is made larger.
/// spec: own.window
#[test]
fn a_page_begins_at_its_beginning_in_a_small_window_too() {
  let mut a = app_sized(1920.0, 1080.0);
  a.apply(Command::Display(Display::hdr(1037.51, 280.0)));
  a.settings_at(Section::Light);
  let of = |w: f32, h: f32| Place::of(egui::Rect::from_min_size(egui::pos2(200.0, 100.0), vec2(w, h)), vec2(1920.0, 1080.0));
  a.settings.board.panel_mut(SETTINGS).place = of(420.0, 300.0);
  a.relayout();
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  for (w, hh) in [(420.0, 300.0), (700.0, 420.0), (1100.0, 700.0)] {
    h.state_mut().app.settings.board.panel_mut(SETTINGS).place = of(w, hh);
    h.state_mut().app.relayout();
    h.state_mut().app.chrome_dirty = true;
    h.run_steps(4);
    let note = h.query_all_by_label_contains("This display").map(|n| n.rect()).next();
    let panel = h.state().app.layout.panel(SETTINGS).unwrap().rect;
    // (under the panel's head and the page's own; scrolled, it would lie higher)
    assert!(note.is_some_and(|r| (r.min.y - panel.min.y - 119.0).abs() < 2.0), "{w} by {hh}: what stands first is in view: {note:?} in {panel:?}");
  }
}

/// spec: own.window
/// spec: light.paper
#[test]
fn a_figure_left_as_it_was_is_not_set_and_its_steps_go_on_from_what_is_typed() {
  let mut a = app();
  let mut d = Display::hdr(1037.0, 280.0);
  d.bits = Some(10);
  a.apply(Command::Display(d));
  a.settings_at(Section::Light);
  let row = |a: &App, name: &str| a.page(Section::Light).iter().position(|s| s.name == name).unwrap();
  // paper white follows Windows' own as shipped: its figure pressed and left alone, it still does
  let paper = row(&a, "Paper white");
  cmd(&mut a, SettingCmd::Type(Section::Light, paper));
  press(&mut a, Key::Enter);
  assert_eq!((a.settings.light.paper, a.paper()), (None, 280.0));
  cmd(&mut a, SettingCmd::Type(Section::Light, paper));
  type_text(&mut a, "240");
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.light.paper, Some(240.0));
  // the small steps beside a figure that is typed into go on from what is typed
  let mean = row(&a, "Mean limit");
  cmd(&mut a, SettingCmd::Type(Section::Light, mean));
  type_text(&mut a, "475");
  cmd(&mut a, SettingCmd::Nudge(Section::Light, mean, true));
  assert_eq!(a.settings.light.mean, 525.0);
  cmd(&mut a, SettingCmd::Nudge(Section::Light, mean, false));
  assert_eq!(a.settings.light.mean, 475.0);
}

/// HDR output feeds what needs it by a wire under the page, on the board and in a window of the settings' own. While it is on, light runs along that: out of the switch's hole, along the wire and into every
/// branch as it comes to it, down the holes at their ends; and it stops a while after a person last did something. Off, the wire is dead, and so is all
/// that hangs on it.
/// spec: own.needs
#[test]
fn light_runs_along_the_wires_between_settings_from_hole_to_hole_and_comes_to_rest() {
  light_runs(false);
  light_runs(true);
}

fn light_runs(own: bool) {
  let mut a = app_sized(1440.0, 1060.0);
  a.apply(Command::Display(Display::hdr(1037.0, 280.0)));
  a.settings_at(Section::Light);
  // (a person's hand)
  cmd(&mut a, SettingCmd::Leave);
  let (mut h, rs) = if own {
    a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "undock")));
    a.apply(Command::Panel(PanelCmd::Focus(SETTINGS)));
    harness_window(a, SETTINGS, vec2(1280.0, 992.0))
  } else {
    harness(a)
  };
  h.run_steps(3);
  // (its own pixels, with no light on them: the app's clock past the end of it)
  let brightness = |img: &image::RgbaImage, d: &controls::wire::Dash| {
    let (x, y) = ((d.a.x + d.b.x) / 2.0, (d.a.y + d.b.y) / 2.0);
    (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))).map(|(i, j)| img.get_pixel((x + i as f32).floor() as u32, (y + j as f32).floor() as u32).0[0] as i32).max().unwrap()
  };
  let feed = h.state().wires.clone();
  assert!(feed.dashes.len() > 60, "guard: a wire to three settings: {}", feed.dashes.len());
  let mut shots = Vec::new();
  let from = h.state().app.now;
  let shot = |h: &mut egui_kittest::Harness<'static, World>| {
    prepare(h, &rs);
    h.render().expect("the window rendered")
  };
  for _ in 0..16 {
    shots.push((h.state().app.now - from, shot(&mut h)));
    h.run_steps(12);
  }
  h.state_mut().app.page_wired(own.then_some(SETTINGS), false);
  let still = shot(&mut h);
  h.state_mut().app.page_wired(own.then_some(SETTINGS), true);
  let mut reached = 0.0f32;
  for (t, img) in &shots {
    let lit: Vec<f32> = feed.dashes.iter().filter(|d| brightness(img, d) > brightness(&still, d) + 14).map(|d| d.at).collect();
    let should = |d: f32| controls::wire::pulse(d, *t as f32);
    // (a pulse goes some two points a pass; what it leaves or comes to is as good as dark)
    for d in &feed.dashes {
      let now = should(d.at);
      assert!(now > 0.0 || !lit.contains(&d.at), "at {t:.2} s light on {d:?}, where it has not come to or is over");
      assert!(now < 0.6 || lit.contains(&d.at), "at {t:.2} s no light on {d:?}, where the pulse is");
    }
    reached = lit.iter().copied().fold(reached, f32::max);
    if *t as f32 >= controls::wire::lasts(feed.whole) {
      assert!(lit.is_empty(), "over: {lit:?}");
      break;
    }
  }
  assert!(reached > feed.whole - 20.0, "it went all the way: {reached} of {}", feed.whole);
  // it goes on for a while after a person last did something, and no longer
  let a = &mut h.state_mut().app;
  a.apply(Command::act("probe.log"));
  let moving = |a: &mut App, on: f64| {
    let t = a.now + on;
    a.tick(t);
    let (f, st) = a.frame();
    a.dynamic(&f, &st).pulse.is_some()
  };
  assert!(moving(a, 0.02) && moving(a, 11.0) && !moving(a, 1.5), "twelve seconds of it");
  // off: nothing carries
  let row = a.page(Section::Light).iter().position(|s| s.name == "HDR output").unwrap();
  cmd(a, SettingCmd::Set(Section::Light, row, Value::Bool(false)));
  let off: Vec<String> = a.page(Section::Light).iter().filter(|s| s.enabled.is_err()).map(|s| s.name.clone()).collect();
  assert_eq!(off, ["Paper white", "Peak", "Light what changed"]);
  h.run_steps(3);
  assert!(h.state().wires.dashes.is_empty(), "its wire carries nothing");
}

/// The settings in a window of their own: what hangs from a control is in that window, however large the main one is.
/// spec: own.window
/// spec: frame.panel-undock
#[test]
fn a_choices_list_and_the_question_lie_in_the_window_the_settings_are_in() {
  for size in [vec2(780.0, 420.0), vec2(1280.0, 700.0)] {
    let mut a = app_sized(2560.0, 1440.0);
    a.settings.theme.halo = !a.settings.theme.halo;
    a.settings_at(Section::Screen);
    let row = a.page(Section::Screen).iter().position(|s| s.name == "1: view").unwrap();
    cmd(&mut a, SettingCmd::List(Section::Screen, row));
    let (mut h, _rs) = harness_window(a, SETTINGS, size);
    h.run_steps(4);
    let own = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let list: Vec<egui::Rect> = h.state().app.controls.iter().filter(|c| c.label.starts_with("1: view: ")).map(|c| c.rect).collect();
    assert!(list.len() >= 2 && list.iter().all(|r| own.contains_rect(*r)), "{size:?}: {list:?}");
    h.state_mut().app.apply(Command::Setting(SettingCmd::AskAll));
    h.run_steps(3);
    let asked: Vec<egui::Rect> = h.state().app.controls.iter().filter(|c| c.label.starts_with("Yes: ") || c.label.starts_with("No: ")).map(|c| c.rect).collect();
    assert!(asked.len() == 2 && asked.iter().all(|r| own.contains_rect(*r)), "{size:?}: {asked:?}");
  }
}

/// spec: own.window
#[test]
fn a_choice_of_many_opens_its_list_which_the_letters_narrow() {
  let mut a = app();
  let s = Section::Overlay(Ov::Tiles);
  a.settings_at(s);
  let row = a.page(s).iter().position(|s| s.name == "Drawn up to").unwrap();
  while a.settings_window.as_ref().unwrap().focused != row {
    press(&mut a, Key::Down);
  }
  let index = |a: &App| if let Field::Choice { index, .. } = a.page(s)[row].field { index } else { panic!("a choice") };
  let was = index(&a);
  press(&mut a, Key::Enter);
  let list = |a: &App| a.scene().settings.unwrap().list.clone();
  assert_eq!(list(&a).unwrap().0.on, was);
  press(&mut a, Key::Down);
  press(&mut a, Key::Enter);
  assert_eq!((index(&a), list(&a).is_none()), (was + 1, true));
  press(&mut a, Key::Space);
  type_text(&mut a, "pixels");
  let (l, left) = list(&a).unwrap();
  assert!(!left.is_empty() && left.len() < 10 && left.contains(&l.on), "{left:?}");
  press(&mut a, Key::Escape);
  assert_eq!((index(&a), list(&a).is_none()), (was + 1, true), "Esc takes nothing");
  // by the pointer: a press on it opens it, one on a row takes that, one beside it closes it
  let name = "Drawn up to";
  let (mut h, _) = harness(a);
  h.run_steps(3);
  let combo = |h: &mut egui_kittest::Harness<'static, World>| {
    use egui_kittest::kittest::Queryable;
    h.get_by_role_and_label(egui::Role::ComboBox, name).click();
    h.run_steps(4);
  };
  combo(&mut h);
  assert!(list(&h.state().app).is_some());
  combo(&mut h);
  assert!(list(&h.state().app).is_none(), "a press on the open one closes it");
  combo(&mut h);
  // (the wheel goes along it)
  assert!(!has(&h, "2^16 cells a pixel"));
  h.hover_at(control(&h, "2^13 cells a pixel").center());
  h.event(egui::Event::MouseWheel {
    unit: egui::MouseWheelUnit::Line,
    delta: vec2(0.0, -1.0),
    phase: egui::TouchPhase::Move,
    source: egui::MouseWheelSource::Unknown,
    modifiers: Default::default(),
  });
  h.run_steps(3);
  let r = control(&h, "2^16 cells a pixel");
  h.hover_at(r.center());
  h.drag_at(r.center());
  h.drop_at(r.center());
  h.run_steps(4);
  let a = &h.state().app;
  assert!(list(a).is_none());
  let Field::Choice { index, options } = &a.page(s)[row].field else { panic!() };
  assert_eq!(options[*index], "2^16 cells a pixel");
}

/// Where there is room for one column alone, it shows the tree or the page, whichever has the keys, and each leads to the other.
/// spec: own.window
#[test]
fn a_narrow_window_shows_the_tree_or_the_page() {
  let mut a = app_sized(1280.0, 800.0);
  a.settings_at(Section::Scale);
  a.settings.board.panel_mut(SETTINGS).place = Place::centred(vec2(460.0, 600.0), a.size);
  a.apply(Command::Panel(PanelCmd::Raise(SETTINGS)));
  let (mut h, _) = harness(a);
  h.run_steps(4);
  assert!(has(&h, "The lattice") && !has(&h, "Settings: light"));
  // up from the page to the tree, and from a row of it into a page
  click(&mut h, "Up to The program");
  assert!(has(&h, "Settings: light") && !has(&h, "The lattice"));
  click(&mut h, "Settings: light");
  assert!(has(&h, "HDR output") && !has(&h, "Settings: light"));
  // every row's control lies in the window, under its name
  let r = h.state().app.layout.panel(SETTINGS).unwrap().rect;
  for c in h.state().app.controls.iter().filter(|c| matches!(&c.command, Command::Setting(SettingCmd::Set(..) | SettingCmd::Type(..)))) {
    assert!(c.rect.min.x >= r.min.x && c.rect.max.x <= r.max.x, "{}: {:?} in {r:?}", c.label, c.rect);
  }
}

/// The window as drawn: at rest on the light's page, while it finds, and at the rates of the frames.
/// spec: own.window
#[test]
fn the_window_as_drawn() {
  let mut a = drawn();
  a.settings_at(Section::Light);
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  snapshot(&mut h, &rs, "settings_drawn");
  let a = &mut h.state_mut().app;
  a.apply(Command::act("own.find"));
  type_text(a, "glow");
  press_mods(a, Key::Enter, Mods::SHIFT);
  h.run_steps(4);
  snapshot(&mut h, &rs, "settings_found");
}

/// A setting on its page as the drawings take it (ui/tools/mock_settings.py, mock_own.py): its words, its value and its shipped one, and the control
/// it is set with.
pub fn row_told(p: &egui::Painter, i: usize, r: &ghl_ui::app::settings_window::RowScene) -> serde_json::Value {
  use ghl_ui::app::settings_window::Hit;
  use serde_json::{json, Value as J};
  // (a figure as it is written, and no longer than that)
  let fig = |v: f32| json!((v as f64 * 1e4).round() / 1e4);
  let field = |f: &Field| match f {
    Field::Key(k) => json!({"key": k.key, "icon": k.icon, "where": ghl_ui::app::keys_page::place_words(k), "stays": k.stays}),
    Field::Switch(on) => json!({"on": on}),
    Field::Number { value, min, max, step, unit } => json!({"value": fig(*value), "min": fig(*min), "max": fig(*max), "step": fig(*step), "unit": unit}),
    Field::States(on) => json!({"states": on}),
    Field::Choice { index, options } => json!({"index": index, "options": options}),
    Field::Rate(r) => json!({
      "fps": r.fps, "name": r.name, "beside": r.beside, "cost": r.cost, "own": r.own, "least": r.scale.fps(0.0), "most": r.most,
      "stops": r.stops.iter().map(|s| json!([s.fps, s.name, s.loss])).collect::<Vec<_>>(),
      "speed": r.speed.iter().map(|s| json!([s.0, fig(s.1)])).collect::<Vec<_>>(),
    }),
    Field::Text(t) => json!({"text": t}),
    Field::Colour(c) => json!({"colour": c.to_string()}),
    Field::Words(w) => json!({"words": w}),
    Field::Tile(t) => json!({"kept": t.kept.is_some(), "here": t.here}),
    Field::Button | Field::Note => J::Null,
  };
  let t = &r.setting;
  json!({
    "i": i, "name": t.title(), "about": t.about, "icon": t.icon, "lit": lit_told(&r.lit),
    "found": r.found.map(|f| match f { Hit::This => "this", Hit::Another => "another", Hit::Not => "not" }),
    "control": ghl_ui::compose::chrome::control_of(p, t), "is": field(&t.field), "was": t.was.as_ref().map(field), "shipped": t.shipped,
    "why": t.enabled.as_ref().err(), "wrong": r.wrong, "warns": t.warns, "needs": t.needs, "ends": t.ends, "press": t.press, "said": t.said, "empty": t.empty,
  })
}

fn lit_told(v: &[std::ops::Range<usize>]) -> Vec<[usize; 2]> {
  v.iter().map(|r| [r.start, r.end]).collect()
}

/// The settings window's scene as its drawing takes it (ui/tools/mock_settings.py): the tree's rows, the page and each setting on it, and what is
/// found and changed.
pub fn told(h: &egui_kittest::Harness<'static, World>) -> serde_json::Value {
  use ghl_ui::app::settings_window::RowEnd;
  use serde_json::{json, Value as J};
  let s = h.state().app.scene().settings.expect("the window open");
  let p = h.ctx.debug_painter();
  let page = &s.page;
  json!({
    "tree": s.tree.iter().map(|t| {
      let end = match t.end {
        RowEnd::None => J::Null,
        RowEnd::Holds(n) => json!({"holds": n}),
        RowEnd::Found(n) => json!({"found": n}),
        RowEnd::Changed => json!("changed"),
      };
      json!({"name": t.name, "icon": t.icon, "depth": t.depth, "can": t.can, "open": t.open, "on": t.on, "end": end, "lit": lit_told(&t.lit)})
    }).collect::<Vec<_>>(),
    "page": {
      "path": page.path.iter().map(|p| p.1).collect::<Vec<_>>(), "icon": page.icon, "of": page.of, "holds": page.holds, "counts": page.counts,
      "groups": page.groups.iter()
        .map(|g| json!({"name": g.name, "count": g.count, "open": g.open, "rows": g.rows.iter().map(|r| row_told(&p, r.0, &r.1)).collect::<Vec<_>>()}))
        .collect::<Vec<_>>(),
    },
    "find": s.find.text(), "found": s.found, "changed": s.changed, "made": s.made,
  })
}

/// The drawing of the window in the specification is made from the program's own scenes (`ui/data/settings.json`): at rest on the light's page;
/// while "glow" is looked for; and on the frame rate's, as it was measured (research/logs/2026-12-25/frame-rate/page.txt). `UPDATE_DATA=1`
/// writes them anew; then run `python ui/tools/mock_settings.py`.
/// spec: own.window
#[test]
fn the_drawing_is_made_from_the_programs_own_scenes() {
  use ghl_ui::{
    app::rate::{Cost, Costs, On},
    settings::{Fps, FrameCap},
  };
  let mut a = drawn();
  a.settings_at(Section::Light);
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  let rest = told(&h);
  let a = &mut h.state_mut().app;
  a.apply(Command::act("own.find"));
  type_text(a, "glow");
  let at = |a: &App| a.scene().settings.and_then(|s| s.found).expect("a match");
  while at(a).0 != 1 {
    press(a, Key::Enter);
  }
  // (on to the first of a visual's, four groups down)
  for _ in 0..at(a).1 {
    if a.scene().settings.is_some_and(|s| s.page.path.len() == 4) {
      break;
    }
    press(a, Key::Enter);
  }
  h.run_steps(4);
  let find = told(&h);

  let mut a = drawn();
  let log =
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/logs/2026-12-25/frame-rate/page.txt")).expect("the rates as they were measured");
  let of = |l: &str| l.strip_prefix("ghl-ui: rate\t").map(|l| l.split('\t').map(|v| v.parse::<f64>().expect("a figure")).collect::<Vec<_>>());
  let costs: Vec<Cost> =
    log.lines().filter_map(of).map(|v| Cost { fps: v[0] as u32, drawn: v[1] as f32, speed: v[2], share: v[3] as f32, spread: v[4] as f32, day: "2026-12-25".into() }).collect();
  assert!(costs.len() >= 5, "guard: the rates measured: {costs:?}");
  a.display.past = true;
  a.settings.light = Default::default();
  a.apply(Command::Interval(std::time::Duration::from_secs_f64(1.0 / 500.0)));
  let on = On { px: (a.window_px().0 as u32, a.window_px().1 as u32), hdr: true, ..Default::default() };
  a.settings.frame_costs =
    Costs { of: a.doc.name.clone(), file: a.doc.path.as_ref().map(|p| p.display().to_string()), rule: a.doc.rule.name().to_string(), on, costs, uneven: Vec::new() };
  a.settings.frames = FrameCap::At(Fps::new(240));
  a.settings_at(Section::Frames);
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  let all = serde_json::json!({"rest": rest, "find": find, "frames": told(&h)});

  let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/settings.json");
  let now = serde_json::to_string_pretty(&all).expect("text") + "\n";
  if std::env::var_os("UPDATE_DATA").is_some() {
    std::fs::write(&path, &now).expect("written");
  }
  let kept = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
  assert!(kept == now, "ui/data/settings.json is not the settings window as it is now: UPDATE_DATA=1, then python ui/tools/mock_settings.py");
}

/// The window's scene is in linear light, and a drawing is mixed on sRGB values: a control's fills and hairlines come out the drawing's on both,
/// within what an eight-bit value rounds to.
/// spec: own.window
#[test]
fn the_controls_are_the_same_colours_in_a_window_in_hdr() {
  let make = |hdr: bool| {
    let mut a =
      App::new(AppConfig { open: Some(ghl_ui::patterns::preset()), size: vec2(1440.0, 1060.0), engines: ghl::Config::cpu(), settings: common::settings(), ..Default::default() });
    if hdr {
      a.apply(Command::Display(Display::hdr(1000.0, 200.0)));
    }
    a.settings.vis.set(VisId::Network, ghl_ui::vis_set::of(VisId::Network)[0], 1);
    a.settings_at(Section::Panel(PanelId::Vis(VisId::Network)));
    a
  };
  let (mut h, rs) = harness(make(false));
  h.run_steps(4);
  prepare(&mut h, &rs);
  let was = h.render().expect("the window rendered");
  let r = h.state().app.layout.panel(SETTINGS).expect("the settings").rect;
  let (mut h, rs) = harness_hdr(make(true));
  h.run_steps(4);
  let now = nits(&mut h, &rs);
  let white = h.state().app.levels().paper_value();
  let of = |x: u32, y: u32| {
    let p = now.px[(y * now.w + x) as usize];
    [0, 1, 2].map(|c| (ghl_ui::compose::theme::from_linear((p[c] / white).clamp(0.0, 1.0)) * 255.0).round() as i32)
  };
  let own = |x: u32, y: u32| was.get_pixel(x, y).0;
  // (what is of one colour with all round it: a letter's edge and a slanted line are another mix by their nature)
  let mut off = Vec::new();
  let mut seen = std::collections::BTreeMap::new();
  for y in (r.min.y as u32 + 2..r.max.y as u32 - 2).step_by(1) {
    for x in (r.min.x as u32 + 2..r.max.x as u32 - 2).step_by(1) {
      let c = own(x, y);
      if (x - 1..=x + 1).any(|i| (y - 1..=y + 1).any(|j| own(i, j) != c)) {
        continue;
      }
      *seen.entry([c[0], c[1], c[2]]).or_insert(0usize) += 1;
      let n = of(x, y);
      let d = (0..3).map(|k| (n[k] - c[k] as i32).abs()).max().unwrap_or(0);
      if d > 3 {
        off.push((x, y, [c[0], c[1], c[2]], n));
      }
    }
  }
  let all: usize = seen.values().sum();
  assert!(all > 20_000 && seen.len() > 20, "guard: {all} pixels of {} colours", seen.len());
  assert!(
    off.len() * 200 < all,
    "{} of {all} pixels are another colour in linear light: {:?}",
    off.len(),
    off.iter().step_by((off.len() / 12).max(1)).take(12).collect::<Vec<_>>()
  );
}

/// What opened the settings is under them as it was: a visual as large as the window, or in its middle, stays so while its settings are changed over
/// it; and where panels give way to one another none does for a window that is there for a while.
/// spec: frame.panel-settings
#[test]
fn what_the_settings_were_opened_from_stays_as_it_was() {
  let vis = PanelId::Vis(VisId::Network);
  for middle in [false, true] {
    let mut a = app_sized(2560.0, 1440.0);
    a.apply(Command::act("run.step"));
    a.apply(Command::Panel(PanelCmd::Open(vis)));
    a.apply(Command::Panel(PanelCmd::Focus(vis)));
    a.apply(Command::act(if middle { "vis.middle" } else { "panel.max" }));
    assert_eq!(a.layout.cover(), Some(vis), "guard: it covers the board");
    let before = a.settings.board.clone();
    a.apply(Command::Panel(PanelCmd::Button(vis, "settings")));
    let drawn: Vec<PanelId> = a.layout.drawn().iter().map(|p| p.id).collect();
    assert_eq!(drawn, [vis, SETTINGS], "the visual as it was, its settings over it (in the middle: {middle})");
    assert_eq!(a.focus, Focus::Panel(SETTINGS));
    cmd(&mut a, SettingCmd::Close(true));
    assert_eq!((a.layout.cover(), a.focus), (Some(vis), Focus::Panel(vis)));
    assert_eq!((a.settings.board.middle, a.settings.board.panel(vis).shown), (before.middle, before.panel(vis).shown));
  }
  let mut a = app_shipped(2560.0, 1440.0);
  a.settings.panels.overlap = ghl_ui::board::Overlap::GiveWay;
  a.apply(Command::Resize(vec2(2560.0, 1441.0), 1.0));
  let there = |a: &App| -> Vec<(PanelId, Shown)> { a.layout.panels.iter().filter(|p| p.id != SETTINGS).map(|p| (p.id, p.shown)).collect() };
  let was = there(&a);
  a.settings_at(Section::Light);
  let s = a.layout.panel(SETTINGS).unwrap().rect;
  assert!(a.layout.panels.iter().any(|p| p.id != SETTINGS && p.shown == Shown::Open && p.rect.intersects(s)), "guard: they are over some of the panels");
  assert_eq!(there(&a), was);
}

/// Closed over a small window the settings are closed, whatever it becomes; and what they were opened from is there again.
/// spec: own.ok
/// spec: own.cancel
#[test]
fn over_a_small_window_the_settings_close_for_good() {
  for id in [SETTINGS, PanelId::Rules] {
    let mut a = app_sized(1200.0, 660.0);
    a.apply(Command::Panel(PanelCmd::Open(PanelId::Engines)));
    a.apply(Command::Panel(PanelCmd::Focus(PanelId::Engines)));
    assert!(a.layout.small, "guard: a small window");
    a.apply(Command::act(if id == SETTINGS { "own.window" } else { "rules.open" }));
    assert_eq!(a.layout.panel(id).unwrap().shown, Shown::Open);
    a.apply(Command::Panel(PanelCmd::Button(id, "close")));
    a.tick(1.0);
    assert_eq!(a.settings.board.panel(id).shown, Shown::Closed);
    assert!(a.settings_window.is_none());
    if id == SETTINGS {
      assert_eq!((a.layout.panel(PanelId::Engines).unwrap().shown, a.focus), (Shown::Open, Focus::Panel(PanelId::Engines)), "the panel they are of");
    }
    a.apply(Command::Resize(vec2(1920.0, 1080.0), 1.0));
    a.tick(1.1);
    assert_eq!(a.layout.panel(id).unwrap().shown, Shown::Closed, "nor are they there in a larger one");
  }
}

/// Esc ends what says that it is the key for it: a refusal in the message row, a long run; only then is it the settings' Cancel.
/// spec: own.cancel
#[test]
fn esc_ends_what_shows_that_key_before_it_takes_the_changes_back() {
  let mut a = app();
  a.settings_at(Section::Light);
  let paper = |a: &App| a.settings.light.paper;
  cmd(&mut a, SettingCmd::Set(Section::Light, 2, Value::Num(150.0)));
  assert_eq!(paper(&a), None, "guard: a display that is not in HDR has no paper white to set");
  assert!(matches!(a.message, Some(ghl_ui::app::Message::Refusal(_))));
  cmd(&mut a, SettingCmd::Set(Section::Look, 2, Value::Num(0.5)));
  let glow = a.settings.theme.glow;
  a.apply(Command::value("run.goto", "100000000"));
  assert!(a.long.is_some(), "guard: a run that takes a while");
  press(&mut a, Key::Escape);
  assert!(a.long.is_none() && a.settings_window.is_some(), "the run");
  if matches!(a.message, Some(ghl_ui::app::Message::Refusal(_))) {
    press(&mut a, Key::Escape);
    assert!(a.settings_window.is_some(), "the refusal");
  }
  assert_eq!(a.settings.theme.glow, glow, "and no change yet");
  a.message = None;
  press(&mut a, Key::Escape);
  assert!(a.settings_window.is_none(), "then the window");
  assert_eq!(a.settings.theme.glow, Settings::default().theme.glow, "with its changes");
}

/// Minimized to its head the window is a panel like any other: the keys are the program's, and nothing is set that nobody sees.
/// spec: own.window
#[test]
fn minimized_the_settings_have_no_keys() {
  let mut a = app();
  a.settings_at(Section::Scale);
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "min")));
  let before = a.settings.scale.clone();
  let playing = a.playing;
  press(&mut a, Key::Space);
  press(&mut a, Key::Right);
  assert!(a.settings.scale == before && a.playing != playing, "Space plays");
  press(&mut a, Key::Escape);
  assert!(a.settings_window.is_some());
  // looked for by its command, the field is there to be typed into
  a.apply(Command::act("own.find"));
  assert_eq!((shown(&a), part(&a)), (Shown::Open, Part::Find));
  type_text(&mut a, "glow");
  assert_eq!(a.scene().settings.unwrap().find.text(), "glow");
}

/// In a window of its own it has the keys while that window has the keyboard, and Tab goes round in it; asked for again it comes in front.
/// spec: own.window
/// spec: frame.panel-undock
#[test]
fn undocked_the_settings_have_the_keys_of_their_own_window_alone() {
  let mut a = app();
  a.settings_at(Section::Scale);
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "undock")));
  a.apply(Command::Panel(PanelCmd::Focus(SETTINGS)));
  for part_after in [Part::Find, Part::Tree, Part::Page] {
    press(&mut a, Key::Tab);
    assert_eq!((part(&a), a.focus), (part_after, Focus::Panel(SETTINGS)));
  }
  press_mods(&mut a, Key::Tab, Mods::SHIFT);
  assert_eq!(part(&a), Part::Tree);
  a.apply(Command::KeysHere);
  assert_eq!(a.focus, Focus::Universe, "the main window has the keyboard");
  let playing = a.playing;
  press(&mut a, Key::Space);
  assert!(a.playing != playing);
  let front = Request::Of(SETTINGS, ghl_ui::app::OwnWindow::Front);
  a.requests.clear();
  press_mods(&mut a, Key::Char(','), Mods::CTRL);
  assert!(a.requests.contains(&front), "their window in front of the main one");
  // a panel that had the keys here has them again
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Engines)));
  a.apply(Command::Panel(PanelCmd::Focus(PanelId::Engines)));
  a.apply(Command::Panel(PanelCmd::Focus(SETTINGS)));
  a.apply(Command::KeysHere);
  assert_eq!(a.focus, Focus::Panel(PanelId::Engines));
}

/// A group opened in the tree, or folded on a page, by the pointer moves nothing else in view; the keys bring what they are on into it.
/// spec: own.tree
#[test]
fn a_group_opened_by_the_pointer_scrolls_nothing() {
  let mut a = app();
  a.settings_at(Section::Light);
  let seek = |a: &App| a.settings_window.as_ref().unwrap().seek;
  let was = seek(&a);
  for name in ["Panels", "Visuals", "Overlays"] {
    cmd(&mut a, SettingCmd::Open(Spot::Head(name)));
  }
  cmd(&mut a, SettingCmd::Fold(Section::Light, "What changed"));
  cmd(&mut a, SettingCmd::Find(None));
  assert_eq!(seek(&a), was);
  press(&mut a, Key::Tab);
  assert_ne!(seek(&a), was, "by the keys to the tree: its chosen group");
}

/// The page of an entry of the screensaver's list, that entry removed: the page it was on.
/// spec: full.saver
#[test]
fn a_place_that_is_gone_leaves_the_settings_on_its_page() {
  let mut a = app();
  a.settings_at(Section::Screen);
  let page = a.page(Section::Screen);
  let remove = page.iter().rposition(|s| s.name.ends_with(": remove")).expect("the way to take the last entry out");
  let group = page[remove].group;
  cmd(&mut a, SettingCmd::Go(Spot::Group(Section::Screen, group)));
  cmd(&mut a, SettingCmd::Set(Section::Screen, remove, Value::Press));
  assert_eq!(at(&a), Spot::Page(Section::Screen));
  let s = a.scene().settings.unwrap();
  assert_eq!(s.page.path.last().map(|p| p.1), Some("Fullscreen and screensaver"));
  assert!(s.page.groups.iter().any(|g| !g.rows.is_empty()));
}

/// What cannot be set now can still be put back; and "Put all back" takes in what a page has beside its switches and figures: the folders of
/// patterns, the arrangements, the keys, the colours.
/// spec: own.reset
#[test]
fn a_setting_that_waits_for_another_can_be_put_back() {
  let mut a = app();
  a.settings.light.afterglow = false;
  a.settings.folders.patterns.push("Z:/patterns of mine".into());
  a.settings_at(Section::Light);
  let i = a.page(Section::Light).iter().position(|s| s.name == "Light what changed").unwrap();
  assert!(a.page(Section::Light)[i].enabled.is_err() && a.page(Section::Light)[i].shipped.is_some(), "guard: changed, and waiting for HDR output");
  cmd(&mut a, SettingCmd::Set(Section::Light, i, Value::Shipped));
  assert!(a.settings.light.afterglow && a.message.is_none(), "{:?}", a.message);
  a.set(Section::Colours, 0, Value::Colour(ghl_ui::settings::Rgb([1, 2, 3])));
  assert!(a.keep_arrangement("mine"));
  a.settings.keys.insert("view.follow".into(), "Ctrl+J".into());
  cmd(&mut a, SettingCmd::AskAll);
  cmd(&mut a, SettingCmd::All(true));
  let shipped = Settings::default();
  assert_eq!((&a.settings.folders, &a.settings.layouts, &a.settings.keys, &a.settings.palettes), (&shipped.folders, &shipped.layouts, &shipped.keys, &shipped.palettes));
  assert_eq!(a.keymap.key("view.follow"), Some("W"));
  assert_eq!(a.scene().settings.unwrap().changed, 0);
}

/// Opened while the screensaver plays, the settings end it: it does not go on under the board.
/// spec: full.saver
#[test]
fn the_settings_end_the_screensaver() {
  let mut a = app();
  a.apply(Command::act("full.saver"));
  assert!(a.saver.is_some() && a.clean);
  a.apply(Command::act("own.window"));
  assert!(a.saver.is_none() && !a.clean && a.settings_window.is_some());
}

/// Space, which opens a field to be typed into, or a list, is not typed into it; nor is the letter that names one.
/// spec: own.window
#[test]
fn a_key_that_opens_a_field_of_the_settings_types_nothing_into_it() {
  let mut a = app();
  a.settings_at(Section::Screen);
  let page = a.page(Section::Screen);
  let text = page.iter().position(|s| matches!(s.field, Field::Text(_))).expect("a text");
  let list = page.iter().position(|s| matches!(&s.field, Field::Choice { .. } if s.field.listed())).expect("a choice from a list");
  let Field::Text(was) = page[text].field.clone() else { unreachable!() };
  for i in [text, list] {
    let w = a.settings_window.as_mut().unwrap();
    (w.focused, w.part) = (i, Part::Page);
    press(&mut a, Key::Space);
    let w = a.settings_window.as_ref().unwrap();
    if i == text {
      assert_eq!(w.typing.as_ref().map(|t| t.text().to_string()), Some(was.clone()));
    } else {
      assert_eq!(w.list.as_ref().map(|l| l.typed.text().to_string()), Some(String::new()));
    }
    press(&mut a, Key::Escape);
  }
}

/// In the clean view the settings are there in a window of their own, with their keys; docked they are away, and asked for they bring the board back.
/// spec: own.window
/// spec: full.clean
#[test]
fn in_the_clean_view_the_settings_have_the_keys_of_their_own_window() {
  let mut a = app();
  a.settings_at(Section::Light);
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "undock")));
  a.apply(Command::KeysHere);
  a.apply(Command::act("full.clean"));
  a.apply(Command::Panel(PanelCmd::Focus(SETTINGS)));
  let (view, mean) = (a.view, a.page(Section::Light).iter().position(|s| s.name == "Mean limit").unwrap());
  let w = a.settings_window.as_mut().unwrap();
  (w.focused, w.part) = (mean, Part::Page);
  press(&mut a, Key::Enter);
  a.tick(a.now + 0.02);
  type_text(&mut a, "400");
  press(&mut a, Key::Enter);
  assert_eq!((a.settings.light.mean, a.view), (400.0, view), "typed into the figure, and not at the universe");
  a.apply(Command::act("own.window"));
  assert!(a.clean, "the universe's window is as it was");
  // the screensaver puts that window away, and its keys
  a.apply(Command::act("full.saver"));
  press(&mut a, Key::Right);
  assert_eq!(a.settings.light.mean, 400.0);
  a.stop_saver();
  // docked: asked for, by either of its commands, they end the clean view
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "undock")));
  for by in ["own.window", "own.find"] {
    a.apply(Command::KeysHere);
    if !a.clean {
      a.apply(Command::act("full.clean"));
    }
    a.apply(Command::act(by));
    assert!(!a.clean && a.focus == Focus::Panel(SETTINGS), "{by}");
  }
  assert_eq!(part(&a), Part::Find);
}

/// Open already, the settings come forward as they are: at their page, with what was looked for.
/// spec: own.window
#[test]
fn asked_for_again_the_settings_are_as_they_were() {
  let mut a = app();
  a.settings_at(Section::Scale);
  cmd(&mut a, SettingCmd::Find(None));
  type_text(&mut a, "glow");
  let (there, words) = (at(&a), a.scene().settings.unwrap().find.text().to_string());
  a.focus = Focus::Universe;
  a.apply(Command::act("own.window"));
  assert_eq!((at(&a), a.scene().settings.unwrap().find.text().to_string(), a.focus), (there, words, Focus::Panel(SETTINGS)));
}

/// Closed, they leave the keys in the window that has the keyboard: not with a panel that has gone into a window of its own meanwhile. And what had
/// them there last is what gets them back, not what did some windows ago.
/// spec: own.ok
/// spec: frame.panel-undock
#[test]
fn the_keys_stay_in_the_window_that_has_the_keyboard() {
  let mut a = app();
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Drawer)));
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "settings")));
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "undock")));
  a.apply(Command::KeysHere);
  a.apply(Command::Panel(PanelCmd::Focus(SETTINGS)));
  cmd(&mut a, SettingCmd::Close(true));
  assert_eq!(a.focus, Focus::Universe, "the drawer is in a window of its own");
  // the settings in their own, asked for from the universe
  let mut a = app();
  a.apply(Command::act("rules.open"));
  a.settings_at(Section::Light);
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "undock")));
  a.apply(Command::KeysHere);
  a.focus = Focus::Universe;
  a.apply(Command::act("own.window"));
  a.apply(Command::Panel(PanelCmd::Focus(SETTINGS)));
  a.apply(Command::KeysHere);
  assert_eq!(a.focus, Focus::Universe);
}

/// The key of the way back is the page's: not while the keys are in the tree, nor of a window minimized to its head.
/// spec: own.reset
#[test]
fn delete_puts_back_only_what_the_keys_are_on() {
  let mut a = app();
  a.settings_at(Section::Scale);
  cmd(&mut a, SettingCmd::Set(Section::Scale, 0, Value::Bool(false)));
  press_mods(&mut a, Key::Tab, Mods::SHIFT);
  assert_eq!(part(&a), Part::Tree);
  press(&mut a, Key::Delete);
  assert!(!a.settings.scale.grid && a.can("own.reset").is_err(), "in the tree");
  press(&mut a, Key::Tab);
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "min")));
  press(&mut a, Key::Delete);
  assert!(!a.settings.scale.grid, "minimized");
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "min")));
  press(&mut a, Key::Delete);
  assert!(a.settings.scale.grid, "on the setting");
}

/// Over a small window the one panel open there stays while a panel in a window of its own is asked for, or goes.
/// spec: frame.panel-undock
#[test]
fn over_a_small_window_an_undocked_panel_closes_no_other() {
  let mut a = app_sized(1200.0, 660.0);
  a.settings_at(Section::Light);
  a.apply(Command::Panel(PanelCmd::Button(SETTINGS, "undock")));
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Drawer)));
  a.apply(Command::act("own.window"));
  assert_eq!(a.layout.panel(PanelId::Drawer).unwrap().shown, Shown::Open);
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "undock")));
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "close")));
  assert_eq!(a.settings.board.panel(PanelId::Drawer).shown, Shown::Closed, "its own window's X closes it");
}

/// What a search finds stands on a ground of its own, which is under the wires as the page is; and the light is on the wires' own rows of pixels,
/// at every scale of the display.
/// spec: own.needs
/// spec: own.find
#[test]
fn the_wires_run_over_what_a_search_found_and_the_light_on_their_own_pixels() {
  let mut a = app_sized(1440.0, 1060.0);
  a.apply(Command::Display(Display::hdr(1037.0, 280.0)));
  a.settings_at(Section::Light);
  a.apply(Command::act("own.find"));
  type_text(&mut a, "paper");
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let shot = |h: &mut egui_kittest::Harness<'static, World>, rs: &_| {
    prepare(h, rs);
    h.render().expect("the window rendered")
  };
  let row = h.get_by_role_and_label(egui::Role::Slider, "Paper white, its scale").rect();
  let img = shot(&mut h, &rs);
  let down: Vec<_> = h.state().wires.dashes.iter().filter(|d| d.a.x == d.b.x && (d.a.y - row.center().y).abs() < 30.0 && (d.b.y - d.a.y).abs() > 2.0).cloned().collect();
  assert!(down.len() > 5, "guard: the wire down beside it");
  let red = |x: f32, y: f32| img.get_pixel(x.floor() as u32, y.floor() as u32).0[0] as i32;
  let seen = down.iter().filter(|d| red(d.a.x, (d.a.y + d.b.y) / 2.0) > red(d.a.x - 3.0, (d.a.y + d.b.y) / 2.0) + 15).count();
  assert!(seen + 1 >= down.len(), "{seen} of {} dashes of it", down.len());

  for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
    let size = vec2(1300.0, 900.0);
    let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, scale, engines: ghl::Config::cpu(), settings: common::apart(size), ..Default::default() });
    a.apply(Command::Display(Display::hdr(1037.0, 280.0)));
    a.settings_at(Section::Light);
    cmd(&mut a, SettingCmd::Leave);
    let (mut h, rs) = harness(a);
    h.run_steps(3);
    let mut shots = Vec::new();
    for _ in 0..4 {
      shots.push(shot(&mut h, &rs));
      h.run_steps(30);
    }
    h.state_mut().app.page_wired(None, false);
    let still = shot(&mut h, &rs);
    let mut looked = 0;
    for d in &h.state().wires.dashes {
      let across = d.a.y == d.b.y;
      if !across && d.a.x != d.b.x || (d.b - d.a).length() < 2.9 {
        continue;
      }
      let mid = (d.a + d.b.to_vec2()) / 2.0;
      let (x, y) = ((mid.x * scale).floor() as i64, (mid.y * scale).floor() as i64);
      // (five rows of pixels, or columns, about the dash)
      let at = |img: &image::RgbaImage, k: i64| if across { img.get_pixel(x as u32, (y + k) as u32).0[0] as i32 } else { img.get_pixel((x + k) as u32, y as u32).0[0] as i32 };
      let ground = at(&still, -3);
      // (one with something else beside it, a hole or a scale, says nothing of its own rows)
      if (at(&still, 3) - ground).abs() > 4 || (at(&still, 2) - ground).abs() > 12 {
        continue;
      }
      for img in &shots {
        let on: Vec<i64> = (-3..=3).filter(|&k| at(img, k) > at(&still, k) + 40).collect();
        if on.is_empty() {
          continue;
        }
        looked += 1;
        let wire: Vec<i64> = (-3..=3).filter(|&k| at(&still, k) > ground + 12).collect();
        assert_eq!(on, wire, "at {scale}, {d:?}");
      }
    }
    assert!(looked > 6, "guard: light on some dashes at {scale}: {looked}");
  }
}
