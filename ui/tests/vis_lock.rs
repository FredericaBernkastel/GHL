//! Phase 4, holding a panel on its cells (ui/spec.html, Visuals, in general: Holding a panel on
//! its cells): its padlock shut and opened by the pointer and by the keys, dragged onto other
//! cells, all of them at once, and the way to the cells a panel holds; what it shows is held
//! against the engine's own cells there as the run goes on.

use crate::common;

use std::time::Duration;

use common::{e2e::*, vis::*, *};
use egui::pos2;
use ghl_ui::{
  app::{
    locks::place_words,
    scene::{HeldMark, Marked},
    view::{Scale, ViewState},
    vis_eng::CellsData,
    vis_lanes::LanesData,
    visuals::Fetch,
    App, AppConfig, Command, PanelCmd,
  },
  board::Lock,
  compose::reticle,
  keys::Key,
  layout::{PanelId, STRIP},
  vis::VisId,
};

/// The names a padlock goes by, open and shut.
fn unlocked(v: VisId) -> String {
  format!("Lock the panel on the cells it shows ({})", v.name())
}
fn locked(v: VisId, at: &str) -> String {
  format!("Locked on {at}: let the panel follow the cursor again ({})", v.name())
}

/// spec: vis.lock
#[test]
fn a_click_on_the_padlock_keeps_a_panel_on_its_word_whatever_the_cursor_does_while_the_run_goes_on() {
  let a = squares(&[VisId::Word, VisId::BitPlanes]);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  // an open padlock is in a panel only while the pointer is over it
  away(&mut h);
  assert!(!has(&h, &unlocked(VisId::Word)), "no padlock while the pointer is elsewhere");
  let r = h.state().app.layout.panel(vis(VisId::Word)).unwrap().rect;
  hover(&mut h, r.center());
  assert!(has(&h, &unlocked(VisId::Word)) && !has(&h, &unlocked(VisId::BitPlanes)), "the padlock of the panel under the pointer");
  // before the five buttons, eight apart, as the kit has them
  let lock = control(&h, &unlocked(VisId::Word));
  let gear = control(&h, "The panel's settings (Word)");
  assert_eq!((lock.width(), lock.height(), gear.min.x - lock.max.x, lock.min.y), (18.0, 18.0, 8.0, gear.min.y));
  click_at(&mut h, lock.center());
  assert_eq!(h.state().app.lock_of(VisId::Word), Some(WORD), "shut on the word it showed");
  assert_eq!(h.state().app.lock_of(VisId::BitPlanes), None);
  // it stays in the head, with the place named beside it, and nothing in the head moved
  away(&mut h);
  assert_eq!(control(&h, &locked(VisId::Word, "x 544, y 300")), lock, "in its place, shut");
  let name = control(&h, "Go to x 544, y 300 (Word)");
  assert!((lock.min.x - name.max.x - 6.0).abs() < 0.5 && name.min.x > r.min.x, "the place's name six before it: {name:?}");
  // the place framed in the viewport, just its cells, with the padlock at its corner
  let marks = |h: &H| {
    let a = &h.state().app;
    a.dynamic(&a.session.frame(), &a.session.status()).marks.held
  };
  let m = marks(&h);
  assert_eq!(m.len(), 1);
  let a0 = &h.state().app;
  let px = 1.0 / a0.view.scale.cells_per_px();
  let (w, hh) = a0.viewport_px();
  let (cx, cy) = a0.view.pixel_of(w, hh, 544, 300);
  assert!(m[0].shut && ((m[0].x1 - m[0].x0) as f64 - 32.0 * px).abs() < 1e-3 && ((m[0].y1 - m[0].y0) as f64 - px).abs() < 1e-3, "{m:?}: {px} pixels a cell");
  assert!((m[0].x0 as f64 - (cx - px / 2.0)).abs() <= 0.5 && (m[0].y0 as f64 - (cy - px / 2.0)).abs() <= 0.5, "{m:?}: the cell's corner at {}, {}", cx - px / 2.0, cy - px / 2.0);
  // the cursor goes elsewhere by a click on the cells: the other panel follows it, this one not
  let to = at_cell(&h.state().app, OTHER);
  assert!(free(&h.state().app, to), "guard: no panel over the cell");
  click_at(&mut h, to);
  assert_eq!(h.state().app.cursor, Some(OTHER));
  let a = &mut h.state_mut().app;
  let other = Lock::word(OTHER.0, OTHER.1);
  until(a, VisId::BitPlanes, other);
  until(a, VisId::Word, WORD);
  assert_eq!(word_cells(a, VisId::Word), cells(a, WORD), "its word's cells as the engine holds them");
  assert_eq!(word_cells(a, VisId::BitPlanes), cells(a, other));
  // it goes on with the run
  for _ in 0..3 {
    a.apply(Command::act("run.step"));
    until(a, VisId::Word, WORD);
    until(a, VisId::BitPlanes, other);
    assert_eq!(word_cells(a, VisId::Word), cells(a, WORD), "of the generation stepped to");
  }
  a.apply(Command::act("run.play"));
  let from = a.session.status().generation;
  wait(a, Duration::from_secs(20), |a, _| {
    assert!(shows(a, VisId::Word) == Some(WORD), "while it runs too");
    drawn(a, VisId::Word).and_then(|d| d.got).is_some_and(|g| g.generation > from + 20)
  })
  .expect("it goes on with the run");
  a.apply(Command::act("run.play"));
  // a click on the shut padlock opens it: what is under the cursor, in the next frame
  h.run_steps(2);
  click_at(&mut h, lock.center());
  assert_eq!(h.state().app.lock_of(VisId::Word), None);
  h.run_steps(1);
  assert_eq!(shows(&h.state().app, VisId::Word), Some(other), "the word under the cursor again, at once");
  assert!(marks(&h).is_empty(), "and nothing is framed");
}

