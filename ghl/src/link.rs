//! The bytes over the link between the host and the card, by what they were for. The library
//! counts them where it writes into the card's buffers and where it maps one for reading, for the
//! whole process: a front end that draws on the same device counts its own part itself, and the
//! driver's count holds every program's.
//!
//! What a transfer is for is the purpose of the work it is part of, set for the thread that does
//! the work ([`purpose`]): a frame's cut, a stride's dispatches, a state on its way. A transfer
//! outside any is [`Purpose::Other`].

use std::{
  cell::Cell,
  sync::atomic::{AtomicU64, Ordering::Relaxed},
};

/// What a transfer over the link was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Purpose {
  /// a frame: its cells or blocks read from the GPU's state, the tiles of plain cells sent to a
  /// front end's device, the overlays
  Frames = 0,
  /// the GPU's strides: each dispatch's parameters, the epoch's record of the tiles' flags, the
  /// box of the live cells
  Steps = 1,
  /// a state on its way: uploaded to the GPU, lent to the host's engines or brought back to them,
  /// copied for a race
  State = 2,
  /// the recursion's memo on the GPU: its tables and the windows it misses
  Memo = 3,
  /// anything else: a count of the population, a read of the quadtree's nodes on the GPU
  Other = 4,
}

impl Purpose {
  pub const ALL: [Purpose; 5] = [Purpose::Frames, Purpose::Steps, Purpose::State, Purpose::Memo, Purpose::Other];

  pub fn name(self) -> &'static str {
    match self {
      Purpose::Frames => "frames",
      Purpose::Steps => "steps",
      Purpose::State => "state",
      Purpose::Memo => "memo",
      Purpose::Other => "other",
    }
  }
}

/// Bytes over the link each way, by purpose ([`link_bytes`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkBytes {
  /// written to the card, by [`Purpose`] as an index
  pub to_gpu: [u64; 5],
  /// read back from it, likewise
  pub from_gpu: [u64; 5],
}

impl LinkBytes {
  pub fn to(&self, p: Purpose) -> u64 {
    self.to_gpu[p as usize]
  }
  pub fn from(&self, p: Purpose) -> u64 {
    self.from_gpu[p as usize]
  }
  pub fn to_total(&self) -> u64 {
    self.to_gpu.iter().sum()
  }
  pub fn from_total(&self) -> u64 {
    self.from_gpu.iter().sum()
  }
  /// What moved after `before`, an earlier count.
  pub fn since(&self, before: &LinkBytes) -> LinkBytes {
    let mut d = LinkBytes::default();
    for i in 0..5 {
      d.to_gpu[i] = self.to_gpu[i].saturating_sub(before.to_gpu[i]);
      d.from_gpu[i] = self.from_gpu[i].saturating_sub(before.from_gpu[i]);
    }
    d
  }
}

static TO: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static FROM: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

thread_local! {
  static NOW: Cell<Purpose> = const { Cell::new(Purpose::Other) };
}

/// The bytes the library moved over the link since the process began, each way and by purpose.
pub fn link_bytes() -> LinkBytes {
  let mut b = LinkBytes::default();
  for i in 0..5 {
    b.to_gpu[i] = TO[i].load(Relaxed);
    b.from_gpu[i] = FROM[i].load(Relaxed);
  }
  b
}

/// While the guard lives, the transfers of this thread are for `p` (the purpose before comes back
/// when it goes).
#[must_use]
pub(crate) struct For(Purpose);

impl Drop for For {
  fn drop(&mut self) {
    NOW.with(|n| n.set(self.0));
  }
}

pub(crate) fn purpose(p: Purpose) -> For {
  For(NOW.with(|n| n.replace(p)))
}

/// `bytes` written to the card.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn sent(bytes: u64) {
  TO[NOW.with(|n| n.get()) as usize].fetch_add(bytes, Relaxed);
}

/// `bytes` read back from the card.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn received(bytes: u64) {
  FROM[NOW.with(|n| n.get()) as usize].fetch_add(bytes, Relaxed);
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A transfer counts for the purpose set on its thread, the one before it back when the guard
  /// goes, and nothing on another thread.
  #[test]
  fn transfers_count_for_their_purpose() {
    let b0 = link_bytes();
    {
      let _f = purpose(Purpose::Frames);
      sent(10);
      {
        let _s = purpose(Purpose::State);
        received(7);
      }
      received(3);
    }
    sent(1);
    let d = link_bytes().since(&b0);
    // (other tests of this process may move bytes meanwhile: at least these)
    assert!(d.to(Purpose::Frames) >= 10 && d.from(Purpose::State) >= 7 && d.from(Purpose::Frames) >= 3 && d.to(Purpose::Other) >= 1, "{d:?}");
    assert_eq!(NOW.with(|n| n.get()), Purpose::Other);
  }
}
