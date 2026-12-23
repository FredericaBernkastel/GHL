//! A rule's whole circuit as the Rules window draws it (ui/spec.html, The Rules window; `rules.circuit`): the
//! network laid out in columns by depth, its inputs at the left a group a neighbour, its outputs at the right,
//! and made once into a picture: up to the largest of some 5,200 gates, with no gate and no wire left out.

use std::collections::HashMap;

use super::vis::graph;
use crate::vis::NetInfo;

/// The size it is laid out in (`GW`, `GH` of ui/tools/mock_vis.py): a picture is this at a scale.
pub const SIZE: (usize, usize) = (1780, 1040);
const TOP: f32 = 24.0;
const SIDE: f32 = 40.0;

/// Where every gate and wire of a network lies.
#[derive(Clone, Debug, Default)]
pub struct Laid {
  /// each signal's place: an input's row at the left, a gate's middle
  pub pos: Vec<(f32, f32)>,
  pub out_y: Vec<f32>,
  /// a piece of a wire: the signal it carries, and its ends
  pub wires: Vec<graph::Segment<f32>>,
  /// how large a gate may be drawn, its half side: two of a column do not touch
  pub gate: f32,
}

impl Laid {
  /// A gate's half side where a unit of the layout is `s` points: as large as its column has room for, between one
  /// point and three.
  pub fn gate_at(&self, s: f32) -> f32 {
    (self.gate * s).clamp(1.0, 3.0)
  }
}

/// The letters an input's name begins with: the neighbour it is of (`ne3`: `ne`).
pub fn neighbour(name: &str) -> &str {
  name.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// The neighbours a network reads, in the order its inputs have them.
pub fn neighbours(net: &NetInfo) -> Vec<&str> {
  let mut v: Vec<&str> = Vec::new();
  for n in &net.names[..net.n_in] {
    if !v.contains(&neighbour(n)) {
      v.push(neighbour(n));
    }
  }
  v
}

/// How far apart the gates of a column stand in a layout `h` high: so far that the fullest column takes nine tenths
/// of it, a wire that passes a column on its way having half a gate's room there.
fn apart(net: &NetInfo, h: f64) -> f64 {
  let mut last: Vec<usize> = net.level.iter().map(|&l| l as usize).collect();
  for (j, &(op, a, b)) in net.gates.iter().enumerate() {
    let at = net.level[net.n_in + j] as usize;
    for s in [a, b].into_iter().take(if op == 0 { 1 } else { 2 }).filter(|&s| s != usize::MAX) {
      last[s] = last[s].max(at);
    }
  }
  let columns = net.level.iter().max().map_or(0, |&l| l as usize) + 1;
  net.out.iter().filter(|&&o| o != usize::MAX).for_each(|&o| last[o] = columns);
  let mut full = vec![0.0f64; columns + 1];
  for (s, &l) in net.level.iter().enumerate() {
    if s >= net.n_in {
      full[l as usize] += 1.0;
    }
    (l as usize + 1..last[s]).for_each(|c| full[c] += 0.5);
  }
  (0.9 * h / full.iter().copied().fold(1.0, f64::max)).clamp(1.2, 40.0)
}

/// The network laid out in [`SIZE`]: the inputs a row each from top to bottom, the neighbours a little apart; the
/// gates in columns by depth; the outputs over the middle three fifths of the height.
pub fn lay(net: &NetInfo) -> Laid {
  let (n_in, ng) = (net.n_in, net.gates.len());
  let (x0, x1) = (SIDE as f64, SIZE.0 as f64 - SIDE as f64);
  let (top, bottom) = (TOP as f64, SIZE.1 as f64 - TOP as f64);
  let h = bottom - top;
  let groups = neighbours(net);
  let rows = n_in as f64 + 0.6 * (groups.len().max(1) - 1) as f64;
  let in_y: Vec<f64> = (0..n_in)
    .map(|i| {
      let g = groups.iter().position(|g| *g == neighbour(&net.names[i])).unwrap_or(0) as f64;
      top + h * (i as f64 + 0.5 + 0.6 * g) / rows
    })
    .collect();
  let preds: Vec<Vec<usize>> = (0..n_in + ng)
    .map(|s| {
      let Some(&(op, a, b)) = s.checked_sub(n_in).and_then(|j| net.gates.get(j)) else { return Vec::new() };
      let mut v = if op == 0 { vec![a] } else { vec![a, b] };
      v.retain(|&s| s != usize::MAX);
      v.dedup();
      v
    })
    .collect();
  // (an output that is an input as it is, or a constant, has no pin of the graph's)
  let mut pins: Vec<usize> = Vec::new();
  for &o in net.out.iter().filter(|&&o| o != usize::MAX && o >= n_in) {
    if !pins.contains(&o) {
      pins.push(o);
    }
  }
  let pin_y = |k: usize| top + h * (0.2 + 0.6 * (k as f64 + 0.5) / pins.len().max(1) as f64);
  let gap = apart(net, h);
  let iy: HashMap<usize, f64> = in_y.iter().copied().enumerate().collect();
  let oy: Vec<(usize, f64)> = pins.iter().enumerate().map(|(k, &s)| (s, pin_y(k))).collect();
  let sweeps = if ng > 1500 { 12 } else { 40 };
  let l = graph::layered(&preds, x0, x1, top, bottom, Some(&iy), &oy, gap, gap / 2.0, sweeps);
  let f = |q: (f64, f64)| (q.0 as f32, q.1 as f32);
  let out_y = net
    .out
    .iter()
    .map(|&o| match pins.iter().position(|&p| p == o) {
      Some(k) => l.pins.get(&o).map_or(pin_y(k), |p| p.1) as f32,
      None => in_y.get(o).copied().unwrap_or(SIZE.1 as f64 / 2.0) as f32,
    })
    .collect();
  Laid { pos: l.pos.iter().map(|&p| f(p)).collect(), out_y, wires: l.wires.iter().map(|&(s, a, b)| (s, f(a), f(b))).collect(), gate: gap as f32 * 0.32 }
}

/// A picture, sRGB with its cover, row by row, and a number no other one has.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
  pub id: u64,
  pub size: (usize, usize),
  pub rgba: Vec<u8>,
}