/// spec: vis.lock
#[test]
fn every_panel_that_follows_the_cursor_or_the_selection_is_locked_by_p_k_on_what_it_shows() {
  let all = [VisId::Network, VisId::GateRows, VisId::Word, VisId::BitPlanes, VisId::Paths, VisId::TableLoads, VisId::Selection];
  let mut a = squares(&[]);
  let other = Lock::word(OTHER.0, OTHER.1);
  let tile = |x: i64, y: i64| Lock::tile(x, y);
  for v in all {
    a.cursor = Some((545, 300));
    open(&mut a, v);
    let (here, there) = if v == VisId::Selection { (tile(545, 300), tile(700, 420)) } else { (WORD, other) };
    until(&mut a, v, here);
    a.apply(Command::Panel(PanelCmd::Focus(vis(v))));
    keys(&mut a, "pk");
    assert_eq!(a.lock_of(v), Some(here), "{}: {}", v.name(), said(&a));
    a.cursor = Some(if v == VisId::Selection { (700, 420) } else { OTHER });
    a.apply(Command::act("run.step"));
    until(&mut a, v, here);
    // (and never, on its way, anything else)
    for _ in 0..5 {
      let t = a.now + 1.0 / 60.0;
      a.tick(t);
      assert_eq!(shows(&a, v), Some(here), "{}", v.name());
    }
    keys(&mut a, "pk");
    assert_eq!(a.lock_of(v), None, "{}", v.name());
    until(&mut a, v, there);
    a.apply(Command::Panel(PanelCmd::Button(vis(v), "close")));
  }
  // a panel that follows neither has no padlock, and says so
  open(&mut a, VisId::Strips);
  for id in [vis(VisId::Strips), PanelId::Drawer] {
    a.apply(Command::Panel(PanelCmd::Focus(id)));
    keys(&mut a, "pk");
    assert!(said(&a).contains("follows neither the cursor nor the selection"), "{}", said(&a));
    assert!(a.settings.board.panels.iter().all(|p| p.lock.is_none()));
  }
  // with the focus on the universe there is no panel to lock
  a.apply(Command::act("frame.next"));
  a.focus = ghl_ui::app::Focus::Universe;
  keys(&mut a, "pk");
  assert!(said(&a).to_lowercase().contains("panel"), "{}", said(&a));
}

/// spec: vis.lock
#[test]
fn selection_locked_keeps_its_rectangle_when_another_is_selected() {
  let mut a = squares(&[]);
  let (r1, r2) = (ghl::Rect::new(500, 280, 144, 88), ghl::Rect::new(560, 300, 20, 17));
  a.selected = Some(r1);
  open(&mut a, VisId::Selection);
  until(&mut a, VisId::Selection, Lock::of(r1));
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Selection))));
  assert_eq!(a.lock_of(VisId::Selection), Some(Lock::of(r1)));
  assert_eq!(a.padlocks().iter().find(|p| p.panel == vis(VisId::Selection)).and_then(|p| p.place.clone()).as_deref(), Some("144 × 88 at 500, 280"));
  a.selected = Some(r2);
  a.apply(Command::act("run.step"));
  until(&mut a, VisId::Selection, Lock::of(r1));
  let d = drawn(&a, VisId::Selection).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<CellsData>().cloned()).unwrap();
  let s = d.sel.expect("the rectangle's cells");
  assert!(!s.tile && s.k == 1, "a rectangle, a pixel a cell: {}", s.k);
  let live: usize = s.cells.iter().filter(|&&c| c != 0).count();
  assert_eq!(live, cells(&a, Lock::of(r1)).iter().filter(|&&c| c != 0).count(), "its live cells as the engine holds them");
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Selection))));
  until(&mut a, VisId::Selection, Lock::of(r2));
}

/// spec: vis.lock
#[test]
fn a_locked_panel_keeps_the_history_it_had_and_goes_on_with_its_own() {
  let mut a = squares(&[VisId::Paths, VisId::Word]);
  for _ in 0..12 {
    a.apply(Command::act("run.step"));
    until(&mut a, VisId::Paths, WORD);
  }
  let paths = |a: &App, v: VisId| {
    let g = drawn(a, v).and_then(|d| d.got).expect("data");
    g.derived.and_then(|d| d.downcast_ref::<ghl_ui::app::visuals::WordKept>().map(|k| k.paths.iter().map(|p| p.0).collect::<Vec<u64>>())).expect("what was kept")
  };
  let before = paths(&a, VisId::Paths);
  assert!(before.len() >= 12, "{before:?}");
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Paths))));
  assert_eq!(shows(&a, VisId::Paths), Some(WORD), "never blank: what it showed until its own data are in");
  assert_eq!(paths(&a, VisId::Paths), before, "with its history");
  a.cursor = Some(OTHER);
  for _ in 0..4 {
    a.apply(Command::act("run.step"));
    until(&mut a, VisId::Paths, WORD);
  }
  let after = paths(&a, VisId::Paths);
  let g = a.session.status().generation;
  assert!(after.starts_with(&before) && after.ends_with(&[g - 3, g - 2, g - 1, g]), "{after:?} after {before:?}");
  // opened again, with the word followed by another panel: at once that word
  until(&mut a, VisId::Word, Lock::word(OTHER.0, OTHER.1));
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Paths))));
  assert_eq!(shows(&a, VisId::Paths), Some(Lock::word(OTHER.0, OTHER.1)));
  // nothing of the lock is fetched any more
  assert!(!a.visuals.fetching.iter().any(|f| matches!(f, Fetch::WordAt(..))) && !a.visuals.kept.keys().any(|f| matches!(f, Fetch::WordAt(..))));
}

