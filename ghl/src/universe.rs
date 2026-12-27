//! The universe: a rule, its cells and the engines that advance them, behind the interface of
//! Section 7 of the roadmap. The state lives either in the host recursion's quadtree or on the
//! GPU; every epoch the scheduler chooses the engine (paper Algorithm 1), counters are published
//! to the observers, and queued map requests are answered.

use std::{
  ops::Range,
  sync::{Arc, RwLock},
  time::{Duration, Instant},
};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
  cpu::{self, reclaim, BruteWave, Engine, LevelStats},
  inspect::{self, Calibration, Depth, EngineUse, Hub, LevelCounters, LevelInfo, MemoEntry, MemoStats, Observer, Planes, RegionEngine, RegionInfo, Sample, Slot, SlotState, StepTrace, Taps, Tile, Wave, Work},
  io::{write_rle, Format, Grid, Pattern},
  later::{Later, Pending},
  query::{Contender, EngineKind, EngineTime, Fingerprint, Memory, RaceRecord, Rect, Stats, StepReport, TileSummary},
  rule::Rule,
  sched::{cost, Controller, KernelClass, Mode, Policy, PolicyKind, Rates, Regime, Scheduler},
  tile::{TileId, NONE},
  tuning::{PlainCells, Tuning},
  Error, Result,
};

/// The race of the engines and the recursion's flight (`scheduling.md`): a child of this module,
/// for the engines' fields.
#[path = "race.rs"]
mod race;
pub use race::{RACE_RECORDS, RACE_SLICE};
pub(crate) use race::{Frozen, FrozenBuffers};

/// Which engines a universe may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Engines {
  /// the host's engines: the recursion, and plain cells on sparse tiles where the memo carries
  /// nothing; a bulk run races the two and keeps the state of the first to finish. No GPU is
  /// opened: the GPU's engines run on request ([`Engines::Gpu`], [`Universe::with_gpu`])
  #[default]
  Auto,
  /// the same as `Auto`
  Cpu,
  /// require a GPU: Algorithm 1 chooses among its engines and the host recursion per epoch
  Gpu,
}

/// Settings of a universe. The defaults are the paper's choices; every threshold the scheduler
/// uses is calibrated at start-up when `calibrate` is set.
#[derive(Clone, Debug)]
pub struct Config {
  /// log2 of the base tile's side; `None`: from the rule's `rho` (8×8 cells for Hutton32b and
  /// Hutton32, 16×16 for Life-like rules)
  pub base_tile_log2: Option<u32>,
  pub engines: Engines,
  /// run one regime only; `None`: Algorithm 1 chooses per epoch
  pub regime: Option<Regime>,
  /// the memo engine's step, log2 of generations; `None`: the step rule (one base tile's side
  /// while content is new, longer where the memo carries the universe)
  pub step_log2: Option<u32>,
  /// the host recursion's step when it runs alone, log2; `None`: adapted to `epoch_target`
  pub host_step_log2: Option<u32>,
  /// the engine per region; the uniform floor by default (see [`Controller::Uniform`])
  pub controller: Controller,
  /// measure the scheduler's constants at start-up, for a universe made with its GPU. One that is
  /// given it later ([`Universe::attach_gpu`]) goes on with the shipped rates: what they decide
  /// in a run by default, the base tile, was chosen when it was made. `ghl::gpu::measure` measures
  /// them alone
  pub calibrate: bool,
  /// race the host recursion and the dense kernels in the latency-bound regime
  pub race: bool,
  pub detect_cycles: bool,
  /// reclaim the host's nodes above this many bytes
  pub host_memory_limit: u64,
  /// samples kept in the observers' history
  pub history: usize,
  /// compile kernels that passed their cell-exact tests without naga's runtime checks
  pub trusted_kernels: bool,
  /// the wall time an epoch aims at
  pub epoch_target: Duration,
  /// run the host recursion level-synchronously and record every step wave by wave for
  /// `trace_step` (the batches the GPU's miss path dispatches); off, the host runs the faster
  /// depth-first recursion, which interns nodes in another order
  pub trace: bool,
  /// log2 of the lattice the root stays aligned to (tile IDs, regions and sweep tiles up to this
  /// size sit on the absolute lattice)
  pub align_log2: u32,
  /// threads of the host recursion: with two or more, a HashLife step that has outgrown one
  /// thread's first 200,000 nodes goes on on that many (shared tables, results exactly those of
  /// one thread). `None`: one thread. Threads pay on universes that spread wide (measured on four
  /// cores: 1.7 to 1.9 times with the recursion alone, 1.1 to 1.4 beside the tiles of a duel) and
  /// cost on narrow ones and on ones that are serial in time, such as a tape being read (0.5
  /// times); nothing built so far tells the two apart reliably beforehand, so the choice is the
  /// caller's. The tiles use the machine's threads on their own (`GHL_THREADS`)
  pub threads: Option<usize>,
  /// resolve the memo engine's misses on the GPU (Stage 3); off: the host learns them (Stage 2)
  pub gpu_miss_path: bool,
  /// split the GPU's node table into shards of this many entries (log2); `None`: as large as one
  /// binding allows
  pub gpu_table_shard_log2: Option<u32>,
  /// split dense GPU grids above this many words into shards; `None`: as large as one binding
  pub gpu_grid_shard_words: Option<u64>,
  /// the GPU memo tables' first sizes, log2 of node and tile slots; `None`: 2^20 and 2^18. They
  /// are rebuilt twice as large as they fill
  pub gpu_table_log2: Option<(u32, u32)>,
  /// windows per level and wave of the GPU's miss path at first; `None`: 4096. They double after
  /// an overflow
  pub gpu_wave_capacity: Option<u32>,
  /// where the rule's gate network computes it, on the CPU and on the GPU; `None`: where it was
  /// measured to outrun the platform's lookups ([`crate::rule::Network::platforms`],
  /// [`Rule::forms`]). A rule without a network ignores it; `cpu_form` and `gpu_form` take
  /// precedence
  pub network_on: Option<crate::rule::Platforms>,
  /// the form that computes the rule on the CPU (network, adder tree, LUT, rule tree), in place of
  /// the default measured for it ([`Rule::forms`] says which it is and who chose it); a form the
  /// rule does not have is an error when the universe is made
  pub cpu_form: Option<crate::rule::FormChoice>,
  /// the same on the GPU
  pub gpu_form: Option<crate::rule::FormChoice>,
  /// every threshold and heuristic the engine decides by ([`crate::tuning`]): which engines race
  /// and the races' thresholds, the pins, the runs within a time budget, the chases, the GPU's
  /// kernels and epochs, what plain cells take, the lookups, the base tile, the host's memory and
  /// threads, the cost model's rates; the defaults are the values measured on this machine, and
  /// the universe checks them against the bounds of correctness when it is made
  pub tuning: Tuning,
}


impl Default for Config {
  fn default() -> Self {
    Config {
      base_tile_log2: None,
      engines: Engines::Auto,
      regime: None,
      step_log2: None,
      host_step_log2: None,
      controller: Controller::Uniform,
      calibrate: true,
      race: true,
      detect_cycles: true,
      host_memory_limit: 8 << 30,
      history: 4096,
      trusted_kernels: true,
      epoch_target: Duration::from_millis(8),
      trace: false,
      align_log2: 10,
      threads: None,
      gpu_miss_path: true,
      gpu_table_shard_log2: None,
      gpu_grid_shard_words: None,
      gpu_table_log2: None,
      gpu_wave_capacity: None,
      network_on: None,
      cpu_form: None,
      gpu_form: None,
      tuning: Tuning::default(),
    }
  }
}

impl Config {
  /// The host recursion only.
  pub fn cpu() -> Config {
    Config { engines: Engines::Cpu, calibrate: false, ..Config::default() }
  }
  /// The host recursion with a fixed step of `2^k` generations.
  pub fn cpu_step(k: u32) -> Config {
    Config { host_step_log2: Some(k), ..Config::cpu() }
  }
}

/// The root of the host's quadtree: the node, its level and its top-left cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Root {
  pub id: u32,
  pub level: usize,
  pub x: i64,
  pub y: i64,
}

/// A state kept for a rewind: the root of its quadtree and its generation. The nodes under it are
/// kept through every reclaim.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
  root: Root,
  generation: u64,
  serial: u64,
}

/// The serial of the mark that keeps the host's last state while a GPU is attached
/// ([`Core::note_host`]); the snapshots' serials begin at 1.
const ANCHOR: u64 = 0;

/// A kept state of a universe ([`Universe::snapshot`]): a handle, cheap to copy. The state itself
/// stays in the universe's quadtree, where it shares every node with the states around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Snapshot {
  slot: u32,
  serial: u64,
  /// the generation of the kept state
  pub generation: u64,
}

/// Ends the step a universe is in from another thread ([`Universe::interrupt`]): the recursion
/// gives up its step and the universe stays at the generation before it, plain cells stop after
/// the generation they are in. What was memoized stays. The flag is taken down when the call
/// returns, so raising it while nothing runs ends the next call at once.
#[derive(Clone, Debug)]
pub struct Interrupt(Arc<std::sync::atomic::AtomicBool>);

impl Interrupt {
  pub fn raise(&self) {
    self.0.store(true, std::sync::atomic::Ordering::SeqCst);
  }
  pub fn clear(&self) {
    self.0.store(false, std::sync::atomic::Ordering::SeqCst);
  }
  pub fn is_raised(&self) -> bool {
    self.0.load(std::sync::atomic::Ordering::SeqCst)
  }
}

/// A thread that raises a universe's interrupt at a deadline: what keeps a run within a time
/// budget when a stride turns out long. It sleeps in slices of a millisecond while a deadline is
/// set and is parked otherwise.
struct Watch {
  /// the deadline, and whether it passed and the interrupt was raised for it
  state: std::sync::Mutex<(Option<Instant>, bool)>,
  quit: std::sync::atomic::AtomicBool,
  thread: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl Watch {
  fn new(flag: Arc<std::sync::atomic::AtomicBool>) -> Arc<Watch> {
    use std::sync::atomic::Ordering::SeqCst;
    let w = Arc::new(Watch { state: std::sync::Mutex::new((None, false)), quit: std::sync::atomic::AtomicBool::new(false), thread: std::sync::Mutex::new(None) });
    let me = w.clone();
    let inherit = crate::prio::Inherit::here();
    let handle = std::thread::Builder::new().name("ghl-watch".into()).spawn(move || {
      let _mmcss = inherit.take_up();
      loop {
        if me.quit.load(SeqCst) {
          return;
        }
        let wait = {
          let mut st = me.state.lock().unwrap();
          match st.0 {
            None => None,
            Some(d) => {
              let now = Instant::now();
              if now >= d {
                flag.store(true, SeqCst);
                *st = (None, true);
                None
              } else {
                Some((d - now).min(Duration::from_millis(1)))
              }
            }
          }
        };
        match wait {
          Some(d) => std::thread::sleep(d),
          None => std::thread::park(),
        }
      }
    });
    // (at the priority of the thread whose strides it ends, given by its handle before it first
    // runs: a late deadline is a late frame)
    if let Ok(h) = &handle {
      inherit.give(h);
    }
    *w.thread.lock().unwrap() = handle.ok();
    w
  }
  /// Raise the interrupt at `deadline`, unless [`Watch::disarm`] comes first.
  fn arm(&self, deadline: Instant) {
    *self.state.lock().unwrap() = (Some(deadline), false);
    if let Some(t) = self.thread.lock().unwrap().as_ref() {
      t.thread().unpark();
    }
  }
  /// No deadline any more; `true` when the last one passed and the interrupt was raised for it.
  fn disarm(&self) -> bool {
    let mut st = self.state.lock().unwrap();
    let fired = st.1;
    *st = (None, false);
    fired
  }
}

impl Drop for Universe {
  fn drop(&mut self) {
    // every engine comes home, and the threads of the race end
    if let Ok(mut c) = self.core.write() {
      c.race_home();
    }
    if let Some(w) = self.watch.take() {
      w.quit.store(true, std::sync::atomic::Ordering::SeqCst);
      if let Some(t) = w.thread.lock().unwrap().take() {
        t.thread().unpark();
        let _ = t.join();
      }
    }
  }
}

/// `GHL_TRACE` is set, or a front end keeps the records: the strides of a run and the parts of a
/// race say how long they took ([`crate::trace::line`]).
pub(crate) fn tracing() -> bool {
  crate::trace::on()
}

/// Milliseconds since the first traced line, for the traces' lines.
pub(crate) fn trace_ms() -> f64 {
  static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
  T0.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e3
}


/// The generations a run within a time budget that has no end of its own is given
/// ([`Universe::step_for`]): more than any run reaches.
const UNENDING: u64 = u64::MAX >> 2;

/// The end of the count: generation 2^62. A run stops there ([`StepReport::end`]); no call runs
/// past it.
pub const END: u64 = 1 << 62;

/// The engines of a run, in the order [`Universe::engines`] lists them: those a run is held on
/// ([`Universe::hold`]) and raced among ([`Universe::race_among`]).
pub const RACE_ENGINES: [EngineKind; 5] = [EngineKind::Host, EngineKind::HostCells, EngineKind::GpuPlain, EngineKind::GpuSharedTile, EngineKind::GpuMemo];

/// Why [`Universe::engines`] says an engine takes no strides that the caller left out of the race
/// ([`Universe::race_among`]).
pub const LEFT_OUT: &str = "left out of the race: no stride or trial goes to it unless the run is held on it";

/// Every engine of [`RACE_ENGINES`], a bit each.
const ALL_RACING: u8 = (1 << RACE_ENGINES.len()) - 1;

/// The bit of `k` among [`RACE_ENGINES`].
fn race_bit(k: EngineKind) -> Option<u8> {
  RACE_ENGINES.iter().position(|&e| e == k).map(|i| 1 << i)
}

/// The shortest room [`round_landing`] cuts: 2^20 generations. A shorter one costs the recursion
/// little wherever it lands, and cut, it is reckoned again sooner: plain cells near the edge then
/// count their live cells' box more often (the session's test of a long step of plain cells showed
/// 8 frames with a new generation in 0.4 s against the 10 it asks for).
pub(crate) const ROUND_FROM: u64 = 1 << 20;

/// A room of `room` generations from generation `gen`, cut to end on the roundest generation
/// within its second half: the one in `(gen + room / 2, gen + room]` with the most trailing zero
/// bits (more than half the room). A room that reaches the end of the count, or is endless, stays,
/// and so does one shorter than [`ROUND_FROM`].
///
/// The recursion lands on generations a power of two apart, and its memo holds the states of
/// those landings: a run cut at the edge to a room of any length lands on a state none of them
/// is, and the next run from it pays the cold cost of every level again. The 32x32 movie
/// (`32x32 movie.mc`) ran to 2^62 in strides of 2^61 - 3678, 2^61 - 3678 and 7356 generations
/// (37.9 s, all but half a second of it in the first two); its rooms cut to 2^60 make four
/// strides of 2^60, the last three under a millisecond each (20.6 s in all, the same state at
/// 2^62: 2026-12-18).
pub(crate) fn round_landing(gen: u64, room: u64) -> u64 {
  if room < ROUND_FROM || gen.saturating_add(room) >= END {
    return room;
  }
  let (lo, end) = (gen + room / 2, gen + room);
  // (the highest bit in which they differ is set in `end`; the roundest generation above `lo` is
  // `end` with the bits below it cleared)
  let d = 63 - (lo ^ end).leading_zeros();
  (end & !((1u64 << d) - 1)) - gen
}


/// The last host step, as recorded (waves and the windows of every brute-force wave).
#[derive(Clone, Debug)]
struct HostTrace {
  generation: u64,
  k: usize,
  waves: Vec<[u32; 4]>,
  brute: Vec<BruteWave>,
  inserts: Vec<u64>,
}

/// A reclaim of the host's memo done in parts, between the strides of a run within a time budget.
struct ReclaimJob {
  job: cpu::reclaim::Job,
  /// the results of the nodes that are kept are kept as well (a second pass drops them)
  keep_results: bool,
  began: Instant,
  spent: Duration,
  turns: u32,
}

/// Everything behind the universe's lock.
pub struct Core {
  pub(crate) rule: Rule,
  pub(crate) config: Config,
  pub(crate) host: Engine,
  pub(crate) root: Root,
  pub(crate) generation: u64,
  pub(crate) sched: Scheduler,
  pub(crate) policy: Option<Policy>,
  pub(crate) taps: Taps,
  trace: Option<HostTrace>,
  gpu_trace: Option<StepTrace>,
  /// the last step rehearsed, and what it was asked for: the state's root and generation, and the
  /// step's log2 ([`Universe::rehearse_step`])
  rehearsed: Option<(Root, u64, u32, Arc<inspect::StepRecord>)>,
  /// what [`Universe::colours`] keeps from frame to frame
  blocks: crate::blocks::Scratch,
  /// the view whose generations are counted, since when, and whether an edit came between
  /// ([`Universe::blend_begin`])
  blend: Option<(Rect, u64, bool)>,
  totals: Vec<(EngineKind, EngineTime)>,
  epoch: u64,
  reclaims: u64,
  overflows: u64,
  /// the error after which the GPU's engines stopped
  gpu_error: Option<String>,
  last_engine: Option<EngineKind>,
  policy_switches: u64,
  /// the current call steps a fixed number of generations (no time budget)
  bulk: bool,
  /// active cells when Algorithm 1 last looked
  active: f64,
  /// the engine a front end holds the run on ([`Universe::hold`]): a fixed regime set at run time,
  /// by the engine it names, over `config.regime` ([`Core::regime`])
  pub(crate) hold: Option<EngineKind>,
  /// the engines a front end left out of the race ([`Universe::race_among`]): bit `i` for
  /// `RACE_ENGINES[i]`; none by default
  left_out: u8,
  /// the engine that takes the state for the run in progress where the recursion is left out of
  /// the race and holds it ([`Core::place`]): a fixed regime as a hold's, for the call it is set in
  stand_in: Option<EngineKind>,
  /// plain cells on sparse tiles, where the rule and the CPU have that engine
  #[cfg(target_arch = "x86_64")]
  tiles: Option<cpu::tiles::Tiles>,
  /// plain cells by events, for a rule without a network (which has no tiles)
  sparse: Option<cpu::sparse::Sparse>,
  /// the engines' own counters as last read (the tiles' generations, tiles and strips, the events'
  /// generations and cells, the recursion's nodes, the GPU's dispatches and tiles stepped), and
  /// what they add up to in the universe's life ([`Core::work`])
  work_raw: [u64; 9],
  work_total: [u64; 9],
  /// the tiles (or the events' grid) hold the state of `generation`, newer than the host's quadtree
  tiles_ahead: bool,
  /// the host root and generation whose state the tiles hold as well, while they do
  tiles_at: Option<(Root, u64)>,
  /// whether the content under a root is for the tiles, and the places that hold a base tile:
  /// `(root ID, level, answer, places)`
  census: (u32, usize, bool, u64),
  /// the longest step (log2) a bulk run of the host takes: lowered when a step outgrew the memory
  host_step_cap: u32,
  /// the recursion runs a stride of its own pace ([`Core::run_for`]): one HashLife step of the
  /// stride's length (capped after a step that outgrew the memory), not the scheduler's
  paced_step: bool,
  /// the bounding box's cells, for the cell-updates of the reports: `(root, level, epoch, cells)`
  bbox_cache: (u32, usize, u64, f64),
  /// how far the universe may run with every cell within its edge ([`Core::room`]): from the state
  /// of generation `.0`, to generation `.1`, within the edge `.2`; reckoned again once a run would
  /// pass it, the edge moves (a root made again about another centre), after an edit, a load, a
  /// restore
  edge_until: Option<(u64, u64, Rect)>,
  /// the states kept for a rewind, by the slot of their handle
  marks: Vec<Option<Mark>>,
  mark_serial: u64,
  /// set from another thread to end the step in progress (the hub's flag)
  interrupt: Arc<std::sync::atomic::AtomicBool>,
  /// the next stride of 64 generations or more holds a race of every engine in the stride itself
  /// ([`Universe::race_again`])
  race_again: bool,
  /// a race held in a stride ([`Core::duel`]): when its stride began; when the state's way to the
  /// other engines is given up (`None`: never), and whether it was; the engines that ran in it;
  /// the engine it is held against, and the seconds its stride takes at that engine's pace (0:
  /// no such pace)
  race_began: Option<Instant>,
  race_until: Option<Instant>,
  race_gave_up: bool,
  race_sides: u32,
  race_incumbent: Option<EngineKind>,
  race_par: f64,
  /// what held the state when the stride of a race that was asked for began (its way to the others
  /// takes it from there before the duel): the king of the duel's record
  race_king: Option<EngineKind>,
  /// the size of plain cells' state ([`Core::plain_size`]) when its way to the quadtree was last
  /// given up: no race in a stride is tried from a state as large
  gave_up_at: Option<usize>,
  /// a stride is in progress ([`Core::stride`]), and the population its samples carry: the last
  /// count and when it was made
  striding: bool,
  /// a run within a time budget is in progress ([`Core::run_for`]): the memo is reclaimed in parts
  slicing: bool,
  /// the reclaim in parts under way ([`Core::reclaim_turn`]; it goes along with the recursion
  /// when it flies, and is carried on there), and the bytes the host held after the last reclaim
  reclaim_job: Option<ReclaimJob>,
  held_after_reclaim: u64,
  reclaims_in_parts: u64,
  sample_pop: std::sync::Mutex<(u128, Option<Instant>)>,
  races: crate::query::Races,
  /// the last races, oldest first ([`Universe::race_records`]), and the races recorded
  race_log: std::collections::VecDeque<crate::query::RaceRecord>,
  race_seq: u64,
  /// plain cells that ran alone stopped because they outgrew what they are for
  plain_outgrown: bool,
  /// the schedule of the engines' race, the recursion's flight, and the engines that are out
  /// ([`race`])
  race: race::Race,
  #[cfg(feature = "gpu")]
  pub(crate) gpu: Option<crate::gpu::GpuCore>,
}

/// A universe of one rule.
pub struct Universe {
  core: Arc<RwLock<Core>>,
  hub: Arc<Hub>,
  /// the deadline of runs within a time budget, once one was made
  watch: Option<Arc<Watch>>,
  /// the time spent in strides since the state was last set whole ([`Universe::ran`])
  ran: Duration,
}

/// The class of the kernel that computes `rule` on the GPU (`gpu`) or on the CPU, by its form
/// there ([`Rule::forms`]; without the count of gates, which builds an adder tree: the step
/// reports ask it every epoch).
fn kernel_class(rule: &Rule, gpu: bool) -> KernelClass {
  let p = if gpu { crate::rule::Platform::Gpu } else { crate::rule::Platform::Cpu };
  match (rule.form_on(p, |_| 0), rule.life_like_masks()) {
    (crate::rule::Form::Network { .. }, Some(_)) => KernelClass::LifeLike,
    (crate::rule::Form::Network { .. }, None) => KernelClass::Circuit,
    (crate::rule::Form::Lut, _) => KernelClass::Lut,
    (crate::rule::Form::RuleTree, _) => KernelClass::Tree,
  }
}

/// Whether the CPU runs the rule's gate network (compiled) or its adder tree, not lookups.
fn on_network(rule: &Rule) -> bool {
  matches!(rule.cpu_use(), crate::rule::Use::Network | crate::rule::Use::Adder)
}

/// The base tile of a universe of `rule`, log2 of its side: the configuration's, else by `rates`
/// for a rule on its network, and the smallest for one on lookups.
pub(crate) fn base_tile_of(rule: &Rule, config: &Config, rates: &Rates) -> u32 {
  let t = config.tuning.tiles;
  let a = config.base_tile_log2.unwrap_or_else(|| if on_network(rule) { rates.base_tile_log2().clamp(t.network.0, t.network.1) } else { t.lookups });
  if rule.alternates() { a.max(2) } else { a }
}

/// The paper's rates for `rule`: the GPU's by its form on the GPU, the host's by its form on the
/// CPU.
pub(crate) fn paper_rates(rule: &Rule) -> Rates {
  Rates { host_r_b: Rates::paper(kernel_class(rule, false)).host_r_b, ..Rates::paper(kernel_class(rule, true)) }
}

/// What a universe knows of its GPU beside the rates: the brute force of its kernels and the probes of
/// a table, as calibrated, and the kernels' name.
#[derive(Default)]
struct Found {
  r_b: Vec<(String, f64)>,
  r_p: Vec<(u64, f64)>,
  kernel: String,
}

/// `rule` with its network on the platforms `config` names, where it names them.
fn rule_for(rule: Rule, config: &Config) -> Result<Rule> {
  let rule = match config.network_on {
    Some(on) => rule.with_network_on(on),
    None => rule,
  };
  if config.cpu_form.is_some() || config.gpu_form.is_some() {
    return rule.with_forms(config.cpu_form, config.gpu_form);
  }
  Ok(rule)
}

impl Universe {
  /// A universe of `rule`, with a GPU of its own when `config` allows and one is available.
  pub fn new(rule: Rule, config: Config) -> Result<Universe> {
    #[cfg(feature = "gpu")]
    {
      if config.engines == Engines::Gpu {
        return Universe::with_gpu(rule, config, crate::gpu::GpuContext::new()?);
      }
    }
    if config.engines == Engines::Gpu {
      return Err(Error::Gpu("this build has no GPU support (feature \"gpu\")".into()));
    }
    Universe::build(rule, config, None)
  }

  /// A universe on a GPU the caller owns (a shared `Device` and `Queue`).
  #[cfg(feature = "gpu")]
  pub fn with_gpu(rule: Rule, config: Config, gpu: crate::gpu::GpuContext) -> Result<Universe> {
    Universe::build(rule, config, Some(gpu))
  }

  #[cfg(feature = "gpu")]
  fn build(rule: Rule, config: Config, gpu: Option<crate::gpu::GpuContext>) -> Result<Universe> {
    config.tuning.validate()?;
    let rule = rule_for(rule, &config)?;
    let mut rates = paper_rates(&rule);
    let mut found = Found::default();
    let gpu = match gpu {
      Some(ctx) => {
        let g = crate::gpu::GpuCore::new(ctx, &rule, &config)?;
        if config.calibrate {
          let c = g.calibrate()?;
          rates = c.rates.clone();
          found = Found { r_b: c.r_b.clone(), r_p: c.r_p.clone(), kernel: c.kernel.clone() };
        } else {
          found.kernel = g.kernel_name();
        }
        Some(g)
      }
      None => None,
    };
    // the caller's rates over the paper's and the calibrated ones
    if let Some(r) = &config.tuning.costs.rates {
      rates = r.clone();
    }
    let u = Universe::assemble(rule, config, rates, found, gpu.is_some())?;
    if let Some(mut g) = gpu {
      let mut core = u.core.write().unwrap();
      g.set_base_tile(core.host.a as u32);
      core.gpu = Some(g);
    }
    Ok(u)
  }

  #[cfg(not(feature = "gpu"))]
  fn build(rule: Rule, config: Config, _gpu: Option<()>) -> Result<Universe> {
    config.tuning.validate()?;
    let rule = rule_for(rule, &config)?;
    let rates = config.tuning.costs.rates.clone().unwrap_or_else(|| paper_rates(&rule));
    Universe::assemble(rule, config, rates, Found::default(), false)
  }

  fn assemble(rule: Rule, config: Config, rates: Rates, found: Found, has_gpu: bool) -> Result<Universe> {
    let class = kernel_class(&rule, has_gpu);
    // a rule the CPU runs on its LUT or tree is stepped cell by cell: on base tiles of 2×2 cells
    // (Golly's choice for such rules), so that the LUT is asked once per distinct 4×4 window and
    // everything larger is memoized. That is a rule without a gate network, and one whose network
    // lost to those lookups on the CPU (`Network::platforms`: a network compiled at run time, which
    // the CPU interprets, and the embedded networks measured slower there); a network that won
    // runs compiled on 8×8 tiles and up and on the CPU's tiles of plain cells
    let cpu_network = on_network(&rule);
    let a = base_tile_of(&rule, &config, &rates);
    if !(1..=6).contains(&a) {
      return Err(Error::Config(format!("base tiles of 2x2 to 64x64 cells, not 2^{a}")));
    }
    let racing: Vec<Regime> = if has_gpu && config.tuning.racers.gpu { vec![Regime::HostRecursion, Regime::SharedTile, Regime::PlainCells] } else { vec![Regime::HostRecursion] };
    let mut sched = Scheduler::new(rates.clone(), class, a, &racing, config.controller);
    if let Some(b) = config.tuning.costs.racer_backoff {
      sched.racer = crate::sched::Racer::with_backoff(&racing, b);
    }
    if let Some(n) = config.tuning.costs.cycle_states {
      sched.cycles.cap = n;
    }
    if let Some(k) = config.host_step_log2 {
      sched.host_step_log2 = k;
    }
    if let Some(k) = config.step_log2 {
      sched.step.step_log2 = k;
    }
    let k0 = sched.host_step_log2 as usize;
    let mut host = Engine::new(&rule, a as usize, k0);
    host.set_floor_lut(config.tuning.lookups.floor_lut);
    // the empty tile as the root: nothing is interned before the first pattern, so that a pattern
    // loaded into a fresh universe gets the IDs the harness's engine gives it
    let root = Root { id: 0, level: a as usize, x: 0, y: 0 };
    let rho = rates.rho();
    let calibration = Calibration {
      kernel: if found.kernel.is_empty() { format!("{class:?}") } else { found.kernel },
      r_b: found.r_b,
      r_p: found.r_p,
      rho,
      base_tile: 1 << a,
      floor_window: 2 << a,
      a1: sched.thresholds.a1,
      a2: sched.thresholds.a2,
      rates,
    };
    let hub = Arc::new(Hub::new(calibration, cost::floor_table(rho, a), config.history));
    let policy = make_policy(&config, &sched, a as usize);
    // nor do lookups pay on the CPU's tiles: their plain cells are events
    let plain = config.tuning.plain_cells;
    #[cfg(target_arch = "x86_64")]
    let tiles = if a <= 6 && config.align_log2 >= a && (cpu_network || plain == PlainCells::Tiles) && matches!(plain, PlainCells::Auto | PlainCells::Tiles) { cpu::tiles::Tiles::new(&rule) } else { None };
    let core = Core {
      rule,
      config,
      host,
      root,
      generation: 0,
      sched,
      policy,
      taps: Taps::empty(),
      trace: None,
      gpu_trace: None,
      rehearsed: None,
      blocks: Default::default(),
      blend: None,
      totals: Vec::new(),
      epoch: 0,
      reclaims: 0,
      overflows: 0,
      gpu_error: None,
      last_engine: None,
      policy_switches: 0,
      bulk: true,
      active: 0.0,
      #[cfg(target_arch = "x86_64")]
      tiles: None,
      sparse: None,
      work_raw: [0; 9],
      work_total: [0; 9],
      tiles_ahead: false,
      hold: None,
      left_out: 0,
      stand_in: None,
      tiles_at: None,
      census: (NONE, 0, false, 0),
      host_step_cap: 62,
      paced_step: false,
      bbox_cache: (NONE, 0, 0, 0.0),
      edge_until: None,
      marks: Vec::new(),
      mark_serial: 0,
      interrupt: hub.interrupt.clone(),
      race_again: false,
      race_began: None,
      race_until: None,
      race_gave_up: false,
      race_sides: 0,
      race_incumbent: None,
      race_par: 0.0,
      race_king: None,
      gave_up_at: None,
      striding: false,
      slicing: false,
      reclaim_job: None,
      held_after_reclaim: 0,
      reclaims_in_parts: 0,
      sample_pop: std::sync::Mutex::new((0, None)),
      races: Default::default(),
      race_log: Default::default(),
      race_seq: 0,
      plain_outgrown: false,
      race: Default::default(),
      #[cfg(feature = "gpu")]
      gpu: None,
    };
    #[cfg(target_arch = "x86_64")]
    let events = match plain {
      PlainCells::Auto => tiles.is_none() && !cpu_network,
      PlainCells::Tiles => tiles.is_none(),
      PlainCells::Events => true,
      PlainCells::Off => false,
    };
    #[cfg(target_arch = "x86_64")]
    let tiles = tiles.map(|mut t| {
      t.set_par_min(core.config.tuning.plain.par_min);
      t
    });
    #[cfg(target_arch = "x86_64")]
    let sparse = if events { cpu::sparse::Sparse::new(&core.rule) } else { None }.map(|mut e| {
      e.set_lut_max(core.config.tuning.lookups.events_lut);
      e
    });
    #[cfg(target_arch = "x86_64")]
    let core = Core { sparse, tiles, ..core };
    Ok(Universe { core: Arc::new(RwLock::new(core)), hub, watch: None, ran: Duration::ZERO })
  }

