//! Phase 4, a visual in the middle of the window (ui/spec.html, Visuals, in general; vis.middle):
//! it is laid out in the viewport's place, the universe runs on in its corner, worked by the
//! pointer there as in the window, and the same key puts both back.

use crate::common;

use std::time::Duration;

use common::{e2e::*, vis::*, *};
use egui::{pos2, vec2, Pos2, Rect, Vec2};
use ghl_ui::{
  app::{
    overlays::Ov,
    view::{Pos, Scale, ViewState},
    visuals::{fetches, word_rows},
    App, AppConfig, Command, Focus, PanelCmd, PointerCmd,
  },
  board::Lock,
  compose::vis::{body, Part},
  keys::{Arg, Key},
  layout::{Corner, PanelBox, PanelId, Shown, STRIP},
  vis::{VisId, WordData, ALL},
};

/// The visuals built that have a panel.
fn built() -> Vec<VisId> {
  ALL.iter().map(|i| i.id).filter(|&v| fetches(v) && !v.over_cells()).collect()
}

/// `v` given the middle as a person gives it: a click on it, F M.
fn middle(a: &mut App, v: VisId) {
  a.apply(Command::Panel(PanelCmd::Focus(vis(v))));
  keys(a, "fm");
  assert_eq!(a.settings.board.in_middle(), Some(vis(v)), "{}", said(a));
}

fn button(a: &mut App, v: VisId, which: &'static str) {
  a.apply(Command::Panel(PanelCmd::Button(vis(v), which)));
}

fn corner(a: &App) -> Corner {
  a.layout.corner.expect("the universe is in a corner")
}

/// The view as given, asked of the session.
fn look(a: &mut App, v: ViewState) {
  a.view = v;
  a.apply(Command::Pointer(PointerCmd::Drag(vec2(8.0, 0.0))));
  a.apply(Command::Pointer(PointerCmd::Drag(vec2(-8.0, 0.0))));
  a.view = v;
}

/// The squares with visuals open, the view about the drawings' word at eight pixels a cell.
fn near(opened: &[VisId]) -> App {
  let mut a = squares(opened);
  look(&mut a, ViewState::centred(545, 300, Scale::Px(8)));
  a
}

/// The newest frame of the view the universe is drawn in, at the generation it stands at: its cells
/// are the engine's.
fn the_universe_is_shown(a: &mut App) {
  a.session.settle();
  let (g, want) = (a.session.status().generation, a.placed().view);
  let r = wait(a, Duration::from_secs(10), |_, f| f.generation == g && f.view == want);
  let f = r.unwrap_or_else(|| panic!("a frame of {want:?} at generation {g}: {:?} at {}", a.session.frame().view, a.session.frame().generation));
  let (cells, uni) = frame_and_universe(a, &f);
  assert_eq!(cells, uni, "every cell of the frame is the universe's");
}

// ---- given, and put back -----------------------------------------------------------------------

/// spec: vis.middle
#[test]
fn f_m_lays_the_focused_visual_out_as_maximized_and_puts_all_of_it_back() {
  let mut a = near(&[VisId::Word, VisId::Network]);
  a.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Word))));
  let (layout, view) = (a.layout.clone(), a.view);
  assert_eq!(a.switch("vis.middle"), Some(false));
  // as it is maximized
  button(&mut a, VisId::Word, "max");
  let max = *a.layout.panel(vis(VisId::Word)).unwrap();
  button(&mut a, VisId::Word, "max");
  assert_eq!(a.layout, layout, "guard: back in its place");
  keys(&mut a, "fm");
  assert_eq!(a.switch("vis.middle"), Some(true), "its menu's line is ticked");
  let p = *a.layout.panel(vis(VisId::Word)).unwrap();
  assert_eq!((p.rect, p.shown, p.step), (max.rect, Shown::Max, 3), "laid out as it is maximized, with every step of detail");
  let up = word_rows(3);
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Word).and_then(|d| d.got).is_some_and(|g| g.data.downcast_ref::<WordData>().is_some_and(|d| d.up == up)))
    .expect("the data of its last step");
  // nothing of the board behind it is drawn
  assert_eq!(a.visual_draws().iter().map(|d| (d.id, d.step)).collect::<Vec<_>>(), [(VisId::Word, 3)]);
  assert_eq!(a.layout.drawn().iter().map(|p| p.id).collect::<Vec<_>>(), [vis(VisId::Word)]);
  // the universe has its corner of it, and only that
  let c = corner(&a);
  assert!(p.rect.contains_rect(c.cells) && p.rect.contains_rect(c.head), "{c:?} in {:?}", p.rect);
  let px = |r: Rect| [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * a.scale).round() as f64);
  assert_eq!(a.universe_box(), px(c.cells));
  // the same key puts both back
  keys(&mut a, "fm");
  assert_eq!(a.switch("vis.middle"), Some(false));
  assert_eq!(a.layout, layout, "the board as it was");
  assert_eq!(a.view, view, "and the view");
  assert_eq!(a.universe_box(), [0.0, 0.0, 1920.0, 1080.0]);
  assert_eq!(a.visual_draws().len(), 2);
}

/// spec: vis.middle
#[test]
fn the_universe_runs_on_in_the_corner_and_the_visual_with_it() {
  let mut a = near(&[VisId::Word]);
  middle(&mut a, VisId::Word);
  for _ in 0..3 {
    the_universe_is_shown(&mut a);
    until(&mut a, VisId::Word, WORD);
    a.apply(Command::act("run.step"));
  }
  // and playing: frame after frame of the corner's view, the visual never far behind
  a.session.settle();
  let g0 = a.session.status().generation;
  let want = a.placed().view;
  a.apply(Command::act("run.play"));
  let mut seen = std::collections::BTreeSet::new();
  let mut of_word = std::collections::BTreeSet::new();
  wait(&mut a, Duration::from_secs(20), |a, f| {
    if f.view == want {
      seen.insert(f.generation);
    }
    of_word.extend(drawn(a, VisId::Word).and_then(|d| d.got).map(|g| g.generation));
    f.generation > g0 + 40
  })
  .expect("it runs on");
  a.apply(Command::act("run.play"));
  assert!(seen.len() > 5 && of_word.len() > 5, "frames of {} generations, the word's data of {}", seen.len(), of_word.len());
}

