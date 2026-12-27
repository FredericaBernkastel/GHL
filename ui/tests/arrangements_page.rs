//! The page of the arrangements (`own.layout`): what is on screen kept under a name, brought back, named anew and removed, by the keys and by the
//! pointer; and the way back from each.

use egui::vec2;
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    arrangements::Kept,
    arrangements_page::DONE,
    overlays::Ov,
    pages::{Field, Section, Value},
    settings_window::Part,
    App, AppConfig, Command, PanelCmd, SettingCmd,
  },
  board::{Place, Shown},
  keys::Key,
  layout::PanelId,
  vis::VisId,
};

use crate::common::{self, app_shipped, app_sized, e2e::*, press, type_text};

const PAGE: Section = Section::Arrangements;
const WORD: PanelId = PanelId::Vis(VisId::Word);

fn cmd(a: &mut App, c: SettingCmd) {
  a.apply(Command::Setting(c));
}

/// The tiles by their names, that of one more last; and which of them what is on screen is as.
fn tiles(a: &App) -> (Vec<String>, Vec<String>) {
  let page = a.page(PAGE);
  let of = |here: bool| page.iter().filter(|s| matches!(&s.field, Field::Tile(t) if t.here || !here)).map(|s| s.name.clone()).collect();
  (of(false), of(true))
}

/// The tile in hand.
fn in_hand(a: &App) -> String {
  tiles(a).0[a.settings_window.as_ref().unwrap().tile].clone()
}

/// What can be done with the one in hand.
fn can(a: &App) -> Vec<&'static str> {
  let page = a.page(PAGE);
  DONE.into_iter().filter(|d| page.iter().any(|s| s.name == *d && s.enabled.is_ok())).collect()
}

fn done(a: &mut App, what: &str, v: Value) {
  let i = a.page(PAGE).iter().position(|s| s.name == what).unwrap_or_else(|| panic!("{what}"));
  cmd(a, SettingCmd::Set(PAGE, i, v));
}

/// What is open on the board but the settings, each with its place; and the overlays that are on.
fn on_screen(a: &App) -> (Vec<(PanelId, Shown, Place)>, Vec<Ov>) {
  let mut v: Vec<_> = a.settings.board.panels.iter().filter(|p| p.shown != Shown::Closed && !p.id.is_window()).map(|p| (p.id, p.shown, p.place)).collect();
  v.sort_by_key(|p| p.0);
  (v, a.overlays.list.iter().map(|o| o.ov).collect())
}

/// Something of a person's own on screen: a visual open, a panel moved, one closed, two overlays on.
fn some(a: &mut App) {
  a.apply(Command::Panel(PanelCmd::Open(WORD)));
  a.settings.board.panel_mut(PanelId::Readout).place.dx += 40.0;
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Engines, "close")));
  a.apply(Command::act("overlay.tiles"));
  a.apply(Command::act("overlay.bbox"));
}

/// spec: own.layout
#[test]
fn what_is_on_screen_is_kept_under_a_name_and_comes_back_as_it_was_by_the_keys_alone() {
  let mut a = app_shipped(1920.0, 1080.0);
  let shipped = on_screen(&a);
  some(&mut a);
  let mine = on_screen(&a);
  assert_ne!(shipped, mine);
  a.settings_at(PAGE);
  a.page_per(None, Some(4));
  assert_eq!(tiles(&a), (vec!["As shipped".into(), "One more".into()], vec![]));
  // along to the place of one more, its name typed: it is one of them, in hand, and what is on screen is as it has it
  press(&mut a, Key::Right);
  assert_eq!((in_hand(&a).as_str(), can(&a)), ("One more", vec![DONE[0]]));
  press(&mut a, Key::Enter);
  type_text(&mut a, "reading");
  press(&mut a, Key::Enter);
  assert_eq!((a.settings.layouts.keys().cloned().collect::<Vec<_>>(), in_hand(&a).as_str()), (vec!["reading".to_string()], "reading"), "{}", a.said());
  assert_eq!(tiles(&a), (vec!["As shipped".into(), "reading".into(), "One more".into()], vec!["reading".to_string()]));
  assert_eq!(can(&a), [DONE[0], DONE[3]], "it is on screen");
  // another brought back: all of the board is as that has it, and the settings are over it as they were
  press(&mut a, Key::Left);
  press(&mut a, Key::Enter);
  assert_eq!((on_screen(&a), in_hand(&a).as_str()), (shipped.clone(), "As shipped"));
  assert_eq!(a.settings.board.panel(PanelId::Settings).shown, Shown::Open);
  assert_eq!((tiles(&a).1, can(&a)), (vec!["As shipped".to_string()], vec![]), "the program's own: neither named nor removed");
  // (nothing of what was on screen is lost by that: a name has it)
  assert_eq!(a.arrangements(), [Kept::AsShipped, Kept::Named("reading".into())]);
  press(&mut a, Key::Right);
  press(&mut a, Key::Enter);
  assert_eq!(on_screen(&a), mine);
  // and it is there at the next start, on another machine as on this one
  let b = common::reopened(&a.settings);
  assert_eq!(b.layouts, a.settings.layouts);
  // from the tiles down to what can be done with the one in hand, and up again to it
  press(&mut a, Key::Down);
  assert_eq!((a.settings_window.as_ref().unwrap().focused, in_hand(&a).as_str()), (3, "reading"));
  press(&mut a, Key::Up);
  assert_eq!((a.settings_window.as_ref().unwrap().focused, in_hand(&a).as_str()), (1, "reading"));
}

