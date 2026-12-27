//! States kept for a front end while the universe runs ([`crate::live::Session::keep`]).
//!
//! A [`Snapshot`](crate::Snapshot) lives in the quadtree, so taking one brings the state there
//! first: nothing where the recursion holds it, a rebuild of every node where plain cells or the
//! GPU do, for as long as the state is large. A kept state is taken from whoever holds it instead:
//! the quadtree's root where it is current, else a copy of the plain cells' live tiles at memory
//! speed, or of the GPU's live blocks on the device, for which nobody waits. What was copied is
//! packed on a thread of its own ([`Packer`]) into blocks of 64×64 cells that it shares with the
//! state kept before it, block by block where nothing changed; a state that differs from the one
//! before it by edits alone is made there from that one, and copies nothing. Going to a packed
//! state builds its quadtree.
//!
//! A kept state can be had as a universe of its own ([`crate::live::Session::copy_of`]): made of
//! its blocks, or of its nodes, which the session's thread reads out of the quadtree a little at a
//! time between its strides ([`Copying`]).

use std::sync::{
  atomic::{AtomicU64, Ordering::SeqCst},
  mpsc, Arc, Condvar, Mutex, OnceLock,
};

use rustc_hash::FxHashMap;

use crate::{
  cpu::Engine,
  universe::{Frozen, FrozenBuffers, Root, Snapshot},
};

/// A block of 64×64 cells: 64 rows per plane, plane after plane, bit `x` of a row the cell at `x`.
/// The bytes of all that live are counted.
struct Block {
  rows: Box<[u64]>,
  bytes: Arc<AtomicU64>,
}

impl Block {
  fn new(rows: &[u64], bytes: &Arc<AtomicU64>) -> Arc<Block> {
    bytes.fetch_add(rows.len() as u64 * 8, SeqCst);
    Arc::new(Block { rows: rows.into(), bytes: bytes.clone() })
  }
}

impl Drop for Block {
  fn drop(&mut self) {
    self.bytes.fetch_sub(self.rows.len() as u64 * 8, SeqCst);
  }
}

/// A state as its live blocks, by their place on the lattice of 64 cells.
#[derive(Clone, Default)]
pub(crate) struct Packed {
  blocks: FxHashMap<(i32, i32), Arc<Block>>,
}

impl Packed {
  /// The live blocks, row by row of the lattice: whoever makes nodes of them makes them in one
  /// order, whatever order they came in.
  pub(crate) fn in_order(&self) -> Vec<((i32, i32), &[u64])> {
    let mut all: Vec<_> = self.blocks.iter().map(|(&p, b)| (p, &b.rows[..])).collect();
    all.sort_unstable_by_key(|&((x, y), _)| (y, x));
    all
  }

  /// The state of `rows` (block `s` at `pos[s]`), sharing with `before` every block that is the
  /// same there.
  fn of(pos: &[(i32, i32)], rows: &[u64], planes: usize, before: Option<&Packed>, bytes: &Arc<AtomicU64>) -> Packed {
    let blocks = pos
      .iter()
      .zip(rows.chunks_exact(planes * 64))
      .filter(|(_, r)| r.iter().any(|&v| v != 0))
      .map(|(&p, r)| {
        let same = before.and_then(|b| b.blocks.get(&p)).filter(|b| *b.rows == *r);
        (p, same.cloned().unwrap_or_else(|| Block::new(r, bytes)))
      })
      .collect();
    Packed { blocks }
  }

  /// This state with `cells` set, in their order.
  fn with(&self, cells: &[((i64, i64), u8)], planes: usize, bytes: &Arc<AtomicU64>) -> Packed {
    let mut touched: FxHashMap<(i32, i32), Vec<u64>> = FxHashMap::default();
    for &((x, y), s) in cells {
      let p = (x.div_euclid(64) as i32, y.div_euclid(64) as i32);
      let rows = touched.entry(p).or_insert_with(|| self.blocks.get(&p).map_or_else(|| vec![0; planes * 64], |b| b.rows.to_vec()));
      let (bit, row) = (x.rem_euclid(64) as u32, y.rem_euclid(64) as usize);
      for (k, plane) in rows.as_chunks_mut::<64>().0.iter_mut().enumerate() {
        plane[row] = plane[row] & !(1 << bit) | ((s >> k) as u64 & 1) << bit;
      }
    }
    let mut out = self.clone();
    for (p, rows) in touched {
      if rows.iter().any(|&v| v != 0) {
        out.blocks.insert(p, Block::new(&rows, bytes));
      } else {
        out.blocks.remove(&p);
      }
    }
    out
  }
}

