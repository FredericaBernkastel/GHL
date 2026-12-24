//! A frame rendered off screen and read back (ui/spec.html, How it is built and held: the
//! instruments): every pixel of the viewport against the universe's own cells.

use crate::common;

use std::time::Duration;

use common::{e2e::*, *};
use ghl::Rect;
use ghl_ui::app::{palette_of, Command};

/// The pixels where no chrome lies over the universe and no ruler, every seventh.
fn sample(app: &ghl_ui::app::App) -> Vec<(u32, u32)> {
  let s = app.scale;
  let f = app.layout.free.shrink(4.0);
  // the rulers' ticks and numbers: 16 points under the strip, 16 in from the left edge
  let ruler = ghl_ui::layout::STRIP + 16.0;
  let mut v = Vec::new();
  let (x0, y0, x1, y1) = ((f.min.x.max(16.0) * s) as u32, (f.min.y.max(ruler) * s) as u32, (f.max.x * s) as u32, (f.max.y * s) as u32);
  for y in (y0..y1).step_by(7) {
    for x in (x0..x1).step_by(7) {
      v.push((x, y));
    }
  }
  v
}

fn check(device_frames: bool) {
  let mut app = app();
  // the chrome's halo lies over the cells near it (`light.halo`), the empty ones stand on the kit's
  // ground (`light.ground`), and from four pixels a cell the lattice lies on their first pixels
  // (`scale.grid`): the cells' own colours are read without any of them
  app.settings.light.halo = false;
  app.settings.light.ground = false;
  app.settings.scale.grid = false;
  // (and the reticle, which the universe wears while it has the focus)
  app.focus = ghl_ui::app::Focus::Panel(ghl_ui::board::PanelId::Readout);
  let (mut h, rs) = harness(app);
  if device_frames {
    let ctx = ghl::GpuContext::from_device(rs.device.clone(), rs.queue.clone(), rs.adapter.get_info());
    h.state().app.session.set_frame_device(Some(ctx));
  }
  // a hundred generations on, paused
  h.state_mut().app.apply(Command::value("run.step-n", "100"));
  {
    let w = h.state_mut();
    let (pw, ph) = w.app.viewport_px();
    let want = w.app.view.placed(pw, ph).view;
    wait(&mut w.app, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 100 && f.view == want && f.gpu.is_some() == device_frames)
      .expect("the frame of generation 100");
  }
  h.run_steps(3);
  prepare(&mut h, &rs);
  let img = h.render().expect("a render");
  let a = &h.state().app;
  let f = a.session.frame();
  assert_eq!(f.gpu.is_some(), device_frames, "the frame was made where it was asked");
  let (pw, ph) = a.viewport_px();
  let p = a.view.placed(pw, ph);
  let v = f.view;
  let rect = Rect::new(v.x, v.y, v.w as u64, v.h as u64);
  let states = a.session.with(move |u| {
    let mut out = vec![0u8; (rect.w * rect.h) as usize];
    u.read_region(rect, &mut out);
    out
  });
  let palette = palette_of(&a.doc.rule);
  let mut checked = 0;
  for (x, y) in sample(a) {
    let i = ((x as f64 + 0.5 - p.px0) / p.cell_px).floor();
    let j = ((y as f64 + 0.5 - p.py0) / p.cell_px).floor();
    if i < 0.0 || j < 0.0 || i >= v.w as f64 || j >= v.h as f64 {
      continue;
    }
    let s = states[j as usize * v.w as usize + i as usize];
    let want = palette[s as usize];
    let got = img.get_pixel(x, y).0;
    for c in 0..3 {
      assert!(
        (got[c] as i32 - want[c] as i32).abs() <= 2,
        "pixel {x},{y}: cell {i},{j} of state {s} is {want:?}, drawn {got:?} ({})",
        if device_frames { "frames on the device" } else { "frames cut on the host" }
      );
    }
    checked += 1;
  }
  assert!(checked > 10_000, "enough of the viewport was read: {checked} pixels");
}

/// spec: view.cells
#[test]
fn every_pixel_has_its_cells_colour_from_frames_cut_on_the_host() {
  check(false);
}

/// spec: view.cells
#[test]
fn every_pixel_has_its_cells_colour_from_frames_made_on_the_device() {
  check(true);
}

