//! The window end to end, through egui and kittest: what a person sees and clicks.

use crate::common;

use common::{e2e::*, *};
use egui_kittest::kittest::Queryable;
use ghl_ui::app::Command;

/// spec: frame.start
#[test]
fn the_window_at_its_start() {
  // as the program opens with nothing named: squares.rle on the whole board as shipped
  let (mut h, rs) = harness(app_default());
  h.state_mut().dust = true;
  snapshot(&mut h, &rs, "start_1920x1080");
  let a = &h.state().app;
  assert_eq!(a.session.frame().generation, 0);
}

/// spec: frame.menu
#[test]
fn the_view_menu_lists_every_action_of_its_group() {
  let (mut h, rs) = harness(app());
  click(&mut h, "View");
  let rows: Vec<String> = h.state().app.keymap.rows.iter().filter(|r| r.menu() == "View").map(|r| r.label.clone()).collect();
  for r in &rows {
    assert!(h.query_by_role_and_label(egui::Role::MenuItem, r).is_some(), "the View menu has a row for {r}");
  }
  snapshot(&mut h, &rs, "menu_view");
  let before = h.state().app.view.scale;
  click_menu(&mut h, "Zoom in");
  assert_ne!(h.state().app.view.scale, before, "a click runs the row's action");
  let _ = Command::act("view.zoom-in");
}

/// spec: frame.status
#[test]
fn the_readouts_numbers_are_monospace_and_keep_their_places() {
  let (mut h, _rs) = harness(app_shipped(1920.0, 1080.0));
  h.run_steps(3);
  let w = h.state();
  // the faces numbers are set in: the readouts' three, and the visuals' faces of numbers (the
  // visuals' faces of words, Rajdhani, have digits of their own widths)
  use ghl_ui::compose::chrome::FaceId as F;
  let numbers = [F::Big, F::Read, F::Cap, F::VisCapNum, F::VisBodyNum, F::VisRead, F::VisLabelNum, F::VisKeyNum, F::VisMono, F::VisTdNum, F::VisLabel500Num];
  for (i, f) in w.faces.iter().enumerate().filter(|(i, _)| numbers.iter().any(|&n| n as usize == *i)) {
    let adv: Vec<f32> = ('0'..='9').map(|c| f.glyph(c).expect("every digit in the atlas").advance).collect();
    assert!(adv.iter().all(|a| (a - adv[0]).abs() < 0.01), "face {i}: every digit as wide as the others: {adv:?}");
    // and no pair of a number's characters closer or further than their advances: a digit stays
    // where it is whatever its neighbours
    for a in "0123456789,. ".chars() {
      for b in "0123456789,. ".chars() {
        if let (Some(x), Some(y)) = (f.slot(a), f.slot(b)) {
          assert_eq!(f.kern(x, y), 0.0, "face {i}: \"{a}{b}\" kerned");
        }
      }
    }
  }
  // the slots that hold one number that changes (not a line of words, as the instruments' and the
  // probe's readings are, and the readout's caption and its run so far, nor the frames' bars): its
  // last digit stays where it is, the generation's first (it grows to the right, as the readout's
  // drawing has it)
  use ghl_ui::app::scene::Slot as S;
  let numbers = |s: S| matches!(s, S::Generation | S::Ticks | S::FrameStat(6..=8));
  let seen: Vec<S> = w.out_slots.iter().map(|s| s.slot).filter(|&s| numbers(s)).collect();
  assert!(seen.contains(&S::Generation) && seen.contains(&S::FrameStat(6)), "guard: the readout's and the frames' numbers are on screen: {seen:?}");
  for s in w.out_slots.iter().filter(|s| numbers(s.slot)) {
    let want = if s.slot == S::Generation { egui::Align::Min } else { egui::Align::Max };
    assert_eq!(s.align, want, "{:?}: a number that grows and shrinks keeps its last digit in place", s.slot);
  }
  // the words around them are Rajdhani, the numbers in them Share Tech Mono
  let job = ghl_ui::compose::theme::job("191 × 197 cells, population 24,449", ghl_ui::compose::theme::kit_font("--k-t-body"), egui::Color32::WHITE);
  let mono: Vec<&str> =
    job.sections.iter().filter(|s| s.format.font_id.family == ghl_ui::compose::theme::numbers()).map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0]).collect();
  assert_eq!(mono, vec!["191", "197", "24,449"]);
}
