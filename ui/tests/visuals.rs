//! Phase 4, the visuals (ui/spec.html, Visuals, in general, and the four sections after it): each
//! visual's data against the engine's own, its marks against what they stand for, and its picture
//! at every step of detail at the scene of its drawing (`ui/mock/vis`: squares.rle at generation
//! 20,480, the word at x 544, y 300).

use crate::common;

use std::time::Duration;

use common::*;
use ghl::Rect;
use ghl_ui::{
  app::{
    visuals::{word_rows, Fetch, VisDraw},
    App, AppConfig, Command, PanelCmd,
  },
  compose::vis::{Light, Pen},
  layout::{PanelId, Place, Shown, Side},
  vis::{VisId, WordData},
};

/// A visual opened from its lamp.
fn open(app: &mut App, v: VisId) {
  app.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(v))));
}

/// The visual's panel placed at `(x, y)` from the top left with `size`.
fn place(app: &mut App, v: VisId, x: f32, y: f32, size: egui::Vec2) {
  app.settings.board.panel_mut(PanelId::Vis(v)).place = Place { ax: Side::Start, ay: Side::Start, dx: x, dy: y, w: size.x, h: size.y };
  app.relayout();
}

/// The squares of the drawings at their generation, the cursor on the word they show.
fn squares(size: egui::Vec2) -> App {
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("run.step-n", "20479"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 20479).expect("the drawings' generation, but one");
  // the last a quarter of a second after the others: the session counts the population at most
  // that often, and the readout's is then the drawings' generation's
  std::thread::sleep(Duration::from_millis(300));
  a.apply(Command::act("run.step"));
  wait(&mut a, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 20480).expect("the drawings' generation");
  a.cursor = Some((545, 300));
  a
}

/// Word's data of the generation shown, the word at `(x0, y)` with `up` rows round it.
fn word_data(a: &mut App, x0: i64, y: i64, up: usize) -> WordData {
  a.session.settle();
  let g = a.session.status().generation;
  wait(a, Duration::from_secs(10), |a, _| {
    a.visuals.got.get(&Fetch::Word).is_some_and(|got| got.generation == g && got.data.downcast_ref::<WordData>().is_some_and(|d| d.x0 == x0 && d.y == y && d.up == up))
  })
  .expect("Word's data of this generation");
  a.visuals.got[&Fetch::Word].data.downcast_ref::<WordData>().cloned().expect("Word's data")
}

/// What the fetches took, pinned: the foot says it, and a picture of it is not the same twice.
fn pin(a: &mut App) {
  a.visuals.pin = Some(20e-6);
  for g in a.visuals.got.values_mut() {
    g.took = 20e-6;
    // what changed has fallen back: whether the generation before was fetched first is a matter of
    // timing, and the drawings' still frames have no flash
    g.at = -1e9;
    // data worked out beside the run: what that took, and their rate, held as well
    if g.aside.is_some() {
      g.aside = Some(20e-6);
      g.rhythm = Some(ghl_ui::app::visuals::Rhythm { every: 1.0 / 60.0, frames: 8.0 });
    }
  }
}

/// The cells of a rectangle as the engine holds them.
fn cells(a: &App, r: Rect) -> Vec<u8> {
  a.session.with(move |u| {
    let mut out = vec![0u8; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  })
}

/// spec: visrule.cells
#[test]
fn the_word_under_the_cursor_and_its_next_generation_are_the_engines() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  assert!(!a.layout.panels.iter().any(|p| p.id == PanelId::Vis(VisId::Word) && p.shown == Shown::Open), "guard: closed at the start");
  open(&mut a, VisId::Word);
  assert_eq!(a.open_visuals(), vec![VisId::Word], "its lamp opened its panel");
  let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(VisId::Word)).map(|p| p.step).unwrap();
  let up = word_rows(step);
  assert_eq!(up, 1, "opened at its picture's step: a row above and below");
  let d = word_data(&mut a, 544, 300, up);
  // now: the engine's cells, the word in the middle row
  assert_eq!(d.now, cells(&a, Rect::new(544, 299, 32, 3)), "the word and the rows beside it, as the engine holds them");
  assert_eq!(d.word(), &cells(&a, Rect::new(544, 300, 32, 1))[..]);
  // one generation on: the same cells after the engine stepped once
  assert!(d.why.is_none(), "Hutton32 has a network: {:?}", d.why);
  a.apply(Command::act("run.step"));
  a.session.settle();
  assert_eq!(d.next, cells(&a, Rect::new(544, 299, 32, 3)), "the next generation is the one the engine steps to");
  // and it follows: the data of the new generation, of the word the cursor moved to
  a.cursor = Some((610, 310));
  let d2 = word_data(&mut a, 608, 310, up);
  assert_eq!(d2.now, cells(&a, Rect::new(608, 309, 32, 3)), "the word the cursor moved to, while the universe stands");
}

/// The quads a visual draws, with no faces: its marks and its pictures, no words.
fn marks(a: &mut App, d: &VisDraw, light: Light, now: f64) -> Vec<ghl_ui::compose::vis::VQuad> {
  let pics = a.vis_pics();
  let palette = a.settings.palettes.of(&a.doc.rule);
  let mut pen = Pen::new(&[], 1.0, [1024.0, 1024.0], pics.as_deref(), light, now, &palette);
  ghl_ui::compose::vis::draw(&mut pen, d);
  pen.drawn().q
}

/// spec: visrule.cells
#[test]
fn the_words_cells_are_drawn_as_golly_draws_them_and_a_change_is_framed_and_lit() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::Word);
  let d = word_data(&mut a, 544, 300, 1);
  let draw = a.visual_draws().into_iter().find(|v| v.id == VisId::Word).expect("drawn");
  let hdr = Light { lit: 3.0, peak: 5.0, fall: 0.1 };
  let got_at = draw.got.as_ref().unwrap().at;
  let q = marks(&mut a, &draw, hdr, got_at + 0.5);
  // an icon a live cell, now and next (the legend's are of 15)
  let icons: Vec<_> = q.iter().filter(|q| q.extra[0] > 0.5 && q.rect[2] == 7.0).collect();
  let live = d.now.iter().filter(|&&s| s != 0).count() + d.next.iter().filter(|&&s| s != 0).count();
  assert_eq!(icons.len(), live, "an icon of 7 pixels for every live cell of the two blocks");
  assert!(icons.iter().all(|q| q.rect[2] == 7.0 && q.rect[3] == 7.0));
  // a cell that changes: framed in the warm colour, its next state at the peak; the word's row lit
  let hot = ghl_ui::compose::vis::rgba(ghl_ui::compose::theme::Ink::hot());
  let changes = (0..96).filter(|&i| d.now[i] != d.next[i]).count();
  assert!(changes > 0, "guard: something changes around the word");
  assert_eq!(q.iter().filter(|q| q.color == hot).count(), 4 * changes, "four sides of a frame for every cell that changes");
  let peak = icons.iter().filter(|q| q.extra[1] == 5.0).count();
  let next_changed = (0..96).filter(|&i| d.now[i] != d.next[i] && d.next[i] != 0).count();
  assert_eq!(peak, next_changed, "a cell's next state glows at the peak where it changes");
  assert!(icons.iter().any(|q| q.extra[1] == 3.0), "the word's own row is lit");
  // without HDR nothing is lit, and nothing else changes
  let sdr = marks(&mut a, &draw, Light::NONE, got_at + 0.5);
  assert_eq!(sdr.len(), q.len());
  assert!(sdr.iter().all(|q| q.extra[1] == 1.0));
}

/// spec: visrule.cells
#[test]
fn a_cell_that_changed_since_the_generation_before_flashes_and_falls_back_in_a_tenth_of_a_second() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::Word);
  word_data(&mut a, 544, 300, 1);
  a.apply(Command::act("run.step"));
  let d = word_data(&mut a, 544, 300, 1);
  let draw = a.visual_draws().into_iter().find(|v| v.id == VisId::Word).expect("drawn");
  let got = draw.got.as_ref().unwrap();
  assert!(got.before.is_some(), "the data of the generation before are kept beside the new");
  let before = got.before.as_ref().unwrap().downcast_ref::<WordData>().unwrap().clone();
  let flashed = (0..96).filter(|&i| before.now[i] != d.now[i] && d.now[i] != 0).count();
  assert!(flashed > 0, "guard: the word's cells changed in that step");
  let hdr = Light { lit: 3.0, peak: 5.0, fall: 0.1 };
  let level = |t: f64, a: &mut App| {
    let q = marks(a, &draw, hdr, got.at + t);
    // the first block's icons: the cells now
    q.iter().filter(|q| q.extra[0] > 0.5).take(d.now.iter().filter(|&&s| s != 0).count()).map(|q| q.extra[1]).fold(0.0f32, f32::max)
  };
  assert_eq!(level(0.0, &mut a), 5.0, "at the peak in the frame it changed");
  let mid = level(0.05, &mut a);
  assert!(mid > 2.9 && mid < 3.1, "half way back after half the fall: {mid}");
  // (the word's row stays lit at three times paper white: what falls back is the flash)
  assert_eq!(level(0.2, &mut a), 3.0, "back to its light after the fall");
}

