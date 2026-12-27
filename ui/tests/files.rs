//! Patterns and rules (ui/spec.html, Patterns and rules): files opened off the frame, refused
//! with the line that is wrong, the universe on screen unchanged until the new one is whole.

use crate::common;

use std::{io::Write as _, time::Duration};

use common::*;
use ghl_ui::app::{App, Command, Message, Refusal};

/// Wait for an open in flight to finish.
fn opened(app: &mut App) {
  wait(app, Duration::from_secs(30), |a, _| !matches!(a.message, Some(Message::Work { .. }))).expect("the open finishes");
}

fn gz(text: &str) -> Vec<u8> {
  let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
  e.write_all(text.as_bytes()).expect("gzip");
  e.finish().expect("gzip")
}

/// spec: file.open
#[test]
fn a_pattern_opens_at_generation_zero_fitted_under_its_rule() {
  let mut app = app();
  ch(&mut app, 't');
  settle(&mut app);
  // RLE, gzipped
  app.apply(Command::value("file.open", &scratch("glider.rle.gz", &gz(GLIDER)).display().to_string()));
  opened(&mut app);
  assert_eq!(app.doc.name, "glider.rle.gz");
  assert_eq!(app.doc.rule.name(), "B3/S23", "under the rule its header names");
  let f = settle(&mut app);
  assert_eq!(f.generation, 0);
  let (cells, uni) = frame_and_universe(&app, &f);
  assert_eq!(cells, uni);
  assert_eq!(cells.iter().filter(|&&c| c != 0).count(), 5, "the glider's five cells are on screen");
  // macrocell, gzipped, of Golly's collection
  app.apply(Command::value("file.open", &golly("HashLife/Metacell/metapixel-galaxy.mc.gz").display().to_string()));
  opened(&mut app);
  assert_eq!(app.doc.name, "metapixel-galaxy.mc.gz");
  assert!(app.session.with(|u| u.population()) > 0);
  // and a path typed is completed from the disk
  app.apply(Command::act("file.open"));
  let mut dir = golly("HashLife/Metacell").display().to_string();
  dir.push_str("\\metapixel-g");
  if let Some(p) = &mut app.palette {
    p.text = dir.into();
  }
  press(&mut app, ghl_ui::keys::Key::Tab);
  assert!(app.palette.as_ref().is_some_and(|p| p.text.ends_with("metapixel-galaxy.mc.gz")), "completed: {:?}", app.palette.as_ref().map(|p| &p.text));
}

/// spec: file.drop
#[test]
fn a_file_dropped_opens_and_anything_else_is_refused() {
  let mut app = app();
  app.apply(Command::Drop(scratch("dropped.rle", GLIDER.as_bytes())));
  opened(&mut app);
  assert_eq!(app.doc.name, "dropped.rle");
  app.apply(Command::Drop(scratch("notes.txt", b"hello")));
  assert!(matches!(app.message, Some(Message::Refusal(Refusal::NotAPattern { .. }))));
  assert_eq!(app.doc.name, "dropped.rle", "the universe on screen is still there");
}

/// spec: file.rule
#[test]
fn the_same_cells_run_under_the_rule_chosen() {
  let mut blink = app_with(scratch("blinker.rle", b"x = 3, y = 1, rule = B3/S23\n3o!\n"));
  let before = blink.session.with(|u| {
    let b = u.bounding_box().unwrap();
    let mut out = vec![0u8; (b.w * b.h) as usize];
    u.read_region(b, &mut out);
    (b, out)
  });
  blink.apply(Command::value("file.rule", "B36/S23"));
  assert_eq!(blink.doc.rule.name(), "B36/S23");
  let after = blink.session.with(move |u| {
    let mut out = vec![0u8; (before.0.w * before.0.h) as usize];
    u.read_region(before.0, &mut out);
    out
  });
  assert_eq!(after, before.1, "the same cells");
  // states the rule does not have: refused before anything changes
  let mut counter = app();
  counter.apply(Command::value("file.rule", "B3/S23"));
  assert!(matches!(counter.message, Some(Message::Refusal(Refusal::States { .. }))), "{:?}", counter.message);
  assert_eq!(counter.doc.rule.name(), "Hutton32b");
}

