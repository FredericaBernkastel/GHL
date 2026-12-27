//! The GPU engines against the host recursion: every engine ends in the same state (Stages 1–3).
//! Tests return early when the machine has no GPU. No timing is asserted here.

#![cfg(feature = "gpu")]

#[path = "support/sources.rs"]
mod sources;

use ghl::{io::read_rle, Config, Engines, Grid, Pattern, Rect, Regime, Rule, Universe};

fn gpu_config(regime: Regime) -> Config {
  Config { engines: Engines::Gpu, calibrate: false, regime: Some(regime), detect_cycles: false, ..Config::default() }
}

fn has_gpu() -> bool {
  match ghl::GpuContext::new() {
    Ok(_) => true,
    Err(e) => {
      eprintln!("no GPU, skipping: {e}");
      false
    }
  }
}

fn load(rel: &str) -> (Grid, Rule) {
  let (g, rule) = read_rle(&ghl::io::read_text(sources::pattern(rel)).unwrap()).unwrap();
  (g, Rule::named(if rule.is_empty() { "Hutton32b" } else { &rule }).unwrap())
}

fn host_run(rule: &Rule, g: &Grid, origin: (i64, i64), gens: u64) -> ghl::Fingerprint {
  let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
  u.load(&Pattern::Cells(g.clone()), origin).unwrap();
  u.step(gens);
  u.fingerprint()
}

fn random(w: usize, h: usize, states: u32, seed: u32) -> Grid {
  let mut g = Grid::new(w, h);
  let mut s = seed | 1;
  for c in g.cells.iter_mut() {
    s ^= s << 13;
    s ^= s >> 17;
    s ^= s << 5;
    *c = if s.is_multiple_of(2) { 0 } else { (s >> 9) as u8 % states as u8 };
  }
  g
}

/// Plain and shared-tile kernels of every rule class: networks (adder trees, the two Hutton
/// circuits), B0 rules, a table rule and a tree rule.
#[test]
fn dense_kernels_equal_the_host() {
  if !has_gpu() {
    return;
  }
  let table_rule = Rule::from_rule_text(
    "@RULE Wires\n@TABLE\nn_states:4\nneighborhood:Moore\nsymmetries:permute\nvar a={0,1,2,3}\nvar b={0,1,2,3}\nvar c={0,1,2,3}\nvar d={0,1,2,3}\nvar e={0,1,2,3}\nvar f={0,1,2,3}\nvar g={0,1,2,3}\nvar h={0,1,2,3}\n1,a,b,c,d,e,f,g,h,2\n2,a,b,c,d,e,f,g,h,3\n3,1,1,a,b,c,d,e,f,1\n3,1,a,b,c,d,e,f,g,3\n",
    "Wires",
    "rule",
  )
  .unwrap();
  let rules = vec![
    Rule::named("B3/S23").unwrap(),
    Rule::named("B36/S23").unwrap(),
    Rule::named("B2/S34H").unwrap(),
    Rule::named("B13/S0V").unwrap(),
    Rule::named("B03/S23").unwrap(),
    Rule::named("B0123478/S01234678").unwrap(),
    Rule::named("Hutton32b").unwrap(),
    Rule::named("Hutton32").unwrap(),
    table_rule,
  ];
  for rule in rules {
    let g = random(90, 60, rule.states(), 99);
    for (regime, gens) in [(Regime::PlainCells, 37u64), (Regime::SharedTile, 77)] {
      let want = host_run(&rule, &g, (5, -3), gens);
      let mut u = Universe::new(rule.clone(), gpu_config(regime)).unwrap();
      u.load(&Pattern::Cells(g.clone()), (5, -3)).unwrap();
      u.step(gens);
      assert_eq!(u.fingerprint(), want, "{} under {regime:?}", rule.name());
      // queries while the GPU holds the state
      assert_eq!(u.population(), want.population as u128);
      let bb = u.bounding_box().unwrap();
      assert_eq!((bb.w as i64, bb.h as i64), (want.w, want.h));
    }
  }
}

/// A grid that grows: a glider gun under the plain kernel for long enough to regrow the grid.
#[test]
fn dense_grid_grows() {
  if !has_gpu() {
    return;
  }
  let rule = Rule::named("B3/S23").unwrap();
  let gun = ghl::io::read_rle("x = 36, y = 9, rule = B3/S23\n24bo$22bobo$12b2o6b2o12b2o$11bo3bo4b2o12b2o$2o8bo5bo3b2o$2o8bo3bob2o4bobo$10bo5bo7bo$11bo3bo$12b2o!\n").unwrap().0;
  let want = host_run(&rule, &gun, (0, 0), 3000);
  let mut u = Universe::new(rule, gpu_config(Regime::PlainCells)).unwrap();
  u.load(&Pattern::Cells(gun), (0, 0)).unwrap();
  u.step(3000);
  assert_eq!(u.fingerprint(), want);
}

/// The memo engine: the hit path with the host learning (Stage 2) and with the GPU's miss path
/// (Stage 3), on Hutton32b and Life.
#[test]
fn memo_engine_equals_the_host() {
  if !has_gpu() {
    return;
  }
  for (file, gens) in [("presets/hutton32b_8bit_counter.rle", 2048u64), ("hutton32-computer/misc/chaotic.rle", 1024), ("golly/Patterns/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle", 512)] {
    let (g, rule) = load(file);
    let want = host_run(&rule, &g, (0, 0), gens);
    for gpu_miss in [false, true] {
      let c = Config { gpu_miss_path: gpu_miss, ..gpu_config(Regime::Memo) };
      let mut u = Universe::new(rule.clone(), c).unwrap();
      u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      u.step(gens);
      assert_eq!(u.fingerprint(), want, "{file}: memo engine, GPU miss path {gpu_miss}");
      assert_eq!(u.population(), want.population as u128);
      // the engine that ran is the one asked for
      let engines: Vec<ghl::EngineKind> = u.stats().engines.iter().map(|e| e.0).collect();
      let want_engine = if gpu_miss { ghl::EngineKind::GpuMemo } else { ghl::EngineKind::GpuMemoHost };
      assert!(engines.contains(&want_engine), "{file}: engines {engines:?}");
      if gpu_miss {
        assert!(!engines.contains(&ghl::EngineKind::GpuMemoHost), "{file}: the GPU miss path fell back to the host: {engines:?}");
      }
    }
  }
}

/// Overflows inside a burst: memo tables started small enough to fill while the grid is uploaded
/// and while a burst learns, and miss-path waves small enough to overflow. Every run must end in
/// the host's state with the GPU still running.
#[test]
fn memo_overflows_are_recovered() {
  if !has_gpu() {
    return;
  }
  for (file, gens) in [("hutton32-computer/misc/chaotic.rle", 1024u64), ("golly/Patterns/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle", 512)] {
    let (g, rule) = load(file);
    let want = host_run(&rule, &g, (0, 0), gens);
    for gpu_miss in [false, true] {
      for (tables, wave) in [(Some((12u32, 9u32)), None), (None, Some(64u32)), (Some((12, 9)), Some(64))] {
        if !gpu_miss && wave.is_some() && tables.is_none() {
          continue;
        }
        let c = Config { gpu_miss_path: gpu_miss, gpu_table_log2: tables, gpu_wave_capacity: wave, ..gpu_config(Regime::Memo) };
        let mut u = Universe::new(rule.clone(), c).unwrap();
        u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
        u.step(gens);
        let what = format!("{file}: GPU miss path {gpu_miss}, tables {tables:?}, waves {wave:?}");
        let s = u.stats();
        assert_eq!(s.gpu_error, None, "{what}: the GPU stopped");
        assert_eq!(u.fingerprint(), want, "{what}");
        if gpu_miss {
          let engines: Vec<ghl::EngineKind> = s.engines.iter().map(|e| e.0).collect();
          assert!(!engines.contains(&ghl::EngineKind::GpuMemoHost), "{what}: the miss path fell back to the host: {engines:?}");
        }
      }
    }
  }
}

