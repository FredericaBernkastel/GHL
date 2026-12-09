//! The memo's tables made larger ahead of need, in parts between strides.
//!
//! A level's node table doubles when it is half full, and its node array when it is full; so do
//! the tile store's table and arrays. Done at once inside a stride, a doubling holds the stride
//! for as long as the level is large, where no interrupt reaches it: a rehash of every node and a
//! copy of the array, 30 + 10 ms at a million nodes and 65 + 22 ms at two million on the
//! evaluation machine. Here the larger table is made while the strides go on with the old one:
//! once a large table is a third full ([`Engine::grow_turn`] in the time a run within a budget
//! leaves between strides) its slots are laid out, then the nodes placed in it a part at a time,
//! the nodes the strides added meanwhile with them, and the table takes the old one's place in
//! the turn that places the last. A larger node array has the nodes copied into it in parts as
//! well, the nodes the strides added meanwhile with them. A stride does change a node it copied:
//! it memoizes the node's results. Such a node is noted ([`Level::note_result`], a comparison in
//! the recursion's memoizing) and copied again before the arrays swap, so the swap copies only
//! what the last stride added or memoized, not the array; when the strides note more than a
//! quarter of what was copied, the copy starts again. (A population count memoized meanwhile is
//! not noted: the copy holds the node's count as it was, unknown or right.) The tile
//! store's tiles do not change once made, so its arrays are copied in parts as well. A stride that
//! reaches a table's doubling before it is ready lets the
//! table run fuller, up to three quarters, and begins the larger one if it was not begun
//! ([`Level::grow_later`]): the strides after a reclaim, which make again in a few strides what the
//! memo held, fill small tables faster than the turns between strides can double them. Only a
//! table three quarters full, or a node array that is full, doubles at once as before, and what was
//! made ahead for it is let go. A reclaim lets go of all of it: it builds tables of its own.
//!
//! The turns work on what is nearest to doubling at once first ([`Engine::growth_urgency`]: the
//! share of its way from where it was begun to where it would double at once), whatever its level,
//! and a run within a budget gives them three quarters of what is left of a frame, not half, once
//! that share passes a half. Taken lowest level first, a level that filled faster than the turns
//! placed its nodes, or that waited behind the others, doubled at once: 26 ms for a million nodes
//! in a stride (research/logs/2026-12-08/reclaim-keep, batch 9d).

use std::time::Instant;

use super::{
  hl::{node_hash, slot_tag, Engine, Level, Node, EMPTY_SLOT, NODE_BYTES},
  reclaim::drop_later,
};
use crate::tile::{tile_hash, NONE};

/// Tables of fewer slots double at once: their rehash takes a millisecond or two at the most.
const MIN_SLOTS: usize = 1 << 17;
/// Node arrays and tile arrays of fewer entries double at once.
const MIN_ENTRIES: usize = 1 << 16;

/// Slots laid out, nodes copied and entries placed or copied between two looks at the clock.
const SLOT_CHUNK: usize = 1 << 15;
const COPY_CHUNK: usize = 1 << 13;
const PLACE_CHUNK: usize = 1 << 12;

/// Where a table in the making was begun and where the table doubles at once, as shares of its
/// slots; the same for a node array or the tile store's arrays, as shares of its room.
const TABLE_WAY: (f64, f64) = (1.0 / 3.0, 3.0 / 4.0);
const ARRAY_WAY: (f64, f64) = (2.0 / 3.0, 1.0);

/// The place of the tile store among the levels in the order of [`Engine::grow_turn`].
const TILE_STORE: usize = usize::MAX;

/// How far `n` of `room` has gone along `way` (from, to), 0 to 1.
fn way(n: usize, room: usize, way: (f64, f64)) -> f64 {
  ((n as f64 / room as f64 - way.0) / (way.1 - way.0)).clamp(0.0, 1.0)
}

/// Nodes whose results were memoized again after their copy, noted at the least before the copy
/// starts again (else a quarter of the nodes copied).
const MIN_REWRITES: usize = 1 << 16;

/// A level's table at twice its size, in the making.
pub(crate) struct TableAhead {
  /// `n` slots in the end: laid out (empty) up to their length, then the nodes placed up to `placed`
  slots: Vec<u64>,
  n: usize,
  placed: usize,
}

