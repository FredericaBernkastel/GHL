//! The machine of a region: what one generation does to its cells, from the netlist of the rule
//! (`README.md`, Section III-B).

use std::{array, fmt};

use ca_rule::{Op, Signal};
use ghl::Rule;

use crate::logic::{CellBits, Logic};
use crate::region::{beside, Cell, Place, Region};

/// The finite-state machine `ℳ(D, p)` of a region `D` under a rule, for every pattern `p` on `D`.
///
/// Its state is the states of the cells of `D`. In a generation its input is what the rest of the
/// plane shows on the outer boundary `∂⁺D`, and its output is its state on the inner boundary `∂⁻D`.
/// [`Machine::step`] is its transition function, a copy of the rule's netlist for every cell of `D`.
///
/// The pattern `p` is the state in generation 0. It is not kept here: every step is given the state
/// it starts from, so one machine serves all patterns on the region.
#[derive(Clone, Debug)]
pub struct Machine {
  region: Region,
  states: u32,
  /// bits of a state
  width: usize,
  /// inputs of the rule's netlist
  inputs: usize,
  /// for every cell of `D` in turn, what each input of its copy of the netlist is tied to
  wires: Vec<Wire>,
  gates: Vec<Gate>,
  /// the slot of each bit of a cell's next state
  outputs: Vec<usize>,
}

/// A bit that a copy of the netlist reads, by its place in the bits of the state or of the input.
#[derive(Clone, Copy, Debug)]
enum Wire {
  State(usize),
  Input(usize),
}

/// A gate of the netlist, its inputs by their slots. The slots hold the signals of a copy of the
/// netlist: the constants 0 and 1, then its inputs, then the outputs of its gates.
#[derive(Clone, Copy, Debug)]
struct Gate {
  op: Op,
  a: usize,
  b: usize,
}

/// Cells whose copies of the netlist are walked side by side. A gate is then decoded once for all
/// of them and its words are computed together; more would leave the processor's nearest cache.
const ABREAST: usize = 8;

/// A state of a [`Machine`]: the states of the cells of its region, bit by bit, in the values of a
/// [`Logic`]. Made by [`Machine::state`] and [`Machine::step`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct State<T> {
  /// the bits of the first cell, bit 0 first, then those of the next, in reading order
  bits: Vec<T>,
  /// bits a cell
  width: usize,
}

impl<T> State<T> {
  /// The bits of every cell of the region, in reading order: for each as many as the rule uses, bit
  /// 0 first.
  pub fn cells(&self) -> impl ExactSizeIterator<Item = &[T]> {
    self.bits.chunks_exact(self.width)
  }
}

/// An input of a [`Machine`]: what the plane shows on the outer boundary of its region in one
/// generation, bit by bit. Made by [`Machine::input`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Input<T> {
  bits: Vec<T>,
}

impl Machine {
  /// The machine of the region of these cells.
  ///
  /// # Errors
  ///
  /// If the rule is there without a netlist, or if it is two rules in turn.
  ///
  /// # Panics
  ///
  /// As [`Region::new`], and if a netlist was attached to the rule that is not of its neighbourhood.
  pub fn new(rule: &Rule, cells: impl IntoIterator<Item = Cell>) -> Result<Machine, MachineError> {
    if rule.alternates() {
      return Err(MachineError::Alternates { rule: rule.name().to_string() });
    }
    let Some(network) = rule.network() else {
      return Err(MachineError::NoNetlist { rule: rule.name().to_string() });
    };
    let netlist = network.netlist();
    let region = Region::new(rule.neighbourhood(), cells);
    let (width, inputs) = (netlist.bits() as usize, netlist.inputs().len());
    let mut wires = Vec::with_capacity(region.cells().len() * inputs);
    for &cell in region.cells() {
      for &(position, bit) in netlist.inputs() {
        wires.push(match region.place(beside(cell, position.offset())) {
          Some(Place::Inside(i)) => Wire::State(i * width + bit as usize),
          Some(Place::Outside(i)) => Wire::Input(i * width + bit as usize),
          None => panic!("the netlist of {} reads the cell {}, which is not in the rule's neighbourhood", rule.name(), position.name()),
        });
      }
    }
    let slot = |signal| match signal {
      Signal::Zero => 0,
      Signal::One => 1,
      Signal::Input(i) => 2 + usize::from(i),
      Signal::Gate(g) => 2 + inputs + g as usize,
    };
    let gates = netlist.gates().iter().map(|g| Gate { op: g.op, a: slot(g.a), b: slot(g.b) }).collect();
    let outputs = netlist.outputs().iter().map(|&o| slot(o)).collect();
    Ok(Machine { region, states: rule.states(), width, inputs, wires, gates, outputs })
  }