/// The window drawn twice at one moment, by what is seen of it and whole (`Resources::whole`): the same
/// picture, pixel for pixel; and it.
fn drawn_both_ways(h: &mut egui_kittest::Harness<'static, World>, rs: &egui_wgpu::RenderState, what: &str) -> image::RgbaImage {
  let mut draw = |whole: bool| {
    if let Some(r) = rs.renderer.write().callback_resources.get_mut::<ghl_ui::compose::gpu::Resources>() {
      r.whole = whole;
    }
    prepare(h, rs);
    drawn_again(h, rs)
  };
  // (what changed since the picture before is drawn, and has its light, by the first of three)
  draw(false);
  let (part, whole) = (draw(false), draw(true));
  let off: Vec<(u32, u32)> = part.enumerate_pixels().zip(whole.pixels()).filter(|((_, _, a), b)| a != b).map(|((x, y, _), _)| (x, y)).collect();
  assert!(off.is_empty(), "{what}: {} pixels differ, the first at {:?}: {:?} against {:?}", off.len(), off[0], part.get_pixel(off[0].0, off[0].1), whole.get_pixel(off[0].0, off[0].1));
  part
}

/// The chrome's halo is made and drawn where the chrome is, and the universe is blurred under the plates alone: the card has
/// the rest for the engines. No pixel is another for it, whatever chrome there is and wherever.
/// spec: light.halo
#[test]
fn the_halo_and_the_backdrop_made_where_they_are_seen_are_those_made_over_the_whole_window() {
  use ghl_ui::{
    app::PanelCmd,
    layout::{PanelId, Shown},
  };
  let halo_is_there = |a: &image::RgbaImage, h: &mut egui_kittest::Harness<'static, World>, rs: &egui_wgpu::RenderState| {
    h.state_mut().app.settings.light.halo = false;
    prepare(h, rs);
    let without = drawn_again(h, rs);
    h.state_mut().app.settings.light.halo = true;
    a.pixels().zip(without.pixels()).filter(|(a, b)| a != b).count()
  };
  // the board as shipped, at two sizes and at a display's scale of 150 %
  for (w, height, scale) in [(1920.0, 1080.0, 1.0), (2560.0, 1440.0, 1.0), (1280.0, 720.0, 1.5)] {
    let app = ghl_ui::app::App::new(ghl_ui::app::AppConfig { size: vec(w, height), scale, engines: ghl::Config::cpu(), ..Default::default() });
    let (mut h, rs) = harness(app);
    h.run_steps(4);
    let what = format!("the board as shipped at {w} × {height}, {scale} pixels a point");
    let a = drawn_both_ways(&mut h, &rs, &what);
    let n = halo_is_there(&a, &mut h, &rs);
    assert!(n > 10_000, "guard: the halo is there: {n} pixels");
    // and with a mark read, its tip over everything
    let network = PanelId::Vis(ghl_ui::vis::VisId::Network);
    wait(&mut h.state_mut().app, Duration::from_secs(30), |a, _| a.visual_draws().iter().any(|d| d.id == ghl_ui::vis::VisId::Network && d.got.is_some())).expect("the network's data");
    h.state_mut().app.apply(Command::Panel(PanelCmd::Focus(network)));
    press(&mut h.state_mut().app, ghl_ui::keys::Key::Right);
    h.run_steps(2);
    assert!(h.state().app.reads(None).tip.is_some(), "guard: a mark of the network is read");
    drawn_both_ways(&mut h, &rs, &format!("{what}, a mark read"));
  }
  // the readout alone, the cell cursor's reticle far from it: what the renderer draws over the whole window has its halo too
  let mut app = app_sized(1920.0, 1080.0);
  for id in PanelId::all().filter(|&p| p != PanelId::Readout) {
    if app.settings.board.panel(id).shown != Shown::Closed {
      app.apply(Command::Panel(PanelCmd::Button(id, "close")));
    }
  }
  let middle = app.placed().view;
  app.cursor = Some((middle.x + middle.w as i64 * 3 / 4, middle.y + middle.h as i64 * 3 / 4));
  let (mut h, rs) = harness(app);
  h.run_steps(4);
  let a = drawn_both_ways(&mut h, &rs, "the readout alone, and the cursor");
  assert!(halo_is_there(&a, &mut h, &rs) > 1000, "guard: the halo is there");
}

