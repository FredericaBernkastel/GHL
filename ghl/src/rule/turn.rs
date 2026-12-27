//! What a turn or a mirror of a pattern does to its states ([`Rule::turned`]).
//!
//! In many rules a state has a direction: a transmission state of Hutton32 that points east has to
//! point south when the pattern is turned by a quarter. For a turn `T` of the plane this module looks
//! for the relabelling `t` of the states with
//!
//! ```text
//! next(t c, t x turned by T) = t next(c, x)
//! ```
//!
//! for every neighbourhood `x` of a cell in state `c`: the pattern turned and relabelled then runs as
//! the pattern itself does, turned. A rule may keep to that for most of its centre states and not for
//! all: a sensitised state of Hutton32 becomes the arrow its signals spell, whichever way the
//! pattern lies. Those states are named ([`Turned::apart`]).
//!
//! What is claimed is checked on every neighbourhood there is: in the table where the rule has
//! one, and between two decision diagrams where it is a rule tree.

use std::sync::{Arc, OnceLock};

use rustc_hash::FxHashMap;

use super::{Neighbourhood, Pos, Rule, RuleTree};

/// A turn of a pattern by quarters, or its mirror image, as seen on screen (`y` grows downward).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Turn {
  /// a quarter clockwise: what pointed up points right
  Right,
  /// a quarter the other way
  Left,
  Half,
  /// left and right change places
  MirrorX,
  /// top and bottom change places
  MirrorY,
}

impl Turn {
  pub const ALL: [Turn; 5] = [Turn::Right, Turn::Left, Turn::Half, Turn::MirrorX, Turn::MirrorY];

  /// Where the cell at `(x, y)` from the middle goes.
  pub fn apply(self, (x, y): (i64, i64)) -> (i64, i64) {
    match self {
      Turn::Right => (-y, x),
      Turn::Left => (y, -x),
      Turn::Half => (-x, -y),
      Turn::MirrorX => (-x, y),
      Turn::MirrorY => (x, -y),
    }
  }

  /// Done so many times, it leaves everything where it was.
  fn order(self) -> usize {
    match self {
      Turn::Right | Turn::Left => 4,
      _ => 2,
    }
  }

  fn text(self) -> &'static str {
    match self {
      Turn::Right | Turn::Left => "a quarter turn",
      Turn::Half => "a half turn",
      Turn::MirrorX => "a mirror image left to right",
      Turn::MirrorY => "a mirror image top to bottom",
    }
  }
}

/// What a turn does to the states of a rule ([`Rule::turned`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
  /// state `s` becomes `states[s]`; 0 stays 0, and no two become the same
  pub states: Vec<u8>,
  /// the centre states whose transitions do not all keep to it, in order: empty for a rule that
  /// has the symmetry in full. 0 among them is an empty cell that several neighbours act on at
  /// once
  pub apart: Vec<u8>,
}

/// The answers of a rule, once asked for.
pub(super) type Turns = [OnceLock<Result<Arc<Turned>, String>>; Turn::ALL.len()];

/// States of a rule for which a relabelling is looked for: beyond, only the one that leaves every
/// state as it is.
const SEARCHED: usize = 64;
/// Entries of a decision diagram (a word each) beyond which a rule tree is not checked.
const MOST_ENTRIES: usize = 1 << 25;

impl Rule {
  /// What `turn` does to the states of this rule: the relabelling under which a turned pattern
  /// runs as the pattern does, and the states that do not keep to it.
  ///
  /// `Err`: a sentence for a person, why there is none. That is so where the neighbourhood itself
  /// does not lie on itself after the turn (a quarter turn of a hexagonal rule), and where an empty
  /// cell beside a single live one, or most of the states, keep to no relabelling that was found.
  ///
  /// The first call for a turn looks at every neighbourhood of the rule and may take seconds; the
  /// answer stays with the rule and its clones.
  pub fn turned(&self, turn: Turn) -> Result<Arc<Turned>, String> {
    let i = Turn::ALL.iter().position(|&t| t == turn).expect("a turn");
    self.0.turns[i].get_or_init(|| self.turned_now(turn)).clone()
  }

