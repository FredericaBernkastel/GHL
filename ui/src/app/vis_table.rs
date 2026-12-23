//! The rule's table as its visual reads it (ui/spec.html, Visuals: the rule as a circuit;
//! `visrule.transitions`): the cell it is about, the row each cell of its word takes, and the rows the
//! cells in view take, counted beside the run. The rows are the library's (`Rule::transitions`), and
//! which of them a neighbourhood takes, and how it lies on it, is its answer (`Transitions::row_of`,
//! `Transitions::taken`).

use std::{
  collections::HashMap,
  hash::{BuildHasherDefault, Hasher},
  sync::{Arc, Mutex},
};

use super::{
  visuals::{the_same, CellsJob, ViewCells},
  App,
};
use crate::vis::{Around, RowsData, RowsTaken, VisId, WordData, CELL_KEPT};

/// A hash of the few bytes of a neighbourhood: the cells in view are some hundred thousand.
#[derive(Default)]
pub struct Short(u64);

impl Hasher for Short {
  fn finish(&self) -> u64 {
    self.0
  }
  fn write(&mut self, bytes: &[u8]) {
    for c in bytes.chunks(8) {
      let mut w = [0; 8];
      w[..c.len()].copy_from_slice(c);
      self.write_u64(u64::from_le_bytes(w));
    }
  }
  fn write_u64(&mut self, v: u64) {
    let h = (self.0 ^ v).wrapping_mul(0x517C_C1B7_2722_0A95);
    self.0 = h ^ (h >> 32);
  }
  fn write_usize(&mut self, v: usize) {
    self.write_u64(v as u64);
  }
}

type Met<V> = HashMap<Around, V, BuildHasherDefault<Short>>;

/// The rows of the neighbourhoods met, of one rule: each is looked up once, a table of thousands of
/// rows and the many arrangements of its symmetries taking the longest.
#[derive(Default)]
pub struct RowCache {
  rule: Option<ghl::Rule>,
  at: Met<Option<u32>>,
}

/// The neighbourhoods kept at the most: past them all are forgotten, and met again as they come.
const MET_MOST: usize = 1 << 20;

impl RowCache {
  /// The cache of `rule`, emptied where it was another's or has grown past what it keeps.
  fn of(&mut self, rule: &ghl::Rule) -> &mut Met<Option<u32>> {
    if !self.rule.as_ref().is_some_and(|r| the_same(r, rule)) || self.at.len() > MET_MOST {
      self.at.clear();
      self.rule = Some(rule.clone());
    }
    &mut self.at
  }
}

/// A neighbourhood in the table's order, from the state at each place round the cell.
fn around(t: &ghl::rule::Transitions, at: impl Fn(i64, i64) -> u8) -> Around {
  let mut k = Around::default();
  for (s, p) in k.iter_mut().zip(t.order()) {
    let (dx, dy) = p.offset();
    *s = at(dx as i64, dy as i64);
  }
  k
}

/// What the row of a neighbourhood turns on: its cells as they lie; where the table's rows take the neighbours
/// in any order (`permute`), the neighbours sorted. (Seven states on eight neighbours lie in forty million ways,
/// and are twenty-one thousand sets: each is looked up once.)
pub fn key(t: &ghl::rule::Transitions, mut k: Around) -> Around {
  if any_order(t) {
    k[1..t.order().len()].sort_unstable();
  }
  k
}

/// Whether the rows of a table take the neighbours in any order.
pub fn any_order(t: &ghl::rule::Transitions) -> bool {
  t.symmetries == "permute"
}

/// How a rule without a table is given, as the visual says why it has no rows.
fn given(r: &ghl::Rule) -> &'static str {
  match r.source() {
    ghl::rule::Source::LifeLike => "by the counts of live neighbours a cell is born or survives with",
    ghl::rule::Source::Tree => "as a decision tree",
    _ => "in another way than a table",
  }
}