/// spec: vis.middle
#[test]
fn the_corner_shows_what_the_window_showed_between_its_panels_and_the_window_is_as_it_was_after() {
  let mut a = squares(&[VisId::Word]);
  a.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Word))));
  for scale in [Scale::Px(40), Scale::Px(8), Scale::Px(3), Scale::Px(1), Scale::Cells(1), Scale::Fine(300), Scale::Cells(5), Scale::Cells(40)] {
    let mut v = ViewState::centred(545, 300, scale);
    v.pan_px(13.25, -7.5);
    look(&mut a, v);
    let free = a.layout.free;
    let mid = a.cell_under(free.center());
    let ends = [a.cell_under(free.min + vec2(0.5, 0.5)), a.cell_under(free.max - vec2(0.5, 0.5))];
    keys(&mut a, "fm");
    let c = corner(&a).cells;
    let cell = (1.0 / a.view.scale.cells_per_px()).max(1.0) as f32;
    assert!(!matches!(a.view.scale, Scale::Fine(_)), "every cell is drawn alike in a view so small: {:?}", a.view.scale);
    assert!(a.view.scale.cells_per_px() >= scale.cells_per_px(), "never nearer than the window's");
    let at = at_cell(&a, mid);
    assert!((at - c.center()).abs().max_elem() <= cell + 1.0, "{scale:?}: what was in the middle at {at:?}, the corner's middle {:?}", c.center());
    for e in ends {
      assert!(c.expand(cell + 1.0).contains(at_cell(&a, e)), "{scale:?}: a cell at the free region's end at {:?}, the corner {c:?}", at_cell(&a, e));
    }
    keys(&mut a, "fm");
    assert_eq!(a.view, v, "the window's view to the fraction");
  }
}

/// spec: vis.middle
#[test]
fn what_is_done_to_the_view_in_the_corner_is_done_to_the_windows() {
  let mut a = near(&[VisId::Word]);
  let v = a.view;
  middle(&mut a, VisId::Word);
  let s = a.view.scale;
  // moved: by as many cells as the drag is in the corner, at the window's own scale
  let c = corner(&a).cells;
  let cell = a.cell_under(c.center());
  let d = vec2(40.0, -24.0);
  a.apply(Command::Pointer(PointerCmd::Drag(d)));
  assert_eq!(a.cell_under(c.center() + d), cell, "the cells go with the pointer");
  let by = |d: f32| -(d as f64 * s.cells_per_px());
  the_universe_is_shown(&mut a);
  keys(&mut a, "fm");
  assert_eq!(a.view.scale, v.scale);
  let off = |now: Pos, was: Pos| (now.c - was.c) as f64 + now.f - was.f;
  assert_eq!((off(a.view.x, v.x), off(a.view.y, v.y)), (by(d.x), by(d.y)), "as many cells");
  // gone to a cell: the window has it where the corner had it, in the middle of the free region
  keys(&mut a, "fm");
  a.apply(Command::value("view.goto", "1000,-700"));
  assert!((at_cell(&a, (1000, -700)) - c.center()).abs().max_elem() <= 2.0);
  keys(&mut a, "fm");
  let free = a.layout.free;
  assert_eq!(a.view.scale, v.scale);
  assert!((at_cell(&a, (1000, -700)) - free.center()).abs().max_elem() <= 16.0, "{:?} in {free:?}", at_cell(&a, (1000, -700)));
  // zoomed in by two: the window is too, about what the corner has in its middle
  look(&mut a, v);
  keys(&mut a, "fm");
  let at = c.center() + vec2(30.0, 20.0);
  let under = a.cell_under(at);
  a.apply(Command::Pointer(PointerCmd::Wheel(1.0, at)));
  assert_eq!(a.view.scale, s.zoom_in());
  assert_eq!(a.cell_under(at), under, "about the pointer");
  let mid = a.cell_under(c.center());
  keys(&mut a, "fm");
  assert_eq!(a.view.scale, v.scale.zoom_in());
  let p = at_cell(&a, mid);
  assert!((p - a.layout.free.center()).abs().max_elem() <= 16.0, "{p:?} in {:?}", a.layout.free);
  // fitted: whole in the corner, and after as the window fits it
  let mut b = near(&[VisId::Word]);
  ch(&mut b, '0');
  look(&mut a, v);
  keys(&mut a, "fm");
  a.apply(Command::act("view.fit"));
  let bb = a.session.with(|u| u.bounding_box()).unwrap();
  for e in [(bb.x, bb.y), (bb.x + bb.w as i64 - 1, bb.y + bb.h as i64 - 1)] {
    assert!(c.expand(1.0).contains(at_cell(&a, e)), "{e:?} at {:?} in {c:?}", at_cell(&a, e));
  }
  keys(&mut a, "fm");
  assert_eq!(a.view, b.view);
}

/// spec: vis.middle
/// spec: view.follow
#[test]
fn a_view_that_follows_the_live_cells_follows_them_in_the_corner_too() {
  let mut a = app_with(scratch("glider.rle", GLIDER.as_bytes()));
  open(&mut a, VisId::Word);
  look(&mut a, ViewState::centred(1, 1, Scale::Px(16)));
  a.apply(Command::act("view.follow"));
  middle(&mut a, VisId::Word);
  wait(&mut a, Duration::from_secs(10), |a, _| a.follow.is_some_and(|f| f.start.is_some())).expect("where the glider is, to follow it from");
  a.apply(Command::value("run.step-n", "4000"));
  let there = |a: &App| at_cell(a, (1001, 1001));
  let r = wait(&mut a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 4000 && f.view == a.placed().view && corner(a).cells.contains(there(a)));
  assert!(r.is_some(), "the glider in the corner still: at {:?}", there(&a));
  keys(&mut a, "fm");
  let window = Rect::from_min_max(pos2(0.0, STRIP), pos2(1920.0, 1080.0));
  let r = wait(&mut a, Duration::from_secs(30), |a, _| window.contains(there(a)));
  assert!(r.is_some(), "and in the window: at {:?}", there(&a));
}

// ---- by the pointer ----------------------------------------------------------------------------

