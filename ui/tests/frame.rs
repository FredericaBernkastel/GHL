//! The frame (ui/spec.html, Anatomy of the window): the window at its start and at every size,
//! the strip, the readout, and what can be done to a panel.

use crate::common;

use std::time::{Duration, Instant};

use common::{e2e::*, *};
use egui::{pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use ghl_ui::{
  app::{
    mid,
    pages::{Section, Value},
    Command, Focus, Message, PanelCmd, Refusal, SettingCmd,
  },
  keys::{Key, Mods, Press},
  layout::{PanelId, Shown, HEAD, STRIP},
};

/// spec: frame.start
#[test]
fn the_default_preset_at_generation_zero_paused_and_fitted_within_a_second() {
  let t = Instant::now();
  let mut app = app_default();
  assert!(t.elapsed() < Duration::from_secs(1), "the window's app is ready within a second: {:?}", t.elapsed());
  assert_eq!(app.doc.name, "squares.rle", "the pattern the main window's drawing shows");
  assert_eq!(app.doc.size, (650, 423), "the squares of Hutton32's computer, 650 × 423 cells");
  assert_eq!(app.doc.rule.name(), "Hutton32");
  // the panels the drawing has, open; the rest closed
  let open: Vec<PanelId> = PanelId::all().filter(|&id| app.settings.board.panel(id).shown == Shown::Open).collect();
  use ghl_ui::vis::VisId;
  let drawn = [
    PanelId::Readout,
    PanelId::Dial,
    PanelId::Drawer,
    PanelId::Frames,
    PanelId::Engines,
    PanelId::Probe,
    PanelId::Console,
    PanelId::Vis(VisId::Network),
    PanelId::Vis(VisId::Strips),
    PanelId::Vis(VisId::Selection),
    PanelId::Vis(VisId::Tiles),
  ];
  assert_eq!(open, drawn, "the panels of the main window's drawing, and no others");
  let f = settle(&mut app);
  assert_eq!(f.generation, 0);
  assert!(!app.session.status().running, "paused");
  let b = app.session.with(|u| u.bounding_box()).unwrap();
  let (w, h) = app.viewport_px();
  let a = app.view.pixel_of(w, h, b.x, b.y);
  let z = app.view.pixel_of(w, h, b.x + b.w as i64 - 1, b.y + b.h as i64 - 1);
  let free = app.layout.free;
  assert!(free.contains(pos2(a.0 as f32, a.1 as f32)) && free.contains(pos2(z.0 as f32, z.1 as f32)), "fitted to the viewport where no panel covers it");
}

/// spec: frame.start
#[test]
fn the_board_as_shipped_is_the_main_windows_drawing_and_a_smaller_window_keeps_its_order_and_detail() {
  use ghl_ui::{
    board::{Place, AS_DRAWN, SHIPPED_LINKS},
    layout::touching,
  };
  let drawn: Vec<(PanelId, egui::Rect)> = PanelId::all().filter_map(|id| id.drawn().map(|r| (id, r))).collect();
  assert_eq!(drawn.len(), 12, "guard: the drawing's twelve panels");
  let at = |w: f32, h: f32| -> Vec<(egui::Rect, usize)> {
    let app = app_shipped(w, h);
    drawn.iter().map(|&(id, _)| app.layout.panel(id).map(|p| (p.rect, p.step)).expect("open")).collect()
  };
  // (the boards' panel is there where all of them have room at the drawing's steps: in a window as large as a display of the drawing's size
  // leaves one with Windows' task bar too)
  let boards = |w: f32, h: f32| app_shipped(w, h).layout.panel(PanelId::Boards).map(|p| p.shown) == Some(Shown::Open);
  assert!(boards(2560.0, 1440.0) && boards(2560.0, 1392.0) && boards(3840.0, 2160.0) && !boards(1920.0, 1080.0));
  let all = &drawn;
  // in the drawing's own window, where the drawing has them
  let full = at(AS_DRAWN.x, AS_DRAWN.y);
  for (k, &(id, r)) in all.iter().enumerate() {
    assert_eq!(full[k].0, r, "{id:?} where the drawing has it");
  }
  for (w, h) in [(3840.0, 2160.0), (1920.0, 1080.0), (1600.0, 900.0), (1366.0, 768.0), (1280.0, 720.0)] {
    let (got, open) = (at(w, h), boards(w, h));
    let drawn: Vec<(PanelId, egui::Rect)> = all.iter().copied().filter(|d| open || d.0 != PanelId::Boards).collect();
    let got: Vec<(egui::Rect, usize)> = all.iter().zip(got).filter(|(d, _)| open || d.0 != PanelId::Boards).map(|(_, g)| g).collect();
    let full: Vec<(egui::Rect, usize)> = all.iter().zip(&full).filter(|(d, _)| open || d.0 != PanelId::Boards).map(|(_, g)| *g).collect();
    for (k, &(a, ra)) in drawn.iter().enumerate() {
      let r = got[k].0;
      assert!(r.min.x >= 0.0 && r.max.x <= w && r.min.y >= ghl_ui::layout::STRIP && r.max.y <= h, "{a:?} inside the {w} × {h} window, under the strip: {r:?}");
      if w > AS_DRAWN.x {
        // a larger window: as large, as far from the edges it is nearest, or that the panels linked are
        let near = SHIPPED_LINKS.iter().find(|l| l.0 == a || l.1 == a).map_or(ra, |l| l.0.drawn().unwrap().union(l.1.drawn().unwrap()));
        let p = Place::of(near, AS_DRAWN);
        assert_eq!(Place::anchored(r, vec2(w, h), p.ax, p.ay), Place::anchored(ra, AS_DRAWN, p.ax, p.ay), "{a:?} in {w} × {h}");
      }
      if w >= 1600.0 {
        // down to 1600 × 900, as much detail as the drawing has
        assert_eq!(got[k].1, full[k].1, "{a:?} at the drawing's step of detail in {w} × {h}");
      }
      for (j, &(b, rb)) in drawn.iter().enumerate().skip(k + 1) {
        let s = got[j].0;
        let apart = r.max.x <= s.min.x || s.max.x <= r.min.x || r.max.y <= s.min.y || s.max.y <= r.min.y;
        assert!(apart, "{a:?} and {b:?} do not meet in {w} × {h}: {r:?} {s:?}");
        // and stand as the drawing has them: what is beside another, left of it or above it,
        // still is
        let (side, stacked) = (ra.y_range().intersects(rb.y_range()), ra.x_range().intersects(rb.x_range()));
        for (before, after, x, y, p, q) in [(ra, rb, r, s, a, b), (rb, ra, s, r, b, a)] {
          if side && before.max.x <= after.min.x {
            assert!(x.max.x <= y.min.x, "{p:?} left of {q:?} in {w} × {h}");
          }
          if stacked && before.max.y <= after.min.y {
            assert!(x.max.y <= y.min.y, "{p:?} above {q:?} in {w} × {h}");
            // (as far apart as they are drawn, or by twelve points, as long as each has room for what the drawing shows in it)
            let least = (after.min.y - before.max.y).min(12.0) - 1.5;
            assert!(w < 1920.0 || y.min.y - x.max.y >= least, "{p:?} and {q:?} keep a distance in {w} × {h}: {}", y.min.y - x.max.y);
          }
        }
      }
    }
    if w >= 1920.0 {
      for (&(id, d), (r, _)) in drawn.iter().zip(&got) {
        let least = (d.min.y - ghl_ui::layout::STRIP).min(12.0) - 1.5;
        assert!(r.min.y - ghl_ui::layout::STRIP >= least, "{id:?} is clear of the strip in {w} × {h}: {r:?}");
      }
    }
    // the panels shipped linked still touch
    let of = |id: PanelId| got[drawn.iter().position(|d| d.0 == id).expect("drawn")].0;
    for (a, b) in SHIPPED_LINKS {
      assert!(touching(of(a), of(b)).is_some() && of(a).x_range() == of(b).x_range(), "{a:?} and {b:?} on one another in {w} × {h}: {:?} {:?}", of(a), of(b));
    }
  }
}

/// spec: frame.start
#[test]
fn a_board_kept_from_before_the_board_as_shipped_is_laid_out_as_shipped_once_and_the_rest_is_kept() {
  use ghl_ui::{board::Board, settings::Settings};
  // a file kept before: Frames closed, the drawer moved, the pointer turned off, and no word of
  // which board as shipped its board began from
  let mut kept = settings();
  kept.board.close(PanelId::Frames);
  kept.board.panels.iter_mut().find(|p| p.id == PanelId::Drawer).unwrap().place.dx = 500.0;
  kept.pointer_off = true;
  let mut json: serde_json::Value = serde_json::from_str(&kept.to_json()).unwrap();
  json.as_object_mut().unwrap().remove("board_as_shipped").expect("guard: the field is written");
  let read = Settings::from_json(&json.to_string());
  assert!(read.pointer_off && read.board.panel(PanelId::Frames).shown != Shown::Open, "guard: read as kept");
  let size = vec2(1920.0, 1080.0);
  let app = ghl_ui::app::App::new(ghl_ui::app::AppConfig {
    open: Some(ghl_ui::patterns::counter()),
    size,
    engines: ghl::Config::cpu(),
    settings: read,
    ..Default::default()
  });
  let shipped = Board::shipped_in(size);
  for id in PanelId::all() {
    assert_eq!(app.settings.board.panel(id).place, shipped.panel(id).place, "{id:?} where the board as shipped has it");
    assert_eq!(app.settings.board.panel(id).shown, shipped.panel(id).shown, "{id:?} shown as shipped");
  }
  assert!(app.settings.pointer_off, "the other settings kept");
  assert_eq!(app.settings.board_as_shipped, ghl_ui::board::SHIPPED);
  // once: a board laid out from this board as shipped is the person's, kept as they left it
  let mut mine = app.settings.clone();
  mine.board.close(PanelId::Frames);
  let again = ghl_ui::app::App::new(ghl_ui::app::AppConfig {
    open: Some(ghl_ui::patterns::counter()),
    size,
    engines: ghl::Config::cpu(),
    settings: Settings::from_json(&mine.to_json()),
    ..Default::default()
  });
  assert_ne!(again.settings.board.panel(PanelId::Frames).shown, Shown::Open, "kept closed");
}

/// spec: file.drawer-drawn, frame.start
#[test]
fn a_board_laid_out_from_the_one_shipped_before_gains_the_link_once_where_the_drawer_and_tiles_stand_as_shipped() {
  use ghl_ui::{
    app::{App, AppConfig},
    board::{Board, Place},
    settings::Settings,
    vis::VisId,
  };
  let (drawer, tiles) = (PanelId::Drawer, PanelId::Vis(VisId::Tiles));
  let size = vec2(1920.0, 1080.0);
  let started = |settings: Settings| App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings, ..Default::default() });
  // a file kept from the board as shipped before: none linked, each panel anchored to the edges it is nearest itself
  let kept = |f: &dyn Fn(&mut Board)| {
    let mut s = settings();
    s.board = Board::shipped_in(size);
    s.board.links.clear();
    for id in [drawer, tiles] {
      let r = s.board.panel(id).place.rect(size);
      s.board.panel_mut(id).place = Place::of(r, size);
    }
    s.board_as_shipped = 1;
    f(&mut s.board);
    Settings::from_json(&s.to_json())
  };
  let rects = |b: &Board| -> Vec<egui::Rect> { PanelId::all().map(|id| b.panel(id).place.rect(size)).collect() };
  // nothing of it touched, but for a panel elsewhere: linked, and no panel moved
  let old = kept(&|b| b.close(PanelId::Frames));
  assert!(old.board_as_shipped == 1 && !old.board.linked(drawer, tiles), "guard: as it was kept");
  let app = started(old.clone());
  assert!(app.settings.board.linked(drawer, tiles) && app.settings.board_as_shipped == ghl_ui::board::SHIPPED, "linked, as shipped");
  assert_eq!(rects(&app.settings.board), rects(&old.board), "every panel where it was");
  assert_ne!(app.settings.board.panel(PanelId::Frames).shown, Shown::Open, "and what was closed is closed");
  // once: unlinked by the person, they stay so
  let mut mine = app.settings.clone();
  mine.board.set_link(drawer, tiles, false);
  assert!(!started(Settings::from_json(&mine.to_json())).settings.board.linked(drawer, tiles), "unlinked since");
  // what a person has made of the two is theirs: moved apart, one of them closed, one linked to another
  let moved = |b: &mut Board| b.panel_mut(drawer).place.dx += 60.0;
  let closed = |b: &mut Board| b.close(tiles);
  let linked = |b: &mut Board| b.set_link(PanelId::Readout, drawer, true);
  for (what, f) in [("moved", &moved as &dyn Fn(&mut Board)), ("closed", &closed), ("linked to another", &linked)] {
    let old = kept(f);
    let app = started(old.clone());
    assert!(!app.settings.board.linked(drawer, tiles), "{what}: left alone");
    assert_eq!((rects(&app.settings.board), &app.settings.board.links), (rects(&old.board), &old.board.links), "{what}: as it was kept");
  }
}