/// The rows the cells copied take: the different neighbourhoods among them counted, the rows shared
/// among `threads`, and each looked up once.
pub fn eval_rows(job: &CellsJob, threads: usize, cache: &Mutex<RowCache>) -> RowsData {
  let t0 = crate::work::Stamp::now();
  let Some(v) = job.cells.as_deref() else {
    return RowsData { generation: job.generation, why: Some("nothing lives in view".into()), ..Default::default() };
  };
  let r = v.rect;
  let mut d = RowsData { x: r.x, y: r.y, w: r.w as usize, h: r.h as usize, generation: v.generation, ..Default::default() };
  let Some(t) = v.rule.transitions() else {
    d.why = Some(format!("{} is given {}: it has no table of transitions", v.rule.name(), given(&v.rule)));
    return d;
  };
  let all = distinct(v, &t, threads);
  d.kinds = all.len() as u64;
  let new: Vec<Around> = {
    let mut c = cache.lock().expect("lock poisoned");
    let c = c.of(&v.rule);
    all.keys().filter(|k| !c.contains_key(*k)).copied().collect()
  };
  let n = t.order().len();
  let looked = |a: usize, b: usize| -> Vec<(Around, Option<u32>)> { new[a..b].iter().map(|k| (*k, t.row_of(&k[..n]).map(|r| r as u32))).collect() };
  let found = crate::work::in_parts(threads, new.len(), &looked);
  let mut c = cache.lock().expect("lock poisoned");
  let c = c.of(&v.rule);
  c.extend(found.into_iter().flatten());
  d.counts = vec![0; t.rows.len()];
  for (k, n) in &all {
    match c.get(k).copied().flatten() {
      Some(r) => d.counts[r as usize] += n,
      None => d.none += n,
    }
  }
  d.took = t0.elapsed().as_secs_f64();
  d
}

/// The different neighbourhoods among the cells copied, as far as their rows tell them apart ([`key`]), and how
/// many cells have each.
fn distinct(v: &ViewCells, t: &ghl::rule::Transitions, threads: usize) -> Met<u64> {
  let count = |y0: usize, y1: usize| -> Met<u64> {
    let mut m = Met::<u64>::default();
    let mut empty = 0;
    for y in y0 as i64..y1 as i64 {
      for x in 0..v.rect.w as i64 {
        let k = key(t, around(t, |dx, dy| v.at(x + dx, y + dy)));
        // (most cells of most universes)
        if k == Around::default() {
          empty += 1;
        } else {
          *m.entry(k).or_default() += 1;
        }
      }
    }
    if empty > 0 {
      m.insert(Around::default(), empty);
    }
    m
  };
  let mut parts = crate::work::in_parts(threads, v.rect.h as usize, &count).into_iter();
  let mut all = parts.next().unwrap_or_default();
  for p in parts {
    for (k, n) in p {
      *all.entry(k).or_default() += n;
    }
  }
  all
}

