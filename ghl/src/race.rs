//! The race of the engines and the recursion's flight, as `scheduling.md` at the repository's
//! root defines them (sections in brackets).
//!
//! One engine, the king, holds the universe's state and advances it [2]. A linear king (plain
//! cells on the host, the shared-tile kernel on the device) runs its strides on the universe's
//! thread [4]. The recursion, king or challenger, runs in flight on a thread of its own: it takes
//! steps of its own choosing ([`Climb`], [5]), reclaims its memo there when a step does not fit
//! [6], and the universe's thread only reads where it stands. A trial [3] sends one challenger
//! after the king from a copy of one generation; it becomes king where it stands when it made
//! more generations than the king in the time each ran, by the margin.
//!
//! What is here beside the rules is the way of a state from one engine's structures to
//! another's, as blocks of 64×64 cells ([`Rows`]), and the threads the engines run on while they
//! are out of the universe ([`Lane`], [`Flight`]). An engine that is out has left its field in
//! [`Core`] (a stand-in holds the recursion's place): code that needs it there asks
//! [`Core::host_out`] and brings it home with [`Core::race_home`].

use std::{
  sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst},
    Arc, Mutex, OnceLock,
  },
  thread::JoinHandle,
  time::{Duration, Instant},
};

use super::*;

/// The longest the race's own work holds the universe's thread up at a time: a look at a
/// read-back, a hand-over; but for the copy of plain cells, which cannot wait for their next
/// generation and is one copy at memory speed of what lives in them. Measured as
/// [`crate::query::Races::longest_hold`].
pub const RACE_SLICE: Duration = Duration::from_millis(1);

/// The races a universe keeps the records of ([`Universe::race_records`]).
pub const RACE_RECORDS: usize = 256;

/// Nanoseconds since the process first asked: the clock the threads share in their atomics.
fn ns() -> u64 {
  static EPOCH: OnceLock<Instant> = OnceLock::new();
  EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}

fn idx(e: EngineKind) -> usize {
  match e {
    EngineKind::Host => 0,
    EngineKind::HostCells => 1,
    _ => 2,
  }
}

// ---- the state on its way ---------------------------------------------------------------------

/// The state of one generation as blocks of 64×64 cells on the lattice of 64 cells: what every
/// engine takes.
pub(crate) struct Rows {
  pub planes: usize,
  pub pos: Vec<(i32, i32)>,
  /// block `s`, plane `k`, row `y` at `(s * planes + k) * 64 + y`; bit `x` the cell at `x`
  pub rows: Vec<u64>,
}

impl Rows {
  fn new(planes: usize) -> Rows {
    Rows { planes, pos: Vec::new(), rows: Vec::new() }
  }
  fn block(&self, s: usize) -> &[u64] {
    let bw = self.planes * 64;
    &self.rows[s * bw..(s + 1) * bw]
  }
  /// Without the blocks that hold no live cell (a copy of the tiles takes every tile).
  fn compact(mut self) -> Rows {
    let bw = self.planes * 64;
    let mut j = 0;
    for s in 0..self.pos.len() {
      if self.rows[s * bw..(s + 1) * bw].iter().any(|&v| v != 0) {
        if j != s {
          self.rows.copy_within(s * bw..(s + 1) * bw, j * bw);
          self.pos[j] = self.pos[s];
        }
        j += 1;
      }
    }
    self.pos.truncate(j);
    self.rows.truncate(j * bw);
    self
  }
}

/// The state as it was copied, before it is made [`Rows`] on the challenger's thread.
enum Frozen {
  Rows(Rows),
  /// the events' live blocks: block `s` at `pos[s]` (in blocks of 64), its 64×64 cells from
  /// `cells[4096 s]`, row by row, a state each
  Cells { pos: Vec<(i32, i32)>, cells: Vec<u8> },
  #[cfg(feature = "gpu")]
  Blocks(crate::gpu::Blocks),
}

impl Frozen {
  fn into_rows(self, planes: usize, keep: &Mutex<Buffers>) -> Rows {
    match self {
      Frozen::Rows(r) => r.compact(),
      Frozen::Cells { pos, cells } => {
        let bw = planes * 64;
        let mut rows = vec![0u64; pos.len() * bw];
        for (s, block) in cells.chunks_exact(4096).enumerate() {
          let out = &mut rows[s * bw..(s + 1) * bw];
          for (y, line) in block.chunks_exact(64).enumerate() {
            for (x, &c) in line.iter().enumerate() {
              for k in 0..planes {
                out[k * 64 + y] |= (((c >> k) & 1) as u64) << x;
              }
            }
          }
        }
        keep.lock().unwrap().keep_cells(cells);
        Rows { planes, pos, rows }
      }
      #[cfg(feature = "gpu")]
      Frozen::Blocks(b) => {
        let mut out = Rows::new(planes);
        let mut buf = vec![0u64; planes * 64];
        for s in 0..b.len() {
          b.rows(s, &mut buf);
          out.pos.push(b.pos[s]);
          out.rows.extend_from_slice(&buf);
        }
        out
      }
    }
  }
}

/// The copy a challenger loads from, made [`Rows`] on its thread.
struct Source {
  frozen: Mutex<Option<Frozen>>,
  rows: OnceLock<Rows>,
  planes: usize,
  /// where its buffers go when the challenger is done with it
  keep: Arc<Mutex<Buffers>>,
}

impl Source {
  fn rows(&self) -> &Rows {
    self.rows.get_or_init(|| self.frozen.lock().unwrap().take().expect("the copy").into_rows(self.planes, &self.keep))
  }
}

impl Drop for Source {
  fn drop(&mut self) {
    let mut b = self.keep.lock().unwrap();
    match (self.rows.take(), self.frozen.get_mut().unwrap().take()) {
      (Some(r), _) | (None, Some(Frozen::Rows(r))) => b.keep_rows(r.rows),
      (None, Some(Frozen::Cells { cells, .. })) => b.keep_cells(cells),
      _ => {}
    }
  }
}

/// The buffers of the last copy of plain cells, already in memory, for the next one: a copy into
/// fresh memory spends half its time in page faults.
pub(crate) struct Buffers {
  rows: Vec<u64>,
  cells: Vec<u8>,
  /// bytes kept at most (`Tuning::trials.keep_bytes`)
  limit: usize,
  /// a thread of the pool makes them ready ([`Core::race_prepare`])
  preparing: bool,
}

impl Default for Buffers {
  fn default() -> Self {
    Buffers { rows: Vec::new(), cells: Vec::new(), limit: 64 << 20, preparing: false }
  }
}

impl Buffers {
  // (kept at their full length, written to the end on the thread that hands them back, so that
  // the copy into them writes no more than it copies)
  fn keep_rows(&mut self, mut v: Vec<u64>) {
    if v.capacity() * 8 <= self.limit && v.capacity() > self.rows.len() {
      v.resize(v.capacity(), 0);
      self.rows = v;
    }
  }
  fn keep_cells(&mut self, mut v: Vec<u8>) {
    if v.capacity() <= self.limit && v.capacity() > self.cells.len() {
      v.resize(v.capacity(), 0);
      self.cells = v;
    }
  }
}

/// `v` of `n` elements, its old content left where it is (to be overwritten).
fn sized<T: Copy + Default>(mut v: Vec<T>, n: usize) -> Vec<T> {
  if v.len() >= n {
    v.truncate(n);
  } else {
    v.resize(n, T::default());
  }
  v
}