  /// The core to read from, its quadtree current: a state the tiles are ahead with is brought
  /// over first (and a GPU whose device is known to be lost is given up, [`Core::settle_gpu`]).
  fn core(&self) -> std::sync::RwLockReadGuard<'_, Core> {
    {
      let c = self.core.read().unwrap();
      if !c.tiles_ahead && !c.gpu_lost() && !c.flying() {
        return c;
      }
    }
    {
      let mut c = self.core.write().unwrap();
      c.settle_gpu();
      c.race_land();
      c.sync_host();
    }
    self.core.read().unwrap()
  }
  /// The core to change: a recursion in flight with the state comes home first
  /// ([`Core::race_land`]).
  fn core_mut(&mut self) -> std::sync::RwLockWriteGuard<'_, Core> {
    let mut c = self.core.write().unwrap();
    c.settle_gpu();
    c.race_land();
    c
  }

  /// The core to change what does not depend on where the state lies: the recursion flies on.
  fn core_as_is(&mut self) -> std::sync::RwLockWriteGuard<'_, Core> {
    self.core.write().unwrap()
  }

  /// The core to read the state from whoever holds it: a GPU whose device is known to be lost
  /// is given up first, and a recursion in flight with the state comes home.
  fn landed(&self) -> std::sync::RwLockReadGuard<'_, Core> {
    {
      let c = self.core.read().unwrap();
      if !c.gpu_lost() && !c.flying() {
        return c;
      }
    }
    {
      let mut c = self.core.write().unwrap();
      c.settle_gpu();
      c.race_land();
    }
    self.core.read().unwrap()
  }

  /// The core as it is, for what does not depend on where the state lies.
  fn peek(&self) -> std::sync::RwLockReadGuard<'_, Core> {
    self.core.read().unwrap()
  }

  /// The core as it is, a GPU whose device is known to be lost given up first.
  fn settled(&self) -> std::sync::RwLockReadGuard<'_, Core> {
    {
      let c = self.core.read().unwrap();
      if !c.gpu_lost() {
        return c;
      }
    }
    self.core.write().unwrap().settle_gpu();
    self.core.read().unwrap()
  }

  /// `f` of the core, `sync`: with its quadtree current ([`Universe::core`]), else as it is. A
  /// read that finds the GPU's device lost (its read-backs failed) is made again by the host,
  /// once the universe went on there.
  fn ask<R>(&self, sync: bool, mut f: impl FnMut(&Core) -> R) -> R {
    {
      let c = if sync { self.core() } else { self.landed() };
      let r = f(&c);
      if !c.gpu_lost() {
        return r;
      }
    }
    self.core.write().unwrap().settle_gpu();
    let c = if sync { self.core() } else { self.landed() };
    f(&c)
  }

  pub fn rule(&self) -> Rule {
    self.peek().rule.clone()
  }
  pub fn config(&self) -> Config {
    self.peek().config.clone()
  }
  /// The base tile's side, log2.
  pub fn base_tile_log2(&self) -> u32 {
    self.peek().host.a as u32
  }
  pub fn has_gpu(&self) -> bool {
    #[cfg(feature = "gpu")]
    {
      // (its engines may be out on a chase; a lost device's are given up)
      let c = self.settled();
      c.gpu.is_some() || c.gpu_out()
    }
    #[cfg(not(feature = "gpu"))]
    {
      false
    }
  }

  // ---- content ------------------------------------------------------------------------------

  /// Paste a pattern with its top-left cell at `origin`; its live cells replace those under them.
  /// `Err` where a live cell of it lies outside the universe's edge ([`Universe::edge`]); nothing
  /// is pasted then.
  pub fn load(&mut self, pattern: &Pattern, origin: (i64, i64)) -> Result<()> {
    let hub = self.hub.clone();
    let mut c = self.core_mut();
    c.race_home();
    c.sync_host();
    c.load(pattern, origin)?;
    c.after_edit(&hub);
    Ok(())
  }

  /// Set cells: `((x, y), state)`. An edit costs the cells it sets: where plain cells hold the
  /// state it is made in their tiles (the ones around it are stepped in full for two generations,
  /// no other), else in the quadtree, whose untouched nodes keep their IDs and their results.
  ///
  /// A cell outside the universe's edge is left out ([`Universe::edge`]).
  pub fn set_cells(&mut self, cells: &[((i64, i64), u8)]) {
    let hub = self.hub.clone();
    let mut c = self.core_mut();
    let e = c.edge();
    if cells.iter().all(|&((x, y), _)| e.contains(x, y)) {
      c.edit(cells, &hub);
    } else {
      let inside: Vec<((i64, i64), u8)> = cells.iter().copied().filter(|&((x, y), _)| e.contains(x, y)).collect();
      c.edit(&inside, &hub);
    }
  }

  /// Empty the rectangle, of whatever size: a small one costs the cells in it and is an edit
  /// like any other ([`Universe::set_cells`]); a larger one is cut out of the quadtree, at the
  /// cost of what lies along its sides.
  pub fn clear_rect(&mut self, rect: Rect) {
    const SMALL: u128 = 1 << 20;
    if rect.w as u128 * rect.h as u128 > SMALL {
      let hub = self.hub.clone();
      let mut c = self.core_mut();
      c.clear_rect(rect);
      c.after_edit(&hub);
      return;
    }
    let mut live = vec![0u8; rect.area() as usize];
    self.read_region(rect, &mut live);
    let cells: Vec<((i64, i64), u8)> = live.iter().enumerate().filter(|(_, &s)| s != 0).map(|(i, _)| ((rect.x + (i as u64 % rect.w) as i64, rect.y + (i as u64 / rect.w) as i64), 0)).collect();
    self.set_cells(&cells);
  }

  /// Remove every cell and start again at generation 0.
  pub fn clear(&mut self) {
    let hub = self.hub.clone();
    let mut c = self.core_mut();
    c.race_home();
    c.sync_host();
    c.root = Root { id: 0, level: c.host.a, x: 0, y: 0 };
    c.generation = 0;
    c.after_edit(&hub);
    hub.clear_history();
    drop(c);
    self.ran = Duration::ZERO;
  }

  /// Write the universe as RLE or macrocell.
  pub fn save(&self, format: Format, out: &mut dyn std::io::Write) -> Result<()> {
    let text = self.core().save(format)?;
    out.write_all(text.as_bytes())?;
    Ok(())
  }

  // ---- time -----------------------------------------------------------------------------------

  /// Advance exactly `generations` generations, unless the universe's [`Interrupt`] is raised
  /// meanwhile, or a live cell comes to the universe's edge ([`Universe::edge`]): the report then
  /// says how far it came, and which stopped it.
  pub fn step(&mut self, generations: u64) -> StepReport {
    let t0 = Instant::now();
    let rep = self.step_timed(generations);
    self.ran += t0.elapsed();
    rep
  }

  fn step_timed(&mut self, generations: u64) -> StepReport {
    let hub = self.hub.clone();
    let (_account, before) = (crate::trace::within(&hub.parts), hub.parts.snapshot());
    let mut c = self.core_mut();
    // (a race per call, held in the call: every engine at home)
    c.race_home();
    // (as many generations as the edge leaves room for at a time: the room is reckoned again after
    // each run, from the cells where they then are)
    // (a call of none, or one at the edge, runs none: the observers' questions are answered all
    // the same, at its end)
    let mut rep = StepReport { generation: c.generation, ..Default::default() };
    let mut left = generations;
    loop {
      let room = c.room(left);
      c.place();
      let r = c.run(room, None, &hub);
      let ran = r.generations;
      rep.then(r);
      left -= ran.min(left);
      if ran < room {
        rep.interrupted = true;
      }
      if left == 0 || room == 0 || ran < room {
        break;
      }
    }
    rep.edge = !rep.interrupted && c.stopped_at_edge(generations, rep.generations, rep.generations);
    rep.end = c.stopped_at_end(generations, rep.generations);
    rep.interrupted &= !rep.end;
    hub.interrupt.store(false, std::sync::atomic::Ordering::SeqCst);
    rep.parts = hub.parts.since(&before);
    rep
  }

  /// Advance `generations` generations as one stride of a run of many: a frame of a session, a
  /// slice of a time budget. Unlike [`Universe::step`], which holds a race of the engines in every
  /// call of 64 generations and more, a stride goes to the king: the engine that holds the state,
  /// alone and from the state it holds. Since content changes as it runs, the other engines are
  /// tried against the king one at a time, in the background (`scheduling.md`, sections 2 and
  /// 3): a challenger takes a copy of one generation and runs after the king on a thread of its
  /// own, and becomes king where it stands once it made more generations than the king in the
  /// time each of them ran, by an eighth. A trial lasts a quarter of a second at first; an engine
  /// that lost one is tried again after eight times as long, for twice as long, and at once when
  /// the king's pace changes. No trial holds a stride up for longer than [`RACE_SLICE`]. A power
  /// of two serves the recursion best. The result is the same cell for cell; an [`Interrupt`]
  /// ends it early.
  pub fn advance(&mut self, generations: u64) -> StepReport {
    let t0 = Instant::now();
    let rep = self.advance_timed(generations);
    self.ran += t0.elapsed();
    rep
  }

  fn advance_timed(&mut self, generations: u64) -> StepReport {
    let hub = self.hub.clone();
    let (_account, before) = (crate::trace::within(&hub.parts), hub.parts.snapshot());
    let mut c = self.core_mut();
    c.race_tend();
    let mut rep = StepReport::default();
    let t0 = Instant::now();
    let mut left = generations;
    while left > 0 {
      // powers of two, the largest first, as many as the edge leaves room for
      let room = c.room(left);
      if room == 0 {
        break;
      }
      c.place();
      let r = c.stride(1u64 << log2_floor(room), &hub);
      for (e, et) in &r.by_engine {
        rep.add(*e, et.generations, et.cell_updates, et.wall);
      }
      rep.epochs += r.epochs;
      if r.interrupted || r.generations == 0 {
        break;
      }
      left -= r.generations.min(left);
    }
    rep.wall = t0.elapsed();
    rep.generation = c.generation;
    rep.interrupted = rep.generations < generations && c.room(1) > 0 && !c.at_edge();
    rep.edge = c.stopped_at_edge(generations, rep.generations, rep.generations);
    rep.end = c.stopped_at_end(generations, rep.generations);
    hub.interrupt.store(false, std::sync::atomic::Ordering::SeqCst);
    rep.parts = hub.parts.since(&before);
    rep
  }

  /// Advance until `budget` is spent; the report says how far.
  ///
  /// Plain cells and the GPU's kernel run strides on the calling thread: powers of two of
  /// generations (2^30 at most) that adapt to the budget from call to call. A stride still
  /// running when the budget is over by half is interrupted (plain cells stop after the generation
  /// they are in); only a stride of a single generation always runs to its end, so that a universe
  /// too large for the budget still advances.
  ///
  /// The recursion flies: it runs on a thread of its own, in steps whose length it chooses by
  /// what a generation costs it (`scheduling.md`, section 5), and a call returns what it landed
  /// by the budget's end. A step still running then is given up half a budget later, as a
  /// stride is (what it memoized stays, and the next call takes the step again), unless the
  /// caller lets flights go on across calls ([`Universe::set_flight_across_calls`], as a
  /// session does): the call then returns with nothing run while a step goes on, the generation
  /// stands, and no step is given up for a frame. Whatever needs the quadtree meanwhile (a read,
  /// an edit, a snapshot) brings the recursion home first, at its next landing or, when that is
  /// more than a frame away ([`Universe::set_race_pause`]), by giving the step up; the
  /// generations it landed since the last report are then in no report, and
  /// [`Universe::generation`] has them.
  ///
  /// The other engines are tried against whoever holds the state as in [`Universe::advance`], and
  /// a race that was asked for ([`Universe::race_again`]) is held in the call's first stride,
  /// whatever it takes of the budget or beyond it. A cycle that was detected is not skipped here:
  /// within a time budget it would be skipped without end.
  pub fn step_for(&mut self, budget: Duration) -> StepReport {
    self.step_within(budget, UNENDING)
  }

  /// [`Universe::step_for`] that stops after `generations` at the latest: what a paced run that
  /// fell behind uses to catch up, and a session's step to show how far it is, a frame's time at a
  /// time. Its strides grow up to what is left, beyond the 2^30 generations of `step_for`'s.
  pub fn step_within(&mut self, budget: Duration, generations: u64) -> StepReport {
    let t0 = Instant::now();
    let rep = self.step_within_timed(budget, generations);
    self.ran += t0.elapsed();
    rep
  }

  fn step_within_timed(&mut self, budget: Duration, generations: u64) -> StepReport {
    let hub = self.hub.clone();
    let (_account, before) = (crate::trace::within(&hub.parts), hub.parts.snapshot());
    let watch = self.watch.get_or_insert_with(|| Watch::new(hub.interrupt.clone())).clone();
    let mut c = self.core.write().unwrap();
    let room = c.room(generations);
    #[cfg(target_arch = "x86_64")]
    c.place();
    #[cfg(target_arch = "x86_64")]
    let rep = if c.cpu_bulk() {
      c.race_tend();
      c.run_for(budget, room, generations >= UNENDING, &hub, &watch)
    } else {
      c.race_home();
      c.run(room, Some(budget), &hub)
    };
    #[cfg(not(target_arch = "x86_64"))]
    let rep = c.run(room, Some(budget), &hub);
    watch.disarm();
    hub.interrupt.store(false, std::sync::atomic::Ordering::SeqCst);
    let mut rep = rep;
    rep.edge = c.stopped_at_edge(generations, room, rep.generations);
    rep.end = c.stopped_at_end(generations, rep.generations);
    rep.parts = hub.parts.since(&before);
    rep
  }

  /// The time the universe spent in its strides ([`Universe::step`], [`Universe::advance`],
  /// [`Universe::step_for`], [`Universe::step_within`]: each call's wall time, whatever engine ran
  /// it and with the races' trials it waited for) since its state was last set whole: its making,
  /// a [`Universe::restore`] or a [`Universe::clear`]. Edits and pastes keep it, and so does the
  /// time between calls: a paused run or a paced one's rests are not in it, nor what a recursion
  /// flying across calls ([`Universe::set_flight_across_calls`]) runs between them. Generations
  /// reached divided by it is the pace of the run to there.
  pub fn ran(&self) -> Duration {
    self.ran
  }

  /// Let the recursion's flight go on when [`Universe::step_for`] or [`Universe::step_within`]
  /// returns (off unless set): for a caller that calls them frame after frame and reads the
  /// universe only when a call reported generations, as a session does. A step longer than a
  /// frame is then run to its end, however many calls it takes; [`Universe::rest`] brings the
  /// recursion home.
  pub fn set_flight_across_calls(&mut self, on: bool) {
    let mut c = self.core_as_is();
    c.race.across = on;
    if !on {
      c.race_land();
    }
  }

  /// The longest a read or a command waits for a recursion in flight to land before its step is
  /// given up for it (8 ms unless set; a session sets a frame of its display, 8 ms at the least).
  pub fn set_race_pause(&mut self, pause: Duration) {
    self.core_as_is().race.pause = pause.min(Duration::from_secs(3600));
  }

  /// The longest a race may hold a stride up ([`Universe::set_race_pause`]).
  pub fn race_pause(&self) -> Duration {
    self.core.read().unwrap().race.pause
  }

  /// The engines of a run ([`RACE_ENGINES`], in that order), each with why not where it takes no
  /// strides: the rule, the machine or the universe's settings leave it out, or the caller left it
  /// out of the race ([`Universe::race_among`], with the text [`LEFT_OUT`]; the rule's or the
  /// machine's reason comes first where both are). The recursion; plain cells on the host; the
  /// GPU's plain kernel, shared-tile kernel and memo, where a GPU is attached. A run can be held
  /// on each but those the rule, the machine or the settings leave out ([`Universe::hold`]): on one
  /// left out of the race as well.
  pub fn engines(&self) -> Vec<(EngineKind, std::result::Result<(), String>)> {
    self.core.read().unwrap().engines()
  }

  /// Race only `engines` from the next stride on: strides, trials and the GPU's choice of kernel
  /// go to them alone, the others as if the rule or the machine left them out
  /// ([`Universe::engines`] says which were left out). Giving every engine back races them all, as
  /// a universe does that was never told. The hold is apart from it ([`Universe::hold`]): a run is
  /// held on any engine, one left out included, and let go of it races among these again.
  ///
  /// A race in flight ends with the change (the recursion lands, a trial ends undecided); where
  /// the engine that holds the state is left out, the state comes home first, as for a hold, and
  /// an engine of the set takes it from there. With one engine of the set that can run, the run
  /// goes to it as if held there, with no race. The recursion is the state's home: left out, the
  /// strides go to plain cells where the content suits them, else to the GPU's kernels, else to
  /// its memo, whichever of them are in the set; content that none of them takes (plain cells
  /// alone in the set, on content not theirs) runs on the recursion, as a hold on plain cells has
  /// it. The GPU's memo takes part where the GPU's own epochs run (held, or standing in for the
  /// recursion), never in a trial, as when every engine races. The choice lapses while no engine of
  /// it can run (the GPU given up, with only the GPU's engines in it): every engine races then.
  ///
  /// `Err`, and nothing changes: an empty set, an engine that is not one of [`RACE_ENGINES`], or a
  /// set of which no engine can run here.
  pub fn race_among(&mut self, engines: &[EngineKind]) -> std::result::Result<(), String> {
    if engines.is_empty() {
      return Err("at least one engine stays in the race".to_string());
    }
    let mut kept = 0u8;
    for &k in engines {
      match race_bit(k) {
        Some(b) => kept |= b,
        None => return Err(format!("the {} is not one of the race's engines", k.name())),
      }
    }
    let left_out = ALL_RACING & !kept;
    let mut c = self.core_mut();
    let able = c.able();
    if !able.iter().any(|(k, r)| r.is_ok() && race_bit(*k).is_some_and(|b| kept & b != 0)) {
      let why: Vec<String> = able.iter().filter(|(k, _)| race_bit(*k).is_some_and(|b| kept & b != 0)).filter_map(|(k, r)| r.as_ref().err().map(|w| format!("the {}: {w}", k.name()))).collect();
      return Err(format!("none of the engines given can run here ({})", why.join("; ")));
    }
    if left_out == c.left_out {
      return Ok(());
    }
    // (every engine home, a challenger's too: one of the set may be out on a trial)
    c.race_home();
    c.left_out = left_out;
    // the engine that holds the state, left out (and no hold keeps it there): the state comes home
    if c.hold.is_none() && c.holder_out() {
      c.sync_host();
      #[cfg(feature = "gpu")]
      if let Some(g) = c.gpu.as_mut() {
        g.invalidate();
      }
    }
    c.stand_in = None;
    c.race_due_now();
    Ok(())
  }

  /// The engines the caller left out of the race ([`Universe::race_among`]), in the order of
  /// [`RACE_ENGINES`]; empty while every engine races.
  pub fn left_out(&self) -> Vec<EngineKind> {
    let c = self.core.read().unwrap();
    RACE_ENGINES.into_iter().filter(|&k| race_bit(k).is_some_and(|b| c.left_out & b != 0)).collect()
  }

  /// Hold the run on `engine` from the next stride on, or let it go (`None`): every stride goes
  /// to that engine, no other is tried against it, until the hold is let go of and the engines
  /// race again, among those left in the race ([`Universe::race_among`]); an engine left out of
  /// the race is held as any other. The state comes home to the quadtree first (a recursion in
  /// flight lands, a trial ends, plain cells or the GPU give their state back), and the held
  /// engine takes it from there. Plain cells take only content that suits them (`scheduling.md`,
  /// section 4): held on them, a universe of other content runs on the recursion, as with a fixed
  /// regime ([`Config::regime`]). A hold on a GPU engine lapses if the GPU is given up. `Err`: why
  /// the rule, the machine or the settings leave the engine out ([`Universe::engines`]); the hold
  /// is then as it was.
  pub fn hold(&mut self, engine: Option<EngineKind>) -> std::result::Result<(), String> {
    if let Some(k) = engine {
      // (an engine left out of the race is held all the same)
      let able = self.core.read().unwrap().able();
      match able.into_iter().find(|e| e.0 == k) {
        Some((_, Ok(()))) => {}
        Some((_, Err(why))) => return Err(why),
        None => return Err(format!("a run is not held on the {}", k.name())),
      }
    }
    let mut c = self.core_mut();
    // (every engine home, a challenger's too: the one held may be out on a trial)
    c.race_home();
    c.sync_host();
    // (the quadtree holds the state alone: whichever engine is held takes it from there)
    #[cfg(feature = "gpu")]
    if let Some(g) = c.gpu.as_mut() {
      g.invalidate();
    }
    c.hold = engine;
    c.stand_in = None;
    Ok(())
  }

  /// The engine the run is held on, while the hold is in force ([`Universe::hold`]).
  pub fn held(&self) -> Option<EngineKind> {
    self.core.read().unwrap().held()
  }

  /// What the engines did in the universe's life, each by its own counters ([`Work`]: plain cells'
  /// tiles, strips and events, the recursion's nodes, the GPU's dispatches and tiles). Each
  /// [`Sample`] carries it as it was at its epoch's end.
  pub fn work(&self) -> Work {
    self.core.write().unwrap().work()
  }

  /// Have every engine tried against the king soon, as if their rests were over (in the
  /// background, unlike [`Universe::race_again`]). What a front end calls when the strides'
  /// length changes at once (another speed): the engine for long strides is seldom the one for
  /// single generations.
  pub fn race_soon(&mut self) {
    self.core_as_is().race_due_now();
  }

  /// The races held so far among the engines, and those due that were not held: the
  /// [`race_records`](Self::race_records) counted, each as it was recorded.
  pub fn races(&self) -> crate::query::Races {
    self.peek().races
  }

  /// The last [`RACE_RECORDS`] races, oldest first, those after `seq` alone where it is given (a
  /// front end that keeps its own list asks for what it has not seen).
  pub fn race_records(&self, after: Option<u64>) -> Vec<crate::query::RaceRecord> {
    let c = self.core.read().unwrap();
    c.race_log.iter().filter(|r| after.is_none_or(|s| r.seq > s)).cloned().collect()
  }

  /// The recursion is out in flight with the state: a read of the quadtree would bring it home,
  /// at the cost of the step it is in when that is longer than a frame ([`Universe::rest`]). A
  /// look that can wait for its landing asks this first ([`crate::live::Session::read_when_home`]).
  pub fn flying(&self) -> bool {
    self.peek().flying()
  }

  /// A trial is in progress: the king runs on while a challenger runs after it
  /// ([`Universe::advance`]).
  pub fn chasing(&self) -> bool {
    self.peek().racing()
  }

  /// Have the next stride of 64 generations or more hold a duel of the engines, whoever is
  /// stayed with and however lately it won. Strides do so by themselves as the content changes
  /// (see [`Universe::advance`]); this is for a front end that knows better, and for tests.
  ///
  /// It is held in a stride of [`Universe::advance`], and in a run within a time budget
  /// ([`Universe::step_for`], [`Universe::step_within`]) in the first stride of the next call, as
  /// long as the engine that holds the state would have made it (a recursion in flight comes home
  /// first): the call may then take longer than its budget, since the duel runs until an engine
  /// is done, or an interrupt ends it. The wish waits while the run is held on one engine
  /// ([`Universe::hold`]) or one engine is left in the race, while fewer than 64 generations are
  /// asked for, and past an interrupt that came before the duel began. One [`RaceRecord`] tells
  /// how it went: the duel, or, where no other engine could join it, a race not held.
  ///
  /// [`RaceRecord`]: crate::query::RaceRecord
  pub fn race_again(&mut self) {
    self.core_as_is().race_again = true;
  }

  /// The universe rests: a recursion in flight comes home with the state at its last landing
  /// (its step in progress given up when the landing is more than a frame away, what it
  /// memoized kept), and a trial in progress ends undecided. What a front end calls when it
  /// pauses: nothing runs on behind a universe that is not asked to.
  pub fn rest(&mut self) {
    self.core_mut().race_stop();
  }

  /// A reclaim of the memo in parts that a run left unfinished ([`crate::Activity::Reclaiming`])
  /// goes on for `budget`; `true` while there is more of it. A run gives it its turns between its
  /// strides, so that one that stops leaves it where it is, with the memory it would free: a front
  /// end calls this until it is done, as a session does when it stands still.
  pub fn reclaim_on(&mut self, budget: Duration) -> bool {
    let mut c = self.core_mut();
    c.reclaim_turn(budget);
    c.reclaim_job.is_some()
  }

  /// A reclaim in parts is under way, and its next turn is the universe's to give.
  pub(crate) fn reclaiming(&self) -> bool {
    self.peek().reclaim_job.is_some()
  }

  /// Get ready for single generations: where the content is for plain cells, bring the state
  /// into their tiles now, which the first small step would otherwise do (at the cost of the
  /// universe, once). A front end calls this while nothing else is asked of the universe: after a
  /// load, after a rewind.
  pub fn warm(&mut self) {
    #[cfg(target_arch = "x86_64")]
    {
      let mut c = self.core_mut();
      if !c.cpu_bulk() || c.regime() == Some(Regime::HostRecursion) || c.tiles_ahead {
        return;
      }
      #[cfg(feature = "gpu")]
      if c.gpu.as_ref().is_some_and(|g| g.holds_state()) {
        return;
      }
      if c.root.level < c.min_level() {
        let root = c.root;
        c.root = c.normalise(root);
      }
      if c.tiles_eligible() {
        c.tiles_load();
      }
    }
  }

  /// The handle that ends a step from another thread.
  pub fn interrupt(&self) -> Interrupt {
    Interrupt(self.hub.interrupt.clone())
  }

  // ---- kept states ----------------------------------------------------------------------------

  /// Keep the current state for a later [`Universe::restore`]. The state stays in the quadtree,
  /// sharing its nodes with what comes after it, and through every reclaim; what the engines
  /// memoized is untouched by keeping and by restoring.
  pub fn snapshot(&mut self) -> Snapshot {
    let mut c = self.core_mut();
    c.sync_host();
    let root = c.root;
    c.mark(root)
  }

  /// The state to be kept for a front end, from whoever holds it and without bringing it to the
  /// quadtree ([`crate::kept`]): the quadtree's root where it is current, else a copy of plain
  /// cells' live tiles, or the GPU's live blocks on their way. A grid the GPU does not hand out
  /// block by block (its memo's, one beyond a binding) comes to the quadtree, the GPU keeping
  /// the state.
  pub(crate) fn keep_state(&mut self) -> crate::kept::Taken {
    let mut c = self.core_mut();
    if let Some(raw) = c.raw_copy() {
      return crate::kept::Taken::Raw(raw);
    }
    #[cfg(feature = "gpu")]
    if c.gpu.as_ref().is_some_and(|g| g.holds_state()) {
      if c.host_out() {
        c.race_home();
      }
      let align = c.config.align_log2 as usize;
      let c = &mut *c;
      if let Some(Ok(r)) = c.gpu.as_mut().map(|g| g.copy_to_host(&mut c.host, align)) {
        let root = c.normalise(r);
        return crate::kept::Taken::Tree(c.mark(root));
      }
    }
    // (a failed read-back is met here again: the GPU is given up, and the host's state kept)
    c.sync_host();
    let root = c.root;
    crate::kept::Taken::Tree(c.mark(root))
  }

  /// A recursion in flight with the state comes home: the generation it stands at.
  pub(crate) fn land(&mut self) -> u64 {
    self.core_mut().generation
  }

  /// The recursion's engine is here: a kept state is let go of without bringing it home.
  pub(crate) fn host_home(&self) -> bool {
    !self.peek().host_out()
  }

  /// The last reclaim could not free the room it has to leave ([`crate::tuning::Memory::least_room`]),
  /// the results dropped as well: the reclaims so far, which tell one such from the next.
  pub(crate) fn crowded(&self) -> Option<u64> {
    let c = self.peek();
    race::crowded(c.config.host_memory_limit, c.held_after_reclaim, c.config.tuning.memory.least_room).then_some(c.reclaims)
  }

  /// Go to a state kept as blocks, of `generation`, as [`Universe::restore`] goes to a snapshot.
  pub(crate) fn go_to_packed(&mut self, state: &crate::kept::Packed, generation: u64) {
    let hub = self.hub.clone();
    let mut c = self.core_mut();
    c.race_stop();
    let root = c.packed_root(state);
    // whatever holds a newer state drops it
    c.tiles_ahead = false;
    c.root = root;
    c.generation = generation;
    c.after_edit(&hub);
    drop(c);
    self.ran = Duration::ZERO;
  }

  /// The recursion's engine comes home from wherever it is, a king with the state or a challenger.
  pub(crate) fn bring_home(&mut self) {
    let mut c = self.core_mut();
    if c.host_out() {
      c.race_home();
    }
  }

  /// Read the nodes of a snapshot out of the quadtree until `until` ([`crate::kept::Copying`]),
  /// going on with `work`; the recursion's engine is home ([`Universe::host_home`]). `None`: the
  /// snapshot was released.
  pub(crate) fn copy_turn(&self, snapshot: &Snapshot, work: Option<Box<crate::kept::Copying>>, until: Option<Instant>) -> Option<std::result::Result<crate::kept::Nodes, Box<crate::kept::Copying>>> {
    let c = self.peek();
    let mark = c.marks.get(snapshot.slot as usize).copied().flatten().filter(|m| m.serial == snapshot.serial)?;
    let work = work.filter(|w| w.epoch == c.host.reclaim_epoch()).unwrap_or_else(|| crate::kept::Copying::new(&c.host, mark.root));
    Some(work.turn(&c.host, until))
  }

  /// A universe of `rule` on the host's engines with a kept state's cells and generation. `None`:
  /// the state came to nothing (a GPU lost before it had come from there).
  pub(crate) fn of_kept(rule: Rule, align_log2: u32, state: crate::kept::Copied, generation: u64) -> Result<Option<Universe>> {
    use crate::kept::Copied;
    let base = if let Copied::Nodes(n) = &state { Some(n.base as u32) } else { None };
    let mut u = Universe::new(rule, Config { base_tile_log2: base, align_log2, ..Config::cpu() })?;
    let hub = u.hub.clone();
    let mut c = u.core_mut();
    c.root = match state {
      Copied::Nodes(n) => {
        let root = n.into_engine(&mut c.host);
        c.normalise(root)
      }
      Copied::Packed(p) => match p.wait() {
        Some(p) => c.packed_root(&p),
        None => return Ok(None),
      },
    };
    c.generation = generation;
    c.after_edit(&hub);
    drop(c);
    Ok(Some(u))
  }

  /// Go back (or forward) to a kept state and its generation. The memo stays: a run from there
  /// finds every result it learned before.
  pub fn restore(&mut self, snapshot: &Snapshot) -> Result<()> {
    let hub = self.hub.clone();
    let mut c = self.core_mut();
    // (a trial runs after a state that is the universe's no more; the kept states are with the
    // recursion's engine while it is out)
    c.race_stop();
    let Some(mark) = c.marks.get(snapshot.slot as usize).copied().flatten().filter(|m| m.serial == snapshot.serial) else {
      return Err(Error::Config("the snapshot was released, or is another universe's".into()));
    };
    // whatever holds a newer state drops it
    c.tiles_ahead = false;
    c.root = mark.root;
    c.generation = mark.generation;
    c.after_edit(&hub);
    drop(c);
    self.ran = Duration::ZERO;
    Ok(())
  }

  /// Let go of a kept state: its nodes are reclaimed with the next reclaim, unless the universe
  /// still reaches them.
  pub fn release(&mut self, snapshot: Snapshot) {
    let mut c = self.core_mut();
    if c.host_out() {
      c.race_home();
    }
    if c.marks.get(snapshot.slot as usize).copied().flatten().is_some_and(|m| m.serial == snapshot.serial) {
      c.marks[snapshot.slot as usize] = None;
    }
  }

  /// The generation of the state (where the GPU's device is known to be lost, of the state the
  /// universe went back to: [`Universe::gpu_error`]).
  pub fn generation(&self) -> u64 {
    self.settled().generation
  }

  // ---- queries --------------------------------------------------------------------------------

  /// What the universe does beside its strides that takes a visible time ([`crate::Activity`]):
  /// a race in the background, a reclaim in parts, the recursion catching up with content new to
  /// it. A session adds the GPU's kernels being compiled ([`crate::live::Status::background`]).
  pub fn background(&self) -> Vec<crate::Activity> {
    let c = self.settled();
    let mut out = Vec::new();
    if let Some((since, stayed_with, challengers)) = c.trial_now() {
      out.push(crate::Activity::Racing { since, stayed_with, challengers });
    }
    if let Some(rj) = c.reclaim_job.as_ref() {
      out.push(crate::Activity::Reclaiming { since: rj.began, turns: rj.turns });
    }
    // (the recursion in a step that stands the generation still for longer than four times the
    // bound below which it climbs at an even pace)
    if let Some((_, took)) = c.flight_step().filter(|s| c.flying() && s.1 >= c.config.tuning.trials.still * 4) {
      if let Some(since) = Instant::now().checked_sub(took) {
        out.push(crate::Activity::CatchingUp { since });
      }
    }
    out
  }

  /// The bytes the host's memo may hold ([`Config::host_memory_limit`]), on a universe that is
  /// running: from the next stride on, a memo above it is reclaimed, and the reclaims in parts begin
  /// at their share of it. Plain cells take their share of it when they next take the state. (16
  /// MB at the least.)
  pub fn set_host_memory_limit(&mut self, bytes: u64) {
    self.core_mut().config.host_memory_limit = bytes.max(16 << 20);
  }

  /// The square the live cells stay within: 2^62 cells a side about the origin, `[-2^61, 2^61)` on
  /// either axis, as far as the recursion's root, which grows about its own centre, reaches (the
  /// two are one but for a pattern made far from the origin, a root made again about another
  /// centre, which take off a side what the root leaves out). A run stops where a live cell
  /// comes to the edge: a cell moves a cell a generation at most, so a call runs no more
  /// generations than there are free cells between the live ones and the edge, and at the edge,
  /// none ([`StepReport::edge`]). An edit or a pattern outside is refused ([`Universe::set_cells`],
  /// [`Universe::load`]).
  pub fn edge(&self) -> Rect {
    self.core.read().unwrap().edge()
  }

  /// The live cells: up to 2^124 in a universe 2^62 cells a side ([`Universe::edge`]).
  pub fn population(&self) -> u128 {
    self.ask(false, |c| c.population())
  }
  /// The bounding box of the live cells, `None` for an empty universe.
  pub fn bounding_box(&self) -> Option<Rect> {
    self.ask(false, |c| c.bounding_box())
  }
  /// One state per cell of `rect`, row-major, into `out` (`rect.w * rect.h`). Read from whatever
  /// holds the state (the quadtree, the tiles of plain cells, the GPU's grid) at the cost of the
  /// rectangle: nothing is carried over to the quadtree for it.
  pub fn read_region(&self, rect: Rect, out: &mut [u8]) {
    self.ask(false, |c| c.read_region(rect, out))
  }
  /// [`Universe::read_region`] without waiting for the GPU: where a dense grid on the GPU holds the
  /// state, the copy goes on the GPU's queue behind the epochs already submitted and the cells come
  /// when it reaches them, while the next epochs go on ([`Later`]); anywhere else they are read at
  /// once. Ask at one frame's cut and take at a later one ([`Later::finish`]): a front end that reads
  /// at every frame with [`Universe::read_region`] makes the queue drain every frame, and the GPU
  /// never runs ahead.
  pub fn read_later(&self, rect: Rect) -> Later<Vec<u8>> {
    let (generation, cells) = self.ask(false, |c| (c.generation, c.read_later(rect)));
    Later::cells(rect, generation, cells)
  }
  /// The word of 32 cells from `(x, y)` to the right, and how a kernel that branches, a lookup table
  /// and the rule's table take it ([`inspect::Word`]), by the rule of the universe's generation. Reads
  /// the 34 × 3 cells around it from whatever holds the state.
  pub fn word(&self, x: i64, y: i64) -> inspect::Word {
    self.word_later(x, y).wait()
  }
  /// [`Universe::word`] without waiting for the GPU ([`Universe::read_later`]): the word by the rule
  /// of the generation it was asked at.
  pub fn word_later(&self, x: i64, y: i64) -> Later<inspect::Word> {
    let all = self.rule();
    let read = self.read_later(Rect::new(x - 1, y - 1, 34, 3));
    let rule = all.for_generation(read.generation()).clone();
    read.map(move |buf| word_of(&rule, x, y, &buf))
  }

  /// The entries of a lookup table of a byte per neighbourhood that the cells of `rect` address in
  /// the universe's generation, by the rule of that generation ([`inspect::Footprint`]); `None` for
  /// an index of more than 63 bits. Reads the cells of `rect` and its ring from whatever holds the
  /// state: some 10 ns a cell.
  pub fn lut_footprint(&self, rect: Rect) -> Option<inspect::Footprint> {
    self.lut_footprint_later(rect).wait()
  }
  /// [`Universe::lut_footprint`] without waiting for the GPU ([`Universe::read_later`]): the
  /// footprint by the rule of the generation it was asked at. `None` comes at once where the index
  /// has more than 63 bits or `rect` is empty (nothing is read then).
  pub fn lut_footprint_later(&self, rect: Rect) -> Later<Option<inspect::Footprint>> {
    let all = self.rule();
    let generation = self.generation();
    let rule = all.for_generation(generation);
    if rule.planes() as usize * rule.neighbourhood().cells() > 63 || rect.is_empty() {
      return Later::cells(rect, generation, Pending::Ready(Vec::new())).map(|_| None);
    }
    let read = self.read_later(Rect::new(rect.x - 1, rect.y - 1, rect.w + 2, rect.h + 2));
    let rule = all.for_generation(read.generation()).clone();
    read.map(move |buf| footprint_of(&rule, rect, &buf))
  }

  /// Live cells per block of `2^level` cells a side, for a zoomed-out view: block `(i, j)` of
  /// `nx × ny`, row-major in `out`, starts at cell `((bx0 + i) << level, (by0 + j) << level)`.
  /// From the tiles of plain cells while they hold the state (their counts are kept from frame to
  /// frame), else from the quadtree, whose nodes know their populations.
  pub fn coverage(&mut self, bx0: i64, by0: i64, level: u32, nx: usize, ny: usize, out: &mut [u32]) {
    self.core_mut().coverage(bx0, by0, level, nx, ny, out)
  }
  /// [`Universe::coverage`] with colours, for a zoomed-out view of a rule of many states: per block,
  /// its live cells into `live` and the mean of their colours into `mean`, RGB9E5 ([`crate::blocks`]),
  /// the colours `palette`'s, one per state in linear light (black for states it does not give). A
  /// block without live cells keeps its `mean`. From whatever holds the state, as `coverage`: the
  /// tiles of plain cells, which keep each tile's colour sum while it does not change, or the
  /// quadtree, which keeps each node's for the palette until it reclaims.
  #[allow(clippy::too_many_arguments)]
  pub fn colours(&mut self, bx0: i64, by0: i64, level: u32, nx: usize, ny: usize, palette: &[[f32; 3]], live: &mut [u32], mean: &mut [u32]) {
    self.core_mut().colours(bx0, by0, level, nx, ny, &crate::blocks::Palette::new(palette), live, mean)
  }
  /// Count the generations of `rect`'s cells from here on ([`crate::blend`]): while plain cells hold
  /// the state, each generation they step notes the cells of `rect` that changed, and
  /// [`Universe::blend_take`] turns these into counts per cell. Edits, loads and a rewind start the
  /// counting again (the take after says [`crate::blend::NoBlend::Edited`]); [`Universe::blend_end`]
  /// ends it.
  pub fn blend_begin(&mut self, rect: Rect) {
    self.core_mut().blend_begin(rect)
  }
  /// The counts of the generations since [`Universe::blend_begin`] or the last take, and the
  /// counting of the next ones from here: for a rule of two states the generations each cell was
  /// live, for more the colours of its states each weighed by the square root of its share, in
  /// `palette` (linear light; the rule's own colours where `None`). `Err` says why there are none:
  /// no generation since, more than [`crate::blend::MAX_BLEND`], or generations that the recursion
  /// or the GPU ran, leaping over the ones between (the counting starts again from here).
  pub fn blend_take(&mut self, palette: Option<&[[f32; 3]]>) -> std::result::Result<crate::blend::Blend, crate::blend::NoBlend> {
    self.core_mut().blend_take(palette)
  }
  /// Stop counting generations.
  pub fn blend_end(&mut self) {
    self.core_mut().blend_end()
  }
  /// The view whose generations are counted ([`Universe::blend_begin`]).
  pub fn blend_rect(&self) -> Option<Rect> {
    self.peek().blend.map(|b| b.0)
  }
  /// [`Universe::population`] from the counts the tiles of plain cells keep, where they hold the
  /// state: only what was stepped since the last call is counted again.
  ///
  /// While the recursion flies with the state, the population of its last time home: a count
  /// would bring it home.
  pub fn population_tracked(&mut self) -> u128 {
    let mut c = self.core_as_is();
    c.settle_gpu();
    if c.flying() {
      return c.race.population;
    }
    #[cfg(target_arch = "x86_64")]
    if c.tiles_ahead {
      if let Some(t) = c.tiles.as_mut() {
        return t.population_cached() as u128;
      }
    }
    let mut n = c.population();
    if c.gpu_lost() {
      c.settle_gpu();
      n = c.population();
    }
    c.race.population = n;
    n
  }
  /// What holds the state now: the engine whose structures a read comes from.
  pub fn holder(&self) -> EngineKind {
    let c = self.settled();
    if c.flying() {
      return EngineKind::Host;
    }
    #[cfg(feature = "gpu")]
    if c.gpu.as_ref().is_some_and(|g| g.holds_state()) {
      return c.last_engine.filter(|e| e.on_gpu()).unwrap_or(EngineKind::GpuSharedTile);
    }
    if c.tiles_ahead {
      EngineKind::HostCells
    } else {
      EngineKind::Host
    }
  }
  /// A summary per tile of side `2^level` on the absolute lattice, row-major over
  /// [`Rect::tiles`].
  pub fn tile_summary(&self, rect: Rect, level: u32, out: &mut [TileSummary]) {
    self.ask(true, |c| c.tile_summary(rect, level, out))
  }
  pub fn fingerprint(&self) -> Fingerprint {
    self.ask(true, |c| c.fingerprint())
  }
  pub fn stats(&self) -> Stats {
    self.ask(true, |c| c.stats())
  }
  /// The figures a monitor reads while the universe plays ([`crate::Gauges`]): as they are, at no
  /// cost to the run.
  pub fn gauges(&self) -> crate::Gauges {
    let c = self.peek();
    #[allow(unused_mut)]
    let mut cells_bytes = c.sparse.as_ref().map_or(0, |e| e.memory_bytes());
    #[cfg(target_arch = "x86_64")]
    {
      cells_bytes += c.tiles.as_ref().map_or(0, |t| t.memory_bytes());
    }
    #[allow(unused_mut)]
    let mut gpu_entries = 0;
    #[cfg(feature = "gpu")]
    if let Some(g) = c.gpu.as_ref() {
      gpu_entries = g.entries();
    }
    let mut g = crate::Gauges {
      generation: c.generation,
      memory: c.memory(),
      cells_bytes,
      host_nodes: c.host.total_nodes() as u64,
      host_tiles: c.host.num_tiles() as u64,
      gpu_entries,
      reclaims: c.reclaims,
      reclaims_in_parts: c.reclaims_in_parts,
      engines: c.totals.clone(),
      flight: None,
    };
    // (the recursion's own memo while it is out: what is here is its stand-in's)
    if let Some(f) = c.flight_gauges() {
      g.memory.host = f.bytes;
      g.host_nodes = f.nodes;
      g.host_tiles = f.tiles;
      g.reclaims += f.reclaims;
      g.flight = Some(crate::query::Flight { king: f.king, generation: f.at, step_log2: f.step.map(|s| s.0), step_for: f.step.map(|s| s.1) });
    }
    g
  }

  // ---- introspection --------------------------------------------------------------------------

  /// The tiles of plain cells that touch `rect`, as the host's engine keeps them: which exist,
  /// which the last generation stepped (and how many of their strips), which the next one steps,
  /// and the live cells of each.
  /// Empty while the recursion or the GPU holds the state alone.
  pub fn cell_tiles(&self, rect: Rect) -> Vec<inspect::CellTile> {
    let c = self.core.read().unwrap();
    #[cfg(target_arch = "x86_64")]
    if let (true, Some(t)) = (c.tiles_ahead || c.tiles_at == Some((c.root, c.generation)), c.tiles.as_ref()) {
      let (tx0, ty0, nx, ny) = rect.tiles(6);
      return t.tiles_in(tx0, ty0, tx0 + nx as i64, ty0 + ny as i64).into_iter().map(|(p, stepped, active, live)| inspect::CellTile { x: p.0 as i64 * 64, y: p.1 as i64 * 64, stepped, active, live }).collect();
    }
    let _ = (&c, rect);
    Vec::new()
  }

  /// The rectangle the events keep a state per cell of, as [`inspect::Sample::events_grid`] has it
  /// at an epoch's end: read as it stands, without an observer's sync of the quadtree. `None` for a
  /// rule plain cells run on tiles, before the events took a state, and while they are out on a
  /// race's thread.
  pub fn events_grid(&self) -> Option<Rect> {
    self.core.read().unwrap().events_grid()
  }

  /// The cells in `rect` that the events evaluate in the next generation (a rule without a gate
  /// network, while its plain cells hold the state).
  pub fn events(&self, rect: Rect) -> Vec<(i64, i64)> {
    let c = self.core.read().unwrap();
    #[cfg(target_arch = "x86_64")]
    if let (true, None, Some(e)) = (c.tiles_ahead || c.tiles_at == Some((c.root, c.generation)), c.tiles.as_ref(), c.sparse.as_ref()) {
      return e.active_in(rect.x, rect.y, rect.x1(), rect.y1());
    }
    let _ = (&c, rect);
    Vec::new()
  }

  /// IDs of the quadtree's nodes of side `2^level` that `rect` touches, row-major over
  /// [`Rect::tiles`]: equal IDs are equal content. The state is brought into the quadtree for it
  /// (at the cost of the universe while plain cells or the GPU hold it).
  pub fn node_ids(&mut self, rect: Rect, level: u32) -> Vec<TileId> {
    let mut c = self.core_mut();
    c.sync_host();
    c.ids(rect, level)
  }

  /// Hit, miss or empty per window of the last sweep in `rect` ([`Observer::outcomes`]), now.
  pub fn outcomes(&mut self, rect: Rect) -> Vec<inspect::Outcome> {
    self.outcome_tiles(rect).1
  }

  /// [`Universe::outcomes`] with the level of the tiles they are of: one a tile of side
  /// `2^level` that `rect` touches, row-major over [`Rect::tiles`].
  pub fn outcome_tiles(&mut self, rect: Rect) -> (u32, Vec<inspect::Outcome>) {
    let mut c = self.core_mut();
    c.sync_host();
    c.outcome_tiles(rect)
  }

  /// The controller's regions in `rect` ([`Observer::regions`]), now.
  pub fn regions(&mut self, rect: Rect) -> Vec<RegionInfo> {
    let mut c = self.core_mut();
    c.sync_host();
    c.regions(rect)
  }

  /// The GPU's dense grid with the flags of its active tiles, while it holds the state.
  #[cfg(feature = "gpu")]
  pub fn gpu_tiles(&self) -> Option<inspect::GpuTiles> {
    self.ask(false, |c| c.gpu.as_ref().and_then(|g| g.tiles()))
  }

  /// The GPU's last epoch on its dense grid, while it holds the state: each dispatch's rectangle
  /// and what it changed, and per tile the dispatches that stepped it ([`inspect::GpuEpoch`]; a
  /// read-back of three words per tile).
  #[cfg(feature = "gpu")]
  pub fn gpu_epoch(&self) -> Option<inspect::GpuEpoch> {
    self.ask(false, |c| c.gpu.as_ref().and_then(|g| g.epoch()))
  }

  /// The ID of the empty node of side `2^level`, where the quadtree has made one.
  pub(crate) fn observer_empty(&self, level: u32) -> Option<TileId> {
    let c = self.core.read().unwrap();
    if level as usize == c.host.a {
      return Some(0);
    }
    c.host.empty_ids().get(level as usize).copied().filter(|&z| z != NONE)
  }

  /// A handle for reading the universe from another thread ([`Observer`]): while it, or a clone of
  /// it, lives, the host's quadtree is kept current between strides and the recursion does not
  /// fly. Drop it when the look is done.
  pub fn observer(&self) -> Observer {
    self.hub.observers.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // (as any read of the quadtree: a recursion in flight lands, and a trial against it goes on)
    drop(self.core());
    Observer { hub: self.hub.clone(), core: Arc::downgrade(&self.core) }
  }
  /// Which maps are kept current at epoch boundaries; none by default.
  pub fn set_taps(&mut self, taps: Taps) {
    self.core_mut().taps = taps;
  }
  /// Answer the observers' queued map requests now (a paused UI calls this once per frame).
  pub fn serve(&self) {
    let c = self.core();
    self.hub.serve(&c);
  }
  /// The last step, wave by wave.
  pub fn trace_step(&mut self) -> StepTrace {
    let mut c = self.core_mut();
    c.race_home();
    c.trace_step()
  }

  /// Record the next step the host's recursion takes, window by window ([`Universe::step_record`]):
  /// what a front end asks a few times a second while it shows one. That step takes a fifth to two
  /// thirds longer (soups, 2^6 and 2^9 generations), and runs on one thread where others may take
  /// several; every other step, and a universe never asked, pays nothing. `false`, and nothing asked: plain cells or the GPU hold the state, or a trial is in
  /// progress, in which the step would count against the recursion. (It waits through duels for the
  /// same reason, and is dropped where the recursion loses the state and leaves as a challenger.)
  /// Brings a recursion in flight home: call it where one is
  /// ([`crate::live::Session::read_when_home`]).
  pub fn record_next_step(&self) -> bool {
    drop(self.landed());
    let mut c = self.core.write().unwrap();
    let takes = c.recursion_holds() && !c.racing();
    if takes {
      c.host.record_next();
    }
    takes
  }
  /// The last step recorded ([`Universe::record_next_step`]): of the generation it says, whatever
  /// ran since. `None` before the first one, after an edit or a load, and while the recursion's
  /// engine is out as a challenger.
  pub fn step_record(&self) -> Option<Arc<inspect::StepRecord>> {
    self.landed().host.recorded()
  }
  /// The step the recursion would take from here, recorded, and the universe left where it is: for
  /// a universe that stands still. Of `2^step` generations, or as long as the recursion's last one;
  /// shorter where the edge is nearer. The memo is the engine's own, so the record says what the
  /// step would find; and it keeps what the step made, so that the step itself, once it is taken,
  /// finds all of it. (Asked again at the same state, the first record is the answer.) `None`:
  /// plain cells or the GPU hold the state, the rule alternates and the generation is odd, or the
  /// step was not done `within` that time or did not fit the memory.
  pub fn rehearse_step(&self, step: Option<u32>, within: Duration) -> Option<Arc<inspect::StepRecord>> {
    drop(self.landed());
    self.core.write().unwrap().rehearse_step(step, within)
  }

  /// The slots `slots` of a level's table on the host, as they lie in memory, for as many of them as
  /// are read `within` that time ([`inspect::MemoPart`]; at least the first thousand): a table of
  /// millions is read a stretch at a time. It costs what the stretch does, whatever the table's
  /// size. `None`: plain cells or the GPU hold the state, or the level has no table.
  pub fn memo_part(&self, level: u32, slots: std::ops::Range<u64>, within: Duration) -> Option<inspect::MemoPart> {
    let c = self.landed();
    if c.recursion_holds() { c.memo_part(level, slots, within) } else { None }
  }

  /// Every level of the quadtree from the base tile to the root, in one walk over its distinct
  /// nodes from the root down, for as long as `within`: the levels it did not come to have
  /// [`LevelInfo::counted`] false, and the sizes of their tables all the same. Empty where plain
  /// cells or the GPU hold the state.
  pub fn level_infos(&self, within: Duration) -> Vec<LevelInfo> {
    let c = self.landed();
    if c.recursion_holds() { c.level_infos(within) } else { Vec::new() }
  }

  /// Give the universe the GPU's engines: the kernels of its rule, compiled elsewhere
  /// ([`crate::gpu::GpuCore::compile`], on any thread). The duels of its runs have the GPU's
  /// active tiles in them from the next stride on. A universe made with [`Engines::Auto`] thus
  /// starts at once on the host and gets its GPU when the kernels are ready, which the first time
  /// a rule is seen can be a minute later.
  #[cfg(feature = "gpu")]
  pub fn attach_gpu(&mut self, mut gpu: crate::gpu::GpuCore) {
    let mut c = self.core_mut();
    c.race_home();
    gpu.set_base_tile(c.host.a as u32);
    c.sched.racer = crate::sched::Racer::with_backoff(&[Regime::HostRecursion, Regime::SharedTile, Regime::PlainCells], c.config.tuning.costs.racer_backoff.unwrap_or((2, 256)));
    c.gpu = Some(gpu);
    c.gpu_error = None;
    // (the host's state, kept from here on: where plain cells are ahead, from their next sync)
    if !c.tiles_ahead {
      c.note_host();
    }
  }

  /// The error after which the GPU's engines stopped and the host's took over, if that happened.
  pub fn gpu_error(&self) -> Option<String> {
    self.settled().gpu_error.clone()
  }

  /// Take the GPU's engines away again; the state comes to the host first.
  #[cfg(feature = "gpu")]
  pub fn detach_gpu(&mut self) -> Option<crate::gpu::GpuCore> {
    let mut c = self.core_mut();
    c.race_home();
    c.sync_host();
    c.sched.racer = crate::sched::Racer::with_backoff(&[Regime::HostRecursion], c.config.tuning.costs.racer_backoff.unwrap_or((2, 256)));
    let gpu = c.gpu.take();
    c.note_host();
    gpu
  }

  /// The cells of `rect` at the current generation in buffers on `store`'s device, which one
  /// shader draws whatever holds the state ([`crate::gpu::frames`]): a copy of the GPU's grid
  /// where the GPU holds the state (on the same device), else the host's tiles of 64×64 cells,
  /// those not on the device yet sent to it. `None` where no frame can be made there: a GPU on
  /// another device (the universe's context and the store's are one [`crate::GpuContext`] or
  /// clones of it), its grid in shards, a lost device, the recursion out on a chase; a front end
  /// then reads the cells ([`Universe::read_region`]).
  #[cfg(feature = "gpu")]
  pub fn device_frame(&mut self, rect: Rect, store: &mut crate::gpu::frames::FrameStore) -> Option<crate::gpu::frames::GpuFrame> {
    self.core_mut().device_frame(rect, store)
  }

  /// A zoomed-out frame on `store`'s device: the live cells of each of `blocks` and, with a
  /// palette (a colour per state in linear light), the mean of their colours, reduced on the device
  /// from the GPU's dense grid ([`crate::gpu::frames::FrameLayout::Blocks`]), where the GPU holds
  /// the state on the store's device. Nothing is read back and nothing carried to the host's
  /// quadtree, so a race in the background goes on. `None` where another engine holds the state,
  /// the GPU's state is a memo's ID grid or a sharded grid, or the blocks are larger than
  /// [`crate::gpu::frames::MAX_BLOCK_LEVEL`]: a front end then cuts the frame on the host
  /// ([`Universe::colours`], [`Universe::coverage`]).
  #[cfg(feature = "gpu")]
  pub fn device_blocks(&mut self, blocks: crate::gpu::frames::Blocks, store: &mut crate::gpu::frames::FrameStore, palette: Option<&[[f32; 3]]>) -> Option<crate::gpu::frames::GpuFrame> {
    self.core_mut().device_blocks(blocks, store, palette)
  }

  /// The GPU buffers a UI on the same device can draw from (feature `gpu`).
  #[cfg(feature = "gpu")]
  pub fn gpu_view(&self) -> Option<crate::gpu::GpuView> {
    self.core().gpu.as_ref().and_then(|g| g.view())
  }

  /// Run `f` with the host recursion and the root (read-only), syncing the state to the host first.
  pub fn with_host<R>(&mut self, f: impl FnOnce(&Engine, Root) -> R) -> R {
    let mut c = self.core_mut();
    c.sync_host();
    f(&c.host, c.root)
  }
}