  pub fn region(&self) -> &Region {
    &self.region
  }

  /// The number of states of a cell.
  pub fn states(&self) -> u32 {
    self.states
  }

  /// The state in which every cell `c` of the region has the bits `bits(c)`.
  pub fn state<T>(&self, bits: impl FnMut(Cell) -> CellBits<T>) -> State<T> {
    State { bits: self.bits_of(self.region.cells(), bits), width: self.width }
  }

  /// The input in which every cell `c` of the outer boundary has the bits `bits(c)`.
  pub fn input<T>(&self, bits: impl FnMut(Cell) -> CellBits<T>) -> Input<T> {
    Input { bits: self.bits_of(self.region.outer_boundary(), bits) }
  }

  fn bits_of<T>(&self, cells: &[Cell], mut bits: impl FnMut(Cell) -> CellBits<T>) -> Vec<T> {
    let mut all = Vec::with_capacity(cells.len() * self.width);
    for &cell in cells {
      all.extend(bits(cell).into_iter().take(self.width));
    }
    all
  }

  /// The state one generation later: the transition function of the machine.
  ///
  /// This is the one walk over the netlist, for every cell of the region. With
  /// [`Words`](crate::Words) it steps 64 environments at once; with [`Clauses`](crate::Clauses) it
  /// adds the formula of the generation to a solver and returns the literals of the next state. In
  /// both, the state and the input may hold constants and open values in any mixture.
  ///
  /// # Panics
  ///
  /// If the state or the input is of a machine with another number of cells.
  pub fn step<L: Logic>(&self, logic: &mut L, state: &State<L::Bit>, input: &Input<L::Bit>) -> State<L::Bit> {
    assert_eq!(state.bits.len(), self.region.cells().len() * self.width, "bits in a state of this region");
    assert_eq!(input.bits.len(), self.region.outer_boundary().len() * self.width, "bits in an input of this region");
    let (zero, one) = (logic.constant(false), logic.constant(true));
    let mut slots = vec![[zero; ABREAST]; 2 + self.inputs + self.gates.len()];
    slots[1] = [one; ABREAST];
    let mut next = vec![zero; state.bits.len()];
    for (block, next) in next.chunks_mut(ABREAST * self.width).enumerate() {
      let cells = next.len() / self.width;
      for k in 0..cells {
        let wires = &self.wires[(block * ABREAST + k) * self.inputs..][..self.inputs];
        for (slot, wire) in slots[2..].iter_mut().zip(wires) {
          slot[k] = match *wire {
            Wire::State(bit) => state.bits[bit],
            Wire::Input(bit) => input.bits[bit],
          };
        }
      }
      // the last cells may be fewer: beside them the netlist is walked on ground
      for slot in &mut slots[2..2 + self.inputs] {
        slot[cells..].fill(zero);
      }
      for (i, gate) in self.gates.iter().enumerate() {
        let (a, b) = (slots[gate.a], slots[gate.b]);
        slots[2 + self.inputs + i] = array::from_fn(|k| logic.gate(gate.op, a[k], b[k]));
      }
      for (k, cell) in next.chunks_exact_mut(self.width).enumerate() {
        for (bit, &slot) in cell.iter_mut().zip(&self.outputs) {
          *bit = slots[slot][k];
        }
      }
    }
    State { bits: next, width: self.width }
  }

  /// The output in a state: the bits of every cell of the inner boundary, in reading order.
  ///
  /// # Panics
  ///
  /// If the state is of a machine with another number of cells.
  pub fn output<'a, T>(&'a self, state: &'a State<T>) -> impl Iterator<Item = (Cell, &'a [T])> {
    assert_eq!(state.cells().len(), self.region.cells().len(), "cells in a state of this region");
    // both in reading order: one pass over the region finds the cells of its boundary
    let mut boundary = self.region.inner_boundary().iter().peekable();
    self.region.cells().iter().zip(state.cells()).filter_map(move |(&cell, bits)| boundary.next_if_eq(&&cell).map(|_| (cell, bits)))
  }
}