/// A level's node array at twice its capacity, the nodes copied into it up to `copied`: they lie
/// in its spare room (its length is 0) until it takes the old array's place.
pub(crate) struct NodesAhead {
  nodes: Vec<Node>,
  copied: usize,
}

/// The tile store's table at twice its size, in the making.
pub(crate) struct TileTableAhead {
  slots: Vec<u32>,
  n: usize,
  placed: usize,
}

/// The tile store's arrays at twice their capacity, the tiles copied up to `copied`.
pub(crate) struct TileArraysAhead {
  tiles: Vec<u32>,
  pop: Vec<u32>,
  copied: usize,
}

impl TableAhead {
  fn bytes(&self) -> u64 {
    self.slots.capacity() as u64 * 8
  }
}
impl NodesAhead {
  fn bytes(&self) -> u64 {
    self.nodes.capacity() as u64 * NODE_BYTES
  }
}
impl TileTableAhead {
  fn bytes(&self) -> u64 {
    self.slots.capacity() as u64 * 4
  }
}
impl TileArraysAhead {
  fn bytes(&self) -> u64 {
    (self.tiles.capacity() + self.pop.capacity()) as u64 * 4
  }
}

/// Nodes `range` of `src` into the same places of `dst`'s spare room.
fn copy_nodes(src: &[Node], dst: &mut Vec<Node>, range: std::ops::Range<usize>) {
  assert!(dst.is_empty() && range.end <= src.len() && range.end <= dst.capacity());
  // SAFETY: within both arrays (checked above), which do not overlap; a node is plain data (its
  // population count is an atomic of no more than its bits)
  unsafe { std::ptr::copy_nonoverlapping(src.as_ptr().add(range.start), dst.as_mut_ptr().add(range.start), range.len()) };
}

impl Level {
  /// Bytes the level holds for its tables in the making.
  pub(super) fn ahead_bytes(&self) -> u64 {
    self.table_ahead.as_ref().map_or(0, |a| a.bytes()) + self.nodes_ahead.as_ref().map_or(0, |a| a.bytes()) + self.rewritten.capacity() as u64 * 4
  }

  /// A result of node `id` was memoized: if the node was copied into the node array in the making,
  /// it is copied again before the arrays swap.
  #[inline(always)]
  pub(super) fn note_result(&mut self, id: u32) {
    if (id as usize) < self.ahead_mark {
      self.note_rewrite(id);
    }
  }

  #[cold]
  fn note_rewrite(&mut self, id: u32) {
    if self.rewritten.len() < (self.ahead_mark / 4).max(MIN_REWRITES) {
      self.rewritten.push(id);
    } else {
      // the strides write results again to more of the copied nodes than is worth noting (or no
      // turn comes between them): the copy starts again
      self.ahead_mark = 0;
      self.rewritten.clear();
    }
  }

  /// Let go of the node array in the making.
  pub(super) fn drop_nodes_ahead(&mut self) {
    self.ahead_mark = 0;
    self.rewritten.clear();
    if let Some(a) = self.nodes_ahead.take() {
      let bytes = a.bytes();
      drop_later(a, bytes);
    }
  }

  /// The node array grew at once (it was full, or room was reserved for a step on threads): what
  /// was made ahead for it is let go, unless it is larger still.
  pub(super) fn nodes_grew_at_once(&mut self) {
    if self.nodes_ahead.as_ref().is_some_and(|a| a.nodes.capacity() <= self.nodes.capacity()) {
      self.drop_nodes_ahead();
    }
  }

  /// Instead of doubling at once, inside a stride where no interrupt reaches it, may the table run
  /// fuller than half while its doubling is made ahead between strides? So it may when it is large
  /// and less than three quarters full, and the larger table is in the making or can be begun now
  /// within the limit (here: its slots are laid out and the nodes placed in parts by
  /// [`Engine::grow_turn`], which places as well the nodes added meanwhile). Linear probing finds
  /// every node at any fill short of full; a lookup takes a few more probes meanwhile.
  pub(super) fn grow_later(&mut self) -> bool {
    if self.slots.len() < MIN_SLOTS || (self.nodes.len() + 1) * 4 > self.slots.len() * 3 {
      return false;
    }
    if self.table_ahead.is_none() {
      let n = self.slots.len() * 2;
      let mut slots = Vec::new();
      if n as u64 * 8 > self.allow || slots.try_reserve_exact(n).is_err() {
        return false;
      }
      self.table_ahead = Some(Box::new(TableAhead { slots, n, placed: 0 }));
    }
    true
  }

