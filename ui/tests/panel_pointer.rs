//! Panels as the pointer finds them (ui/spec.html, Anatomy of the window: A panel): not a control
//! taken at its middle, but every panel there is, swept along and across each edge and corner at
//! the points a person aims at — on the line drawn, either side of it, at the ends of the band
//! and just past them — and every small button measured against the panel it belongs to and
//! pressed where it is drawn. What a person would see is what is asserted: the cursor egui asks
//! for, the edges the chrome lights, the size the panel then has.

use crate::common;

use common::{e2e::*, *};
use egui::{pos2, vec2, CursorIcon, Modifiers, Pos2, Rect, Role, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use ghl_ui::{
  app::{Command, PanelCmd},
  board::{Edges, PanelId, Place, Shown},
  keys::Key,
  layout::{grab_zones, CTL, GRAB_CORNER, GRAB_IN, GRAB_OUT, STRIP, TOP_MARGIN},
};

type H = Harness<'static, World>;

/// The window under the strip.
fn under(h: &H) -> Rect {
  let s = h.state().app.size;
  Rect::from_min_max(pos2(0.0, STRIP), pos2(s.x, s.y))
}

fn pane(h: &H, id: PanelId) -> Rect {
  h.get_by_role_and_label(Role::Pane, id.name()).rect()
}

/// `id` the only panel on the board, open, at `r` (its middle the window's where `r` is none, and room about it to
/// size it).
fn alone(h: &mut H, id: PanelId, r: Option<Rect>) -> Rect {
  let others: Vec<PanelId> = h.state().app.layout.panels.iter().map(|b| b.id).filter(|&o| o != id).collect();
  for o in others {
    apply(h, Command::Panel(PanelCmd::Button(o, "close")));
  }
  apply(h, Command::Panel(PanelCmd::Open(id)));
  let size = h.state().app.size;
  let at = r.unwrap_or_else(|| {
    let now = h.state().app.layout.panel(id).expect("opened").rect;
    Rect::from_center_size(under(h).center(), now.size().min(under(h).size() - vec2(120.0, 120.0)))
  });
  let app = &mut h.state_mut().app;
  let p = app.settings.board.panel_mut(id);
  p.place = Place::of(at, size);
  p.shown = Shown::Open;
  app.relayout();
  h.run_steps(3);
  pane(h, id)
}

/// The pointer at `at`, for a pass: the cursor egui asks for, and the edges the chrome lights.
fn hover(h: &mut H, at: Pos2) -> (CursorIcon, Option<(PanelId, Edges)>) {
  h.hover_at(at);
  h.run_steps(1);
  (h.output().platform_output.cursor_icon, h.state().lit_edges)
}

fn cursor_of(e: Edges) -> CursorIcon {
  match (e.left || e.right, e.top || e.bottom) {
    (true, false) => CursorIcon::ResizeHorizontal,
    (false, _) => CursorIcon::ResizeVertical,
    _ if e == Edges::UPPER_LEFT || e == Edges::LOWER_RIGHT => CursorIcon::ResizeNwSe,
    _ => CursorIcon::ResizeNeSw,
  }
}

/// Out of the panel across the edges `e` names: a unit along each.
fn outward(e: Edges) -> Vec2 {
  vec2(
    if e.left {
      -1.0
    } else if e.right {
      1.0
    } else {
      0.0
    },
    if e.top {
      -1.0
    } else if e.bottom {
      1.0
    } else {
      0.0
    },
  )
}

/// Where a person aims at an edge or corner of `r`, each with the way across it: an edge at a
/// quarter, a half and three quarters of its length; a corner at its point, and along each of its
/// two edges as far from it as it reaches, less a point.
fn aims(r: Rect, e: Edges) -> Vec<(Pos2, Vec2)> {
  let o = outward(e);
  let x = if e.left { r.min.x } else { r.max.x };
  let y = if e.top { r.min.y } else { r.max.y };
  match (o.x != 0.0, o.y != 0.0) {
    (true, false) => [0.25, 0.5, 0.75].map(|t| (pos2(x, r.min.y + r.height() * t), o)).to_vec(),
    (false, true) => [0.25, 0.5, 0.75].map(|t| (pos2(r.min.x + r.width() * t, y), o)).to_vec(),
    _ => {
      let reach = GRAB_CORNER - 1.0;
      vec![(pos2(x, y), o), (pos2(x - o.x * reach, y), vec2(0.0, o.y)), (pos2(x, y - o.y * reach), vec2(o.x, 0.0))]
    }
  }
}

/// The panel as it was, `r`, sized by edges `e` by `d` (outward positive).
fn sized(r: Rect, e: Edges, d: f32) -> Rect {
  let o = outward(e) * d;
  Rect::from_min_max(r.min + vec2(if e.left { o.x } else { 0.0 }, if e.top { o.y } else { 0.0 }), r.max + vec2(if e.right { o.x } else { 0.0 }, if e.bottom { o.y } else { 0.0 }))
}

/// Pressed at `at`, the pointer moved by `by` in four steps (Ctrl held: nothing snaps), the
/// panel read, Esc, and let go: the panel as it was while held.
fn held(h: &mut H, id: PanelId, at: Pos2, by: Vec2) -> Rect {
  h.event(egui::Event::ModifiersChanged(Modifiers::CTRL));
  h.hover_at(at);
  h.run_steps(1);
  h.drag_at(at);
  h.run_steps(1);
  for i in 1..=4 {
    h.hover_at(at + by * (i as f32 / 4.0));
    h.run_steps(1);
  }
  h.run_steps(1);
  let r = h.state().app.layout.panel(id).expect("on the board").rect;
  h.state_mut().app.apply(Command::key(Key::Escape));
  h.run_steps(1);
  h.drop_at(at + by);
  h.run_steps(2);
  h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
  h.run_steps(1);
  r
}

/// spec: frame.panel-resize, file.drawer-drawn
#[test]
fn every_edge_and_corner_of_every_panel_takes_the_pointer_either_side_of_its_line_and_lights() {
  let (mut h, _rs) = harness(app());
  // (a visual drawn over the cells has no panel to press)
  for id in PanelId::all().filter(|id| id.has_panel()) {
    let r = alone(&mut h, id, None);
    let name = id.name();
    // (the drawer's tab lies along its edge, outside the panel: there the pointer is the tab's)
    let tab = h.state().app.layout.tab.map(|t| t.rect).filter(|_| id == PanelId::Drawer);
    let on_tab = |at: Pos2| tab.is_some_and(|t| t.contains(at));
    let mut on = 0;
    for (e, words) in Edges::ALL {
      for (p, n) in aims(r, e) {
        // across the line: from just inside the band's inner end to just inside its outer end
        for d in [-(GRAB_IN - 0.5), -1.0, 0.0, 1.0, GRAB_OUT - 0.5] {
          let at = p + n * d;
          let (cursor, lit) = hover(&mut h, at);
          if on_tab(at) {
            assert_eq!((cursor, lit), (CursorIcon::Default, None), "{name}: the pointer {d:+} across its {words} at {at:?} is on the tab, and sizes nothing");
            on += 1;
            continue;
          }
          assert_eq!(lit, Some((id, e)), "{name}: the pointer {d:+} across its {words} at {at:?} lights that {words}");
          assert_eq!(cursor, cursor_of(e), "{name}: and the cursor says how it sizes the panel, at {at:?}");
        }
        // past the band either side, it is not taken
        for d in [-(GRAB_IN + 3.0), GRAB_OUT + 2.0] {
          let at = p + n * d;
          let (_, lit) = hover(&mut h, at);
          assert!(lit.is_none_or(|(_, l)| l != e), "{name}: {d:+} across its {words}, past the band, it is not taken (lit {lit:?})");
        }
      }
      // taken at the band's outer end and at its inner end, it sizes the panel by that edge
      let (p, n) = aims(r, e).into_iter().find(|&(p, n)| !on_tab(p + n)).expect("clear of the tab");
      for d in [GRAB_OUT - 0.5, -(GRAB_IN - 0.5)] {
        let got = held(&mut h, id, p + n * d, outward(e) * 24.0);
        assert_eq!(got, sized(r, e, 24.0), "{name}: taken {d:+} across its {words}, it is sized by it as far as the pointer went");
        assert_eq!(pane(&h, id), r, "{name}: Esc put it back");
      }
    }
    assert!((on > 0) == tab.is_some(), "guard: {name}: {on} places on the tab {tab:?}");
    // a panel on the window's edge is taken inside it, clear of the window's own border
    let right = under(&h).max.x;
    let on_edge = alone(&mut h, id, Some(Rect::from_min_size(pos2(right - r.width(), r.min.y), r.size())));
    let at = pos2(on_edge.max.x - GRAB_IN - 4.0, on_edge.center().y);
    assert_eq!(hover(&mut h, at).1, Some((id, Edges::RIGHT)), "{name}: its right edge on the window's is taken past the window's border");
  }
}

/// spec: frame.panel-resize
#[test]
fn an_edge_in_hand_stays_lit_with_its_cursor_wherever_the_pointer_goes_and_is_drawn_lit() {
  let (mut h, rs) = harness(app());
  let r = alone(&mut h, PanelId::Drawer, None);
  let at = pos2(r.max.x, r.center().y);
  // the line as drawn, lit and not: its last column of pixels inside the panel, along the edge
  let column = |h: &mut H, rs: &egui_wgpu::RenderState| {
    prepare(h, rs);
    let img = h.render().expect("rendered");
    let s = h.state().app.scale;
    let x = (at.x * s) as u32 - 1;
    let rows = (r.min.y + 40.0) as u32..(r.max.y - 40.0) as u32;
    let n = rows.len() as f32;
    let sum = rows.map(|y| img.get_pixel(x, (y as f32 * s) as u32).0).fold([0.0f32; 3], |a, p| [a[0] + p[0] as f32, a[1] + p[1] as f32, a[2] + p[2] as f32]);
    sum.map(|c| c / n)
  };
  hover(&mut h, r.center());
  let plain = column(&mut h, &rs);
  hover(&mut h, at);
  assert_eq!(h.state().lit_edges, Some((PanelId::Drawer, Edges::RIGHT)));
  let lit = column(&mut h, &rs);
  let accent = ghl_ui::compose::theme::Ink::accent();
  let far = |c: [f32; 3]| (c[0] - accent.r() as f32).abs() + (c[1] - accent.g() as f32).abs() + (c[2] - accent.b() as f32).abs();
  assert!(far(lit) + 60.0 < far(plain), "the edge under the pointer is drawn in the accent: {lit:?} against {plain:?}, the accent {accent:?}");
  // held and dragged far past its smallest: the panel stops, the pointer goes on
  h.drag_at(at);
  h.run_steps(1);
  let far = at - vec2(r.width() + 60.0, 0.0);
  for i in 1..=4 {
    h.hover_at(at + (far - at) * (i as f32 / 4.0));
    h.run_steps(1);
  }
  h.run_steps(1);
  assert_eq!(pane(&h, PanelId::Drawer).width(), PanelId::Drawer.min_size().x, "guard: at its smallest");
  assert!(!pane(&h, PanelId::Drawer).expand(GRAB_OUT).contains(far), "guard: the pointer is off the band");
  assert_eq!(h.output().platform_output.cursor_icon, CursorIcon::ResizeHorizontal, "the cursor still says what the pointer holds");
  assert_eq!(h.state().lit_edges, Some((PanelId::Drawer, Edges::RIGHT)), "and the edge held is lit");
  h.drop_at(far);
  h.run_steps(2);
  hover(&mut h, far);
  assert_eq!(h.state().lit_edges, None, "let go of, off the band, nothing is lit");
}

/// spec: frame.panel-overlap
#[test]
fn where_panels_overlap_the_one_in_front_takes_the_pointer_and_the_one_behind_keeps_what_shows() {
  let (mut h, _rs) = harness(app());
  // the engines alone, tall enough that its right edge shows above the log and below its corners
  let back = alone(&mut h, PanelId::Engines, Some(Rect::from_min_size(pos2(700.0, 200.0), vec2(360.0, 270.0))));
  apply(&mut h, Command::Panel(PanelCmd::Open(PanelId::Log)));
  // the log over the engines' right half, in front
  let front = Rect::from_min_size(back.center() - vec2(0.0, 40.0), vec2(420.0, 200.0));
  {
    let size = h.state().app.size;
    let app = &mut h.state_mut().app;
    app.settings.board.panel_mut(PanelId::Log).place = Place::of(front, size);
    app.settings.board.raise(PanelId::Log);
    app.relayout();
  }
  h.run_steps(3);
  assert_eq!(pane(&h, PanelId::Log), front, "guard: where it was put");
  // the engines' right edge, under the log's body: the log's
  let (_, lit) = hover(&mut h, pos2(back.max.x, front.center().y));
  assert_ne!(lit.map(|l| l.0), Some(PanelId::Engines), "an edge covered by the panel in front is not taken");
  // the engines' right edge above the log, where it shows: the engines'
  let (_, lit) = hover(&mut h, pos2(back.max.x, (back.min.y + front.min.y) / 2.0 - GRAB_OUT));
  assert_eq!(lit, Some((PanelId::Engines, Edges::RIGHT)), "an edge where it shows is the panel's behind");
  // the log's left edge over the engines: the log's, either side of the line
  for d in [-(GRAB_IN - 0.5), GRAB_OUT - 0.5] {
    let (_, lit) = hover(&mut h, pos2(front.min.x - d, front.center().y));
    assert_eq!(lit, Some((PanelId::Log, Edges::LEFT)), "the panel in front's edge over the one behind, {d:+} across it");
  }
}

/// spec: frame.panel-overlap
#[test]
fn a_panel_put_over_the_lamps_of_the_closed_ones_covers_them() {
  let (mut h, _rs) = harness(app());
  h.run_steps(2);
  let id = PanelId::Readout;
  let r = alone(&mut h, id, None);
  // the lamps of the others, clear of it: a click opens that panel
  let lamp = h.get_by_label("Open the engines").rect();
  let row = h.state().app.controls.iter().filter(|c| c.label.starts_with("Open the ")).fold(Rect::NOTHING, |r, c| r.union(c.rect));
  let laid = h.state().app.layout.lamps().expect("the lamps' row");
  // (a cell each, after their tag, in the outline of an island)
  assert!(laid.contains_rect(row) && (row.center().y - laid.center().y).abs() < 1.0 && laid.max.x - row.max.x < 12.0, "the lamps are where the layout has their row: {row:?}, {laid:?}");
  assert!(!r.expand(8.0).intersects(lamp), "guard: {lamp:?} beside {r:?}");
  let closed = |h: &H, id| h.state().app.layout.panel(id).is_none_or(|p| p.shown == Shown::Closed);
  assert!(closed(&h, PanelId::Engines));
  // the panel put over them, its middle on that lamp's
  let r = alone(&mut h, id, Some(Rect::from_center_size(lamp.center(), r.size()).translate(vec2(r.width() / 2.0 - lamp.width(), 40.0 - r.height() / 2.0))));
  assert!(r.contains(lamp.center()), "guard: {r:?} over {lamp:?}");
  assert_eq!(h.ctx.layer_id_at(lamp.center()), h.ctx.layer_id_at(r.center()), "the panel is what the pointer finds there");
  click_at(&mut h, lamp.center());
  h.run_steps(2);
  assert!(closed(&h, PanelId::Engines), "and not the lamp under it");
}

/// The layers of what lies over the universe, whatever was clicked last: the strip, whose corner marks a panel at the
/// window's edge covers, the panels, and over them all the overlays' legend.
/// spec: overlay.legend
/// spec: frame.panels
#[test]
fn a_click_on_the_strip_or_a_panel_leaves_the_legend_over_the_console_and_the_corners_under_the_panels() {
  use ghl_ui::app::overlays::Ov;
  let (mut h, _rs) = harness(app());
  let size = h.state().app.size;
  // a panel in the window's upper right corner, over the corner's mark
  let id = PanelId::Engines;
  apply(&mut h, Command::Panel(PanelCmd::Open(id)));
  let r = h.state().app.layout.panel(id).unwrap().rect;
  let a = &mut h.state_mut().app;
  a.settings.board.panel_mut(id).place = Place::of(Rect::from_min_size(pos2(size.x - r.width(), STRIP), r.size()), size);
  a.relayout();
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Frames, "close")));
  h.state_mut().app.settings.overlays.legend = true;
  apply(&mut h, Command::Overlay(Ov::Bbox));
  h.run_steps(3);
  let s = h.state().app.scene();
  assert!(s.console.legend_on && !s.console.legend.is_empty(), "guard: a legend");
  let console = h.state().app.layout.panel(PanelId::Console).unwrap().rect;
  let (legend, corner) = (pos2(console.min.x + 20.0, console.min.y - 20.0), pos2(size.x - 3.0, STRIP + 5.0));
  let layers = |h: &H| (h.ctx.layer_id_at(legend), h.ctx.layer_id_at(corner));
  let first = layers(&h);
  let panel = h.ctx.layer_id_at(h.state().app.layout.panel(id).unwrap().rect.center());
  assert!(first.0.is_some() && first.0 != h.ctx.layer_id_at(console.center()), "guard: the legend's plate, not the console: {first:?}");
  assert_eq!(first.1, panel, "the panel is over the corner's mark");
  // the strip's middle, where no tool is, the panel, the console
  let free = pos2(h.state().app.layout.strip.tools_x - 12.0, STRIP / 2.0);
  for at in [free, h.state().app.layout.panel(id).unwrap().rect.center(), console.center_top() + vec2(0.0, 4.0)] {
    click_at(&mut h, at);
    h.run_steps(3);
    assert_eq!(layers(&h), first, "after a click at {at:?}");
  }
  // a panel maximized covers the console and its legend; and a window opened over the board lies over both
  apply(&mut h, Command::Panel(PanelCmd::Button(id, "max")));
  h.run_steps(3);
  assert_eq!(h.ctx.layer_id_at(legend), panel);
  apply(&mut h, Command::Panel(PanelCmd::Button(id, "max")));
  apply(&mut h, Command::act("rules.open"));
  let a = &mut h.state_mut().app;
  a.settings.board.panel_mut(PanelId::Rules).place = Place::of(Rect::from_min_size(pos2(0.0, 100.0), size - vec2(0.0, 100.0)), size);
  a.relayout();
  h.run_steps(3);
  assert_eq!(h.ctx.layer_id_at(legend), h.ctx.layer_id_at(size.to_pos2() / 2.0), "the Rules window, over the legend");
}