fn wheel(h: &mut H, notches: f32, ctrl: bool) {
  let modifiers = if ctrl { egui::Modifiers::CTRL } else { egui::Modifiers::NONE };
  h.event_modifiers(
    egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, notches), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers },
    modifiers,
  );
  h.run_steps(2);
}

/// spec: vis.middle
#[test]
fn the_corner_is_worked_by_the_pointer_as_the_window_is_and_the_visual_beside_it_is_no_cell() {
  let (mut h, _rs) = harness(near(&[VisId::Word]));
  h.run_steps(3);
  middle(&mut h.state_mut().app, VisId::Word);
  h.run_steps(3);
  let c = corner(&h.state().app);
  assert_eq!(control(&h, "The universe"), c.cells, "the one universe there is, where its corner is");
  // a click puts the cell cursor on the cell under it, and the visual follows it there
  let at = at_cell(&h.state().app, OTHER);
  assert!(c.cells.contains(at), "guard: that cell is in the corner");
  click_at(&mut h, at);
  assert_eq!(h.state().app.cursor, Some(OTHER));
  let l = Lock::word(OTHER.0, OTHER.1);
  until(&mut h.state_mut().app, VisId::Word, l);
  // a drag takes the cells with it
  let (from, to) = (c.cells.center(), c.cells.center() + vec2(-60.0, 36.0));
  let cell = h.state().app.cell_under(from);
  press_at(&mut h, from);
  move_to(&mut h, from, to);
  release(&mut h, to);
  assert_eq!(h.state().app.cell_under(to), cell);
  hover(&mut h, to);
  // the wheel zooms about the pointer, with Ctrl by a finer step; = and - about it too
  let s = h.state().app.view.scale;
  let under = h.state().app.cell_under(to);
  wheel(&mut h, 1.0, false);
  assert_eq!((h.state().app.view.scale, h.state().app.cell_under(to)), (s.zoom_in(), under));
  wheel(&mut h, 1.0, true);
  assert_eq!((h.state().app.view.scale, h.state().app.cell_under(to)), (s.zoom_in().nudge(true), under));
  // (by the keys, about the cell the cursor is on)
  let was = at_cell(&h.state().app, OTHER);
  ch(&mut h.state_mut().app, '=');
  h.run_steps(1);
  assert_eq!(h.state().app.view.scale, s.zoom_in().nudge(true).zoom_in());
  assert!((at_cell(&h.state().app, OTHER) - was).abs().max_elem() <= 3.0, "{:?} for {was:?}", at_cell(&h.state().app, OTHER));
  // the right button opens the palette
  for pressed in [true, false] {
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() });
    h.run_steps(1);
  }
  h.run_steps(1);
  assert!(h.state().app.palette.is_some());
  press(&mut h.state_mut().app, Key::Escape);
  h.run_steps(2);
  assert!(h.state().app.palette.is_none() && h.state().app.layout.corner.is_some(), "Esc takes the palette away and leaves the middle");
  // over the visual itself no cell is under the pointer: a click there, on none of its marks, places
  // no cursor, the wheel moves no view, and - zooms about the corner's middle
  let p = drawn(&h.state().app, VisId::Word).unwrap().rect;
  let beside = pos2(p.center().x, p.min.y + 24.0);
  assert!(!c.cells.contains(beside));
  let (cursor, view) = (h.state().app.cursor, h.state().app.view);
  click_at(&mut h, beside);
  wheel(&mut h, 1.0, false);
  assert_eq!((h.state().app.cursor, h.state().app.view), (cursor, view));
  // (the click gave the visual the keys: the universe's are its own again)
  h.state_mut().app.cursor = None;
  h.state_mut().app.focus = Focus::Universe;
  let mid = h.state().app.cell_under(c.cells.center());
  ch(&mut h.state_mut().app, '-');
  h.run_steps(1);
  let now = h.state().app.cell_under(c.cells.center());
  assert!((now.0 - mid.0).abs() <= 1 && (now.1 - mid.1).abs() <= 1, "{now:?} for {mid:?}");
  assert_ne!(h.state().app.view.scale, view.scale);
}

/// spec: vis.middle
#[test]
fn the_button_in_the_corners_heading_puts_both_back_and_so_does_each_of_the_visuals_own() {
  let (mut h, _rs) = harness(near(&[VisId::Word, VisId::Network]));
  h.run_steps(3);
  h.state_mut().app.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Word))));
  let (layout, view) = (h.state().app.layout.clone(), h.state().app.view);
  let name = "Put Word and the universe back";
  assert!(!has(&h, name), "none while the universe has the window");
  middle(&mut h.state_mut().app, VisId::Word);
  h.run_steps(3);
  let c = corner(&h.state().app);
  let r = control(&h, name);
  assert!((r.max.x - c.head.max.x).abs() < 0.01 && r.max.y <= c.head.max.y && r.width() == 18.0, "at the right end of the corner's heading: {r:?} in {:?}", c.head);
  click_at(&mut h, r.center());
  assert_eq!((&h.state().app.layout, h.state().app.view), (&layout, view), "as it was, by the pointer");
  assert!(!has(&h, name));
  // the visual's own buttons act on it as on any panel, and the universe has the window again
  let network = |a: &App| a.layout.panel(vis(VisId::Network)).map(|p| PanelBox { z: 0, ..*p });
  let was = network(&h.state().app);
  for (which, shown) in [("max", Shown::Open), ("min", Shown::Min), ("undock", Shown::Undocked), ("close", Shown::Closed)] {
    let a = &mut h.state_mut().app;
    if a.settings.board.panel(vis(VisId::Word)).shown != Shown::Open {
      open(a, VisId::Word);
    }
    middle(a, VisId::Word);
    button(a, VisId::Word, which);
    assert_eq!(a.settings.board.panel(vis(VisId::Word)).shown, shown, "{which}");
    assert!(a.layout.corner.is_none() && a.settings.board.in_middle().is_none(), "{which}");
    assert_eq!(a.view, view, "{which}");
    assert_eq!(network(a), was, "{which}: the board behind it as it was");
  }
}

