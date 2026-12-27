//! Reclaiming the host's memory: mark what is reachable from the nodes still in use, rebuild the
//! tile store and every level's table with only those, and hand back the renumbering. The
//! reference engine never reclaims and grew to 148 M nodes (about 7 GB) on the replicator.
//!
//! The memo is a cache: a result whose node is dropped is dropped with it, which costs a relearning
//! transient, never correctness. With `keep_results` the results of reachable nodes are marked as
//! well, as Golly's collector does, so that the work stays memoized.
//!
//! A reclaim is a [`Job`] that can be run in parts: a front end that shows a universe at 500
//! frames a second cannot wait for one pass over a memo of millions of nodes. The job reads the
//! engine and builds the new tables beside the old ones, which stay in use until the last part
//! swaps them in, so that the engine can be looked at between two parts (not changed: a job that
//! finds the engine changed gives itself up, [`Job::stale`]). Nothing steps the universe between
//! two parts, so the job's whole length is a pause of the universe (a session shows its frames
//! meanwhile, of the universe as it stands: `StepReport::held`): its work is that of what it
//! keeps, which it marks from the roots down, and a bit per node it drops ([`Kept`]), not a pass
//! over every node (80 ms for a memo of ten million nodes of which seven thousand were kept).
//!
//! With `keep_results`, what the last steps made is kept as well: the windows through which a
//! slow result was made (`four_windows`), from the nodes those steps took the results of
//! (`Engine::last_steps`), and every node the recursion's computations of the last steps asked the
//! result of (`Engine::asked`: the nine windows and four centres of a full result, the four centres
//! of a slow one), with its result. Those lie between the quadtree's own nodes, where nothing else
//! reaches them; the next steps ask for most of them again, and made them anew after every reclaim
//! (40 to 50 ms on a soup of 2560×1440 cells before the windows were kept, 10 to 34 ms after).

use std::time::Instant;

use super::hl::{Engine, Level, SLOW_ID_MASK};
use crate::tile::NONE;

/// Old ID to new ID, per level ([`Kept`]). Tiles are level `a`.
pub struct Remap {
  pub a: usize,
  levels: Vec<Kept>,
}

impl Remap {
  /// The new ID of node `(l, id)`; panics if it was dropped.
  pub fn node(&self, l: usize, id: u32) -> u32 {
    self.get(l, id).unwrap_or_else(|| panic!("node ({l}, {id}) was reclaimed while in use"))
  }
  pub fn get(&self, l: usize, id: u32) -> Option<u32> {
    self.levels.get(l)?.get(id)
  }
  /// Bytes the renumbering holds.
  pub fn bytes(&self) -> u64 {
    self.levels.iter().map(|k| k.bytes()).sum()
  }
}

/// What a reclaim did.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReclaimStats {
  pub tiles_before: u64,
  pub tiles_after: u64,
  pub nodes_before: u64,
  pub nodes_after: u64,
}

/// Drop `garbage` of `bytes` bytes on the freeing thread when that is much: giving gigabytes back
/// takes the allocator milliseconds, and a front end waits for a frame. The thread frees what it is
/// given one after another, each at the priority of the thread that gave it (`prio::current`):
/// freeing holds the heap's lock and the process's address space for a while, which the session's
/// thread takes as well when it allocates or touches a page, and on a busy machine a free at normal
/// priority held it behind every other program's threads.
pub(crate) fn drop_later<T: Send + 'static>(garbage: T, bytes: u64) {
  if bytes < 1 << 20 {
    drop(garbage);
    return;
  }
  type Job = (Box<dyn Send>, crate::prio::Level);
  static FREER: std::sync::OnceLock<Option<std::sync::Mutex<std::sync::mpsc::Sender<Job>>>> = std::sync::OnceLock::new();
  let freer = FREER.get_or_init(|| {
    let (tx, rx) = std::sync::mpsc::channel::<Job>();
    let spawned = std::thread::Builder::new().name("ghl-free".into()).spawn(move || {
      while let Ok((garbage, level)) = rx.recv() {
        crate::prio::set_current(level);
        let span = crate::trace::begin("free");
        drop(garbage);
        span.end(|| "on the freeing thread".to_string());
      }
    });
    spawned.ok().map(|_| std::sync::Mutex::new(tx))
  });
  let span = crate::trace::begin("drop handoff");
  let job: Job = (Box::new(garbage), crate::prio::current());
  match freer {
    Some(tx) => {
      if let Err(std::sync::mpsc::SendError(job)) = tx.lock().expect("the freeing thread's queue").send(job) {
        drop(job);
      }
    }
    None => drop(job),
  }
  span.end(|| format!("{} MB to the freeing thread", bytes >> 20));
}

