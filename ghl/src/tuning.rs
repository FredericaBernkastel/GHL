//! Every choice the engine takes from a threshold, a table or a heuristic, as values a caller can
//! set per universe, and so per rule ([`crate::Config::tuning`]). The defaults are the values the
//! engine was measured and run with on this machine; setting none of them changes nothing.
//!
//! What is fixed, and why: the sizes of the data structures (tiles of 64×64 cells, nodes of
//! quadtrees, the GPU's word layout), which are what the code is written for, not choices; and
//! the bounds of correctness, which [`Tuning::validate`] checks instead of letting them go: a
//! base tile of 2×2 cells at least and 64×64 at most, of 4×4 at least for a rule whose generations
//! alternate (its two rules meet on even generations), shares within (0, 1], margins of at least
//! one, ranges in order.

use std::time::Duration;

use crate::{sched::Rates, Error, Result};

/// Which engines may race for a run ([`Tuning::racers`]). An engine left out does not run a
/// race or a trial; with none left the recursion runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Racers {
  /// the host's recursion (HashLife)
  pub host: bool,
  /// the host's plain cells (tiles or events)
  pub plain: bool,
  /// the GPU's engines
  pub gpu: bool,
}

impl Racers {
  pub const ALL: Racers = Racers { host: true, plain: true, gpu: true };
}

/// The engine that holds plain cells on the CPU ([`Tuning::plain_cells`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlainCells {
  /// tiles stepped by the rule's network where the CPU runs it, events where it runs lookups
  Auto,
  /// tiles (a rule whose form on the CPU is a network); a rule they cannot run gets events
  Tiles,
  /// events: only the cells whose neighbourhood changed, through the rule's LUT or tree
  Events,
  /// none: the recursion alone
  Off,
}

/// The engines' races and the GPU's kernels ([`crate::Config::tuning`]): every value a default
/// measured on this machine (the paper's equations (16) and (17) for the races), which a caller
/// can set otherwise for a universe, and so for its rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
  /// which engines race
  pub racers: Racers,
  /// which engine holds plain cells on the CPU: `Auto`
  pub plain_cells: PlainCells,
  /// the duels of a run
  pub race: Race,
  /// runs within a time budget (`Universe::step_for`, `step_within`)
  pub budget: Budget,
  /// the trials of the engines against the king, and the recursion's steps in flight
  pub trials: Trials,
  /// the GPU's kernels and epochs
  pub gpu: Gpu,
  /// what content plain cells take
  pub plain: Plain,
  /// where the CPU's lookups use the LUT and where the rule's tree
  pub lookups: Lookups,
  /// the base tile
  pub tiles: Tiles,
  /// the host's memory and threads
  pub memory: Memory,
  /// the cost model's rates and the cycle detection
  pub costs: Costs,
}

/// The duels of a run (the paper's equation (16)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Race {
  /// runs shorter than this many generations do not race (a UI stepping): 64
  pub min_generations: u64,
  /// the GPU joins a duel, or is fed by plain cells, for runs of this many generations (first to
  /// last): 64 to 2^21 (from 2^21 on, a dispatch's latency alone loses to the memo)
  pub gpu_generations: (u64, u64),
  /// the recursion runs alone this long before the GPU joins a duel: 1 ms
  pub host_solo: Duration,
  /// plain cells join a duel once the time passed is this share of what they would need for the
  /// rest of it ("the eighth"): 1/8
  pub plain_start: f64,
  /// how often waiting plain cells look at the time: 500 µs
  pub plain_poll: Duration,
  /// the CPU's tiles start at once where at least this share of their blocks repeat after two
  /// generations: 1/2
  pub eager_known: f64,
  /// content of at most this many tiles is small: plain cells start at once and the recursion
  /// has no solo lead: 256
  pub few_tiles: u64,
  /// the engine stayed with keeps its place if it is done within this much more time than the
  /// winner: 1.25
  pub incumbent_margin: f64,
  /// a challenger takes the place of the engine stayed with if it is done within this share of
  /// that engine's par time: 0.8
  pub challenger_share: f64,
  /// the par time is taken once the engine stayed with ran this many generations in this much
  /// busy time: 256, 50 ms
  pub par_after: (u64, Duration),
}