/// spec: vis.middle
/// spec: vis.lock-aim
#[test]
fn a_padlock_dragged_from_the_middle_onto_the_corner_locks_the_visual_on_the_cell_there() {
  let (mut h, _rs) = harness(near(&[VisId::Word]));
  h.run_steps(3);
  middle(&mut h.state_mut().app, VisId::Word);
  h.run_steps(3);
  let head = drawn(&h.state().app, VisId::Word).unwrap().rect.center_top() + vec2(0.0, 40.0);
  hover(&mut h, head);
  let lock = control(&h, "Lock the panel on the cells it shows (Word)").center();
  let to = at_cell(&h.state().app, OTHER);
  press_at(&mut h, lock);
  // over the visual it is no cell; over the corner the word there is framed
  let beside = pos2(1200.0, 600.0);
  move_to(&mut h, lock, beside);
  assert_eq!(h.state().app.aim.map(|a| a.over), Some(false));
  move_to(&mut h, beside, to);
  assert_eq!(h.state().app.aim.map(|a| a.over), Some(true));
  assert_eq!(h.state().app.held_places(), [(Lock::word(OTHER.0, OTHER.1), false)]);
  release(&mut h, to);
  let l = Lock::word(OTHER.0, OTHER.1);
  let a = &mut h.state_mut().app;
  assert_eq!((a.lock_of(VisId::Word), a.aim), (Some(l), None));
  until(a, VisId::Word, l);
  // and it stays so back on the board
  keys(a, "fm");
  until(a, VisId::Word, l);
}

/// spec: vis.middle
/// spec: vis.freeze
#[test]
fn a_visual_held_still_or_locked_is_so_in_the_middle_too_while_the_corner_runs_on() {
  let mut a = near(&[VisId::Word]);
  keys(&mut a, "fh");
  let g = a.session.status().generation;
  middle(&mut a, VisId::Word);
  for _ in 0..3 {
    a.apply(Command::act("run.step"));
  }
  the_universe_is_shown(&mut a);
  assert_eq!(a.session.status().generation, g + 3);
  let d = drawn(&a, VisId::Word).unwrap();
  assert!(d.still && d.got.is_some_and(|x| x.generation == g), "of the generation it was held at");
  keys(&mut a, "fh");
  until(&mut a, VisId::Word, WORD);
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  let at = at_cell(&a, OTHER);
  a.apply(Command::Pointer(PointerCmd::Click(at)));
  assert_eq!(a.cursor, Some(OTHER));
  until(&mut a, VisId::Word, WORD);
}

// ---- the rest of the board ---------------------------------------------------------------------

/// spec: vis.middle
/// spec: vis.lamps
#[test]
fn a_panel_the_middle_covers_is_shown_by_its_key_and_its_lamp_and_not_closed_unseen() {
  let mut a = near(&[VisId::Word, VisId::Network]);
  a.apply(Command::act("probe.frames"));
  let view = a.view;
  let seen = |a: &App, id: PanelId| a.layout.drawn().iter().any(|p| p.id == id);
  // Tab goes between the universe and what is seen
  middle(&mut a, VisId::Word);
  let mut round = Vec::new();
  for _ in 0..4 {
    press(&mut a, Key::Tab);
    round.push(a.focus);
  }
  assert!(round.iter().all(|f| matches!(f, Focus::Universe) || *f == Focus::Panel(vis(VisId::Word))) && round.contains(&Focus::Universe), "{round:?}");
  // a panel's key, the drawer's; the readout's lamp; another visual's lamp, and the finder; one that
  // was closed
  type Act = fn(&mut App);
  let shows: [(PanelId, Act); 6] = [
    (PanelId::Frames, |a| a.apply(Command::act("probe.frames"))),
    (PanelId::Drawer, |a| a.apply(Command::act("file.library"))),
    (PanelId::Readout, |a| a.apply(Command::Panel(PanelCmd::Toggle(PanelId::Readout)))),
    (vis(VisId::Network), |a| assert!(a.toggle_visual(VisId::Network))),
    (vis(VisId::Network), |a| {
      keys(a, "ff");
      type_text(a, "network");
      press(a, Key::Enter);
    }),
    (vis(VisId::Strips), |a| assert!(a.toggle_visual(VisId::Strips), "{}", said(a))),
  ];
  for (id, act) in shows {
    if a.settings.board.in_middle().is_none() {
      middle(&mut a, VisId::Word);
    }
    assert!(!seen(&a, id), "guard: {id:?} is covered");
    act(&mut a);
    assert!(seen(&a, id) && a.settings.board.panel(id).shown == Shown::Open, "{id:?} is shown");
    assert!(a.layout.corner.is_none() && seen(&a, vis(VisId::Word)), "{id:?}: Word is back in its place");
    assert_eq!(a.view.scale, view.scale);
  }
  // the lamp of the visual in the middle closes it: it is the one seen
  middle(&mut a, VisId::Word);
  assert!(a.toggle_visual(VisId::Word));
  assert!(!a.vis_on(VisId::Word) && a.layout.corner.is_none());
  // a visual it covers does not take the focus from it: F M puts back the one that has the middle
  open(&mut a, VisId::Word);
  let place = a.layout.panel(vis(VisId::Word)).expect("on the board").rect;
  middle(&mut a, VisId::Word);
  a.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Network))));
  assert_eq!((corner(&a).id, a.focus), (vis(VisId::Word), Focus::Panel(vis(VisId::Word))));
  keys(&mut a, "fm");
  assert!(a.layout.corner.is_none(), "one key puts it back");
  assert_eq!(a.layout.panel(vis(VisId::Word)).map(|p| p.rect), Some(place), "where it was");
  // a board of visuals is of them in their places
  middle(&mut a, VisId::Word);
  keys(&mut a, "f3");
  assert!(a.layout.corner.is_none() && a.visuals_on().contains(&VisId::Strips), "{}", said(&a));
  // and F 0 closes them all
  let v = a.visuals_on()[0];
  middle(&mut a, v);
  keys(&mut a, "f0");
  assert!(a.visuals_on().is_empty() && a.layout.corner.is_none());
}

/// spec: vis.middle
#[test]
fn without_a_visual_focused_it_says_so_and_what_to_do() {
  let mut a = near(&[VisId::Word]);
  a.focus = Focus::Universe;
  keys(&mut a, "fm");
  assert!(a.layout.corner.is_none());
  assert_eq!(said(&a), "Not given the middle no visual has the focus");
  a.focus = Focus::Panel(PanelId::Readout);
  keys(&mut a, "fm");
  assert!(said(&a).contains("has the focus, and is no visual"), "{}", said(&a));
  assert!(a.layout.corner.is_none());
  // while one has it, the key puts both back from the universe's corner too
  middle(&mut a, VisId::Word);
  a.focus = Focus::Universe;
  keys(&mut a, "fm");
  assert!(a.layout.corner.is_none());
}

