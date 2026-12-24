//! A session played as the UI plays it, timed every half second: a pattern at full speed on a
//! display of 500 frames a second, the view the UI fits it with on a screen (or another scale),
//! its frames made on the device as the UI has them made or cut on the session's thread, and the
//! GPU's engines attached on the frames' device as the UI attaches them. A line every `--every`
//! seconds: the time, the generation, generations a second and frames a second over the slice,
//! the median time to cut a frame, the engine of the last stride and its length, the holder of the
//! state, the races and the strides cut short so far. With `--zoom` the view changes scale on a
//! plan (a level of `2^level` cells a pixel for so many seconds, one after another, the centre
//! kept), as a front end zooming out and back in does; with `--until` the run ends at that
//! generation, and the time to reach it is the last line.
//!
//!     cargo run --release -p ghl --example playbench -- <pattern|soup:SIDE[:RULE]> [--rule NAME|FILE]
//!         [--config cpu|gpu] [--screen WxH] [--level L] [--device-frames] [--interval-ms MS]
//!         [--seconds S] [--until GEN] [--zoom L:S,L:S,...] [--every S] [--memory MB] [--blocks-on-device]
//!         [--still-ms MS] [--aside-ms MS] [--tsv FILE]
//!
//! `--still-ms MS`: the least a step of the recursion that is not known to pay may stand a shown
//! generation still, and the least an excursion may lose (`tuning.trials.still`, 20 ms unless
//! given; `scheduling.md`, section 5). `--aside-ms MS`: how long the recursion as king may be in one
//! step before the GPU stands in for it (`tuning.trials.aside`, 250 ms unless given; 0: never).
//! `--blocks-on-device`: zoomed-out frames reduced on the device where the GPU holds the state
//! (`SessionConfig::blocks_on_device`), with `--device-frames`. `--memory MB`: the host's memo limit.
//!
//! `--config gpu` attaches the GPU's engines once their kernels are compiled, on the device the
//! frames are made on when `--device-frames` is given (the UI's way); `cpu` (the default) runs the
//! host's engines alone. The view is the UI's fit of the pattern's box on the screen (2560x1440
//! unless given): whole pixels a cell where the box fits, else the fewest cells a pixel, a power of
//! two, with two blocks of slack; `--level L` takes `2^L` cells a pixel instead. `--zoom 0:5,1:5,0:15`
//! plays five seconds at a cell a pixel, five at two cells a pixel, fifteen at a cell a pixel again
//! (the fit's own level keeps the fit's view, which magnified to whole pixels a cell has fewer cells).
//! The measuring thread runs at the priority of the UI's frames thread (`tests/support/drive.rs`).

#[path = "../tests/support/drive.rs"]
mod drive;

use std::{
  io::Write,
  path::Path,
  time::{Duration, Instant},
};

use ghl::{
  live::{GpuState, Session, SessionConfig, Speed, View},
  Config, Grid, Pattern, Rule, Universe,
};

fn soup(side: usize, states: u32, seed: u64) -> Grid {
  let mut g = Grid::new(side, side);
  let mut s = seed | 1;
  for c in g.cells.iter_mut() {
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    *c = if s % 100 < 35 { 1 + (s >> 32) as u8 % (states as u8 - 1) } else { 0 };
  }
  g
}

/// The UI's fit of a box on a screen (`ui/src/app/view.rs`, `ViewState::fitting`): the level (0
/// where whole pixels a cell hold it) and the cells across and down at that level.
fn fit(bw: u64, bh: u64, sw: u32, sh: u32) -> (u32, u32, u32) {
  let (bw, bh) = (bw.max(1) as f64, bh.max(1) as f64);
  let (rw, rh) = (sw as f64, sh as f64);
  let n = (rw / bw).min(rh / bh).floor();
  if n >= 1.0 {
    // whole pixels a cell: the session's view is the screen's cells at that magnification
    let n = n as u32;
    return (0, sw.div_ceil(n), sh.div_ceil(n));
  }
  let mut k = 1;
  while k < 60 && (bw / (2f64).powi(k as i32) + 2.0 > rw || bh / (2f64).powi(k as i32) + 2.0 > rh) {
    k += 1;
  }
  (k, sw, sh)
}

/// A view of `w × h` pixels at `level`, centred on cell `(cx, cy)`.
fn centred(cx: i64, cy: i64, level: u32, w: u32, h: u32) -> View {
  View { x: (cx >> level) - w as i64 / 2, y: (cy >> level) - h as i64 / 2, w, h, level }
}