/// spec: frame.resize
#[test]
fn a_resized_window_keeps_the_cell_at_its_centre_and_the_scale() {
  let mut app = app();
  let (w, h) = app.viewport_px();
  let centre = app.view.cell_at(w, h, w / 2.0, h / 2.0);
  let scale = app.view.scale;
  app.apply(Command::Resize(vec2(1280.0, 800.0), 1.0));
  let (w2, h2) = app.viewport_px();
  assert_eq!(app.view.cell_at(w2, h2, w2 / 2.0, h2 / 2.0), centre, "the cell at its centre stays at its centre");
  assert_eq!(app.view.scale, scale, "at the same scale");
  let f = wait(&mut app, Duration::from_secs(30), |a, f| f.view == a.view.placed(w2, h2).view).expect("the frame of the new size");
  let (cells, uni) = frame_and_universe(&app, &f);
  assert_eq!(cells, uni, "no stale edge");
}

/// spec: frame.panels
#[test]
fn the_drawer_goes_away_and_comes_back_as_it_was() {
  let mut app = app();
  let folder = ghl_ui::files::repo().join("research").join("patterns");
  app.settings.open_folders.push(folder.clone());
  let centre = {
    let (w, h) = app.viewport_px();
    app.view.cell_at(w, h, w / 2.0, h / 2.0)
  };
  app.apply(Command::Key(Press::new(Key::Char('1'), Mods::CTRL)));
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().shown, Shown::Closed, "the drawer is gone");
  let (w, h) = app.viewport_px();
  assert_eq!(app.view.cell_at(w, h, w / 2.0, h / 2.0), centre, "no cell moves");
  let (mut hh, rs) = harness(app);
  assert!(hh.query_by_label("Grip: the drawer of patterns").is_some(), "its grip stays at the left edge");
  snapshot(&mut hh, &rs, "drawer_away");
  click_button(&mut hh, "Grip: the drawer of patterns");
  let a = &hh.state().app;
  assert_eq!(a.layout.panel(PanelId::Drawer).unwrap().shown, Shown::Open, "the grip brings it back");
  assert!(a.settings.open_folders.contains(&folder), "with its folders open as they were");
}

/// spec: frame.toolbar
#[test]
fn a_tool_does_what_its_key_does_and_play_is_drawn_as_pause_while_playing() {
  let (mut h, rs) = harness(app());
  click_button(&mut h, "Play or pause");
  assert!(h.state().app.session.status().running || h.state().app.playing, "the tool played it");
  // the session's thread has taken the command: its status says it runs
  h.state().app.session.settle();
  h.run_steps(3);
  assert!(has(&h, "Pause"), "drawn as pause while the pattern runs");
  click_button(&mut h, "Pause");
  click_button(&mut h, "Cell cursor on or off");
  assert!(h.state().app.cursor.is_some());
  h.run_steps(3);
  let t = h.state().app.tools();
  assert_eq!(t.iter().find(|t| t.action == "view.cursor").and_then(|t| t.on), Some(true), "a switch that is on is drawn on");
  // the picture, of an app that has not played (a played one's rates differ from run to run)
  let _ = rs;
  let (mut h, rs) = harness(app());
  wait(&mut h.state_mut().app, Duration::from_secs(60), |a, f| f.seq > 0 && a.library_ready()).expect("its first frame and the library read");
  click_button(&mut h, "Cell cursor on or off");
  wait(&mut h.state_mut().app, Duration::from_secs(10), |a, _| a.cursor.is_some() && a.under_cursor.map(|u| u.0) == a.cursor).expect("the state under the cursor read");
  snapshot(&mut h, &rs, "toolbar_cursor_on");
}