fn make_policy(config: &Config, sched: &Scheduler, a: usize) -> Option<Policy> {
  let kind = match config.controller {
    Controller::Uniform => return None,
    Controller::Algorithm3 => PolicyKind::Adaptive,
    Controller::Priced => PolicyKind::Priced,
    Controller::PlainCells => PolicyKind::Fixed(Mode::Cells),
  };
  let rl = sched.step.region_log2() as usize;
  let k = sched.step.step_log2 as usize;
  let maxf = 4usize.clamp(a, rl.saturating_sub(1).max(a));
  Some(Policy::new(kind, rl, a, k, Mode::Floor(a), sched.model, maxf))
}

/// `floor(log2(n))` for `n >= 1`.
fn log2_floor(n: u64) -> u32 {
  63 - n.leading_zeros()
}

impl Core {
  fn min_level(&self) -> usize {
    (self.config.align_log2 as usize + 2).max(self.host.a + 2)
  }

  fn is_empty(&self) -> bool {
    self.host.is_empty(self.root.level, self.root.id)
  }

  /// The square the live cells stay within ([`Universe::edge`]): 2^62 cells a side about the
  /// origin, and within the square of the root's highest level about the root's centre, which
  /// a root grows about (the root as it is when it reaches its least level, where it is
  /// smaller). The two are one where the root was first made about the origin; where it was made
  /// about a pattern far from it, the root's square takes off a side what it leaves out.
  pub(crate) fn edge(&self) -> Rect {
    let half = 1i64 << (cpu::hl::MAX_ROOT_LEVEL - 1);
    let (cx, cy) = {
      let r = self.root;
      // (a root below its least level grows to it about its corner first: `normalise`)
      let l = r.level.max(self.min_level());
      let h = 1i64 << (l - 1);
      (r.x + h, r.y + h)
    };
    let (x0, y0) = ((-half).max(cx - half), (-half).max(cy - half));
    let (x1, y1) = (half.min(cx + half), half.min(cy + half));
    Rect::new(x0, y0, (x1 - x0).max(0) as u64, (y1 - y0).max(0) as u64)
  }

  /// A call asked for `asked` generations, ran `ran` of the `room` its edge left: whether it stopped
  /// at the edge, a live cell on its outermost cells ([`StepReport::edge`]). (A run cut short by a
  /// room reckoned for a while is not at the edge: the room is reckoned again.)
  fn stopped_at_edge(&mut self, asked: u64, room: u64, ran: u64) -> bool {
    room < asked && ran >= room && self.generation < END && self.at_edge()
  }

  /// Whether no run fits within the edge any more: none at all, or, for an alternating rule, none
  /// that ends on an even generation ([`Core::even_landing`]), a live cell then a cell short of the
  /// outermost ones where the generation to them would be an odd one.
  pub(crate) fn at_edge(&mut self) -> bool {
    let r = self.parity_room(2);
    self.even_landing(r) == 0
  }

  /// [`Core::edge_room`] for a run that ends on an even generation: where what was reckoned
  /// leaves room for a lone odd generation alone, it is reckoned again, from the cells where
  /// they are now. (A room is reckoned at a cell a generation and kept until it is run; a pattern
  /// that grows slower is then far from the edge whenever its room has run out, and the room
  /// reckoned again is as large as the last was. Kept, it left an alternating rule a single odd
  /// generation, a pass of plain cells over the whole universe: research/logs/2026-12-16.)
  fn parity_room(&mut self, n: u64) -> u64 {
    let r = self.edge_room(n);
    if r < n && self.even_landing(r) == 0 && self.edge_until.is_some() {
      self.edge_until = None;
      return self.edge_room(n);
    }
    r
  }

  /// `r` generations, or one fewer where an alternating rule would end them on an odd generation.
  /// (A room reckoned by [`Core::edge_room`] already ends on a round generation, an even one
  /// wherever it is of two generations or more.)
  /// The recursion runs such a rule two generations at a time, and a lone odd generation is a pass
  /// of plain cells over the whole universe: one of a universe grown out to its edge never ends.
  fn even_landing(&self, r: u64) -> u64 {
    if self.rule.alternates() && self.generation.wrapping_add(r) % 2 == 1 {
      r.saturating_sub(1)
    } else {
      r
    }
  }

  /// A call asked for `asked` generations and ran `ran`: whether it stopped at the end of the count
  /// ([`StepReport::end`]).
  fn stopped_at_end(&self, asked: u64, ran: u64) -> bool {
    ran < asked && self.generation >= END
  }

  /// Of `n` generations asked for, how many the universe can run: as many as its edge leaves room
  /// for ([`Core::edge_room`]), and none past the end of the count ([`END`]). Where the edge cuts
  /// the run of an alternating rule, the run ends on an even generation ([`Core::even_landing`]):
  /// the room is reckoned as though every cell moved a cell a generation, and for a pattern that
  /// grows slower it shrinks run by run to a single generation, which would be an odd one
  /// (knightwise-linear-replicator.rle, B02346/S023, stood still a little before 2^62 in a pass of
  /// plain cells over 2^61 by 2^60 cells: research/logs/2026-12-16).
  pub(crate) fn room(&mut self, n: u64) -> u64 {
    let end = END.saturating_sub(self.generation);
    if end == 0 {
      return 0;
    }
    let want = n.min(end);
    let r = self.parity_room(want);
    if r < want {
      self.even_landing(r)
    } else {
      r
    }
  }

  /// Of `n` generations asked for, how many the universe can run with every live cell still within
  /// its edge ([`Core::edge`]): a cell moves a cell a generation at most (each neighbourhood
  /// reaches one cell), so a run of as many generations as there are free cells between the live
  /// ones and the edge keeps them all within it, and the root within its highest level. At the
  /// edge, none. Reckoned from the root's square while it is well within the edge, from the live
  /// cells' box near it (the GPU's or plain cells' box, where they hold the state), and kept as a
  /// generation to run to until a run reaches it: a call of a run within a time budget asks for
  /// generations without end, and a recursion in flight across calls is not brought home for it.
  pub(crate) fn edge_room(&mut self, n: u64) -> u64 {
    if let Some((from, until, e)) = self.edge_until {
      if self.generation >= from && until > self.generation && e == self.edge() {
        return (until - self.generation).min(n);
      }
    }
    let e = self.edge();
    let free = |b: Rect| -> u64 {
      let d = [b.x as i128 - e.x as i128, (e.x as i128 + e.w as i128) - (b.x as i128 + b.w as i128), b.y as i128 - e.y as i128, (e.y as i128 + e.h as i128) - (b.y as i128 + b.h as i128)];
      d.into_iter().min().unwrap().clamp(0, u64::MAX as i128) as u64
    };
    #[allow(unused_mut)]
    let mut host_holds = !self.tiles_ahead;
    #[cfg(feature = "gpu")]
    {
      host_holds &= !self.gpu.as_ref().is_some_and(|g| g.holds_state());
    }
    let mut room = None;
    if host_holds && self.root.level <= cpu::hl::MAX_ROOT_LEVEL {
      let side = 1u64 << self.root.level;
      let by_root = free(Rect::new(self.root.x, self.root.y, side, side));
      // (while the recursion flies with the state, the root of its last time home is the room's
      // measure, its square alone: its nodes went along, and a box would bring it home. Its run
      // is reckoned from that generation)
      if by_root >= n || self.host_out() {
        room = Some(by_root);
      }
    }
    let room = room.unwrap_or_else(|| self.bounding_box().map_or(u64::MAX, free));
    let room = round_landing(self.generation, room);
    self.edge_until = Some((self.generation, self.generation.saturating_add(room), e));
    room.min(n)
  }

  /// Make the host's quadtree hold the state (the GPU's state is read back). Where the GPU's
  /// read-back fails, its engines stop and the host takes over ([`Core::gpu_failed`]: on a lost
  /// device, at the last state the host held).
  pub(crate) fn sync_host(&mut self) {
    #[allow(unused_variables)]
    if let Err(e) = self.try_sync_host() {
      #[cfg(feature = "gpu")]
      self.gpu_failed(&e);
    }
  }

  /// [`Core::sync_host`], a failed read-back its `Err`: the GPU keeps its engines and its state
  /// (within the GPU's own epochs, whose caller gives it up).
  pub(crate) fn try_sync_host(&mut self) -> Result<()> {
    // (the recursion's engine comes home first: a king with the state, a challenger with none)
    if self.host_out() {
      self.race_home();
    }
    // where plain cells or the GPU hold the state, it comes to the quadtree and they are king no
    // more: a trial against them ends. (Left on, a trial of the recursion whose copy of the GPU's
    // grid was under way launched it as a challenger after the strides had sent it out as the
    // king, and the engine it flew with was lost: the session thread then panicked on a root that
    // was not in the universe's engine, and the window waited on it for good.)
    #[cfg(feature = "gpu")]
    let gpu_holds = self.gpu.as_ref().is_some_and(|g| g.holds_state());
    #[cfg(not(feature = "gpu"))]
    let gpu_holds = false;
    if (self.tiles_ahead || gpu_holds) && self.racing() {
      self.race_stop();
    }
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      self.tiles_sync();
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut() {
      if g.holds_state() {
        let r = g.download(&mut self.host, self.config.align_log2 as usize)?;
        self.root = self.normalise(r);
      }
    }
    self.note_host();
    Ok(())
  }