/// The cells of node `node` of 64×64 cells (its top-left cell at `(nx, ny)`) into `out`, 64 rows
/// per plane.
fn node_rows(host: &Engine, node: u32, nx: i64, ny: i64, out: &mut [u64]) {
  let geom = host.geom;
  let (side, planes) = (geom.side, geom.planes as usize);
  host.for_each_tile(node, 6.max(host.a), nx, ny, &mut |x, y, id| {
    let words = host.tile_words(id);
    let (ox, oy) = ((x & 63) as usize, (y & 63) as usize);
    for k in 0..planes {
      let p = &mut out[k * 64 + oy..k * 64 + oy + side];
      let w = &words[k * geom.wpp..(k + 1) * geom.wpp];
      match side {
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
}

/// The quadtree under `r` as blocks of 64×64 cells. `None` where it has more than `max_blocks`
/// live ones, lies further out than blocks are placed (32-bit coordinates), or `leave` said so
/// (asked every 64 nodes: a deadline, an engine that is wanted elsewhere). A block met again (the
/// same node of the quadtree) is copied from its first, not walked: a walk reads a node and its
/// tiles from all over the memo, 50 us a block of a memo of a gigabyte
/// (research/logs/2026-12-12/bench-ui/trace-8g).
fn tree_rows(host: &mut Engine, r: Root, planes: usize, max_blocks: usize, leave: &mut dyn FnMut() -> bool) -> Option<Rows> {
  if r.level > 36 || r.x.abs() >= 1 << 36 || r.y.abs() >= 1 << 36 {
    return None;
  }
  // (with the empty node of every level at hand, the walk tells an empty node by its ID, not by
  // its population, which a node met for the first time sums from all below it)
  host.empty(r.level);
  let host = &*host;
  let bw = planes * 64;
  let mut out = Rows::new(planes);
  // (where the rows of each node of a block begin)
  let mut first: rustc_hash::FxHashMap<(usize, u32), usize> = Default::default();
  // (depth first: at most three nodes per level wait)
  let mut open = vec![(r.x, r.y, r.level, r.id)];
  let mut n = 0u32;
  while let Some((x, y, l, id)) = open.pop() {
    n += 1;
    if n % 64 == 0 && leave() {
      return None;
    }
    if host.is_empty(l, id) {
      continue;
    }
    if l <= 6 {
      if out.pos.len() >= max_blocks {
        return None;
      }
      let s = out.rows.len();
      out.pos.push(((x >> 6) as i32, (y >> 6) as i32));
      match first.entry((l, id)) {
        std::collections::hash_map::Entry::Occupied(e) => {
          let s0 = *e.get();
          out.rows.extend_from_within(s0..s0 + bw);
        }
        std::collections::hash_map::Entry::Vacant(e) => {
          e.insert(s);
          out.rows.resize(s + bw, 0);
          node_rows(host, id, x, y, &mut out.rows[s..]);
        }
      }
      continue;
    }
    let h = 1i64 << (l - 1);
    let ch = host.ch(l, id);
    open.extend([(x + h, y + h, l - 1, ch[3]), (x, y + h, l - 1, ch[2]), (x + h, y, l - 1, ch[1]), (x, y, l - 1, ch[0])]);
  }
  Some(out)
}

/// A root of at least `min` levels, its corner kept.
fn grown(e: &mut Engine, mut r: Root, min: usize) -> Root {
  while r.level < min {
    let z = e.empty(r.level);
    r.id = e.intern(r.level + 1, [r.id, z, z, z]);
    r.level += 1;
  }
  r
}

// ---- threads ----------------------------------------------------------------------------------

/// A thread of the pool the engines run on while they are out ([`Pool`]).
struct Worker {
  tx: std::sync::mpsc::Sender<Box<dyn FnOnce() + Send>>,
  thread: std::thread::Thread,
  handle: Option<JoinHandle<()>>,
}

impl Worker {
  /// Set the thread's priority (Windows; see [`crate::prio`]).
  fn priority(&self, level: crate::prio::Level) {
    #[cfg(windows)]
    {
      use std::os::windows::io::AsRawHandle;
      if let Some(h) = self.handle.as_ref() {
        // (the handle of a thread this pool owns and has not joined)
        crate::prio::set_handle(h.as_raw_handle() as isize, level);
      }
    }
    #[cfg(not(windows))]
    let _ = level;
  }
}

/// Threads kept from trial to trial: a thread that starts costs what every library the process
/// loaded does for it (a millisecond and more where a GPU's driver is loaded); they wait parked.
#[derive(Default)]
struct Pool {
  idle: Vec<Worker>,
}

impl Pool {
  /// A thread for a job: an idle one, or a new one where none is.
  fn take(&mut self) -> Worker {
    if let Some(w) = self.idle.pop() {
      return w;
    }
    let (tx, rx) = std::sync::mpsc::channel::<Box<dyn FnOnce() + Send>>();
    let handle = std::thread::Builder::new()
      .name("ghl-race".into())
      .spawn(move || {
        while let Ok(job) = rx.recv() {
          // (each job at the challengers' priority: one the universe waited for was raised)
          crate::prio::set_current(crate::prio::BELOW_NORMAL);
          job();
        }
      })
      .expect("a thread for the race");
    Worker { tx, thread: handle.thread().clone(), handle: Some(handle) }
  }
  fn give_back(&mut self, w: Worker) {
    self.idle.push(w);
  }
}

impl Drop for Pool {
  fn drop(&mut self) {
    // (every engine came home: every thread is idle, and ends with its channel)
    let handles: Vec<JoinHandle<()>> = self.idle.iter_mut().filter_map(|w| w.handle.take()).collect();
    self.idle.clear();
    for h in handles {
      let _ = h.join();
    }
  }
}

/// What an engine's thread and the universe's thread share.
struct Shared {
  /// the generation its engine stands at (the recursion: its last landing)
  at: AtomicU64,
  /// it runs up to this generation
  target: AtomicU64,
  /// nanoseconds it ran (a challenger: the time it took the copy into its structures as well)
  busy: AtomicU64,
  /// it took the state and runs
  running: AtomicBool,
  /// it stands still: at its target, at a landing the universe wants, or without its engine
  parked: AtomicBool,
  /// it could not take the state, or outgrew what it is for, or failed
  failed: AtomicBool,
  /// its thread is done with the engine for good
  done: AtomicBool,
  /// leave the thread
  stop: AtomicBool,
  /// the universe wants the engine: it lets go of it at once (the recursion: at its next landing)
  hold: AtomicBool,
  /// the recursion gives up the step in progress
  cancel: Arc<AtomicBool>,
  error: Mutex<Option<String>>,
  /// whom to wake when it parks or lands
  waiter: Mutex<Option<std::thread::Thread>>,
  // -- the king's stride on the universe's thread, for a challenger that is done with it first --
  /// a stride is in progress, the generation it ends at, when it began ([`ns`]), and the
  /// nanoseconds the king ran since the copy before it
  striding: AtomicBool,
  end: AtomicU64,
  stride_since: AtomicU64,
  king_busy: AtomicU64,
  /// when the recursion's home pace last got better (`ns`; 0: not in this flight)
  gain: AtomicU64,
  /// the universe's interrupt, and whether this challenger raised it
  interrupt: Arc<AtomicBool>,
  raised: AtomicBool,
  /// how much faster the challenger has to be (the bits of an `f64`)
  margin: AtomicU64,
  // -- the recursion's flight --
  /// after this time ([`ns`]) it parks at its next landing, if it landed since `shown`
  due: AtomicU64,
  landings: AtomicU64,
  shown: AtomicU64,
  /// the step in progress: its serial, its length (log2), when it began ([`ns`]; 0: none), and
  /// the nanoseconds it may take
  serial: AtomicU64,
  step_k: AtomicU32,
  began: AtomicU64,
  limit: AtomicU64,
  /// the serial of a step that is over its limit ([`Core::flight_watch`])
  over: AtomicU64,
  /// a linear challenger did not take the copy for its size
  refused: AtomicBool,
  /// a challenger on the device stands where its grid ends: it goes no further by itself, and
  /// is judged where it stands
  spent: AtomicBool,
  /// a copy of the state at its next landing is wanted (what the challenger takes: `ask`), and
  /// the copy, until the trial takes it
  copy: AtomicBool,
  ask: Mutex<Option<CopyAsk>>,
  copied: Mutex<Option<Copied>>,
  /// its memo: reclaims so far, the bytes the last one kept, the bytes and nodes it holds
  reclaims: AtomicU64,
  kept: AtomicU64,
  bytes: AtomicU64,
  nodes: AtomicU64,
  tiles: AtomicU64,
  /// the seconds a generation took its last step (the bits of an `f64`; 0: none)
  pace: AtomicU64,
  /// its pace at its settled length changed
  changed: AtomicBool,
  /// it holds the universe's state
  king: AtomicBool,
}

/// Why a trial ended without a new king, for the rest that follows [3].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ended {
  /// the challenger ran: it lost, or failed on its way
  Ran,
  /// the challenger does not take a state of this size (its box, its blocks, its memory): a
  /// state it does not take now is seldom one it takes a moment later
  Refused,
  /// the trial did not come about for the moment's sake: no engine, no copy in time, a walk the
  /// universe did not wait for, an odd generation of an alternating rule
  Missed,
}

/// What a trial asks of the king's flight [3]: its state at its next landing, where the
/// challenger takes such a state.
struct CopyAsk {
  /// live blocks of 64×64 cells, at the most
  max_blocks: usize,
  /// whether the challenger holds a state whose live blocks span `(w, h)` cells
  takes: Box<dyn Fn(u64, u64) -> bool + Send>,
}

/// The recursion's copy of its state at a landing, for a trial: the blocks, or why there are
/// none; and the time it took the king's thread.
struct Copied {
  at: u64,
  busy: u64,
  rows: std::result::Result<Rows, Ended>,
  took: Duration,
}

/// Whether the events hold a state whose live blocks span `(w, h)` cells: they keep a state per
/// cell of the box.
fn events_take(w: u64, h: u64) -> bool {
  (w as u128 + 256) * (h as u128 + 256) <= 1 << 24
}

/// The king's state at a landing as blocks for a trial [3], or why not. The box is looked at
/// first (along the quadtree's edges, not through what lives in it): a challenger that does not
/// take it costs the king no copy. The walk ends when the universe wants the engine.
fn flight_copy(h: &mut Hold, sh: &Shared, ask: &CopyAsk) -> std::result::Result<Rows, (&'static str, Ended)> {
  if h.e.a > 6 {
    return Err(("its tiles are larger than a block", Ended::Refused));
  }
  let r = h.root;
  // (the empty node of every level at hand: an empty node is told by its ID)
  h.e.empty(r.level);
  if let Some((x0, y0, x1, y1)) = h.e.bbox(r.id, r.level, r.x, r.y) {
    let blocks = |a: i64, b: i64| (((b - 1).div_euclid(64) - a.div_euclid(64) + 1) * 64) as u64;
    if !(ask.takes)(blocks(x0, x1), blocks(y0, y1)) {
      return Err(("a box larger than the challenger takes", Ended::Refused));
    }
  }
  let mut left = false;
  let mut leave = || {
    left = sh.hold.load(SeqCst) || sh.stop.load(SeqCst);
    left
  };
  match tree_rows(&mut h.e, r, h.p.planes, ask.max_blocks, &mut leave) {
    Some(rows) => Ok(rows),
    None if left => Err(("the engine was wanted before the copy was made", Ended::Missed)),
    None => Err(("more blocks than a trial takes", Ended::Refused)),
  }
}

impl Shared {
  fn new(interrupt: Arc<AtomicBool>) -> Arc<Shared> {
    Arc::new(Shared {
      at: AtomicU64::new(0),
      target: AtomicU64::new(0),
      busy: AtomicU64::new(0),
      running: AtomicBool::new(false),
      parked: AtomicBool::new(false),
      failed: AtomicBool::new(false),
      done: AtomicBool::new(false),
      stop: AtomicBool::new(false),
      hold: AtomicBool::new(false),
      cancel: Arc::new(AtomicBool::new(false)),
      error: Mutex::new(None),
      waiter: Mutex::new(None),
      striding: AtomicBool::new(false),
      end: AtomicU64::new(0),
      stride_since: AtomicU64::new(0),
      king_busy: AtomicU64::new(0),
      interrupt,
      raised: AtomicBool::new(false),
      gain: AtomicU64::new(0),
      margin: AtomicU64::new(1.125f64.to_bits()),
      due: AtomicU64::new(u64::MAX),
      landings: AtomicU64::new(0),
      shown: AtomicU64::new(0),
      serial: AtomicU64::new(0),
      step_k: AtomicU32::new(0),
      began: AtomicU64::new(0),
      limit: AtomicU64::new(u64::MAX),
      over: AtomicU64::new(0),
      refused: AtomicBool::new(false),
      spent: AtomicBool::new(false),
      copy: AtomicBool::new(false),
      ask: Mutex::new(None),
      copied: Mutex::new(None),
      reclaims: AtomicU64::new(0),
      kept: AtomicU64::new(0),
      bytes: AtomicU64::new(0),
      nodes: AtomicU64::new(0),
      tiles: AtomicU64::new(0),
      pace: AtomicU64::new(0),
      changed: AtomicBool::new(false),
      king: AtomicBool::new(false),
    })
  }

  fn wake(&self) {
    if let Some(t) = self.waiter.lock().unwrap().as_ref() {
      t.unpark();
    }
  }

  /// A challenger that stands at the end of the king's stride, or past it, while the king is
  /// still running it: once the king has run longer since the copy than the challenger by the
  /// margin, the challenger has won [3], and ends the stride.
  fn finish_first(&self, at: u64) {
    if !self.striding.load(SeqCst) || at < self.end.load(SeqCst) || self.raised.load(SeqCst) {
      return;
    }
    let king = self.king_busy.load(SeqCst) + ns().saturating_sub(self.stride_since.load(SeqCst));
    if king as f64 >= f64::from_bits(self.margin.load(SeqCst)) * self.busy.load(SeqCst) as f64 && self.striding.load(SeqCst) {
      self.raised.store(true, SeqCst);
      self.interrupt.store(true, SeqCst);
    }
  }
}

/// A linear engine, out of the universe while it is a challenger.
enum Eng {
  #[cfg(target_arch = "x86_64")]
  Tiles(Box<cpu::tiles::Tiles>),
  Sparse(Box<cpu::sparse::Sparse>),
  #[cfg(feature = "gpu")]
  Gpu(Box<crate::gpu::GpuCore>),
}

/// A linear challenger: its thread and its engine, which the thread holds the slot's lock for
/// while it runs and the universe takes from the slot.
struct Lane {
  kind: EngineKind,
  sh: Arc<Shared>,
  slot: Arc<Mutex<Option<Eng>>>,
  worker: Worker,
}

impl Lane {
  fn stop(&self) {
    self.sh.stop.store(true, SeqCst);
    self.worker.thread.unpark();
  }
  fn done(&self) -> bool {
    self.sh.done.load(SeqCst)
  }
  fn wait(&self) {
    if !self.done() {
      // (the universe waits for it: the priority of the universe's thread meanwhile)
      self.worker.priority(crate::prio::current());
    }
    while !self.done() {
      self.worker.thread.unpark();
      std::thread::sleep(Duration::from_micros(200));
    }
  }
}

/// Everything an engine's thread needs to know.
#[derive(Clone, Copy)]
struct Params {
  planes: usize,
  alternates: bool,
  align: usize,
  min_level: usize,
  host_threads: usize,
  plain_threads: usize,
  memory_limit: u64,
  memory: crate::tuning::Memory,
  trials: crate::tuning::Trials,
}

impl Params {
  /// The bytes the memo may grow to [6]: the limit less the place of a rebuild's copy.
  fn room(&self, kept: u64) -> u64 {
    room_of(self.memory_limit, kept, self.memory.least_room)
  }
}

/// Λ = max(L − min(K̂, L/2), K̂ + λL), with K̂ = L/8 before the first reclaim and λ the least
/// share of the limit a reclaim leaves free [6]: the limit less the place of a rebuild's copy,
/// and where the kept set leaves less than λL of that, λL beside the kept set (the universe
/// does not fit the limit, and the memo runs over it by what the steps need at the least).
pub(super) fn room_of(limit: u64, kept: u64, least: f64) -> u64 {
  let kept = if kept == 0 { limit / 8 } else { kept };
  (limit - kept.min(limit / 2)).max(kept.saturating_add((limit as f64 * least) as u64))
}

/// The most a reclaim keeps for its worth, beyond the roots' own nodes [6]: what leaves the
/// rebuild's copy its place and the least room twice over, `L/2 − 2 λ L`.
pub(crate) fn keep_most(limit: u64, least: f64) -> u64 {
  if limit == u64::MAX {
    return u64::MAX;
  }
  (limit / 2).saturating_sub((2.0 * least * limit as f64) as u64)
}

/// A reclaim that kept `kept` bytes left less than the least share of the limit free within the
/// limit [6]: with the results kept, they are dropped in a second pass.
pub(super) fn crowded(limit: u64, kept: u64, least: f64) -> bool {
  (limit - kept.min(limit / 2)).saturating_sub(kept) < (limit as f64 * least) as u64
}

/// A linear challenger's thread: the copy into its engine, then generations until it is stopped,
/// stands at its target, or fails.
fn linear_main(slot: Arc<Mutex<Option<Eng>>>, p: Params, f: u64, src: Arc<Source>, sh: Arc<Shared>) {
  let fail = |sh: &Shared, why: String| {
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: the challenger gives up: {why}"));
    }
    sh.failed.store(true, SeqCst);
  };
  let t0 = Instant::now();
  let mut guard = slot.lock().unwrap();
  let eng = guard.as_mut().expect("the challenger's engine");
  let rows = src.rows();
  let loaded: std::result::Result<(), String> = match eng {
    #[cfg(target_arch = "x86_64")]
    Eng::Tiles(t) => {
      t.clear();
      for (s, &(bx, by)) in rows.pos.iter().enumerate() {
        let i = t.tile_at(bx, by);
        let b = rows.block(s);
        for k in 0..p.planes {
          t.plane_mut(i, k).copy_from_slice(&b[k * 64..(k + 1) * 64]);
        }
      }
      t.prepare();
      if t.memory_bytes() > p.memory_limit / 4 {
        Err(format!("{} tiles are more than plain cells are for", t.len()))
      } else {
        Ok(())
      }
    }
    Eng::Sparse(e) => {
      let mut bbox = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
      for &(bx, by) in &rows.pos {
        bbox = (bbox.0.min(bx as i64 * 64), bbox.1.min(by as i64 * 64), bbox.2.max(bx as i64 * 64 + 64), bbox.3.max(by as i64 * 64 + 64));
      }
      if rows.pos.is_empty() {
        bbox = (0, 0, 64, 64);
      }
      if !events_take((bbox.2 - bbox.0) as u64, (bbox.3 - bbox.1) as u64) {
        Err("a box larger than the events are for".into())
      } else {
        e.load(bbox, &mut |put| {
          for s in 0..rows.pos.len() {
            let (bx, by) = rows.pos[s];
            let b = rows.block(s);
            for y in 0..64usize {
              let mut any = (0..p.planes).fold(0u64, |a, k| a | b[k * 64 + y]);
              while any != 0 {
                let x = any.trailing_zeros() as usize;
                any &= any - 1;
                let state = (0..p.planes).fold(0u8, |a, k| a | ((((b[k * 64 + y] >> x) & 1) as u8) << k));
                put(bx as i64 * 64 + x as i64, by as i64 * 64 + y as i64, state);
              }
            }
          }
        });
        Ok(())
      }
    }
    #[cfg(feature = "gpu")]
    Eng::Gpu(g) => {
      g.set_horizon(4096);
      match g.load_rows(&rows.pos, &rows.rows, f) {
        Ok(true) => Ok(()),
        Ok(false) => Err("a grid larger than a run of strides keeps on the GPU".into()),
        Err(err) => {
          *sh.error.lock().unwrap() = Some(err.to_string());
          Err(err.to_string())
        }
      }
    }
  };
  // (a state of a size the engine is not for; an error of the device is the moment's)
  sh.refused.store(loaded.is_err() && sh.error.lock().unwrap().is_none(), SeqCst);
  let blocks = rows.pos.len();
  // (the last to let go of the copy hands its buffer back for the next one)
  drop(src);
  let clear = |eng: &mut Eng| match eng {
    #[cfg(feature = "gpu")]
    Eng::Gpu(g) => g.invalidate(),
    #[cfg(target_arch = "x86_64")]
    Eng::Tiles(t) => t.clear(),
    Eng::Sparse(e) => e.release(),
  };
  if let Err(why) = loaded {
    fail(&sh, why);
    clear(eng);
    drop(guard);
    sh.done.store(true, SeqCst);
    sh.wake();
    return;
  }
  // (its handicap: the time the copy took to become its own)
  sh.busy.fetch_add(t0.elapsed().as_nanos() as u64, SeqCst);
  crate::trace::part(crate::trace::Part::Conversion, t0.elapsed());
  if tracing() {
    crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: the challenger took the state of generation {f} ({blocks} blocks of 64x64) in {:.3} ms", t0.elapsed().as_secs_f64() * 1e3));
  }
  let mut at = f;
  sh.at.store(at, SeqCst);
  sh.running.store(true, SeqCst);
  drop(guard);
  // generations per run: about a millisecond's, so that the universe gets the engine soon
  let mut chunk = 1u64;
  let mut spent = false;
  loop {
    if sh.stop.load(SeqCst) {
      break;
    }
    if sh.hold.load(SeqCst) {
      // (the universe takes the engine from the slot)
      sh.parked.store(true, SeqCst);
      std::thread::park_timeout(Duration::from_micros(200));
      continue;
    }
    if spent {
      // (it stands where its grid ends until the universe has judged it [3])
      sh.parked.store(true, SeqCst);
      sh.finish_first(at);
      std::thread::park_timeout(Duration::from_millis(1));
      continue;
    }
    let goal = sh.target.load(SeqCst);
    if goal <= at {
      sh.parked.store(true, SeqCst);
      sh.finish_first(at);
      std::thread::park_timeout(Duration::from_millis(1));
      continue;
    }
    let mut guard = slot.lock().unwrap();
    let Some(eng) = guard.as_mut() else { break };
    if sh.stop.load(SeqCst) || sh.hold.load(SeqCst) {
      continue;
    }
    sh.parked.store(false, SeqCst);
    let t = Instant::now();
    let left = goal - at;
    let ran = match eng {
      #[cfg(target_arch = "x86_64")]
      Eng::Tiles(tl) => {
        let ran = tl.run_until(left.min(chunk), at, p.plain_threads, None, Some(&sh.stop));
        if tl.memory_bytes() > p.memory_limit / 4 {
          fail(&sh, "plain cells outgrew what they are for".into());
        }
        ran
      }
      Eng::Sparse(e) => {
        let ran = e.run(left.min(chunk), Some(&sh.stop));
        if e.memory_bytes() > p.memory_limit / 4 || e.area() > 1 << 25 {
          fail(&sh, "the events outgrew what they are for".into());
        }
        ran
      }
      #[cfg(feature = "gpu")]
      // (a challenger's epochs are read one by one: its generations are what it ran when the
      // universe judges it)
      Eng::Gpu(g) => match g.dense_epoch_alone(left, at, false) {
        Ok((ran, _, _)) => {
          if g.outgrown() {
            // its grid has no room for another run: what it ran counts, and the universe judges
            // it where it stands. (Given up here, a challenger 27 times as fast as the king lost
            // whenever its 5 ms ended before the king's stride did:
            // research/logs/2026-12-12/bench-ui/v5-c006-1 to 5.)
            if tracing() {
              crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: the challenger stands at {}: the GPU's grid outgrew a run of strides", at + ran));
            }
            spent = true;
            sh.spent.store(true, SeqCst);
          }
          ran
        }
        Err(err) => {
          *sh.error.lock().unwrap() = Some(err.to_string());
          fail(&sh, err.to_string());
          0
        }
      },
    };
    let dt = t.elapsed();
    sh.busy.fetch_add(dt.as_nanos() as u64, SeqCst);
    at += ran;
    sh.at.store(at, SeqCst);
    drop(guard);
    sh.finish_first(at);
    if dt < Duration::from_micros(500) && chunk < 1 << 16 {
      chunk *= 2;
    } else if dt > Duration::from_millis(2) && chunk > 1 {
      chunk /= 2;
    }
    if sh.failed.load(SeqCst) || (ran == 0 && !sh.stop.load(SeqCst)) {
      break;
    }
  }
  // what it holds is let go of here, not on the universe's thread (a GPU's grid that outgrew a
  // run of strides takes milliseconds to free); under the lock, with the flag that keeps the
  // universe from taking an engine that holds nothing any more
  let mut guard = slot.lock().unwrap();
  sh.failed.store(true, SeqCst);
  sh.parked.store(false, SeqCst);
  if let Some(eng) = guard.as_mut() {
    clear(eng);
  }
  drop(guard);
  sh.done.store(true, SeqCst);
  sh.wake();
}

// ---- the recursion's flight -------------------------------------------------------------------

/// An excursion above the home length [5]: the seconds it lost so far against the home pace,
/// and the length and pace of its last step (the home's before its first).
#[derive(Clone, Copy, Debug)]
struct Out {
  loss: f64,
  at: u32,
  last: f64,
  /// its last step made the pace better: the next is taken however long it stands
  paid: bool,
}

/// The length of the recursion's steps [5]: a home length, the shortest with the best pace
/// `τ(k) / 2^k` known (the seconds a generation costs at steps of `2^k`), and excursions above
/// it, each step twice the one before as Golly's hyperspeed takes them, for as long as what they
/// lose against the home pace stays within an allowance that grows with the time flown.
#[derive(Clone, Debug)]
pub(crate) struct Climb {
  /// the exponent of the next step
  pub(super) k: u32,
  /// the home length and its pace (0: not known yet)
  home: u32,
  pace: f64,
  /// home steps in a row off the pace by a factor of two
  off: u32,
  /// the excursion under way
  out: Option<Out>,
  /// the step at `k` is a probe one below home; the next slot begins with one
  down: bool,
  down_next: bool,
  /// the seconds of its steps since the climb began, and those at which the next excursion may
  /// begin
  flown: f64,
  next_at: f64,
  /// a display shows this flight: a step that is not known to pay stands the generation still
  /// no longer than the stand allows
  watched: bool,
  /// the longest step the memory holds while it stands: the exponent, until when, the wait that
  /// set it, and when it was set [6]
  ceiling: Option<(u32, Instant, Duration, Instant)>,
  /// steps given up at their limit in a row
  given_up: u32,
  /// the home pace got better since this was last asked ([`Climb::take_gained`])
  gained: bool,
  /// the seconds of the attempts at the step of `2^spent_k` that were left for the universe
  /// before they landed: its next attempt counts them (it finds their work in the memo)
  spent: f64,
  spent_k: u32,
  /// the memory's rent [5]: the seconds a reclaim takes per byte of the memo's room filled
  /// since the one before (0: no reclaim yet), the bytes filled since the last reclaim, and what
  /// the next landing's step is charged beside its own time (the rent of the bytes it filled,
  /// less the reclaims that fell into it)
  rent: f64,
  filled: u64,
  charge: f64,
}

/// `GHL_CLIMB=double`: every step twice the one before whatever it cost, as Golly's hyperspeed
/// has it. Not a way to run: what a step of each length costs on a pattern is read from it
/// (with `GHL_TRACE_STEPS`, a line a landing).
fn climb_doubles() -> bool {
  static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
  *ON.get_or_init(|| std::env::var("GHL_CLIMB").is_ok_and(|v| v == "double"))
}

/// `GHL_TRACE_STEPS`: a traced line for every landing of a flight, not only the long ones.
fn trace_steps() -> bool {
  static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
  *ON.get_or_init(|| std::env::var_os("GHL_TRACE_STEPS").is_some())
}

/// The shortest step the recursion takes: 64 generations (a shorter one costs it every cell).
pub(crate) const MIN_STEP: u32 = 6;

/// The seconds `2^k` generations take at `pace`.
fn span(pace: f64, k: u32) -> f64 {
  pace * (1u64 << k.min(62)) as f64
}

impl Climb {
  /// A climb that begins at `2^k`. `watched`: a display shows the flight (a king's; a
  /// challenger's steps are seen by nobody).
  pub(crate) fn new(k: u32, watched: bool) -> Climb {
    let k = k.clamp(MIN_STEP, 62);
    Climb { k, home: k, pace: 0.0, off: 0, out: None, down: false, down_next: false, flown: 0.0, next_at: 0.0, watched, ceiling: None, given_up: 0, gained: false, spent: 0.0, spent_k: 0, rent: 0.0, filled: 0, charge: 0.0 }
  }

  /// A display shows the flight from here on, or does no more.
  pub(crate) fn watch(&mut self, watched: bool) {
    self.watched = watched;
  }

  /// What an excursion may lose against the home pace: a share of the time flown. Any, for a
  /// flight nobody is shown: a challenger doubles its step for as long as its trial lasts, as
  /// Golly's hyperspeed does (what it loses is its own time, and the king runs on).
  fn allowance(&self, t: &crate::tuning::Trials) -> f64 {
    if self.watched {
      (t.allowance * self.flown).max(t.still.as_secs_f64())
    } else {
      f64::INFINITY
    }
  }

  /// A step filled `bytes` of the memo's room (the part of it before a reclaim, or after its
  /// last).
  pub(crate) fn fill(&mut self, bytes: u64) {
    self.filled = self.filled.saturating_add(bytes);
  }

  /// A reclaim took `took`: the rent follows what it cost per byte filled since the one before
  /// (a quarter of the difference).
  pub(crate) fn reclaimed(&mut self, took: Duration) {
    let r = took.as_secs_f64() / self.filled.max(1 << 20) as f64;
    self.rent = if self.rent == 0.0 { r } else { self.rent + (r - self.rent) * 0.25 };
    self.filled = 0;
  }

  /// The step that lands next filled `bytes` in all, and reclaims took `reclaims` of its time:
  /// it is charged the rent of its bytes in their place.
  pub(crate) fn rented(&mut self, bytes: u64, reclaims: Duration) {
    self.charge = self.rent * bytes as f64 - reclaims.as_secs_f64();
  }

  /// The step at `k` was left for the universe after `took`, to be taken again: the next
  /// attempt's time says nothing without this one's.
  pub(crate) fn left(&mut self, took: Duration) {
    if self.spent_k != self.k {
      self.spent = 0.0;
      self.spent_k = self.k;
    }
    self.spent += took.as_secs_f64();
  }

  /// The step at `k` was attempted before ([`Climb::left`]).
  pub(crate) fn retaking(&self) -> bool {
    self.spent > 0.0 && self.spent_k == self.k
  }

  /// The seconds of the attempts before this one at the step of `2^k`, counted once.
  fn take_spent(&mut self, k: u32) -> f64 {
    let s = if self.spent_k == k { self.spent } else { 0.0 };
    self.spent = 0.0;
    s
  }

  /// The longest a step that is not known to pay may stand the generation still.
  fn stand(&self, t: &crate::tuning::Trials) -> f64 {
    if self.watched {
      (t.stand * self.flown).max(t.still.as_secs_f64())
    } else {
      f64::INFINITY
    }
  }

  /// The longest step now: what is left to the target allows `most`, the memory its ceiling.
  fn most(&mut self, most: u32, now: Instant) -> u32 {
    match self.ceiling {
      Some((c, until, ..)) if now < until => most.min(c),
      Some(_) => {
        self.ceiling = None;
        most
      }
      None => most,
    }
  }

  /// Home again: no excursion, no probe.
  fn go_home(&mut self) {
    self.out = None;
    self.down = false;
    self.k = self.home;
  }

  /// The exponent of the next step, `most` at the most (which is [`MIN_STEP`] at the least).
  pub(crate) fn next(&mut self, most: u32, now: Instant, t: &crate::tuning::Trials) -> u32 {
    let most = self.most(most, now).max(MIN_STEP);
    if most < self.home {
      // (the target is near, or the memory holds no longer step: what is known of the home
      // length stays for when it is back)
      self.out = None;
      self.down = false;
      self.k = most;
      return most;
    }
    if self.out.is_some() || self.down {
      if self.k > most {
        self.go_home();
      }
      return self.k;
    }
    self.k = self.home;
    if climb_doubles() || self.pace == 0.0 || self.flown < self.next_at {
      return self.k;
    }
    // a slot: every other one begins with a probe below home; then the excursion above it
    if self.down_next && self.home > MIN_STEP {
      self.down_next = false;
      self.down = true;
      self.k = self.home - 1;
      return self.k;
    }
    if self.home < most && span(self.pace, self.home + 1) <= self.stand(t) {
      self.down_next = true;
      self.out = Some(Out { loss: 0.0, at: self.home, last: self.pace, paid: false });
      self.k = self.home + 1;
    }
    self.k
  }

  /// What the next step is expected to take: its length at the home pace, on an excursion at
  /// the pace of the step before (an even pace: a memo that knows the content makes the step
  /// shorter than this). `None`: nothing to go by.
  pub(crate) fn expect(&self) -> Option<Duration> {
    let pace = match self.out {
      Some(o) => o.last,
      None => self.pace,
    };
    (pace > 0.0).then(|| Duration::try_from_secs_f64(span(pace, self.k)).unwrap_or(Duration::MAX))
  }

  /// The time the next step may take before it is given up: four times what it is expected to
  /// take, 50 ms at the least. `None`: any (nothing to go by).
  pub(crate) fn limit(&self, t: &crate::tuning::Trials) -> Option<Duration> {
    // (a challenger's steps are limited by its trial alone)
    if climb_doubles() || !self.watched {
      return None;
    }
    let e = self.expect()?.as_secs_f64() * t.deadline.1;
    Some(Duration::try_from_secs_f64(e).unwrap_or(Duration::MAX).max(t.deadline.0))
  }

  /// The home pace got better since this was last asked.
  pub(crate) fn take_gained(&mut self) -> bool {
    std::mem::take(&mut self.gained)
  }

  /// A step of `2^k` generations landed after `took` (`plain`: nothing but the step was in that
  /// time: no reclaim, no part of it done before). `most`: the longest step that may follow.
  /// `true` when the pace at the home length changed by a factor of two, twice in a row [3].
  pub(crate) fn landed(&mut self, took: Duration, plain: bool, most: u32, now: Instant, t: &crate::tuning::Trials) -> bool {
    let k = self.k;
    let now_secs = took.as_secs_f64().max(1e-9);
    // (with the attempts that were left for the universe, and the memory's rent in place of the
    // reclaims that fell into it: what the length cost)
    let secs = (now_secs + self.take_spent(k) + std::mem::take(&mut self.charge)).max(1e-9);
    let p = secs / (1u64 << k) as f64;
    self.flown += now_secs;
    self.given_up = 0;
    let most = self.most(most, now).max(MIN_STEP);
    if climb_doubles() {
      self.home = (k + 1).min(most);
      self.pace = p;
      self.k = self.home;
      return false;
    }
    let eps = t.climb;
    if self.down {
      // a probe below home: the shorter step is the better one where it costs less a generation
      self.down = false;
      if self.pace > 0.0 && p <= self.pace * (1.0 - eps) {
        self.home = k;
        self.pace = p;
        self.gained = true;
        // (and shorter still? the next slot asks, at once)
        self.down_next = true;
        self.next_at = self.flown;
      }
      self.k = self.home;
      return false;
    }
    if let Some(mut o) = self.out {
      // a step of an excursion: what it took (a reclaim in it too: that is what the length
      // costs) against what the home pace makes of its generations
      o.loss += secs - span(self.pace, k);
      // the factor the pace changed by per doubling since the step before
      let rho = (p / o.last).powf(1.0 / (k - o.at).max(1) as f64);
      if p <= self.pace * (1.0 - eps) {
        // a better pace: this is home, and the climb goes on from it
        self.home = k;
        self.pace = p;
        self.off = 0;
        self.gained = true;
        self.next_at = self.flown;
        o = Out { loss: 0.0, at: k, last: p, paid: true };
      } else if o.loss > self.allowance(t) {
        // it lost more than it may: home, and the next one once twice the time was flown
        self.go_home();
        self.next_at = 2.0 * self.flown;
        return false;
      } else {
        o = Out { loss: o.loss, at: k, last: p, paid: false };
      }
      let up = (k + if rho <= 0.6 { 2 } else { 1 }).min(most);
      if up > k && (o.paid || span(o.last, up) <= self.stand(t)) {
        self.out = Some(o);
        self.k = up;
      } else {
        // no longer step now: there is none, or it would stand the generation still for longer
        // than the stand allows until more time was flown
        self.go_home();
        self.next_at = if up > k && t.stand > 0.0 { (span(o.last, up) / t.stand).max(self.flown) } else { 2.0 * self.flown };
      }
      return false;
    }
    if k != self.home {
      // (a step below home, by a bound: it says nothing of the home pace)
      return false;
    }
    if self.pace == 0.0 {
      // the first step at home: the pace to go by, and an excursion at once
      self.pace = p;
      self.next_at = self.flown;
      return false;
    }
    if !plain {
      // a reclaim was in it, or a part of it was done before: what it cost goes into the pace
      // (its attempts, the memory's rent), and it says nothing of another content
      self.pace += (p - self.pace) * 0.25;
      return false;
    }
    if p > 2.0 * self.pace || p < 0.5 * self.pace {
      self.off += 1;
      if self.off >= 2 {
        // another content: its neighbours are asked again at once, the shorter first where the
        // pace got worse
        self.down_next = p > self.pace;
        self.pace = p;
        self.off = 0;
        self.next_at = self.flown;
        return true;
      }
    } else {
      self.off = 0;
      self.pace += (p - self.pace) * 0.25;
    }
    false
  }

  /// The step was given up at its limit after `took`: an excursion ends there; a home step is
  /// followed by shorter ones, by 1, 2, 4, 8 exponents for steps given up in a row.
  pub(crate) fn gave_up(&mut self, took: Duration) {
    self.flown += took.as_secs_f64();
    self.spent = 0.0;
    self.charge = 0.0;
    if self.out.is_some() || self.down {
      self.go_home();
      self.next_at = 2.0 * self.flown;
      return;
    }
    self.given_up += 1;
    self.home = self.k.min(self.home).saturating_sub(1 << (self.given_up - 1).min(3)).max(MIN_STEP);
    self.pace = 0.0;
    self.off = 0;
    self.go_home();
  }

  /// The memo dropped results it had: what a step costs is not known any more.
  pub(crate) fn forgot(&mut self) {
    self.pace = 0.0;
    self.off = 0;
    self.go_home();
  }

  /// The step did not fit the memory twice [6]: `by` exponents less, for a while.
  pub(crate) fn lower_ceiling(&mut self, by: u32, now: Instant, t: &crate::tuning::Trials) {
    let wait = match self.ceiling {
      Some((_, _, w, set)) if now.duration_since(set) < w * 2 => (w * 2).min(t.ceiling.1),
      _ => t.ceiling.0,
    };
    let c = self.k.saturating_sub(by.max(1)).max(MIN_STEP);
    self.ceiling = Some((c, now + wait, wait, now));
    if c < self.home {
      self.home = c;
      self.pace = 0.0;
      self.off = 0;
    }
    self.go_home();
    self.next_at = self.next_at.max(2.0 * self.flown);
  }
}

/// The recursion out of the universe: its engine with the universe's kept states (a reclaim
/// renumbers them all), the root it stands at, and what its flight goes by.
struct Hold {
  e: Box<Engine>,
  marks: Vec<Option<Mark>>,
  root: Root,
  climb: Climb,
  /// the bytes its last reclaim kept (0: none yet)
  kept: u64,
  /// a state to take first, and its generation (a challenger's)
  load: Option<(Arc<Source>, u64)>,
  /// a reclaim in parts under way: it is carried on here, and goes home with the engine
  job: Option<ReclaimJob>,
  /// the next step says nothing of its length's pace: it follows a reclaim, or is a step taken
  /// again after it was given up for the universe
  retake: bool,
  p: Params,
}

/// The recursion's flight: its thread, which stays from flight to flight, and where its engine
/// is.
struct Flight {
  sh: Arc<Shared>,
  slot: Arc<Mutex<Option<Box<Hold>>>>,
  worker: Worker,
  /// the engine is out of the universe
  out: bool,
  /// it holds the universe's state (else: it is the challenger of the trial)
  king: bool,
  /// what the universe counted of it when it left: nanoseconds it ran, reclaims
  seen: (u64, u64),
}

/// Reclaim the memo around the flight's root and the kept states [6], in parts of two
/// milliseconds between which the universe may take the engine: `false` when it wanted it
/// meanwhile (the reclaim goes along, and is carried on wherever the engine is next).
fn flight_reclaim(h: &mut Hold, sh: &Shared) -> bool {
  let limit = h.p.memory_limit;
  let begin = |h: &Hold, keep_results: bool| {
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Reclaim, format!("flight: reclaim begins (results {}): {} bytes held, {} nodes", if keep_results { "kept" } else { "dropped" }, h.e.memory_bytes(), h.e.total_nodes()));
    }
    ReclaimJob { job: reclaim::Job::new(&h.e, &reclaim_roots(&h.root, &h.marks), keep_results, false).budget(keep_most(limit, h.p.memory.least_room)), keep_results, began: Instant::now(), spent: Duration::ZERO, turns: 0 }
  };
  loop {
    if h.job.as_ref().is_some_and(|rj| rj.job.stale(&h.e, &reclaim_roots(&h.root, &h.marks))) {
      h.job = None;
    }
    if h.job.is_none() {
      if sh.king.load(SeqCst) {
        // (the state kept for a lost GPU is the one the flight stands at: no older one is kept)
        let at = sh.at.load(SeqCst);
        if let Some(m) = h.marks.iter_mut().flatten().find(|m| m.serial == ANCHOR) {
          *m = Mark { root: h.root, generation: at, serial: ANCHOR };
        }
      }
      h.job = Some(begin(h, true));
    }
    let done = loop {
      if sh.stop.load(SeqCst) || sh.hold.load(SeqCst) {
        return false;
      }
      let rj = h.job.as_mut().expect("a reclaim");
      let t = Instant::now();
      let done = rj.job.run(&mut h.e, Some(t + Duration::from_millis(2)));
      rj.spent += t.elapsed();
      crate::trace::part(crate::trace::Part::Reclaim, t.elapsed());
      rj.turns += 1;
      if let Some(done) = done {
        break done;
      }
    };
    let (map, stats) = done;
    let rj = h.job.take().expect("a reclaim");
    h.root.id = map.node(h.root.level, h.root.id);
    for m in h.marks.iter_mut().flatten() {
      m.root.id = map.node(m.root.level, m.root.id);
    }
    let map_bytes = map.bytes();
    reclaim::drop_later(map, map_bytes);
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Reclaim, format!("flight: reclaim done (results {}): {:.3} ms in {} parts, nodes {} -> {}, {} bytes kept", if rj.keep_results { "kept" } else { "dropped" }, rj.spent.as_secs_f64() * 1e3, rj.turns, stats.nodes_before, stats.nodes_after, h.e.memory_bytes()));
    }
    if rj.keep_results && crowded(limit, h.e.memory_bytes(), h.p.memory.least_room) {
      // the results keep too much alive: a pass that drops them as well (and what a step costs
      // is not known any more)
      h.climb.forgot();
      h.job = Some(begin(h, false));
      continue;
    }
    h.kept = h.e.memory_bytes();
    h.retake = true;
    sh.kept.store(h.kept, SeqCst);
    sh.reclaims.fetch_add(1, SeqCst);
    return true;
  }
}