/// A packed state on its way: made by the packer's thread, waited for by whoever goes to it.
#[derive(Default)]
pub(crate) struct Coming {
  /// `None` until it is made; then the state, or that it came to nothing (a lost GPU)
  state: Mutex<Option<Option<Arc<Packed>>>>,
  made: Condvar,
}

impl Coming {
  fn put(&self, state: Option<Arc<Packed>>) {
    *self.state.lock().unwrap() = Some(state);
    self.made.notify_all();
  }
  /// The state, once it is made; `None` where it came to nothing.
  pub(crate) fn wait(&self) -> Option<Arc<Packed>> {
    self.made.wait_while(self.state.lock().unwrap(), |s| s.is_none()).unwrap().clone().flatten()
  }
  /// It is known to have come to nothing.
  fn failed(&self) -> bool {
    matches!(*self.state.lock().unwrap(), Some(None))
  }
}

/// What the packer makes a state from.
pub(crate) enum Raw {
  /// plain cells' live tiles, and where their buffers go when it is done with them
  Plain(Frozen, FrozenBuffers),
  /// the GPU's live blocks, on their way
  #[cfg(feature = "gpu")]
  Gpu(Box<crate::gpu::Keeping>),
  /// the state kept before with these cells set
  Edited(Vec<((i64, i64), u8)>),
}

enum Job {
  Pack {
    raw: Raw,
    planes: usize,
    /// the state packed before this one was asked for, where it is still kept
    before: Option<Arc<Coming>>,
    out: Arc<Coming>,
  },
  /// a state nobody keeps any more: its blocks go back one by one, on no thread that somebody
  /// waits for
  Drop(#[expect(dead_code, reason = "sent to be dropped")] Arc<Coming>),
}

/// The thread that packs the states kept, in their order.
pub(crate) struct Packer {
  jobs: Option<mpsc::Sender<Job>>,
  thread: Option<std::thread::JoinHandle<()>>,
  bytes: Arc<AtomicU64>,
}

impl Packer {
  fn new() -> Packer {
    let (tx, rx) = mpsc::channel::<Job>();
    let bytes = Arc::new(AtomicU64::new(0));
    let count = bytes.clone();
    let thread = std::thread::Builder::new()
      .name("ghl-keep".into())
      .spawn(move || {
        // (nobody waits for it but an undo that comes at once)
        crate::prio::set_current(crate::prio::BELOW_NORMAL);
        for job in rx {
          let Job::Pack { raw, planes, before, out } = job else { continue };
          // (a panic here must not leave whoever goes to the state waiting for it)
          let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // (the states come in their order: the one before is made)
            let before = before.and_then(|b| b.wait());
            match raw {
              Raw::Plain(frozen, keep) => Some(frozen.packed(planes, &keep, |pos, rows| Packed::of(pos, rows, planes, before.as_deref(), &count))),
              #[cfg(feature = "gpu")]
              Raw::Gpu(g) => {
                let blocks = g.wait()?;
                let mut rows = vec![0u64; blocks.len() * planes * 64];
                for (s, r) in rows.chunks_exact_mut(planes * 64).enumerate() {
                  blocks.rows(s, r);
                }
                Some(Packed::of(&blocks.pos, &rows, planes, before.as_deref(), &count))
              }
              Raw::Edited(cells) => before.map(|b| b.with(&cells, planes, &count)),
            }
          }));
          out.put(made.unwrap_or(None).map(Arc::new));
        }
      })
      .expect("a thread to pack kept states");
    Packer { jobs: Some(tx), thread: Some(thread), bytes }
  }

  fn pack(&self, raw: Raw, planes: usize, before: Option<Arc<Coming>>) -> Arc<Coming> {
    let out = Arc::new(Coming::default());
    self.send(Job::Pack { raw, planes, before, out: out.clone() });
    out
  }

  fn send(&self, job: Job) {
    self.jobs.as_ref().expect("the packer's thread").send(job).expect("the packer's thread");
  }
}

impl Drop for Packer {
  fn drop(&mut self) {
    self.jobs = None;
    if let Some(t) = self.thread.take() {
      let _ = t.join();
    }
  }
}