/// A sparse universe: copies far apart, so that most blocks of the ID grid are inactive.
#[test]
fn sparse_universe_runs_on_active_blocks() {
  if !has_gpu() {
    return;
  }
  let (g, rule) = load("hutton32-computer/misc/chaotic.rle");
  let mut cells = Vec::new();
  for (ox, oy) in [(0i64, 0i64), (3000, 200), (900, 2500)] {
    for y in 0..g.h {
      for x in 0..g.w {
        let c = g.get(x, y);
        if c != 0 {
          cells.push(((ox + x as i64, oy + y as i64), c));
        }
      }
    }
  }
  let mut h = Universe::new(rule.clone(), Config::cpu()).unwrap();
  h.set_cells(&cells);
  h.step(1024);
  for gpu_miss in [false, true] {
    let mut u = Universe::new(rule.clone(), Config { gpu_miss_path: gpu_miss, ..gpu_config(Regime::Memo) }).unwrap();
    u.set_cells(&cells);
    u.step(1024);
    assert_eq!(u.fingerprint(), h.fingerprint(), "GPU miss path {gpu_miss}");
    assert_eq!(u.population(), h.population());
  }
}

/// Algorithm 1 choosing per epoch (racing in the latency-bound regime) ends where the host does.
#[test]
fn scheduler_choice_equals_the_host() {
  if !has_gpu() {
    return;
  }
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let want = host_run(&rule, &g, (100, 200), 5000);
  let c = Config { engines: Engines::Gpu, calibrate: false, ..Config::default() };
  let mut u = Universe::new(rule, c).unwrap();
  u.load(&Pattern::Cells(g), (100, 200)).unwrap();
  let mut left = 5000u64;
  while left > 0 {
    let r = u.step(left.min(333));
    left -= r.generations;
  }
  assert_eq!(u.fingerprint(), want);
  // edits between steps on a GPU-held state
  u.set_cells(&[((0, 0), 7)]);
  let mut one = [0u8];
  u.read_region(Rect::new(0, 0, 1, 1), &mut one);
  assert_eq!(one[0], 7);
}

/// A globally periodic universe on the GPU's ID grid is recognised and its periods skipped.
#[test]
fn memo_cycles_are_skipped() {
  if !has_gpu() {
    return;
  }
  let rule = Rule::named("B3/S23").unwrap();
  let mut cells = Vec::new();
  for i in 0..20i64 {
    for j in 0..20i64 {
      // a field of blinkers and blocks
      let (x, y) = (i * 40, j * 40);
      if (i + j) % 2 == 0 {
        cells.extend([((x, y), 1u8), ((x + 1, y), 1), ((x + 2, y), 1)]);
      } else {
        cells.extend([((x, y), 1u8), ((x + 1, y), 1), ((x, y + 1), 1), ((x + 1, y + 1), 1)]);
      }
    }
  }
  let c = Config { detect_cycles: true, ..gpu_config(Regime::Memo) };
  let mut u = Universe::new(rule.clone(), c).unwrap();
  u.set_cells(&cells);
  let pop = u.population();
  u.step(1 << 30);
  assert_eq!(u.population(), pop);
  assert!(u.stats().cycle.is_some(), "no cycle found");
  let mut h = Universe::new(rule, Config::cpu()).unwrap();
  h.set_cells(&cells);
  h.step(1 << 30);
  assert_eq!(u.fingerprint(), h.fingerprint());
}

/// The memo engine with its node table split across four shards (tables beyond one binding).
#[test]
fn sharded_memo_table_equals_the_host() {
  if !has_gpu() {
    return;
  }
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let want = host_run(&rule, &g, (0, 0), 1024);
  for gpu_miss in [false, true] {
    let c = Config { gpu_miss_path: gpu_miss, gpu_table_shard_log2: Some(18), ..gpu_config(Regime::Memo) };
    let mut u = Universe::new(rule.clone(), c).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.step(1024);
    assert_eq!(u.fingerprint(), want, "GPU miss path {gpu_miss}");
    assert_eq!(u.population(), want.population as u128);
    match u.gpu_view() {
      Some(ghl::GpuView::Ids { nodes, .. }) => assert_eq!(nodes.len(), 4),
      other => panic!("expected an ID grid: {other:?}"),
    }
  }
}

/// The dense regime on a grid split across shards (forced small), growing through the host.
#[test]
fn sharded_dense_regime_equals_the_host() {
  if !has_gpu() {
    return;
  }
  let (g, rule) = load("hutton32-computer/misc/chaotic.rle");
  let want = host_run(&rule, &g, (0, 0), 700);
  let c = Config { gpu_grid_shard_words: Some(30_000), ..gpu_config(Regime::PlainCells) };
  let mut u = Universe::new(rule, c).unwrap();
  u.load(&Pattern::Cells(g), (0, 0)).unwrap();
  u.step(700);
  assert_eq!(u.population(), want.population as u128);
  assert_eq!(u.fingerprint(), want);
}

/// Maps read from VRAM equal the host's for the same universe and generation: the IDs of the GPU's
/// grid, re-keyed through the tile contents, give the host's cells (roadmap Section 8.4).
#[test]
fn vram_maps_equal_the_host() {
  if !has_gpu() {
    return;
  }
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let mut u = Universe::new(rule.clone(), gpu_config(Regime::Memo)).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.step(512);
  let Some(ghl::GpuView::Ids { lt, x0, y0, nx, ny, .. }) = u.gpu_view() else { panic!("expected an ID grid") };
  let mut h = Universe::new(rule, Config::cpu()).unwrap();
  h.load(&Pattern::Cells(g), (0, 0)).unwrap();
  h.step(512);
  let obs = u.observer();
  let s = 1i64 << lt;
  let rect = Rect::new(x0, y0, nx as u64 * s as u64, ny as u64 * s as u64);
  let ids = obs.ids(rect, lt).wait();
  assert_eq!(ids.len(), (nx * ny) as usize);
  // expand a GPU ID through the GPU's tables, down to the base tiles' cells
  fn cells(obs: &ghl::Observer, level: u32, id: u32, out: &mut Vec<u8>, side: usize, x: usize, y: usize) {
    match obs.tile(level, id).wait().expect("the ID is in the tables") {
      ghl::inspect::Tile::Cells { side: ts, cells } => {
        for yy in 0..ts as usize {
          out[(y + yy) * side + x..(y + yy) * side + x + ts as usize].copy_from_slice(&cells[yy * ts as usize..(yy + 1) * ts as usize]);
        }
      }
      ghl::inspect::Tile::Node { children, .. } => {
        let half = 1usize << (level - 1);
        for (q, c) in children.iter().enumerate() {
          cells(obs, level - 1, *c, out, side, x + (q & 1) * half, y + (q >> 1) * half);
        }
      }
    }
  }
  let mut checked = 0;
  for (i, &id) in ids.iter().enumerate() {
    let (tx, ty) = ((i as u32 % nx) as i64, (i as u32 / nx) as i64);
    let mut got = vec![0u8; (s * s) as usize];
    cells(&obs, lt, id, &mut got, s as usize, 0, 0);
    let mut want = vec![0u8; (s * s) as usize];
    h.read_region(Rect::new(x0 + tx * s, y0 + ty * s, s as u64, s as u64), &mut want);
    assert_eq!(got, want, "tile ({tx}, {ty})");
    checked += (got.iter().any(|&c| c != 0)) as u32;
  }
  assert!(checked > 0);
}