/// How a step's attempt ended.
enum StepEnd {
  Landed,
  /// over its limit
  Over,
  /// the universe wants the engine, or the thread is to end: the step is taken again
  Left,
}

/// The flight's thread: while its engine is in the slot and nobody wants it, steps after the
/// target [5], the memo reclaimed when a step does not fit [6].
fn flight_main(slot: Arc<Mutex<Option<Box<Hold>>>>, sh: Arc<Shared>) {
  let idle = Duration::from_millis(50);
  loop {
    if sh.stop.load(SeqCst) {
      break;
    }
    if sh.hold.load(SeqCst) {
      sh.parked.store(true, SeqCst);
      sh.wake();
      std::thread::park_timeout(idle);
      continue;
    }
    let mut guard = slot.lock().unwrap();
    let Some(h) = guard.as_mut() else {
      drop(guard);
      sh.parked.store(true, SeqCst);
      std::thread::park_timeout(idle);
      continue;
    };
    if sh.hold.load(SeqCst) || sh.stop.load(SeqCst) {
      continue;
    }
    let p = h.p;
    let t = p.trials;
    // a challenger takes the copy first
    if let Some((src, f)) = h.load.take() {
      let t0 = Instant::now();
      h.e.set_memory_limit(u64::MAX);
      let mut nodes = Vec::new();
      let mut left = false;
      {
        let rows = src.rows();
        nodes.reserve(rows.pos.len());
        for (s, &at) in rows.pos.iter().enumerate() {
          if s % 64 == 0 && (sh.stop.load(SeqCst) || sh.hold.load(SeqCst)) {
            left = true;
            break;
          }
          nodes.push((at, h.e.node_from_rows(rows.block(s))));
        }
      }
      drop(src);
      if left {
        sh.failed.store(true, SeqCst);
        continue;
      }
      let blocks = nodes.len();
      let (id, level, x, y) = h.e.root_from_blocks(nodes, p.align);
      h.root = grown(&mut h.e, Root { id, level, x, y }, p.min_level);
      sh.busy.fetch_add(t0.elapsed().as_nanos() as u64, SeqCst);
      crate::trace::part(crate::trace::Part::Conversion, t0.elapsed());
      sh.at.store(f, SeqCst);
      sh.running.store(true, SeqCst);
      if tracing() {
        crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: the recursion took the state of generation {f} ({blocks} blocks of 64x64) in {:.3} ms", t0.elapsed().as_secs_f64() * 1e3));
      }
    }
    if sh.failed.load(SeqCst) {
      drop(guard);
      sh.parked.store(true, SeqCst);
      sh.wake();
      std::thread::park_timeout(idle);
      continue;
    }
    // a reclaim that came along is carried on first
    if h.job.is_some() && !flight_reclaim(h, &sh) {
      continue;
    }
    let at = sh.at.load(SeqCst);
    // the king's state for a trial, at this landing [3]
    if sh.copy.swap(false, SeqCst) {
      let ask = sh.ask.lock().unwrap().take();
      if let Some(ask) = ask {
        let t0 = Instant::now();
        let rows = flight_copy(h, &sh, &ask);
        let took = t0.elapsed();
        crate::trace::part(crate::trace::Part::Copy, took);
        sh.busy.fetch_add(took.as_nanos() as u64, SeqCst);
        if tracing() {
          crate::trace::line(crate::trace::TraceKind::Flight, format!("flight: the copy for a trial at generation {at}: {} in {:.3} ms", rows.as_ref().map_or_else(|why| why.0.to_string(), |r| format!("{} blocks", r.pos.len())), took.as_secs_f64() * 1e3));
        }
        *sh.copied.lock().unwrap() = Some(Copied { at, busy: sh.busy.load(SeqCst), rows: rows.map_err(|why| why.1), took });
        sh.wake();
      }
    }
    let mut target = sh.target.load(SeqCst);
    if p.alternates {
      // (the recursion steps an alternating rule from even generations, by even steps)
      target &= !1;
    }
    let left = target.saturating_sub(at);
    let now = Instant::now();
    // it has landed since the universe last showed where it stands, and the frame is due, or the
    // next step would not land before it is: the universe shows this landing [7]
    let next = h.climb.expect().map_or(0, |d| d.as_nanos().min(u64::MAX as u128 / 4) as u64);
    let due = sh.landings.load(SeqCst) != sh.shown.load(SeqCst) && ns().saturating_add(next) >= sh.due.load(SeqCst);
    if left < 1 << MIN_STEP || due {
      // nothing of its own to do, or the universe shows where it stands
      drop(guard);
      sh.parked.store(true, SeqCst);
      sh.finish_first(at);
      sh.wake();
      std::thread::park_timeout(if due { idle } else { Duration::from_millis(1) });
      continue;
    }
    sh.parked.store(false, SeqCst);
    // (the climb's lengths alone, up to what is left: steps bound to the low bits of what is left,
    // so that the flight lands on its target exactly, stood at landings far ahead, as the bits a
    // long step leaves are stepped there on a state whose memo holds it for long steps alone (one
    // run in the window stood 44 s on one), and the leap came later; rooms that end on round
    // generations ([`crate::universe::round_landing`]) end the count at the leap without them,
    // 2026-12-18)
    let most = log2_floor(left).min(cpu::hl::MAX_STEP_LOG2 as u32);
    h.climb.watch(sh.king.load(SeqCst));
    let mut k = h.climb.next(most, now, &t);
    // (a step after a reclaim, or one taken again, may take what it takes: the memo holds less
    // than the pace was learned with)
    let again = std::mem::take(&mut h.retake) || h.climb.retaking();
    // (a step that is recorded says nothing of the pace either, and takes longer: on one thread, up
    // to as many times as there are threads)
    let recording = h.e.recording();
    h.e.begins_at(at);
    let limit = if again { None } else { h.climb.limit(&t).map(|d| if recording { d.saturating_mul(4) } else { d }) };
    let serial = sh.serial.fetch_add(1, SeqCst) + 1;
    sh.step_k.store(k, SeqCst);
    sh.limit.store(limit.map_or(u64::MAX, |d| d.as_nanos().min(u64::MAX as u128 / 2) as u64), SeqCst);
    sh.began.store(ns(), SeqCst);
    h.e.set_cancel(Some(sh.cancel.clone()));
    let t0 = Instant::now();
    // (tries: the times this step did not fit the memory; lifted: the shortest step does not fit,
    // and only the allocator limits it)
    let (mut tries, mut lifted, mut plain) = (0u32, false, !again && !recording);
    // (the lengths in a row that did not fit: the next is shorter by 1, 2, 4, 8 exponents)
    let mut shorter = 0u32;
    // (the bytes of the memo's room the step filled, counted from `mark`; the reclaims' time)
    let (mut made, mut mark, mut reclaiming) = (0u64, h.e.memory_bytes(), Duration::ZERO);
    let end = loop {
      h.e.set_step(k as usize);
      let bytes = if lifted { u64::MAX } else { p.room(h.kept) };
      h.e.set_memory_limit(bytes);
      let nodes_room = ((bytes.min(p.memory_limit) as f64 * p.memory.node_share) as u64).saturating_sub(h.e.nodes_created());
      let threads = crate::prio::pool(p.host_threads);
      let on_threads = threads >= 2 && h.e.can_step_on_threads() && nodes_room > 4 * p.memory.threads_after && h.e.spread(h.root.id, h.root.level, h.e.fork_level(), p.memory.threads_spread) >= p.memory.threads_spread;
      let budget = if on_threads {
        p.memory.threads_after
      } else if k <= p.memory.unbudgeted_k || lifted {
        u64::MAX
      } else {
        nodes_room.max(1 << 16)
      };
      h.e.set_node_budget(budget);
      let full = h.e.nodes_created().saturating_add(budget);
      let r = h.root;
      if let Some((id, level, x, y)) = h.e.step_root_fast(r.id, r.level, r.x, r.y, p.min_level) {
        h.root = Root { id, level, x, y };
        break StepEnd::Landed;
      }
      let cancelled = |sh: &Shared| sh.stop.load(SeqCst) || sh.hold.load(SeqCst) || sh.over.load(SeqCst) == serial;
      if on_threads && !cancelled(&sh) && !h.e.memory_short() {
        // the rest of the step on threads; what the one thread memoized stays
        let mut stepped = false;
        while h.e.memory_bytes() <= bytes {
          match h.e.step_root_par(r.id, r.level, r.x, r.y, p.min_level, threads, Some(&*sh.cancel), None) {
            cpu::par::ParStep::Done(id, level, x, y) => {
              h.root = Root { id, level, x, y };
              stepped = true;
              break;
            }
            cpu::par::ParStep::Cancelled => break,
            cpu::par::ParStep::Full | cpu::par::ParStep::Paused => {}
          }
          if h.e.memory_short() {
            break;
          }
        }
        if stepped {
          break StepEnd::Landed;
        }
      }
      if sh.stop.load(SeqCst) {
        break StepEnd::Left;
      }
      if sh.over.load(SeqCst) == serial {
        break StepEnd::Over;
      }
      if sh.hold.load(SeqCst) {
        break StepEnd::Left;
      }
      if h.e.memory_short() || h.e.nodes_created() >= full || on_threads {
        // the step does not fit: the memo is reclaimed here, at once, and the same step is taken
        // again (what it asked for is kept: it goes on from where it was)
        plain = false;
        let part = h.e.memory_bytes().saturating_sub(mark);
        made += part;
        h.climb.fill(part);
        let tr = Instant::now();
        let reclaimed = flight_reclaim(h, &sh);
        let dt = tr.elapsed();
        reclaiming += dt;
        mark = h.e.memory_bytes();
        if !reclaimed {
          break StepEnd::Left;
        }
        h.climb.reclaimed(dt);
        // (the step is taken again after the reclaim: the time it was allowed says nothing of
        // that)
        sh.limit.store(u64::MAX, SeqCst);
        tries += 1;
        if tries >= 2 {
          // its own working set does not fit
          if k <= 10 {
            lifted = true;
          } else {
            h.climb.lower_ceiling((1 << shorter.min(3)).min(k - 10), Instant::now(), &t);
            shorter += 1;
            k = h.climb.k;
            sh.step_k.store(k, SeqCst);
            tries = 0;
          }
        }
        continue;
      }
      // (given up for something that stands no more: a limit of the step before)
      sh.over.store(0, SeqCst);
      sh.cancel.store(false, SeqCst);
      if sh.stop.load(SeqCst) || sh.hold.load(SeqCst) {
        sh.cancel.store(true, SeqCst);
        break StepEnd::Left;
      }
    };
    sh.began.store(0, SeqCst);
    let took = t0.elapsed();
    sh.busy.fetch_add(took.as_nanos() as u64, SeqCst);
    sh.bytes.store(h.e.memory_bytes(), SeqCst);
    sh.nodes.store(h.e.total_nodes() as u64, SeqCst);
    sh.tiles.store(h.e.num_tiles() as u64, SeqCst);
    match end {
      StepEnd::Landed => {
        let at = at + (1u64 << k);
        let now = Instant::now();
        let left = target.saturating_sub(at);
        let most = if left >= 1 << MIN_STEP { log2_floor(left).min(cpu::hl::MAX_STEP_LOG2 as u32) } else { MIN_STEP };
        let part = h.e.memory_bytes().saturating_sub(mark);
        h.climb.fill(part);
        h.climb.rented(made + part, reclaiming);
        if h.climb.landed(took, plain && !h.e.memory_short(), most, now, &t) {
          sh.changed.store(true, SeqCst);
        }
        if h.climb.take_gained() {
          sh.gain.store(ns(), SeqCst);
        }
        if plain {
          sh.pace.store((took.as_secs_f64().max(1e-9) / (1u64 << k) as f64).to_bits(), SeqCst);
        }
        sh.at.store(at, SeqCst);
        sh.landings.fetch_add(1, SeqCst);
        if sh.over.swap(0, SeqCst) != 0 && !sh.hold.load(SeqCst) && !sh.stop.load(SeqCst) {
          // (given up at its limit as it landed)
          sh.cancel.store(false, SeqCst);
        }
        if (tracing() && took >= Duration::from_millis(20)) || trace_steps() {
          let text = format!(
            "flight: 2^{k} generations to {at} in {:.3} ms{}; next 2^{}; {} MB, {} nodes, {} reclaims",
            took.as_secs_f64() * 1e3,
            if plain { "" } else { " (not judged)" },
            h.climb.k,
            h.e.memory_bytes() >> 20,
            h.e.total_nodes(),
            sh.reclaims.load(SeqCst)
          );
          if trace_steps() && !crate::trace::printing() {
            // (`GHL_TRACE_STEPS` prints its lines without `GHL_TRACE`)
            eprintln!("{:10.3} {text}", trace_ms());
          }
          crate::trace::line_with(crate::trace::TraceKind::Flight, Some(took), Some(at), text);
        }
        drop(guard);
        sh.finish_first(at);
      }
      StepEnd::Over => {
        h.climb.gave_up(took);
        crate::trace::part(crate::trace::Part::StepChange, took);
        sh.over.store(0, SeqCst);
        if !sh.hold.load(SeqCst) && !sh.stop.load(SeqCst) {
          sh.cancel.store(false, SeqCst);
        }
        if tracing() {
          crate::trace::line(crate::trace::TraceKind::Flight, format!("flight: a step of 2^{k} given up after {:.3} ms; next 2^{}", took.as_secs_f64() * 1e3, h.climb.k));
        }
      }
      StepEnd::Left => {
        h.retake = true;
        h.climb.left(took);
      }
    }
  }
  sh.parked.store(true, SeqCst);
  sh.done.store(true, SeqCst);
  sh.wake();
}

