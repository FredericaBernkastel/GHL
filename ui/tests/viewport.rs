//! The viewport (ui/spec.html, Viewport): the view moved by keys and by the pointer, held by the
//! cells of the frames against the universe's own, never by the view's fields alone.

use crate::common;

use std::time::Duration;

use common::*;
use egui::pos2;
use ghl::Rect;
use ghl_ui::{
  app::{Command, Message, PointerCmd, Refusal, Scale, ViewState},
  keys::{Key, Mods},
};

/// The frame shows `view` (the app's, as the session takes it) and its cells are the universe's.
fn shows_its_view(app: &mut ghl_ui::app::App) -> ghl::live::View {
  let (w, h) = app.viewport_px();
  let want = app.view.placed(w, h).view;
  let f = wait(app, Duration::from_secs(30), |_, f| f.view == want).expect("the moved view is on screen");
  let (cells, uni) = frame_and_universe(app, &f);
  assert_eq!(cells, uni, "every cell of the frame is the universe's at its generation");
  want
}

/// spec: view.pan
#[test]
fn the_arrows_move_the_view_by_a_tenth_of_its_width() {
  let mut app = app();
  let before = shows_its_view(&mut app);
  press(&mut app, Key::Right);
  app.apply(Command::KeyUp(Key::Right));
  let after = shows_its_view(&mut app);
  let (w, _) = app.viewport_px();
  let px_per_cell = app.view.scale.level().1;
  let moved = (after.x - before.x) as f64;
  assert!((moved - w / 10.0 / px_per_cell).abs() <= 1.0, "a tenth of the width: {moved} cells");
  assert_eq!(after.y, before.y);

  // and while playing, the moved view is on screen within two frames
  press(&mut app, Key::Space);
  wait(&mut app, Duration::from_secs(30), |_, f| f.generation > 0).expect("playing");
  press(&mut app, Key::Down);
  app.apply(Command::KeyUp(Key::Down));
  let (pw, ph) = app.viewport_px();
  let want = app.view.placed(pw, ph).view;
  let seq0 = app.session.frame().seq;
  let f = wait(&mut app, Duration::from_millis(500), |_, f| f.view == want).expect("on screen");
  assert!(f.seq <= seq0 + 3, "within two frames or so: {} frames later", f.seq - seq0);
}

/// spec: view.page
#[test]
fn shift_and_an_arrow_pan_by_a_screen() {
  let mut app = app();
  let (w, h) = app.viewport_px();
  // the column at the right edge goes to the left edge
  let right_col = app.view.cell_at(w, h, w - 1.0, h / 2.0).0;
  press_mods(&mut app, Key::Right, Mods::SHIFT);
  let left_col = app.view.cell_at(w, h, 0.0, h / 2.0).0;
  assert!((left_col - right_col).abs() <= 1, "the column at one edge is at the other: {right_col} then {left_col}");
  shows_its_view(&mut app);
}

/// spec: view.zoom
#[test]
fn equals_and_minus_zoom_by_two_about_the_cursor() {
  let mut app = app();
  ch(&mut app, 'c');
  let c = app.cursor.expect("the cell cursor");
  let (w, h) = app.viewport_px();
  let px_before = app.view.pixel_of(w, h, c.0, c.1);
  let s0 = app.view.scale;
  ch(&mut app, '=');
  assert_eq!(app.view.scale, s0.zoom_in(), "twice the scale");
  let px_after = app.view.pixel_of(w, h, c.0, c.1);
  assert!((px_after.0 - px_before.0).abs() <= 2.0 && (px_after.1 - px_before.1).abs() <= 2.0, "the cell under the cursor stays under it");
  ch(&mut app, '-');
  ch(&mut app, '-');
  shows_its_view(&mut app);
}