/// A grid split across shards steps as one.
#[test]
fn sharded_grid_equals_one_binding() {
  if !has_gpu() {
    return;
  }
  let ctx = ghl::GpuContext::new().unwrap();
  for name in ["B3/S23", "Hutton32b"] {
    let rule = Rule::named(name).unwrap();
    let g = random(200, 150, rule.states(), 7);
    let src = ghl::gpu::kernels::rule_source(&rule);
    let words = (256 / 32 + 2) * (180 + 2) * rule.planes() as u64;
    let mut sh = ghl::gpu::shard::ShardedGrid::new(&ctx, &src, None, 256, 180, 0, 0, Some(&g.padded(20, 10, 256, 180)), words / 3 + 1).unwrap();
    assert_eq!(sh.shards(), 3);
    sh.step(&ctx, 25, 0);
    let got = sh.download(&ctx);
    let k = ghl::gpu::brute::DenseKernels::new(&ctx, &rule).unwrap();
    let mut one = ghl::gpu::brute::DenseGrid::new(&ctx, &k, 256, 180, 0, 0, Some(&g.padded(20, 10, 256, 180))).unwrap();
    one.step(&ctx, &k, 25, 0, false);
    assert_eq!(got, one.download(&ctx), "{name}");
  }
}

/// A device of the test's own making, shared with the library as a front end shares its own: the
/// device (for the test to lose) and the library's context on it, with the adapter's limits as
/// `limits` makes them; `None` on a machine with no GPU. wgpu's handler of uncaptured errors is
/// left as it is: it panics.
fn own_device(limits: impl FnOnce(wgpu::Limits) -> wgpu::Limits) -> Option<(wgpu::Device, ghl::GpuContext)> {
  let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
  desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
  let instance = wgpu::Instance::new(desc);
  let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).ok()?;
  let info = adapter.get_info();
  if info.device_type == wgpu::DeviceType::Cpu {
    return None;
  }
  let required_limits = limits(adapter.limits());
  let required_features = adapter.features() & wgpu::Features::PIPELINE_CACHE;
  let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("the test's"), required_features, required_limits, ..Default::default() })).ok()?;
  Some((device.clone(), ghl::GpuContext::from_device(device, queue, info)))
}

/// A context on a device that takes `groups` workgroups a dimension in a dispatch (a front end
/// hands in a device of its own making, with its limits); `None` on a machine with no GPU.
fn narrow_context(groups: u32) -> Option<ghl::GpuContext> {
  own_device(|l| wgpu::Limits { max_compute_workgroups_per_dimension: groups, ..l }).map(|d| d.1)
}

/// A test universe's GPU context and its device, for the test to lose: a device of the test's own
/// (a front end's, whose lost callback the library does not hear: it finds the loss out when a
/// read-back fails), or one the library made (whose callback it set).
fn lost_contexts() -> Vec<(&'static str, wgpu::Device, ghl::GpuContext)> {
  let mut out = Vec::new();
  if let Some((device, ctx)) = own_device(|l| l) {
    out.push(("a device of the test's own", device, ctx));
  }
  if let Ok(ctx) = ghl::GpuContext::new() {
    out.push(("a device the library made", ctx.device.clone(), ctx));
  }
  out
}

/// The generation a lost device took the universe back to, as its error says it.
fn went_back_to(e: &str) -> u64 {
  let at = e.find(" to ").unwrap_or_else(|| panic!("no generation went back to: {e}"));
  e[at + 4..].split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
}

/// A device lost under the GPU, which holds the state (the dense grid and the memo engine): no
/// panic, and the universe goes on on the host, from the last state the host held. Here that is
/// the snapshot's: the GPU took the state from the host there, and ran on alone. Snapshots and a
/// new GPU work as before.
#[test]
fn a_lost_device_leaves_the_universe_on_the_host() {
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let mut ran = 0;
  for regime in [Regime::PlainCells, Regime::Memo] {
    for (whose, device, ctx) in lost_contexts() {
      let what = format!("{regime:?}, {whose}");
      let mut u = Universe::with_gpu(rule.clone(), gpu_config(regime), ctx.clone()).unwrap();
      u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      u.step(544);
      let snap = u.snapshot();
      u.step(272);
      assert!(u.holder().on_gpu(), "{what}: held by {:?}", u.holder());
      device.destroy();
      if whose == "a device the library made" {
        // its lost callback (it comes when the device is polled) tells the library: the universe
        // is on the host before any step, whatever is read first
        let _ = device.poll(wgpu::PollType::Poll);
        assert!(ctx.is_lost(), "{what}: the lost callback did not come");
        assert_eq!((u.generation(), u.has_gpu()), (544, false), "{what}: read before any step");
      } else {
        // the library finds the loss out in the step, which ends at the generation the universe
        // went back to
        let rep = u.step(272);
        assert_eq!(rep.generation, 544, "{what}: the step that met the loss");
      }
      let e = u.gpu_error().unwrap_or_else(|| panic!("{what}: no error"));
      assert!(e.starts_with("the GPU device was lost"), "{what}: {e}");
      assert!(e.contains("from generation 816 to 544"), "{what}: {e}");
      assert_eq!(u.generation(), 544, "{what}");
      assert!(!u.has_gpu(), "{what}");
      assert!(ctx.is_lost(), "{what}");
      assert_eq!(u.holder(), ghl::EngineKind::Host, "{what}");
      assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), 544), "{what}: the state went back to");
      // on the host from there; a snapshot taken now, and the one taken before
      u.step(272);
      assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), 816), "{what}: on the host");
      let later = u.snapshot();
      u.restore(&snap).unwrap();
      assert_eq!((u.generation(), u.fingerprint()), (544, host_run(&rule, &g, (0, 0), 544)), "{what}: restored");
      u.restore(&later).unwrap();
      assert_eq!(u.generation(), 816, "{what}");
      // a new device, and the GPU holds the state again
      let core = ghl::GpuCore::new(ghl::GpuContext::new().unwrap(), &rule, &gpu_config(regime)).unwrap();
      u.attach_gpu(core);
      u.step(272);
      let s = u.stats();
      assert_eq!(s.gpu_error, None, "{what}: the new GPU stopped");
      assert!(u.holder().on_gpu(), "{what}: held by {:?} after a new GPU came", u.holder());
      assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), 1088), "{what}: with the new GPU");
      ran += 1;
    }
  }
  if ran == 0 {
    eprintln!("no GPU, skipping");
  }
}