  fn turned_now(&self, turn: Turn) -> Result<Arc<Turned>, String> {
    let n = self.states() as usize;
    // the turns whose answers follow from another's agree with it: a quarter left takes back a
    // quarter right, a half turn is two quarters, and the two mirrors differ by a half turn
    match turn {
      Turn::Left => return self.turned(Turn::Right).map(|r| Arc::new(r.inverse())),
      Turn::Half => {
        if let Ok(r) = self.turned(Turn::Right) {
          let t = self.checked(turn, r.then(&r));
          if self.holds(turn, &t) {
            return Ok(Arc::new(t));
          }
        }
      }
      Turn::MirrorY => {
        if let (Ok(m), Ok(h)) = (self.turned(Turn::MirrorX), self.turned(Turn::Half)) {
          let t = m.then(&h);
          if is_of_order(&t, 2) {
            let t = self.checked(turn, t);
            if self.holds(turn, &t) {
              return Ok(Arc::new(t));
            }
          }
        }
      }
      Turn::Right | Turn::MirrorX => {}
    }
    let Some(pi) = cells_turned(self.neighbourhood(), turn) else {
      return Err(format!("{}: {} does not take a cell's neighbours to its neighbours ({})", self.name(), turn.text(), match self.neighbourhood() {
        Neighbourhood::Hexagonal => "a hexagonal rule has six of the eight",
        _ => "a one-dimensional rule has two, left and right",
      }));
    };
    let same = self.checked(turn, (0..n).map(|s| s as u8).collect());
    if same.apart.is_empty() || self.life_like_masks().is_some() {
      return Ok(Arc::new(same));
    }
    let mut best = same;
    if n <= SEARCHED {
      for t in candidates(self, &pi, turn.order()) {
        let t = self.checked(turn, t);
        if t.apart.len() < best.apart.len() {
          best = t;
        }
      }
    }
    if self.holds(turn, &best) {
      return Ok(Arc::new(best));
    }
    let why = if best.apart.len() * 2 <= n { "an empty cell beside a single live one behaves otherwise after it".to_string() } else { format!("{} of its {n} states behave otherwise after it", best.apart.len()) };
    Err(format!("{} does not look the same after {}: {why}, however the states are relabelled{}", self.name(), turn.text(), if n > SEARCHED { format!(" (only their present names were tried, for a rule of more than {SEARCHED} states)") } else { String::new() }))
  }

  /// An empty cell beside one that is not keeps to it: a pattern turned grows as the pattern does.
  /// (With two signals at once it may not: a rule table that lists the ways an arrow is built
  /// decides a tie by the order of its rows, as Hutton32's does.)
  fn grows(&self, turn: Turn, states: &[u8]) -> bool {
    let nbhd = self.neighbourhood();
    let (pi, centre) = (cells_turned(nbhd, turn).expect("a turn of the neighbourhood"), nbhd.field_of(Pos::C).expect("a centre"));
    let one = |i: usize, s: u8| {
      let mut cells = [0u8; 9];
      cells[i] = s;
      self.next(&cells[..nbhd.cells()])
    };
    (0..nbhd.cells()).filter(|&i| i != centre).all(|i| (0..states.len()).all(|s| one(pi[i], states[s]) == states[one(i, s as u8) as usize]))
  }

  /// Enough of the rule keeps to it for a turned pattern to be worth having: what surrounds the
  /// pattern does ([`Rule::grows`]), and at least half of the states.
  fn holds(&self, turn: Turn, t: &Turned) -> bool {
    t.apart.len() * 2 <= t.states.len() && (!t.apart.contains(&0) || self.grows(turn, &t.states))
  }

