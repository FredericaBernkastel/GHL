//! Phase 3, the instruments (ui/spec.html, Overlays; Probe and instruments): each overlay over the
//! cells of the frame it came with, and each reading against the engine's own numbers.

use crate::common;

use std::{sync::Arc, time::Duration};

use common::*;
use ghl::{
  live::{Layer, Mark},
  EngineKind, Rect,
};
use ghl_ui::{
  app::{
    overlays::{BuiltOverlay, Ov},
    pages::{Section, Value},
    probe::{Cause, Presented},
    refusal::Refusal,
    scene::Slot,
    vis_memo, App, AppConfig, Command, Message, PanelCmd, SettingCmd,
  },
  compose::overlay::rects,
  keys::{Key, Mods},
  layout::{PanelId, Shown},
};

/// O and a letter: the overlay's key.
fn key(app: &mut App, c: char) {
  ch(app, 'o');
  ch(app, c);
}

/// The newest frame with the layer of `ov`, for the view the app shows.
fn frame_with(app: &mut App, ov: Ov) -> Arc<ghl::live::Frame> {
  let name = ov.layer_name();
  wait(app, Duration::from_secs(20), |_, f| f.layers.iter().any(|l| l.name == name)).unwrap_or_else(|| panic!("a frame with the layer of {ov:?}"))
}

fn layer(f: &ghl::live::Frame, ov: Ov) -> &Layer {
  f.layers.iter().find(|l| l.name == ov.layer_name()).expect("the layer")
}

/// The rectangles the renderer draws for the app's overlays over `f`, and the labels it writes.
fn drawn(app: &App, f: &ghl::live::Frame) -> (Vec<(Ov, Vec<ghl_ui::compose::overlay::Rect4>)>, Vec<String>) {
  let (w, h) = app.viewport_px();
  let placed = app.view.placed(w, h);
  let mut labels = Vec::new();
  let r = rects(f, &placed, &app.overlay_draws(), [w as u32, h as u32], &mut |t, _, _, _| labels.push(t.to_string()));
  (r, labels)
}

/// Single generations until the CPU's plain cells hold the state.
fn plain_cells(app: &mut App) {
  for _ in 0..6 {
    ch(app, '.');
    settle(app);
    if app.session.status().holder == EngineKind::HostCells {
      return;
    }
  }
  panic!("plain cells hold the state after single generations: {:?}", app.session.status().holder);
}

/// spec: overlay.bbox
#[test]
fn the_box_of_the_live_cells_is_a_rectangle_with_its_size_on_it() {
  let mut app = app_with(scratch("bbox-glider.rle", GLIDER.as_bytes()));
  assert!(!app.overlays.on(Ov::Bbox), "guard: no overlay at the start");
  key(&mut app, 'b');
  assert!(app.overlays.on(Ov::Bbox));
  let f = frame_with(&mut app, Ov::Bbox);
  let want = app.session.with(|u| u.bounding_box()).expect("a live universe");
  let l = layer(&f, Ov::Bbox);
  assert_eq!(l.marks.first().map(|m| m.rect), Some(want), "the rectangle round the live cells of the frame's generation");
  let (r, labels) = drawn(&app, &f);
  let boxed = &r.iter().find(|(o, _)| *o == Ov::Bbox).expect("drawn").1;
  assert_eq!(boxed.len(), 4, "an outline: four lines");
  assert!(labels.iter().any(|t| *t == format!("{} x {} cells", want.w, want.h)), "its width and height in cells written on it: {labels:?}");
}

/// spec: overlay.tiles
#[test]
fn the_tiles_of_plain_cells_are_outlined_and_the_stepped_ones_filled() {
  let mut app = app();
  key(&mut app, 't');
  // with the recursion holding the state, the overlay says who does (as the layer found it: the
  // session may have handed the state on between the layer and the frame's own holder)
  let f = frame_with(&mut app, Ov::Tiles);
  let legend = app.legend(Ov::Tiles, &f);
  if !legend[1].contains("tiles in view") {
    let named = [EngineKind::Host, EngineKind::GpuPlain, EngineKind::GpuSharedTile, EngineKind::GpuMemo].iter().any(|k| legend[1].contains(k.name()));
    assert!(legend[1].contains("held by") && named, "a universe the tiles do not hold says who holds it: {legend:?}");
  }
  plain_cells(&mut app);
  let g = generation(&mut app);
  let f = wait(&mut app, Duration::from_secs(10), |_, f| f.generation == g && f.layers.iter().any(|l| l.name == "cell tiles" && !l.marks.is_empty())).expect("tiles in view");
  let v = f.view;
  let tiles = app.session.with(move |u| u.cell_tiles(Rect::new(v.x, v.y, v.w as u64, v.h as u64)));
  let l = layer(&f, Ov::Tiles);
  assert_eq!(l.marks.len(), tiles.len(), "every 64×64 tile in view");
  for m in &l.marks {
    assert_eq!((m.rect.w, m.rect.h), (64, 64));
  }
  let (r, _) = drawn(&app, &f);
  let t = &r.iter().find(|(o, _)| *o == Ov::Tiles).expect("drawn").1;
  let stepped = l.marks.iter().filter(|m| matches!(m.kind, 1 | 2)).count();
  assert!(stepped > 0, "the last generation stepped some tiles");
  // a stepped tile is filled, every tile outlined; in the overlay's colour
  assert!(t.len() >= l.marks.len() * 4 + stepped, "{} rectangles for {} tiles, {stepped} stepped", t.len(), l.marks.len());
  assert!(t.iter().all(|q| (q.rgba[0] - 0xE6 as f32 / 255.0).abs() < 0.01), "in the tiles' orange");
}

/// A kind of the tiles' marks as the main window's drawing has it: how much of the engine's colour covers what is under it, and its
/// first mark's rectangle, in pixels from the corner of its tile (of its strip, down): left, top, right, bottom; an outline's is the
/// line's outer edge.
#[derive(Debug)]
struct DrawnMark {
  cover: f32,
  at: [f32; 4],
  line: bool,
}