/// spec: view.fit
#[test]
fn zero_fits_the_live_cells_whole_in_the_free_region() {
  let mut app = app();
  for _ in 0..4 {
    ch(&mut app, '-');
  }
  ch(&mut app, '0');
  let b = app.session.with(|u| u.bounding_box()).expect("live cells");
  let (w, h) = app.viewport_px();
  let s = app.scale as f64;
  let f = app.layout.free;
  let (a, z) = (app.view.pixel_of(w, h, b.x, b.y), app.view.pixel_of(w, h, b.x + b.w as i64 - 1, b.y + b.h as i64 - 1));
  let cell = 1.0 / app.view.scale.cells_per_px();
  assert!(a.0 - cell / 2.0 >= f.min.x as f64 * s - 1.0 && a.1 - cell / 2.0 >= f.min.y as f64 * s - 1.0, "the box's corner inside the free region");
  assert!(z.0 + cell / 2.0 <= f.max.x as f64 * s + 1.0 && z.1 + cell / 2.0 <= f.max.y as f64 * s + 1.0, "and its far corner");
  // the largest whole scale: one more pixel a cell would not hold it
  if let Scale::Px(n) = app.view.scale {
    let n1 = (n + 1) as f64;
    assert!(b.w as f64 * n1 > f.width() as f64 * s || b.h as f64 * n1 > f.height() as f64 * s, "{n} pixels a cell is the largest that holds it");
  }
  shows_its_view(&mut app);
}

/// spec: view.one
#[test]
fn one_shows_a_pixel_a_cell_about_the_cursor() {
  let mut app = app();
  ch(&mut app, 'c');
  let c = app.cursor.expect("cursor");
  ch(&mut app, '1');
  assert_eq!(app.view.scale, Scale::Px(1));
  let (w, h) = app.viewport_px();
  let p = app.view.pixel_of(w, h, c.0, c.1);
  assert!(p.0 >= 0.0 && p.0 < w && p.1 >= 0.0 && p.1 < h, "the cell under the cursor is where it was");
  shows_its_view(&mut app);
}

/// spec: view.cursor
#[test]
fn c_puts_a_cell_cursor_that_the_arrows_move_cell_by_cell() {
  let mut app = app();
  assert!(app.cursor.is_none(), "guard: no cursor at the start");
  ch(&mut app, 'c');
  let c0 = app.cursor.expect("a mark on one cell");
  press(&mut app, Key::Right);
  app.apply(Command::KeyUp(Key::Right));
  press(&mut app, Key::Down);
  app.apply(Command::KeyUp(Key::Down));
  assert_eq!(app.cursor, Some((c0.0 + 1, c0.1 + 1)), "cell by cell");
  // the readings under the cursor give its coordinates
  let at = (c0.0 + 1, c0.1 + 1);
  wait(&mut app, Duration::from_secs(30), |a, _| a.under_cursor.is_some_and(|u| u.0 == at)).expect("the reading under the cursor");
  let cell = &app.probe_lines()[0];
  assert!(cell.1.starts_with(&format!("({}, {})", at.0, at.1)), "the readings say where the cursor is: {cell:?}");
  // (that the cell, its word and the rulers are marked where a person sees them: tests/reticle.rs)
  let (w, h) = app.viewport_px();
  let (cx, cy) = app.view.pixel_of(w, h, c0.0 + 1, c0.1 + 1);
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  let m = d.marks.cursor.expect("the cursor is handed to the renderer");
  assert!((m.cell[0] + m.cell[2] / 2.0 - cx as f32).abs() < 0.5 && (m.cell[1] + m.cell[3] / 2.0 - cy as f32).abs() < 0.5, "on the cell it went to: {m:?}");
  // the view follows the cursor at the edge
  let before = app.view;
  for _ in 0..(w as i64) {
    press(&mut app, Key::Right);
    app.apply(Command::KeyUp(Key::Right));
  }
  let c = app.cursor.unwrap();
  let p = app.view.pixel_of(w, h, c.0, c.1);
  assert!(p.0 < w && p.0 >= 0.0, "the cursor is still in view");
  assert_ne!(app.view, before, "the view followed it");
}