  /// The relabelling `states` for `turn`, with the centre states that do not keep to it.
  fn checked(&self, turn: Turn, states: Vec<u8>) -> Turned {
    let pi = cells_turned(self.neighbourhood(), turn).expect("a turn of the neighbourhood");
    let identity = states.iter().enumerate().all(|(i, &s)| i == s as usize);
    let apart = if identity && self.life_like_masks().is_some() {
      // (a count of neighbours does not know where they are)
      Vec::new()
    } else if let Some(table) = self.table() {
      apart_in_table(table, self.planes(), self.neighbourhood(), &pi, &states)
    } else {
      // (a tree too large to be checked claims nothing)
      apart_in_tree(self.tree().expect("a rule is a table or a tree"), turn, &states).unwrap_or_else(|| (0..states.len()).map(|s| s as u8).collect())
    };
    Turned { states, apart }
  }
}

impl Turned {
  /// This one and `then` after it.
  fn then(&self, then: &Turned) -> Vec<u8> {
    self.states.iter().map(|&s| then.states[s as usize]).collect()
  }

  fn inverse(&self) -> Turned {
    let mut states = vec![0; self.states.len()];
    for (s, &t) in self.states.iter().enumerate() {
      states[t as usize] = s as u8;
    }
    // a centre state keeps to a turn where the one it becomes keeps to the turn back
    let mut apart: Vec<u8> = self.apart.iter().map(|&c| self.states[c as usize]).collect();
    apart.sort_unstable();
    Turned { states, apart }
  }

}

fn is_of_order(t: &[u8], order: usize) -> bool {
  (0..t.len()).all(|s| (0..order).fold(s as u8, |v, _| t[v as usize]) == s as u8)
}

/// Where each cell of the neighbourhood goes, by its place among the fields; `None` where one goes
/// to no neighbour.
fn cells_turned(nbhd: Neighbourhood, turn: Turn) -> Option<Vec<usize>> {
  let fields = nbhd.fields();
  fields.iter().map(|p| {
    let to = position(turn, *p);
    fields.iter().position(|q| *q == to)
  }).collect()
}

fn position(turn: Turn, p: Pos) -> Pos {
  let (x, y) = p.offset();
  let to = turn.apply((x as i64, y as i64));
  *Neighbourhood::Moore.fields().iter().find(|q| { let o = q.offset(); (o.0 as i64, o.1 as i64) == to }).expect("a turn keeps the eight neighbours")
}

// ---- looking for a relabelling ---------------------------------------------------------------------

