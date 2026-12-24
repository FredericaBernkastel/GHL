//! A gate picked, marked over the viewport where it gives a one (ui/spec.html, Visuals: the rule as a
//! circuit; `visrule.gate`), and the rule's network as the main window's drawing has it
//! (`visrule.drawn`).

use crate::common::{self, faults};

use std::time::Duration;

use common::{e2e::*, gpu::*, vis::*, *};
use egui::{pos2, vec2, Rect};
use ghl_ui::{
  app::{
    view::{Scale, ViewState},
    visuals::Fetch,
    App, Command, Focus, PanelCmd,
  },
  board::PanelId,
  compose::{
    gate::{GateMask, FILL, LINE, LINED, OLDER, WITHIN},
    vis::{self, marks::Thing},
  },
  keys::Key,
  vis::{shown_step, ViewData, VisId, WordData, CIRCUIT, DRAWN},
};

fn mask(a: &App) -> Option<GateMask> {
  a.gate_mask()
}

fn view(m: &GateMask) -> &ViewData {
  m.view().expect("the cells counted")
}

/// Wait until the gate's cells are marked, of the generation the frame shows.
fn marked(a: &mut App) -> GateMask {
  wait(a, Duration::from_secs(20), |a, _| mask(a).is_some_and(|m| m.strength == 1.0)).expect("the gate's cells marked");
  mask(a).unwrap()
}

/// The place of a gate's own mark in Network.
fn gate_at(h: &mut H, g: usize) -> egui::Pos2 {
  let d = drawn(&h.state().app, VisId::Network).expect("Network");
  with_pen(h, |pen| {
    pen.ask_beside(8192);
    vis::draw_body(pen, &d);
    let of = |m: &vis::marks::Mark| m.thing == Some(Thing::Gate(g)) && matches!(m.framed, vis::marks::Framed::Box) && m.rect.width() < 12.0;
    pen.answers().into_iter().find(|m| of(m)).unwrap_or_else(|| panic!("gate {g} drawn")).rect.center()
  })
}

/// A gate some levels in that is one for some of the word's cells and not for all.
fn a_gate(a: &App) -> usize {
  let g = a.visuals.got.get(&Fetch::Word).expect("the word");
  let d = g.data.downcast_ref::<WordData>().unwrap();
  let n = d.net.as_ref().unwrap();
  (n.n_in..n.names.len()).filter(|&s| n.level[s] >= 4 && (6..20).contains(&d.trace[s].count_ones())).max_by_key(|&s| (d.trace[s].count_ones(), s)).expect("such a gate")
}