/// spec: file.refusal
#[test]
fn a_refusal_names_the_file_the_line_and_what_is_wrong() {
  let mut app = app();
  let bad = scratch("counter-bad.rle", b"#C a comment\nx = 3, y = 1, rule = B3/S23\n\nbo$\n2bC!\n");
  app.apply(Command::value("file.open", &bad.display().to_string()));
  opened(&mut app);
  let Some(Message::Refusal(r)) = &app.message else { panic!("refused: {:?}", app.message) };
  let s = r.sentence();
  assert!(s.contains("counter-bad.rle") && s.contains("line 5") && s.contains("state 3"), "{s}");
  assert_eq!(app.doc.name, "hutton32b_8bit_counter.rle", "the universe that was on screen is still there");
  let unknown = scratch("loop.rle", b"x = 1, y = 1, rule = Nonesuch-Loops\no!\n");
  app.apply(Command::value("file.open", &unknown.display().to_string()));
  opened(&mut app);
  let Some(Message::Refusal(r)) = &app.message else { panic!("refused") };
  assert!(r.sentence().contains("Nonesuch-Loops") && r.sentence().contains("beside it"), "{}", r.sentence());
}

/// A macrocell runs under the rule its file names, however long the comments before that line are: one of Golly's has it on its 70th line, and
/// was opened under Life.
/// spec: file.open
#[test]
fn a_macrocells_rule_is_found_after_any_number_of_comments() {
  let text = format!("[M2] (x)\n{}#R B36/S23\n$$*$\n", "#C a line of a long description\n".repeat(200));
  let a = app_with(scratch("described.mc", text.as_bytes()));
  assert_eq!((a.doc.rule.name(), a.session.with(|u| u.population())), ("B36/S23", 1));
  let a = app_with(golly("Self-Rep/Codd/Goucher-replicator.mc.gz"));
  assert_eq!(a.doc.rule.name(), "Codd2");
  assert!(a.session.with(|u| u.population()) > 0);
}

/// What stopped the engine is said as it is, without the name of its kind that the engine puts before it for a log ("pattern: ", "rule: "); and
/// a macrocell of states its rule has not is refused as an RLE is.
/// spec: file.refusal
#[test]
fn a_fault_the_engine_finds_is_told_in_its_words_alone() {
  let mut app = app();
  let table = "@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:none\n1,0,0,0,0,2\n";
  scratch("Three.rule", format!("@RULE Three\n{table}").as_bytes());
  scratch("Bare.rule", b"@RULE Bare\nno table is in it\n");
  let cases: [(&str, &str, &str); 6] = [
    ("node.mc", "[M2] (x)\n#R B3/S23\n$$*$\n4 1 z 0 0\n", "line 4: bad macrocell line"),
    ("forward.mc", "[M2] (x)\n#R B3/S23\n$$*$\n4 1 0 7 0\n", "line 4: macrocell node refers forward"),
    ("empty.mc", "[M2] (x)\n#R B3/S23\n", "empty macrocell"),
    ("states.mc", "[M2] (x)\n#R Three\n1 0 0 0 9\n2 0 0 0 1\n3 0 0 0 2\n4 0 0 0 3\n", "line 3: state 9, and Three has 3"),
    ("bare.rle", "x = 1, y = 1, rule = Bare\no!\n", "Bare: no @TABLE or @TREE section"),
    ("bare.mc", "[M2] (x)\n#R Bare\n$$*$\n", "Bare: no @TABLE or @TREE section"),
  ];
  for (name, text, why) in cases {
    app.apply(Command::value("file.open", &scratch(name, text.as_bytes()).display().to_string()));
    opened(&mut app);
    let Some(Message::Refusal(r)) = &app.message else { panic!("{name} is refused: {:?}", app.message) };
    assert_eq!(r.stopped(), why, "{name}");
  }
}