/// spec: view.goto
#[test]
fn a_cell_named_is_at_the_centre_with_the_cursor_on_it() {
  let mut app = app();
  app.apply(Command::value("view.goto", "2^60,-1024"));
  assert_eq!(app.cursor, Some((1 << 60, -1024)));
  let (w, h) = app.viewport_px();
  assert_eq!(app.view.cell_at(w, h, w / 2.0, h / 2.0), (1 << 60, -1024), "at the viewport's centre, at any distance");
  shows_its_view(&mut app);
  app.apply(Command::value("view.goto", "2^62,0"));
  assert!(matches!(app.message, Some(Message::Refusal(Refusal::Value { .. }))), "a cell outside the universe is refused");
}

/// spec: view.follow
#[test]
fn w_follows_a_glider_for_a_hundred_thousand_generations() {
  let mut app = app_with(scratch("glider-follow.rle", GLIDER.as_bytes()));
  // fitted, the glider is at the largest scale: four pixels a cell shows it moving
  for _ in 0..4 {
    ch(&mut app, '-');
  }
  ch(&mut app, 'w');
  assert!(app.follow.is_some());
  app.apply(Command::value("run.stride", "64"));
  press(&mut app, Key::Space);
  wait(&mut app, Duration::from_secs(60), |_, f| f.generation >= 100_000).expect("100,000 generations");
  press(&mut app, Key::Space);
  run_for(&mut app, 0.2);
  // what is on screen: the frame's own box, in the view it was cut for
  let f = app.session.frame();
  let b = f.layers.iter().find(|l| l.name == "bounding box").and_then(|l| l.marks.first()).map(|m| m.rect).expect("the box of the frame on screen");
  let v = f.view;
  assert!(
    b.x >= v.x && b.y >= v.y && b.x + b.w as i64 <= v.x + v.w as i64 && b.y + b.h as i64 <= v.y + v.h as i64,
    "the glider is in the frame's view at generation {}: {b:?} in {v:?}",
    f.generation
  );
  // the first key that pans stops it
  press(&mut app, Key::Left);
  assert!(app.follow.is_none());
}

/// spec: view.lost
#[test]
fn an_empty_view_says_where_the_pattern_is_and_zero_goes_there() {
  let mut app = app();
  app.apply(Command::value("view.goto", "100000,0"));
  app.bbox = None;
  run_for(&mut app, 0.5);
  let lost = app.lost().expect("the view has no live cell");
  let far = lost.far.expect("where it is");
  assert!(far.starts_with("The pattern is ") && far.ends_with(" cells to the left"), "the direction, and how far: {far}");
  ch(&mut app, '0');
  run_for(&mut app, 0.3);
  assert!(app.lost().is_none(), "0 goes there");
}

/// The distance is that from the window's last cell to the nearest of the box, whatever the scale: one for a pattern that touches the window
/// from outside, and there is none for one with a cell's column and row in it.
/// spec: view.lost
#[test]
fn how_far_off_the_pattern_is_is_counted_from_the_windows_last_cell_on_every_side() {
  let mut a = app();
  for scale in [Scale::Px(64), Scale::Px(1), Scale::Cells(3)] {
    a.view = ViewState::centred(1000, -500, scale);
    let (w, h) = a.viewport_px();
    let last = (1i64 << scale.level().0) - 1;
    let ((x0, y0), (x1, y1)) = (a.view.cell_at(w, h, 0.0, 0.0), a.view.cell_at(w, h, w - 1.0, h - 1.0));
    let (x1, y1) = (x1 + last, y1 + last);
    let (mx, my) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let mut far = |x: i64, y: i64| {
      a.bbox = Some((Some(Rect::new(x, y, 3, 3)), a.now));
      a.lost().map(|l| l.far.expect("where it is"))
    };
    for (at, words) in [
      ((x0 - 3, my), Some("1 cell to the left")),
      ((x0 - 5, my), Some("3 cells to the left")),
      ((x0 - 2, my), None),
      ((x1 + 1, my), Some("1 cell to the right")),
      ((x1 + 3, my), Some("3 cells to the right")),
      ((x1, my), None),
      ((mx, y0 - 3), Some("1 cell up")),
      ((mx, y0 - 2), None),
      ((mx, y1 + 1), Some("1 cell down")),
      ((mx, y1 + 1002), Some("1,002 cells down")),
      ((mx, y1), None),
      ((x0 - 3, y0 - 4), Some("1 cell to the left and 2 cells up")),
    ] {
      assert_eq!(far(at.0, at.1), words.map(|w| format!("The pattern is {w}")), "{scale:?}, a box at {at:?} of a window from {x0}, {y0} to {x1}, {y1}");
    }
  }
}