/// spec: vis.lock
#[test]
fn a_board_keeps_its_panels_locks_and_another_pattern_opens_them_all() {
  let mut a = squares(&[VisId::Word, VisId::BitPlanes]);
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  a.keep_board(7);
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  a.cursor = Some(OTHER);
  until(&mut a, VisId::BitPlanes, Lock::word(OTHER.0, OTHER.1));
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::BitPlanes))));
  // brought back: each as it was kept, the one locked and the one that followed
  keys(&mut a, "f7");
  assert_eq!((a.lock_of(VisId::Word), a.lock_of(VisId::BitPlanes)), (Some(WORD), None));
  until(&mut a, VisId::Word, WORD);
  // kept with the settings, for the next start with the same pattern
  let json = a.settings.to_json();
  let back = ghl_ui::settings::Settings::from_json(&json);
  assert_eq!(back.board.panel(vis(VisId::Word)).lock, Some(WORD));
  let size = a.size;
  let start = |pattern: std::path::PathBuf| App::new(AppConfig { open: Some(pattern), size, engines: ghl::Config::cpu(), settings: back.clone(), ..Default::default() });
  let b = start(hutton32("misc/squares.rle"));
  assert_eq!(b.lock_of(VisId::Word), Some(WORD), "opened again, locked still");
  let c = start(ghl_ui::patterns::counter());
  assert_eq!(c.lock_of(VisId::Word), None, "started with another pattern, open");
  assert!(c.settings.vis.boards.iter().flatten().flat_map(|b| &b.visuals).all(|e| e.lock.is_none()), "and those of its boards");
  // the same cells again are the same places: read anew from the file, or back at the start
  a.apply(Command::act("file.reload"));
  wait(&mut a, Duration::from_secs(20), |a, f| f.generation == 0 && a.message.is_none()).expect("read again");
  assert_eq!(a.lock_of(VisId::Word), Some(WORD));
  until(&mut a, VisId::Word, WORD);
  // and so are they under another rule
  a.apply(Command::value("file.rule", "Hutton32b"));
  assert_eq!(a.doc.rule.name(), "Hutton32b", "{}", said(&a));
  assert_eq!(a.lock_of(VisId::Word), Some(WORD));
  wait(&mut a, Duration::from_secs(10), |a, _| shows(a, VisId::Word) == Some(WORD)).expect("the word under the other rule");
  // another pattern opens them all, on the board and on the boards kept
  a.apply(Command::value("file.open", &ghl_ui::patterns::counter().display().to_string()));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name.contains("counter") && a.message.is_none()).expect("the counter open");
  assert_eq!(a.lock_of(VisId::Word), None);
  assert!(a.settings.board.panels.iter().all(|p| p.lock.is_none()));
  assert!(a.settings.vis.boards.iter().flatten().flat_map(|b| &b.visuals).all(|e| e.lock.is_none()));
  // and coming back does not lock them again
  a.apply(Command::value("file.open", &hutton32("misc/squares.rle").display().to_string()));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name.contains("squares") && a.message.is_none()).expect("the squares open");
  assert_eq!(a.lock_of(VisId::Word), None);
}

/// spec: vis.lock
/// spec: vis.boards
#[test]
fn settings_written_before_there_were_locks_are_read_with_every_panel_following() {
  let mut a = squares(&[VisId::Word]);
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  a.keep_board(7);
  let mut j: serde_json::Value = serde_json::from_str(&a.settings.to_json()).unwrap();
  // (no key of a lock anywhere in them)
  fn strip(v: &mut serde_json::Value) -> usize {
    match v {
      serde_json::Value::Object(m) => {
        let n = m.remove("lock").is_some() as usize + m.remove("locks_of").is_some() as usize;
        n + m.values_mut().map(strip).sum::<usize>()
      }
      serde_json::Value::Array(l) => l.iter_mut().map(strip).sum(),
      _ => 0,
    }
  }
  assert!(strip(&mut j) > 2, "guard: they had some");
  let back = ghl_ui::settings::Settings::from_json(&j.to_string());
  assert_eq!(back.board.panel(vis(VisId::Word)).shown, ghl_ui::layout::Shown::Open, "guard: the rest of them is read");
  let b = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size: a.size, engines: ghl::Config::cpu(), settings: back, ..Default::default() });
  assert_eq!(b.lock_of(VisId::Word), None);
  assert_eq!(b.settings.vis.boards[6].as_ref().map(|k| (k.visuals.len(), k.visuals[0].lock)), Some((1, None)));
}

/// spec: vis.lock
#[test]
fn the_screensaver_leaves_the_locks_to_the_pattern_it_comes_back_to() {
  let mut a = squares(&[VisId::Word]);
  a.settings.screen.playlist = vec![ghl_ui::settings::Entry { pattern: "soup 128 B3/S23 5".into(), ..Default::default() }];
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  a.start_saver(false);
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.soup.is_some() && a.saver.as_ref().is_some_and(|s| s.applied)).expect("the soup playing");
  assert_eq!(a.lock_of(VisId::Word), None, "a lock is not of the screensaver's universe");
  a.stop_saver();
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name.contains("squares") && a.message.is_none()).expect("the squares again");
  assert_eq!(a.lock_of(VisId::Word), Some(WORD), "as it was");
  until(&mut a, VisId::Word, WORD);
}