/// spec: frame.toolbar
#[test]
fn a_files_name_the_strip_has_no_room_for_is_cut_and_the_field_stays_clear_of_the_tools() {
  use ghl_ui::{
    app::{App, AppConfig},
    layout::{tools_width, RIGHT_W, STRIP_GAP},
  };
  let name = "a pattern whose file has a very long name indeed, longer than the strip of any window has room for beside its tools.rle";
  for (w, hh) in [(2300.0, 1200.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
    let size = vec2(w, hh);
    for file in ["squares.rle", name] {
      let app = App::new(AppConfig { open: Some(scratch(file, GLIDER.as_bytes())), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
      let (mut h, _rs) = harness(app);
      h.run_steps(2);
      let a = &h.state().app;
      let s = &a.layout.strip;
      assert!(s.file_name && s.tool_kinds == 4, "guard: the name and every tool at {w}");
      let field = a.controls.iter().find(|c| c.label == "Find a command").expect("the field").rect;
      let tools = s.tools_x + tools_width(s.tool_kinds);
      assert!(field.min.x >= tools + STRIP_GAP - 0.5, "{file}: the field at {} after the tools, which end at {tools}, {w} wide", field.min.x);
      assert!(field.max.x <= w - RIGHT_W - 20.0, "{file}: and the name after the field: it ends at {}", field.max.x);
    }
  }
}

/// While something is typed into the palette its field has more room, a value's most; the tools whose places it takes are not drawn till then, and
/// it goes no further than the menus.
/// spec: frame.toolbar, keys.palette
#[test]
fn the_palettes_field_lies_over_no_tool_and_no_menu_in_any_window() {
  for (w, hh) in [(2560.0, 1440.0), (1920.0, 1080.0), (1600.0, 900.0), (1366.0, 768.0), (1280.0, 720.0), (900.0, 600.0), (640.0, 360.0)] {
    let (mut h, _rs) = harness(app_sized(w, hh));
    h.run_steps(2);
    let tools = |h: &egui_kittest::Harness<'static, World>| -> Vec<(String, egui::Rect)> {
      let a = &h.state().app;
      a.controls.iter().filter(|c| c.rect.size() == vec2(32.0, 32.0) && c.rect.max.y < STRIP).map(|c| (c.label.clone(), c.rect)).collect()
    };
    let whole = tools(&h);
    for (what, open, least) in [("a command", Command::act("keys.palette"), 236.0f32), ("a value", Command::act("view.goto"), 380.0)] {
      apply(&mut h, open);
      h.run_steps(2);
      let field = h.get_by_label("The palette's line").rect();
      let left = tools(&h);
      for (name, r) in &left {
        assert!(!r.intersects(field), "{what} at {w}: the field {field:?} over the tool {name} {r:?}");
      }
      assert!(whole.starts_with(&left), "{what} at {w}: the tools that are left stand where they did");
      let menus = h.state().app.controls.iter().filter(|c| matches!(c.command, Command::Menu(_))).map(|c| c.rect.max.x).fold(0.0, f32::max);
      assert!(menus > 0.0 && field.min.x >= menus, "{what} at {w}: the field {field:?} after the menus, which end at {menus}");
      assert!(field.width() >= least.min(field.max.x - menus - 17.0), "{what} at {w}: as much room as there is: {field:?}");
      press(&mut h.state_mut().app, Key::Escape);
      h.run_steps(2);
      assert_eq!(tools(&h), whole, "{what} at {w}: closed, every tool is back");
    }
  }
}

/// The window's three buttons at the strip's end are those of a panel's own window: the middle one puts back a window as large as its display.
/// spec: frame.quit, frame.panel-undock
#[test]
fn windows_buttons_in_the_strip_say_what_the_middle_one_does_now() {
  let (mut h, _rs) = harness(app());
  h.run_steps(2);
  let ends = |h: &egui_kittest::Harness<'static, World>| -> Vec<(String, egui::Rect)> {
    let all = &h.state().app.controls;
    all.iter().filter(|c| c.rect.size() == vec2(46.0, STRIP)).map(|c| (c.label.clone(), c.rect)).collect()
  };
  let names = |h: &egui_kittest::Harness<'static, World>| ends(h).into_iter().map(|e| e.0).collect::<Vec<_>>();
  assert_eq!(names(&h), ["Minimize the window", "Maximize the window", "Quit"]);
  assert_eq!(ends(&h).last().map(|e| e.1.max), Some(pos2(1920.0, STRIP)), "to the window's corner");
  apply(&mut h, Command::Maximized(true));
  h.run_steps(2);
  assert_eq!(names(&h), ["Minimize the window", "Restore the window", "Quit"]);
}

fn focus_panel(app: &mut ghl_ui::app::App, id: PanelId) {
  app.apply(Command::Panel(PanelCmd::Focus(id)));
}

/// spec: frame.panel-min
#[test]
fn a_minimized_panel_is_its_head_alone_and_opens_at_its_size() {
  let mut app = app();
  let before = app.layout.panel(PanelId::Drawer).unwrap().rect;
  focus_panel(&mut app, PanelId::Drawer);
  ch(&mut app, 'p');
  press(&mut app, Key::Down);
  let b = app.layout.panel(PanelId::Drawer).unwrap();
  assert_eq!(b.shown, Shown::Min);
  assert_eq!(b.rect.height(), HEAD, "its head alone");
  assert_eq!(b.rect.min, before.min, "in its place");
  ch(&mut app, 'p');
  press(&mut app, Key::Down);
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().rect, before, "open at the size it had");
}

/// spec: frame.panel-max
#[test]
fn a_maximized_panel_fills_the_window_under_the_strip_and_goes_back() {
  let mut app = app();
  let before = app.layout.panel(PanelId::Readout).unwrap().rect;
  focus_panel(&mut app, PanelId::Readout);
  ch(&mut app, 'p');
  press(&mut app, Key::Up);
  let b = app.layout.panel(PanelId::Readout).unwrap();
  assert_eq!(b.rect, egui::Rect::from_min_max(pos2(0.0, ghl_ui::layout::STRIP), pos2(1920.0, 1080.0)));
  assert_eq!(b.step, PanelId::Readout.steps().len() - 1, "its last step");
  press(&mut app, Key::Space);
  wait(&mut app, Duration::from_secs(30), |_, f| f.generation > 0).expect("the universe runs on beneath it");
  ch(&mut app, 'p');
  press(&mut app, Key::Up);
  assert_eq!(app.layout.panel(PanelId::Readout).unwrap().rect, before, "where it was, as large as it was");
}

/// spec: frame.panel-undock
#[test]
fn an_undocked_panel_leaves_the_board_and_docks_again_in_its_place() {
  let mut app = app();
  let before = app.layout.panel(PanelId::Drawer).unwrap().rect;
  focus_panel(&mut app, PanelId::Drawer);
  ch(&mut app, 'p');
  ch(&mut app, 'u');
  assert_eq!(app.settings.board.panel(PanelId::Drawer).shown, Shown::Undocked, "a window of its own");
  assert!(app.layout.covering().all(|b| b.id != PanelId::Drawer), "it covers no cell of the main window");
  ch(&mut app, 'p');
  ch(&mut app, 'u');
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().rect, before, "back in its place on the board");
}

