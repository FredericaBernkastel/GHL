//! Start-up micro-benchmarks for the scheduler's constants (roadmap Section 5.2): chained-dispatch
//! time, compute-pass and submit costs, read-back latency, the brute-force rate of the rule's
//! kernels, the probe rate on a table larger than the L2 cache and the insert rate of the claim
//! protocol. Every threshold of the paper comes from one RTX 5060 Ti; these runs replace them with
//! the machine's own. Two or three seconds in all.
//!
//! An idle card runs at a tenth of its clocks and takes some hundred milliseconds of work to raise
//! them, and a submission and the wait for it cost a tenth of a millisecond, as much as a small
//! run's work: single short runs gave rates 2 to 50 times too low (2026-12-23). So a rate is taken
//! by `pace`, over runs long enough and until the card is no faster.

use std::time::{Duration, Instant};

use super::{
  brute::{DenseGrid, DenseKernels},
  context::GpuContext,
  memo,
};
use crate::{inspect::Calibration, io::Grid, sched::Rates, Config, Result, Rule};

/// What calibration measured.
#[derive(Clone, Debug)]
pub struct Calibrated {
  pub rates: Rates,
  pub kernel: String,
  /// R_B per kernel, cell-updates/s
  pub r_b: Vec<(String, f64)>,
  /// R_P by table size: `(bytes, probes/s)`
  pub r_p: Vec<(u64, f64)>,
}

fn median(mut v: Vec<f64>) -> f64 {
  v.sort_by(|a, b| a.partial_cmp(b).unwrap());
  v[v.len() / 2]
}

/// Latencies: a chained dispatch, a compute pass, a submit, a dispatch with a 16-byte read-back.
pub fn latencies(ctx: &GpuContext) -> Result<(f64, f64, f64, f64)> {
  let nop = ctx.pipeline("nop", super::kernels::NOP, "main", true)?;
  let buf = ctx.storage("nop", 64);
  let bg = ctx.bind(&nop, &[&buf]);
  let run = |passes: usize, per_pass: usize, submits: usize| {
    ctx.timed(|| {
      for _ in 0..submits {
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        for _ in 0..passes {
          let mut pass = enc.begin_compute_pass(&Default::default());
          pass.set_pipeline(&nop);
          pass.set_bind_group(0, &bg, &[]);
          for _ in 0..per_pass {
            pass.dispatch_workgroups(1, 1, 1);
          }
        }
        ctx.submit(Some(enc.finish()));
      }
    })
  };
  let dispatch = 1.0 / pace(1.0, |n| run(1, n as usize, 1));
  let pass = 1.0 / pace(1.0, |n| run(n as usize, 1, 1)) - dispatch;
  let submit = median((0..3).map(|_| run(1, 1, 40) / 40.0).collect()) - dispatch;
  let readback = median(
    (0..9)
      .map(|_| {
        let t = Instant::now();
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        {
          let mut pass = enc.begin_compute_pass(&Default::default());
          pass.set_pipeline(&nop);
          pass.set_bind_group(0, &bg, &[]);
          pass.dispatch_workgroups(1, 1, 1);
        }
        ctx.submit(Some(enc.finish()));
        let _ = ctx.read_u32(&buf, 0, 4);
        t.elapsed().as_secs_f64()
      })
      .collect(),
  );
  Ok((dispatch.max(1e-7), pass.max(0.0), submit.max(0.0), readback))
}

/// A run a rate is taken over lasts this long at the least: the submission and the wait for it are
/// then a hundredth of it, and a front end that draws on the same device waits no longer than a
/// frame for one.
const RUN: Duration = Duration::from_millis(15);
/// Runs in a row that were no faster than the best by more than a thirtieth end a rate's
/// measurement: the clocks are up. So does the time, whatever the runs came to.
const SETTLED: u32 = 4;
const LONGEST: Duration = Duration::from_millis(700);

/// The best rate of runs of `n` rounds of `work` each, `run(n)` their seconds: more rounds until a
/// run lasts [`RUN`], then runs until the card is no faster ([`SETTLED`], [`LONGEST`]). Whatever
/// else the device does meanwhile makes a run slower, never faster.
pub(super) fn pace(work: f64, mut run: impl FnMut(u64) -> f64) -> f64 {
  let t0 = Instant::now();
  let (mut n, mut best, mut still) = (1u64, 0f64, 0);
  while still < SETTLED && t0.elapsed() < LONGEST {
    let t = run(n).max(1e-9);
    let rate = work * n as f64 / t;
    still = if rate > best * 1.03 { 0 } else { still + 1 };
    best = best.max(rate);
    if t < RUN.as_secs_f64() {
      // (a run shorter than that says little: it does not count towards the end)
      still = 0;
      n = (n * 2).max((n as f64 * (1.2 * RUN.as_secs_f64() / t).min(8.0)) as u64);
    }
  }
  best
}

