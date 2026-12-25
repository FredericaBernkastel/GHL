//! Phase 4, opening the visuals (ui/spec.html, Visuals, in general): by name from the finder (F F),
//! by their lamps in the console, a board of them under a digit (F 1 to 9), and every one closed
//! (F 0), by the keys and the pointer a person uses.

use crate::common;

use std::time::Duration;

use common::{e2e::*, *};
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{overlays::Ov, scene::LampDoes, vis_open::catalogue, App, Command, Message, PanelCmd},
  board::VIS_BOARDS,
  keys::Key,
  layout::{PanelId, Shown},
  vis::VisId,
};

/// The message the state line has, a note's or a refusal's words.
fn said(a: &App) -> String {
  match &a.message {
    Some(Message::Note(_, t)) => t.clone(),
    Some(Message::Refusal(r)) => format!("{} {}", r.asked(), r.stopped()),
    other => format!("{other:?}"),
  }
}

/// F and `c`, as a person presses them.
fn f(a: &mut App, c: char) {
  ch(a, 'f');
  ch(a, c);
}

/// The visuals open, by their panels on the screen and their overlays.
fn open(a: &App) -> Vec<VisId> {
  a.visuals_on()
}

/// spec: vis.open
#[test]
fn the_finder_lists_every_visual_by_what_it_shows_and_enter_opens_or_closes_it() {
  let mut a = app();
  assert!(open(&a).is_empty(), "guard: none open");
  f(&mut a, 'f');
  let rows = a.palette_rows();
  // every visual, by its name and what it shows, with its pictogram
  let all = catalogue();
  assert_eq!(rows.len(), all.len());
  for (r, c) in rows.iter().zip(&all) {
    assert_eq!(r.value.as_deref(), Some(c.item));
    assert!(r.svg.is_some_and(|(k, _)| k == c.item), "{}", c.item);
    assert!(r.label.to_lowercase().contains(&c.title.to_lowercase()), "{} says what it shows: {}", c.item, r.label);
  }
  // a few letters narrow the list, by the name or by what it shows
  type_text(&mut a, "strip");
  let rows = a.palette_rows();
  assert!(rows.len() < all.len() && rows[0].value.as_deref() == Some("viseng.strips"), "{:?}", rows.iter().map(|r| &r.label).collect::<Vec<_>>());
  // Enter puts it on the board, drawn from the universe running
  press(&mut a, Key::Enter);
  assert!(a.palette.is_none(), "the finder closes");
  assert_eq!(open(&a), vec![VisId::Strips]);
  let p = a.layout.panel(PanelId::Vis(VisId::Strips)).expect("its panel");
  assert_eq!(p.shown, Shown::Open);
  let r = wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.got.contains_key(&ghl_ui::app::visuals::Fetch::Cells));
  assert!(r.is_some(), "its data fetched from the universe that is running");
  // and again on the one open closes it
  f(&mut a, 'f');
  type_text(&mut a, "strips");
  let rows = a.palette_rows();
  assert_eq!(rows[0].tag.as_deref(), Some("open"), "the list says it is open");
  press(&mut a, Key::Enter);
  assert!(open(&a).is_empty(), "closed");
  // Esc leaves everything as it was
  f(&mut a, 'f');
  type_text(&mut a, "film");
  press(&mut a, Key::Escape);
  assert!(a.palette.is_none() && open(&a).is_empty());
}

