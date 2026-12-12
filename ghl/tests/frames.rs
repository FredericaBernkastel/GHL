//! Frames on a device shared with a front end, from every holder of the state: the states the
//! frame shader decodes from a frame's buffers equal `read_region` at the frame's generation,
//! cell by cell, while the universe steps on and later frames take the store's slots.

#![cfg(feature = "gpu")]

use std::path::PathBuf;

use ghl::{io::read_rle, Blocks, Config, EngineKind, FrameStore, GpuContext, Grid, Pattern, Rect, Regime, Rule, Universe};

fn soup(w: usize, h: usize, states: u32, density: u32, seed: u32) -> Grid {
  let mut g = Grid::new(w, h);
  let mut s = seed | 1;
  for c in g.cells.iter_mut() {
    s ^= s << 13;
    s ^= s >> 17;
    s ^= s << 5;
    *c = if s % 100 < density { 1 + ((s >> 8) % (states - 1)) as u8 } else { 0 };
  }
  g
}

fn load(rel: &str) -> (Grid, Rule) {
  let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/patterns").join(rel);
  let (g, rule) = read_rle(&std::fs::read_to_string(path).unwrap()).unwrap();
  (g, Rule::named(if rule.is_empty() { "Hutton32b" } else { &rule }).unwrap())
}

/// WireWorld as a table: a rule without a gate network, stepped by events.
fn wireworld() -> Rule {
  let text = "@RULE WireWorldT\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\nvar b={0,1,2,3}\nvar c={0,1,2,3}\nvar d={0,1,2,3}\nvar e={0,1,2,3}\nvar f={0,1,2,3}\nvar g={0,1,2,3}\nvar h={0,2,3}\nvar i={0,2,3}\nvar j={0,2,3}\nvar k={0,2,3}\nvar l={0,2,3}\nvar m={0,2,3}\nvar n={0,2,3}\n1,a,b,c,d,e,f,g,h,2\n2,a,b,c,d,e,f,g,h,3\n3,1,h,i,j,k,l,m,n,1\n3,1,1,i,j,k,l,m,n,1\n";
  Rule::from_rule_text(text, "WireWorldT", "rule").unwrap()
}

fn gpu_config(regime: Regime) -> Config {
  Config { engines: ghl::Engines::Gpu, calibrate: false, regime: Some(regime), detect_cycles: false, ..Config::default() }
}

fn cells(u: &Universe, rect: Rect) -> Vec<u8> {
  let mut out = vec![0u8; rect.area() as usize];
  u.read_region(rect, &mut out);
  out
}

fn first_difference(a: &[u8], b: &[u8], rect: Rect) -> String {
  match a.iter().zip(b).position(|(x, y)| x != y) {
    Some(i) => format!("{} cells differ, the first at ({}, {}): {} against {}", a.iter().zip(b).filter(|(x, y)| x != y).count(), rect.x + (i as u64 % rect.w) as i64, rect.y + (i as u64 / rect.w) as i64, a[i], b[i]),
    None => "none differ".into(),
  }
}

/// A universe held by `holder`, its frames checked: one frame is kept while the universe steps
/// on and `churn` more frames are made (each after `step` generations), and decodes to the
/// state of its own generation at the end, as the last one does to the last.
#[allow(clippy::too_many_arguments)]
fn check(what: &str, u: &mut Universe, store: &mut FrameStore, holder: impl Fn(EngineKind) -> bool, rect: Rect, step: u64, churn: usize) -> (u64, u64) {
  assert!(holder(u.holder()), "{what}: held by {:?}", u.holder());
  let kept = u.device_frame(rect, store).unwrap_or_else(|| panic!("{what}: no frame"));
  assert!(holder(kept.holder), "{what}: the frame says {:?}", kept.holder);
  assert_eq!(kept.generation, u.generation(), "{what}");
  let want = cells(u, rect);
  assert!(want.iter().any(|&c| c != 0), "{what}: nothing in view");
  // the same state again: nothing new reaches the device
  let again = u.device_frame(rect, store).unwrap();
  assert_eq!(again.tiles_sent, 0, "{what}: tiles sent again for the same state");
  let (mut sent, mut frames) = (kept.bytes_sent, 1u64);
  let mut last = kept.clone();
  let mut last_want = want.clone();
  for _ in 0..churn {
    u.step(step);
    assert!(holder(u.holder()), "{what}: held by {:?} after stepping", u.holder());
    last = u.device_frame(rect, store).unwrap_or_else(|| panic!("{what}: no frame after stepping"));
    last_want = cells(u, rect);
    assert_eq!(last.generation, u.generation(), "{what}");
    sent += last.bytes_sent;
    frames += 1;
  }
  let got = store.decode(&kept).unwrap();
  assert!(got == want, "{what}: the kept frame of generation {}: {}", kept.generation, first_difference(&got, &want, rect));
  let got = store.decode(&last).unwrap();
  assert!(got == last_want, "{what}: the last frame, of generation {}: {}", last.generation, first_difference(&got, &last_want, rect));
  (sent / frames, store.tiles().1 as u64)
}