/// The drawing's marks of the tiles, in its order: held tiles' outlines, the strips stepped, stepped tiles' outlines, the strips that
/// changed. (Its cell 0, 0 is at pixel 320, 100, three pixels a cell: a tile is 192 a side, a strip 12 high.)
fn drawn_marks() -> Vec<DrawnMark> {
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("the specification");
  let (_, universe) = spec.split_once(r#"<div class="uni">"#).expect("the drawing's universe");
  let (before, overlay) = universe.split_once(r#"<path class="o-line""#).expect("its overlay of the tiles");
  assert!(before.contains(r#"<img class="cells""#), "guard: the drawing has its tiles' marks over the live cells");
  let (overlay, _) = overlay.split_once("</svg>").expect("the overlay's end");
  let path = |p: &str| {
    let line = p.starts_with(r#" class="o-line""#) || p.starts_with(" style");
    let cover = p.split_once("opacity:").map_or(1.0, |(_, v)| v.split('"').next().and_then(|v| v.parse().ok()).expect("its cover"));
    let (_, d) = p.split_once(r#" d="M"#).expect("its marks");
    let v: Vec<f32> = d.split(['h', 'v', ',']).take(4).map(|n| n.parse().expect("a number of its first mark")).collect();
    let (x, y) = ((v[0] - 320.0).rem_euclid(192.0), (v[1] - 100.0).rem_euclid(if line { 192.0 } else { 12.0 }));
    // (a line of one pixel lies half on either side of its path)
    let half = if line { 0.5 } else { 0.0 };
    DrawnMark { cover, at: [x - half, y - half, x + v[2] + half, y + v[3] + half], line }
  };
  overlay.split("<path").map(path).collect()
}

/// The program's overlay against the drawing, pixel by pixel: every tile's marks at the drawing's strength and place, over the live
/// cells as over the ground, and nothing else.
/// spec: overlay.tiles
#[test]
fn the_tiles_marks_are_the_main_windows_drawings_in_strength_and_place_over_the_cells() {
  let drawn = drawn_marks();
  let [held, strip, stepped, changed] = &drawn[..] else { panic!("four kinds of marks: {drawn:?}") };
  assert_eq!([held, strip, stepped, changed].map(|m| (m.cover, m.line)), [(0.22, true), (0.085, false), (0.55, true), (1.0, false)], "guard: the drawing's marks as the specification says them");
  let mut app = app();
  // (the program's own mark, a dot at a tile of the next generation's list, left out: the drawing has none; and the focus on a
  // panel, or the universe's reticle would lie over the marks)
  app.settings.overlays.style_mut(Ov::Tiles).marks = false;
  app.focus = ghl_ui::app::Focus::Panel(PanelId::Readout);
  key(&mut app, 't');
  plain_cells(&mut app);
  app.view = ghl_ui::app::ViewState::centred(95, 98, ghl_ui::app::Scale::Px(3));
  app.send_view();
  let g = generation(&mut app);
  let want = app.placed().view;
  let f = wait(&mut app, Duration::from_secs(10), |_, f| f.generation == g && f.view == want && f.layers.iter().any(|l| l.name == "cell tiles" && !l.marks.is_empty())).expect("tiles in view");
  let mut off = common::gpu::Offscreen::new(&app, wgpu::TextureFormat::Rgba8Unorm).with_marks();
  let on = off.render_frame(&mut app, f.clone());
  app.overlay_off(Ov::Tiles);
  let without = off.render_frame(&mut app, f.clone());
  // what the drawing would show: its marks laid over the picture without them, on its values
  let orange = ghl_ui::compose::theme::Ink::eng("tiles");
  let orange = [orange.r(), orange.g(), orange.b()].map(f32::from);
  let mut picture = without.px.clone();
  let p = app.placed();
  let mut lay = |m: &DrawnMark, x: f64, y: f64| {
    let [x0, y0, x1, y1] = [x as f32 + m.at[0], y as f32 + m.at[1], x as f32 + m.at[2], y as f32 + m.at[3]].map(|v| v as i64);
    for (j, i) in (y0..y1).flat_map(|j| (x0..x1).map(move |i| (j, i))) {
      let edge = j == y0 || j == y1 - 1 || i == x0 || i == x1 - 1;
      if (m.line && !edge) || i < 0 || j < 0 || i >= on.w as i64 || j >= on.h as i64 {
        continue;
      }
      let c = &mut picture[(j * on.w as i64 + i) as usize];
      for k in 0..3 {
        c[k] = c[k] * (1.0 - m.cover) + orange[k] * m.cover;
      }
    }
  };
  let (mut kinds, mut strips) = ([0, 0], [0, 0]);
  for m in &layer(&f, Ov::Tiles).marks {
    let (x, y) = (p.px0 + (m.rect.x - p.view.x) as f64 * 3.0, p.py0 + (m.rect.y - p.view.y) as f64 * 3.0);
    let is_stepped = matches!(m.kind, 1 | 2);
    kinds[usize::from(is_stepped)] += 1;
    lay(if is_stepped { stepped } else { held }, x, y);
    for i in (0..16).filter(|_| is_stepped) {
      if m.value >> i & 1 == 1 {
        strips[0] += 1;
        lay(strip, x, y + 12.0 * i as f64);
      }
      if m.value >> (16 + i) & 1 == 1 {
        strips[1] += 1;
        lay(changed, x, y + 12.0 * i as f64);
      }
    }
  }
  assert!(kinds[1] > 2 && strips[0] > strips[1] && strips[1] > 5, "guard: {kinds:?} tiles held and stepped, {strips:?} strips stepped and changed");
  let mut over_cells = 0;
  for (k, ((got, want), was)) in on.px.iter().zip(&picture).zip(&without.px).enumerate() {
    let (x, y) = (k as u32 % on.w, k as u32 / on.w);
    // (the rulers' ticks and numbers are over the marks)
    if x < 16 || y < 60 {
      continue;
    }
    let off = (0..3).map(|c| (got[c] - want[c]).abs()).fold(0.0, f32::max);
    assert!(off <= 1.0, "pixel {x}, {y}: {got:?}, and as drawn {want:?}, over {was:?}");
    over_cells += usize::from(got != was && was[0].max(was[1]).max(was[2]) > 100.0);
  }
  assert!(over_cells > 300, "guard: marks over live cells: {over_cells} pixels");
}

/// spec: overlay.events
#[test]
fn the_cells_the_events_evaluate_next_are_marked() {
  let ant = golly("Other-Rules/Langtons-Ant.rle");
  let mut app = app_with(ant);
  for _ in 0..4 {
    ch(&mut app, '.');
  }
  settle(&mut app);
  key(&mut app, 'e');
  let f = frame_with(&mut app, Ov::Events);
  let v = f.view;
  let want = app.session.with(move |u| u.events(Rect::new(v.x, v.y, v.w as u64, v.h as u64)));
  let l = layer(&f, Ov::Events);
  let got: Vec<(i64, i64)> = l.marks.iter().map(|m| (m.rect.x, m.rect.y)).collect();
  assert_eq!(got, want, "a mark on each cell the next generation evaluates");
  if f.holder == EngineKind::HostCells {
    assert!(!got.is_empty(), "the ant's cells are on the list");
  }
}

/// spec: overlay.events
#[test]
fn a_lamp_whose_overlay_this_universe_cannot_show_is_disabled_and_its_key_refused() {
  let disabled = |app: &App, ov: Ov| app.console_scene().lamps.into_iter().find(|l| l.ov == ov).expect("its lamp").disabled;
  // the counter's rule has a gate network: the events step no such rule
  let mut app = app();
  assert!(disabled(&app, Ov::Events).is_some_and(|w| w.contains("gate network")), "{:?}", disabled(&app, Ov::Events));
  assert!(disabled(&app, Ov::Tiles).is_none(), "its plain cells have tiles");
  key(&mut app, 'e');
  assert!(!app.overlays.on(Ov::Events), "its key is refused");
  let said = app.message.as_ref().map(|m| m.text()).unwrap_or_default();
  assert!(said.contains("gate network"), "with the lamp's words: {said}");
  // the ant's rule has none: its plain cells are stepped by events, with no tiles
  let app = app_with(golly("Other-Rules/Langtons-Ant.rle"));
  assert!(disabled(&app, Ov::Events).is_none() && disabled(&app, Ov::Tiles).is_some(), "the other way round");
}

/// spec: vis.lamps
#[test]
fn a_lamp_of_the_console_switches_its_overlay_or_its_visual_and_a_disabled_one_cannot_be_pressed() {
  use common::e2e::*;
  use egui_kittest::kittest::{NodeT, Queryable};
  let (mut h, _rs) = harness(app());
  h.run_steps(3);
  assert!(matches!(h.state().app.layout.panel(PanelId::Console).map(|p| p.shown), Some(Shown::Open)), "guard: the console is open as shipped");
  // an overlay's lamp, named for its overlay and whether it is on
  click_button(&mut h, "Tiles and strips: off");
  assert!(h.state().app.overlays.on(Ov::Tiles), "its click turned it on");
  assert!(has(&h, "Tiles and strips: on"), "and it says so");
  click_button(&mut h, "Tiles and strips: on");
  assert!(!h.state().app.overlays.on(Ov::Tiles), "and off again");
  // a visual's lamp opens its panel
  click_button(&mut h, "Word visual: off");
  assert!(h.state().app.open_visuals().contains(&ghl_ui::vis::VisId::Word), "the visual's lamp opened its panel");
  // the events have nothing to show for a rule with a gate network: a lamp that cannot be pressed
  let events = h.get_by_role_and_label(egui::Role::Button, "Events: disabled");
  assert!(events.accesskit_node().is_disabled(), "the events' lamp is disabled");
  events.click();
  h.run_steps(3);
  assert!(!h.state().app.overlays.on(Ov::Events), "and its click does nothing");
  // nor their visual
  let visual = h.get_by_role_and_label(egui::Role::Button, "Events visual: disabled");
  assert!(visual.accesskit_node().is_disabled(), "the events' visual is disabled too");
}

/// spec: overlay.nodes
#[test]
fn nodes_are_tinted_by_their_id_and_equal_content_looks_equal() {
  let mut app = app();
  // a block of the counter at a step of the recursion
  app.apply(Command::value("run.step-n", "1024"));
  settle(&mut app);
  key(&mut app, 'n');
  let f = frame_with(&mut app, Ov::Nodes);
  let l = layer(&f, Ov::Nodes);
  assert!(!l.marks.is_empty(), "the nodes of the level in view");
  let (r, _) = drawn(&app, &f);
  let drawn_nodes = &r.iter().find(|(o, _)| *o == Ov::Nodes).expect("drawn").1;
  // two marks of one ID are drawn in one tint, two of different IDs (most of the time) not
  let live: Vec<&Mark> = l.marks.iter().filter(|m| m.kind == 1).collect();
  assert!(!live.is_empty());
  for a in &live {
    for b in &live {
      let (ta, tb) = (ghl_ui::app::overlays::id_tint(a.value), ghl_ui::app::overlays::id_tint(b.value));
      if a.value == b.value {
        assert_eq!(ta, tb);
      }
    }
  }
  assert!(drawn_nodes.iter().any(|q| q.rgba[3] > 0.0));
  // while another engine holds the state, the cost is said before the overlay is on
  let mut app = common::app();
  plain_cells(&mut app);
  key(&mut app, 'n');
  // measured on a thread of its own, the window waiting for nothing; then on
  assert!(!app.overlays.on(Ov::Nodes) && app.probe.quadtree_cost.is_some(), "being measured first");
  wait(&mut app, Duration::from_secs(10), |a, _| a.overlays.on(Ov::Nodes)).expect("on once measured");
  let said = app.message.as_ref().map(|m| m.text()).unwrap_or_default();
  assert!(said.contains("ms a frame") && said.contains("holds the state"), "what it costs a frame, said as it is turned on: {said}");
}

/// spec: overlay.outcomes
#[test]
fn the_last_steps_tiles_are_marked_hit_or_computed() {
  let mut app = app();
  app.apply(Command::value("run.step-n", "4096"));
  settle(&mut app);
  key(&mut app, 'h');
  let f = frame_with(&mut app, Ov::Outcomes);
  let l = layer(&f, Ov::Outcomes);
  assert!(!l.marks.is_empty(), "what the step did, in view");
  let of = |k: u32| l.marks.iter().filter(|m| m.kind == k).count();
  let (found, computed, windows) = (of(vis_memo::FOUND), of(vis_memo::COMPUTED), of(vis_memo::WINDOW));
  assert_eq!(found + computed + windows, l.marks.len());
  let (r, _) = drawn(&app, &f);
  let q = &r.iter().find(|(o, _)| *o == Ov::Outcomes).expect("drawn").1;
  // what was found and what was computed filled, each window's middle framed (four lines): at full scale every
  // mark is drawn
  let side = l.marks.iter().map(|m| m.rect.w.min(m.rect.h)).min().unwrap() as f64 / app.view.scale.cells_per_px();
  if side >= 2.0 {
    assert_eq!(q.len(), found + computed + 4 * windows, "{found} found, {computed} computed, {windows} windows");
  }
  assert!(app.legend(Ov::Outcomes, &f)[1].contains("of the live area computed"), "{:?}", app.legend(Ov::Outcomes, &f));
}

/// spec: overlay.changed
#[test]
fn exactly_the_cells_that_changed_are_marked() {
  use common::gpu::Offscreen;
  let mut app = app_sized(320.0, 240.0);
  let mut off = Offscreen::new(&app, wgpu::TextureFormat::Rgba16Float);
  // the middle of the counter, a cell a pixel
  let b = app.session.with(|u| u.bounding_box()).expect("the counter");
  app.apply(Command::value("view.goto", &format!("{}, {}", b.x + b.w as i64 / 2, b.y + b.h as i64 / 2)));
  app.apply(Command::act("view.one"));
  settle(&mut app);
  let before = app.session.frame();
  off.render_frame(&mut app, before.clone());
  ch(&mut app, '.');
  let after = settle(&mut app);
  // the frame drawn without the overlay, and with it
  let plain = off.render_frame(&mut app, after.clone());
  key(&mut app, 'd');
  assert!(app.overlays.on(Ov::Changed));
  off.render_frame(&mut app, before.clone());
  let marked = off.render_frame(&mut app, after.clone());
  let (Some(_), ghl::live::Pixels::Cells(b), ghl::live::Pixels::Cells(a)) = (Some(()), &before.pixels, &after.pixels) else { panic!("frames of single cells") };
  let (w, h) = app.viewport_px();
  let placed = app.view.placed(w, h);
  let (mut changed, mut differ) = (0, 0);
  for j in 0..after.view.h.min(before.view.h) {
    for i in 0..after.view.w.min(before.view.w) {
      let k = (j * after.view.w + i) as usize;
      // where the renderer draws the frame's cell: its own view, against the placed one
      let (dx, dy) = ((after.view.x - placed.view.x) as f64, (after.view.y - placed.view.y) as f64);
      // (the pixel whose middle lies in the cell, as the shader finds the cell of a pixel)
      let px = (placed.px0 + (dx + i as f64) * placed.cell_px - 0.5).ceil();
      let py = (placed.py0 + (dy + j as f64) * placed.cell_px - 0.5).ceil();
      if px < 0.0 || py < 0.0 {
        continue;
      }
      let (px, py) = (px as u32, py as u32);
      if px >= 320 || py >= 240 {
        continue;
      }
      let was = b.get(k).copied();
      let is = a.get(k).copied();
      let moved = was != is;
      let d = plain.at(px, py) != marked.at(px, py);
      changed += moved as u32;
      differ += (d && moved) as u32;
      assert!(!d || moved, "a cell that did not change is not marked ({i}, {j}): {:?} {:?}, state {was:?}", plain.at(px, py), marked.at(px, py));
    }
  }
  assert!(changed > 0, "a generation of the counter changes cells");
  assert_eq!(differ, changed, "every cell that changed is marked");
}

/// spec: overlay.stack
#[test]
fn overlays_stack_in_the_lists_order_and_the_cells_keep_half_their_light() {
  let mut app = app();
  for c in ['b', 't', 'n', 'h', 'd'] {
    key(&mut app, c);
  }
  let order: Vec<Ov> = app.overlays.list.iter().map(|o| o.ov).collect();
  assert_eq!(order, vec![Ov::Bbox, Ov::Tiles, Ov::Nodes, Ov::Outcomes, Ov::Changed], "in the order they were turned on");
  let draws = app.overlay_draws();
  assert_eq!(draws.iter().map(|d| d.ov).collect::<Vec<_>>(), order, "drawn in that order");
  let sum: f32 = draws.iter().map(|d| d.fill).sum();
  assert!(sum <= 0.5 + 1e-4, "the fills together leave half of a cell's light: {sum}");
  // each with its own strength
  app.set(Section::Overlay(Ov::Tiles), 1, Value::Num(0.1));
  let t = app.overlays.list.iter().find(|o| o.ov == Ov::Tiles).unwrap().strength;
  let n = app.overlays.list.iter().find(|o| o.ov == Ov::Nodes).unwrap().strength;
  assert!((t - 0.1).abs() < 1e-4 && (n - 0.25).abs() < 1e-4, "{t} {n}");
  // drawn on top: last in the list
  app.overlay_to_top(Ov::Bbox);
  assert_eq!(app.overlays.list.last().map(|o| o.ov), Some(Ov::Bbox));
}

/// spec: overlay.sets
#[test]
fn a_set_of_overlays_comes_back_under_its_digit() {
  let mut app = app();
  key(&mut app, 't');
  key(&mut app, 'b');
  app.set(Section::Overlay(Ov::Bbox), 1, Value::Num(0.4));
  let kept = app.overlays.list.clone();
  key(&mut app, '1');
  assert!(app.message.as_ref().is_some_and(|m| m.text().contains("Kept as overlay set 1")), "an empty digit keeps the overlays shown");
  key(&mut app, '0');
  assert!(app.overlays.list.is_empty(), "O 0: no overlays");
  key(&mut app, '1');
  assert_eq!(app.overlays.list, kept, "O 1: the overlays, their order and their strengths as they were kept");
  // and the set is the person's: it is in the settings' file
  let text = app.settings.to_json();
  let back = ghl_ui::settings::Settings::from_json(&text);
  assert_eq!(back.overlays.sets[0].as_deref(), Some(&kept[..]));
}

/// spec: overlay.settings
#[test]
fn an_overlays_section_changes_how_it_draws_from_the_next_frame() {
  let mut app = app();
  key(&mut app, 't');
  // its lamp turns it off and on, and opens nothing
  app.apply(Command::Overlay(Ov::Tiles));
  assert!(!app.overlays.on(Ov::Tiles));
  app.apply(Command::Overlay(Ov::Tiles));
  assert!(app.overlays.on(Ov::Tiles) && app.settings_window.is_none(), "a lamp opens no settings");
  // its section: what it marks, the strength of its fills, its lines, its scales
  app.settings_at(Section::Overlay(Ov::Tiles));
  let page = app.page(Section::Overlay(Ov::Tiles));
  let names: Vec<&str> = page.iter().map(|s| s.name.as_str()).collect();
  for n in ["Strength of its fills", "Width of its lines", "Drawn up to"] {
    assert!(names.contains(&n), "{n} in {names:?}");
  }
  assert!(page[0].name.starts_with("Tiles and strips: "), "what it marks: {}", page[0].name);
  app.apply(Command::Setting(SettingCmd::Set(Section::Overlay(Ov::Tiles), 2, Value::Num(3.0))));
  app.apply(Command::Setting(SettingCmd::Set(Section::Overlay(Ov::Tiles), 1, Value::Num(0.4))));
  let d = app.overlay_draws().into_iter().find(|d| d.ov == Ov::Tiles).unwrap();
  assert_eq!(d.line, 3.0, "the width of its lines, in the next frame");
  assert!((d.fill - 0.4).abs() < 1e-4, "the strength of its fills");
}

/// spec: overlay.legend
#[test]
fn each_overlay_shown_says_what_its_colours_mean() {
  let mut app = app();
  for c in ['b', 'n', 'h'] {
    key(&mut app, c);
  }
  // (the visuals' own layers come with any frame)
  let shown = [Ov::Bbox, Ov::Nodes, Ov::Outcomes];
  let f = wait(&mut app, Duration::from_secs(20), |_, f| shown.iter().all(|o| f.layers.iter().any(|l| l.name == o.layer_name()))).expect("the layers");
  for o in shown {
    let l = app.legend(o, &f);
    assert!(l.len() >= 2 && !l[0].is_empty() && !l[1].is_empty(), "{o:?}: a key line and the engine's: {l:?}");
  }
  let c = app.console_scene();
  assert_eq!(c.legend.len(), 3, "a line an overlay shown");
  assert!(!c.legend_on, "as shipped the console is the drawing's: its lamps alone");
  key(&mut app, 'l');
  assert!(app.console_scene().legend_on, "O L shows the legend");
  // the engine's line is written by the renderer, beside the console
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Console)));
  let d = app.dynamic(&f, &app.session.status());
  assert!(d.get(Slot::Legend(1)).is_some_and(|t| t.contains("nodes of 32 cells a side in view")), "{:?}", d.get(Slot::Legend(1)));
}

/// spec: overlay.cost
#[test]
fn an_overlay_says_what_it_costs_and_one_too_dear_waits_for_a_pause() {
  let mut app = app();
  key(&mut app, 'n');
  let f = frame_with(&mut app, Ov::Nodes);
  app.tick(app.now + 0.01);
  let took = layer(&f, Ov::Nodes).took;
  assert!(took > Duration::ZERO, "the session times each layer");
  let c = app.overlays.cost(Ov::Nodes).expect("a cost measured");
  assert!(c.n > 0 && c.session > 0.0, "{c:?}");
  app.apply(Command::OverlayDrawn(vec![(Ov::Nodes, 0.25)]));
  assert!(app.overlays.cost(Ov::Nodes).unwrap().frames > 0.0, "and the frames' thread's time to draw it");
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Console)));
  let d = app.dynamic(&f, &app.session.status());
  let i = app.every_overlay().iter().position(|o| *o == Ov::Nodes).unwrap();
  assert!(d.get(Slot::Cost(i as u8)).is_some_and(|t| t.ends_with("ms") && t.len() <= 6), "under its lamp: {:?}", d.get(Slot::Cost(i as u8)));
  let lamp = |app: &App| app.console_scene().lamps.into_iter().find(|l| l.ov == Ov::Nodes).expect("its lamp");
  assert!(!lamp(&app).over, "within a frame's budget");
  // a cost of more than a frame: said in red, refused while playing, offered paused
  key(&mut app, 'n');
  app.overlays.cost_mut(Ov::Nodes).add(50.0, 0.0);
  app.overlays.cost_mut(Ov::Nodes).add(50.0, 0.0);
  assert!(lamp(&app).over, "past a frame's budget");
  app.apply(Command::act("run.play"));
  wait(&mut app, Duration::from_secs(30), |a, _| a.session.status().running).expect("playing");
  key(&mut app, 'n');
  assert!(!app.overlays.on(Ov::Nodes), "refused while the universe plays");
  let said = app.message.as_ref().map(|m| m.text()).unwrap_or_default();
  assert!(said.contains("ms a frame") && said.contains("paused"), "with its time: {said}");
  app.apply(Command::act("run.play"));
  wait(&mut app, Duration::from_secs(30), |a, _| !a.session.status().running).expect("paused");
  key(&mut app, 'n');
  assert!(app.overlays.on(Ov::Nodes), "offered for a paused universe");
}