/// How a universe hands its state out to be kept ([`crate::Universe::keep_state`]).
pub(crate) enum Taken {
  Tree(Snapshot),
  Raw(Raw),
}

/// The quadtree under a root, apart from the engine it was in: every distinct node once.
pub(crate) struct Nodes {
  root: Root,
  /// log2 of a tile's side, and the tiles' words, one after another
  pub(crate) base: usize,
  tiles: Vec<u32>,
  /// the nodes of each level, the root's first: four numbers of the level below
  levels: Vec<Vec<[u32; 4]>>,
}

impl Nodes {
  /// The root of the same quadtree in `e`, whose tiles are of the same size.
  pub(crate) fn into_engine(self, e: &mut Engine) -> Root {
    let words = e.geom.words();
    let mut ids: Vec<u32> = self.tiles.chunks_exact(words).map(|w| e.tile(w)).collect();
    for (i, level) in self.levels.iter().rev().enumerate() {
      ids = level.iter().map(|ch| e.intern(self.base + 1 + i, ch.map(|c| ids[c as usize]))).collect();
    }
    Root { id: ids[0], ..self.root }
  }
}

/// The nodes under a root on their way out of an engine, a level at a time from the root down.
pub(crate) struct Copying {
  /// the engine's reclaims when it began: another renumbers the nodes, and it begins again
  pub(crate) epoch: u64,
  out: Nodes,
  /// the nodes of the level being read, how many of them are, and what was read of them
  ids: Vec<u32>,
  at: usize,
  part: Vec<[u32; 4]>,
  /// those of the level below seen so far, and the number of each
  below: Vec<u32>,
  numbers: FxHashMap<u32, u32>,
}

impl Copying {
  pub(crate) fn new(e: &Engine, root: Root) -> Box<Copying> {
    let out = Nodes { root, base: e.a, tiles: Vec::new(), levels: Vec::new() };
    Box::new(Copying { epoch: e.reclaim_epoch(), out, ids: vec![root.id], at: 0, part: Vec::new(), below: Vec::new(), numbers: FxHashMap::default() })
  }

  /// Read on until `until`: the nodes, once they are all there, else the rest of the work.
  pub(crate) fn turn(mut self: Box<Copying>, e: &Engine, until: Option<std::time::Instant>) -> Result<Nodes, Box<Copying>> {
    loop {
      let level = self.out.root.level - self.out.levels.len();
      while self.at < self.ids.len() {
        // (a look at the clock every few hundred nodes, some ten microseconds)
        let end = (self.at + 256).min(self.ids.len());
        for &id in &self.ids[self.at..end] {
          if level == e.a {
            self.out.tiles.extend_from_slice(e.tile_words(id));
            continue;
          }
          self.part.push(e.ch(level, id).map(|c| {
            *self.numbers.entry(c).or_insert_with(|| {
              self.below.push(c);
              self.below.len() as u32 - 1
            })
          }));
        }
        self.at = end;
        if until.is_some_and(|t| std::time::Instant::now() >= t) {
          break;
        }
      }
      if self.at < self.ids.len() {
        return Err(self);
      }
      if level == e.a {
        return Ok(self.out);
      }
      self.out.levels.push(std::mem::take(&mut self.part));
      self.ids = std::mem::take(&mut self.below);
      self.numbers.clear();
      self.at = 0;
    }
  }
}

/// A kept state on its way to a universe of its own.
pub(crate) enum Copied {
  Nodes(Nodes),
  Packed(Arc<Coming>),
}

/// Where a kept state lies.
#[derive(Clone)]
pub(crate) enum Held {
  /// in the quadtree
  Tree(Snapshot),
  /// as blocks
  Packed(Arc<Coming>),
}

/// A state a session keeps for a front end ([`crate::live::Session::keep`]): a handle, cheap to
/// clone; the state is let go of when the last clone is dropped.
#[derive(Clone)]
pub struct Kept(pub(crate) Arc<Handle>);

pub(crate) struct Handle {
  pub(crate) id: u64,
  generation: OnceLock<u64>,
  gone: std::sync::atomic::AtomicBool,
  /// tells the session, where it still runs
  let_go: Box<dyn Fn(u64) + Send + Sync>,
}