/// spec: file.recent
#[test]
fn the_last_patterns_are_listed_newest_first_and_a_gone_one_says_so() {
  let mut app = app();
  let a = scratch("recent-a.rle", GLIDER.as_bytes());
  let b = scratch("recent-b.rle", GLIDER.as_bytes());
  for p in [&a, &b] {
    app.apply(Command::value("file.open", &p.display().to_string()));
    opened(&mut app);
  }
  assert_eq!(app.settings.here.recent[0].path, b, "newest first");
  assert_eq!(app.settings.here.recent[1].path, a);
  assert_eq!(app.settings.here.recent[0].rule, "B3/S23", "with its rule");
  std::fs::remove_file(&a).expect("the file goes");
  app.apply(Command::act("file.recent"));
  let rows = app.palette_rows();
  assert!(rows.iter().any(|r| r.label.contains("recent-a.rle") && r.note.as_deref() == Some("no longer on the disk")));
  app.apply(Command::value("file.recent", "1"));
  assert!(matches!(app.message, Some(Message::Refusal(Refusal::Gone { .. }))));
}

/// spec: file.library
#[test]
fn the_drawer_lists_the_library_and_typing_narrows_it() {
  let mut app = app();
  wait(&mut app, Duration::from_secs(60), |a, _| a.library_ready()).expect("the library is read");
  app.apply(Command::Key(ghl_ui::keys::Press::new(ghl_ui::keys::Key::Char('l'), ghl_ui::keys::Mods::CTRL)));
  assert!(app.library.typing, "Ctrl+L: the drawer's field");
  type_text(&mut app, "galaxy");
  let rows = app.drawer_rows(1);
  assert!(rows.iter().any(|r| r.name == "metapixel-galaxy.mc.gz"), "narrowed to the names that hold it");
  assert!(rows.iter().filter(|r| !r.folder).all(|r| r.name.to_lowercase().contains("galaxy")));
  let i = rows.iter().position(|r| r.name == "metapixel-galaxy.mc.gz").unwrap();
  app.library.selected = i;
  press(&mut app, ghl_ui::keys::Key::Enter);
  opened(&mut app);
  assert_eq!(app.doc.name, "metapixel-galaxy.mc.gz", "Enter opens one");
  wait(&mut app, Duration::from_secs(120), |a, _| a.headers_ready()).expect("the headers are read");
  let scene = app.scene();
  assert!(scene.drawer.iter().any(|l| l.current), "the pattern that is open is marked");
  let h = app.library.headers.get(&golly("HashLife/Metacell/metapixel-galaxy.mc.gz")).expect("its header");
  assert_eq!(h.rule.as_deref(), Some("B3/S23"));
  assert!(h.size.is_some() && h.population.is_some(), "its box and population, read from the file");
}

/// spec: file.library
#[test]
fn typing_in_the_drawer_ends_when_the_focus_goes_elsewhere() {
  use ghl_ui::app::{Focus, PanelCmd, PointerCmd};
  let mut app = app();
  let begin = |app: &mut ghl_ui::app::App| {
    app.apply(Command::act("file.library"));
    type_text(app, "ab");
    assert!(app.library.typing && app.library.filter.ends_with("ab"));
  };
  // a click on another panel, one on a cell, the drawer closed
  type Act = fn(&mut ghl_ui::app::App);
  let ways: [Act; 3] = [
    |a| a.apply(Command::Panel(PanelCmd::Focus(ghl_ui::layout::PanelId::Readout))),
    |a| a.apply(Command::Pointer(PointerCmd::Click(egui::pos2(900.0, 500.0)))),
    |a| a.apply(Command::Panel(PanelCmd::Button(ghl_ui::layout::PanelId::Drawer, "close"))),
  ];
  for (k, away) in ways.into_iter().enumerate() {
    begin(&mut app);
    away(&mut app);
    assert_ne!(app.focus, Focus::Panel(ghl_ui::layout::PanelId::Drawer), "guard: way {k}");
    let filter = app.library.filter.clone();
    assert!(!app.library.typing, "way {k}");
    type_text(&mut app, "x");
    assert_eq!(app.library.filter, filter, "way {k}: a key is the program's again");
  }
}