/// spec: overlay.own
#[test]
fn an_overlay_of_ones_own_is_drawn_like_the_built_in_ones() {
  // a mapping made in the settings: a tile's strips onto a ramp
  let mut app = app();
  plain_cells(&mut app);
  let page = app.page(Section::Overlays);
  let make = page.iter().position(|s| s.name == "Make an overlay of one's own").expect("the button");
  app.set(Section::Overlays, make, Value::Press);
  assert_eq!(app.settings.overlays.own.len(), 1);
  assert!(app.every_overlay().contains(&Ov::Own(0)), "a lamp for it");
  app.apply(Command::Overlay(Ov::Own(0)));
  let f = frame_with(&mut app, Ov::Own(0));
  let l = layer(&f, Ov::Own(0));
  assert!(!l.marks.is_empty(), "its marks: a tile each");
  assert!(app.legend(Ov::Own(0), &f)[0].contains("a tile's strips stepped"), "a legend made from its definition");
  app.tick(app.now + 0.01);
  assert!(app.overlays.cost(Ov::Own(0)).is_some_and(|c| c.n > 0), "a measured cost");
  // a function of a build of one's own
  let built = BuiltOverlay {
    name: "Live cells per tile".into(),
    f: Arc::new(|u: &mut ghl::Universe, view: &ghl::live::View| {
      let marks = u.bounding_box().map(|b| Mark { rect: b, kind: 0, value: 1 }).into_iter().collect();
      let _ = view;
      Layer { name: String::new(), marks, text: vec!["the live cells' box, from a build".into()], ..Default::default() }
    }),
  };
  let mut app = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), engines: ghl::Config::cpu(), settings: settings(), own_overlays: vec![built], ..Default::default() });
  assert!(app.every_overlay().contains(&Ov::Built(0)));
  app.apply(Command::Overlay(Ov::Built(0)));
  let f = frame_with(&mut app, Ov::Built(0));
  assert_eq!(layer(&f, Ov::Built(0)).text, vec!["the live cells' box, from a build".to_string()]);
  let (r, _) = drawn(&app, &f);
  assert!(r.iter().any(|(o, q)| *o == Ov::Built(0) && !q.is_empty()), "drawn");
}