// ---- the schedule -----------------------------------------------------------------------------

/// Where the king's state is on its way to the challenger.
enum Copying {
  /// the recursion copies it at its next landing
  Flight,
  /// the GPU's read-back is under way
  #[cfg(feature = "gpu")]
  Gpu,
  Done,
}

/// The record of a trial that is over, from where each side stood at its last judgement.
fn trial_record(t: &Trial, winner: EngineKind, why: String) -> RaceRecord {
  let [(gk, bk), (gx, bx)] = t.standing.unwrap_or_default();
  let contenders = vec![Contender { engine: t.king, generations: gk, ran: Duration::from_nanos(bk) }, Contender { engine: t.x, generations: gx, ran: Duration::from_nanos(bx) }];
  RaceRecord { seq: 0, at: Instant::now(), duel: false, from: t.f, king: t.king, contenders, copy: t.copy_took, winner: Some(winner), held: t.ran_from.is_some(), why }
}

/// A trial in progress [3].
struct Trial {
  x: EngineKind,
  king: EngineKind,
  /// the generation of the copy
  f: u64,
  began: Instant,
  copy: Copying,
  /// a linear challenger (the recursion's is the flight)
  lane: Option<Lane>,
  /// when the challenger was first seen running
  ran_from: Option<Instant>,
  /// the time the king's strides took since the copy; for a king in flight, the nanoseconds it
  /// had run at the copy and its landings when it was last judged
  king_busy: Duration,
  king_busy0: u64,
  king_landings: u64,
  /// time spent on the universe's thread
  spent: Duration,
  /// when the challenger was given the copy, and the time the copy took the king's thread
  spawned: Option<Instant>,
  copy_took: Duration,
  /// at the last judgement: the generations the king and the challenger had made from the copy,
  /// and the nanoseconds each ran for them
  standing: Option<[(u64, u64); 2]>,
}

/// The race of a universe: its schedule [2] and the engines that are out.
pub(crate) struct Race {
  flight: Option<Flight>,
  trial: Option<Trial>,
  /// stopped challengers that are finishing what they were doing, their engines with them
  retiring: Vec<Lane>,
  /// per engine: the earliest time of its next trial (`None`: at once), and that trial's length
  due: [Option<Instant>; 3],
  len: [Option<Duration>; 3],
  /// per engine: its trials in a row in which it did not run (it could not take the state, the
  /// copy came to nothing), and the time before which no trial of it begins whatever is due: the
  /// rest that pays for the king's time on a copy
  unheld: [u32; 3],
  paid: [Option<Instant>; 3],
  /// the recursion's step rule as king
  pub(super) climb: Option<Climb>,
  /// what stands in for the recursion's engine while it is out
  spare: Option<Box<Engine>>,
  pool: Pool,
  buffers: Arc<Mutex<Buffers>>,
  /// observers read the quadtree between strides: the recursion does not leave
  pub(crate) observed: bool,
  /// the stride (log2) of a linear king in a run within a time budget, and its seconds a
  /// generation in the last strides (0: unknown)
  pub(super) pace_k: u32,
  pub(super) pace_gen: f64,
  /// its generations a second in strides of each length (log2), and strides in a row that ran
  /// off them by the factor [3]
  seen: [f32; 32],
  strikes: u32,
  /// the seconds its strides of each length (log2) took lately (0: unknown), and whether its
  /// next stride is one length shorter, for what a stride costs whatever its length [3]
  took: [f32; 32],
  shorter: bool,
  changed_at: Option<Instant>,
  /// the generation challengers may run to: the end of the stride in progress, or of the run
  aim: u64,
  /// the budget of the last run within a time budget, and the longest a read or a command waits
  /// for a flight to land before its step is given up ([`Universe::set_race_pause`])
  pub(super) budget: Duration,
  pub(super) pause: Duration,
  /// a king's flight goes on when a run within a budget returns ([`Universe::set_flight_across_calls`])
  pub(super) across: bool,
  /// the population last counted (shown while the recursion is in flight)
  pub(super) population: u128,
  /// when the longest step of a stride on the universe's thread was last lowered for the memory,
  /// and for how long it stays so
  cap_until: Option<(Instant, Duration)>,
}

impl Default for Race {
  fn default() -> Self {
    Race {
      flight: None,
      trial: None,
      retiring: Vec::new(),
      due: [None; 3],
      len: [None; 3],
      unheld: [0; 3],
      paid: [None; 3],
      climb: None,
      spare: None,
      pool: Pool::default(),
      buffers: Arc::default(),
      observed: false,
      pace_k: 0,
      pace_gen: 0.0,
      seen: [0.0; 32],
      took: [0.0; 32],
      shorter: false,
      strikes: 0,
      changed_at: None,
      aim: 0,
      budget: Duration::ZERO,
      pause: Duration::from_millis(8),
      across: false,
      population: 0,
      cap_until: None,
    }
  }
}

impl Drop for Race {
  fn drop(&mut self) {
    // (the universe brings its engines home first; this only keeps a thread from running on)
    if let Some(f) = self.flight.as_ref() {
      f.sh.stop.store(true, SeqCst);
      f.sh.cancel.store(true, SeqCst);
      f.worker.thread.unpark();
    }
    if let Some(l) = self.trial.as_ref().and_then(|t| t.lane.as_ref()) {
      l.stop();
    }
    for l in &self.retiring {
      l.stop();
    }
  }
}

/// What the gauges read of a recursion that is out ([`Core::flight_gauges`]).
pub(crate) struct FlightGauges {
  pub at: u64,
  pub king: bool,
  pub bytes: u64,
  pub nodes: u64,
  pub tiles: u64,
  pub reclaims: u64,
  pub step: Option<(u32, Duration)>,
}

#[cfg(target_arch = "x86_64")]
impl Core {
  /// The recursion's engine is out: a stand-in holds its place, and the kept states went along.
  pub(crate) fn host_out(&self) -> bool {
    self.race.flight.as_ref().is_some_and(|f| f.out)
  }

  /// The recursion is out with the universe's state: the generation and the root here are those
  /// of its last time home.
  pub(crate) fn flying(&self) -> bool {
    self.race.flight.as_ref().is_some_and(|f| f.out && f.king)
  }

  /// The GPU's engines are out as a challenger.
  pub(crate) fn gpu_out(&self) -> bool {
    self.race.trial.as_ref().is_some_and(|t| t.lane.as_ref().is_some_and(|l| l.kind == EngineKind::GpuSharedTile)) || self.race.retiring.iter().any(|l| l.kind == EngineKind::GpuSharedTile)
  }

  /// A trial is in progress, or an engine is out.
  pub(crate) fn race_busy(&self) -> bool {
    self.race.trial.is_some() || !self.race.retiring.is_empty() || self.host_out()
  }

  /// Plain cells (their tiles or their events) are out as a challenger, or on their way back.
  pub(crate) fn cells_out(&self) -> bool {
    self.race.trial.as_ref().is_some_and(|t| t.lane.as_ref().is_some_and(|l| l.kind == EngineKind::HostCells)) || self.race.retiring.iter().any(|l| l.kind == EngineKind::HostCells)
  }

  /// Engines that are out and run on the host's cores.
  pub(crate) fn race_cores(&self) -> usize {
    self.host_out() as usize + self.race.trial.as_ref().is_some_and(|t| t.lane.as_ref().is_some_and(|l| l.kind == EngineKind::HostCells)) as usize + self.race.retiring.iter().filter(|l| l.kind == EngineKind::HostCells).count()
  }

  /// A trial is in progress (for the tests and the session's status).
  pub(crate) fn racing(&self) -> bool {
    self.race.trial.is_some()
  }

  /// The trial in progress, for the session's status: since when, the king, and the challenger.
  pub(crate) fn trial_now(&self) -> Option<(Instant, EngineKind, Vec<EngineKind>)> {
    let t = self.race.trial.as_ref()?;
    Some((t.began, t.king, vec![t.x]))
  }

  /// The recursion's own figures while it is out.
  pub(crate) fn flight_gauges(&self) -> Option<FlightGauges> {
    let f = self.race.flight.as_ref().filter(|f| f.out)?;
    let sh = &f.sh;
    Some(FlightGauges { at: sh.at.load(SeqCst), king: f.king, bytes: sh.bytes.load(SeqCst), nodes: sh.nodes.load(SeqCst), tiles: sh.tiles.load(SeqCst), reclaims: sh.reclaims.load(SeqCst).saturating_sub(f.seen.1), step: self.flight_step() })
  }

  /// The step the recursion is in while it flies: its length (log2) and since when.
  pub(crate) fn flight_step(&self) -> Option<(u32, Duration)> {
    let f = self.race.flight.as_ref().filter(|f| f.out)?;
    let began = f.sh.began.load(SeqCst);
    (began != 0).then(|| (f.sh.step_k.load(SeqCst), Duration::from_nanos(ns().saturating_sub(began))))
  }

  /// The king [2]: whoever holds the state (the recursion where neither plain cells nor the GPU
  /// do), or the engine a fixed regime names.
  pub(crate) fn king(&self) -> EngineKind {
    match self.regime() {
      Some(Regime::HostRecursion) => return EngineKind::Host,
      Some(Regime::PlainCells) => return EngineKind::HostCells,
      _ => {}
    }
    if self.flying() {
      EngineKind::Host
    } else if self.tiles_ahead {
      EngineKind::HostCells
    } else if self.gpu_holds_dense() {
      EngineKind::GpuSharedTile
    } else {
      EngineKind::Host
    }
  }

  fn race_params(&self) -> Params {
    let all = cpu::leaf::threads();
    Params {
      planes: self.rule.planes() as usize,
      alternates: self.rule.alternates(),
      align: self.config.align_log2 as usize,
      min_level: self.min_level(),
      host_threads: self.config.threads.unwrap_or(1),
      // a core for the king, and one for the recursion while it is out
      plain_threads: all.saturating_sub(1 + self.host_out() as usize).max(1),
      memory_limit: self.config.host_memory_limit,
      memory: self.config.tuning.memory,
      trials: self.config.tuning.trials,
    }
  }

  // ---- the recursion leaves and comes home ----------------------------------------------------

  /// The recursion's engine leaves for its thread: as king, from the state the quadtree holds,
  /// or as a challenger that takes `load` first. It flies up to `target`.
  fn launch(&mut self, king: bool, target: u64, load: Option<(Arc<Source>, u64)>, first: u32) {
    debug_assert!(!self.host_out());
    // (a reclaim in parts under way goes along, and is carried on there)
    let job = self.reclaim_job.take();
    if king && self.root.level < self.min_level() {
      self.root = self.normalise(self.root);
    }
    let t = self.config.tuning.trials;
    let p = self.race_params();
    if self.race.flight.is_none() {
      let worker = self.race.pool.take();
      let sh = Shared::new(self.interrupt.clone());
      let slot: Arc<Mutex<Option<Box<Hold>>>> = Arc::new(Mutex::new(None));
      let (slot2, sh2) = (slot.clone(), sh.clone());
      // (the flight adds its parts to the universe's account: `trace::carried`)
      worker.tx.send(crate::trace::carried(Box::new(move || flight_main(slot2, sh2)))).expect("a thread of the pool");
      self.race.flight = Some(Flight { sh, slot, worker, out: false, king, seen: (0, 0) });
    }
    let floor_lut = self.config.tuning.lookups.floor_lut;
    let spare = self.race.spare.take().unwrap_or_else(|| {
      let mut e = Box::new(Engine::new(&self.rule, self.host.a, 1));
      e.set_floor_lut(floor_lut);
      e
    });
    let mut e = std::mem::replace(&mut self.host, *spare);
    if !king {
      // (a challenger is judged by its time: it records no step)
      e.record_none();
    }
    let marks = std::mem::take(&mut self.marks);
    self.tiles_at = None;
    let climb = if king { self.race.climb.take().unwrap_or_else(|| Climb::new(MIN_STEP, true)) } else { Climb::new(first, false) };
    let at = load.as_ref().map_or(self.generation, |l| l.1);
    if load.is_some() {
      // (a challenger's time counts from the state it takes [3]: the flight's thread kept what it
      // ran as king before, and judged with it, the recursion lost every trial after plain cells
      // took the state at a landing, as 21,952 generations in 23.9 s against plain cells' 1,455 in
      // 0.26 s: 2026-12-18. The flight is home, and its thread adds nothing meanwhile)
      self.race.flight.as_ref().expect("the flight").sh.busy.store(0, SeqCst);
    }
    let hold = Box::new(Hold { e: Box::new(e), marks, root: self.root, climb, kept: self.held_after_reclaim, load, job, retake: false, p });
    let f = self.race.flight.as_mut().expect("the flight");
    let sh = &f.sh;
    f.king = king;
    f.out = true;
    f.seen = (sh.busy.load(SeqCst), sh.reclaims.load(SeqCst));
    sh.at.store(at, SeqCst);
    sh.target.store(target, SeqCst);
    sh.running.store(king, SeqCst);
    sh.failed.store(false, SeqCst);
    sh.parked.store(false, SeqCst);
    sh.over.store(0, SeqCst);
    // (a trial that waits for the king's copy gets it at the flight's next landing; a copy that
    // was made and is not taken yet stays: the flight came home in between, and making it again
    // cost a king that comes home every frame the copy's time over and over)
    if !king {
      *sh.ask.lock().unwrap() = None;
      *sh.copied.lock().unwrap() = None;
    }
    sh.copy.store(king && sh.ask.lock().unwrap().is_some(), SeqCst);
    sh.changed.store(false, SeqCst);
    sh.king.store(king, SeqCst);
    sh.raised.store(false, SeqCst);
    sh.striding.store(false, SeqCst);
    sh.gain.store(0, SeqCst);
    sh.margin.store((1.0 + t.margin).to_bits(), SeqCst);
    sh.due.store(u64::MAX, SeqCst);
    sh.shown.store(sh.landings.load(SeqCst), SeqCst);
    if !king {
      sh.pace.store(0, SeqCst);
    }
    sh.bytes.store(hold.e.memory_bytes(), SeqCst);
    sh.nodes.store(hold.e.total_nodes() as u64, SeqCst);
    sh.tiles.store(hold.e.num_tiles() as u64, SeqCst);
    *sh.waiter.lock().unwrap() = Some(std::thread::current());
    *f.slot.lock().unwrap() = Some(hold);
    sh.cancel.store(false, SeqCst);
    sh.hold.store(false, SeqCst);
    f.worker.thread.unpark();
  }

