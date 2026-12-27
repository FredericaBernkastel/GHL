//! What was done to the cells, step by step, so that it can be taken back (ui/spec.html, Editing): of each step what it did, and the universe
//! before it and after it as the session keeps them; and which of the states along the steps a file holds.
//!
//! What a universe is kept as is not this module's business (`K`): a step is taken back by going to what was before it, and done again by
//! going to what was after it.

use std::collections::VecDeque;

use super::{
  turn::{self, Turn},
  values,
};

/// How many steps are kept.
pub const MOST: usize = 100;

/// What a step did to the cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
  /// a stroke of the pencil: how many cells it set, and to which state
  Drew { cells: u64, state: u8 },
  /// a rectangle emptied
  Cleared { w: u64, h: u64 },
  /// a pattern set down
  Pasted { w: u64, h: u64 },
  /// a rectangle turned or mirrored
  Turned { w: u64, h: u64, turn: Turn },
}

impl Did {
  /// What was done, as it is said once it is taken back, or done again: "13 cells of state 9 drawn".
  pub fn words(self) -> String {
    let size = |w: u64, h: u64| if (w, h) == (1, 1) { "a cell".to_string() } else { format!("{} × {} cells", values::group(w), values::group(h)) };
    match self {
      Did::Drew { cells, state } => {
        let cells = if cells == 1 { "a cell".to_string() } else { format!("{} cells", values::group(cells)) };
        if state == 0 {
          format!("{cells} erased")
        } else {
          format!("{cells} of state {state} drawn")
        }
      }
      Did::Cleared { w, h } => format!("{} cleared", size(w, h)),
      Did::Pasted { w, h } => format!("a pattern of {} pasted", size(w, h)),
      Did::Turned { w, h, turn } => format!("{} {}", size(w, h), turn::done(turn)),
    }
  }
}

/// A step: what it did, and the universe before it and after it.
#[derive(Clone, Debug)]
pub struct Step<K> {
  pub did: Did,
  pub before: K,
  pub after: K,
  /// its number: no other step of the pattern has it, one that is gone neither
  id: u64,
}

/// What of the steps no file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaved {
  /// so many steps were done since it was opened or saved
  Edits(usize),
  /// so many of those a file holds were taken back
  TakenBack(usize),
}

/// The steps done and those taken back. A step done anew lets go of those taken back; past [`MOST`] the oldest goes.
#[derive(Clone, Debug)]
pub struct Steps<K> {
  done: VecDeque<Step<K>>,
  /// taken back, the last one last
  undone: Vec<Step<K>>,
  /// the last step's number that was given
  last: u64,
  /// the state before the oldest step kept: the number of the one that led to it, 0 for the pattern as it was opened
  base: u64,
  /// the state a file holds
  saved: u64,
  /// the edits made before `base` that no file holds: of steps no longer kept, or made before the rule was changed
  earlier: usize,
}

impl<K> Default for Steps<K> {
  fn default() -> Self {
    Steps { done: VecDeque::new(), undone: Vec::new(), last: 0, base: 0, saved: 0, earlier: 0 }
  }
}

impl<K> Steps<K> {
  /// None yet, in a universe that has the cells of one whose edits were `unsaved`.
  pub fn after(unsaved: Option<Unsaved>) -> Self {
    match unsaved {
      None => Steps::default(),
      Some(Unsaved::Edits(n) | Unsaved::TakenBack(n)) => Steps { last: 1, base: 1, saved: 0, earlier: n, ..Steps::default() },
    }
  }

  /// A step done.
  pub fn add(&mut self, did: Did, before: K, after: K) {
    self.undone.clear();
    self.last += 1;
    self.done.push_back(Step { did, before, after, id: self.last });
    if self.done.len() > MOST {
      if let Some(s) = self.done.pop_front() {
        // (what a file holds was before it: that much more is not in it)
        self.earlier = if self.saved == s.id { 0 } else { self.earlier + 1 };
        self.base = s.id;
      }
    }
  }

  /// The step done last, taken back: the universe is to go to what was before it.
  pub fn undo(&mut self) -> Option<&Step<K>> {
    self.undone.push(self.done.pop_back()?);
    self.undone.last()
  }

  /// The step taken back last, done again: the universe is to go to what was after it.
  pub fn redo(&mut self) -> Option<&Step<K>> {
    self.done.push_back(self.undone.pop()?);
    self.done.back()
  }

  pub fn can_undo(&self) -> bool {
    !self.done.is_empty()
  }
  pub fn can_redo(&self) -> bool {
    !self.undone.is_empty()
  }

  /// The number of the state there is now.
  fn at(&self) -> u64 {
    self.done.back().map_or(self.base, |s| s.id)
  }

  /// The number of the state there is now, for a file that is to hold it ([`Steps::saved`]).
  pub fn mark(&self) -> u64 {
    self.at()
  }