/// The buttons `id` has: all five, or for a window opened over the board, which has no settings, the four after the
/// gear.
fn buttons(id: PanelId) -> &'static [(&'static str, &'static str)] {
  &BUTTONS[id.is_window() as usize..]
}

/// The five buttons of a panel, the gear first, as the screen reader is told them.
const BUTTONS: [(&str, &str); 5] = [
  ("The panel's settings", "settings"),
  ("Undock the panel into a window of its own, or dock it", "undock"),
  ("Minimize the panel to its head, or open it", "min"),
  ("Maximize the panel, or put it back", "max"),
  ("Close the panel", "close"),
];

fn button(h: &H, id: PanelId, words: &str) -> Rect {
  h.get_by_role_and_label(Role::Button, &format!("{words} ({})", id.name())).rect()
}

/// A click where the pointer is put, as a person makes it.
fn click_at(h: &mut H, at: Pos2) {
  h.hover_at(at);
  h.run_steps(1);
  h.drag_at(at);
  h.run_steps(1);
  h.drop_at(at);
  h.run_steps(2);
}

/// How much of `a` and `b` lies in both, in square points: none where they only touch.
fn overlap(a: Rect, b: Rect) -> f32 {
  (a.max.x.min(b.max.x) - a.min.x.max(b.min.x)).max(0.0) * (a.max.y.min(b.max.y) - a.min.y.max(b.min.y)).max(0.0)
}