  /// The recursion comes home: it lets go of its engine at its next landing, or gives its step
  /// up once `patience` is over (what the step memoized stays). A king brings the universe's
  /// state, at the generation it stands at; `rep` counts what it ran since it left.
  fn land(&mut self, patience: Duration, rep: Option<&mut StepReport>) {
    let Some(f) = self.race.flight.as_mut().filter(|f| f.out) else { return };
    let t0 = Instant::now();
    let sh = f.sh.clone();
    *sh.waiter.lock().unwrap() = Some(std::thread::current());
    sh.hold.store(true, SeqCst);
    f.worker.thread.unpark();
    let hold = loop {
      if let Ok(mut g) = f.slot.try_lock() {
        if let Some(h) = g.take() {
          break h;
        }
      }
      if t0.elapsed() >= patience {
        // (the universe waits for it: the priority of the universe's thread meanwhile)
        f.worker.priority(crate::prio::current());
        sh.cancel.store(true, SeqCst);
        let h = f.slot.lock().unwrap().take().expect("the flight's engine");
        f.worker.priority(crate::prio::BELOW_NORMAL);
        break h;
      }
      std::thread::park_timeout(Duration::from_micros(200));
    };
    let Hold { e, marks, root, climb, kept, job, .. } = *hold;
    let mut e = e;
    e.set_cancel(None);
    let spare = std::mem::replace(&mut self.host, *e);
    self.race.spare = Some(Box::new(spare));
    self.marks = marks;
    self.root = root;
    self.reclaim_job = job;
    f.out = false;
    let (king, seen) = (f.king, f.seen);
    let at = sh.at.load(SeqCst);
    let ran = Duration::from_nanos(sh.busy.load(SeqCst).saturating_sub(seen.0));
    let reclaimed = sh.reclaims.load(SeqCst).saturating_sub(seen.1);
    self.reclaims += reclaimed;
    // (in parts, between which the universe may take the engine)
    self.reclaims_in_parts += reclaimed;
    if reclaimed > 0 {
      self.held_after_reclaim = kept;
    }
    if reclaimed > 0 || !king {
      // the nodes were renumbered, or the quadtree is another: what was remembered by ID is
      // forgotten
      self.renumbered();
    } else {
      self.trace = None;
    }
    if king {
      self.race.climb = Some(climb);
      let gens = at.saturating_sub(self.generation);
      self.generation = at;
      if gens > 0 {
        let cu = self.bbox_cells_cached() * gens as f64;
        self.account(EngineKind::Host, gens, cu, ran);
        if let Some(rep) = rep {
          rep.add(EngineKind::Host, gens, cu, ran);
          rep.epochs += 1;
        }
      }
      self.note_host();
    }
    let dt = t0.elapsed();
    if tracing() && dt > RACE_SLICE {
      crate::trace::line(crate::trace::TraceKind::Flight, format!("flight: home after {:.3} ms, at generation {at}", dt.as_secs_f64() * 1e3));
    }
    self.races.longest_hold = self.races.longest_hold.max(dt);
  }

  /// A king in flight comes home with the state ([`Core::land`]): what reads the quadtree, or
  /// runs a stride on this thread, asks for it first.
  pub(crate) fn race_land(&mut self) {
    if self.flying() {
      let patience = self.race.pause.clamp(Duration::from_millis(1), Duration::from_millis(16));
      self.land(patience, None);
    }
  }

  /// The step a recursion in flight is in has run past its limit [5]: it is given up.
  fn flight_watch(&self) {
    let Some(f) = self.race.flight.as_ref().filter(|f| f.out) else { return };
    let sh = &f.sh;
    let (serial, began) = (sh.serial.load(SeqCst), sh.began.load(SeqCst));
    if began != 0 && ns().saturating_sub(began) > sh.limit.load(SeqCst) && sh.serial.load(SeqCst) == serial && sh.over.load(SeqCst) != serial {
      sh.over.store(serial, SeqCst);
      sh.cancel.store(true, SeqCst);
    }
  }

  // ---- engines home ----------------------------------------------------------------------------

  /// A linear challenger's engine back in the universe: holding the state (`holds`), or nothing.
  fn lane_home(&mut self, eng: Eng, sh: &Shared, holds: bool) {
    match eng {
      #[cfg(target_arch = "x86_64")]
      Eng::Tiles(mut t) => {
        if !holds {
          t.clear();
        }
        self.tiles = Some(*t);
      }
      Eng::Sparse(mut e) => {
        if !holds {
          e.release();
        }
        self.sparse = Some(*e);
      }
      #[cfg(feature = "gpu")]
      Eng::Gpu(mut g) => {
        if let Some(err) = sh.error.lock().unwrap().take() {
          crate::trace::warn(format!("ghl: GPU engine disabled after an error: {err}"));
          self.gpu_error = Some(err);
          self.sched.racer = crate::sched::Racer::new(&[Regime::HostRecursion]);
          return;
        }
        if !holds {
          g.invalidate();
        }
        g.set_horizon(0);
        self.gpu = Some(*g);
      }
    }
    let _ = sh;
  }

  /// Take back the engines of stopped challengers whose threads are done (all of them, waiting,
  /// with `wait`).
  fn reap(&mut self, wait: bool) {
    let mut i = 0;
    while i < self.race.retiring.len() {
      if wait || self.race.retiring[i].done() {
        let l = self.race.retiring.swap_remove(i);
        l.stop();
        l.wait();
        let eng = l.slot.lock().unwrap().take();
        if let Some(eng) = eng {
          self.lane_home(eng, &l.sh, false);
        }
        if tracing() {
          crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: the engine of {:?} is back", l.kind));
        }
        self.race.pool.give_back(l.worker);
      } else {
        i += 1;
      }
    }
  }

  /// End the trial in progress without waiting for its challenger (an edit, a rewind, a pause):
  /// a linear one stops and its engine comes back when its thread is done; the recursion comes
  /// home at once, a king with the state. The trial counts as neither won nor lost.
  pub(crate) fn race_stop(&mut self) {
    if let Some(t) = self.race.trial.take() {
      let mut rec = trial_record(&t, t.king, "cut short from outside: an edit, a read or a pause".into());
      rec.winner = None;
      if t.ran_from.is_some() {
        self.races.chased += 1;
        self.races.from_gpu += (t.king == EngineKind::GpuSharedTile) as u64;
      }
      self.race_record(rec);
      if let Some(l) = t.lane {
        l.stop();
        self.race.retiring.push(l);
      }
      if tracing() {
        crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: ended from outside after {:.3} s", t.began.elapsed().as_secs_f64()));
      }
      self.copy_unasked();
    }
    if self.host_out() {
      let patience = if self.flying() { self.race.pause.clamp(Duration::from_millis(1), Duration::from_millis(16)) } else { Duration::ZERO };
      self.land(patience, None);
    }
    self.reap(false);
  }