/// spec: visrule.gate
/// spec: vis.cross
#[test]
fn a_gate_picked_is_marked_over_the_cells_it_is_one_for_at_the_frames_generation() {
  let mut a = squares(&[VisId::Network]);
  a.cursor = Some((WORD.x + 6, WORD.y));
  a.view = ViewState::centred(WORD.x + 16, WORD.y, Scale::Px(8));
  a.send_view();
  place(&mut a, VisId::Network, 40.0, 700.0, CIRCUIT);
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Network).is_some_and(|d| d.got.is_some())).expect("the word");
  let g = a_gate(&a);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(mask(&h.state().app).is_none(), "nothing picked, nothing marked");
  assert!(!h.state().app.visuals.fetching.contains(&Fetch::View), "and nothing counted for it");
  // picked by a click on it in the network: the cells in view are counted, though Gate is closed
  let at = gate_at(&mut h, g);
  click_at(&mut h, at);
  let a = &mut h.state_mut().app;
  assert_eq!(a.picks().gate, Some(g));
  let m = marked(a);
  let d = view(&m).clone();
  assert_eq!((d.gate, d.generation), (g, a.session.status().generation));
  // the word under the cursor as the network has it, cell by cell, and every word of its row as the
  // engine's own network gives it
  let trace = a.visuals.got[&Fetch::Word].data.downcast_ref::<WordData>().unwrap().trace.clone();
  let (c0, r0) = ((WORD.x - d.x) as usize, (WORD.y - d.y) as usize);
  for i in 0..32 {
    assert_eq!(d.one(c0 + i, r0), trace[g] >> i & 1 == 1, "cell {i} of the word");
  }
  // stepped by hand: until the new generation is counted the marks are those of the last, at half;
  // then they are the new one's
  a.apply(Command::act("run.step"));
  let g1 = d.generation + 1;
  wait(a, Duration::from_secs(10), |_, f| f.generation == g1).expect("stepped");
  if let Some(m) = mask(a).filter(|m| view(m).generation != g1) {
    assert_eq!(m.strength, OLDER, "of the generation before");
  }
  let m = marked(a);
  assert_eq!(view(&m).generation, g1);
  assert_ne!(view(&m).ones, d.ones, "guard: the generation changed it");
  // another gate picked: its own cells, never the first one's under its name
  let other = (0..trace.len()).rev().find(|&s| s != g && s >= view(&m).net.as_ref().unwrap().n_in && trace[s] != trace[g]).unwrap();
  let at = gate_at(&mut h, other);
  click_at(&mut h, at);
  let a = &mut h.state_mut().app;
  assert!(mask(a).is_none_or(|m| view(&m).gate == other));
  assert_eq!(view(&marked(a)).gate, other);
  // let go (Esc): no marks, and with no visual of the cells in view open nothing is counted any more
  a.focus = Focus::Universe;
  while a.picks().gate.is_some() {
    press(a, Key::Escape);
    a.tick(a.now + 0.01);
  }
  assert!(mask(a).is_none());
  a.tick(a.now + 0.01);
  assert!(!a.visuals.fetching.contains(&Fetch::View));
  // another rule: a pick of the last is none of its
  let a = &mut h.state_mut().app;
  a.pick(Thing::Gate(g));
  a.apply(Command::value("file.soup", "64 B3/S23 7"));
  run_for(a, 0.3);
  assert!(a.picks().gate.is_none() && mask(a).is_none());
}

/// spec: visrule.gate
#[test]
fn by_the_keys_a_gate_is_picked_in_network_and_in_gate_rows() {
  for v in [VisId::Network, VisId::GateRows] {
    let mut a = squares(&[v]);
    a.cursor = Some((WORD.x + 6, WORD.y));
    place(&mut a, v, 700.0, 100.0, vec2(1000.0, 560.0));
    wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).expect("its data");
    let (mut h, _rs) = harness(a);
    h.run_steps(3);
    let a = &mut h.state_mut().app;
    a.focus = Focus::Panel(vis(v));
    // the arrows to a gate, wherever they come to one (past the word's 32 cells), then Enter
    let mut on = None;
    for _ in 0..80 {
      press(a, Key::Right);
      a.tick(a.now + 0.01);
      let n_in = a.visuals.got[&Fetch::Word].data.downcast_ref::<WordData>().unwrap().net.as_ref().unwrap().n_in;
      if let Some(Thing::Gate(g)) = a.marks.read.as_ref().and_then(|r| r.mark.thing).filter(|t| matches!(t, Thing::Gate(g) if *g >= n_in)) {
        on = Some(g);
        break;
      }
    }
    let g = on.unwrap_or_else(|| panic!("{}: a gate under its cursor", v.name()));
    press(a, Key::Enter);
    assert_eq!(a.picks().gate, Some(g), "{}", v.name());
    assert_eq!(view(&marked(a)).gate, g, "{}: and marked in the viewport", v.name());
  }
}

/// How far a pixel's colour (sRGB, 0 to 255) is on the way from `from` to the warm colour.
fn toward_hot(from: [f32; 4], to: [f32; 4]) -> f32 {
  let hot = ghl_ui::compose::theme::Ink::hot();
  let hot = [hot.r(), hot.g(), hot.b()].map(|c| c as f32);
  let (mut n, mut d) = (0.0, 0.0);
  for k in 0..3 {
    n += (to[k] - from[k]) * (hot[k] - from[k]);
    d += (hot[k] - from[k]) * (hot[k] - from[k]);
  }
  n / d.max(1.0)
}

/// On black and without the lattice, whose crosses lie on empty cells (`scale.crosses`): a pixel's light is its cells' and the mark's.
fn cells_alone() -> ghl_ui::settings::Settings {
  let mut s = on_black();
  s.scale.grid = false;
  s
}