/// The chrome is drawn in few draws (`compose::join`), and no pixel is another for it than drawn as egui cuts it: the board as shipped,
/// what opens over it, panels over one another, at scales with pixels a point that are no whole number, and in HDR.
/// spec: view.rate
#[test]
fn the_chrome_drawn_in_few_draws_is_the_one_egui_cuts() {
  use ghl_ui::{
    app::{pages::Section, PanelCmd},
    layout::PanelId,
  };
  let same = |h: &mut egui_kittest::Harness<'static, World>, rs: &egui_wgpu::RenderState, what: &str| -> [usize; 2] {
    h.run_steps(3);
    let [(few, a), (many, b)] = joined_and_apart(h, rs);
    let off = a.iter().zip(&b).filter(|(a, b)| a != b).count();
    assert!(a.len() == b.len() && off == 0, "{what}: {off} bytes of {} differ", a.len());
    [few, many]
  };
  for (w, height, scale, hdr) in [(1920.0, 1080.0, 1.0, false), (1536.0, 864.0, 1.25, false), (1920.0, 1080.0, 1.0, true)] {
    let mut app = ghl_ui::app::App::new(ghl_ui::app::AppConfig { size: vec(w, height), scale, engines: ghl::Config::cpu(), ..Default::default() });
    if hdr {
      app.apply(Command::Display(ghl_ui::app::light::Display::hdr(1000.0, 200.0)));
    }
    let (mut h, rs) = if hdr { harness_hdr(app) } else { harness(app) };
    let what = |s: &str| format!("{s} at {w} × {height}, {scale} pixels a point{}", if hdr { ", in HDR" } else { "" });
    let [few, many] = same(&mut h, &rs, &what("the board as shipped"));
    // (each is recorded, checked and sent in every frame: with an icon to a texture they were 209, a third of a frame's work)
    assert!(few <= 100 && few < many, "the board as shipped in {few} draws, of {many}");
    // a panel over others, its corners across theirs
    let r = h.state().app.layout.panels.iter().find(|p| p.id == PanelId::Dial).expect("the dial").rect;
    let head = r.center_top() + egui::vec2(0.0, 8.0);
    for c in [PanelCmd::Begin(PanelId::Dial, ghl_ui::board::Edges::MOVE, head), PanelCmd::To(head + egui::vec2(-250.0, 40.0), ghl_ui::gesture::Snapping::Off), PanelCmd::End] {
      h.state_mut().app.apply(Command::Panel(c));
    }
    let now = h.state().app.layout.panels.iter().find(|p| p.id == PanelId::Dial).expect("the dial").rect;
    assert!(now.min.x < r.min.x - 100.0, "guard: the dial is moved: {r:?} to {now:?}");
    same(&mut h, &rs, &what("the dial over the readout"));
    h.state_mut().app.apply(Command::act("keys.palette"));
    same(&mut h, &rs, &what("the palette"));
    press(&mut h.state_mut().app, ghl_ui::keys::Key::Escape);
    // (a window opened over the chrome stands apart from it, with no halo of its own)
    h.state_mut().app.settings_at(Section::Light);
    same(&mut h, &rs, &what("the settings"));
    press(&mut h.state_mut().app, ghl_ui::keys::Key::Escape);
    h.state_mut().app.apply(Command::act("rules.open"));
    same(&mut h, &rs, &what("the Rules window"));
  }
}

/// The frame in which a visual's new data are drawn has work enough: on a fast display the halo is made in the one after it. It is put off by
/// no more than one interval, not at all where the next frame is far off, and where none would follow one is owed for it.
/// spec: light.halo
#[test]
fn the_halo_waits_for_the_frame_after_the_one_that_draws_a_visual_anew() {
  use ghl_ui::{app::PanelCmd, compose::halo::EVERY, layout::PanelId, vis::VisId};
  let mut a = app_sized(1280.0, 720.0);
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::Word))));
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  prepare(&mut h, &rs);
  let drawn = |rs: &egui_wgpu::RenderState| rs.renderer.read().callback_resources.get::<ghl_ui::compose::gpu::Resources>().and_then(|r| r.visual_made(VisId::Word));
  // another word's data, and the app a moment on: its body is drawn anew
  let anew = |h: &mut egui_kittest::Harness<'static, World>| {
    let a = &mut h.state_mut().app;
    let of = |a: &ghl_ui::app::App| a.visual_draws().iter().find(|d| d.id == VisId::Word).and_then(|d| d.got.as_ref().map(|g| g.generation));
    // (against the data it has: they may be a generation ahead of the newest frame, and a step asked for then would not be waited for)
    let had = of(a);
    a.apply(Command::act("run.step"));
    wait(a, Duration::from_secs(10), |a, _| of(a) > had).expect("the word's data of the next generation");
  };
  anew(&mut h);
  let mut t = 10.0;
  assert_eq!(frame_at(&mut h, &rs, t, 3600.0), (Some(t), false), "made with the first frame of its clock");
  // (frames 2 ms apart)
  let due = t + EVERY + 0.0005;
  assert_eq!(frame_at(&mut h, &rs, due - 0.002, 0.0).0, Some(t), "not due yet");
  let was = drawn(&rs);
  anew(&mut h);
  assert_eq!(frame_at(&mut h, &rs, due, due), (Some(t), true), "due, but not in the frame that draws the visual: owed");
  assert_ne!(drawn(&rs), was, "guard: it was drawn anew in that frame");
  t = due + 0.002;
  assert_eq!(frame_at(&mut h, &rs, t, 3600.0), (Some(t), false), "in the next one");
  // a visual drawn anew in every frame puts it off by one interval, and no longer
  let mut at = t;
  while at + 0.002 < t + 2.0 * EVERY {
    at += 0.002;
    anew(&mut h);
    assert_eq!(frame_at(&mut h, &rs, at, 0.0).0, Some(t), "{} s after", at - t);
  }
  anew(&mut h);
  at += 0.002;
  assert_eq!(frame_at(&mut h, &rs, at, 3600.0), (Some(at), false));
  // on a display of 100 Hz every frame is due, and has the time: made in each, whatever else it draws
  for k in 1..4 {
    anew(&mut h);
    let t = at + 0.01 * k as f64;
    assert_eq!(frame_at(&mut h, &rs, t, 3600.0), (Some(t), false));
  }
}