/// spec: vis.live
#[test]
fn a_visuals_body_is_made_again_at_once_for_new_data_and_kept_while_nothing_it_shows_changes() {
  use common::e2e::*;
  use ghl_ui::compose::gpu::{Resources, FLASH_STEP};
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::Word);
  word_data(&mut a, 544, 300, 1);
  // (a generation on: what changed since the data before flashes)
  a.apply(Command::act("run.step"));
  let d = word_data(&mut a, 544, 300, 1);
  let was = a.visuals.got[&Fetch::Word].before.as_ref().and_then(|b| b.downcast_ref::<WordData>().map(|b| b.now.clone())).expect("the data before");
  assert_ne!(was, d.now, "guard: a cell of them changed");
  let (mut h, rs) = harness(a);
  h.run_steps(2);
  prepare(&mut h, &rs);
  let at = h.state().app.visuals.got[&Fetch::Word].at;
  let fall = live_of(&mut h).vis_light.fall;
  // the program's drawing given the frame at `t`, `change` done to the visual's data first: when
  // it last made the visual's body
  let mut made = |t: f64, change: &dyn Fn(&mut ghl_ui::app::visuals::Got)| {
    let mut live = live_of(&mut h);
    for d in live.visuals.iter_mut().filter(|d| d.id == VisId::Word) {
      change(d.got.as_mut().expect("the word's data"));
    }
    let scale = h.state().app.scale;
    let mut r = rs.renderer.write();
    let res = r.callback_resources.get_mut::<Resources>().expect("the program's drawing");
    res.visuals(&rs.device, &rs.queue, &live, scale, t, &|| 0.0);
    res.visual_made(VisId::Word)
  };
  let same = |_: &mut ghl_ui::app::visuals::Got| {};
  // (the first: made, whatever the last frame was)
  made(at - 10.0, &|g| g.generation += 1);
  // while what changed in its data still flashes: made a frame of 120 Hz at a time, kept between
  let t0 = at + 0.001;
  assert_eq!(made(t0, &same), Some(t0), "made: what changed flashes from its data's coming");
  assert_eq!(made(t0 + FLASH_STEP / 2.0, &same), Some(t0), "kept within a frame of 120 Hz");
  let t1 = t0 + FLASH_STEP + 0.001;
  assert_eq!(made(t1, &same), Some(t1), "made again a frame of 120 Hz later");
  // the flash fallen back: made once more, as it stays, and then kept
  let t2 = at + fall + 0.01;
  assert_eq!(made(t2, &same), Some(t2), "made as the flash leaves it");
  assert_eq!(made(t2 + 5.0, &same), Some(t2), "kept while nothing it shows changes");
  // what fetching took is its foot's alone: the body kept
  assert_eq!(made(t2 + 5.1, &|g| g.took *= 3.0), Some(t2), "a new cost in the foot keeps the body");
  // new data: made at once, within a frame of the last
  let t3 = t2 + 5.1 + FLASH_STEP / 4.0;
  assert_eq!(made(t3, &|g| g.generation += 1), Some(t3), "new data made at once");
}

/// A visual in which nothing flashes is drawn once for its data, not again and again while a flash would fall back: a plot
/// of nine hundred cases, whose data are new twenty times a second, was drawn at every frame of 120 Hz for a mark that
/// had not moved. One whose data have cells that changed goes on being drawn until they have fallen back.
///
/// spec: vis.live
/// spec: vis.cost
#[test]
fn a_visual_with_no_flash_in_it_is_drawn_once_for_its_data() {
  use common::e2e::*;
  use ghl_ui::compose::gpu::{Resources, FLASH_STEP};
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  let still = [VisId::XlRate, VisId::Cost, VisId::Strips];
  for v in still.into_iter().chain([VisId::Word]) {
    open(&mut a, v);
  }
  let all = |a: &ghl_ui::app::App| a.visual_draws().iter().all(|d| d.got.is_some());
  wait(&mut a, Duration::from_secs(20), |a, _| all(a)).expect("their data");
  let (mut h, rs) = harness(a);
  h.run_steps(2);
  prepare(&mut h, &rs);
  let live = live_of(&mut h);
  let (scale, fall) = (h.state().app.scale, live.vis_light.fall);
  // data that come now, and what is drawn of each at the frames of 120 Hz after it (each time later than the last, as
  // data do come: the drawing knows them by when they came and where they lie, and memory let go of is given out again)
  let mut t0 = h.state().app.now + 100.0;
  let mut frames = |v: VisId| {
    t0 += 10.0;
    let mut kept: Option<std::sync::Arc<WordData>> = None;
    let mut made = std::collections::BTreeSet::new();
    for k in 0..20 {
      let t = t0 + 0.001 + k as f64 * (FLASH_STEP + 0.0005);
      let mut live = live_of(&mut h);
      for d in &mut live.visuals {
        if let Some(g) = d.got.as_mut() {
          (g.at, g.generation) = (t0, g.generation + 1);
          // (a cell of the word's own row that lives was in another state in the data before: one that is empty now has no flash)
          if let Some(w) = g.data.downcast_ref::<WordData>() {
            let before = kept.get_or_insert_with(|| {
              let mut before = w.clone();
              let own = 32 * w.up..32 * (w.up + 1);
              let i = own.into_iter().find(|&i| w.now[i] != 0).expect("guard: a living cell in the word");
              before.now[i] ^= 1;
              std::sync::Arc::new(before)
            });
            g.before = Some(before.clone());
          }
        }
      }
      let mut r = rs.renderer.write();
      let res = r.callback_resources.get_mut::<Resources>().expect("the program's drawing");
      res.visuals(&rs.device, &rs.queue, &live, scale, t, &|| 0.0);
      made.insert(res.visual_made(v).expect("drawn").to_bits());
    }
    made.len()
  };
  assert!(20.0 * FLASH_STEP > fall, "guard: the frames outlast the fall");
  for v in still {
    assert_eq!(frames(v), 1, "{}", v.name());
  }
  let word = frames(VisId::Word);
  assert!((3..20).contains(&word), "Word, whose cells changed: {word} times, until they had fallen back");
}

/// A visual at each of its four steps at the drawings' scene, a snapshot a step (compared with its
/// drawing, `ui/mock/vis/ITEM.html`, crop by crop): the first three at their sizes at 620, 120,
/// the fourth maximized; the view away from the pattern, as the drawings' page has nothing under
/// their plates.
fn steps_as_drawn(v: VisId, name: &str, up: &dyn Fn(usize) -> usize) {
  use common::e2e::*;
  for n in 0..4 {
    let mut a = squares(egui::vec2(2560.0, 1440.0));
    open(&mut a, v);
    if n < 3 {
      place(&mut a, v, 620.0, 120.0, v.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
    let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step).unwrap();
    assert_eq!(step, n, "the panel at the step its size fits");
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    word_data(&mut a, 544, 300, up(n));
    pin(&mut a);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_{name}_step{}", n + 1));
  }
}

/// spec: visrule.rows
#[test]
fn every_signal_of_the_network_is_a_row_and_the_last_rows_are_the_next_generation() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::GateRows);
  let d = word_data(&mut a, 544, 300, 0);
  let n = d.net.clone().expect("Hutton32 has a network");
  let gates = a.session.with(|u| u.rule().network().map(|n| (n.inputs().len(), n.gates().len())).unwrap());
  assert_eq!((n.n_in, n.gates.len()), gates, "a row for every input and every gate of the engine's network");
  assert_eq!(d.trace.len(), n.n_in + n.gates.len(), "a column of 32 cells for each");
  assert_eq!(n.names[0], "c0");
  assert_eq!(n.names[n.n_in], "t0");
  // the outputs' rows are the word's next generation, plane by plane, as the engine steps it
  a.apply(Command::act("run.step"));
  a.session.settle();
  let next = cells(&a, Rect::new(544, 300, 32, 1));
  for (k, &o) in n.out.iter().enumerate() {
    let plane = d.trace[o];
    for (i, c) in next.iter().enumerate() {
      assert_eq!((plane >> i & 1) as u8, c >> k & 1, "plane {k} of cell {i}");
    }
  }
}

#[test]
fn word_at_its_steps_as_its_drawing_has_them() {
  steps_as_drawn(VisId::Word, "word", &word_rows);
}

#[test]
fn gate_rows_at_their_steps_as_their_drawing_has_them() {
  steps_as_drawn(VisId::GateRows, "rows", &|_| 0);
}

#[test]
#[ignore]
fn print_the_network() {
  let a = squares(egui::vec2(1920.0, 1080.0));
  let n = a.session.with(|u| ghl_ui::app::visuals::net_info(&u.rule(), u.rule().network().unwrap()));
  println!("n_in {} gates {} first {:?} at100 {:?} out {:?}", n.n_in, n.gates.len(), &n.gates[..8], &n.gates[100..104], n.out);
}

