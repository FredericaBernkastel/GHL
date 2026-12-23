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
  /// per state, the rows whose centre may hold it, in the table's order: the centre stays where it is
  /// under every symmetry, so no other row holds a cell of that state
  by_centre: Vec<Vec<u32>>,
  /// per row, its bound variables
  bound: Vec<Bound>,
}

/// The row a neighbourhood takes, and how it lies on the row ([`Transitions::taken`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
  pub row: usize,
  /// `at[q]`: the place in the neighbourhood ([`Transitions::order`]) of the cell on the row's
  /// position `q`, for as many as the neighbourhood has cells (the rest 0). A new state
  /// [`Next::Same`]`(p)` is the state of the cell at `at[p]`
  pub at: [u8; 9],
}

/// The bound variables of a row, in the order of their names.
#[derive(Clone, Debug)]
struct Bound {
  /// per position, the bound variable there
  at: Vec<Option<usize>>,
  /// per variable its states, as the file lists them
  values: Vec<Vec<u8>>,
}

/// The state each bound variable of a row holds, where it holds one. (At most five: each is named
/// at two of a row's ten places or more.)
type Held = [Option<u8>; 5];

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
    let rows: Vec<Transition> = t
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
    let bound = t
      .lines
      .iter()
      .zip(&rows)
      .map(|(line, row)| {
        let var = |f: &ca_rule::Field| if let ca_rule::Field::Var(i, _) = f { Some(*i) } else { None };
        let mut vars: Vec<usize> = line[..k].iter().zip(&row.cells).filter(|(_, c)| c.bound).filter_map(|(f, _)| var(f)).collect();
        vars.sort_by(|a, b| t.var_values[*a].0.as_bytes().cmp(t.var_values[*b].0.as_bytes()));
        vars.dedup();
        Bound { at: line[..k].iter().map(|f| vars.iter().position(|v| Some(*v) == var(f))).collect(), values: vars.iter().map(|v| t.var_values[*v].1.clone()).collect() }
      })
      .collect();
    let mut by_centre = vec![Vec::new(); 256];
    for (i, row) in rows.iter().enumerate() {
      for v in row.cells[0].states.iter() {
        by_centre[v as usize].push(i as u32);
      }
    }
    Ok(Transitions { states: t.states as u32, nbhd: t.nbhd, symmetries: t.symmetries, rows, group, by_centre, bound })
  }

  /// A row's positions: the centre, then the neighbours clockwise from north (Golly's order).
  pub fn order(&self) -> &'static [Pos] {
    self.nbhd.table_order()
  }

  /// The row a neighbourhood takes: the first that holds its cells under one of the symmetries,
  /// bound positions holding one state. `cells[i]` is the state of [`Transitions::order`]`[i]`.
  /// `None`: no row holds them, and the cell keeps its state. Tries the rows whose centre may hold
  /// the cell's own state alone (by the table as it was read, not `rows` as changed since).
  pub fn row_of(&self, cells: &[u8]) -> Option<usize> {
    self.by_centre[cells[0] as usize].iter().map(|&i| i as usize).find(|&i| self.lies(i, cells, Held::default()).is_some())
  }

  /// [`Transitions::row_of`], and how the neighbourhood lies on the row. Several arrangements may
  /// fit, and a bound variable that names the new state may hold another state in each: Golly tries
  /// a row's bound variables value by value (as the file lists them, the first by name changing
  /// fastest), and every symmetry for each, and so does this. The new state is thus the rule's.
  pub fn taken(&self, cells: &[u8]) -> Option<Taken> {
    let row = self.row_of(cells)?;
    // (a bound variable holds the state of a cell: the values no cell has are passed over)
    let values: Vec<Vec<u8>> = self.bound[row].values.iter().map(|v| v.iter().copied().filter(|s| cells.contains(s)).collect()).collect();
    let mut turn = vec![0usize; values.len()];
    loop {
      let mut held = Held::default();
      for ((h, v), &i) in held.iter_mut().zip(&values).zip(&turn) {
        *h = Some(v[i]);
      }
      if let Some(perm) = self.lies(row, cells, held) {
        let mut at = [0u8; 9];
        for (j, q) in perm.into_iter().enumerate() {
          at[q] = j as u8;
        }
        return Some(Taken { row, at });
      }
      // (one of them fits: the row holds the cells)
      let next = (0..turn.len()).find(|&i| turn[i] + 1 < values[i].len())?;
      turn[..next].fill(0);
      turn[next] += 1;
    }
  }

  /// The first arrangement under which row `i` holds `cells`, its bound variables holding `held`:
  /// the row's position each cell lies on.
  fn lies(&self, i: usize, cells: &[u8], held: Held) -> Option<Vec<usize>> {
    let k = self.nbhd.cells();
    debug_assert_eq!(cells.len(), k);
    let on = On { row: &self.rows[i], bound: &self.bound[i], cells, held };
    match &self.group {
      Some(g) => g.iter().find(|perm| on.fits(perm)).cloned(),
      None => {
        // every arrangement of the neighbours: a cell is placed on a position at a time, as long
        // as it fits
        let mut perm = vec![usize::MAX; k];
        perm[0] = 0;
        on.arrange(&mut perm, 1, &mut vec![false; k]).then_some(perm)
      }
    }
  }
}