/// Relabellings of order `order` that may keep to the rule: from what each state does alone, as a
/// centre and as the one neighbour that is not 0.
///
/// A first guess pairs each state with the one that does the same things a turn on; exchanges of
/// two images are then made while they raise the number of those neighbourhoods that keep to it.
/// Where states act alike the pairs may come out in any way, so what does not come round in `order`
/// turns is left as it is.
fn candidates(rule: &Rule, pi: &[usize], order: usize) -> Vec<Vec<u8>> {
  let (n, k) = (rule.states() as usize, pi.len());
  let centre = rule.neighbourhood().field_of(Pos::C).expect("a centre");
  let around: Vec<usize> = (0..k).filter(|&i| i != centre).collect();
  // `one[(c * k + i) * n + v]`: the next state of centre `c` with `v` at cell `i` and 0 elsewhere
  let mut one = vec![0u8; n * k * n];
  let mut cells = vec![0u8; k];
  for c in 0..n {
    for &i in &around {
      for v in 0..n {
        cells.fill(0);
        cells[centre] = c as u8;
        cells[i] = v as u8;
        one[(c * k + i) * n + v] = rule.next(&cells);
      }
    }
  }
  let at = |c: usize, i: usize, v: usize| one[(c * k + i) * n + v] as usize;
  // what a state does at each cell, in numbers that a relabelling keeps
  let profile = |s: usize, i: usize| -> [i64; 3] {
    [
      (0..n).filter(|&v| at(s, i, v) != at(s, i, 0)).count() as i64,
      (0..n).filter(|&c| at(c, i, s) != at(c, i, 0)).count() as i64,
      (0..n).map(|c| (0..n).filter(|&v| at(c, i, v) == s).count() as i64).sum(),
    ]
  };
  let profiles: Vec<Vec<[i64; 3]>> = (0..n).map(|s| (0..k).map(|i| if i == centre { [0; 3] } else { profile(s, i) }).collect()).collect();
  let far = |s: usize, t: usize| -> i64 { around.iter().map(|&i| (0..3).map(|q| (profiles[s][i][q] - profiles[t][pi[i]][q]).abs()).sum::<i64>()).sum() };
  let kept = |t: &[u8]| -> usize {
    let mut kept = 0;
    for c in 0..n {
      for &i in &around {
        for v in 0..n {
          kept += (at(t[c] as usize, pi[i], t[v] as usize) == t[at(c, i, v)] as usize) as usize;
        }
      }
    }
    kept
  };
  let climb = |mut t: Vec<u8>| -> Vec<u8> {
    let mut best = kept(&t);
    loop {
      let before = best;
      for a in 1..n {
        for b in a + 1..n {
          t.swap(a, b);
          let now = kept(&t);
          if now > best {
            best = now;
          } else {
            t.swap(a, b);
          }
        }
      }
      if best == before {
        return t;
      }
    }
  };
  // the closest pairs first; a state stays itself where that is as close as anything
  let mut pairs: Vec<(i64, bool, usize, usize)> = (1..n).flat_map(|s| (1..n).map(move |t| (s, t))).map(|(s, t)| (far(s, t), s != t, s, t)).collect();
  pairs.sort_unstable();
  let mut guess = vec![u8::MAX; n];
  let mut used = vec![false; n];
  (guess[0], used[0]) = (0, true);
  for (_, _, s, t) in pairs {
    if guess[s] == u8::MAX && !used[t] {
      (guess[s], used[t]) = (t as u8, true);
    }
  }
  let mut out: Vec<Vec<u8>> = Vec::new();
  for start in [guess, (0..n).map(|s| s as u8).collect()] {
    let mut t = climb(start);
    // (whole cycles stay whole: a cycle that does not come round is undone)
    for s in 0..n {
      if (0..order).fold(s as u8, |v, _| t[v as usize]) != s as u8 {
        let mut v = s;
        while t[v] as usize != v {
          v = std::mem::replace(&mut t[v], v as u8) as usize;
        }
      }
    }
    if !out.contains(&t) {
      out.push(t);
    }
  }
  out
}

// ---- checking one ---------------------------------------------------------------------------------

/// The centre states with a neighbourhood that does not keep to the relabelling `t`, every one of
/// the table's looked at.
fn apart_in_table(table: &[u8], bits: u32, nbhd: Neighbourhood, pi: &[usize], t: &[u8]) -> Vec<u8> {
  let n = t.len();
  let centre = nbhd.field_of(Pos::C).expect("a centre");
  let around: Vec<usize> = (0..nbhd.cells()).filter(|&i| i != centre).collect();
  // (index of the states at a few cells, and of the same turned and relabelled) for every choice
  let sums = |cells: &[usize]| -> Vec<(u32, u32)> {
    let mut all = vec![(0u32, 0u32)];
    for &i in cells {
      all = all.iter().flat_map(|&(a, b)| (0..n).map(move |v| (a | (v as u32) << (bits as usize * i), b | (t[v] as u32) << (bits as usize * pi[i])))).collect();
    }
    all
  };
  let (near, far) = around.split_at(around.len() / 2);
  let (near, far) = (sums(near), sums(far));
  let keeps = |c: usize| -> bool {
    let (c0, c1) = ((c as u32) << (bits as usize * centre), (t[c] as u32) << (bits as usize * pi[centre]));
    far.iter().all(|&(a, b)| {
      let (a, b) = (a | c0, b | c1);
      // (without an early way out of the inner run: it is short)
      near.iter().fold(true, |ok, &(x, y)| ok & (table[(b | y) as usize] == t[table[(a | x) as usize] as usize]))
    })
  };
  let next = std::sync::atomic::AtomicUsize::new(0);
  let work = || {
    let mut apart = Vec::new();
    loop {
      let c = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
      if c >= n {
        return apart;
      }
      if !keeps(c) {
        apart.push(c as u8);
      }
    }
  };
  // (a table of a few thousand entries is looked at before a thread has begun)
  let threads = if table.len() < 1 << 20 { 1 } else { std::thread::available_parallelism().map_or(1, |p| p.get()).min(n) };
  let mut apart: Vec<u8> = std::thread::scope(|s| {
    let others: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
    let mut all = work();
    all.extend(others.into_iter().flat_map(|h| h.join().expect("a check")));
    all
  });
  apart.sort_unstable();
  apart
}