/// What has left the window before it is followed, the view goes to first, and it stays there from then on: a glider paused far away, and one
/// so fast that it is gone by the first frame that says where it is.
/// spec: view.follow
#[test]
fn what_is_out_of_the_window_when_it_is_followed_is_gone_to_first() {
  let mut a = app_with(scratch("glider-gone.rle", GLIDER.as_bytes()));
  let seen = |a: &ghl_ui::app::App| {
    let f = a.session.frame();
    let b = f.layers.iter().find(|l| l.name == "bounding box").and_then(|l| l.marks.first()).map(|m| m.rect)?;
    let (w, h) = a.viewport_px();
    let (px, py) = a.view.pixel_of(w, h, b.x + 1, b.y + 1);
    Some(px >= 0.0 && py >= 0.0 && px < w && py < h)
  };
  let (w, _) = a.viewport_px();
  a.view.pan_px(5.0 * w, 0.0);
  a.apply(Command::act("view.follow"));
  wait(&mut a, Duration::from_secs(10), |a, _| a.follow.is_some_and(|f| f.start.is_some())).expect("the first frame with its box");
  assert_eq!((seen(&a), a.lost().is_none()), (Some(true), true), "paused: the view is where it is");
  a.apply(Command::value("run.step-n", "4000"));
  wait(&mut a, Duration::from_secs(20), |a, f| f.generation == 4000 && a.long.is_none()).expect("a thousand cells on");
  run_for(&mut a, 0.3);
  assert_eq!((seen(&a), a.lost().is_none()), (Some(true), true), "and with it from then on");
  // (followed once it has gone on by itself)
  a.apply(Command::act("view.follow"));
  assert!(a.follow.is_none(), "guard");
  a.apply(Command::value("run.step-n", "4000"));
  wait(&mut a, Duration::from_secs(20), |a, f| f.generation == 8000 && a.long.is_none()).expect("another thousand cells on");
  a.apply(Command::act("view.follow"));
  wait(&mut a, Duration::from_secs(10), |a, _| a.follow.is_some_and(|f| f.start.is_some())).expect("the first frame with its box");
  run_for(&mut a, 0.3);
  assert_eq!((seen(&a), a.lost().is_none()), (Some(true), true));
}

/// While the view follows what moves, it is held against the box it followed last, and not against the one read four times a second, which
/// a fast glider leaves behind at once.
/// spec: view.lost
/// spec: view.follow
#[test]
fn a_view_that_follows_what_moves_is_never_said_to_be_empty() {
  let mut a = app_with(scratch("glider-followed.rle", GLIDER.as_bytes()));
  a.apply(Command::act("view.follow"));
  assert!(a.follow.is_some(), "guard");
  // (4,096 generations a second: a thousand cells on in each)
  (0..6).for_each(|_| ch(&mut a, ']'));
  a.apply(Command::act("run.play"));
  let (mut last, mut seen, mut left) = (0, 0, 0);
  let came = wait(&mut a, Duration::from_secs(60), |a, f| {
    assert!(a.lost().is_none(), "at generation {}: {:?}, the box read last {:?}", f.generation, a.lost(), a.bbox);
    seen += (f.generation > last) as usize;
    last = last.max(f.generation);
    // (until it has gone further than the window is wide between two reads of the box)
    let read = a.bbox.and_then(|b| b.0).map_or(0, |b| b.x);
    left += (a.follow.and_then(|f| f.at).is_some_and(|b| b.x - read > 40)) as usize;
    seen >= 100 && left >= 10 && read > 100
  });
  assert!(came.is_some(), "guard: a hundred frames of the run: {seen}, to generation {last}, the box read last left behind in {left}: {:?}", a.bbox);
}