/// spec: vis.open
/// spec: vis.lamps
#[test]
fn a_visual_that_cannot_be_shown_is_named_with_why_and_never_opened() {
  // Hutton32b has a gate network: the events step only rules without one
  let mut a = app();
  assert!(a.vis_disabled(VisId::Events).is_some_and(|w| w.contains("gate network")));
  f(&mut a, 'f');
  type_text(&mut a, "events");
  let rows = a.palette_rows();
  let r = rows.iter().find(|r| r.value.as_deref() == Some("viseng.events")).expect("listed all the same");
  assert!(r.enabled.is_err());
  a.palette.as_mut().unwrap().selected = rows.iter().position(|r| r.value.as_deref() == Some("viseng.events")).unwrap();
  press(&mut a, Key::Enter);
  assert!(open(&a).is_empty() && said(&a).contains("the events step only rules without one"), "{}", said(&a));
  press(&mut a, Key::Escape);
  // the console says so at its lamp, and clicking it does nothing
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let lamp = |h: &egui_kittest::Harness<'static, World>, item: &str| h.state().app.console_scene().opens.iter().find(|l| l.item == item).cloned().expect("a lamp");
  assert!(lamp(&h, "viseng.events").disabled.is_some_and(|w| w.contains("gate network")));
  assert!(has(&h, "Events visual: disabled"), "said at the lamp");
  assert!(!has(&h, "Events visual: off"), "no switch to press");
  // a rule without a network: the events can be shown, and the strips of tiles cannot
  let mut b = app_with(golly("Turmites/Highway2074575.rle"));
  settle(&mut b);
  assert!(b.doc.rule.network().is_none(), "guard: a turmite has no gate network");
  assert!(b.vis_disabled(VisId::Events).is_none());
  assert!(b.vis_disabled(VisId::Strips).is_some_and(|w| w.contains("no tiles")), "{:?}", b.vis_disabled(VisId::Strips));
  b.toggle_visual(VisId::Tiles);
  assert!(open(&b).is_empty() && said(&b).contains("no tiles"), "{}", said(&b));
}

/// spec: vis.lamps
#[test]
fn a_visuals_lamp_opens_it_and_closes_it_and_is_lit_while_it_is_open() {
  let (mut h, _rs) = harness(app());
  h.run_steps(3);
  let on = |h: &egui_kittest::Harness<'static, World>, v: VisId| h.state().app.console_scene().opens.iter().filter(|l| l.does == Some(LampDoes::Opens(PanelId::Vis(v)))).all(|l| l.on);
  assert!(!on(&h, VisId::Strips));
  click_button(&mut h, "Strips visual: off");
  assert_eq!(open(&h.state().app), vec![VisId::Strips]);
  assert!(on(&h, VisId::Strips), "its lamp is lit");
  // one drawn over the cells is an overlay: lit while it is on, and no panel
  click_button(&mut h, "Epoch visual: off");
  assert!(h.state().app.overlays.on(Ov::Epoch) && on(&h, VisId::Epoch));
  assert!(h.state().app.layout.panel(PanelId::Vis(VisId::Epoch)).is_none_or(|p| !p.shown.on_screen()));
  click_button(&mut h, "Epoch visual: on");
  click_button(&mut h, "Strips visual: on");
  assert!(open(&h.state().app).is_empty(), "each pressed again, off");
  assert!(!on(&h, VisId::Strips) && !on(&h, VisId::Epoch));
}