/// spec: frame.panel-close
#[test]
fn a_closed_panel_is_gone_and_its_lamp_opens_it_where_it_was() {
  let mut app = app();
  let before = app.layout.panel(PanelId::Readout).unwrap().rect;
  focus_panel(&mut app, PanelId::Readout);
  ch(&mut app, 'p');
  ch(&mut app, 'x');
  assert_eq!(app.layout.panel(PanelId::Readout).unwrap().shown, Shown::Closed);
  assert_eq!(app.focus, Focus::Universe);
  let (mut h, _rs) = harness(app);
  click_button(&mut h, "Readout panel: off");
  assert_eq!(h.state().app.layout.panel(PanelId::Readout).unwrap().rect, before, "opened where it was");
}

/// A panel's own window is made as small as Windows lets it be, and every size on the way: what scrolls in it, what is cut and what has no room
/// at all is drawn, or left out.
/// spec: frame.panel-undock
#[test]
fn a_panel_in_a_window_of_its_own_is_drawn_at_any_size_it_can_have() {
  use ghl_ui::app::settings_window::Part;
  for id in PanelId::ALL {
    let mut a = app();
    match id {
      PanelId::Settings => a.settings_at(Section::Light),
      _ => a.apply(Command::Panel(PanelCmd::Open(id))),
    }
    let (mut h, _rs) = harness_window(a, id, vec2(640.0, 480.0));
    h.run_steps(2);
    for part in [Part::Page, Part::Tree] {
      if let Some(w) = &mut h.state_mut().app.settings_window {
        w.part = part;
      }
      for (w, high) in [(240.0, 152.0), (260.0, 190.0), (300.0, 210.0), (420.0, 236.0), (700.0, 160.0), (900.0, 260.0)] {
        h.set_size(vec2(w, high));
        h.run_steps(2);
        assert!(h.state().app.controls.iter().any(|c| c.label.starts_with("Close the window")), "{id:?} at {w} by {high}: its head is there");
      }
    }
  }
}

/// spec: frame.menu
/// spec: frame.small
#[test]
fn over_a_small_window_a_menu_is_chosen_among_the_menus_by_a_click_on_its_name() {
  let (mut h, _rs) = harness(app_sized(800.0, 600.0));
  click_button(&mut h, "Menus");
  for (name, command) in [("View", "Zoom in"), ("Run", "Back to the start"), ("View", "Zoom in")] {
    h.get_by_role_and_label(egui::Role::MenuItem, name).click();
    h.run_steps(3);
    let rows: Vec<String> = h.query_all_by_role(egui::Role::MenuItem).filter_map(|n| n.accesskit_node().label()).collect();
    assert!(rows.iter().any(|l| l == command), "{name} is open beside the names, {command} in it: {rows:?}");
  }
}

/// spec: frame.panel-hover
#[test]
fn a_panels_buttons_are_there_while_the_pointer_is_over_it() {
  let (mut h, rs) = harness(app());
  let label = "Close the panel (Patterns)";
  assert!(h.query_by_label(label).is_none(), "guard: no buttons with the pointer away");
  let r = h.state().app.layout.panel(PanelId::Drawer).unwrap().rect;
  h.hover_at(mid(r));
  h.run_steps(3);
  assert!(has(&h, label), "the five buttons with the pointer over the panel");
  snapshot(&mut h, &rs, "panel_hover");
  h.hover_at(pos2(1500.0, 800.0));
  h.run_steps(2);
  assert!(has(&h, label), "and for 0.3 s after it has left");
  for _ in 0..30 {
    h.step();
  }
  assert!(h.query_by_label(label).is_none(), "and not otherwise");
}

/// spec: frame.panel-settings
#[test]
fn the_gear_opens_the_settings_at_the_panels_section_and_a_change_shows_at_once() {
  let (mut h, rs) = harness(app());
  let r = h.state().app.layout.panel(PanelId::Readout).unwrap().rect;
  h.hover_at(mid(r));
  h.run_steps(3);
  click_button(&mut h, "The panel's settings (Readout)");
  let w = h.state().app.settings_window.clone().expect("the settings window opens");
  assert_eq!(w.section, Section::Panel(PanelId::Readout), "at the panel's own section");
  assert_eq!(w.focused, 0, "its first setting focused");
  snapshot(&mut h, &rs, "settings_readout");
  assert!(h.state().app.readout_words().ticks);
  apply(&mut h, Command::Setting(SettingCmd::Set(Section::Panel(PanelId::Readout), 0, Value::Bool(false))));
  assert!(!h.state().app.readout_words().ticks, "the change is seen in the panel in the next frame");
  apply(&mut h, Command::key(Key::Escape));
  assert!(h.state().app.readout_words().ticks, "Cancel takes back what was changed");
}

/// The settings window keeps the size it settles at, frame after frame, its OK and Cancel on the
/// screen: on every page, at the smallest window and the largest. (A separator between its two
/// columns took the height the row had a frame before, and the row took the separator's: the
/// window grew by its footer with every frame, off the screen.)
#[test]
fn the_settings_window_keeps_its_size_from_frame_to_frame_with_its_buttons_on_the_screen() {
  for size in [vec2(1920.0, 1080.0), vec2(2560.0, 1440.0)] {
    let (mut h, _rs) = harness(app_sized(size.x, size.y));
    for section in [Section::Light, Section::Panel(PanelId::Readout), Section::Overlays, Section::Panel(PanelId::Vis(ghl_ui::vis::VisId::Word))] {
      h.state_mut().app.settings_at(section);
      // (a few frames for egui to size the window it has not drawn before)
      h.run_steps(6);
      let place = |h: &egui_kittest::Harness<'static, World>| {
        let ok = h.query_by_label("OK: close the settings and keep what was changed").map(|n| n.rect()).expect("OK in the window");
        let cancel = h.query_by_label("Cancel: take back what was changed since the settings opened").map(|n| n.rect()).expect("Cancel in the window");
        (ok, cancel)
      };
      let first = place(&h);
      h.run_steps(60);
      let later = place(&h);
      assert_eq!(first, later, "{size:?}, {section:?}: the window keeps its size, a second on");
      for r in [later.0, later.1] {
        assert!(r.max.y <= size.y && r.max.x <= size.x, "{size:?}, {section:?}: {r:?} on the screen");
      }
    }
  }
}

/// spec: frame.panel-keys
#[test]
fn p_m_and_the_arrows_move_the_panel_snapping_and_enter_keeps_it() {
  let mut app = app();
  // the drawer in the open, no edge within reach of it
  let r = app.layout.panel(PanelId::Drawer).unwrap().rect;
  app.settings.board.panel_mut(PanelId::Drawer).place = ghl_ui::board::Place::of(egui::Rect::from_min_size(pos2(800.0, 300.0), r.size()), app.size);
  app.relayout();
  focus_panel(&mut app, PanelId::Drawer);
  let r = app.layout.panel(PanelId::Drawer).unwrap().rect;
  ch(&mut app, 'p');
  ch(&mut app, 'm');
  press(&mut app, Key::Right);
  press(&mut app, Key::Right);
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().rect.min.x, r.min.x + 20.0, "ten points a press");
  press_mods(&mut app, Key::Down, Mods::SHIFT);
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().rect.min.y, r.min.y + 1.0, "one with Shift");
  press_mods(&mut app, Key::Right, Mods::CTRL);
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().rect.width(), r.width() + 10.0, "Ctrl moves its lower right corner");
  press(&mut app, Key::Enter);
  assert!(app.moving.is_none());
  let kept = app.layout.panel(PanelId::Drawer).unwrap().rect;
  ch(&mut app, 'p');
  ch(&mut app, 'm');
  press(&mut app, Key::Left);
  press(&mut app, Key::Escape);
  assert_eq!(app.layout.panel(PanelId::Drawer).unwrap().rect, kept, "Esc puts it back");
  // P L and an arrow link the panel snapped at that side
  ch(&mut app, 'p');
  ch(&mut app, 'l');
  press(&mut app, Key::Up);
  assert!(matches!(app.message, Some(Message::Refusal(Refusal::NoNeighbour { .. }))), "none snapped above: said");
}

