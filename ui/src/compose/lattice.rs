//! The lattice of the tiles (ui/spec.html, Scale and antialiasing; the kit's `.k-cross`): where a cell has fewer than the
//! four pixels the lattice's lines are drawn from, a cross at the corner of every tile, as the main window's drawing has it.
//!
//! A cross lies on the universe's ground: the live cells are over it, and so is all that is drawn over them. It is no mark of
//! its own but a pattern of the cells' shader, which finds out of a pixel's place whether it is on one: the card's time for a
//! frame does not go with how many are in view. The frames' thread says only which of them are there, a bit each.

use super::theme::{self, Ink};
use crate::app::{light::Crosses, view::Placed};

/// How many crosses there can be: as many as a window of 8K has, at the closest they stand ([`crate::app::light::TILE_LEAST`]).
const MOST: usize = 128 * 80;
/// What the shaders' uniform has of the crosses, in words ([`FIELDS`]).
pub const WORDS: usize = 12 + MOST / 32;
/// How many pixels a cell has at the least where the lattice's lines are drawn, and no crosses.
const LINED: f64 = 4.0;
/// How much of a cross's colour covers what it lies on (`.k-cross`: `opacity: .7`).
const COVER: f32 = 0.7;

/// How long each arm of a cross is beside its middle, in points (`--k-cross`).
pub fn arm() -> f32 {
  theme::size("--k-cross")
}

/// The crosses in the uniform of the cells' shaders. The window is cut into squares, each from where the arms of one cross begin
/// to where those of the next do: a pixel's place times `cross_per`, and `cross_x` or `cross_y` added, is the number of its
/// square and, for its fraction, how far into it the pixel lies, of which a cross takes up `cross_box` (0: there are none). Then a
/// square's side and an arm's length, in pixels, and how many squares there are across; the crosses' colour, sRGB, and its cover;
/// and a bit a square, row by row, whether its cross is there.
pub const FIELDS: &str = r#"
  cross_per: f32, cross_x: f32, cross_y: f32, cross_box: f32,
  cross_step: f32, cross_arm: f32, cross_cols: u32, cross_pad: u32,
  cross_ink: vec4f,
  cross_there: array<vec4u, 80>,
"#;

/// Whether a device pixel, by its middle, lies on a cross. Each stands on the pixels its corner's cell begins with, the first
/// whose middle is in it, across and down.
pub const WGSL: &str = r#"
fn on_cross(q: vec2f) -> bool {
  // (most rows of pixels have none, and most columns)
  let v = q.y * p.cross_per + p.cross_y;
  if (fract(v) >= p.cross_box) { return false; }
  let u = q.x * p.cross_per + p.cross_x;
  if (fract(u) >= p.cross_box) { return false; }
  // from where its corner's cell begins: on one of its two lines
  let d = fract(vec2f(u, v)) * p.cross_step - p.cross_arm;
  if (!((d.x >= 0.0 && d.x < 1.0) || (d.y >= 0.0 && d.y < 1.0))) { return false; }
  let n = u32(v) * p.cross_cols + u32(u);
  return (p.cross_there[n >> 7u][(n >> 5u) & 3u] & (1u << (n & 31u))) != 0u;
}
"#;

/// The words of [`FIELDS`] for the crosses `c` over a universe that lies on a window of `size` pixels as `p`, its edges at `edges`
/// (device pixels: left, top, right, bottom). All nothing where there are none: the lattice's lines are drawn, or two crosses
/// would meet.
pub fn words(c: Option<&Crosses>, p: &Placed, edges: [f32; 4], size: [u32; 2]) -> [u32; WORDS] {
  let mut w = [0; WORDS];
  let Some(c) = c else { return w };
  let k = p.view.level.min(62);
  let block = (1i128 << k) as f64;
  let step = c.every as f64 / block * p.cell_px;
  let arm = c.arm as f64;
  let (cols, rows) = ((size[0] as f64 / step) as usize + 2, (size[1] as f64 / step) as usize + 2);
  if p.cell_px / block >= LINED || step < 2.0 * arm + 2.0 || cols * rows > MOST {
    return w;
  }
  // where the first square's corner lies along an axis, exactly at any distance from the origin: its arms begin at or before
  // the window's edge
  let first = |from: i64, at: f64| {
    let x = at + (-(from as i128 * (1i128 << k))).rem_euclid(c.every) as f64 / block * p.cell_px;
    // (cells of whole pixels begin on one: there the middle of no pixel lies on the edge of another's place)
    let x = if step.fract() == 0.0 { (x - 0.5).ceil() } else { x };
    arm - (arm - x).rem_euclid(step)
  };
  let (x0, y0) = (first(p.view.x, p.px0), first(p.view.y, p.py0));
  // the squares along an axis whose cross's middle, a whole pixel, lies between `lo` and `hi`, on neither
  let between = |x0: f64, lo: f32, hi: f32, most: usize| {
    let mid = |n: i64| (x0 + n as f64 * step - 0.5).ceil();
    let least = |past: &dyn Fn(f64) -> bool, near: f32| (((near as f64 - x0) / step) as i64 - 2..).find(|&n| past(mid(n))).unwrap_or(0).clamp(0, most as i64) as usize;
    least(&|m| m > lo as f64, lo)..least(&|m| m >= hi as f64, hi)
  };
  let mut mark = |[l, t, r, b]: [f32; 4], there: bool| {
    let (across, down) = (between(x0, l, r, cols), between(y0, t, b, rows));
    for row in down {
      let mut n = row * cols + across.start;
      let end = (row * cols + across.end).max(n);
      while n < end {
        // (as many of a word's as the row has)
        let to = (n / 32 * 32 + 32).min(end);
        let bits = (u32::MAX >> (32 - (to - n))) << (n % 32);
        let word = &mut w[12 + n / 32];
        *word = if there { *word | bits } else { *word & !bits };
        n = to;
      }
    }
  };
  // whole or not there: an arm goes no further than the universe does; and none in a box they keep out of
  let own = edges.map(|e| (e - 0.5).ceil());
  let [l, t, r, b] = c.room;
  mark([l.max(own[0] + c.arm - 1.0), t.max(own[1] + c.arm - 1.0), r.min(own[2] - c.arm), b.min(own[3] - c.arm)], true);
  for &o in &c.out {
    mark(o, false);
  }
  let ink = Ink::chrome();
  let ink = [ink.r(), ink.g(), ink.b()].map(|v| v as f32 / 255.0);
  let into = |x0: f64| ((arm - x0) / step) as f32;
  let head = [[(1.0 / step) as f32, into(x0), into(y0), ((2.0 * arm + 1.0) / step) as f32], [step as f32, c.arm, f32::from_bits(cols as u32), 0.0], [ink[0], ink[1], ink[2], COVER]];
  for (w, v) in w.iter_mut().zip(head.as_flattened()) {
    *w = v.to_bits();
  }
  w
}