/// The view of each test: off the tiles' lattice on every side.
fn view(g: &Grid) -> Rect {
  Rect::new(-37, -21, g.w as u64 + 70, g.h as u64 + 45)
}

#[test]
fn frames_of_the_recursion() {
  let Ok(ctx) = GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let mut store = FrameStore::new(ctx).unwrap();
  for (rule, g, what) in [(Rule::named("B3/S23").unwrap(), soup(300, 200, 2, 35, 7), "a Life soup"), (load("presets/hutton32b_8bit_counter.rle").1, load("presets/hutton32b_8bit_counter.rle").0, "the counter (Hutton32b)")] {
    let mut u = Universe::new(rule, Config { regime: Some(Regime::HostRecursion), ..Config::cpu() }).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.step(256);
    let (bytes, slots) = check(what, &mut u, &mut store, |h| h == EngineKind::Host, view(&g), 64, 12);
    eprintln!("{what}, the recursion: {bytes} bytes a frame sent, {slots} slots in the store");
  }
}

#[test]
fn frames_of_plain_cells() {
  let Ok(ctx) = GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let mut store = FrameStore::new(ctx).unwrap();
  // the tiles (a rule with a gate network), and the events (one without); single generations
  // keep the state with plain cells
  let cases = [(Rule::named("B3/S23").unwrap(), soup(700, 500, 2, 35, 9), "a Life soup, tiles"), (load("presets/hutton32b_8bit_counter.rle").1, load("presets/hutton32b_8bit_counter.rle").0, "the counter, tiles"), (wireworld(), soup(300, 250, 4, 50, 13), "a WireWorld soup, events")];
  for (rule, g, what) in cases {
    let mut u = Universe::new(rule, Config { regime: Some(Regime::PlainCells), ..Config::cpu() }).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.step(3);
    // many frames, each after a generation: the store's slots are taken again, never those of
    // the frame kept
    let (bytes, slots) = check(what, &mut u, &mut store, |h| h == EngineKind::HostCells, view(&g), 1, 60);
    eprintln!("{what}: {bytes} bytes a frame sent, {slots} slots in the store");
  }
}

/// A device of the test's own, shared by the universe's GPU and the frames.
fn shared() -> Option<GpuContext> {
  let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
  desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
  let instance = wgpu::Instance::new(desc);
  let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).ok()?;
  let info = adapter.get_info();
  if info.device_type == wgpu::DeviceType::Cpu {
    return None;
  }
  let required_features = adapter.features() & wgpu::Features::PIPELINE_CACHE;
  let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("the test's"), required_features, required_limits: adapter.limits(), ..Default::default() })).ok()?;
  Some(GpuContext::from_device(device, queue, info))
}

#[test]
fn frames_of_the_gpu() {
  let Some(ctx) = shared() else {
    eprintln!("no GPU, skipping");
    return;
  };
  // the front end's context, cloned for the frames
  let mut store = FrameStore::new(ctx.clone()).unwrap();
  let (counter, hutton) = load("presets/hutton32b_8bit_counter.rle");
  let life = Rule::named("B3/S23").unwrap();
  // (the memo engine runs whole bursts: steps of a few of them)
  let cases = [
    (Regime::PlainCells, life.clone(), soup(900, 700, 2, 35, 5), 64, "a Life soup, the dense grid"),
    (Regime::PlainCells, hutton.clone(), counter.clone(), 64, "the counter, the dense grid"),
    (Regime::Memo, life, soup(600, 500, 2, 35, 3), 1024, "a Life soup, the memo"),
    (Regime::Memo, hutton, counter, 1024, "the counter, the memo"),
  ];
  for (regime, rule, g, step, what) in cases {
    let mut u = Universe::with_gpu(rule, gpu_config(regime), ctx.clone()).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.step(2048);
    let (bytes, _) = check(what, &mut u, &mut store, |h| h.on_gpu(), view(&g), step, 6);
    assert!(bytes < 100, "{what}: {bytes} bytes a frame sent from the host");
    assert_eq!(u.stats().gpu_error, None, "{what}");
  }
  // the GPU on another device: no frame of its state (a front end reads the cells)
  let other = GpuContext::new().unwrap();
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let mut u = Universe::with_gpu(rule, gpu_config(Regime::PlainCells), other).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.step(64);
  assert!(u.holder().on_gpu());
  assert!(u.device_frame(view(&g), &mut store).is_none(), "a frame of a GPU on another device");
}

