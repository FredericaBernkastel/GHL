//! Panels by the pointer (ui/spec.html, Anatomy of the window: A panel; Snapping, and groups):
//! every gesture made as a person makes it, on the controls the screen reader sees. A panel is
//! found by its name (`Pane`), taken by its head (`Move …`, a title bar) or by one of its edges
//! and corners (`Size … by its …`, a splitter), pressed, moved and let go of with the pointer;
//! where it then stands is read back from the same nodes.

use crate::common;

use common::{e2e::*, *};
use egui::{pos2, vec2, Modifiers, Pos2, Rect, Role, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use ghl_ui::{
  app::{
    pages::{Section, Value},
    Command, Focus, PanelCmd, SettingCmd,
  },
  board::{Edges, PanelId, Place, Shown},
  keys::Key,
  layout::{HEAD, STRIP},
  vis::VisId,
};

type H = Harness<'static, World>;

const W: f32 = 1920.0;
const HT: f32 = 1080.0;

/// The window under the strip.
fn under() -> Rect {
  Rect::from_min_max(pos2(0.0, STRIP), pos2(W, HT))
}

/// A panel's rectangle, as the screen reader is told it.
fn pane(h: &H, id: PanelId) -> Rect {
  h.get_by_role_and_label(Role::Pane, id.name()).rect()
}

fn has_pane(h: &H, id: PanelId) -> bool {
  h.query_by_role_and_label(Role::Pane, id.name()).is_some()
}

fn grip(id: PanelId) -> String {
  format!("Move {}", id.name())
}

fn edge(id: PanelId, words: &str) -> String {
  format!("Size {} by its {words}", id.name())
}

fn shown(h: &H, id: PanelId) -> Shown {
  h.state().app.layout.panel(id).expect("on the board").shown
}

/// Press at `from`, and hold.
fn press(h: &mut H, from: Pos2, mods: Modifiers) {
  if mods != Modifiers::NONE {
    h.event(egui::Event::ModifiersChanged(mods));
  }
  h.hover_at(from);
  h.run_steps(1);
  h.drag_at(from);
  h.run_steps(1);
}

/// The pointer held, moved to `to` in four steps from `from`; then a pass more, for the screen
/// reader to be told where the app has the panel now (it learns of a move a pass after the pointer
/// made it, as the window draws it).
fn move_to(h: &mut H, from: Pos2, to: Pos2) {
  for i in 1..=4 {
    h.hover_at(from + (to - from) * (i as f32 / 4.0));
    h.run_steps(1);
  }
  h.run_steps(1);
}

/// Let go at `at`.
fn release(h: &mut H, at: Pos2, mods: Modifiers) {
  h.drop_at(at);
  h.run_steps(2);
  if mods != Modifiers::NONE {
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(1);
  }
}

/// Take the control named `label` at `at` within it (0..1 across, 0..1 down), move the pointer
/// by `by`, and let go.
fn drag_at(h: &mut H, label: &str, at: Vec2, by: Vec2, mods: Modifiers) {
  let r = h.get_by_label(label).rect();
  let from = r.min + r.size() * at;
  press(h, from, mods);
  move_to(h, from, from + by);
  release(h, from + by, mods);
}

/// Take the control named `label` at its centre, move the pointer by `by`, and let go.
fn drag(h: &mut H, label: &str, by: Vec2, mods: Modifiers) {
  drag_at(h, label, vec2(0.5, 0.5), by, mods);
}

/// A click at a point, as the pointer makes it.
fn click_at(h: &mut H, at: Pos2) {
  h.hover_at(at);
  h.run_steps(1);
  h.drag_at(at);
  h.run_steps(1);
  h.drop_at(at);
  h.run_steps(2);
}

fn key(h: &mut H, k: Key) {
  h.state_mut().app.apply(Command::key(k));
  h.run_steps(2);
}

fn chars(h: &mut H, s: &str) {
  for c in s.chars() {
    common::ch(&mut h.state_mut().app, c);
    h.run_steps(1);
  }
}

/// spec: frame.panel-move
#[test]
fn a_panel_taken_by_its_head_follows_the_pointer_stays_in_the_window_and_esc_puts_it_back() {
  let (mut h, _rs) = harness(app());
  let r = pane(&h, PanelId::Drawer);
  drag(&mut h, &grip(PanelId::Drawer), vec2(400.0, 120.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), r.translate(vec2(400.0, 120.0)), "where it was let go, as large as it was");
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Drawer), "the panel taken has the focus");
  // never out of the window
  drag(&mut h, &grip(PanelId::Drawer), vec2(3000.0, 3000.0), Modifiers::CTRL);
  let out = pane(&h, PanelId::Drawer);
  assert!(under().contains_rect(out), "inside the window under the strip: {out:?}");
  assert_eq!(out.max, under().max, "in its lower right corner");
  // Esc before letting go
  let before = pane(&h, PanelId::Drawer);
  let from = h.get_by_label(&grip(PanelId::Drawer)).rect().center();
  press(&mut h, from, Modifiers::CTRL);
  move_to(&mut h, from, from - vec2(300.0, 200.0));
  assert_eq!(pane(&h, PanelId::Drawer), before.translate(vec2(-300.0, -200.0)), "guard: it follows the pointer");
  key(&mut h, Key::Escape);
  assert_eq!(pane(&h, PanelId::Drawer), before, "Esc puts it back");
  move_to(&mut h, from - vec2(300.0, 200.0), from - vec2(100.0, 50.0));
  assert_eq!(pane(&h, PanelId::Drawer), before, "and the pointer still held moves it no more");
  release(&mut h, from - vec2(100.0, 50.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), before);
  assert!(h.state().app.drag.is_none(), "nothing left in hand");
}