/// spec: frame.focus
#[test]
fn tab_moves_the_focus_and_the_keys_of_its_place_go_to_it() {
  let mut app = app();
  assert_eq!(app.focus, Focus::Universe);
  press(&mut app, Key::Tab);
  assert_eq!(app.focus, Focus::Panel(PanelId::Readout));
  press(&mut app, Key::Tab);
  assert_eq!(app.focus, Focus::Panel(PanelId::Drawer));
  let v = app.view;
  press(&mut app, Key::Down);
  assert_eq!(app.view, v, "the arrows go to the focused list, not to the universe");
  press_mods(&mut app, Key::Tab, Mods::SHIFT);
  press_mods(&mut app, Key::Tab, Mods::SHIFT);
  assert_eq!(app.focus, Focus::Universe);
  press(&mut app, Key::Down);
  assert_ne!(app.view, v, "and over the universe they pan");
}

/// spec: frame.focus-drawn, frame.focus
#[test]
fn each_region_in_turn_wears_the_one_mark_of_the_focus_and_none_does_under_what_has_the_keys_over_the_board() {
  use ghl_ui::{app::scene::Slot, layout::STRIP};
  type H = egui_kittest::Harness<'static, World>;
  // the reticle, and the lit bars, but for the circuit's own: it is the instrument in use, and its bar is warm while no panel has
  // the focus
  let circuit = PanelId::Vis(ghl_ui::vis::VisId::Network);
  let marks = |h: &mut H| {
    h.run_steps(2);
    let mut bars: Vec<egui::Rect> = h.state().out_slots.iter().filter(|s| s.slot == Slot::Bar).map(|s| s.rect).collect();
    let a = &h.state().app;
    if !matches!(a.focus_mark(), Some(Focus::Panel(_))) {
      let own = a.layout.panel(circuit).map(|p| p.rect);
      bars.retain(|b| own.is_none_or(|r| b.max != pos2(r.min.x + 4.0, r.max.y)));
    }
    (live_of(h).dynamic.marks.reticle.is_some(), bars)
  };
  // the whole board as shipped, as the drawing has it
  let (mut h, _rs) = harness(app_shipped(2560.0, 1440.0));
  let regions = h.state().app.regions();
  assert_eq!(regions.len(), 13, "guard: the universe and the drawing's twelve panels");
  for (mods, order) in [(Mods::NONE, regions.clone()), (Mods::SHIFT, std::iter::once(regions[0]).chain(regions[1..].iter().rev().copied()).collect())] {
    for want in order {
      let (reticle, bars) = marks(&mut h);
      let a = &h.state().app;
      assert_eq!(a.focus, want, "in the board's order");
      match want {
        Focus::Universe => assert!(reticle && bars.is_empty(), "the universe its reticle, and no panel a bar: {bars:?}"),
        Focus::Panel(id) => {
          let r = a.layout.panel(id).expect("open").rect;
          assert!(!reticle, "{id:?}: the reticle is the universe's");
          assert_eq!(bars.len(), 1, "{id:?}: one bar: {bars:?}");
          let b = bars[0];
          assert!(b.width() == 4.0 && b.max.y == r.max.y && (r.min.y..=r.min.y + 14.0).contains(&b.min.y), "{id:?}: as tall as it, but for a corner's cut: {b:?} of {r:?}");
          assert!(b.min.x == r.min.x || b.min.x == r.min.x - 8.0 && b.min.x >= 0.0, "{id:?}: at its left edge, or beside it: {b:?} of {r:?}");
        }
      }
      press_mods(&mut h.state_mut().app, Key::Tab, mods);
    }
  }
  // over the board, what has the keys has a mark of its own: none is worn under it, and the panel wears its bar again after
  let id = PanelId::Frames;
  focus_panel(&mut h.state_mut().app, id);
  assert_eq!(marks(&mut h).1.len(), 1, "guard: the panel's bar");
  apply(&mut h, Command::act("keys.palette"));
  assert!(h.state().app.palette.is_some(), "guard: the palette is open");
  assert_eq!(marks(&mut h), (false, Vec::new()), "under the palette");
  apply(&mut h, Command::key(Key::Escape));
  assert_eq!(marks(&mut h).1.len(), 1, "after it");
  h.state_mut().app.settings_at(Section::Light);
  assert_eq!(marks(&mut h), (false, Vec::new()), "under the settings");
  apply(&mut h, Command::key(Key::Escape));
  assert_eq!(marks(&mut h).1.len(), 1, "after them");
  // the Rules window shows its focus by the caret in its field, as its drawing has it: no bar
  apply(&mut h, Command::act("rules.open"));
  assert_eq!((h.state().app.focus, marks(&mut h)), (Focus::Panel(PanelId::Rules), (false, Vec::new())), "under the Rules window");
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Rules, "close")));
  focus_panel(&mut h.state_mut().app, id);
  // the clean view keeps the universe alone
  h.state_mut().app.focus = Focus::Universe;
  apply(&mut h, Command::act("full.clean"));
  assert!(h.state().app.clean, "guard");
  assert_eq!(marks(&mut h), (false, Vec::new()), "in the clean view");
  apply(&mut h, Command::act("full.clean"));
  // the panel with the focus closed: the universe has it
  focus_panel(&mut h.state_mut().app, id);
  apply(&mut h, Command::Panel(PanelCmd::Button(id, "close")));
  assert_eq!((h.state().app.focus, marks(&mut h)), (Focus::Universe, (true, Vec::new())), "closed, the universe wears its reticle");
  // and in every window, at every size, the bar is seen: under the strip, inside the window
  for (w, hh) in [(1920.0, 1080.0), (1280.0, 720.0), (640.0, 360.0)] {
    apply(&mut h, Command::Resize(vec2(w, hh), 1.0));
    for id in h.state().app.regions() {
      let Focus::Panel(id) = id else { continue };
      focus_panel(&mut h.state_mut().app, id);
      let (_, bars) = marks(&mut h);
      assert!(bars.len() == 1 && bars[0].min.x >= 0.0 && bars[0].min.y >= STRIP && bars[0].max.y <= hh, "{id:?} at {w} × {hh}: {bars:?}");
    }
  }
}

/// spec: frame.focus-drawn, frame.panel-undock
#[test]
fn a_panel_in_a_window_of_its_own_wears_the_warm_bar_there() {
  use ghl_ui::app::scene::Slot;
  let mut app = app();
  focus_panel(&mut app, PanelId::Drawer);
  app.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "undock")));
  app.focus = Focus::Panel(PanelId::Drawer);
  let (mut h, _rs) = harness_window(app, PanelId::Drawer, vec2(320.0, 600.0));
  h.run_steps(3);
  let bars: Vec<egui::Rect> = h.state().out_slots.iter().filter(|s| s.slot == Slot::Bar).map(|s| s.rect).collect();
  assert!(bars.len() == 1 && bars[0].min.x == 0.0 && bars[0].max.y == 600.0, "at the window's left edge, to its foot: {bars:?}");
  // and so one that has no plate on the board; while another window has the keyboard, none
  for id in [PanelId::Dial, PanelId::Console, PanelId::Probe, PanelId::Boards] {
    let mut a = self::app();
    a.apply(Command::Panel(PanelCmd::Open(id)));
    a.apply(Command::Panel(PanelCmd::Button(id, "undock")));
    a.focus = Focus::Panel(id);
    let (mut h, _rs) = harness_window(a, id, vec2(360.0, 420.0));
    let bars = |h: &mut egui_kittest::Harness<'static, World>| {
      h.state_mut().app.chrome_dirty = true;
      h.run_steps(3);
      h.state().out_slots.iter().filter(|s| s.slot == Slot::Bar).count()
    };
    assert_eq!(bars(&mut h), 1, "{id:?} says that its window has the keyboard");
    h.state_mut().app.focus = Focus::Universe;
    assert_eq!(bars(&mut h), 0, "{id:?} without it");
  }
}