/// spec: frame.panel-hover
#[test]
fn every_panels_buttons_lie_inside_it_in_a_row_clear_of_its_edges_whatever_its_size() {
  let (mut h, _rs) = harness(app());
  // (a visual drawn over the cells has no panel to press)
  for id in PanelId::all().filter(|id| id.has_panel()) {
    let name = id.name();
    let first = alone(&mut h, id, None);
    let steps = id.steps();
    let mut sizes: Vec<Vec2> = steps.to_vec();
    sizes.push(first.size());
    for size in sizes {
      let r = alone(&mut h, id, Some(Rect::from_center_size(first.center(), size)));
      hover(&mut h, r.center());
      h.run_steps(3);
      let bs: Vec<Rect> = buttons(id).iter().map(|(w, _)| button(&h, id, w)).collect();
      // (a visual drawn on no plate, as the main window's drawing has Selection, has its head and
      // its buttons over its top edge)
      let above = match id {
        PanelId::Vis(v) => ghl_ui::vis::above(v, h.state().app.layout.panel(id).map_or(0, |p| p.step), r.size()),
        _ => 0.0,
      };
      let whole = Rect::from_min_max(egui::pos2(r.min.x, r.min.y - above), r.max);
      for (b, (w, _)) in bs.iter().zip(buttons(id)) {
        assert!(whole.contains_rect(*b), "{name} at {size:?}: \"{w}\" {b:?} lies inside the panel {whole:?}");
        assert_eq!(b.size(), vec2(CTL, CTL), "{name}: \"{w}\" is the kit's small button");
        for (e, words) in Edges::ALL {
          for z in grab_zones(r, e, under(&h)) {
            assert_eq!(overlap(z, *b), 0.0, "{name} at {size:?}: \"{w}\" is clear of the band that takes its {words} (they may touch)");
          }
        }
      }
      // (over what an instrument on no plate shows under its head: the engines' rows, the cursor's boxes, the boards' tiles)
      if matches!((id, h.state().app.layout.panel(id).map_or(0, |p| p.step)), (PanelId::Engines | PanelId::Boards, 0) | (PanelId::Probe, 0 | 1)) {
        assert!(bs.iter().all(|b| b.max.y <= r.min.y + 26.0), "{name} at {size:?}: its buttons lie on nothing it shows: {bs:?} in {r:?}");
      }
      for pair in bs.windows(2) {
        assert!(pair[0].max.x < pair[1].min.x && (pair[0].min.y - pair[1].min.y).abs() < 0.5, "{name}: one row, apart, the gear first: {pair:?}");
      }
    }
  }
}