/// spec: frame.engines-stopped
#[test]
fn a_command_that_finds_the_thread_stopped_before_the_tick_does_says_so_and_returns() {
  let failing = BuiltOverlay {
    name: "Fails at generation 3".into(),
    f: Arc::new(|u: &mut ghl::Universe, _: &ghl::live::View| {
      assert!(u.generation() < 3, "a fault of the overlay's own, at generation {}", u.generation());
      Layer::default()
    }),
  };
  let path = scratch("stopped-early.rle", GLIDER.as_bytes());
  let mut app = App::new(AppConfig { open: Some(path), engines: ghl::Config::cpu(), settings: settings(), own_overlays: vec![failing], ..Default::default() });
  app.apply(Command::Overlay(Ov::Built(0)));
  app.apply(Command::value("run.step-n", "8"));
  // the thread stops; no tick of the app has seen it yet
  let t = std::time::Instant::now();
  while app.session.stopped().is_none() {
    assert!(t.elapsed() < Duration::from_secs(10), "the thread stops");
    std::thread::sleep(Duration::from_millis(5));
  }
  assert!(app.stopped.is_none(), "guard: the app has not been told");
  // a fit reads the universe: it finds the thread gone, says so once, and returns (it panicked)
  app.apply(Command::act("view.fit"));
  assert!(app.stopped.is_some(), "the stop is known");
  let said = app.message.as_ref().map(|m| m.text()).unwrap_or_default();
  assert!(said.starts_with("The engines stopped: the engines' thread stopped (") && said.contains("a fault of the overlay's own"), "{said}");
  // and from there on every command that waits for the thread is refused, as when a tick found it
  app.apply(Command::act("view.fit"));
  assert!(matches!(&app.message, Some(Message::Refusal(Refusal::Stopped { .. }))));
  app.tick(app.now + 0.1);
  assert!(app.long.is_none() && !app.playing);
}

/// spec: frame.engines-stopped
#[test]
fn a_session_whose_thread_stopped_is_said_and_waited_for_by_nothing() {
  // a function of one's own that fails at generation 3, on the session's thread
  let failing = BuiltOverlay {
    name: "Fails at generation 3".into(),
    f: Arc::new(|u: &mut ghl::Universe, _: &ghl::live::View| {
      assert!(u.generation() < 3, "a fault of the overlay's own, at generation {}", u.generation());
      Layer::default()
    }),
  };
  let path = scratch("stopped-glider.rle", GLIDER.as_bytes());
  let mut app = App::new(AppConfig { open: Some(path), engines: ghl::Config::cpu(), settings: settings(), own_overlays: vec![failing], ..Default::default() });
  app.apply(Command::Overlay(Ov::Built(0)));
  app.apply(Command::value("run.step-n", "8"));
  wait(&mut app, Duration::from_secs(10), |a, _| a.stopped.is_some()).expect("the stop seen");
  // said once, in the message row, with the thread's own message
  let said = app.message.as_ref().map(|m| m.text()).unwrap_or_default();
  assert!(said.starts_with("The engines stopped: the engines' thread stopped (") && said.contains("a fault of the overlay's own"), "{said}");
  assert!(said.contains("reload the pattern"), "what can be done next: {said}");
  assert!(app.long.is_none() && !app.playing, "nothing in flight");
  // a command that would wait for the thread is refused, and returns
  for c in ['.', ' '] {
    ch(&mut app, c);
    assert!(matches!(&app.message, Some(Message::Refusal(Refusal::Stopped { .. }))), "{c:?}: {:?}", app.message.as_ref().map(|m| m.text()));
  }
  app.apply(Command::act("view.fit"));
  assert!(matches!(&app.message, Some(Message::Refusal(Refusal::Stopped { .. }))));
  // the last frame stays, and the view still moves over it
  let f = app.session.frame();
  assert!(f.generation < 3);
  app.apply(Command::act("view.zoom-in"));
  // the overlay off, and the pattern again: a new session that runs
  app.apply(Command::Overlay(Ov::Built(0)));
  let epoch = app.epoch;
  app.apply(Command::act("file.reload"));
  wait(&mut app, Duration::from_secs(10), |a, _| a.stopped.is_none() && a.session.stopped().is_none() && a.epoch > epoch).expect("a new session");
  app.apply(Command::value("run.step-n", "8"));
  let f = wait(&mut app, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 8).expect("it runs again");
  assert_eq!(f.generation, 8);
}