/// What an instrument reads is read for it wherever it is drawn: in a window of its own, and minimized, for one with no head goes to its smallest
/// step and not to its head alone.
/// spec: frame.panel-undock, frame.panel-min
#[test]
fn an_instrument_with_no_head_has_its_figures_minimized_and_in_a_window_of_its_own() {
  use ghl_ui::app::scene::Slot;
  let of = |id: PanelId| match id {
    PanelId::Dial => Slot::DialRate,
    PanelId::Probe => Slot::Probe(0),
    PanelId::Frames => Slot::FrameStat(6),
    PanelId::Readout => Slot::Generation,
    id => unreachable!("{id:?}"),
  };
  for id in [PanelId::Dial, PanelId::Probe, PanelId::Frames, PanelId::Readout] {
    for button in ["min", "undock"] {
      let mut a = app();
      settle(&mut a);
      // (what else would have it read: no other instrument is there)
      for other in [PanelId::Dial, PanelId::Probe, PanelId::Frames, PanelId::Engines] {
        if other != id {
          a.apply(Command::Panel(PanelCmd::Button(other, "close")));
        }
      }
      a.apply(Command::value("view.goto", "10,10"));
      a.apply(Command::Panel(PanelCmd::Button(id, button)));
      let shown = if button == "min" { Shown::Min } else { Shown::Undocked };
      assert_eq!(a.settings.board.panel(id).shown, shown, "guard");
      settle(&mut a);
      let (mut h, _rs) = if button == "min" { harness(a) } else { harness_window(a, id, vec2(360.0, 420.0)) };
      h.run_steps(3);
      let slot = of(id);
      assert!(h.state().out_slots.iter().any(|s| s.slot == slot), "{id:?} {button}: its figure has a place");
      let (f, st) = h.state().app.frame();
      let now = h.state().app.dynamic(&f, &st).get(slot).map(str::to_string);
      assert!(now.as_ref().is_some_and(|t| t.chars().any(|c| c.is_ascii_digit())), "{id:?} {button}: and is written there: {now:?}");
    }
  }
}

/// spec: frame.background
#[test]
fn what_runs_in_the_background_is_a_line_under_the_generation_with_a_spinner_and_how_long() {
  use ghl::{Activity, EngineKind};
  use ghl_ui::{app::scene::Slot, compose::chrome::FaceId};
  let place = |hh: &egui_kittest::Harness<'static, World>, s: Slot| hh.state().out_slots.iter().find(|p| p.slot == s).map(|p| p.rect);
  for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
    // the readout has the line, at its plate's foot under the state line, with the spinner
    // before it; the strip leaves it to the readout
    let (mut hh, _rs) = harness(app_sized(w, h));
    hh.run_steps(3);
    let readout = hh.state().app.layout.panel(PanelId::Readout).map(|p| p.rect).expect("the readout open");
    let line = place(&hh, Slot::Background).unwrap_or_else(|| panic!("the readout at {w} points has the line"));
    let spin = place(&hh, Slot::Spin).expect("and its spinner");
    assert!(readout.expand(0.5).contains_rect(line) && readout.contains_rect(spin), "in the readout {readout:?}: {line:?}, {spin:?}");
    assert!(spin.max.x <= line.min.x && (spin.center().y - line.center().y).abs() < 4.0, "the spinner before the words, on their line: {spin:?}, {line:?}");
    assert_eq!((spin.width(), spin.height()), (9.0, 9.0), "a spinner of 9, the kit's");
    assert!(!hh.state().app.layout.strip.background, "the strip leaves the line to the readout at {w} points");
    let adv = hh.state().faces[FaceId::Cap as usize].glyph('0').expect("the digits in the atlas").advance;
    assert!(line.width() / adv >= 38.0, "room for 38 signs: {} points of {adv}", line.width());
    assert!(hh.query_by_label("What the engines are doing in the background").is_some(), "named for a screen reader, with its tooltip");
    // the readout closed, the strip has it, where there is room after the menus and the tools
    hh.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Readout, "close")));
    hh.run_steps(3);
    assert_eq!(hh.state().app.layout.panel(PanelId::Readout).map(|p| p.shown), Some(Shown::Closed));
    let line = place(&hh, Slot::Background).unwrap_or_else(|| panic!("the strip at {w} points has the line while the readout is closed"));
    let spin = place(&hh, Slot::Spin).expect("and its spinner");
    assert!(line.max.y <= ghl_ui::layout::STRIP && spin.max.y <= ghl_ui::layout::STRIP && spin.max.x <= line.min.x, "a line of its own in the strip: {line:?}, {spin:?}");
    let adv = hh.state().faces[FaceId::VisBodyNum as usize].glyph('0').expect("the digits in the atlas").advance;
    assert!(line.width() / adv >= 38.0, "room for 38 signs: {} points of {adv}", line.width());
    let a = &hh.state().app;
    let (f, st) = a.frame();
    let shown = a.dynamic(&f, &st).get(Slot::Background).map(str::to_string);
    if a.layout.strip.file_name {
      assert_eq!(shown, None, "at {w} points the name has its own place, and the line is empty while nothing runs");
    } else {
      assert_eq!(shown.as_deref(), Some(a.doc.name.as_str()), "at {w} points the line shows the file's name while nothing runs");
    }
  }
  let mut app = app();
  let mut st = app.session.status();
  st.background.clear();
  app.note_background(&st, 100.0);
  assert_eq!(app.background_words(&st), None, "nothing runs: the line is empty");
  // how long a work has run is the app's time since it was first noted
  let since = Instant::now();
  let note = |app: &mut ghl_ui::app::App, st: &ghl::live::Status| {
    app.note_background(st, 100.0);
    app.note_background(st, 112.0);
  };
  st.gpu = ghl::live::GpuState::Compiling;
  st.background = vec![Activity::Growing { urgency: 0.2 }, Activity::CompilingKernels { since, gates: Some(12_345) }];
  note(&mut app, &st);
  let line = app.background_words(&st).expect("a line while the kernels compile");
  assert_eq!(line, "compiling GPU kernels · 12 s", "what, and how long");
  // and the readout's state line says how large the network being compiled is
  assert_eq!(app.gpu_words(&st).as_deref(), Some("GPU kernels compiling (12,345 gates)"));
  st.background = vec![Activity::CompilingKernels { since, gates: None }];
  assert_eq!(app.gpu_words(&st).as_deref(), Some("GPU kernels compiling"), "a rule of no network: no gates to count");
  // (the memo's work takes its turns between strides: it goes on while the universe runs)
  st.running = true;
  st.background = vec![Activity::Growing { urgency: 0.2 }];
  assert_eq!(app.background_words(&st), None, "the memo's tables grown ahead of need say nothing");
  st.background = vec![Activity::Growing { urgency: 0.75 }];
  assert!(app.background_words(&st).is_some_and(|l| l.ends_with("growing the memo's tables · 75 %")));
  st.background = vec![Activity::Racing { since, stayed_with: EngineKind::Host, challengers: vec![EngineKind::GpuSharedTile] }, Activity::Reclaiming { since, turns: 3 }];
  app.note_background(&ghl::live::Status { background: Vec::new(), ..st.clone() }, 99.0);
  note(&mut app, &st);
  assert!(app.background_words(&st).is_some_and(|l| l.ends_with("reclaiming memory · part 3 · 12.0 s")), "what holds the generation back first");
  st.background = vec![Activity::Racing { since, stayed_with: EngineKind::Host, challengers: vec![EngineKind::GpuSharedTile] }];
  app.note_background(&ghl::live::Status { background: Vec::new(), ..st.clone() }, 99.0);
  note(&mut app, &st);
  assert!(app.background_words(&st).is_some_and(|l| l.ends_with("racing shared-tile kernel · 12 s")));
  st.background = vec![Activity::Racing { since, stayed_with: EngineKind::Host, challengers: vec![EngineKind::GpuSharedTile, EngineKind::GpuMemo] }];
  assert!(app.background_words(&st).is_some_and(|l| l.ends_with("racing 2 engines · 12 s")));
  // every line fits its place: 38 signs of the numbers' face
  for a in [
    Activity::CompilingKernels { since, gates: Some(123_456) },
    Activity::CatchingUp { since },
    Activity::Reclaiming { since, turns: 12 },
    Activity::Racing { since, stayed_with: EngineKind::Host, challengers: vec![EngineKind::GpuMemoHost] },
    Activity::Growing { urgency: 1.0 },
  ] {
    st.background = vec![a];
    let l = app.background_words(&st).expect("a line");
    assert!(l.chars().count() <= 38, "{l:?} is longer than its place");
  }
  // the spinner, the renderer's while work runs, turns a quarter an eighth of a second
  let (f, _) = app.frame();
  let quarter = |app: &ghl_ui::app::App, st: &ghl::live::Status| app.dynamic(&f, st).get(ghl_ui::app::scene::Slot::Spin).map(str::to_string);
  let first = quarter(&app, &st).expect("a spinner while work runs");
  app.note_background(&st, 112.125);
  assert_ne!(quarter(&app, &st), Some(first), "a quarter turn later");
  st.background.clear();
  assert_eq!(quarter(&app, &st), None, "and none while nothing runs");
}

