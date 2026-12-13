//! A directed acyclic graph laid out in layers, sources at the left: the network's drawing
//! (`visrule.word`, `visrule.share`) as the visuals' drawings lay it out, ported from the
//! data-driven-diagram skill's `ddgraph.layered` step for step: a column per level, nodes moved in
//! their slack to shorten the wires, columns ordered by barycentre sweeps to reduce crossings,
//! heights by least squares under the order (isotonic regression). A wire that spans several
//! columns passes a point in each.

use std::collections::HashMap;

/// A point of the drawing: a node, where the wire of a node passes a column, or the end of a pinned
/// node's wire at the right edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pt {
  Node(usize),
  Trunk(usize, usize),
  Pin(usize),
}

impl Pt {
  /// The node whose value the point carries.
  fn sig(self) -> usize {
    match self {
      Pt::Node(n) | Pt::Trunk(n, _) | Pt::Pin(n) => n,
    }
  }
}

/// A segment of a wire: the signal it carries, and its two ends.
pub type Segment<T> = (usize, (T, T), (T, T));

/// What the layout gives: every node's place, every pinned node's end, and the segments of the wires
/// with the node whose value each carries.
#[derive(Clone, Debug, Default)]
pub struct Layout {
  pub pos: Vec<(f64, f64)>,
  pub pins: HashMap<usize, (f64, f64)>,
  pub wires: Vec<Segment<f64>>,
  pub level: Vec<usize>,
  pub depth: usize,
  pub crossings: usize,
}

/// Least-squares non-decreasing fit (pool adjacent violators).
fn isotonic(z: &[f64]) -> Vec<f64> {
  let mut blocks: Vec<(f64, usize)> = Vec::new();
  for &v in z {
    blocks.push((v, 1));
    while blocks.len() > 1 {
      let (s1, c1) = blocks[blocks.len() - 1];
      let (s0, c0) = blocks[blocks.len() - 2];
      if s0 * c1 as f64 > s1 * c0 as f64 {
        blocks.pop();
        let l = blocks.len() - 1;
        blocks[l] = (s0 + s1, c0 + c1);
      } else {
        break;
      }
    }
  }
  blocks.iter().flat_map(|&(s, c)| std::iter::repeat_n(s / c as f64, c)).collect()
}

/// Crossings between two columns; edges are (rank in the left column, rank in the right).
fn crossings(edges: &mut [(f64, f64)]) -> usize {
  edges.sort_by(|a, b| a.partial_cmp(b).expect("ranks are numbers"));
  let mut seen: Vec<f64> = Vec::new();
  let mut n = 0;
  for &(_, v) in edges.iter() {
    let at = seen.partition_point(|&s| s <= v);
    n += seen.len() - at;
    seen.insert(at, v);
  }
  n
}