/// What was asked of a session is answered about its universe alone: another pattern opened while
/// the answers are out has its own box, readings and engines, and is not taken for stopped because
/// the one before it was.
/// spec: frame.engines-stopped
/// spec: probe.cell
#[test]
fn answers_still_out_when_another_pattern_is_opened_are_not_taken_for_its_own() {
  let failing = BuiltOverlay {
    name: "Fails at generation 3".into(),
    f: Arc::new(|u: &mut ghl::Universe, _: &ghl::live::View| {
      assert!(u.generation() < 3, "a fault of the overlay's own, at generation {}", u.generation());
      Layer::default()
    }),
  };
  // two patterns of as many cells: nothing but their places tells one from the other
  let (first, second) = (scratch("asked-first.rle", b"x = 4, y = 4, rule = B3/S23\n2o$2o!\n"), scratch("asked-second.rle", b"x = 9, y = 9, rule = B3/S23\n7b2o$7b2o!\n"));
  for stop in [false, true] {
    let mut app = App::new(AppConfig { open: Some(first.clone()), engines: ghl::Config::cpu(), settings: settings(), own_overlays: vec![failing.clone()], ..Default::default() });
    app.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
    app.cursor = Some((0, 0));
    if stop {
      app.apply(Command::Overlay(Ov::Built(0)));
      app.apply(Command::value("run.step-n", "8"));
    }
    // the window asks at each of its frames and takes none of the answers: they come when the
    // session has ended
    app.bbox = None;
    app.probe.asked = None;
    app.tick(app.now + 1.0);
    let t = std::time::Instant::now();
    while stop && app.session.stopped().is_none() {
      assert!(t.elapsed() < Duration::from_secs(10), "it stops");
      std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!stop || app.stopped.is_none(), "guard: not seen yet");
    if stop {
      app.apply(Command::Overlay(Ov::Built(0)));
    }
    let epoch = app.epoch;
    app.apply(Command::value("file.open", second.to_str().unwrap()));
    wait(&mut app, Duration::from_secs(10), |a, _| a.epoch > epoch).expect("opened");
    run_for(&mut app, 0.5);
    assert_eq!((app.stopped.as_deref(), app.session.stopped()), (None, None), "the new session runs");
    let want = Rect { x: 7, y: 0, w: 2, h: 2 };
    let at = app.session.with(|u| u.bounding_box()).expect("live cells");
    assert_eq!((at.w, at.h), (want.w, want.h));
    assert_eq!(app.bbox.and_then(|b| b.0), Some(at), "the box is its own");
    app.cursor = Some((at.x, at.y));
    wait(&mut app, Duration::from_secs(30), |a, _| a.under_cursor == Some(((at.x, at.y), 1))).expect("its cell is read");
    wait(&mut app, Duration::from_secs(30), |a, _| a.probe.tile.as_ref().is_some_and(|t| t.live == 4)).expect("its tile is read");
    // and the engines it can be held on
    app.apply(Command::act("probe.engine"));
    wait(&mut app, Duration::from_secs(30), |a, _| a.probe.engines.is_some()).expect("its engines are read");
  }
}

/// spec: probe.cell
#[test]
fn the_cell_under_the_cursor_is_read_with_its_place_state_and_colour() {
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  let at = app.session.with(|u| u.bounding_box()).map(|b| (b.x + 3, b.y + 3)).unwrap();
  app.cursor = Some(at);
  let want = app.session.with(move |u| {
    let mut c = [0u8; 1];
    u.read_region(Rect::new(at.0, at.1, 1, 1), &mut c);
    c[0]
  });
  wait(&mut app, Duration::from_secs(30), |a, _| a.under_cursor.is_some_and(|u| u.0 == at)).expect("read");
  let lines = app.probe_lines();
  let cell = &lines.iter().find(|(k, _)| k == "Cell").expect("a cell line").1;
  let c = ghl_ui::app::palette_of(&app.doc.rule)[want as usize];
  assert!(cell.starts_with(&format!("({}, {}): state {want}", at.0, at.1)), "{cell}");
  assert!(cell.ends_with(&format!("colour #{:02X}{:02X}{:02X}", c[0], c[1], c[2])), "{cell}");
}

/// spec: probe.names
#[test]
fn a_named_state_is_called_by_its_name() {
  let rule = "@RULE NamedWire\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\n1,a,a,a,a,a,a,a,a,2\n2,a,a,a,a,a,a,a,a,3\n@NAMES\n0 empty\n1 electron head\n2 electron tail\n3 copper wire\n";
  scratch("NamedWire.rule", rule.as_bytes());
  let mut app = app_with(scratch("named.rle", b"x = 3, y = 1, rule = NamedWire\nA2C!\n"));
  assert_eq!(app.state_name(1).as_deref(), Some("electron head"));
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  let at = app.session.with(|u| u.bounding_box()).map(|b| (b.x, b.y)).unwrap();
  app.cursor = Some(at);
  wait(&mut app, Duration::from_secs(30), |a, _| a.under_cursor.is_some_and(|u| u.0 == at)).expect("read");
  let lines = app.probe_lines();
  assert!(lines[0].1.contains("(electron head)"), "in the probe: {:?}", lines[0]);
}

/// spec: probe.tile, probe.node
#[test]
fn the_tile_and_the_node_under_the_cursor_are_read_from_their_engines() {
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  // held on the recursion: the node is read only while the quadtree holds the state, and a race
  // the session starts by itself may leave it with the plain cells
  app.apply(Command::value("probe.engine", "host recursion"));
  app.apply(Command::value("run.step-n", "256"));
  settle(&mut app);
  let at = app.session.with(|u| u.bounding_box()).map(|b| (b.x + 40, b.y + 40)).unwrap();
  app.cursor = Some(at);
  wait(&mut app, Duration::from_secs(10), |a, _| a.probe.node.is_some() && a.probe.tile.is_some()).expect("the readings");
  let t = app.probe.tile.clone().unwrap();
  assert_eq!((t.x, t.y), (at.0.div_euclid(64) * 64, at.1.div_euclid(64) * 64), "the 64×64 tile's place");
  let live = app.session.with(move |u| {
    let mut c = vec![0u8; 64 * 64];
    u.read_region(Rect::new(t.x, t.y, 64, 64), &mut c);
    c.iter().filter(|&&s| s != 0).count() as u64
  });
  assert_eq!(t.live, live, "its live cells");
  let n = app.probe.node.clone().unwrap();
  let level = n.level;
  let (nx, ny) = (n.x, n.y);
  let pop = app.session.with(move |u| {
    let side = 1u64 << level;
    let mut c = vec![0u8; (side * side) as usize];
    u.read_region(Rect::new(nx, ny, side, side), &mut c);
    c.iter().filter(|&&s| s != 0).count() as u64
  });
  assert_eq!(n.population, pop as u128, "the node's population");
  assert!(n.children.iter().all(|&c| c != ghl::NONE), "its four children's IDs");
  assert!(n.memoized.is_some(), "whether its result is memoized");
  let lines = app.probe_lines();
  assert!(lines.iter().any(|(k, v)| k == "Node" && v.contains(&format!("ID {}", n.id))));
}

/// spec: probe.node
#[test]
fn reading_the_node_under_the_cursor_costs_the_run_nothing() {
  // The node is read through an observer of the quadtree. One that outlived its read kept the
  // recursion home for the rest of the session, a stride at most 2^20 generations (a movie at
  // full speed fell from 90 000 generations a second to 10 000): the counter at full speed comes
  // to the end of the count, 2^62, in about two seconds, and pinned home it would take years.
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  // held on the recursion, the engine an observer kept home (and the node is read only while the
  // quadtree holds the state)
  app.apply(Command::value("probe.engine", "host recursion"));
  app.apply(Command::value("run.step-n", "256"));
  settle(&mut app);
  let at = app.session.with(|u| u.bounding_box()).map(|b| (b.x + 40, b.y + 40)).unwrap();
  app.cursor = Some(at);
  wait(&mut app, Duration::from_secs(10), |a, _| a.probe.node.is_some()).expect("the node read");
  ch(&mut app, '\\');
  press(&mut app, Key::Space);
  wait(&mut app, Duration::from_secs(30), |a, _| a.session.status().end).unwrap_or_else(|| {
    let st = app.session.status();
    panic!("the end of the count was not reached with the readings open: at generation {} by {:?} in strides of {:?}, {:?}", st.generation, st.holder, st.stride, st.background)
  });
  wait(&mut app, Duration::from_secs(30), |a, _| a.probe.node.as_ref().is_some_and(|n| n.generation > 256)).expect("and the node read again");
}