/// The marks over the cells and along the window's edges are made when one of them is another, and stand between: whatever changed, or
/// came before them in their buffer, they are those a window has that makes them at every frame.
/// spec: view.cursor
#[test]
fn the_marks_kept_from_frame_to_frame_are_those_made_at_each() {
  let (mut h, rs) = harness(app_sized(1280.0, 720.0));
  h.run_steps(4);
  prepare(&mut h, &rs);
  let mut before: Option<image::RgbaImage> = None;
  // (egui builds nothing between: it is what lets them stand)
  let mut same = |h: &mut egui_kittest::Harness<'static, World>, what: &str, moves: bool| {
    let mut draw = |whole: bool| {
      if let Some(r) = rs.renderer.write().callback_resources.get_mut::<ghl_ui::compose::gpu::Resources>() {
        r.whole = whole;
      }
      prepare_after(h, &rs, false);
      drawn_again(h, &rs)
    };
    let kept = [draw(false), draw(false)];
    let made = draw(true);
    for (k, a) in kept.iter().enumerate() {
      let off = a.pixels().zip(made.pixels()).filter(|(a, b)| a != b).count();
      assert!(off == 0, "{what}, frame {k}: {off} pixels differ");
    }
    assert_eq!(before.as_ref().is_none_or(|b| *b != made), moves, "guard: {what}");
    before = Some(made);
  };
  same(&mut h, "as opened", true);
  same(&mut h, "nothing changed", false);
  let at = |h: &egui_kittest::Harness<'static, World>| {
    let v = h.state().app.placed().view;
    (v.x + v.w as i64 / 2, v.y + v.h as i64 / 2)
  };
  let (x, y) = at(&h);
  h.state_mut().app.cursor = Some((x + 40, y - 25));
  same(&mut h, "a cell cursor", true);
  h.state_mut().app.cursor = Some((x + 41, y - 25));
  same(&mut h, "a cell on", true);
  // the universe without the focus: no reticle, and the cursor in another colour
  h.state_mut().app.focus = ghl_ui::app::Focus::Panel(ghl_ui::board::PanelId::Readout);
  same(&mut h, "the focus elsewhere", true);
  h.state_mut().app.focus = ghl_ui::app::Focus::Universe;
  same(&mut h, "and back", true);
  // an overlay's marks before them in the buffer, and gone again
  h.state_mut().app.apply(Command::act("overlay.bbox"));
  {
    let a = &mut h.state_mut().app;
    wait(a, Duration::from_secs(10), |a, f| !f.layers.is_empty() && !a.overlay_draws().is_empty()).expect("the box's layer");
  }
  same(&mut h, "an overlay on", true);
  h.state_mut().app.cursor = Some((x - 60, y + 30));
  same(&mut h, "the cursor under it", true);
  h.state_mut().app.apply(Command::act("overlay.bbox"));
  same(&mut h, "the overlay off", true);
  // the rulers' ticks elsewhere, and none
  h.state_mut().app.view.pan_px(37.0, 21.0);
  same(&mut h, "panned", true);
  h.state_mut().app.clean = true;
  same(&mut h, "the clean view", true);
}