impl Kept {
  pub(crate) fn new(let_go: Box<dyn Fn(u64) + Send + Sync>) -> Kept {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Kept(Arc::new(Handle { id: NEXT.fetch_add(1, SeqCst), generation: OnceLock::new(), gone: Default::default(), let_go }))
  }

  /// The generation of the state; `None` until its turn among the session's commands has come.
  pub fn generation(&self) -> Option<u64> {
    self.0.generation.get().copied()
  }

  /// The session let go of the state, and [`crate::live::Session::go_to`] changes nothing: what
  /// is kept took more memory than its share (the oldest goes first,
  /// [`crate::tuning::Memory::kept_share`]), or the GPU was lost before the state had come from it.
  pub fn is_gone(&self) -> bool {
    self.0.gone.load(SeqCst)
  }
}

impl std::fmt::Debug for Kept {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Kept").field("generation", &self.generation()).field("gone", &self.is_gone()).finish()
  }
}

impl Drop for Handle {
  fn drop(&mut self) {
    (self.let_go)(self.id);
  }
}

/// One state kept, and who holds it.
struct Entry {
  held: Held,
  handle: std::sync::Weak<Handle>,
}

/// The state kept last, and what became of the universe since.
struct Last {
  held: Held,
  generation: u64,
  /// the cells set since, while nothing else changed it
  edits: Vec<((i64, i64), u8)>,
}

/// The states a session keeps.
#[derive(Default)]
pub(crate) struct Shelf {
  packer: Option<Packer>,
  /// by the handle's number, so oldest first
  states: std::collections::BTreeMap<u64, Entry>,
  last: Option<Last>,
}

/// Edits followed from one kept state to the next: with more, the next is taken from the universe.
const EDITS_FOLLOWED: usize = 1 << 16;
/// And only this far from the origin: a block's place is two 32-bit numbers (the engines whose
/// states are packed hold no cell farther out either).
const FAR: i64 = 1 << 36;

impl Held {
  fn same(&self, o: &Held) -> bool {
    match (self, o) {
      (Held::Tree(a), Held::Tree(b)) => a == b,
      (Held::Packed(a), Held::Packed(b)) => Arc::ptr_eq(a, b),
      _ => false,
    }
  }
}

impl Shelf {
  /// Cells were set, with nothing else between.
  pub(crate) fn edited(&mut self, cells: &[((i64, i64), u8)]) {
    if let Some(Last { edits, .. }) = self.last.as_mut() {
      if edits.len() + cells.len() > EDITS_FOLLOWED || cells.iter().any(|&((x, y), _)| x.abs() >= FAR || y.abs() >= FAR) {
        self.last = None;
      } else {
        edits.extend_from_slice(cells);
      }
    }
  }
  /// The universe was changed otherwise than by edits and strides.
  pub(crate) fn changed(&mut self) {
    self.last = None;
  }
  /// The universe went to the state of `kept`.
  pub(crate) fn went_to(&mut self, held: Held, generation: u64) {
    self.last = Some(Last { held, generation, edits: Vec::new() });
  }

  /// Keep the universe's state under `kept`.
  pub(crate) fn keep(&mut self, u: &mut crate::Universe, kept: &Kept) {
    let generation = u.land();
    let last = self.last.take().filter(|l| l.generation == generation && !matches!(&l.held, Held::Packed(p) if p.failed()));
    let held = match last {
      // the state is the one kept last
      Some(Last { held, edits, .. }) if edits.is_empty() => held,
      Some(Last { held: Held::Packed(before), mut edits, .. }) => {
        // (as the universe took them: a state the rule has not is 0)
        let rule = u.rule();
        edits.iter_mut().for_each(|c| c.1 = if (c.1 as u32) < rule.states() { c.1 } else { 0 });
        self.pack(Raw::Edited(edits), rule.planes() as usize, Some(before))
      }
      _ => match u.keep_state() {
        Taken::Tree(s) => Held::Tree(s),
        Taken::Raw(raw) => {
          let before = self.states.values().rev().find_map(|e| match &e.held {
            Held::Packed(p) => Some(p.clone()),
            Held::Tree(_) => None,
          });
          self.pack(raw, u.rule().planes() as usize, before)
        }
      },
    };
    self.last = Some(Last { held: held.clone(), generation, edits: Vec::new() });
    let _ = kept.0.generation.set(generation);
    self.states.insert(kept.0.id, Entry { held, handle: Arc::downgrade(&kept.0) });
    self.trim(u);
  }