/// spec: vis.lock-aim
#[test]
fn the_padlock_dragged_onto_the_cells_locks_the_panel_there_and_anywhere_else_changes_nothing() {
  let (mut h, _rs) = harness(squares(&[VisId::Word, VisId::BitPlanes]));
  let r = h.state().app.layout.panel(vis(VisId::Word)).unwrap().rect;
  hover(&mut h, r.center());
  let lock = control(&h, &unlocked(VisId::Word)).center();
  let to = at_cell(&h.state().app, OTHER);
  assert!(free(&h.state().app, to), "guard: no panel over the cell");
  let there = Lock::word(OTHER.0, OTHER.1);
  let framed = |h: &H| h.state().app.held_places();
  // dragged over the cells: the word under the pointer framed, no panel moved by it
  press_at(&mut h, lock);
  move_to(&mut h, lock, to);
  let a = &h.state().app;
  assert_eq!(a.aim.map(|x| (x.id, x.over)), Some((vis(VisId::Word), true)));
  assert_eq!(framed(&h), [(there, false)], "the word under the pointer, framed and not yet held");
  assert_eq!(h.state().app.cursor, Some((545, 300)), "the cursor stays");
  assert_eq!(h.state().app.lock_of(VisId::Word), None, "nothing is locked until it is let go");
  assert_eq!((shows(&h.state().app, VisId::Word), shows(&h.state().app, VisId::BitPlanes)), (Some(WORD), Some(WORD)), "no panel follows the pointer");
  // Esc: as it was, and letting go locks nothing
  h.state_mut().app.apply(Command::key(Key::Escape));
  h.run_steps(1);
  assert!(h.state().app.aim.is_none() && framed(&h).is_empty());
  release(&mut h, to);
  assert_eq!((h.state().app.lock_of(VisId::Word), h.state().app.cursor), (None, Some((545, 300))));
  // let go over the cells: locked there, though it was not locked before
  press_at(&mut h, lock);
  move_to(&mut h, lock, to);
  release(&mut h, to);
  assert_eq!((h.state().app.lock_of(VisId::Word), h.state().app.aim), (Some(there), None));
  until(&mut h.state_mut().app, VisId::Word, there);
  assert_eq!(word_cells(&h.state().app, VisId::Word), cells(&h.state().app, there));
  assert_eq!(shows(&h.state().app, VisId::BitPlanes), Some(WORD), "the other as it was");
  // and from there to others, locked as it is
  let next = at_cell(&h.state().app, (500, 400));
  assert!(free(&h.state().app, next), "guard: no panel over the cell");
  press_at(&mut h, lock);
  move_to(&mut h, lock, next);
  assert_eq!(framed(&h), [(there, true), (Lock::word(500, 400), false)], "the place it holds until then, and the one it would");
  release(&mut h, next);
  assert_eq!(h.state().app.lock_of(VisId::Word), Some(Lock::word(500, 400)));
  // over another panel, over the strip, over its own: nothing has changed
  let other = h.state().app.layout.panel(vis(VisId::BitPlanes)).unwrap().rect.center();
  for at in [other, pos2(1000.0, STRIP / 2.0), r.center()] {
    press_at(&mut h, lock);
    move_to(&mut h, lock, at);
    assert_eq!(h.state().app.aim.map(|x| x.over), Some(false), "{at:?} is no cell");
    assert_eq!(framed(&h), [(Lock::word(500, 400), true)]);
    release(&mut h, at);
    assert_eq!((h.state().app.lock_of(VisId::Word), h.state().app.aim), (Some(Lock::word(500, 400)), None), "{at:?}");
  }
  // the panel closed while its padlock is in hand: nothing is locked, and nothing stays in hand
  press_at(&mut h, lock);
  move_to(&mut h, lock, to);
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "close")));
  h.run_steps(1);
  release(&mut h, to);
  assert!(h.state().app.aim.is_none());
  assert_eq!(h.state().app.lock_of(VisId::Word), Some(Lock::word(500, 400)), "closed as it was locked");
}

/// spec: vis.lock-aim
#[test]
fn with_no_cursor_placed_a_padlock_on_its_way_over_the_cells_changes_no_other_panel() {
  let mut a = squares(&[VisId::Word, VisId::BitPlanes]);
  a.cursor = None;
  let (mut h, _rs) = harness(a);
  let both = |h: &mut H, l: Lock| {
    for _ in 0..400 {
      h.run_steps(1);
      let a = &h.state().app;
      if [VisId::Word, VisId::BitPlanes].iter().all(|&v| shows(a, v) == Some(l)) {
        return;
      }
      std::thread::sleep(Duration::from_millis(5));
    }
    panic!("both on {l:?}: {:?}, {:?}", shows(&h.state().app, VisId::Word), shows(&h.state().app, VisId::BitPlanes));
  };
  // two words in which something lives, in view with no panel over them
  let found: Vec<(i64, i64)> = {
    let a = &h.state().app;
    let b = a.session.with(|u| u.bounding_box()).unwrap();
    let all = (0..b.h as i64).step_by(23).flat_map(|y| (0..b.w as i64).step_by(37).map(move |x| (b.x + x, b.y + y)));
    all.filter(|&c| free(a, at_cell(a, c)) && cells(a, Lock::word(c.0, c.1)).iter().any(|&s| s != 0)).take(2).collect()
  };
  let (one, two) = (found[0], found[1]);
  let word = |c: (i64, i64)| Lock::word(c.0, c.1);
  let at = at_cell(&h.state().app, one);
  hover(&mut h, at);
  both(&mut h, word(one));
  // to the padlock, over the panel: both as they were
  let r = h.state().app.layout.panel(vis(VisId::Word)).unwrap().rect;
  hover(&mut h, r.center());
  h.run_steps(10);
  both(&mut h, word(one));
  let lock = control(&h, &unlocked(VisId::Word)).center();
  let to = at_cell(&h.state().app, two);
  press_at(&mut h, lock);
  move_to(&mut h, lock, to);
  h.run_steps(20);
  assert_eq!(h.state().app.held_places(), [(word(two), false)], "guard: the padlock is over the other word");
  both(&mut h, word(one));
  // let go there: Word is locked on it, and the pointer over the cells is the other's again
  release(&mut h, to);
  assert_eq!(h.state().app.lock_of(VisId::Word), Some(word(two)));
  hover(&mut h, to);
  both(&mut h, word(two));
  let at = at_cell(&h.state().app, one);
  hover(&mut h, at);
  until(&mut h.state_mut().app, VisId::BitPlanes, word(one));
  assert_eq!(shows(&h.state().app, VisId::Word), Some(word(two)), "locked");
}