/// spec: visrule.planes
#[test]
fn the_word_is_its_bit_planes_and_the_network_reads_them_as_the_engine_holds_them() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::BitPlanes);
  let d = word_data(&mut a, 544, 300, 0);
  let p = a.session.with(|u| u.observer().read_planes(544, 300).wait());
  assert_eq!(p.x, 544);
  for (k, w) in p.words.iter().enumerate() {
    // [C, N, NE, E, SE, S, SW, W, NW]: the word, the row above, the row below
    assert_eq!(d.plane(k as u32, 0, 0), w[0], "plane {k} of the word");
    assert_eq!(d.plane(k as u32, -1, 0), w[1], "plane {k} of the row above");
    assert_eq!(d.plane(k as u32, 1, 0), w[5], "plane {k} of the row below");
    // east: the word's own row moved by a cell, the bit at its end from the word beside it
    let e = (d.plane(k as u32, 0, 0) >> 1) | (d.plane(k as u32, 0, 1) << 31);
    assert_eq!(e, w[3], "plane {k} moved east");
  }
}

#[test]
fn bit_planes_at_their_steps_as_their_drawing_has_them() {
  steps_as_drawn(VisId::BitPlanes, "planes", &|_| 0);
}

/// The layout port against the data-driven-diagram skill's own `layered` on the drawings' network
/// (`GHL_LAYOUT_REF`: the JSON `layout_ref.py` writes): every gate at the same place.
#[test]
#[ignore]
fn the_networks_layout_is_the_drawings() {
  let Ok(path) = std::env::var("GHL_LAYOUT_REF") else { return };
  let r: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
  let net = &r["net"];
  let names: Vec<String> = net["names"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
  let n_in = net["n_in"].as_u64().unwrap() as usize;
  let gates: Vec<(usize, usize)> = net["gates"].as_array().unwrap().iter().map(|g| (g[1].as_u64().unwrap() as usize, g[2].as_u64().unwrap() as usize)).collect();
  // the nodes in the order Python's dict has them: the gates, then the inputs as first read
  let mut order: Vec<usize> = (n_in..n_in + gates.len()).collect();
  for &(a, b) in &gates {
    let mut ab = vec![a, b];
    ab.sort();
    ab.dedup();
    for s in ab {
      if s < n_in && !order.contains(&s) {
        order.push(s);
      }
    }
  }
  let node_of: std::collections::HashMap<usize, usize> = order.iter().enumerate().map(|(i, &s)| (s, i)).collect();
  let preds: Vec<Vec<usize>> = order
    .iter()
    .map(|&s| {
      if s < n_in {
        return Vec::new();
      }
      let (a, b) = gates[s - n_in];
      let mut ab = vec![a, b];
      ab.sort();
      ab.dedup();
      ab.iter().map(|x| node_of[x]).collect()
    })
    .collect();
  let in_y: std::collections::HashMap<usize, f64> =
    r["in_y"].as_object().unwrap().iter().map(|(k, v)| (node_of[&names.iter().position(|n| n == k).unwrap()], v.as_f64().unwrap())).collect();
  let outs: Vec<usize> = net["out"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
  let out_y: Vec<(usize, f64)> = outs.iter().map(|&o| (node_of[&o], r["out_y"][&names[o]].as_f64().unwrap())).collect();
  let gx = (r["gx"][0].as_f64().unwrap(), r["gx"][1].as_f64().unwrap());
  let u = 0.62;
  let l = ghl_ui::compose::vis::graph::layered(&preds, gx.0, gx.1, r["top"].as_f64().unwrap(), r["bottom"].as_f64().unwrap(), Some(&in_y), &out_y, 5.4 * u, 2.3 * u, 40);
  assert_eq!(l.crossings as u64, r["crossings"].as_u64().unwrap(), "as many crossings");
  let mut worst = 0.0f64;
  for (name, p) in r["pos"].as_object().unwrap() {
    let s = names.iter().position(|n| n == name).unwrap();
    let q = l.pos[node_of[&s]];
    worst = worst.max((q.0 - p[0].as_f64().unwrap()).abs()).max((q.1 - p[1].as_f64().unwrap()).abs());
  }
  assert!(worst < 1e-6, "every node where Python puts it: off by {worst}");
}

#[test]
fn network_at_its_steps_as_its_drawing_has_them() {
  steps_as_drawn(VisId::Network, "network", &|_| 0);
}

/// The cells in view through the network, of the generation shown (`Fetch::View`).
fn view_data(a: &mut App, area: Rect) -> ghl_ui::vis::ViewData {
  a.session.settle();
  let g = a.session.status().generation;
  let of = |d: &ghl_ui::vis::ViewData| (d.x, d.y, d.w as u64, d.h as u64) == (area.x, area.y, area.w, area.h);
  wait(a, Duration::from_secs(20), |a, _| {
    a.visuals.got.get(&Fetch::View).is_some_and(|got| got.generation == g && got.data.downcast_ref::<ghl_ui::vis::ViewData>().is_some_and(of))
  })
  .expect("the view's data of this generation");
  a.visuals.got[&Fetch::View].data.downcast_ref::<ghl_ui::vis::ViewData>().cloned().expect("the view's data")
}

/// The frame of the drawings (`ui/tools/visdump`: the pattern's box with 64 free cells round it).
const FRAME: Rect = Rect { x: -64, y: -64, w: 832, h: 576 };

/// spec: visrule.gate
#[test]
fn the_gate_is_the_engines_network_on_every_word_in_view_and_one_that_lies_deep() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::Gate);
  // the whole pattern in view, and more
  a.apply(Command::act("view.fit"));
  a.apply(Command::act("view.zoom-out"));
  a.send_view();
  // the view holds the whole pattern: the cells read are the drawings' frame, the pattern's box
  // with 64 free cells round it
  let d = view_data(&mut a, FRAME);
  assert!(d.why.is_none(), "{:?}", d.why);
  assert_eq!(d.cells, cells(&a, FRAME), "the frame's cells as the engine holds them");
  let n = d.net.clone().unwrap();
  let g = d.gate;
  // the rule's own pick: zero where all is empty, three levels in or more, no output, and of
  // those the one for the most cells
  assert!(g >= n.n_in && n.zero[g] == 0 && n.level[g] >= 3 && n.output(g).is_none(), "{}", d.gate_text());
  let best = (n.n_in..n.names.len()).filter(|&i| n.zero[i] == 0 && n.level[i] >= 3 && n.output(i).is_none()).map(|i| d.counts[i]).max().unwrap();
  assert_eq!(d.counts[g], best, "the one for the most cells");
  assert_eq!(d.count(), d.counts[g], "its words and its count agree");
  // every word of the cursor's row: the gate's word is the engine's network's on the engine's planes
  let row = 300 - d.y;
  for q in 0..d.w / 32 {
    let x = d.x + 32 * q as i64;
    let want = a.session.with(move |u| {
      let p = u.observer().read_planes(x, 300).wait();
      let rule = u.rule();
      let net = rule.network().unwrap();
      net.trace(&net.trace_inputs(&p.words))[g]
    });
    assert_eq!(d.ones[row as usize * (d.w / 32) + q], want, "the gate's word at x {x}, y 300");
  }
  // the counts are of every cell: an input's count is its plane's cells
  let c0 = d.cells.iter().filter(|&&s| s & 1 == 1).count() as u64;
  assert_eq!(d.counts[n.names.iter().position(|s| s == "c0").unwrap()], c0, "c0: the cells with plane 0 set");
}