/// A pattern the view follows dies out: the window says that nothing is alive, and not that it lies anywhere.
/// spec: view.lost
/// spec: view.follow
#[test]
fn a_followed_pattern_that_dies_is_said_to_be_dead() {
  let mut a = app_with(scratch("dies-followed.rle", b"x = 1, y = 1, rule = B3/S23\no!\n"));
  a.apply(Command::act("view.follow"));
  wait(&mut a, Duration::from_secs(20), |a, _| a.follow.is_some_and(|f| f.at.is_some())).expect("followed");
  a.apply(Command::act("run.step"));
  let died = wait(&mut a, Duration::from_secs(20), |a, _| a.lost().is_some_and(|l| l.why == ghl_ui::nodata::NoData::nothing_alive()));
  assert!(died.is_some() && a.follow.is_some(), "{:?}", a.lost());
}

/// Where the box reaches over the window and none of its cells is there, the window says so all the same, and that the pattern lies round it.
/// spec: view.lost
#[test]
fn a_view_between_the_patterns_cells_says_that_it_is_empty() {
  use ghl_ui::app::light::LightStats;
  let mut a = app();
  a.apply(Command::act("view.fit"));
  run_for(&mut a, 0.5);
  assert!(a.lost().is_none());
  let empty = |empty: bool| Command::Stats(LightStats { empty, ..Default::default() });
  // the gliders of a stream pass through it: empty for moments, of which nothing is said
  for _ in 0..4 {
    a.apply(empty(true));
    a.tick(a.now + 0.6);
    assert!(a.lost().is_none());
    a.apply(empty(false));
    a.tick(a.now + 0.1);
  }
  a.apply(empty(true));
  let (st, seq) = (a.session.status(), a.session.frame().seq);
  assert!(a.stirs(&st, seq, seq).lasts(), "the window is looked at till it is to be said");
  a.tick(a.now + 0.5);
  a.apply(empty(true));
  a.tick(a.now + 0.51);
  let lost = a.lost().expect("no live cell in it for a second");
  assert_eq!(lost.far.as_deref(), Some("The pattern lies all round it"));
  a.apply(empty(false));
  assert!(a.lost().is_none(), "one lives again");
  // the cell cursor put there and taken away moves no view, and the words stay
  a.apply(empty(true));
  a.tick(a.now + 1.1);
  assert!(a.lost().is_some(), "guard");
  let v = a.view;
  a.cursor = Some(a.view.cell_at(a.viewport_px().0, a.viewport_px().1, 300.0, 300.0));
  a.apply(Command::act("view.cursor"));
  assert!(a.cursor.is_none() && a.view == v && a.lost().is_some(), "{:?}, {:?}", a.cursor, a.lost());
  a.apply(empty(false));
  // from an empty place outside the box 0 goes to the whole pattern, and nothing more is said of the view before
  a.apply(Command::value("view.goto", "100000,0"));
  a.apply(empty(true));
  a.tick(a.now + 1.5);
  assert!(a.lost().is_some_and(|l| l.far.is_some_and(|f| f.ends_with(" to the left"))));
  ch(&mut a, '0');
  assert!(a.lost().is_none(), "{:?}", a.lost());
}