/// spec: vis.lock-all
#[test]
fn f_k_locks_every_open_panel_that_follows_on_what_each_shows_and_again_lets_them_all_go() {
  let mut a = squares(&[VisId::Word, VisId::Selection, VisId::Strips]);
  open(&mut a, VisId::BitPlanes);
  until(&mut a, VisId::BitPlanes, WORD);
  let tile = Lock::tile(545, 300);
  until(&mut a, VisId::Selection, tile);
  keys(&mut a, "fk");
  assert_eq!([VisId::Word, VisId::BitPlanes, VisId::Selection, VisId::Strips].map(|v| a.settings.board.panel(vis(v)).lock), [Some(WORD), Some(WORD), Some(tile), None]);
  assert_eq!(a.cursor, Some((545, 300)), "the cursor stays on the cells");
  assert!(said(&a).contains("Word") && said(&a).contains("Bit-planes") && said(&a).contains("Selection") && !said(&a).contains("Strips"), "{}", said(&a));
  // the word of two panels is framed once
  assert_eq!(a.held_places(), [(WORD, true), (tile, true)]);
  a.cursor = Some(OTHER);
  a.apply(Command::act("run.step"));
  for (v, l) in [(VisId::Word, WORD), (VisId::BitPlanes, WORD), (VisId::Selection, tile)] {
    until(&mut a, v, l);
  }
  // two panels on one word are one fetch
  assert_eq!(a.visuals.fetching.iter().filter(|f| matches!(f, Fetch::WordAt(..) | Fetch::Word)).count(), 1);
  // with one open, the rest are shut and those shut stay where they are
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::BitPlanes))));
  let other = Lock::word(OTHER.0, OTHER.1);
  until(&mut a, VisId::BitPlanes, other);
  keys(&mut a, "fk");
  assert_eq!([VisId::Word, VisId::BitPlanes, VisId::Selection].map(|v| a.lock_of(v)), [Some(WORD), Some(other), Some(tile)]);
  // with all shut, opened
  keys(&mut a, "fk");
  assert!([VisId::Word, VisId::BitPlanes, VisId::Selection].iter().all(|&v| a.lock_of(v).is_none()), "{}", said(&a));
  until(&mut a, VisId::Word, other);
  // with none that follows open, it says so
  for v in [VisId::Word, VisId::BitPlanes, VisId::Selection] {
    a.apply(Command::Panel(PanelCmd::Button(vis(v), "close")));
  }
  keys(&mut a, "fk");
  assert!(said(&a).contains("no panel that follows the cursor or the selection is open"), "{}", said(&a));
}

/// spec: vis.lock-find
#[test]
fn the_place_a_panel_holds_is_gone_to_by_its_name_or_p_g_at_the_scale_or_where_it_fits() {
  let mut a = squares(&[VisId::Word]);
  a.selected = Some(ghl::Rect::new(-400, 100, 5000, 700));
  open(&mut a, VisId::Selection);
  until(&mut a, VisId::Selection, Lock { x: -400, y: 100, w: 5000, h: 700 });
  keys(&mut a, "fk");
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  // the view far off, at 6 pixels a cell
  let far = |h: &mut H| {
    let a = &mut h.state_mut().app;
    a.view = ViewState::centred(-20_000, 9_000, Scale::Px(6));
    a.send_view();
    h.run_steps(2);
  };
  let middle = |h: &H, l: Lock| {
    // the place's middle, in the window
    let a = &h.state().app;
    let (w, hh) = a.viewport_px();
    let c = 1.0 / a.view.scale.cells_per_px();
    let (x0, y0) = a.view.pixel_of(w, hh, l.x, l.y);
    (x0 - c / 2.0 + l.w as f64 * c / 2.0 - w / 2.0, y0 - c / 2.0 + l.h as f64 * c / 2.0 - hh / 2.0)
  };
  far(&mut h);
  assert!(h.state().app.dynamic(&h.state().app.session.frame(), &h.state().app.session.status()).marks.held.is_empty(), "guard: the places are out of sight");
  click(&mut h, "Go to x 544, y 300 (Word)");
  let a = &h.state().app;
  assert_eq!(a.view.scale, Scale::Px(6), "at the scale it had");
  let (dx, dy) = middle(&h, WORD);
  assert!(dx.abs() < 1e-6 && dy.abs() < 1e-6, "in the middle: off by {dx}, {dy} pixels");
  assert_eq!((h.state().app.cursor, h.state().app.lock_of(VisId::Word)), (Some((545, 300)), Some(WORD)), "the cursor and the lock as they were");
  // P G, with a panel focused whose place does not fit: the largest scale that shows it whole
  far(&mut h);
  let big = h.state().app.lock_of(VisId::Selection).expect("locked");
  {
    let a = &mut h.state_mut().app;
    a.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Selection))));
    keys(a, "pg");
  }
  let a = &h.state().app;
  let (w, hh) = a.viewport_px();
  let c = 1.0 / a.view.scale.cells_per_px();
  assert!(big.w as f64 * c <= w && big.w as f64 * c * 2.0 > w - 8.0, "whole, and at twice the scale it would not be: {:?}", a.view.scale);
  let (x0, y0) = a.view.pixel_of(w, hh, big.x, big.y);
  assert!(x0 >= 0.0 && y0 >= STRIP as f64 && x0 + big.w as f64 * c <= w + 1.0 && y0 + big.h as f64 * c <= hh + 1.0, "all of it under the strip");
  let (dx, dy) = middle(&h, big);
  assert!(dx.abs() <= 1.0 && dy.abs() <= 1.0, "off by {dx}, {dy}");
  // a follow of the pattern ends: the view stays where it was asked for
  let a = &mut h.state_mut().app;
  a.apply(Command::act("view.follow"));
  assert!(a.follow.is_some(), "guard: following");
  keys(a, "pg");
  assert!(a.follow.is_none());
  // an open padlock holds no place to go to
  keys(a, "pk");
  let v = a.view;
  keys(a, "pg");
  assert!(a.view == v && said(a).contains("its padlock is open"), "{}", said(a));
}