/// A neighbourhood to be laid on a row.
struct On<'a> {
  row: &'a Transition,
  bound: &'a Bound,
  cells: &'a [u8],
  held: Held,
}

impl On<'_> {
  /// Whether the cells placed fit the row, the cell at `j` on the row's position `perm[j]`.
  fn fits(&self, perm: &[usize]) -> bool {
    let mut held = self.held;
    perm.iter().zip(self.cells).filter(|(&q, _)| q != usize::MAX).all(|(&q, &v)| {
      let one = |b: usize| *held[b].get_or_insert(v) == v;
      self.row.cells[q].states.contains(v) && self.bound.at[q].is_none_or(one)
    })
  }

  /// Place the cells from `j` on, on the positions not used.
  fn arrange(&self, perm: &mut [usize], j: usize, used: &mut [bool]) -> bool {
    if !self.fits(perm) {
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
      if self.arrange(perm, j + 1, used) {
        return true;
      }
      perm[j] = usize::MAX;
      used[q] = false;
    }
    false
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// The first row by the rows of the centre's state is the first of all rows, for random
  /// neighbourhoods and for ones made of a row's own states under one of the symmetries: the largest
  /// tables at hand, with and without symmetries, and `permute`.
  #[test]
  fn the_rows_of_the_centre_hold_the_first_match() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../research/ruletablerepository/downloads");
    for (name, rows) in [("Tempesti", 1000), ("Perrier", 600), ("Devore", 400), ("Beehive", 20)] {
      let path = dir.join(format!("{name}.table"));
      let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}; run: git submodule update --init research/ruletablerepository", path.display()));
      let t = Transitions::parse(name, &text).unwrap();
      assert!(t.rows.len() >= rows, "guard: {name}: {} rows", t.rows.len());
      let (mut r, mut took) = (0x9E37_79B9_7F4A_7C15u64, 0);
      let mut below = |n: usize| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        (r % n as u64) as usize
      };
      for i in 0..4_000 {
        let mut cells: Vec<u8> = (0..t.nbhd.cells()).map(|_| below(t.states as usize) as u8).collect();
        if i % 4 != 0 {
          let row = &t.rows[below(t.rows.len())];
          let turned = t.group.as_ref().map(|g| &g[below(g.len())]);
          for (j, c) in cells.iter_mut().enumerate() {
            let states: Vec<u8> = row.cells[turned.map_or(j, |p| p[j])].states.iter().collect();
            *c = states[below(states.len())];
          }
        }
        let all = (0..t.rows.len()).find(|&i| t.lies(i, &cells, Held::default()).is_some());
        assert_eq!(t.row_of(&cells), all, "{name}: {cells:?}");
        if t.group.is_none() {
          // (`permute`: the centre and which neighbours there are decide, not where each lies)
          cells[1..].sort_unstable();
          assert_eq!(t.row_of(&cells), all, "{name}: {cells:?}, sorted");
        }
        took += all.is_some() as usize;
      }
      assert!(took > 1_000, "guard: {name}: {took} of 4,000 took a row");
    }
  }

  /// The arrangement a neighbourhood takes its row in gives the state the rule itself gives it,
  /// where several fit and the first of them would give another: a bound variable whose states the
  /// file lists in an order of their own, and two of them, under rotations and under `permute`.
  #[test]
  fn the_arrangement_taken_gives_the_rules_state() {
    let vars = "var a={2,0,1}\nvar b={0,1,2}\nvar c={1,2,0}\nvar d={0,2,1}\n";
    for (nbhd, symmetries, rows) in [
      ("vonNeumann", "rotate4", "0,a,b,0,0,a\n1,d,c,d,c,c\n2,a,b,c,a,b\n"),
      ("vonNeumann", "rotate4reflect", "0,a,b,0,1,a\n1,d,c,c,b,d\n2,b,a,1,b,a\n"),
      ("vonNeumann", "permute", "0,a,b,0,0,a\n1,d,c,d,c,c\na,b,c,a,1,b\n"),
      ("hexagonal", "rotate6", "0,a,b,0,0,1,b,a\n1,d,c,d,c,d,c,c\n2,a,b,c,a,b,c,b\n"),
    ] {
      let name = format!("{nbhd}, {symmetries}");
      let text = format!("@RULE T\n@TABLE\nn_states:3\nneighborhood:{nbhd}\nsymmetries:{symmetries}\n{vars}{rows}");
      let rule = crate::Rule::from_rule_text(&text, "T", "rule").unwrap();
      let t = rule.transitions().unwrap();
      let (order, fields) = (t.order(), rule.neighbourhood().fields());
      let k = order.len();
      let (mut took, mut other) = (0, 0);
      // every neighbourhood
      for i in 0..3usize.pow(k as u32) {
        let cells: Vec<u8> = (0..k as u32).map(|j| (i / 3usize.pow(j) % 3) as u8).collect();
        let by_fields: Vec<u8> = fields.iter().map(|p| cells[order.iter().position(|q| q == p).unwrap()]).collect();
        let state = |row: usize, at: &dyn Fn(usize) -> usize| match t.rows[row].next {
          Next::State(s) => s,
          Next::Same(p) => cells[at(p)],
        };
        let taken = t.taken(&cells);
        assert_eq!(taken.map(|t| t.row), t.row_of(&cells), "{name}: {cells:?}");
        let Some(Taken { row, at }) = taken else {
          assert_eq!(rule.next(&by_fields), cells[0], "{name}: {cells:?} takes no row");
          continue;
        };
        took += 1;
        assert_eq!(state(row, &|p| at[p] as usize), rule.next(&by_fields), "{name}: {cells:?} on row {row}, {at:?}");
        // each cell once, on a position that takes it, the centre on the centre
        let mut places = at[..k].to_vec();
        places.sort_unstable();
        assert!(at[0] == 0 && places.iter().copied().eq(0..k as u8), "{name}: {at:?}");
        for (q, f) in t.rows[row].cells.iter().enumerate() {
          assert!(f.states.contains(cells[at[q] as usize]));
          let same = |r: &Field| !(f.bound && r.bound && r.var == f.var);
          assert!(t.rows[row].cells.iter().enumerate().all(|(p, r)| same(r) || cells[at[p] as usize] == cells[at[q] as usize]), "{name}: a bound variable holds one state");
        }
        let first = t.lies(row, &cells, Held::default()).unwrap();
        other += (state(row, &|p| first.iter().position(|&q| q == p).unwrap()) != rule.next(&by_fields)) as usize;
      }
      assert!(took > 0 && other > 0, "guard: {name}: {took} took a row, the first arrangement of {other} gives another state");
    }
  }
}