/// spec: frame.panel-resize
#[test]
fn a_panel_is_sized_by_each_edge_and_corner_between_its_smallest_and_the_window() {
  let (mut h, _rs) = harness(app());
  // the drawer in the middle of the window, room at every side
  let r = pane(&h, PanelId::Drawer);
  drag(&mut h, &grip(PanelId::Drawer), pos2(700.0, 300.0) - r.min, Modifiers::CTRL);
  for (e, words) in Edges::ALL {
    let r = pane(&h, PanelId::Drawer);
    let d = vec2(
      if e.left {
        -30.0
      } else if e.right {
        30.0
      } else {
        0.0
      },
      if e.top {
        -20.0
      } else if e.bottom {
        20.0
      } else {
        0.0
      },
    );
    drag(&mut h, &edge(PanelId::Drawer, words), d, Modifiers::CTRL);
    let want = Rect::from_min_max(
      r.min + vec2(if e.left { d.x } else { 0.0 }, if e.top { d.y } else { 0.0 }),
      r.max + vec2(if e.right { d.x } else { 0.0 }, if e.bottom { d.y } else { 0.0 }),
    );
    assert_eq!(pane(&h, PanelId::Drawer), want, "sized by its {words}: that edge moved as far as the pointer, the others stayed");
  }
  // no smaller than its content can be read at, the edges not dragged staying
  let r = pane(&h, PanelId::Drawer);
  drag(&mut h, &edge(PanelId::Drawer, "lower right corner"), -r.size(), Modifiers::CTRL);
  let small = pane(&h, PanelId::Drawer);
  assert_eq!(small.size(), PanelId::Drawer.min_size(), "its smallest");
  assert_eq!(small.min, r.min);
  drag(&mut h, &edge(PanelId::Drawer, "upper left corner"), r.size(), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer).max, small.max, "from the other corner too, the far edges staying");
  // no larger than the window under the strip
  drag(&mut h, &edge(PanelId::Drawer, "upper left corner"), vec2(-3000.0, -3000.0), Modifiers::CTRL);
  drag(&mut h, &edge(PanelId::Drawer, "lower right corner"), vec2(3000.0, 3000.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), under(), "the window under the strip, and no more");
  // Esc during a size puts it back
  let before = pane(&h, PanelId::Drawer);
  let from = h.get_by_label(&edge(PanelId::Drawer, "right edge")).rect().center();
  press(&mut h, from, Modifiers::CTRL);
  move_to(&mut h, from, from - vec2(500.0, 0.0));
  assert_eq!(pane(&h, PanelId::Drawer).width(), before.width() - 500.0, "guard: it follows");
  key(&mut h, Key::Escape);
  release(&mut h, from - vec2(500.0, 0.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), before, "Esc before letting go puts it back");
}

/// spec: frame.panel-detail
#[test]
fn a_panel_sized_larger_by_its_corner_draws_more_detail_and_gives_it_back_when_smaller() {
  let (mut h, rs) = harness(app());
  let mut steps = Vec::new();
  for s in [vec2(200.0, 140.0), vec2(300.0, 300.0), vec2(600.0, 500.0), vec2(300.0, 300.0), vec2(600.0, 500.0)] {
    let r = pane(&h, PanelId::Drawer);
    drag(&mut h, &edge(PanelId::Drawer, "lower right corner"), r.min + s - r.max, Modifiers::CTRL);
    assert_eq!(pane(&h, PanelId::Drawer).size(), s, "the size it was let go at");
    steps.push(h.state().app.layout.panel(PanelId::Drawer).unwrap().step);
  }
  assert_eq!(steps, vec![0, 1, 2, 1, 2], "the most detailed step that fits whole, there and back");
  // the pointer gone, its buttons go after 0.3 s
  h.run_steps(30);
  snapshot(&mut h, &rs, "drawer_last_step");
  assert!(has(&h, "Patterns: sort by date"), "at its last step every column, sortable");
}

/// spec: frame.panel-snap
#[test]
fn an_edge_brought_within_ten_points_snaps_onto_the_edge_it_faces_unless_ctrl_is_held() {
  let (mut h, _rs) = harness(app());
  let readout = pane(&h, PanelId::Readout);
  let drawer = pane(&h, PanelId::Drawer);
  // the drawer's top brought within 7 points under the readout's bottom, its left 4 to the right of
  // the readout's
  let from = h.get_by_label(&grip(PanelId::Drawer)).rect().center();
  let to = from + vec2(readout.min.x + 4.0 - drawer.min.x, readout.max.y + 7.0 - drawer.min.y);
  press(&mut h, from, Modifiers::NONE);
  move_to(&mut h, from, to);
  assert!(!h.state().app.drag.as_ref().expect("in hand").seams.is_empty(), "the seam is lit while the pointer holds it");
  release(&mut h, to, Modifiers::NONE);
  assert!(h.state().app.drag.is_none() && h.state().app.scene().seams.is_empty(), "and goes out when it is let go");
  let d = pane(&h, PanelId::Drawer);
  assert_eq!(d.min.y, readout.max.y, "the two touch with no gap");
  assert_eq!(d.min.x, readout.min.x, "and an end within reach lines up");
  assert_eq!(pane(&h, PanelId::Readout), readout, "the panel snapped to never moves");
  // with Ctrl held nothing snaps (a move under egui's few points is a click, not a drag)
  drag(&mut h, &grip(PanelId::Drawer), vec2(8.0, 9.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer).min, d.min + vec2(8.0, 9.0));
  // an edge sized near another snaps onto it too
  let r = pane(&h, PanelId::Drawer);
  drag_at(&mut h, &edge(PanelId::Drawer, "top edge"), vec2(0.25, 0.5), vec2(0.0, -9.0), Modifiers::NONE);
  assert_eq!(pane(&h, PanelId::Drawer).min.y, readout.max.y, "the top edge sized onto the readout's bottom");
  assert_eq!(pane(&h, PanelId::Drawer).max, r.max);
}

