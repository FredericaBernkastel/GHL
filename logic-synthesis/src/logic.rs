//! What a netlist is computed with: words, for 64 cases at once, or the literals of a solver, for
//! all cases at once.

use std::array;

use ca_rule::Op;

use crate::sat::{Lit, Solver};

/// The bits of the state of a cell, bit 0 first, in the values of a [`Logic`]. A state is a byte; a
/// rule of `n` states uses the first `⌈log₂ n⌉` of its bits, and nothing looks at the others.
pub type CellBits<T> = [T; 8];

/// The values of the signals of a netlist, and the gates on them.
///
/// The machine of a region walks over the netlist once ([`Machine::step`](crate::Machine::step)),
/// and an implementation of this trait says what the walk yields: with [`Words`] the states of the
/// next generation, with [`Clauses`] the formula that ties them to those of this one.
pub trait Logic {
  /// The value of a signal.
  type Bit: Copy;

  /// The signal that always has this value.
  fn constant(&self, value: bool) -> Self::Bit;

  /// The output of a gate; [`Op::Not`] does not look at `b`.
  fn gate(&mut self, op: Op, a: Self::Bit, b: Self::Bit) -> Self::Bit;

  /// The bits of a cell that always has this state.
  fn fixed_cell(&self, state: u8) -> CellBits<Self::Bit> {
    array::from_fn(|bit| self.constant(state >> bit & 1 == 1))
  }
}

/// 64 environments at once: bit `e` of a word is the value of the signal in environment `e`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Words;

impl Words {
  /// The environments in a word.
  pub const ENVIRONMENTS: usize = u64::BITS as usize;

  /// The bits of a cell that has the state `state(e)` in environment `e`.
  #[inline]
  pub fn pack(state: impl Fn(usize) -> u8) -> CellBits<u64> {
    let mut words = [0; 8];
    for first in (0..Words::ENVIRONMENTS).step_by(8) {
      let states = u64::from_le_bytes(array::from_fn(|i| state(first + i)));
      for (bit, word) in words.iter_mut().enumerate() {
        // bit `bit` of eight states, in the lowest bits of eight bytes; the product has them side
        // by side in its highest byte, the i-th coming there from bit 8i by the factor 2^(56 - 7i)
        let spread = states >> bit & 0x0101_0101_0101_0101;
        *word |= spread.wrapping_mul(0x0102_0408_1020_4080) >> 56 << first;
      }
    }
    words
  }

  /// The state in environment `e` of a cell with these bits, as many as its rule uses.
  pub fn unpack(bits: &[u64], e: usize) -> u8 {
    bits.iter().enumerate().fold(0, |state, (bit, word)| state | ((word >> e & 1) as u8) << bit)
  }
}

impl Logic for Words {
  type Bit = u64;

  #[inline]
  fn constant(&self, value: bool) -> u64 {
    if value {
      u64::MAX
    } else {
      0
    }
  }

  #[inline]
  fn gate(&mut self, op: Op, a: u64, b: u64) -> u64 {
    match op {
      Op::Not => !a,
      Op::And => a & b,
      Op::Or => a | b,
      Op::Xor => a ^ b,
    }
  }
}

/// Every environment at once: a value is a literal, and a gate is the clauses that make its output
/// the function of its inputs in every assignment.
///
/// Only an AND and an XOR of two literals that are neither constant, nor equal, nor complements of
/// each other take a variable and clauses, three and four of them. An OR is an AND of complements,
/// a NOT is the complement, and every other gate is a literal that is there already. So what is
/// constant in a region, its ground above all, adds nothing to the formula.
pub struct Clauses {
  solver: Solver,
  /// the constant 1: a literal that is a clause by itself
  one: Lit,
}

impl Clauses {
  /// No gates yet, on a solver of their own.
  pub fn new() -> Clauses {
    let mut solver = Solver::new();
    let one = Lit::new(solver.var(), false);
    solver.clause(&[one]);
    Clauses { solver, one }
  }

  /// A literal that no clause restricts: a signal that is left open.
  pub fn open(&mut self) -> Lit {
    Lit::new(self.solver.var(), false)
  }

  /// The bits of a cell whose state is left open: any of the states 0 to `states - 1`, and no other
  /// byte.
  ///
  /// # Panics
  ///
  /// If there are no states, or more than a byte tells apart.
  pub fn open_cell(&mut self, states: u32) -> CellBits<Lit> {
    let last = states.checked_sub(1).and_then(|s| u8::try_from(s).ok()).unwrap_or_else(|| panic!("a rule of {states} states"));
    let used = u8::BITS - last.leading_zeros();
    let bits = array::from_fn(|bit| if (bit as u32) < used { self.open() } else { self.constant(false) });
    // more than `last` means: at some bit that `last` has not, and equal above. So where such a bit
    // is set, one that `last` has above it is not
    for low in (0..used as usize).filter(|&bit| last >> bit & 1 == 0) {
      let above = (low + 1..used as usize).filter(|&bit| last >> bit & 1 == 1);
      let clause: Vec<Lit> = above.chain([low]).map(|bit| !bits[bit]).collect();
      self.solver.clause(&clause);
    }
    bits
  }

  /// The solver with the clauses so far, to add what is asked of the signals and to solve.
  pub fn solver(&mut self) -> &mut Solver {
    &mut self.solver
  }

  fn and(&mut self, a: Lit, b: Lit) -> Lit {
    let (one, zero) = (self.one, !self.one);
    if a == zero || b == zero || a == !b {
      return zero;
    }
    if a == one || a == b {
      return b;
    }
    if b == one {
      return a;
    }
    let out = self.open();
    self.solver.clause(&[!out, a]);
    self.solver.clause(&[!out, b]);
    self.solver.clause(&[out, !a, !b]);
    out
  }