  /// Every engine home, whatever that takes (a run that needs them all, a read of the quadtree
  /// or of the kept states).
  pub(crate) fn race_home(&mut self) {
    if !self.race_busy() {
      return;
    }
    let t0 = Instant::now();
    self.race_stop();
    self.reap(true);
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Race, format!("race: every engine is home after {:.3} ms", t0.elapsed().as_secs_f64() * 1e3));
    }
  }

  /// What the course of the run taught the schedule, forgotten (an edit, a rewind, a load).
  pub(crate) fn race_forget(&mut self) {
    self.race_stop();
    self.race.due = [None; 3];
    self.race.len = [None; 3];
    self.race.unheld = [0; 3];
    self.race.paid = [None; 3];
    self.race.climb = None;
    self.race.pace_k = 0;
    self.race.pace_gen = 0.0;
    self.race.seen = [0.0; 32];
    self.race.took = [0.0; 32];
    self.race.strikes = 0;
    self.race.cap_until = None;
    self.host_step_cap = 62;
  }

  /// Every engine's next trial is due now, at the first length [3]: the content changed, or a
  /// front end knows better ([`Universe::race_soon`]).
  pub(crate) fn race_due_now(&mut self) {
    let now = Instant::now();
    if self.race.changed_at.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
      return;
    }
    self.race.changed_at = Some(now);
    self.race.due = [None; 3];
    self.race.len = [None; 3];
  }

  /// Between two calls: the engines of stopped challengers taken back, and the buffer of the
  /// next copy of plain cells made ready.
  pub(crate) fn race_tend(&mut self) {
    if !self.race.retiring.is_empty() {
      let t0 = Instant::now();
      self.reap(false);
      self.races.longest_hold = self.races.longest_hold.max(t0.elapsed());
    }
    if self.race.trial.is_none() {
      self.race_prepare();
    }
  }

  /// Plain cells hold the state: the buffer their next copy goes to is made ready, a quarter
  /// larger than they are, its memory written once on a thread of the pool.
  fn race_prepare(&mut self) {
    if !self.tiles_ahead {
      return;
    }
    let planes = self.rule.planes() as usize;
    let (rows, cells) = match (self.tiles.as_ref(), self.sparse.as_ref()) {
      (Some(t), _) => (t.len() * planes * 64, 0),
      (None, Some(e)) => (0, e.live_block_count() * 4096),
      _ => return,
    };
    let Ok(mut b) = self.race.buffers.try_lock() else { return };
    if b.preparing || (b.rows.len() >= rows && b.cells.len() >= cells) {
      return;
    }
    // (only the one that is short)
    let rows = if rows > b.rows.len() { rows + rows / 4 } else { 0 };
    let cells = if cells > b.cells.len() { cells + cells / 4 } else { 0 };
    let keep = self.config.tuning.trials.keep_bytes;
    if rows * 8 > keep || cells > keep {
      return;
    }
    b.preparing = true;
    drop(b);
    let keep = self.race.buffers.clone();
    let w = self.race.pool.take();
    let _ = w.tx.send(Box::new(move || {
      // (written, not allocated zeroed: an allocation's pages come with their first write)
      let mut r: Vec<u64> = Vec::with_capacity(rows);
      r.resize(rows, 0);
      let mut c: Vec<u8> = Vec::with_capacity(cells);
      c.resize(cells, 0);
      let mut b = keep.lock().unwrap();
      if r.len() > b.rows.len() {
        b.rows = r;
      }
      if c.len() > b.cells.len() {
        b.cells = c;
      }
      b.preparing = false;
    }));
    self.race.pool.give_back(w);
  }

  /// The state plain cells hold, copied as it is, at memory speed, into the buffer of the last
  /// copy where it is back: the rows of their tiles but those counted empty since they last
  /// changed, or the events' live blocks of 64×64 cells.
  fn plain_copy(&mut self) -> Frozen {
    let planes = self.rule.planes() as usize;
    if let Some(t) = self.tiles.as_ref() {
      let live: Vec<u32> = (0..t.len() as u32).filter(|&i| t.tile_population_counted(i) != Some(0)).collect();
      let kept = self.race.buffers.try_lock().map(|mut b| std::mem::take(&mut b.rows)).unwrap_or_default();
      let (all, cur, pos) = t.raw();
      let bw = planes * 64;
      // (every word of it is written)
      let mut rows = sized(kept, live.len() * bw);
      for (s, &i) in live.iter().enumerate() {
        let at = (i as usize * 2 + cur) * bw;
        rows[s * bw..(s + 1) * bw].copy_from_slice(&all[at..at + bw]);
      }
      return Frozen::Rows(Rows { planes, pos: live.iter().map(|&i| pos[i as usize]).collect(), rows });
    }
    let e = self.sparse.as_ref().expect("an engine of plain cells");
    let pos: Vec<(i32, i32)> = e.live_blocks().map(|(bx, by)| (bx as i32, by as i32)).collect();
    let kept = self.race.buffers.try_lock().map(|mut b| std::mem::take(&mut b.cells)).unwrap_or_default();
    let mut cells = sized(kept, pos.len() * 4096);
    for (s, &(bx, by)) in pos.iter().enumerate() {
      e.read_rect(i64::from(bx) << 6, i64::from(by) << 6, 64, 64, &mut cells[s * 4096..(s + 1) * 4096]);
    }
    Frozen::Cells { pos, cells }
  }

  // ---- trials [3] -----------------------------------------------------------------------------

  /// The engine whose trial is due, if one may begin: none is in progress, every engine is
  /// home, and the caller lets it race.
  fn trial_due(&self, king: EngineKind, now: Instant) -> Option<EngineKind> {
    if self.race.trial.is_some() || !self.race.retiring.is_empty() || self.regime().is_some() {
      return None;
    }
    // (`GHL_NO_CHASE`: the king stays, for measurements without trials)
    static OFF: OnceLock<bool> = OnceLock::new();
    if *OFF.get_or_init(|| std::env::var_os("GHL_NO_CHASE").is_some() || std::env::var_os("GHL_NO_TRIALS").is_some()) {
      return None;
    }
    // (too little left of the run for a trial to tell anything)
    if self.race.aim.saturating_sub(self.generation) < 64 {
      return None;
    }
    let racers = self.racers();
    // (blocks of 64×64 cells are whole nodes of the quadtree only up to that base tile)
    let blocks = self.host.a <= 6 || self.host_out();
    let can = |e: EngineKind| match e {
      // (the recursion steps an alternating rule from even generations; observers read the
      // quadtree between strides, where it would be the stand-in's)
      EngineKind::Host => racers.host && blocks && !self.race.observed && !self.host_out(),
      EngineKind::HostCells => racers.plain && blocks && (self.tiles.is_some() || self.sparse.is_some()),
      _ => {
        #[cfg(feature = "gpu")]
        {
          racers.gpu && blocks && self.gpu.is_some()
        }
        #[cfg(not(feature = "gpu"))]
        {
          false
        }
      }
    };
    // (plain cells first, which cost the least to ask)
    [EngineKind::HostCells, EngineKind::GpuSharedTile, EngineKind::Host]
      .into_iter()
      .filter(|&e| e != king && can(e) && self.race.due[idx(e)].is_none_or(|t| now >= t) && self.race.paid[idx(e)].is_none_or(|t| now >= t))
      .min_by_key(|&e| self.race.due[idx(e)])
  }

  /// A trial of `x` that was due did not come about (`why`: the challenger refused a state of
  /// that size, or the moment passed; `copy`: what the attempt took the king's thread): it is
  /// counted and recorded, and the next one waits ([`Core::trial_rests`]).
  fn trial_unheld(&mut self, x: EngineKind, why: Ended, copy: Duration) {
    self.trial_rests(x, Duration::ZERO, why, copy);
    let text = match why {
      Ended::Refused => "not held: the challenger does not take a state of that size",
      _ => "not held: the state did not reach the challenger in time",
    };
    let king = self.king();
    self.race_record(RaceRecord { seq: 0, at: Instant::now(), duel: false, from: self.generation, king, contenders: vec![Contender { engine: x, generations: 0, ran: Duration::ZERO }], copy, winner: Some(king), held: false, why: text.into() });
  }

  /// The trial of `x` is over without a new king [3]: its next one waits `m` times what it cost
  /// (`took`: the time the challenger ran; `copy`: the time its copy took the king's thread;
  /// the first length at the least), and is twice as long. Where the challenger did not take the
  /// state for its size ([`Ended::Refused`]), every such trial in a row doubles the wait, up to
  /// 32 times. A trial that did not come about for the moment's sake ([`Ended::Missed`]) waits
  /// as one that was lost, and the recursion's, which does not rest, the first length: the
  /// moment has to pass. A wait that pays for a copy holds whatever else makes the trials due.
  fn trial_rests(&mut self, x: EngineKind, took: Duration, why: Ended, copy: Duration) {
    let t = self.config.tuning.trials;
    let i = idx(x);
    let len = self.race.len[i].unwrap_or(t.first);
    match why {
      Ended::Ran => self.race.unheld[i] = 0,
      Ended::Refused => self.race.unheld[i] = (self.race.unheld[i] + 1).min(6),
      Ended::Missed => {}
    }
    let again = if why == Ended::Refused { 1u32 << self.race.unheld[i].saturating_sub(1) } else { 1 };
    let now = Instant::now();
    let rest = took.max(copy).max(t.first) * t.rest_of(x) * again;
    self.race.due[i] = Some(now + if why == Ended::Ran { rest } else { rest.max(t.first) });
    if copy > RACE_SLICE {
      self.race.paid[i] = Some(now + copy * t.rest.max(t.rest_of(x)) * again);
    }
    self.race.len[i] = Some((len * 2).min(t.longest));
  }

  /// No trial waits for the king's copy any more: the flight makes none.
  fn copy_unasked(&self) {
    if let Some(f) = self.race.flight.as_ref() {
      f.sh.copy.store(false, SeqCst);
      *f.sh.ask.lock().unwrap() = None;
      *f.sh.copied.lock().unwrap() = None;
    }
  }

  /// What `x` takes of a king in flight, for the copy at its landing ([`flight_copy`]).
  fn copy_ask(&self, x: EngineKind) -> CopyAsk {
    let takes: Box<dyn Fn(u64, u64) -> bool + Send> = match x {
      EngineKind::HostCells if self.tiles.is_none() => Box::new(events_take),
      #[cfg(feature = "gpu")]
      EngineKind::GpuSharedTile => {
        let (planes, most) = (self.rule.planes() as u64, self.gpu.as_ref().map_or(0, |g| g.stride_words_most()));
        Box::new(move |w, h| crate::gpu::dense_words(w, h, planes) <= most)
      }
      _ => Box::new(|_, _| true),
    };
    CopyAsk { max_blocks: self.config.tuning.trials.max_blocks, takes }
  }

  /// Begin the trial of `x` against the king, which holds the state: the copy is made, or sent
  /// for.
  fn trial_start(&mut self, x: EngineKind, king: EngineKind) {
    if x == EngineKind::Host && self.needs_parity_step() {
      // (the recursion steps an alternating rule from even generations: the king's next stride
      // ends on one)
      return;
    }
    let t0 = Instant::now();
    let trial = |copy: Copying, f: u64| Trial { x, king, f, began: t0, copy, lane: None, ran_from: None, king_busy: Duration::ZERO, king_busy0: 0, king_landings: 0, spent: Duration::ZERO, spawned: None, copy_took: Duration::ZERO, standing: None };
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: {x:?} against {king:?} from generation {}", self.generation));
    }
    match king {
      EngineKind::HostCells => {
        if !self.tiles_ahead {
          return;
        }
        let frozen = self.plain_copy();
        self.race.trial = Some(trial(Copying::Done, self.generation));
        self.trial_spawn(frozen);
      }
      EngineKind::GpuSharedTile => {
        #[cfg(feature = "gpu")]
        if self.gpu.as_mut().is_some_and(|g| g.holds_dense() && g.snap_start()) {
          self.race.trial = Some(trial(Copying::Gpu, self.generation));
        } else {
          self.trial_unheld(x, Ended::Missed, Duration::ZERO);
        }
      }
      _ => {
        let ask = self.copy_ask(x);
        if let Some(f) = self.race.flight.as_ref().filter(|f| f.out && f.king) {
          // at its next landing, on its thread
          *f.sh.copied.lock().unwrap() = None;
          *f.sh.ask.lock().unwrap() = Some(ask);
          f.sh.copy.store(true, SeqCst);
          f.worker.thread.unpark();
          self.race.trial = Some(trial(Copying::Flight, self.generation));
        } else {
          // at home, a state small enough to be copied between two strides
          let (planes, max) = (self.rule.planes() as usize, self.config.tuning.trials.max_blocks);
          let root = self.root;
          let until = t0 + RACE_SLICE * 2;
          match tree_rows(&mut self.host, root, planes, max, &mut || Instant::now() >= until) {
            Some(rows) => {
              self.race.trial = Some(trial(Copying::Done, self.generation));
              self.trial_spawn(Frozen::Rows(rows));
            }
            None => {
              self.trial_unheld(x, Ended::Refused, t0.elapsed());
            }
          }
        }
      }
    }
    let dt = t0.elapsed();
    if let Some(t) = self.race.trial.as_mut() {
      t.spent += dt;
    }
    self.races.longest_hold = self.races.longest_hold.max(dt);
    crate::trace::part(crate::trace::Part::Copy, dt);
  }

  /// The copy is complete: the challenger leaves the universe with its engine, for a thread of
  /// its own.
  fn trial_spawn(&mut self, frozen: Frozen) {
    let planes = self.rule.planes() as usize;
    let Some((x, king, f, copy)) = self.race.trial.as_mut().map(|t| {
      t.copy = Copying::Done;
      t.spawned = Some(Instant::now());
      (t.x, t.king, t.f, t.copy_took)
    }) else {
      return;
    };
    let tt = self.config.tuning.trials;
    self.race.buffers.lock().unwrap().limit = tt.keep_bytes;
    let src = Arc::new(Source { frozen: Mutex::new(Some(frozen)), rows: OnceLock::new(), planes, keep: self.race.buffers.clone() });
    let aim = self.race.aim.max(f);
    if x == EngineKind::Host {
      // (the recursion is out already, as the king: the trial is moot, and a second launch would
      // lose the engine it flies with)
      if self.rule.alternates() && f % 2 == 1 || self.host_out() {
        // (the recursion steps an alternating rule from even generations)
        self.race.trial = None;
        self.trial_rests(x, Duration::ZERO, Ended::Missed, copy);
        return;
      }
      // its first step: the generations the king makes in the time of a frame or so
      let rate = if self.race.pace_gen > 0.0 { 1.0 / self.race.pace_gen } else { 0.0 };
      let first = log2_floor(((rate * tt.first_step.as_secs_f64()) as u64).max(1)).clamp(MIN_STEP, 30);
      self.launch(false, aim, Some((src, f)), first);
      return;
    }
    let mut eng: Option<Eng> = None;
    if x == EngineKind::HostCells {
      self.tiles_at = None;
      #[cfg(target_arch = "x86_64")]
      if let Some(t) = self.tiles.take() {
        eng = Some(Eng::Tiles(Box::new(t)));
      }
      if eng.is_none() {
        eng = self.sparse.take().map(|e| Eng::Sparse(Box::new(e)));
      }
    }
    #[cfg(feature = "gpu")]
    if x == EngineKind::GpuSharedTile {
      if let Some(mut g) = self.gpu.take() {
        g.invalidate();
        eng = Some(Eng::Gpu(Box::new(g)));
      }
    }
    let Some(eng) = eng else {
      self.race.trial = None;
      self.trial_rests(x, Duration::ZERO, Ended::Missed, copy);
      return;
    };
    let _ = king;
    let p = self.race_params();
    let sh = Shared::new(self.interrupt.clone());
    sh.target.store(aim, SeqCst);
    sh.at.store(f, SeqCst);
    sh.margin.store((1.0 + tt.margin).to_bits(), SeqCst);
    let slot = Arc::new(Mutex::new(Some(eng)));
    let worker = self.race.pool.take();
    let (slot2, sh2) = (slot.clone(), sh.clone());
    worker.tx.send(crate::trace::carried(Box::new(move || linear_main(slot2, p, f, src, sh2)))).expect("a thread of the pool");
    if let Some(t) = self.race.trial.as_mut() {
      t.lane = Some(Lane { kind: x, sh, slot, worker });
    }
  }

  /// The copy on its way: the GPU's read-back, the recursion's copy at its landing.
  fn trial_copy(&mut self) {
    let Some(t) = self.race.trial.as_mut() else { return };
    let x = t.x;
    match t.copy {
      Copying::Done => {}
      Copying::Flight => {
        let Some(f) = self.race.flight.as_ref().filter(|f| f.king) else {
          self.race.trial = None;
          self.copy_unasked();
          return;
        };
        // the copy the flight made at a landing: it is the trial's whether the flight is out or
        // came home since
        let copied = f.sh.copied.lock().unwrap().take();
        if let Some(c) = copied {
          t.f = c.at;
          t.king_busy0 = c.busy;
          t.king_busy = Duration::ZERO;
          t.king_landings = f.sh.landings.load(SeqCst);
          t.copy_took = c.took;
          match c.rows {
            Ok(rows) => self.trial_spawn(Frozen::Rows(rows)),
            Err(why) => {
              // a state the challenger does not take, or a copy the universe did not wait for
              self.race.trial = None;
              self.trial_unheld(x, why, c.took);
            }
          }
          return;
        }
        if !f.out {
          // it is home and made none: the copy is made here, of a state small enough for the
          // time between two strides, and the flight is asked for none
          let (planes, max, g0) = (self.rule.planes() as usize, self.config.tuning.trials.max_blocks, self.generation);
          let root = self.root;
          let t0 = Instant::now();
          let until = t0 + RACE_SLICE * 2;
          self.copy_unasked();
          let rows = tree_rows(&mut self.host, root, planes, max, &mut || Instant::now() >= until);
          let Some(t) = self.race.trial.as_mut() else { return };
          match rows {
            Some(rows) => {
              t.f = g0;
              t.king_busy = Duration::ZERO;
              self.trial_spawn(Frozen::Rows(rows));
            }
            None => {
              self.race.trial = None;
              self.trial_unheld(x, Ended::Refused, t0.elapsed());
            }
          }
        }
      }
      #[cfg(feature = "gpu")]
      Copying::Gpu => {
        let began = t.began;
        let Some(g) = self.gpu.as_mut() else {
          self.race.trial = None;
          return;
        };
        match g.snap_poll() {
          crate::gpu::Snapped::Waiting => {
            if began.elapsed() > Duration::from_secs(1) {
              self.race.trial = None;
              self.trial_unheld(x, Ended::Missed, Duration::ZERO);
            }
          }
          crate::gpu::Snapped::Ready(b) => {
            // (the king's time is counted from here)
            t.king_busy = Duration::ZERO;
            self.trial_spawn(Frozen::Blocks(b));
          }
          crate::gpu::Snapped::Again if self.gpu_holds_dense() => {
            // more live blocks than the read-back had room for: another, of the generation now
            let g0 = self.generation;
            if self.gpu.as_mut().is_some_and(|g| g.snap_start()) {
              if let Some(t) = self.race.trial.as_mut() {
                t.f = g0;
                t.king_busy = Duration::ZERO;
              }
            } else {
              self.race.trial = None;
              self.trial_unheld(x, Ended::Missed, Duration::ZERO);
            }
          }
          _ => {
            self.race.trial = None;
            self.trial_unheld(x, Ended::Missed, Duration::ZERO);
          }
        }
      }
    }
  }

  /// Before a stride of the king on this thread, from `g0` of `gens` generations: the challenger
  /// may run to `aim`, and knows where the stride ends.
  fn trial_aim(&mut self, g0: u64, gens: u64, aim: u64) {
    self.race.aim = aim;
    let Some(t) = self.race.trial.as_ref() else { return };
    let busy = t.king_busy.as_nanos() as u64;
    let sh = match (t.lane.as_ref(), self.race.flight.as_ref()) {
      (Some(l), _) => (&l.sh, &l.worker),
      (None, Some(f)) if f.out && !f.king => (&f.sh, &f.worker),
      _ => return,
    };
    if sh.0.at.load(SeqCst) > aim {
      // the challenger stands past where this run ends (it ran for a longer one, since
      // returned from): its state is of no generation asked for, and the trial ends undecided
      self.race_stop();
      return;
    }
    sh.0.king_busy.store(busy, SeqCst);
    sh.0.end.store(g0.saturating_add(gens), SeqCst);
    sh.0.stride_since.store(ns(), SeqCst);
    sh.0.striding.store(true, SeqCst);
    if sh.0.target.swap(aim, SeqCst) != aim {
      sh.1.thread.unpark();
    }
  }

  /// After that stride, which took `wall`: no challenger ends it any more, and an interrupt one
  /// raised is taken down (`true`: the challenger ended the stride, nobody from outside).
  fn trial_stride_over(&mut self, wall: Duration) -> bool {
    let Some(t) = self.race.trial.as_mut() else { return false };
    if matches!(t.copy, Copying::Done) {
      t.king_busy += wall;
    }
    let sh = match (t.lane.as_ref(), self.race.flight.as_ref()) {
      (Some(l), _) => &l.sh,
      (None, Some(f)) if f.out && !f.king => &f.sh,
      _ => return false,
    };
    sh.striding.store(false, SeqCst);
    if sh.raised.swap(false, SeqCst) {
      self.interrupt.store(false, SeqCst);
      return true;
    }
    false
  }

  /// The trial is judged [3]: `true` when the challenger became king.
  fn trial_judge(&mut self, rep: &mut StepReport) -> bool {
    let t0 = Instant::now();
    self.trial_copy();
    let tt = self.config.tuning.trials;
    let Some(t) = self.race.trial.as_mut() else { return false };
    if !matches!(t.copy, Copying::Done) {
      return false;
    }
    let (x, king, f) = (t.x, t.king, t.f);
    let len = self.race.len[idx(x)].unwrap_or(tt.first);
    let flight = self.race.flight.as_ref();
    let sh = match (t.lane.as_ref(), flight) {
      (Some(l), _) => l.sh.clone(),
      (None, Some(fl)) if !fl.king => fl.sh.clone(),
      _ => {
        self.race.trial = None;
        return false;
      }
    };
    let lost = |core: &mut Core, why: &str| {
      core.trial_lost(why);
      false
    };
    if sh.failed.load(SeqCst) || sh.done.load(SeqCst) {
      return lost(self, "it failed");
    }
    if !sh.running.load(SeqCst) {
      // (from when it was given the copy: the wait for the king's landing is not its time)
      if t.spawned.unwrap_or(t.began).elapsed() > len + Duration::from_secs(2) {
        return lost(self, "it did not take the state in time");
      }
      return false;
    }
    let now = Instant::now();
    let from = *t.ran_from.get_or_insert(now);
    let elapsed = now.duration_since(from);
    let mut over = elapsed >= len;
    if over && x == EngineKind::Host && elapsed < tt.longest * 4 {
      // a recursion whose pace still gets better goes on: for twice as long as it took to its
      // last gain (the lengths past a plateau cost it nothing; a trial that ends on the plateau
      // never learns that), four times the longest trial at the most
      let gain = sh.gain.load(SeqCst);
      over = gain == 0 || Duration::from_nanos(ns().saturating_sub(gain)) * 2 >= elapsed;
    }
    // (a challenger that goes no further by itself is judged now)
    let spent = sh.spent.load(SeqCst);
    let over = over || spent;
    let (a_x, b_x) = (sh.at.load(SeqCst), sh.busy.load(SeqCst).max(1));
    // the king's standing: in flight its last landing, and nothing for a step in progress
    let (a_k, b_k, landed, credit) = match flight.filter(|fl| fl.out && fl.king) {
      Some(fl) => {
        let l = fl.sh.landings.load(SeqCst);
        let landed = l != t.king_landings;
        t.king_landings = l;
        let pace = f64::from_bits(fl.sh.pace.load(SeqCst));
        (fl.sh.at.load(SeqCst), fl.sh.busy.load(SeqCst).saturating_sub(t.king_busy0).max(1), landed, if pace > 0.0 { 1e-9 / pace } else { 0.0 })
      }
      None => (self.generation, (t.king_busy.as_nanos() as u64).max(1), true, 0.0),
    };
    let (ran_x, ran_k) = (a_x.saturating_sub(f), a_k.saturating_sub(f));
    let rate_x = ran_x as f64 / b_x as f64;
    // (a king that has not landed since the copy is credited the pace of its last step)
    let rate_k = if ran_k > 0 { ran_k as f64 / b_k as f64 } else { credit };
    t.standing = Some([(ran_k, b_k), (ran_x, b_x)]);
    t.spent += t0.elapsed();
    if (landed || over) && a_x >= a_k && ran_x > 0 && rate_x >= (1.0 + tt.margin) * rate_k {
      if tracing() {
        crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: {x:?} stands at {a_x} with {king:?} at {a_k}: {:.3e} generations a second against {:.3e}", rate_x * 1e9, rate_k * 1e9));
      }
      return self.trial_won(rep);
    }
    if over {
      return lost(self, if spent { "it goes no further by itself" } else { "its time is over" });
    }
    if x != EngineKind::Host && ran_k > 0 && now.duration_since(from) >= len / 2 && rate_x < 0.5 * rate_k {
      return lost(self, "half as fast by half its time");
    }
    false
  }

  /// The challenger lost: it is stopped, its engine comes back holding nothing, and its next
  /// trial waits.
  fn trial_lost(&mut self, why: &str) {
    let Some(t) = self.race.trial.take() else { return };
    let took = t.ran_from.map_or(Duration::ZERO, |f| f.elapsed());
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: {:?} lost against {:?} after {:.3} s: {why}", t.x, t.king, took.as_secs_f64()));
    }
    // (held or not held, as its record says, [`Core::race_record`])
    if t.ran_from.is_some() {
      self.races.chased += 1;
      self.races.from_gpu += (t.king == EngineKind::GpuSharedTile) as u64;
    }
    let rec = trial_record(&t, t.king, if t.ran_from.is_some() { format!("lost: {why}") } else { format!("not held: {why}") });
    self.race_record(rec);
    // (a challenger that failed before its first judgement ran all the same, unless it says
    // that the state was not of its size)
    let ended = match t.lane.as_ref() {
      Some(l) if l.sh.refused.load(SeqCst) => Ended::Refused,
      Some(l) if t.ran_from.is_some() || l.sh.running.load(SeqCst) => Ended::Ran,
      None if t.ran_from.is_some() => Ended::Ran,
      _ => Ended::Missed,
    };
    match t.lane {
      Some(l) => {
        l.stop();
        self.race.retiring.push(l);
        self.reap(false);
      }
      None => {
        // the recursion: home, holding nothing of the universe's
        if self.host_out() && !self.flying() {
          self.land(Duration::ZERO, None);
        }
      }
    }
    self.trial_rests(t.x, took, ended, t.copy_took);
  }

  /// The challenger became king where it stands: its engine comes home with the state (the
  /// recursion stays in flight, as king), and what the old king held is dropped.
  fn trial_won(&mut self, rep: &mut StepReport) -> bool {
    let ts = Instant::now();
    let Some(t) = self.race.trial.take() else { return false };
    let tt = self.config.tuning.trials;
    let took = t.ran_from.map_or(Duration::ZERO, |f| f.elapsed());
    let mut rec = trial_record(&t, t.x, format!("won: ahead, and faster by {} % or more", (tt.margin * 100.0).round()));
    let gen = self.generation;
    let at;
    let pace;
    match t.lane {
      Some(l) => {
        // its engine, with the state it stands at (its thread lets go of the slot between runs)
        l.sh.hold.store(true, SeqCst);
        l.worker.thread.unpark();
        let eng = l.slot.lock().unwrap().take();
        at = l.sh.at.load(SeqCst);
        pace = l.sh.busy.load(SeqCst) as f64 * 1e-9 / at.saturating_sub(t.f).max(1) as f64;
        let failed = l.sh.failed.load(SeqCst);
        l.stop();
        let sh = l.sh.clone();
        let eng = match eng {
          Some(eng) if !failed => eng,
          eng => {
            // it failed meanwhile: the king stays, and the engine goes back into the slot, from
            // where it comes home with its thread. (Dropped here, it was gone for the session:
            // no trial of that engine ever again, b026s1-unidimensional-spaceships.rle in
            // research/logs/2026-12-12/bench-ui/v6-rep-2.)
            *l.slot.lock().unwrap() = eng;
            self.race.retiring.push(l);
            self.reap(false);
            self.trial_rests(t.x, took, Ended::Ran, t.copy_took);
            (rec.winner, rec.why) = (Some(t.king), "lost: it failed as it was to take the state".into());
            if t.ran_from.is_some() {
              self.races.chased += 1;
              self.races.from_gpu += (t.king == EngineKind::GpuSharedTile) as u64;
            }
            self.race_record(rec);
            return false;
          }
        };
        self.race.retiring.push(l);
        // what held the state holds nothing from here on
        if self.host_out() {
          // (a king in flight: its step in progress is given up)
          if let Some(f) = self.race.flight.as_mut() {
            f.king = false;
          }
          self.land(Duration::ZERO, None);
        }
        match t.king {
          EngineKind::HostCells => {
            self.tiles_ahead = false;
            self.tiles_at = None;
          }
          #[cfg(feature = "gpu")]
          EngineKind::GpuSharedTile => {
            if let Some(g) = self.gpu.as_mut() {
              g.invalidate();
            }
          }
          _ => {}
        }
        self.lane_home(eng, &sh, true);
        self.tiles_ahead = t.x == EngineKind::HostCells;
        self.tiles_at = None;
        self.generation = at;
        if at > gen {
          rep.add(t.x, at - gen, 0.0, Duration::ZERO);
          self.account(t.x, at - gen, 0.0, Duration::ZERO);
          rep.generation = at;
        } else {
          self.last_engine = Some(t.x);
        }
        self.reap(false);
      }
      None => {
        // the recursion: its flight is the king's from here on, and comes home when it is
        // asked to
        let Some(f) = self.race.flight.as_mut().filter(|f| f.out) else { return false };
        f.king = true;
        f.sh.king.store(true, SeqCst);
        f.sh.shown.store(f.sh.landings.load(SeqCst).wrapping_sub(1), SeqCst);
        f.sh.striding.store(false, SeqCst);
        at = f.sh.at.load(SeqCst);
        pace = 0.0;
        match t.king {
          EngineKind::HostCells => {
            self.tiles_ahead = false;
            self.tiles_at = None;
            match (self.tiles.as_mut(), self.sparse.as_mut()) {
              (Some(t), _) => t.clear(),
              (None, Some(e)) => e.release(),
              (None, None) => {}
            }
          }
          #[cfg(feature = "gpu")]
          EngineKind::GpuSharedTile => {
            if let Some(g) = self.gpu.as_mut() {
              g.invalidate();
            }
          }
          _ => {}
        }
        self.last_engine = Some(EngineKind::Host);
      }
    }
    self.sched.cycles.reset();
    self.trace = None;
    self.bbox_cache = (NONE, 0, 0, 0.0);
    // (held, as its record says)
    self.races.chased += 1;
    self.races.changed += 1;
    self.races.leapt += (t.x == EngineKind::Host) as u64;
    self.races.from_gpu += (t.king == EngineKind::GpuSharedTile) as u64;
    // the old king's next trial waits; the new king's schedule begins anew
    self.race.due[idx(t.king)] = Some(Instant::now() + took.max(tt.first) * tt.rest_of(t.king));
    self.race.len[idx(t.king)] = None;
    self.race.len[idx(t.x)] = None;
    self.race.unheld[idx(t.x)] = 0;
    self.race.seen = [0.0; 32];
    self.race.took = [0.0; 32];
    self.race.strikes = 0;
    // its first strides: as long as its pace fits the budget
    if t.x != EngineKind::Host && pace > 0.0 && !self.race.budget.is_zero() {
      self.race.pace_gen = pace;
      let fit = (self.race.budget.as_secs_f64() * 0.5 / pace) as u64;
      self.race.pace_k = log2_floor(fit.max(1)).min(30);
    }
    self.race_record(rec);
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Trial, format!("trial: {:?} is king in place of {:?} at generation {at}, {:.3} s after generation {} (handed over in {:.3} ms)", t.x, t.king, t.began.elapsed().as_secs_f64(), t.f, ts.elapsed().as_secs_f64() * 1e3));
    }
    self.races.longest_hold = self.races.longest_hold.max(ts.elapsed());
    crate::trace::part(crate::trace::Part::Conversion, ts.elapsed());
    true
  }

  /// A trial begins if one is due, and one in progress is judged: `true` when the king changed.
  fn trial_turn(&mut self, king: EngineKind, rep: &mut StepReport) -> bool {
    if self.race.trial.is_some() {
      return self.trial_judge(rep);
    }
    if let Some(x) = self.trial_due(king, Instant::now()) {
      self.trial_start(x, king);
    }
    false
  }

  // ---- strides --------------------------------------------------------------------------------

  /// A stride of the king on this thread, a trial judged after it. `true` beside the report: the
  /// stride was cut short by the trial (its challenger stood at the stride's end first, or became
  /// king), not from outside: what is left of it is the caller's to run.
  fn king_stride(&mut self, king: EngineKind, gens: u64, aim: u64, hub: &Hub) -> (StepReport, bool) {
    let g0 = self.generation;
    self.trial_aim(g0, gens, aim);
    if self.regime().is_none() && self.race.trial.is_none() {
      // a trial that is due begins with the stride: its challenger runs beside it, from here
      if let Some(x) = self.trial_due(king, Instant::now()) {
        self.trial_start(x, king);
        self.trial_aim(g0, gens, aim);
      }
    }
    let cap = self.host_step_cap;
    let mut rep = match king {
      EngineKind::HostCells => self.run_cpu(gens, Some(Regime::PlainCells), hub),
      EngineKind::GpuSharedTile => self.gpu_stride(gens, hub),
      _ => self.run_cpu(gens, Some(Regime::HostRecursion), hub),
    };
    if self.host_step_cap < cap {
      // (the longest step was lowered for the memory: for a while, not for good [6])
      let tc = self.config.tuning.trials.ceiling;
      let wait = self.race.cap_until.filter(|c| c.0.elapsed() < c.1 * 2).map_or(tc.0, |c| (c.1 * 2).min(tc.1));
      self.race.cap_until = Some((Instant::now(), wait));
    }
    let mut ours = self.trial_stride_over(rep.wall);
    if self.regime().is_none() && self.race.trial.is_some() && self.trial_judge(&mut rep) {
      rep.interrupted = rep.generations < gens;
      ours = true;
    }
    (rep, ours)
  }

  /// `gens` generations as one stride of a run of many, on this thread ([`Universe::advance`]):
  /// the king runs it. A stride shorter than the recursion's shortest step is not the
  /// recursion's: plain cells take it where the content is theirs.
  pub(crate) fn stride(&mut self, gens: u64, hub: &Hub) -> StepReport {
    self.striding = true;
    // (strides go on after this one: the GPU's grid gets room for what follows)
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut() {
      g.set_horizon(4096);
    }
    self.race.observed = hub.observers.load(std::sync::atomic::Ordering::Relaxed) > 0;
    // (the recursion's strides here are run on this thread: a flight comes home)
    self.race_land();
    if self.race.cap_until.is_some_and(|c| c.0.elapsed() >= c.1) {
      self.host_step_cap = 62;
    }
    // the GPU's grid outgrew what a run of strides keeps there: its state comes to the quadtree,
    // and the recursion holds it from here on
    #[cfg(feature = "gpu")]
    if self.cpu_bulk() && self.gpu_outgrown() && !self.host_left_out() {
      self.gpu_to_host();
    }
    let rep = if !self.cpu_bulk() {
      self.race_home();
      self.run(gens, None, hub)
    } else if self.race_again && gens >= 64 {
      // a race that was asked for: every engine at once in this stride, whatever it takes
      self.race_again = false;
      self.race_home();
      self.race_in_stride(gens, hub)
    } else {
      let king = self.king();
      if king == EngineKind::Host && gens < 1 << MIN_STEP && self.regime().is_none() {
        // (shorter than the recursion's shortest step: plain cells take it where the content is
        // theirs, [`Core::run_cpu`])
        self.race_home();
        self.run_cpu(gens, None, hub)
      } else {
        // the king's stride; where the trial cut it short (the challenger stood at its end
        // first, or became king on the way), whoever is king runs what is left of it
        let t0 = Instant::now();
        let aim = self.generation.saturating_add(gens);
        let mut rep = StepReport::default();
        let mut king = king;
        loop {
          let left = aim.saturating_sub(self.generation);
          let (r, ours) = if king == EngineKind::Host && left < 1 << MIN_STEP && self.regime().is_none() {
            self.race_home();
            (self.run_cpu(left, None, hub), false)
          } else {
            self.king_stride(king, left, aim, hub)
          };
          merge(&mut rep, &r);
          if self.flying() {
            // the recursion became king in this stride: it comes home with what it made of it
            let patience = self.race.pause.clamp(Duration::from_millis(1), Duration::from_millis(16));
            self.land(patience, Some(&mut rep));
          }
          let was = std::mem::replace(&mut king, self.king());
          if self.generation >= aim || !ours || (r.generations == 0 && was == king) {
            break;
          }
        }
        rep.wall = t0.elapsed();
        rep.generation = self.generation;
        rep.interrupted = self.generation < aim;
        rep
      }
    };
    #[cfg(feature = "gpu")]
    if let Some(g) = self.gpu.as_mut() {
      g.set_horizon(0);
    }
    self.striding = false;
    rep
  }

  /// A race of every engine held in this stride ([`Universe::race_again`], [`Core::duel`]): the
  /// GPU runs in it from the state plain cells hold, or lends its own to the host's engines.
  fn race_in_stride(&mut self, gens: u64, hub: &Hub) -> StepReport {
    #[cfg(feature = "gpu")]
    {
      let king = self.king();
      let gen0 = self.generation;
      let fed = king == EngineKind::HostCells && self.feed_gpu(gens);
      let lent = king == EngineKind::GpuSharedTile && self.lend(None);
      let held0 = self.races.held;
      let rep = self.run_cpu(gens, self.regime(), hub);
      if lent || fed {
        // a grid still lent took no part: where the GPU held the state it is the state yet if
        // nothing ran; else it is stale, or a copy of what plain cells hold
        let same = self.generation == gen0;
        if let Some(g) = self.gpu.as_mut().filter(|g| g.is_lent()) {
          if same && lent {
            g.take_back();
            self.tiles_ahead = false;
            self.tiles_at = None;
          } else {
            g.invalidate();
          }
        }
      }
      // (the duels it held are counted as they are recorded, [`Core::race_record`]; of those, one
      // the GPU ran from its own grid)
      self.races.from_gpu += (lent && self.races.held > held0) as u64;
      rep
    }
    #[cfg(not(feature = "gpu"))]
    {
      // (the duels it held are counted as they are recorded, [`Core::race_record`])
      self.run_cpu(gens, self.regime(), hub)
    }
  }

  /// The state the GPU holds comes to the quadtree, and the GPU holds it no more.
  #[cfg(feature = "gpu")]
  fn gpu_to_host(&mut self) {
    self.race_stop();
    self.sync_host();
    if let Some(g) = self.gpu.as_mut() {
      g.invalidate();
    }
    if tracing() {
      crate::trace::line(crate::trace::TraceKind::Race, "race: the GPU's grid outgrew a run of strides: the recursion holds the state".to_string());
    }
  }

  /// The king's pace changed [3]: four strides in a row ran off the pace of strides of their
  /// length by the factor.
  fn pace_seen(&mut self, k: u32, r: &StepReport, gens: u64) {
    let tp = self.config.tuning.trials;
    if r.generations != gens || r.wall < tp.min_timed {
      return;
    }
    let (rate, at) = (r.gens_per_s() as f32, (k as usize).min(31));
    let was = self.race.seen[at];
    if was == 0.0 {
      self.race.seen[at] = rate;
    } else if rate > tp.off_pace as f32 * was || rate < was / tp.off_pace as f32 {
      self.race.strikes += 1;
      if self.race.strikes >= tp.strikes {
        self.race.strikes = 0;
        self.race.seen = [0.0; 32];
        self.race.took = [0.0; 32];
        self.race_due_now();
      }
    } else {
      self.race.strikes = 0;
      self.race.seen[at] = was + (rate - was) * 0.25;
    }
  }

  /// A run within a time budget, `cap` generations at most ([`Universe::step_within`]); `unending`:
  /// the caller set no end (a cap is then the universe's edge alone).
  ///
  /// A linear king runs strides on this thread [4]: a power of two that grows while one takes
  /// less than three tenths of the budget and shrinks when one takes more than three quarters,
  /// remembered from call to call; what the budget leaves after it goes to shorter strides. The
  /// watch interrupts a stride that is still running when the budget is over by half.
  ///
  /// The recursion as king flies [5]: this thread waits for it to park at a landing once the
  /// budget is over, brings it home with what it landed, and reports that; while its step goes
  /// on past the budget the call returns with nothing run, and the flight goes on [7].
  pub(super) fn run_for(&mut self, budget: Duration, cap: u64, unending: bool, hub: &Hub, watch: &Watch) -> StepReport {
    let t0 = Instant::now();
    let mut rep = StepReport::default();
    let tb = self.config.tuning.budget;
    let mut target = self.generation.saturating_add(cap).min(crate::END);
    if self.race.flight.as_ref().is_some_and(|f| f.out && f.king && f.sh.target.load(SeqCst) > target) {
      // the run ends sooner than the flight was sent for: it comes home, and the run goes on from
      // where it stands
      let patience = self.race.pause.clamp(Duration::from_millis(1), Duration::from_millis(16));
      self.land(patience, Some(&mut rep));
      target = target.max(self.generation);
    }
    let max_pace = if unending || cap >= UNENDING { tb.max_pace_log2 } else { 62 };
    let gpu_pace = tb.min_pace_log2.0;
    self.race.budget = budget;
    self.race.observed = hub.observers.load(std::sync::atomic::Ordering::Relaxed) > 0;
    self.slicing = true;
    // a shorter stride that fills what the budget leaves
    let mut fill: Option<u32> = None;
    loop {
      let gen = if self.flying() { self.race.flight.as_ref().map_or(self.generation, |f| f.sh.at.load(SeqCst)) } else { self.generation };
      if gen >= target {
        if self.flying() {
          self.land(budget, Some(&mut rep));
        }
        if self.race.trial.is_some() {
          // (nothing is left to run: the trial ends undecided)
          self.race_stop();
        }
        break;
      }
      let left = target - self.generation;
      // (with the recursion left out of the race, the GPU keeps a grid however large, as a hold
      // on it has it)
      #[cfg(feature = "gpu")]
      if self.gpu_outgrown() && !self.host_left_out() {
        self.gpu_to_host();
      }
      let king = self.king();
      if king == EngineKind::Host && self.host_left_out() && self.pinned().is_none() {
        // (the state came home in this call and the recursion is left out of the race: the next
        // call gives it to an engine of the race, [`Core::place`])
        break;
      }
      if king == EngineKind::Host {
        if self.race.observed {
          // (observers read the quadtree between strides: the recursion stays on this thread)
          let k = self.race.climb.as_ref().map_or(MIN_STEP, |c| c.k).min(log2_floor(left)).min(20);
          watch.arm(t0 + budget + budget / 2);
          let r = self.stride(1u64 << k, hub);
          if watch.disarm() {
            self.interrupt.store(false, SeqCst);
          }
          merge(&mut rep, &r);
          rep.interrupted = r.interrupted;
          break;
        }
        if !self.flying() {
          // at home: what the recursion does not take, and what has to be done here first (the
          // generations below its shortest step, before it flies, while the state is the one at
          // hand: at the end they would be run on the state far ahead)
          let aim = if self.rule.alternates() { target & !1 } else { target };
          let below = aim.saturating_sub(self.generation) % (1 << MIN_STEP);
          if left < 1 << MIN_STEP || self.needs_parity_step() || below > 0 {
            let n = if self.needs_parity_step() {
              1
            } else if left < 1 << MIN_STEP {
              left
            } else {
              below
            };
            let r = self.stride(n, hub);
            merge(&mut rep, &r);
            if r.interrupted || r.generations == 0 || self.interrupt.load(SeqCst) {
              rep.interrupted = r.interrupted;
              break;
            }
            continue;
          }
        }
        if self.fly_for(t0, budget, target, &mut rep) {
          // (the king changed: its strides, in what is left of the budget)
          continue;
        }
        break;
      }
      // a linear king: its strides on this thread
      if self.reclaim_job.is_some() {
        let slice = budget.saturating_sub(t0.elapsed()).max(Duration::from_micros(400));
        if self.reclaim_turn(slice) {
          rep.held = true;
          break;
        }
      }
      let on_gpu = king == EngineKind::GpuSharedTile;
      // On the GPU with epochs ahead, a stride returns when the epoch before it is done, and its
      // time says nothing of its own length (taken for it, the pace climbed a length too far and
      // fell back two, and frames waited for epochs of 5 ms on the queue: 2026-12-17). The length
      // follows what the epochs of each length take instead ([`GpuCore::ahead_times`]), aiming
      // at a share of the budget (`Budget::gpu_ahead`), which is also what a frame drawn on the
      // same queue waits for. An epoch costs a fixed time and its generations, t(k) = L + c 2^k,
      // so the next length's time follows from two, t(k+1) = 3 t(k) - 2 t(k-1) (from one, at most
      // twice it), and is taken where that fits; a length that took half as long again as the
      // aim is left. (By the generations a second instead, the fixed time of the shortest
      // strides held the pace at 16 generations: 46,000 generations a second.)
      #[cfg(feature = "gpu")]
      let ahead = if on_gpu { self.gpu.as_ref().and_then(|g| g.ahead_times()) } else { None };
      #[cfg(not(feature = "gpu"))]
      let ahead: Option<[f64; 64]> = None;
      if let Some(t) = &ahead {
        let aim = budget.as_secs_f64() * tb.gpu_ahead;
        let k = self.race.pace_k.clamp(gpu_pace, max_pace) as usize;
        let (here, down) = (t[k.min(63)], if k > 0 { t[k - 1] } else { 0.0 });
        let next = if down > 0.0 { 3.0 * here - 2.0 * down } else { 2.0 * here };
        self.race.pace_k = if here <= 0.0 {
          k as u32
        } else if here > 1.5 * aim && k as u32 > gpu_pace {
          k as u32 - 1
        } else if next <= aim && (k as u32) < max_pace {
          k as u32 + 1
        } else {
          k as u32
        };
      }
      let pace = self.race.pace_k.min(max_pace).max(if on_gpu { gpu_pace } else { 0 });
      let k = fill.unwrap_or(pace).min(log2_floor(left));
      // (an alternating rule: a linear king stands on even generations between its strides,
      // where the recursion can take its state [3])
      let k = if self.needs_parity_step() { 0 } else { k };
      // (a stride one length shorter, once: what a stride on the GPU costs whatever its length)
      let learn = std::mem::take(&mut self.race.shorter) && fill.is_none() && on_gpu && ahead.is_none() && k > 0 && k == pace;
      let k = if learn { k - 1 } else { k };
      // a single generation runs to its end: a universe too large for the budget still advances
      if k > 0 {
        watch.arm(t0 + budget + budget / 2);
      }
      let t = Instant::now();
      let gens = 1u64 << k;
      self.striding = true;
      #[cfg(feature = "gpu")]
      if let Some(g) = self.gpu.as_mut() {
        g.set_horizon(4096);
      }
      let span = crate::trace::begin("stride");
      let (r, ours) = if self.cpu_bulk() { self.king_stride(king, gens, target, hub) } else { (self.run(gens, None, hub), false) };
      #[cfg(feature = "gpu")]
      if let Some(g) = self.gpu.as_mut() {
        g.set_horizon(0);
      }
      self.striding = false;
      let dt = t.elapsed();
      let late = watch.disarm();
      span.end(|| format!("2^{k}: {} of {gens} generations by {:?}{}", r.generations, r.by_engine.iter().map(|e| e.0).collect::<Vec<_>>(), if late { ", past the deadline" } else { "" }));
      // (a line a stride: printed for every one, recorded for those of a millisecond or more, which
      // would otherwise push every other record out of the ring within a second)
      if crate::trace::printing() || (crate::trace::recording() && dt >= Duration::from_millis(1)) {
        crate::trace::line_with(crate::trace::TraceKind::Stride, Some(dt), Some(self.generation), format!("run_for: stride 2^{k}{}: {} generations in {:.3} ms by {:?}{}", if fill.is_some() { " (filling)" } else { "" }, r.generations, dt.as_secs_f64() * 1e3, r.by_engine.iter().map(|e| e.0).collect::<Vec<_>>(), if late { ", past the deadline" } else { "" }));
      }
      merge(&mut rep, &r);
      let switched = self.king() != king;
      if late {
        // the stride was too long for the budget: shorter ones from here on
        self.interrupt.store(false, SeqCst);
        rep.held |= r.generations == 0;
        if !switched {
          self.race.pace_k = k.saturating_sub(2);
        }
        break;
      }
      if (r.interrupted && !switched && !ours) || self.interrupt.load(SeqCst) {
        rep.interrupted = true;
        break;
      }
      if switched || (ours && r.interrupted) {
        // (the trial cut the stride short: whoever is king goes on)
        fill = None;
        if t0.elapsed() >= budget {
          break;
        }
        continue;
      }
      if r.generations == 0 {
        break;
      }
      let per = dt.as_secs_f64() / r.generations as f64;
      self.race.pace_gen = if self.race.pace_gen > 0.0 { 0.5 * (self.race.pace_gen + per) } else { per };
      // (with epochs ahead, what the next stride takes is what its epochs took)
      #[cfg(feature = "gpu")]
      let ahead = if on_gpu { self.gpu.as_ref().and_then(|g| g.ahead_times()) } else { None };
      let per = ahead.as_ref().map(|t| t[(k as usize).min(63)]).filter(|&s| s > 0.0).map_or(per, |s| s / (1u64 << k) as f64);
      if fill.is_none() && ahead.is_none() {
        self.pace_seen(k, &r, gens);
        // (a stride with a dispatch's latency in it is as well twice as long)
        let (grow, shrink) = if on_gpu { tb.stride_band_gpu } else { tb.stride_band };
        let whole = r.generations == gens;
        if whole {
          let (at, secs) = ((k as usize).min(31), dt.as_secs_f32());
          let was = self.race.took[at];
          self.race.took[at] = if was > 0.0 { was + (secs - was) * 0.5 } else { secs };
        }
        if learn {
          // (the shorter stride was for its time alone: the pace stays)
        } else if dt < budget.mul_f64(grow) {
          // (a stride the end of the run made shorter than the pace's says nothing of the pace)
          self.race.pace_k = (k + 1).min(max_pace).max(self.race.pace_k);
        } else if dt > budget.mul_f64(shrink) && k > 0 {
          self.race.pace_k = k - 1;
        } else if on_gpu && whole && k > 0 && k < max_pace {
          // Within the band on the GPU [3]: a stride there costs a dispatch's latency and its
          // generations, t(k) = L + c 2^k, and the latency alone can fill the band's lower half
          // (1.2 ms of a 2 ms budget for 16 generations, 1.6 ms for 128): the band holds any
          // length it is entered with. The next length's time follows from two lengths,
          // t(k+1) = 3 t(k) - 2 t(k-1); it is taken where that fits the band.
          let limit = budget.as_secs_f64() * shrink;
          let t = |j: u32| self.race.took[(j as usize).min(31)] as f64;
          let (here, up, down) = (t(k), t(k + 1), t(k - 1));
          let next = 3.0 * here - 2.0 * down;
          if down == 0.0 {
            self.race.shorter = true;
          } else if next <= limit && (up == 0.0 || up <= limit || next <= 0.75 * limit) {
            // (a next length that was too long when it was last run is run again where the two
            // lengths below it say that it fits by a quarter)
            self.race.pace_k = (k + 1).min(max_pace).max(self.race.pace_k);
          }
        }
      }
      // what is next: the pace's stride if it fits what is left, else the longest shorter one
      let rest = budget.saturating_sub(t0.elapsed()).as_secs_f64();
      let want = self.race.pace_k.min(max_pace);
      if per * (1u64 << want) as f64 <= rest {
        fill = None;
        continue;
      }
      let least = if on_gpu { (1u64 << gpu_pace) as f64 } else { 1.0 };
      let fit = rest * tb.fill / per;
      if fit < least || want == 0 {
        break;
      }
      fill = Some(log2_floor(fit as u64).min(want - 1));
    }
    self.slicing = false;
    if !self.race.across {
      if self.flying() {
        // the run ends with the call: the recursion comes home with what it landed (a challenger
        // that became king in this call among them), a step still running half a budget later
        // given up
        self.land(budget / 2, Some(&mut rep));
      }
      // (a challenger runs no further than the universe stands)
      let g = self.generation;
      if let Some(t) = self.race.trial.as_ref() {
        match (t.lane.as_ref(), self.race.flight.as_ref()) {
          (Some(l), _) => l.sh.target.store(g, SeqCst),
          (None, Some(f)) if f.out && !f.king => f.sh.target.store(g, SeqCst),
          _ => {}
        }
      }
      self.race.aim = g;
    }
    rep.wall = t0.elapsed();
    rep.generation = self.generation;
    rep
  }

  /// The recursion flies as king until the budget is over: it leaves if it is home, and comes
  /// home with what it landed when it parks at a landing past the budget's end [7]. `true` when
  /// a challenger became king meanwhile.
  fn fly_for(&mut self, t0: Instant, budget: Duration, target: u64, rep: &mut StepReport) -> bool {
    let until = t0 + budget;
    self.race.aim = target;
    if !self.host_out() {
      self.launch(true, target, None, MIN_STEP);
    }
    let Some(f) = self.race.flight.as_ref().filter(|f| f.out && f.king) else { return false };
    let sh = f.sh.clone();
    *sh.waiter.lock().unwrap() = Some(std::thread::current());
    sh.target.store(target, SeqCst);
    // (a little before the budget's end: the landing after it is the frame's)
    sh.due.store(ns() + (budget - budget / 8).saturating_sub(t0.elapsed()).as_nanos() as u64, SeqCst);
    f.worker.thread.unpark();
    let alt = self.rule.alternates();
    loop {
      let at = sh.at.load(SeqCst);
      let landed = sh.landings.load(SeqCst) != sh.shown.load(SeqCst);
      let there = at >= if alt { target & !1 } else { target } || target - at < 1 << MIN_STEP;
      if sh.parked.load(SeqCst) && (landed || there) {
        // it stands at a landing: home with it
        self.land(budget, Some(rep));
        return false;
      }
      if sh.failed.load(SeqCst) || sh.done.load(SeqCst) {
        self.land(Duration::ZERO, Some(rep));
        return false;
      }
      if self.interrupt.load(SeqCst) {
        rep.interrupted = true;
        if !self.race.across {
          let patience = self.race.pause.clamp(Duration::from_millis(1), Duration::from_millis(16));
          self.land(patience, Some(rep));
        }
        return false;
      }
      let now = Instant::now();
      if now >= until {
        if !self.race.across {
          // the run ends with the call: home with what it landed, a step still running half a
          // budget later given up (what it memoized stays, and the next call takes it again)
          self.land(budget / 2, Some(rep));
        }
        return false;
      }
      self.flight_watch();
      if sh.changed.swap(false, SeqCst) {
        self.race_due_now();
      }
      if self.regime().is_none() && (self.race.trial.is_some() || !self.race.retiring.is_empty() || self.race.due.iter().any(|d| d.is_none_or(|t| now >= t))) {
        self.reap(false);
        if self.trial_turn(EngineKind::Host, rep) {
          return true;
        }
      }
      std::thread::park_timeout((until - now).min(Duration::from_millis(1)));
    }
  }
}