/// The GPU's tiles: Lanes locked keeps its workgroup's tile while the cursor goes on.
/// spec: vis.lock
/// spec: vis.lock-aim
#[test]
fn lanes_locked_keeps_its_tile_of_the_gpus_grid() {
  let size = vec(1920.0, 1080.0);
  let (rs, hooks) = gpu_render_state();
  let mut engines = ghl::Config::default();
  engines.tuning.gpu.tile_shape = Some((2, 48, 16));
  engines.tuning.gpu.k12 = false;
  engines.tuning.gpu.variant_trials = false;
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines, settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_)))
    .expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return;
  }
  a.session.hold(Some(ghl::EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", "2048"));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 2048).expect("stepped");
  a.cursor = Some((545, 300));
  wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some_and(|u| u.0 == (545, 300))).expect("the cell read");
  open(&mut a, VisId::Lanes);
  place(&mut a, VisId::Lanes, 700.0, 80.0, VisId::Lanes.info().steps[1]);
  let holds = |a: &App, (x, y): (i64, i64)| shows(a, VisId::Lanes).is_some_and(|l| l.w == 64 && l.h == 48 && x >= l.x && x < l.x + 64 && y >= l.y && y < l.y + 48);
  wait(&mut a, Duration::from_secs(60), |a, _| holds(a, (545, 300))).expect("the tile under the cursor");
  let tile = shows(&a, VisId::Lanes).unwrap();
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Lanes))));
  assert_eq!(a.lock_of(VisId::Lanes), Some(tile));
  // the cursor elsewhere, and the run on: the tile of the same cells, its window the engine's
  a.cursor = Some((800, 420));
  for _ in 0..2 {
    a.apply(Command::value("run.step-n", "16"));
    a.session.settle();
    let g = a.session.status().generation;
    wait(&mut a, Duration::from_secs(60), |a, _| holds(a, (545, 300)) && drawn(a, VisId::Lanes).and_then(|d| d.got).is_some_and(|x| x.generation == g))
      .unwrap_or_else(|| panic!("the locked tile at {g}: {:?}", shows(&a, VisId::Lanes)));
  }
  let held = a.held_cells(VisId::Lanes).expect("held");
  assert_eq!(Some(held), shows(&a, VisId::Lanes), "framed where the grid has the tile now");
  let d = drawn(&a, VisId::Lanes).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<LanesData>().cloned()).unwrap();
  let row = |y: usize| (0..64).map(|x| d.frames[0][(y + d.k as usize) * d.ww() + 32 + x]).collect::<Vec<u8>>();
  let now = cells(&a, held);
  assert!((0..48).all(|y| row(y)[..] == now[y * 64..(y + 1) * 64]), "the window as loaded is the engine's cells there");
  // far outside the grid: said, and no other tile in its place
  a.apply(Command::Panel(PanelCmd::AimBegin(vis(VisId::Lanes), pos2(710.0, 90.0))));
  let v = a.view;
  a.view = ViewState::centred(1_000_000, 1_000_000, Scale::Px(2));
  a.apply(Command::Panel(PanelCmd::AimTo(pos2(960.0, 700.0), true)));
  a.apply(Command::Panel(PanelCmd::AimEnd));
  a.view = v;
  a.send_view();
  let why = |a: &App| drawn(a, VisId::Lanes).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<LanesData>().and_then(|d| d.why.clone()));
  wait(&mut a, Duration::from_secs(20), |a, _| why(a) == Some(ghl_ui::nodata::NoData::outside_grid())).unwrap_or_else(|| panic!("said: {:?}", why(&a)));
  // and opened, the cursor's tile again
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Lanes))));
  wait(&mut a, Duration::from_secs(20), |a, _| holds(a, (800, 420))).expect("the tile under the cursor");
  let (mut h, rs) = harness_on(a, rs);
  h.run_steps(2);
  drop((h, rs));
}