/// A session whose device is lost while it plays at full speed: it plays on on the host from
/// the generation the universe went back to, its status says the GPU failed and why, frames keep
/// coming, and a new GPU attaches and plays.
#[test]
fn a_session_plays_on_when_its_device_is_lost() {
  use ghl::live::{GpuState, Session, SessionConfig, Speed, View};
  use std::time::{Duration, Instant};
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  for regime in [Regime::PlainCells, Regime::Memo] {
    let Some((device, ctx)) = own_device(|l| l) else {
      eprintln!("no GPU, skipping");
      return;
    };
    let mut u = Universe::with_gpu(rule.clone(), gpu_config(regime), ctx).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    let b = u.bounding_box().unwrap();
    let s = Session::new(u, SessionConfig { view: View::cells(b.x - 8, b.y - 8, b.w as u32 + 16, b.h as u32 + 16), speed: Speed::Max, frame_interval: Duration::from_millis(2), ..Default::default() });
    s.play();
    // frames of the GPU's state first
    let t = Instant::now();
    let last_gpu = loop {
      let f = s.frame();
      if f.holder.on_gpu() && f.generation >= 2048 {
        break f.generation;
      }
      assert!(t.elapsed() < Duration::from_secs(60), "{regime:?}: no frame of the GPU's state at 2048 generations");
      std::thread::sleep(Duration::from_millis(2));
    };
    device.destroy();
    let t = Instant::now();
    let e = loop {
      if let GpuState::Failed(e) = s.status().gpu {
        break e;
      }
      assert!(t.elapsed() < Duration::from_secs(10), "{regime:?}: the session did not see the loss");
      std::thread::sleep(Duration::from_millis(2));
    };
    assert!(e.starts_with("the GPU device was lost"), "{regime:?}: {e}");
    let back = if e.contains("went back") { went_back_to(&e) } else { last_gpu };
    // frames keep coming, from the host, on from the generation the universe went back to
    let (mut seq, mut frames, mut gens) = (s.frame().seq, 0, Vec::new());
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(500) {
      if let Some(f) = s.frame_after(seq, Duration::from_millis(250)) {
        seq = f.seq;
        frames += 1;
        assert!(!f.holder.on_gpu(), "{regime:?}: a frame of the GPU's state after the loss");
        gens.push(f.generation);
      }
    }
    assert!(frames >= 10, "{regime:?}: {frames} frames in half a second after the loss");
    assert!(gens.windows(2).all(|w| w[0] <= w[1]) && gens[0] >= back, "{regime:?}: went back to {back}, then frames of {:?}..", &gens[..gens.len().min(8)]);
    s.pause();
    s.settle();
    let (at, fp, has) = s.with(|u| (u.generation(), u.fingerprint(), u.has_gpu()));
    assert!(!has, "{regime:?}");
    assert_eq!(fp, host_run(&rule, &g, (0, 0), at), "{regime:?}: the session's state at generation {at}");
    // a new GPU, from the library's own device and the kernel cache
    s.play();
    let t = Instant::now();
    s.attach_gpu(None);
    let state = loop {
      match s.status().gpu {
        GpuState::Compiling => std::thread::sleep(Duration::from_millis(1)),
        other => break other,
      }
      assert!(t.elapsed() < Duration::from_secs(300), "{regime:?}: the kernels never got ready");
    };
    assert!(matches!(state, GpuState::Ready { .. }), "{regime:?}: {state:?}");
    eprintln!("{regime:?}: went back to generation {back} (the last frame of the GPU's state {last_gpu}); a new GPU ready in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    let seq = s.frame().seq;
    let t = Instant::now();
    while !s.frame_after(seq, Duration::from_millis(250)).is_some_and(|f| f.holder.on_gpu()) {
      assert!(t.elapsed() < Duration::from_secs(10), "{regime:?}: no frame of the new GPU's state");
    }
    s.pause();
    s.settle();
    let (at, fp, has) = s.with(|u| (u.generation(), u.fingerprint(), u.has_gpu()));
    assert!(has, "{regime:?}");
    assert_eq!(fp, host_run(&rule, &g, (0, 0), at), "{regime:?}: the state with the new GPU at generation {at}");
  }
}

/// No dispatch is larger than the device takes. A device of 65,535 workgroups a dimension is
/// passed by a huge universe only: waves of 2^19 windows made the miss path's atlas 65,536
/// workgroups tall, and wgpu refused the dispatch (`a_huge_universe_runs_in_the_memo_regime`). A
/// device of 256 is passed by these patterns: waves of 2^14 windows are 512 workgroups down the
/// atlas as it was laid out, and every kernel that is indexed along one axis runs folded into rows.
#[test]
fn dispatches_keep_to_the_devices_limit() {
  let Some(ctx) = narrow_context(256) else {
    eprintln!("no GPU, skipping");
    return;
  };
  assert_eq!(ctx.max_groups(), 256);
  let (mut dense, mut refused) = (0, 0);
  for (file, gens) in [("hutton32-computer/misc/chaotic.rle", 1024u64), ("golly/Patterns/Life/Signal-Circuitry/Unit-Life-Cell-512x512.rle", 512)] {
    let (g, rule) = load(file);
    let want = host_run(&rule, &g, (0, 0), gens);
    for gpu_miss in [false, true] {
      let c = Config { gpu_miss_path: gpu_miss, gpu_wave_capacity: Some(1 << 14), ..gpu_config(Regime::Memo) };
      let mut u = Universe::with_gpu(rule.clone(), c, ctx.clone()).unwrap();
      u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      u.step(gens);
      let what = format!("{file}: memo engine, GPU miss path {gpu_miss}");
      let s = u.stats();
      assert_eq!(s.gpu_error, None, "{what}: the GPU stopped");
      assert_eq!(u.fingerprint(), want, "{what}");
      let engines: Vec<ghl::EngineKind> = s.engines.iter().map(|e| e.0).collect();
      if gpu_miss {
        assert_eq!(engines, [ghl::EngineKind::GpuMemo], "{what}: the miss path fell back to the host");
      }
    }
    // the dense grid's kernels, with its tiles scattered and gathered in folded dispatches. A grid
    // taller or wider than one dispatch covers (8 rows a workgroup) is refused and the host runs
    // the universe: the first pattern's grid is, at 2,244 rows
    for (regime, engine) in [(Regime::PlainCells, ghl::EngineKind::GpuPlain), (Regime::SharedTile, ghl::EngineKind::GpuSharedTile)] {
      let mut u = Universe::with_gpu(rule.clone(), gpu_config(regime), ctx.clone()).unwrap();
      u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
      u.step(gens);
      let s = u.stats();
      let engines: Vec<ghl::EngineKind> = s.engines.iter().map(|e| e.0).collect();
      assert_eq!(u.fingerprint(), want, "{file}: {regime:?}");
      match s.gpu_error {
        None => {
          assert_eq!(engines, [engine], "{file}: {regime:?}");
          dense += 1;
        }
        Some(e) => {
          assert!(e.contains("more than one dispatch"), "{file}: {regime:?}: the GPU stopped: {e}");
          assert_eq!(engines, [ghl::EngineKind::Host], "{file}: {regime:?}");
          refused += 1;
        }
      }
    }
  }
  assert_eq!((dense, refused), (2, 2), "dense grids run on the GPU, and refused");
  // a grid taller than one dispatch covers (8 rows a workgroup) is refused, not dispatched
  let rule = Rule::named("B3/S23").unwrap();
  let k = ghl::gpu::brute::DenseKernels::new(&ctx, &rule).unwrap();
  assert!(ghl::gpu::brute::DenseGrid::new(&ctx, &k, 64, 8 * 256 - 2, 0, 0, None).is_ok());
  assert!(ghl::gpu::brute::DenseGrid::new(&ctx, &k, 64, 8 * 256 - 1, 0, 0, None).is_err());
}

/// The universe that passed the limit of a device as they come, 30,720 cells a side: its misses
/// grow the miss path's waves to 2^20 windows, and at 2^19 the atlas was 65,536 workgroups tall
/// (ignored: a quarter of a minute, with large buffers on the GPU).
#[test]
#[ignore]
fn a_huge_universe_runs_in_the_memo_regime() {
  if !has_gpu() {
    return;
  }
  let loaded = Pattern::load(sources::pattern("golly/Patterns/HashLife/Metacell/metapixel-galaxy.mc.gz")).unwrap();
  let rule = Rule::named("B3/S23").unwrap();
  let mut host = Universe::new(rule.clone(), Config::cpu()).unwrap();
  host.load(&loaded.pattern, (0, 0)).unwrap();
  host.step(1024);
  let mut u = Universe::new(rule, gpu_config(Regime::Memo)).unwrap();
  u.load(&loaded.pattern, (0, 0)).unwrap();
  u.step(1024);
  let s = u.stats();
  assert_eq!(s.gpu_error, None, "the GPU stopped");
  assert!(s.engines.iter().any(|e| e.0 == ghl::EngineKind::GpuMemo), "engines {:?}", s.engines.iter().map(|e| e.0).collect::<Vec<_>>());
  assert_eq!(u.fingerprint(), host.fingerprint());
}

/// A session's run held on the GPU's shared-tile kernel stays on the GPU, and the state it ends
/// at is the host's; held on the recursion after it, the GPU gives the state back.
#[test]
fn a_run_held_on_the_gpu_stays_there() {
  use ghl::live::{Session, SessionConfig, Speed, View};
  use ghl::EngineKind;
  use std::time::{Duration, Instant};
  let Ok(ctx) = ghl::GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(500, 400, 2, 91);
  let mut u = Universe::with_gpu(rule.clone(), Config { calibrate: false, detect_cycles: false, ..Config::default() }, ctx).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  let s = Session::new(u, SessionConfig { view: View::cells(0, 0, 500, 400), speed: Speed::Max, frame_interval: Duration::from_millis(2), ..Default::default() });
  let engines = s.engines();
  assert!(engines.iter().filter(|e| e.0.on_gpu()).all(|e| e.1.is_ok()), "{engines:?}");
  for (k, on_gpu) in [(EngineKind::GpuSharedTile, true), (EngineKind::Host, false)] {
    s.hold(Some(k));
    s.settle();
    s.play();
    let t = Instant::now();
    let mut seq = s.frame().seq;
    let mut frames = 0;
    while t.elapsed() < Duration::from_millis(800) {
      let Some(f) = s.frame_after(seq, Duration::from_millis(250)) else { continue };
      seq = f.seq;
      frames += 1;
      assert_eq!(f.holder.on_gpu(), on_gpu, "frame {} of a run held on {k:?}: held by {:?}", f.seq, f.holder);
    }
    s.pause();
    s.settle();
    // (a few frames are enough to tell who held the run; a machine busy with a build beside the
    // tests makes fewer than the display's pace)
    assert!(frames >= 4, "{frames} frames held on {k:?}");
    assert_eq!(s.status().held, Some(k));
    let (at, fp) = s.with(|u| (u.generation(), u.fingerprint()));
    assert_eq!(fp, host_run(&rule, &g, (0, 0), at), "held on {k:?}: the state at generation {at}");
  }
}

/// The nodes overlay syncs the host every frame while the engines race: a trial of the recursion
/// against the GPU whose copy was under way ends with the GPU's reign, and the universe keeps the
/// engine it flies with. (Once the trial launched the recursion as a challenger after the strides
/// had sent it out as the king; the engine was lost, the session thread panicked on a root that was
/// not in its engine, and a window that waited on the session hung: the instrument costs of
/// 2026-12-13.)
#[test]
fn a_racing_universe_synced_every_frame_keeps_its_engine() {
  use ghl::live::{Overlay, Session, SessionConfig, Speed, View};
  use std::time::{Duration, Instant};
  let Ok(ctx) = ghl::GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let (g, rule) = load("presets/hutton32b_8bit_counter.rle");
  let mut u = Universe::with_gpu(rule.clone(), Config { calibrate: false, ..Config::default() }, ctx).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  let b = u.bounding_box().unwrap();
  let s = std::sync::Arc::new(Session::new(u, SessionConfig { view: View::cells(b.x - 32, b.y - 32, b.w as u32 + 64, b.h as u32 + 64), speed: Speed::Max, frame_interval: Duration::from_millis(2), overlays: vec![Overlay::Nodes { level: 6 }], ..Default::default() }));
  // a look that must be answered within 10 s: a session thread that died answers none (the
  // thread that asked is left waiting; the test fails rather than hangs)
  let answered = |s: &std::sync::Arc<Session>| {
    let (tx, rx) = std::sync::mpsc::channel();
    let s = s.clone();
    std::thread::spawn(move || {
      let _ = tx.send(s.read(|u| u.generation()));
    });
    rx.recv_timeout(Duration::from_secs(10)).ok()
  };
  s.play();
  let t = Instant::now();
  let mut seq = 0;
  while t.elapsed() < Duration::from_secs(3) {
    if let Some(f) = s.frame_after(seq, Duration::from_millis(100)) {
      seq = f.seq;
    }
    assert!(answered(&s).is_some(), "the session stopped answering after {:?}", t.elapsed());
  }
  s.pause();
  let at = answered(&s).expect("the session answers after the run");
  let fp = s.with(|u| u.fingerprint());
  assert_eq!(fp, host_run(&rule, &g, (0, 0), at), "the state at generation {at}");
}

/// The GPU's last epoch as the visuals see it: each dispatch over the light cone of the box the
/// live cells had at the epoch's start, one wider than the last, and per tile the dispatches that
/// stepped it, which add up to the tiles stepped; the work and the link's bytes count the strides.
/// A read that does not wait (`read_later`, `word_later`, `lut_footprint_later`) is the read that
/// waits, of the generation it was asked at, though the GPU stepped on before it was taken; a
/// rectangle partly outside the grid reads 0 there, as `read_region` reads.
#[test]
fn a_read_later_is_the_read_of_its_generation() {
  if !has_gpu() {
    return;
  }
  // a soup of one plane, and the computer of many states the window's visuals are drawn on
  let (squares, hutton) = load("hutton32-computer/misc/squares.rle");
  for (rule, g, word_at, foot_rect) in [(Rule::named("B3/S23").unwrap(), random(600, 500, 2, 41), (101, 50), Rect::new(64, 64, 100, 80)), (hutton, squares, (300, 200), Rect::new(250, 150, 120, 90))] {
    let name = rule.name().to_string();
    let mut u = Universe::new(rule.clone(), gpu_config(Regime::SharedTile)).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    u.step(512);
    assert!(u.gpu_epoch().is_some(), "{name}: the GPU holds the state");
    let at = u.generation();
    let (w, h) = (g.w as u64, g.h as u64);
    let rects = [Rect::new(37, 21, w / 2, h / 2), Rect::new(-90, -70, w + 180, h + 140), Rect::new(5, h as i64 - 100, 1, 1)];
    let now: Vec<Vec<u8>> = rects
      .iter()
      .map(|r| {
        let mut v = vec![0u8; (r.w * r.h) as usize];
        u.read_region(*r, &mut v);
        v
      })
      .collect();
    assert!(now[0].iter().any(|&c| c != 0) && now[1].iter().any(|&c| c > 1 || name == "B3/S23"), "{name}: live rectangles");
    let (word_now, foot_now) = (u.word(word_at.0, word_at.1), u.lut_footprint(foot_rect));
    let reads: Vec<_> = rects.iter().map(|r| u.read_later(*r)).collect();
    let (word, foot) = (u.word_later(word_at.0, word_at.1), u.lut_footprint_later(foot_rect));
    assert!(reads.iter().all(|r| r.generation() == at) && word.generation() == at && foot.generation() == at);
    // the GPU steps on before the reads are taken, which come by polling alone
    u.step(512);
    assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), at + 512), "{name}: the state after the strides");
    assert!(u.gpu_epoch().is_some(), "{name}: the GPU still holds the state");
    for (i, mut r) in reads.into_iter().enumerate() {
      let t = std::time::Instant::now();
      let cells = loop {
        match r.finish() {
          Ok(c) => break c,
          Err(again) => {
            assert!(t.elapsed().as_secs() < 5, "{name}: rectangle {:?} never came by polling", rects[i]);
            r = again;
            std::thread::yield_now();
          }
        }
      };
      assert_eq!(cells, now[i], "{name}: rectangle {:?}", rects[i]);
    }
    assert_eq!(word.wait(), word_now, "{name}: the word");
    assert_eq!(foot.wait(), foot_now, "{name}: the footprint");
  }
}