  /// The quadtree holds the state, and its engine is here.
  fn recursion_holds(&self) -> bool {
    #[cfg(feature = "gpu")]
    let gpu_holds = self.gpu.as_ref().is_some_and(|g| g.holds_state());
    #[cfg(not(feature = "gpu"))]
    let gpu_holds = false;
    !self.tiles_ahead && !gpu_holds && !self.host_out()
  }

  /// [`Universe::rehearse_step`].
  fn rehearse_step(&mut self, step: Option<u32>, within: Duration) -> Option<Arc<inspect::StepRecord>> {
    let odd = self.rule.alternates() && self.generation & 1 == 1;
    if !self.recursion_holds() || odd {
      return None;
    }
    let last = self.host.step_log2();
    let k = step.unwrap_or(last as u32).clamp(self.rule.alternates() as u32, cpu::hl::MAX_STEP_LOG2 as u32);
    let k = log2_floor(match self.edge_room(1 << k) {
      0 => return None,
      room => room,
    });
    if self.rule.alternates() && k == 0 {
      return None;
    }
    if let Some((root, generation, step, record)) = &self.rehearsed {
      if (*root, *generation, *step) == (self.root, self.generation, k) {
        return Some(record.clone());
      }
    }
    let r = self.root;
    let limit = self.config.host_memory_limit;
    let room = ((limit as f64 * self.config.tuning.memory.node_share) as u64).saturating_sub(self.host.nodes_created());
    self.host.set_step(k as usize);
    self.host.set_node_budget(room);
    self.host.set_memory_limit(limit);
    self.host.begins_at(self.generation);
    let record = self.host.rehearse(r.id, r.level, r.x, r.y, self.min_level(), within);
    self.host.set_step(last);
    self.host.set_node_budget(u64::MAX);
    self.rehearsed = record.clone().map(|record| (r, self.generation, k, record));
    record
  }

  /// Whether a GPU's engines are the universe's (here, or out on a chase).
  fn gpu_attached(&self) -> bool {
    #[cfg(feature = "gpu")]
    {
      self.gpu.is_some() || self.gpu_out()
    }
    #[cfg(not(feature = "gpu"))]
    {
      false
    }
  }

  /// The host's quadtree holds the state of the generation: kept as the state to go back to,
  /// should the GPU's device be lost while the GPU holds a newer one ([`Core::gpu_failed`]). A
  /// mark like a snapshot's, so that reclaims and chases keep it, and replaced by the next (it
  /// holds the nodes the root holds when it is made, nothing more); none while no GPU is
  /// attached.
  fn note_host(&mut self) {
    // (the marks are out on a chase with the recursion's engine)
    if self.host_out() {
      return;
    }
    let slot = self.marks.iter().position(|m| m.is_some_and(|m| m.serial == ANCHOR));
    if !self.gpu_attached() {
      if let Some(i) = slot {
        self.marks[i] = None;
      }
      return;
    }
    let mark = Mark { root: self.root, generation: self.generation, serial: ANCHOR };
    match slot.or_else(|| self.marks.iter().position(|m| m.is_none())) {
      Some(i) => self.marks[i] = Some(mark),
      None => self.marks.push(Some(mark)),
    }
  }

  /// The host's state as [`Core::note_host`] kept it last.
  #[cfg(feature = "gpu")]
  fn anchor(&self) -> Option<Mark> {
    self.marks.iter().flatten().find(|m| m.serial == ANCHOR).copied()
  }

  /// Whether the GPU's device is known to be lost while its engines are the universe's.
  pub(crate) fn gpu_lost(&self) -> bool {
    #[cfg(feature = "gpu")]
    {
      self.gpu.as_ref().is_some_and(|g| g.ctx.is_lost())
    }
    #[cfg(not(feature = "gpu"))]
    {
      false
    }
  }

  /// A GPU whose device is known to be lost is given up ([`Core::gpu_failed`]).
  pub(crate) fn settle_gpu(&mut self) {
    #[cfg(feature = "gpu")]
    if self.gpu_lost() {
      self.gpu_failed(&Error::Gpu(crate::gpu::context::LOST.into()));
    }
  }

  /// The GPU's engines stop for good after `e`, and the host takes the universe over. Where the
  /// GPU held the state and its device still answers, the state is read back, as after any
  /// error. Where the device is lost (or the read-back fails), nothing comes back: the universe
  /// goes back to the last state the host's quadtree held and its generation, the state synced or
  /// lent to the host last ([`Core::note_host`]; at least as new as any snapshot taken since the
  /// GPU took the state). [`Universe::gpu_error`] says what happened and where the universe went
  /// back to; snapshots stay. `true` where the universe went back to an earlier generation.
  #[cfg(feature = "gpu")]
  pub(crate) fn gpu_failed(&mut self, e: &Error) -> bool {
    if self.host_out() {
      self.race_home();
    }
    let Some(g) = self.gpu.as_mut() else { return false };
    let mut lost = g.ctx.probe_lost();
    let from = self.generation;
    let mut kept = !g.holds_state();
    if !kept && !lost {
      match g.download(&mut self.host, self.config.align_log2 as usize) {
        Ok(r) => {
          self.root = self.normalise(r);
          kept = true;
        }
        Err(_) => lost = g.ctx.is_lost(),
      }
    }
    let cause = if lost { crate::gpu::context::LOST.to_string() } else { e.message().to_string() };
    let mut back = false;
    let what = if kept {
      if lost {
        format!("{cause}; the host held the state (generation {from}): nothing was lost")
      } else {
        cause
      }
    } else {
      // the host's own last state: the anchor, else the newest snapshot not past the generation
      let newest = || self.marks.iter().flatten().filter(|m| m.serial != ANCHOR && m.serial != u64::MAX && m.generation <= from).max_by_key(|m| (m.generation, m.serial)).copied();
      match self.anchor().filter(|m| m.generation <= from).or_else(newest) {
        Some(m) => {
          self.root = m.root;
          self.generation = m.generation;
          self.tiles_ahead = false;
          self.forget_course();
          back = m.generation < from;
          if back {
            format!("{cause}; the universe went back from generation {from} to {}, the last state the host held", m.generation)
          } else {
            format!("{cause}; the host held the state (generation {from}): nothing was lost")
          }
        }
        None => format!("{cause}; the host held no state of the universe since the GPU took it: the universe is what the host held last (generation {from} is not its own)"),
      }
    };
    crate::trace::warn(format!("ghl: GPU engine disabled after an error: {what}"));
    self.gpu_error = Some(what);
    self.gpu = None;
    self.sched.racer = crate::sched::Racer::with_backoff(&[Regime::HostRecursion], self.config.tuning.costs.racer_backoff.unwrap_or((2, 256)));
    self.note_host();
    back
  }

  /// Keep the quadtree under `root` as the state of this generation.
  fn mark(&mut self, root: Root) -> Snapshot {
    self.mark_serial += 1;
    let mark = Mark { root, generation: self.generation, serial: self.mark_serial };
    let slot = self.marks.iter().position(|m| m.is_none()).unwrap_or_else(|| {
      self.marks.push(None);
      self.marks.len() - 1
    });
    self.marks[slot] = Some(mark);
    Snapshot { slot: slot as u32, serial: mark.serial, generation: mark.generation }
  }

  /// The quadtree of a state kept as blocks.
  fn packed_root(&mut self, state: &crate::kept::Packed) -> Root {
    let nodes = state.in_order().into_iter().map(|(p, rows)| (p, self.host.node_from_rows(rows))).collect();
    let (id, level, x, y) = self.host.root_from_blocks(nodes, self.config.align_log2 as usize);
    self.normalise(Root { id, level, x, y })
  }

  /// The state as plain cells or the GPU hold it, copied for a front end to keep
  /// ([`Universe::keep_state`]); `None` where the quadtree holds it, or it cannot be had as
  /// blocks of 64×64 cells.
  fn raw_copy(&mut self) -> Option<crate::kept::Raw> {
    if self.host.a > 6 {
      return None;
    }
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      let t = Instant::now();
      let copy = self.plain_copy();
      crate::trace::part(crate::trace::Part::Copy, t.elapsed());
      return Some(crate::kept::Raw::Plain(copy, self.race.buffers.clone()));
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut().filter(|g| g.holds_state()) {
      return g.keep_start().map(|k| crate::kept::Raw::Gpu(Box::new(k)));
    }
    None
  }

  /// Grow a root to at least the minimum level, keeping its corner.
  fn normalise(&mut self, mut r: Root) -> Root {
    let min = self.min_level();
    while r.level < min {
      let z = self.host.empty(r.level);
      r.id = self.host.intern(r.level + 1, [r.id, z, z, z]);
      r.level += 1;
    }
    r
  }

  /// Set cells where the state is. Plain cells that hold the state alone take the edit in their
  /// tiles; the quadtree takes it otherwise, and plain cells that hold the same state take it as
  /// well, so that neither is loaded again from the other.
  fn edit(&mut self, cells: &[((i64, i64), u8)], hub: &Hub) {
    if cells.is_empty() {
      return;
    }
    self.blend_edited();
    // the challengers of a chase run after a state the edit changes (they stop, and their
    // engines come back when they are done; the quadtree's way waits for the recursion's)
    self.race_stop();
    let states = self.rule.states();
    let clean: Vec<((i64, i64), u8)>;
    let cells = if cells.iter().any(|c| c.1 as u32 >= states) {
      clean = cells.iter().map(|&(p, v)| (p, if (v as u32) < states { v } else { 0 })).collect();
      &clean[..]
    } else {
      cells
    };
    self.edge_nears(cells);
    #[cfg(feature = "gpu")]
    if cells.len() <= 1 << 16 && self.gpu_edit(cells) {
      self.after_small_edit();
      return;
    }
    #[cfg(target_arch = "x86_64")]
    {
      let small = cells.len() <= 1 << 16;
      if self.tiles_ahead && small && self.plain_takes(cells) {
        self.plain_edit(cells);
        self.after_small_edit();
        return;
      }
      self.sync_host();
      let before = (self.root, self.generation);
      let (was, level) = (self.census, self.root.level);
      self.set_cells(cells);
      if small && self.tiles_at == Some(before) && self.plain_takes(cells) {
        self.plain_edit(cells);
        self.tiles_at = Some((self.root, self.generation));
        // whether the content is for plain cells does not turn on a few cells
        if was.0 == before.0.id && was.1 == level && self.root.level == level {
          self.census = (self.root.id, level, was.2, was.3);
        }
        self.after_small_edit();
        #[cfg(feature = "gpu")]
        if let Some(g) = self.gpu.as_mut() {
          g.invalidate();
        }
        // (the quadtree took the edit as well)
        self.note_host();
        return;
      }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
      self.sync_host();
      self.set_cells(cells);
    }
    self.after_edit(hub);
  }

  /// Set cells in the GPU's grid where the GPU holds the state: it stays there, and nothing waits
  /// for it to come down. `false`: the quadtree is to take them (a cell so far out that the grid
  /// would grow too large, the GPU's memo, a device lost meanwhile).
  #[cfg(feature = "gpu")]
  fn gpu_edit(&mut self, cells: &[((i64, i64), u8)]) -> bool {
    if !self.gpu_holds_dense() || self.host_out() {
      return false;
    }
    match self.gpu.as_mut().map(|g| g.set_cells(cells)) {
      Some(Ok(true)) => {
        // the state the host goes back to when the device is lost, where it is of this very
        // generation, takes them as well: "nothing was lost" is said of it
        if let Some(m) = self.anchor().filter(|m| m.generation == self.generation) {
          self.root = m.root;
          self.set_cells(cells);
          self.note_host();
        }
        true
      }
      Some(Err(e)) => {
        self.gpu_failed(&e);
        false
      }
      _ => false,
    }
  }

  /// The room reckoned to the universe's edge ([`Core::edge_room`]) with these cells live as well.
  fn edge_nears(&mut self, cells: &[((i64, i64), u8)]) {
    let Some((_, until, e)) = self.edge_until else { return };
    let left = until.saturating_sub(self.generation) as i128;
    let (x0, y0) = (e.x as i128, e.y as i128);
    let (x1, y1) = (x0 + e.w as i128, y0 + e.h as i128);
    let near = |&((x, y), s): &((i64, i64), u8)| {
      let (x, y) = (x as i128, y as i128);
      s != 0 && (x - x0).min(x1 - x - 1).min(y - y0).min(y1 - y - 1) < left
    };
    if cells.iter().any(near) {
      self.edge_until = None;
    }
  }

  /// Cut the rectangle out of the quadtree, the state brought there first ([`Universe::clear_rect`]).
  fn clear_rect(&mut self, rect: Rect) {
    self.race_stop();
    self.sync_host();
    let r = self.root;
    // the rectangle from the root's corner, as far as it lies within the root's square
    let side = 1i128 << r.level;
    let within = |at: i64, len: u64, from: i64| {
      let a = at as i128 - from as i128;
      (a.clamp(0, side) as u64, (a + len as i128).clamp(0, side) as u64)
    };
    let ((x0, x1), (y0, y1)) = (within(rect.x, rect.w, r.x), within(rect.y, rect.h, r.y));
    self.root.id = self.host.clear_rect(r.id, r.level, (x0, y0, x1, y1));
  }

  /// Whether the engine of plain cells can hold these cells: the tiles always can; the events'
  /// grid as long as it stays within what the events are chosen for.
  #[cfg(target_arch = "x86_64")]
  fn plain_takes(&self, cells: &[((i64, i64), u8)]) -> bool {
    if self.tiles.is_some() {
      return cells.iter().all(|&((x, y), _)| x.abs() < 1 << 36 && y.abs() < 1 << 36);
    }
    let Some(e) = self.sparse.as_ref() else { return false };
    let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for &((x, y), _) in cells {
      x0 = x0.min(x);
      y0 = y0.min(y);
      x1 = x1.max(x + 1);
      y1 = y1.max(y + 1);
    }
    e.takes(x0, y0, x1, y1, self.config.tuning.plain.events_cells.0 as usize)
  }

  #[cfg(target_arch = "x86_64")]
  fn plain_edit(&mut self, cells: &[((i64, i64), u8)]) {
    match (self.tiles.as_mut(), self.sparse.as_mut()) {
      (Some(t), _) => t.set_cells(cells),
      (None, Some(e)) => e.set_cells(cells),
      (None, None) => {}
    }
  }

  /// What an edit that left the engines' states in place still resets: what was recorded about the
  /// course of the run.
  fn after_small_edit(&mut self) {
    self.race.pace_k = 0;
    self.race.pace_gen = 0.0;
    self.race.climb = None;
    self.bbox_cache = (NONE, 0, 0, 0.0);
    self.sched.cycles.reset();
    self.trace = None;
    self.gpu_trace = None;
    self.host.forget_record();
  }

  fn after_edit(&mut self, hub: &Hub) {
    self.blend_edited();
    self.forget_course();
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut() {
      g.invalidate();
    }
    // (the quadtree holds the state: the edit's, the pattern's, the snapshot's)
    if !self.tiles_ahead {
      self.note_host();
    }
    hub.serve(self);
  }

  /// What the course of the run taught, forgotten: an edit's, and a lost GPU's way back to the
  /// host's last state.
  fn forget_course(&mut self) {
    self.race_forget();
    self.tiles_at = None;
    self.gave_up_at = None;
    self.census = (NONE, 0, false, 0);
    self.bbox_cache = (NONE, 0, 0, 0.0);
    self.edge_until = None;
    self.sched.cycles.reset();
    self.sched.racer.reset();
    if let Some(p) = self.policy.as_mut() {
      p.reset();
    }
    self.trace = None;
    self.gpu_trace = None;
    self.host.forget_record();
  }

  // ---- edits --------------------------------------------------------------------------------

  /// Grow the root until it covers the rectangle `[x0, x1) x [y0, y1)`.
  fn cover(&mut self, x0: i64, y0: i64, x1: i64, y1: i64) {
    if self.root.level < self.min_level() {
      self.root = self.normalise(self.root);
    }
    loop {
      let side = 1i64 << self.root.level;
      if x0 >= self.root.x && y0 >= self.root.y && x1 <= self.root.x + side && y1 <= self.root.y + side {
        return;
      }
      let h = side / 2;
      let r = self.root;
      let id = self.host.pushroot(r.id, r.level);
      self.root = Root { id, level: r.level + 1, x: r.x - h, y: r.y - h };
    }
  }

  fn set_cells(&mut self, cells: &[((i64, i64), u8)]) {
    if cells.is_empty() {
      return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for &((x, y), _) in cells {
      x0 = x0.min(x);
      y0 = y0.min(y);
      x1 = x1.max(x + 1);
      y1 = y1.max(y + 1);
    }
    let states = self.rule.states();
    self.cover(x0, y0, x1, y1);
    let r = self.root;
    let rel: Vec<((u64, u64), u8)> = cells.iter().map(|&((x, y), v)| (((x - r.x) as u64, (y - r.y) as u64), if (v as u32) < states { v } else { 0 })).collect();
    let id = self.host.set_cells(r.id, r.level, &rel);
    self.root.id = id;
  }

  fn load(&mut self, pattern: &Pattern, origin: (i64, i64)) -> Result<()> {
    let states = self.rule.states();
    // where its cells may lie: a pattern in an empty universe makes the root about itself, one in
    // another goes into the root that is (`Core::edge`)
    let room = if self.is_empty() {
      let half = 1i64 << (cpu::hl::MAX_ROOT_LEVEL - 1);
      Rect::new(-half, -half, 1 << cpu::hl::MAX_ROOT_LEVEL, 1 << cpu::hl::MAX_ROOT_LEVEL)
    } else {
      self.edge()
    };
    let outside = |what: &str, (x0, y0, x1, y1): (i128, i128, i128, i128)| -> Result<()> {
      let (ex0, ey0) = (room.x as i128, room.y as i128);
      let (ex1, ey1) = (ex0 + room.w as i128, ey0 + room.h as i128);
      if x0 < ex0 || y0 < ey0 || x1 > ex1 || y1 > ey1 {
        return Err(Error::Pattern(format!("{what} reaches from ({x0}, {y0}) to ({}, {}), beyond the universe's edge ({ex0}, {ey0}) to ({}, {})", x1 - 1, y1 - 1, ex1 - 1, ey1 - 1)));
      }
      Ok(())
    };
    match pattern {
      Pattern::Cells(g) => {
        if let Some((x0, y0, x1, y1)) = g.bbox() {
          let (ox, oy) = (origin.0 as i128, origin.1 as i128);
          outside("the pattern", (ox + x0 as i128, oy + y0 as i128, ox + x1 as i128, oy + y1 as i128))?;
        }
        if let Some(&bad) = g.cells.iter().find(|&&c| c as u32 >= states) {
          return Err(Error::Pattern(format!("the pattern has state {bad}, the rule {}", states)));
        }
        if self.is_empty() {
          // build the quadtree directly, the corner on the aligned lattice
          let al = 1i64 << self.config.align_log2;
          let (ax, ay) = (origin.0.div_euclid(al) * al, origin.1.div_euclid(al) * al);
          let (px, py) = ((origin.0 - ax) as usize, (origin.1 - ay) as usize);
          let padded = if px == 0 && py == 0 { g.clone() } else { g.padded(px, py, g.w + px, g.h + py) };
          let (id, level) = self.host.from_grid(&padded);
          self.root = self.normalise(Root { id, level, x: ax, y: ay });
        } else {
          let mut cells = Vec::new();
          for y in 0..g.h {
            for x in 0..g.w {
              let c = g.get(x, y);
              if c != 0 {
                cells.push(((origin.0 + x as i64, origin.1 + y as i64), c));
              }
            }
          }
          self.set_cells(&cells);
        }
      }
      Pattern::Sparse(list) => {
        if let Some(bad) = list.iter().find(|c| c.1 as u32 >= states) {
          return Err(Error::Pattern(format!("the pattern has state {}, the rule {}", bad.1, states)));
        }
        let live = list.iter().filter(|c| c.1 != 0).map(|&((x, y), _)| (origin.0 as i128 + x as i128, origin.1 as i128 + y as i128));
        if let Some(b) = live.fold(None, |b: Option<(i128, i128, i128, i128)>, (x, y)| Some(b.map_or((x, y, x + 1, y + 1), |(x0, y0, x1, y1)| (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1))))) {
          outside("the pattern", b)?;
        }
        let cells: Vec<((i64, i64), u8)> = list.iter().map(|&((x, y), s)| ((origin.0 + x, origin.1 + y), s)).collect();
        self.set_cells(&cells);
      }
      Pattern::Macrocell(m) => {
        let (mut id, mut level) = self.host.from_mc(m);
        // a root above the highest one that holds its cells in one quadrant is that quadrant
        let (mut ox, mut oy) = (origin.0 as i128, origin.1 as i128);
        while level > cpu::hl::MAX_ROOT_LEVEL {
          let ch = self.host.ch(level, id);
          let live: Vec<usize> = (0..4).filter(|&i| !self.host.is_empty(level - 1, ch[i])).collect();
          match live[..] {
            [] => return Ok(()),
            [i] => {
              let h = 1i128 << (level - 1);
              ox += (i & 1) as i128 * h;
              oy += (i >> 1) as i128 * h;
              (id, level) = (ch[i], level - 1);
            }
            _ => return Err(Error::Pattern(format!("the macrocell is wider than the universe: 2^{level} cells a side, the universe 2^{}", cpu::hl::MAX_ROOT_LEVEL))),
          }
        }
        let Some((x0, y0, x1, y1)) = self.host.bbox(id, level, 0, 0) else {
          return Ok(());
        };
        outside("the macrocell", (ox + x0 as i128, oy + y0 as i128, ox + x1 as i128, oy + y1 as i128))?;
        let origin = (i64::try_from(ox).expect("within the edge"), i64::try_from(oy).expect("within the edge"));
        let al = 1i64 << self.config.align_log2;
        if self.is_empty() && origin.0 % al == 0 && origin.1 % al == 0 {
          self.root = self.normalise(Root { id, level, x: origin.0, y: origin.1 });
        } else {
          let mut cells = Vec::new();
          self.host.for_each_cell(id, level, origin.0, origin.1, &mut |x, y, s| cells.push(((x, y), s)));
          if cells.iter().any(|c| c.1 as u32 >= states) {
            return Err(Error::Pattern(format!("the macrocell has states beyond the rule's {states}")));
          }
          self.set_cells(&cells);
        }
      }
    }
    Ok(())
  }

  fn save(&self, format: Format) -> Result<String> {
    let host = self.host_view();
    let (e, r) = (host.engine(), host.root());
    match format {
      Format::Macrocell => {
        let (id, level, _, _) = (r.id, r.level, r.x, r.y);
        Ok(e.write_macrocell(id, level, self.rule.name(), Some(self.generation)))
      }
      Format::Rle => {
        let Some((x0, y0, x1, y1)) = e.bbox(r.id, r.level, r.x, r.y) else {
          return Ok(write_rle(&Grid::new(0, 0), self.rule.name(), self.rule.states() == 2));
        };
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        if (w as u64) * (h as u64) > 1 << 30 {
          return Err(Error::Pattern(format!("{w}x{h} cells are too many for RLE; save as macrocell")));
        }
        let mut g = Grid::new(w, h);
        e.read_rect(r.id, r.level, r.x, r.y, x0, y0, w, h, &mut g.cells);
        Ok(write_rle(&g, self.rule.name(), self.rule.states() == 2))
      }
    }
  }