/// spec: file.library
#[test]
fn the_open_patterns_folders_open_in_the_drawer_and_its_row_is_marked() {
  let mut app = app_with(hutton32("misc/squares.rle"));
  wait(&mut app, Duration::from_secs(60), |a, _| a.library_ready()).expect("the library is read");
  let rows = app.drawer_rows(1);
  let at = rows.iter().position(|r| r.name == "squares.rle").expect("the open pattern's row, in the tree");
  let folder = rows[..at].iter().rev().find(|r| r.folder && r.depth + 1 == rows[at].depth).expect("its folder");
  assert!(folder.open && folder.name == "misc", "its folder open: {folder:?}");
  let scene = app.scene();
  assert!(scene.drawer.iter().any(|l| l.current && l.row.name == "squares.rle"), "its row marked");
  // a folder closed after that stays closed, until a pattern in it is opened again
  let i = rows.iter().position(|r| r.folder && r.name == "misc").unwrap();
  app.library.selected = i;
  app.apply(Command::Drawer(ghl_ui::app::DrawerCmd::Row(i)));
  assert!(!app.drawer_rows(1).iter().any(|r| r.name == "squares.rle"), "closed by the person");
  app.apply(Command::Key(ghl_ui::keys::Press::new(ghl_ui::keys::Key::Char('r'), ghl_ui::keys::Mods::CTRL)));
  opened(&mut app);
  assert!(app.drawer_rows(1).iter().any(|r| r.name == "squares.rle"), "and open again with the pattern");
}

/// spec: file.reload
#[test]
fn the_file_is_read_again_as_it_is_now_at_the_same_view() {
  let p = scratch("reload.rle", GLIDER.as_bytes());
  let mut app = app_with(p.clone());
  ch(&mut app, '=');
  let view = app.view;
  std::fs::write(&p, b"x = 3, y = 1, rule = B3/S23\n3o!\n").expect("changed on the disk");
  app.apply(Command::Key(ghl_ui::keys::Press::new(ghl_ui::keys::Key::Char('r'), ghl_ui::keys::Mods::CTRL)));
  opened(&mut app);
  assert_eq!(app.view, view, "at the same view");
  assert_eq!(app.session.with(|u| u.population()), 3, "the file as it now is");
  assert_eq!(generation(&mut app), 0);
}

/// spec: file.soup
#[test]
fn a_soup_of_the_side_asked_with_a_seed_that_gives_it_again() {
  let mut app = app();
  app.apply(Command::value("file.soup", "256 B3/S23 7"));
  let b = app.session.with(|u| u.bounding_box()).expect("cells");
  assert!(b.w <= 256 && b.h <= 256 && b.w > 200);
  assert!(app.doc.name.contains("seed 7"), "the seed is shown: {}", app.doc.name);
  let p1 = app.session.with(|u| u.population());
  app.apply(Command::value("file.soup", "256 B3/S23 7"));
  assert_eq!(app.session.with(|u| u.population()), p1, "the same seed, the same soup");
}

/// spec: file.soup
#[test]
fn a_soup_of_the_width_and_height_asked() {
  let mut app = app();
  app.apply(Command::value("file.soup", "320x180 B3/S23 7"));
  let b = app.session.with(|u| u.bounding_box()).expect("cells");
  assert!(b.w <= 320 && b.h <= 180 && b.w > 300 && b.h > 160, "a soup of 320 by 180 cells: {b:?}");
  assert!(app.doc.name.contains("320×180"), "its size is shown: {}", app.doc.name);
  // a square soup is the one it always was: the same cells for the same side and seed
  app.apply(Command::value("file.soup", "256x256 B3/S23 7"));
  let p = app.session.with(|u| u.population());
  app.apply(Command::value("file.soup", "256 B3/S23 7"));
  assert_eq!(app.session.with(|u| u.population()), p, "256x256 is 256");
}

