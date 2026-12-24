//! The rule's network as the visuals draw it (`netDraw` of ui/tools/vis/rule.js, the main window's
//! circuit): the layout of a step, its wires and gates as a mesh tessellated once, and a style an
//! item a frame (a wire's shade by how many of the cells it is one for, its light where its shade
//! moved lately).

use std::{
  collections::HashMap,
  sync::{Arc, Mutex},
};

use super::graph;
use crate::vis::NetInfo;

/// A step's layout (`LAYOUTS` of ui/tools/mock_vis.py): its drawing's size, its scale, the pixels a
/// cell of the rows of planes, the room above, below, left and right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
  pub w: f32,
  pub h: f32,
  pub u: f32,
  pub q: f32,
  pub head: f32,
  pub foot: f32,
  pub mx: f32,
  pub right: f32,
}

impl Params {
  /// The drawing's size.
  pub fn size(self) -> egui::Vec2 {
    egui::vec2(self.w, self.h)
  }
  /// The layout drawn `w` × `h`: its gates and the rows of its planes as large as the smaller of the
  /// two ratios makes them (at most a fifth larger than the drawing's), the room beside them taken
  /// by the graph; its foot kept, which holds the levels' numbers under the graph.
  pub fn fitted(self, w: f32, h: f32) -> Params {
    let s = (w / self.w).min(h / self.h).min(1.2);
    // (the room beside the rows holds their names at the kit's sizes, whatever the scale: at the
    // left the neighbours', and in the largest layout each input's; at the right its outputs')
    let (left, right) = if self.mx > 100.0 { (72.0, 24.0) } else { (self.mx.min(44.0), 0.0) };
    Params { w, h, u: self.u * s, q: self.q * s, head: self.head * s, foot: self.foot, mx: (self.mx * s).max(left), right: (self.right * s).max(right) }
  }
}

/// The layouts of steps 2, 3 and 4.
pub const LAYOUTS: [Params; 3] = [
  Params { w: 756.0, h: 170.0, u: 0.62, q: 3.0, head: 30.0, foot: 10.0, mx: 44.0, right: 10.0 },
  Params { w: 1204.0, h: 268.0, u: 1.0, q: 4.5, head: 46.0, foot: 16.0, mx: 66.0, right: 22.0 },
  Params { w: 1780.0, h: 1040.0, u: 1.76, q: 9.0, head: 20.0, foot: 44.0, mx: 104.0, right: 44.0 },
];

/// A network laid out at a step.
#[derive(Clone, Debug, Default)]
pub struct Geo {
  pub p: Option<Params>,
  /// each gate's place, signal by signal (the inputs' are not drawn)
  pub pos: Vec<(f32, f32)>,
  /// the rows of the inputs and of the outputs
  pub in_y: Vec<f32>,
  pub out_y: Vec<f32>,
  /// a segment of a wire: the signal it carries, its two ends
  pub wires: Vec<super::graph::Segment<f32>>,
  /// where the rows of the planes stand, the inputs' and the outputs'
  pub mx: f32,
  pub ox: f32,
  /// the gates' columns' left and right, the graph's bottom
  pub gx0: f32,
  pub gx1: f32,
  pub bottom: f32,
  /// each signal's column (the inputs 0)
  pub level: Vec<usize>,
  pub depth: usize,
}

/// A network's layout at a step drawn `size` large (whole points), made once a rule, a step and a
/// size (the sizes other than the drawings' are forgotten when many have been made: a window
/// resized makes one a size it passes through).
pub fn geo(net: &NetInfo, rule: &str, key: usize, size: egui::Vec2) -> Arc<Geo> {
  type Layouts = HashMap<(String, usize, usize, u32, u32), Arc<Geo>>;
  static CACHE: Mutex<Option<Layouts>> = Mutex::new(None);
  let p = LAYOUTS[key];
  let (w, h) = (size.x.round().max(1.0) as u32, size.y.round().max(1.0) as u32);
  let own = (p.w as u32, p.h as u32);
  let id = (rule.to_string(), key, net.gates.len(), w, h);
  let mut c = CACHE.lock().expect("lock poisoned");
  let map = c.get_or_insert_with(HashMap::new);
  if let Some(g) = map.get(&id) {
    return g.clone();
  }
  if map.len() > 24 {
    map.retain(|k, _| (k.3, k.4) == (LAYOUTS[k.1].w as u32, LAYOUTS[k.1].h as u32));
  }
  // a size other than the drawing's: the drawing's layout, moved (laying it out again takes a
  // tenth of a second, and a window resized passes through many sizes)
  let g = if (w, h) == own {
    Arc::new(lay_out(net, p))
  } else {
    let base = map.entry((rule.to_string(), key, net.gates.len(), own.0, own.1)).or_insert_with(|| Arc::new(lay_out(net, p))).clone();
    Arc::new(base.fitted(w as f32, h as f32))
  };
  map.insert(id, g.clone());
  g
}

