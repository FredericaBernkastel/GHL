//! What a frame costs the frames' thread, part by part, headless (ui/spec.html, How it is built and held: budgets, in
//! time). A diagnosis run by hand where the timing run says that the interface's share grew: it asserts nothing, for
//! its times are the machine's.
//!
//!     cargo test --release --offline --test frame_parts -- --ignored --nocapture
//!
//! `VIS=visrule.cells,viseng.holder` opens visuals beside the board as shipped.

mod common;

use std::{
  collections::BTreeMap,
  time::{Duration, Instant},
};

use common::e2e::*;
use egui::vec2;
use ghl_ui::{
  app::{probe::Presented, App, AppConfig, Command, PanelCmd},
  board::PanelId,
  compose::gpu::Resources,
  vis::VisId,
};

#[test]
#[ignore = "a diagnosis, by hand: times"]
fn the_parts_of_a_frame_timed() {
  const FRAMES: usize = 2500;
  let (rs, hooks) = gpu_render_state();
  let mut a = App::new(AppConfig { size: vec2(1920.0, 1080.0), hooks, ..Default::default() });
  for item in std::env::var("VIS").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
    a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::of_item(item).unwrap_or_else(|| panic!("no visual is {item}"))))));
  }
  a.apply(Command::Interval(Duration::from_millis(2)));
  a.apply(Command::act("run.max"));
  if !a.session.status().running {
    a.apply(Command::act("run.play"));
  }
  // (the chrome built once: its slots and its faces)
  let (mut h, rs) = harness_on(a, rs);
  h.run_steps(5);
  prepare(&mut h, &rs);
  let (t0, base) = (Instant::now(), h.state().app.now);
  let app = &mut h.state_mut().app;
  while t0.elapsed() < Duration::from_secs(4) {
    app.tick(base + t0.elapsed().as_secs_f64());
    std::thread::sleep(Duration::from_millis(2));
  }
  // (as many frames in the log as a run of ten seconds leaves there)
  let shown = |at: f64| Presented { at, late_ms: 2.0 + (at * 7919.0).sin() as f32, work_ms: 1.0, held_ms: 0.0, display_ms: 1.0, generation: 1, cause: None };
  for k in 0..5000 {
    app.apply(Command::Presented(shown(app.now - 10.0 + 0.002 * k as f64)));
  }
  println!("open: {:?}; {:?} holds the state", app.layout.panels.iter().filter(|p| p.seen()).map(|p| p.id.name()).collect::<Vec<_>>(), app.session.status().holder);
  // what egui draws, sent once as the program sends a build of it, and drawn at every frame
  let sd = egui_wgpu::ScreenDescriptor { pixels_per_point: 1.0, size_in_pixels: [1920, 1080] };
  let prims = h.ctx.tessellate(h.output().shapes.clone(), 1.0);
  let calls = prims.iter().filter(|p| matches!(p.primitive, egui::epaint::Primitive::Callback(_))).count();
  println!("egui's primitives: {}, of them {calls} the program's own; {} slots", prims.len(), h.state().out_slots.len());
  {
    let mut enc = rs.device.create_command_encoder(&Default::default());
    let mut r = rs.renderer.write();
    let user = r.update_buffers(&rs.device, &rs.queue, &mut enc, &prims, &sd);
    rs.queue.submit(user.into_iter().chain([enc.finish()]));
  }
  let target = rs.device.create_texture(&wgpu::TextureDescriptor {
    label: Some("the window"),
    size: wgpu::Extent3d { width: 1920, height: 1080, depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: rs.target_format,
    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
    view_formats: &[],
  });
  let view = target.create_view(&Default::default());
  let mut parts: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
  for _ in 0..FRAMES {
    let mut t = Instant::now();
    let mut lap = |parts: &mut BTreeMap<&str, Vec<f64>>, name: &'static str| {
      parts.entry(name).or_default().push(t.elapsed().as_secs_f64() * 1e3);
      t = Instant::now();
    };
    let app = &mut h.state_mut().app;
    let now = base + t0.elapsed().as_secs_f64();
    app.apply(Command::Presented(shown(app.now)));
    app.tick(now);
    lap(&mut parts, "under the lock: the tick");
    let (f, st) = app.frame();
    let d = app.dynamic(&f, &st);
    lap(&mut parts, "under the lock: the numbers");
    let v = (app.visual_draws(), app.reads(None), app.overlay_draws(), app.gate_mask(), app.vis_pics());
    lap(&mut parts, "under the lock: the visuals");
    drop((d, v));
    let live = live_of(&mut h);
    let mut ren = rs.renderer.write();
    let mut res = ren.callback_resources.remove::<Resources>().expect("the program's resources");
    let clock = || t0.elapsed().as_secs_f64();
    lap(&mut parts, "(the test's own)");
    res.upload(&rs.device, &rs.queue, &live, [1920, 1080], 1.0);
    lap(&mut parts, "upload: cells, numbers, lamps");
    let _ = res.overlays(&rs.device, &rs.queue, &live, [1920, 1080], 1.0, &clock);
    lap(&mut parts, "upload: overlays, rulers");
    let _ = res.visuals(&rs.device, &rs.queue, &live, 1.0, now, &clock);
    lap(&mut parts, "upload: visuals");
    let mut enc = rs.device.create_command_encoder(&Default::default());
    res.frame_passes(&rs.device, &mut enc, [1920, 1080]);
    ren.callback_resources.insert(res);
    lap(&mut parts, "passes: cells, backdrop");
    ghl_ui::compose::gpu::chrome_halo(&mut ren, &rs.device, &rs.queue, &mut enc, &prims, &sd, Some(now));
    lap(&mut parts, "passes: halo");
    {
      let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store };
      let to = Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops, depth_slice: None });
      let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("the window"), color_attachments: &[to], ..Default::default() }).forget_lifetime();
      ren.render(&mut pass, &prims, &sd);
    }
    drop(ren);
    lap(&mut parts, "passes: the window's");
    let cmd = enc.finish();
    lap(&mut parts, "submit: the commands finished");
    rs.queue.submit([cmd]);
    lap(&mut parts, "submit: handed over");
    let _ = rs.device.poll(wgpu::PollType::Poll);
    std::thread::sleep(Duration::from_micros(700));
  }
  let sum: f64 = parts.iter().filter(|p| !p.0.starts_with('(')).map(|(_, v)| v.iter().sum::<f64>() / v.len() as f64).sum();
  println!("{sum:.3} ms a frame, the mean");
  println!("{:<32} median ms      p90      p99     mean", "a frame of 1920 × 1080");
  for (name, mut v) in parts {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
    println!("{name:<32} {:>9.4} {:>8.4} {:>8.4} {:>8.4}", at(0.5), at(0.9), at(0.99), v.iter().sum::<f64>() / v.len() as f64);
  }
}