/// spec: vis.middle
/// spec: viseng.epoch
#[test]
fn what_is_drawn_over_the_cells_is_drawn_over_those_in_the_corner() {
  let mut a = near(&[VisId::Word]);
  middle(&mut a, VisId::Word);
  a.apply(Command::act("overlay.bbox"));
  assert!(a.overlays.on(Ov::Bbox) && a.layout.corner.is_some(), "an overlay leaves the middle as it is");
  // a visual drawn over the cells: in the corner they are seen, so it stays
  assert!(a.toggle_visual(VisId::Epoch), "{}", said(&a));
  assert!(a.vis_on(VisId::Epoch) && a.layout.corner.is_some());
  assert!(a.toggle_visual(VisId::Epoch));
  keys(&mut a, "fm");
  // a visual maximized hides the cells: it is put back for them
  button(&mut a, VisId::Word, "max");
  assert_eq!(a.layout.cover(), Some(vis(VisId::Word)));
  assert!(a.toggle_visual(VisId::Epoch));
  assert_eq!((a.layout.cover(), a.layout.panel(vis(VisId::Word)).unwrap().shown), (None, Shown::Open));
}

/// spec: vis.middle
/// spec: frame.panel-undock
#[test]
fn an_undocked_visual_is_given_the_middle_of_the_main_window_and_goes_back_to_its_own() {
  let mut a = near(&[VisId::Word]);
  let view = a.view;
  button(&mut a, VisId::Word, "undock");
  // (its window has a head of its own over the panel)
  a.apply(Command::Panel(PanelCmd::Window(vis(VisId::Word), vec2(500.0, 320.0 + controls::TitleBar::HIGH))));
  assert!(a.window_draw(vis(VisId::Word)).is_some() && a.visual_draws().is_empty());
  // (its window took the keys: the focus is its panel's)
  middle(&mut a, VisId::Word);
  assert!(a.window_draw(vis(VisId::Word)).is_none(), "it has no window the while");
  let d = drawn(&a, VisId::Word).expect("drawn in the main window");
  assert_eq!((d.step, d.corner.is_some()), (3, true));
  keys(&mut a, "fm");
  assert_eq!(a.window_draw(vis(VisId::Word)).map(|d| d.rect.size()), Some(vec2(500.0, 320.0)));
  assert_eq!((a.view, a.visual_draws().len()), (view, 0));
  // it takes the middle from a visual that has it, which goes back to its place on the board, and it
  // to its window
  open(&mut a, VisId::Network);
  let place = a.layout.panel(vis(VisId::Network)).expect("on the board").rect;
  middle(&mut a, VisId::Network);
  assert!(a.window_draw(vis(VisId::Word)).is_some(), "its window is there still");
  middle(&mut a, VisId::Word);
  assert_eq!((corner(&a).id, a.window_draw(vis(VisId::Word)).is_none()), (vis(VisId::Word), true));
  keys(&mut a, "fm");
  assert_eq!(a.layout.panel(vis(VisId::Network)).map(|p| (p.rect, p.shown)), Some((place, Shown::Open)));
  assert!(a.layout.corner.is_none() && a.window_draw(vis(VisId::Word)).is_some());
}

// ---- the window --------------------------------------------------------------------------------

/// spec: vis.middle
#[test]
fn a_window_sized_while_a_visual_has_the_middle_is_after_it_as_any_window_of_that_size() {
  let (mut a, mut b) = (near(&[VisId::Word]), near(&[VisId::Word]));
  middle(&mut a, VisId::Word);
  b.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Word))));
  for (size, scale) in [
    ((2560.0, 1440.0), 1.0),
    ((1600.0, 900.0), 1.25),
    ((1366.0, 768.0), 1.0),
    ((1280.0, 720.0), 1.5),
    ((1000.0, 700.0), 1.0),
    ((800.0, 560.0), 1.0),
    ((640.0, 360.0), 1.0),
    ((1920.0, 1080.0), 1.0),
  ] {
    let size = vec2(size.0, size.1);
    for x in [&mut a, &mut b] {
      x.resize(size, scale);
    }
    let c = corner(&a);
    let window = Rect::from_min_max(pos2(0.0, STRIP), size.to_pos2());
    let visual = a.layout.panel(vis(VisId::Word)).unwrap().rect;
    assert!(window.contains_rect(visual) && window.contains_rect(c.cells) && window.contains_rect(c.head), "{size}: {c:?} in {visual:?}");
    assert!(c.cells.width() >= 100.0 && c.cells.height() >= 100.0, "{size}: the universe is seen: {:?}", c.cells);
    let whole = |v: f32| ((v * scale).round() - v * scale).abs() < 0.01;
    assert!([c.cells.min.x, c.cells.min.y, c.cells.max.x, c.cells.max.y].into_iter().all(whole), "{size} at {scale}: on whole pixels: {:?}", c.cells);
    the_universe_is_shown(&mut a);
    // put back, it is what the window would have had
    keys(&mut a, "fm");
    if !a.layout.small {
      let shown = |x: &App| x.layout.panels.iter().map(|p| (p.id, p.rect, p.shown)).collect::<Vec<_>>();
      assert_eq!(shown(&a), shown(&b), "{size}");
      assert_eq!(a.view, b.view, "{size}");
    }
    middle(&mut a, VisId::Word);
  }
}