/// The window says it, in the middle of what no panel covers, and how far off the pattern is as it runs with no build of the chrome; its
/// control goes there as 0 does, and the words go. Over a universe with nothing alive it leads to another pattern.
/// spec: view.lost
#[test]
fn the_window_says_that_the_view_is_empty_where_the_pattern_is_and_leads_there() {
  use common::e2e::*;
  use egui_kittest::kittest::Queryable;
  use ghl_ui::app::scene::Slot;
  let said = |h: &egui_kittest::Harness<'static, World>, of: &str| h.query_by_label_contains(of).is_some();
  let far = |h: &egui_kittest::Harness<'static, World>| {
    let a = &h.state().app;
    let (f, st) = a.frame();
    a.dynamic(&f, &st).slots.into_iter().find(|s| s.0 == Slot::Lost).map(|s| s.1)
  };
  let mut a = app_with(scratch("glider-lost.rle", GLIDER.as_bytes()));
  a.apply(Command::value("view.goto", "8000,-3000"));
  run_for(&mut a, 0.3);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  assert!(said(&h, "No live cells in view"));
  assert!(far(&h).is_some_and(|t| t.contains(" cells to the left and ") && t.ends_with(" cells down")), "{:?}", far(&h));
  // its place: under the reticle, which is about the cell gone to, with no tile's cross in it
  let place = |h: &egui_kittest::Harness<'static, World>| h.state().out_slots.iter().find(|s| s.slot == Slot::Lost).expect("the line's place").rect.center();
  let reticle = |h: &egui_kittest::Harness<'static, World>| {
    let a = &h.state().app;
    let (f, st) = a.frame();
    let r = a.dynamic(&f, &st).marks.reticle.expect("the universe has the focus");
    (pos2(r.at[0], r.at[1]), ghl_ui::compose::reticle::reach(r.cell, 1.0))
  };
  let layout = h.state().app.layout.clone();
  let (free, c, (at, out)) = (layout.free, place(&h), reticle(&h));
  assert!(out > 80.0, "guard: about a cell of 64 pixels: {out}");
  assert!((c.x - at.x).abs() < 1.0 && c.y > at.y + out && free.contains(c), "{c:?} under {at:?} in {free:?}");
  let words = layout.nothing(pos2(at.x.round(), at.y.round()), out.ceil(), ghl_ui::layout::NOTHING);
  assert!(words.contains(c));
  let out = h.state().app.lighting(1.0).crosses.expect("crosses").out;
  assert!(out.iter().any(|r| r[0] <= words.min.x && r[1] <= words.min.y && r[2] >= words.max.x && r[3] >= words.max.y), "{words:?} among {out:?}");
  snapshot(&mut h, &rs, "view_lost");
  // (a run on: the number moves, and egui builds nothing for it)
  let built = h.state().app.scene();
  let before = far(&h);
  h.state_mut().app.apply(Command::value("run.step-n", "4000"));
  wait(&mut h.state_mut().app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 4000).expect("stepped");
  wait(&mut h.state_mut().app, Duration::from_secs(20), |a, _| a.lost().and_then(|l| l.far) != before).expect("a thousand cells on");
  assert_eq!(h.state().app.scene().nothing, built.nothing, "and the chrome says the same");
  h.run_steps(2);
  // (the strip has a tool of that name too)
  let fit = h.get_all_by_label("Fit the pattern").map(|n| n.rect()).find(|r| words.contains_rect(*r)).expect("its control, under the words");
  common::vis::click_at(&mut h, fit.center());
  h.run_steps(3);
  assert!(!said(&h, "No live cells in view") && far(&h).is_none(), "gone: {:?}", h.state().app.lost());
  // with no cursor the reticle rests in the middle of what no panel covers, and the words are under it there
  let a = &mut h.state_mut().app;
  a.apply(Command::value("view.goto", "8000,-3000"));
  a.cursor = None;
  a.tick(a.now + 0.02);
  h.run_steps(3);
  let (c, (at, out)) = (place(&h), reticle(&h));
  assert!((at - free.center()).length() <= 1.0 && out == ghl_ui::layout::RETICLE, "guard: {at:?}, {out}");
  assert!((c.x - at.x).abs() < 1.0 && c.y > at.y + out, "{c:?} under {at:?}");
  // and with the cursor close by a panel they are as near under it as the longest sentence has room for
  let a = &mut h.state_mut().app;
  let (free, (w, hh)) = (a.layout.free, a.viewport_px());
  a.apply(Command::value("view.goto", "123456789012,-123456789012"));
  a.cursor = Some(a.view.cell_at(w, hh, free.min.x as f64 + 40.0, free.center().y as f64));
  a.tick(a.now + 0.02);
  h.run_steps(3);
  let slot = h.state().out_slots.iter().find(|s| s.slot == Slot::Lost).expect("the line's place").rect;
  let wide = common::vis::with_pen(&mut h, |pen| pen.width(ghl_ui::compose::chrome::FaceId::VisBody, "The pattern is 123,456,789,000 cells to the left and 123,456,789,000 cells down", 0.0));
  assert!(slot.width() >= wide && slot.min.x >= free.min.x, "{slot:?} for {wide} in {free:?}");
  // nothing alive at all
  let mut a = app_with(scratch("dead.rle", b"x = 1, y = 1, rule = B3/S23\no!\n"));
  a.apply(Command::value("run.step-n", "2"));
  wait(&mut a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 2 && a.lost().is_some()).expect("it died");
  let (mut h, _) = harness(a);
  h.run_steps(3);
  assert!(said(&h, "Nothing is alive") && far(&h).is_none());
  assert!(!h.state().app.library.typing, "guard");
  click(&mut h, "Open another pattern");
  h.run_steps(2);
  let a = &h.state().app;
  assert!(a.library.typing && a.focus == ghl_ui::app::Focus::Panel(ghl_ui::board::PanelId::Drawer), "the library is there, to be typed into: {:?}", a.focus);
}