/// spec: vis.boards
#[test]
fn f_and_a_digit_brings_back_a_board_its_visuals_their_places_and_their_sizes() {
  let mut a = app();
  // a visual open that the board has not is closed
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::Film))));
  f(&mut a, '1');
  assert_eq!(open(&a), vec![VisId::Network, VisId::GateRows, VisId::Word], "the rule's board: {}", said(&a));
  assert!(said(&a).starts_with("Board 1, The rule: Network, Gate rows and Word."), "{}", said(&a));
  // laid out beside the other panels and one another
  let rect = |a: &App, v: VisId| a.layout.panel(PanelId::Vis(v)).unwrap().rect;
  let vis = [VisId::Network, VisId::GateRows, VisId::Word];
  for (i, &v) in vis.iter().enumerate() {
    let r = rect(&a, v);
    assert!(egui::Rect::from_min_max(egui::pos2(0.0, 44.0), egui::pos2(1920.0, 1080.0)).contains_rect(r), "{v:?} {r:?}");
    assert_eq!(r.size(), v.info().steps[1], "{v:?} at its picture");
    for &w in &vis[i + 1..] {
      assert!(!r.intersects(rect(&a, w)), "{v:?} and {w:?} apart");
    }
    for p in a.layout.panels.iter().filter(|p| p.shown.in_place() && !matches!(p.id, PanelId::Vis(_))) {
      assert!(!r.shrink(1.0).intersects(p.rect), "{v:?} clear of {:?}", p.id);
    }
  }
  // moved, sized and maximized, then kept under 7: brought back so
  let place = ghl_ui::board::Place::of(egui::Rect::from_min_size(egui::pos2(500.0, 300.0), egui::vec2(700.0, 500.0)), a.size);
  a.settings.board.panel_mut(PanelId::Vis(VisId::Word)).place = place;
  // (one over the cells first: opened, it puts back what hides them)
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::Epoch))));
  a.settings.board.panel_mut(PanelId::Vis(VisId::GateRows)).shown = Shown::Max;
  a.relayout();
  f(&mut a, '7');
  assert!(said(&a).starts_with("Kept as board 7: Network, Gate rows, Word and Epoch."), "{}", said(&a));
  f(&mut a, '3');
  assert!(!open(&a).contains(&VisId::Network) && !a.overlays.on(Ov::Epoch), "another board: {}", said(&a));
  // (the rule here has a gate network: no events, and the board says so)
  assert!(said(&a).contains("Not Events: the rule has a gate network"), "{}", said(&a));
  assert_eq!(open(&a), vec![VisId::Strips, VisId::Selection, VisId::Tiles]);
  f(&mut a, '7');
  assert_eq!(open(&a), vec![VisId::Network, VisId::GateRows, VisId::Word, VisId::Epoch]);
  assert_eq!(rect(&a, VisId::Word), place.rect(a.size), "in its place, at its size");
  assert_eq!(a.layout.panel(PanelId::Vis(VisId::GateRows)).unwrap().shown, Shown::Max, "and maximized as it was");
  // a board in the settings, kept with the rest of them
  let text = serde_json::to_string(&a.settings).expect("the settings saved");
  let back: ghl_ui::settings::Settings = serde_json::from_str(&text).expect("and read");
  assert_eq!(back.vis.boards, a.settings.vis.boards);
}

/// spec: vis.boards
#[test]
fn a_shipped_board_can_be_replaced_and_given_back_and_an_empty_one_says_so() {
  let mut a = app();
  // nothing under 8, nothing open to keep
  f(&mut a, '8');
  assert!(said(&a).contains("nothing is kept under it"), "{}", said(&a));
  a.toggle_visual(VisId::Lanes);
  // the settings' section of the boards, from the menu's row
  a.act("vis.board", ghl_ui::keys::Arg::None);
  let w = a.settings_window.clone().expect("the boards in the settings");
  assert_eq!(w.section, ghl_ui::app::pages::Section::Visuals);
  let page = a.boards_page();
  assert_eq!(page.len(), VIS_BOARDS + 1);
  assert!(page[0].about.contains("Network, Gate rows and Word") && page[0].about.contains("as shipped"), "{}", page[0].about);
  // board 1 kept over: the visuals open now in its place
  a.apply(Command::Setting(ghl_ui::app::SettingCmd::Set(ghl_ui::app::pages::Section::Visuals, 0, ghl_ui::app::pages::Value::Press)));
  a.apply(Command::Setting(ghl_ui::app::SettingCmd::Close(true)));
  f(&mut a, '1');
  assert_eq!(open(&a), vec![VisId::Lanes], "{}", said(&a));
  // and given back as shipped
  a.act("vis.board", ghl_ui::keys::Arg::None);
  a.apply(Command::Setting(ghl_ui::app::SettingCmd::Set(ghl_ui::app::pages::Section::Visuals, VIS_BOARDS, ghl_ui::app::pages::Value::Press)));
  a.apply(Command::Setting(ghl_ui::app::SettingCmd::Close(true)));
  f(&mut a, '1');
  assert_eq!(open(&a), vec![VisId::Network, VisId::GateRows, VisId::Word]);
}