  /// Let go of the larger table in the making: the table is about to double at once.
  pub(super) fn drop_table_ahead(&mut self) {
    if let Some(a) = self.table_ahead.take() {
      let bytes = a.bytes();
      drop_later(a, bytes);
    }
  }

  /// Is a larger table or node array due and not begun?
  fn ahead_due(&self) -> bool {
    (self.table_ahead.is_none() && self.slots.len() >= MIN_SLOTS && self.nodes.len() * 3 > self.slots.len())
      || (self.nodes_ahead.is_none() && self.nodes.capacity() >= MIN_ENTRIES && self.nodes.len() * 3 > self.nodes.capacity() * 2)
  }

  fn ahead_pending(&self) -> bool {
    self.table_ahead.is_some() || self.nodes_ahead.is_some()
  }

  /// How far what is in the making has to go before it is needed at once: the share of the way
  /// from where it was begun to where the table or array would double inside a stride, 0 to 1 (a
  /// table from a third full to three quarters, an array from two thirds full to full).
  fn ahead_urgency(&self) -> f64 {
    let mut u = 0.0f64;
    if self.table_ahead.is_some() && !self.slots.is_empty() {
      u = u.max(way(self.nodes.len(), self.slots.len(), TABLE_WAY));
    }
    if self.nodes_ahead.is_some() && self.nodes.capacity() > 0 {
      u = u.max(way(self.nodes.len(), self.nodes.capacity(), ARRAY_WAY));
    }
    u
  }

  /// Begin what is due within `free` bytes, which it lessens: a table twice as large once the
  /// table is a third full, a node array twice as large once the array is two thirds full.
  fn begin_ahead(&mut self, free: &mut u64) {
    if self.table_ahead.is_none() && self.slots.len() >= MIN_SLOTS && self.nodes.len() * 3 > self.slots.len() {
      let n = self.slots.len() * 2;
      let bytes = n as u64 * 8;
      let mut slots = Vec::new();
      if bytes <= *free && slots.try_reserve_exact(n).is_ok() {
        *free -= bytes;
        self.table_ahead = Some(Box::new(TableAhead { slots, n, placed: 0 }));
      }
    }
    if self.nodes_ahead.is_none() && self.nodes.capacity() >= MIN_ENTRIES && self.nodes.len() * 3 > self.nodes.capacity() * 2 {
      let cap = self.nodes.capacity() * 2;
      let bytes = cap as u64 * NODE_BYTES;
      let mut nodes = Vec::new();
      if bytes <= *free && nodes.try_reserve_exact(cap).is_ok() {
        *free -= bytes;
        self.nodes_ahead = Some(Box::new(NodesAhead { nodes, copied: 0 }));
      }
    }
  }