impl App {
  /// Transitions' cell and the rows its word's cells take, from the data the visual is drawn from:
  /// made again where these are new, or the cell is another.
  pub(super) fn follow_rows(&mut self) {
    if !self.open_visuals().contains(&VisId::Transitions) {
      self.visuals.taken = None;
      return;
    }
    let Some(data) = self.shown_of(VisId::Transitions).0.map(|g| g.data.clone()) else { return };
    let Some(d) = data.downcast_ref::<WordData>() else { return };
    let cell = self.cell_of(d);
    let rule = self.doc.rule.name();
    let old = self.visuals.taken.as_ref().filter(|o| o.rule == rule && (o.x0, o.y) == (d.x0, d.y));
    if old.is_some_and(|o| (o.generation, o.cell) == (d.generation, cell)) {
      return;
    }
    let table = self.doc.rule.transitions();
    let at = |t: &ghl::rule::Transitions, i: usize| around(t, |dx, dy| d.around.get(((1 + dy) * 96 + 32 + i as i64 + dx) as usize).copied().unwrap_or(0));
    let mut before = old.filter(|o| o.cell == cell && o.generation <= d.generation).map(|o| o.before.clone()).unwrap_or_default();
    let rows = match &table {
      Some(t) => {
        let mut c = self.visuals.rows_met.lock().expect("lock poisoned");
        let c = c.of(&self.doc.rule);
        let n = t.order().len();
        let rows: Vec<Option<u32>> = (0..32)
          .map(|i| {
            let k = key(t, at(t, i));
            *c.entry(k).or_insert_with(|| t.row_of(&k[..n]).map(|r| r as u32))
          })
          .collect();
        if before.last().is_some_and(|b| b.0 == d.generation) {
          before.pop();
        }
        before.push((d.generation, at(t, cell), rows[cell], next_of(d, cell)));
        if before.len() > CELL_KEPT {
          before.remove(0);
        }
        rows
      }
      None => vec![None; 32],
    };
    let lies = table.as_ref().filter(|_| rows[cell].is_some()).and_then(|t| t.taken(&at(t, cell)[..t.order().len()])).map(|k| k.at);
    self.visuals.taken =
      Some(Arc::new(RowsTaken { generation: d.generation, x0: d.x0, y: d.y, rule: rule.to_string(), given: given(&self.doc.rule), table, cell, rows, at: lies, before }));
  }

  /// The cell of the word shown that Transitions is about: the one it is locked on, the cursor's, or
  /// the pointer's, where that is one of the word's; else the one it was on; else, of a word followed,
  /// the first that changes, or that lives.
  fn cell_of(&self, d: &WordData) -> usize {
    let of = |(x, y): (i64, i64)| (y == d.y && (d.x0..d.x0 + 32).contains(&x)).then(|| (x - d.x0) as usize);
    let kept = self.visuals.taken.as_ref().filter(|t| (t.x0, t.y) == (d.x0, d.y)).map(|t| t.cell);
    // (held still, it stays on its cell whatever the cursor does)
    let named = match self.lock_of(VisId::Transitions) {
      _ if self.visuals.still.is_some() => None,
      Some(l) => of((l.x, l.y)),
      None => self.cursor_cell().and_then(of),
    };
    named.or(kept).unwrap_or_else(|| {
      let w = d.word();
      let changes = (0..32).find(|&i| next_of(d, i) != w[i]);
      changes.or_else(|| w.iter().position(|&s| s != 0)).unwrap_or(0)
    })
  }
}

/// The state a cell of the word has one generation on, as the library computes it.
pub fn next_of(d: &WordData, i: usize) -> u8 {
  let own = d.word().get(i).copied().unwrap_or(0);
  d.lanes.as_ref().and_then(|w| w.next.get(i).copied()).unwrap_or(own)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn neighbourhoods_that_differ_in_a_cell_have_hashes_of_their_own() {
    use std::hash::{BuildHasher, BuildHasherDefault};
    let b = BuildHasherDefault::<Short>::default();
    let mut seen = std::collections::HashSet::new();
    for i in 0..9 {
      for s in 0..=255u8 {
        let mut k = Around::default();
        k[i] = s;
        seen.insert(b.hash_one(k));
      }
    }
    assert_eq!(seen.len(), 9 * 255 + 1);
    // (the low bits, which a table's places are taken from, spread as well)
    let low: std::collections::HashSet<u64> = seen.iter().map(|h| h & 0xFFFF).collect();
    assert!(low.len() > 2200, "{}", low.len());
  }

  #[test]
  fn a_cache_is_of_one_rule_and_forgets_past_what_it_keeps() {
    let mut c = RowCache::default();
    let named = || ghl::Rule::named("B3/S23").unwrap();
    let (a, b) = (named(), named());
    c.of(&a).insert(Around::default(), Some(3));
    assert_eq!(c.of(&a.clone()).len(), 1, "a rule and its clones are one");
    assert_eq!(c.of(&b).len(), 0, "another of its name is another");
  }
}