/// spec: visrule.gate
#[test]
fn each_cell_marked_is_tinted_and_framed_and_no_other_is_touched_at_every_scale() {
  // eight pixels a cell, three, one, and four cells a pixel
  for (scale, name) in [(Scale::Px(8), "8"), (Scale::Px(3), "3"), (Scale::Px(1), "1"), (Scale::Cells(2), "1/4")] {
    let mut a = App::new(ghl_ui::app::AppConfig {
      open: Some(hutton32("misc/squares.rle")),
      size: vec2(900.0, 700.0),
      engines: ghl::Config::cpu(),
      settings: cells_alone(),
      ..Default::default()
    });
    a.apply(Command::value("run.step-n", "64"));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 64).expect("stepped");
    a.clean = false;
    for p in a.layout.there().iter().map(|p| p.id).collect::<Vec<_>>() {
      a.apply(Command::Panel(PanelCmd::Button(p, "close")));
    }
    a.view = ViewState::centred(545, 300, scale);
    a.send_view();
    run_for(&mut a, 0.3);
    let mut off = Offscreen::new(&a, wgpu::TextureFormat::Rgba8Unorm);
    let bare = off.render(&mut a);
    assert!(!off.res.gate_marked());
    // an input picked: the cells to whose north a cell has plane 0 set
    a.pick(Thing::Gate(6));
    let m = marked(&mut a);
    let d = view(&m).clone();
    let with = off.render(&mut a);
    assert!(off.res.gate_marked(), "{name}");
    let p = a.placed();
    let (x0, y0, cell) = ghl_ui::compose::gate::origin(&p, d.x, d.y);
    let (mut ones, mut others) = (0, 0);
    if cell >= 1.0 {
      let marked = |i: i64, r: i64| i >= 0 && r >= 0 && (i as usize) < d.w && (r as usize) < d.h && d.one(i as usize, r as usize);
      let within = if cell >= LINED as f64 { WITHIN } else { FILL };
      for r in 0..d.h {
        for i in 0..d.w {
          // the pixel of the cell's middle (a view may stand on half a pixel)
          let (cx, cy) = (x0 + (i as f64 + 0.5) * cell - 0.01, y0 + (r as f64 + 0.5) * cell - 0.01);
          if cx < cell || cy < cell || cx >= 900.0 - cell || cy >= 700.0 - cell {
            continue;
          }
          let (b, w) = (bare.at(cx as u32, cy as u32), with.at(cx as u32, cy as u32));
          let at = format!("{name}: cell {}, {}", d.x + i as i64, d.y + r as i64);
          // the marks lie as the cells do: where a cell is empty the universe is black
          assert_eq!(b[..3] == [0.0; 3], d.cells[r * d.w + i] == 0, "{at}: {b:?} for state {}", d.cells[r * d.w + i]);
          if d.one(i, r) {
            ones += 1;
            let t = toward_hot(b, w);
            assert!((t - within).abs() < 0.03, "{at}: {t} of the way, {b:?} to {w:?}");
          } else {
            others += 1;
            assert_eq!(b, w, "{at} is not marked");
          }
          if cell >= LINED as f64 && d.one(i, r) {
            // on each of its four sides the line, where the cell there is not marked, and only there
            for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
              let (ex, ey) = (cx + dx as f64 * (cell / 2.0 - 0.5), cy + dy as f64 * (cell / 2.0 - 0.5));
              let t = toward_hot(bare.at(ex as u32, ey as u32), with.at(ex as u32, ey as u32));
              let want = if marked(i as i64 + dx, r as i64 + dy) { WITHIN } else { LINE };
              assert!((t - want).abs() < 0.05, "{at}: its side {dx}, {dy}: {t} of the way for {want}");
            }
          }
        }
      }
      assert!(ones > 50 && others > 1000, "{name}: guard: {ones} marked, {others} not");
    } else {
      // smaller than a pixel: a pixel is tinted by the share of its cells
      let n = (1.0 / cell).round() as usize;
      let mut checked = 0;
      for py in (2..698u32).step_by(3) {
        for px in (2..898u32).step_by(3) {
          let (i, r) = (((px as f64 - x0) / cell).round() as i64, ((py as f64 - y0) / cell).round() as i64);
          if i < 0 || r < 0 || i as usize + n > d.w || r as usize + n > d.h {
            continue;
          }
          let share = (0..n * n).filter(|k| d.one(i as usize + k % n, r as usize + k / n)).count() as f32 / (n * n) as f32;
          let t = toward_hot(bare.at(px, py), with.at(px, py));
          assert!((t - 0.95 * share).abs() < 0.05, "{name}: pixel {px}, {py}: {share} of its cells, tinted {t}");
          checked += (share > 0.0) as u32;
        }
      }
      assert!(checked > 30, "{name}: guard: {checked}");
    }
  }
}