  /// The host quadtree to read from: the host's own, or (while the GPU holds the state) a copy
  /// built from the GPU's.
  fn host_view(&self) -> HostView<'_> {
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if g.holds_state() {
        let mut e = Engine::new(&self.rule, self.host.a, 1);
        e.set_floor_lut(self.config.tuning.lookups.floor_lut);
        // (a lost device copies nothing: the universe asks again from the host, [`Universe::ask`])
        if let Ok(r) = g.download_copy(&mut e, self.config.align_log2 as usize) {
          return HostView::Owned(Box::new(e), r);
        }
      }
    }
    HostView::Borrowed(&self.host, self.root)
  }

  // ---- stepping -------------------------------------------------------------------------------

  fn run(&mut self, generations: u64, budget: Option<Duration>, hub: &Hub) -> StepReport {
    #[cfg(target_arch = "x86_64")]
    if budget.is_none() && self.cpu_bulk() {
      return self.run_cpu(generations, self.regime(), hub);
    }
    let t0 = Instant::now();
    self.bulk = budget.is_none();
    if self.root.level < self.min_level() {
      self.root = self.normalise(self.root);
    }
    let mut rep = StepReport::default();
    let mut left = generations;
    while left > 0 {
      if let Some(b) = budget {
        if t0.elapsed() >= b {
          break;
        }
      }
      if self.interrupt.load(std::sync::atomic::Ordering::SeqCst) {
        rep.interrupted = true;
        break;
      }
      let epoch_budget = budget.map(|b| b.saturating_sub(t0.elapsed()));
      let (gens, engine, cu, wall) = self.epoch(left, epoch_budget, hub);
      if gens == 0 {
        break;
      }
      left -= gens;
      rep.add(engine, gens, cu, wall);
      rep.epochs += 1;
    }
    rep.wall = t0.elapsed();
    rep.generation = self.generation;
    hub.serve(self);
    rep
  }

  /// Whether the next memo step must first reach an even generation (alternating B0 rules).
  fn needs_parity_step(&self) -> bool {
    self.rule.alternates() && self.generation % 2 == 1
  }

  /// One epoch of at most `left` generations. Returns the generations run, the engine, the
  /// cell-updates they stand for and the wall time.
  fn epoch(&mut self, left: u64, budget: Option<Duration>, hub: &Hub) -> (u64, EngineKind, f64, Duration) {
    let t = Instant::now();
    // a known cycle: skip whole periods (of a run of so many generations: a run within a time
    // budget would skip without end)
    if let Some((p, dx, dy)) = self.sched.cycles.found.filter(|_| self.bulk) {
      if left >= p && !self.needs_parity_step() {
        self.sync_host();
        let n = left / p;
        self.root.x += dx * n as i64;
        self.root.y += dy * n as i64;
        self.generation += n * p;
        let cu = self.bbox_cells() * (n * p) as f64;
        let wall = t.elapsed();
        self.account(EngineKind::Cycle, n * p, cu, wall);
        self.publish_simple(hub, Regime::HostRecursion, n * p, EngineKind::Cycle, cu, wall);
        return (n * p, EngineKind::Cycle, cu, wall);
      }
    }
    if self.needs_parity_step() || (left == 1 && self.rule.alternates()) {
      self.sync_host();
      let cu = self.cells_step(1);
      let wall = t.elapsed();
      self.account(EngineKind::HostCells, 1, cu, wall);
      self.publish_simple(hub, Regime::HostRecursion, 1, EngineKind::HostCells, cu, wall);
      return (1, EngineKind::HostCells, cu, wall);
    }
    #[allow(unused_variables)]
    let regime = self.choose_regime();
    #[cfg(feature = "gpu")]
    if regime != Regime::HostRecursion && self.gpu.is_some() {
      match self.gpu_epoch(regime, left, budget, hub) {
        Ok(Some(out)) => return out,
        Ok(None) => {}
        Err(e) => {
          // a GPU failure: fall back to the host for good. A lost device takes the universe back
          // to the host's last state, and the step ends there
          if self.gpu_failed(&e) {
            return (0, EngineKind::Host, 0.0, t.elapsed());
          }
        }
      }
    }
    let _ = budget;
    self.host_epoch(left, hub)
  }

  fn choose_regime(&mut self) -> Regime {
    if let Some(r) = self.regime() {
      return r;
    }
    #[cfg(feature = "gpu")]
    {
      if self.gpu.is_none() {
        return Regime::HostRecursion;
      }
      let active = self.active_cells();
      self.active = active;
      let r = match crate::sched::epoch::floor_for(active, &self.sched.thresholds, self.host.a + 1) {
        None if self.config.race => self.sched.racer.choose(),
        None => Regime::SharedTile,
        Some(f) => {
          // the universe-wide floor: one level coarser than the rule's between A1 and A2
          if f != self.host.floor() {
            self.host.set_floor(f);
            if let Some(g) = self.gpu.as_mut() {
              g.set_floor(f);
            }
          }
          Regime::Memo
        }
      };
      // (an engine the caller left out of the race: the first of the race's in it, the
      // recursion where none is)
      match self.among_in() {
        Some(among) => {
          let has = |r: Regime| {
            let k = match r {
              Regime::HostRecursion => EngineKind::Host,
              Regime::PlainCells => EngineKind::GpuPlain,
              Regime::SharedTile => EngineKind::GpuSharedTile,
              Regime::Memo => EngineKind::GpuMemo,
            };
            race_bit(k).is_some_and(|b| among & b != 0)
          };
          [r, Regime::SharedTile, Regime::PlainCells, Regime::Memo].into_iter().find(|&x| has(x)).unwrap_or(Regime::HostRecursion)
        }
        None => r,
      }
    }
    #[cfg(not(feature = "gpu"))]
    {
      Regime::HostRecursion
    }
  }

  /// Live cells in active blocks: the cells of the non-empty base tiles' 64×64 blocks.
  #[cfg(feature = "gpu")]
  fn active_cells(&self) -> f64 {
    if let Some(g) = self.gpu.as_ref() {
      if g.holds_state() {
        return g.active_cells();
      }
    }
    let bl = 6.max(self.host.a);
    self.host.count_nonempty(self.root.id, self.root.level, bl) as f64 * (1u64 << (2 * bl)) as f64
  }

  fn bbox_cells(&self) -> f64 {
    // (in floating point: a universe run far grows a box of more than 2^64 cells)
    self.bounding_box().map(|r| r.w as f64 * r.h as f64).unwrap_or(0.0)
  }

  /// [`Core::bbox_cells`] for the reports of a run of many short epochs: measured again when the
  /// root's level changes, and every 64 epochs.
  fn bbox_cells_cached(&mut self) -> f64 {
    let c = self.bbox_cache;
    if c.0 == self.root.id && c.1 == self.root.level {
      return c.3;
    }
    if c.0 != NONE && c.1 == self.root.level && self.epoch < c.2 + 64 {
      return c.3;
    }
    let cells = self.bbox_cells();
    self.bbox_cache = (self.root.id, self.root.level, self.epoch, cells);
    cells
  }

  /// Step the whole universe `gens` generations on the host's bit-planes (odd generations of
  /// alternating rules). Returns the cell-updates.
  fn cells_step(&mut self, gens: u64) -> f64 {
    let r = self.root;
    let Some((x0, y0, x1, y1)) = self.host.bbox(r.id, r.level, r.x, r.y) else {
      self.generation += gens;
      return 0.0;
    };
    let m = gens as i64 + 1;
    let al = 1i64 << self.config.align_log2;
    let (gx0, gy0) = ((x0 - m).div_euclid(al) * al, (y0 - m).div_euclid(al) * al);
    let (w, h) = ((x1 + m - gx0) as usize, (y1 + m - gy0) as usize);
    let mut g = Grid::new(w, h);
    self.host.read_rect(r.id, r.level, r.x, r.y, gx0, gy0, w, h, &mut g.cells);
    let mut pg = cpu::PlaneGrid::from_cells(self.rule.planes() as usize, w, h, &g.cells);
    let mut tmp = pg.clone();
    let leaf = cpu::Leaf::new(&self.rule);
    leaf.step(&mut pg, &mut tmp, gens as usize, self.generation);
    let out = Grid { w, h, cells: pg.to_cells(w, h) };
    let (id, level) = self.host.from_grid(&out);
    self.root = self.normalise(Root { id, level, x: gx0, y: gy0 });
    self.generation += gens;
    (w * h) as f64 * gens as f64
  }

  /// One epoch of the host recursion: a step of `2^k` generations from the root.
  fn host_epoch(&mut self, left: u64, hub: &Hub) -> (u64, EngineKind, f64, Duration) {
    self.sync_host();
    let t = Instant::now();
    let with_policy = self.policy.is_some();
    // a bulk run takes the largest power of two that fits what is left, as one HashLife step (capped
    // after a step that outgrew the memory); within a time budget the step follows the epochs' time
    let free_step = self.bulk && self.config.host_step_log2.is_none() && !with_policy && !self.config.trace;
    // (a stride of the recursion's own pace is a step of its length: the pace is that of the
    // step, measured and chosen by it, where the scheduler's step, kept within 8 ms an epoch, made
    // primes.mc a step of 2^11 at 0.67 us a generation whatever the stride, against 0.22 in a bulk run)
    let paced = self.paced_step && self.config.host_step_log2.is_none() && !with_policy && !self.config.trace;
    let k = if with_policy {
      self.sched.step.step_log2
    } else if free_step || paced {
      self.host_step_cap.min(cpu::hl::MAX_STEP_LOG2 as u32)
    } else if self.bulk && self.config.host_step_log2.is_none() {
      self.sched.host_step_log2.max(10)
    } else {
      self.sched.host_step_log2
    };
    let mut k = (k.min(log2_floor(left)) as usize).min(cpu::hl::MAX_STEP_LOG2);
    let mut gens = 1u64 << k;
    let mut mem_limit = self.config.host_memory_limit;
    self.host.set_step(k);
    let before: Vec<LevelStats> = self.host.levels.iter().map(|l| l.stats).collect();
    let tiles_before = self.host.stats.tile_inserts;
    if self.config.trace {
      self.host.wave_log = Some(Vec::new());
      self.host.brute_waves.clear();
    }
    let bbox_cells = self.bbox_cells_cached();
    let gen0 = self.generation;
    self.host.begins_at(gen0);
    // (a step that is recorded says nothing of the recursion's pace)
    let recording = self.host.recording();
    let r = self.root;
    let min_level = self.min_level();
    let mut nonempty: FxHashSet<(i64, i64)> = Default::default();
    // (the policy places the nodes it is asked about: a root it pads past level 62 has corners
    // outside the coordinates, and goes through the uniform recursion)
    let (id, level, x, y) = match self.policy.as_mut().filter(|_| r.level + 2 <= cpu::hl::MAX_ROOT_LEVEL) {
      Some(p) => {
        let rl = p.rl;
        let mut cells = Vec::new();
        self.host.nonempty_at(r.id, r.level, r.x, r.y, rl, &mut cells);
        nonempty = cells.iter().map(|&(x, y)| (x >> rl, y >> rl)).collect();
        // the regions in plain cells are stepped together as one block, sharing their halos
        let regions: FxHashSet<(i64, i64)> = nonempty.iter().copied().filter(|&(x, y)| p.mode_at(x << rl, y << rl) == Mode::Cells).collect();
        let block = if regions.is_empty() || rl != k + 2 {
          None
        } else {
          let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
          for &(x, y) in &regions {
            x0 = x0.min(x << rl);
            y0 = y0.min(y << rl);
            x1 = x1.max((x + 1) << rl);
            y1 = y1.max((y + 1) << rl);
          }
          let t = gens as i64;
          let (gx0, gy0) = (x0 - t, y0 - t);
          let (w, h) = ((x1 - x0 + 2 * t) as usize, (y1 - y0 + 2 * t) as usize);
          let mut g = Grid::new(w, h);
          self.host.read_rect(r.id, r.level, r.x, r.y, gx0, gy0, w, h, &mut g.cells);
          let mut pg = cpu::PlaneGrid::from_cells(self.rule.planes() as usize, w, h, &g.cells);
          let mut tmp = pg.clone();
          cpu::Leaf::new(&self.rule).step(&mut pg, &mut tmp, gens as usize, gen0);
          Some(cpu::Block { grid: pg, x0: gx0, y0: gy0, level: rl + 1, rl, regions })
        };
        let mut wb = WithBlock { p, block };
        self.host.step_root_at(r.id, r.level, r.x, r.y, min_level.max(rl + 1), &mut wb)
      }
      None if self.config.trace => self.host.step_root_abs(r.id, r.level, r.x, r.y, min_level),
      None => loop {
        // the recursion cannot reclaim midway: a step is abandoned once it has created as many
        // nodes as the memory limit holds, or once a table may not or cannot grow, and taken in
        // shorter steps after a reclaim
        let mem = &self.config.tuning.memory;
        let room = ((self.config.host_memory_limit as f64 * mem.node_share) as u64).saturating_sub(self.host.nodes_created());
        self.host.set_node_budget(if k <= mem.unbudgeted_k as usize { u64::MAX } else { room.max(1 << 20) });
        self.host.set_memory_limit(mem_limit);
        let r = self.root;
        match self.host.step_root_fast(r.id, r.level, r.x, r.y, min_level) {
          Some(out) => break out,
          None => {
            if self.host.memory_short() && k <= 10 {
              mem_limit = u64::MAX; // the shortest step does not fit: only the allocator limits it
            }
            self.reclaim();
            k = k.saturating_sub(4).max(10).min(k);
            gens = 1u64 << k;
            self.host_step_cap = k as u32;
            self.host.set_step(k);
          }
        }
      },
    };
    if let Some(p) = self.policy.as_mut() {
      p.end_step(&nonempty);
    }
    self.root = Root { id, level, x, y };
    self.generation += gens;
    let wall = t.elapsed();
    if self.config.trace {
      let waves = self.host.wave_log.take().unwrap_or_default();
      let inserts: Vec<u64> = self.host.levels.iter().enumerate().map(|(l, lv)| lv.stats.inserts - before.get(l).map(|b| b.inserts).unwrap_or(0)).collect();
      self.trace = Some(HostTrace { generation: gen0, k, waves, brute: std::mem::take(&mut self.host.brute_waves), inserts });
      self.gpu_trace = None;
    }
    // the step and the region (equations (7)-(9)): lengthened while no region is in plain cells and
    // the hashing above the floor dominates, shortened when plain cells are entered
    if self.config.step_log2.is_none() {
      if let Some(p) = self.policy.as_ref() {
        let cells = p.regions_in(i64::MIN / 4, i64::MIN / 4, i64::MAX / 4, i64::MAX / 4).iter().filter(|r| r.mode == Mode::Cells).count();
        let entered = p.switches > self.policy_switches;
        self.policy_switches = p.switches;
        let fl = self.host.floor();
        let (mut above, mut all) = (0u64, 0u64);
        for (l, lv) in self.host.levels.iter().enumerate() {
          let d = lv.stats.since(before.get(l).unwrap_or(&LevelStats::default()));
          all += d.requests;
          if l > fl {
            above += d.requests;
          }
        }
        let share = if all == 0 { 0.0 } else { above as f64 / all as f64 };
        if self.sched.step.update(cells, entered, share) {
          self.policy = make_policy(&self.config, &self.sched, self.host.a);
          self.policy_switches = 0;
        }
      }
    }
    let cu = bbox_cells * gens as f64;
    self.account(EngineKind::Host, gens, cu, wall);
    if self.config.host_step_log2.is_none() && !with_policy && !recording {
      // within a time budget the step shrinks to fit it; a bulk run only lengthens it, since a
      // longer HashLife step costs less per generation
      let target = self.config.epoch_target.as_secs_f64();
      let floor = if self.bulk { self.sched.host_step_log2 } else { 0 };
      self.sched.adapt_host_step(wall.as_secs_f64(), target, floor);
    }
    if self.sched.racer.current == Some(Regime::HostRecursion) && !recording {
      self.sched.racer.report(Regime::HostRecursion, gens as f64 / wall.as_secs_f64().max(1e-9));
    }
    self.after_host_step();
    // counters of the epoch
    let levels: Vec<LevelCounters> = self
      .host
      .levels
      .iter()
      .enumerate()
      .skip(self.host.a + 1)
      .filter_map(|(l, lv)| {
        let d = lv.stats.since(before.get(l).unwrap_or(&LevelStats::default()));
        (d.requests > 0 || d.inserts > 0).then(|| LevelCounters {
          level: l as u32,
          side: crate::inspect::side_of(l as u32),
          windows: d.windows,
          distinct: d.requests,
          misses: d.misses,
          inserts: d.inserts,
          entries: lv.nodes.len() as u64,
          waves: d.waves,
        })
      })
      .collect();
    let a = self.host.a;
    let engines = vec![EngineUse {
      engine: EngineKind::Host,
      kernel: format!("host {}", leaf_name(&self.rule)),
      tile: (1 << a, 1 << a),
      k: 1 << (a - 1),
      generations: gens,
      cell_updates: cu,
      micros: wall.as_secs_f64() * 1e6,
    }];
    let _ = tiles_before;
    let s = self.sample(Regime::HostRecursion, gens, engines, levels, wall);
    hub.publish(s);
    hub.serve(self);
    (gens, EngineKind::Host, cu, wall)
  }

  /// Bookkeeping after a host step: cycle detection and reclaiming.
  fn after_host_step(&mut self) {
    if self.config.detect_cycles {
      let parity = if self.rule.alternates() { self.generation & 1 } else { 0 };
      let key = (self.root.id as u64) << 9 | (self.root.level as u64) << 1 | parity;
      let (g, x, y) = (self.generation, self.root.x, self.root.y);
      self.sched.cycles.record(key, g, x, y);
    }
    self.memory_check(false);
  }

  /// The bytes the host's memo may grow to before it is reclaimed (`scheduling.md`, section 6):
  /// the limit less the place of a rebuild's copy, which is what the last reclaim kept (an
  /// eighth of the limit before the first), half the limit at the most. A universe given 8 GB
  /// thus uses 7 GB of them before its first reclaim, and all but what it has to keep after.
  fn reclaim_mark(&self) -> u64 {
    race::room_of(self.config.host_memory_limit, self.held_after_reclaim, self.config.tuning.memory.least_room)
  }

  /// After a stride: past the limit the memo is reclaimed at once, whoever waits (`sync`: the
  /// quadtree is brought up to date first); in a run within a time budget a reclaim in parts begins
  /// at the mark ([`Core::reclaim_mark`]) and goes on in the time between strides.
  fn memory_check(&mut self, sync: bool) {
    let used = self.host.memory_bytes();
    if used > self.config.host_memory_limit {
      if sync {
        self.sync_host();
      }
      self.reclaim();
    } else if self.slicing && self.reclaim_job.is_none() && used > self.reclaim_mark() {
      self.begin_reclaim(true);
    }
  }

  /// A reclaim in parts begins: what it keeps is marked within the turns it gets.
  fn begin_reclaim(&mut self, keep_results: bool) {
    // (the recursion's engine is out on a chase: a stand-in holds its place, and the kept states
    // went with it)
    if self.host_out() {
      return;
    }
    self.anchor_to_root();
    let roots = reclaim_roots(&self.root, &self.marks);
    let job = cpu::reclaim::Job::new(&self.host, &roots, keep_results, false).budget(race::keep_most(self.config.host_memory_limit, self.config.tuning.memory.least_room));
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Reclaim, format!("reclaim in parts begins (results {}): {} bytes held, {} nodes", if keep_results { "kept" } else { "dropped" }, self.host.memory_bytes(), self.host.total_nodes()));
    }
    self.reclaim_job = Some(ReclaimJob { job, keep_results, began: Instant::now(), spent: Duration::ZERO, turns: 0 });
  }

  /// A turn of the reclaim in parts, if there is one: it goes on for `slice`, and when it is done
  /// the nodes are renumbered as by [`Core::reclaim`]. `true` if a turn was given (the recursion
  /// does not run meanwhile: it would change the nodes the job has marked). A job whose
  /// universe changed since its first turn is given up.
  fn reclaim_turn(&mut self, slice: Duration) -> bool {
    if self.host_out() {
      return false;
    }
    let Some(rj) = self.reclaim_job.as_mut() else { return false };
    let roots = reclaim_roots(&self.root, &self.marks);
    if rj.job.stale(&self.host, &roots) {
      if tracing() {
        crate::trace::line(crate::trace::TraceKind::Reclaim, "reclaim in parts given up: the universe changed".to_string());
      }
      self.reclaim_job = None;
      return false;
    }
    let t = Instant::now();
    let done = rj.job.run(&mut self.host, Some(t + slice));
    rj.spent += t.elapsed();
    crate::trace::part(crate::trace::Part::Reclaim, t.elapsed());
    rj.turns += 1;
    let Some((map, stats)) = done else { return true };
    let rj = self.reclaim_job.take().unwrap();
    self.root.id = map.node(self.root.level, self.root.id);
    for m in self.marks.iter_mut().flatten() {
      m.root.id = map.node(m.root.level, m.root.id);
    }
    let map_bytes = map.bytes();
    reclaim::drop_later(map, map_bytes);
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Reclaim, format!("reclaim in parts done (results {}): {} turns, {:.3} ms of them in {:.3} ms, nodes {} -> {}, tiles {} -> {}", if rj.keep_results { "kept" } else { "dropped" }, rj.turns, rj.spent.as_secs_f64() * 1e3, rj.began.elapsed().as_secs_f64() * 1e3, stats.nodes_before, stats.nodes_after, stats.tiles_before, stats.tiles_after));
    }
    self.renumbered();
    if rj.keep_results && race::crowded(self.config.host_memory_limit, self.host.memory_bytes(), self.config.tuning.memory.least_room) {
      // results kept too much alive: a pass that drops them as well
      self.begin_reclaim(false);
    } else {
      self.held_after_reclaim = self.host.memory_bytes();
      self.reclaims += 1;
      self.reclaims_in_parts += 1;
    }
    true
  }

  /// Drop the host's unreachable nodes.
  pub(crate) fn reclaim(&mut self) {
    self.reclaim_job = None;
    self.anchor_to_root();
    let most = race::keep_most(self.config.host_memory_limit, self.config.tuning.memory.least_room);
    reclaim_keeping(&mut self.host, &mut [&mut self.root], &mut self.marks, true, most);
    if race::crowded(self.config.host_memory_limit, self.host.memory_bytes(), self.config.tuning.memory.least_room) {
      // results kept too much alive: drop them as well
      reclaim_keeping(&mut self.host, &mut [&mut self.root], &mut self.marks, false, u64::MAX);
    }
    self.held_after_reclaim = self.host.memory_bytes();
    self.reclaims += 1;
    self.renumbered();
  }

  /// The host's state kept for a lost GPU ([`Core::note_host`]) moves up to the root where the
  /// root holds the state, so that a reclaim keeps no older one.
  fn anchor_to_root(&mut self) {
    #[cfg(feature = "gpu")]
    let gpu_holds = self.gpu.as_ref().is_some_and(|g| g.holds_state());
    #[cfg(not(feature = "gpu"))]
    let gpu_holds = false;
    if !self.tiles_ahead && !gpu_holds {
      self.note_host();
    }
  }

  /// After a run of the recursion ([`host_run`]) that began at `start` when the engine had
  /// reclaimed `epoch` times: where a step reclaimed since, the nodes were renumbered, `start`
  /// with them, and the universe's root is read back from it (the caller then sets the root the
  /// run reached, if it takes it).
  fn host_renumbered(&mut self, start: Root, epoch: &mut u64) {
    let now = self.host.reclaim_epoch();
    if now != *epoch {
      *epoch = now;
      self.root = start;
      self.reclaims += 1;
      self.held_after_reclaim = self.host.memory_bytes();
      self.renumbered();
    }
  }

  /// The host's nodes were renumbered by a reclaim.
  fn renumbered(&mut self) {
    // IDs were renumbered: what was remembered by ID is forgotten
    self.tiles_at = None;
    self.census = (NONE, 0, false, 0);
    self.bbox_cache = (NONE, 0, 0, 0.0);
    if let Some(p) = self.policy.as_mut() {
      p.forget_nodes();
    }
    self.sched.cycles.reset();
    self.trace = None;
    self.rehearsed = None;
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut() {
      g.host_reclaimed();
    }
  }

  /// A race is over: it joins the last ones, under the next number, and is counted held or not
  /// held as it says ([`crate::query::Races`]: the count and the records come from one place).
  pub(crate) fn race_record(&mut self, mut r: crate::query::RaceRecord) {
    if r.held {
      self.races.held += 1;
    } else {
      self.races.not_held += 1;
    }
    self.race_seq += 1;
    r.seq = self.race_seq;
    if self.race_log.len() == RACE_RECORDS {
      self.race_log.pop_front();
    }
    self.race_log.push_back(r);
  }

  pub(crate) fn account(&mut self, e: EngineKind, gens: u64, cu: f64, wall: Duration) {
    self.last_engine = Some(e);
    self.epoch += 1;
    match self.totals.iter_mut().find(|x| x.0 == e) {
      Some(x) => {
        // (saturating: a universe run to the end of the count and back again counts past 2^64)
        x.1.generations = x.1.generations.saturating_add(gens);
        x.1.cell_updates += cu;
        x.1.wall += wall;
      }
      None => self.totals.push((e, EngineTime { generations: gens, cell_updates: cu, wall })),
    }
  }

  fn publish_simple(&mut self, hub: &Hub, regime: Regime, gens: u64, e: EngineKind, cu: f64, wall: Duration) {
    let engines = vec![EngineUse { engine: e, kernel: e.name().into(), tile: (1, 1), k: 1, generations: gens, cell_updates: cu, micros: wall.as_secs_f64() * 1e6 }];
    hub.publish(self.sample(regime, gens, engines, Vec::new(), wall));
  }

  /// What the engines did in the universe's life, each by its own counters. An engine that is out
  /// on a race's thread counts as it was when it left, and its work there is added when it comes
  /// back; an engine made anew (the GPU's, attached again) counts from zero.
  pub fn work(&mut self) -> Work {
    // each engine's counters as they are now, where it is home (an engine out on a race's thread
    // is counted when it comes back; the recursion's stand-in is not counted at all)
    let mut now: [Option<u64>; 9] = [None; 9];
    #[cfg(target_arch = "x86_64")]
    if let Some(t) = &self.tiles {
      (now[0], now[1], now[2], now[8]) = (Some(t.gens), Some(t.tile_gens), Some(t.strip_gens), Some(t.changed_strip_gens));
    }
    if let Some(e) = &self.sparse {
      (now[3], now[4]) = (Some(e.gens), Some(e.events));
    }
    if !self.host_out() {
      now[5] = Some(self.host.nodes_made());
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = &self.gpu {
      (now[6], now[7]) = (Some(g.dispatches), Some(g.tiles_stepped));
    }
    for (i, v) in now.into_iter().enumerate() {
      let Some(v) = v else { continue };
      // (a count below the last one is of an engine made since: it counts from zero)
      let last = self.work_raw[i];
      self.work_total[i] += if v >= last { v - last } else { v };
      self.work_raw[i] = v;
    }
    let [tg, tiles, strips, eg, events, nodes, dispatches, gpu_tiles, strips_changed] = self.work_total;
    Work { generations: tg + eg, tiles, strips, strips_changed, events, nodes, dispatches, gpu_tiles }
  }

  /// The events' grid ([`Universe::events_grid`]).
  pub(crate) fn events_grid(&self) -> Option<Rect> {
    self.sparse.as_ref().filter(|e| e.area() > 0).map(|e| {
      let (x0, y0, w, h, _) = e.grid();
      Rect::new(x0, y0, w as u64, h as u64)
    })
  }

  pub(crate) fn sample(&mut self, regime: Regime, gens: u64, engines: Vec<EngineUse>, levels: Vec<LevelCounters>, wall: Duration) -> Sample {
    let work = self.work();
    let events_grid = self.events_grid();
    Sample {
      work,
      link: crate::link_bytes(),
      events_grid,
      epoch: self.epoch,
      generation: self.generation,
      generations: gens,
      step: self.sched.step.step() as u32,
      region_side: 1 << self.sched.step.region_log2(),
      regime,
      engines,
      levels,
      depth: Depth {
        active_cells: self.active as u64,
        a1: self.sched.thresholds.a1,
        a2: self.sched.thresholds.a2,
        floor: 2 << self.host.floor().saturating_sub(1),
        dispatch_us: self.sched.rates.dispatch_s * 1e6,
        raced: self.sched.racer.rates(),
      },
      overflows: self.overflows as u32,
      memory: self.memory(),
      population: self.sample_population(),
      micros: wall.as_secs_f64() * 1e6,
    }
  }

  /// The population a sample carries. Counted for every step; in a run of strides, which
  /// publishes a sample per stride, counted four times a second at most where a count costs the
  /// state's size or a trip to the GPU (plain cells, the GPU's grid), and the last count else.
  fn sample_population(&self) -> u128 {
    #[allow(unused_mut)]
    let mut costly = self.tiles_ahead;
    #[cfg(feature = "gpu")]
    {
      costly |= self.gpu.as_ref().is_some_and(|g| g.holds_state());
    }
    if !(self.striding && costly) {
      return self.population();
    }
    let mut last = self.sample_pop.lock().unwrap();
    if last.1.is_none_or(|t| t.elapsed() >= Duration::from_millis(250)) {
      *last = (self.population(), Some(Instant::now()));
    }
    last.0
  }

  fn memory(&self) -> Memory {
    #[allow(unused_mut)]
    let mut m = Memory { host: self.host.memory_bytes(), ..Default::default() };
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      let gm = g.memory();
      m.grids = gm.grids;
      m.tables = gm.tables;
      m.tile_store = gm.tile_store;
      m.atlas = gm.atlas;
    }
    m
  }

  // ---- queries --------------------------------------------------------------------------------

  pub(crate) fn population(&self) -> u128 {
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      return match (&self.tiles, &self.sparse) {
        (Some(t), _) => t.population(),
        (None, Some(e)) => e.population(),
        (None, None) => 0,
      } as u128;
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if g.holds_state() {
        return g.population() as u128;
      }
    }
    self.host.population_exact(self.root.level, self.root.id)
  }

  pub(crate) fn bounding_box(&self) -> Option<Rect> {
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      let b = match (&self.tiles, &self.sparse) {
        (Some(t), _) => t.bbox(),
        (None, Some(e)) => e.bbox(),
        (None, None) => None,
      };
      return b.map(|(x0, y0, x1, y1)| Rect::from_corners(x0, y0, x1, y1));
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if g.holds_state() {
        return g.bounding_box();
      }
    }
    let r = self.root;
    self.host.bbox(r.id, r.level, r.x, r.y).map(|(x0, y0, x1, y1)| Rect::from_corners(x0, y0, x1, y1))
  }

  pub(crate) fn read_region(&self, rect: Rect, out: &mut [u8]) {
    let n = (rect.w * rect.h) as usize;
    out[..n].fill(0);
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      match (&self.tiles, &self.sparse) {
        (Some(t), _) => t.read_rect(rect.x, rect.y, rect.w as usize, rect.h as usize, out),
        (None, Some(e)) => e.read_rect(rect.x, rect.y, rect.w as usize, rect.h as usize, out),
        (None, None) => {}
      }
      return;
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if g.holds_state() {
        g.read_region(rect, out);
        return;
      }
    }
    let r = self.root;
    self.host.read_rect(r.id, r.level, r.x, r.y, rect.x, rect.y, rect.w as usize, rect.h as usize, out);
  }

  /// [`Universe::read_later`]: from the GPU's queue where a dense grid there holds the state, else
  /// read at once ([`Core::read_region`]).
  pub(crate) fn read_later(&self, rect: Rect) -> Pending {
    #[cfg(feature = "gpu")]
    if !self.tiles_ahead {
      if let Some(g) = self.gpu.as_ref().filter(|g| g.holds_state()) {
        if let Some(p) = g.read_region_later(rect) {
          return Pending::Gpu(Box::new((g.context().clone(), p)));
        }
      }
    }
    let mut out = vec![0u8; (rect.w * rect.h) as usize];
    self.read_region(rect, &mut out);
    Pending::Ready(out)
  }

  /// Live cells per block of `2^level` cells a side ([`Universe::coverage`]).
  pub(crate) fn coverage(&mut self, bx0: i64, by0: i64, level: u32, nx: usize, ny: usize, out: &mut [u32]) {
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      match (self.tiles.as_mut(), self.sparse.as_ref()) {
        (Some(t), _) => t.coverage(bx0, by0, level, nx, ny, out),
        (None, Some(e)) => e.coverage(bx0, by0, level, nx, ny, out),
        (None, None) => out[..nx * ny].fill(0),
      }
      return;
    }
    let r = self.whole_state();
    self.host.coverage(r.id, r.level, r.x, r.y, bx0, by0, level as usize, nx, ny, out);
  }

  /// The whole state as a root of the host's quadtree, for a read of all of it: a copy of the
  /// GPU's grid where the GPU holds the state, which it goes on holding (a run held on it stays
  /// there), else the quadtree brought up to date.
  fn whole_state(&mut self) -> Root {
    // (the recursion's engine comes home first, as for a sync: the copy is made in it)
    if self.host_out() {
      self.race_home();
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut().filter(|g| g.holds_state()) {
      match g.copy_to_host(&mut self.host, self.config.align_log2 as usize) {
        Ok(r) => return self.normalise(r),
        Err(e) => {
          self.gpu_failed(&e);
        }
      }
    }
    self.sync_host();
    self.root
  }

  /// [`Universe::blend_begin`]: from the cells of `rect` now, where plain cells hold the state.
  pub(crate) fn blend_begin(&mut self, rect: Rect) {
    self.blend_end();
    self.blend = Some((rect, self.generation, false));
    if self.blend_slot().is_none() {
      // the recursion or the GPU holds the state: counted from a take where plain cells hold it
      return;
    }
    let mut cells = vec![0u8; rect.area() as usize];
    self.read_region(rect, &mut cells);
    let rec = Box::new(crate::blend::Recording::new(rect, self.generation, cells));
    if let Some(slot) = self.blend_slot() {
      *slot = Some(rec);
    }
  }

  /// [`Universe::blend_take`].
  pub(crate) fn blend_take(&mut self, palette: Option<&[[f32; 3]]>) -> std::result::Result<crate::blend::Blend, crate::blend::NoBlend> {
    use crate::blend::NoBlend;
    let Some((rect, from, edited)) = self.blend else { return Err(NoBlend::Still) };
    let generation = self.generation;
    let rec = self.blend_slot().and_then(|s| s.take());
    if edited {
      self.blend_begin(rect);
      return Err(NoBlend::Edited);
    }
    let pal = match palette {
      Some(p) => crate::blocks::Palette::new(p),
      None => crate::blocks::Palette::new(&self.rule.palette().iter().map(|c| c.map(srgb_to_linear)).collect::<Vec<_>>()),
    };
    let result = match rec {
      // too many generations or changes to note
      Some(r) if r.broken.is_some() => Err(r.broken.expect("a reason")),
      // every generation since was noted where it was stepped
      Some(r) if r.start_generation + r.gens as u64 == generation => {
        let (result, next) = r.take(self.rule.states(), &pal);
        if let (Some(next), Some(slot)) = (next, self.blend_slot()) {
          *slot = Some(Box::new(next));
          self.blend = Some((rect, generation, false));
          return result;
        }
        result
      }
      _ if generation == from => Err(NoBlend::Still),
      _ => Err(NoBlend::Leapt),
    };
    self.blend_begin(rect);
    result
  }

  /// The state changed otherwise than by a generation: the counting starts again at the next take.
  fn blend_edited(&mut self) {
    if let Some(b) = self.blend.as_mut() {
      b.2 = true;
    }
    if let Some(slot) = self.blend_slot() {
      *slot = None;
    }
  }

  /// [`Universe::blend_end`].
  pub(crate) fn blend_end(&mut self) {
    self.blend = None;
    #[cfg(target_arch = "x86_64")]
    if let Some(t) = self.tiles.as_mut() {
      t.blend = None;
    }
    if let Some(e) = self.sparse.as_mut() {
      e.blend = None;
    }
  }

  /// Where the recording of generations goes: the plain cells that hold the state.
  fn blend_slot(&mut self) -> Option<&mut Option<Box<crate::blend::Recording>>> {
    if !self.tiles_ahead {
      return None;
    }
    #[cfg(target_arch = "x86_64")]
    if let Some(t) = self.tiles.as_mut() {
      return Some(&mut t.blend);
    }
    self.sparse.as_mut().map(|e| &mut e.blend)
  }

  /// [`Universe::colours`].
  #[allow(clippy::too_many_arguments)]
  pub(crate) fn colours(&mut self, bx0: i64, by0: i64, level: u32, nx: usize, ny: usize, pal: &crate::blocks::Palette, live: &mut [u32], mean: &mut [u32]) {
    let mut scratch = std::mem::take(&mut self.blocks);
    let mut out = crate::blocks::Sums::new(nx, ny, live, &mut scratch);
    let mut done = false;
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      match (self.tiles.as_mut(), self.sparse.as_ref()) {
        (Some(t), _) => t.colours(bx0, by0, level, ny, pal, &mut out),
        (None, Some(e)) => e.colours(bx0, by0, level, ny, pal, &mut out),
        (None, None) => {}
      }
      done = true;
    }
    if !done {
      let r = self.whole_state();
      self.host.colours(r.id, r.level, r.x, r.y, bx0, by0, level as usize, ny, pal, &mut out);
    }
    out.finish(mean);
    self.blocks = scratch;
  }

  /// [`Universe::device_blocks`].
  #[cfg(feature = "gpu")]
  pub(crate) fn device_blocks(&mut self, blocks: crate::gpu::frames::Blocks, store: &mut crate::gpu::frames::FrameStore, palette: Option<&[[f32; 3]]>) -> Option<crate::gpu::frames::GpuFrame> {
    if store.ctx().is_lost() || blocks.level == 0 || blocks.level > crate::gpu::frames::MAX_BLOCK_LEVEL {
      return None;
    }
    let g = self.gpu.as_ref().filter(|g| g.holds_state())?;
    if !g.ctx.same(store.ctx()) {
      return None;
    }
    let view = g.view().filter(|v| matches!(v, crate::gpu::GpuView::Cells { .. }))?;
    let holder = self.last_engine.filter(|e| e.on_gpu()).unwrap_or(EngineKind::GpuSharedTile);
    store.engine_blocks(self.generation, holder, blocks, &view, palette).ok()
  }

  /// [`Universe::device_frame`].
  #[cfg(feature = "gpu")]
  pub(crate) fn device_frame(&mut self, rect: Rect, store: &mut crate::gpu::frames::FrameStore) -> Option<crate::gpu::frames::GpuFrame> {
    use crate::gpu::frames::{TileKey, TILE};
    if rect.is_empty() || store.ctx().is_lost() {
      return None;
    }
    let generation = self.generation;
    if let Some(g) = self.gpu.as_ref().filter(|g| g.holds_state()) {
      // (wgpu's handles compare by ID, which two instances may share: a context of the same
      // device is the same context or a clone of it)
      if !g.ctx.same(store.ctx()) {
        return None;
      }
      let holder = self.last_engine.filter(|e| e.on_gpu()).unwrap_or(EngineKind::GpuSharedTile);
      let view = g.view()?;
      return store.engine_frame(generation, holder, rect, &view).ok();
    }
    let planes = self.rule.planes();
    // the tiles of 64x64 cells over the view, from a corner on the holder's lattice
    let lattice = |x: i64, y: i64| ((rect.x - x).div_euclid(TILE) * TILE + x, (rect.y - y).div_euclid(TILE) * TILE + y);
    let grid = |o: (i64, i64)| (((rect.x1() - o.0) as u64).div_ceil(TILE as u64) as usize, ((rect.y1() - o.1) as u64).div_ceil(TILE as u64) as usize);
    #[cfg(target_arch = "x86_64")]
    if self.tiles_ahead {
      if let Some(t) = self.tiles.as_ref() {
        let o = lattice(0, 0);
        let (nx, ny) = grid(o);
        let at: Vec<Option<u32>> = (0..nx * ny).map(|i| t.find((o.0 / TILE) as i32 + (i % nx) as i32, (o.1 / TILE) as i32 + (i / nx) as i32)).collect();
        let keys: Vec<TileKey> = at.iter().map(|a| match a {
          Some(i) if t.tile_population_counted(*i) != Some(0) => TileKey::Tile(t.version(*i)),
          _ => TileKey::Empty,
        }).collect();
        return store.host_frame(generation, EngineKind::HostCells, rect, planes, o, nx, ny, &keys, &mut |i, rows| rows.copy_from_slice(t.current_rows(at[i].expect("a tile")))).ok();
      }
    }
    if self.tiles_ahead {
      let e = self.sparse.as_ref()?;
      let o = lattice(0, 0);
      let (nx, ny) = grid(o);
      let (bx0, by0) = (o.0 / TILE, o.1 / TILE);
      let keys: Vec<TileKey> = (0..nx * ny).map(|i| {
        let (bx, by) = (bx0 + (i % nx) as i64, by0 + (i / nx) as i64);
        e.block_version(bx, by).map_or(TileKey::Empty, |v| TileKey::Block(bx, by, v))
      }).collect();
      return store.host_frame(generation, EngineKind::HostCells, rect, planes, o, nx, ny, &keys, &mut |i, rows| e.block_rows(bx0 + (i % nx) as i64, by0 + (i / nx) as i64, planes as usize, rows)).ok();
    }
    // the quadtree: its nodes of 64x64 cells on the root's lattice
    if self.host_out() || self.host.a > 6 {
      return None;
    }
    // (a root below 64 cells a side is looked at as the corner of one)
    let mut r = self.root;
    while r.level < 6 {
      let z = self.host.empty(r.level);
      r = Root { id: self.host.intern(r.level + 1, [r.id, z, z, z]), level: r.level + 1, x: r.x, y: r.y };
    }
    store.node_epoch(self.host.reclaim_epoch());
    let o = lattice(r.x, r.y);
    let (nx, ny) = grid(o);
    // the smallest node that holds the whole grid of tiles, found once: each tile is looked for
    // from there, not from the root (a universe whose gliders flew far has its root tens of levels
    // above the view)
    let (gx0, gy0) = (o.0, o.1);
    let (gx1, gy1) = (o.0 + nx as i64 * TILE - 1, o.1 + ny as i64 * TILE - 1);
    let (mut aid, mut al, mut ax, mut ay) = (r.id, r.level, r.x, r.y);
    while al > 6 {
      let half = 1i64 << (al - 1);
      let inside = gx0 >= ax && gy0 >= ay && gx1 < ax + 2 * half && gy1 < ay + 2 * half;
      let (qx, qy) = (gx0 - ax >= half, gy0 - ay >= half);
      if !inside || qx != (gx1 - ax >= half) || qy != (gy1 - ay >= half) {
        break;
      }
      aid = self.host.ch(al, aid)[qy as usize * 2 + qx as usize];
      al -= 1;
      ax += if qx { half } else { 0 };
      ay += if qy { half } else { 0 };
    }
    let side = 1i64 << al;
    let node6 = |x: i64, y: i64| -> Option<u32> {
      let (mut dx, mut dy) = (x - ax, y - ay);
      if dx < 0 || dy < 0 || dx >= side || dy >= side {
        return None;
      }
      let mut id = aid;
      for l in (7..=al).rev() {
        let half = 1i64 << (l - 1);
        let quad = (dy >= half) as usize * 2 + (dx >= half) as usize;
        id = self.host.ch(l, id)[quad];
        (dx, dy) = (dx & (half - 1), dy & (half - 1));
      }
      (!self.host.is_empty(6, id)).then_some(id)
    };
    let ids: Vec<Option<u32>> = (0..nx * ny).map(|i| node6(o.0 + (i % nx) as i64 * TILE, o.1 + (i / nx) as i64 * TILE)).collect();
    let keys: Vec<TileKey> = ids.iter().map(|id| id.map_or(TileKey::Empty, TileKey::Node)).collect();
    let host = &self.host;
    store.host_frame(generation, EngineKind::Host, rect, planes, o, nx, ny, &keys, &mut |i, rows| host.node_rows(ids[i].expect("a node"), rows)).ok()
  }

  pub(crate) fn tile_summary(&self, rect: Rect, level: u32, out: &mut [TileSummary]) {
    let (tx0, ty0, nx, ny) = rect.tiles(level);
    let palette = self.rule.palette().to_vec();
    let s = 1i64 << level;
    let view = self.host_view();
    let (e, r) = (view.engine(), view.root());
    let mut memo: rustc_hash::FxHashMap<(usize, u32), (u128, [u128; 3])> = Default::default();
    let dead = palette.first().copied().unwrap_or([0, 0, 0]);
    // (in u128: a tile of side 2^62 has 2^124 cells)
    let cells = 1u128 << (2 * level);
    for j in 0..ny {
      for i in 0..nx {
        let (x, y) = ((tx0 + i as i64) * s, (ty0 + j as i64) * s);
        let (pop, sum) = sum_rect(e, r, x, y, s, &palette, &mut memo);
        let mut color = [0u8; 3];
        for ch in 0..3 {
          let total = sum[ch] + (cells - pop) * dead[ch] as u128;
          color[ch] = ((total + cells / 2) / cells) as u8;
        }
        out[j * nx + i] = TileSummary { population: pop, color };
      }
    }
  }

  pub(crate) fn fingerprint(&self) -> Fingerprint {
    let view = self.host_view();
    let r = view.root();
    view.engine().fingerprint(r.id, r.level)
  }

  pub(crate) fn stats(&self) -> Stats {
    let levels: Vec<(u32, u64, u64)> = self.host.levels.iter().enumerate().skip(self.host.a + 1).filter(|(_, l)| l.stats.requests > 0).map(|(l, lv)| (l as u32, lv.stats.requests, lv.stats.misses)).collect();
    #[allow(unused_mut)]
    let mut s = Stats {
      generation: self.generation,
      population: self.population(),
      engine: self.last_engine,
      engines: self.totals.clone(),
      levels,
      host_nodes: self.host.total_nodes() as u64,
      host_tiles: self.host.num_tiles() as u64,
      gpu_entries: 0,
      memory: self.memory(),
      overflows: self.overflows,
      reclaims: self.reclaims,
      reclaims_in_parts: self.reclaims_in_parts,
      step: 1 << self.host.step_log2(),
      base_tile: 1 << self.host.a,
      cycle: self.sched.cycles.found,
      gpu_error: self.gpu_error.clone(),
    };
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      s.gpu_entries = g.entries();
      s.overflows += g.overflows();
    }
    s
  }

  // ---- maps for the inspector ---------------------------------------------------------------

  /// IDs of the level-`level` nodes covering `rect` on the absolute lattice (`NONE` outside the
  /// universe's root).
  pub(crate) fn ids(&self, rect: Rect, level: u32) -> Vec<TileId> {
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if g.holds_state() {
        if let Some(v) = g.ids(rect, level) {
          return v;
        }
      }
    }
    if !crate::query::tiles_fit(&rect, level) {
      return Vec::new();
    }
    let (tx0, ty0, nx, ny) = rect.tiles(level);
    let mut out = vec![NONE; nx * ny];
    let l = level as usize;
    if l < self.host.a || l > self.root.level {
      return out;
    }
    let s = 1i64 << level;
    for j in 0..ny {
      for i in 0..nx {
        let (x, y) = ((tx0 + i as i64) * s, (ty0 + j as i64) * s);
        out[j * nx + i] = self.node_at(x, y, l).unwrap_or(NONE);
      }
    }
    out
  }

  /// The level-`l` node with its corner at absolute `(x, y)`, if it is on the root's lattice.
  fn node_at(&self, x: i64, y: i64, l: usize) -> Option<u32> {
    let r = self.root;
    let side = 1i64 << r.level;
    let (dx, dy) = (x - r.x, y - r.y);
    if dx < 0 || dy < 0 || dx >= side || dy >= side || dx % (1 << l) != 0 || dy % (1 << l) != 0 {
      return None;
    }
    let (mut id, mut lv) = (r.id, r.level);
    let (mut px, mut py) = (dx as u64, dy as u64);
    while lv > l {
      let h = 1u64 << (lv - 1);
      let q = (px >= h) as usize | ((py >= h) as usize) << 1;
      id = self.host.ch(lv, id)[q];
      px &= h - 1;
      py &= h - 1;
      lv -= 1;
    }
    Some(id)
  }

  pub(crate) fn tile(&self, level: u32, id: TileId) -> Option<Tile> {
    #[cfg(feature = "gpu")]
    if let Some(t) = self.gpu.as_ref().and_then(|g| g.tile(level, id)) {
      return t;
    }
    let l = level as usize;
    if l == self.host.a {
      return ((id as usize) < self.host.num_tiles()).then(|| Tile::Cells { side: 1 << level, cells: self.host.tile_cells(id) });
    }
    let lv = self.host.levels.get(l)?;
    let ch = lv.nodes.get(id as usize)?.ch;
    Some(Tile::Node { level, children: ch, population: self.host.population_exact(l, id) })
  }

  /// Per tile of the sweep level touched by `rect`: whether the window of the 2×2 tiles that ends
  /// at it (the harness's phase-A key) is memoized.
  pub(crate) fn outcomes(&self, rect: Rect) -> Vec<inspect::Outcome> {
    self.outcome_tiles(rect).1
  }

  /// [`Core::outcomes`], and the level of their tiles (the GPU's grid's where it holds the state).
  pub(crate) fn outcome_tiles(&self, rect: Rect) -> (u32, Vec<inspect::Outcome>) {
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if let Some(v) = g.outcomes(rect) {
        return v;
      }
    }
    let lt = self.sched.sweep.lt as usize;
    if !crate::query::tiles_fit(&rect, lt as u32) {
      return (lt as u32, Vec::new());
    }
    let (tx0, ty0, nx, ny) = rect.tiles(lt as u32);
    let s = 1i64 << lt;
    let z = self.host.empty_ids().get(lt).copied().unwrap_or(NONE);
    let mut out = Vec::with_capacity(nx * ny);
    for j in 0..ny {
      for i in 0..nx {
        let (x, y) = ((tx0 + i as i64) * s, (ty0 + j as i64) * s);
        let at = |dx: i64, dy: i64| self.node_at(x + dx * s, y + dy * s, lt).unwrap_or(z);
        let key = [at(-1, -1), at(0, -1), at(-1, 0), at(0, 0)];
        out.push(if key.iter().all(|&k| k == z) {
          inspect::Outcome::Empty
        } else {
          match self.host.find(lt + 1, key) {
            Some(n) if self.host.result(lt + 1, n) != NONE => inspect::Outcome::Hit,
            _ => inspect::Outcome::Miss,
          }
        });
      }
    }
    (lt as u32, out)
  }

  pub(crate) fn regions(&self, rect: Rect) -> Vec<RegionInfo> {
    let rl = self.sched.step.region_log2();
    match self.policy.as_ref() {
      Some(p) => p
        .regions_in(rect.x, rect.y, rect.x1(), rect.y1())
        .into_iter()
        .map(|r| RegionInfo {
          x: r.x,
          y: r.y,
          side: 1 << p.rl,
          engine: match r.mode {
            Mode::Floor(f) => RegionEngine::Floor(2 << f),
            Mode::Cells => RegionEngine::Cells,
          },
          steps: r.steps,
          price_floor_ns: r.price_floor_ns,
          price_cells_ns: r.price_cells_ns,
          charged_ns: r.charged_ns,
          switches: r.switches,
        })
        .collect(),
      None => {
        let mut cells = Vec::new();
        let mut host_regions = Vec::new();
        let r = self.root;
        // the uniform floor: every region with content, at the floor
        let l = rl as usize;
        if l <= r.level {
          let mut e_cells = Vec::new();
          collect_nonempty(&self.host, r.id, r.level, r.x, r.y, l, &mut e_cells);
          cells = e_cells;
        }
        for (x, y) in cells {
          if Rect::new(x, y, 1 << rl, 1 << rl).intersect(&rect).is_empty() {
            continue;
          }
          host_regions.push(RegionInfo {
            x,
            y,
            side: 1 << rl,
            engine: RegionEngine::Floor(2 << self.host.a),
            steps: [0, 0],
            price_floor_ns: 0.0,
            price_cells_ns: 0.0,
            charged_ns: 0.0,
            switches: 0,
          });
        }
        host_regions
      }
    }
  }

  /// The host's table of `level`, where the level has one.
  fn table_of(&self, level: u32) -> Option<&cpu::Level> {
    self.host.levels.get(level as usize).filter(|lv| lv.num_slots() > 0)
  }

  pub(crate) fn memo_stats(&self, level: u32) -> MemoStats {
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if let Some(m) = g.memo_stats(level) {
        return m;
      }
    }
    let Some(lv) = self.table_of(level) else {
      return MemoStats { level, ..Default::default() };
    };
    let (mut hist, mut probes) = (vec![0u64; 32], 0u64);
    for (_, d) in lv.slots_in(0..lv.num_slots()).flatten() {
      hist[(d as usize).min(31)] += 1;
      probes += d as u64 + 1;
    }
    let (entries, slots) = (lv.len() as u64, lv.num_slots() as u64);
    MemoStats { level, entries, slots, bytes: lv.memory_bytes(), load: entries as f64 / slots as f64, avg_probes: probes as f64 / entries.max(1) as f64, displacement: hist }
  }

  pub(crate) fn memo_map(&self, level: u32, slots: Range<u64>) -> Vec<Slot> {
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if let Some(m) = g.memo_map(level, slots.clone()) {
        return m;
      }
    }
    let Some(part) = self.memo_part(level, slots, Duration::MAX) else { return Vec::new() };
    let slot = |s: inspect::MemoSlot| match s.id {
      NONE => Slot { state: SlotState::Empty, key: [NONE; 4], value: NONE, displacement: 0 },
      id => Slot { state: SlotState::Committed, key: self.host.ch(level as usize, id), value: s.result, displacement: s.displacement },
    };
    part.part.into_iter().map(slot).collect()
  }

  /// [`Universe::memo_part`].
  pub(crate) fn memo_part(&self, level: u32, slots: Range<u64>, within: Duration) -> Option<inspect::MemoPart> {
    let t0 = Instant::now();
    let lv = self.table_of(level)?;
    let end = slots.end.min(lv.num_slots() as u64);
    let first = slots.start.min(end);
    let mut part = Vec::with_capacity((end - first).min(1 << 16) as usize);
    for s in lv.slots_in(first as usize..end as usize) {
      if part.len() & 1023 == 1023 && t0.elapsed() >= within {
        break;
      }
      part.push(match s {
        None => inspect::MemoSlot { id: NONE, result: NONE, displacement: 0 },
        Some((id, displacement)) => inspect::MemoSlot { id, result: self.host.node_result(level as usize, &lv.nodes[id as usize]), displacement },
      });
    }
    Some(inspect::MemoPart { level, generation: self.generation, epoch: self.host.reclaim_epoch(), slots: lv.num_slots() as u64, entries: lv.len() as u64, bytes: lv.memory_bytes(), first, part })
  }

  pub(crate) fn memo_lookup(&self, level: u32, key: [TileId; 4]) -> Option<MemoEntry> {
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref() {
      if let Some(m) = g.memo_lookup(level, key) {
        return m;
      }
    }
    let id = self.host.find(level as usize, key)?;
    let r = self.host.result(level as usize, id);
    Some(MemoEntry { level, key, id, result: (r != NONE).then_some(r), slot: id as u64 })
  }

  pub(crate) fn read_planes(&self, x: i64, y: i64) -> Planes {
    let x0 = x.div_euclid(32) * 32;
    let mut rows = vec![0u8; 34 * 3];
    let rect = Rect::new(x0 - 1, y - 1, 34, 3);
    self.read_region(rect, &mut rows);
    let planes = self.rule.planes() as usize;
    let cell = |dx: i64, dy: i64| rows[((dy + 1) * 34 + dx + 1) as usize];
    let mut words = vec![[0u32; 9]; planes];
    for (k, w) in words.iter_mut().enumerate() {
      for (p, pos) in crate::rule::Pos::ALL.iter().enumerate() {
        let (ox, oy) = pos.offset();
        let mut v = 0u32;
        for i in 0..32i64 {
          v |= (((cell(i + ox as i64, oy as i64) >> k) & 1) as u32) << i;
        }
        w[p] = v;
      }
    }
    Planes { x: x0, y, words, cells: (0..32).map(|i| cell(i, 0)).collect() }
  }

  /// What a level's own table says of it at once.
  fn level_table(&self, l: usize) -> LevelInfo {
    let mut info = LevelInfo { level: l as u32, side: 1u64 << l, ..Default::default() };
    info.empty = self.host.empty_ids().get(l).copied().filter(|&z| z != NONE);
    if l == self.host.a {
      info.entries = self.host.num_tiles() as u64;
    } else if let Some(lv) = self.host.levels.get(l) {
      info.entries = lv.len() as u64;
    }
    info
  }

  /// [`Universe::level_infos`]: the nodes level by level from the root down, each once with the
  /// places it lies at counted.
  pub(crate) fn level_infos(&self, within: Duration) -> Vec<LevelInfo> {
    const TURN: usize = 1024;
    let t0 = Instant::now();
    let late = || t0.elapsed() >= within;
    let (h, r) = (&self.host, self.root);
    let mut at: FxHashMap<u32, u64> = Default::default();
    if !self.is_empty() {
      at.insert(r.id, 1);
    }
    let mut going = true;
    let mut infos = Vec::with_capacity(r.level + 1 - h.a);
    for l in (h.a..=r.level).rev() {
      let mut info = self.level_table(l);
      if going && l > h.a {
        let mut results = 0u64;
        for nodes in h.levels[l].nodes.chunks(TURN * 64) {
          results += nodes.iter().filter(|n| h.node_result(l, n) != NONE).count() as u64;
          going &= !late();
          if !going {
            break;
          }
        }
        info.results = if going { results } else { 0 };
      }
      if going {
        info.nonempty = at.values().fold(0, |n, &m| n.saturating_add(m));
        info.distinct = at.len() as u64;
        info.counted = true;
      }
      infos.push(info);
      if going && l > h.a {
        let mut below: FxHashMap<u32, u64> = Default::default();
        for (i, (&id, &places)) in at.iter().enumerate() {
          if i % TURN == TURN - 1 && late() {
            going = false;
            break;
          }
          for c in h.ch(l, id) {
            if !h.is_empty(l - 1, c) {
              let n = below.entry(c).or_default();
              *n = n.saturating_add(places);
            }
          }
        }
        at = below;
      }
    }
    infos.reverse();
    infos
  }

  pub(crate) fn level_info(&self, level: u32) -> LevelInfo {
    let l = level as usize;
    let r = self.root;
    let mut info = self.level_table(l);
    if l < self.host.a || l > r.level {
      return info;
    }
    info.counted = true;
    info.nonempty = self.host.count_nonempty(r.id, r.level, l);
    let mut seen: FxHashSet<u32> = Default::default();
    distinct_at(&self.host, r.id, r.level, l, &mut seen, &mut FxHashSet::default());
    info.distinct = seen.len() as u64;
    if l > self.host.a && l < self.host.levels.len() {
      info.results = self.host.results_at(l) as u64;
    }
    info
  }

  fn trace_step(&mut self) -> StepTrace {
    #[cfg(feature = "gpu")]
    if matches!(self.last_engine, Some(EngineKind::GpuMemo)) {
      if let Some(t) = self.gpu.as_ref().and_then(|g| g.last_trace()) {
        return t;
      }
    }
    if let Some(t) = self.gpu_trace.clone() {
      return t;
    }
    let Some(t) = self.trace.as_ref() else { return StepTrace::default() };
    let a = self.host.a;
    let waves: Vec<Wave> = t
      .waves
      .iter()
      .map(|w| {
        let l = w[0];
        Wave {
          level: l,
          side: crate::inspect::side_of(l),
          generations: 1 << (l as usize - 2).min(t.k),
          requests: w[1] as u64,
          distinct: w[1] as u64,
          misses: w[2] as u64,
          inserts: 0,
          dispatches: if w[2] > 0 { 1 } else { 0 },
          capacity: w[1] as u64,
          micros: 0.0,
          parent: (w[3] != NONE).then_some(w[3]),
        }
      })
      .collect();
    let mut atlases = Vec::new();
    for b in &t.brute {
      let l = b.level as usize;
      let side = 1usize << l;
      let windows = b
        .ids
        .iter()
        .take(4096)
        .map(|&id| {
          let r = self.host.result(l, id);
          let result = if r == NONE { Vec::new() } else if l - 1 == a { self.host.tile_cells(r) } else { self.host.expand(r, l - 1).cells };
          inspect::AtlasWindow { id, cells: self.host.expand(id, l).cells, result }
        })
        .collect();
      atlases.push(inspect::Atlas { wave: b.wave, level: b.level, side: side as u32, generations: 1 << (l - 2).min(t.k), windows });
    }
    let _ = &t.inserts;
    StepTrace { generation: t.generation, step: 1 << t.k, engine: Some(EngineKind::Host), waves, atlases }
  }
}