/// The readout and the drawer stacked, their seam shared, linked by the chain on it.
fn stacked_and_linked(h: &mut H) {
  let readout = pane(h, PanelId::Readout);
  let drawer = pane(h, PanelId::Drawer);
  drag(h, &grip(PanelId::Drawer), vec2(readout.min.x - drawer.min.x, readout.max.y - drawer.min.y), Modifiers::CTRL);
  let drawer = pane(h, PanelId::Drawer);
  assert_eq!(drawer.min.y, readout.max.y, "guard: stacked");
  // the chain shows on the seam with the pointer over either panel
  let label = "Link Readout and Patterns";
  h.hover_at(drawer.center());
  h.run_steps(3);
  click_button(h, label);
  assert!(h.state().app.settings.board.linked(PanelId::Readout, PanelId::Drawer), "a click on the chain links them");
}

/// spec: frame.panel-link
#[test]
fn a_lit_chain_moves_both_panels_as_one_and_a_shared_seam_sizes_both() {
  let (mut h, _rs) = harness(app());
  assert!(h.query_by_label("Link Readout and Patterns").is_none(), "guard: apart, no chain");
  stacked_and_linked(&mut h);
  let (r0, d0) = (pane(&h, PanelId::Readout), pane(&h, PanelId::Drawer));
  // the group moved by either head
  drag(&mut h, &grip(PanelId::Drawer), vec2(500.0, 30.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Readout), r0.translate(vec2(500.0, 30.0)), "the panel linked moved with it");
  assert_eq!(pane(&h, PanelId::Drawer), d0.translate(vec2(500.0, 30.0)), "the group moved as one, its seam shut");
  // the seam they share sized: both edges move
  let (r1, d1) = (pane(&h, PanelId::Readout), pane(&h, PanelId::Drawer));
  drag_at(&mut h, &edge(PanelId::Readout, "bottom edge"), vec2(0.2, 0.5), vec2(0.0, 40.0), Modifiers::CTRL);
  let (r2, d2) = (pane(&h, PanelId::Readout), pane(&h, PanelId::Drawer));
  assert_eq!(r2.max.y, r1.max.y + 40.0, "the readout is taller");
  assert_eq!(d2.min.y, r2.max.y, "the seam stayed shut");
  assert_eq!(d2.max.y, d1.max.y, "the drawer's far edge stayed: it is shorter by as much");
  // no further than the other's smallest
  drag_at(&mut h, &edge(PanelId::Readout, "bottom edge"), vec2(0.2, 0.5), vec2(0.0, 2000.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer).height(), PanelId::Drawer.min_size().y, "the drawer at its smallest, and the seam stops there");
  assert_eq!(pane(&h, PanelId::Drawer).min.y, pane(&h, PanelId::Readout).max.y, "still shut");
  // a minimized panel keeps its place in the group and moves with it
  let (r3, d3) = (pane(&h, PanelId::Readout), pane(&h, PanelId::Drawer));
  h.hover_at(d3.center());
  h.run_steps(3);
  click_button(&mut h, "Minimize the panel to its head, or open it (Patterns)");
  drag_at(&mut h, &grip(PanelId::Readout), vec2(0.9, 0.5), vec2(-100.0, 0.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer).min, d3.min + vec2(-100.0, 0.0), "the head moved with the group");
  h.hover_at(pane(&h, PanelId::Drawer).center());
  h.run_steps(3);
  click_button(&mut h, "Minimize the panel to its head, or open it (Patterns)");
  assert_eq!(pane(&h, PanelId::Drawer), d3.translate(vec2(-100.0, 0.0)), "open again, under the readout");
  // a closed one leaves the group while it is closed, and comes back to it where the group left
  // it; where the group has moved away, it opens on its own, unlinked
  let r3 = r3.translate(vec2(-100.0, 0.0));
  let close_readout = |h: &mut H| {
    h.hover_at(pane(h, PanelId::Readout).center());
    h.run_steps(3);
    click_button(h, "Close the panel (Readout)");
  };
  close_readout(&mut h);
  click_button(&mut h, "Readout panel: off");
  assert_eq!(pane(&h, PanelId::Readout), r3, "the readout opens where it was");
  assert!(h.state().app.settings.board.linked(PanelId::Readout, PanelId::Drawer), "back in the group");
  close_readout(&mut h);
  let d4 = pane(&h, PanelId::Drawer);
  drag(&mut h, &grip(PanelId::Drawer), vec2(0.0, 60.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), d4.translate(vec2(0.0, 60.0)), "alone while the readout is closed");
  click_button(&mut h, "Readout panel: off");
  assert_eq!(pane(&h, PanelId::Readout), r3, "the readout opens where it was");
  assert!(!h.state().app.settings.board.linked(PanelId::Readout, PanelId::Drawer), "apart from the drawer now, so unlinked");
  drag(&mut h, &grip(PanelId::Drawer), vec2(0.0, -60.0), Modifiers::NONE);
  assert_eq!(pane(&h, PanelId::Readout), r3, "it stays where the drawer is moved");
  assert_eq!(pane(&h, PanelId::Drawer).min.y, r3.max.y, "the drawer snapped back under it");
  // a click on the lit chain unlinks them
  h.hover_at(pane(&h, PanelId::Drawer).center());
  h.run_steps(3);
  click_button(&mut h, "Link Readout and Patterns");
  assert!(h.state().app.settings.board.linked(PanelId::Readout, PanelId::Drawer), "guard: linked again");
  h.hover_at(pane(&h, PanelId::Drawer).center());
  h.run_steps(3);
  click_button(&mut h, "Link Readout and Patterns");
  assert!(!h.state().app.settings.board.linked(PanelId::Readout, PanelId::Drawer));
  let r4 = pane(&h, PanelId::Readout);
  drag(&mut h, &grip(PanelId::Drawer), vec2(0.0, 100.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Readout), r4, "unlinked, the other stays");
}