/// spec: probe.node
#[test]
fn the_node_is_not_read_while_another_engine_holds_the_state() {
  // A look at the quadtree brings the state into it, and the plain cells or the GPU that held it
  // hold it no more: four times a second, while the panel is open.
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  app.apply(Command::value("probe.engine", "host cells"));
  app.apply(Command::value("run.step-n", "256"));
  settle(&mut app);
  plain_cells(&mut app);
  let at = app.session.with(|u| u.bounding_box()).map(|b| (b.x + 40, b.y + 40)).unwrap();
  app.cursor = Some(at);
  wait(&mut app, Duration::from_secs(10), |a, _| a.probe.tile.is_some() && a.probe.node_held_by.is_some()).expect("the readings");
  assert_eq!(app.probe.node_held_by, Some(EngineKind::HostCells), "the engine that holds the state named");
  assert!(app.probe.node.is_none(), "and no node read");
  // a few more reads, and after each the state is where it was
  for _ in 0..3 {
    ch(&mut app, '.');
    settle(&mut app);
    let g = app.session.status().generation;
    wait(&mut app, Duration::from_secs(30), |a, _| a.probe.tile.as_ref().is_some_and(|t| t.generation == g) && a.probe.job.is_none()).expect("read again");
    assert_eq!(app.session.read(|u| u.holder()), EngineKind::HostCells, "the plain cells hold the state still");
  }
  let lines = app.probe_lines();
  let node = &lines.iter().find(|(k, _)| k == "Node").expect("a node line").1;
  assert!(node.contains("host cells does"), "{node}");
}

/// spec: probe.hud, probe.memory
#[test]
fn the_runs_instruments_read_the_sessions_status() {
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Engines)));
  ch(&mut app, ' ');
  run_for(&mut app, 1.0);
  ch(&mut app, ' ');
  wait(&mut app, Duration::from_secs(30), |a, _| a.probe.memory.is_some()).expect("the engines' memory");
  let st = app.session.status();
  let v = app.instruments();
  let get = |k: &str| v.iter().find(|(n, _)| n == k).map(|x| x.1.clone()).unwrap_or_else(|| panic!("{k} in {v:?}"));
  assert_eq!(get("Generations a second"), ghl_ui::app::values::rate(st.rate));
  assert!(get("The last stride").contains("generations in"));
  assert!(get("Races").contains("held"));
  assert!(!get("Engine and holder").is_empty());
  assert!(get("The recursion's memo").contains(" of "), "bytes with the limit");
  assert!(v.iter().any(|(k, _)| k == "Reclaims"));
  let d = app.dynamic(&app.session.frame(), &st);
  assert!(d.get(Slot::Instrument(0)).is_some(), "written by the renderer at every frame");
}

/// spec: probe.frames
#[test]
fn the_frame_strips_median_99th_percentile_and_worst_are_those_of_its_frames_in_order() {
  use ghl_ui::app::probe::FrameLog;
  // (lateness of a few milliseconds, as a frame's, from a generator of its own: the same each run)
  let mut x = 0x9E37_79B9_7F4A_7C15u64;
  let mut next = move || {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    (x % 10_000) as f32 / 1000.0
  };
  for n in [1usize, 2, 3, 99, 100, 101, 777, 5000] {
    let late: Vec<f32> = (0..n).map(|_| next()).collect();
    let mut log = FrameLog::default();
    for (k, &l) in late.iter().enumerate() {
      log.push(Presented { at: k as f64 * 0.002, late_ms: l, work_ms: 0.3, held_ms: 0.0, display_ms: 1.0, generation: k as u64, cause: None });
    }
    let s = log.stats((n - 1) as f64 * 0.002, 60.0, 4.0);
    let mut v = late.clone();
    v.sort_by(f32::total_cmp);
    let at = |q: f32| v[((n - 1) as f32 * q).round() as usize];
    assert_eq!((s.frames, s.median, s.p99, s.worst), (n, at(0.5), at(0.99), v[n - 1]), "{n} frames");
    assert_eq!(s.late, late.iter().filter(|&&l| l > 4.0).count(), "{n} frames");
  }
}

/// spec: probe.frames
#[test]
fn how_many_frames_a_second_are_shown_is_told_as_it_is_whenever_it_is_asked_and_a_minute_of_them_is_kept() {
  use ghl_ui::app::probe::FrameLog;
  let frame = |at: f64| Presented { at, late_ms: 0.1, work_ms: 0.3, held_ms: 0.0, display_ms: 1.0, generation: 0, cause: None };
  for fps in [30.0, 60.0, 144.0, 240.0, 500.0, 930.0] {
    let mut log = FrameLog::default();
    let n = (3.0 * fps) as u32;
    for k in 0..=n {
      log.push(frame(k as f64 / fps));
    }
    // just after a frame, between two, and just before the next
    for late in [0.0, 0.5, 0.99] {
      let had = log.shown_rate((n as f64 + late) / fps);
      assert!((had - fps).abs() < 0.01, "{fps} a second shown, {had:.2} told {late} of a frame after the last");
    }
    // none comes any more: half of them half a second later, and none after a second
    let last = n as f64 / fps;
    assert!((log.shown_rate(last + 0.5) / fps - 0.5).abs() < 0.03, "{}", log.shown_rate(last + 0.5));
    assert_eq!(log.shown_rate(last + 1.01), 0.0);
  }
  // the longest its numbers may be of, however many frames that is
  let mut log = FrameLog::default();
  for k in 0..90_000 {
    log.push(frame(k as f64 / 1000.0));
  }
  assert_eq!(log.stats(89.999, 60.0, 4.0).frames, 60_001);
}

/// spec: probe.frames
#[test]
fn every_frames_time_is_kept_and_a_late_one_counted() {
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Frames)));
  let t0 = app.now;
  for k in 0..100 {
    let late = if k == 50 { 9.0 } else { 2.0 };
    app.apply(Command::Presented(Presented { at: t0 + k as f64 * 0.002, late_ms: late, work_ms: 0.3, held_ms: 0.0, display_ms: 1.0, generation: k, cause: None }));
  }
  app.tick(t0 + 0.2);
  let s = app.frame_stats();
  assert_eq!(s.frames, 100);
  assert_eq!(s.late, 1, "a frame more than two intervals after the one before");
  assert!((s.median - 2.0).abs() < 1e-4 && (s.worst - 9.0).abs() < 1e-4);
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  let strip = d.strip.clone().expect("the strip, a bar a frame");
  assert_eq!(strip.bars.len(), 100);
  assert!(d.get(Slot::FrameStat(4)).is_some_and(|t| t.starts_with("1 late of 100")));
  // a late frame no stride of the session's explains, by the largest part of it: the frames'
  // thread's own work and its waits for the app (the interface), the display's wait past one
  // interval, or the rest, the thread not running
  let own = |work_ms, held_ms, display_ms| Presented { at: t0 + 0.21, late_ms: 9.0, work_ms, held_ms, display_ms, generation: 101, cause: None };
  for (p, cause, ms) in
    [(own(5.0, 0.0, 1.5), Cause::Interface, 5.0), (own(0.5, 4.5, 1.5), Cause::Interface, 5.0), (own(0.5, 0.0, 8.0), Cause::Display, 6.0), (own(0.5, 0.2, 1.8), Cause::System, 6.5)]
  {
    app.apply(Command::Presented(p));
    assert_eq!(app.probe.log.frames.back().and_then(|p| p.cause), Some((cause, ms)), "{p:?}");
  }
  assert_eq!(app.probe.log.late_total, 5);
  assert_eq!(app.probe.log.causes.iter().map(|c| c.1).sum::<u64>(), 5, "every late frame has a cause");
}

/// spec: probe.race
#[test]
fn x_races_the_engines_at_the_next_long_stride() {
  let mut app = app();
  // playing at 2^8 generations a frame, until the races the session holds by itself are over
  app.apply(Command::value("run.stride", "2^8"));
  app.apply(Command::act("run.play"));
  let mut held = app.session.status().races.held;
  let mut quiet = 0;
  for _ in 0..40 {
    run_for(&mut app, 0.25);
    let now = app.session.status().races.held;
    quiet = if now == held { quiet + 1 } else { 0 };
    held = now;
    if quiet >= 6 {
      break;
    }
  }
  assert!(quiet >= 6, "guard: no race of the session's own for a second and a half");
  let before = app.session.with(|u| u.race_records(None)).last().map(|r| r.seq);
  ch(&mut app, 'x');
  // (one in the stride, with every engine: the session tries an engine beside the run now and then, key or no key)
  let raced = wait(&mut app, Duration::from_secs(30), |a, _| a.session.with(move |u| u.race_records(before)).iter().any(|r| r.duel));
  assert!(raced.is_some(), "the next stride of 64 generations or more is a race: {:?}", app.session.with(move |u| u.race_records(before)));
  // (the session says so of itself a moment after the race is over)
  wait(&mut app, Duration::from_secs(20), |a, _| a.session.status().races.held > held).unwrap_or_else(|| panic!("and counted: {held} → {}", app.session.status().races.held));
  let words = app.instruments().into_iter().find(|(k, _)| k == "Races").unwrap().1;
  assert!(words.starts_with(&format!("{} held", ghl_ui::app::values::group(app.session.status().races.held))), "and the instruments show it: {words}");
}

