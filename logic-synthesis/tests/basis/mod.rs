//! The component basis as test data: the sheet `component-basis.rle` of the Hutton32b computer, its
//! framed boxes and its components, and the experiments of the components' reference.
//!
//! The sheet is read from its submodule; the rest is `data/component-basis.txt`, which
//! `research/tools/basis_experiments.py` writes and whose head says what its lines mean.

#[path = "../../../ghl/tests/support/sources.rs"]
mod sources;

use std::{collections::BTreeMap, fs, path::Path, str::FromStr};

use ghl::{io, Config, Grid, Pattern, Rect, Regime, Rule, Universe};
use logic_synthesis::Cell;

pub struct Basis {
  pub rule: Rule,
  pub sheet: Grid,
  pub boxes: Vec<Framed>,
  pub components: Vec<Component>,
}

/// A framed box of the sheet.
pub struct Framed {
  pub name: String,
  pub rect: Rect,
}

pub struct Component {
  pub id: String,
  /// the component without the wires that demonstrate it
  pub core: Rect,
  pub starts: Vec<Start>,
}

/// A pattern that experiments begin with: a rectangle of the sheet, some of its cells set anew.
pub struct Start {
  pub rect: Rect,
  pub set: Vec<(Cell, u8)>,
  pub experiments: Vec<Experiment>,
}

pub struct Experiment {
  pub name: String,
  pub generations: u64,
  /// the cells that are set when the pattern stands at a generation, with their states
  pub edits: BTreeMap<u64, Vec<(Cell, u8)>>,
}

impl Basis {
  pub fn load() -> Basis {
    let sheet = sources::pattern("hutton32-computer/component-basis.rle");
    let (sheet, rule) = io::read_rle(&io::read_text(sheet).expect("the sheet")).expect("the sheet");
    let mut basis = Basis { rule: Rule::named(&rule).expect("the sheet's rule"), sheet, boxes: Vec::new(), components: Vec::new() };
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/component-basis.txt");
    for line in fs::read_to_string(data).expect("the experiments").lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
      let (word, rest) = line.split_once(' ').expect("a word and what it is about");
      match word {
        "sheet" => {
          let live = basis.sheet.cells.iter().filter(|&&s| s != 0).count();
          assert_eq!(rest, format!("{} {} {live}", basis.sheet.w, basis.sheet.h), "not the sheet of these experiments: write them anew");
        }
        "box" => {
          let (rect, name) = rectangle(rest);
          basis.boxes.push(Framed { name: name.to_string(), rect });
        }
        "component" => {
          let (core, id) = rectangle(rest);
          basis.components.push(Component { id: id.to_string(), core, starts: Vec::new() });
        }
        "start" => {
          let (rect, set) = rectangle(rest);
          let set = numbers::<i64>(set).as_chunks().0.iter().map(|&[x, y, s]| ((x, y), state(s))).collect();
          basis.component().starts.push(Start { rect, set, experiments: Vec::new() });
        }
        "experiment" => {
          let (generations, name) = rest.split_once(' ').expect("a length and a name");
          let generations = generations.parse().expect("a number of generations");
          basis.component().starts.last_mut().expect("a start").experiments.push(Experiment { name: name.to_string(), generations, edits: BTreeMap::new() });
        }
        "drive" => {
          let experiment = basis.component().starts.last_mut().expect("a start").experiments.last_mut().expect("an experiment");
          let numbers = numbers::<i64>(rest);
          let edit = ((numbers[0], numbers[1]), state(numbers[2]));
          let mut generation = 0;
          for &gap in &numbers[3..] {
            generation += u64::try_from(gap).expect("generations that ascend");
            experiment.edits.entry(generation).or_default().push(edit);
          }
        }
        _ => panic!("not known here: {line}"),
      }
    }
    basis
  }

  fn component(&mut self) -> &mut Component {
    self.components.last_mut().expect("a component before what belongs to it")
  }

  /// The state of a cell of the sheet, ground outside it.
  pub fn on_sheet(&self, (x, y): Cell) -> u8 {
    let place = |a: i64, size: usize| usize::try_from(a).ok().filter(|&a| a < size);
    match (place(x, self.sheet.w), place(y, self.sheet.h)) {
      (Some(x), Some(y)) => self.sheet.cells[y * self.sheet.w + x],
      _ => 0,
    }
  }
}

impl Start {
  /// The pattern, as a grid whose first cell is that of the rectangle.
  fn pattern(&self, basis: &Basis) -> Grid {
    let (w, h) = (self.rect.w as usize, self.rect.h as usize);
    let mut cells: Vec<u8> = cells_of(self.rect).map(|c| basis.on_sheet(c)).collect();
    for &((x, y), state) in &self.set {
      cells[(y - self.rect.y) as usize * w + (x - self.rect.x) as usize] = state;
    }
    Grid { w, h, cells }
  }
}