/// Each board as the specification's table has it: every visual of it open, or named with why it cannot be.
/// spec: vis.boards
#[test]
fn every_shipped_board_opens_what_it_is_named_for() {
  use VisId::*;
  let boards: [(&str, &[VisId]); 6] = [
    ("The rule", &[Network, GateRows, Word]),
    ("The memo", &[Quadtree, Computed, MemoEntry, MemoTable]),
    ("Plain cells", &[Selection, Tiles, Strips, Events]),
    ("The GPU", &[Epoch, LightCone, Lanes, Machine]),
    ("The race", &[Holder, Races, Film]),
    ("The results", &[WhyFloor, Suite, XlRate]),
  ];
  let mut a = app();
  for (d, (name, of)) in ('1'..='6').zip(boards) {
    f(&mut a, d);
    let words = said(&a);
    assert!(words.starts_with(&format!("Board {d}, {name}: ")), "{words}");
    // (the rule here has a gate network, so no events; and the machine's is not drawn)
    let cannot = |v: &VisId| matches!(v, Events | Machine);
    let mut want: Vec<VisId> = of.iter().copied().filter(|v| !cannot(v)).collect();
    want.sort_by_key(|v| ghl_ui::vis::ALL.iter().position(|i| i.id == *v));
    let mut on = open(&a);
    on.sort_by_key(|v| ghl_ui::vis::ALL.iter().position(|i| i.id == *v));
    assert_eq!(on, want, "{words}");
    for v in of.iter().filter(|v| cannot(v)) {
      assert!(words.contains(&format!("Not {}", v.name())), "{words}");
    }
    // each beside the others where it is a panel, in the window whole
    let rects: Vec<egui::Rect> = want.iter().filter(|v| !v.over_cells()).map(|&v| a.layout.panel(PanelId::Vis(v)).unwrap().rect).collect();
    for (i, r) in rects.iter().enumerate() {
      assert!(egui::Rect::from_min_max(egui::pos2(0.0, 44.0), egui::pos2(1920.0, 1080.0)).contains_rect(*r), "{name}: {r:?}");
      assert!(rects[i + 1..].iter().all(|q| !q.shrink(1.0).intersects(*r)), "{name}: {rects:?}");
    }
  }
}

/// spec: vis.open
#[test]
fn f_zero_closes_every_visual_those_over_the_cells_too() {
  let mut a = app();
  for v in [VisId::Strips, VisId::Lanes, VisId::Epoch, VisId::Holder] {
    a.toggle_visual(v);
  }
  assert_eq!(open(&a).len(), 4);
  let others: Vec<PanelId> = a.layout.panels.iter().filter(|p| p.shown.on_screen() && !matches!(p.id, PanelId::Vis(_))).map(|p| p.id).collect();
  f(&mut a, '0');
  assert!(open(&a).is_empty(), "{:?}", open(&a));
  assert!(said(&a).starts_with("4 visuals closed: "), "{}", said(&a));
  let left: Vec<PanelId> = a.layout.panels.iter().filter(|p| p.shown.on_screen()).map(|p| p.id).collect();
  assert_eq!(left, others, "the panels that are no visuals stay");
  f(&mut a, '0');
  assert_eq!(said(&a), "No visual is open.");
}

/// spec: vis.open
#[test]
fn the_finder_as_it_is_drawn() {
  let mut a = app();
  a.toggle_visual(VisId::Lanes);
  f(&mut a, 'f');
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "vis_finder");
  // the pointer picks a row, and Enter is not needed
  h.get_by_label("Network: watch the network compute the 32 cells under the cursor").click();
  h.run_steps(3);
  assert!(h.state().app.vis_on(VisId::Network), "a row clicked: {:?}", open(&h.state().app));
}