fn main() {
  let mut args: Vec<String> = std::env::args().skip(1).collect();
  let device = args.iter().position(|a| a == "--device-frames").map(|i| args.remove(i)).is_some();
  let blocks_on_device = args.iter().position(|a| a == "--blocks-on-device").map(|i| args.remove(i)).is_some();
  let mut take = |name: &str| -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    let v = args.remove(i + 1);
    args.remove(i);
    Some(v)
  };
  let rule_arg = take("--rule");
  let config_arg = take("--config").unwrap_or_else(|| "cpu".into());
  let (sw, sh): (u32, u32) = take("--screen").map_or((2560, 1440), |v| {
    let (w, h) = v.split_once('x').expect("--screen WxH");
    (w.parse().expect("--screen: the width"), h.parse().expect("--screen: the height"))
  });
  let level_arg: Option<u32> = take("--level").map(|s| s.parse().expect("--level L"));
  let interval = Duration::from_secs_f64(take("--interval-ms").map_or(2.0, |s| s.parse().expect("--interval-ms MS")) / 1e3);
  let seconds_arg: Option<f64> = take("--seconds").map(|s| s.parse().expect("--seconds S"));
  let until: Option<u64> = take("--until").map(|s| s.parse::<f64>().expect("--until GEN") as u64);
  let zoom: Vec<(u32, f64)> = take("--zoom").map_or(Vec::new(), |z| {
    z.split(',')
      .map(|p| {
        let (l, s) = p.split_once(':').expect("--zoom L:S,...");
        (l.parse().expect("--zoom: a level"), s.parse().expect("--zoom: seconds"))
      })
      .collect()
  });
  let every: f64 = take("--every").map_or(0.5, |s| s.parse().expect("--every S"));
  // (the host's memo limit, as the UI's --memory gives it; --limit-mb as well)
  let limit_mb: Option<u64> = take("--memory").or_else(|| take("--limit-mb")).map(|s| s.parse().expect("--memory MB"));
  let still_ms: Option<f64> = take("--still-ms").map(|s| s.parse().expect("--still-ms MS"));
  let aside_ms: Option<f64> = take("--aside-ms").map(|s| s.parse().expect("--aside-ms MS"));
  let tsv = take("--tsv");
  let arg = args.first().cloned().expect("a pattern, or soup:SIDE[:RULE]");

  // the pattern and its rule
  let (pattern, rule, name) = if let Some(spec) = arg.strip_prefix("soup:") {
    let mut it = spec.split(':');
    let side: usize = it.next().unwrap().parse().expect("soup:SIDE");
    let rule = Rule::named(rule_arg.as_deref().or(it.next()).unwrap_or("B3/S23")).unwrap();
    (Pattern::Cells(soup(side, rule.states(), 0x5EED)), rule, arg.clone())
  } else {
    let loaded = Pattern::load(&arg).unwrap_or_else(|e| panic!("{arg}: {e}"));
    let rule_name = rule_arg.clone().unwrap_or_else(|| if loaded.rule.is_empty() { "Hutton32b".into() } else { loaded.rule.clone() });
    let rule = if Path::new(&rule_name).is_file() { Rule::load(&rule_name) } else { Rule::named(&rule_name) }.unwrap_or_else(|e| panic!("rule {rule_name}: {e}"));
    (loaded.pattern, rule, Path::new(&arg).file_name().unwrap().to_string_lossy().into_owned())
  };
  let mut config = Config { host_memory_limit: limit_mb.map_or(Config::default().host_memory_limit, |m| m << 20), ..Config::default() };
  if let Some(ms) = still_ms {
    config.tuning.trials.still = Duration::from_secs_f64(ms / 1e3);
  }
  if let Some(ms) = aside_ms {
    config.tuning.trials.aside = if ms > 0.0 { Duration::from_secs_f64(ms / 1e3) } else { Duration::MAX };
  }
  let mut u = Universe::new(rule.clone(), config).unwrap();
  u.load(&pattern, (0, 0)).unwrap();
  let bbox = u.bounding_box().unwrap_or(ghl::Rect::new(0, 0, 1, 1));
  let (cx, cy) = (bbox.x + (bbox.w / 2) as i64, bbox.y + (bbox.h / 2) as i64);
  let (fit_level, fw, fh) = fit(bbox.w, bbox.h, sw, sh);
  let at = |level: u32| if level == fit_level { centred(cx, cy, level, fw, fh) } else { centred(cx, cy, level, sw, sh) };
  let first_level = zoom.first().map(|z| z.0).or(level_arg).unwrap_or(fit_level);
  let view = at(first_level);

  // the device the frames are made on, and the GPU's engines on it, as the UI does
  let ctx = (device || config_arg == "gpu").then(|| ghl::GpuContext::new().expect("a GPU"));
  let s = Session::new(u, SessionConfig { view, frame_interval: interval, frame_device: if device { ctx.clone() } else { None }, blocks_on_device, ..Default::default() });
  s.settle();
  println!(
    "{name}: rule {} ({} states), {} x {} cells; screen {sw} x {sh}, the fit at level {fit_level} ({fw} x {fh} cells{}); frames {} every {:.3} ms; {config_arg}; the session's priority {:?}",
    rule.name(),
    rule.states(),
    bbox.w,
    bbox.h,
    if fit_level == 0 { " at whole pixels a cell" } else { " a pixel" },
    if device { "made on the device" } else { "cut on the session's thread" },
    interval.as_secs_f64() * 1e3,
    SessionConfig::default().priority
  );
  if config_arg == "gpu" {
    let t = Instant::now();
    s.attach_gpu(ctx.clone());
    loop {
      match s.status().gpu {
        GpuState::Ready { seconds } => {
          println!("GPU kernels ready after {:.2} s ({:.2} s on their thread)", t.elapsed().as_secs_f64(), seconds);
          break;
        }
        GpuState::Failed(e) => panic!("GPU: {e}"),
        _ => std::thread::sleep(Duration::from_millis(5)),
      }
    }
  }

  // the plan: the zoom's phases, or one phase as long as asked (or until the generation)
  let plan: Vec<(u32, f64)> = if zoom.is_empty() { vec![(first_level, seconds_arg.unwrap_or(if until.is_some() { 600.0 } else { 20.0 }))] } else { zoom };
  let mut log = tsv.map(|p| {
    let new = !Path::new(&p).exists();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
    if new {
      writeln!(f, "pattern\tconfig\tframes\tphase\tlevel\tt_s\tgeneration\tgens_s\tframes_s\tcut_median_ms\tcut_max_ms\tengine\tstride_gens\tstride_ms\tholder\traces_held\traces_changed\tinterrupts").unwrap();
    }
    f
  });
  println!("     t s  level      generation      gens/s  frames/s  cut ms (median, max)  engine, last stride            holder        races held/changed  strides cut short");
  let _display = drive::FrameThread::raise();
  s.set_frame_interval(interval);
  s.set_speed(Speed::Max);
  s.play();
  let t0 = Instant::now();
  let mut last = s.frame();
  let mut reached: Option<f64> = None;
  'plan: for (phase, &(level, secs)) in plan.iter().enumerate() {
    if phase > 0 || level != first_level {
      s.set_view(at(level));
    }
    let phase_end = t0.elapsed().as_secs_f64() + secs;
    while t0.elapsed().as_secs_f64() < phase_end {
      // a slice of `every` seconds
      let (g0, f0, ts) = (last.generation, last.seq, t0.elapsed().as_secs_f64());
      let mut cuts = Vec::new();
      while t0.elapsed().as_secs_f64() < (ts + every).min(phase_end) {
        let Some(f) = s.frame_after(last.seq, Duration::from_millis(100)) else { continue };
        cuts.push(f.render.as_secs_f64() * 1e3);
        last = f;
        if until.is_some_and(|u| last.generation >= u) && reached.is_none() {
          reached = Some(t0.elapsed().as_secs_f64());
          break;
        }
      }
      let dt = t0.elapsed().as_secs_f64() - ts;
      let st = s.status();
      cuts.sort_by(f64::total_cmp);
      let (cut_median, cut_max) = (cuts.get(cuts.len() / 2).copied().unwrap_or(0.0), cuts.last().copied().unwrap_or(0.0));
      let gens = (last.generation - g0) as f64 / dt;
      let fps = (last.seq - f0) as f64 / dt;
      let engine = st.engine.map_or("-".to_string(), |e| format!("{e:?}"));
      println!(
        "{:8.2}  {:5}  {:14}  {:10.3e}  {:8.1}  {:8.3} {:9.3}     {:>14} {:>10} in {:7.3} ms  {:>12}  {:6}/{:<6}  {}",
        t0.elapsed().as_secs_f64(),
        last.view.level,
        last.generation,
        gens,
        fps,
        cut_median,
        cut_max,
        engine,
        st.stride.0,
        st.stride.1.as_secs_f64() * 1e3,
        format!("{:?}", st.holder),
        st.races.held,
        st.races.changed,
        st.interrupts
      );
      if let Some(f) = log.as_mut() {
        writeln!(
          f,
          "{name}\t{config_arg}\t{}\t{phase}\t{}\t{:.3}\t{}\t{:.4e}\t{:.1}\t{:.3}\t{:.3}\t{engine}\t{}\t{:.3}\t{:?}\t{}\t{}\t{}",
          if device { "device" } else { "cells" },
          last.view.level,
          t0.elapsed().as_secs_f64(),
          last.generation,
          gens,
          fps,
          cut_median,
          cut_max,
          st.stride.0,
          st.stride.1.as_secs_f64() * 1e3,
          st.holder,
          st.races.held,
          st.races.changed,
          st.interrupts
        )
        .unwrap();
      }
      if reached.is_some() {
        break 'plan;
      }
    }
  }
  s.pause();
  let reclaims = s.with(|u| u.stats().reclaims);
  match (until, reached) {
    (Some(u), Some(t)) => println!("generation {u} reached after {t:.2} s; {reclaims} reclaims"),
    (Some(u), None) => println!("generation {u} not reached in {:.2} s (generation {}); {reclaims} reclaims", t0.elapsed().as_secs_f64(), last.generation),
    _ => println!("{:.2} s, generation {}; {reclaims} reclaims", t0.elapsed().as_secs_f64(), last.generation),
  }
}