/// Frames of the GPU's own grid, whose states are gathered 32 cells at a time from its bit-planes and whose cells of whole
/// pixels a shader of their own draws: the same pixels as gathered a cell at a time and drawn by the general one, wherever
/// the view's corner lies in the grid's words, and where the view goes past the grid.
/// spec: view.cells
#[test]
fn a_frame_of_the_gpus_grid_drawn_by_its_bit_planes_is_the_frame_drawn_cell_by_cell() {
  use common::gpu::Offscreen;
  const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
  // the counter's cells given to a universe on the GPU of the drawing's device
  let app = |px: u32, x: i64, y: i64| {
    let mut a = ghl_ui::app::App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec(301.0, 203.0), engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
    a.view = ghl_ui::app::ViewState::centred(x, y, ghl_ui::app::Scale::Px(px));
    a.send_view();
    settle(&mut a);
    a
  };
  let a = app(1, 95, 98);
  let mut off = Offscreen::new(&a, F16);
  if off.info.device_type == wgpu::DeviceType::Cpu {
    eprintln!("no GPU, skipping");
    return;
  }
  let ctx = ghl::GpuContext::from_device(off.device.clone(), off.queue.clone(), off.info.clone());
  let config = ghl::Config { engines: ghl::Engines::Gpu, calibrate: false, regime: Some(ghl::Regime::PlainCells), detect_cycles: false, ..ghl::Config::default() };
  let mut u = ghl::Universe::with_gpu(a.doc.rule.clone(), config, ctx.clone()).expect("the GPU's kernels");
  let all = Rect::new(-16, -16, 256, 256);
  let cells = a.session.with(move |u| {
    let mut out = vec![0u8; (all.w * all.h) as usize];
    u.read_region(all, &mut out);
    out
  });
  u.load(&ghl::Pattern::Cells(ghl::Grid { w: all.w as usize, h: all.h as usize, cells }), (all.x, all.y)).expect("the cells load");
  let mut store = ghl::FrameStore::new(ctx).expect("a store of frames");
  let mut whole = Offscreen::on(&off);
  whole.res.whole = true;
  let (mut seq, mut live) = (0, 0);
  // (each view twice, 48 generations apart: what changed between glows)
  for (px, dx, dy) in [(1, 0, 0), (1, 1, 0), (1, 3, 2), (1, 31, 0), (1, 32, 5), (1, 33, 0), (1, 900, 0), (1, -700, -900), (4, 2, 1), (5, -7, 3)] {
    let mut a = app(px, 95 + dx, 98 + dy);
    let v = a.placed().view;
    for k in 0..2 {
      u.step(48);
      assert!(u.holder().on_gpu(), "the GPU holds the state: {:?}", u.holder());
      let gf = u.device_frame(Rect::new(v.x, v.y, v.w as u64, v.h as u64), &mut store).expect("a frame on the device");
      assert_eq!(gf.layout, ghl::FrameLayout::Cells);
      seq += 1;
      let frame = std::sync::Arc::new(ghl::live::Frame {
        seq,
        generation: u.generation(),
        view: v,
        pixels: ghl::live::Pixels::Cells(Vec::new()),
        layers: Vec::new(),
        holder: u.holder(),
        render: Duration::ZERO,
        at: std::time::Instant::now(),
        gpu: Some(gf),
        blend: None,
      });
      a.tick(1.0 + 0.01 * k as f64);
      let (p, w) = (off.render_frame(&mut a, frame.clone()), whole.render_frame(&mut a, frame));
      let differ = p.px.iter().zip(&w.px).filter(|(a, b)| a != b).count();
      assert_eq!(differ, 0, "{px} pixels a cell, the view {dx}, {dy} cells off, drawing {k}: pixels that differ");
      live += p.px.iter().filter(|c| c[0].max(c[1]).max(c[2]) > 0.2).count();
    }
  }
  assert!(live > 5000, "guard: live cells were drawn: {live} pixels");
}