/// spec: own.layout
#[test]
fn what_was_on_screen_and_kept_nowhere_is_had_again_and_cancel_takes_all_of_it_back() {
  let mut a = app_shipped(1920.0, 1080.0);
  some(&mut a);
  let mine = on_screen(&a);
  a.settings_at(PAGE);
  // (a press takes one in hand, two bring it back)
  cmd(&mut a, SettingCmd::Tile(Some(Kept::AsShipped), false));
  assert_eq!(on_screen(&a), mine);
  cmd(&mut a, SettingCmd::Tile(Some(Kept::AsShipped), true));
  assert_ne!(on_screen(&a), mine);
  assert_eq!((tiles(&a).0, in_hand(&a).as_str()), (vec!["As shipped".into(), "As it was before".into(), "One more".into()], "As shipped"));
  cmd(&mut a, SettingCmd::Tile(Some(Kept::Before), true));
  assert_eq!(on_screen(&a), mine);
  // there and back again; then Cancel: the board, what is kept, and what was before are as they were when the window opened
  cmd(&mut a, SettingCmd::Tile(None, false));
  done(&mut a, DONE[0], Value::Text("one".into()));
  cmd(&mut a, SettingCmd::Tile(Some(Kept::AsShipped), true));
  assert!(a.settings.layouts.contains_key("one") && on_screen(&a) != mine);
  cmd(&mut a, SettingCmd::Close(false));
  assert_eq!((on_screen(&a), a.settings.layouts.len(), a.arrangements()), (mine.clone(), 0, vec![Kept::AsShipped]));
  assert!(a.settings_window.is_none());
  // OK keeps it
  a.settings_at(PAGE);
  cmd(&mut a, SettingCmd::Tile(Some(Kept::AsShipped), true));
  cmd(&mut a, SettingCmd::Close(true));
  assert!(on_screen(&a) != mine && a.arrangements().contains(&Kept::Before));
}

/// spec: own.layout
#[test]
fn an_arrangement_is_named_anew_kept_anew_and_removed() {
  let mut a = app_shipped(1920.0, 1080.0);
  a.settings_at(PAGE);
  let kept = |a: &App| a.settings.layouts.keys().cloned().collect::<Vec<_>>();
  for name in ["b", "d"] {
    cmd(&mut a, SettingCmd::Tile(None, false));
    done(&mut a, DONE[0], Value::Text(name.into()));
    some(&mut a);
  }
  assert_eq!((kept(&a), in_hand(&a).as_str()), (vec!["b".into(), "d".into()], "d"));
  // named anew it goes to its place among them, and is in hand there
  done(&mut a, DONE[0], Value::Text("  a longer name ".into()));
  assert_eq!((kept(&a), in_hand(&a).as_str()), (vec!["a longer name".into(), "b".into()], "a longer name"));
  // a name that is another's, or the program's own, or none: said while it is typed, and refused
  for (name, why) in [("b", Some("another arrangement has that name")), ("as shipped", Some("that name is the program's own")), ("", None)] {
    let i = a.page(PAGE).iter().position(|s| s.name == DONE[0]).unwrap();
    cmd(&mut a, SettingCmd::Type(PAGE, i));
    for _ in 0..20 {
      press(&mut a, Key::Backspace);
    }
    type_text(&mut a, name);
    let row = |a: &App| a.scene().settings.unwrap().page.groups.iter().flat_map(|g| &g.rows).find(|r| r.0 == i).unwrap().1.clone();
    assert_eq!(row(&a).wrong.as_deref(), why, "{name:?}");
    press(&mut a, Key::Enter);
    assert_eq!(kept(&a), ["a longer name", "b"], "{name:?}: {}", a.said());
    assert!(a.said().contains("Not named"), "{name:?}: {}", a.said());
    a.message = None;
  }
  // what is on screen in place of what it had
  assert!(can(&a).contains(&DONE[2]), "{:?}", can(&a));
  done(&mut a, DONE[2], Value::Press);
  assert_eq!(tiles(&a).1, ["a longer name"]);
  // removed: what is on screen stays, and the first of them is in hand
  let was = on_screen(&a);
  done(&mut a, DONE[3], Value::Press);
  assert_eq!((kept(&a), in_hand(&a).as_str(), on_screen(&a) == was), (vec!["b".into()], "As shipped", true));
}