/// spec: visrule.gate
#[test]
fn a_gate_that_is_one_on_empty_cells_is_marked_past_the_pattern_too() {
  let mut a = App::new(ghl_ui::app::AppConfig {
    open: Some(hutton32("misc/squares.rle")),
    size: vec2(900.0, 700.0),
    engines: ghl::Config::cpu(),
    settings: cells_alone(),
    ..Default::default()
  });
  a.apply(Command::value("run.step-n", "64"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 64 && a.bbox.is_some_and(|b| b.0.is_some())).expect("stepped");
  a.clean = false;
  for p in a.layout.there().iter().map(|p| p.id).collect::<Vec<_>>() {
    a.apply(Command::Panel(PanelCmd::Button(p, "close")));
  }
  // the pattern's upper left corner in the window's middle: past the box counted there is only the
  // empty universe
  a.view = ViewState::centred(0, 0, Scale::Px(3));
  a.send_view();
  run_for(&mut a, 0.3);
  a.pick(Thing::Gate(0));
  let net = view(&marked(&mut a)).net.clone().unwrap();
  let on = (net.n_in..net.names.len()).find(|&s| net.zero[s] & 1 == 1).expect("a gate one on empty cells");
  let off = (net.n_in..net.names.len()).find(|&s| net.zero[s] & 1 == 0).expect("and one that is not");
  let mut o = Offscreen::new(&a, wgpu::TextureFormat::Rgba8Unorm);
  for (g, wants) in [(on, true), (off, false)] {
    a.pick(Thing::Gate(g));
    wait(&mut a, Duration::from_secs(20), |a, _| mask(a).is_some_and(|m| view(&m).gate == g && m.strength == 1.0)).expect("counted");
    let m = mask(&a).unwrap();
    assert_eq!(m.outside, wants, "gate {g}");
    let d = view(&m).clone();
    let pic = o.render(&mut a);
    let (x0, y0, _) = ghl_ui::compose::gate::origin(&a.placed(), d.x, d.y);
    assert!(x0 > 40.0 && y0 > 40.0, "guard: {x0}, {y0}: the counted cells begin inside the window");
    for (px, py) in [(4, 4), (x0 as u32 - 3, 350), (450, y0 as u32 - 3), (895, 4)] {
      assert_eq!(pic.at(px, py)[0] > 20.0, wants, "gate {g} at {px}, {py}: {:?}", pic.at(px, py));
    }
  }
}

/// spec: visrule.drawn
#[test]
fn the_circuits_wires_are_at_under_half_strength_as_drawn_and_none_that_stands_is_lit() {
  let mut a = squares(&[VisId::Network]);
  a.cursor = Some((WORD.x + 6, WORD.y));
  place(&mut a, VisId::Network, 40.0, 700.0, CIRCUIT);
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Network).is_some_and(|d| d.got.is_some())).expect("the word");
  let d = drawn(&a, VisId::Network).unwrap();
  assert_eq!(d.step, DRAWN);
  let w = d.got.as_ref().unwrap().data.downcast_ref::<WordData>().unwrap().clone();
  let palette = ghl_ui::app::palette_of(&a.doc.rule);
  let hdr = vis::Light { lit: 3.0, peak: 5.0, fall: 0.1 };
  let mut pen = vis::Pen::new(&[], 1.0, [1024.0, 1024.0], None, hdr, d.got.as_ref().unwrap().at + 10.0, &palette);
  vis::draw(&mut pen, &d);
  let styles: Vec<vis::net::Style> = pen.net().expect("the network's mesh").styles().copied().collect();
  // the strengths of the main window's drawing, a path of wires a class
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("the specification");
  let drawing = &spec[spec.find("<div class=\"win k-ground\"").expect("the drawing")..];
  let drawing = &drawing[..drawing.find("<a class=\"whole-close\"").expect("its end")];
  let of: Vec<f32> = drawing.split("<path class=\"k-c-link is-on\" style=\"stroke-opacity:").skip(1).map(|t| t[..t.find(';').expect("then how thick")].parse().expect("a strength")).collect();
  assert_eq!(of.len(), 4, "guard: the drawing's classes: {of:?}");
  let mut seen = [0; 5];
  for (s, v) in w.trace.iter().enumerate() {
    // by how many of the 32 cells it is one for: none, and a class each eight
    let k = match v.count_ones() {
      0 => 0,
      n => 1 + (n as usize - 1) / 8,
    };
    seen[k] += 1;
    if k > 0 {
      let (c, light) = styles[4 * s + 1];
      assert!((c[3] - of[k - 1]).abs() < 1e-6 && c[3] < 0.5, "signal {s}, one for {}: {c:?}, drawn at {}", v.count_ones(), of[k - 1]);
      assert_eq!(light, 1.0, "signal {s}");
    }
  }
  assert!(seen.iter().all(|&n| n > 0), "guard: every class: {seen:?}");
}