/// Keep only the nodes reachable from `roots` (pairs of level and ID), and the empty nodes.
pub fn reclaim(e: &mut Engine, roots: &[(usize, u32)], keep_results: bool) -> (Remap, ReclaimStats) {
  reclaim_within(e, roots, keep_results, u64::MAX)
}

/// [`reclaim`], with no more than `budget` bytes kept for their worth ([`Job::budget`]).
pub fn reclaim_within(e: &mut Engine, roots: &[(usize, u32)], keep_results: bool, budget: u64) -> (Remap, ReclaimStats) {
  let mut job = Job::new(e, roots, keep_results, true).budget(budget);
  loop {
    if let Some(done) = job.run(e, None) {
      return done;
    }
  }
}

/// The four level-`(l-1)` windows, made of nine centred level-`(l-2)` nodes, through which the
/// recursion takes the slow result of a level-`l` node with children `c` (`Engine::four_centres`),
/// where they exist: `NONE` for a window that does not. Found, never made.
fn four_windows(e: &Engine, l: usize, c: [u32; 4]) -> [u32; 4] {
  let (l1, l2) = (&e.levels[l - 1], &e.levels[l - 2]);
  let mut g = [[0u32; 4]; 4];
  for (q, &c) in c.iter().enumerate() {
    let cc = l1.nodes[c as usize].ch;
    let (ox, oy) = ((q & 1) * 2, (q >> 1) * 2);
    g[oy][ox] = cc[0];
    g[oy][ox + 1] = cc[1];
    g[oy + 1][ox] = cc[2];
    g[oy + 1][ox + 1] = cc[3];
  }
  // (the lookups of a stage are independent: their table lines are asked for together)
  let mut keys = [[[0u32; 4]; 3]; 3];
  for cy in 0..3 {
    for cx in 0..3 {
      let ch = |id: u32| l2.nodes[id as usize].ch;
      let (p, q, r, t) = (ch(g[cy][cx]), ch(g[cy][cx + 1]), ch(g[cy + 1][cx]), ch(g[cy + 1][cx + 1]));
      keys[cy][cx] = [p[3], q[2], r[1], t[0]];
      l2.prefetch(keys[cy][cx]);
    }
  }
  let mut centre = [[NONE; 3]; 3];
  for cy in 0..3 {
    for cx in 0..3 {
      match l2.find(keys[cy][cx]) {
        Some(x) => centre[cy][cx] = x,
        None => return [NONE; 4],
      }
    }
  }
  let windows = [
    [centre[0][0], centre[0][1], centre[1][0], centre[1][1]],
    [centre[0][1], centre[0][2], centre[1][1], centre[1][2]],
    [centre[1][0], centre[1][1], centre[2][0], centre[2][1]],
    [centre[1][1], centre[1][2], centre[2][1], centre[2][2]],
  ];
  for k in windows {
    l1.prefetch(k);
  }
  windows.map(|k| l1.find(k).unwrap_or(NONE))
}