  /// Work on what is in the making until `until`: `true` when nothing is left of it.
  fn ahead_turn(&mut self, until: Instant) -> bool {
    if let Some(a) = self.table_ahead.as_mut() {
      while a.slots.len() < a.n {
        let k = SLOT_CHUNK.min(a.n - a.slots.len());
        a.slots.extend(std::iter::repeat_n(EMPTY_SLOT, k));
        if Instant::now() >= until {
          return false;
        }
      }
      let (mask, shift) = (a.n - 1, 64 - a.n.trailing_zeros());
      loop {
        let end = (a.placed + PLACE_CHUNK).min(self.nodes.len());
        for id in a.placed..end {
          let hash = node_hash(self.nodes[id].ch);
          let mut h = (hash >> shift) as usize;
          while a.slots[h] as u32 != NONE {
            h = (h + 1) & mask;
          }
          a.slots[h] = slot_tag(hash) | id as u64;
        }
        a.placed = end;
        if end == self.nodes.len() {
          break;
        }
        if Instant::now() >= until {
          return false;
        }
      }
      // every node is in it: it takes the old table's place
      let a = self.table_ahead.take().unwrap();
      let old = std::mem::replace(&mut self.slots, a.slots);
      self.shift = shift;
      let bytes = old.capacity() as u64 * 8;
      drop_later(old, bytes);
    }
    // (an array that doubled at once meanwhile may be as large already)
    self.nodes_grew_at_once();
    if let Some(a) = self.nodes_ahead.as_mut() {
      let span = crate::trace::begin("node array made ahead, a part copied in");
      let (from, notes) = (a.copied, self.rewritten.len());
      if self.ahead_mark != a.copied {
        // the notes of results written again ran over ([`Level::note_result`])
        a.copied = 0;
      }
      // the nodes whose results were memoized after their copy, copied again (as they are now)
      while !self.rewritten.is_empty() {
        let k = self.rewritten.len().saturating_sub(COPY_CHUNK);
        for &id in &self.rewritten[k..] {
          debug_assert!((id as usize) < a.copied);
          copy_nodes(&self.nodes, &mut a.nodes, id as usize..id as usize + 1);
        }
        self.rewritten.truncate(k);
        if Instant::now() >= until {
          self.ahead_mark = a.copied;
          span.end(|| format!("{notes} nodes copied again, {} left", self.rewritten.len()));
          return false;
        }
      }
      // the nodes not copied yet, those the strides added meanwhile among them
      while a.copied < self.nodes.len() {
        let end = (a.copied + COPY_CHUNK).min(self.nodes.len());
        copy_nodes(&self.nodes, &mut a.nodes, a.copied..end);
        a.copied = end;
        if end < self.nodes.len() && Instant::now() >= until {
          self.ahead_mark = a.copied;
          span.end(|| format!("{notes} nodes copied again, {from} to {end} of {} copied", self.nodes.len()));
          return false;
        }
      }
      span.end(|| format!("{notes} nodes copied again, {from} to {} copied: the array swaps, {} MB", self.nodes.len(), (self.nodes.len() as u64 * NODE_BYTES) >> 20));
      // every node is in it as it is now: it takes the old array's place
      let mut a = self.nodes_ahead.take().unwrap();
      // SAFETY: the nodes below the old array's length are copied, as they are now
      unsafe { a.nodes.set_len(self.nodes.len()) };
      self.ahead_mark = 0;
      let old = std::mem::replace(&mut self.nodes, a.nodes);
      let bytes = old.capacity() as u64 * NODE_BYTES;
      drop_later(old, bytes);
      if self.rewritten.capacity() > MIN_REWRITES {
        let log = std::mem::take(&mut self.rewritten);
        let bytes = log.capacity() as u64 * 4;
        drop_later(log, bytes);
      }
    }
    true
  }
}

impl Engine {
  /// Bytes the tile store holds for its tables in the making.
  pub(super) fn tiles_ahead_bytes(&self) -> u64 {
    self.tile_table_ahead.as_ref().map_or(0, |a| a.bytes()) + self.tile_arrays_ahead.as_ref().map_or(0, |a| a.bytes())
  }

  /// [`Level::grow_later`] for the tile store's table.
  pub(super) fn tiles_grow_later(&mut self) -> bool {
    let n = self.num_tiles();
    if self.tile_slots.len() < MIN_SLOTS || (n + 1) * 4 > self.tile_slots.len() * 3 {
      return false;
    }
    if self.tile_table_ahead.is_none() {
      let slots_n = self.tile_slots.len() * 2;
      let mut slots = Vec::new();
      if slots_n as u64 * 4 > self.memory_limit().saturating_sub(self.memory_bytes()) || slots.try_reserve_exact(slots_n).is_err() {
        return false;
      }
      self.tile_table_ahead = Some(Box::new(TileTableAhead { slots, n: slots_n, placed: 0 }));
    }
    true
  }

  /// Let go of the tile store's tables in the making: its table doubles at once (`table`), or the
  /// tiles were renumbered (a reclaim: all of it).
  pub(super) fn drop_tiles_ahead(&mut self, table: bool, arrays: bool) {
    if let Some(a) = self.tile_table_ahead.take_if(|_| table) {
      let bytes = a.bytes();
      drop_later(a, bytes);
    }
    if let Some(a) = self.tile_arrays_ahead.take_if(|_| arrays) {
      let bytes = a.bytes();
      drop_later(a, bytes);
    }
  }

  fn tiles_ahead_due(&self) -> bool {
    let n = self.num_tiles();
    (self.tile_table_ahead.is_none() && self.tile_slots.len() >= MIN_SLOTS && n * 3 > self.tile_slots.len()) || (self.tile_arrays_ahead.is_none() && self.tile_pop.capacity() >= MIN_ENTRIES && n * 3 > self.tile_pop.capacity() * 2)
  }

  /// Is some table or array of the memo to be made larger ahead of need, or in the making?
  pub(crate) fn growth_due(&self) -> bool {
    self.tile_table_ahead.is_some() || self.tile_arrays_ahead.is_some() || self.tiles_ahead_due() || self.levels.iter().any(|lv| lv.ahead_pending() || lv.ahead_due())
  }