impl Default for Race {
  fn default() -> Self {
    Race {
      min_generations: 64,
      gpu_generations: (64, 1 << 21),
      host_solo: Duration::from_millis(1),
      plain_start: 1.0 / 8.0,
      plain_poll: Duration::from_micros(500),
      eager_known: 0.5,
      few_tiles: 256,
      incumbent_margin: 1.25,
      challenger_share: 0.8,
      par_after: (256, Duration::from_millis(50)),
    }
  }
}

/// Strides of plain cells and of the GPU within a time budget (`scheduling.md`, section 4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
  /// a stride grows below the first share of the budget and shrinks above the second: 0.3, 0.75
  pub stride_band: (f64, f64),
  /// the same on the GPU, whose strides carry a dispatch's latency: 0.45, 0.8
  pub stride_band_gpu: (f64, f64),
  /// the last stride fills this share of what is left of the budget: 0.9
  pub fill: f64,
  /// the longest stride of a run without an end of its own (`Universe::step_for`), log2
  /// generations: 30 (a universe in which nothing happens any more would double its strides
  /// without end)
  pub max_pace_log2: u32,
  /// the shortest stride on the GPU, log2: 4 (a stride has a dispatch's latency in it whatever
  /// its length); the second is unused (the recursion's shortest step is 2^6, a constant)
  pub min_pace_log2: (u32, u32),
  /// on the GPU with epochs ahead (each submitted before the record of the one before it is
  /// read), the share of the budget a stride's epoch takes on the GPU: 0.25. A frame drawn on the
  /// same queue waits for the epoch on its way, up to that long.
  pub gpu_ahead: f64,
}

impl Default for Budget {
  fn default() -> Self {
    Budget { stride_band: (0.3, 0.75), stride_band_gpu: (0.45, 0.8), fill: 0.9, max_pace_log2: 30, min_pace_log2: (4, 6), gpu_ahead: 0.25 }
  }
}

/// The trials of the engines against the king, the recursion's steps in flight, and its memo's
/// ceiling (`scheduling.md`, sections 3, 5 and 6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trials {
  /// a challenger becomes king when it made more generations than the king in the time each
  /// ran, by this margin: 1/8 (two engines of one pace would else take turns); before its trial's
  /// time is over, by as much as the king makes in this share of `first` at the least; the
  /// recursion by as much as it makes in all of `first`, whenever
  pub margin: f64,
  /// the first trial of an engine lasts this long: 250 ms; each trial it loses makes the next
  /// one twice as long, up to `longest`: 8 s
  pub first: Duration,
  pub longest: Duration,
  /// an engine that lost a trial rests this many times the trial's length before the next: 8
  /// (trials then take a ninth of the run at most)
  pub rest: u32,
  /// the recursion's rest, in trial lengths: 0. Its trials follow one another while it is not
  /// king: it runs on a thread of its own below the king's priority, and what it finds (a
  /// length past which its steps cost nothing) no other engine can
  pub rest_recursion: u32,
  /// the king's pace changed when this many strides in a row ran this factor faster or slower
  /// than strides of their length had: 4, 2; every engine's trial is then due (once a second at
  /// most)
  pub strikes: u32,
  pub off_pace: f64,
  /// strides shorter than this say nothing of the pace: 300 us
  pub min_timed: Duration,
  /// the recursion's home length moves to a length at which a generation costs less by this
  /// share: 1/8
  pub climb: f64,
  /// an excursion above the home length may lose this share of the time flown against the home
  /// pace before it ends: 1/4 (the next begins once twice the time was flown: a run keeps more
  /// than half the home pace whatever the content, and crosses a plateau that costs `H` seconds
  /// more than the home pace within `8 H`)
  pub allowance: f64,
  /// a step that is not known to pay may stand a displayed generation still for this share of
  /// the time flown: 1/4 (0: never for longer than `still`), and for `still` at the least: 20 ms
  pub stand: f64,
  pub still: Duration,
  /// a step is given up after this many times the time it is expected to take, and not before
  /// this long: 50 ms, 4
  pub deadline: (Duration, f64),
  /// a king that has been in one step for this long gives the state to the GPU, at its last landing,
  /// and goes on with the step beside it: 250 ms (`Duration::MAX`: never)
  pub aside: Duration,
  /// a step that does not fit the memory twice lowers the longest step by one for this long,
  /// twice as long when it happens again soon, within: 2 s to 64 s
  pub ceiling: (Duration, Duration),
  /// a challenging recursion's first step is what the king makes in this time: 16 ms
  pub first_step: Duration,
  /// blocks of 64x64 cells beyond which a state is not copied for a trial: 2^16 (2^28 cells,
  /// more than plain cells and the GPU's grids are for in a run of strides)
  pub max_blocks: usize,
  /// the buffers of a copy of plain cells kept for the next one, bytes: 64 MiB (a copy into fresh
  /// memory spends half its time in page faults)
  pub keep_bytes: usize,
}