impl Geo {
  /// The layout drawn `w` × `h` ([`Params::fitted`]): the rows of the planes moved with their
  /// margins, the graph between them stretched across to the room they leave and down to the
  /// height above the foot (the levels' numbers, kept as high as they were).
  fn fitted(&self, w: f32, h: f32) -> Geo {
    let Some(p) = self.p else { return self.clone() };
    let q = p.fitted(w, h);
    let (mat0, mat1) = (32.0 * p.q, 32.0 * q.q);
    let (ox1, gx0, gx1) = (q.w - q.right - mat1, q.mx + mat1 + 16.0 * q.u, q.w - q.right - mat1 - 16.0 * q.u);
    // across: piece by piece between where the drawing's parts begin and end
    let from = [0.0, self.mx, self.mx + mat0, self.gx0, self.gx1, self.ox, self.ox + mat0, p.w];
    let to = [0.0, q.mx, q.mx + mat1, gx0, gx1, ox1, ox1 + mat1, q.w];
    let fx = |x: f32| {
      let k = (1..from.len()).find(|&k| x <= from[k]).unwrap_or(from.len() - 1);
      let (a, b) = (from[k - 1], from[k]);
      let t = if b > a { (x - a) / (b - a) } else { 0.0 };
      to[k - 1] + t * (to[k] - to[k - 1])
    };
    let ky = (q.h - q.foot - q.head) / (p.h - p.foot - p.head).max(1.0);
    let fy = |y: f32| q.head + (y - p.head) * ky;
    let at = |(x, y): (f32, f32)| (fx(x), fy(y));
    Geo {
      p: Some(q),
      pos: self.pos.iter().map(|&v| at(v)).collect(),
      in_y: self.in_y.iter().map(|&y| fy(y)).collect(),
      out_y: self.out_y.iter().map(|&y| fy(y)).collect(),
      wires: self.wires.iter().map(|&(w, a, b)| (w, at(a), at(b))).collect(),
      mx: q.mx,
      ox: ox1,
      gx0,
      gx1,
      bottom: fy(self.bottom),
      level: self.level.clone(),
      depth: self.depth,
    }
  }
}