/// spec: frame.panel-min
#[test]
fn the_minimize_button_leaves_the_head_in_its_place_which_moves_and_opens_at_its_size() {
  let (mut h, _rs) = harness(app());
  let before = pane(&h, PanelId::Drawer);
  h.hover_at(before.center());
  h.run_steps(3);
  click_button(&mut h, "Minimize the panel to its head, or open it (Patterns)");
  assert_eq!(shown(&h, PanelId::Drawer), Shown::Min);
  assert_eq!(pane(&h, PanelId::Drawer), Rect::from_min_size(before.min, vec2(before.width(), HEAD)), "its head alone, in its place");
  assert!(h.query_by_label(&edge(PanelId::Drawer, "bottom edge")).is_none(), "a head is not sized");
  drag(&mut h, &grip(PanelId::Drawer), vec2(300.0, 100.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer).min, before.min + vec2(300.0, 100.0), "it is moved by its head");
  h.hover_at(pane(&h, PanelId::Drawer).center());
  h.run_steps(3);
  click_button(&mut h, "Minimize the panel to its head, or open it (Patterns)");
  assert_eq!(pane(&h, PanelId::Drawer), before.translate(vec2(300.0, 100.0)), "open at the size it had, where its head was");
}

/// spec: frame.panel-max
#[test]
fn the_maximize_button_fills_the_window_under_the_strip_where_the_head_moves_nothing() {
  let (mut h, _rs) = harness(app());
  let before = pane(&h, PanelId::Readout);
  let place = h.state().app.settings.board.panel(PanelId::Readout).place;
  h.hover_at(before.center());
  h.run_steps(3);
  click_button(&mut h, "Maximize the panel, or put it back (Readout)");
  assert_eq!(pane(&h, PanelId::Readout), under());
  assert_eq!(h.state().app.layout.panel(PanelId::Readout).unwrap().step, PanelId::Readout.steps().len() - 1, "its last step");
  assert!(h.query_by_label(&edge(PanelId::Readout, "right edge")).is_none(), "maximized, it has no edges to size");
  drag_at(&mut h, &grip(PanelId::Readout), vec2(0.5, 0.9), vec2(-200.0, -100.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Readout), under(), "the head of a maximized panel moves nothing");
  assert_eq!(h.state().app.settings.board.panel(PanelId::Readout).place, place, "nor the place it goes back to");
  click_button(&mut h, "Maximize the panel, or put it back (Readout)");
  assert_eq!(pane(&h, PanelId::Readout), before, "where it was, as large as it was");
}

/// spec: frame.panel-undock
#[test]
fn the_undock_button_takes_the_panel_off_the_board_and_its_key_docks_it_in_its_place() {
  let (mut h, _rs) = harness(app());
  let before = pane(&h, PanelId::Drawer);
  h.hover_at(before.center());
  h.run_steps(3);
  click_button(&mut h, "Undock the panel into a window of its own, or dock it (Patterns)");
  assert_eq!(shown(&h, PanelId::Drawer), Shown::Undocked, "a window of its own");
  assert!(!has_pane(&h, PanelId::Drawer), "gone from the main window");
  chars(&mut h, "pu");
  assert_eq!(pane(&h, PanelId::Drawer), before, "back in its place on the board");
}

/// spec: frame.panel-close
#[test]
fn the_close_button_takes_the_panel_to_its_lamp_which_opens_it_where_it_was() {
  let (mut h, _rs) = harness(app());
  let before = pane(&h, PanelId::Readout);
  h.hover_at(before.center());
  h.run_steps(3);
  click_button(&mut h, "Close the panel (Readout)");
  assert!(!has_pane(&h, PanelId::Readout), "gone from the board");
  assert_eq!(h.state().app.focus, Focus::Universe, "the focus back on the universe");
  click_button(&mut h, "Readout panel: off");
  assert_eq!(pane(&h, PanelId::Readout), before, "opened where it was, at its size");
}