/// Why a rule gives no [`Machine`].
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum MachineError {
  /// The rule is a table or a tree alone. `ruletable2netlist` makes a netlist of a table, and
  /// [`Rule::with_network`] attaches it.
  NoNetlist { rule: String },
  /// The rule is two local functions, for even and for odd generations: how GHL runs a Life-like
  /// rule in which an empty neighbourhood gives birth and a full one does not survive. A rule of
  /// Section III-A has one, and it leaves the ground at ground.
  Alternates { rule: String },
}

impl fmt::Display for MachineError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      MachineError::NoNetlist { rule } => write!(f, "the rule {rule} has no netlist"),
      MachineError::Alternates { rule } => write!(f, "the rule {rule} alternates between two local functions"),
    }
  }
}

impl std::error::Error for MachineError {}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::logic::{Clauses, Words};
  use crate::sat::{Lit, Verdict};

  /// One of each kind: the von Neumann family (with 32 and 29 states), and two states on the Moore,
  /// the hexagonal and the von Neumann neighbourhood.
  const RULES: [&str; 6] = ["Hutton32b", "Nobili32", "JvN29", "B3/S23", "B2/S34H", "B13/S13V"];

  struct Random(u64);

  impl Random {
    fn below(&mut self, n: u32) -> u32 {
      // xorshift64*
      self.0 ^= self.0 >> 12;
      self.0 ^= self.0 << 25;
      self.0 ^= self.0 >> 27;
      (((self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) * u64::from(n)) >> 32) as u32
    }
  }

  /// The states of the cells of a square in 64 environments.
  type States = Vec<(Cell, [u8; 64])>;

  /// A region of scattered cells with holes, and a random state for each of its cells and of those
  /// about it in each environment.
  fn scattered(rule: &Rule, random: &mut Random) -> (Machine, States) {
    let square = |a: i64, b: i64| (a..b).flat_map(move |y| (a..b).map(move |x| (x, y)));
    let cells: Vec<Cell> = square(0, 5).filter(|_| random.below(4) > 0).collect();
    let states = square(-1, 6).map(|cell| (cell, array::from_fn(|_| random.below(rule.states()) as u8))).collect();
    (Machine::new(rule, cells).unwrap(), states)
  }

  fn of(states: &States, cell: Cell) -> [u8; 64] {
    states.iter().find(|(c, _)| *c == cell).expect("a cell of the square").1
  }

  // plan: machine.step
  /// The machine's step on words against the rule's own table, in 64 environments.
  #[test]
  fn a_generation_is_the_rule_on_every_cell() {
    let mut random = Random(1);
    for name in RULES {
      let rule = Rule::named(name).unwrap();
      for _ in 0..20 {
        let (machine, states) = scattered(&rule, &mut random);
        let bits = |cell| Words::pack(|e| of(&states, cell)[e]);
        let next = machine.step(&mut Words, &machine.state(bits), &machine.input(bits));
        for (&cell, bits) in machine.region().cells().iter().zip(next.cells()) {
          for e in 0..Words::ENVIRONMENTS {
            let read: Vec<u8> = rule.neighbourhood().fields().iter().map(|p| of(&states, beside(cell, p.offset()))[e]).collect();
            assert_eq!(Words::unpack(bits, e), rule.next(&read), "{name}: {cell:?} from {read:?}");
          }
        }
      }
    }
  }

  // plan: machine.clauses
  /// The formula of two generations against the same on words. In the formula the first state is
  /// given and the inputs are open, so its assignments are the environments: with the inputs of an
  /// environment it has the last state that the words have, and with these inputs no other.
  #[test]
  fn the_formula_has_the_runs_of_the_words() {
    let mut random = Random(2);
    for name in RULES {
      let rule = Rule::named(name).unwrap();
      let (machine, first) = scattered(&rule, &mut random);
      let (_, second) = scattered(&rule, &mut random);
      let words = |states: &States, cell| Words::pack(|e| of(states, cell)[e]);
      let start = |cell| of(&first, cell)[0];
      let middle = machine.step(&mut Words, &machine.state(|c| Words.fixed_cell(start(c))), &machine.input(|c| words(&first, c)));
      let last = machine.step(&mut Words, &middle, &machine.input(|c| words(&second, c)));
      for e in 0..4 {
        for other in [false, true] {
          let mut c = Clauses::new();
          let mut state = machine.state(|cell| c.fixed_cell(start(cell)));
          for states in [&first, &second] {
            let input = machine.input(|cell| {
              let bits = c.open_cell(machine.states());
              let is = c.fixed_cell(of(states, cell)[e]);
              for (bit, is) in bits.into_iter().zip(is) {
                // the open bit is that of the environment
                let differs = c.gate(Op::Xor, bit, is);
                c.solver().clause(&[!differs]);
              }
              bits
            });
            state = machine.step(&mut c, &state, &input);
          }
          // the literals that have the value of the words in this environment
          let mut agree: Vec<Lit> = Vec::new();
          for (lits, words) in state.cells().zip(last.cells()) {
            agree.extend(lits.iter().zip(words).map(|(&lit, word)| if word >> e & 1 == 1 { lit } else { !lit }));
          }
          if other {
            let differ: Vec<Lit> = agree.iter().map(|&lit| !lit).collect();
            c.solver().clause(&differ);
          } else {
            for lit in agree {
              c.solver().clause(&[lit]);
            }
          }
          let expected = if other { Verdict::Unsat } else { Verdict::Sat };
          assert_eq!(c.solver().solve(None), expected, "{name}, environment {e}, another state: {other}");
        }
      }
    }
  }

  // plan: machine.ground
  #[test]
  fn ground_adds_nothing_to_a_formula() {
    for name in RULES {
      let machine = Machine::new(&Rule::named(name).unwrap(), (0..100).map(|i| (i % 10, i / 10))).unwrap();
      let mut c = Clauses::new();
      let ground = c.fixed_cell(0);
      let (vars, clauses) = (c.solver().vars(), c.solver().clause_count());
      let state = machine.state(|_| ground);
      let next = machine.step(&mut c, &state, &machine.input(|_| ground));
      assert!(next == state, "{name}: ground stays ground");
      assert_eq!((c.solver().vars(), c.solver().clause_count()), (vars, clauses), "{name}");
    }
  }

  // plan: machine.output
  #[test]
  fn the_output_is_the_state_on_the_inner_boundary() {
    let machine = Machine::new(&Rule::named("Hutton32b").unwrap(), (0..20).map(|i| (i % 5, i / 5))).unwrap();
    let state = machine.state(|(x, y)| Words.fixed_cell((x + 5 * y) as u8));
    let output: Vec<(Cell, u8)> = machine.output(&state).map(|(cell, bits)| (cell, Words::unpack(bits, 63))).collect();
    assert_eq!(output.iter().map(|&(cell, _)| cell).collect::<Vec<_>>(), machine.region().inner_boundary());
    assert_eq!(output.len(), 14);
    assert!(output.iter().all(|&((x, y), state)| i64::from(state) == x + 5 * y));
  }

  // plan: machine.refusals
  #[test]
  fn only_a_rule_with_one_netlist_has_machines() {
    let rule = "@RULE Rule90\n@TABLE\nn_states:2\nneighborhood:oneDimensional\nsymmetries:none\n0,1,0,1\n0,0,1,1\n1,1,0,1\n1,0,1,1\n1,0,0,0\n1,1,1,0\n";
    let table = Rule::from_rule_text(rule, "", "rule").unwrap();
    assert_eq!(Machine::new(&table, [(0, 0)]).unwrap_err(), MachineError::NoNetlist { rule: "Rule90".into() });
    let flashing = Rule::named("B0/S23").unwrap();
    assert_eq!(Machine::new(&flashing, [(0, 0)]).unwrap_err(), MachineError::Alternates { rule: "B0/S23".into() });
  }

  // plan: machine.refusals
  #[test]
  #[should_panic(expected = "bits in a state of this region")]
  fn a_state_of_another_region_is_refused() {
    let rule = Rule::named("B3/S23").unwrap();
    let (one, two) = (Machine::new(&rule, [(0, 0)]).unwrap(), Machine::new(&rule, [(0, 0), (1, 0)]).unwrap());
    let ground = |_| Words.fixed_cell(0);
    one.step(&mut Words, &two.state(ground), &one.input(ground));
  }
}