/// The layout itself, as `pack_net` makes it: the inputs in rows a neighbour a group, the outputs'
/// rows about the middle, the gates between by `layered`, with the nodes in the order the drawings'
/// Python had them (the gates, then the inputs as first read).
fn lay_out(net: &NetInfo, p: Params) -> Geo {
  let (n_in, ng) = (net.n_in, net.gates.len());
  let args = |j: usize| {
    let (op, a, b) = net.gates[j];
    let mut v = if op == 0 || b == usize::MAX { vec![a] } else { vec![a, b] };
    v.retain(|&s| s != usize::MAX);
    v.sort_unstable();
    v.dedup();
    v
  };
  let mut order: Vec<usize> = (n_in..n_in + ng).collect();
  for j in 0..ng {
    for s in args(j) {
      if s < n_in && !order.contains(&s) {
        order.push(s);
      }
    }
  }
  let node_of: HashMap<usize, usize> = order.iter().enumerate().map(|(i, &s)| (s, i)).collect();
  let preds: Vec<Vec<usize>> = order.iter().map(|&s| if s < n_in { Vec::new() } else { args(s - n_in).iter().map(|x| node_of[x]).collect() }).collect();
  let (top, bottom) = (p.head as f64, (p.h - p.foot) as f64);
  let hgt = bottom - top;
  // the inputs: a group of rows a neighbour (c, n, e, s, w), six tenths of a row between groups
  let prefix = |n: &str| n.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
  let mut names_g: Vec<String> = Vec::new();
  for n in &net.names[..n_in] {
    let p = prefix(n);
    if !names_g.contains(&p) {
      names_g.push(p);
    }
  }
  let group = |i: usize| names_g.iter().position(|g| *g == prefix(&net.names[i])).unwrap_or(0) as f64;
  let groups = names_g.len() as f64;
  let ins = n_in as f64;
  let in_y: Vec<f64> = (0..n_in).map(|i| top + hgt * (i as f64 + 0.5 + 0.6 * group(i)) / (ins + 0.6 * (groups - 1.0))).collect();
  let outs: Vec<usize> = net.out.iter().copied().filter(|&o| o != usize::MAX).collect();
  // the outputs about the middle, .13 of the height apart, closer where there are more than six
  let step = 0.13f64.min(0.78 / outs.len().max(1) as f64);
  let mid = (outs.len().max(1) - 1) as f64 / 2.0;
  let out_y: Vec<f64> = (0..outs.len()).map(|k| top + hgt * (0.5 + step * (k as f64 - mid))).collect();
  let mat = 32.0 * p.q as f64;
  let (mx, ox) = (p.mx as f64, (p.w - p.right) as f64 - mat);
  let u = p.u as f64;
  let (gx0, gx1) = (mx + mat + 16.0 * u, ox - 16.0 * u);
  let iy: HashMap<usize, f64> = (0..n_in).filter(|s| node_of.contains_key(s)).map(|s| (node_of[&s], in_y[s])).collect();
  let oy: Vec<(usize, f64)> = outs.iter().zip(&out_y).filter(|(o, _)| node_of.contains_key(o)).map(|(o, &y)| (node_of[o], y)).collect();
  let l = graph::layered(&preds, gx0, gx1, top, bottom, Some(&iy), &oy, 5.4 * u, 2.3 * u, 40);
  let mut pos = vec![(0.0f32, 0.0f32); n_in + ng];
  let mut level = vec![0usize; n_in + ng];
  for (i, &s) in order.iter().enumerate() {
    pos[s] = (l.pos[i].0 as f32, l.pos[i].1 as f32);
    level[s] = l.level[i];
  }
  let f = |q: (f64, f64)| (q.0 as f32, q.1 as f32);
  Geo {
    p: Some(p),
    pos,
    in_y: in_y.iter().map(|&v| v as f32).collect(),
    out_y: out_y.iter().map(|&v| v as f32).collect(),
    wires: l.wires.iter().map(|&(s, a, b)| (order[s], f(a), f(b))).collect(),
    mx: mx as f32,
    ox: ox as f32,
    gx0: gx0 as f32,
    gx1: gx1 as f32,
    bottom: bottom as f32,
    level,
    depth: l.depth,
  }
}

/// How many of the 32 cells a word is one for, as the network's bands (`lvl`): none, 1 to 8, 9 to
/// 16, 17 to 24, 25 to 32.
pub fn band(v: u32) -> usize {
  let c = v.count_ones() as usize;
  if c == 0 {
    0
  } else {
    1 + ((c - 1) >> 3).min(3)
  }
}

/// What moved lately, signal by signal (the drawing's `age`, `shade`, `nu`): a signal glows where
/// it is one for a cell now and its band changed in the last `HOLD` moves of the values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ages {
  /// the word the values are of
  pub at: (i64, i64),
  pub cur: Vec<u32>,
  pub shade: Vec<u8>,
  pub age: Vec<u8>,
  pub nu: Vec<bool>,
}

/// The moves a changed band glows for.
pub const HOLD: u8 = 3;

impl Ages {
  /// The values of a new generation weighed: where any moved, each signal's band compared with
  /// the one it had (the first values, or another word's, start it afresh).
  pub fn note(&mut self, at: (i64, i64), side: &[u32]) {
    self.note_with(at, side, &|v| band(v) as u8, HOLD);
  }

  /// [`Ages::note`] with the bands `level` gives and a glow of `hold` moves.
  pub fn note_with(&mut self, at: (i64, i64), side: &[u32], level: &dyn Fn(u32) -> u8, hold: u8) {
    if self.at != at || self.cur.len() != side.len() {
      *self = Ages { at, cur: side.to_vec(), shade: side.iter().map(|&v| level(v)).collect(), age: vec![255; side.len()], nu: vec![false; side.len()] };
      return;
    }
    if side == self.cur.as_slice() {
      return;
    }
    for (i, &v) in side.iter().enumerate() {
      let k = level(v);
      self.age[i] = if k != self.shade[i] { 0 } else { self.age[i].saturating_add(1) };
      self.nu[i] = k > 0 && self.age[i] < hold;
      self.shade[i] = k;
      self.cur[i] = v;
    }
  }
}

/// A share's band (`visrule.share`): never, up to 1 %, to 10 %, to 50 %, more.
pub fn share_band(f: f64) -> usize {
  if f <= 0.0 {
    0
  } else if f <= 0.01 {
    1
  } else if f <= 0.1 {
    2
  } else if f <= 0.5 {
    3
  } else {
    4
  }
}