/// The bounding box of a universe the GPU holds is exact at every generation it is asked at,
/// whether it comes from a census or with the epochs' records (asked for at every stride, as a
/// front end asks at every frame).
#[test]
fn the_gpus_bounding_box_is_exact_at_every_stride() {
  if !has_gpu() {
    return;
  }
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(500, 400, 2, 57);
  let mut u = Universe::new(rule.clone(), gpu_config(Regime::SharedTile)).unwrap();
  let mut host = Universe::new(rule.clone(), Config::cpu()).unwrap();
  u.load(&Pattern::Cells(g.clone()), (-30, 20)).unwrap();
  host.load(&Pattern::Cells(g.clone()), (-30, 20)).unwrap();
  for (i, n) in [64u64, 256, 32, 512, 128, 1024, 64].into_iter().enumerate() {
    u.step(n);
    host.step(n);
    assert_eq!(u.generation(), host.generation());
    assert!(i == 0 || u.gpu_epoch().is_some(), "stride {i}: the GPU holds the state");
    assert_eq!(u.bounding_box(), host.bounding_box(), "stride {i}, generation {}", u.generation());
  }
}

#[test]
fn the_gpus_epoch_and_traffic_are_counted() {
  if !has_gpu() {
    return;
  }
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(600, 500, 2, 93);
  let link0 = ghl::link_bytes();
  let mut u = Universe::new(rule.clone(), gpu_config(Regime::SharedTile)).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.step(2048);
  assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), 2048), "the state after the strides");
  let e = u.gpu_epoch().expect("the GPU holds the state");
  assert!(e.k > 0 && !e.dispatches.is_empty() && e.generations >= e.k as u64 * e.dispatches.len() as u64, "{} dispatches of k {} in {} generations", e.dispatches.len(), e.k, e.generations);
  assert_eq!(e.generation, u.generation());
  assert_eq!(e.stepped.len(), (e.nx * e.ny) as usize);
  assert_eq!(e.stepped.iter().map(|&n| n as u64).sum::<u64>(), e.tiles_stepped);
  assert!(e.tiles_stepped > 0 && e.stepped.iter().all(|&n| n as usize <= e.dispatches.len()));
  // the cones: each dispatch's rectangle holds the one before, and every tile stepped lies in the last
  for w in e.dispatches.windows(2) {
    let (a, b) = (w[0].rect, w[1].rect);
    assert!(b.0 <= a.0 && b.1 <= a.1 && b.2 >= a.2 && b.3 >= a.3, "{a:?} then {b:?}");
  }
  let last = e.dispatches.last().unwrap().rect;
  for (i, &n) in e.stepped.iter().enumerate() {
    let (tx, ty) = (i as u32 % e.nx, i as u32 / e.nx);
    assert!(n == 0 || (tx >= last.0 && tx < last.2 && ty >= last.1 && ty < last.3), "tile ({tx}, {ty}) stepped {n} times outside {last:?}");
  }
  // dispatch by dispatch, against the host stepped alongside from the epoch's start: the tiles that
  // changed and the live ones after it as each dispatch counted them, each changed tile among
  // those it stepped, and each tile it stepped within its rectangle
  let recorded = e.dispatches.len().min(ghl::inspect::EPOCH_DISPATCHES);
  assert!(e.dispatches.iter().enumerate().all(|(d, x)| x.changed.is_some() == (d < recorded) && x.live.is_some() == (d < recorded)));
  assert_eq!(e.stepped_by.len(), e.stepped.len());
  for (i, (&n, &by)) in e.stepped.iter().zip(&e.stepped_by).enumerate() {
    assert!(by.count_ones() <= n && (e.dispatches.len() > recorded || by.count_ones() == n), "tile {i}: stepped {n} times, by {by:#x}");
  }
  let start = e.start.expect("cells were live at the epoch's start");
  let (tw, th) = (e.tile.0 as i64, e.tile.1 as i64);
  let first = e.dispatches[0].rect;
  assert!(first.0 as i64 <= (start.0 - e.x - e.k as i64).max(0) / tw && first.2 as i64 > (start.2 - e.x + e.k as i64 - 1).min(e.w as i64 - 1) / tw, "the first dispatch {first:?} covers the start {start:?} wider by k");
  let mut h = Universe::new(rule.clone(), Config::cpu()).unwrap();
  h.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  h.step(e.generation - e.generations);
  let grid = Rect::new(e.x, e.y, e.w, e.h);
  let mut before = vec![0u8; grid.area() as usize];
  h.read_region(grid, &mut before);
  let mut after = before.clone();
  let tile_of = |i: usize| ((i as u64 % e.w) as i64 / tw, (i as u64 / e.w) as i64 / th);
  for d in 0..recorded {
    h.step(e.k as u64);
    h.read_region(grid, &mut after);
    let mut changed = vec![false; e.stepped.len()];
    let mut live = vec![false; e.stepped.len()];
    for (i, (&a, &b)) in before.iter().zip(&after).enumerate() {
      let (tx, ty) = tile_of(i);
      let t = (ty * e.nx as i64 + tx) as usize;
      changed[t] |= a != b;
      live[t] |= b != 0;
    }
    let x = e.dispatches[d];
    let count = |v: &[bool]| v.iter().filter(|&&c| c).count() as u32;
    assert_eq!((x.changed, x.live), (Some(count(&changed)), Some(count(&live))), "dispatch {d}: the tiles changed and live");
    for (t, &by) in e.stepped_by.iter().enumerate() {
      let (tx, ty) = (t as u32 % e.nx, t as u32 / e.nx);
      let stepped = by >> d & 1 == 1;
      assert!(!changed[t] || stepped, "dispatch {d}: tile ({tx}, {ty}) changed unstepped");
      assert!(!stepped || (tx >= x.rect.0 && tx < x.rect.2 && ty >= x.rect.1 && ty < x.rect.3), "dispatch {d}: tile ({tx}, {ty}) stepped outside {:?}", x.rect);
    }
    std::mem::swap(&mut before, &mut after);
  }
  eprintln!("the last epoch: {} dispatches of k {} ({recorded} checked one by one), {} tiles, {} stepped", e.dispatches.len(), e.k, e.stepped.len(), e.tiles_stepped);
  // an epoch of more dispatches than are recorded one by one: the first are, the rest only counted
  let mut config = gpu_config(Regime::SharedTile);
  config.tuning.gpu.epoch_start = Some(1 << 12);
  config.tuning.gpu.epoch_band = 1e9;
  let mut long = Universe::new(rule.clone(), config).unwrap();
  long.load(&Pattern::Cells(random(200, 200, 2, 7)), (0, 0)).unwrap();
  long.step(1 << 12);
  let le = long.gpu_epoch().expect("the GPU holds the state");
  assert!(le.dispatches.len() > ghl::inspect::EPOCH_DISPATCHES, "{} dispatches of k {} in {} generations", le.dispatches.len(), le.k, le.generations);
  assert!(le.dispatches.iter().enumerate().all(|(d, x)| x.changed.is_some() == (d < ghl::inspect::EPOCH_DISPATCHES)));
  assert!(le.dispatches[..ghl::inspect::EPOCH_DISPATCHES].iter().all(|x| x.live.is_some_and(|n| n > 0)));
  assert!(le.stepped.iter().zip(&le.stepped_by).all(|(&n, &by)| by.count_ones() <= n) && le.stepped_by.iter().any(|&by| by != 0));
  // the work: the dispatches and tiles of every epoch, the last among them
  let w = u.work();
  assert!(w.dispatches >= e.dispatches.len() as u64 && w.gpu_tiles >= e.tiles_stepped, "{w:?}");
  // the link: the soup uploaded, the dispatches' parameters sent and their records read back
  let d = ghl::link_bytes().since(&link0);
  use ghl::link::Purpose;
  assert!(d.to(Purpose::State) > 0 && d.to(Purpose::Steps) > 0 && d.from(Purpose::Steps) > 0, "{d:?}");
}

