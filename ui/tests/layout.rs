//! The window at every size and scale (ui/spec.html, What every surface shares): the layout
//! function swept over every width from 640 to 3840 points at scale factors 1, 1.5 and 2, with
//! panels let overlap and with panels giving way.

use egui::{vec2, Rect};
use ghl_ui::{
  keys::Keymap,
  layout::{layout, menus_width, tools_width, Board, Overlap, Shown, BACKGROUND_W, FIELD_W, FILE_W, MENU_BUTTON_W, MIN_H, NAME_W, RIGHT_W, STRIP, STRIP_GAP, TOOL_KINDS},
};

#[test]
fn none_is_cut_panels_that_give_way_never_overlap_and_the_viewport_is_centred() {
  let k = Keymap::default();
  let names: Vec<&str> = k.menus().iter().map(|m| m.0).collect();
  let board = Board::default();
  for (scale, overlap) in [1.0f32, 1.5, 2.0].into_iter().flat_map(|s| [(s, Overlap::GiveWay), (s, Overlap::Overlap)]) {
    for w in (640..=3840).step_by(8) {
      for h in [MIN_H as u32, 540, 720, 1080, 1440, 2160] {
        let size = vec2(w as f32, h as f32);
        let l = layout(size, scale, &board, &names, overlap);
        let window = Rect::from_min_size(egui::Pos2::ZERO, size);
        let shown: Vec<(Rect, &str)> = l.panels.iter().filter(|b| matches!(b.shown, Shown::Open | Shown::Min | Shown::Max)).map(|b| (b.rect, b.id.name())).collect();
        for (r, n) in &shown {
          assert!(window.contains_rect(*r), "{n} is cut at {w}x{h}@{scale}: {r:?}");
          assert!(r.min.y >= STRIP - 0.01, "{n} lies under the strip at {w}x{h}@{scale}");
        }
        for (i, (a, an)) in shown.iter().enumerate().filter(|_| overlap == Overlap::GiveWay) {
          for (b, bn) in &shown[i + 1..] {
            assert!(!a.intersects(*b) || a.intersect(*b).area() <= 0.5, "{an} and {bn} overlap at {w}x{h}@{scale}");
          }
        }
        assert_eq!(l.viewport().center(), window.center(), "the viewport's centre is the centre of its rectangle");
        // the strip holds what it shows, none over another: the menus, the tools between them and
        // the field, the field, the file's name and Windows' buttons
        let menus_end = NAME_W + if l.strip.menu_button { MENU_BUTTON_W } else { menus_width(&names) };
        let s = &l.strip;
        if s.tool_kinds > 0 {
          assert!(s.tools_x >= menus_end + STRIP_GAP - 0.01, "the tools after the menus at {w}: {}", s.tools_x);
          assert!(s.tools_x + tools_width(s.tool_kinds) <= l.field.min.x - STRIP_GAP + 0.01, "the tools before the field at {w}");
        }
        assert!(l.field.min.x >= menus_end - 0.01, "the field after the menus at {w}: {:?}", l.field);
        assert!((l.field.width() - FIELD_W).abs() < 0.01);
        let right = l.field.max.x + if s.file_name { FILE_W } else { 0.0 } + RIGHT_W;
        assert!(right <= w as f32 + 0.5, "the field, the name and Windows' buttons fit at {w}: {right}");
        if s.background {
          let end = if s.tool_kinds > 0 { s.tools_x + tools_width(s.tool_kinds) } else { menus_end };
          assert!(l.field.min.x - 20.0 - BACKGROUND_W >= end, "room for the background's line at {w}");
        }
        assert!(l.free.width() > 0.0 && l.free.height() > 0.0);
      }
    }
  }
}

#[test]
fn under_1920_the_switches_leave_first_and_under_1280_one_menu_button() {
  let k = Keymap::default();
  let names: Vec<&str> = k.menus().iter().map(|m| m.0).collect();
  let b = Board::default();
  // as drawn: every tool in the middle of the strip (the first at 893.5, `.barw`), the file's name
  let l = layout(vec2(2560.0, 1440.0), 1.0, &b, &names, Overlap::Overlap);
  assert_eq!(l.strip.tool_kinds, 4);
  assert_eq!(l.strip.tools_x, (2560.0 - tools_width(4)) / 2.0);
  assert_eq!(l.strip.tools_x, 893.5, "where the drawing has the first tool");
  assert!(l.strip.file_name);
  // the file's name leaves first; then the switches, then the others, the run's last
  let l = layout(vec2(1920.0, 1080.0), 1.0, &b, &names, Overlap::Overlap);
  assert!(l.strip.tool_kinds == 4 && !l.strip.file_name, "at 1920 every tool, and not the name");
  // (under 1280 the menus fold into one button, and the tools have their room again)
  for widths in [1280..1920, 640..1280] {
    let mut last = 4;
    for w in widths.rev().step_by(8) {
      let k = layout(vec2(w as f32, 1000.0), 1.0, &b, &names, Overlap::Overlap).strip.tool_kinds;
      assert!(k <= last, "a kind that left at a width stays away narrower: {k} at {w}");
      last = k;
    }
  }
  assert!(layout(vec2(1700.0, 1000.0), 1.0, &b, &names, Overlap::Overlap).strip.tool_kinds < 4, "a kind has left");
  assert_eq!(TOOL_KINDS[3].0, "switches", "the kind that leaves first");
  assert!(!layout(vec2(1300.0, 800.0), 1.0, &b, &names, Overlap::Overlap).strip.menu_button);
  assert!(layout(vec2(1200.0, 800.0), 1.0, &b, &names, Overlap::Overlap).strip.menu_button);
}