/// What a computation of the full result of the level-`l` node `id` asked the results of
/// (`Engine::result_fast`), where it exists: the five of its nine level-`(l-1)` windows that are
/// not its children (those are kept with it), then the four centres made of the nine windows'
/// results; `NONE` for one that does not exist, and for the centres while a window has no result.
/// Found, never made.
fn nine_windows(e: &Engine, l: usize, id: u32) -> [u32; 9] {
  let l1 = &e.levels[l - 1];
  let [nw, ne, sw, se] = e.levels[l].nodes[id as usize].ch;
  let ch = |id: u32| l1.nodes[id as usize].ch;
  let (cnw, cne, csw, cse) = (ch(nw), ch(ne), ch(sw), ch(se));
  let find = |k: [u32; 4]| l1.find(k).unwrap_or(NONE);
  // (as `Engine::nine` makes them; the lookups are independent: their table lines are asked for
  // together)
  let k = [[cnw[1], cne[0], cnw[3], cne[2]], [cnw[2], cnw[3], csw[0], csw[1]], [cnw[3], cne[2], csw[1], cse[0]], [cne[2], cne[3], cse[0], cse[1]], [csw[1], cse[0], csw[3], cse[2]]];
  for k in k {
    l1.prefetch(k);
  }
  let (n01, n10, n11, n12, n21) = (find(k[0]), find(k[1]), find(k[2]), find(k[3]), find(k[4]));
  let mut out = [n01, n10, n11, n12, n21, NONE, NONE, NONE, NONE];
  let nine = [nw, n01, ne, n10, n11, n12, sw, n21, se];
  let mut r = [NONE; 9];
  for i in 0..9 {
    r[i] = if nine[i] == NONE { NONE } else { l1.nodes[nine[i] as usize].res };
    if r[i] == NONE {
      return out;
    }
  }
  // (the computation asks for the centres once all nine windows have their results)
  let keys = [[r[0], r[1], r[3], r[4]], [r[1], r[2], r[4], r[5]], [r[3], r[4], r[6], r[7]], [r[4], r[5], r[7], r[8]]];
  for k in keys {
    l1.prefetch(k);
  }
  for (i, k) in keys.into_iter().enumerate() {
    out[5 + i] = find(k);
  }
  out
}

/// How far the job is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
  /// marking what is reachable, from a stack of the nodes still to look at
  Mark,
  /// rebuilding the tile store
  Tiles,
  /// rebuilding the levels, from the lowest
  Levels,
}

/// Which of a level's old IDs are kept, a bit each, and the new ID of each: its rank among those
/// kept (the kept nodes keep their order). The work of a reclaim is that of what it keeps, and a
/// pass over these words: a memo of ten million nodes of which a few thousand are kept is
/// reclaimed in a millisecond, where a pass over its nodes took eighty.
pub struct Kept {
  /// the old IDs: `n` of them
  n: usize,
  bits: Vec<u64>,
  /// IDs kept before each word of `bits` (once the marking is done)
  before: Vec<u32>,
}

impl Kept {
  fn new(n: usize) -> Kept {
    // (zeroed pages from the system: no pass over them)
    Kept { n, bits: vec![0; n.div_ceil(64)], before: Vec::new() }
  }
  /// Keep `id`: `true` if it was not kept yet.
  #[inline]
  fn set(&mut self, id: u32) -> bool {
    let w = &mut self.bits[id as usize >> 6];
    let m = 1u64 << (id & 63);
    let new = *w & m == 0;
    *w |= m;
    new
  }
  /// Count what is kept before each word (the marking is done).
  fn rank(&mut self) {
    let mut n = 0u32;
    self.before = self
      .bits
      .iter()
      .map(|w| {
        let b = n;
        n += w.count_ones();
        b
      })
      .collect();
  }
  fn count(&self) -> usize {
    self.bits.iter().map(|w| w.count_ones() as usize).sum()
  }
  /// The new ID of old `id`, if it is kept.
  #[inline]
  pub fn get(&self, id: u32) -> Option<u32> {
    let i = id as usize >> 6;
    let w = *self.bits.get(i)?;
    let b = id & 63;
    (w >> b & 1 != 0).then(|| self.before[i] + (w & ((1u64 << b) - 1)).count_ones())
  }
  /// The first kept ID at or after `id`.
  #[inline]
  fn next_from(&self, id: usize) -> Option<usize> {
    if id >= self.n {
      return None;
    }
    let mut i = id >> 6;
    let mut w = self.bits[i] & (!0u64 << (id & 63));
    while w == 0 {
      i += 1;
      w = *self.bits.get(i)?;
    }
    Some(i * 64 + w.trailing_zeros() as usize)
  }
  fn bytes(&self) -> u64 {
    (self.bits.capacity() * 8 + self.before.capacity() * 4) as u64
  }
}