impl Trials {
  /// By how much of the king's time (ns) a challenger `x` that ran `busy` ns has to be ahead to win
  /// [`scheduling.md`, section 3]: the margin of that time, and at the least, before the trial's
  /// time is `over`, the margin of a first trial's length (over a few milliseconds a rate says
  /// little). The recursion: a first trial's whole length, over or not. Its pace is that of content
  /// its memo knows, which may end with the next step: it won over the GPU by a lead of 30 to 180
  /// ms, then stood on one step for up to twelve seconds (`32x32 movie.mc`, 2026-12-24). A leap is
  /// ahead by more at once, and until then the recursion loses nothing by going on as challenger.
  pub(crate) fn lead(&self, x: crate::EngineKind, busy: f64, over: bool) -> f64 {
    let first = self.first.as_nanos() as f64;
    let least = match x {
      crate::EngineKind::Host => first,
      _ if over => 0.0,
      _ => self.margin * first,
    };
    (self.margin * busy).max(least)
  }
  /// The rest of engine `x` after a trial it lost, in trial lengths.
  pub fn rest_of(&self, x: crate::EngineKind) -> u32 {
    if x == crate::EngineKind::Host {
      self.rest_recursion
    } else {
      self.rest
    }
  }
}

impl Default for Trials {
  fn default() -> Self {
    Trials {
      margin: 0.125,
      first: Duration::from_millis(250),
      longest: Duration::from_secs(8),
      rest: 8,
      rest_recursion: 0,
      strikes: 4,
      off_pace: 2.0,
      min_timed: Duration::from_micros(300),
      climb: 0.125,
      allowance: 0.25,
      stand: 0.25,
      still: Duration::from_millis(20),
      deadline: (Duration::from_millis(50), 4.0),
      aside: Duration::from_millis(250),
      ceiling: (Duration::from_secs(2), Duration::from_secs(64)),
      first_step: Duration::from_millis(16),
      max_blocks: 1 << 16,
      keep_bytes: 64 << 20,
    }
  }
}

/// The GPU's kernels and epochs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gpu {
  /// the active tile, `(groups, rows, generations per dispatch k)`, in place of the first of the
  /// measured shapes the device fits; `None`: those (or `GHL_TILE_SHAPE`)
  pub tile_shape: Option<(u32, u32, u32)>,
  /// a second active-tile kernel of 12 generations where the first runs 16 (signals of period 6
  /// or 12): true
  pub k12: bool,
  /// the GPU tries its other kernel variants on long runs: true
  pub variant_trials: bool,
  /// the plain kernel is among them once this share of the active tiles changes: 0.9
  pub plain_share: f64,
  /// a trial needs epochs of this many generations: 64
  pub trial_min_generations: u64,
  /// a variant wins its trial at this share of the best one's time: 0.9
  pub trial_win: f64,
  /// epochs between trials, doubled after each lost one, within: 2 to 64
  pub trial_gap: (u32, u32),
  /// the first epoch in generations, after each upload as well; `None`: 1,024 at first and 32 k
  /// after an upload
  pub epoch_start: Option<u64>,
  /// the grid grows when a cell is this many generations from its edge: 512
  pub grow_at: u64,
  /// an epoch doubles when it took less than the target (`Config::epoch_target`) divided by this,
  /// and halves when it took more than the target times this: 2
  pub epoch_band: f64,
  /// the longest epoch in generations: 2^16
  pub epoch_max: u64,
  /// dispatches of the active-tile kernel recorded in one compute pass (as many uniform records):
  /// 1,024
  pub max_dispatches: u64,
  /// active tiles from which the scan lists them for an indirect dispatch: 256 (or
  /// `GHL_LIST_FROM`)
  pub list_from: Option<u32>,
  /// sweeps per memo burst at first: 8
  pub memo_burst: u32,
}

