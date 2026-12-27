//! Large tables of the memo run fuller than half.
//!
//! A level's node table and the tile store's double when they are half full. One of [`MIN_SLOTS`]
//! slots or more runs on to three quarters full instead, if there is room for the larger table: the
//! room is reserved at half full and counted as held, so that a memo near its limit is found short
//! of memory there, not a quarter of a table later ([`Level::grow_later`]). Linear probing finds
//! every node at any fill short of full; a lookup takes a few more probes meanwhile. At three
//! quarters the table doubles at once: the room is let go, and the larger table allocated and
//! filled. A node array and the tile store's arrays double when they are full.
//!
//! What the larger fill costs or saves has not been measured (`implementation.md`, "How full the
//! memo's tables run").

use super::{
  hl::{Engine, Level},
  reclaim::drop_later,
};

/// Tables of fewer slots double at half full: their rehash takes a millisecond or two at the most.
const MIN_SLOTS: usize = 1 << 17;

/// Does a table of `slots` slots take one more entry than its `n` without doubling?
fn runs_on(slots: usize, n: usize) -> bool {
  slots >= MIN_SLOTS && (n + 1) * 4 <= slots * 3
}

impl Level {
  /// Bytes reserved for the level's table at twice its size.
  pub(super) fn ahead_bytes(&self) -> u64 {
    self.table_ahead.as_ref().map_or(0, |t| t.capacity() as u64 * 8)
  }

  /// May the table, half full, run on instead of doubling at once? So it may when it is large and
  /// less than three quarters full, and the larger table is within the limit: its room is reserved
  /// here if it is not yet.
  pub(super) fn grow_later(&mut self) -> bool {
    if !runs_on(self.slots.len(), self.nodes.len()) {
      return false;
    }
    if self.table_ahead.is_none() {
      let n = self.slots.len() * 2;
      let mut slots = Vec::new();
      if n as u64 * 8 > self.allow || slots.try_reserve_exact(n).is_err() {
        return false;
      }
      self.table_ahead = Some(slots);
    }
    true
  }

  /// Let go of the room for the larger table: the table is about to double.
  pub(super) fn drop_table_ahead(&mut self) {
    let bytes = self.ahead_bytes();
    if let Some(t) = self.table_ahead.take() {
      drop_later(t, bytes);
    }
  }
}

impl Engine {
  /// Bytes reserved for the tile store's table at twice its size.
  pub(super) fn tiles_ahead_bytes(&self) -> u64 {
    self.tile_table_ahead.as_ref().map_or(0, |t| t.capacity() as u64 * 4)
  }

  /// [`Level::grow_later`] for the tile store's table.
  pub(super) fn tiles_grow_later(&mut self) -> bool {
    if !runs_on(self.tile_slots.len(), self.num_tiles()) {
      return false;
    }
    if self.tile_table_ahead.is_none() {
      let n = self.tile_slots.len() * 2;
      let mut slots = Vec::new();
      if n as u64 * 4 > self.memory_limit().saturating_sub(self.memory_bytes()) || slots.try_reserve_exact(n).is_err() {
        return false;
      }
      self.tile_table_ahead = Some(slots);
    }
    true
  }

  /// Let go of the room for the tile store's larger table: the table is about to double, or a
  /// reclaim made another.
  pub(super) fn drop_tiles_ahead(&mut self) {
    let bytes = self.tiles_ahead_bytes();
    if let Some(t) = self.tile_table_ahead.take() {
      drop_later(t, bytes);
    }
  }
}

#[cfg(test)]
mod tests {
  use crate::{cpu::Engine, rule::Rule};

  fn key(i: u32) -> [u32; 4] {
    [i, i.wrapping_mul(7) ^ 0x55, i >> 3, 1]
  }

  /// A large table filled past half runs on to three quarters, the room for the larger one counted
  /// as held, and every node and tile is found meanwhile; past three quarters it doubles at once
  /// and the room is let go.
  #[test]
  fn a_large_table_runs_to_three_quarters_full() {
    let rule = Rule::named("B3/S23").unwrap();
    let mut e = Engine::new(&rule, 4, 8);
    let l = e.a + 1;
    let w = e.geom.words();
    let tile = |i: u32| -> Vec<u32> { (0..w as u32).map(|j| i.wrapping_mul(2654435761) ^ j.wrapping_mul(40503) ^ (i << 1)).collect() };
    // tables of 2^18 slots, filled to half
    let mut ids: Vec<u32> = vec![e.intern(l, key(0))];
    let mut tiles: Vec<u32> = Vec::new();
    let more = |e: &mut Engine, ids: &mut Vec<u32>| ids.push(e.intern(l, key(ids.len() as u32)));
    let more_tiles = |e: &mut Engine, tiles: &mut Vec<u32>| tiles.push(e.tile(&tile(tiles.len() as u32)));
    while e.levels[l].slots.len() < 1 << 18 || (e.levels[l].nodes.len() + 1) * 2 <= e.levels[l].slots.len() {
      more(&mut e, &mut ids);
    }
    while e.tile_slots.len() < 1 << 18 || (e.num_tiles() + 1) * 2 <= e.tile_slots.len() {
      more_tiles(&mut e, &mut tiles);
    }
    assert_eq!((e.levels[l].ahead_bytes(), e.tiles_ahead_bytes()), (0, 0), "room reserved before half full");
    let (slots, tslots) = (e.levels[l].slots.len(), e.tile_slots.len());
    // on past half, short of three quarters: the tables stay as they are
    while (e.levels[l].nodes.len() + 2) * 4 <= slots * 3 {
      more(&mut e, &mut ids);
    }
    while (e.num_tiles() + 2) * 4 <= tslots * 3 {
      more_tiles(&mut e, &mut tiles);
    }
    assert_eq!((e.levels[l].slots.len(), e.tile_slots.len()), (slots, tslots), "a table doubled before it was three quarters full");
    assert_eq!((e.levels[l].ahead_bytes(), e.tiles_ahead_bytes()), (slots as u64 * 16, tslots as u64 * 8), "the room of the larger tables");
    let all_found = |e: &mut Engine, ids: &[u32], tiles: &[u32]| {
      for (k, &id) in ids.iter().enumerate() {
        assert_eq!(e.levels[l].find(key(k as u32)), Some(id), "node {k} of {} in {} slots", ids.len(), e.levels[l].slots.len());
      }
      for (k, &id) in tiles.iter().enumerate() {
        assert_eq!(e.tile(&tile(k as u32)), id, "tile {k} of {} in {} slots", tiles.len(), e.tile_slots.len());
      }
    };
    all_found(&mut e, &ids, &tiles);
    // and past three quarters: twice the slots at once
    while e.levels[l].slots.len() == slots {
      more(&mut e, &mut ids);
      assert!(e.levels[l].nodes.len() * 4 <= slots * 3 + 4, "the table ran past three quarters");
    }
    while e.tile_slots.len() == tslots {
      more_tiles(&mut e, &mut tiles);
      assert!(e.num_tiles() * 4 <= tslots * 3 + 4, "the tile table ran past three quarters");
    }
    assert_eq!((e.levels[l].slots.len(), e.tile_slots.len()), (slots * 2, tslots * 2));
    assert_eq!((e.levels[l].ahead_bytes(), e.tiles_ahead_bytes()), (0, 0), "the room was kept");
    all_found(&mut e, &ids, &tiles);
  }
}