/// A rule is not known by its name: its file edited and the pattern read again, or a file of the same name beside
/// another pattern, and the cells have the colours that file gives; the icons and the visuals' pictures are made anew
/// with each universe.
///
/// spec: file.reload
#[test]
fn a_rule_read_again_under_its_name_has_the_colours_it_has_now() {
  let rule = |colour: &str| format!("@RULE Edited\n@TABLE\nn_states:3\nneighborhood:vonNeumann\nsymmetries:rotate4\n0,1,0,0,0,2\n@COLORS\n1 {colour}\n2 9 9 9\n");
  scratch("Edited.rule", rule("10 200 30").as_bytes());
  let p = scratch("edited.rle", b"x = 3, y = 1, rule = Edited\n3A!\n");
  let mut app = app_with(p);
  assert_eq!(app.doc.rule.name(), "Edited");
  assert_eq!(app.palette()[1], [10, 200, 30, 255]);
  let kept = app.palette();
  assert!(std::sync::Arc::ptr_eq(&kept, &app.palette()), "one list while the universe is the one opened");
  scratch("Edited.rule", rule("250 20 60").as_bytes());
  app.apply(Command::Key(ghl_ui::keys::Press::new(ghl_ui::keys::Key::Char('r'), ghl_ui::keys::Mods::CTRL)));
  opened(&mut app);
  assert_eq!(app.doc.rule.name(), "Edited");
  assert_eq!(app.palette()[1], [250, 20, 60, 255], "the colours its file has now");
  // a rule with icons: another key with each universe, the same one while it stands
  let mut app = app_with(hutton32("misc/squares.rle"));
  let pics = |app: &mut ghl_ui::app::App| app.vis_pics().expect("Hutton32's icons").key.clone();
  let (icons, pictures) = (app.icons_key(16.0).expect("icons at sixteen pixels a cell"), pics(&mut app));
  assert_eq!((app.icons_key(16.0).as_ref(), &pics(&mut app)), (Some(&icons), &pictures));
  assert_eq!(app.icons_for(16.0).map(|i| i.key).as_ref(), Some(&icons), "what the renderer knows them by");
  app.apply(Command::Key(ghl_ui::keys::Press::new(ghl_ui::keys::Key::Char('r'), ghl_ui::keys::Mods::CTRL)));
  opened(&mut app);
  assert!(app.icons_key(16.0).as_ref() != Some(&icons) && pics(&mut app) != pictures, "made anew");
}

/// While the library is read, a spinner turns in the drawer where its rows will stand, a frame an eighth of a second for it; read, it is gone.
/// spec: file.library
#[test]
fn a_spinner_turns_where_the_library_will_stand_till_it_is_read() {
  use common::e2e::harness;
  use egui_kittest::kittest::Queryable;
  use ghl_ui::{app::{awaits::Await, scene::Slot}, layout::PanelId};
  let said = |a: &App| {
    let (f, st) = a.frame();
    a.dynamic(&f, &st).get(Slot::Awaits(Await::Patterns)).map(str::to_string)
  };
  // (a disk that has it all in memory may be done before the first look: begun again then)
  let mut a = (0..50)
    .find_map(|_| {
      let mut a = app();
      a.tick(a.now);
      (!a.library_ready()).then_some(a)
    })
    .expect("caught while it is read");
  let at = a.now;
  let first = said(&a).expect("a quarter of the spinner");
  // (in a window of its own as well; put away, nothing turns)
  for (button, turns) in [("undock", true), ("undock", true), ("close", false)] {
    a.apply(Command::Panel(ghl_ui::app::PanelCmd::Button(PanelId::Drawer, button)));
    a.tick(a.now);
    if a.library_ready() {
      break;
    }
    assert_eq!(said(&a).is_some(), turns, "{button}");
  }
  a.apply(Command::Panel(ghl_ui::app::PanelCmd::Open(PanelId::Drawer)));
  assert!(["0", "1", "2", "3"].contains(&first.as_str()));
  // drawn there, the words for a reader of the screen with it
  let (mut h, _rs) = harness({
    a.chrome_dirty = true;
    a
  });
  h.state_mut().scene = Some(std::sync::Arc::new(|s: &mut ghl_ui::app::scene::Scene| s.drawer_ready = false));
  h.run_steps(2);
  let spin = h.state().out_slots.iter().find(|s| s.slot == Slot::Awaits(Await::Patterns)).expect("its place").rect;
  let drawer = h.state().app.layout.panel(PanelId::Drawer).expect("the drawer").rect;
  assert!(drawer.contains_rect(spin) && spin.size() == egui::vec2(16.0, 16.0), "{spin:?} in {drawer:?}");
  assert!(h.query_by_label("Reading the library. A moment, the first time").is_some());
  let a = &mut h.state_mut().app;
  assert!(a.now - at < 60.0);
  wait(a, Duration::from_secs(60), |a, _| a.library_ready()).expect("the library is read");
  a.tick(a.now + 0.01);
  assert_eq!(said(a), None, "and nothing turns");
}