  /// A file holds the cells as they were at `mark`.
  pub fn saved(&mut self, mark: u64) {
    self.saved = mark;
    self.earlier = 0;
  }

  /// The edits that no file holds, where there are some.
  pub fn unsaved(&self) -> Option<Unsaved> {
    if self.at() == self.saved {
      return None;
    }
    // (the file's among the steps done: those after it; among those taken back: these; else it was of steps that are gone)
    if let Some(i) = self.done.iter().position(|s| s.id == self.saved) {
      return Some(Unsaved::Edits(self.done.len() - 1 - i));
    }
    if let Some(i) = self.undone.iter().position(|s| s.id == self.saved) {
      return Some(Unsaved::TakenBack(self.undone.len() - i));
    }
    Some(Unsaved::Edits((self.earlier + self.done.len()).max(1)))
  }

  /// The step done last.
  pub fn newest(&self) -> Option<&Step<K>> {
    self.done.back()
  }
  /// The step taken back last.
  pub fn next(&self) -> Option<&Step<K>> {
    self.undone.last()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const DREW: Did = Did::Drew { cells: 1, state: 1 };

  /// Steps of a universe that is a number: each edit adds one.
  fn drawn(n: usize) -> Steps<usize> {
    let mut s = Steps::default();
    (0..n).for_each(|i| s.add(DREW, i, i + 1));
    s
  }

  /// spec: edit.undo
  #[test]
  fn steps_go_back_and_forward_one_at_a_time_and_a_new_one_lets_go_of_those_taken_back() {
    let mut s = drawn(3);
    assert_eq!((s.undo().map(|t| t.before), s.undo().map(|t| t.before)), (Some(2), Some(1)));
    assert_eq!((s.redo().map(|t| t.after), s.can_redo()), (Some(2), true));
    s.add(DREW, 2, 7);
    assert!(!s.can_redo() && s.redo().is_none());
    assert_eq!((s.undo().map(|t| t.before), s.undo().map(|t| t.before), s.undo().map(|t| t.before), s.undo().map(|t| t.before)), (Some(2), Some(1), Some(0), None));
  }

  /// spec: edit.undo
  #[test]
  fn the_last_hundred_steps_are_kept() {
    let mut s = drawn(MOST + 20);
    let back = std::iter::from_fn(|| s.undo().map(|t| t.before)).collect::<Vec<_>>();
    assert_eq!((back.len(), back.last()), (MOST, Some(&20)));
    assert_eq!(s.unsaved(), Some(Unsaved::Edits(20)), "the twenty before them are in no file");
  }

  /// spec: edit.unsaved
  #[test]
  fn what_no_file_holds_is_counted_from_the_state_that_was_saved() {
    let mut s = drawn(0);
    assert_eq!(s.unsaved(), None);
    s = drawn(3);
    assert_eq!(s.unsaved(), Some(Unsaved::Edits(3)));
    s.saved(s.mark());
    assert_eq!(s.unsaved(), None);
    s.undo();
    assert_eq!(s.unsaved(), Some(Unsaved::TakenBack(1)));
    s.undo();
    assert_eq!(s.unsaved(), Some(Unsaved::TakenBack(2)));
    s.redo();
    s.redo();
    assert_eq!(s.unsaved(), None, "as saved again");
    s.add(DREW, 3, 4);
    assert_eq!(s.unsaved(), Some(Unsaved::Edits(1)));
    // another step in place of the one saved: that state is gone for good
    s.undo();
    s.undo();
    s.add(DREW, 2, 9);
    assert_eq!(s.unsaved(), Some(Unsaved::Edits(3)));
    s.undo();
    assert_eq!(s.unsaved(), Some(Unsaved::Edits(2)));
    // the rule changed under the cells: nothing to take back, and as much unsaved
    let t: Steps<usize> = Steps::after(s.unsaved());
    assert_eq!((t.unsaved(), t.can_undo()), (Some(Unsaved::Edits(2)), false));
    // a file being written while more is drawn holds what there was before that
    let mut s = drawn(2);
    let mark = s.mark();
    s.add(DREW, 2, 3);
    s.saved(mark);
    assert_eq!(s.unsaved(), Some(Unsaved::Edits(1)));
    assert_eq!(Steps::<usize>::after(None).unsaved(), None);
  }

  #[test]
  fn a_step_says_what_it_did() {
    let of = |d: Did| d.words();
    assert_eq!(of(Did::Drew { cells: 13, state: 9 }), "13 cells of state 9 drawn");
    assert_eq!(of(Did::Drew { cells: 1, state: 0 }), "a cell erased");
    assert_eq!(of(Did::Cleared { w: 1300, h: 7 }), "1,300 × 7 cells cleared");
    assert_eq!(of(Did::Pasted { w: 7, h: 13 }), "a pattern of 7 × 13 cells pasted");
    assert_eq!(of(Did::Turned { w: 13, h: 7, turn: Turn::Right }), "13 × 7 cells turned to the right");
  }
}