/// What a reclaim keeps: the root and the kept states.
fn reclaim_roots(root: &Root, marks: &[Option<Mark>]) -> Vec<(usize, u32)> {
  let mut roots: Vec<(usize, u32)> = vec![(root.level, root.id)];
  roots.extend(marks.iter().flatten().map(|m| (m.root.level, m.root.id)));
  roots
}

/// Reclaim around `roots` and the kept states, which are all renumbered with it.
fn reclaim_keeping(e: &mut Engine, roots: &mut [&mut Root], marks: &mut [Option<Mark>], keep_results: bool, budget: u64) {
  let t0 = Instant::now();
  let mut kept: Vec<(usize, u32)> = roots.iter().map(|r| (r.level, r.id)).collect();
  kept.extend(marks.iter().flatten().map(|m| (m.root.level, m.root.id)));
  let (map, stats) = reclaim::reclaim_within(e, &kept, keep_results, budget);
  for r in roots.iter_mut() {
    r.id = map.node(r.level, r.id);
  }
  for m in marks.iter_mut().flatten() {
    m.root.id = map.node(m.root.level, m.root.id);
  }
  crate::trace::part(crate::trace::Part::Reclaim, t0.elapsed());
  if tracing() {
    crate::trace::line(crate::trace::TraceKind::Reclaim, format!("reclaim (results {}): {:.3} ms, nodes {} -> {}, tiles {} -> {}", if keep_results { "kept" } else { "dropped" }, t0.elapsed().as_secs_f64() * 1e3, stats.nodes_before, stats.nodes_after, stats.tiles_before, stats.tiles_after));
  }
}

/// Advance `left` generations from `start` by HashLife steps, the largest power of two first
/// (`cap`: the longest step, lowered when one outgrew the memory). Returns the root reached and the
/// generations run: all of them, or the whole steps done when `cancel` was set (looked at after a
/// step given up and between two steps: steps the memo knows never look at it themselves).
///
/// The memo may grow to the limit less the place of a rebuild's copy (`scheduling.md`, section 6:
/// what the last reclaim kept, an eighth of the limit before the first). A step that does not fit
/// reclaims at once, keeping what the step asked for, and is taken again: it goes on from where
/// it was. A step that does not fit a second time is too long for the memory: the next shorter
/// one is taken, and `cap` says so to the runs that follow (the caller lets it rise again after
/// a while). The results of the nodes that are kept are dropped as well only when they keep more
/// than half the limit alive.
///
/// A reclaim renumbers the nodes: the root reached, the kept states and `start` are renumbered
/// with them, so `start` is the state the run began with whatever the run did (a caller that
/// keeps that state, a duel another engine won, reads it back from there).
///
/// With `threads` of two or more (`Config::threads`), a step goes on on that many once it has
/// created `Tuning::memory.threads_after` nodes on one, if the universe spreads far enough to share (sixteen
/// squares of the fork level) and `busy` is not set (the tiles are running beside it and need the
/// cores).
#[allow(clippy::too_many_arguments)]
fn host_run(e: &mut Engine, start: &mut Root, mut left: u64, min_level: usize, cap: &mut u32, memory_limit: u64, mem: &crate::tuning::Memory, threads: usize, busy: Option<&std::sync::atomic::AtomicBool>, cancel: Option<&std::sync::atomic::AtomicBool>, marks: &mut [Option<Mark>]) -> (Root, u64) {
  use std::sync::atomic::Ordering::Relaxed;
  // (the bytes the last reclaim of this run kept, 0: none yet; and whether the shortest step did
  // not fit, after which only the allocator limits the memo)
  let (mut kept, mut lifted) = (0u64, false);
  let mut root = *start;
  let mut ran = 0u64;
  while left > 0 {
    if ran > 0 && cancel.is_some_and(|c| c.load(Relaxed)) {
      break;
    }
    let mut k = log2_floor(left).min(*cap).min(cpu::hl::MAX_STEP_LOG2 as u32) as usize;
    // the times this step did not fit, and the lengths in a row that did not
    let mut tries = 0u32;
    let mut shorter = 0u32;
    loop {
      let bytes = if lifted { u64::MAX } else { race::room_of(memory_limit, kept, mem.least_room) };
      e.set_step(k);
      e.set_memory_limit(bytes);
      // the recursion cannot reclaim midway: a step is abandoned once it has created as many
      // nodes as the memo's room holds, or once a table may not or cannot grow
      let room = ((bytes.min(memory_limit) as f64 * mem.node_share) as u64).saturating_sub(e.nodes_created());
      // (a raised caller's workers, as many as the places left among the raised threads)
      let threads = crate::prio::pool(threads);
      let on_threads = threads >= 2 && e.can_step_on_threads() && room > 4 * mem.threads_after && !busy.is_some_and(|b| b.load(Relaxed)) && e.spread(root.id, root.level, e.fork_level(), mem.threads_spread) >= mem.threads_spread;
      e.set_node_budget(if on_threads { mem.threads_after } else if k <= mem.unbudgeted_k as usize { u64::MAX } else { room.max(1 << 20) });
      if let Some((id, level, x, y)) = e.step_root_fast(root.id, root.level, root.x, root.y, min_level) {
        root = Root { id, level, x, y };
        break;
      }
      if cancel.is_some_and(|c| c.load(Relaxed)) {
        return (root, ran);
      }
      if on_threads {
        // the rest of the step on threads; what the one thread memoized stays. Room that runs
        // out is reserved again, larger, for as long as the memory limit allows
        let mut stepped = false;
        while e.memory_bytes() <= memory_limit {
          match e.step_root_par(root.id, root.level, root.x, root.y, min_level, threads, cancel, None) {
            cpu::par::ParStep::Done(id, level, x, y) => {
              root = Root { id, level, x, y };
              stepped = true;
              break;
            }
            cpu::par::ParStep::Cancelled => return (root, ran),
            cpu::par::ParStep::Full | cpu::par::ParStep::Paused => {}
          }
          if e.memory_short() {
            break;
          }
        }
        if stepped {
          break;
        }
      }
      reclaim_keeping(e, &mut [&mut root, &mut *start], marks, true, race::keep_most(memory_limit, mem.least_room));
      if race::crowded(memory_limit, e.memory_bytes(), mem.least_room) {
        reclaim_keeping(e, &mut [&mut root, &mut *start], marks, false, u64::MAX);
      }
      kept = e.memory_bytes();
      tries += 1;
      if tries >= 2 {
        if k <= 10 {
          lifted = true; // the shortest step does not fit: only the allocator limits it
        } else {
          // (the lengths in a row that did not fit: shorter by 1, 2, 4, 8 exponents)
          k -= (1usize << shorter.min(3)).min(k - 10);
          shorter += 1;
          *cap = k as u32;
          tries = 0;
        }
      }
    }
    left -= 1u64 << k;
    ran += 1u64 << k;
  }
  (root, ran)
}

/// The recursion alone for at most `lead`: the new root when it finished in time. A step it gave up
/// leaves what it memoized for the next; `start` is renumbered with the memo as by [`host_run`].
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "gpu")]
fn host_lead(e: &mut Engine, start: &mut Root, gens: u64, min_level: usize, cap: &mut u32, memory_limit: u64, mem: &crate::tuning::Memory, threads: usize, lead: Duration, marks: &mut [Option<Mark>]) -> Option<Root> {
  use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
  let cancel = Arc::new(AtomicBool::new(false));
  let done = AtomicBool::new(false);
  e.set_cancel(Some(cancel.clone()));
  let t0 = Instant::now();
  let out = crate::prio::scope(|sc| {
    let (flag, finished) = (&cancel, &done);
    sc.spawn(move || {
      while !finished.load(Relaxed) {
        if t0.elapsed() >= lead {
          flag.store(true, Relaxed);
          return;
        }
        std::hint::spin_loop();
        std::thread::yield_now();
      }
    });
    let (root, ran) = host_run(e, start, gens, min_level, cap, memory_limit, mem, threads, None, Some(flag), marks);
    finished.store(true, Relaxed);
    (ran == gens).then_some(root)
  });
  e.set_cancel(None);
  out
}

/// The tiles' side of a duel: `gens` generations beside the recursion, `true` when they finished
/// (`false`: cancelled, or the tiles outgrew a quarter of the memory limit).
///
/// The tiles take cache and memory traffic from the recursion, so they run in earnest only where
/// they can win. A prior decides how eager they are: the 16×16 blocks of two generations are
/// remembered and those of the third looked up among them. Where few were seen before (a soup:
/// nothing is still or repeats, and the recursion would brute-force and hash every window for
/// nothing), the tiles run at once, on every thread but the recursion's. Where most were, the
/// tiles wait until the time passed is an eighth of what they would need for the rest: if the
/// recursion finishes before, they never disturbed it; if not, they lose an eighth.
/// What plain cells beside the recursion in a duel go by ([`Tuning::race`], [`Tuning::plain`]).
#[cfg(target_arch = "x86_64")]
struct SideKnobs {
  /// they join once the time passed is this share of what they would need for the rest
  wait: f64,
  poll: Duration,
  /// the tiles start at once below this share of known blocks
  eager_known: f64,
  /// they give up past this share of the memory limit
  give_up_share: f64,
}

#[cfg(target_arch = "x86_64")]
impl SideKnobs {
  fn of(t: &Tuning) -> SideKnobs {
    SideKnobs { wait: t.race.plain_start, poll: t.race.plain_poll, eager_known: t.race.eager_known, give_up_share: t.plain.give_up_share }
  }
}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::too_many_arguments)]
fn tiles_side(t: &mut cpu::tiles::Tiles, gens: u64, generation: u64, memory_limit: u64, cancel: &std::sync::atomic::AtomicBool, over: &std::sync::atomic::AtomicBool, busy: &std::sync::atomic::AtomicBool, few: bool, knobs: &SideKnobs, threads: usize, t0: Instant, ran: &std::sync::atomic::AtomicU64) -> bool {
  let (out, done) = tiles_side_run(t, gens, generation, memory_limit, cancel, over, busy, few, knobs, threads, t0);
  // where they stopped they hold a whole generation: an interrupted duel goes on from there
  ran.store(done, std::sync::atomic::Ordering::SeqCst);
  out
}

#[cfg(target_arch = "x86_64")]
#[allow(clippy::too_many_arguments)]
fn tiles_side_run(t: &mut cpu::tiles::Tiles, gens: u64, generation: u64, memory_limit: u64, cancel: &std::sync::atomic::AtomicBool, over: &std::sync::atomic::AtomicBool, busy: &std::sync::atomic::AtomicBool, few: bool, knobs: &SideKnobs, threads: usize, t0: Instant) -> (bool, u64) {
  use std::sync::atomic::Ordering::Relaxed;
  let mut done = 0u64;
  let mut eager = few;
  let mut per_gen = 0.0f64;
  if !few && gens > 2 {
    let c0 = Instant::now();
    let mut seen: FxHashSet<u64> = FxHashSet::default();
    let mut blocks: Vec<u64> = Vec::new();
    for _ in 0..2 {
      blocks.clear();
      t.block_hashes(&mut blocks);
      seen.extend(blocks.iter().copied());
      done += t.run_until(1, generation + done, 1, Some(over), Some(cancel));
    }
    blocks.clear();
    t.block_hashes(&mut blocks);
    let known = if blocks.is_empty() { 1.0 } else { blocks.iter().filter(|h| seen.contains(h)).count() as f64 / blocks.len() as f64 };
    eager = known < knobs.eager_known;
    per_gen = c0.elapsed().as_secs_f64() / 2.0;
  }
  // many tiles stepped at once take every core: the recursion stays on its one thread then
  busy.store(eager && t.active() >= 64, Relaxed);
  while done < gens {
    if cancel.load(Relaxed) || t.memory_bytes() as f64 > memory_limit as f64 * knobs.give_up_share {
      return (false, done);
    }
    if t.active() == 0 {
      // nothing can change any more
      t.run(gens - done, generation + done, 1, None);
      return (true, gens);
    }
    if !eager && t0.elapsed().as_secs_f64() < knobs.wait * per_gen * (gens - done) as f64 {
      std::thread::sleep(knobs.poll);
      continue;
    }
    if !eager {
      busy.store(t.active() >= 64, Relaxed);
    }
    let c0 = Instant::now();
    // (somebody else finishing ends them at once, their state being of no use then; an interrupt
    // from outside ends them between two generations)
    let ran = t.run_until((gens - done).min(64), generation + done, threads, Some(over), Some(cancel));
    if ran > 0 {
      let s = c0.elapsed().as_secs_f64() / ran as f64;
      per_gen = if per_gen == 0.0 { s } else { 0.5 * (per_gen + s) };
    }
    done += ran;
  }
  (done == gens, done)
}

/// The events' side of a duel (a rule without a network): `gens` generations beside the
/// recursion, `true` when they finished. A generation costs what changed in the one before, so
/// the events run at once on a small universe and otherwise once the time passed is an eighth of
/// what they would need for the rest, measured on chunks that start at one generation.
#[cfg(target_arch = "x86_64")]
#[expect(clippy::too_many_arguments, reason = "the duel's flags and clocks, as `tiles_side` takes them")]
fn sparse_side(e: &mut cpu::sparse::Sparse, gens: u64, memory_limit: u64, cancel: &std::sync::atomic::AtomicBool, few: bool, knobs: &SideKnobs, t0: Instant, ran: &std::sync::atomic::AtomicU64) -> bool {
  let (out, done) = sparse_side_run(e, gens, memory_limit, cancel, few, knobs, t0);
  ran.store(done, std::sync::atomic::Ordering::SeqCst);
  out
}