/// Every panel but the console has a lamp in the console, lit while it is open. Only while the console is closed do the
/// closed ones stand by themselves in the corner, and it among them.
/// spec: vis.lamps
/// spec: frame.panel-close
#[test]
fn every_panel_has_a_lamp_in_the_console_that_closes_it_and_opens_it_where_it_was() {
  use ghl_ui::app::scene::LampDoes;
  let (mut h, _rs) = harness(app());
  let lit = |h: &H, id| h.state().app.console_scene().opens.iter().find(|l| l.does == Some(LampDoes::Opens(id))).expect("its lamp").on;
  let alone = |h: &H| h.state().app.layout.lamps().is_some();
  let mut n = 0;
  for id in PanelId::ALL.into_iter().filter(|id| *id != PanelId::Console && !id.is_window()) {
    let (on, off) = (format!("{} panel: on", id.name()), format!("{} panel: off", id.name()));
    if !has_pane(&h, id) {
      assert!(!lit(&h, id), "{id:?} is closed, its lamp dark");
      click_button(&mut h, &off);
    }
    let before = pane(&h, id);
    assert!(lit(&h, id), "{id:?} is open, its lamp lit");
    click_button(&mut h, &on);
    assert!(!has_pane(&h, id) && !lit(&h, id), "{id:?} closed by its lamp");
    assert!(!alone(&h) && !has(&h, &format!("Open the {}", id.name().to_lowercase())), "{id:?}: the console has its lamp, and nothing else has one");
    click_button(&mut h, &off);
    assert_eq!(pane(&h, id), before, "{id:?} opened where it was");
    n += 1;
  }
  assert_eq!(n, 8, "guard: the readout, the dial, the boards, the drawer, the frames, the engines, under the cursor, the log");
  // the console closed: the closed ones stand by themselves, and it among them, till it is back
  click_button(&mut h, "Engines panel: on");
  h.hover_at(pane(&h, PanelId::Console).center());
  h.run_steps(3);
  click_button(&mut h, "Close the panel (Overlays)");
  assert!(alone(&h) && !has(&h, "Engines panel: off"));
  click_button(&mut h, "Open the engines");
  assert!(has_pane(&h, PanelId::Engines) && alone(&h));
  click_button(&mut h, "Open the overlays");
  assert!(has_pane(&h, PanelId::Console) && !alone(&h), "the console has them again");
}

/// spec: frame.panel-overlap
#[test]
fn panels_overlap_the_one_handled_last_in_front_or_by_the_setting_the_other_gives_way() {
  let (mut h, _rs) = harness(app());
  click_button(&mut h, "Engines panel: off");
  click_button(&mut h, "Under the cursor panel: off");
  let (engines, probe) = (pane(&h, PanelId::Engines), pane(&h, PanelId::Probe));
  assert!(engines.max.y <= probe.min.y, "guard: apart, the engines above");
  // the lower one made taller, up over the other's lower half
  let up = (probe.min.y - engines.center().y).round();
  drag_at(&mut h, &edge(PanelId::Probe, "top edge"), vec2(0.5, 0.5), vec2(0.0, -up), Modifiers::CTRL);
  let probe2 = pane(&h, PanelId::Probe);
  assert_eq!(probe2.min.y, probe.min.y - up, "the size it was let go at");
  assert_eq!((shown(&h, PanelId::Engines), shown(&h, PanelId::Probe)), (Shown::Open, Shown::Open), "both stay as they are");
  assert_eq!(pane(&h, PanelId::Engines), engines);
  // where they overlap, the one handled last is in front and takes the pointer
  let both = engines.intersect(probe2);
  assert!(both.area() > 1000.0, "guard: they overlap");
  let z = |h: &H, id: PanelId| h.state().app.layout.panel(id).unwrap().z;
  assert!(z(&h, PanelId::Probe) > z(&h, PanelId::Engines), "the one sized last is in front");
  // (at its left: the buttons are at its right)
  let there = pos2(both.min.x + 40.0, both.center().y);
  click_at(&mut h, there);
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Probe), "a click where both are goes to the one in front");
  // a click on the one behind brings it in front
  click_at(&mut h, pos2(engines.center().x, engines.min.y + 20.0));
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Engines));
  assert!(z(&h, PanelId::Engines) > z(&h, PanelId::Probe), "clicked, it is in front");
  click_at(&mut h, there);
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Engines), "and takes the pointer where both are");
  // the setting: the one handled longer ago gives way, and comes back when nothing covers it
  h.state_mut().app.apply(Command::Setting(SettingCmd::Set(Section::Panels, 0, Value::Index(1))));
  h.run_steps(2);
  assert_eq!(shown(&h, PanelId::Engines), Shown::Open, "the one handled last stays whole");
  assert_ne!(shown(&h, PanelId::Probe), Shown::Open, "the other gives way");
  assert!(h.state().app.settings.board.panel(PanelId::Probe).shown == Shown::Open, "on the board it is open still");
  // (held by its body, clear of its top edge's band)
  drag_at(&mut h, &grip(PanelId::Engines), vec2(0.5, 0.25), vec2(-600.0, 0.0), Modifiers::CTRL);
  assert_eq!(shown(&h, PanelId::Probe), Shown::Open, "uncovered, it is back");
  assert_eq!(pane(&h, PanelId::Probe), probe2, "as it was");
}