/// `r`'s engines, epochs and generation into `rep`.
fn merge(rep: &mut StepReport, r: &StepReport) {
  for (e, et) in &r.by_engine {
    rep.add(*e, et.generations, et.cell_updates, et.wall);
  }
  rep.epochs += r.epochs;
  rep.held |= r.held;
}

#[cfg(not(target_arch = "x86_64"))]
impl Core {
  pub(crate) fn host_out(&self) -> bool {
    false
  }
  pub(crate) fn flying(&self) -> bool {
    false
  }
  pub(crate) fn gpu_out(&self) -> bool {
    false
  }
  pub(crate) fn cells_out(&self) -> bool {
    false
  }
  pub(crate) fn race_busy(&self) -> bool {
    false
  }
  pub(crate) fn race_cores(&self) -> usize {
    0
  }
  pub(crate) fn racing(&self) -> bool {
    false
  }
  pub(crate) fn trial_now(&self) -> Option<(Instant, EngineKind, Vec<EngineKind>)> {
    None
  }
  pub(crate) fn flight_gauges(&self) -> Option<FlightGauges> {
    None
  }
  pub(crate) fn flight_step(&self) -> Option<(u32, Duration)> {
    None
  }
  pub(crate) fn race_land(&mut self) {}
  pub(crate) fn race_stop(&mut self) {}
  pub(crate) fn race_home(&mut self) {}
  pub(crate) fn race_forget(&mut self) {}
  pub(crate) fn race_due_now(&mut self) {}
  pub(crate) fn race_tend(&mut self) {}
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A room cut at the edge ends on the roundest generation in its second half: the movie's room
  /// of 2^61 - 3678 from the start is cut to 2^60, and every room keeps more than half its
  /// length, and stays where it reaches the end or is shorter than 2^20.
  #[test]
  fn a_room_ends_on_the_roundest_generation_of_its_second_half() {
    use crate::universe::round_landing;
    assert_eq!(round_landing(0, (1 << 61) - 3678), 1 << 60);
    // (from 5 short of 2^61, a room of 3 * 2^20 ends at 2^61 + 2^21)
    assert_eq!(round_landing((1 << 61) - 5, 3 << 20), (1 << 21) + 5);
    assert_eq!(round_landing((1 << 61) - 5, 100), 100);
    assert_eq!(round_landing(7, 1), 1);
    assert_eq!(round_landing(5, u64::MAX), u64::MAX);
    assert_eq!(round_landing(crate::END - 10, 10), 10);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
      x ^= x << 13;
      x ^= x >> 7;
      x ^= x << 17;
      x
    };
    for _ in 0..20_000 {
      let gen = next() % (crate::END / 2);
      let room = (next() >> (next() % 62)).max(1).min(crate::END - gen - 1);
      let r = round_landing(gen, room);
      if room < crate::universe::ROUND_FROM {
        assert_eq!(r, room);
        continue;
      }
      assert!(r <= room && r > room / 2, "{gen} {room} -> {r}");
      // (no generation of the second half is rounder)
      let tz = (gen + r).trailing_zeros();
      let lo = gen + room / 2;
      let rounder = (tz + 1..63).any(|b| {
        let m = ((gen + room) >> b) << b;
        m > lo
      });
      assert!(!rounder, "{gen} {room} -> {r}");
    }
  }

  fn knobs() -> crate::tuning::Trials {
    crate::tuning::Trials::default()
  }

  /// A state as blocks, into the quadtree and back: the blocks as they went in, one that
  /// repeats among them (copied from its first, not walked again); no copy of more blocks than
  /// asked for, and none once the walk is told to leave.
  #[test]
  fn a_quadtree_comes_back_as_the_blocks_it_was_made_of() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut e = Engine::new(&rule, 3, 3);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
      seed ^= seed << 13;
      seed ^= seed >> 7;
      seed ^= seed << 17;
      seed
    };
    let soup: Vec<u64> = (0..64).map(|_| next()).collect();
    let other: Vec<u64> = (0..64).map(|_| next() & next()).collect();
    // (the first and the last hold the same cells, far apart)
    let blocks = [((-3, 2), &soup), ((0, 0), &other), ((5, -7), &other), ((40, 41), &soup)];
    let nodes: Vec<((i32, i32), u32)> = blocks.iter().map(|&(at, rows)| (at, e.node_from_rows(rows))).collect();
    let (id, level, x, y) = e.root_from_blocks(nodes, 6);
    let r = Root { id, level, x, y };
    let rows = tree_rows(&mut e, r, 1, 16, &mut || false).expect("four blocks of sixteen");
    let mut got: Vec<((i32, i32), Vec<u64>)> = rows.pos.iter().enumerate().map(|(s, &at)| (at, rows.block(s).to_vec())).collect();
    got.sort();
    let mut want: Vec<((i32, i32), Vec<u64>)> = blocks.iter().map(|&(at, rows)| (at, rows.clone())).collect();
    want.sort();
    assert_eq!(got, want);
    assert!(tree_rows(&mut e, r, 1, 3, &mut || false).is_none(), "more blocks than asked for");
    assert!(tree_rows(&mut e, r, 1, 16, &mut || true).is_none(), "told to leave");
  }

  /// The events take a box of 2^24 cells with their margin, and no more.
  #[test]
  fn the_events_take_a_box_of_their_size() {
    assert!(events_take(64, 64));
    assert!(events_take(3840, 3840));
    assert!(!events_take(3841, 3841));
    assert!(!events_take(1 << 20, 64));
  }

  /// A run of steps on a universe whose step of `2^k` takes `cost(k)` seconds, for `seconds`:
  /// the climb at its end, and the generations made.
  fn fly(c: &mut Climb, t: &crate::tuning::Trials, seconds: f64, cost: &dyn Fn(u32) -> f64) -> f64 {
    let mut now = Instant::now();
    let (mut spent, mut gens) = (0.0, 0.0);
    while spent < seconds {
      let k = c.next(62, now, t);
      let took = Duration::from_secs_f64(cost(k));
      now += took;
      spent += took.as_secs_f64();
      gens += (1u64 << k) as f64;
      c.landed(took, true, 62, now, t);
      if k == 62 {
        break;
      }
    }
    gens
  }

  /// Steps that cost the same whatever their length: the exponent climbs by two a step.
  #[test]
  fn a_known_universe_climbs_to_the_longest_step() {
    let t = knobs();
    let mut c = Climb::new(MIN_STEP, true);
    let now = Instant::now();
    let mut steps = 0;
    while c.next(62, now, &t) < 62 && steps < 100 {
      c.landed(Duration::from_micros(50), true, 62, now, &t);
      steps += 1;
    }
    assert_eq!(c.next(62, now, &t), 62);
    assert!(steps <= 56, "{steps} steps to 2^62");
  }

  /// Steps whose cost doubles with their length: nothing is lost to the longer ones, and a
  /// display's flight never stands still for more than the stand's share of the time flown.
  #[test]
  fn a_universe_of_noise_keeps_its_pace() {
    let t = knobs();
    let cost = |k: u32| 50e-6 * (1u64 << k) as f64;
    let mut c = Climb::new(MIN_STEP, true);
    let mut now = Instant::now();
    let (mut spent, mut gens) = (0.0, 0.0);
    while spent < 60.0 {
      let k = c.next(62, now, &t);
      let took = cost(k);
      assert!(took <= (t.stand * spent).max(2.0 * t.still.as_secs_f64()) + 1e-9, "a step of {took} s after {spent} s");
      now += Duration::from_secs_f64(took);
      spent += took;
      gens += (1u64 << k) as f64;
      c.landed(Duration::from_secs_f64(took), true, 62, now, &t);
    }
    assert!(gens >= 0.99 * spent / 50e-6, "{gens} generations in {spent} s");
  }

  /// A pace that gets worse with the length (a memo that does not hold the longer steps): the
  /// excursions lose no more than their allowance, and the run keeps most of the home pace.
  #[test]
  fn a_worsening_pace_costs_no_more_than_the_allowance() {
    let t = knobs();
    let cost = |k: u32| 20e-6 * (1u64 << k) as f64 * 1.5f64.powi(k as i32 - MIN_STEP as i32);
    let mut c = Climb::new(MIN_STEP, true);
    let gens = fly(&mut c, &t, 60.0, &cost);
    let best = 60.0 / 20e-6;
    assert!(gens >= (1.0 - 2.0 * t.allowance) * best, "{gens} generations of {best}");
    assert_eq!(c.home, MIN_STEP);
  }

  /// A plateau: twelve lengths at which a generation costs the same, a hump on the way, and
  /// past them steps that cost nothing. The climb crosses it, as Golly's doubling does: a
  /// challenger in the time of one step of each length, a king within its allowance.
  #[test]
  fn a_plateau_is_crossed() {
    let t = knobs();
    let cost = |k: u32| match k {
      0..=9 => 1e-3,
      10 => 8e-3,
      11..=21 => 1e-3 * (1u64 << (k - 9)) as f64,
      _ => 30e-6,
    };
    // (Golly's way takes the sum of one step of each length: 8.2 s)
    for watched in [true, false] {
      let mut c = Climb::new(MIN_STEP, watched);
      fly(&mut c, &t, 120.0, &cost);
      assert_eq!(c.next(62, Instant::now(), &t), 62, "watched {watched}: home 2^{} after {} s", c.home, c.flown);
      assert!(c.flown <= if watched { 60.0 } else { 8.5 }, "watched {watched}: {} s to cross", c.flown);
    }
  }

  /// A step left for the universe and taken again cost what all its attempts took: the last
  /// one finds the others' work in the memo, and its own time alone would read as a better pace.
  #[test]
  fn a_step_taken_again_counts_its_attempts() {
    let t = knobs();
    let now = Instant::now();
    let mut c = Climb::new(10, true);
    c.landed(Duration::from_millis(10), true, 62, now, &t);
    assert_eq!(c.next(62, now, &t), 11);
    for _ in 0..9 {
      c.left(Duration::from_millis(100));
      assert!(c.retaking());
    }
    c.landed(Duration::from_millis(1), false, 62, now, &t);
    assert!(!c.retaking());
    assert_eq!(c.home, 10, "the step cost 0.9 s, not the millisecond of its last attempt");
    assert_eq!(c.next(62, now, &t), 10);
  }

  /// The memory's rent: a reclaim is charged to the steps by the bytes they filled, not to the
  /// step it fell into. Of two lengths that take the same time a generation, the one that fills
  /// less of the memo's room a generation is home.
  #[test]
  fn a_reclaim_is_charged_by_the_bytes_filled() {
    let t = knobs();
    let now = Instant::now();
    let mut c = Climb::new(12, true);
    // a step of 2^12 takes 4 ms and fills 8 MiB (a shorter one its share of both); the room of
    // 32 MiB is reclaimed in 40 ms when it is full, within the step that fills it
    let mut room = 0u64;
    for _ in 0..60 {
      let k = c.next(12, now, &t);
      let scale = (1u64 << k) as f64 / 4096.0;
      let (bytes, secs) = (((8u64 << 20) as f64 * scale) as u64, 0.004 * scale);
      if room + bytes >= 32 << 20 {
        let before = (32u64 << 20) - room;
        c.fill(before);
        c.reclaimed(Duration::from_millis(40));
        c.fill(bytes - before);
        c.rented(bytes, Duration::from_millis(40));
        c.landed(Duration::from_secs_f64(secs + 0.040), false, 12, now, &t);
        room = bytes - before;
      } else {
        c.fill(bytes);
        c.rented(bytes, Duration::ZERO);
        c.landed(Duration::from_secs_f64(secs), true, 12, now, &t);
        room += bytes;
      }
    }
    assert_eq!(c.home, 12, "the shorter step costs the same a generation, rent and all");
    // 40 ms a reclaim over 32 MiB filled between two: 10 ms of rent a step, 14 ms in all
    let pace = c.pace * 4096.0;
    assert!((pace - 0.014).abs() < 0.002, "a step of 2^12 costs {pace} s with its rent");
    assert!((c.rent * (32u64 << 20) as f64 - 0.040).abs() < 0.004, "the rent of the room between two reclaims is one reclaim");
  }

  /// A home step given up at its limit is followed by shorter ones; an excursion's ends the
  /// excursion.
  #[test]
  fn a_step_given_up_is_made_shorter() {
    let t = knobs();
    // (a challenger's steps have no limit but its trial)
    assert!(Climb::new(20, false).limit(&t).is_none());
    let mut c = Climb::new(20, true);
    let now = Instant::now();
    c.landed(Duration::from_millis(1), true, 62, now, &t);
    assert_eq!(c.next(62, now, &t), 21);
    let limit = c.limit(&t).expect("a limit from the step before");
    assert!(limit >= t.deadline.0);
    c.gave_up(limit);
    assert_eq!(c.next(62, now, &t), 20);
    c.gave_up(limit);
    assert_eq!(c.next(62, now, &t), 19);
    c.gave_up(limit);
    assert_eq!(c.next(62, now, &t), 17);
  }

  #[test]
  fn the_memos_room_leaves_the_rebuild_its_place() {
    let least = 1.0 / 8.0;
    assert_eq!(room_of(800, 0, least), 700);
    assert_eq!(room_of(800, 100, least), 700);
    assert_eq!(room_of(800, 300, least), 500);
    // (less than an eighth of the limit would be left: an eighth beside what is kept)
    assert_eq!(room_of(800, 380, least), 480);
    assert_eq!(room_of(800, 600, least), 700);
    assert!(!crowded(800, 300, least) && !crowded(800, 350, least));
    assert!(crowded(800, 351, least) && crowded(800, 600, least));
  }
}
