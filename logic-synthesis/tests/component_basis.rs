//! The machine of a region against GHL, cell by cell, on the component basis: in every experiment of
//! its reference, over its whole length, and on every box of the sheet as it is drawn.

mod basis;

use std::{
  collections::BTreeSet,
  num::NonZeroUsize,
  sync::atomic::{AtomicUsize, Ordering},
  thread,
};

use basis::{cells_of, Basis, Component, Experiment, Run, Start, Window};
use logic_synthesis::{Cell, CellBits, Machine, State, Words};

/// The bits of every cell of a window, from its states in each environment; the last environment
/// stands for those that are not there.
fn pack(states: &[Vec<u8>]) -> Vec<CellBits<u64>> {
  let last = states.len() - 1;
  (0..states[0].len()).map(|place| Words::pack(|e| states[e.min(last)][place])).collect()
}

/// Consecutive generations of a run of GHL, one in each environment of a word: the states that they
/// start from, and those that they lead to.
struct Generations {
  window: Window,
  first: u64,
  now: Vec<CellBits<u64>>,
  next: Vec<CellBits<u64>>,
}

impl Generations {
  /// The next generations of the run, as many as a word holds or as are left up to `end`.
  fn of(run: &mut Run, end: u64) -> Generations {
    let first = run.generation();
    let count = (end - first).min(Words::ENVIRONMENTS as u64);
    let (now, next): (Vec<_>, Vec<_>) = (0..count).map(|_| run.step()).unzip();
    Generations { window: run.window(), first, now: pack(&now), next: pack(&next) }
  }

  /// Asserts that every generation is the machine's: given GHL's states on the region and on its
  /// outer boundary, the machine goes to GHL's next states. Since the machine and GHL start from
  /// one pattern and are edited alike, it follows, generation by generation, that their runs are
  /// the same.
  fn agree_with(&self, machine: &Machine, what: &str) {
    let now = |cell| self.now[self.window.place(cell)];
    let next = machine.step(&mut Words, &machine.state(now), &machine.input(now));
    let expected = machine.state(|cell| self.next[self.window.place(cell)]);
    if next != expected {
      let (cell, e, ours, ghls) = first_difference(machine, &next, &expected);
      panic!("{what}: in generation {} the machine takes {cell:?} to state {ours}, GHL to {ghls}", self.first + e as u64);
    }
  }
}

/// A cell and an environment in which two states differ, with its state in both.
fn first_difference(machine: &Machine, a: &State<u64>, b: &State<u64>) -> (Cell, usize, u8, u8) {
  let states = |s: &State<u64>, e| s.cells().map(|words| Words::unpack(words, e)).collect::<Vec<u8>>();
  (0..Words::ENVIRONMENTS)
    .find_map(|e| {
      let (a, b) = (states(a, e), states(b, e));
      let i = a.iter().zip(&b).position(|(a, b)| a != b)?;
      Some((machine.region().cells()[i], e, a[i], b[i]))
    })
    .expect("two states that differ")
}

/// Does the tasks on as many threads as the machine has cores, the heaviest first.
fn in_parallel<T: Sync>(mut tasks: Vec<T>, weight: impl Fn(&T) -> u64, run: impl Fn(&T) + Sync) {
  tasks.sort_by_key(|t| std::cmp::Reverse(weight(t)));
  let next = AtomicUsize::new(0);
  thread::scope(|scope| {
    for _ in 0..thread::available_parallelism().map_or(1, NonZeroUsize::get) {
      scope.spawn(|| {
        while let Some(task) = tasks.get(next.fetch_add(1, Ordering::Relaxed)) {
          run(task);
        }
      });
    }
  });
}

