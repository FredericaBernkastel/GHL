//! A rule's table as its file wrote it: a row a transition, with the states each cell of the
//! neighbourhood may have, before its bound variables and symmetries stand for the transitions they
//! make ([`super::Rule::transitions`]). What a front end shows of a rule table, and which row a
//! cell's neighbourhood takes.

use super::{Neighbourhood, Pos};
pub use ca_rule::StateSet;

/// The rows of a rule's table.
#[derive(Clone, Debug)]
pub struct Transitions {
  pub states: u32,
  pub nbhd: Neighbourhood,
  /// as the file names them (`none`, `rotate4`, `permute`, ...)
  pub symmetries: String,
  pub rows: Vec<Transition>,
  /// the symmetries as permutations of a row's positions (`None`: every arrangement of the
  /// neighbours, `permute`)
  group: Option<Vec<Vec<usize>>>,
}

/// One row: per position of the table's order ([`Transitions::order`]), the states it may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transition {
  pub cells: Vec<Field>,
  pub next: Next,
}

/// A position of a row: the states it may hold, and the variable the file names there. A variable
/// named at two places of a row or more (its new state included) is bound: they hold one state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
  pub states: StateSet,
  pub var: Option<String>,
  pub bound: bool,
}

/// A row's new state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
  State(u8),
  /// the state of the row's position `p`, where the row's bound variable is
  Same(usize),
}

impl Transitions {
  /// The rows of the `@TABLE` in `text` (a `.rule` file's text, or a bare `.table`).
  pub(crate) fn parse(name: &str, text: &str) -> Result<Transitions, String> {
    let t = ca_rule::Table::parse(name, text)?;
    let k = t.nbhd.cells();
    let group = if t.symmetries == "permute" { None } else { Some(super::table::symmetry_group(t.nbhd, &t.symmetries)?) };
    let rows = t
      .lines
      .iter()
      .map(|line| {
        let count = |i: usize| line.iter().filter(|g| matches!(g, ca_rule::Field::Var(j, _) if *j == i)).count();
        let cells = line[..k]
          .iter()
          .map(|f| match f {
            ca_rule::Field::State(v) => Field { states: StateSet::single(*v), var: None, bound: false },
            ca_rule::Field::Var(i, s) => Field { states: *s, var: Some(t.var_values[*i].0.clone()), bound: count(*i) > 1 },
          })
          .collect();
        let next = match &line[k] {
          ca_rule::Field::State(v) => Next::State(*v),
          ca_rule::Field::Var(i, s) => match line[..k].iter().position(|g| matches!(g, ca_rule::Field::Var(j, _) if j == i)) {
            Some(p) => Next::Same(p),
            // (a variable of one state is that state)
            None => Next::State(s.iter().next().unwrap_or(0)),
          },
        };
        Transition { cells, next }
      })
      .collect();
    Ok(Transitions { states: t.states as u32, nbhd: t.nbhd, symmetries: t.symmetries, rows, group })
  }

  /// A row's positions: the centre, then the neighbours clockwise from north (Golly's order).
  pub fn order(&self) -> &'static [Pos] {
    self.nbhd.table_order()
  }

  /// The row a neighbourhood takes: the first that holds its cells under one of the symmetries,
  /// bound positions holding one state. `cells[i]` is the state of [`Transitions::order`]`[i]`.
  /// `None`: no row holds them, and the cell keeps its state.
  pub fn row_of(&self, cells: &[u8]) -> Option<usize> {
    self.rows.iter().position(|r| self.matches(r, cells))
  }

  fn matches(&self, row: &Transition, cells: &[u8]) -> bool {
    let k = self.nbhd.cells();
    debug_assert_eq!(cells.len(), k);
    match &self.group {
      Some(g) => g.iter().any(|perm| fits(row, cells, perm)),
      None => {
        // every arrangement of the neighbours: a cell is placed on a position at a time, as long
        // as it fits
        let mut perm = vec![usize::MAX; k];
        perm[0] = 0;
        arrange(row, cells, &mut perm, 1, &mut vec![false; k])
      }
    }
  }
}

/// Whether `cells` fit `row` with the cell at `j` on the row's position `perm[j]`.
fn fits(row: &Transition, cells: &[u8], perm: &[usize]) -> bool {
  let mut seen: Vec<(&str, u8)> = Vec::new();
  for (j, &q) in perm.iter().enumerate() {
    if q == usize::MAX {
      continue;
    }
    let (f, v) = (&row.cells[q], cells[j]);
    if !f.states.contains(v) {
      return false;
    }
    if let (true, Some(name)) = (f.bound, f.var.as_deref()) {
      match seen.iter().find(|s| s.0 == name) {
        Some(s) if s.1 != v => return false,
        Some(_) => {}
        None => seen.push((name, v)),
      }
    }
  }
  true
}

fn arrange(row: &Transition, cells: &[u8], perm: &mut [usize], j: usize, used: &mut [bool]) -> bool {
  if !fits(row, cells, perm) {
    return false;
  }
  if j == perm.len() {
    return true;
  }
  for q in 1..perm.len() {
    if used[q] {
      continue;
    }
    used[q] = true;
    perm[j] = q;
    if arrange(row, cells, perm, j + 1, used) {
      return true;
    }
    perm[j] = usize::MAX;
    used[q] = false;
  }
  false
}