/// spec: frame.panel-move
#[test]
fn a_panel_closed_by_its_key_while_in_hand_ends_the_gesture_and_opens_movable() {
  let (mut h, _rs) = harness(app());
  let from = h.get_by_label(&grip(PanelId::Drawer)).rect().center();
  press(&mut h, from, Modifiers::CTRL);
  move_to(&mut h, from, from + vec2(100.0, 0.0));
  assert!(h.state().app.drag.is_some(), "guard: in hand");
  chars(&mut h, "px");
  assert!(!has_pane(&h, PanelId::Drawer), "closed by its key");
  move_to(&mut h, from + vec2(100.0, 0.0), from + vec2(200.0, 0.0));
  release(&mut h, from + vec2(200.0, 0.0), Modifiers::CTRL);
  assert!(h.state().app.drag.is_none(), "the gesture is over");
  click_button(&mut h, "Grip: the drawer of patterns");
  let r = pane(&h, PanelId::Drawer);
  drag(&mut h, &grip(PanelId::Drawer), vec2(50.0, 0.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), r.translate(vec2(50.0, 0.0)), "opened, it is moved as before");
}

/// The drawer's tab, as the screen reader is told it.
const TAB: &str = "Grip: the drawer of patterns";
fn tab(h: &H) -> Option<Rect> {
  h.query_by_role_and_label(Role::Button, TAB).map(|n| n.rect())
}

/// The drawer's place on the board, set as no gesture has it: `at`, open or as `shown`.
fn drawer_at(h: &mut H, at: Rect, shown: Shown) {
  let app = &mut h.state_mut().app;
  let size = app.size;
  let p = app.settings.board.panel_mut(PanelId::Drawer);
  (p.place, p.shown) = (Place::of(at, size), shown);
  app.relayout();
  app.chrome_dirty = true;
  h.run_steps(3);
}

/// spec: file.drawer-drawn, frame.panels
#[test]
fn the_drawers_tab_puts_it_away_and_brings_it_back_as_its_key_and_its_menu_row_do() {
  let (mut h, _rs) = harness(app_shipped(2560.0, 1440.0));
  h.run_steps(2);
  let d = pane(&h, PanelId::Drawer);
  // where the main window's drawing has it: 14 by 56 on the drawer's right edge, 46 under its top, which is under its head
  let out = Rect::from_min_size(pos2(288.0, 361.0), vec2(14.0, 56.0));
  assert_eq!(tab(&h), Some(out));
  assert_eq!((d.max.x, d.min.y + 46.0), (out.min.x, out.min.y), "on the drawer's edge");
  // away, it stays as high, at the window's edge; what is beside the drawer stays in its place
  let tiles = pane(&h, PanelId::Vis(VisId::Tiles));
  let away = Rect::from_min_size(pos2(0.0, 361.0), vec2(14.0, 56.0));
  type Way = fn(&mut H);
  let ways: [(&str, Way); 3] = [
    ("the tab", |h| click_at(h, tab(h).expect("there").center())),
    ("its key", |h| apply(h, Command::Key(ghl_ui::keys::Press::new(Key::Char('1'), ghl_ui::keys::Mods::CTRL)))),
    ("its menu's row", |h| {
      click(h, "Window");
      click_menu(h, "The drawer of patterns");
    }),
  ];
  for (name, way) in ways {
    way(&mut h);
    h.run_steps(2);
    assert!(!has_pane(&h, PanelId::Drawer), "{name} puts it away");
    assert_eq!(tab(&h), Some(away), "{name}: the tab stays");
    assert_eq!(pane(&h, PanelId::Vis(VisId::Tiles)), tiles, "{name}: Tiles stays where it is");
    assert!(!has(&h, "Open the patterns"), "{name}: no lamp of its own beside the tab, but the console's");
    way(&mut h);
    h.run_steps(2);
    assert_eq!((pane(&h, PanelId::Drawer), tab(&h)), (d, Some(out)), "{name} brings it back where it was");
  }
}