/// The centre states of a rule tree with a neighbourhood that does not keep to the relabelling
/// `t`: the tree is made a decision diagram without two equal nodes, so is the function of the turned
/// neighbourhood, over the same order of cells, and the two are walked side by side. `None` where a
/// diagram grows too large.
fn apart_in_tree(tree: &RuleTree, turn: Turn, t: &[u8]) -> Option<Vec<u8>> {
  let mut d = Diagram::new(t.len());
  let order = RuleTree::order(tree.neighbours());
  let root = d.of_tree(tree)?;
  // what the rule does with the turned neighbourhood, `x -> t^-1 next(t x turned)`: the cell that
  // the tree asks for at `p` is the one that the turn took there
  let mut back = vec![0u32; t.len()];
  for (s, &to) in t.iter().enumerate() {
    back[to as usize] = s as u32;
  }
  let relabelled = d.relabel(root, order.len(), t, &back)?;
  let mut asked: Vec<usize> = order.iter().map(|&p| order.iter().position(|&q| position(turn, q) == p).expect("a neighbour")).collect();
  // cells side by side exchanged until they are asked for in the tree's own order
  let mut turned = relabelled;
  for end in (1..asked.len()).rev() {
    for i in 0..end {
      if asked[i] > asked[i + 1] {
        asked.swap(i, i + 1);
        turned = d.exchange(turned, order.len(), i)?;
      }
    }
  }
  let mut differ = [0u64; 4];
  d.differ(root, turned, order.len(), &mut FxHashMap::default(), &mut differ);
  Some((0..t.len()).filter(|&s| differ[s / 64] >> (s % 64) & 1 == 1).map(|s| s as u8).collect())
}

/// Decision diagrams over the cells of a neighbourhood, a node a row of `n` children (states, in
/// the last level), equal rows of a level held once: two functions are equal where their roots are.
struct Diagram {
  n: usize,
  rows: Vec<Box<[u32]>>,
  ids: FxHashMap<(usize, Box<[u32]>), u32>,
}

impl Diagram {
  fn new(n: usize) -> Diagram {
    Diagram { n, rows: Vec::new(), ids: FxHashMap::default() }
  }

  /// The node of a row at `left` cells from the end, `None` where there are too many.
  fn node(&mut self, left: usize, row: Vec<u32>) -> Option<u32> {
    let key = (left, row.into_boxed_slice());
    if let Some(&id) = self.ids.get(&key) {
      return Some(id);
    }
    if (self.rows.len() + 1) * self.n > MOST_ENTRIES {
      return None;
    }
    let id = self.rows.len() as u32;
    self.rows.push(key.1.clone());
    self.ids.insert(key, id);
    Some(id)
  }

  fn of_tree(&mut self, tree: &RuleTree) -> Option<u32> {
    // (children come before their parents in a tree)
    let mut ids: Vec<u32> = Vec::with_capacity(tree.nodes());
    for (i, row) in tree.data().chunks_exact(self.n).enumerate() {
      let level = tree.level(i as u32) as usize;
      let row = row.iter().map(|&c| if level > 1 { ids[c as usize] } else { c }).collect();
      ids.push(self.node(level, row)?);
    }
    Some(ids[tree.root() as usize])
  }