  /// Make the memo's tables larger ahead of need until `until` (see the module's notes): what is
  /// due is begun within the memory limit, and what is begun goes on. `true` when nothing is left
  /// to do. Between strides only: a stride holds pointers into the tables.
  pub(crate) fn grow_turn(&mut self, until: Instant) -> bool {
    let mut free = self.memory_limit().saturating_sub(self.memory_bytes());
    for lv in self.levels.iter_mut() {
      if lv.ahead_due() {
        lv.begin_ahead(&mut free);
      }
    }
    self.begin_tiles_ahead(&mut free);
    // the nearest to doubling at once first, not the lowest level: a level that fills faster than
    // the turns place its nodes, or that waits behind the others, would double at once
    let mut order: Vec<(f64, usize)> = self.levels.iter().enumerate().filter(|(_, lv)| lv.ahead_pending()).map(|(l, lv)| (lv.ahead_urgency(), l)).collect();
    if self.tiles_ahead_pending() {
      order.push((self.tiles_ahead_urgency(), TILE_STORE));
    }
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut done = true;
    for (_, l) in order {
      let finished = if l == TILE_STORE { self.tiles_ahead_turn(until) } else { self.levels[l].ahead_turn(until) };
      if !finished {
        done = false;
        break;
      }
    }
    self.refresh_allow();
    done
  }

  /// How far the table or array in the making nearest to doubling at once has to go before it is
  /// needed ([`Level::ahead_urgency`]): 0 where none is in the making, 1 where one is due now.
  pub(crate) fn growth_urgency(&self) -> f64 {
    let levels = self.levels.iter().filter(|lv| lv.ahead_pending()).map(|lv| lv.ahead_urgency()).fold(0.0f64, f64::max);
    if self.tiles_ahead_pending() {
      levels.max(self.tiles_ahead_urgency())
    } else {
      levels
    }
  }

  fn tiles_ahead_pending(&self) -> bool {
    self.tile_table_ahead.is_some() || self.tile_arrays_ahead.is_some()
  }

  /// [`Level::ahead_urgency`] for the tile store.
  fn tiles_ahead_urgency(&self) -> f64 {
    let n = self.num_tiles();
    let mut u = 0.0f64;
    if self.tile_table_ahead.is_some() && !self.tile_slots.is_empty() {
      u = u.max(way(n, self.tile_slots.len(), TABLE_WAY));
    }
    if self.tile_arrays_ahead.is_some() && self.tile_pop.capacity() > 0 {
      u = u.max(way(n, self.tile_pop.capacity(), ARRAY_WAY));
    }
    u
  }

  fn begin_tiles_ahead(&mut self, free: &mut u64) {
    let n = self.num_tiles();
    if self.tile_table_ahead.is_none() && self.tile_slots.len() >= MIN_SLOTS && n * 3 > self.tile_slots.len() {
      let slots_n = self.tile_slots.len() * 2;
      let bytes = slots_n as u64 * 4;
      let mut slots = Vec::new();
      if bytes <= *free && slots.try_reserve_exact(slots_n).is_ok() {
        *free -= bytes;
        self.tile_table_ahead = Some(Box::new(TileTableAhead { slots, n: slots_n, placed: 0 }));
      }
    }
    if self.tile_arrays_ahead.is_none() && self.tile_pop.capacity() >= MIN_ENTRIES && n * 3 > self.tile_pop.capacity() * 2 {
      let cap = self.tile_pop.capacity() * 2;
      let w = self.geom.words();
      let bytes = (cap * (w + 1)) as u64 * 4;
      let (mut tiles, mut pop) = (Vec::new(), Vec::new());
      if bytes <= *free && tiles.try_reserve_exact(cap * w).is_ok() && pop.try_reserve_exact(cap).is_ok() {
        *free -= bytes;
        self.tile_arrays_ahead = Some(Box::new(TileArraysAhead { tiles, pop, copied: 0 }));
      }
    }
  }