/// The pixels a unit of the layout has in a picture of `size`, and where the layout's corner lies in it: the
/// whole of it, in the middle.
pub fn fit(size: (f32, f32)) -> (f32, (f32, f32)) {
  let s = (size.0 / SIZE.0 as f32).min(size.1 / SIZE.1 as f32);
  (s, ((size.0 - s * SIZE.0 as f32) / 2.0, (size.1 - s * SIZE.1 as f32) / 2.0))
}

/// The wires' colour and the gates' (`.k-c-link.is-on`, `.k-c-node.is-on`: the glow's and the warm one), sRGB.
const WIRE: [f32; 3] = [198.0, 219.0, 224.0];
const GATE: [f32; 3] = [218.0, 139.0, 100.0];
const TICK: [f32; 3] = [108.0, 141.0, 224.0];

/// How much of a pixel a gate covers whose middle is `(dx, dy)` from it. An AND is a disc, an OR a square, an XOR a
/// diamond, a NOT a small disc.
fn cover(op: u8, dx: f32, dy: f32, r: f32) -> f32 {
  let d = match op {
    1 => dx.hypot(dy) - r,
    2 => dx.abs().max(dy.abs()) - 0.9 * r,
    3 => (dx.abs() + dy.abs() - 1.3 * r) / std::f32::consts::SQRT_2,
    _ => dx.hypot(dy) - 0.65 * r,
  };
  (0.5 - d).clamp(0.0, 1.0)
}