/// spec: probe.kernels
#[test]
fn where_the_gpus_kernels_came_from_is_read() {
  let mut app = app();
  app.apply(Command::Kernels(Some(ghl_ui::app::probe::Kernels { path: "C:/k/x.bin".into(), loaded: 2 << 20, pipelines: 12, seconds: 0.4 })));
  let v = app.instruments();
  let k = &v.iter().find(|(n, _)| n == "The GPU's kernels").expect("a line").1;
  assert!(k.contains("loaded from the cache (2.0 MB)") && k.contains("12 pipelines in 0.40 s") && k.contains("C:/k/x.bin"), "{k}");
}

/// spec: probe.copy
#[test]
fn ctrl_c_on_a_panel_of_readings_copies_the_reading_with_its_units() {
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Engines)));
  app.focus = ghl_ui::app::Focus::Panel(PanelId::Engines);
  press_mods(&mut app, Key::Char('c'), Mods::CTRL);
  let t = app.copy.clone().expect("a reading to copy");
  assert!(t.contains("Generations a second:") && t.contains("at generation"), "{t}");
  app.apply(Command::Copied);
  assert!(app.copy.is_none() && app.message.as_ref().is_some_and(|m| m.text().starts_with("Copied: ")));
  // a panel's place on the board is its own
  assert_eq!(app.settings.board.panel(PanelId::Engines).shown, Shown::Open);
}

/// spec: probe.cause
#[test]
fn a_late_frame_is_labelled_with_what_held_it() {
  use ghl::live::LongStride;
  let at = std::time::Instant::now();
  let reclaim = LongStride { seq: 1, generation: 10, wall: Duration::from_millis(30), parts: vec![(ghl::Part::Reclaim, Duration::from_millis(24))], at };
  let copy = LongStride { seq: 2, generation: 11, wall: Duration::from_millis(9), parts: vec![(ghl::Part::Copy, Duration::from_millis(7))], at };
  let plain = LongStride { seq: 3, generation: 12, wall: Duration::from_millis(12), parts: Vec::new(), at };
  assert_eq!(App::cause_of(&[&reclaim, &copy]), Some((Cause::Recursion, 24.0)), "the longest stride's longest part, with that part's time");
  assert_eq!(App::cause_of(&[&copy]), Some((Cause::Copy, 7.0)));
  assert_eq!(App::cause_of(&[&plain]), Some((Cause::Steps, 12.0)), "a stride of no such part: the engine's own steps");
  let grid = LongStride { parts: vec![(ghl::Part::GridGrowth, Duration::from_millis(15))], ..plain.clone() };
  assert_eq!(App::cause_of(&[&grid]).map(|c| c.0), Some(Cause::Grid));
  let conv = LongStride { parts: vec![(ghl::Part::Conversion, Duration::from_millis(15))], ..plain };
  assert_eq!(App::cause_of(&[&conv]).map(|c| c.0), Some(Cause::Conversion));
  // in the strip and its count of causes
  let mut app = app();
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Frames)));
  let t0 = app.now;
  app.apply(Command::Presented(Presented { at: t0, late_ms: 31.0, work_ms: 0.4, held_ms: 0.0, display_ms: 1.0, generation: 10, cause: App::cause_of(&[&reclaim]) }));
  app.tick(t0 + 0.01);
  let d = app.dynamic(&app.session.frame(), &app.session.status());
  assert!(d.get(Slot::FrameStat(5)).is_some_and(|t| t.contains("1 the recursion's own work")), "{:?}", d.get(Slot::FrameStat(5)));
  let bar = d.strip.as_ref().unwrap().bars.last().copied().unwrap();
  assert_eq!(bar.1, Some(Cause::Recursion.colour()), "the bar in its cause's colour");
  // the session reports its long strides with their parts
  app.apply(Command::value("run.step-n", "65536"));
  settle(&mut app);
  let st = app.session.status();
  assert!(st.long_strides.iter().all(|s| s.wall > Duration::ZERO), "{:?}", st.long_strides);
}

/// spec: probe.log
#[test]
fn the_engines_records_are_read_in_the_log_by_kind() {
  let mut app = app();
  assert!(app.log_lines(10).is_empty(), "guard: nothing before the log is opened");
  press_mods(&mut app, Key::Char('`'), Mods::CTRL);
  assert_eq!(app.settings.board.panel(PanelId::Log).shown, Shown::Open, "Ctrl+` opens it");
  app.tick(app.now + 1.0);
  // (the engines' records are the program's, not a session's: another test that has a log open may take these, so it
  // steps again until some come here)
  let came = (0..10).any(|_| {
    app.apply(Command::value("run.step-n", "65536"));
    settle(&mut app);
    wait(&mut app, Duration::from_secs(1), |a, _| !a.probe.log_records.is_empty()).is_some()
  });
  assert!(came, "the engines' records come into the log");
  let lines = app.log_lines(400);
  assert!(lines.iter().all(|(_, l)| l.contains(" s  ")), "each line with its time: {:?}", lines.first());
  // a kind left out is not shown
  let k = lines[0].0;
  let i = ghl_ui::app::probe::KINDS.iter().position(|x| *x == k).unwrap();
  app.set(Section::Panel(PanelId::Log), i, Value::Bool(false));
  assert!(app.log_lines(400).iter().all(|(kk, _)| *kk != k), "the filter by kind");
  // closed, the records are no longer kept
  press_mods(&mut app, Key::Char('`'), Mods::CTRL);
  app.tick(app.now + 1.0);
  assert!(!app.probe.recording);
}

/// spec: probe.pause
#[test]
fn a_races_pause_is_set_and_kept() {
  let mut app = app();
  let page = app.page(Section::Panel(PanelId::Engines));
  assert!(page[1].name.starts_with("How long a race may hold a frame"));
  let k = ghl_ui::app::probe::PAUSES.iter().position(|p| *p == Some(16.0)).unwrap();
  app.set(Section::Panel(PanelId::Engines), 1, Value::Index(k));
  settle(&mut app);
  let pause = app.session.with(|u| u.race_pause());
  assert_eq!(pause, Duration::from_millis(16), "the session's races keep to it");
  // and a new interval of the display does not undo it
  app.apply(Command::Interval(Duration::from_millis(4)));
  settle(&mut app);
  assert_eq!(app.session.with(|u| u.race_pause()), Duration::from_millis(16));
  let races = app.instruments().into_iter().find(|(k, _)| k == "Races").unwrap().1;
  assert!(races.contains("not held for the pause of 16 ms"), "{races}");
}

/// spec: probe.frames, overlay.legend
#[test]
fn the_instruments_and_overlays_as_drawn() {
  use common::e2e::*;
  let mut a = app();
  // (the engines' panel and the log read times of this machine: a picture of them would not be
  // the same twice)
  for id in [PanelId::Frames, PanelId::Probe] {
    a.apply(Command::Panel(PanelCmd::Open(id)));
  }
  // held on the recursion: a race the session starts by itself would be in the state line, or not,
  // by the machine's timing
  a.apply(Command::value("probe.engine", "host recursion"));
  a.apply(Command::value("run.step-n", "63"));
  settle(&mut a);
  // the last a quarter of a second after the others: the session counts the population at most
  // that often, and the readout's is then generation 64's
  std::thread::sleep(Duration::from_millis(300));
  ch(&mut a, '.');
  settle(&mut a);
  let st = a.session.status();
  assert_eq!((st.generation, st.population), (64, a.session.with(|u| u.population())), "generation 64 and its population");
  for c in ['b', 'n', 'h'] {
    key(&mut a, c);
  }
  let t0 = a.now;
  for k in 0..300u64 {
    let late = if k % 97 == 50 { 9.0 } else { 1.9 + (k % 7) as f32 * 0.05 };
    let cause = (late > 4.0).then_some((Cause::Recursion, 7.5));
    a.apply(Command::Presented(Presented { at: t0 + k as f64 * 0.002, late_ms: late, work_ms: 0.4, held_ms: 0.0, display_ms: 1.0, generation: k, cause }));
  }
  let at = a.session.with(|u| u.bounding_box()).map(|b| (b.x + 40, b.y + 40)).unwrap();
  a.cursor = Some(at);
  wait(&mut a, Duration::from_secs(10), |a, f| f.layers.len() >= 3 && a.probe.node.is_some()).expect("the layers and the readings");
  // the drawer's rules, read from the files' headers: the picture is the same from run to run
  wait(&mut a, Duration::from_secs(120), |a, _| a.headers_ready()).expect("the library's headers");
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "instruments_1920x1080");
}