/// A visual of the cells in view at its four steps, as [`steps_as_drawn`]; the cells held on the
/// drawings' frame while the view is away from the pattern.
fn view_steps_as_drawn(v: VisId, name: &str) {
  use common::e2e::*;
  for n in 0..4 {
    let mut a = squares(egui::vec2(2560.0, 1440.0));
    a.visuals.params.lock().unwrap().area = Some(FRAME);
    open(&mut a, v);
    if n < 3 {
      place(&mut a, v, 620.0, 120.0, v.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
    let step = a.layout.panels.iter().find(|p| p.id == PanelId::Vis(v)).map(|p| p.step).unwrap();
    assert_eq!(step, n, "the panel at the step its size fits");
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    view_data(&mut a, FRAME);
    pin(&mut a);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_{name}_step{}", n + 1));
  }
}

#[test]
fn gate_at_its_steps_as_its_drawing_has_them() {
  view_steps_as_drawn(VisId::Gate, "gate");
}

/// spec: visrule.share
#[test]
fn every_wires_share_is_counted_over_the_cells_in_view_as_the_drawings_count_it() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  a.visuals.params.lock().unwrap().area = Some(FRAME);
  open(&mut a, VisId::WireShare);
  let d = view_data(&mut a, FRAME);
  let n = d.net.clone().unwrap();
  let n_cells = (d.w * d.h) as u64;
  // the drawings' numbers, of the same frame and generation
  assert_eq!(n_cells, 479_232);
  assert_eq!(d.cells.iter().filter(|&&s| s != 0).count(), 94_849, "live cells");
  assert_eq!(d.counts.iter().filter(|&&c| c > 0).count(), 342, "wires that carry a one");
  assert_eq!(d.counts.iter().filter(|&&c| c as f64 / n_cells as f64 > 0.5).count(), 127, "one for more than half");
  let mean = d.counts.iter().map(|&c| c as f64 / n_cells as f64).sum::<f64>() / n.names.len() as f64;
  assert_eq!(format!("{:.2}", 100.0 * mean), "35.98", "the mean share");
  // and every count as the engine's network gives it, word by word over the frame's cells
  let (w, h) = (d.w, d.h);
  let all = cells(&a, Rect::new(FRAME.x - 32, FRAME.y - 1, FRAME.w + 64, FRAME.h + 2));
  let want = a.session.with(move |u| {
    let rule = u.rule();
    let net = rule.network().unwrap();
    let rw = w + 64;
    let at = |x: i64, y: i64| all[(y + 1) as usize * rw + (x + 32) as usize];
    let mut counts = vec![0u64; net.inputs().len() + net.gates().len()];
    for y in 0..h as i64 {
      for q in 0..(w / 32) as i64 {
        let mut planes = vec![[0u32; 9]; rule.planes() as usize];
        for (k, p) in planes.iter_mut().enumerate() {
          for (pi, pos) in ghl::Pos::ALL.iter().enumerate() {
            let (ox, oy) = pos.offset();
            p[pi] = (0..32).map(|i| ((at(q * 32 + i + ox as i64, y + oy as i64) >> k & 1) as u32) << i).fold(0, |a, b| a | b);
          }
        }
        for (c, v) in counts.iter_mut().zip(net.trace(&net.trace_inputs(&planes))) {
          *c += v.count_ones() as u64;
        }
      }
    }
    counts
  });
  assert_eq!(d.counts, want, "each wire's cells, as the engine's network gives them word by word");
}

#[test]
fn wire_share_at_its_steps_as_its_drawing_has_them() {
  view_steps_as_drawn(VisId::WireShare, "share");
}

/// spec: visrule.paths
#[test]
fn the_paths_are_the_states_of_the_words_cells_as_the_library_answers_and_are_kept_with_the_run() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::Paths);
  let d = word_data(&mut a, 544, 300, 0);
  let w = d.lanes.clone().expect("the library's answer for the word");
  assert_eq!(w, a.session.with(|u| u.word(544, 300)), "Universe::word, as the library answers");
  // a path a distinct state, in the order the lanes first take them, its lanes those in it
  let mut seen = Vec::new();
  for &c in d.word() {
    if !seen.contains(&c) {
      seen.push(c);
    }
  }
  assert_eq!(w.paths.iter().map(|p| p.0).collect::<Vec<_>>(), seen);
  for (s, lanes) in &w.paths {
    for i in 0..32 {
      assert_eq!(lanes >> i & 1 == 1, d.word()[i] == *s, "lane {i} on the path of state {s}");
    }
  }
  // the history: a row a generation fetched, the paths and the states taken
  for _ in 0..3 {
    a.apply(Command::act("run.step"));
    word_data(&mut a, 544, 300, 0);
  }
  let kept = a.visuals.kept[&Fetch::Word].paths.clone();
  assert!(kept.len() >= 4, "a row for each generation shown: {}", kept.len());
  let last = kept.back().unwrap();
  assert_eq!(last.0, 20_483);
  let d = word_data(&mut a, 544, 300, 0);
  let lanes = d.lanes.unwrap();
  assert_eq!(last.1 as usize, lanes.paths.len());
  assert_eq!(last.2, lanes.paths.iter().fold(0u32, |m, p| m | 1 << p.0));
  assert!(kept.iter().zip(kept.iter().skip(1)).all(|(p, q)| p.0 < q.0), "once a generation, in order");
}

#[test]
fn paths_at_their_steps_as_their_drawing_has_them() {
  steps_as_drawn(VisId::Paths, "paths", &|_| 0);
}

/// The entries in view, as worked out beside the run (`Fetch::Lut`), of the generation shown.
fn lut_data(a: &mut App, area: Rect) -> ghl_ui::vis::LutData {
  a.session.settle();
  let g = a.session.status().generation;
  let of = |d: &ghl_ui::vis::LutData| (d.x, d.y, d.w as u64, d.h as u64) == (area.x, area.y, area.w, area.h) && d.generation == g;
  wait(a, Duration::from_secs(20), |a, _| a.visuals.got.get(&Fetch::Lut).is_some_and(|got| got.data.downcast_ref::<ghl_ui::vis::LutData>().is_some_and(of)))
    .expect("the entries in view of this generation");
  a.visuals.got[&Fetch::Lut].data.downcast_ref::<ghl_ui::vis::LutData>().cloned().expect("the entries in view")
}

/// spec: visrule.table
#[test]
fn a_tables_loads_are_the_librarys_for_the_word_and_for_the_cells_in_view() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  a.visuals.params.lock().unwrap().area = Some(FRAME);
  open(&mut a, VisId::TableLoads);
  let d = word_data(&mut a, 544, 300, 0);
  let w = d.lanes.clone().unwrap();
  let e = w.entries.clone().expect("Hutton32's table: 25 bits an address");
  assert_eq!(w.lut_bytes, 1 << 25);
  // an address: the west neighbour lowest, then south, east, north, the cell's own highest
  let row = |r: usize, i: i64| d.around[r * 96 + (32 + i) as usize] as u64;
  for i in 0..32i64 {
    let want = row(1, i - 1) | row(2, i) << 5 | row(1, i + 1) << 10 | row(0, i) << 15 | row(1, i) << 20;
    assert_eq!(e[i as usize], want, "the entry of lane {i}");
  }
  // the cells in view: the library's footprint, with every cell counted where its entry lies
  let l = lut_data(&mut a, FRAME);
  let f = a.session.with(|u| u.lut_footprint(FRAME).unwrap());
  assert_eq!((&l.entries, l.lines, l.pages, l.lut_bytes), (&f.entries, f.lines, f.pages, f.lut_bytes), "as Universe::lut_footprint answers");
  let counted: u64 = l.bins.iter().map(|&b| b as u64).sum::<u64>() + l.empty;
  assert_eq!(counted, FRAME.w * FRAME.h, "every cell counted once");
  assert_eq!(l.blocks.iter().sum::<u64>() + l.empty, FRAME.w * FRAME.h);
  // the block drawn: the state most cells in view are in, its entries addressed noted
  let kept = a.visuals.lut_kept.clone();
  let most = (1..l.blocks.len()).max_by_key(|&b| (l.blocks[b], std::cmp::Reverse(b))).unwrap() as u64;
  assert_eq!(kept.block, Some(most));
  let mine: Vec<u64> = l.entries.iter().filter(|&&x| x >> 20 == most).map(|&x| x & 0xFFFFF).collect();
  assert!(!mine.is_empty());
  assert!(mine.iter().all(|&i| kept.seen[(i / 64) as usize] >> (i % 64) & 1 == 1), "every entry of the block addressed now is noted");
}

#[test]
fn table_loads_at_their_steps_as_their_drawing_has_them() {
  use common::e2e::*;
  for n in 0..4 {
    let mut a = squares(egui::vec2(2560.0, 1440.0));
    a.visuals.params.lock().unwrap().area = Some(FRAME);
    open(&mut a, VisId::TableLoads);
    if n < 3 {
      place(&mut a, VisId::TableLoads, 620.0, 120.0, VisId::TableLoads.info().steps[n]);
    } else {
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::TableLoads), "max")));
    }
    a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
    a.send_view();
    word_data(&mut a, 544, 300, 0);
    lut_data(&mut a, FRAME);
    pin(&mut a);
    let (mut h, rs) = harness(a);
    snapshot(&mut h, &rs, &format!("vis_table_step{}", n + 1));
  }
}

/// spec: visrule.network
#[test]
fn the_network_is_drawn_whole_every_gate_and_wire_in_layers_by_depth() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  open(&mut a, VisId::Network);
  let d = word_data(&mut a, 544, 300, 0);
  let n = d.net.clone().unwrap();
  for key in 0..3 {
    let g = ghl_ui::compose::vis::net::geo(&n, &n.rule, key, ghl_ui::compose::vis::net::LAYOUTS[key].size());
    assert!(g.p.is_some(), "a layout for Hutton32 at step {}", key + 2);
    // every gate placed, in a column by its depth, its operands' columns to its left
    for (j, &(_, x, y)) in n.gates.iter().enumerate() {
      let s = n.n_in + j;
      assert!(g.level[s] >= 1);
      for o in [x, y] {
        if o != usize::MAX {
          assert!(g.level[o] < g.level[s], "gate {s} after its operand {o}");
        }
      }
    }
    // every operand a wire into its gate, every output a wire to its row
    let mut wired: Vec<usize> = g.wires.iter().map(|w| w.0).collect();
    wired.sort_unstable();
    wired.dedup();
    let mut read: Vec<usize> = n.gates.iter().flat_map(|q| [q.1, q.2]).chain(n.out.iter().copied()).filter(|&s| s != usize::MAX).collect();
    read.sort_unstable();
    read.dedup();
    assert_eq!(wired, read, "a wire for every signal that is read");
    assert_eq!(g.in_y.len(), n.n_in, "a row of bits for every input");
    assert_eq!(g.out_y.len(), n.out.len(), "and for every output");
  }
}