/// A race among the engines chosen goes to them alone on a universe with a GPU: without the
/// recursion, plain cells and the GPU's engines take the state from it; the GPU's engines alone;
/// one kernel alone, as if held there; the recursion beside the plain kernel. The GPU's dense grid
/// counts as either kernel (its strides are the shared-tile kernel's, whichever variant ran). The
/// state is the host's after each.
#[test]
fn a_race_goes_to_the_gpus_engines_chosen() {
  use ghl::EngineKind as K;
  use std::time::Duration;
  let Ok(ctx) = ghl::GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(500, 400, 2, 97);
  let mut u = Universe::with_gpu(rule.clone(), Config { calibrate: false, detect_cycles: false, ..Config::default() }, ctx).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  assert!(u.engines().iter().all(|e| e.1.is_ok()), "{:?}", u.engines());
  let dense = |k: K| matches!(k, K::GpuPlain | K::GpuSharedTile);
  let sets: [(&[K], &str); 4] = [
    (&[K::HostCells, K::GpuPlain, K::GpuSharedTile, K::GpuMemo], "without the recursion"),
    (&[K::GpuPlain, K::GpuSharedTile, K::GpuMemo], "the GPU's engines"),
    (&[K::GpuSharedTile], "the shared-tile kernel alone"),
    (&[K::Host, K::GpuPlain], "the recursion and the plain kernel"),
  ];
  for (among, what) in sets {
    u.race_among(among).unwrap();
    assert_eq!(u.held(), None);
    let mut ran: Vec<K> = Vec::new();
    for _ in 0..40 {
      let r = u.step_within(Duration::from_millis(4), 1024);
      for (k, t) in &r.by_engine {
        if t.generations > 0 && !ran.contains(k) {
          ran.push(*k);
        }
      }
    }
    assert!(!ran.is_empty(), "{what}: nothing ran");
    for k in &ran {
      assert!(among.contains(k) || (dense(*k) && among.iter().any(|&a| dense(a))), "{what}: a stride of the {k:?}; all: {ran:?}");
    }
    let at = u.generation();
    assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), at), "{what}: the state at generation {at}");
  }
  // every engine given back
  u.race_among(&ghl::RACE_ENGINES).unwrap();
  assert!(u.left_out().is_empty());
  for _ in 0..20 {
    u.step_within(Duration::from_millis(4), 1024);
  }
  let at = u.generation();
  assert_eq!(u.fingerprint(), host_run(&rule, &g, (0, 0), at), "every engine again: the state at generation {at}");
}