  fn xor(&mut self, a: Lit, b: Lit) -> Lit {
    let (one, zero) = (self.one, !self.one);
    match (a, b) {
      _ if a == b => return zero,
      _ if a == !b => return one,
      _ if a == zero => return b,
      _ if a == one => return !b,
      _ if b == zero => return a,
      _ if b == one => return !a,
      _ => {}
    }
    let out = self.open();
    self.solver.clause(&[!out, a, b]);
    self.solver.clause(&[!out, !a, !b]);
    self.solver.clause(&[out, !a, b]);
    self.solver.clause(&[out, a, !b]);
    out
  }
}

impl Default for Clauses {
  fn default() -> Self {
    Clauses::new()
  }
}

impl Logic for Clauses {
  type Bit = Lit;

  fn constant(&self, value: bool) -> Lit {
    if value {
      self.one
    } else {
      !self.one
    }
  }

  fn gate(&mut self, op: Op, a: Lit, b: Lit) -> Lit {
    match op {
      Op::Not => !a,
      Op::And => self.and(a, b),
      Op::Or => !self.and(!a, !b),
      Op::Xor => self.xor(a, b),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::sat::Verdict;

  const OPS: [Op; 4] = [Op::Not, Op::And, Op::Or, Op::Xor];

  fn function(op: Op, a: bool, b: bool) -> bool {
    match op {
      Op::Not => !a,
      Op::And => a && b,
      Op::Or => a || b,
      Op::Xor => a != b,
    }
  }

  // plan: machine.environments
  #[test]
  fn words_carry_64_cases_apart() {
    let state = |e: usize| (e * 37 % 251) as u8;
    let bits = Words::pack(state);
    for e in 0..Words::ENVIRONMENTS {
      assert_eq!(Words::unpack(&bits, e), state(e), "environment {e}");
      for (bit, word) in bits.iter().enumerate() {
        assert_eq!(word >> e & 1, u64::from(state(e) >> bit & 1), "bit {bit} in environment {e}");
      }
    }
    assert_eq!(Words.fixed_cell(0b101), [!0, 0, !0, 0, 0, 0, 0, 0]);
  }

  // plan: machine.environments
  #[test]
  fn gates_on_words_are_their_functions() {
    // environments 0 to 3 hold the four cases of two bits
    let (a, b) = (0b1100, 0b1010);
    for op in OPS {
      let out = Words.gate(op, a, b);
      for e in 0..4 {
        assert_eq!(out >> e & 1 == 1, function(op, a >> e & 1 == 1, b >> e & 1 == 1), "{op:?}, case {e}");
      }
    }
    assert_eq!((Words.constant(false), Words.constant(true)), (0, !0));
  }

  // plan: machine.clauses
  /// Every gate on every pair of constants, literals and complements: in each assignment of the
  /// open literals the output has the value of its function, and can have no other.
  #[test]
  fn gates_in_clauses_are_their_functions() {
    for op in OPS {
      for pair in 0..36 {
        for case in 0..8 {
          let (x, y, want_other) = (case & 1 == 1, case & 2 == 2, case & 4 == 4);
          let mut c = Clauses::new();
          let (p, q) = (c.open(), c.open());
          let signals = [(c.constant(false), false), (c.constant(true), true), (p, x), (!p, !x), (q, y), (!q, !y)];
          let ((a, a_is), (b, b_is)) = (signals[pair / 6], signals[pair % 6]);
          let out = c.gate(op, a, b);
          let is = function(op, a_is, b_is);
          // x and y as the case has them, and the output as it must be, or as it must not be
          for (lit, value) in [(p, x), (q, y), (out, is != want_other)] {
            c.solver().clause(&[if value { lit } else { !lit }]);
          }
          let expected = if want_other { Verdict::Unsat } else { Verdict::Sat };
          assert_eq!(c.solver().solve(None), expected, "{op:?} on signals {} and {}, x {x}, y {y}", pair / 6, pair % 6);
        }
      }
    }
  }

  // plan: machine.clauses
  /// An open cell takes each state of its rule and no other, for every number of states.
  #[test]
  fn an_open_cell_has_the_states_of_its_rule() {
    for states in 1..=256 {
      let mut c = Clauses::new();
      let bits = c.open_cell(states);
      let mut found = vec![];
      while c.solver().solve(None) == Verdict::Sat {
        let model = c.solver().model();
        let value = |lit: Lit| model[lit.var() as usize] != lit.negated();
        let state = (0..8).fold(0, |s, bit| s | u32::from(value(bits[bit])) << bit);
        found.push(state);
        // another one, if there is another
        let other: Vec<Lit> = bits.iter().map(|&b| if value(b) { !b } else { b }).collect();
        c.solver().reset();
        c.solver().clause(&other);
      }
      found.sort_unstable();
      assert_eq!(found, (0..states).collect::<Vec<_>>(), "a rule of {states} states");
    }
  }

  // plan: machine.ground
  #[test]
  fn constants_and_repeated_literals_cost_nothing() {
    let mut c = Clauses::new();
    let (zero, one, x, y) = (c.constant(false), c.constant(true), c.open(), c.open());
    let (vars, clauses) = (c.solver().vars(), c.solver().clause_count());
    for op in OPS {
      for (a, b) in [(zero, x), (x, zero), (one, x), (x, one), (x, x), (x, !x), (zero, one)] {
        c.gate(op, a, b);
      }
    }
    assert_eq!((c.solver().vars(), c.solver().clause_count()), (vars, clauses));
    c.gate(Op::Xor, x, y);
    assert_eq!((c.solver().vars(), c.solver().clause_count()), (vars + 1, clauses + 4));
  }
}