/// Asked for the box of the live cells, the engine has every epoch of the second that follows find it. So of a run on the GPU whose box stays it
/// is asked for ever less often, and four times a second as ever where that says something of now: from the moment the view leaves the
/// pattern, however long the wait already begun, and once another engine holds the run.
/// spec: view.lost
#[test]
fn the_box_of_a_run_on_the_gpu_is_read_seldom_while_the_view_shows_the_pattern() {
  let (_rs, hooks) = common::e2e::gpu_render_state();
  let size = vec(1280.0, 720.0);
  let mut a = ghl_ui::app::App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::default(), settings: settings(), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_))).expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return;
  }
  // how often it was read in so many seconds of the run
  let read = |a: &mut ghl_ui::app::App, secs: f64| {
    let (t0, base) = (std::time::Instant::now(), a.now);
    let (mut n, mut last) = (0, a.bbox.map(|b| b.1));
    while t0.elapsed().as_secs_f64() < secs {
      a.tick(base + t0.elapsed().as_secs_f64());
      if a.bbox.map(|b| b.1) != last {
        (n, last) = (n + 1, a.bbox.map(|b| b.1));
      }
      std::thread::sleep(Duration::from_millis(2));
    }
    n
  };
  // and the seconds three more reads take: some fourteen at the pace of a box that stayed for three seconds (a wait of two and more, twice
  // that, eight), and under one as often as ever, however much longer each takes on a machine at work
  let three = |a: &mut ghl_ui::app::App| {
    let (t0, mut n, mut last) = (std::time::Instant::now(), 0, a.bbox.map(|b| b.1));
    wait(a, Duration::from_secs(60), |a, _| {
      let now = a.bbox.map(|b| b.1);
      n += (now != last) as usize;
      last = now;
      n >= 3
    })
    .expect("three reads");
    t0.elapsed().as_secs_f64()
  };
  a.session.hold(Some(ghl::EngineKind::GpuSharedTile));
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(20), |a, _| a.session.status().holder == ghl::EngineKind::GpuSharedTile && a.bbox.is_some()).expect("the GPU holds the run");
  let seen = read(&mut a, 3.5);
  assert!(seen <= 5, "in some three seconds of a run whose box stays: a quarter of a second after the first, then half a second, one, two: {seen}");
  // (the wait begun is of two seconds and more)
  a.apply(Command::value("view.goto", "100000,0"));
  let away = three(&mut a);
  assert!(away < 7.0, "the view shows none of it: three reads in {away:.1} s");
  ch(&mut a, '0');
  read(&mut a, 3.5);
  a.session.hold(Some(ghl::EngineKind::HostCells));
  wait(&mut a, Duration::from_secs(20), |a, _| a.session.status().holder == ghl::EngineKind::HostCells).expect("plain cells hold the run");
  let host = three(&mut a);
  assert!(host < 7.0, "the host's own box costs nothing: three reads in {host:.1} s");
}