/// spec: visrule.word
#[test]
fn each_gate_is_lit_by_how_many_of_the_words_cells_give_a_one_and_a_band_that_moved_glows() {
  let mut a = squares(egui::vec2(2560.0, 1440.0));
  open(&mut a, VisId::Network);
  place(&mut a, VisId::Network, 620.0, 120.0, VisId::Network.info().steps[1]);
  let d = word_data(&mut a, 544, 300, 0);
  let n = d.net.clone().unwrap();
  let draw = a.visual_draws().into_iter().find(|v| v.id == VisId::Network).expect("drawn");
  let pics = a.vis_pics();
  let palette = a.settings.palettes.of(&a.doc.rule);
  let hdr = Light { lit: 3.0, peak: 5.0, fall: 0.1 };
  let mut pen = Pen::new(&[], 1.0, [1024.0, 1024.0], pics.as_deref(), hdr, draw.got.as_ref().unwrap().at, &palette);
  ghl_ui::compose::vis::draw(&mut pen, &draw);
  let styles: Vec<ghl_ui::compose::vis::net::Style> = pen.net().expect("the network's mesh asked for").styles().copied().collect();
  // a gate's style: the chrome where it is one for no cell, else the warm colour at its band's
  // strength, the band of how many of the 32 cells give a one (the engine's trace)
  let hot = ghl_ui::compose::vis::rgba(ghl_ui::compose::theme::Ink::hot());
  for j in 0..n.gates.len() {
    let s = n.n_in + j;
    let band = ghl_ui::compose::vis::net::band(d.trace[s]);
    let (c, _) = styles[4 * s + 2];
    if band == 0 {
      assert_ne!(&c[..3], &hot[..3], "gate {s} one for no cell is not warm");
    } else {
      assert_eq!(&c[..3], &hot[..3]);
      assert!((c[3] - [0.0, 0.45, 0.65, 0.85, 1.0][band]).abs() < 1e-6, "gate {s} at its band's strength");
    }
  }
  // a generation on, a wire whose band moved glows (white at the peak), one that did not is not lit
  a.apply(Command::act("run.step"));
  let d2 = word_data(&mut a, 544, 300, 0);
  let kept = a.visuals.kept[&Fetch::Word].ages.clone();
  let moved: Vec<usize> = (0..n.names.len()).filter(|&s| ghl_ui::compose::vis::net::band(d2.trace[s]) != ghl_ui::compose::vis::net::band(d.trace[s]) && d2.trace[s] != 0).collect();
  assert!(!moved.is_empty(), "guard: some band moved in that step");
  assert!(moved.iter().all(|&s| kept.nu[s]), "a band that moved glows");
  let draw = a.visual_draws().into_iter().find(|v| v.id == VisId::Network).expect("drawn");
  let mut pen = Pen::new(&[], 1.0, [1024.0, 1024.0], pics.as_deref(), hdr, draw.got.as_ref().unwrap().at, &palette);
  ghl_ui::compose::vis::draw(&mut pen, &draw);
  let styles: Vec<ghl_ui::compose::vis::net::Style> = pen.net().unwrap().styles().copied().collect();
  for s in 0..n.names.len() {
    let (c, l) = styles[4 * s + 1];
    if kept.nu[s] {
      assert_eq!((c[0], l), (1.0, 5.0), "signal {s}: white at the peak");
    } else {
      assert_eq!(l, 1.0, "signal {s}: not lit");
    }
  }
}

/// A panel over the cells has them blurred under its plate: the words read on a haze, not on the
/// pattern (the backdrop blur of every panel).
#[test]
fn a_panel_over_the_cells_has_them_blurred_under_it() {
  use common::e2e::*;
  let mut a = squares(egui::vec2(2560.0, 1440.0));
  open(&mut a, VisId::Network);
  place(&mut a, VisId::Network, 620.0, 120.0, VisId::Network.info().steps[1]);
  assert_eq!(a.open_visuals(), vec![VisId::Network]);
  wait(&mut a, Duration::from_secs(10), |a, _| a.visuals.got.contains_key(&Fetch::Word)).expect("the word's data");
  pin(&mut a);
  let (mut h, rs) = harness(a);
  snapshot(&mut h, &rs, "backdrop_blur");
}

/// spec: vis.live
#[test]
fn with_no_cursor_the_word_visuals_follow_the_busiest_word_in_view_and_a_cursor_takes_over() {
  // the pure part: of two reads, the word with the most cells changed, the nearest the middle of
  // those that tie
  let r = Rect::new(-64, 10, 128, 3);
  let a = vec![0u8; 128 * 3];
  let mut b = a.clone();
  assert_eq!(ghl_ui::app::lively::busiest_word(r, &a, &b), None, "nothing changed, none");
  b[128 + 3] = 1;
  b[128 * 2 + 100] = 1;
  b[128 * 2 + 101] = 2;
  assert_eq!(ghl_ui::app::lively::busiest_word(r, &a, &b), Some((32, 12)), "two cells of the word at x 32, y 12");
  b[3] = 1;
  b[4] = 1;
  assert_eq!(ghl_ui::app::lively::busiest_word(r, &a, &b), Some((-64, 10)), "two at x -64, y 10 too: the one nearer the middle");
  // squares at its start, no cursor placed: the word (0, 0) is empty, and is not the one shown
  let mut a =
    App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size: egui::vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), settings: apart(egui::vec2(1920.0, 1080.0)), ..Default::default() });
  open(&mut a, VisId::GateRows);
  assert!(a.cursor.is_none() && a.under_cursor.is_none(), "guard: no cursor");
  let word = |a: &mut App| {
    run_for(a, 0.05);
    a.visuals.got.get(&Fetch::Word).and_then(|g| g.data.downcast_ref::<WordData>().cloned())
  };
  let mut still = None;
  for _ in 0..100 {
    still = word(&mut a).filter(|d| d.now.iter().any(|&s| s != 0));
    if still.is_some() {
      break;
    }
  }
  let still = still.expect("standing, the word with the most live cells in view");
  assert_ne!((still.x0, still.y), (0, 0));
  // running: a word whose cells change, kept while they do
  a.apply(Command::act("run.play"));
  let seen: Vec<WordData> = (0..60).filter_map(|_| word(&mut a)).collect();
  let distinct: std::collections::HashSet<&Vec<u8>> = seen.iter().map(|d| &d.now).collect();
  assert!(distinct.len() > 3, "the word's cells change as the run goes: {} different of {}", distinct.len(), seen.len());
  let followed = a.visuals.lively.lock().unwrap().word().expect("a word followed");
  assert!(seen.last().is_some_and(|d| (d.x0, d.y) == followed), "the visual shows the word followed");
  // a cursor placed takes over
  a.cursor = Some((545, 300));
  let mut on = None;
  for _ in 0..100 {
    on = word(&mut a).filter(|d| (d.x0, d.y) == (544, 300));
    if on.is_some() {
      break;
    }
  }
  assert!(on.is_some(), "the cursor's word, once a cursor is placed");
  assert!(!a.visuals.params.lock().unwrap().follow);
}