/// The level in the making.
struct Building {
  level: usize,
  /// the old level, where the job took it from the engine (a reclaim that nothing else looks at)
  old: Option<Level>,
  new: Level,
  /// the next old ID to carry over from, and to carry the results of over from; the new nodes
  /// whose results are carried over
  next: usize,
  next_result: usize,
  made: usize,
}

/// A reclaim in progress ([`Job::run`] does a part of it within a time).
pub struct Job {
  a: usize,
  keep_results: bool,
  /// the least level whose slow results the recursion makes through four windows
  /// ([`four_windows`]): with results kept, those that exist are kept with the node
  slow_from: usize,
  /// the old levels are taken from the engine as the new ones are built: peak memory is that of a
  /// single pass, but nothing can look at the engine between two parts
  free_old: bool,
  roots: Vec<(usize, u32)>,
  top: usize,
  /// the engine's reclaims and nodes when the job began: a job whose engine changed is stale
  epoch: u64,
  nodes: usize,
  phase: Phase,
  /// what is kept, per level (the tiles at level `a`)
  kept: Vec<Kept>,
  /// the nodes kept whose children are still to be looked at
  stack: Vec<(u32, u32)>,
  /// with results kept: per level, the nodes kept whose results are still to be looked at, and
  /// the roots of the last steps that are not looked at yet; per level and kind (full, slow), the
  /// nodes whose results the last steps' computations began (`Engine::for_each_began`), kept
  /// up to `began_kept` and then popped as what they asked for is kept a level below; the level
  /// the sweep is at (from the top down: a result of a higher level stands for more work, and
  /// there are fewer of them)
  todo: Vec<Vec<u32>>,
  asked: Vec<Vec<u32>>,
  began: Vec<[Vec<u32>; 2]>,
  began_kept: Vec<[usize; 2]>,
  sweep: usize,
  /// nodes and tiles kept so far, the bytes one of each takes in the rebuilt tables, and the
  /// bytes beyond which nothing more is kept for its worth ([`Job::budget`])
  kept_nodes: u64,
  kept_tiles: u64,
  tile_bytes: u64,
  budget: u64,
  /// the budget cut the marking short: some results that could be reached were dropped
  pub cut: bool,
  fresh: Option<Engine>,
  /// the next old tile to carry over from
  tile_next: usize,
  built: Vec<Level>,
  level_next: usize,
  building: Option<Building>,
  stats: ReclaimStats,
}

/// Look at the clock once in this many steps.
const CHUNK: usize = 512;