/// Only strides decide a race. Where the run stops with one on, it is given up, and its line goes with it: at once
/// where a person paused, in a moment where the steps asked for ended so, while the window goes on asking the
/// universe for what its visuals show.
///
/// spec: frame.background
#[test]
fn a_race_that_is_on_where_the_run_stops_is_gone_from_the_line_in_a_moment() {
  let racing = |a: &ghl_ui::app::App| a.session.status().background.iter().any(|b| matches!(b, ghl::Activity::Racing { .. }));
  let line = |a: &ghl_ui::app::App| a.background_words(&a.session.status()).filter(|w| w.contains("racing"));
  let mut a = vis::squares(&[ghl_ui::vis::VisId::Word]);
  // strides of a command's own, until one of them leaves a race on
  let at = a.session.with(|u| {
    let t = Instant::now();
    while !u.chasing() {
      assert!(t.elapsed() < Duration::from_secs(20), "guard: no race began");
      u.race_soon();
      u.advance(256);
    }
    u.generation()
  });
  // (asked of the universe itself: the status is renewed a moment after a command)
  let t = Instant::now();
  while a.session.read(|u| u.chasing()) || racing(&a) {
    assert!(t.elapsed() < Duration::from_secs(5), "five seconds later: {:?}", line(&a));
    a.tick(a.now + 0.02);
    std::thread::sleep(Duration::from_millis(20));
  }
  // (the pointer over the cells: a word fetched at every move)
  let mut x = 540;
  for _ in 0..40 {
    x += 1;
    a.cursor = Some((x, 300));
    a.tick(a.now + 0.02);
    assert_eq!(line(&a), None);
  }
  assert_eq!((a.session.status().running, a.session.with(|u| (u.generation(), u.chasing()))), (false, (at, false)), "the universe stands where it was");
  // and a run paused in the middle of one
  a.apply(Command::act("run.max"));
  if !a.session.status().running {
    a.apply(Command::act("run.play"));
  }
  wait(&mut a, Duration::from_secs(60), |a, _| racing(a)).expect("guard: a race of the run");
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(30), |a, _| !a.session.status().running && !racing(a)).unwrap_or_else(|| panic!("paused: {:?}", line(&a)));
  assert_eq!(line(&a), None);
}

/// What moves by itself is the renderer's, written at every frame; egui builds the chrome where a word of it changes.
/// (The dial's scene once held its rate as text, for the room it takes, and every digit of it had the chrome built:
/// a hundred times a second, a whole core, with nobody at the keys.)
///
/// spec: probe.dial
/// spec: vis.cost
#[test]
fn a_run_nobody_touches_has_the_chrome_built_only_where_its_words_change() {
  use ghl_ui::{app::scene::dial_figure, vis::VisId};
  let mut a = app_shipped(1920.0, 1080.0);
  for v in [VisId::Word, VisId::Network, VisId::Strips, VisId::Tiles, VisId::Selection, VisId::Holder] {
    a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(v))));
  }
  assert!(a.layout.panel(PanelId::Dial).is_some_and(|p| p.shown == Shown::Open), "guard: the dial is on the board as shipped");
  hold(&mut a, ghl::EngineKind::HostCells);
  a.apply(Command::act("run.max"));
  if !a.session.status().running {
    a.apply(Command::act("run.play"));
  }
  let (t0, base) = (Instant::now(), a.now);
  let (mut builds, mut ticks, mut rates) = (0, 0, std::collections::HashSet::new());
  while t0.elapsed() < Duration::from_secs(5) {
    a.tick(base + t0.elapsed().as_secs_f64());
    // (the first two seconds: the panels opened, the first rates had)
    if t0.elapsed() > Duration::from_secs(2) {
      ticks += 1;
      builds += a.chrome_dirty as u32;
      rates.insert(dial_figure(a.session.status().rate));
    }
    a.chrome_dirty = false;
    std::thread::sleep(Duration::from_millis(5));
  }
  assert!(ticks > 60 && rates.len() > 8, "guard: {ticks} ticks, {} rates", rates.len());
  assert!(builds <= 9, "{builds} builds in three seconds, for {} rates", rates.len());
  // and egui asks for none of its own accord
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  for _ in 0..5 {
    h.step();
    assert!(!h.ctx.has_requested_repaint(), "{:?}", h.ctx.repaint_causes().iter().map(|c| c.to_string()).collect::<Vec<_>>());
  }
}

/// spec: frame.status
#[test]
fn the_readouts_generation_is_the_frames_it_is_drawn_over() {
  let mut app = app();
  // (held on plain cells: raced, the run leaps to the end of the count within the test, where the readout has a sign for a figure)
  hold(&mut app, ghl::EngineKind::HostCells);
  ch(&mut app, '\\');
  press(&mut app, Key::Space);
  let (mut checked, mut seen) = (0, std::collections::HashSet::new());
  let t = Instant::now();
  while checked < 200 && t.elapsed() < Duration::from_secs(10) {
    let (f, st) = app.frame();
    seen.insert(f.generation);
    let d = app.dynamic(&f, &st);
    assert_eq!(d.get(ghl_ui::app::scene::Slot::Generation), Some(ghl_ui::app::values::group(f.generation).as_str()), "never a later one");
    assert!(d.get(ghl_ui::app::scene::Slot::TipRate).is_some() && d.get(ghl_ui::app::scene::Slot::Population).is_some());
    checked += 1;
    std::thread::sleep(Duration::from_millis(2));
  }
  assert!(checked >= 200 && seen.len() >= 20, "guard: {checked} looks at {} generations", seen.len());
}