/// The whole network as a picture of `size` pixels, `ppp` of them a point: every wire's curve, its light added where
/// wires pass over one another, the fainter the closer they lie; a tick for each input and each output; over
/// them every gate, a point and a half across at the least.
pub fn picture(net: &NetInfo, l: &Laid, size: (u32, u32), ppp: f32) -> Picture {
  let (w, h) = (size.0 as usize, size.1 as usize);
  let (s, (ox, oy)) = fit((w as f32, h as f32));
  let at = |(x, y): (f32, f32)| (ox + x * s, oy + y * s);
  let mut light = vec![0.0f32; w * h];
  // (how much of the picture the wires would cover, side by side, says how light each is: a few stand clear, and
  // where there are many their number shows)
  let covered = s * l.wires.iter().map(|&(_, a, b)| (b.0 - a.0).hypot(b.1 - a.1)).sum::<f32>() / (w * h).max(1) as f32;
  let a = (0.12 / covered.max(1e-6).sqrt()).clamp(0.08, 0.5);
  for &(_, from, to) in &l.wires {
    let ((xa, ya), (xb, yb)) = (at(from), at(to));
    let m = (xb - xa) / 2.0;
    let len = (xb - xa).hypot(yb - ya);
    let n = (2.0 * ((xb - xa).abs() + (yb - ya).abs())).max(2.0) as usize;
    // (so much light a step that a pixel's length of the curve has `a` in all)
    let each = a * len / n as f32;
    for i in 0..=n {
      let t = i as f32 / n as f32;
      let u = 1.0 - t;
      let x = u * u * u * xa + 3.0 * u * u * t * (xa + m) + 3.0 * u * t * t * (xb - m) + t * t * t * xb - 0.5;
      let y = u * u * u * ya + 3.0 * u * u * t * ya + 3.0 * u * t * t * yb + t * t * t * yb - 0.5;
      let (xi, yi) = (x.floor(), y.floor());
      let (fx, fy) = (x - xi, y - yi);
      for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let (px, py) = (xi as i64 + dx, yi as i64 + dy);
        if (0..w as i64).contains(&px) && (0..h as i64).contains(&py) {
          light[py as usize * w + px as usize] += each * k;
        }
      }
    }
  }
  let mut rgba = vec![0u8; 4 * w * h];
  // a colour over what is there by its cover, the result not multiplied by its own
  let over = |px: &mut [u8], c: [f32; 3], k: f32| {
    let was = px[3] as f32 / 255.0;
    let now = k + was * (1.0 - k);
    if now > 0.0 {
      for (p, c) in px[..3].iter_mut().zip(c) {
        *p = ((c * k + *p as f32 * was * (1.0 - k)) / now).round() as u8;
      }
      px[3] = (255.0 * now).round() as u8;
    }
  };
  for (i, &v) in light.iter().enumerate().filter(|(_, &v)| v > 0.0) {
    over(&mut rgba[4 * i..4 * i + 4], WIRE, v.min(1.0));
  }
  // the inputs' ticks and the outputs', twelve long at either side
  let mut tick = |x0: f32, y: f32| {
    let ((x0, y), (x1, _)) = (at((x0, y)), at((x0 + 12.0, y)));
    for x in x0.round() as usize..(x1.round() as usize).min(w) {
      let i = 4 * ((y as usize).min(h.saturating_sub(1)) * w + x);
      over(&mut rgba[i..i + 4], TICK, 0.8);
    }
  };
  l.pos[..net.n_in].iter().for_each(|p| tick(14.0, p.1));
  l.out_y.iter().for_each(|&y| tick(SIZE.0 as f32 - 26.0, y));
  let r = l.gate_at(s / ppp) * ppp;
  for (&p, &(op, _, _)) in l.pos[net.n_in..].iter().zip(&net.gates) {
    let (x, y) = at(p);
    let reach = (1.5 * r).ceil() as i64 + 1;
    for py in (y as i64 - reach).max(0)..(y as i64 + reach + 1).min(h as i64) {
      for px in (x as i64 - reach).max(0)..(x as i64 + reach + 1).min(w as i64) {
        let k = cover(op, px as f32 + 0.5 - x, py as f32 + 0.5 - y, r);
        let i = 4 * (py as usize * w + px as usize);
        over(&mut rgba[i..i + 4], GATE, k);
      }
    }
  }
  static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
  Picture { id: MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed), size: (w, h), rgba }
}