impl Job {
  /// A job that keeps what is reachable from `roots`. With `free_old`, the engine's old levels go
  /// as the new are built (and nothing else may look at the engine until the job is done).
  pub fn new(e: &Engine, roots: &[(usize, u32)], keep_results: bool, free_old: bool) -> Job {
    let a = e.a;
    let top = e.levels.len();
    let kept: Vec<Kept> = (0..top).map(|l| if l < a { Kept::new(0) } else if l == a { Kept::new(e.num_tiles()) } else { Kept::new(e.levels[l].nodes.len()) }).collect();
    let mut job = Job {
      a,
      keep_results,
      slow_from: (e.step_log2() + 3).max(a + 3),
      free_old,
      roots: roots.to_vec(),
      top,
      epoch: e.reclaim_epoch(),
      nodes: e.total_nodes(),
      phase: Phase::Mark,
      kept,
      stack: Vec::new(),
      todo: (0..top).map(|_| Vec::new()).collect(),
      asked: (0..top).map(|_| Vec::new()).collect(),
      began: (0..top).map(|_| [Vec::new(), Vec::new()]).collect(),
      began_kept: vec![[0; 2]; top],
      sweep: top.saturating_sub(1),
      kept_nodes: 0,
      kept_tiles: 0,
      tile_bytes: (e.geom.words() * 4 + 12) as u64,
      budget: u64::MAX,
      cut: false,
      fresh: None,
      tile_next: 0,
      built: (0..top).map(|_| Level::default()).collect(),
      level_next: a + 1,
      building: None,
      stats: ReclaimStats { tiles_before: e.num_tiles() as u64, nodes_before: e.total_nodes() as u64, ..Default::default() },
    };
    // the empty tile, and the empty nodes that exist
    job.mark(a, 0);
    for (l, &z) in e.empty_ids().iter().enumerate() {
      if z != NONE {
        job.mark(l, z);
      }
    }
    for &(l, id) in roots {
      job.mark(l, id);
    }
    // with results kept, what the last steps made is kept too: the next ask for most of it again
    // (the root moved on, the content around it did not), and would make it anew: the nodes
    // those steps took the results of, the nodes their computations computed the results of, and
    // what those computations asked the results of (the windows and centres between the
    // quadtree's own nodes, which nothing else reaches). They are looked at after the roots' own
    // nodes, level by level ([`Job::run`])
    if keep_results {
      let (a, top) = (job.a, job.top);
      for &(l, id) in &e.last_steps {
        if l > a && l < top {
          job.asked[l].push(id);
        }
      }
      let began = &mut job.began;
      e.for_each_began(|l, id, slow| {
        if l > a && l < top {
          began[l][slow as usize].push(id);
        }
      });
    }
    job
  }

  /// Keep no more than `bytes` for its worth: the roots' own nodes are kept whatever they take;
  /// their results, and what the last steps asked for, are kept from the highest level down
  /// until the rebuilt tables would hold that much.
  pub fn budget(mut self, bytes: u64) -> Job {
    self.budget = bytes;
    self
  }

  /// The bytes the tables rebuilt of what is kept so far take (a node its 32 bytes and two to
  /// four slots of its table).
  fn kept_bytes(&self) -> u64 {
    self.kept_nodes * (super::hl::NODE_BYTES + 32) + self.kept_tiles * self.tile_bytes
  }

  /// Keep node `(l, id)`, and look at it later if it was not kept yet.
  #[inline]
  fn mark(&mut self, l: usize, id: u32) {
    if l >= self.a && l < self.top && (id as usize) < self.kept[l].n && self.kept[l].set(id) {
      if l > self.a {
        self.kept_nodes += 1;
        self.stack.push((l as u32, id));
      } else {
        self.kept_tiles += 1;
      }
    }
  }

  /// Has the engine changed since the job began (nodes added, another reclaim, other roots)? A
  /// job that is stale is dropped: what it marked may not hold any more.
  pub fn stale(&self, e: &Engine, roots: &[(usize, u32)]) -> bool {
    e.reclaim_epoch() != self.epoch || e.total_nodes() != self.nodes || e.levels.len() != self.top || self.roots != roots
  }

  /// Bytes the job holds.
  pub fn memory_bytes(&self) -> u64 {
    let kept: u64 = self.kept.iter().map(|k| k.bytes()).sum();
    let built: u64 = self.built.iter().map(|l| l.memory_bytes()).sum();
    let lists: u64 = self.todo.iter().chain(&self.asked).chain(self.began.iter().flatten()).map(|v| v.capacity() as u64 * 4).sum();
    kept + lists + self.stack.capacity() as u64 * 8 + built + self.building.as_ref().map_or(0, |b| b.new.memory_bytes())
  }