/// spec: frame.panel-hover
#[test]
fn a_panel_that_comes_under_a_still_pointer_shows_its_buttons_and_one_that_leaves_it_hides_them() {
  let (mut h, _rs) = harness(app());
  let r = alone(&mut h, PanelId::Engines, None);
  hover(&mut h, pos2(r.min.x - 200.0, r.center().y));
  h.run_steps(3);
  assert!(!h.state().app.buttons_shown(PanelId::Engines), "guard: the pointer is off it");
  // moved under the pointer, which does not move
  alone(&mut h, PanelId::Engines, Some(r.translate(vec2(-200.0 - r.width() / 2.0, 0.0))));
  assert!(h.state().app.buttons_shown(PanelId::Engines), "under the pointer, its buttons are shown");
  alone(&mut h, PanelId::Engines, Some(r));
  let later = h.state().app.now + 0.5;
  h.state_mut().app.tick(later);
  assert!(!h.state().app.buttons_shown(PanelId::Engines), "moved away from it, they go");
}

/// spec: frame.panel-hover
#[test]
fn every_panels_buttons_do_what_they_say_pressed_by_the_pointer_where_they_are_drawn() {
  let (mut h, _rs) = harness(app());
  // (a visual drawn over the cells has no panel to press)
  for id in PanelId::all().filter(|id| id.has_panel()) {
    let name = id.name();
    let r = alone(&mut h, id, None);
    let shown = |h: &H| h.state().app.layout.panel(id).map(|b| b.shown);
    let press = |h: &mut H, words: &str| {
      let r = pane(h, id);
      hover(h, r.center());
      h.run_steps(3);
      let b = button(h, id, words);
      click_at(h, b.center());
    };
    press(&mut h, "Minimize the panel to its head, or open it");
    assert_eq!(shown(&h), Some(Shown::Min), "{name}: minimized");
    press(&mut h, "Minimize the panel to its head, or open it");
    assert_eq!((shown(&h), pane(&h, id)), (Some(Shown::Open), r), "{name}: open again, as it was");
    press(&mut h, "Maximize the panel, or put it back");
    // (a visual leaves the margin over the board's top panels)
    // (and one with a largest size takes it where it stands: the console)
    let max = match id.max_size() {
      Some(m) => Rect::from_min_size(r.min.clamp(under(&h).min, under(&h).max - m), m),
      None if matches!(id, PanelId::Vis(_)) => Rect::from_min_max(under(&h).min + vec2(0.0, TOP_MARGIN), under(&h).max),
      None => under(&h),
    };
    assert_eq!((shown(&h), pane(&h, id)), (Some(Shown::Max), max), "{name}: maximized");
    press(&mut h, "Maximize the panel, or put it back");
    assert_eq!((shown(&h), pane(&h, id)), (Some(Shown::Open), r), "{name}: put back");
    if !id.is_window() {
      press(&mut h, "The panel's settings");
      let open = h.state().app.settings_window.as_ref().map(|w| w.section);
      assert_eq!(open, Some(ghl_ui::app::pages::Section::of_panel(id)), "{name}: its gear opens the settings at its section");
      h.state_mut().app.apply(Command::key(Key::Escape));
      h.run_steps(2);
      assert!(h.state().app.settings_window.is_none(), "guard: Esc closes the settings");
    }
    press(&mut h, "Close the panel");
    assert!(h.query_by_role_and_label(Role::Pane, name).is_none(), "{name}: closed");
  }
}
