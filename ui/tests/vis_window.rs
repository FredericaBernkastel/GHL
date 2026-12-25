//! Phase 4, a visual in a window of its own, minimized and maximized (ui/spec.html, Anatomy of the
//! window: A panel): its data go where its panel goes, laid out for the size it has there.

use crate::common;

use std::time::Duration;

use common::{
  e2e::*,
  vis::{place, squares_on_cells, vis, H, WORD},
  *,
};
use egui::{pos2, Pos2};
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    locks::Aim,
    visuals::{word_rows, Fetch, VisDraw},
    App, Command, PanelCmd,
  },
  board::Lock,
  layout::{Shown, STRIP},
  vis::{VisId, WordData, DRAWN},
};

/// The squares at generation 2,048, held on plain cells, and `v` open in its place at the right.
fn squares(v: VisId) -> App {
  let mut a = squares_on_cells(&[v]);
  place(&mut a, v, 1200.0, 80.0, v.info().steps[1]);
  a
}

fn word(d: &VisDraw) -> Option<&WordData> {
  d.got.as_ref()?.data.downcast_ref()
}

/// Wait for a visual's data of the generation the universe stands at, `up` rows either side.
fn until(a: &mut App, draw: impl Fn(&App) -> Option<VisDraw>, up: usize) -> WordData {
  a.session.settle();
  let g = a.session.status().generation;
  let data = |a: &App| draw(a).and_then(|d| word(&d).cloned());
  wait(a, Duration::from_secs(20), |a, _| data(a).is_some_and(|d| d.generation == g && d.up == up)).expect("the word's data of this generation");
  data(a).unwrap()
}

/// A window of a panel's own has no HDR output: on a display in HDR its white is Windows' own, whatever the main window's paper white is,
/// and its lamps are as bright, and of the hue, they have without.
/// spec: frame.panel-undock
/// spec: light.sdr
#[test]
fn a_window_of_its_own_on_a_display_in_hdr_is_lit_at_windows_own_white() {
  let size = egui::vec2(560.0, 320.0);
  let app = |hdr: bool| {
    let mut a = squares(VisId::Word);
    if hdr {
      a.apply(Command::Display(ghl_ui::app::light::Display::hdr(1000.0, 200.0)));
      (a.settings.light.hdr, a.settings.light.paper) = (true, Some(300.0));
    }
    a
  };
  let id = ghl_ui::board::PanelId::Console;
  let (mut h, rs) = harness_window(app(false), id, size);
  h.run_steps(4);
  prepare(&mut h, &rs);
  let sdr = h.render().expect("the window rendered");
  let (mut h, rs) = harness_window_hdr(app(true), id, size);
  h.run_steps(4);
  assert!(h.state().app.levels().hdr && h.state().app.paper() == 300.0, "guard");
  let p = nits(&mut h, &rs);
  let most = p.px.iter().map(|c| c[0].max(c[1]).max(c[2]) * 80.0).fold(0.0, f32::max);
  let white = sdr.pixels().map(|c| c.0[0].max(c.0[1]).max(c.0[2])).max().unwrap();
  let as_shown = |l: f32| 255.0 * ghl_ui::compose::theme::from_linear((l / (200.0 / 80.0)).max(0.0));
  assert!((as_shown(most / 80.0) - white as f32).abs() <= 2.0, "its brightest: {most} nits, {white} of 255 without HDR");
  let bars: Vec<egui::Rect> = h.state().lamps.iter().filter_map(|l| l.bar).collect();
  assert!(!bars.is_empty(), "guard: a lamp is on");
  for b in bars {
    let (x, y) = (b.center().x as u32, b.center().y as u32);
    let (got, want) = (p.at(x, y), sdr.get_pixel(x, y).0);
    assert!((0..3).all(|k| (as_shown(got[k]) - want[k] as f32).abs() <= 2.0), "the lamp at {x}, {y}: {:?}, {want:?} without HDR", got.map(as_shown));
  }
}