#[cfg(target_arch = "x86_64")]
fn sparse_side_run(e: &mut cpu::sparse::Sparse, gens: u64, memory_limit: u64, cancel: &std::sync::atomic::AtomicBool, few: bool, knobs: &SideKnobs, t0: Instant) -> (bool, u64) {
  use std::sync::atomic::Ordering::Relaxed;
  let mut done = 0u64;
  let mut per_gen = 0.0f64;
  let mut chunk = 1u64;
  while done < gens {
    if cancel.load(Relaxed) || e.memory_bytes() as f64 > memory_limit as f64 * knobs.give_up_share {
      return (false, done);
    }
    if e.active() == 0 {
      e.run(gens - done, None);
      return (true, gens);
    }
    if !few && per_gen > 0.0 && t0.elapsed().as_secs_f64() < knobs.wait * per_gen * (gens - done) as f64 {
      std::thread::sleep(knobs.poll);
      continue;
    }
    let c0 = Instant::now();
    let ran = e.run((gens - done).min(chunk), Some(cancel));
    let dt = c0.elapsed().as_secs_f64();
    if ran > 0 {
      per_gen = if per_gen == 0.0 { dt / ran as f64 } else { 0.5 * (per_gen + dt / ran as f64) };
    }
    // chunks of about a millisecond, so that a cancel is seen soon
    if dt < 0.5e-3 && chunk < 4096 {
      chunk *= 2;
    }
    done += ran;
  }
  (done == gens, done)
}

/// Bulk runs on the host: the recursion against plain cells on tiles.
#[cfg(target_arch = "x86_64")]
impl Core {
  /// The regime the run is fixed to: the one of the engine every stride goes to
  /// ([`Core::pinned`]: the hold, the one engine of the race, the stand-in for the recursion), or
  /// the configured one. A hold on a GPU engine lapses with the GPU.
  pub(crate) fn regime(&self) -> Option<Regime> {
    #[cfg(feature = "gpu")]
    let gpu = self.gpu.is_some();
    #[cfg(not(feature = "gpu"))]
    let gpu = false;
    match self.pinned() {
      Some(EngineKind::Host) => Some(Regime::HostRecursion),
      Some(EngineKind::HostCells) => Some(Regime::PlainCells),
      Some(EngineKind::GpuPlain) if gpu => Some(Regime::PlainCells),
      Some(EngineKind::GpuSharedTile) if gpu => Some(Regime::SharedTile),
      Some(EngineKind::GpuMemo) if gpu => Some(Regime::Memo),
      _ => self.config.regime,
    }
  }

  /// The engine every stride goes to, with no race: the one the run is held on
  /// ([`Universe::hold`]); else the one engine left in the race that can run
  /// ([`Universe::race_among`]); else the one standing in for the recursion left out of the race
  /// in the call in progress ([`Core::place`]).
  pub(crate) fn pinned(&self) -> Option<EngineKind> {
    if self.hold.is_some() {
      return self.hold;
    }
    let among = self.among_in()?;
    if among.count_ones() == 1 {
      return RACE_ENGINES.into_iter().find(|&k| race_bit(k) == Some(among));
    }
    self.stand_in
  }

  /// The engines of [`RACE_ENGINES`] the rule, the machine and the settings let run, a bit each:
  /// those [`Core::able`] says `Ok` of.
  fn able_bits(&self) -> u8 {
    let mut bits = 1;
    if self.tiles.is_some() || self.sparse.is_some() {
      bits |= 2;
    }
    #[cfg(feature = "gpu")]
    if self.gpu_attached() {
      bits |= 4 | 8 | 16;
    }
    bits
  }

  /// The engines left in the race that can run, a bit each ([`race_bit`]), while the caller left
  /// some that can run out of it and no hold is in force; `None` while every engine races, and
  /// while none left in can run (the choice lapses).
  fn among_in(&self) -> Option<u8> {
    if self.left_out == 0 || self.hold.is_some() {
      return None;
    }
    let able = self.able_bits();
    let among = able & !self.left_out;
    (among != 0 && among != able).then_some(among)
  }

  /// The recursion is left out of the race ([`Universe::race_among`]).
  pub(crate) fn host_left_out(&self) -> bool {
    self.among_in().is_some_and(|among| among & 1 == 0)
  }

  /// The engines that may race ([`Tuning::racers`]), less those the caller left out of the race:
  /// the GPU's while one of its kernels is in it (its memo races in no trial).
  pub(crate) fn racers(&self) -> crate::tuning::Racers {
    let mut r = self.config.tuning.racers;
    if let Some(among) = self.among_in() {
      let has = |k: EngineKind| race_bit(k).is_some_and(|b| among & b != 0);
      r.host &= has(EngineKind::Host);
      r.plain &= has(EngineKind::HostCells);
      r.gpu &= has(EngineKind::GpuPlain) || has(EngineKind::GpuSharedTile);
    }
    r
  }

  /// The engine that holds the state is one the caller left out of the race (the recursion at
  /// home is not: it is where the state comes back to).
  fn holder_out(&self) -> bool {
    let out = |k: EngineKind| race_bit(k).is_some_and(|b| self.left_out & b != 0);
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref().filter(|g| g.holds_state()) {
      return if g.holds_dense() { out(EngineKind::GpuPlain) && out(EngineKind::GpuSharedTile) } else { out(EngineKind::GpuMemo) };
    }
    self.tiles_ahead && out(EngineKind::HostCells)
  }

  /// Before a run: the GPU's kernels the race lets its dense grid use, and where the recursion is
  /// left out of the race ([`Universe::race_among`]) and holds the state, the engine of the race
  /// that takes it for this run ([`Core::stand_in`]): plain cells where the content suits them,
  /// else the GPU's shared-tile kernel, its plain kernel, its memo, the first of them in the race.
  /// An engine of the race that holds the state keeps it: plain cells and the GPU's dense grid as
  /// kings among the others, the GPU's memo standing in. Cleared, the run goes as the race has it.
  pub(crate) fn place(&mut self) {
    self.stand_in = None;
    let among = self.among_in();
    let has = |k: EngineKind| race_bit(k).is_some_and(|b| among.is_none_or(|a| a & b != 0));
    #[cfg(feature = "gpu")]
    {
      // (a hold, or one engine of the race, on the GPU takes its kernels as a hold always has)
      let pinned = among.is_none() || among.is_some_and(|a| a.count_ones() == 1);
      let kernels = if pinned { (true, true) } else { (has(EngineKind::GpuSharedTile), has(EngineKind::GpuPlain)) };
      if let Some(g) = self.gpu.as_mut() {
        g.set_kernels(kernels.0, kernels.1);
      }
    }
    let Some(among) = among else { return };
    if among.count_ones() == 1 || among & 1 != 0 {
      return;
    }
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_ref().filter(|g| g.holds_state()) {
      if g.holds_dense() && (has(EngineKind::GpuPlain) || has(EngineKind::GpuSharedTile)) {
        return;
      }
      if !g.holds_dense() && has(EngineKind::GpuMemo) {
        self.stand_in = Some(EngineKind::GpuMemo);
        return;
      }
    }
    if self.tiles_ahead && has(EngineKind::HostCells) {
      return;
    }
    let tiles = has(EngineKind::HostCells) && self.tiles_eligible();
    self.stand_in = Some(if tiles {
      EngineKind::HostCells
    } else if has(EngineKind::GpuSharedTile) {
      EngineKind::GpuSharedTile
    } else if has(EngineKind::GpuPlain) {
      EngineKind::GpuPlain
    } else if has(EngineKind::GpuMemo) {
      EngineKind::GpuMemo
    } else {
      EngineKind::HostCells
    });
  }

  /// The engine the run is held on, while the hold is in force ([`Universe::hold`]).
  pub(crate) fn held(&self) -> Option<EngineKind> {
    #[cfg(feature = "gpu")]
    let gpu = self.gpu.is_some();
    #[cfg(not(feature = "gpu"))]
    let gpu = false;
    self.hold.filter(|k| !k.on_gpu() || gpu)
  }

  /// The engines of a run, each with why not where it takes no strides ([`Universe::engines`]):
  /// [`Core::able`], an engine the caller left out of the race with [`LEFT_OUT`].
  pub(crate) fn engines(&self) -> Vec<(EngineKind, std::result::Result<(), String>)> {
    self
      .able()
      .into_iter()
      .map(|(k, r)| match r {
        Ok(()) if race_bit(k).is_some_and(|b| self.left_out & b != 0) => (k, Err(LEFT_OUT.to_string())),
        r => (k, r),
      })
      .collect()
  }

  /// The engines a run can be held on, each with why not where the rule, the machine or the
  /// settings leave it out ([`Universe::hold`]). The GPU's are while its engines are out on a
  /// trial as well (they are the universe's still, [`Core::gpu_attached`]).
  pub(crate) fn able(&self) -> Vec<(EngineKind, std::result::Result<(), String>)> {
    #[cfg(target_arch = "x86_64")]
    // (plain cells out on a trial are the universe's all the same)
    let cells = if self.tiles.is_some() || self.sparse.is_some() || self.cells_out() {
      Ok(())
    } else if self.config.tuning.plain_cells == PlainCells::Off {
      Err("plain cells are off in the universe's tuning".to_string())
    } else {
      Err(format!("no plain cells for {}: neither a gate network for the tiles nor events", self.rule.name()))
    };
    #[cfg(not(target_arch = "x86_64"))]
    let cells: std::result::Result<(), String> = Err("plain cells on the host need an x86-64 processor".to_string());
    #[cfg(feature = "gpu")]
    let gpu: std::result::Result<(), String> = if self.gpu_attached() { Ok(()) } else { Err("no GPU: the universe runs on the host's engines".to_string()) };
    #[cfg(not(feature = "gpu"))]
    let gpu: std::result::Result<(), String> = Err("built without the GPU's engines".to_string());
    vec![(EngineKind::Host, Ok(())), (EngineKind::HostCells, cells), (EngineKind::GpuPlain, gpu.clone()), (EngineKind::GpuSharedTile, gpu.clone()), (EngineKind::GpuMemo, gpu)]
  }

  /// Whether a run without a time budget goes through [`Core::run_cpu`]: no GPU, no controller,
  /// no trace, no fixed step.
  fn cpu_bulk(&self) -> bool {
    #[cfg(feature = "gpu")]
    if self.gpu.is_some() && self.regime().is_some_and(|r| r != Regime::HostRecursion) && self.pinned() != Some(EngineKind::HostCells) {
      return false;
    }
    self.policy.is_none() && !self.config.trace && self.config.host_step_log2.is_none() && !matches!(self.regime(), Some(Regime::Memo) | Some(Regime::SharedTile))
  }

  /// Whether the host's content is for the tiles: at most 2^18 places hold a base tile, and those
  /// tiles are mostly distinct (where a quarter of the places or fewer hold distinct tiles the
  /// universe repeats in space and the memo carries it) or few.
  fn tiles_eligible(&mut self) -> bool {
    if self.tiles.is_none() && self.sparse.is_none() {
      return false;
    }
    let r = self.root;
    if self.census.0 == r.id && self.census.1 == r.level {
      return self.census.2;
    }
    let fits = r.level <= 36 && r.x.abs() < 1 << 36 && r.y.abs() < 1 << 36;
    // with the empty node of every level at hand, an empty node is told by its ID
    self.host.empty(r.level);
    let tp = &self.config.tuning.plain;
    let (mut ok, places) = match self.host.census(r.id, r.level, tp.census_places) {
      Some((places, distinct)) if fits => (places <= tp.distinct.0 || distinct as f64 >= places as f64 * tp.distinct.1, places),
      _ => (false, 0),
    };
    // plain cells are given up at a quarter of the memory limit ([`Core::plain_fits`]): content
    // is theirs only where it starts at an eighth or less
    let limit = (self.config.host_memory_limit as f64 * tp.start_share) as u64;
    if self.tiles.is_some() {
      // a tile of 64x64 cells: two states of every plane
      let tiles = places.saturating_mul(1 << (2 * self.host.a)) / 4096 + 64;
      ok &= tiles.saturating_mul(self.rule.planes() as u64 * 1024) <= limit;
    }
    if self.tiles.is_none() && fits {
      // the events keep one state per cell of the bounding box: at most 2^24 cells, whatever
      // repeats in them
      let cap = (tp.events_cells.0 as i64).min((limit / 2) as i64);
      ok = places > 0 && self.host.bbox(r.id, r.level, r.x, r.y).is_some_and(|(x0, y0, x1, y1)| (x1 - x0 + 16).saturating_mul(y1 - y0 + 16) <= cap);
    }
    self.census = (r.id, r.level, ok, places);
    ok
  }

  /// Whether plain cells still hold what they are for: a quarter of the memory limit at most, and
  /// for the events, which keep a state per cell of a rectangle, 2^25 cells.
  fn plain_fits(&self) -> bool {
    let tp = &self.config.tuning.plain;
    let limit = (self.config.host_memory_limit as f64 * tp.give_up_share) as u64;
    match (&self.tiles, &self.sparse) {
      (Some(t), _) => t.memory_bytes() <= limit,
      (None, Some(e)) => e.memory_bytes() <= limit && e.area() as u64 <= tp.events_cells.1,
      (None, None) => true,
    }
  }

  /// Bring the host's state into the tiles, unless they hold it already.
  fn tiles_load(&mut self) {
    self.tiles_load_until(None);
  }