/// The word followed is one in view: with the view gone elsewhere another is picked there, while
/// the universe runs and while it stands; and in a view that goes with a glider, the glider's.
/// spec: vis.live
#[test]
fn the_word_followed_is_one_the_view_shows() {
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  a.cursor = None;
  open(&mut a, VisId::Word);
  let in_view = |a: &App| {
    let d = a.visuals.got.get(&Fetch::Word)?.data.downcast_ref::<WordData>()?;
    let ((x0, y0), (x1, y1)) = (a.cell_under(egui::Pos2::ZERO), a.cell_under(a.size.to_pos2()));
    let inside = (d.y >= y0 && d.y <= y1 && d.x0 <= x1 && d.x0 + 31 >= x0) && d.now.iter().any(|&s| s != 0);
    inside.then_some((d.x0, d.y))
  };
  // at 32 pixels a cell the window has 60 of the pattern's 650 columns
  let at = |a: &mut App, x: f64, y: f64| {
    a.view = ghl_ui::app::view::ViewState::centred(x as i64, y as i64, ghl_ui::app::view::Scale::Px(32));
    a.send_view();
  };
  let b = a.session.with(|u| u.bounding_box()).unwrap();
  let places = [(0.3, 0.5), (0.7, 0.5), (0.5, 0.75)].map(|(p, q)| (b.x as f64 + p * b.w as f64, b.y as f64 + q * b.h as f64));
  let mut shown = Vec::new();
  for playing in [false, true] {
    if playing {
      a.apply(Command::act("run.play"));
    }
    for (x, y) in places {
      at(&mut a, x, y);
      let ok = wait(&mut a, Duration::from_secs(20), |a, _| in_view(a).is_some());
      assert!(ok.is_some(), "a word in view, playing: {playing}, about {x:.0}, {y:.0}: {:?}", a.visuals.lively.lock().unwrap().word());
      shown.push(in_view(&a).unwrap());
    }
  }
  assert!(shown[..3].windows(2).all(|w| w[0] != w[1]), "each place its own: {shown:?}");
  // the view goes with a glider, and so does the word: some of its cells are in it in every data
  // there are, from 64 generations a second, at which it leaves a word in a fifth of a second, to
  // 4,096, at which it is in another at every fetch (in a view wide enough that it is there still
  // when a frame comes late)
  for (faster, px) in [(0, 32), (1, 32), (6, 2)] {
    let mut a = app_with(scratch("followed-glider.rle", GLIDER.as_bytes()));
    open(&mut a, VisId::Word);
    a.view = ghl_ui::app::view::ViewState::centred(0, 0, ghl_ui::app::view::Scale::Px(px));
    a.send_view();
    a.apply(Command::act("view.follow"));
    for _ in 0..faster {
      a.apply(Command::act("run.faster"));
    }
    wait(&mut a, Duration::from_secs(20), |a, _| in_view(a).is_some()).expect("its word, standing");
    a.apply(Command::act("run.play"));
    let (mut words, mut seen, mut empty) = (Vec::<(i64, i64)>::new(), 0, Vec::new());
    let mut last = 0;
    wait(&mut a, Duration::from_secs(60), |a, f| {
      let Some(d) = a.visuals.got.get(&Fetch::Word).filter(|g| g.generation != last) else { return false };
      last = d.generation;
      let d = d.data.downcast_ref::<WordData>().unwrap();
      seen += 1;
      if d.word().iter().all(|&s| s == 0) {
        empty.push(last);
      } else if words.last() != Some(&(d.x0, d.y)) {
        words.push((d.x0, d.y));
      }
      seen >= 100 && words.len() >= 8 && f.generation >= 256
    })
    .unwrap_or_else(|| panic!("its word goes with it, {} a second: {words:?} of {seen}", 64 << faster));
    assert!(empty.is_empty(), "at {} a second no data of a word it has left: {empty:?} of {seen}", 64 << faster);
    assert!(words.windows(2).all(|w| w[1].0 >= w[0].0 && w[1].1 >= w[0].1 - 2), "down and to the right: {words:?}");
    assert!(words.last().unwrap().1 > words[0].1 + 8, "{words:?}");
  }
}

/// Each visual maximized at the two windows of the drawings, drawn with the program's faces: its
/// panel inside the window, every mark inside the panel, and each of its three parts' marks inside
/// that part ([`ghl_ui::compose::vis::Wide`]), the middle's (the network's mesh with them) in the
/// middle of the room between the sides.
/// spec: vis.detail
#[test]
fn maximized_each_visual_fits_its_middle_between_its_sides_and_stays_in_the_window() {
  use common::e2e::*;
  use ghl_ui::compose::vis::Part;
  for size in [egui::vec2(1920.0, 1080.0), egui::vec2(2560.0, 1440.0)] {
    for v in [VisId::Word, VisId::GateRows, VisId::BitPlanes, VisId::Network, VisId::Gate, VisId::WireShare, VisId::Paths, VisId::TableLoads] {
      let mut a = squares(size);
      let view = matches!(v, VisId::Gate | VisId::WireShare | VisId::TableLoads);
      if view {
        a.visuals.params.lock().unwrap().area = Some(FRAME);
      }
      open(&mut a, v);
      a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
      a.view.x = ghl_ui::app::view::Pos { c: -4000, f: 0.0 };
      a.send_view();
      match v {
        VisId::Gate | VisId::WireShare => drop(view_data(&mut a, FRAME)),
        VisId::TableLoads => {
          word_data(&mut a, 544, 300, 0);
          lut_data(&mut a, FRAME);
        }
        _ => {
          a.session.settle();
          let g = a.session.status().generation;
          wait(&mut a, Duration::from_secs(20), |a, _| {
            a.visuals.got.get(&Fetch::Word).is_some_and(|got| got.generation == g && got.data.downcast_ref::<WordData>().is_some_and(|d| d.x0 == 544))
          })
          .expect("Word's data of this generation");
        }
      }
      let (mut h, _rs) = harness(a);
      for _ in 0..3000 {
        if h.state().app.library_ready() {
          break;
        }
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(10));
      }
      h.run_steps(2);
      let pics = h.state_mut().app.vis_pics();
      let w = h.state();
      let at = format!("{v:?} at {} × {}", size.x, size.y);
      let d = w.app.visual_draws().into_iter().find(|d| d.id == v).expect("drawn");
      assert_eq!(d.step, 3, "{at}: maximized");
      let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
      assert!(window.contains_rect(d.rect), "{at}: the panel {:?} inside the window", d.rect);
      let palette = w.app.settings.palettes.of(&w.app.doc.rule);
      let ppp = w.app.scale;
      let mut pen = Pen::new(&w.faces, ppp, [1024.0, 1024.0], pics.as_deref(), Light { lit: 1.0, peak: 1.0, fall: 0.1 }, 0.0, &palette);
      ghl_ui::compose::vis::draw(&mut pen, &d);
      let wide = pen.wide.unwrap_or_else(|| panic!("{at}: drawn in its three parts"));
      assert!(pen.parts.iter().any(|p| p.0 == Part::Middle), "{at}: a middle drawn");
      let rect_of = |q: &ghl_ui::compose::vis::VQuad| egui::Rect::from_min_size(egui::pos2(q.rect[0], q.rect[1]) / ppp, egui::vec2(q.rect[2], q.rect[3]) / ppp);
      let inside = |r: egui::Rect, room: egui::Rect| room.expand(1.0).contains_rect(r);
      for q in pen.quads() {
        assert!(inside(rect_of(q), d.rect), "{at}: a mark at {:?} inside the panel {:?}", rect_of(q), d.rect);
      }
      let mut mid = egui::Rect::NOTHING;
      for (k, &(part, from)) in pen.parts.iter().enumerate() {
        let to = pen.parts.get(k + 1).map_or(pen.quads().len(), |p| p.1);
        let room = match part {
          Part::Left => wide.left,
          Part::Middle => wide.mid,
          Part::Right => wide.right,
          Part::Panel => d.rect,
        };
        for q in &pen.quads()[from..to] {
          let r = rect_of(q);
          assert!(inside(r, room), "{at}: a mark of the {part:?} at {r:?} inside it, {room:?}");
          if part == Part::Middle {
            mid = mid.union(r);
          }
        }
      }
      if let Some(nr) = pen.net() {
        // a network's mesh, and the curves drawn with it (or alone, as the paths' are)
        if let Some(p) = nr.geo.p {
          let r = egui::Rect::from_min_size(egui::pos2(nr.at.0, nr.at.1), egui::vec2(p.w, p.h));
          assert!(inside(r, wide.mid), "{at}: the network {r:?} inside the middle {:?}", wide.mid);
          mid = mid.union(r);
        }
        for s in &nr.extra {
          let r = s.visual_bounding_rect();
          assert!(inside(r, wide.mid), "{at}: a curve or a key's gate {r:?} inside the middle {:?}", wide.mid);
          mid = mid.union(r);
        }
      }
      // in the middle of its room: as far from the one side as from the other
      let (l, r) = (mid.min.x - wide.mid.min.x, wide.mid.max.x - mid.max.x);
      eprintln!("{at}: middle {mid:?} in {:?}, {l:.0} | {r:.0}", wide.mid);
      assert!((l - r).abs() <= 24.0, "{at}: the middle {mid:?} centred in {:?} ({l:.0} | {r:.0})", wide.mid);
    }
  }
}