/// Kept in a large window and brought back in a small one, or by an older program: it is on this board whole.
/// spec: own.layout
#[test]
fn an_arrangement_of_a_larger_window_or_an_older_program_stands_whole_in_this_one() {
  let mut a = app_shipped(2560.0, 1440.0);
  some(&mut a);
  a.settings.board.panel_mut(WORD).place.dx = 40.0;
  assert!(a.keep_arrangement("large"));
  let mut kept = a.settings.layouts.clone();
  // (a program that had neither the engines' panel nor half of the visuals wrote it)
  let mut older = kept["large"].clone();
  older.board.panels.retain(|p| p.id != PanelId::Engines && !matches!(p.id, PanelId::Vis(v) if v != VisId::Word));
  kept.insert("older".into(), older);
  let size = vec2(1280.0, 720.0);
  let mut settings = common::apart(size);
  settings.layouts = kept;
  let mut b = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  let all = b.settings.board.panels.len();
  for name in ["large", "older"] {
    assert!(b.arrange(&Kept::Named(name.into())), "{name}: {}", b.said());
    assert!(on_screen(&b).0.iter().any(|p| p.0 == WORD), "{name}");
    assert_eq!(b.settings.board.panels.len(), all, "{name}: every panel there is");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size).expand(0.5);
    for p in b.layout.drawn() {
      assert!(window.contains_rect(p.rect), "{name}: {:?} at {:?}", p.id, p.rect);
    }
    assert!(b.on_screen(&b.arrangement_of(&Kept::Named(name.into())).unwrap()), "{name}: and it is known to be on screen");
  }
}

/// Each tile has its panels where they stand once it is brought back.
/// spec: own.layout
#[test]
fn a_tile_is_a_small_window_with_the_panels_where_they_will_be() {
  let mut a = app_shipped(1920.0, 1080.0);
  some(&mut a);
  a.settings.board.middle = None;
  assert!(a.keep_arrangement("mine"));
  a.settings_at(PAGE);
  a.tick(1.0);
  let minis = a.scene().settings.unwrap().minis.clone();
  assert_eq!(minis.len(), 2);
  for (k, m) in a.arrangements().into_iter().zip(minis.iter()) {
    assert!(a.arrange(&k));
    let now: Vec<_> = a.layout.drawn().into_iter().filter(|p| !p.id.is_window()).map(|p| (p.id, p.rect)).collect();
    let drawn: Vec<_> = m.panels.iter().map(|p| (p.0, p.1)).collect();
    assert_eq!((m.window, drawn), (a.size, now), "{}", k.name());
  }
  // (nothing is laid out for a page nobody sees)
  cmd(&mut a, SettingCmd::Close(true));
  a.tick(1.1);
  a.settings_at(Section::Light);
  a.tick(1.2);
  assert!(a.scene().settings.unwrap().minis.is_empty());
}