/// A vertex of a network's mesh: its place in pixels, its cover (the tessellator's feather at an
/// edge), and the item it belongs to, whose style the frame gives.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MVert {
  pub pos: [f32; 2],
  pub cov: f32,
  pub item: u32,
}

/// A network tessellated once: its triangles and how many items they have.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
  pub verts: Vec<MVert>,
  pub idx: Vec<u32>,
  pub items: usize,
  /// the stretches of `idx` that are hairlines, one a stroke, in order
  pub hairs: Vec<std::ops::Range<u32>>,
}

/// A gate's shape at `(x, y)` scaled by `b` (`GATE` of rule.js): AND a disc of 2.5, NOT one of 1.5,
/// OR a square of 4.4, XOR a diamond of 6.4 across.
pub fn gate_shape(op: u8, x: f32, y: f32, b: f32) -> egui::epaint::Shape {
  use egui::epaint::{pos2, Color32, Shape, Stroke};
  let w = Color32::WHITE;
  match op {
    1 => Shape::circle_filled(pos2(x, y), 2.5 * b, w),
    0 => Shape::circle_filled(pos2(x, y), 1.5 * b, w),
    2 => {
      let r = 2.2 * b;
      Shape::rect_filled(egui::epaint::Rect::from_min_max(pos2(x - r, y - r), pos2(x + r, y + r)), 0.0, w)
    }
    _ => {
      let r = 3.2 * b;
      Shape::convex_polygon(vec![pos2(x, y - r), pos2(x + r, y), pos2(x, y + r), pos2(x - r, y)], w, Stroke::NONE)
    }
  }
}

/// The items of a network's mesh: signal `s`'s wire thin (`4 s`) and thick (`4 s + 1`), its gate
/// (`4 s + 2`); after them the extra shapes, one item each.
pub fn item_wire(s: usize, thick: bool) -> u32 {
  (4 * s + thick as usize) as u32
}
pub fn item_gate(s: usize) -> u32 {
  (4 * s + 2) as u32
}

/// The network of `geo` tessellated with its top left at `at` points, `ppp` pixels a point, its
/// wires `sw` points thick at the full stroke; `extra`: more shapes, each an item of its own, of which `hairs` are
/// hairlines ([`super::pen::Brush::hairlines`]).
pub fn mesh(geo: &Geo, net: &NetInfo, at: (f32, f32), ppp: f32, sw: f32, extra: &[egui::epaint::Shape], hairs: &[usize]) -> Mesh {
  use egui::epaint::{pos2, Color32, CubicBezierShape, Shape, Stroke, TessellationOptions, Tessellator};
  let mut tess = Tessellator::new(ppp, TessellationOptions::default(), [1, 1], Vec::new());
  let ns = net.names.len();
  let mut out = Mesh { items: 4 * ns + extra.len(), ..Default::default() };
  let mut add = |shape: Shape, item: u32, out: &mut Mesh| {
    let mut m = egui::epaint::Mesh::default();
    tess.tessellate_shape(shape, &mut m);
    let base = out.verts.len() as u32;
    out.verts.extend(m.vertices.iter().map(|v| MVert { pos: [v.pos.x * ppp, v.pos.y * ppp], cov: v.color.a() as f32 / 255.0, item }));
    out.idx.extend(m.indices.iter().map(|i| base + i));
  };
  for &(s, a, b) in &geo.wires {
    let (xa, ya, xb, yb) = (a.0 + at.0, a.1 + at.1, b.0 + at.0, b.1 + at.1);
    let m = (xb - xa) / 2.0;
    for (thick, w) in [(false, 0.6 * sw), (true, 0.9 * sw)] {
      let pts = [pos2(xa, ya), pos2(xa + m, ya), pos2(xb - m, yb), pos2(xb, yb)];
      add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(w, Color32::WHITE))), item_wire(s, thick), &mut out);
    }
  }
  let u = geo.p.map_or(1.0, |p| p.u);
  for (j, &(op, _, _)) in net.gates.iter().enumerate() {
    let s = net.n_in + j;
    let (x, y) = geo.pos[s];
    add(gate_shape(op, x + at.0, y + at.1, u), item_gate(s), &mut out);
  }
  for (k, sh) in extra.iter().enumerate() {
    let from = out.idx.len() as u32;
    add(sh.clone(), (4 * ns + k) as u32, &mut out);
    if hairs.binary_search(&k).is_ok() {
      out.hairs.push(from..out.idx.len() as u32);
    }
  }
  out
}

/// The style of an item: its colour (sRGB, straight alpha) and its light.
pub type Style = ([f32; 4], f32);
