//! The viewport (ui/spec.html, Viewport): the view moved by keys and by the pointer, held by the
//! cells of the frames against the universe's own, never by the view's fields alone.

mod common;

use std::time::Duration;

use common::*;
use egui::pos2;
use ghl_ui::{
  app::{Command, Message, PointerCmd, Refusal, Scale},
  keys::{Key, Mods},
};

/// The frame shows `view` (the app's, as the session takes it) and its cells are the universe's.
fn shows_its_view(app: &mut ghl_ui::app::App) -> ghl::live::View {
  let (w, h) = app.viewport_px();
  let want = app.view.placed(w, h).view;
  let f = wait(app, Duration::from_secs(2), |_, f| f.view == want).expect("the moved view is on screen");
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
  wait(&mut app, Duration::from_secs(2), |_, f| f.generation > 0).expect("playing");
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
  wait(&mut app, Duration::from_secs(5), |a, _| a.under_cursor.is_some_and(|u| u.0 == at)).expect("the reading under the cursor");
  let cell = &app.probe_lines()[0];
  assert!(cell.1.starts_with(&format!("({}, {})", at.0, at.1)), "the readings say where the cursor is: {cell:?}");
  // (that the cell, its word and the rulers are marked where a person sees them: tests/reticle.rs)
  let (w, h) = app.viewport_px();
  let (cx, cy) = app.view.pixel_of(w, h, c0.0 + 1, c0.1 + 1);
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  let m = d.cursor.expect("the cursor is handed to the renderer");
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
  assert!(lost.contains("to the left"), "the direction: {lost}");
  assert!(lost.contains("cells"), "and how far: {lost}");
  ch(&mut app, '0');
  run_for(&mut app, 0.3);
  assert!(app.lost().is_none(), "0 goes there");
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
    wait(&mut app, Duration::from_secs(5), |a, _| a.bbox.is_some_and(|x| x.0 == b)).unwrap_or_else(|| panic!("the box at generation {g}: {:?}, {b:?}", app.bbox));
    wait(&mut app, Duration::from_secs(5), |a, _| a.under_cursor == Some(((2, 1), s))).unwrap_or_else(|| panic!("the cell at generation {g}: {:?}, {s}", app.under_cursor));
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