impl Default for Gpu {
  fn default() -> Self {
    Gpu {
      tile_shape: None,
      k12: true,
      variant_trials: true,
      plain_share: 0.9,
      trial_min_generations: 64,
      trial_win: 0.9,
      trial_gap: (2, 64),
      epoch_start: None,
      grow_at: 512,
      epoch_band: 2.0,
      epoch_max: 1 << 16,
      max_dispatches: 1024,
      list_from: None,
      memo_burst: 8,
    }
  }
}

/// What content plain cells take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plain {
  /// the census of the content counts up to this many places: 2^18
  pub census_places: u64,
  /// content is the tiles' where it has at most this many places or this share of distinct ones:
  /// 256, 1/4
  pub distinct: (u64, f64),
  /// plain cells take content that starts at this share of the memory limit or less: 1/8
  pub start_share: f64,
  /// and give it up at this share: 1/4
  pub give_up_share: f64,
  /// the events' cells (a rectangle) at most: 2^24 at the start, 2^25 at most
  pub events_cells: (u64, u64),
  /// active tiles times bit-planes from which a generation of the tiles is split among threads:
  /// 128
  pub par_min: usize,
}

impl Default for Plain {
  fn default() -> Self {
    Plain { census_places: 1 << 18, distinct: (256, 0.25), start_share: 1.0 / 8.0, give_up_share: 0.25, events_cells: (1 << 24, 1 << 25), par_min: 128 }
  }
}

/// Where the CPU's lookups use the LUT and where the rule's tree (`FormChoice::Lut` and
/// `RuleTree` set one of them whatever its size).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lookups {
  /// the recursion's floor windows use the LUT up to this many entries: 2^16 (one in the cache)
  pub floor_lut: usize,
  /// the events use it up to: 2^22
  pub events_lut: usize,
}

impl Default for Lookups {
  fn default() -> Self {
    Lookups { floor_lut: 1 << 16, events_lut: 1 << 22 }
  }
}

/// The base tile, log2 of its side, where `Config::base_tile_log2` does not set it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiles {
  /// a rule the CPU runs on a network: from the cost model's rho (Table II), within: 3 to 6
  pub network: (u32, u32),
  /// a rule the CPU runs on lookups: 1 (Golly's choice for rule tables; 2 for a rule whose
  /// generations alternate)
  pub lookups: u32,
}

impl Default for Tiles {
  fn default() -> Self {
    Tiles { network: (3, 6), lookups: 1 }
  }
}

/// The host's memory and threads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
  /// a step of the recursion may create nodes up to this share of the memory limit (bytes of a
  /// node, about): 1/48
  pub node_share: f64,
  /// steps of more generations than 2^this are budgeted: 10
  pub unbudgeted_k: u32,
  /// nodes a step may create on one thread before it goes on on several: 200,000 (a step that is
  /// done sooner, as most are once the memo knows the universe, never starts a thread)
  pub threads_after: u64,
  /// and only where the universe spreads over this many nodes at the fork level: 16
  pub threads_spread: u64,
  /// the share of the memory limit a reclaim leaves free at the least (`scheduling.md`,
  /// section 6): 1/8. A reclaim that keeps the results and leaves less drops the results; one
  /// that leaves less without them lets the memo run over the limit by this share
  pub least_room: f64,
  /// the states kept for a front end outside the quadtree ([`crate::live::Session::keep`]) take
  /// this share of the memory limit at most, beside the limit: 1/4. Beyond it the oldest are let
  /// go of
  pub kept_share: f64,
}

impl Default for Memory {
  fn default() -> Self {
    Memory { node_share: 1.0 / 48.0, unbudgeted_k: 10, threads_after: 200_000, threads_spread: 16, least_room: 1.0 / 8.0, kept_share: 0.25 }
  }
}

/// The cost model's rates and the cycle detection.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Costs {
  /// the scheduler's rates in place of the paper's or the calibrated ones (`Rates::paper`,
  /// `Config::calibrate`); `None`: those
  pub rates: Option<Rates>,
  /// the GPU looks for cycles on grids of at most this many tiles: 2^16
  pub gpu_cycle_tiles: Option<u64>,
  /// the cycle detector forgets the states it saw past this many: 2^16
  pub cycle_states: Option<usize>,
  /// an engine that lost a timed epoch is timed again after this many epochs, doubled each time,
  /// within: 2 to 256 (Algorithm 1's racer)
  pub racer_backoff: Option<(u64, u64)>,
}