  fn pack(&mut self, raw: Raw, planes: usize, before: Option<Arc<Coming>>) -> Held {
    Held::Packed(self.packer.get_or_insert_with(Packer::new).pack(raw, planes, before))
  }

  /// Where the state of `kept` lies, `None` where it was let go of.
  pub(crate) fn get(&self, kept: &Kept) -> Option<Held> {
    self.states.get(&kept.0.id).map(|e| e.held.clone())
  }

  /// Let go of the state of handle `id` (its last clone is gone, or `gone`: the state is, while
  /// a handle is left): the snapshot to release, if no other handle has it.
  pub(crate) fn let_go(&mut self, id: u64, gone: bool) -> Option<Snapshot> {
    let e = self.states.remove(&id)?;
    if let Some(h) = e.handle.upgrade().filter(|_| gone) {
      h.gone.store(true, SeqCst);
    }
    if self.states.values().any(|o| o.held.same(&e.held)) {
      return None;
    }
    if self.last.as_ref().is_some_and(|l| l.held.same(&e.held)) {
      self.last = None;
    }
    match e.held {
      Held::Tree(s) => Some(s),
      Held::Packed(p) => {
        if let Some(packer) = self.packer.as_ref() {
          packer.send(Job::Drop(p));
        }
        None
      }
    }
  }

  /// The packed states within their share of the memory: beyond it the oldest are let go of, but
  /// never the newest state. (What a state adds is known once it is packed, so the share is passed
  /// by the last one.)
  fn trim(&mut self, u: &crate::Universe) {
    let Some(bytes) = self.packer.as_ref().map(|p| p.bytes.clone()) else { return };
    let config = u.config();
    let most = (config.host_memory_limit as f64 * config.tuning.memory.kept_share) as u64;
    if bytes.load(SeqCst) <= most {
      return;
    }
    // (their blocks are given back on the packer's thread: how many go is reckoned by their number)
    let packed: Vec<u64> = self.states.iter().filter(|(_, e)| matches!(e.held, Held::Packed(_))).map(|(&id, _)| id).collect();
    let newest = self.states.last_key_value().map(|(&id, _)| id);
    let over = 1.0 - most as f64 / bytes.load(SeqCst) as f64;
    let n = (packed.len() as f64 * over).ceil() as usize;
    for id in packed.into_iter().take(n).filter(|&id| Some(id) != newest) {
      self.let_go(id, true);
    }
  }

  /// The memo stays crowded after its reclaims: the older half of the states in the quadtree are
  /// let go of, whose nodes no reclaim may drop. Their snapshots.
  pub(crate) fn thin(&mut self) -> Vec<Snapshot> {
    let trees: Vec<u64> = self.states.iter().filter(|(_, e)| matches!(e.held, Held::Tree(_))).map(|(&id, _)| id).collect();
    // (the newest stays)
    let old = trees.len().saturating_sub(1).div_ceil(2);
    trees[..old].iter().filter_map(|&id| self.let_go(id, true)).collect()
  }