  fn tiles_ahead_turn(&mut self, until: Instant) -> bool {
    let w = self.geom.words();
    if let Some(a) = self.tile_table_ahead.as_mut() {
      while a.slots.len() < a.n {
        let k = SLOT_CHUNK.min(a.n - a.slots.len());
        a.slots.extend(std::iter::repeat_n(NONE, k));
        if Instant::now() >= until {
          return false;
        }
      }
      let mask = a.n - 1;
      let n = self.tile_pop.len();
      loop {
        let end = (a.placed + PLACE_CHUNK).min(n);
        for id in a.placed..end {
          let mut h = tile_hash(&self.tiles[id * w..(id + 1) * w]) as usize & mask;
          while a.slots[h] != NONE {
            h = (h + 1) & mask;
          }
          a.slots[h] = id as u32;
        }
        a.placed = end;
        if end == n {
          break;
        }
        if Instant::now() >= until {
          return false;
        }
      }
      let a = self.tile_table_ahead.take().unwrap();
      let old = std::mem::replace(&mut self.tile_slots, a.slots);
      let bytes = old.capacity() as u64 * 4;
      drop_later(old, bytes);
    }
    if let Some(a) = self.tile_arrays_ahead.as_mut() {
      // (tiles do not change once made: what was copied stays right)
      let n = self.tile_pop.len();
      loop {
        let end = (a.copied + PLACE_CHUNK).min(n);
        a.tiles.extend_from_slice(&self.tiles[a.copied * w..end * w]);
        a.pop.extend_from_slice(&self.tile_pop[a.copied..end]);
        a.copied = end;
        if end == n {
          break;
        }
        if Instant::now() >= until {
          return false;
        }
      }
      let a = self.tile_arrays_ahead.take().unwrap();
      if a.pop.capacity() > self.tile_pop.capacity() {
        let old = (std::mem::replace(&mut self.tiles, a.tiles), std::mem::replace(&mut self.tile_pop, a.pop));
        let bytes = (old.0.capacity() + old.1.capacity()) as u64 * 4;
        drop_later(old, bytes);
      } else {
        let bytes = a.bytes();
        drop_later(a, bytes);
      }
    }
    true
  }
}

#[cfg(test)]
mod tests {
  use std::time::Instant;

  use crate::{cpu::Engine, rule::Rule};

  fn key(i: u32) -> [u32; 4] {
    [i, i.wrapping_mul(7) ^ 0x55, i >> 3, 1]
  }