/// The frame of a held place, as it is drawn: `[x0, y0, x1, y1]` of what is within its lines, the
/// lines' width, and the padlock's square.
fn frame_of(m: HeldMark, size: [u32; 2], ppp: f32) -> ([f32; 4], f32, Option<[f32; 3]>) {
  let d = Marked { held: vec![m], ..Default::default() };
  let out = reticle::marks(&d, size, ppp);
  let (lines, lock) = out.held.split_at(4);
  let (top, bottom, left, right) = (&lines[0], &lines[1], &lines[2], &lines[3]);
  let t = left.w;
  assert_eq!((top.h, bottom.h, right.w), (t, t, t), "four lines of one width");
  assert_eq!((top.x, top.x + top.w, bottom.x, bottom.w), (left.x, right.x + t, top.x, top.w), "that meet at the corners");
  assert_eq!((top.y + t, bottom.y), (left.y, left.y + left.h));
  assert_eq!(out.padlocks.is_empty(), !m.shut, "a padlock where it is shut");
  if let Some(l) = lock.first() {
    let near = out.padlocks.iter().all(|r| r.x >= l.x && r.y >= l.y && r.x + r.w <= l.x + l.w && r.y + r.h <= l.y + l.h);
    assert!(near, "the padlock's strokes on its square");
  }
  ([left.x + t, top.y + t, right.x, bottom.y], t, lock.first().map(|l| [l.x, l.y, l.w]))
}

/// spec: vis.lock
#[test]
fn a_held_places_frame_is_just_outside_its_cells_and_its_padlock_stays_in_the_window() {
  let size = [1920, 1080];
  let mark = |x0: f32, y0: f32, x1: f32, y1: f32| HeldMark { x0, y0, x1, y1, shut: true };
  for ppp in [1.0f32, 1.25, 1.5, 2.0] {
    let line = ppp.round();
    // a word at 10 pixels a cell: a point of line about it, the padlock on its corner, over the line
    let (r, t, lock) = frame_of(mark(600.0, 400.0, 920.0, 410.0), size, ppp);
    assert_eq!((r, t), ([600.0, 400.0, 920.0, 410.0], line), "{ppp}: just outside the cells");
    let side = (14.0 * ppp).round();
    assert_eq!(lock, Some([600.0 - line, 400.0 - side, side]), "{ppp}: its square of 14 points on the upper line, at the left");
    // a word a fraction of a pixel high is found by its frame, about its middle
    let (r, ..) = frame_of(mark(600.0, 400.0, 602.0, 400.0), size, ppp);
    let least = (4.0 * ppp).round();
    assert_eq!((r[2] - r[0], r[3] - r[1]), (least, least), "{ppp}: four points of room at the least");
    assert!((r[0] + r[2] - 1202.0).abs() <= 2.0 && (r[1] + r[3] - 800.0).abs() <= 2.0, "{ppp}: {r:?} about its middle");
    // cut by the window's edges, or larger than the window: its padlock is in the window, clear of
    // the rulers and the strip
    for (x0, y0, x1, y1) in [(-50.0, -20.0, 30.0, 90.0), (1910.0, 1070.0, 2300.0, 1400.0), (-4096.0, -4096.0, 6016.0, 5176.0)] {
      let (_, _, lock) = frame_of(mark(x0, y0, x1, y1), size, ppp);
      let [x, y, s] = lock.unwrap();
      assert!(x >= (14.0 * ppp).round() && y >= (STRIP * ppp).round() && x + s <= 1920.0 && y + s <= 1080.0, "{ppp}: {lock:?} of {x0}, {y0}");
    }
  }
  // under a padlock in the pointer's hand: the frame alone
  let (_, _, lock) = frame_of(HeldMark { shut: false, ..mark(600.0, 400.0, 760.0, 405.0) }, size, 1.0);
  assert_eq!(lock, None);
}

/// spec: vis.lock
#[test]
fn the_frame_is_on_the_cells_at_every_scale_and_gone_where_none_of_them_is_in_the_window() {
  let mut a = squares(&[VisId::Word]);
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  let mark = |a: &App| a.dynamic(&a.session.frame(), &a.session.status()).marks.held.first().copied();
  let (w, h) = a.viewport_px();
  for scale in [Scale::Px(1), Scale::Px(2), Scale::Px(5), Scale::Px(32), Scale::Cells(2), Scale::Cells(8), Scale::Cells(64)] {
    a.view = ViewState::centred(560, 300, scale);
    let m = mark(&a).expect("in view");
    // the pixels whose middles lie in the cells, as they are drawn
    let cell = |px: f64, py: f64| a.view.cell_at(w, h, px, py);
    let inside = |(x, y): (i64, i64)| (544..576).contains(&x) && y == 300;
    let (mx, my) = (((m.x0 + m.x1) / 2.0) as f64, ((m.y0 + m.y1) / 2.0) as f64);
    if m.x1 > m.x0 && m.y1 > m.y0 {
      assert!(
        inside(cell(m.x0 as f64 + 0.5, my)) && inside(cell(m.x1 as f64 - 0.5, my)) && inside(cell(mx, m.y0 as f64 + 0.5)) && inside(cell(mx, m.y1 as f64 - 0.5)),
        "{scale:?}: {m:?}"
      );
      assert!(
        !inside(cell(m.x0 as f64 - 0.5, my)) && !inside(cell(m.x1 as f64 + 0.5, my)) && !inside(cell(mx, m.y0 as f64 - 0.5)) && !inside(cell(mx, m.y1 as f64 + 0.5)),
        "{scale:?}: {m:?}"
      );
    }
  }
  // out of the window on any side, or under the strip only: no frame
  for (x, y) in [(20_000, 300), (-20_000, 300), (560, 20_000), (560, -20_000)] {
    a.view = ViewState::centred(x, y, Scale::Px(2));
    assert_eq!(mark(&a), None, "at {x}, {y}");
  }
  // the clean view has no frame, nor a universe with the test card over it
  a.view = ViewState::centred(560, 300, Scale::Px(2));
  a.set_clean(true);
  assert_eq!(mark(&a), None);
  a.set_clean(false);
  assert!(mark(&a).is_some());
}