/// spec: file.drawer-drawn
#[test]
fn the_drawers_tab_is_on_the_edge_that_faces_the_middle_wherever_the_drawer_stands_and_gone_where_it_has_no_edge() {
  let (mut h, _rs) = harness(app());
  // moved to the right half: on its left edge; away, at the window's right
  drawer_at(&mut h, Rect::from_min_size(pos2(1500.0, 300.0), vec2(288.0, 400.0)), Shown::Open);
  assert_eq!(tab(&h), Some(Rect::from_min_size(pos2(1486.0, 346.0), vec2(14.0, 56.0))));
  click_at(&mut h, pos2(1493.0, 374.0));
  assert!(!has_pane(&h, PanelId::Drawer), "pressed there, away");
  assert_eq!(tab(&h), Some(Rect::from_min_size(pos2(W - 14.0, 346.0), vec2(14.0, 56.0))));
  click_at(&mut h, pos2(W - 7.0, 374.0));
  assert_eq!(pane(&h, PanelId::Drawer).min, pos2(1500.0, 300.0), "and back");
  // as wide as nearly the whole window: the tab stays in the window, over its edge
  drawer_at(&mut h, Rect::from_min_max(pos2(0.0, 300.0), pos2(W - 4.0, 700.0)), Shown::Open);
  assert_eq!(tab(&h).map(|t| t.max.x), Some(W), "whole in the window");
  // minimized to its head, beside the head
  drawer_at(&mut h, Rect::from_min_size(pos2(0.0, 300.0), vec2(288.0, 400.0)), Shown::Min);
  let (head, t) = (pane(&h, PanelId::Drawer), tab(&h).expect("beside the head"));
  assert!(t.min.x == head.max.x && t.min.y >= head.min.y && t.max.y <= head.max.y, "{t:?} beside {head:?}");
  // at the window's foot, whole in it
  drawer_at(&mut h, Rect::from_min_size(pos2(0.0, 1000.0), vec2(288.0, 140.0)), Shown::Open);
  assert!(under().contains_rect(tab(&h).expect("there")), "{:?}", tab(&h));
  // maximized, in a window of its own, or under a panel that covers the window: no edge of it to be on
  let r = Rect::from_min_size(pos2(0.0, 300.0), vec2(288.0, 400.0));
  for shown in [Shown::Max, Shown::Undocked] {
    drawer_at(&mut h, r, shown);
    assert_eq!(tab(&h), None, "{shown:?}");
  }
  drawer_at(&mut h, r, Shown::Open);
  assert!(tab(&h).is_some(), "guard: back");
  let strips = PanelId::Vis(VisId::Strips);
  apply(&mut h, Command::Panel(PanelCmd::Open(strips)));
  apply(&mut h, Command::Panel(PanelCmd::Button(strips, "max")));
  h.run_steps(2);
  assert_eq!(tab(&h), None, "under a visual that covers the board");
  apply(&mut h, Command::Panel(PanelCmd::Button(strips, "close")));
  h.run_steps(2);
  // (under another panel maximized it is under it, as the drawer is: a click there is that panel's)
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Readout, "max")));
  click_at(&mut h, pos2(295.0, 374.0));
  assert_eq!((shown(&h, PanelId::Drawer), h.state().app.focus), (Shown::Open, Focus::Panel(PanelId::Readout)), "under the readout maximized");
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Readout, "max")));
  apply(&mut h, Command::act("full.clean"));
  assert_eq!(tab(&h), None, "in the clean view");
}

/// spec: file.drawer-drawn, frame.panel-overlap
#[test]
fn the_drawers_tab_lies_over_what_is_behind_the_drawer_and_under_what_is_in_front_of_it() {
  let (mut h, _rs) = harness(app());
  drawer_at(&mut h, Rect::from_min_size(pos2(0.0, 300.0), vec2(288.0, 400.0)), Shown::Open);
  let at = tab(&h).expect("there").center();
  // the readout over the tab and the drawer's edge, the drawer handled last
  let app = &mut h.state_mut().app;
  let size = app.size;
  app.settings.board.panel_mut(PanelId::Readout).place = Place::of(Rect::from_min_size(pos2(200.0, 320.0), vec2(360.0, 120.0)), size);
  app.relayout();
  app.apply(Command::Panel(PanelCmd::Raise(PanelId::Drawer)));
  h.run_steps(3);
  assert!(pane(&h, PanelId::Readout).contains(at), "guard: the two are at one place");
  click_at(&mut h, at);
  assert_eq!(shown(&h, PanelId::Drawer), Shown::Closed, "over the readout, the tab takes the click");
  // away it is behind every panel, as what a panel is put over is
  let edge = tab(&h).expect("at the window's edge").center();
  click_at(&mut h, edge);
  assert_eq!(shown(&h, PanelId::Drawer), Shown::Open, "guard: back");
  h.state_mut().app.apply(Command::Panel(PanelCmd::Raise(PanelId::Readout)));
  h.run_steps(3);
  click_at(&mut h, at);
  assert_eq!((shown(&h, PanelId::Drawer), h.state().app.focus), (Shown::Open, Focus::Panel(PanelId::Readout)), "in front of the drawer, the readout takes it");
}

/// spec: file.drawer-drawn
#[test]
fn the_drawers_tab_is_lit_under_the_pointer_and_says_what_it_does() {
  let (mut h, rs) = harness(app_shipped(2560.0, 1440.0));
  let shot = |h: &mut H| {
    h.run_steps(3);
    prepare(h, &rs);
    h.render().expect("a render")
  };
  let t = tab(&h).expect("there");
  let still = shot(&mut h);
  h.hover_at(t.center());
  let over = shot(&mut h);
  // its ground lighter and its icon in the ink
  let sum = |img: &image::RgbaImage, r: Rect| (r.min.y as u32..r.max.y as u32).flat_map(|y| (r.min.x as u32..r.max.x as u32).map(move |x| (x, y))).map(|(x, y)| img.get_pixel(x, y).0[..3].iter().map(|&c| c as u64).sum::<u64>()).sum::<u64>();
  let (ground, icon) = (Rect::from_min_size(t.min + vec2(2.0, 38.0), vec2(8.0, 6.0)), Rect::from_center_size(t.center(), vec2(12.0, 12.0)));
  assert!(sum(&over, ground) > sum(&still, ground) + 48 * 10, "its ground is lit: {} against {}", sum(&over, ground), sum(&still, ground));
  assert!(sum(&over, icon) > sum(&still, icon), "and its icon");
  // held there a second, its words
  h.run_steps(90);
  let says = |h: &H, t: &str| h.query_by_label_contains(t).is_some();
  assert!(says(&h, "Put the drawer of patterns away"), "what a click does, in its tip");
  click_at(&mut h, t.center());
  h.hover_at(tab(&h).expect("at the window's edge").center());
  h.run_steps(90);
  assert!(says(&h, "Bring the drawer of patterns back"), "and what it does while the drawer is away");
}