/// A read of the whole state at a zoom (`Universe::colours`, `Universe::coverage`) leaves a run held
/// on the GPU where it is: it reads a copy of the GPU's grid, and the GPU goes on with the state
/// and its epoch. (Each read once brought the state to the quadtree, so that a session's custom
/// overlay that took the colours every so often ended a held GPU run on the host.)
#[test]
fn a_zoomed_out_read_leaves_the_state_on_the_gpu() {
  use ghl::EngineKind;
  let Ok(ctx) = ghl::GpuContext::new() else {
    eprintln!("no GPU, skipping");
    return;
  };
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(192, 160, 2, 5);
  let mut u = Universe::with_gpu(rule.clone(), Config { calibrate: false, detect_cycles: false, ..Config::default() }, ctx).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.hold(Some(EngineKind::GpuSharedTile)).unwrap();
  let mut h = Universe::new(rule.clone(), Config::cpu()).unwrap();
  h.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  let (nx, ny, level) = (48usize, 40usize, 3u32);
  let palette = [[0.0f32; 3], [1.0; 3]];
  let zoomed = |u: &mut Universe| {
    let (mut live, mut mean, mut cover) = (vec![0u32; nx * ny], vec![0u32; nx * ny], vec![0u32; nx * ny]);
    u.colours(-8, -8, level, nx, ny, &palette, &mut live, &mut mean);
    u.coverage(-8, -8, level, nx, ny, &mut cover);
    (live, mean, cover)
  };
  for gens in [512u64, 1024] {
    u.step(gens);
    h.step(gens);
    let epoch = u.gpu_epoch().expect("the GPU holds the state").generation;
    let read = zoomed(&mut u);
    assert_eq!(u.holder(), EngineKind::GpuSharedTile, "after the read at generation {}", u.generation());
    assert_eq!(u.gpu_epoch().map(|e| e.generation), Some(epoch), "the epoch after the read");
    assert_eq!(read, zoomed(&mut h), "the zoomed-out read at generation {}", u.generation());
    assert!(read.0.iter().any(|&n| n > 0));
  }
  assert_eq!(u.fingerprint(), h.fingerprint(), "the state after the runs");
  // a session's frames of a zoomed-out view made by the host (no frame device) take the colours
  // and the coverage at every frame: the held run stays on the GPU through them
  use ghl::live::{Session, SessionConfig, View};
  for palette in [None, Some(vec![[0.0f32; 3], [1.0; 3]])] {
    let Ok(ctx) = ghl::GpuContext::new() else { return };
    let mut u = Universe::with_gpu(rule.clone(), Config { calibrate: false, detect_cycles: false, ..Config::default() }, ctx).unwrap();
    u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
    let s = Session::new(u, SessionConfig { view: View { x: -8, y: -8, w: 128, h: 104, level: 1 }, palette: palette.clone(), ..Default::default() });
    s.hold(Some(EngineKind::GpuSharedTile));
    s.settle();
    s.step(1024);
    s.settle();
    let (holder, epoch) = s.with(|u| (u.holder(), u.gpu_epoch().map(|e| e.generation)));
    assert_eq!((holder, epoch), (EngineKind::GpuSharedTile, Some(1024)), "a session's zoomed-out frames (palette {palette:?})");
    assert!(s.frame().generation == 1024);
  }
}

/// The machine's rates measured without a universe: every one is there, what follows from them is
/// what a universe made with them has, and a universe given its GPU later keeps the shipped ones.
#[test]
fn rates_are_measured_without_a_universe() {
  if !has_gpu() {
    return;
  }
  let ctx = ghl::GpuContext::new().unwrap();
  for name in ["B3/S23", "Hutton32b"] {
    let config = Config { calibrate: false, ..Config::default() };
    let mut u = Universe::new(Rule::named(name).unwrap(), config).unwrap();
    let t = std::time::Instant::now();
    let c = ghl::gpu::measure(&ctx, &u.rule(), &u.config()).unwrap();
    eprintln!("{name}: {c:?}, in {:.2} s", t.elapsed().as_secs_f64());
    let r = &c.rates;
    assert!(r.measured);
    for v in [r.r_b, r.r_p, r.r_i, r.dispatch_s, r.readback_s, r.wave_s] {
      assert!(v.is_finite() && v > 0.0, "{name}: {r:?}");
    }
    assert!((c.rho - r.r_b / r.r_p).abs() < 1e-9 * c.rho);
    assert!(c.r_b.len() == 2 && c.r_b[0].1 == r.r_b && c.r_p[0].1 == r.r_p, "{name}: {c:?}");
    // a universe scheduled with them
    let mut with = Config { calibrate: false, ..Config::default() };
    with.tuning.costs.rates = Some(r.clone());
    let v = Universe::new(Rule::named(name).unwrap(), with).unwrap();
    let o = v.observer();
    let of = o.calibration();
    assert_eq!((c.base_tile, c.floor_window, c.a1, c.a2, c.rho), (of.base_tile, of.floor_window, of.a1, of.a2, of.rho), "{name}");
    assert_eq!(c.floor_table(), o.floor_table());
    // one that gets its GPU later
    u.attach_gpu(ghl::gpu::GpuCore::new(ctx.clone(), &u.rule(), &u.config()).unwrap());
    assert!(!u.observer().calibration().rates.measured, "{name}: scheduled with the shipped rates");
  }
  // one made with its GPU measures them itself, and lies on the base tile they give
  let u = Universe::with_gpu(Rule::named("B3/S23").unwrap(), Config::default(), ctx).unwrap();
  let c = u.observer().calibration();
  assert!(c.rates.measured && c.r_b.len() == 2);
  assert_eq!((c.base_tile, 1 << u.base_tile_log2()), (1 << c.rates.base_tile_log2().clamp(3, 6), c.base_tile), "{c:?}");
}