/// What a point of the layout is over, `reach` round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
  /// a gate, by its signal
  Gate(usize),
  Input(usize),
  /// a plane of the next state
  Output(usize),
}

pub fn over(net: &NetInfo, l: &Laid, (x, y): (f32, f32), reach: f32) -> Option<Over> {
  let gate = (net.n_in..l.pos.len()).map(|s| (s, (l.pos[s].0 - x).hypot(l.pos[s].1 - y))).min_by(|a, b| a.1.total_cmp(&b.1));
  if let Some((s, _)) = gate.filter(|g| g.1 <= reach) {
    return Some(Over::Gate(s));
  }
  // (an input and an output by their rows, in the margin beside them and in the names' gutter past it)
  let nearest = |ys: &mut dyn Iterator<Item = f32>| ys.map(|v| (v - y).abs()).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map(|r| r.0);
  if x < SIDE {
    return nearest(&mut l.pos[..net.n_in].iter().map(|p| p.1)).map(Over::Input);
  }
  if x > SIZE.0 as f32 - SIDE {
    return nearest(&mut l.out_y.iter().copied()).map(Over::Output);
  }
  None
}

/// A signal's name: an input's, a gate's, or that it is a constant.
fn name(net: &NetInfo, s: usize) -> &str {
  net.names.get(s).map_or("a constant", String::as_str)
}