/// spec: probe.engine
#[test]
fn the_run_is_held_on_one_engine_until_released() {
  let mut app = app();
  assert!(app.session.status().held.is_none(), "guard: the engines race at the start");
  app.apply(Command::act("probe.engine"));
  // read on a thread of their own, then listed
  wait(&mut app, Duration::from_secs(10), |a, _| a.probe.engines.is_some()).expect("the engines read");
  let rows = app.palette_rows();
  let names: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
  assert!(names.iter().any(|n| n.ends_with("host recursion")) && names.iter().any(|n| n.ends_with("host cells")), "{names:?}");
  // the GPU's engines, absent from this universe, dimmed with why
  let gpu = rows.iter().find(|r| r.label.ends_with("shared-tile kernel")).expect("the shared tile listed");
  assert!(gpu.enabled.as_ref().is_err_and(|w| !w.is_empty()), "{:?}", gpu.enabled);
  // held on the host's recursion: every stride goes to it, and the state line says so in its colour
  app.escape();
  app.apply(Command::value("probe.engine", "host recursion"));
  settle(&mut app);
  assert_eq!(app.session.status().held, Some(EngineKind::Host));
  app.apply(Command::value("run.step-n", "4096"));
  settle(&mut app);
  let st = app.session.status();
  assert_eq!(st.holder, EngineKind::Host);
  assert_eq!(st.engine, Some(EngineKind::Host), "the strides went to it");
  let w = app.readout_words();
  assert_eq!(w.held.as_ref().map(|h| h.1), Some(ghl_ui::app::scene::engine_colour(EngineKind::Host)));
  assert!(w.held.as_ref().is_some_and(|h| h.0.starts_with("held on host recursion")));
  // refused, with why: an engine the universe does not have (as the palette read them)
  app.apply(Command::value("probe.engine", "shared-tile kernel"));
  assert!(app.message.as_ref().is_some_and(|m| m.text().contains("shared-tile kernel")), "{:?}", app.message.as_ref().map(|m| m.text()));
  // released
  app.apply(Command::value("probe.engine", "release"));
  settle(&mut app);
  assert!(app.session.status().held.is_none());
  assert!(app.readout_words().held.is_none(), "the state line lets it go");
}

/// spec: probe.frames, probe.cell, probe.tile, overlay.tiles
#[test]
fn the_instruments_as_the_main_windows_drawing_has_them() {
  use common::e2e::*;
  let (mut h, rs) = harness(common::drawing::drawings_moment());
  // and the readout's line of what runs in the background, as the drawing has it: the spinner at
  // its first quarter
  // (and its frames a second: how long ago the last of them came is this machine's)
  h.state_mut().pinned = vec![(Slot::Background, "racing host recursion · 3 s".into()), (Slot::Spin, "0".into()), (Slot::DialFps, "120".into())];
  h.state_mut().scene = Some(std::sync::Arc::new(common::drawing::raced));
  snapshot(&mut h, &rs, "instruments_2560x1440");
}

/// spec: overlay.legend
#[test]
fn the_consoles_honeycomb_is_the_drawings_own() {
  // the lamps of data/hive.json, in the order and at the places the main window's drawing has
  // them (ui/tools/export_hive.py writes the file from it)
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("spec.html");
  let at = spec.find("data-item=\"vis.lamps\"").expect("the console in the drawing");
  let hive_at = spec[at..].find("class=\"k-hive\"").expect("its honeycomb") + at;
  let end = spec[hive_at..].find("</div>").expect("its end") + hive_at;
  let seg = &spec[hive_at..end];
  let mut drawn = Vec::new();
  for part in seg.split("<i class=\"k-lamp").skip(1) {
    let key = |attr: &str| part.split(attr).nth(1).and_then(|r| r.split('"').next()).map(str::to_string);
    let k = key("data-act=\"").or_else(|| key("data-item=\"")).expect("a lamp's action or item");
    let left: f32 = part.split("left:").nth(1).and_then(|r| r.split("px").next()).and_then(|v| v.parse().ok()).expect("its place");
    let top: f32 = part.split("top:").nth(1).and_then(|r| r.split("px").next()).and_then(|v| v.parse().ok()).expect("its place");
    drawn.push((k, left, top));
  }
  let h = ghl_ui::compose::kit::hive();
  let ours: Vec<(String, f32, f32)> = h.lamps.iter().map(|l| (l.key.clone(), l.x, l.y)).collect();
  assert_eq!(ours, drawn, "data/hive.json is the drawing's console: run ui/tools/export_hive.py again");
  // every overlay of the program has its lamp in it, and every lamp of an overlay is one
  for ov in Ov::BUILT_IN {
    assert!(h.lamps.iter().any(|l| Some(l.key.as_str()) == ov.action()), "{ov:?} has a lamp");
  }
  for l in h.lamps.iter().filter(|l| l.action) {
    assert!(Ov::of_action(&l.key).is_some(), "{} is an overlay of the program", l.key);
  }
}

/// spec: overlay.gpu
#[test]
fn the_gpus_grid_and_its_tiles_are_drawn_in_its_colour() {
  // a device of the test's own for the engines, as the window's is
  let rs = common::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup());
  let ctx = ghl::GpuContext::from_device(rs.device.clone(), rs.queue.clone(), rs.adapter.get_info());
  let hooks = ghl_ui::app::Hooks { session: Some(Arc::new(move |s: &ghl::live::Session| s.attach_gpu(Some(ctx.clone())))), ..Default::default() };
  let mut app = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), engines: ghl::Config::default(), settings: settings(), hooks, ..Default::default() });
  // the GPU's kernels ready, then the run held on its plain kernel
  let ready = wait(&mut app, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_)));
  assert!(ready.is_some(), "the GPU's kernels made");
  if let ghl::live::GpuState::Failed(why) = app.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return;
  }
  // with nothing of the GPU's holding the state, the overlay says so
  key(&mut app, 'g');
  let f = frame_with(&mut app, Ov::Gpu);
  if !f.holder.on_gpu() {
    assert!(app.legend(Ov::Gpu, &f)[1].contains("the GPU does not hold the state"), "{:?}", app.legend(Ov::Gpu, &f));
  }
  // (once the engines are read, as the palette lists them: a hold asked before is refused)
  let read = |a: &App| a.probe.engines.as_ref().is_some_and(|e| e.iter().any(|(k, ok)| *k == EngineKind::GpuPlain && ok.is_ok()));
  wait(&mut app, Duration::from_secs(30), |a, _| read(a)).expect("the GPU's plain kernel among the engines read");
  app.apply(Command::value("probe.engine", "plain kernel"));
  wait(&mut app, Duration::from_secs(10), |a, _| a.session.status().held == Some(EngineKind::GpuPlain)).expect("held on the plain kernel");
  app.apply(Command::value("run.step-n", "64"));
  settle(&mut app);
  assert!(app.session.status().holder.on_gpu(), "the GPU holds the state: {:?}", app.session.status().holder);
  let f = wait(&mut app, Duration::from_secs(20), |_, f| f.layers.iter().any(|l| l.name == "gpu tiles" && !l.marks.is_empty())).expect("the grid's layer");
  let l = layer(&f, Ov::Gpu);
  assert!(l.marks.iter().any(|m| m.kind == 0), "the grid's edge");
  assert!(l.marks.iter().any(|m| m.kind == 1), "the box of its live cells");
  assert!(l.text[0].contains("tiles changed in the last dispatch"), "{:?}", l.text);
  // drawn in the GPU's vermilion
  let (r, _) = drawn(&app, &f);
  let q = &r.iter().find(|(o, _)| *o == Ov::Gpu).expect("drawn").1;
  assert!(!q.is_empty() && q.iter().all(|x| (x.rgba[0] - 0xD5 as f32 / 255.0).abs() < 0.01), "in the GPU's colour");
}

/// spec: probe.circuit
#[test]
fn the_circuits_pictograms_are_the_drawings_own() {
  // every shape of each pictogram of data/circuit.json is one the main window's drawing has in
  // its dial (ui/tools/export_hive.py writes the file from what the drawing is drawn from)
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("spec.html");
  let at = spec.find("data-item=\"probe.circuit\"").expect("the circuit in the drawing");
  let dial = &spec[at.saturating_sub(60_000)..(at + 20_000).min(spec.len())];
  for name in ["host", "host-cells", "gpu-plain", "gpu-shared-tile", "gpu-memo", "race", "pin"] {
    let svg = ghl_ui::compose::kit::circuit_pictogram(name).unwrap_or_else(|| panic!("{name}'s pictogram"));
    let shapes: Vec<&str> = svg.split(" d=\"").skip(1).filter_map(|r| r.split('"').next()).collect();
    assert!(!shapes.is_empty() || svg.contains("<rect"), "{name}: shapes");
    for d in shapes {
      assert!(dial.contains(&format!("d=\"{d}\"")), "{name}'s path {d} is the drawing's: run ui/tools/export_hive.py again");
    }
    assert!(ghl_ui::compose::icons::rasterize_svg(svg, 14).is_some(), "{name} rasterizes");
  }
  for k in ghl::RACE_ENGINES {
    assert!(ghl_ui::compose::kit::circuit_pictogram(ghl_ui::compose::kit::circuit_name(k)).is_some(), "{} has its pictogram", k.name());
  }
}