/// Place a graph of `preds.len()` nodes (`preds[n]`: the nodes `n` reads from; a node that reads
/// none is a source) in the box `x0..x1`, `top..bottom`. `in_y`: fixed heights for the sources;
/// `out_y`: nodes that get an end at the right edge at that height.
#[allow(clippy::too_many_arguments)]
pub fn layered(
  preds: &[Vec<usize>],
  x0: f64,
  x1: f64,
  top: f64,
  bottom: f64,
  in_y: Option<&HashMap<usize, f64>>,
  out_y: &[(usize, f64)],
  node_gap: f64,
  wire_gap: f64,
  sweeps: usize,
) -> Layout {
  let n = preds.len();
  // a topological order: the nodes in turn, each after what it reads (a depth-first walk from each,
  // as Python's walk visits them)
  let mut order = Vec::with_capacity(n);
  let mut state = vec![0u8; n];
  for root in 0..n {
    if state[root] != 0 {
      continue;
    }
    state[root] = 1;
    let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
    while let Some(&mut (node, ref mut i)) = stack.last_mut() {
      if *i < preds[node].len() {
        let p = preds[node][*i];
        *i += 1;
        if state[p] == 0 {
          state[p] = 1;
          stack.push((p, 0));
        }
      } else {
        state[node] = 2;
        order.push(node);
        stack.pop();
      }
    }
  }
  let mut cons = vec![Vec::new(); n];
  for &m in &order {
    for &p in &preds[m] {
      cons[p].push(m);
    }
  }
  let inner: Vec<usize> = order.iter().copied().filter(|&m| !preds[m].is_empty()).collect();
  let mut lvl = vec![0usize; n];
  for &m in &order {
    lvl[m] = preds[m].iter().map(|&p| lvl[p] + 1).max().unwrap_or(0);
  }
  let depth = lvl.iter().copied().max().unwrap_or(0);
  let pinned: HashMap<usize, f64> = out_y.iter().copied().collect();
  for &(s, _) in out_y {
    if cons[s].is_empty() && !preds[s].is_empty() {
      lvl[s] = depth;
    }
  }
  let last = if pinned.is_empty() { depth } else { depth + 1 };
  let far = |lvl: &[usize], sig: usize, without: Option<(usize, usize)>| -> usize {
    let mut m = if pinned.contains_key(&sig) { depth + 1 } else { 0 };
    for &c in &cons[sig] {
      let l = match without {
        Some((w, at)) if w == c => at,
        _ => lvl[c],
      };
      m = m.max(l);
    }
    m
  };
  // shorten the wires: every node to where the wires it touches are shortest, inside its slack
  for _ in 0..12 {
    let mut moved = false;
    for &g in inner.iter().rev().chain(inner.iter()) {
      if cons[g].is_empty() {
        continue;
      }
      let args = &preds[g];
      let lo = 1 + args.iter().map(|&a| lvl[a]).max().unwrap_or(0);
      let hi = cons[g].iter().map(|&c| lvl[c]).min().unwrap_or(0).saturating_sub(1);
      if lo >= hi {
        continue;
      }
      let mut uniq: Vec<usize> = args.clone();
      uniq.sort_unstable();
      uniq.dedup();
      let (mut best, mut best_cost): (usize, Option<i64>) = (lvl[g], None);
      for cand in lo..=hi {
        let cost = far(&lvl, g, None) as i64 - cand as i64 + uniq.iter().map(|&a| far(&lvl, a, Some((g, cand))) as i64 - lvl[a] as i64).sum::<i64>();
        let better = match best_cost {
          None => true,
          Some(b) => cost < b || (cost == b && (cand as i64 - lvl[g] as i64).abs() < (best as i64 - lvl[g] as i64).abs()),
        };
        if better {
          best = cand;
          best_cost = Some(cost);
        }
      }
      if best != lvl[g] {
        lvl[g] = best;
        moved = true;
      }
    }
    if !moved {
      break;
    }
  }
  // the points of every column: nodes, the wires passing, the pins
  let mut cols: Vec<Vec<Pt>> = vec![Vec::new(); last + 1];
  for &m in &order {
    cols[lvl[m]].push(Pt::Node(m));
  }
  if !pinned.is_empty() {
    cols[last] = out_y.iter().map(|&(s, _)| Pt::Pin(s)).collect();
  }
  let mut left: HashMap<Pt, Vec<Pt>> = HashMap::new();
  let mut right: HashMap<Pt, Vec<Pt>> = HashMap::new();
  let mut right_order: Vec<Pt> = Vec::new();
  let mut link = |a: Pt, b: Pt, right: &mut HashMap<Pt, Vec<Pt>>, left: &mut HashMap<Pt, Vec<Pt>>| {
    if !right.contains_key(&a) {
      right_order.push(a);
    }
    right.entry(a).or_default().push(b);
    left.entry(b).or_default().push(a);
  };
  for &sig in &order {
    let end = far(&lvl, sig, None);
    let mut prev = Pt::Node(sig);
    let mut targets: HashMap<usize, Vec<Pt>> = HashMap::new();
    for &c in &cons[sig] {
      targets.entry(lvl[c]).or_default().push(Pt::Node(c));
    }
    if pinned.contains_key(&sig) {
      targets.entry(last).or_default().push(Pt::Pin(sig));
    }
    for col in lvl[sig] + 1..=end {
      for &t in targets.get(&col).map(|v| v.as_slice()).unwrap_or(&[]) {
        link(prev, t, &mut right, &mut left);
      }
      if col < end {
        let node = Pt::Trunk(sig, col);
        cols[col].push(node);
        link(prev, node, &mut right, &mut left);
        prev = node;
      }
    }
  }
  // order the columns by barycentre sweeps; columns with given heights keep their order
  let first_free = if in_y.is_some() { 1 } else { 0 };
  let last_free = depth;
  if let Some(iy) = in_y {
    cols[0].sort_by(|a, b| iy[&a.sig()].partial_cmp(&iy[&b.sig()]).expect("heights are numbers"));
  }
  if !pinned.is_empty() {
    cols[last].sort_by(|a, b| pinned[&a.sig()].partial_cmp(&pinned[&b.sig()]).expect("heights are numbers"));
  }
  let mut rank: HashMap<Pt, f64> = HashMap::new();
  let rerank = |c: usize, cols: &[Vec<Pt>], rank: &mut HashMap<Pt, f64>| {
    let k = cols[c].len() as f64;
    for (i, &p) in cols[c].iter().enumerate() {
      rank.insert(p, (i as f64 + 0.5) / k);
    }
  };
  for c in 0..=last {
    rerank(c, &cols, &mut rank);
  }
  let total = |cols: &[Vec<Pt>], rank: &HashMap<Pt, f64>| -> usize {
    (1..=last)
      .map(|c| {
        let mut e: Vec<(f64, f64)> = cols[c].iter().flat_map(|b| left.get(b).into_iter().flatten().map(move |a| (rank[a], rank[b]))).collect();
        crossings(&mut e)
      })
      .sum()
  };
  let mut best_order = cols.clone();
  let mut best_x = total(&cols, &rank);
  for it in 0..sweeps {
    let forward = it % 2 == 0;
    let range: Vec<usize> = if forward { (first_free..=last_free).collect() } else { (first_free..=last_free).rev().collect() };
    for c in range {
      let nb = if forward { &left } else { &right };
      let key: HashMap<Pt, f64> = cols[c]
        .iter()
        .map(|&p| {
          let v = match nb.get(&p) {
            Some(ms) if !ms.is_empty() => ms.iter().map(|m| rank[m]).sum::<f64>() / ms.len() as f64,
            _ => rank[&p],
          };
          (p, v)
        })
        .collect();
      cols[c].sort_by(|a, b| key[a].partial_cmp(&key[b]).expect("keys are numbers"));
      rerank(c, &cols, &mut rank);
    }
    let x = total(&cols, &rank);
    if x < best_x {
      best_x = x;
      best_order = cols.clone();
    }
  }
  cols = best_order;
  for c in 0..=last {
    rerank(c, &cols, &mut rank);
  }
  // heights: every point pulled towards its neighbours, keeping the order and the least distances
  let gap = |a: Pt, b: Pt| match (matches!(a, Pt::Trunk(..)), matches!(b, Pt::Trunk(..))) {
    (true, true) => wire_gap,
    (false, false) => node_gap,
    _ => (node_gap + wire_gap) / 2.0,
  };
  let mut y: HashMap<Pt, f64> = HashMap::new();
  let mut offs: HashMap<usize, Vec<f64>> = HashMap::new();
  let free: Vec<usize> = (0..=last).filter(|&c| !(c == 0 && in_y.is_some()) && !(c == last && !pinned.is_empty())).collect();
  if let Some(iy) = in_y {
    for &p in &cols[0] {
      y.insert(p, iy[&p.sig()]);
    }
  }
  for &(s, v) in out_y {
    y.insert(Pt::Pin(s), v);
  }
  for &c in &free {
    let mut o = vec![0.0f64];
    let mut acc = 0.0;
    for w in cols[c].windows(2) {
      acc += gap(w[0], w[1]);
      o.push(acc);
    }
    let scale = if acc > 0.0 { ((bottom - top) / acc).min(1.0) } else { 1.0 };
    let o: Vec<f64> = o.iter().map(|v| v * scale).collect();
    let span = *o.last().unwrap_or(&0.0);
    for (i, &p) in cols[c].iter().enumerate() {
      y.insert(p, (top + bottom - span) / 2.0 + o[i]);
    }
    offs.insert(c, o);
  }
  // two points of one wire, which should be level before anything else (a pin is a point of its
  // own: `ddgraph` compares it whole, and it is never level with a trunk of its wire)
  let wire_of = |p: Pt| match p {
    Pt::Node(n) | Pt::Trunk(n, _) => Some(n),
    Pt::Pin(_) => None,
  };
  let trunk = |a: Pt, b: Pt| (matches!(a, Pt::Trunk(..)) || matches!(b, Pt::Trunk(..))) && wire_of(a).is_some() && wire_of(a) == wire_of(b);
  for it in 0..80 {
    let forward = it % 2 == 0;
    let range: Vec<usize> = if forward { free.clone() } else { free.iter().rev().copied().collect() };
    for c in range {
      let mut want = Vec::with_capacity(cols[c].len());
      for &p in &cols[c] {
        let (mut num, mut den) = (0.0f64, 0.0f64);
        let wl = if forward || it > 50 { 1.0 } else { 0.35 };
        let wr = if !forward || it > 50 { 1.0 } else { 0.35 };
        for (nb, w0) in [(&left, wl), (&right, wr)] {
          for &m in nb.get(&p).into_iter().flatten() {
            let w = w0 * if trunk(p, m) { 3.0 } else { 1.0 };
            num += w * y[&m];
            den += w;
          }
        }
        want.push(if den > 0.0 { num / den } else { y[&p] });
      }
      let o = &offs[&c];
      let z = isotonic(&want.iter().zip(o).map(|(w, d)| w - d).collect::<Vec<_>>());
      let hi = bottom - o.last().copied().unwrap_or(0.0);
      for ((p, v), d) in cols[c].iter().zip(z).zip(o) {
        y.insert(*p, v.max(top).min(hi) + d);
      }
    }
  }
  let at = |c: usize, p: Pt| (x0 + (x1 - x0) * c as f64 / last.max(1) as f64, y[&p]);
  let mut place: HashMap<Pt, (f64, f64)> = HashMap::new();
  for (c, col) in cols.iter().enumerate() {
    for &p in col {
      place.insert(p, at(c, p));
    }
  }
  let mut l = Layout { pos: vec![(0.0, 0.0); n], level: lvl, depth, crossings: best_x, ..Default::default() };
  for m in 0..n {
    if let Some(&q) = place.get(&Pt::Node(m)) {
      l.pos[m] = q;
    }
  }
  for &(s, _) in out_y {
    if let Some(&q) = place.get(&Pt::Pin(s)) {
      l.pins.insert(s, q);
    }
  }
  for a in right_order {
    for &b in &right[&a] {
      l.wires.push((a.sig(), place[&a], place[&b]));
    }
  }
  l
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_small_graph_is_laid_out_in_columns_with_its_wires() {
    // 0, 1 sources; 2 = f(0, 1); 3 = f(2, 0); 4 = f(3, 1)
    let preds = vec![vec![], vec![], vec![0, 1], vec![2, 0], vec![3, 1]];
    let mut iy = HashMap::new();
    iy.insert(0, 10.0);
    iy.insert(1, 30.0);
    let l = layered(&preds, 0.0, 100.0, 0.0, 40.0, Some(&iy), &[(4, 20.0)], 5.4, 2.3, 40);
    assert_eq!(l.level, vec![0, 0, 1, 2, 3]);
    assert_eq!(l.pos[0], (0.0, 10.0));
    assert!(l.pos[2].0 < l.pos[3].0 && l.pos[3].0 < l.pos[4].0, "{:?}", l.pos);
    assert!(l.pins.contains_key(&4));
    // every wire runs left to right, and the source 0 reaches 3 two columns on through a trunk
    assert!(l.wires.iter().all(|w| w.1 .0 < w.2 .0));
    assert!(l.wires.iter().filter(|w| w.0 == 0).count() >= 3);
  }
}