impl Default for Tuning {
  fn default() -> Self {
    Tuning {
      racers: Racers::ALL,
      plain_cells: PlainCells::Auto,
      race: Race::default(),
      budget: Budget::default(),
      trials: Trials::default(),
      gpu: Gpu::default(),
      plain: Plain::default(),
      lookups: Lookups::default(),
      tiles: Tiles::default(),
      memory: Memory::default(),
      costs: Costs::default(),
    }
  }
}

impl Tuning {
  /// The values checked against the bounds of correctness and sense.
  ///
  /// # Errors
  ///
  /// `Error::Config` naming the first value out of its bounds.
  pub fn validate(&self) -> Result<()> {
    let bad = |what: &str| Err(Error::Config(format!("tuning: {what}")));
    let share = |x: f64| x > 0.0 && x <= 1.0;
    let r = &self.race;
    if r.gpu_generations.0 > r.gpu_generations.1 {
      return bad("race.gpu_generations: first above last");
    }
    if r.plain_start.is_nan() || r.plain_start <= 0.0 || !share(r.eager_known) || r.incumbent_margin < 1.0 || !share(r.challenger_share) {
      return bad("race: plain_start > 0, eager_known and challenger_share within (0, 1], incumbent_margin >= 1");
    }
    let b = &self.budget;
    let band = |x: (f64, f64)| share(x.0) && share(x.1) && x.0 < x.1;
    if !band(b.stride_band) || !band(b.stride_band_gpu) || !share(b.fill) || !share(b.gpu_ahead) || b.max_pace_log2 > 62 {
      return bad("budget: stride bands within (0, 1] and in order, fill within (0, 1], max_pace_log2 <= 62");
    }
    let t = &self.trials;
    if !(t.margin >= 0.0 && t.margin <= 4.0) || t.first.is_zero() || t.first > t.longest || t.rest == 0 || t.strikes == 0 || t.off_pace <= 1.0 {
      return bad("trials: margin within [0, 4], first above zero and not above longest, rest and strikes >= 1, off_pace > 1");
    }
    if !(t.climb > 0.0 && t.climb < 1.0) || !(t.allowance > 0.0 && t.allowance <= 0.5) || !(0.0..=1.0).contains(&t.stand) || t.still.is_zero() || t.deadline.0.is_zero() || t.deadline.1 < 1.0 || t.ceiling.0.is_zero() || t.ceiling.0 > t.ceiling.1 || t.first_step.is_zero() || t.max_blocks == 0 {
      return bad("trials: climb within (0, 1), allowance within (0, 1/2], stand within [0, 1], still, deadline and ceiling above zero and in order, deadline factor >= 1, first_step above zero, max_blocks >= 1");
    }
    let g = &self.gpu;
    if g.tile_shape.is_some_and(|s| s.0 == 0 || s.1 == 0 || s.2 == 0) || !share(g.plain_share) || !share(g.trial_win) || g.trial_gap.0 == 0 || g.trial_gap.0 > g.trial_gap.1 || g.max_dispatches == 0 || g.memo_burst == 0 || g.epoch_band <= 1.0 || g.epoch_max == 0 {
      return bad("gpu: tile shape nonzero, shares within (0, 1], trial_gap from 1 and in order, max_dispatches, memo_burst and epoch_max >= 1, epoch_band > 1");
    }
    if self.costs.racer_backoff.is_some_and(|b| b.0 == 0 || b.0 > b.1) || self.costs.cycle_states == Some(0) {
      return bad("costs: racer_backoff from 1 and in order, cycle_states >= 1");
    }
    let pl = &self.plain;
    if !share(pl.start_share) || !share(pl.give_up_share) || pl.start_share > pl.give_up_share || !share(pl.distinct.1) || pl.events_cells.0 > pl.events_cells.1 || pl.par_min == 0 {
      return bad("plain: shares within (0, 1], start_share <= give_up_share, events_cells in order, par_min >= 1");
    }
    let t = &self.tiles;
    if !(1..=6).contains(&t.lookups) || !(1..=6).contains(&t.network.0) || !(1..=6).contains(&t.network.1) || t.network.0 > t.network.1 {
      return bad("tiles: base tiles of 2x2 to 64x64 cells (log2 1 to 6), network range in order");
    }
    let m = &self.memory;
    if !share(m.node_share) || !share(m.kept_share) {
      return bad("memory: node_share and kept_share within (0, 1]");
    }
    if !(m.least_room > 0.0 && m.least_room <= 0.25) {
      return bad("memory: least_room within (0, 1/4]");
    }
    Ok(())
  }
}