/// spec: vis.boards
#[test]
fn a_shipped_board_as_it_is_laid_out() {
  for (size, name) in [(egui::vec2(1920.0, 1080.0), "1080"), (egui::vec2(2560.0, 1440.0), "1440")] {
    let mut a = app_sized(size.x, size.y);
    // a run of plain cells a generation at a time, the cursor on a cell: what the board's visuals
    // show
    hold(&mut a, ghl::EngineKind::Host);
    hold(&mut a, ghl::EngineKind::HostCells);
    a.cursor = Some((40, 40));
    f(&mut a, '3');
    for g in 1..=96 {
      a.apply(Command::act("run.step"));
      wait(&mut a, Duration::from_secs(20), |a, f| {
        f.generation == g
          && a.visuals.run.points.last().is_some_and(|p| p.generation == g)
          && a.visuals.got.get(&ghl_ui::app::visuals::Fetch::Cells).is_some_and(|d| d.generation == g)
      })
      .expect("a generation on, with its data");
    }
    pin_fetches(&mut a);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_board_3_{name}"));
  }
}

/// The panel of boards: a tile a digit, the board shown warm, one that keeps nothing faint; a press on a tile is F and its digit. Larger, each has its
/// name and its visuals beside it, and the small button that keeps the visuals that are open now under it.
/// spec: vis.boards
#[test]
fn the_boards_have_a_tile_each_and_a_press_brings_one_back() {
  let size = egui::vec2(2560.0, 1440.0);
  let mut a = app_shipped(size.x, size.y);
  settle(&mut a);
  assert_eq!(a.layout.panel(PanelId::Boards).map(|p| p.shown), Some(Shown::Open), "on the board as shipped, as the drawing has it");
  // at the start what is open is the board of plain cells, with the network beside it
  assert_eq!(a.board_shown(), Some(3));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let at = |h: &egui_kittest::Harness<'static, World>, n: usize| h.state().app.controls.iter().find(|c| c.label == format!("Board {n}")).map(|c| c.rect).expect("its tile");
  let panel = h.state().app.layout.panel(PanelId::Boards).unwrap().rect;
  let tiles: Vec<egui::Rect> = (1..=9).map(|n| at(&h, n)).collect();
  assert!(tiles.iter().all(|t| panel.expand(0.5).contains_rect(*t) && t.size() == egui::vec2(44.0, 30.0)), "nine small ones in {panel:?}: {tiles:?}");
  for (i, a) in tiles.iter().enumerate() {
    assert!(tiles[i + 1..].iter().all(|b| !a.intersects(*b)));
  }
  let tile = |h: &egui_kittest::Harness<'static, World>, n: usize| -> (bool, bool) {
    let t = &h.state().app.scene().boards[n - 1];
    (t.on, t.of.is_empty())
  };
  click(&mut h, "Board 1");
  assert_eq!(open(&h.state().app), vec![VisId::Network, VisId::GateRows, VisId::Word], "{}", said(&h.state().app));
  assert_eq!([1, 3, 7].map(|n| tile(&h, n)), [(true, false), (false, false), (false, true)]);
  // a visual more is still that board; one less is none
  apply(&mut h, Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::Film))));
  assert_eq!(h.state().app.board_shown(), Some(1));
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Word), "close")));
  assert_eq!(h.state().app.board_shown(), None);
  // an empty one keeps what is open, and is the one shown: the board of the most visuals that are there
  // (a visual opened by its name lies over the panel; its board is brought back where it was)
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Film), "close")));
  click(&mut h, "Board 7");
  assert!(said(&h.state().app).starts_with("Kept as board 7"), "{}", said(&h.state().app));
  assert_eq!((h.state().app.board_shown(), tile(&h, 7)), (Some(7), (true, false)));
  // of two of the same visuals, the one asked for last
  apply(&mut h, Command::Setting(ghl_ui::app::SettingCmd::Give(ghl_ui::app::pages::Section::Visuals, 7, ghl_ui::app::pages::Value::Press)));
  assert_eq!(h.state().app.board_shown(), Some(8));
  click(&mut h, "Board 7");
  assert_eq!(h.state().app.board_shown(), Some(7));
}