/// Edits while the GPU runs the universe: made in its grid, which keeps the state, whatever they
/// name (cells of the pattern, empty ones, one cell twice, cells beyond the grid, the last ones
/// erased), after strides whose epochs run ahead of their records as after single generations; and
/// the cells after each, and after the generations that follow, are the host's.
#[test]
fn edits_are_made_in_the_gpus_grid() {
  if !has_gpu() {
    return;
  }
  for (rule, seed) in [("B3/S23", 3u32), ("Hutton32b", 5), ("B2/S34H", 7), ("B03/S23", 9)] {
    let rule = Rule::named(rule).unwrap();
    let g = random(120, 90, rule.states(), seed);
    let mut u = Universe::new(rule.clone(), Config { engines: Engines::Gpu, calibrate: false, detect_cycles: false, ..Config::default() }).unwrap();
    let mut host = Universe::new(rule.clone(), Config::cpu()).unwrap();
    for u in [&mut u, &mut host] {
      u.load(&Pattern::Cells(g.clone()), (-50, 20)).unwrap();
    }
    u.hold(Some(ghl::EngineKind::GpuSharedTile)).unwrap();
    let mut r = seed;
    let mut next = |n: u32| {
      r ^= r << 13;
      r ^= r >> 17;
      r ^= r << 5;
      r % n
    };
    for round in 0..18 {
      match round % 3 {
        // (few enough generations that a rule that fills the plane stays small for the host)
        0 => u.step_within(std::time::Duration::from_millis(3), 64),
        1 => u.step(1 + next(40) as u64),
        _ => u.step_within(std::time::Duration::from_millis(2), 33),
      };
      // (the odd generation of an alternating rule may be the host's: the edit is made there then)
      let held = u.holder().on_gpu();
      assert!(held || rule.alternates(), "{}: {:?} holds the state in round {round}", rule.name(), u.holder());
      let at = u.generation();
      host.step(at - host.generation());
      // (a rule of alternating generations keeps its cells inverted at odd ones: an edit names what is kept)
      let mut cells: Vec<((i64, i64), u8)> = (0..1 + next(60)).map(|_| ((next(160) as i64 - 70, next(130) as i64), next(rule.states()) as u8)).collect();
      cells.push(cells[0]);
      cells.push((cells[0].0, (cells[0].1 + 1) % rule.states() as u8));
      if round % 4 == 1 {
        // beyond the grid: a live one makes it larger, a dead one does not
        cells.push(((2600 + 90 * round as i64, -1500), 1));
        cells.push(((-1 << 40, 1 << 41), 0));
      }
      u.set_cells(&cells);
      host.set_cells(&cells);
      assert_eq!(u.holder().on_gpu(), held, "{}: the edit of round {round} brought the state down to {:?}", rule.name(), u.holder());
      assert_eq!(u.generation(), at);
      assert_eq!(u.population(), host.population(), "{}: population after the edit of round {round}", rule.name());
      assert_eq!(u.bounding_box(), host.bounding_box(), "{}: box after the edit of round {round}", rule.name());
      let look = Rect::new(-300, -200, 700, 600);
      let (mut a, mut b) = (vec![0u8; look.area() as usize], vec![0u8; look.area() as usize]);
      u.read_region(look, &mut a);
      host.read_region(look, &mut b);
      assert!(a == b, "{}: cells after the edit of round {round}", rule.name());
    }
    // every cell erased, in edits small enough for the grid
    // (from an odd generation of an alternating rule the first is the host's)
    u.step(4 - u.generation() % 2);
    let b = u.bounding_box().unwrap();
    let mut live = Vec::new();
    for y in (b.y..b.y1()).step_by(512) {
      for x in (b.x..b.x1()).step_by(512) {
        let part = Rect::new(x, y, 512, 512);
        let mut cells = vec![0u8; 512 * 512];
        u.read_region(part, &mut cells);
        live.extend(cells.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, _)| ((x + (i % 512) as i64, y + (i / 512) as i64), 0u8)));
      }
    }
    for part in live.chunks(1 << 15) {
      u.set_cells(part);
    }
    assert!(u.holder().on_gpu(), "{}: {:?}", rule.name(), u.holder());
    assert_eq!((u.population(), u.bounding_box()), (0, None));
    // and a glider's worth of cells into the empty grid
    let cells = [((5, 5), 1), ((6, 5), 1), ((7, 5), 1), ((7, 4), 1), ((6, 3), 1)];
    u.set_cells(&cells);
    let mut fresh = Universe::new(rule.clone(), Config::cpu()).unwrap();
    fresh.set_cells(&cells);
    u.step(200);
    fresh.step(200);
    assert_eq!(u.fingerprint(), fresh.fingerprint(), "{}: from an empty grid", rule.name());
  }
}

/// The device lost right after an edit in the GPU's grid, at the generation the host's state is
/// of: the universe goes on from there with the edit.
#[test]
fn an_edit_in_the_grid_outlives_the_device() {
  let Ok(ctx) = ghl::GpuContext::new() else { return };
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(100, 100, 2, 11);
  let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.attach_gpu(ghl::GpuCore::new(ctx.clone(), &rule, &Config::default()).unwrap());
  u.hold(Some(ghl::EngineKind::GpuSharedTile)).unwrap();
  u.step(64);
  // (a read of the whole state brings a copy to the host at this generation)
  u.fingerprint();
  u.step(16);
  let cells = [((300, 300), 1u8), ((301, 300), 1), ((302, 300), 1), ((50, 50), 0)];
  u.set_cells(&cells);
  let at = u.generation();
  let mut host = Universe::new(rule, Config::cpu()).unwrap();
  host.load(&Pattern::Cells(g), (0, 0)).unwrap();
  host.step(at);
  host.set_cells(&cells);
  assert_eq!(u.fingerprint(), host.fingerprint());
  ctx.set_lost();
  let back = u.generation();
  // (gone back to a generation the host held: with the edit where it is this one)
  if back == at {
    assert_eq!(u.fingerprint(), host.fingerprint());
  }
  u.step(30);
  assert_eq!(u.generation(), back + 30);
}

/// The device lost with kept states of its grid on their way: each comes back as it was or is
/// gone, and says which; none is waited for in vain.
#[test]
fn states_kept_on_a_device_that_is_lost() {
  use ghl::live::{Session, SessionConfig};
  let Ok(ctx) = ghl::GpuContext::new() else { return };
  let rule = Rule::named("B3/S23").unwrap();
  let g = random(400, 300, 2, 21);
  let mut u = Universe::new(rule.clone(), Config::cpu()).unwrap();
  u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
  u.attach_gpu(ghl::GpuCore::new(ctx.clone(), &rule, &Config::default()).unwrap());
  u.hold(Some(ghl::EngineKind::GpuSharedTile)).unwrap();
  let s = Session::new(u, SessionConfig::default());
  s.step(96);
  s.settle();
  assert!(s.status().holder.on_gpu());
  let mut kept = vec![s.keep()];
  s.step(32);
  s.settle();
  kept.push(s.keep());
  s.read(|_| ());
  // (as wgpu loses it: every mapping fails from here on)
  ctx.device.destroy();
  s.step(5);
  s.settle();
  let mut host = Universe::new(rule, Config::cpu()).unwrap();
  host.load(&Pattern::Cells(g), (0, 0)).unwrap();
  for k in &kept {
    let before = s.status().generation;
    s.go_to(k);
    s.settle();
    let at = s.status().generation;
    if k.is_gone() {
      assert_eq!(at, before);
    } else {
      assert_eq!(Some(at), k.generation());
      host.step(at - host.generation());
      let print = s.read(|u| u.fingerprint());
      assert_eq!(print, host.fingerprint());
    }
  }
}