/// Zoomed-out frames reduced on the device from the GPU's dense grid: the live cells of every
/// block, and with a palette the mean of their colours, as the host cuts them from the same state
/// (`Universe::coverage`, `Universe::colours`), at levels for both kernels, the view across the
/// grid's edges.
#[test]
fn zoomed_out_frames_of_the_gpu_on_the_device() {
  let Some(ctx) = shared() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let mut store = FrameStore::new(ctx.clone()).unwrap();
  let (counter, hutton) = load("presets/hutton32b_8bit_counter.rle");
  let life = Rule::named("B3/S23").unwrap();
  for (rule, g, what) in [(life, soup(900, 700, 2, 35, 5), "a Life soup"), (hutton, counter, "the counter")] {
    let mut u = Universe::with_gpu(rule.clone(), gpu_config(Regime::PlainCells), ctx.clone()).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.step(512);
    assert!(u.holder().on_gpu(), "{what}: held by {:?}", u.holder());
    let palette: Vec<[f32; 3]> = (0..rule.states()).map(|s| [s as f32 / 7.0, (s % 3) as f32 * 0.25, 1.0 - s as f32 / 64.0]).collect();
    let r = view(&g);
    let cases: Vec<(Blocks, bool)> = [1u32, 3, 7]
      .into_iter()
      .flat_map(|level| [false, true].map(|colours| (Blocks { bx0: r.x >> level, by0: r.y >> level, level, nx: (r.w >> level) as u32 + 2, ny: (r.h >> level) as u32 + 2 }, colours)))
      .collect();
    // every frame on the device first: a cut on the host carries the state to the host's quadtree
    let made: Vec<(Vec<u32>, Vec<u32>)> = cases
      .iter()
      .map(|&(blocks, colours)| {
        let f = u.device_blocks(blocks, &mut store, colours.then_some(&palette[..])).unwrap_or_else(|| panic!("{what}, level {}: no frame of blocks", blocks.level));
        store.decode_blocks(&f).unwrap()
      })
      .collect();
    assert!(u.holder().on_gpu(), "{what}: the frames on the device left the state on the GPU");
    for (&(blocks, colours), (live, mean)) in cases.iter().zip(&made) {
      let (level, n) = (blocks.level, (blocks.nx * blocks.ny) as usize);
      let (mut want, mut want_mean) = (vec![0u32; n], vec![0u32; n]);
      if colours {
        u.colours(blocks.bx0, blocks.by0, level, blocks.nx as usize, blocks.ny as usize, &palette, &mut want, &mut want_mean);
      } else {
        u.coverage(blocks.bx0, blocks.by0, level, blocks.nx as usize, blocks.ny as usize, &mut want);
      }
      assert!(want.iter().any(|&c| c > 0), "{what}, level {level}: nothing live in view");
      assert_eq!(live, &want, "{what}, level {level}, {}: the live cells per block", if colours { "colours" } else { "counts" });
      if colours {
        for (k, (&a, &b)) in mean.iter().zip(&want_mean).enumerate() {
          if live[k] == 0 {
            continue;
          }
          let (a, b) = (ghl::blocks::rgb9e5_to_rgb(a), ghl::blocks::rgb9e5_to_rgb(b));
          // two steps of the largest channel's mantissa: the sums are added in another order
          let step = 2.0 * b[0].max(b[1]).max(b[2]).max(2f32.powi(-16)) / 512.0;
          assert!((0..3).all(|c| (a[c] - b[c]).abs() <= step), "{what}, level {level}, block {k}: {a:?} against the host's {b:?}");
        }
      }
    }
  }
}