/// From the palette, with no window opened: under a name typed there, and by one of those there are.
/// spec: own.layout
#[test]
fn it_is_kept_and_brought_back_from_the_palette_too() {
  let mut a = app_shipped(1920.0, 1080.0);
  let shipped = on_screen(&a);
  some(&mut a);
  let mine = on_screen(&a);
  a.apply(Command::act("own.layout"));
  press(&mut a, Key::Enter);
  assert!(a.palette.is_some() && a.settings.layouts.is_empty(), "nothing typed, and none there to take the name of");
  type_text(&mut a, "as shipped");
  assert_eq!(a.palette_rows()[0].enabled, Err("that name is the program's own".into()));
  press(&mut a, Key::Enter);
  assert!(a.palette.is_some() && a.said().starts_with("Not kept: as shipped"), "{}", a.said());
  for _ in 0..10 {
    press(&mut a, Key::Backspace);
  }
  type_text(&mut a, "mine");
  assert_eq!(a.palette_rows()[0].note.as_deref(), Some("a new one"));
  press(&mut a, Key::Enter);
  assert!(a.palette.is_none() && a.settings.layouts.contains_key("mine") && a.settings_window.is_none(), "{}", a.said());
  // those there are, each with what it holds; one is brought back by a part of its name
  a.apply(Command::act("own.arrange"));
  let rows: Vec<_> = a.palette_rows().into_iter().map(|r| (r.label, r.tag, r.note.unwrap())).collect();
  assert_eq!(rows.iter().map(|r| (r.0.as_str(), r.1.as_deref())).collect::<Vec<_>>(), [("As shipped", None), ("mine", Some("on screen"))]);
  assert!(rows[1].2.ends_with("2 overlays"), "{rows:?}");
  type_text(&mut a, "ship");
  press(&mut a, Key::Enter);
  assert_eq!(on_screen(&a), shipped);
  a.apply(Command::value("own.arrange", "nonesuch"));
  assert!(a.said().contains("no arrangement is kept under that name") && on_screen(&a) == shipped, "{}", a.said());
  a.apply(Command::value("own.arrange", "Mine"));
  assert_eq!(on_screen(&a), mine);
  // kept again under a name there is: it says that before
  a.apply(Command::act("overlay.none"));
  a.apply(Command::act("own.layout"));
  assert_eq!(a.palette_rows().iter().map(|r| (r.label.as_str(), r.note.as_deref())).collect::<Vec<_>>(), [("mine", Some("what it has is replaced"))]);
  press(&mut a, Key::Enter);
  assert!(a.settings.layouts["mine"].overlays.is_empty());
  // two whose names are one but for a large letter are two
  a.apply(Command::value("own.arrange", "As shipped"));
  a.apply(Command::value("own.layout", "Mine"));
  a.apply(Command::value("own.arrange", "mine"));
  assert_eq!(on_screen(&a), (mine.0, Vec::new()));
  a.apply(Command::value("own.arrange", "Mine"));
  assert_eq!(on_screen(&a), shipped);
}

/// Where the tile of a name is: what it holds is said after it.
fn tile(h: &egui_kittest::Harness<'static, World>, name: &str) -> egui::Rect {
  h.get_by_label_contains(format!("{name}: ").as_str()).rect()
}

/// The pointer's button down and up at a place, `times` times, as quick as a hand is.
fn press_at(h: &mut egui_kittest::Harness<'static, World>, at: egui::Pos2, times: usize) {
  h.hover_at(at);
  h.run_steps(1);
  let from = h.ctx.input(|i| i.time);
  for k in 0..2 * times {
    let i = h.input_mut();
    i.time = Some(from + 0.05 * (k + 1) as f64);
    i.events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: k % 2 == 0, modifiers: Default::default() });
    h.run_steps(1);
  }
  h.input_mut().time = None;
}

/// spec: own.layout
#[test]
fn the_tiles_answer_to_the_pointer() {
  let mut a = app_shipped(1920.0, 1080.0);
  some(&mut a);
  let mine = on_screen(&a);
  a.settings_at(PAGE);
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  let more = tile(&h, "One more").center();
  press_at(&mut h, more, 1);
  h.run_steps(4);
  let a = &h.state().app;
  assert_eq!((in_hand(a).as_str(), a.settings_window.as_ref().unwrap().part), ("One more", Part::Page));
  click(&mut h, "Its name");
  type_text(&mut h.state_mut().app, "mine");
  h.run_steps(2);
  // a press elsewhere takes what was typed; and the tile pressed is the one that was under the pointer, wherever the new one has put it
  let shipped = tile(&h, "As shipped").center();
  press_at(&mut h, shipped, 2);
  h.run_steps(3);
  let a = &h.state().app;
  assert_eq!(a.settings.layouts.keys().collect::<Vec<_>>(), ["mine"]);
  assert_eq!(in_hand(a), "As shipped");
  assert_ne!(on_screen(a), mine, "two presses bring it back");
  let own = tile(&h, "mine").center();
  press_at(&mut h, own, 1);
  h.run_steps(4);
  click(&mut h, "Bring it back");
  h.run_steps(2);
  assert_eq!(on_screen(&h.state().app), mine);
  click(&mut h, "Remove it");
  h.run_steps(2);
  assert!(h.state().app.settings.layouts.is_empty() && on_screen(&h.state().app) == mine);
}

/// The page as it is drawn: two arrangements kept, one of them on screen.
pub fn drawn() -> App {
  let mut a = app_sized(1440.0, 1060.0);
  a.settings.board = ghl_ui::layout::Board::shipped_in(a.size);
  a.relayout();
  assert!(a.keep_arrangement("bench"));
  some(&mut a);
  assert!(a.keep_arrangement("reading"));
  a.settings_at(PAGE);
  cmd(&mut a, SettingCmd::Tile(Some(Kept::Named("reading".into())), false));
  a.message = None;
  a
}

/// spec: own.layout
#[test]
fn the_page_of_the_arrangements_as_drawn() {
  let (mut h, rs) = harness(drawn());
  h.run_steps(4);
  snapshot(&mut h, &rs, "arrangements_drawn");
}
