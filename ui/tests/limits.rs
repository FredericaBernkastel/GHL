//! The universe at its limits (ui/spec.html, Coordinates; Transport, the end of the count): every
//! visual and every overlay drawn at the coarsest and the finest scales, at the origin and at the
//! universe's corners; and a pattern that fills the plane, run to the end of the count and fitted.

use crate::common;

use std::time::Duration;

use common::{e2e::*, *};
use ghl_ui::app::{App, Command};

/// A cell is born beside any live one and none dies: a square that grows a cell a side a
/// generation, until it fills the universe.
const FILL: &[u8] = b"x = 1, y = 1, rule = B12345678/S012345678\no!\n";

const HALF: i64 = 1 << 61;

/// The places swept: the origin, both corners, and the middle of an edge.
const PLACES: [(&str, i64, i64); 4] = [("origin", 0, 0), ("low", -HALF, -HALF), ("high", HALF - 1, HALF - 1), ("edge", HALF - 1, 0)];

/// The view gone to `(x, y)` at `scale`, and its frame waited for: none may take 10 s.
fn go(a: &mut App, place: &str, x: i64, y: i64, scale: &str) {
  a.apply(Command::value("view.goto", &format!("{x},{y}")));
  a.apply(Command::value("view.scale", scale));
  a.send_view();
  let ok = wait(a, Duration::from_secs(10), |a, f| {
    let (pw, ph) = a.viewport_px();
    f.view == a.view.placed(pw, ph).view
  });
  assert!(ok.is_some(), "{place} at {scale}: no frame of the view in 10 s");
}

/// spec: view.edge
#[test]
fn every_visual_draws_at_every_scale_at_the_origin_and_the_universes_corners() {
  use ghl_ui::{app::PanelCmd, board::PanelId, vis::ALL};
  let mut app = app_sized(1920.0, 1080.0);
  app.apply(Command::act("view.cursor"));
  for v in ALL {
    app.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(v.id))));
  }
  let (mut h, rs) = harness(app);
  for (place, x, y) in PLACES {
    for scale in ["64 px", "1 px", "2^16", "2^40", "2^62"] {
      go(&mut h.state_mut().app, place, x, y, scale);
      h.run_steps(2);
      prepare(&mut h, &rs);
      h.render().unwrap_or_else(|e| panic!("{place} at {scale}: {e}"));
    }
  }
}

/// spec: view.edge
#[test]
fn every_overlay_draws_at_every_scale_at_the_origin_and_the_universes_corners() {
  use ghl_ui::app::overlays::Ov;
  for ov in Ov::BUILT_IN {
    let mut app = app_shipped(1920.0, 1080.0);
    app.apply(Command::act("view.cursor"));
    app.apply(Command::Overlay(ov));
    let (mut h, rs) = harness(app);
    for (place, x, y) in PLACES {
      for scale in ["64 px", "7 px", "1 px", "2^0.5", "2^16", "2^40", "2^55", "2^61.5", "2^62"] {
        go(&mut h.state_mut().app, place, x, y, scale);
        h.run_steps(2);
        prepare(&mut h, &rs);
        h.render().unwrap_or_else(|e| panic!("{ov:?}: {place} at {scale}: {e}"));
        assert!(h.state().app.stopped.is_none(), "{ov:?}: {place} at {scale}: the engines stopped");
      }
    }
  }
}

/// spec: run.edge
#[test]
fn a_universe_filled_to_its_edge_stops_there_says_so_and_fits() {
  use ghl_ui::app::{Message, Refusal};
  let mut app = app_with(scratch("fill.rle", FILL));
  // the square grows a cell a side a generation: its cells reach the edge 2^61 cells out, less the
  // root's margin, and the run asked for to the end of the count stops there
  app.apply(Command::value("run.goto", "2^62"));
  let f = wait(&mut app, Duration::from_secs(120), |a, _| a.long.is_none() && a.edge.is_some()).unwrap_or_else(|| panic!("stopped at the edge in 120 s: at {}", app.session.status().generation));
  let at = app.edge.expect("the edge");
  assert!(at > (1 << 61) - (1 << 16) && at < 1 << 61, "the edge near 2^61 generations, less the root's margin: {at}");
  assert_eq!(f.generation, at);
  assert!(!app.playing && !app.session.status().running);
  match &app.message {
    Some(Message::Refusal(r @ Refusal::Edge { .. })) => {
      let s = r.sentence();
      assert!(s.starts_with(&format!("Stopped at generation {}: a live cell reached the universe's edge", ghl_ui::app::values::group(at))), "{s}");
    }
    m => panic!("{:?}", m.as_ref().map(|m| m.text())),
  }
  // a play from there is refused, and says why
  press(&mut app, ghl_ui::keys::Key::Space);
  assert!(matches!(&app.message, Some(Message::Refusal(Refusal::Edge { asked, .. })) if asked == "Not played"));
  // the box is the universe's, and a fit shows all of it at once
  app.apply(Command::act("view.fit"));
  assert!(app.stopped.is_none(), "the fit read the universe");
  let (pw, ph) = app.viewport_px();
  let want = app.view.placed(pw, ph).view;
  assert!(want.level >= 51, "the whole universe fits: {want:?}");
  wait(&mut app, Duration::from_secs(10), |_, f| f.view == want).expect("a frame of the fitted view in 10 s");
  let (mut h, rs) = harness(app);
  h.run_steps(2);
  prepare(&mut h, &rs);
  h.render().expect("drawn");
  // rewound, it plays again
  let a = &mut h.state_mut().app;
  press(a, ghl_ui::keys::Key::Home);
  wait(a, Duration::from_secs(20), |_, f| f.generation == 0).expect("rewound");
  press(a, ghl_ui::keys::Key::Space);
  wait(a, Duration::from_secs(30), |_, f| f.generation > 0).expect("it plays again");
}

/// spec: run.end
#[test]
fn at_the_end_of_the_count_the_readout_draws_infinity_and_no_question_mark() {
  use ghl_ui::compose::chrome::{FaceId, CHARSET};
  let mut app = app_with(scratch("end.rle", GLIDER.as_bytes()));
  app.apply(Command::value("run.goto", "2^62"));
  wait(&mut app, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == ghl_ui::app::values::END).expect("the end of the count");
  let (mut h, rs) = harness(app);
  h.run_steps(3);
  prepare(&mut h, &rs);
  h.render().expect("drawn");
  // the generation's slot says ∞, and the faces the readout's numbers are drawn with have its
  // glyph: the renderer draws a character its face lacks as `?`
  let w = h.state();
  let (f, st) = w.app.frame();
  let text = w.app.dynamic(&f, &st).get(ghl_ui::app::scene::Slot::Generation).map(str::to_string).expect("the generation's slot");
  assert_eq!(text, "∞");
  for c in text.chars() {
    assert!(CHARSET.contains(c), "{c:?} is in the slots' characters");
    for id in [FaceId::Display, FaceId::Big, FaceId::Read] {
      let g = w.faces.get(id as usize).and_then(|face| face.glyph(c)).unwrap_or_else(|| panic!("{id:?} has no glyph for {c:?}: drawn as ?"));
      assert!(g.uv_max[0] > g.uv_min[0] && g.uv_max[1] > g.uv_min[1], "{id:?}: the glyph of {c:?} has ink");
    }
  }
}