/// A session asked for zoomed-out frames on the device: while the GPU holds the state, its frames
/// of a zoomed-out view are blocks reduced on the device (no pixels cut on its thread), and the
/// GPU keeps the state as it plays on.
#[test]
fn a_session_makes_its_zoomed_out_frames_on_the_device() {
  use ghl::live::{Pixels, Session, SessionConfig, Speed, View};
  use std::time::{Duration, Instant};
  let Some(ctx) = shared() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let rule = Rule::named("B3/S23").unwrap();
  let g = soup(600, 500, 2, 35, 23);
  let mut u = Universe::with_gpu(rule, gpu_config(Regime::PlainCells), ctx.clone()).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.step(64);
  assert!(u.holder().on_gpu());
  let view = View { x: -8, y: -8, w: 170, h: 140, level: 2 };
  let s = Session::new(u, SessionConfig { view, speed: Speed::Max, frame_interval: Duration::from_millis(2), frame_device: Some(ctx.clone()), blocks_on_device: true, ..Default::default() });
  s.play();
  let (mut seq, t, mut blocks) = (0, Instant::now(), 0);
  let mut holders: Vec<(EngineKind, u32)> = Vec::new();
  // (two seconds: the other tests of this file share the device)
  while t.elapsed() < Duration::from_millis(2000) {
    let Some(f) = s.frame_after(seq, Duration::from_millis(100)) else { continue };
    seq = f.seq;
    match holders.iter_mut().find(|h| h.0 == f.holder) {
      Some(h) => h.1 += 1,
      None => holders.push((f.holder, 1)),
    }
    if f.holder.on_gpu() {
      let gf = f.gpu.as_ref().unwrap_or_else(|| panic!("frame {} of the GPU's state not on the device", f.seq));
      assert_eq!(gf.layout, ghl::FrameLayout::Blocks { colours: false }, "frame {}", f.seq);
      assert!(matches!(&f.pixels, Pixels::Counts(c) if c.is_empty()), "frame {}: pixels cut on the session's thread", f.seq);
      blocks += 1;
    }
  }
  s.pause();
  // (the GPU's strides of plain cells on this soup take some 9 ms: a frame each)
  assert!(blocks >= 5, "{blocks} frames of blocks in two seconds; the frames' holders {holders:?}");
  assert!(s.status().holder.on_gpu(), "the GPU kept the state: {:?}", s.status().holder);
}

/// A session given the front end's device: its frames of single cells come on the device, none
/// cut cell by cell, and a frame decodes to the universe at its own generation however far the
/// session has played since (the frames are held while it plays on).
#[test]
fn a_session_makes_its_frames_on_the_device() {
  use ghl::live::{Session, SessionConfig, Speed, View};
  use std::time::{Duration, Instant};
  let Some(ctx) = shared() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let (counter, hutton) = load("presets/hutton32b_8bit_counter.rle");
  let life = Rule::named("B3/S23").unwrap();
  let cases = [(life.clone(), soup(500, 400, 2, 35, 21), Config::cpu(), "a Life soup on the host"), (hutton.clone(), counter.clone(), Config::cpu(), "the counter on the host"), (life, soup(500, 400, 2, 35, 22), gpu_config(Regime::PlainCells), "a Life soup on the GPU"), (hutton, counter, gpu_config(Regime::Memo), "the counter on the GPU's memo")];
  let mut decoder = FrameStore::new(ctx.clone()).unwrap();
  for (rule, g, config, what) in cases {
    let mut u = if config.engines == ghl::Engines::Gpu { Universe::with_gpu(rule.clone(), config, ctx.clone()).unwrap() } else { Universe::new(rule.clone(), config).unwrap() };
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    let rect = view(&g);
    let s = Session::new(u, SessionConfig { view: View::cells(rect.x, rect.y, rect.w as u32, rect.h as u32), speed: Speed::Max, frame_interval: Duration::from_millis(2), frame_device: Some(ctx.clone()), ..Default::default() });
    s.play();
    // frames kept as they come, for a while
    let mut kept: Vec<std::sync::Arc<ghl::live::Frame>> = Vec::new();
    let (mut seq, t) = (0, Instant::now());
    while kept.len() < 8 && t.elapsed() < Duration::from_secs(10) {
      if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
        seq = f.seq;
        if kept.last().is_none_or(|k| f.seq >= k.seq + 3 && f.generation > k.generation) {
          kept.push(f);
        }
      }
    }
    s.pause();
    s.settle();
    assert!(kept.len() >= 4, "{what}: {} frames kept", kept.len());
    for f in &kept {
      let gpu = f.gpu.as_ref().unwrap_or_else(|| panic!("{what}: frame {} not on the device", f.seq));
      assert!(matches!(&f.pixels, ghl::live::Pixels::Cells(c) if c.is_empty()), "{what}: cells cut for frame {}", f.seq);
      assert_eq!(gpu.generation, f.generation, "{what}");
      let mut r = Universe::new(rule.clone(), Config::cpu()).unwrap();
      r.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      r.step(f.generation);
      let want = cells(&r, rect);
      let got = decoder.decode(gpu).unwrap();
      assert!(got == want, "{what}: frame {} of generation {} ({:?}): {}", f.seq, f.generation, gpu.holder, first_difference(&got, &want, rect));
    }
    let last = &kept[kept.len() - 1];
    eprintln!("{what}: {} frames checked, generations {} to {}, held by {:?} at the end", kept.len(), kept[0].generation, last.generation, last.gpu.as_ref().unwrap().holder);
  }
}