// plan: machine.sheet
/// Every experiment, over its whole length, on two regions: all that the experiment loads, and the
/// component alone, which the wires about it drive across its boundary.
#[test]
fn every_experiment_runs_as_in_ghl() {
  let basis = Basis::load();
  let runs: Vec<(&Component, &Start, &Experiment)> = basis.components.iter().flat_map(|c| c.starts.iter().flat_map(move |s| s.experiments.iter().map(move |e| (c, s, e)))).collect();
  assert!(runs.len() > 400, "{} experiments", runs.len());
  in_parallel(
    runs,
    |(_, start, experiment)| start.rect.area() * experiment.generations,
    |&(component, start, experiment)| {
      let machines = [("all of it", start.rect), ("the component", component.core.intersect(&start.rect))].map(|(name, rect)| {
        let machine = Machine::new(&basis.rule, cells_of(rect)).expect("a machine of the sheet's rule");
        (format!("{}, {}, {name}", component.id, experiment.name), machine)
      });
      let mut run = Run::of_experiment(&basis, start, experiment);
      while run.generation() < experiment.generations {
        let generations = Generations::of(&mut run, experiment.generations);
        for (name, machine) in &machines {
          generations.agree_with(machine, name);
        }
      }
    },
  );
}

// plan: machine.sheet
/// Every box as it is drawn, frame, captions and demonstrations included, in a run of the whole
/// sheet.
#[test]
fn every_box_runs_as_in_ghl() {
  let basis = Basis::load();
  assert_eq!(basis.boxes.len(), 24);
  let machines: Vec<Machine> = basis.boxes.iter().map(|b| Machine::new(&basis.rule, cells_of(b.rect)).expect("a machine of the sheet's rule")).collect();
  let mut run = Run::of_sheet(&basis);
  while run.generation() < 256 {
    let generations = Generations::of(&mut run, 256);
    for (framed, machine) in basis.boxes.iter().zip(&machines) {
      generations.agree_with(machine, &framed.name);
    }
  }
}

// plan: machine.environments
/// The experiments that begin with one pattern are environments of one machine, and it runs in all
/// of them at once: the region is what they load without the cells that they drive, which are on
/// its outer boundary, and nothing but the first state and the boundary is taken from GHL.
#[test]
fn one_machine_runs_in_all_environments_at_once() {
  const GENERATIONS: u64 = 128;
  let basis = Basis::load();
  let starts: Vec<(&Component, &Start)> = basis.components.iter().flat_map(|c| c.starts.iter().map(move |s| (c, s))).collect();
  in_parallel(
    starts,
    |(_, start)| start.rect.area(),
    |&(component, start)| {
      let lanes = &start.experiments;
      assert!((1..=Words::ENVIRONMENTS).contains(&lanes.len()), "{} experiments of one start", lanes.len());
      let driven: BTreeSet<Cell> = lanes.iter().flat_map(|e| e.edits.values().flatten().map(|&(cell, _)| cell)).collect();
      let machine = Machine::new(&basis.rule, cells_of(start.rect).filter(|cell| !driven.contains(cell))).expect("a machine of the sheet's rule");
      let mut runs: Vec<Run> = lanes.iter().map(|e| Run::of_experiment(&basis, start, e)).collect();
      let window = runs[0].window();
      let first = pack(&runs.iter().map(|r| r.states().to_vec()).collect::<Vec<_>>());
      let mut state = machine.state(|cell| first[window.place(cell)]);
      for generation in 0..GENERATIONS {
        let (now, next): (Vec<_>, Vec<_>) = runs.iter_mut().map(Run::step).unzip();
        let (now, next) = (pack(&now), pack(&next));
        state = machine.step(&mut Words, &state, &machine.input(|cell| now[window.place(cell)]));
        let expected = machine.state(|cell| next[window.place(cell)]);
        if state != expected {
          let (cell, e, ours, ghls) = first_difference(&machine, &state, &expected);
          panic!("{}, {}: in generation {generation} the machine takes {cell:?} to state {ours}, GHL to {ghls}", component.id, lanes[e].name);
        }
      }
    },
  );
}