/// The cells of a rectangle, row by row.
pub fn cells_of(rect: Rect) -> impl Iterator<Item = Cell> {
  (rect.y..rect.y1()).flat_map(move |y| (rect.x..rect.x1()).map(move |x| (x, y)))
}

/// The cells of a universe that are looked at: a rectangle, its states row by row.
#[derive(Clone, Copy)]
pub struct Window(Rect);

impl Window {
  /// A rectangle with the outer boundary of every region in it.
  fn around(rect: Rect) -> Window {
    Window(Rect::new(rect.x - 1, rect.y - 1, rect.w + 2, rect.h + 2))
  }

  /// The place of a cell among the states.
  pub fn place(self, (x, y): Cell) -> usize {
    let rect = self.0;
    assert!(rect.contains(x, y), "({x}, {y}) is outside the window {rect:?}");
    (y - rect.y) as usize * rect.w as usize + (x - rect.x) as usize
  }
}

/// A run of GHL's universe, seen through a window: the reference that a machine is held against.
pub struct Run<'a> {
  universe: Universe,
  window: Window,
  edits: &'a BTreeMap<u64, Vec<(Cell, u8)>>,
  generation: u64,
  /// the states in the window as the last step left them
  last: Vec<u8>,
}

static NO_EDITS: BTreeMap<u64, Vec<(Cell, u8)>> = BTreeMap::new();

impl<'a> Run<'a> {
  /// The whole sheet, left to itself.
  pub fn of_sheet(basis: &Basis) -> Run<'static> {
    let all = Rect::new(0, 0, basis.sheet.w as u64, basis.sheet.h as u64);
    Run::new(basis, basis.sheet.clone(), all, &NO_EDITS)
  }

  /// An experiment on the pattern it begins with, alone on the plane.
  pub fn of_experiment(basis: &Basis, start: &Start, experiment: &'a Experiment) -> Run<'a> {
    Run::new(basis, start.pattern(basis), start.rect, &experiment.edits)
  }

  /// The pattern of the cells of `rect`, alone on the plane.
  fn new(basis: &Basis, pattern: Grid, rect: Rect, edits: &'a BTreeMap<u64, Vec<(Cell, u8)>>) -> Run<'a> {
    let config = Config { regime: Some(Regime::PlainCells), detect_cycles: false, ..Config::cpu() };
    let mut universe = Universe::new(basis.rule.clone(), config).expect("a universe of the sheet's rule");
    universe.load(&Pattern::Cells(pattern), (rect.x, rect.y)).expect("a pattern of the sheet");
    let window = Window::around(rect);
    let mut last = vec![0; window.0.area() as usize];
    universe.read_region(window.0, &mut last);
    Run { universe, window, edits, generation: 0, last }
  }

  pub fn window(&self) -> Window {
    self.window
  }

  pub fn generation(&self) -> u64 {
    self.generation
  }

  /// The states of the window, as the last step left them.
  pub fn states(&self) -> &[u8] {
    &self.last
  }

  /// One generation: the states that it starts from, with the edits of the experiment made, and
  /// those that it leads to. Both hold the states of the window, row by row.
  pub fn step(&mut self) -> (Vec<u8>, Vec<u8>) {
    let mut now = self.last.clone();
    if let Some(edits) = self.edits.get(&self.generation) {
      self.universe.set_cells(edits);
      self.universe.read_region(self.window.0, &mut now);
    }
    assert_eq!(self.universe.step(1).generations, 1, "GHL ran the generation");
    self.universe.read_region(self.window.0, &mut self.last);
    self.generation += 1;
    (now, self.last.clone())
  }
}

/// A rectangle by its corners, both of which belong to it, and the rest of the line.
fn rectangle(text: &str) -> (Rect, &str) {
  let mut parts = text.splitn(5, ' ');
  let mut corner = || parts.next().expect("four corners").parse::<i64>().expect("a coordinate");
  let (x0, y0, x1, y1) = (corner(), corner(), corner(), corner());
  (Rect::from_corners(x0, y0, x1 + 1, y1 + 1), parts.next().unwrap_or(""))
}

fn numbers<T: FromStr>(text: &str) -> Vec<T> {
  text.split_whitespace().map(|n| n.parse().unwrap_or_else(|_| panic!("not a number: {n}"))).collect()
}

fn state(number: i64) -> u8 {
  u8::try_from(number).expect("a state")
}