/// The chain on the seam of the drawer and Tiles.
const CHAIN: &str = "Link Patterns and Tiles";
fn chain(h: &H) -> Option<Rect> {
  h.query_by_role_and_label(Role::Button, CHAIN).map(|n| n.rect())
}

/// spec: file.drawer-drawn, frame.panel-link
#[test]
fn the_drawer_and_tiles_are_shipped_linked_their_chain_lit_at_all_times_and_a_click_unlinks_them_for_good() {
  let tiles = PanelId::Vis(VisId::Tiles);
  let (mut h, rs) = harness(app_shipped(2560.0, 1440.0));
  // the pointer away from both, for long
  h.hover_at(pos2(1500.0, 700.0));
  h.run_steps(60);
  let c = Rect::from_min_size(pos2(135.0, 835.0), vec2(18.0, 18.0));
  assert_eq!(chain(&h), Some(c), "where the main window's drawing has it, on the middle of their seam");
  assert_eq!(c.center().y, pane(&h, PanelId::Drawer).max.y, "guard: the seam");
  assert_eq!(pane(&h, PanelId::Drawer).max.y, pane(&h, tiles).min.y, "with no gap");
  // lit: the warm colour, its icon on it in the ground's
  prepare(&mut h, &rs);
  let img = h.render().expect("a render");
  let warm = |x: u32, y: u32| img.get_pixel(x, y).0[..3].iter().zip([0xDA, 0x8B, 0x64]).all(|(&v, w)| (v as i32 - w).abs() <= 2);
  assert!([(136, 836), (151, 836), (136, 851), (151, 851)].iter().all(|&(x, y)| warm(x, y)), "lit at its corners");
  let dark = (138..150).flat_map(|x| (838..850).map(move |y| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0[0] < 90).count();
  assert!(dark >= 10, "its icon in the ground's colour: {dark} pixels");
  // moved as one, by either
  for (by, d) in [(PanelId::Drawer, vec2(320.0, 40.0)), (tiles, vec2(-40.0, -60.0))] {
    let was = (pane(&h, PanelId::Drawer), pane(&h, tiles));
    drag_at(&mut h, &grip(by), if by == tiles { vec2(0.8, 0.02) } else { vec2(0.5, 0.5) }, d, Modifiers::CTRL);
    assert_eq!((pane(&h, PanelId::Drawer), pane(&h, tiles)), (was.0.translate(d), was.1.translate(d)), "moved by {}", by.name());
  }
  // the board kept and read back: linked, in their places, the chain lit
  let again = |h: &H| {
    let settings = ghl_ui::settings::Settings::from_json(&h.state().app.settings.to_json());
    let (mut g, _rs) = harness(ghl_ui::app::App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec2(2560.0, 1440.0), engines: ghl::Config::cpu(), settings, ..Default::default() }));
    g.run_steps(3);
    g
  };
  let g = again(&h);
  assert_eq!((pane(&g, PanelId::Drawer), pane(&g, tiles), chain(&g)), (pane(&h, PanelId::Drawer), pane(&h, tiles), chain(&h)));
  assert!(chain(&g).is_some(), "guard");
  // a click unlinks them: each moves alone, and the chain is there only while the pointer is over either
  let at = chain(&h).expect("lit").center();
  click_at(&mut h, at);
  assert!(!h.state().app.settings.board.linked(PanelId::Drawer, tiles));
  h.hover_at(pos2(1500.0, 700.0));
  h.run_steps(60);
  assert_eq!(chain(&h), None, "unlinked, gone with the pointer");
  h.hover_at(pane(&h, tiles).center());
  h.run_steps(3);
  assert!(chain(&h).is_some(), "with the pointer over either, there to link them again");
  let was = pane(&h, tiles);
  drag(&mut h, &grip(PanelId::Drawer), vec2(400.0, 0.0), Modifiers::CTRL);
  assert_eq!(pane(&h, tiles), was, "the other stays");
  // and they stay so the next time
  let g = again(&h);
  assert!(!g.state().app.settings.board.linked(PanelId::Drawer, tiles), "nobody links them again but the person");
}

/// spec: frame.panel-min
#[test]
fn the_drawer_minimized_shows_its_head_on_its_plate() {
  let (mut h, rs) = harness(app());
  let shot = |h: &mut H| {
    h.hover_at(pos2(1500.0, 700.0));
    h.run_steps(60);
    prepare(h, &rs);
    h.render().expect("a render")
  };
  let r = pane(&h, PanelId::Drawer);
  let open = shot(&mut h);
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "min")));
  let min = shot(&mut h);
  assert_eq!(pane(&h, PanelId::Drawer).height(), HEAD, "guard: minimized");
  // the icon and the name, pixel for pixel as on the drawer open (short of the plate's edges, whose halo is another's)
  let (x0, y0) = (r.min.x as u32 + 20, r.min.y as u32 + 16);
  let mut lit = 0;
  for y in y0..y0 + 26 {
    for x in x0..x0 + 160 {
      let (a, b) = (open.get_pixel(x, y).0, min.get_pixel(x, y).0);
      lit += (a[1] > 150) as usize;
      assert!(a.iter().zip(b).all(|(&p, q)| (p as i32 - q as i32).abs() <= 3), "the head at {x}, {y}: {a:?} open, {b:?} minimized");
    }
  }
  assert!(lit > 200, "guard: there is a name: {lit} bright pixels");
}