/// The box of the live cells, by which an empty view says where the pattern is, and the cell under
/// the cursor are read again when the universe that stands was stepped by hand.
/// spec: view.lost
/// spec: probe.cell
#[test]
fn stepped_by_hand_the_box_and_the_cell_under_the_cursor_are_of_the_generation_that_stands() {
  let mut app = app_with(scratch("glider-steps.rle", GLIDER.as_bytes()));
  app.cursor = Some((2, 1));
  let mut states = Vec::new();
  for (n, g) in [("1", 1), ("1", 2), ("2", 4), ("64", 68), ("40000", 40_068)] {
    app.apply(Command::value("run.step-n", n));
    wait(&mut app, Duration::from_secs(30), |a, f| a.long.is_none() && f.generation == g).expect("stepped");
    let (b, s) = app.session.with(|u| {
      let mut s = [0u8; 1];
      u.read_region(ghl::Rect::new(2, 1, 1, 1), &mut s);
      (u.bounding_box(), s[0])
    });
    wait(&mut app, Duration::from_secs(30), |a, _| a.bbox.is_some_and(|x| x.0 == b)).unwrap_or_else(|| panic!("the box at generation {g}: {:?}, {b:?}", app.bbox));
    wait(&mut app, Duration::from_secs(30), |a, _| a.under_cursor == Some(((2, 1), s))).unwrap_or_else(|| panic!("the cell at generation {g}: {:?}, {s}", app.under_cursor));
    states.push(s);
  }
  assert!(states.contains(&0) && states.contains(&1), "guard: it lived and died: {states:?}");
  // and then nothing more is read
  let read = app.bbox;
  run_for(&mut app, 1.0);
  assert_eq!(app.bbox, read);
}

/// spec: view.keep
#[test]
fn a_kept_view_comes_back_with_its_corner_scale_and_cursor() {
  let mut app = app();
  ch(&mut app, 'c');
  ch(&mut app, '=');
  ch(&mut app, 'm');
  ch(&mut app, '3');
  let (v, c) = (app.view, app.cursor);
  press_mods(&mut app, Key::Right, Mods::SHIFT);
  ch(&mut app, '-');
  ch(&mut app, '-');
  ch(&mut app, 'c');
  assert_ne!(app.view, v);
  ch(&mut app, '\'');
  ch(&mut app, '3');
  assert_eq!(app.view, v, "the corner and the scale");
  assert_eq!(app.cursor, c, "and the cursor");
  shows_its_view(&mut app);
}

/// spec: view.pointer
#[test]
fn a_drag_moves_the_cells_with_the_pointer_and_the_wheel_zooms_about_it() {
  let mut app = app();
  let (w, h) = app.viewport_px();
  let under = app.view.cell_at(w, h, 400.0, 300.0);
  app.apply(Command::Pointer(PointerCmd::Drag(egui::vec2(50.0, 20.0))));
  assert_eq!(app.view.cell_at(w, h, 450.0, 320.0), under, "the cell moved with the pointer");
  let at = pos2(700.0, 500.0);
  let under = app.view.cell_at(w, h, 700.0, 500.0);
  app.apply(Command::Pointer(PointerCmd::Wheel(1.0, at)));
  let now = app.view.cell_at(w, h, 700.0, 500.0);
  assert!((now.0 - under.0).abs() <= 1 && (now.1 - under.1).abs() <= 1, "the wheel zooms about the pointer");
  shows_its_view(&mut app);
}