/// The cells of a rectangle as the engine holds them.
fn cells(a: &App, r: ghl::Rect) -> Vec<u8> {
  a.session.with(move |u| {
    let mut out = vec![0u8; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  })
}

fn button(a: &mut App, v: VisId, which: &'static str) {
  a.apply(Command::Panel(PanelCmd::Button(vis(v), which)));
}

/// spec: frame.panel-undock
#[test]
fn an_undocked_visual_is_fetched_and_drawn_for_the_size_of_its_window_and_keeps_up_with_the_run() {
  let mut a = squares(VisId::Word);
  let docked = a.layout.panel(vis(VisId::Word)).unwrap().rect;
  button(&mut a, VisId::Word, "undock");
  assert_eq!(a.layout.panel(vis(VisId::Word)).unwrap().shown, Shown::Undocked);
  assert!(a.visual_draws().is_empty(), "nothing of it in the main window");
  // its window, much larger than its place on the board was
  let size = vec(1700.0, 900.0);
  a.apply(Command::Panel(PanelCmd::Window(vis(VisId::Word), size)));
  let draw = |a: &App| a.window_draw(vis(VisId::Word));
  let d = draw(&a).expect("drawn in its window");
  assert_eq!((d.rect, d.step), (egui::Rect::from_min_max(pos2(0.0, controls::TitleBar::HIGH), size.to_pos2()), 3), "the whole window under its head, at the step that fits it");
  // its data for that step, the engine's cells, and with the run
  let up = word_rows(3);
  assert_ne!(up, word_rows(1), "guard: a larger step has more rows");
  for _ in 0..3 {
    let w = until(&mut a, draw, up);
    assert_eq!(w.now, cells(&a, ghl::Rect::new(WORD.x, WORD.y - up as i64, 32, 2 * up as u64 + 1)));
    a.apply(Command::act("run.step"));
  }
  // sized smaller, laid out again; docked, in its place on the board as it was
  a.apply(Command::Panel(PanelCmd::Window(vis(VisId::Word), vec(320.0, 200.0))));
  assert_eq!(draw(&a).unwrap().step, 0);
  button(&mut a, VisId::Word, "undock");
  assert!(draw(&a).is_none());
  let d = a.visual_draws().into_iter().find(|d| d.id == VisId::Word).expect("drawn in the main window again");
  assert_eq!((d.rect, d.step), (docked, 1));
}

/// A panel undocked again has another window than the first time, and that window an egui of its own: the chrome that drew the first
/// draws the second as it did that, its fonts and its icons there too.
/// spec: frame.panel-undock
#[test]
fn a_panel_undocked_again_is_drawn_as_it_was_the_first_time() {
  let window = |by: Option<ghl_ui::compose::chrome::Chrome>| {
    let mut a = squares(VisId::Word);
    button(&mut a, VisId::Word, "undock");
    let (id, size) = (vis(VisId::Word), vec(640.0, 420.0));
    let (mut h, rs) = match by {
      None => harness_window(a, id, size),
      Some(c) => harness_window_by(c, a, id, size),
    };
    h.run_steps(4);
    prepare(&mut h, &rs);
    let picture = h.render().expect("the window rendered");
    (std::mem::take(&mut h.state_mut().chrome), picture)
  };
  let (chrome, first) = window(None);
  let (chrome, second) = window(Some(chrome));
  let off = first.pixels().zip(second.pixels()).filter(|(a, b)| a != b).count();
  assert!(off == 0, "the second time {off} pixels are others");
  let (_, third) = window(Some(chrome));
  assert!(first == third, "and the third");
}

/// spec: frame.panel-undock
#[test]
fn a_visual_drawn_on_no_plate_has_its_plate_and_its_head_in_a_window_of_its_own() {
  let mut a = squares(VisId::Selection);
  a.settings.board.panel_mut(vis(VisId::Selection)).place.w = 300.0;
  a.settings.board.panel_mut(vis(VisId::Selection)).place.h = 260.0;
  a.relayout();
  let p = *a.layout.panel(vis(VisId::Selection)).unwrap();
  assert!(p.vis_step() == DRAWN && p.vis_above() > 0.0, "guard: on the board, its head over its top edge");
  button(&mut a, VisId::Selection, "undock");
  a.apply(Command::Panel(PanelCmd::Window(vis(VisId::Selection), vec(300.0, 260.0))));
  let p = *a.layout.panel(vis(VisId::Selection)).unwrap();
  assert_eq!((p.vis_step(), p.vis_above()), (0, 0.0), "nothing of it over the window's edge");
  assert_eq!(a.window_draw(vis(VisId::Selection)).unwrap().step, 0);
}

/// spec: frame.panel-min
#[test]
fn a_minimized_visual_is_its_head_and_fetches_nothing_until_it_is_open_again() {
  let mut a = squares(VisId::Word);
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  let r = a.layout.panel(vis(VisId::Word)).unwrap().rect;
  button(&mut a, VisId::Word, "min");
  let p = *a.layout.panel(vis(VisId::Word)).unwrap();
  assert_eq!((p.shown, p.rect.min, p.rect.width(), p.rect.height()), (Shown::Min, r.min, r.width(), 37.0), "its head alone, in its place");
  a.tick(a.now + 1.0 / 60.0);
  assert!(a.visuals.fetching.is_empty() && a.visual_draws().is_empty(), "what it showed is not computed: {:?}", a.visuals.fetching);
  assert_eq!(a.lock_of(VisId::Word), Some(WORD), "locked still, its padlock in its head");
  a.cursor = Some((610, 310));
  a.apply(Command::act("run.step"));
  button(&mut a, VisId::Word, "min");
  let w = until(&mut a, |a| a.visual_draws().into_iter().find(|d| d.id == VisId::Word), word_rows(1));
  assert_eq!((w.x0, w.y), (WORD.x, WORD.y), "open again, on the word it was locked on");
  assert_eq!(a.layout.panel(vis(VisId::Word)).unwrap().rect, r, "at the size it had");
}

fn hover(h: &mut H, at: Pos2) {
  h.hover_at(at);
  h.run_steps(2);
}

/// spec: vis.lock
/// spec: vis.lock-aim
#[test]
fn the_padlock_of_an_undocked_visual_is_in_its_window_and_dragged_out_it_reaches_the_cells() {
  let mut a = squares(VisId::Word);
  button(&mut a, VisId::Word, "undock");
  let size = vec(480.0, 300.0);
  let (mut h, _rs) = harness_window(a, vis(VisId::Word), size);
  h.run_steps(3);
  let open = "Lock the panel on the cells it shows (Word)";
  let shut = "Locked on x 544, y 300: let the panel follow the cursor again (Word)";
  assert!(!has(&h, open), "none while the pointer is not in the window");
  hover(&mut h, pos2(200.0, 150.0));
  let r = h.get_by_label(open).rect();
  assert_eq!((r.max.x, r.min.y, r.width()), (size.x - 16.0, controls::TitleBar::HIGH + 14.0, 18.0), "at the right end of its head, where the five buttons would be");
  h.drag_at(r.center());
  h.run_steps(1);
  h.drop_at(r.center());
  h.run_steps(2);
  assert_eq!(h.state().app.lock_of(VisId::Word), Some(WORD));
  assert_eq!(h.get_by_label(shut).rect(), r);
  assert!(has(&h, "Go to x 544, y 300 (Word)"), "the place's name before it");
  // taken, and moved out of the window: the program says where that is in the main window, and the
  // word there is framed in it
  hover(&mut h, r.center());
  h.drag_at(r.center());
  h.run_steps(1);
  for k in 1..=4 {
    h.hover_at(r.center() + egui::vec2(-150.0 * k as f32, 90.0 * k as f32));
    h.run_steps(1);
  }
  let aim = h.state().app.aim.expect("in hand still, out of the window");
  assert_eq!((aim.id, aim.over), (vis(VisId::Word), true), "out of its own window: the cells, if the program finds them there");
  // over its own window it is no cell
  h.hover_at(pos2(200.0, 200.0));
  h.run_steps(1);
  assert_eq!(h.state().app.aim.map(|a| a.over), Some(false));
  h.drop_at(pos2(200.0, 200.0));
  h.run_steps(2);
  assert_eq!((h.state().app.aim, h.state().app.lock_of(VisId::Word)), (None, Some(WORD)), "let go there, as it was");
}

/// spec: vis.lock-aim
#[test]
fn a_padlock_dragged_from_another_window_is_joined_to_the_pointer_in_the_main_one() {
  let mut a = squares(VisId::Word);
  button(&mut a, VisId::Word, "undock");
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  // what is there at a point of the main window, for a pointer another window has
  let app = &h.state().app;
  assert!(app.cells_under(pos2(1000.0, 700.0)));
  assert!(!app.cells_under(pos2(1000.0, STRIP / 2.0)) && !app.cells_under(pos2(100.0, 500.0)) && !app.cells_under(pos2(2500.0, 500.0)), "the strip, the drawer, out of the window");
  // the drag as the program hands it on, in the main window's points
  let id = vis(VisId::Word);
  let to = {
    let (w, hh) = app.viewport_px();
    let (x, y) = app.view.pixel_of(w, hh, 610, 310);
    pos2(x as f32, y as f32)
  };
  for c in [PanelCmd::AimBegin(id, pos2(2100.0, 300.0)), PanelCmd::AimTo(to, true)] {
    apply(&mut h, Command::Panel(c));
  }
  assert_eq!(h.state().app.aim, Some(Aim { id, from: pos2(2100.0, 300.0), at: to, over: true }), "not dropped by the main window, whose own pointer holds nothing");
  assert_eq!(h.state().app.held_places(), [(Lock::word(610, 310), false)]);
  // the line from the padlock to the pointer, as far as it is in this window
  let hot = ghl_ui::compose::theme::Ink::hot();
  let segments: Vec<[Pos2; 2]> = h
    .output()
    .shapes
    .iter()
    .filter_map(|s| match &s.shape {
      egui::Shape::LineSegment { points, stroke } if stroke.color == hot => Some(*points),
      _ => None,
    })
    .collect();
  assert!(segments.len() > 40, "a dashed line: {}", segments.len());
  let (from, dir) = (pos2(2100.0, 300.0), (to - pos2(2100.0, 300.0)).normalized());
  assert!(segments.iter().flatten().all(|p| ((*p - from) - dir * (*p - from).dot(dir)).length() < 0.5), "straight from the padlock to the pointer");
  apply(&mut h, Command::Panel(PanelCmd::AimEnd));
  assert_eq!((h.state().app.lock_of(VisId::Word), h.state().app.aim), (Some(Lock::word(610, 310)), None));
}

/// spec: frame.panel-undock
/// spec: vis.lock
#[test]
fn undocked_visuals_as_drawn() {
  for (v, size, name) in [(VisId::Word, vec(480.0, 300.0), "vis_undocked_word"), (VisId::Selection, vec(460.0, 330.0), "vis_undocked_selection")] {
    let mut a = squares(v);
    a.apply(Command::Panel(PanelCmd::Lock(vis(v))));
    button(&mut a, v, "undock");
    a.apply(Command::Panel(PanelCmd::Window(vis(v), size)));
    wait(&mut a, Duration::from_secs(20), |a, _| a.window_draw(vis(v)).is_some_and(|d| d.got.is_some())).expect("its data");
    std::thread::sleep(Duration::from_millis(50));
    for g in a.visuals.got.values_mut() {
      g.at = -1e9;
    }
    let (mut h, rs) = harness_window(a, vis(v), size);
    snapshot(&mut h, &rs, name);
    // (the chrome's halo is the main window's: nothing of it is made here, where nobody would see it)
    assert!(h.state().app.settings.light.halo);
    let r = rs.renderer.read();
    assert!(!r.callback_resources.get::<ghl_ui::compose::gpu::Resources>().expect("the window's drawing").halo.drawn, "{name}");
  }
}

/// spec: frame.panel-min
#[test]
fn minimized_visuals_as_drawn() {
  let mut a = squares(VisId::Word);
  crate::common::opened_long_ago(&mut a);
  a.apply(Command::Panel(PanelCmd::Open(vis(VisId::Strips))));
  place(&mut a, VisId::Strips, 800.0, 80.0, vec(352.0, 300.0));
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  button(&mut a, VisId::Strips, "min");
  button(&mut a, VisId::Word, "min");
  a.tick(a.now + 1.0 / 60.0);
  assert!(!a.visuals.fetching.contains(&Fetch::Cells) && !a.visuals.fetching.contains(&Fetch::WordAt(WORD.x, WORD.y)));
  a.message = None;
  let (mut h, rs) = harness(a);
  hover(&mut h, pos2(1300.0, 100.0));
  h.run_steps(30);
  snapshot(&mut h, &rs, "vis_minimized");
}