/// A frame uploaded and never shown, as while the window is being resized and gives nothing to draw into, leaves nothing behind: each
/// picture after it is that of a drawing that never had it, whatever that frame was the first to bring, and however its cells come to the
/// device.
/// spec: frame.resize
/// spec: light.activity
#[test]
fn a_frame_that_was_never_shown_leaves_nothing_behind() {
  use common::gpu::{hdr_app, Offscreen};
  use ghl_ui::app::{App, Scale, ViewState};
  type Change = (&'static str, fn(&mut App));
  let changes: [Change; 7] = [
    ("nothing", |_| {}),
    ("a generation on", |a| {
      let g = a.session.status().generation + 16;
      a.apply(Command::value("run.step-n", "16"));
      wait(a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == g).expect("stepped");
    }),
    ("the view on", |a| {
      a.view.pan_cells(8, 4);
      a.send_view();
    }),
    ("other colours", |a| {
      a.settings.light.dark_states.insert(a.doc.rule.name().to_string(), vec![1]);
    }),
    ("a higher paper white", |a| a.settings.light.paper = Some(300.0)),
    ("the view nearer", |a| a.apply(Command::act("view.in"))),
    ("the view farther", |a| a.apply(Command::act("view.out"))),
  ];
  let pentomino = scratch("pentomino-lost.rle", b"x = 3, y = 3, rule = B3/S23\nb2o$2o$bo!\n");
  // (the last two are sent to the device a part a draw: more than two megabytes of counts, and of counts and colours)
  let of = [
    ("cells of two states", &pentomino, (0, 0), (320.0, 180.0), Scale::Px(2)),
    ("cells of many", &ghl_ui::patterns::counter(), (95, 98), (320.0, 180.0), Scale::Px(1)),
    ("blocks of two states", &pentomino, (0, 0), (320.0, 180.0), Scale::Cells(1)),
    ("blocks of many", &ghl_ui::patterns::counter(), (95, 98), (320.0, 180.0), Scale::Cells(1)),
    ("blocks of two states in parts", &pentomino, (0, 0), (1200.0, 700.0), Scale::Cells(1)),
    ("blocks of many in parts", &ghl_ui::patterns::counter(), (95, 98), (1200.0, 700.0), Scale::Cells(1)),
  ];
  for (cells, path, (x, y), (w, h), scale) in of {
    let mut a = hdr_app(path, w, h);
    a.apply(Command::value("run.step-n", "64"));
    wait(&mut a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == 64).expect("stepped");
    a.view = ViewState::centred(x, y, scale);
    a.send_view();
    settle(&mut a);
    let mut off = Offscreen::new(&a, wgpu::TextureFormat::Rgba16Float);
    // (drawn whole at every frame, and given none up)
    let mut never = Offscreen::on(&off);
    never.res.whole = true;
    let (mut t, mut parts, mut lit) = (1.0, 0, 0);
    for (k, (what, change)) in changes.into_iter().enumerate() {
      change(&mut a);
      settle(&mut a);
      for _ in 0..1 + k % 3 {
        t += 0.013;
        a.tick(t);
        let f = a.session.frame();
        off.give_up(&mut a, f);
      }
      // (what falls back from its flash began to at its own time where one of the two had a part less: that is let go by)
      for n in 0..12 {
        t += if n < 9 { 0.013 } else { 0.6 };
        a.tick(t);
        let (p, w) = (off.render(&mut a), never.render(&mut a));
        parts = parts.max(off.res.parts);
        if off.res.parts > 1 && n < 10 {
          continue;
        }
        let differ = p.px.iter().zip(&w.px).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{cells}, {what}, {} given up, drawing {n} after them: pixels that differ", 1 + k % 3);
        lit += p.px.iter().filter(|c| c[0].max(c[1]).max(c[2]) > 0.05).count();
      }
    }
    assert_eq!(parts > 1, cells.ends_with("in parts"), "guard: {cells} were sent in {parts}");
    assert!(lit > 1000, "guard: {cells} are there: {lit} pixels");
  }
}

/// The same of frames made on the device, of the GPU's own grid: its cells, and its blocks, which the frame's own commands bring.
/// spec: frame.resize
/// spec: scale.device
#[test]
fn a_frame_of_the_gpus_that_was_never_shown_leaves_nothing_behind() {
  use common::gpu::{hdr_app, Offscreen};
  use ghl_ui::app::{Scale, ViewState};
  let mut a = hdr_app(&ghl_ui::patterns::counter(), 640.0, 360.0);
  let mut off = Offscreen::new(&a, wgpu::TextureFormat::Rgba16Float);
  if off.info.device_type == wgpu::DeviceType::Cpu {
    eprintln!("no GPU, skipping");
    return;
  }
  let ctx = ghl::GpuContext::from_device(off.device.clone(), off.queue.clone(), off.info.clone());
  let config = ghl::Config { engines: ghl::Engines::Gpu, calibrate: false, regime: Some(ghl::Regime::PlainCells), detect_cycles: false, ..ghl::Config::default() };
  let mut u = ghl::Universe::with_gpu(a.doc.rule.clone(), config, ctx.clone()).expect("the GPU's kernels");
  let all = Rect::new(-16, -16, 256, 256);
  let cells = a.session.with(move |u| {
    let mut out = vec![0u8; (all.w * all.h) as usize];
    u.read_region(all, &mut out);
    out
  });
  u.load(&ghl::Pattern::Cells(ghl::Grid { w: all.w as usize, h: all.h as usize, cells }), (all.x, all.y)).expect("the cells load");
  let mut store = ghl::FrameStore::new(ctx).expect("a store of frames");
  let mut never = Offscreen::on(&off);
  never.res.whole = true;
  let pal = a.linear_palette();
  let (mut t, mut seq, mut lit) = (1.0, 0, 0);
  // (cells, blocks, blocks, cells, blocks: each kind after itself and after the other)
  for (k, scale) in [Scale::Px(1), Scale::Cells(1), Scale::Cells(1), Scale::Px(2), Scale::Cells(2)].into_iter().enumerate() {
    a.view = ViewState::centred(95, 98, scale);
    u.step(48);
    let v = a.placed().view;
    let gpu = if v.level == 0 {
      u.device_frame(Rect::new(v.x, v.y, v.w as u64, v.h as u64), &mut store)
    } else {
      u.device_blocks(ghl::Blocks { bx0: v.x, by0: v.y, level: v.level, nx: v.w, ny: v.h }, &mut store, Some(&pal[..]))
    };
    let gpu = Some(gpu.expect("a frame on the device"));
    let pixels = if v.level == 0 { ghl::live::Pixels::Cells(Vec::new()) } else { ghl::live::Pixels::Colours { live: Vec::new(), mean: Vec::new() } };
    seq += 1;
    let at = std::time::Instant::now();
    let frame = std::sync::Arc::new(ghl::live::Frame { seq, generation: u.generation(), view: v, pixels, layers: Vec::new(), holder: u.holder(), render: Duration::ZERO, at, gpu, blend: None });
    for _ in 0..1 + k % 2 {
      t += 0.013;
      a.tick(t);
      off.give_up(&mut a, frame.clone());
    }
    for n in 0..6 {
      t += 0.013;
      a.tick(t);
      let (p, w) = (off.render_frame(&mut a, frame.clone()), never.render_frame(&mut a, frame.clone()));
      let differ = p.px.iter().zip(&w.px).filter(|(a, b)| a != b).count();
      assert_eq!(differ, 0, "{scale:?}, the frame {k}, {} given up, drawing {n} after them: pixels that differ", 1 + k % 2);
      lit += p.px.iter().filter(|c| c[0].max(c[1]).max(c[2]) > 0.2).count();
    }
  }
  assert!(lit > 5000, "guard: live cells were drawn: {lit} pixels");
}

/// A frame that needed a larger buffer for its cells is given up, and the next one comes in parts: the one on screen, drawn till that is
/// all there, still has its cells.
/// spec: frame.resize
/// spec: scale.device
#[test]
fn the_frame_shown_keeps_its_cells_where_a_larger_one_was_given_up() {
  use common::gpu::{hdr_app, Offscreen};
  use ghl::live::{Frame, Pixels, View};
  use ghl_ui::app::{Scale, ViewState};
  let mut a = hdr_app(&ghl_ui::patterns::counter(), 640.0, 360.0);
  a.view = ViewState::centred(95, 98, Scale::Cells(1));
  let v = a.placed().view;
  let mut off = Offscreen::new(&a, wgpu::TextureFormat::Rgba16Float);
  if off.info.device_type == wgpu::DeviceType::Cpu {
    eprintln!("no GPU, skipping");
    return;
  }
  // blocks of four cells, some with two that live
  let counts = |w: u32, h: u32| Pixels::Counts((0..h).flat_map(|y| (0..w).map(move |x| ((x / 7 + y / 5) % 3 == 0) as u32 * 2)).collect());
  let frame = |seq: u64, view: View, pixels: Pixels, gpu: Option<ghl::GpuFrame>| {
    let at = std::time::Instant::now();
    std::sync::Arc::new(Frame { seq, generation: seq, view, pixels, layers: Vec::new(), holder: ghl::EngineKind::Host, render: Duration::ZERO, at, gpu, blend: None })
  };
  let shown = frame(1, v, counts(v.w, v.h), None);
  // one of the GPU's own blocks, more of them than the buffer has room for
  let ctx = ghl::GpuContext::from_device(off.device.clone(), off.queue.clone(), off.info.clone());
  let config = ghl::Config { engines: ghl::Engines::Gpu, calibrate: false, regime: Some(ghl::Regime::PlainCells), detect_cycles: false, ..ghl::Config::default() };
  let mut u = ghl::Universe::with_gpu(a.doc.rule.clone(), config, ctx.clone()).expect("the GPU's kernels");
  u.load(&ghl::Pattern::Cells(ghl::Grid { w: 2, h: 1, cells: vec![9, 9] }), (0, 0)).expect("the cells load");
  u.step(8);
  let mut store = ghl::FrameStore::new(ctx).expect("a store of frames");
  let large = View { w: 1280, h: 900, ..v };
  let gpu = u.device_blocks(ghl::Blocks { bx0: large.x, by0: large.y, level: large.level, nx: large.w, ny: large.h }, &mut store, None).expect("a frame on the device");
  let large = frame(2, large, Pixels::Counts(Vec::new()), Some(gpu));
  let parts = View { w: 1024, h: 768, ..v };
  let parts = frame(3, parts, counts(1024, 768), None);
  let mut never = Offscreen::on(&off);
  let mut t = 1.0;
  let mut both = |a: &mut ghl_ui::app::App, f: &std::sync::Arc<Frame>, what: &str| {
    t += 0.013;
    a.tick(t);
    let (p, w) = (off.render_frame(a, f.clone()), never.render_frame(a, shown.clone()));
    assert!(w.px.iter().filter(|c| c[0].max(c[1]).max(c[2]) > 0.2).count() > 20_000, "guard: live blocks are drawn");
    assert_eq!(p.px.iter().zip(&w.px).filter(|(a, b)| a != b).count(), 0, "{what}: pixels that differ");
    if what != "the first" {
      assert!(off.res.sending(), "guard: the next frame is still being sent");
    } else {
      off.give_up(a, large.clone());
    }
  };
  both(&mut a, &shown, "the first");
  both(&mut a, &parts, "the frame shown, while the next one is sent");
}

/// Where the view stands, an entry whose state, fall and light are what they were is not written again. Every picture is
/// that of a drawing that writes each of them at every frame, through all that changes a cell's light.
/// spec: light.activity
#[test]
fn cells_left_as_they_stand_are_lit_as_if_each_was_lit_anew() {
  use common::gpu::{hdr_app, Offscreen};
  use ghl_ui::app::{overlays::Ov, App, Scale, ViewState};
  type Change = (&'static str, fn(&mut App));
  let stepped = |a: &mut App, n: u64| {
    let g = a.session.status().generation + n;
    a.apply(Command::value("run.step-n", &n.to_string()));
    wait(a, Duration::from_secs(20), |a, f| a.long.is_none() && f.generation == g).expect("stepped");
  };
  let looked = |a: &mut App, s: Scale, x: i64, y: i64| {
    a.view = ViewState::centred(x, y, s);
    a.send_view();
    settle(a);
  };
  // a pattern of two states that lives long, and one of many
  let pentomino = scratch("pentomino.rle", b"x = 3, y = 3, rule = B3/S23\nb2o$2o$bo!\n");
  for (path, x, y, px, n) in [(pentomino, 1, 1, 3, 1), (ghl_ui::patterns::counter(), 95, 98, 1, 16)] {
    let mut a = hdr_app(&path, 320.0, 180.0);
    looked(&mut a, Scale::Px(px), x, y);
    let mut off = Offscreen::new(&a, wgpu::TextureFormat::Rgba16Float);
    // (as the window has it: a zoomed-out frame's gain follows it a draw later, over cells that stand)
    off.gain_after = true;
    let mut whole = Offscreen::on(&off);
    whole.res.whole = true;
    let changes: [Change; 15] = [
      ("nothing", |_| {}),
      ("the kit's ground", |a| a.settings.light.ground = true),
      ("a longer fall", |a| a.settings.light.fall = 0.4),
      ("a lower peak", |a| a.settings.light.peak = Some(500.0)),
      ("a higher paper white", |a| a.settings.light.paper = Some(300.0)),
      ("no glow of what changed", |a| a.settings.light.afterglow = false),
      ("the glow again", |a| a.settings.light.afterglow = true),
      ("no glow of a change into the first state", |a| {
        a.settings.light.dark_states.insert(a.doc.rule.name().to_string(), vec![0]);
      }),
      ("the changed cells marked", |a| a.overlay_on(Ov::Changed)),
      ("the view a cell on", |a| {
        a.view.pan_cells(1, 0);
        a.send_view();
      }),
      ("half a pixel on", |a| a.view.pan_px(0.5, 0.0)),
      ("cells blended", |a| {
        a.settings.scale.blend = true;
        a.session.set_blend(true);
      }),
      ("no longer", |a| {
        a.settings.scale.blend = false;
        a.session.set_blend(false);
      }),
      ("zoomed out", |a| a.apply(Command::value("view.scale", "2^1"))),
      ("and farther", |a| a.apply(Command::value("view.scale", "2^3"))),
    ];
    let mut t = 1.0;
    let mut glowed = 0;
    for (what, change) in changes {
      change(&mut a);
      settle(&mut a);
      for k in 0..12 {
        // (a generation every third frame: the frames between draw it again while its changes fall back, and the first two draw the
        // cells as they stand, the second in the gain that the first gave)
        if k % 3 == 2 {
          stepped(&mut a, n);
        }
        t += 0.013;
        a.tick(t);
        let (p, w) = (off.render(&mut a), whole.render(&mut a));
        let differ = p.px.iter().zip(&w.px).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{}, {what}, drawing {k}: pixels that differ", a.doc.name);
        glowed += p.px.iter().filter(|c| c[0].max(c[1]).max(c[2]) * 80.0 > 310.0).count();
      }
    }
    assert!(glowed > 1000, "guard: cells of {} glowed: {glowed} pixels", a.doc.name);
  }
}