  /// [`Core::tiles_load`] at the start of a run: given up when `stop` is set meanwhile (`false`;
  /// the tiles then hold nothing, and the host the state as before).
  fn tiles_load_until(&mut self, stop: Option<&std::sync::atomic::AtomicBool>) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if self.tiles_ahead || self.tiles_at == Some((self.root, self.generation)) {
      return true;
    }
    // (a race of the engine stayed with has so much time to get ready: [`Core::stride`])
    let until = if stop.is_some() { self.race_until } else { None };
    if self.tiles.is_none() {
      let (host, e) = (&self.host, self.sparse.as_mut().expect("an event engine"));
      let r = self.root;
      let bbox = host.bbox(r.id, r.level, r.x, r.y).unwrap_or((0, 0, 1, 1));
      // cell by cell, at ten nanoseconds each or so
      if until.is_some_and(|t| Instant::now() + Duration::from_secs_f64(((bbox.2 - bbox.0) * (bbox.3 - bbox.1)) as f64 * 1e-8) > t) {
        self.race_gave_up = true;
        return false;
      }
      e.load(bbox, &mut |f| host.for_each_cell(r.id, r.level, r.x, r.y, &mut |x, y, s| f(x, y, s)));
      self.tiles_at = Some((self.root, self.generation));
      return true;
    }
    let (host, tiles) = (&self.host, self.tiles.as_mut().expect("a tile engine"));
    tiles.clear();
    let geom = host.geom;
    let (side, planes) = (geom.side, geom.planes as usize);
    let r = self.root;
    let (mut seen, mut stopped, mut late) = (0u32, false, false);
    // node by node of 64×64 cells: one tile each, filled from its base tiles
    host.for_each_node(r.id, r.level, r.x, r.y, 6.max(host.a), &mut |nx, ny, node| {
      seen += 1;
      if !stopped && seen % 64 == 1 && until.is_some_and(|t| Instant::now() >= t) {
        late = true;
        stopped = true;
      }
      if stopped || (seen % 256 == 0 && stop.is_some_and(|s| s.load(Relaxed))) {
        stopped = true;
        return;
      }
      let t = tiles.tile_at((nx >> 6) as i32, (ny >> 6) as i32);
      host.for_each_tile(node, 6.max(host.a), nx, ny, &mut |x, y, id| {
        let words = host.tile_words(id);
        let (ox, oy) = ((x & 63) as usize, (y & 63) as usize);
        for k in 0..planes {
          let p = &mut tiles.plane_mut(t, k)[oy..oy + side];
          let w = &words[k * geom.wpp..(k + 1) * geom.wpp];
          match side {
            // rows of 8 and 16 cells lie four and two to a word
            8 => {
              for (yy, r) in p.iter_mut().enumerate() {
                *r |= ((w[yy / 4] >> (8 * (yy % 4))) as u64 & 0xFF) << ox;
              }
            }
            16 => {
              for (i, &v) in w.iter().enumerate() {
                p[2 * i] |= (v as u64 & 0xFFFF) << ox;
                p[2 * i + 1] |= (v as u64 >> 16) << ox;
              }
            }
            _ => {
              for (yy, r) in p.iter_mut().enumerate() {
                *r |= geom.row(words, k, yy) << ox;
              }
            }
          }
        }
      });
    });
    if stopped {
      tiles.clear();
      self.tiles_at = None;
      self.race_gave_up |= late;
      return false;
    }
    tiles.prepare();
    self.tiles_at = Some((self.root, self.generation));
    true
  }

  /// Build the host's quadtree from the tiles' state.
  fn tiles_sync(&mut self) {
    self.tiles_sync_until(None);
  }

  /// [`Core::tiles_sync`] at the start of a run: given up when `stop` is set meanwhile (`false`;
  /// the tiles then hold the state as before).
  fn tiles_sync_until(&mut self, stop: Option<&std::sync::atomic::AtomicBool>) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let until = if stop.is_some() { self.race_until } else { None };
    if self.tiles.is_none() {
      // the events' grid, cut to its live cells, on the aligned lattice
      let e = self.sparse.as_ref().expect("an event engine");
      let (gx, gy, w, h, cells) = e.grid();
      // (a copy of the grid and a look at each of its cells come before anything else)
      if until.is_some_and(|t| Instant::now() + Duration::from_secs_f64((w * h) as f64 * 2e-9) > t) {
        self.race_gave_up = true;
        return false;
      }
      let whole = Grid { w, h, cells: cells.to_vec() };
      let root = match whole.bbox() {
        None => Root { id: 0, level: self.host.a, x: 0, y: 0 },
        Some((x0, y0, x1, y1)) => {
          let al = 1i64 << self.config.align_log2;
          let (ox, oy) = (gx + x0 as i64, gy + y0 as i64);
          let (ax, ay) = (ox.div_euclid(al) * al, oy.div_euclid(al) * al);
          let (px, py) = ((ox - ax) as usize, (oy - ay) as usize);
          let mut g = Grid::new(px + x1 - x0, py + y1 - y0);
          for y in y0..y1 {
            g.cells[(py + y - y0) * g.w + px..(py + y - y0) * g.w + px + (x1 - x0)].copy_from_slice(&whole.cells[y * w + x0..y * w + x1]);
          }
          let Some((id, level)) = self.host.from_grid_until(&g, until) else {
            self.race_gave_up = true;
            return false;
          };
          Root { id, level, x: ax, y: ay }
        }
      };
      self.root = self.normalise(root);
      self.tiles_ahead = false;
      self.tiles_at = Some((self.root, self.generation));
      return true;
    }
    let tiles = self.tiles.as_ref().expect("a tile engine");
    let planes = self.host.geom.planes as usize;
    let mut rows = vec![0u64; planes * 64];
    let mut nodes: Vec<((i32, i32), u32)> = Vec::new();
    for t in 0..tiles.len() as u32 {
      if t % 64 == 0 && until.is_some_and(|u| Instant::now() >= u) {
        self.race_gave_up = true;
        return false;
      }
      if t % 256 == 255 && stop.is_some_and(|s| s.load(Relaxed)) {
        // (the nodes made so far stay in the tables, of no harm, until the next reclaim)
        return false;
      }
      if !tiles.is_live(t) {
        continue;
      }
      for k in 0..planes {
        rows[k * 64..(k + 1) * 64].copy_from_slice(tiles.plane(t, k));
      }
      nodes.push((tiles.position(t), self.host.node_from_rows(&rows)));
    }
    // the square of tiles on the aligned lattice that holds them all
    let (id, level, x, y) = self.host.root_from_blocks(nodes, self.config.align_log2 as usize);
    self.root = self.normalise(Root { id, level, x, y });
    self.tiles_ahead = false;
    self.tiles_at = Some((self.root, self.generation));
    true
  }

  /// [`Core::sync_host`] at the start of a run: given up when the run is interrupted while the
  /// tiles' state is on its way (`false`: the tiles hold it as before).
  fn sync_host_run(&mut self) -> bool {
    if self.host_out() {
      self.race_home();
    }
    if self.tiles_ahead {
      let stop = self.interrupt.clone();
      if !self.tiles_sync_until(Some(&stop)) {
        return false;
      }
    }
    self.sync_host();
    true
  }

  /// One generation (the odd one of an alternating rule): on the tiles where the content is for
  /// them, else on a dense grid.
  fn one_generation(&mut self) -> (EngineKind, f64, Duration) {
    let t = Instant::now();
    // the tiles wherever they hold the universe in memory, whether or not its content is theirs
    // for a long run: the dense grid spans the whole bounding box, empty or not
    let fits = |c: &Core| {
      let bl = 6.max(c.host.a);
      let blocks = c.host.count_nonempty(c.root.id, c.root.level, bl) << (2 * (bl - 6));
      c.root.level <= 36 && c.root.x.abs() < 1 << 36 && c.root.y.abs() < 1 << 36 && (blocks + 64).saturating_mul(c.rule.planes() as u64 * 1024) <= (c.config.host_memory_limit as f64 * c.config.tuning.plain.start_share) as u64
    };
    if self.tiles.is_some() && (self.tiles_ahead || self.tiles_eligible() || fits(self)) {
      self.tiles_load();
      let g = self.generation;
      let tiles = self.tiles.as_mut().expect("a tile engine");
      tiles.step(1, g);
      let cu = tiles.len() as f64 * 4096.0;
      self.generation += 1;
      self.tiles_ahead = true;
      self.tiles_at = None;
      return (EngineKind::HostCells, cu, t.elapsed());
    }
    self.sync_host();
    let cu = self.cells_step(1);
    (EngineKind::HostCells, cu, t.elapsed())
  }

  /// `gens` generations: the recursion, the tiles (which have run `tiles_done` of them already)
  /// and, with a GPU, its active tiles, at once, and the state of the first to finish; or one of
  /// them. Returns the engine and the generations run: all of them, unless the universe's
  /// interrupt was raised. The recursion then gave up its step (none were run, and the host holds
  /// the state the run began with); plain cells that ran alone stopped after a generation.
  fn duel(&mut self, gens: u64, host: bool, tiles: bool, tiles_done: u64, before: Duration) -> (EngineKind, u64) {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    debug_assert!(host || tiles);
    let t0 = Instant::now();
    let limit = self.config.host_memory_limit;
    let (generation, min_level) = (self.generation, self.min_level());
    // the state the run begins with, renumbered with the memo by the reclaims of the recursion's
    // steps ([`host_run`]), and the engine's count of them
    let mut start = self.root;
    let mut epoch = self.host.reclaim_epoch();
    let mut cap = self.host_step_cap;
    // (no step is recorded beside other engines: it would count against the recursion)
    self.host.begins_at(generation);
    self.host.hold_record(true);
    let all = cpu::leaf::threads();
    let few = self.census.3 <= self.config.tuning.race.few_tiles;
    // the GPU joins a run long enough to pay for its upload and short enough for plain cells to
    // finish it (from 2^21 generations on, a dispatch's latency alone, a microsecond a generation,
    // loses to the memo), from the host's state (the tiles' lead does not move it). The recursion
    // runs alone for a millisecond first, unless the content is a wide one for plain cells (many
    // mostly distinct tiles, where the memo seldom finishes at once): many runs are over by then,
    // and the GPU costs them nothing. (Not in a race that was asked for: that one is held.) A grid
    // the GPU lent to the host ([`Core::lend`]) is this state already: the GPU runs on from it at
    // once, whatever the run's length.
    #[cfg(feature = "gpu")]
    let twin = self.gpu.as_ref().is_some_and(|g| g.lent_at(generation));
    #[cfg(not(feature = "gpu"))]
    let twin = false;
    // plain cells held the state when the duel began: a twin on the GPU is then one they fed it
    let plain_held = self.tiles_ahead;
    #[cfg(feature = "gpu")]
    let (g_lo, g_hi) = self.config.tuning.race.gpu_generations;
    #[cfg(feature = "gpu")]
    let gpu_wanted = (host || twin) && (twin || (g_lo..=g_hi).contains(&gens)) && self.regime().is_none() && self.racers().gpu && self.gpu.is_some();
    #[cfg(feature = "gpu")]
    if gpu_wanted && !twin && (!tiles || few) && self.race_king.is_none() {
      let tl = Instant::now();
      let lead = host_lead(&mut self.host, &mut start, gens, min_level, &mut cap, limit, &self.config.tuning.memory, self.config.threads.unwrap_or(1), self.config.tuning.race.host_solo, &mut self.marks);
      self.host_renumbered(start, &mut epoch);
      if crate::trace::gpu_on() {
        crate::trace::gpu_line(format!("duel: host lead {:.3} ms, finished: {}", tl.elapsed().as_secs_f64() * 1e3, lead.is_some()));
      }
      if let Some(r) = lead {
        self.host_step_cap = cap;
        self.generation += gens;
        self.root = r;
        self.tiles_ahead = false;
        self.tiles_at = None;
        if let Some(g) = self.gpu.as_mut() {
          g.invalidate();
        }
        return (EngineKind::Host, gens);
      }
    }
    let tp = Instant::now();
    #[cfg(feature = "gpu")]
    let gpu_side = gpu_wanted && !self.interrupt.load(SeqCst) && (twin || self.race_until.is_none_or(|t| Instant::now() < t)) && {
      if !twin {
        // the GPU takes the state from the root, which holds this generation's
        self.note_host();
      }
      let (h, r, until) = (&self.host, self.root, self.race_until);
      let ready = self.gpu.as_mut().map(|g| {
        if twin {
          g.take_back();
          Ok(true)
        } else {
          g.prepare_dense(h, r, gens, until)
        }
      });
      match ready {
        Some(Ok(ok)) => ok,
        Some(Err(e)) => {
          crate::trace::warn(format!("ghl: GPU engine disabled after an error: {e}"));
          self.gpu_error = Some(e.message().to_string());
          self.gpu = None;
          false
        }
        None => false,
      }
    };
    #[cfg(not(feature = "gpu"))]
    let gpu_side = false;
    if crate::trace::gpu_on() {
      crate::trace::gpu_line(format!("duel: GPU side prepared ({}) {:.3} ms", gpu_side, tp.elapsed().as_secs_f64() * 1e3));
    }
    let tr = Instant::now();
    self.race_began = None;
    self.race_sides = host as u32 + tiles as u32 + gpu_side as u32;
    // who finished first: 1 the recursion, 2 the plain cells, 3 the GPU; 0: nobody (an interrupt)
    let winner = AtomicUsize::new(0);
    // generations the GPU ran, epoch by epoch
    let gpu_ran = std::sync::atomic::AtomicU64::new(0);
    // when each side was done, from `tr` in nanoseconds: the recursion, plain cells, the GPU
    let side_took: [std::sync::atomic::AtomicU64; 3] = Default::default();
    // generations the plain cells ran where they ran alone, and beside the others in a duel
    let mut cells_ran = gens;
    let cells_beside = std::sync::atomic::AtomicU64::new(0);
    let host_out = match (host, tiles, gpu_side) {
      (true, false, false) => {
        // the recursion alone: an interrupt makes it give up its step
        self.host.set_cancel(Some(self.interrupt.clone()));
        self.host.hold_record(false);
        let out = host_run(&mut self.host, &mut start, gens, min_level, &mut cap, limit, &self.config.tuning.memory, self.config.threads.unwrap_or(1), None, Some(&self.interrupt), &mut self.marks);
        self.host.set_cancel(None);
        if out.1 == gens {
          winner.store(1, SeqCst);
        }
        Some(out)
      }
      (false, _, false) => {
        // plain cells alone: an interrupt stops them after the generation they are in. In chunks,
        // since nobody runs beside them here: cells that outgrow what plain cells are for (a
        // glider that leaves stretches the events' grid without end) stop, and the caller hands
        // the state to the recursion
        let stop = self.interrupt.clone();
        let mut done = tiles_done;
        // (a core for each challenger that chases them on the host)
        let threads = all.saturating_sub(self.race_cores()).max(1);
        while done < gens {
          let chunk = (gens - done).min(4096);
          let ran = match (self.tiles.as_mut(), self.sparse.as_mut()) {
            (Some(tl), _) => tl.run_until(chunk, generation + done, threads, None, Some(&stop)),
            (None, Some(ev)) => ev.run(chunk, Some(&stop)),
            (None, None) => unreachable!("no engine of plain cells"),
          };
          done += ran;
          // (what travelling content left behind is dropped now and then)
          if let Some(tl) = self.tiles.as_mut() {
            tl.compact_if_sparse();
          }
          if ran < chunk {
            break;
          }
          if !self.plain_fits() {
            self.plain_outgrown = true;
            break;
          }
        }
        cells_ran = done;
        winner.store(2, SeqCst);
        None
      }
      _ => {
        // the interrupt is the flag that ends the duel as well: whoever finishes raises it for the
        // others, and it is taken down again when somebody finished. (Without the recursion,
        // plain cells and the GPU race on their threads, and this one waits for them.)
        let cancel: Arc<AtomicBool> = self.interrupt.clone();
        // somebody finished: the others' states are of no use any more
        let over = AtomicBool::new(false);
        let tiles_busy = AtomicBool::new(false);
        let host_threads = self.config.threads.unwrap_or(1);
        let (margin, share) = (self.config.tuning.race.incumbent_margin, self.config.tuning.race.challenger_share);
        let knobs = &SideKnobs::of(&self.config.tuning);
        let mem = &self.config.tuning.memory;
        let e = &mut self.host;
        let marks = &mut self.marks[..];
        let (mut tl, mut ev) = if tiles { (self.tiles.as_mut(), self.sparse.as_mut()) } else { (None, None) };
        #[cfg(feature = "gpu")]
        let mut gpu = if gpu_side { self.gpu.as_mut() } else { None };
        let gpu_error: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
        if host {
          e.set_cancel(Some(cancel.clone()));
        }
        // the engine stayed with, where it runs in this duel: 1 the recursion, 2 plain cells, 3 the GPU
        let stayed = match self.race_incumbent {
          Some(EngineKind::Host) if host => 1usize,
          Some(EngineKind::HostCells) if tiles => 2,
          Some(EngineKind::GpuSharedTile) if gpu_side => 3,
          _ => 0,
        };
        let par = self.race_par;
        let stayed_done = AtomicBool::new(false);
        let out = crate::prio::scope(|sc| {
          let (flag, busy, win, gerr, beside, over, gran, stayed_done) = (&*cancel, &tiles_busy, &winner, &gpu_error, &cells_beside, &over, &gpu_ran, &stayed_done);
          let took = &side_took;
          let finish = move |who: usize| {
            if stayed != 0 && stayed != who && !stayed_done.load(SeqCst) {
              // whoever is stayed with keeps its place if it is done within a quarter more of the
              // time: two engines of one pace would else take turns, the state going to and fro
              let until = tr + tr.elapsed().mul_f64(margin);
              while Instant::now() < until && win.load(SeqCst) == 0 && !flag.load(SeqCst) {
                std::thread::yield_now();
              }
            } else if stayed == who && par > 0.0 {
              // the engine stayed with is measured by the pace of its whole time, its slow
              // strides with the others, which one stride of a duel does not show: a challenger
              // that is done before four fifths of that time takes its place
              stayed_done.store(true, SeqCst);
              let until = tr + Duration::from_secs_f64(par * share);
              while Instant::now() < until && win.load(SeqCst) == 0 && !flag.load(SeqCst) {
                std::thread::yield_now();
              }
            }
            if win.compare_exchange(0, who, SeqCst, SeqCst).is_ok() {
              over.store(true, SeqCst);
              flag.store(true, SeqCst);
            }
          };
          let other = tiles.then(|| {
            sc.spawn(move || {
              let done = match (tl.as_mut(), ev.as_mut()) {
                // a core for the recursion, and one for the GPU's thread when it runs: a thread
                // that records and waits for the GPU's epochs loses whole epochs when it waits
                // for a core
                (Some(tl), _) => tiles_side(tl, gens - tiles_done, generation + tiles_done, limit, flag, over, busy, few, knobs, all.saturating_sub(1 + gpu_side as usize).max(1), t0, beside),
                (None, Some(ev)) => sparse_side(ev, gens - tiles_done, limit, flag, few, knobs, t0, beside),
                (None, None) => false,
              };
              took[1].store(tr.elapsed().as_nanos() as u64, SeqCst);
              if done {
                finish(2);
              }
            })
          });
          #[cfg(feature = "gpu")]
          let device = gpu.take().map(|g| {
            sc.spawn(move || {
              let r = g.dense_side(gens, generation, flag, gran);
              took[2].store(tr.elapsed().as_nanos() as u64, SeqCst);
              match r {
                Ok(true) => finish(3),
                Ok(false) => {}
                Err(err) => *gerr.lock().unwrap() = Some(err.message().to_string()),
              }
            })
          });
          let out = host.then(|| host_run(e, &mut start, gens, min_level, &mut cap, limit, mem, host_threads, Some(busy), Some(flag), marks));
          took[0].store(tr.elapsed().as_nanos() as u64, SeqCst);
          let done = out.is_some_and(|o| o.1 == gens);
          if done {
            finish(1);
          }
          let tj = Instant::now();
          if crate::trace::gpu_on() {
            crate::trace::gpu_line(format!("duel: recursion done ({done}) after {:.3} ms", tr.elapsed().as_secs_f64() * 1e3));
          }
          if let Some(h) = other {
            h.join().expect("the tiles' thread");
          }
          #[cfg(feature = "gpu")]
          if let Some(h) = device {
            h.join().expect("the GPU's thread");
          }
          if crate::trace::gpu_on() {
            crate::trace::gpu_line(format!("duel: joined the other sides {:.3} ms", tj.elapsed().as_secs_f64() * 1e3));
          }
          let _ = (gerr, gran);
          out
        });
        e.set_cancel(None);
        if winner.load(SeqCst) != 0 {
          self.interrupt.store(false, SeqCst);
        }
        if let Some(err) = gpu_error.into_inner().unwrap() {
          crate::trace::warn(format!("ghl: GPU engine disabled after an error: {err}"));
          self.gpu_error = Some(err);
          #[cfg(feature = "gpu")]
          {
            self.gpu = None;
          }
        }
        out
      }
    };
    self.host_step_cap = cap;
    self.host_renumbered(start, &mut epoch);
    let who = winner.load(SeqCst);
    // an interrupt between two epochs of a GPU that ran on from its own grid: it holds the state
    // as it did, some generations on
    #[cfg(feature = "gpu")]
    let gpu_keeps = who == 0 && twin && gpu_side && (self.race_incumbent == Some(EngineKind::GpuSharedTile) || (self.race_incumbent.is_none() && !plain_held)) && self.gpu.as_ref().is_some_and(|g| g.holds_dense());
    #[cfg(not(feature = "gpu"))]
    let gpu_keeps = false;
    // what lost holds no state any more (a grid still lent took no part: the stride that lent it
    // settles it)
    #[cfg(feature = "gpu")]
    if who != 3 && !gpu_keeps {
      if let Some(g) = self.gpu.as_mut().filter(|g| !g.is_lent()) {
        g.invalidate();
      }
    }
    let _ = (twin, plain_held);
    // the record of a duel of two sides or more: how far each got, and what holds the state
    let sides = self.race_sides;
    let record = (sides >= 2).then(|| {
      let ns = |i: usize| Duration::from_nanos(side_took[i].load(SeqCst));
      let mut contenders = Vec::new();
      if host {
        contenders.push(Contender { engine: EngineKind::Host, generations: host_out.as_ref().map_or(0, |o| o.1), ran: ns(0) });
      }
      if tiles {
        contenders.push(Contender { engine: EngineKind::HostCells, generations: tiles_done + cells_beside.load(SeqCst), ran: ns(1) });
      }
      if gpu_side {
        contenders.push(Contender { engine: EngineKind::GpuSharedTile, generations: gpu_ran.load(SeqCst), ran: ns(2) });
      }
      let king = self.race_king.unwrap_or(if plain_held {
        EngineKind::HostCells
      } else if twin {
        EngineKind::GpuSharedTile
      } else {
        EngineKind::Host
      });
      // (the king first, where it ran)
      contenders.sort_by_key(|c| c.engine != king);
      (king, contenders, before + tr.duration_since(tp))
    });
    let result = match (who, host_out) {
      (0, _) if gpu_keeps => {
        let ran = gpu_ran.load(SeqCst);
        self.generation += ran;
        self.tiles_ahead = false;
        self.tiles_at = None;
        (EngineKind::GpuSharedTile, ran)
      }
      (0, _) => {
        // interrupted. Plain cells that ran beside the others stopped after a whole generation
        // and keep what they ran; else the host holds the state after the whole steps the
        // recursion did before it gave one up (the state the run began with, if none), and
        // nothing else holds one. The duel is recorded either way, below
        let ran = tiles_done + cells_beside.load(SeqCst);
        if (!host && tiles) || (host && tiles && ran > 0 && self.plain_fits()) {
          self.generation += ran;
          self.tiles_ahead = true;
          self.tiles_at = None;
          (EngineKind::HostCells, ran)
        } else {
          self.tiles_ahead = false;
          self.tiles_at = None;
          match host_out {
            Some((r, ran)) if ran > 0 => {
              self.generation += ran;
              self.root = r;
              (EngineKind::Host, ran)
            }
            _ => (EngineKind::Host, 0),
          }
        }
      }
      (1, Some((r, _))) => {
        self.generation += gens;
        self.root = r;
        self.tiles_ahead = false;
        self.tiles_at = None;
        (EngineKind::Host, gens)
      }
      (3, _) => {
        // the GPU holds the state: the host takes it when it is read
        self.generation += gens;
        self.tiles_ahead = false;
        self.tiles_at = None;
        (EngineKind::GpuSharedTile, gens)
      }
      _ => {
        if cells_ran > 0 {
          self.generation += cells_ran;
          self.tiles_ahead = true;
          self.tiles_at = None;
        }
        (EngineKind::HostCells, cells_ran)
      }
    };
    if let Some((king, contenders, copy)) = record {
      let winner = match who {
        0 if result.1 == 0 => None,
        _ => Some(result.0),
      };
      let why = match who {
        0 => "cut short: an interrupt".to_string(),
        _ => format!("{} finished first", result.0.name()),
      };
      self.race_record(RaceRecord { seq: 0, at: Instant::now(), duel: true, from: generation, king, contenders, copy, winner, held: true, why });
    }
    result
  }

  /// `gens` generations on the host's engines: a duel of the recursion and the tiles
  /// ([`Core::duel`]), or one of them. Returns what ran: engine, generations, cell-updates, time;
  /// fewer generations than asked for after an interrupt.
  fn race(&mut self, gens: u64, host: bool, tiles: bool) -> Vec<(EngineKind, u64, f64, Duration)> {
    let t = Instant::now();
    if host && !self.sync_host_run() {
      return Vec::new();
    }
    let synced = t.elapsed();
    let mut tiles_done = 0u64;
    let mut tiles = tiles;
    if tiles {
      let stop = self.interrupt.clone();
      if !self.tiles_load_until(Some(&stop)) {
        if !(host && self.race_gave_up) || stop.load(std::sync::atomic::Ordering::SeqCst) {
          return Vec::new();
        }
        // the state did not reach the tiles in the time a race has: they sit this one out
        tiles = false;
      }
    }
    if tiles {
      if let (true, true, Some(tl)) = (host, self.census.3 <= 4096, self.tiles.as_mut()) {
        // a small universe that goes quiet at once needs no second thread (four generations: in
        // the first two every tile counts as changed, the next two tell)
        let g = self.generation;
        tiles_done = tl.run(gens.min(4), g, 1, None);
        self.tiles_at = None;
        if tl.active() == 0 {
          tl.run(gens - tiles_done, g + tiles_done, 1, None);
          tiles_done = gens;
        }
      }
    }
    let (kind, ran) = if tiles_done == gens {
      self.generation += gens;
      self.tiles_ahead = true;
      self.tiles_at = None;
      (EngineKind::HostCells, gens)
    } else {
      let before = t.elapsed();
      let done = self.duel(gens, host, tiles, tiles_done, before);
      self.host.hold_record(false);
      done
    };
    crate::trace::part(crate::trace::Part::Conversion, synced);
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Race, format!("race: {gens} generations, recursion {host}, plain cells {tiles}: state to the recursion {:.3} ms, {:.3} ms in all; {ran} run by {kind:?}", synced.as_secs_f64() * 1e3, t.elapsed().as_secs_f64() * 1e3));
    }
    if ran == 0 {
      return Vec::new();
    }
    #[cfg(feature = "gpu")]
    if kind == EngineKind::GpuSharedTile {
      let cu = self.gpu.as_ref().map_or(0.0, |g| g.active_cells()) * ran as f64;
      self.sched.cycles.reset();
      self.trace = None;
      // (the copies the host took for the duels the GPU won)
      self.memory_check(false);
      return vec![(kind, ran, cu, t.elapsed())];
    }
    let cells = if self.tiles_ahead { self.tiles.as_ref().map_or_else(|| self.sparse.as_ref().map_or(0.0, |e| e.area() as f64), |t| t.len() as f64 * 4096.0) } else { self.bbox_cells_cached() };
    self.sched.cycles.reset();
    self.trace = None;
    self.memory_check(true);
    vec![(kind, ran, cells * ran as f64, t.elapsed())]
  }

  /// A run of `generations` generations without a time budget; `only`: the engine to run alone
  /// (the configuration's, or the one a run of strides stays with).
  fn run_cpu(&mut self, generations: u64, only: Option<Regime>, hub: &Hub) -> StepReport {
    let t0 = Instant::now();
    self.bulk = true;
    let mut rep = StepReport::default();
    let note = |core: &mut Core, rep: &mut StepReport, gens: u64, out: (EngineKind, f64, Duration)| {
      core.account(out.0, gens, out.1, out.2);
      rep.add(out.0, gens, out.1, out.2);
      rep.epochs += 1;
    };
    let mut left = generations;
    // a few generations at a time (a UI stepping): no race, and tiles that hold the state keep it;
    // so do plain cells that run alone
    let small = generations < self.config.tuning.race.min_generations;
    // the race is held without the recursion: plain cells hold the state, the GPU has it from
    // them ([`Core::feed_gpu`]), and the quadtree is not made within the pause
    let mut no_host = false;
    if !((small || only == Some(Regime::PlainCells)) && self.tiles_ahead) {
      let fed = self.gpu_fed();
      // (a state known not to get there in time is not sent on its way)
      if (fed && self.too_large()) || !self.sync_host_run() {
        if fed && !self.interrupt.load(std::sync::atomic::Ordering::SeqCst) {
          no_host = true;
        } else {
          // interrupted while the state was on its way to the recursion: nothing ran
          rep.interrupted = true;
          rep.wall = t0.elapsed();
          rep.generation = self.generation;
          return rep;
        }
      }
      if !no_host && self.root.level < self.min_level() {
        self.root = self.normalise(self.root);
      }
    }
    if left > 0 && self.needs_parity_step() {
      let out = self.one_generation();
      note(self, &mut rep, 1, out);
      left -= 1;
    }
    let body = if self.rule.alternates() { left & !1 } else { left };
    let mut ran = 0u64;
    if body > 0 {
      // plain cells that hold the state but have outgrown what they are for hand it back first
      if self.tiles_ahead && !self.plain_fits() {
        self.plain_outgrown = true;
      }
      loop {
        if self.plain_outgrown {
          // the recursion takes the state and the rest of the run
          self.plain_outgrown = false;
          self.sync_host();
          self.tiles_at = None;
          self.census = (self.root.id, self.root.level, false, u64::MAX);
          match (self.tiles.as_mut(), self.sparse.as_mut()) {
            (Some(t), _) => t.clear(),
            (None, Some(e)) => e.release(),
            (None, None) => {}
          }
        }
        let rest = if self.rule.alternates() { (body - ran) & !1 } else { body - ran };
        if rest == 0 {
          break;
        }
        let racers = self.racers();
        // (plain cells that hold the state run whoever races, as they alone have it)
        let for_tiles = only != Some(Regime::HostRecursion) && (self.tiles_ahead || (racers.plain && self.tiles_eligible()));
        let (host, tiles) = if (only == Some(Regime::PlainCells) && for_tiles) || (no_host && self.tiles_ahead) {
          (false, true)
        } else if small || (!racers.host && for_tiles) {
          (!for_tiles, for_tiles)
        } else {
          (true, for_tiles)
        };
        if host && self.root.level < self.min_level() {
          self.root = self.normalise(self.root);
        }
        for (kind, gens, cu, wall) in self.race(rest, host, tiles) {
          ran += gens;
          note(self, &mut rep, gens, (kind, cu, wall));
        }
        if !self.plain_outgrown {
          break;
        }
      }
    }
    if ran < body {
      rep.interrupted = true;
    } else if left > body {
      let out = self.one_generation();
      note(self, &mut rep, 1, out);
    }
    // observers read the quadtree between steps
    if hub.observers.load(std::sync::atomic::Ordering::Relaxed) > 0 {
      self.sync_host();
    }
    rep.wall = t0.elapsed();
    rep.generation = self.generation;
    if let Some(e) = self.last_engine {
      self.publish_simple(hub, Regime::HostRecursion, rep.generations, e, rep.cell_updates, rep.wall);
    }
    if !self.tiles_ahead {
      hub.serve(self);
    }
    rep
  }

  /// The GPU's grid has grown beyond what a run of strides keeps there (content that spreads):
  /// its state goes to the host's engines, block by block as ever.
  #[cfg(feature = "gpu")]
  fn gpu_outgrown(&self) -> bool {
    self.gpu.as_ref().is_some_and(|g| g.holds_dense() && g.outgrown())
  }

  /// The state plain cells hold, to the GPU as they hold it: the rows of their tiles, or the
  /// events' cells, written into a dense grid that is the state's twin for the duel that follows
  /// ([`crate::gpu::GpuCore::feed_dense`]). The quadtree has no part in it, so the GPU joins a
  /// race from a state whose quadtree would take longer to make than a race may pause; the
  /// grid's words are written within that pause or not at all.
  #[cfg(feature = "gpu")]
  fn feed_gpu(&mut self, gens: u64) -> bool {
    let (lo, hi) = self.config.tuning.race.gpu_generations;
    if !self.tiles_ahead || !(lo..=hi).contains(&gens) || self.regime().is_some() || !self.racers().gpu {
      return false;
    }
    let (until, generation) = (self.race_until, self.generation);
    let Some(g) = self.gpu.as_mut() else { return false };
    #[cfg(target_arch = "x86_64")]
    let tiles = self.tiles.as_ref();
    #[cfg(not(target_arch = "x86_64"))]
    let tiles: Option<&()> = None;
    let out = match (tiles, self.sparse.as_ref()) {
      #[cfg(target_arch = "x86_64")]
      (Some(t), _) => {
        let Some(bbox) = t.bbox() else { return false };
        g.feed_dense(bbox, gens, generation, until, &mut |data, ww, planes, gx0| {
          for i in 0..t.len() as u32 {
            let (tx, ty) = t.position(i);
            let (cx, cy) = (tx as i64 * 64, ty as i64 * 64);
            // (a tile outside the box of the live cells holds none)
            if cx + 64 <= bbox.0 || cx >= bbox.2 || cy + 64 <= bbox.1 || cy >= bbox.3 {
              continue;
            }
            let group = 1 + ((cx - gx0) / 32) as usize;
            for k in 0..planes {
              for (y, &v) in t.plane(i, k).iter().enumerate() {
                let row = cy + y as i64 - bbox.1;
                if v != 0 && row >= 0 && row < bbox.3 - bbox.1 {
                  let at = (row as usize * ww + group) * planes + k;
                  data[at] = v as u32;
                  data[at + planes] = (v >> 32) as u32;
                }
              }
            }
          }
        })
      }
      (_, Some(e)) => {
        let Some(bbox) = e.bbox() else { return false };
        let (ex, ey, ew, _, cells) = e.grid();
        g.feed_dense(bbox, gens, generation, until, &mut |data, ww, planes, gx0| {
          for y in bbox.1..bbox.3 {
            let row = &cells[(y - ey) as usize * ew + (bbox.0 - ex) as usize..(y - ey) as usize * ew + (bbox.2 - ex) as usize];
            for (i, &s) in row.iter().enumerate() {
              if s != 0 {
                let x = bbox.0 + i as i64 - gx0;
                let at = ((y - bbox.1) as usize * ww + 1 + (x / 32) as usize) * planes;
                for k in 0..planes {
                  data[at + k] |= ((s as u32 >> k) & 1) << (x % 32);
                }
              }
            }
          }
        })
      }
      _ => return false,
    };
    match out {
      Ok(fed) => fed,
      Err(e) => {
        crate::trace::warn(format!("ghl: GPU engine disabled after an error: {e}"));
        self.gpu_error = Some(e.message().to_string());
        self.gpu = None;
        false
      }
    }
  }

  /// Whether the GPU holds a twin of the state plain cells hold ([`Core::feed_gpu`]).
  fn gpu_fed(&self) -> bool {
    #[cfg(feature = "gpu")]
    {
      self.tiles_ahead && self.gpu.as_ref().is_some_and(|g| g.lent_at(self.generation))
    }
    #[cfg(not(feature = "gpu"))]
    {
      false
    }
  }

  /// How large the state of plain cells is, in what its way to the quadtree goes by: tiles of
  /// 64×64 cells, or as many cells of the events' grid.
  fn plain_size(&self) -> usize {
    #[cfg(target_arch = "x86_64")]
    if let Some(t) = self.tiles.as_ref() {
      return t.len();
    }
    self.sparse.as_ref().map_or(0, |e| e.area() / 4096)
  }

  /// Plain cells hold a state at least seven tenths as large as the one whose way to the
  /// quadtree was last given up for the pause.
  fn too_large(&self) -> bool {
    self.tiles_ahead && self.gave_up_at.is_some_and(|n| self.plain_size() as f64 >= n as f64 * 0.7)
  }

  /// The state the GPU holds, into the quadtree as well: the host holds it from here on, and the
  /// GPU's grid stays as its twin for the duel that follows, in which the GPU runs on from the
  /// grid itself ([`Core::duel`]). `false` where the GPU holds no dense grid.
  ///
  /// The copy is of the grid's live blocks of 64×64 cells, gathered on the GPU, so that it costs
  /// what the content is, not the box around it; plain cells take the same blocks as their
  /// tiles. With a `pause`, the copy is made within it or not at all (`false`: the GPU holds the
  /// state as it did).
  #[cfg(feature = "gpu")]
  fn lend(&mut self, pause: Option<Duration>) -> bool {
    let (align, generation) = (self.config.align_log2 as usize, self.generation);
    let host = &mut self.host;
    let Some(g) = self.gpu.as_mut() else { return false };
    let blocks = match g.lend(host, generation, pause) {
      crate::gpu::Lent::Yes(blocks) => blocks,
      crate::gpu::Lent::TooLarge(n) => {
        if tracing() {
          crate::trace::line(crate::trace::TraceKind::Stride, format!("stride: the GPU's grid has {n} live blocks of 64x64: more than come down within {:.3} ms", pause.unwrap_or_default().as_secs_f64() * 1e3));
        }
        return false;
      }
      crate::gpu::Lent::No => return false,
    };
    // plain cells take the blocks as they are: a tile is a block's rows, an event's cell a bit
    // of each plane
    let mut rows = vec![0u64; blocks.planes * 64];
    #[allow(unused_mut)]
    let mut plain = false;
    #[cfg(target_arch = "x86_64")]
    if let Some(t) = self.tiles.as_mut() {
      t.clear();
      for (s, &(bx, by)) in blocks.pos.iter().enumerate() {
        blocks.rows(s, &mut rows);
        let i = t.tile_at(bx, by);
        for k in 0..blocks.planes {
          t.plane_mut(i, k).copy_from_slice(&rows[k * 64..(k + 1) * 64]);
        }
      }
      t.prepare();
      plain = true;
    }
    if let (false, Some(e), false) = (plain, self.sparse.as_mut(), blocks.len() == 0) {
      let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
      for &(bx, by) in &blocks.pos {
        x0 = x0.min(bx as i64 * 64);
        y0 = y0.min(by as i64 * 64);
        x1 = x1.max(bx as i64 * 64 + 64);
        y1 = y1.max(by as i64 * 64 + 64);
      }
      // the events take a cell in forty nanoseconds or so, and their grid is as large as the
      // box: cells that are not taken within the pause, or a box the events are not made for,
      // stay with the GPU
      let live: u64 = blocks.words.chunks_exact(blocks.planes).map(|w| w.iter().fold(0u32, |a, &v| a | v).count_ones() as u64).sum();
      let in_time = self.race_until.is_none_or(|t| Instant::now() + Duration::from_secs_f64(live as f64 * 4e-8 + ((x1 - x0) * (y1 - y0)) as f64 * 1e-9) <= t);
      if in_time && e.takes(x0, y0, x1, y1, self.config.tuning.plain.events_cells.0 as usize) {
        e.load((x0, y0, x1, y1), &mut |f| {
          for (s, &(bx, by)) in blocks.pos.iter().enumerate() {
            blocks.rows(s, &mut rows);
            for y in 0..64usize {
              let mut any = (0..blocks.planes).fold(0u64, |a, k| a | rows[k * 64 + y]);
              while any != 0 {
                let x = any.trailing_zeros() as usize;
                any &= any - 1;
                let state = (0..blocks.planes).fold(0u8, |a, k| a | ((((rows[k * 64 + y] >> x) & 1) as u8) << k));
                f(bx as i64 * 64 + x as i64, by as i64 * 64 + y as i64, state);
              }
            }
          }
        });
        plain = true;
      }
    }
    // the quadtree in the time that is left (plain cells came first: they are the cheaper to
    // give the state to, and the likelier to win a short stride)
    let until = pause.and(self.race_until);
    let root = match self.gpu.as_mut() {
      Some(g) => g.lend_root(&mut self.host, &blocks, align, until),
      None => None,
    };
    match root {
      Some(root) => {
        self.root = self.normalise(root);
        self.tiles_ahead = false;
        self.tiles_at = plain.then_some((self.root, self.generation));
        // (the quadtree holds the state the GPU lent it)
        self.note_host();
      }
      None if plain => {
        // the quadtree would not have been made in time: plain cells hold the copy alone, and
        // the race is held without the recursion
        self.tiles_ahead = true;
        self.tiles_at = None;
        self.gave_up_at = Some(self.plain_size());
      }
      None => {
        // nobody on the host can take the state in time
        if let Some(g) = self.gpu.as_mut() {
          g.take_back();
        }
        return false;
      }
    }
    true
  }

  fn gpu_holds_dense(&self) -> bool {
    #[cfg(feature = "gpu")]
    {
      self.gpu.as_ref().is_some_and(|g| g.holds_dense())
    }
    #[cfg(not(feature = "gpu"))]
    {
      false
    }
  }

  /// A stride on the dense grid the GPU holds since it won a duel, epoch by epoch; an interrupt
  /// ends it between two epochs. Without the grid (an edit or a rewind took the state back to the
  /// host) the next duel decides again.
  fn gpu_stride(&mut self, gens: u64, hub: &Hub) -> StepReport {
    #[cfg(feature = "gpu")]
    {
      use std::sync::atomic::Ordering::SeqCst;
      if self.gpu.as_ref().is_some_and(|g| g.holds_dense()) {
        let t0 = Instant::now();
        let mut rep = StepReport::default();
        let mut left = gens;
        while left > 0 && !self.interrupt.load(SeqCst) {
          let gen0 = self.generation;
          let g = self.gpu.as_mut().expect("a GPU");
          // (each epoch submitted before the record of the one before is read: the GPU steps
          // while the host waits for it, and a front end's frames on the same queue run between)
          match g.dense_epoch_alone(left, gen0, true) {
            Ok((ran, cu, wall)) => {
              self.generation += ran;
              left -= ran;
              self.account(EngineKind::GpuSharedTile, ran, cu, wall);
              rep.add(EngineKind::GpuSharedTile, ran, cu, wall);
              rep.epochs += 1;
            }
            Err(e) => {
              self.gpu_failed(&e);
              break;
            }
          }
        }
        rep.interrupted = left > 0;
        rep.wall = t0.elapsed();
        rep.generation = self.generation;
        self.publish_simple(hub, Regime::SharedTile, rep.generations, EngineKind::GpuSharedTile, rep.cell_updates, rep.wall);
        return rep;
      }
    }
    self.run_cpu(gens, self.regime(), hub)
  }

}

struct WithBlock<'a> {
  p: &'a mut Policy,
  block: Option<cpu::Block>,
}

impl cpu::FloorPolicy for WithBlock<'_> {
  fn floor(&mut self, cx: i64, cy: i64, l: usize) -> usize {
    cpu::FloorPolicy::floor(self.p, cx, cy, l)
  }
  fn record(&mut self, cx: i64, cy: i64, l: usize, o: cpu::Outcome) {
    cpu::FloorPolicy::record(self.p, cx, cy, l, o)
  }
  fn record_node(&mut self, l: usize, id: u32, cx: i64, cy: i64, o: cpu::Outcome) {
    cpu::FloorPolicy::record_node(self.p, l, id, cx, cy, o)
  }
  fn block(&self) -> Option<&cpu::Block> {
    self.block.as_ref()
  }
}

/// The host quadtree to read from: the host's own, or a copy built from the GPU's state.
enum HostView<'a> {
  Borrowed(&'a Engine, Root),
  #[allow(dead_code)]
  Owned(Box<Engine>, Root),
}

impl HostView<'_> {
  fn engine(&self) -> &Engine {
    match self {
      HostView::Borrowed(e, _) => e,
      HostView::Owned(e, _) => e,
    }
  }
  fn root(&self) -> Root {
    match self {
      HostView::Borrowed(_, r) | HostView::Owned(_, r) => *r,
    }
  }
}

/// The word of 32 cells from `(x, y)` to the right ([`Universe::word`]) from `buf`, the 34 × 3
/// cells around it (row-major, from `(x - 1, y - 1)`), by `rule`, the rule of their generation.
fn word_of(rule: &Rule, x: i64, y: i64, buf: &[u8]) -> inspect::Word {
  let at = |dx: i64, dy: i64| buf[((dy + 1) * 34 + dx + 1) as usize];
  let nbhd = rule.neighbourhood();
  let index_bits = rule.planes() as usize * nbhd.cells();
  // a rule's index fits a table only up to 63 bits; past that it has no entries to read (and a
  // shift of 64 or more would overflow)
  let indexed = index_bits <= 63;
  let rows = rule.transitions();
  let (mut cells, mut next, mut lanes_rows, mut entries) = (Vec::with_capacity(32), Vec::with_capacity(32), Vec::with_capacity(32), Vec::with_capacity(32));
  let mut paths: Vec<(u8, u32)> = Vec::new();
  for lane in 0..32i64 {
    let fields: Vec<u8> = nbhd.fields().iter().map(|p| { let (ox, oy) = p.offset(); at(lane + ox as i64, oy as i64) }).collect();
    let c = at(lane, 0);
    cells.push(c);
    next.push(rule.next(&fields));
    if indexed {
      entries.push(rule.index(&fields) as u64);
    }
    match paths.iter_mut().find(|p| p.0 == c) {
      Some(p) => p.1 |= 1 << lane,
      None => paths.push((c, 1 << lane)),
    }
    if let Some(t) = &rows {
      let ordered: Vec<u8> = t.order().iter().map(|p| { let (ox, oy) = p.offset(); at(lane + ox as i64, oy as i64) }).collect();
      lanes_rows.push(t.row_of(&ordered));
    }
  }
  inspect::Word {
    x,
    y,
    cells,
    next,
    paths,
    rows: rows.map(|_| lanes_rows),
    entries: indexed.then_some(entries),
    lut_bytes: if indexed { 1 << index_bits } else { u64::MAX },
  }
}

/// The footprint of `rect` in a lookup table ([`Universe::lut_footprint`]) from `buf`, the cells of
/// `rect` and its ring (row-major, from `(rect.x - 1, rect.y - 1)`), by `rule`, the rule of their
/// generation; `None` for an index of more than 63 bits or an empty `rect`.
fn footprint_of(rule: &Rule, rect: Rect, buf: &[u8]) -> Option<inspect::Footprint> {
  let nbhd = rule.neighbourhood();
  let bits = rule.planes() as usize;
  if bits * nbhd.cells() > 63 || rect.is_empty() {
    return None;
  }
  let (w, h) = (rect.w as usize + 2, rect.h as usize + 2);
  // the fields' offsets in the buffer, and their shifts in the index
  let offs: Vec<(isize, usize)> = nbhd.fields().iter().enumerate().map(|(f, p)| { let (ox, oy) = p.offset(); (oy as isize * w as isize + ox as isize, bits * f) }).collect();
  let mut entries = Vec::with_capacity(rect.w as usize * rect.h as usize);
  for y in 1..h - 1 {
    for x in 1..w - 1 {
      let at = (y * w + x) as isize;
      entries.push(offs.iter().fold(0u64, |i, &(o, sh)| i | (buf[(at + o) as usize] as u64) << sh));
    }
  }
  entries.sort_unstable();
  entries.dedup();
  let count = |shift: u32| entries.iter().map(|e| e >> shift).fold((0u64, u64::MAX), |(n, last), v| (n + (v != last) as u64, v)).0;
  let (lines, pages) = (count(6), count(12));
  Some(inspect::Footprint { rect, entries, lines, pages, lut_bytes: 1 << (bits * nbhd.cells()) })
}

fn leaf_name(rule: &Rule) -> String {
  match kernel_class(rule, false) {
    KernelClass::LifeLike => "adder tree".into(),
    KernelClass::Circuit => format!("circuit ({} gates)", rule.network().map(|n| n.gates().len()).unwrap_or(0)),
    KernelClass::Lut => "LUT".into(),
    KernelClass::Tree => "rule tree".into(),
  }
}

/// Population and summed palette colours of the live cells in the square `[x, x + s)²`.
fn sum_rect(e: &Engine, r: Root, x: i64, y: i64, s: i64, palette: &[[u8; 3]], memo: &mut rustc_hash::FxHashMap<(usize, u32), (u128, [u128; 3])>) -> (u128, [u128; 3]) {
  fn node_sum(e: &Engine, l: usize, id: u32, palette: &[[u8; 3]], memo: &mut rustc_hash::FxHashMap<(usize, u32), (u128, [u128; 3])>) -> (u128, [u128; 3]) {
    if e.is_empty(l, id) {
      return (0, [0; 3]);
    }
    if let Some(&v) = memo.get(&(l, id)) {
      return v;
    }
    let v = if l == e.a {
      let (mut pop, mut sum) = (0u128, [0u128; 3]);
      e.for_each_tile_cell(id, 0, 0, &mut |_, _, st| {
        pop += 1;
        let c = palette.get(st as usize).copied().unwrap_or([255, 0, 255]);
        for i in 0..3 {
          sum[i] += c[i] as u128;
        }
      });
      (pop, sum)
    } else {
      let mut acc = (0u128, [0u128; 3]);
      for c in e.ch(l, id) {
        let (p, s) = node_sum(e, l - 1, c, palette, memo);
        acc.0 += p;
        for (sum, s) in acc.1.iter_mut().zip(s) {
          *sum += s;
        }
      }
      acc
    };
    memo.insert((l, id), v);
    v
  }
  // a whole node on the root's lattice: from the memo; otherwise cell by cell
  let lvl = s.trailing_zeros() as usize;
  let (dx, dy) = (x - r.x, y - r.y);
  if dx >= 0 && dy >= 0 && dx % s == 0 && dy % s == 0 && lvl >= e.a && lvl <= r.level && dx < (1i64 << r.level) && dy < (1i64 << r.level) {
    let (mut id, mut lv) = (r.id, r.level);
    let (mut px, mut py) = (dx as u64, dy as u64);
    while lv > lvl {
      let h = 1u64 << (lv - 1);
      let q = (px >= h) as usize | ((py >= h) as usize) << 1;
      id = e.ch(lv, id)[q];
      px &= h - 1;
      py &= h - 1;
      lv -= 1;
    }
    return node_sum(e, lvl, id, palette, memo);
  }
  if s > 1 << 12 {
    return (0, [0; 3]);
  }
  let (w, h) = (s as usize, s as usize);
  let mut cells = vec![0u8; w * h];
  e.read_rect(r.id, r.level, r.x, r.y, x, y, w, h, &mut cells);
  let (mut pop, mut sum) = (0u128, [0u128; 3]);
  for &st in &cells {
    if st != 0 {
      pop += 1;
      let c = palette.get(st as usize).copied().unwrap_or([255, 0, 255]);
      for i in 0..3 {
        sum[i] += c[i] as u128;
      }
    }
  }
  (pop, sum)
}

fn collect_nonempty(e: &Engine, id: u32, l: usize, x: i64, y: i64, lt: usize, out: &mut Vec<(i64, i64)>) {
  if e.is_empty(l, id) {
    return;
  }
  if l <= lt {
    out.push((x, y));
    return;
  }
  let h = 1i64 << (l - 1);
  let c = e.ch(l, id);
  collect_nonempty(e, c[0], l - 1, x, y, lt, out);
  collect_nonempty(e, c[1], l - 1, x + h, y, lt, out);
  collect_nonempty(e, c[2], l - 1, x, y + h, lt, out);
  collect_nonempty(e, c[3], l - 1, x + h, y + h, lt, out);
}

fn distinct_at(e: &Engine, id: u32, l: usize, lt: usize, seen: &mut FxHashSet<u32>, visited: &mut FxHashSet<(usize, u32)>) {
  if e.is_empty(l, id) || !visited.insert((l, id)) {
    return;
  }
  if l == lt {
    seen.insert(id);
    return;
  }
  for c in e.ch(l, id) {
    distinct_at(e, c, l - 1, lt, seen, visited);
  }
}

/// An sRGB channel as linear light.
fn srgb_to_linear(c: u8) -> f32 {
  let v = c as f32 / 255.0;
  if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