/// Every face's letters are egui's images of them at a whole pixel, and a pair's kerning is the
/// font's: the renderer sets glyphs on whole pixels, and an image egui made at a fraction of one
/// (it keeps four) drew the letter moved by it ("visu al", "b and"); a ligature read as kerning
/// put a letter's width between its two ("f i").
#[test]
fn every_letter_is_egui_s_image_of_it_at_a_whole_pixel() {
  use common::e2e::*;
  let size = egui::vec2(1920.0, 1080.0);
  let a = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let faces = h.state().faces.clone();
  assert!(faces.len() > 20, "the faces built");
  let painter = egui::Painter::new(h.ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING);
  for (i, f) in faces.iter().enumerate() {
    let font = ghl_ui::compose::chrome::face_font(i).expect("the face's font");
    for g in &f.glyphs {
      // the letter alone, at the start of a line: at a whole pixel
      let alone = painter.layout_no_wrap(g.chr.to_string(), font.clone(), egui::Color32::WHITE);
      let a = &alone.rows[0].row.glyphs[0];
      assert_eq!((g.uv_min, g.uv_max), (a.uv_rect.min, a.uv_rect.max), "face {i} ({font:?}): {:?} is the image at a whole pixel", g.chr);
      assert!((g.advance - a.advance_width).abs() < 1e-3, "face {i}: {:?}'s own advance", g.chr);
    }
    // no kerning a letter's width: none is (a ligature's, read as kerning, was)
    for x in 0..f.glyphs.len() {
      for y in 0..f.glyphs.len() {
        let k = f.kern(x, y);
        assert!(k.abs() < 0.5 * f.size, "face {i}: {:?}{:?} kerned by {k}", f.glyphs[x].chr, f.glyphs[y].chr);
      }
    }
  }
}

/// Run the harness until `ok`, a step and a few milliseconds at a time.
fn until(h: &mut common::vis::H, what: &str, ok: &dyn Fn(&App) -> bool) {
  use common::vis::shows;
  for _ in 0..1000 {
    h.run_steps(1);
    if ok(&h.state().app) {
      return;
    }
    std::thread::sleep(Duration::from_millis(5));
  }
  let a = &h.state().app;
  panic!("{what}: Word on {:?}, Selection on {:?}, read {:?}, the cursor on {:?}", shows(a, VisId::Word), shows(a, VisId::Selection), a.under_cursor, a.cursor_cell());
}

/// The pointer over the cells is a cursor while none is placed: the word's visuals and Selection
/// follow it from one live word, one live tile, to another, and the readings under the cursor are of
/// the cell under it, live or not. Over empty cells, a panel, the strip, a menu, or gone, it leaves
/// them on what it was on; a cell cursor replaces it.
/// spec: vis.live
/// spec: probe.cell
#[test]
fn the_visuals_and_the_readings_follow_the_pointer_over_the_cells_until_a_cursor_is_placed() {
  use common::{
    e2e::*,
    vis::{at_cell, click_at, control, free, hover, shows},
  };
  use ghl_ui::{app::Focus, board::Lock, keys::Key};
  let mut a = squares(egui::vec2(1920.0, 1080.0));
  a.cursor = None;
  // (the board's own panels lie where the menus open: only the three looked at)
  for id in PanelId::all() {
    a.settings.board.close(id);
  }
  for v in [VisId::Word, VisId::Selection] {
    open(&mut a, v);
  }
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  a.apply(Command::act("view.fit"));
  let (mut h, _rs) = harness(a);
  until(&mut h, "with no pointer, the fullest", &|a| shows(a, VisId::Word).is_some());
  let first = shows(&h.state().app, VisId::Word).unwrap();
  // two cells of different words and tiles in which something lives, and one where nothing does,
  // with no panel over them
  let state = |a: &App, r: Rect| {
    a.session.with(move |u| {
      let mut s = vec![0u8; (r.w * r.h) as usize];
      u.read_region(r, &mut s);
      s
    })
  };
  let (one, two, empty) = {
    let a = &h.state().app;
    let b = a.session.with(|u| u.bounding_box()).unwrap();
    let all: Vec<(i64, i64)> = (-60..b.h as i64 + 60).step_by(17).flat_map(|y| (-60..b.w as i64 + 60).step_by(29).map(move |x| (b.x + x, b.y + y))).filter(|&c| free(a, at_cell(a, c))).collect();
    let lives = |r: Lock| state(a, r.rect()).iter().any(|&c| c != 0);
    let live: Vec<(i64, i64)> = all.iter().copied().filter(|c| lives(Lock::word(c.0, c.1)) && Lock::word(c.0, c.1) != first).collect();
    let one = live[0];
    let two = *live.iter().find(|c| Lock::tile(c.0, c.1) != Lock::tile(one.0, one.1) && c.1 != one.1).expect("another tile");
    (one, two, *all.iter().find(|c| !lives(Lock::tile(c.0, c.1))).expect("a tile where nothing lives"))
  };
  let on = |c: (i64, i64)| move |a: &App| shows(a, VisId::Word) == Some(Lock::word(c.0, c.1)) && shows(a, VisId::Selection) == Some(Lock::tile(c.0, c.1));
  let read = |c: (i64, i64)| move |a: &App| a.under_cursor.is_some_and(|u| u.0 == c);
  for c in [one, two] {
    let at = at_cell(&h.state().app, c);
    hover(&mut h, at);
    until(&mut h, "over live cells", &|a| on(c)(a) && read(c)(a));
    let a = &h.state().app;
    assert_eq!(a.under_cursor, Some((c, state(a, Rect::new(c.0, c.1, 1, 1))[0])), "its state is the engine's");
    assert!(a.cursor.is_none() && a.dynamic(&a.session.frame(), &a.session.status()).marks.cursor.is_none(), "no cell cursor is placed by it");
  }
  // over empty cells: they are read, and the visuals stay on what the pointer was on
  let at = at_cell(&h.state().app, empty);
  hover(&mut h, at);
  until(&mut h, "the empty cell read", &read(empty));
  assert_eq!(h.state().app.under_cursor, Some((empty, 0)));
  h.run_steps(20);
  assert!(on(two)(&h.state().app), "still on the last");
  // the view zoomed by a key about it: still the cell under it
  let at = at_cell(&h.state().app, two);
  hover(&mut h, at);
  h.state_mut().app.focus = Focus::Universe;
  press(&mut h.state_mut().app, Key::Char('='));
  until(&mut h, "the view zoomed about it", &|a| on(two)(a) && read(two)(a));
  press(&mut h.state_mut().app, Key::Char('-'));
  // and one that moves under the pointer at rest: the cell that comes to lie there
  let at = at_cell(&h.state().app, two);
  for by in [120.0, -120.0] {
    let a = &mut h.state_mut().app;
    a.view.pan_px(by, by / 2.0);
    a.send_view();
    let now = a.cell_under(at);
    assert_eq!(now == two, by < 0.0, "guard: the view moved, and back");
    until(&mut h, "the view moved under it", &read(now));
  }
  // over a panel, the strip, and a menu that lies over the cells: nothing is read, the visuals stay
  let panel = h.state().app.layout.panel(PanelId::Vis(VisId::Word)).unwrap().rect.center();
  let off = |a: &App| a.cursor_cell().is_none() && a.under_cursor.is_none();
  let strip = egui::pos2(1000.0, 20.0);
  for (at, c) in [(panel, one), (strip, two)] {
    let cell = at_cell(&h.state().app, c);
    hover(&mut h, cell);
    until(&mut h, "over live cells", &on(c));
    hover(&mut h, at);
    until(&mut h, "off the cells", &off);
    h.run_steps(20);
    assert!(on(c)(&h.state().app), "on what the pointer was on");
  }
  let menu = control(&h, "View").center();
  click_at(&mut h, menu);
  h.run_steps(4);
  let row = control(&h, "Fit the pattern").center();
  hover(&mut h, row);
  assert!(h.state().app.layout.panel_at(row).is_none() && row.y > ghl_ui::layout::STRIP, "guard: the cells lie there but for the menu, at {row:?}");
  until(&mut h, "over an open menu", &off);
  h.key_press(egui::Key::Escape);
  h.run_steps(4);
  // a cell cursor placed by its key replaces it, wherever the pointer goes, until it is taken off
  let at = at_cell(&h.state().app, one);
  hover(&mut h, at);
  h.state_mut().app.focus = Focus::Universe;
  press(&mut h.state_mut().app, Key::Char('c'));
  assert_eq!(h.state().app.cursor, Some(one), "put where the pointer is");
  let at = at_cell(&h.state().app, two);
  hover(&mut h, at);
  h.run_steps(10);
  until(&mut h, "the cell cursor's, not the pointer's", &|a| on(one)(a) && read(one)(a));
  assert_eq!(h.state().app.cursor_cell(), Some(one));
  // (placed on empty cells, it shows them: it is where a person put it)
  h.state_mut().app.cursor = Some(empty);
  until(&mut h, "a cell cursor on empty cells", &|a| on(empty)(a) && read(empty)(a));
  press(&mut h.state_mut().app, Key::Escape);
  assert_eq!(h.state().app.cursor, None);
  until(&mut h, "the pointer's again", &|a| on(two)(a) && read(two)(a));
  // F K with the pointer on the cells: locked on what it is on; it may then go anywhere
  for c in "fk".chars() {
    press(&mut h.state_mut().app, Key::Char(c));
  }
  let at = at_cell(&h.state().app, one);
  hover(&mut h, at);
  h.run_steps(10);
  let a = &h.state().app;
  assert_eq!((a.lock_of(VisId::Word), a.lock_of(VisId::Selection)), (Some(Lock::word(two.0, two.1)), Some(Lock::tile(two.0, two.1))));
  assert!(on(two)(a));
  for c in "fk".chars() {
    press(&mut h.state_mut().app, Key::Char(c));
  }
  until(&mut h, "opened, what the pointer is on", &|a| on(one)(a) && read(one)(a));
  // with the pointer switched off, and in the clean view, where none is drawn: no cursor
  for action in ["keys.pointer", "full.clean"] {
    apply(&mut h, Command::act(action));
    assert_eq!(h.state().app.cursor_cell(), None, "{action}");
    apply(&mut h, Command::act(action));
    assert_eq!(h.state().app.cursor_cell(), Some(one), "{action} again");
  }
  // and out of the window
  h.event(egui::Event::PointerGone);
  h.run_steps(3);
  assert_eq!(h.state().app.cursor_cell(), None);
}

