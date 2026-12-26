//! What a frame costs the frames' thread, part by part, headless (ui/spec.html, How it is built and held: budgets, in
//! time). A diagnosis run by hand where the timing run says that the interface's share grew: it asserts nothing, for
//! its times are the machine's.
//!
//!     cargo test --release --offline --test alone -- frame_parts::the_parts --ignored --nocapture
//!     cargo test --release --offline --test alone -- frame_parts::the_longest --ignored --nocapture     (`SECONDS=20`)
//!
//! In the environment, for a window other than the one as shipped: `SIZE=2560x1440`; `VIS=visrule.cells,viseng.holder` opens visuals,
//! `OPEN=Rules` panels by their names, `LARGE=Readout,Engines` opens them with room for all they show, `CLOSE=Boards` closes them;
//! `DO=own.window` does an action.

use crate::common;

use std::{
  collections::BTreeMap,
  time::{Duration, Instant},
};

use common::e2e::*;
use egui::{pos2, vec2, Rect};
use ghl_ui::{
  app::{probe::Presented, App, AppConfig, Command, Hooks, PanelCmd},
  board::{PanelId, Place, Shown},
  compose::gpu::Resources,
  vis::VisId,
};

/// What the environment asks for under a name, with commas between.
fn asked(name: &str) -> Vec<String> {
  std::env::var(name).unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn panel(name: &str) -> PanelId {
  PanelId::all().find(|p| p.name().eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("no panel is {name}"))
}

/// The app as the environment asks for it, playing as fast as the frames allow; and its window's size.
fn asked_for(hooks: Hooks) -> (App, u32, u32) {
  let size = std::env::var("SIZE").unwrap_or_else(|_| "1920x1080".into());
  let (wide, high): (u32, u32) = size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or_else(|| panic!("no size is {size}"));
  let window = vec2(wide as f32, high as f32);
  let mut a = App::new(AppConfig { size: window, hooks, ..Default::default() });
  for item in asked("VIS") {
    a.apply(Command::Panel(PanelCmd::Open(PanelId::Vis(VisId::of_item(&item).unwrap_or_else(|| panic!("no visual is {item}"))))));
  }
  for name in asked("OPEN") {
    a.apply(Command::Panel(PanelCmd::Open(panel(&name))));
  }
  for (k, name) in asked("LARGE").iter().enumerate() {
    let p = a.settings.board.panel_mut(panel(name));
    (p.shown, p.place) = (Shown::Open, Place::of(Rect::from_min_size(pos2(24.0 + 528.0 * k as f32, 80.0), vec2(520.0, 560.0)), window));
  }
  for name in asked("CLOSE") {
    a.settings.board.panel_mut(panel(&name)).shown = Shown::Closed;
  }
  for action in asked("DO") {
    a.apply(Command::act(&action));
  }
  a.apply(Command::Interval(Duration::from_millis(2)));
  a.apply(Command::act("run.max"));
  if !a.session.status().running {
    a.apply(Command::act("run.play"));
  }
  (a, wide, high)
}

/// Every time the frames' thread would have held the app's lock for longer than a few frames last, and in what: a hitch in the picture, which the
/// medians of the parts do not show.
#[test]
#[ignore = "a diagnosis, by hand: times"]
fn the_longest_under_the_lock() {
  const LONG: f64 = 5.0;
  let seconds = std::env::var("SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(20.0);
  let (_rs, hooks) = gpu_render_state();
  let (mut a, ..) = asked_for(hooks);
  let (t0, base) = (Instant::now(), a.now);
  let (mut frames, mut worst) = (0u32, 0f64);
  while t0.elapsed().as_secs_f64() < seconds {
    let at = t0.elapsed().as_secs_f64();
    let mut t = Instant::now();
    let mut lap = || std::mem::replace(&mut t, Instant::now()).elapsed().as_secs_f64() * 1e3;
    a.tick(base + at);
    let tick = lap();
    let (f, st) = a.frame();
    let status = lap();
    let d = a.dynamic(&f, &st);
    let numbers = lap();
    let v = (a.visual_draws(), a.reads(None), a.overlay_draws(), a.gate_mask(), a.vis_pics());
    let visuals = lap();
    drop((d, v));
    let whole = tick + status + numbers + visuals;
    if whole > LONG {
      println!("{at:6.2} s: {whole:6.1} ms (tick {tick:.1}, status {status:.1}, numbers {numbers:.1}, visuals {visuals:.1}); {:?} holds, {:?}", st.holder, st.background);
    }
    (frames, worst) = (frames + 1, worst.max(whole));
    std::thread::sleep(Duration::from_micros(1500));
  }
  println!("{frames} frames in {seconds} s, the longest under the lock {worst:.1} ms");
}

#[test]
#[ignore = "a diagnosis, by hand: times"]
fn the_parts_of_a_frame_timed() {
  const FRAMES: usize = 2500;
  let (rs, hooks) = gpu_render_state();
  let (a, wide, high) = asked_for(hooks);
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
  // (after every input, and a few times a second, on a thread of its own: the scene, and the chrome built of it)
  let mut built: Vec<f64> = Vec::new();
  for _ in 0..300 {
    let t = Instant::now();
    h.step();
    built.push(t.elapsed().as_secs_f64() * 1e3);
  }
  built.sort_by(f64::total_cmp);
  println!("the chrome built: {:.3} ms, nine in ten in {:.3}", built[150], built[270]);
  // what egui draws, sent once as the program sends a build of it, and drawn at every frame
  let sd = egui_wgpu::ScreenDescriptor { pixels_per_point: 1.0, size_in_pixels: [wide, high] };
  let apart = h.ctx.tessellate(h.output().shapes.clone(), 1.0);
  let before = apart.len();
  let t = Instant::now();
  let mut prims = ghl_ui::compose::join::joined(apart, 1.0);
  println!("egui's primitives: {before}, joined into {} in {:.3} ms", prims.len(), t.elapsed().as_secs_f64() * 1e3);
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
    size: wgpu::Extent3d { width: wide, height: high, depth_or_array_layers: 1 },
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
    res.upload(&rs.device, &rs.queue, &live, [wide, high], 1.0);
    lap(&mut parts, "upload: cells, numbers, lamps");
    let _ = res.overlays(&rs.device, &rs.queue, &live, [wide, high], 1.0, &clock);
    lap(&mut parts, "upload: overlays, rulers");
    let _ = res.visuals(&rs.device, &rs.queue, &live, 1.0, now, &clock);
    lap(&mut parts, "upload: visuals");
    let mut enc = rs.device.create_command_encoder(&Default::default());
    res.frame_passes(&rs.device, &mut enc, [wide, high]);
    ren.callback_resources.insert(res);
    lap(&mut parts, "passes: cells, backdrop");
    ghl_ui::compose::gpu::chrome_halo(&mut ren, &rs.device, &rs.queue, &mut enc, &mut prims, &sd, Some(now));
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
    rs.renderer.write().callback_resources.get_mut::<Resources>().expect("the program's resources").after_submit();
    lap(&mut parts, "submit: handed over");
    let _ = rs.device.poll(wgpu::PollType::Poll);
    std::thread::sleep(Duration::from_micros(700));
  }
  let sum: f64 = parts.iter().filter(|p| !p.0.starts_with('(')).map(|(_, v)| v.iter().sum::<f64>() / v.len() as f64).sum();
  println!("{sum:.3} ms a frame, the mean");
  // the slowest frames, one in twenty: what they have more of than a frame in the middle
  let whole: Vec<f64> = (0..FRAMES).map(|k| parts.iter().filter(|p| !p.0.starts_with('(')).map(|(_, v)| v[k]).sum()).collect();
  let mut slow: Vec<usize> = (0..FRAMES).collect();
  slow.sort_by(|&a, &b| whole[b].total_cmp(&whole[a]));
  let slow = &slow[..FRAMES / 20];
  println!("{:<32} median ms      p90      p99     mean  more in the slowest 5 %", format!("a frame of {wide} × {high}"));
  for (name, v) in parts.iter().chain([(&"whole", &whole)]) {
    let mut s = v.clone();
    s.sort_by(f64::total_cmp);
    let at = |q: f64| s[((s.len() - 1) as f64 * q) as usize];
    let more = slow.iter().map(|&k| v[k]).sum::<f64>() / slow.len() as f64 - at(0.5);
    println!("{name:<32} {:>9.4} {:>8.4} {:>8.4} {:>8.4} {more:>8.4}", at(0.5), at(0.9), at(0.99), v.iter().sum::<f64>() / v.len() as f64);
  }
}