/// The boards made larger as their drawing has them (`mock-instruments`): a row each on a plate, and between that and the main window's size large
/// tiles alone.
/// spec: vis.boards, frame.panel-detail
#[test]
fn the_boards_made_larger_as_their_drawing_has_them() {
  let window = egui::vec2(1440.0, 900.0);
  let (small, large) = (egui::vec2(44.0, 30.0), egui::vec2(87.0, 56.0));
  for (name, w, hh, tile) in [("boards_larger", 460.0, 388.0, small), ("boards_tiles", 285.0, 212.0, large), ("boards_threes", 596.0, 388.0, small), ("boards_wide", 1200.0, 700.0, large)] {
    let mut a = app_sized(window.x, window.y);
    settle(&mut a);
    for v in [VisId::Selection, VisId::Tiles, VisId::Strips] {
      a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(v))));
    }
    for id in PanelId::ALL {
      a.settings.board.panel_mut(id).shown = Shown::Closed;
    }
    let p = a.settings.board.panel_mut(PanelId::Boards);
    (p.shown, p.place) = (Shown::Open, ghl_ui::board::Place::of(egui::Rect::from_min_size(egui::pos2(24.0, 60.0), egui::vec2(w, hh)), window));
    a.apply(Command::Panel(PanelCmd::Raise(PanelId::Boards)));
    a.focus = ghl_ui::app::Focus::Universe;
    let (mut h, rs) = harness(a);
    h.run_steps(3);
    let c = &h.state().app.controls;
    let of = |n: usize| c.iter().find(|c| c.label == format!("Board {n}")).expect("its tile").rect.size();
    assert!((1..=9).all(|n| of(n) == tile), "{name}: {:?}", of(1));
    let keeps = c.iter().filter(|c| c.label.starts_with("Keep the visuals that are open as board")).count();
    assert_eq!(keeps, if name == "boards_tiles" { 0 } else { 9 }, "{name}: the buttons that keep");
    if keeps > 0 {
      assert!(h.query_by_label("Plain cells: Selection, Tiles, Strips and Events").is_some(), "a row says what it is, for a reader of the screen too");
    }
    snapshot_panel(&mut h, &rs, PanelId::Boards, name, true);
  }
}

/// A board laid out before there was a panel of boards gains it where it is shipped, if nothing is there; closed to its lamp otherwise.
/// spec: vis.boards, frame.start
#[test]
fn a_board_kept_from_before_gains_the_panel_of_boards_where_it_has_room() {
  use ghl_ui::{board::Board, settings::Settings};
  let size = egui::vec2(2560.0, 1440.0);
  let started = |crowded: bool| {
    let mut s = settings();
    s.board = Board::shipped_in(size);
    s.board_as_shipped = 2;
    if crowded {
      // (another panel where it would stand)
      let place = s.board.panel(PanelId::Boards).place;
      let p = s.board.panel_mut(PanelId::Log);
      (p.shown, p.place) = (Shown::Open, place);
    }
    s.board.panels.retain(|p| p.id != PanelId::Boards);
    let settings = Settings::from_json(&s.to_json());
    App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings, ..Default::default() })
  };
  let a = started(false);
  let p = a.settings.board.panel(PanelId::Boards);
  assert_eq!((p.shown, p.place.rect(size)), (Shown::Open, PanelId::Boards.drawn().expect("drawn")));
  assert_eq!(a.settings.board_as_shipped, ghl_ui::board::SHIPPED);
  assert_eq!(started(true).settings.board.panel(PanelId::Boards).shown, Shown::Closed);
}