  /// Go on until `until` (never: to the end). `Some` with the renumbering when the job is done and
  /// the engine holds the new tables.
  pub fn run(&mut self, e: &mut Engine, until: Option<Instant>) -> Option<(Remap, ReclaimStats)> {
    let mut steps = 0usize;
    let mut out_of_time = || {
      steps += 1;
      steps.is_multiple_of(CHUNK) && until.is_some_and(|t| Instant::now() >= t)
    };
    let a = self.a;
    if self.phase == Phase::Mark {
      loop {
        if out_of_time() {
          return None;
        }
        // the children of what is kept are kept, whatever that takes
        if let Some((l, id)) = self.stack.pop() {
          let l = l as usize;
          let ch = e.levels[l].nodes[id as usize].ch;
          for c in ch {
            self.mark(l - 1, c);
          }
          if self.keep_results {
            self.todo[l].push(id);
          }
          continue;
        }
        // the sweep, from the top level down, while the budget lasts: at a level, the nodes the
        // last steps asked the results of (their roots, the nodes whose results their
        // computations began, and the windows and centres the computations a level above asked
        // for), then the results of every node kept there (which lie a level below, with what
        // they hold)
        let l = self.sweep;
        if !self.keep_results || l <= a {
          break;
        }
        if self.kept_bytes() >= self.budget {
          // (what was begun at level a + 1 asked for tiles, which are kept with their parents: there
          // only the nodes themselves are left to keep)
          let pending = |m: usize| (0..2).any(|k| if m > a + 1 { !self.began[m][k].is_empty() } else { self.began_kept[m][k] < self.began[m][k].len() });
          let began = (a + 1..=(l + 1).min(self.top - 1)).any(pending);
          self.cut = began || self.asked[a + 1..=l].iter().chain(&self.todo[a + 1..=l]).any(|v| !v.is_empty());
          break;
        }
        if let Some(id) = self.asked[l].pop() {
          self.mark(l, id);
          continue;
        }
        if let Some(k) = (0..2).find(|&k| self.began_kept[l][k] < self.began[l][k].len()) {
          let id = self.began[l][k][self.began_kept[l][k]];
          self.began_kept[l][k] += 1;
          self.mark(l, id);
          continue;
        }
        // (`Engine::result_fast`: a full result asks for nine windows and four centres, four of
        // the windows the node's children; a slow one for four windows)
        if l + 1 < self.top && l > a {
          if let Some(id) = self.began[l + 1][0].pop() {
            for x in nine_windows(e, l + 1, id) {
              if x != NONE {
                self.mark(l, x);
              }
            }
            continue;
          }
          if let Some(id) = self.began[l + 1][1].pop() {
            let ch = e.levels[l + 1].nodes[id as usize].ch;
            for x in four_windows(e, l + 1, ch) {
              if x != NONE {
                self.mark(l, x);
              }
            }
            continue;
          }
        }
        if let Some(id) = self.todo[l].pop() {
          let n = &e.levels[l].nodes[id as usize];
          let (ch, res, slow) = (n.ch, n.res, n.slow);
          // the full result and the slow one, of whatever step
          for r in [res, if slow != NONE { slow & SLOW_ID_MASK } else { NONE }] {
            if r != NONE {
              self.mark(l - 1, r);
            }
          }
          // and the windows its slow result was made of, with theirs (which a step asks for when
          // the node itself is new: the root's padding, a node next to one that changed; a
          // window's children are its centres, and are kept with it)
          if l >= self.slow_from {
            for x in four_windows(e, l, ch) {
              if x != NONE {
                self.mark(l - 1, x);
              }
            }
          }
          continue;
        }
        self.sweep -= 1;
      }
      self.todo = Vec::new();
      self.asked = Vec::new();
      self.began = Vec::new();
      for k in self.kept.iter_mut() {
        k.rank();
      }
      self.stack = Vec::new();
      self.phase = Phase::Tiles;
      // the tile store, kept in order
      let mut fresh = Engine::new(e.rule(), a, e.step_log2());
      fresh.set_floor(e.floor());
      self.fresh = Some(fresh);
    }
    if self.phase == Phase::Tiles {
      let w = e.geom.words();
      let old_tiles = e.tile_store();
      let fresh = self.fresh.as_mut().unwrap();
      let kept = &self.kept[a];
      while let Some(t) = kept.next_from(self.tile_next) {
        if out_of_time() {
          return None;
        }
        let id = fresh.tile(&old_tiles[t * w..(t + 1) * w]);
        debug_assert_eq!(Some(id), kept.get(t as u32), "a kept tile's new ID is its rank");
        self.tile_next = t + 1;
      }
      self.tile_next = usize::MAX;
      self.phase = Phase::Levels;
    }
    // nodes, level by level, in the order of their old IDs
    while self.level_next < self.top {
      if self.building.is_none() {
        let l = self.level_next;
        let mut new = Level { stats: e.levels[l].stats, ..Level::default() };
        // (room for all of them at once: the table is not filled again at each doubling)
        new.reserve(self.kept[l].count());
        let old = if self.free_old { Some(std::mem::take(&mut e.levels[l])) } else { None };
        self.building = Some(Building { level: l, old, new, next: 0, next_result: 0, made: 0 });
      }
      let b = self.building.as_mut().unwrap();
      let l = b.level;
      let old: &Level = b.old.as_ref().unwrap_or(&e.levels[l]);
      let (kept, below) = (&self.kept[l], &self.kept[l - 1]);
      let child = |c: u32| below.get(c).expect("the children of a node kept are kept");
      while let Some(id) = kept.next_from(b.next) {
        if out_of_time() {
          return None;
        }
        b.next = id + 1;
        let c = old.nodes[id].ch;
        b.new.push([child(c[0]), child(c[1]), child(c[2]), child(c[3])]);
      }
      b.next = usize::MAX;
      // results: kept when the result node survived
      while let Some(id) = kept.next_from(b.next_result) {
        if out_of_time() {
          return None;
        }
        b.next_result = id + 1;
        let m = b.made;
        b.made += 1;
        let n = &old.nodes[id];
        if n.res != NONE {
          b.new.nodes[m].res = below.get(n.res).unwrap_or(NONE);
        }
        if n.slow != NONE {
          // (the step it is for stays with it)
          if let Some(r) = below.get(n.slow & SLOW_ID_MASK) {
            b.new.nodes[m].slow = n.slow & !SLOW_ID_MASK | r;
          }
        }
      }
      let b = self.building.take().unwrap();
      self.built[l] = b.new;
      if let Some(old) = b.old {
        let bytes = old.memory_bytes();
        drop_later(old, bytes);
      }
      self.level_next += 1;
    }
    // done: the new tables take the old ones' place, and the old go to a thread that frees them
    let fresh = self.fresh.take().unwrap();
    let old = std::mem::replace(&mut e.levels, std::mem::take(&mut self.built));
    let old_bytes = old.iter().map(|l| l.memory_bytes()).sum::<u64>();
    drop_later(old, old_bytes);
    let old_bytes = (e.tiles.capacity() + e.tile_pop.capacity() + e.tile_slots.capacity()) as u64 * 4;
    let (tiles, pop, slots) = fresh.into_tile_parts();
    let old = (std::mem::replace(&mut e.tiles, tiles), std::mem::replace(&mut e.tile_pop, pop), std::mem::replace(&mut e.tile_slots, slots));
    drop_later(old, old_bytes);
    let remap = Remap { a, levels: std::mem::take(&mut self.kept) };
    e.remap_empty(&remap);
    e.reset_node_count();
    e.count_reclaim();
    self.stats.tiles_after = e.num_tiles() as u64;
    self.stats.nodes_after = e.total_nodes() as u64;
    Some((remap, self.stats))
  }
}

