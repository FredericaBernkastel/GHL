//! Panels by the pointer (ui/spec.html, Anatomy of the window: A panel; Snapping, and groups):
//! every gesture made as a person makes it, on the controls the screen reader sees. A panel is
//! found by its name (`Pane`), taken by its head (`Move …`, a title bar) or by one of its edges
//! and corners (`Size … by its …`, a splitter), pressed, moved and let go of with the pointer;
//! where it then stands is read back from the same nodes.

mod common;

use common::{e2e::*, *};
use egui::{pos2, vec2, Modifiers, Pos2, Rect, Role, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use ghl_ui::{
  app::{
    pages::{Section, Value},
    Command, Focus, SettingCmd,
  },
  board::{Edges, PanelId, Shown},
  keys::Key,
  layout::{HEAD, STRIP},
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
  assert!(has(&h, "Sort by date"), "at its last step every column, sortable");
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
  click_button(&mut h, "Open the readout");
  assert_eq!(pane(&h, PanelId::Readout), r3, "the readout opens where it was");
  assert!(h.state().app.settings.board.linked(PanelId::Readout, PanelId::Drawer), "back in the group");
  close_readout(&mut h);
  let d4 = pane(&h, PanelId::Drawer);
  drag(&mut h, &grip(PanelId::Drawer), vec2(0.0, 60.0), Modifiers::CTRL);
  assert_eq!(pane(&h, PanelId::Drawer), d4.translate(vec2(0.0, 60.0)), "alone while the readout is closed");
  click_button(&mut h, "Open the readout");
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
  click_button(&mut h, "Open the readout");
  assert_eq!(pane(&h, PanelId::Readout), before, "opened where it was, at its size");
}

/// spec: frame.panel-overlap
#[test]
fn panels_overlap_the_one_handled_last_in_front_or_by_the_setting_the_other_gives_way() {
  let (mut h, _rs) = harness(app());
  click_button(&mut h, "Open the engines");
  click_button(&mut h, "Open the under the cursor");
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
  click_at(&mut h, both.center());
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Probe), "a click where both are goes to the one in front");
  // a click on the one behind brings it in front
  click_at(&mut h, pos2(engines.center().x, engines.min.y + 20.0));
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Engines));
  assert!(z(&h, PanelId::Engines) > z(&h, PanelId::Probe), "clicked, it is in front");
  click_at(&mut h, both.center());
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