impl Over {
  /// What it is, in words.
  pub fn words(self, net: &NetInfo) -> String {
    match self {
      Over::Gate(s) => {
        let (op, a, b) = net.gates[s - net.n_in];
        let of = if op == 0 { name(net, a).to_string() } else { format!("{} and {}", name(net, a), name(net, b)) };
        let out = net.output(s).map_or(String::new(), |k| format!("; plane {k} of the next state"));
        format!("{}: {} of {of}, in column {}{out}", name(net, s), ["NOT", "AND", "OR", "XOR"][op as usize], net.level[s])
      }
      Over::Input(s) => {
        let n = name(net, s);
        let who = neighbour(n);
        let of = if who == "c" { "the cell itself".to_string() } else { format!("the neighbour {who}") };
        format!("{n}: plane {} of {of}", &n[who.len()..])
      }
      Over::Output(k) => match net.out[k] {
        usize::MAX => format!("plane {k} of the next state: always 0"),
        s => format!("plane {k} of the next state: {}", name(net, s)),
      },
    }
  }
  /// The signal it is of, whose wires are lit with it (`None`: a constant), and those it is made of.
  pub fn signals(self, net: &NetInfo) -> (Option<usize>, Vec<usize>) {
    match self {
      Over::Gate(s) => {
        let (op, a, b) = net.gates[s - net.n_in];
        (Some(s), [a, b].into_iter().take(if op == 0 { 1 } else { 2 }).filter(|&x| x != usize::MAX).collect())
      }
      Over::Input(s) => (Some(s), Vec::new()),
      Over::Output(k) => (Some(net.out[k]).filter(|&s| s != usize::MAX), Vec::new()),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn net(rule: &str) -> NetInfo {
    let r = ghl::Rule::named(rule).unwrap();
    crate::app::visuals::net_info(&r, r.network().unwrap())
  }

  /// (a circuit of thousands of gates: each reads two of the signals made shortly before it, as a compiler leaves them)
  /// spec: rules.circuit
  #[test]
  fn a_circuit_of_five_thousand_gates_is_laid_out_and_drawn_whole() {
    let mut n = net("Hutton32b");
    let (n_in, count) = (n.n_in, 5200);
    let mut seed = 7u64;
    let mut any = |below: usize| {
      seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
      (seed >> 33) as usize % below
    };
    n.names.truncate(n_in);
    n.level.truncate(n_in);
    n.gates.clear();
    for j in 0..count {
      let s = n_in + j;
      let (a, b) = (s - 1 - any(s.min(240)), s - 1 - any(s.min(240)));
      n.gates.push((1 + (j % 3) as u8, a, b));
      n.level.push(1 + n.level[a].max(n.level[b]));
      n.names.push(format!("t{j}"));
    }
    n.out = (0..5).map(|k| n_in + count - 1 - k).collect();
    let (l, took) = crate::work::timed(|| lay(&n));
    println!("{} columns, {} pieces of wire, laid out in {took:.1} s", n.depth(), l.wires.len());
    let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
    assert!(l.pos.len() == n_in + count && l.pos.iter().all(|p| (0.0..=w).contains(&p.0) && (0.0..=h).contains(&p.1)));
    let size = (442, 258);
    let p = picture(&n, &l, size, 1.0);
    let (s, (ox, oy)) = fit((size.0 as f32, size.1 as f32));
    let lit = l.pos[n_in..].iter().filter(|&&(x, y)| p.rgba[4 * ((oy + y * s) as usize * p.size.0 + (ox + x * s) as usize) + 3] > 120).count();
    assert_eq!(lit, count, "every gate has its pixels");
    // (it is done on a thread beside the universe, once a rule read)
    assert!(took < 60.0, "{took:.1} s");
  }

  #[test]
  fn every_gate_and_every_input_has_its_place_and_every_wire_goes_from_what_it_carries() {
    for rule in ["JvN29", "Hutton32b"] {
      let n = net(rule);
      let l = lay(&n);
      assert_eq!(l.pos.len(), n.n_in + n.gates.len());
      let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
      assert!(l.pos.iter().all(|p| (SIDE - 1.0..=w - SIDE + 1.0).contains(&p.0) && (TOP - 1.0..=h - TOP + 1.0).contains(&p.1)), "{rule}");
      // a gate stands right of what it reads
      for (j, &(op, a, b)) in n.gates.iter().enumerate() {
        for s in [a, b].into_iter().take(if op == 0 { 1 } else { 2 }).filter(|&s| s != usize::MAX) {
          assert!(l.pos[s].0 < l.pos[n.n_in + j].0, "{rule}: gate {j} reads {s}");
        }
      }
      // every gate's operands reach it: some piece of a wire that carries each ends at it
      for (j, &(op, a, b)) in n.gates.iter().enumerate() {
        let at = l.pos[n.n_in + j];
        for s in [a, b].into_iter().take(if op == 0 { 1 } else { 2 }).filter(|&s| s != usize::MAX) {
          assert!(l.wires.iter().any(|w| w.0 == s && (w.2 .0 - at.0).abs() < 1.0 && (w.2 .1 - at.1).abs() < 1.0), "{rule}: signal {s} into gate {j}");
        }
      }
      // and the picture has each of them, at any size
      for size in [(452u32, 262u32), (1300, 700)] {
        let p = picture(&n, &l, size, 1.0);
        let (s, (ox, oy)) = fit((size.0 as f32, size.1 as f32));
        for &(x, y) in &l.pos[n.n_in..] {
          let (px, py) = ((ox + x * s) as usize, (oy + y * s) as usize);
          assert!(p.rgba[4 * (py * p.size.0 + px) + 3] > 120, "{rule}: a gate at {x}, {y} of {size:?}");
        }
      }
      // what is under a point says what it is, and what it is made of
      let g = n.n_in + 7;
      let o = over(&n, &l, l.pos[g], 6.0).unwrap();
      assert_eq!(o, Over::Gate(g));
      assert!(o.words(&n).starts_with(&format!("{}: ", n.names[g])), "{}", o.words(&n));
      assert_eq!(over(&n, &l, (20.0, l.pos[0].1), 6.0).unwrap().words(&n), "c0: plane 0 of the cell itself");
      let last = over(&n, &l, (SIZE.0 as f32 - 5.0, l.out_y[0]), 6.0).unwrap();
      assert_eq!(last, Over::Output(0));
      assert_eq!(last.signals(&n).0, Some(n.out[0]));
    }
  }
}