/// The four panels with padlocks at three steps and on no plate, at 4 pixels a cell: Word and
/// Selection locked on what they showed, Paths on a word the window's edge cuts, Bit-planes
/// following the cursor.
///
/// The run is held on the recursion, and on plain cells for its last generations: a race would
/// have a line in the readout while it goes on, and Selection has its strips from plain cells.
fn drawn_scene() -> App {
  let size = vec(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, ghl::EngineKind::Host);
  a.apply(Command::value("run.step-n", "2045"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2045).expect("stepped");
  hold(&mut a, ghl::EngineKind::HostCells);
  for g in 2046..=2048 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |_, f| f.generation == g).expect("stepped");
  }
  a.cursor = Some((545, 300));
  crate::common::opened_long_ago(&mut a);
  a.view = ViewState::centred(560, 300, Scale::Px(4));
  a.send_view();
  // (closed: the drawer would stand on the cells at the left)
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "close")));
  for (v, x, y, size) in [
    (VisId::Word, 1452.0, 80.0, VisId::Word.info().steps[1]),
    (VisId::BitPlanes, 1452.0, 420.0, VisId::BitPlanes.info().steps[1]),
    (VisId::Selection, 1500.0, 720.0, vec(300.0, 260.0)),
    (VisId::Paths, 400.0, 940.0, VisId::Paths.info().steps[0]),
  ] {
    open(&mut a, v);
    place(&mut a, v, x, y, size);
  }
  until(&mut a, VisId::Word, WORD);
  until(&mut a, VisId::Selection, Lock::tile(545, 300));
  for v in [VisId::Word, VisId::Selection] {
    a.apply(Command::Panel(PanelCmd::Lock(vis(v))));
  }
  a.cursor = Some((330, 215));
  until(&mut a, VisId::Paths, Lock::word(330, 215));
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Paths))));
  a.cursor = Some((610, 310));
  until(&mut a, VisId::BitPlanes, Lock::word(610, 310));
  wait(&mut a, Duration::from_secs(10), |a, _| a.under_cursor.is_some_and(|u| u.0 == (610, 310))).expect("the cell read");
  a.message = None;
  for g in a.visuals.got.values_mut() {
    g.at = -1e9;
  }
  a
}

/// spec: vis.lock
/// spec: vis.lock-aim
#[test]
fn the_locks_as_drawn() {
  let (mut h, rs) = harness(drawn_scene());
  away(&mut h);
  snapshot(&mut h, &rs, "vis_locked");
  // its padlock in the pointer's hand, over the cells
  let at = h.state().app.layout.panel(vis(VisId::BitPlanes)).unwrap().rect.center();
  hover(&mut h, at);
  let lock = control(&h, &unlocked(VisId::BitPlanes)).center();
  let to = at_cell(&h.state().app, (500, 270));
  assert!(free(&h.state().app, to), "guard: no panel over the cell");
  press_at(&mut h, lock);
  move_to(&mut h, lock, to);
  h.run_steps(30);
  // the panel in hand alone has its buttons, whatever the pointer passed over
  let buttons = |h: &H, v: VisId| has(h, &format!("The panel's settings ({})", v.name()));
  assert!(buttons(&h, VisId::BitPlanes) && !buttons(&h, VisId::Selection) && !buttons(&h, VisId::Word));
  snapshot(&mut h, &rs, "vis_lock_aim");
}

/// spec: vis.lock
/// spec: vis.freeze
/// spec: vis.detail
#[test]
fn maximized_its_marks_stand_in_its_head_before_the_five_buttons() {
  let mut a = drawn_scene();
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "max")));
  a.apply(Command::act("vis.hold"));
  a.apply(Command::act("run.step"));
  wait(&mut a, Duration::from_secs(10), |_, f| f.generation == 2049).expect("stepped");
  crate::common::opened_long_ago(&mut a);
  let (mut h, rs) = harness(a);
  // the pointer in its head: the five buttons are there too
  let p = h.state().app.layout.panel(vis(VisId::Word)).unwrap().rect;
  hover(&mut h, pos2(p.center().x, p.min.y + 20.0));
  let name = "Word";
  let x = |h: &H, label: &str| control(h, label);
  let marks = [
    x(&h, "Go to x 544, y 300 (Word)"),
    x(&h, &format!("Held still at generation 2,048: let the visuals go on ({name})")),
    x(&h, &locked(VisId::Word, "x 544, y 300")),
    x(&h, &format!("The panel's settings ({name})")),
  ];
  for w in marks.windows(2) {
    assert!(w[0].max.x < w[1].min.x + 0.5 && w[1].min.x - w[0].max.x < 9.0, "side by side, in this order: {marks:?}");
    assert!((w[0].center().y - w[1].center().y).abs() < 1.0, "on one line: {marks:?}");
  }
  let m = made(&mut h, VisId::Word);
  assert_eq!(m.draw.step, 3, "guard: at its last step");
  for (part, r) in m.marks.iter().filter(|x| x.1.is_positive()) {
    assert!(marks.iter().all(|k| !k.intersects(r.shrink(0.6))), "a mark of its {part:?} at {r:?} is on one of its head's: {marks:?}");
  }
  snapshot(&mut h, &rs, "vis_lock_max");
}

/// spec: vis.lock
#[test]
fn a_places_name_is_its_first_cell_whatever_the_part() {
  assert_eq!(place_words(VisId::Lanes, Lock { x: 512, y: -48, w: 64, h: 48 }), "x 512, y -48");
}