/// spec: vis.middle
#[test]
fn over_a_small_window_the_visual_put_back_is_the_one_open_there() {
  let mut a = near(&[VisId::Word, VisId::Network]);
  middle(&mut a, VisId::Word);
  a.resize(vec2(1000.0, 700.0), 1.0);
  assert!(a.layout.small && a.layout.corner.is_some());
  keys(&mut a, "fm");
  let shown = |a: &App, id: PanelId| a.layout.panel(id).unwrap().shown;
  let (word, network) = (vis(VisId::Word), vis(VisId::Network));
  assert_eq!((shown(&a, word), shown(&a, network)), (Shown::Open, Shown::Closed));
  // the other one's lamp shows it there, in place of this one, and does not close it unseen
  assert!(a.toggle_visual(VisId::Network));
  assert_eq!((shown(&a, word), shown(&a, network)), (Shown::Closed, Shown::Open));
  // and so does a panel's key: the board keeps both open for a larger window
  a.apply(Command::act("probe.frames"));
  assert_eq!(shown(&a, PanelId::Frames), Shown::Open);
  a.apply(Command::Panel(PanelCmd::Open(word)));
  assert_eq!(shown(&a, PanelId::Frames), Shown::Closed);
  a.apply(Command::act("probe.frames"));
  assert_eq!(shown(&a, PanelId::Frames), Shown::Open, "shown again, not closed unseen");
  // closed in the middle over a small window, its lamp is out there; a larger one has it still
  open(&mut a, VisId::Word);
  middle(&mut a, VisId::Word);
  button(&mut a, VisId::Word, "close");
  assert!(!a.vis_on(VisId::Word) && a.layout.corner.is_none());
  a.resize(vec2(1920.0, 1080.0), 1.0);
  assert!(a.vis_on(VisId::Word) && a.layout.corner.is_none());
}

/// spec: vis.middle
/// spec: view.keep
#[test]
fn another_pattern_is_fitted_in_the_corner_and_then_in_the_window_and_a_view_is_kept_as_the_windows() {
  let (mut a, mut b) = (near(&[VisId::Word]), near(&[VisId::Word]));
  b.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Word))));
  // a view kept from the corner is the window's, and brought back there is what the corner showed
  middle(&mut a, VisId::Word);
  for x in [&mut a, &mut b] {
    x.apply(Command::arg("view.keep", Arg::Digit(4)));
  }
  let kept = |x: &App| x.settings.patterns.values().filter_map(|n| n.kept.get(&4).copied()).collect::<Vec<_>>();
  assert_eq!(kept(&a), kept(&b));
  assert_eq!(kept(&a).len(), 1);
  let c = a.view;
  let at = corner(&a).cells.center();
  a.apply(Command::Pointer(PointerCmd::Wheel(-2.0, at)));
  assert_ne!(a.view, c);
  a.apply(Command::arg("view.recall", Arg::Digit(4)));
  assert_eq!(a.view, c);
  // another pattern
  let glider = scratch("glider.rle", GLIDER.as_bytes());
  for x in [&mut a, &mut b] {
    x.apply(Command::value("file.open", &glider.to_string_lossy()));
    wait(x, Duration::from_secs(20), |x, f| x.doc.rule.name() == "B3/S23" && f.generation == 0 && f.view == x.placed().view).expect("opened");
  }
  let c = corner(&a).cells;
  assert!(c.contains(at_cell(&a, (0, 0))) && c.contains(at_cell(&a, (2, 2))), "the glider in the corner");
  the_universe_is_shown(&mut a);
  keys(&mut a, "fm");
  assert_eq!(a.view, b.view, "fitted in the window as it is with nothing in the middle");
}

/// spec: vis.middle
/// spec: full.clean
#[test]
fn the_clean_view_the_card_and_the_screensaver_have_the_whole_window_and_the_middle_is_so_again_after() {
  let mut a = near(&[VisId::Word]);
  middle(&mut a, VisId::Word);
  let (c, view) = (corner(&a), a.view);
  let whole = [0.0, 0.0, 1920.0, 1080.0];
  a.apply(Command::act("full.clean"));
  assert!(a.clean && a.layout.corner.is_none() && a.universe_box() == whole);
  the_universe_is_shown(&mut a);
  a.apply(Command::act("full.clean"));
  assert_eq!((corner(&a), a.view), (c, view));
  a.apply(Command::act("light.card"));
  assert!(a.card && a.layout.corner.is_none() && a.universe_box() == whole);
  a.apply(Command::act("light.card"));
  assert_eq!((corner(&a), a.view), (c, view));
  a.apply(Command::act("full.saver"));
  assert!(a.saver.is_some() && a.layout.corner.is_none() && a.universe_box() == whole);
  wait(&mut a, Duration::from_secs(20), |_, f| f.generation < 100).expect("the screensaver's own pattern");
  press(&mut a, Key::Escape);
  let r = wait(&mut a, Duration::from_secs(30), |a, _| a.saver.is_none() && !a.clean && a.layout.corner.is_some() && a.view == view);
  assert!(r.is_some(), "the middle and what its corner showed: {:?} for {view:?}", a.view);
  the_universe_is_shown(&mut a);
}

/// spec: vis.middle
/// spec: own.settings
#[test]
fn a_board_kept_with_a_visual_in_the_middle_opens_so() {
  let mut a = near(&[VisId::Word]);
  middle(&mut a, VisId::Word);
  let text = serde_json::to_string(&a.settings).unwrap();
  let size = vec2(1920.0, 1080.0);
  let started = |settings| App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  let b = started(serde_json::from_str(&text).unwrap());
  assert_eq!(corner(&b), corner(&a));
  // the pattern whole in the corner at the first frame
  let bb = b.session.with(|u| u.bounding_box()).unwrap();
  let c = corner(&b).cells.expand(1.0);
  assert!(c.contains(at_cell(&b, (bb.x, bb.y))) && c.contains(at_cell(&b, (bb.x + bb.w as i64 - 1, bb.y + bb.h as i64 - 1))));
  // and with a visual the board has closed since, or that has no panel, nobody has the middle
  for v in [VisId::Word, VisId::Epoch] {
    let mut s: ghl_ui::settings::Settings = serde_json::from_str(&text).unwrap();
    s.board.middle = Some(v);
    s.board.panel_mut(vis(VisId::Word)).shown = Shown::Closed;
    let b = started(s);
    assert!(b.layout.corner.is_none() && b.settings.board.middle.is_none());
  }
}

// ---- nothing over the corner -------------------------------------------------------------------