/// The brute-force rate of the plain and shared-tile kernels, cell-updates/s: the plain kernel's on
/// a grid of 8192×8192 cells (smaller where the device binds no such buffer), whose generation
/// outlasts its dispatch many times over, and the active tile's on one of 2048×2048.
pub fn brute_rates(ctx: &GpuContext, k: &DenseKernels, states: u32) -> Result<(f64, f64)> {
  let mut seed = 0x9E37_79B9u32;
  let side = 2048usize;
  let mut block = Grid::new(side, side);
  for c in block.cells.iter_mut() {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    *c = (seed % states.max(1)) as u8;
  }
  // a square of `n × n` blocks
  let grid = |n: usize| -> Result<DenseGrid> {
    let mut g = Grid::new(n * side, n * side);
    for (y, row) in g.cells.chunks_exact_mut(n * side).enumerate() {
      for part in row.chunks_exact_mut(side) {
        part.copy_from_slice(&block.cells[(y % side) * side..][..side]);
      }
    }
    DenseGrid::new(ctx, k, g.w as u64, g.h as u64, 0, 0, Some(&g))
  };
  let (mut n, mut large) = (4, grid(4));
  while large.is_err() && n > 1 {
    n /= 2;
    large = grid(n);
  }
  let (mut g, cells) = (large?, ((n * side) as f64).powi(2));
  let plain = pace(cells, |gens| ctx.timed(|| g.step(ctx, k, gens, 0, false)));
  drop(g);
  let mut s = grid(1)?;
  let kk = k.tile_shape.2 as u64;
  let tile = pace((side * side) as f64 * kk as f64, |n| ctx.timed(|| s.step(ctx, k, n * kk, 0, true)));
  Ok((plain, tile))
}

/// Calibrate everything for the rule of `k`.
pub fn calibrate(ctx: &GpuContext, k: &DenseKernels, states: u32, mut base: Rates) -> Result<Calibrated> {
  // (the kernels first: the latencies are those of a card that works)
  let (plain, tile) = brute_rates(ctx, k, states)?;
  let (dispatch, pass, submit, readback) = latencies(ctx)?;
  let (r_p, r_i, table) = memo::calibrate_tables(ctx)?;
  base.r_b = plain;
  base.r_p = r_p;
  base.r_i = r_i;
  base.dispatch_s = dispatch;
  base.pass_s = pass;
  base.submit_s = submit;
  base.readback_s = readback;
  base.wave_s = 16.0 * dispatch;
  base.measured = true;
  Ok(Calibrated { rates: base, kernel: k.name(), r_b: vec![(format!("{} plain", k.name()), plain), (format!("{} shared tile", k.name()), tile)], r_p: vec![(table, r_p)] })
}

/// This machine's rates for `rule`, measured now, without a universe: for a front end that shows
/// them beside a universe given its GPU later, which runs with the shipped ones
/// ([`Config::calibrate`]). `rule` and `config`: the universe's ([`crate::Universe::rule`],
/// [`crate::Universe::config`]). The base tile, the floor and the thresholds are those a universe
/// made with these rates would have; nothing that runs is changed.
///
/// It takes two or three seconds (longer where the driver has yet to compile the kernels) on the
/// caller's thread and shares the device's queue with whatever else submits to it: call it from a
/// thread of its own, and while the GPU does not step a universe, whose epochs would count as the
/// measurement's time.
pub fn measure(ctx: &GpuContext, rule: &Rule, config: &Config) -> Result<Calibration> {
  let mut ctx = ctx.clone();
  ctx.trusted = config.trusted_kernels;
  let kernels = DenseKernels::with_tuning(&ctx, rule, &config.tuning.gpu)?;
  // (the host's rate is not measured: the shipped one)
  let paper = crate::universe::paper_rates(rule);
  let c = calibrate(&ctx, &kernels, rule.states(), paper)?;
  // (a device lost on the way timed nothing)
  ctx.check()?;
  let Calibrated { rates, kernel, r_b, r_p } = c;
  let (a, t) = (crate::universe::base_tile_of(rule, config, &rates), rates.thresholds());
  Ok(Calibration { kernel, r_b, r_p, rho: rates.rho(), base_tile: 1 << a, floor_window: 2 << a, a1: t.a1, a2: t.a2, rates })
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A card at a tenth of its clocks that raises them over a third of a second of work, each run
  /// with the time of its submission on top: the rate found is that of the raised clocks, where one
  /// short run gives a twentieth of it.
  #[test]
  fn a_rate_is_that_of_a_card_that_woke() {
    for (top, submit) in [(1.4e12, 150e-6), (3.0e11, 100e-6), (2.0e9, 200e-6)] {
      let work = 2048.0 * 2048.0;
      let mut worked = 0.0;
      let mut run = |n: u64| {
        let clocks = (0.1 + 0.9 * worked / 0.33f64).min(1.0);
        let t = n as f64 * work / (top * clocks) + submit;
        worked += t;
        t
      };
      let first = work / run(1);
      let r = pace(work, &mut run);
      assert!(first < 0.15 * top, "guard: a short run on an idle card: {first:.2e} of {top:.2e}");
      assert!(r > 0.95 * top && r <= top, "{r:.3e} of {top:.3e}");
    }
  }
}