/// A block, which stands still, and two pulsars far from it and from one another.
const STILL_AND_LIVELY: &str = "x = 213, y = 113, rule = B3/S23\n2o$2o99$2b3o3b3o191b3o3b3o2$o4bobo4bo187bo4bobo4bo$o4bobo4bo187bo4bobo4bo$o4bobo4bo187bo4bobo4bo$2b3o3b3o191b3o3b3o2$2b3o3b3o191b3o3b3o$o4bobo4bo187bo4bobo4bo$o4bobo4bo187bo4bobo4bo$o4bobo4bo187bo4bobo4bo2$2b3o3b3o191b3o3b3o!\n";

/// [`STILL_AND_LIVELY`] fitted, and `v` alone on the board.
fn still_and_lively(name: &str, v: VisId) -> App {
  let mut a = App::new(AppConfig {
    open: Some(scratch(&format!("still-and-lively-{name}.rle"), STILL_AND_LIVELY.as_bytes())),
    size: egui::vec2(1920.0, 1080.0),
    engines: ghl::Config::cpu(),
    settings: apart(egui::vec2(1920.0, 1080.0)),
    ..Default::default()
  });
  for id in PanelId::all() {
    a.settings.board.close(id);
  }
  open(&mut a, v);
  a.apply(Command::act("view.fit"));
  a
}

/// What is followed as the universe runs: the word under the pointer, still or not; once the pointer
/// is off it, a still one gives way to the busiest after a second, a lively one stays; one that died
/// under the pointer gives way too; and the word a visual shows is not changed while the pointer is
/// on its panel. A universe stepped by hand keeps the word it has.
/// spec: vis.live
#[test]
fn a_word_the_pointer_left_stays_while_its_cells_change_and_a_still_one_gives_way() {
  use common::{
    e2e::*,
    vis::{at_cell, hover, shows},
  };
  use ghl_ui::board::Lock;
  let a = still_and_lively("word", VisId::Word);
  let word = |a: &App| shows(a, VisId::Word);
  let (mut h, _rs) = harness(a);
  until(&mut h, "one with live cells", &|a| word(a).is_some());
  let block = Lock::word(0, 0);
  // a word of the pulsar at the left: some of it lives in every generation, and each changes it
  let quiet = Lock::word(0, 102);
  let go = |h: &mut common::vis::H, w: Lock| {
    let at = at_cell(&h.state().app, (w.x + 1, w.y));
    hover(h, at);
  };
  let strip = egui::pos2(1000.0, 20.0);
  let seconds = |h: &mut common::vis::H, s: f64| {
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs_f64() < s {
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(5));
    }
  };
  // standing: the block's word, pointed at and left, stays; and through steps by hand, a second or
  // more of them, though the pulsars move and it does not
  go(&mut h, block);
  until(&mut h, "the block's word under the pointer", &|a| word(a) == Some(block));
  hover(&mut h, strip);
  for _ in 0..4 {
    apply(&mut h, Command::act("run.step"));
    seconds(&mut h, 0.35);
  }
  assert_eq!(word(&h.state().app), Some(block), "stepped by hand");
  // running: it stands still under the pointer for as long as one likes
  go(&mut h, block);
  apply(&mut h, Command::act("run.play"));
  seconds(&mut h, 1.8);
  assert_eq!(word(&h.state().app), Some(block), "still, and under the pointer");
  // on the visual's panel: what one reads is not changed
  let panel = h.state().app.layout.panel(PanelId::Vis(VisId::Word)).unwrap().rect.center();
  hover(&mut h, panel);
  seconds(&mut h, 1.8);
  assert_eq!(word(&h.state().app), Some(block), "still, and read");
  // and off both: it gives way to a word that changes, a second later
  hover(&mut h, strip);
  seconds(&mut h, 0.5);
  assert_eq!(word(&h.state().app), Some(block), "it has its second");
  until(&mut h, "a lively one", &|a| word(a).is_some_and(|w| w.y > 90));
  // a word whose cells change stays when the pointer leaves it, though others change more
  go(&mut h, quiet);
  until(&mut h, "a pulsar's word", &|a| word(a) == Some(quiet));
  hover(&mut h, strip);
  seconds(&mut h, 1.8);
  assert_eq!(word(&h.state().app), Some(quiet), "lively, and left");
  // over cells where nothing lives: the same
  let empty = at_cell(&h.state().app, (110, 50));
  hover(&mut h, empty);
  seconds(&mut h, 0.5);
  assert_eq!(word(&h.state().app), Some(quiet));
  // the word under the pointer dies: a second later another takes its place
  go(&mut h, block);
  until(&mut h, "the block's word again", &|a| word(a) == Some(block));
  h.state().app.session.with(|u| u.set_cells(&[((0, 0), 0), ((1, 0), 0), ((0, 1), 0), ((1, 1), 0)]));
  seconds(&mut h, 0.5);
  assert_eq!(word(&h.state().app), Some(block), "nothing in it, and it may come back");
  until(&mut h, "one that lives", &|a| word(a).is_some_and(|w| w.y > 90));
}

/// A visual of the cells in view writes one word's values: alone on the board, it follows a word as
/// the word's own visuals do, and with an undocked one the pointer in its window keeps the word.
/// spec: vis.live
/// spec: frame.panel-undock
#[test]
fn a_visual_of_the_cells_in_view_follows_a_word_by_itself_and_one_in_a_window_is_read_there() {
  use common::vis::at_cell;
  use ghl_ui::app::PointerCmd;
  let mut a = still_and_lively("view", VisId::WireShare);
  let word = |a: &App| a.visuals.got.get(&Fetch::View).and_then(|g| g.data.downcast_ref::<ghl_ui::vis::ViewData>()).filter(|d| d.why.is_none()).map(|d| d.word);
  let point = |a: &mut App, c: Option<(i64, i64)>| {
    let at = c.map(|c| at_cell(a, c));
    a.apply(Command::Pointer(PointerCmd::Move(at, at.is_some())));
  };
  // standing, with no pointer: the fullest; and the pointer's
  wait(&mut a, Duration::from_secs(20), |a, _| word(a).is_some_and(|w| w.1 > 90)).expect("a word of a pulsar's");
  point(&mut a, Some((1, 0)));
  wait(&mut a, Duration::from_secs(10), |a, _| word(a) == Some((0, 0))).expect("the block's, under the pointer");
  // over cells where nothing lives, word after word: nothing is read again for it
  let at = a.visuals.got[&Fetch::View].at;
  for x in 0..6 {
    point(&mut a, Some((60 + 20 * x, 50)));
    wait(&mut a, Duration::from_millis(60), |_, _| false);
  }
  assert_eq!((word(&a), a.visuals.got[&Fetch::View].at), (Some((0, 0)), at), "the view's cells copied once");
  point(&mut a, Some((1, 0)));
  // running: kept while the pointer is on it, and given up a second after
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_millis(1600), |_, _| false);
  assert_eq!(word(&a), Some((0, 0)), "still, under the pointer");
  // (its own window: the pointer is in it, not in the main one)
  let id = PanelId::Vis(VisId::WireShare);
  a.apply(Command::Panel(PanelCmd::Button(id, "undock")));
  a.apply(Command::Panel(PanelCmd::Window(id, egui::vec2(900.0, 500.0))));
  point(&mut a, None);
  a.apply(Command::Panel(PanelCmd::Over(id, true)));
  wait(&mut a, Duration::from_millis(1600), |_, _| false);
  assert_eq!(word(&a), Some((0, 0)), "still, and read in its window");
  a.apply(Command::Panel(PanelCmd::Over(id, false)));
  wait(&mut a, Duration::from_secs(10), |a, _| word(a).is_some_and(|w| w.1 > 90)).expect("a lively one");
  // docked again with the pointer in its window: the window is gone, and the pointer with it
  a.apply(Command::Panel(PanelCmd::Over(id, true)));
  a.apply(Command::Panel(PanelCmd::Button(id, "undock")));
  point(&mut a, Some((1, 0)));
  wait(&mut a, Duration::from_secs(10), |a, _| word(a) == Some((0, 0))).expect("the block's again");
  point(&mut a, None);
  wait(&mut a, Duration::from_secs(10), |a, _| word(a).is_some_and(|w| w.1 > 90)).expect("given up, a second after");
}