  /// Every state let go of: the session ends. Their snapshots.
  pub(crate) fn clear(&mut self) -> Vec<Snapshot> {
    let ids: Vec<u64> = self.states.keys().copied().collect();
    ids.into_iter().filter_map(|id| self.let_go(id, true)).collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn rows(planes: usize, cells: &[(usize, usize, usize, u8)], n: usize) -> Vec<u64> {
    let mut out = vec![0u64; n * planes * 64];
    for &(s, x, y, v) in cells {
      for k in 0..planes {
        out[(s * planes + k) * 64 + y] |= ((v >> k) as u64 & 1) << x;
      }
    }
    out
  }

  /// A block that did not change is held once, whatever the number of states it is in, and the
  /// bytes go with the last of them.
  #[test]
  fn states_share_the_blocks_that_stayed() {
    let bytes = Arc::new(AtomicU64::new(0));
    let pos = [(0, 0), (-3, 2), (5, 5)];
    // (the last block holds no live cell: it is not kept)
    let a = Packed::of(&pos, &rows(3, &[(0, 1, 2, 5), (1, 63, 63, 7)], 3), 3, None, &bytes);
    let one = 3 * 64 * 8;
    assert_eq!(bytes.load(SeqCst), 2 * one);
    let b = Packed::of(&pos, &rows(3, &[(0, 1, 2, 5), (1, 63, 63, 6)], 3), 3, Some(&a), &bytes);
    assert_eq!(bytes.load(SeqCst), 3 * one, "one block changed");
    // an edit that empties a block, one that makes a block, and one cell set twice
    let c = b.with(&[((1, 2), 0), ((-1000, 7), 3), ((-1000, 7), 4)], 3, &bytes);
    assert_eq!(bytes.load(SeqCst), 4 * one);
    let at: Vec<(i32, i32)> = c.in_order().iter().map(|b| b.0).collect();
    assert_eq!(at, [(-16, 0), (-3, 2)]);
    let made = c.in_order()[0].1.to_vec();
    assert_eq!(made, rows(3, &[(0, 24, 7, 4)], 1), "-1000 is column 24 of block -16");
    drop((a, b));
    assert_eq!(bytes.load(SeqCst), 2 * one);
    drop(c);
    assert_eq!(bytes.load(SeqCst), 0);
  }

  /// What keeping a state takes of the universe's thread, by hand: a soup of so many cells a side,
  /// held by plain cells and by the GPU, kept between its strides; what an edit of 40 cells takes
  /// there; and what going back to the state takes.
  #[test]
  #[ignore = "times, by hand"]
  fn what_a_kept_state_takes() {
    use crate::{Config, EngineKind, Grid, Pattern, Rule, Universe};
    use std::time::{Duration, Instant};
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    for (rule, sides) in [("B3/S23", [512usize, 2048, 6000]), ("Hutton32b", [256, 1024, 2500])] {
      let rule = Rule::named(rule).unwrap();
      for side in sides {
        let mut r = 88172645463325252u64;
        let mut g = Grid::new(side, side);
        for c in g.cells.iter_mut() {
          r ^= r << 13;
          r ^= r >> 7;
          r ^= r << 17;
          *c = if r % 100 < 30 { 1 + ((r >> 32) % (rule.states() as u64 - 1)) as u8 } else { 0 };
        }
        for engine in [EngineKind::HostCells, EngineKind::GpuSharedTile] {
          let mut u = Universe::new(rule.clone(), Config { engines: crate::Engines::Gpu, calibrate: false, ..Config::default() }).unwrap();
          u.load(&Pattern::Cells(g.clone()), (0, 0)).unwrap();
          if u.hold(Some(engine)).is_err() {
            continue;
          }
          u.set_flight_across_calls(true);
          let mut shelf = Shelf::default();
          let (mut took, mut edited, mut kept) = (Vec::new(), Vec::new(), Vec::new());
          for _ in 0..24 {
            u.step_within(Duration::from_millis(4), 64);
            let k = Kept::new(Box::new(|_| {}));
            let t = Instant::now();
            shelf.keep(&mut u, &k);
            took.push(ms(t));
            kept.push(k);
            let cells: Vec<((i64, i64), u8)> = (0..40).map(|i| ((side as i64 / 2 + i, side as i64 / 3), (i % 2) as u8)).collect();
            let t = Instant::now();
            u.set_cells(&cells);
            edited.push(ms(t));
            shelf.changed();
          }
          let holder = u.holder();
          let t = Instant::now();
          let states: Vec<_> = kept.iter().filter_map(|k| match shelf.get(k) {
            Some(Held::Packed(p)) => p.wait(),
            _ => None,
          }).collect();
          let packed = ms(t);
          let bytes = shelf.packer.as_ref().map_or(0, |p| p.bytes.load(SeqCst));
          let t = Instant::now();
          let back = states.first().map_or(0.0, |s| {
            u.go_to_packed(s, kept[0].generation().unwrap());
            ms(t)
          });
          let first = took[0];
          took.sort_by(f64::total_cmp);
          edited.sort_by(f64::total_cmp);
          println!("{} {side:5} a side, {holder:?}: kept in {:.2} ms (median), {:.2} at most, the first {first:.2}; {} packed, the last {packed:.1} ms after; {:.1} MB for them; back in {back:.1} ms; an edit {:.2} ms, {:.2} at most", rule.name(), took[took.len() / 2], took[took.len() - 1], states.len(), bytes as f64 / 1e6, edited[edited.len() / 2], edited[edited.len() - 1]);
        }
      }
    }
  }
}