  /// A level and the tile store doubled ahead of need, a sliver of work at a time, while nodes,
  /// results and tiles are added between the turns: every node and tile is found where it was,
  /// what was written meanwhile is kept, and nothing doubled at once.
  #[test]
  fn tables_grow_ahead_in_parts() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut e = Engine::new(&rule, 4, 8);
    let l = e.a + 1;
    let w = e.geom.words();
    let tile = |i: u32| -> Vec<u32> { (0..w as u32).map(|j| i.wrapping_mul(2654435761) ^ j.wrapping_mul(40503) ^ (i << 1)).collect() };
    // a table past a third full (200,000 nodes in 2^19 slots) and an array past two thirds
    let (n0, n1) = (200_000u32, 250_000u32);
    let ids: Vec<u32> = (0..n0).map(|i| e.intern(l, key(i))).collect();
    let tiles: Vec<u32> = (0..100_000u32).map(|i| e.tile(&tile(i))).collect();
    let (slots0, cap0) = (e.levels[l].slots.len(), e.levels[l].nodes.capacity());
    let (tslots0, tcap0) = (e.tile_slots.len(), e.tile_pop.capacity());
    assert!(n0 as usize * 3 > slots0 && n0 as usize * 3 > cap0 * 2, "{slots0} slots, {cap0} nodes of room");
    assert!(e.growth_due());
    let mut ids = ids;
    let mut next = n0;
    let mut turns = 0;
    let mut written = std::collections::HashMap::new();
    let mut copied_in_parts = false;
    loop {
      // (a turn that is out of time at once does a chunk of work)
      let done = e.grow_turn(Instant::now());
      turns += 1;
      if done {
        break;
      }
      copied_in_parts |= e.levels[l].ahead_mark > 0;
      // the strides go on meanwhile: nodes, results (of nodes copied and not), tiles
      for _ in 0..200 {
        if next < n1 {
          ids.push(e.intern(l, key(next)));
          next += 1;
        }
      }
      let r = (turns as usize * 7919) % e.levels[l].nodes.len();
      e.memoize(l, r as u32, turns ^ 0xABC);
      written.insert(r, turns ^ 0xABC);
      assert!(turns < 100_000, "the growth did not end");
    }
    assert!(turns > 10, "{turns} turns: the work was not cut in parts");
    assert!(copied_in_parts, "the nodes were not copied in parts");
    let lv = &e.levels[l];
    assert_eq!(lv.slots.len(), slots0 * 2, "the table doubled ahead");
    assert_eq!(lv.nodes.capacity(), cap0 * 2, "the node array doubled ahead");
    assert_eq!(e.tile_slots.len(), tslots0 * 2);
    assert_eq!(e.tile_pop.capacity(), tcap0 * 2);
    for (i, &id) in ids.iter().enumerate() {
      assert_eq!(e.levels[l].find(key(i as u32)), Some(id), "node {i}");
      assert_eq!(e.levels[l].nodes[id as usize].ch, key(i as u32));
    }
    for (&r, &v) in &written {
      assert_eq!(e.result(l, r as u32), v, "the result memoized for node {r} between two turns");
    }
    for (i, &id) in tiles.iter().enumerate() {
      assert_eq!(e.tile(&tile(i as u32)), id, "tile {i}");
      assert_eq!(e.tile_words(id), &tile(i as u32)[..]);
    }
    // nodes and tiles added after the swap land in the new tables
    let more = e.intern(l, key(n1 + 1));
    assert_eq!(e.levels[l].find(key(n1 + 1)), Some(more));
    assert!(!e.growth_due() || e.levels[l].nodes.len() * 3 > e.levels[l].slots.len());
  }

  /// Two levels with their tables in the making: the turns work on the one nearer to doubling at
  /// once first, though it is the higher level.
  #[test]
  fn the_table_nearest_to_doubling_at_once_grows_first() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut e = Engine::new(&rule, 4, 8);
    let (lo, hi) = (e.a + 1, e.a + 2);
    // (the levels up to the higher one, by its empty node)
    e.empty(hi);
    let fill = |e: &mut Engine, l: usize, base: u32, share: f64| {
      let mut i = 0u32;
      while e.levels[l].slots.len() < 1 << 18 || (e.levels[l].nodes.len() as f64) < share * e.levels[l].slots.len() as f64 {
        e.intern(l, key(base + i));
        i += 1;
      }
    };
    // the lower level two fifths full, the higher three fifths: the higher is nearer three quarters
    fill(&mut e, lo, 0, 0.4);
    fill(&mut e, hi, 1 << 24, 0.6);
    assert!(e.levels[hi].ahead_urgency() > 0.5, "{}", e.levels[hi].ahead_urgency());
    // one turn out of time at once: a chunk of work, on the higher level's table
    assert!(!e.grow_turn(Instant::now()));
    assert!(e.levels[lo].table_ahead.is_some(), "the lower level's larger table was begun");
    let laid = |e: &Engine, l: usize| e.levels[l].table_ahead.as_ref().map_or(0, |a| a.slots.len());
    assert!(laid(&e, hi) > 0 && laid(&e, lo) == 0, "slots laid out: the higher level {}, the lower {}", laid(&e, hi), laid(&e, lo));
    assert!(e.growth_urgency() >= e.levels[hi].ahead_urgency());
    let mut turns = 0;
    while !e.grow_turn(Instant::now()) {
      turns += 1;
      assert!(turns < 100_000, "the growth did not end");
    }
    assert_eq!(e.growth_urgency(), 0.0);
  }

  /// Results memoized again for more of the copied nodes than is worth noting: the copy of the node
  /// array starts again, and every result is in the larger array all the same.
  #[test]
  fn a_copy_noted_over_starts_again() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut e = Engine::new(&rule, 4, 8);
    let l = e.a + 1;
    let n0 = 250_000u32;
    let ids: Vec<u32> = (0..n0).map(|i| e.intern(l, key(i))).collect();
    let cap0 = e.levels[l].nodes.capacity();
    let mut turns = 0;
    while e.levels[l].ahead_mark <= 70_000 {
      assert!(!e.grow_turn(Instant::now()), "the growth ended before the copy was far enough along");
      turns += 1;
      assert!(turns < 100_000, "the copy did not begin");
    }
    let mark = e.levels[l].ahead_mark as u32;
    for id in 0..mark {
      e.memoize(l, id, id ^ 0x5A5);
    }
    assert_eq!(e.levels[l].ahead_mark, 0, "the notes ran over");
    assert!(!e.grow_turn(Instant::now()));
    assert!(e.levels[l].nodes_ahead.as_ref().unwrap().copied <= super::COPY_CHUNK, "the copy did not start again");
    while !e.grow_turn(Instant::now()) {
      turns += 1;
      assert!(turns < 100_000, "the growth did not end");
    }
    assert_eq!(e.levels[l].nodes.capacity(), cap0 * 2, "the node array doubled ahead");
    for id in 0..mark {
      assert_eq!(e.result(l, id), id ^ 0x5A5, "the result memoized for node {id}");
    }
    for (i, &id) in ids.iter().enumerate() {
      assert_eq!(e.levels[l].find(key(i as u32)), Some(id), "node {i}");
    }
  }

  /// A stride that fills a large table past half before its doubling was made ahead (as the strides
  /// after a reclaim do) lets it run fuller, up to three quarters, and begins the larger table: no
  /// doubling at once, every node and tile found meanwhile, and the turns between strides finish the
  /// doubling. Past three quarters it doubles at once as before.
  #[test]
  fn a_table_runs_fuller_while_its_doubling_is_made() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut e = Engine::new(&rule, 4, 8);
    let l = e.a + 1;
    let w = e.geom.words();
    let tile = |i: u32| -> Vec<u32> { (0..w as u32).map(|j| i.wrapping_mul(2654435761) ^ j.wrapping_mul(40503) ^ (i << 1)).collect() };
    // a table of 2^18 slots, filled to half with no turn between (one long stride)
    let mut ids: Vec<u32> = vec![e.intern(l, key(0))];
    let mut tiles: Vec<u32> = Vec::new();
    let mut i = 1u32;
    while e.levels[l].slots.len() < 1 << 18 || (e.levels[l].nodes.len() + 1) * 2 <= e.levels[l].slots.len() {
      ids.push(e.intern(l, key(i)));
      i += 1;
    }
    while e.tile_slots.len() < 1 << 18 || (e.num_tiles() + 1) * 2 <= e.tile_slots.len() {
      tiles.push(e.tile(&tile(tiles.len() as u32)));
    }
    let (slots, tslots) = (e.levels[l].slots.len(), e.tile_slots.len());
    // on past half, short of three quarters: the tables stay as they are
    while (e.levels[l].nodes.len() + 2) * 4 <= slots * 3 {
      ids.push(e.intern(l, key(i)));
      i += 1;
    }
    while (e.num_tiles() + 2) * 4 <= tslots * 3 {
      tiles.push(e.tile(&tile(tiles.len() as u32)));
    }
    assert_eq!(e.levels[l].slots.len(), slots, "the table doubled at once");
    assert_eq!(e.tile_slots.len(), tslots, "the tile table doubled at once");
    assert!(e.levels[l].table_ahead.is_some() && e.tile_table_ahead.is_some(), "the larger tables were begun");
    for (k, &id) in ids.iter().enumerate() {
      assert_eq!(e.levels[l].find(key(k as u32)), Some(id), "node {k}, the table {} full", e.levels[l].nodes.len() as f64 / slots as f64);
    }
    for (k, &id) in tiles.iter().enumerate() {
      assert_eq!(e.tile(&tile(k as u32)), id, "tile {k}");
    }
    // the turns between strides finish the doubling
    let mut turns = 0;
    while !e.grow_turn(Instant::now()) {
      turns += 1;
      assert!(turns < 100_000, "the growth did not end");
    }
    // (a table three eighths full after its doubling is past a third: the turns double it again)
    assert!(e.levels[l].slots.len() >= slots * 2 && e.tile_slots.len() >= tslots * 2, "the doublings were not made");
    for (k, &id) in ids.iter().enumerate() {
      assert_eq!(e.levels[l].find(key(k as u32)), Some(id), "node {k} after the doubling");
    }
    for (k, &id) in tiles.iter().enumerate() {
      assert_eq!(e.tile(&tile(k as u32)), id, "tile {k} after the doubling");
    }
    // a table three quarters full doubles at once, as before
    let slots = e.levels[l].slots.len();
    while e.levels[l].slots.len() == slots {
      ids.push(e.intern(l, key(i)));
      i += 1;
      assert!(e.levels[l].nodes.len() * 4 <= slots * 3 + 4, "the table ran past three quarters");
    }
    for (k, &id) in ids.iter().enumerate() {
      assert_eq!(e.levels[l].find(key(k as u32)), Some(id), "node {k} after a doubling at once");
    }
  }
}