/// spec: visrule.gate
#[test]
fn a_gate_in_the_viewport_as_a_picture() {
  let mut a = squares_on_cells(&[VisId::Network, VisId::Gate]);
  a.cursor = Some((WORD.x + 6, WORD.y));
  a.view = ViewState::centred(WORD.x + 16, WORD.y - 24, Scale::Px(8));
  a.send_view();
  place(&mut a, VisId::Network, 40.0, 700.0, CIRCUIT);
  place(&mut a, VisId::Gate, 1300.0, 90.0, VisId::Gate.info().steps[1]);
  wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Network).is_some_and(|d| d.got.is_some())).expect("the word");
  let g = a_gate(&a);
  a.pick(Thing::Gate(g));
  marked(&mut a);
  pin_fetches(&mut a);
  pin_squares_run(&mut a);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  snapshot(&mut h, &rs, "vis_gate_viewport");
}

/// spec: visrule.drawn
#[test]
fn the_board_ships_the_circuit_as_the_main_windows_drawing_has_it() {
  let size = vec2(2560.0, 1440.0);
  let mut a = App::new(ghl_ui::app::AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
  a.apply(Command::value("run.step-n", "20480"));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 20480).expect("the drawing's generation");
  a.cursor = Some((545, 300));
  // shipped open, at its place in the drawing, and drawn as the drawing draws it
  let p = *a.layout.panels.iter().find(|p| p.id == PanelId::Vis(VisId::Network)).expect("shipped");
  assert_eq!(p.rect, Rect::from_min_size(pos2(988.0, 1128.0), CIRCUIT));
  assert_eq!(p.vis_step(), DRAWN);
  wait(&mut a, Duration::from_secs(20), |a, _| {
    drawn(a, VisId::Network).and_then(|d| d.got).is_some_and(|g| g.data.downcast_ref::<WordData>().is_some_and(|w| (w.x0, w.y, w.generation) == (544, 300, 20480)))
  })
  .expect("the drawing's word");
  pin_fetches(&mut a);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  // its words, each where the drawing has it
  let d = drawn(&h.state().app, VisId::Network).unwrap();
  let words = with_pen(&mut h, |pen| {
    pen.words = Some(Vec::new());
    vis::draw(pen, &d);
    pen.words.take().unwrap()
  });
  let o = p.rect.min.to_vec2();
  let at = |t: &str| words.iter().find(|w| w.0.trim() == t).unwrap_or_else(|| panic!("\"{t}\" in {:?}", words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>())).1 - o;
  let near = |a: egui::Pos2, x: f32, y: f32| assert!((a.x - x).abs() < 1.0 && (a.y - y).abs() < 1.5, "{a:?} for {x}, {y}");
  let line = written(&mut h, VisId::Network, |pen, d| vis::draw(pen, d));
  for t in ["Hutton32 · 342 gates · depth 80", "lit by how many of the 32 cells give a one", "the cell, next: a row a bit-plane", "8 of 32 cells change", "generation 20,480"] {
    assert!(line.contains(t), "\"{t}\" in {line}");
  }
  near(at("and"), 540.0, 34.5);
  near(at("or"), 592.0, 34.5);
  near(at("xor"), 644.0, 34.5);
  near(at("not"), 696.0, 34.5);
  assert!((at("now").y - 23.5).abs() < 1.5 && (at("next").y - 37.5).abs() < 1.5);
  // the word's squares of nine, at the drawing's place, and the planes in squares of 4.5 from 78 down
  // to 284
  let (row, marks) = with_pen(&mut h, |pen| {
    pen.ask_beside(8192);
    vis::draw_body(pen, &d);
    (pen.word_at.expect("the word"), pen.answers())
  });
  assert_eq!(row, Rect::from_min_size(p.rect.min + vec2(868.0, 16.0), vec2(287.0, 8.0)));
  let bits: Vec<Rect> = marks.iter().filter(|m| m.rect.width() <= 4.5 && m.rect.height() == 5.0).map(|m| m.rect.translate(-o)).collect();
  let all = bits.iter().fold(Rect::NOTHING, |a, r| a.union(*r));
  assert!(all.min.x == 66.0 && all.min.y >= 78.0 && all.max.y <= 284.5 && all.max.y > 276.0 && all.max.x <= 1204.0 - 22.0, "{all:?}");
  // nothing out of its plate, no word on another, its buttons beside its head clear of them
  assert_eq!(faults::faults(&mut h, &d, "the circuit"), Vec::<String>::new());
  let right = vis::head_right(&p);
  let row = Rect::from_min_max(pos2(p.rect.min.x + 424.0, right.y), pos2(right.x, right.y + 18.0));
  for (t, at, w) in &words {
    assert!(!row.intersects(Rect::from_min_max(pos2(at.x, at.y - 7.0), pos2(at.x + w, at.y))), "\"{t}\" under its buttons");
  }
  // under the drawing's size it is the visual's own picture, and over it the next step's
  assert_eq!(shown_step(VisId::Network, 1, vec2(1203.0, 300.0)), 1);
  assert_eq!(shown_step(VisId::Network, 1, vec2(1204.0, 299.0)), 1);
  assert_eq!(shown_step(VisId::Network, 2, vec2(1300.0, 400.0)), 2);
  // locked, its padlock stands where the drawing has it, before the buttons
  let marks = vis::head_marks(&p);
  assert_eq!(marks[0].min - p.rect.min, vec2(398.0, 16.0));
}