/// spec: run.form
#[test]
fn the_readout_says_how_the_cpu_and_the_gpu_compute_the_rule() {
  // the default preset, Hutton32b: what the readout says is what the running universe's rule says it runs on each
  // platform
  let app = app();
  let f = app.session.with(|u| u.rule().forms());
  let words = |f: ghl::rule::Form| match f {
    ghl::rule::Form::Network { gates } => format!("network, {} gates", ghl_ui::app::values::group(gates as u64)),
    ghl::rule::Form::Lut => "LUT".to_string(),
    ghl::rule::Form::RuleTree => "rule tree".to_string(),
  };
  let says = |a: &ghl_ui::app::App| {
    let of = |k: &str| a.readings(ghl_ui::app::readings::Whose::Run).into_iter().find(|r| r.name == k).expect("a reading").value;
    [of("Rule"), of("CPU"), of("GPU")]
  };
  assert_eq!(says(&app), ["Hutton32b, 32 states".to_string(), words(f.cpu), words(f.gpu)]);
  assert!(matches!(f.cpu, ghl::rule::Form::Network { gates: 317 }) || matches!(f.gpu, ghl::rule::Form::Network { gates: 317 }), "Hutton32b's network, 317 gates, runs somewhere");
  // a rule table ghl embeds no network for: its LUT, on both platforms
  let table = "@RULE FormTable\n@TABLE\nn_states:2\nneighborhood:vonNeumann\nsymmetries:rotate4\n100000\n";
  scratch("FormTable.rule", table.as_bytes());
  let lut = app_with(scratch("form-table.rle", b"x = 2, y = 1, rule = FormTable\n2o!\n"));
  assert_eq!(lut.doc.rule.name(), "FormTable");
  assert_eq!(says(&lut), ["FormTable, 2 states", "LUT", "LUT"]);
  // a choice the configuration forces, the network on neither platform: the readout follows it, and ghl says why
  let off = ghl::rule::Platforms { cpu: false, gpu: false };
  let forced = ghl_ui::app::App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), engines: ghl::Config { network_on: Some(off), ..ghl::Config::cpu() }, settings: settings(), ..Default::default() });
  let ff = forced.session.with(|u| u.rule().forms());
  assert!(!matches!(ff.cpu, ghl::rule::Form::Network { .. }) && !matches!(ff.gpu, ghl::rule::Form::Network { .. }), "{ff:?}");
  assert_eq!(ff.cpu_reason, Some("set by the configuration (Config::network_on)"));
  assert_eq!(says(&forced), ["Hutton32b, 32 states".to_string(), words(ff.cpu), words(ff.gpu)]);
  // and the readout has a row for it at its largest
  let (mut h, _rs) = harness(app);
  assert!(!has(&h, "CPU"), "not at the readout's step of the pattern");
  apply(&mut h, Command::Panel(PanelCmd::Button(PanelId::Readout, "max")));
  h.run_steps(2);
  assert!(has(&h, "CPU") && has(&h, "GPU"), "at its largest");
}

/// spec: frame.refusal
#[test]
fn a_refusal_is_one_sentence_of_three_parts_until_replaced() {
  for r in Refusal::examples() {
    assert!(!r.asked().is_empty() && !r.stopped().is_empty() && !r.next().is_empty(), "{r:?}: no empty part");
  }
  let mut glider = app_with(scratch("refusal-glider.rle", GLIDER.as_bytes()));
  ch(&mut glider, 't');
  let text = glider.message.as_ref().unwrap().text();
  assert_eq!(text, "Not stepped by a tick: the pattern has no tick. Set it with Set the pattern's tick, in the palette (Ctrl+K).");
  ch(&mut glider, '.');
  assert!(matches!(glider.message, Some(Message::Refusal(_))), "it stays until dismissed or replaced");
  let (mut h, rs) = harness(glider);
  assert!(has(&h, &text), "a test reads it as text");
  snapshot(&mut h, &rs, "refusal");
}

/// spec: frame.small
#[test]
fn at_640_by_360_the_universe_strip_and_readout_are_whole() {
  let app = app_sized(640.0, 360.0);
  let l = &app.layout;
  assert!(l.small && l.strip.menu_button, "the menu's button");
  let r = l.panel(PanelId::Readout).unwrap();
  assert_eq!(r.shown, Shown::Open);
  assert!(r.rect.max.x <= 640.0 && r.rect.max.y <= 360.0, "the readout whole: {:?}", r.rect);
  assert!(l.panels.iter().filter(|b| b.id != PanelId::Readout).all(|b| b.shown == Shown::Closed), "every other panel closed to its lamp");
  let (mut h, rs) = harness(app);
  snapshot(&mut h, &rs, "small_640x360");
  assert!(has(&h, "Menus") && has(&h, "Find a command"), "the menu's button and the palette's field");
}

/// spec: frame.gpu
#[test]
fn the_gpus_engines_arrive_while_the_universe_plays_on_the_host() {
  let hooks = ghl_ui::app::Hooks { session: Some(std::sync::Arc::new(|s: &ghl::live::Session| s.attach_gpu(None))), ..Default::default() };
  let mut app = ghl_ui::app::App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec2(1280.0, 720.0), hooks, settings: settings(), ..Default::default() });
  press(&mut app, Key::Space);
  let f = wait(&mut app, Duration::from_secs(30), |_, f| f.generation > 0).expect("plays on the host from the first frame");
  assert!(f.generation > 0);
  let compiling = app.readout_words().extras.iter().any(|e| e.contains("compiling"));
  let ready = wait(&mut app, Duration::from_secs(300), |a, _| !matches!(a.session.status().gpu, ghl::live::GpuState::Compiling)).is_some();
  assert!(ready, "the kernels are ready or have failed");
  let words = app.readout_words().extras.join(" ");
  match app.session.status().gpu {
    ghl::live::GpuState::Ready { .. } => assert!(words.contains("GPU ready in"), "ready, with the seconds it took: {words}"),
    ghl::live::GpuState::Failed(_) => assert!(words.contains("no GPU:"), "a GPU that fails says why: {words}"),
    s => panic!("{s:?}"),
  }
  let _ = compiling;
}

/// spec: frame.quit
#[test]
fn a_quit_leaves_no_stride_in_flight_and_the_kernels_in_the_cache() {
  let mut app = app();
  ch(&mut app, '\\');
  press(&mut app, Key::Space);
  // (or at the end of the count, where the counter at full speed comes in about two seconds)
  wait(&mut app, Duration::from_secs(30), |a, _| a.session.status().rate > 1e3 || a.session.status().end).unwrap();
  let t = Instant::now();
  let settings = app.close();
  assert!(t.elapsed() < Duration::from_millis(500), "the session's thread is joined at once: {:?}", t.elapsed());
  assert!(!settings.recent.is_empty(), "what the next start needs is handed back");
  // the kernels: a context made twice on the same machine loads them from its cache
  let Ok(ctx) = ghl::GpuContext::new() else { return };
  let rule = ghl::Rule::named("Hutton32b").unwrap();
  let t = Instant::now();
  let _first = ghl::GpuCore::new(ctx.clone(), &rule, &ghl::Config::default());
  let first = t.elapsed().as_secs_f64();
  let _ = ctx.save_kernels();
  drop(ctx);
  let ctx = ghl::GpuContext::new().unwrap();
  let t = Instant::now();
  let _second = ghl::GpuCore::new(ctx.clone(), &rule, &ghl::Config::default());
  let secs = t.elapsed().as_secs_f64();
  let k = ctx.kernel_cache().expect("a device with a pipeline cache keeps the kernels");
  assert!(k.loaded > 0, "the next start loads the kernels from the cache");
  // the time is the library's to measure on a quiet machine (0.08 s); here other tests share the GPU
  println!("kernels: {first:.2} s for the first context, {secs:.2} s for the next, from the cache");
}

/// The strip lies on a float plate as wide as the window, as every panel does: the universe under
/// it is blurred and dimmed, never drawn over it, and the cells under its words read as a haze.
#[test]
fn the_strip_lies_on_a_plate_with_the_universe_blurred_under_it() {
  let mut app = app_default();
  // squares.rle at 8 pixels a cell: its cells under the whole window, the strip's too
  app.apply(Command::value("view.scale", "8 px"));
  let (mut h, rs) = harness(app);
  h.run_steps(3);
  prepare(&mut h, &rs);
  let img = h.render().expect("a render");
  // the strip's top rows, above its words and icons, across the window: the plate's haze, no cell
  // at its own brightness
  let row: Vec<[u8; 4]> = (0..img.width()).map(|x| img.get_pixel(x, 3).0).collect();
  let brightest = row.iter().map(|p| p[0].max(p[1]).max(p[2])).max().unwrap_or(0);
  assert!(brightest < 110, "under the strip, the cells dimmed by its plate: {brightest}");
  let (lo, hi) = row.iter().fold((255u8, 0u8), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])));
  assert!(hi > lo + 4, "and the universe blurred under it, not black: {lo}..{hi}");
  // just under the strip, the cells are as bright as a cell is
  let below: Vec<[u8; 4]> = (0..img.width()).map(|x| img.get_pixel(x, 50).0).collect();
  assert!(below.iter().any(|p| p[0].max(p[1]).max(p[2]) > 150), "guard: cells under the strip's edge, at their own brightness");
  // the strip, for the eye
  let top = image::imageops::crop_imm(&img, 0, 0, img.width(), 120).to_image();
  top.save(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("strip.png")).expect("the strip's picture");
}