impl Engine {
  /// After a reclaim: the nodes that are left count as created.
  pub(crate) fn reset_node_count(&mut self) {
    let n: usize = self.levels.iter().map(|l| l.len()).sum();
    self.set_node_count(n as u64);
    self.clear_short();
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{io::Grid, rule::Rule};

  /// A reclaim that keeps results keeps the nodes the last steps' computations asked the results of
  /// (the windows and centres between the quadtree's nodes, found again from the nodes whose
  /// computations `Engine::asked` marks), with their results, and drops what older steps made
  /// that nothing asked for since; the marks start again after it, and the universe steps on as
  /// the one that never reclaimed.
  #[test]
  fn a_reclaim_keeps_what_the_last_steps_asked_for() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut g = Grid::new(192, 160);
    let mut s = 0x2545_F491u32;
    for c in g.cells.iter_mut() {
      s ^= s << 13;
      s ^= s >> 17;
      s ^= s << 5;
      *c = s.is_multiple_of(3) as u8;
    }
    let mut e = Engine::new(&rule, 4, 6);
    let mut twin = Engine::new(&rule, 4, 6);
    let (mut root, mut level) = e.from_grid(&g);
    let (mut troot, mut tlevel) = twin.from_grid(&g);
    let (mut x, mut y, mut tx, mut ty) = (0i64, 0i64, 0i64, 0i64);
    // (more steps than the marks span; what the last five asked for is noted as they ask)
    for i in 0..20 {
      if i == 15 {
        e.asks = Some(Vec::new());
      }
      (root, level, x, y) = e.step_root_fast(root, level, x, y, 0).expect("a step");
      (troot, tlevel, tx, ty) = twin.step_root_fast(troot, tlevel, tx, ty, 0).expect("a step");
    }
    let mut asked: Vec<(usize, u32, u32)> = e.asks.take().unwrap().into_iter().map(|(l, id)| (l, id, e.levels[l].nodes[id as usize].res)).collect();
    asked.sort_unstable();
    asked.dedup();
    assert!(asked.len() > 100, "{} nodes asked for", asked.len());
    let before = e.total_nodes();
    let (map, stats) = reclaim(&mut e, &[(level, root)], true);
    assert!(stats.nodes_after < before as u64, "the reclaim dropped nothing: {} -> {}", before, stats.nodes_after);
    for &(l, id, res) in &asked {
      let new = map.get(l, id).unwrap_or_else(|| panic!("node ({l}, {id}), asked for, was dropped"));
      if res != NONE {
        assert_ne!(e.levels[l].nodes[new as usize].res, NONE, "the result of node ({l}, {id}) was dropped");
      }
    }
    let mut after = 0;
    e.for_each_began(|_, _, _| after += 1);
    assert_eq!(after, 0, "the marks of before the reclaim are of other IDs");
    // and on: the same state as the engine that kept everything
    root = map.node(level, root);
    for _ in 0..3 {
      (root, level, x, y) = e.step_root_fast(root, level, x, y, 0).expect("a step");
      (troot, tlevel, tx, ty) = twin.step_root_fast(troot, tlevel, tx, ty, 0).expect("a step");
    }
    let (w, h) = (1usize << 9, 1usize << 9);
    let (mut a, mut b) = (vec![0u8; w * h], vec![0u8; w * h]);
    e.read_rect(root, level, x, y, -160, -160, w, h, &mut a);
    twin.read_rect(troot, tlevel, tx, ty, -160, -160, w, h, &mut b);
    assert_eq!(a, b, "the universe after the reclaim");
    assert!(a.iter().any(|&c| c != 0));
  }
}