/// spec: visrule.drawn
/// spec: vis.rules
#[test]
fn the_circuit_of_other_rules_and_of_one_without_a_network_keeps_to_its_plate() {
  for rule in ["B3/S23", "WireWorld", "JvN29", "Langtons-Loops"] {
    let mut a = App::new(ghl_ui::app::AppConfig { size: vec2(2560.0, 1440.0), engines: ghl::Config::cpu(), settings: apart(vec2(2560.0, 1440.0)), ..Default::default() });
    a.apply(Command::value("file.soup", &format!("64 {rule} 7")));
    a.cursor = Some((20, 20));
    open(&mut a, VisId::Network);
    for size in [CIRCUIT, vec2(1230.0, 300.0), vec2(1204.0, 370.0)] {
      place(&mut a, VisId::Network, 900.0, 1000.0, size);
      wait(&mut a, Duration::from_secs(20), |a, _| drawn(a, VisId::Network).is_some_and(|d| d.got.is_some())).expect("its data");
      let d = drawn(&a, VisId::Network).unwrap();
      assert_eq!(d.step, DRAWN, "{size:?}");
      let (mut h, _rs) = harness(a);
      h.run_steps(2);
      assert_eq!(faults::faults(&mut h, &d, &format!("{rule} at {size:?}")), Vec::<String>::new());
      a = h.into_state().app;
    }
  }
}