/// A soup of `rule`, some generations on, the cursor on it.
fn soup(rule: &str, size: Vec2) -> App {
  let mut a = App::new(AppConfig { size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("file.soup", &format!("256 {rule} 7")));
  assert_eq!(a.doc.rule.name(), rule, "{}", said(&a));
  a.apply(Command::value("run.step-n", "64"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 64).expect("stepped");
  a.cursor = Some((120, 100));
  a
}

/// Each visual built, given the middle of windows of several sizes over `h`'s universe: no mark of
/// it lies on the universe's corner, on its heading, or out of the visual, and the numbers over the
/// corner end where it begins. `own` are those whose last step must have its three parts.
fn none_reaches_the_corner(h: &mut H, what: &str, own: &[VisId]) {
  h.run_steps(3);
  for v in built() {
    if h.state().app.vis_disabled(v).is_some() {
      assert!(!own.contains(&v), "{what}: {}", v.name());
      continue;
    }
    open(&mut h.state_mut().app, v);
    for (size, scale) in
      [((640.0, 360.0), 1.0), ((1280.0, 720.0), 1.0), ((1600.0, 844.0), 1.0), ((1600.0, 900.0), 1.25), ((1920.0, 1032.0), 1.0), ((1920.0, 1080.0), 1.0), ((2560.0, 1440.0), 1.0)]
    {
      let a = &mut h.state_mut().app;
      a.resize(vec2(size.0, size.1), scale);
      middle(a, v);
      wait(a, Duration::from_secs(10), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{what}: {}'s data", v.name()));
      // (a moment later: the data of this step, where they differ by it)
      for _ in 0..4 {
        a.session.settle();
        a.tick(a.now + 0.02);
      }
      let m = made(h, v);
      let c = corner(&h.state().app);
      let at = format!("{what}, {} at {size:?}, step {}", v.name(), m.draw.step);
      // the corner's own marks: its heading, its scale, the line round its cells
      let kept_off = [c.cells.expand(1.0 / scale), c.head];
      let marks: Vec<(Part, Rect)> = m.marks.iter().filter(|(p, r)| !(*p == Part::Panel && kept_off.iter().any(|k| k.expand(1.0).contains_rect(*r)))).copied().collect();
      assert!(marks.len() > 3, "guard: {at}: it draws something: {}", marks.len());
      let b = body(m.draw.rect, m.draw.step);
      for (part, r) in &marks {
        for k in kept_off {
          let r = r.shrink(0.6);
          assert!(!r.is_positive() || !r.intersects(k), "{at}: a mark of its {part:?} at {r:?} is on the corner's {k:?}");
        }
        assert!(m.draw.rect.expand(1.0).contains_rect(*r), "{at}: a mark of its {part:?} at {r:?} out of it: {:?}", m.draw.rect);
      }
      let left = marks.iter().filter(|x| x.0 == Part::Left).fold(Rect::NOTHING, |r, x| r.union(x.1));
      if let (Some(end), true) = (c.column_ends, left.is_positive()) {
        assert!(left.max.y <= end + 0.6, "{at}: its numbers end at {}, {} at the most", left.max.y - b.min.y, end - b.min.y);
      }
      if own.contains(&v) && m.draw.step == 3 {
        let words = m.draw.got.as_ref().and_then(|g| g.data.downcast_ref::<ghl_ui::app::vis_eng::CellsData>()).map(|d| (d.generation, d.holder, d.tiles.len(), d.why.clone()));
        assert!(m.wide.is_some(), "{at}: with its numbers, its picture and its terms: {words:?}, {:?}, box {:?}", h.state().app.session.status().holder, h.state().app.bbox);
      }
      keys(&mut h.state_mut().app, "fm");
    }
    let a = &mut h.state_mut().app;
    a.resize(vec2(1920.0, 1080.0), 1.0);
    button(a, v, "close");
  }
}

const OF_THE_WORD: [VisId; 6] = [VisId::Network, VisId::GateRows, VisId::Word, VisId::BitPlanes, VisId::Paths, VisId::TableLoads];

/// spec: vis.middle
/// spec: vis.rules
#[test]
fn no_mark_of_any_visual_reaches_the_corner_whatever_the_rule() {
  for rule in ["B3/S23", "Hutton32", "JvN29", "WireWorld", "Langtons-Loops"] {
    let (mut h, _rs) = harness(soup(rule, vec2(1920.0, 1080.0)));
    none_reaches_the_corner(&mut h, rule, &OF_THE_WORD);
  }
}

/// spec: vis.middle
#[test]
fn no_mark_of_any_visual_reaches_the_corner_with_every_number_it_has() {
  // plain cells hold the squares: tiles, strips, the tile's own reading
  let (mut h, _rs) = harness(squares_on_cells(&[]));
  let own = [&OF_THE_WORD[..], &[VisId::Strips, VisId::Tiles, VisId::Selection]].concat();
  none_reaches_the_corner(&mut h, "the squares on plain cells", &own);
  // and a turmite's cells, stepped by events
  let mut a = app_with(golly("Turmites/Highway2074575.rle"));
  hold(&mut a, ghl::EngineKind::Host);
  a.apply(Command::value("run.step-n", "3000"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 3000).expect("stepped");
  hold(&mut a, ghl::EngineKind::HostCells);
  for g in 3001..=3003 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |_, f| f.generation == g).expect("stepped");
  }
  let bb = a.session.with(|u| u.bounding_box()).unwrap();
  a.cursor = Some((bb.x + bb.w as i64 / 2, bb.y + bb.h as i64 / 2));
  let (mut h, _rs) = harness(a);
  none_reaches_the_corner(&mut h, "a turmite", &[VisId::Events]);
}

/// spec: vis.middle
#[test]
fn no_mark_of_any_visual_reaches_the_corner_however_far_the_run_and_its_cells_have_gone() {
  // a glider as far as plain cells go, and as the recursion does
  for (far, held) in [(1u64 << 36, ghl::EngineKind::HostCells), (1 << 61, ghl::EngineKind::Host)] {
    let mut a = app_with(scratch("glider.rle", GLIDER.as_bytes()));
    hold(&mut a, ghl::EngineKind::Host);
    a.apply(Command::value("run.step-n", &far.to_string()));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == far).expect("stepped");
    hold(&mut a, held);
    for g in 1..=20 {
      a.apply(Command::act("run.step"));
      wait(&mut a, Duration::from_secs(10), |_, f| f.generation == far + g).expect("stepped");
    }
    a.cursor = Some(((far / 4) as i64 + 6, (far / 4) as i64 + 6));
    let (mut h, _rs) = harness(a);
    let tiles: &[VisId] = if held == ghl::EngineKind::HostCells { &[VisId::Strips, VisId::Tiles] } else { &[] };
    none_reaches_the_corner(&mut h, &format!("a glider at generation {far}"), &[&OF_THE_WORD[..], tiles].concat());
  }
}

// ---- as it looks -------------------------------------------------------------------------------

fn shot(h: &mut H, rs: &egui_wgpu::RenderState) -> image::RgbaImage {
  h.run_steps(4);
  prepare(h, rs);
  h.render().expect("a render")
}

/// spec: vis.middle
#[test]
fn the_cells_in_the_corner_are_the_universes_pixel_by_pixel_and_none_is_drawn_beside_it() {
  let mut a = squares(&[VisId::Word]);
  a.cursor = None;
  // no glow round the chrome, and the ground black: a cell's light alone
  a.settings.light.halo = false;
  a.settings.light.ground = false;
  crate::common::opened_long_ago(&mut a);
  look(&mut a, ViewState::centred(545, 300, Scale::Px(16)));
  let (mut h, rs) = harness(a);
  h.run_steps(2);
  let a = &mut h.state_mut().app;
  middle(a, VisId::Word);
  the_universe_is_shown(a);
  let img = shot(&mut h, &rs);
  let a = &h.state().app;
  let Scale::Px(n) = a.view.scale else { panic!("{:?}", a.view.scale) };
  let [x0, y0, w, hh] = a.corner_px().unwrap();
  let palette = ghl_ui::app::palette_of(&a.doc.rule);
  let (mut lit, mut dark, mut off) = (0, 0, Vec::new());
  let first = a.view.cell_at(w as f64, hh as f64, 0.5, 0.5);
  let last = a.view.cell_at(w as f64, hh as f64, w as f64 - 0.5, hh as f64 - 0.5);
  let r = ghl::Rect::new(first.0, first.1, (last.0 - first.0 + 1) as u64, (last.1 - first.1 + 1) as u64);
  let states = a.session.with(move |u| {
    let mut out = vec![0u8; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  });
  for (i, &s) in states.iter().enumerate() {
    let (cx, cy) = (r.x + (i as u64 % r.w) as i64, r.y + (i as u64 / r.w) as i64);
    let (px, py) = a.view.pixel_of(w as f64, hh as f64, cx, cy);
    if px < 1.0 || py < 1.0 || px >= w as f64 - 1.0 || py >= hh as f64 - 1.0 {
      continue;
    }
    let p = img.get_pixel(x0 + px as u32, y0 + py as u32).0;
    let c = palette[s as usize];
    if s == 0 {
      dark += 1;
      if p[..3].iter().any(|&v| v > 40) {
        off.push(((cx, cy), s, p));
      }
    } else {
      lit += 1;
      let near = |a: u8, b: u8| (a as i32 - b as i32).abs() <= 60;
      if n >= 3 && !(near(p[0], c[0]) && near(p[1], c[1]) && near(p[2], c[2])) {
        off.push(((cx, cy), s, p));
      }
    }
  }
  assert!(lit > 100 && dark > 100, "guard: cells of both kinds: {lit}, {dark}");
  assert!(off.len() * 50 < lit + dark, "{} of {} cells are not of their colour: {:?}", off.len(), lit + dark, &off[..off.len().min(8)]);
  // beside the corner is the visual's plate alone (past the bar at its left that marks the focus)
  let c = corner(a);
  let p = a.layout.panel(vis(VisId::Word)).unwrap().rect;
  let gap = Rect::from_min_max(pos2(p.min.x + 8.0, c.cells.min.y), pos2(c.cells.min.x - 3.0, c.cells.max.y));
  let plate = img.get_pixel(gap.center().x as u32, gap.center().y as u32).0;
  for y in (gap.min.y as u32..gap.max.y as u32).step_by(3) {
    for x in (gap.min.x as u32..gap.max.x as u32).step_by(3) {
      let q = img.get_pixel(x, y).0;
      assert!(q[..3].iter().zip(&plate[..3]).all(|(a, b)| a.abs_diff(*b) <= 12), "a mark beside the corner at {x}, {y}: {q:?} for {plate:?}");
    }
  }
  // and put back, the window has them again
  keys(&mut h.state_mut().app, "fm");
  the_universe_is_shown(&mut h.state_mut().app);
  let img = shot(&mut h, &rs);
  let a = &h.state().app;
  let at: Vec<Pos2> =
    states.iter().enumerate().filter(|(_, &s)| s != 0).map(|(i, _)| at_cell(a, (r.x + (i as u64 % r.w) as i64, r.y + (i as u64 / r.w) as i64))).filter(|&p| free(a, p)).collect();
  // (at sixteen pixels a cell is an icon, some of its pixels black)
  let lit = |p: &&Pos2| (0..13 * 13).any(|k| img.get_pixel((p.x as i32 - 6 + k % 13) as u32, (p.y as i32 - 6 + k / 13) as u32).0[..3].iter().any(|&v| v > 40));
  let seen = at.iter().filter(lit).count();
  assert!(at.len() > 100 && seen == at.len(), "{seen} of {} live cells", at.len());
}

/// The squares for a picture: `v` in the middle, the cursor on the drawings' word.
fn picture(v: VisId, size: Vec2, name: &str) {
  let mut a = squares_on_cells(&[v]);
  a.resize(size, 1.0);
  look(&mut a, ViewState::centred(545, 300, Scale::Px(8)));
  crate::common::opened_long_ago(&mut a);
  middle(&mut a, v);
  the_universe_is_shown(&mut a);
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).expect("its data");
  let (mut h, rs) = harness(a);
  h.run_steps(6);
  pin_fetches(&mut h.state_mut().app);
  snapshot(&mut h, &rs, name);
}

/// spec: vis.middle
#[test]
fn as_it_looks_with_its_numbers_over_the_corner() {
  picture(VisId::Network, vec2(1920.0, 1080.0), "vis_middle_1920x1080");
}

/// spec: vis.middle
#[test]
fn as_it_looks_in_a_smaller_window_beside_a_column_of_the_universes_own() {
  picture(VisId::Word, vec2(1280.0, 720.0), "vis_middle_1280x720");
}