  /// The function of the relabelled cells, its values relabelled by `back`.
  fn relabel(&mut self, root: u32, left: usize, t: &[u8], back: &[u32]) -> Option<u32> {
    fn go(d: &mut Diagram, id: u32, left: usize, t: &[u8], back: &[u32], memo: &mut FxHashMap<u32, u32>) -> Option<u32> {
      if let Some(&to) = memo.get(&id) {
        return Some(to);
      }
      let row = d.rows[id as usize].clone();
      let row = t.iter().map(|&s| row[s as usize]).map(|c| if left > 1 { go(d, c, left - 1, t, back, memo) } else { Some(back[c as usize]) }).collect::<Option<Vec<u32>>>()?;
      let to = d.node(left, row)?;
      memo.insert(id, to);
      Some(to)
    }
    go(self, root, left, t, back, &mut FxHashMap::default())
  }

  /// The function with its cells `i` and `i + 1` asked for the other way round.
  fn exchange(&mut self, root: u32, left: usize, i: usize) -> Option<u32> {
    fn go(d: &mut Diagram, id: u32, left: usize, i: usize, memo: &mut FxHashMap<u32, u32>) -> Option<u32> {
      if let Some(&to) = memo.get(&id) {
        return Some(to);
      }
      let row = d.rows[id as usize].clone();
      let row = if i > 0 {
        row.iter().map(|&c| go(d, c, left - 1, i - 1, memo)).collect::<Option<Vec<u32>>>()?
      } else {
        let n = d.n;
        (0..n).map(|b| {
          let inner = row.iter().map(|&c| d.rows[c as usize][b]).collect();
          d.node(left - 1, inner)
        }).collect::<Option<Vec<u32>>>()?
      };
      let to = d.node(left, row)?;
      memo.insert(id, to);
      Some(to)
    }
    go(self, root, left, i, &mut FxHashMap::default())
  }

  /// The states of the last cell, the centre, for which two functions differ somewhere, added to
  /// `out`.
  fn differ(&self, a: u32, b: u32, left: usize, seen: &mut FxHashMap<(u32, u32), ()>, out: &mut [u64; 4]) {
    if a == b || seen.insert((a, b), ()).is_some() {
      return;
    }
    for (s, (&x, &y)) in self.rows[a as usize].iter().zip(&self.rows[b as usize]).enumerate() {
      if left > 1 {
        self.differ(x, y, left - 1, seen, out);
      } else if x != y {
        out[s / 64] |= 1 << (s % 64);
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// What the search finds for the von Neumann family, by hand.
  #[test]
  #[ignore = "prints, by hand"]
  fn what_is_found() {
    for name in ["Hutton32b", "Hutton32", "Nobili32", "JvN29"] {
      let rule = Rule::named(name).unwrap();
      for turn in [Turn::Right, Turn::MirrorX] {
        let pi = cells_turned(rule.neighbourhood(), turn).unwrap();
        for t in candidates(&rule, &pi, turn.order()) {
          let t = rule.checked(turn, t);
          println!("{name} {turn:?}: {:?}\n  apart {:?}", t.states, t.apart);
          for &c in t.apart.iter() {
            // a neighbourhood with the fewest cells that are not 0
            let n = rule.states() as usize;
            let mut least: Option<(usize, [u8; 5], u8, u8)> = None;
            for i in 0..n.pow(4) {
              let mut x = [0u8; 5];
              let mut left = i;
              for (k, p) in rule.neighbourhood().fields().iter().enumerate() {
                if *p == Pos::C {
                  x[k] = c;
                } else {
                  x[k] = (left % n) as u8;
                  left /= n;
                }
              }
              let mut y = [0u8; 5];
              for k in 0..5 {
                y[pi[k]] = t.states[x[k] as usize];
              }
              let (a, b) = (t.states[rule.next(&x) as usize], rule.next(&y));
              let live = x.iter().filter(|&&s| s != 0).count();
              if a != b && least.as_ref().is_none_or(|l| live < l.0) {
                least = Some((live, x, a, b));
              }
            }
            println!("    {c}: {least:?} (fields {:?})", rule.neighbourhood().fields());
          }
        }
      }
    }
  }
}
