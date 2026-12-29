//! The program's own drawing, in egui's pass and in egui's order: the universe's cells under
//! everything, the sparks over them, and the slots' numbers where the chrome left them
//! (ui/spec.html, How it is built and held: the toolkit; Light; Scale and antialiasing). What they
//! draw is in [`Resources`], which the frame's thread (or a test) fills with [`Resources::upload`]
//! and [`Resources::encode`] before each render.
//!
//! A frame is lit in two steps. A compute pass goes over the frame's cells (or, zoomed out, its
//! blocks): it reads each one's state from wherever the frame is (on the device through
//! [`ghl::frame_wgsl`], or sent from the host), compares it with the state the same cell had in
//! the frame drawn before, and keeps how long ago it changed; it sums the frame's light for the
//! mean limit and gives off sparks. Then the fragment shader draws each pixel: its cell's colour
//! from the rule's palette in linear light, raised by the afterglow while the cell glows, the
//! mean of the cells it covers where a pixel stands for many or for a fraction of one, the lattice
//! between large cells, and the whole held under the mean limit and the peak.

use std::{
  collections::HashMap,
  sync::{mpsc, Arc, Mutex, OnceLock, RwLock, RwLockWriteGuard, Weak},
};

use egui::{PaintCallbackInfo, Rect};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use ghl::live::{Frame, Pixels, View};

use super::{
  chrome::{Face, FaceId, SlotPlace},
  cover::Cover,
};
use crate::app::{
  light::{IconUpload, LightStats, Lighting, LIT},
  scene::{Dynamic, Marked, Slot},
  view::Placed,
};

/// How the target wants its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
  /// linear light, the target encodes (an `*Srgb` format) or keeps it (scRGB, `Rgba16Float`)
  Linear,
  /// sRGB-encoded values written as they are (a plain `Unorm` target)
  Gamma,
}

impl Encoding {
  pub fn of(format: wgpu::TextureFormat) -> Encoding {
    if format.is_srgb() || matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rgba32Float) {
      Encoding::Linear
    } else {
      Encoding::Gamma
    }
  }
}

/// A rule's colours, sRGB, one a state.
pub type Palette = Arc<Vec<[u8; 4]>>;

/// What one frame draws: the session's frame and how it lies on the viewport, the palette, how it
/// is lit, the slots' texts.
#[derive(Clone)]
pub struct Live {
  pub frame: Arc<Frame>,
  /// where its view's cells lie on the window
  pub placed: Placed,
  /// the corner of the window the universe is drawn in, in device pixels (left, top, width,
  /// height), where a visual has the middle (`vis.middle`); else it has all of the window. What of
  /// `dynamic` lies over the cells is from its upper left corner
  pub corner: Option<[u32; 4]>,
  /// the rule's colours, sRGB
  pub palette: Palette,
  pub light: Lighting,
  /// the rule's icons at the size the cells are drawn, where they are drawn
  pub icons: Option<Arc<IconUpload>>,
  pub dynamic: Dynamic,
  /// the overlays shown, in the order they are drawn
  pub overlays: Vec<super::overlay::OverlayDraw>,
  /// the visuals open, their pictures and their light (phase 4)
  pub visuals: Vec<crate::app::visuals::VisDraw>,
  pub pics: Option<Arc<super::vis::Pics>>,
  pub vis_light: super::vis::Light,
  /// what of the mark read is drawn beside them: its tip, the probe's reading
  pub reads: super::vis::marks::Reads,
  /// the cells the gate picked is one for, marked over the viewport
  pub gate: Option<super::gate::GateMask>,
  /// the pattern in hand, over them
  pub hand: Option<super::hand::InHand>,
}

/// The sparks kept at once: a ring, the oldest written over.
const SPARKS: u64 = 16384;
/// The longest the frame's light goes without being summed, where a frame is drawn: at 500 frames
/// a second a frame in eight comes sooner (app seconds).
const SUMS_EVERY: f64 = 1.0 / 64.0;
/// The most of a zoomed-out frame sent to the device in one draw: on this machine a copy goes at
/// some 5 GB/s (`examples/uploadbench.rs`), so some 0.4 ms of the frame's 2.
pub const PART: u64 = 2 << 20;

/// Let go of a frame: where this is its last holder and `later` is given, it is dropped on the
/// thread at the other end (the platform's). A zoomed-out frame is tens of megabytes, and giving
/// them back to the system takes a thread a millisecond or more, which the frame's thread does
/// not have.
pub fn let_go(f: Arc<Frame>, later: Option<&mpsc::Sender<Arc<Frame>>>) {
  if let (1, Some(tx)) = (Arc::strong_count(&f), later) {
    let _ = tx.send(f);
  }
}

/// A zoomed-out frame too large to send in one draw, as the runs of words it is sent as: its
/// live counts, then (with colours) their mean colours.
fn sent_in_parts(f: &Frame) -> Option<[&[u32]; 2]> {
  if f.gpu.is_some() {
    return None;
  }
  match &f.pixels {
    Pixels::Counts(c) if c.len() as u64 * 4 > PART => Some([c.as_slice(), &[]]),
    Pixels::Colours { live, mean } if (live.len() + mean.len()) as u64 * 4 > PART => Some([live.as_slice(), mean.as_slice()]),
    _ => None,
  }
}

/// Sparks given off a frame at most: the chance a changed cell gives one off is cut to it.
const SPARK_BUDGET: f32 = 600.0;
/// A spark's life, in seconds.
pub const SPARK_LIFE: f32 = 0.5;

/// How the ground's ramp comes to the eight bits of a display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ramp {
  /// as the program shows it: its steps of a level broken up by an ordered dither
  Dithered,
  /// in its steps, as the tests' kept pictures have it: lossless WebP packs a dither badly
  Plain,
}

/// The kit's ground (`.k-ground`: `radial-gradient(ellipse 80% 78% at 50% 42%, --c-ramp0 0%,
/// #020C14 55%, --c-ramp1 100%)`), as WGSL: `ground_srgb` the ramp's colour at a device pixel of a
/// window `size` pixels, mixed on sRGB values as CSS mixes a gradient, and `ground_lin` the same
/// in linear light. What an empty cell and the space past the pattern stand on, where the ground
/// is on; the halo reads it too, to lie over it as the drawing composites the two.
pub fn ground_wgsl(ramp: Ramp) -> String {
  use super::theme::color;
  let v = |c: egui::Color32| format!("vec3f({:.6}, {:.6}, {:.6})", c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
  let (c0, c1, c2) = (v(color("--c-ramp0")), v(egui::Color32::from_rgb(0x02, 0x0c, 0x14)), v(color("--c-ramp1")));
  let dither = match ramp {
    Ramp::Dithered => "1.0",
    Ramp::Plain => "0.0",
  };
  format!(
    r#"
// an ordered dither of under half a level of eight bits, by the device pixel: the ramp in steps of
// a level would show its steps as rings, and the drawings' browser dithers it too
fn ground_dither(q: vec2f) -> f32 {{
  var m = array<f32, 16>(0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
  let i = vec2u(vec2i(floor(q)) & vec2i(3));
  return {dither} * ((m[i.y * 4u + i.x] + 0.5) / 16.0 - 0.5) / 255.0;
}}
fn ground_srgb(q: vec2f, size: vec2f) -> vec3f {{
  let t = length(vec2f((q.x - 0.5 * size.x) / (0.80 * size.x), (q.y - 0.42 * size.y) / (0.78 * size.y)));
  var s = mix({c1}, {c2}, clamp((t - 0.55) / 0.45, 0.0, 1.0));
  if (t < 0.55) {{ s = mix({c0}, {c1}, t / 0.55); }}
  return max(s + vec3f(ground_dither(q)), vec3f(0.0));
}}
fn srgb_to_lin(s: vec3f) -> vec3f {{ return select(pow((s + 0.055) / 1.055, vec3f(2.4)), s / 12.92, s <= vec3f(0.04045)); }}
fn ground_lin(q: vec2f, size: vec2f) -> vec3f {{ return srgb_to_lin(ground_srgb(q, size)); }}
"#
  )
}

/// What every shader of the cells reads: one uniform, these, then the crosses' ([`super::lattice::FIELDS`]) and the dust's.
fn p_wgsl() -> String {
  format!("struct P {{{P_FIELDS}{}{}}}\n", super::lattice::FIELDS, super::dust::FIELDS)
}

const P_FIELDS: &str = r#"
  mode: u32, w: u32, h: u32, encode: u32,
  px0: f32, py0: f32, cell: f32, paper: f32,
  level: u32, flags: u32, sx: i32, sy: i32,
  pw: u32, ph: u32, ncard: u32, frame: u32,
  dt: f32, fall: f32, peak: f32, gain: f32,
  limit: f32, vw: f32, vh: f32, spark_p: f32,
  paper_nits: f32, dpx: f32, dpy: f32, now: f32,
  // (the number of the last new frame, in 28 bits: what `chg` marks its entries by)
  gx: i32, gy: i32, life: f32, fresh: u32,
  line: vec4f,
  // where the frame before's cells and this frame's begin in the history; where a zoomed-out
  // frame's colours begin in the host's buffer
  ob: u32, nb: u32, dfall: u32, cn: u32,
  // the blend's cells and generations; the icons' side; the rule's states
  nblend: u32, bgen: u32, isize: u32, states: u32,
  // the changed cells' overlay: its colour in linear light, its strength
  mark: vec4f,
  // the universe's edges, in device pixels: left, top, right, bottom
  edge: vec4f,
  // where the universe is drawn, in device pixels: left, top, right, bottom; all of the window, or
  // the corner of it in a visual that has the middle
  win: vec4f,
"#;

/// How a cell is lit, for the shaders that read the palette. A cell's history is one word: its
/// state (zoomed out, its block's share of live cells in 65,536ths) in the low sixteen bits, how
/// far it has fallen back since it changed in the twelve above (4,095: all the way), and how much
/// of it changed in the top four (a block's share as a power of two: 15 is all of it).
const COMMON_WGSL: &str = r#"
const LIT: f32 = __LIT__;

// how bright a cell that changed still is, 1 in the frame it changed, 0 after the fall
fn fall_of(e: u32) -> f32 {
  let t = 1.0 - f32((e >> 16u) & 0xfffu) / 4095.0;
  return t * t;
}

// how much of the cell or block changed
fn amount_of(e: u32) -> f32 {
  let a = e >> 28u;
  if (p.mode >= 2u) { return select(exp2(f32(a) - 15.0), 0.0, a == 0u); }
  return f32(a) / 15.0;
}

// as bright as a cell glows: five times its light at paper white, or until its strongest
// primary reaches the peak, all three raised by one factor
fn lit_of(w: vec3f) -> vec3f {
  let m = max(w.r, max(w.g, w.b));
  if (m <= 0.0) { return w; }
  return w * clamp(p.peak / m, 1.0, LIT);
}

// the light of a cell of state `x` (or a block of `x` live cells, of colour `m`: the mean of its
// live cells' colours, or the first state's) with history `e`, in multiples of paper white
fn light_of(x: u32, m: vec3f, e: u32) -> vec3f {
  let glow = (p.flags & 1u) != 0u;
  let two = (p.flags & 32u) != 0u;
  if (p.mode >= 2u) {
    let base = m * min(f32(x) / pow(4.0, f32(p.level)) * p.gain, 1.0);
    if (!glow || (pal[1].a < 0.5 && pal[0].a < 0.5)) { return base; }
    let w = select(m, vec3f(1.0), two);
    return base + min(amount_of(e) * p.gain, 1.0) * max(lit_of(w) - m, vec3f(0.0)) * fall_of(e);
  }
  let s = x & 255u;
  let c = pal[s].rgb;
  if (!glow || pal[s].a < 0.5) { return c; }
  let w = select(c, vec3f(1.0), two);
  return c + (lit_of(w) - c) * fall_of(e) * amount_of(e);
}

"#;

/// A light in one word, as the compute pass keeps a cell's for the fragment shader: nine bits a
/// primary and an exponent they share (a two-hundredth of the strongest primary at the worst). A cell
/// of the first state in its colour alone has a word of its own, which no light packs to: the ground
/// shows in its place.
const LIGHT_WORD_WGSL: &str = r#"
const EMPTY: u32 = 0xffffffffu;
fn pack9e5(c: vec3f) -> u32 {
  let m = max(c.r, max(c.g, c.b));
  if (m < 1e-6) { return 0u; }
  let e = clamp(floor(log2(m)) + 1.0, -15.0, 16.0);
  let s = exp2(e - 9.0);
  let q = min(round(max(c, vec3f(0.0)) / s), vec3f(511.0));
  return u32(q.r) | (u32(q.g) << 9u) | (u32(q.b) << 18u) | (u32(e + 15.0) << 27u);
}
fn unpack9e5(v: u32) -> vec3f {
  let s = exp2(f32(v >> 27u) - 15.0 - 9.0);
  return vec3f(f32(v & 511u), f32((v >> 9u) & 511u), f32((v >> 18u) & 511u)) * s;
}
"#;

/// A colour in linear light, in multiples of paper white, as the target wants it.
const OUT_WGSL: &str = r#"
fn out(c: vec3f) -> vec4f {
  if (p.encode == 0u) { return vec4f(c * p.paper, 1.); }
  // to sRGB, clipped at paper white
  let x = clamp(c, vec3f(0.), vec3f(1.));
  let lo = x * 12.92;
  let hi = 1.055 * pow(x, vec3f(1. / 2.4)) - 0.055;
  return vec4f(select(hi, lo, x <= vec3f(0.0031308)), 1.);
}
"#;

/// A frame on the device, its states gathered into the host's buffer for the compute pass, four
/// a word, each row padded to a whole number of words. A workgroup takes a tile of 8 rows by 32
/// cells, as the fragment shader's quads used to: neighbours walk the same nodes of the tree.
const GATHER_WGSL: &str = r#"
@group(1) @binding(0) var<uniform> p: P;
@group(1) @binding(1) var<storage, read_write> host: array<u32>;
@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) g: vec3u) {
  let words = (p.w + 3u) / 4u;
  if (g.x >= words || g.y >= p.h) { return; }
  var word = 0u;
  for (var b = 0u; b < 4u; b++) {
    let i = g.x * 4u + b;
    if (i < p.w) { word |= (ghl_state(i32(i), i32(g.y)) & 0xffu) << (b * 8u); }
  }
  host[g.y * words + g.x] = word;
}
"#;

/// The same of a frame of the GPU's dense grid (`ghl::FrameLayout::Cells`: a word of the grid holds 32
/// cells of a row in one of their bit-planes): a thread takes 32 cells, a word or two of each plane,
/// where the gather above takes a cell's bits one at a time, in two thirds of its time.
const GATHER_PLANES_WGSL: &str = r#"
@group(1) @binding(0) var<uniform> p: P;
@group(1) @binding(1) var<storage, read_write> host: array<u32>;
// plane k of group `x32` (32 cells; the grid's own first and last are empty) of row y, nothing outside
// the grid
fn plane(x32: i32, y: i32, k: u32) -> u32 {
  if (x32 < 0 || y < 0 || u32(x32) + 1u >= ghl_frame.p4 || u32(y) >= ghl_frame.p5) { return 0u; }
  return ghl_grid[(u32(y) * ghl_frame.p4 + u32(x32) + 1u) * ghl_frame.planes + k];
}
@compute @workgroup_size(8, 8)
fn gather_planes(@builtin(global_invocation_id) g: vec3u) {
  let words = (p.w + 3u) / 4u;
  let first = g.x * 8u;
  if (first >= words || g.y >= p.h) { return; }
  let x = i32(g.x * 32u) + ghl_frame.ox;
  let y = i32(g.y) + ghl_frame.oy;
  let bit = u32(x & 31);
  var cells: array<u32, 8>;
  for (var k = 0u; k < ghl_frame.planes; k++) {
    var v = plane(x >> 5u, y, k) >> bit;
    if (bit != 0u) { v |= plane((x >> 5u) + 1, y, k) << (32u - bit); }
    // four cells a word, a byte each: their four bits of the plane spread to the bytes
    for (var w = 0u; w < 8u; w++) { cells[w] |= ((((v >> (4u * w)) & 15u) * 0x204081u) & 0x01010101u) << k; }
  }
  for (var w = 0u; w < 8u && first + w < words; w++) { host[g.y * words + first + w] = cells[w]; }
}
"#;

/// The compute pass: each cell's state against the frame before, the frame's light, sparks.
const UPDATE_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<storage, read> pal: array<vec4f, 256>;
@group(0) @binding(2) var<storage, read> host: array<u32>;
@group(0) @binding(3) var<storage, read_write> hist: array<u32>;
// light, changed and area are this frame's, and so is dense, the most live cells a block of it in the
// window has (of a frame of single cells, 1 where one lives);
// most is the largest share of the viewport that changed in a frame since the stats were last read,
// in 65,536ths
struct Stats { light: atomic<u32>, changed: atomic<u32>, area: atomic<u32>, dense: atomic<u32>, scale: f32, mean: f32, head: atomic<u32>, most: atomic<u32> }
struct Spark { a: vec4f, b: vec4f }
struct Shared { st: Stats, sparks: array<Spark> }
@group(0) @binding(4) var<storage, read_write> sh: Shared;
// each cell's light, as the fragment shader reads it, in a word
@group(0) @binding(5) var<storage, read_write> lights: array<u32>;
// the blend: a changed cell's index and its count, two words each
@group(0) @binding(6) var<storage, read> blend: array<u32>;
// what changed at the last new frame, an entry a word: the frame's number, and under it in the low
// four bits its share as a power of two. An entry of another number did not change then, and is not
// written; kept while the same frame is drawn again
@group(0) @binding(7) var<storage, read_write> chg: array<u32>;
const N_SPARKS: u32 = __SPARKS__u;

// the state of a cell, four a word (cut on the host, row after row; gathered on the device, each
// row padded to whole words), or the count of a block, one a word
fn value_at(i: u32, j: u32) -> u32 {
  if (p.mode >= 2u) { return host[j * p.w + i]; }
  let k = select(j * p.w + i, j * ((p.w + 3u) & ~3u) + i, p.mode == 0u);
  return (host[k >> 2u] >> ((k & 3u) * 8u)) & 0xffu;
}

// the pixels of the viewport the cell covers
fn area_of(i: u32, j: u32) -> f32 {
  let x0 = max(p.px0 + f32(i) * p.cell, p.win.x);
  let x1 = min(p.px0 + f32(i + 1u) * p.cell, p.win.z);
  let y0 = max(p.py0 + f32(j) * p.cell, p.win.y);
  let y1 = min(p.py0 + f32(j + 1u) * p.cell, p.win.w);
  return max(x1 - x0, 0.0) * max(y1 - y0, 0.0);
}

fn hash(x: u32) -> u32 {
  var h = x * 747796405u + 2891336453u;
  h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
  return (h >> 22u) ^ h;
}
fn rnd(a: u32, b: u32, c: u32) -> f32 { return f32(hash(a ^ hash(b ^ hash(c))) & 0xffffffu) / 16777216.0; }

// the workgroup's sums, a tree of them, and its largest count (atomics in the workgroup took DirectX 12's device down)
var<workgroup> red: array<vec4f, 256>;

@compute @workgroup_size(16, 16)
fn update(@builtin(global_invocation_id) g: vec3u, @builtin(local_invocation_index) li: u32) {
  // the cell's light times its pixels, the pixels that changed, the pixels; a block's live cells
  var acc = vec4f(0.0);
  if (g.x < p.w && g.y < p.h) {
    let i = g.x;
    let j = g.y;
    let v = value_at(i, j);
    // a block's share of live cells in 65,536ths: what is compared from frame to frame
    let v16 = select(v & 0xffffu, u32(round(min(f32(v) / pow(4.0, f32(p.level)), 1.0) * 65535.0)), p.mode >= 2u);
    let pi = i32(i) + p.sx;
    let pj = i32(j) + p.sy;
    let fresh = (p.flags & 2u) != 0u || pi < 0 || pj < 0 || u32(pi) >= p.pw || u32(pj) >= p.ph;
    var fall = 4095u;
    var amount = 0u;
    var changed = false;
    var before = 0u;
    if (!fresh) {
      let o = hist[p.ob + u32(pj) * p.pw + u32(pi)];
      before = o;
      fall = min(((o >> 16u) & 0xfffu) + p.dfall, 4095u);
      amount = o >> 28u;
      let was = o & 0xffffu;
      if (was != v16) {
        changed = true;
        fall = 0u;
        // a block's share that changed, as a power of two
        let d = abs(f32(v16) - f32(was)) / 65535.0;
        amount = select(15u, u32(clamp(15.0 + floor(log2(d)), 1.0, 15.0)), p.mode >= 2u);
      }
    }
    let e = v16 | (fall << 16u) | (amount << 28u);
    // Where the view stands, the history is written over itself, and an entry that stands as it was
    // is left as it is, with its light: most of a frame's cells, and most of what the pass would
    // write (three words a cell, 44 MB a frame at a cell a pixel).
    let still = (p.flags & 32768u) != 0u && e == before;
    if (!still) { hist[p.nb + j * p.w + i] = e; }
    if (changed && (p.flags & 2048u) != 0u) { chg[j * p.w + i] = (p.fresh << 4u) | max(amount, 1u); }
    // (its light is made of more than its history: what else changed has every one lit anew)
    let relit = !still || (p.flags & 65536u) != 0u;
    if (relit || (p.flags & 256u) != 0u) {
      let a = area_of(i, j);
      // a block's colour: the mean of its live cells' (a rule of many states), else the first state's
      let m = select(pal[1].rgb, unpack9e5(host[p.cn + j * p.w + i]), p.mode == 3u);
      let l = light_of(v, m, e);
      // lit once, here: the fragment shader reads it (a cell lit there several times over took
      // DirectX 12's device down)
      if (relit) { lights[j * p.w + i] = select(pack9e5(l), EMPTY, v == 0u && p.mode < 2u && all(l == pal[0].rgb)); }
      // its light, its pixels where it is lit (half way and more to its glow), its pixels
      acc = vec4f(dot(l, vec3f(0.2126, 0.7152, 0.0722)) * a, select(0.0, a, fall_of(e) * amount_of(e) > 0.5 && (p.flags & 1u) != 0u), a, select(0.0, select(f32(v != 0u), f32(v), p.mode >= 2u), a > 0.0));
      if (changed && (p.flags & 16u) != 0u && a > 0.0) {
        let s = select(v & 255u, 1u, p.mode >= 2u);
        if ((pal[s].a > 0.5 || p.mode >= 2u) && rnd(i, j, p.frame) < p.spark_p) {
          let k = atomicAdd(&sh.st.head, 1u) % N_SPARKS;
          let ang = rnd(j, i, p.frame + 7u) * 6.2831853;
          let speed = 40.0 + 80.0 * rnd(i + 3u, j, p.frame);
          var w = select(pal[s].rgb, vec3f(1.0), (p.flags & 32u) != 0u);
          if (max(w.r, max(w.g, w.b)) <= 0.0) { w = vec3f(1.0); }
          sh.sparks[k].a = vec4f(p.px0 + (f32(i) + 0.5) * p.cell, p.py0 + (f32(j) + 0.5) * p.cell, cos(ang) * speed, sin(ang) * speed);
          sh.sparks[k].b = vec4f(lit_of(w), p.now);
        }
      }
    }
  }
  // the frame's sums, a frame in eight: the mean limit and the guard against flashing are read
  // from them, and the scale they give holds until the next
  if ((p.flags & 256u) == 0u) { return; }
  red[li] = acc;
  workgroupBarrier();
  for (var s = 128u; s > 0u; s >>= 1u) {
    if (li < s) { red[li] = vec4f(red[li].xyz + red[li + s].xyz, max(red[li].w, red[li + s].w)); }
    workgroupBarrier();
  }
  if (li == 0u) {
    atomicAdd(&sh.st.light, u32(red[0].x * 16.0));
    atomicAdd(&sh.st.changed, u32(red[0].y));
    atomicAdd(&sh.st.area, u32(red[0].z));
    atomicMax(&sh.st.dense, u32(red[0].w));
  }
}

// the mean limit: a frame whose mean passes it is scaled as a whole
@compute @workgroup_size(1)
fn finish() {
  let area = max(f32(atomicLoad(&sh.st.area)), 1.0);
  let mean = f32(atomicLoad(&sh.st.light)) / 16.0 / area;
  sh.st.mean = mean;
  sh.st.scale = select(1.0, p.limit / mean, mean > p.limit);
  atomicMax(&sh.st.most, u32(f32(atomicLoad(&sh.st.changed)) / area * 65535.0));
}

// the blend: a cell that changed within the frame's generations shows the states it held, each by
// the square root of its share, and glows as it would
@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) g: vec3u) {
  if (g.x >= p.nblend) { return; }
  let k = blend[g.x * 2u];
  let val = blend[g.x * 2u + 1u];
  if (k >= p.w * p.h) { return; }
  let e = hist[p.nb + k];
  let s = e & 255u;
  let own = pal[s].rgb;
  var base: vec3f;
  if ((p.flags & 32u) != 0u) {
    // two states: live a share of the generations, the ground the rest
    let l = sqrt(f32(min(val, p.bgen)));
    let d = sqrt(f32(p.bgen - min(val, p.bgen)));
    base = (pal[1].rgb * l + pal[0].rgb * d) / max(l + d, 1e-6);
  } else {
    base = unpack9e5(val);
  }
  // and glows as a cell that changed does (written out here: DirectX 12 drew this pass black
  // with the lighting function called in it)
  var extra = vec3f(0.0);
  if ((p.flags & 1u) != 0u && pal[s].a > 0.5) {
    let w = select(own, vec3f(1.0), (p.flags & 32u) != 0u);
    extra = (lit_of(w) - own) * fall_of(e) * amount_of(e);
  }
  lights[k] = pack9e5(max(base + extra, vec3f(0.0)));
}

// the sparks drift, slow down, and move with the view
@compute @workgroup_size(64)
fn drift(@builtin(global_invocation_id) g: vec3u) {
  let k = g.x;
  if (k >= N_SPARKS) { return; }
  var s = sh.sparks[k];
  if (p.now - s.b.w > p.life) { return; }
  s.a.x += s.a.z * p.dt + p.dpx;
  s.a.y += s.a.w * p.dt + p.dpy;
  let slow = max(1.0 - 2.0 * p.dt, 0.0);
  s.a.z *= slow;
  s.a.w *= slow;
  sh.sparks[k] = s;
}
"#;

/// The cells, a pixel at a time.
const CELLS_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<storage, read> pal: array<vec4f, 256>;
@group(0) @binding(2) var<storage, read> lights: array<u32>;
@group(0) @binding(3) var<storage, read> st: array<f32, 8>;
@group(0) @binding(4) var<storage, read> card: array<vec4f>;
// the icons, a square of isize pixels a state, RGBA a word; the cells' states (in the history)
@group(0) @binding(5) var<storage, read> icons: array<u32>;
@group(0) @binding(6) var<storage, read> hist: array<u32>;
@group(0) @binding(7) var<storage, read> chg: array<u32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let x = f32((i << 1u) & 2u);
  let y = f32(i & 2u);
  return vec4f(x * 2. - 1., 1. - y * 2., 0., 1.);
}

// a cell's light as the compute pass kept it
fn entry_light(i: i32, j: i32) -> vec3f {
  if (i < 0 || j < 0 || u32(i) >= p.w || u32(j) >= p.h) { return select(pal[0].rgb, vec3f(0.), p.mode >= 2u); }
  let w = lights[u32(j) * p.w + u32(i)];
  if (w == EMPTY) { return pal[0].rgb; }
  return unpack9e5(w);
}

// the test card: its patches at the nits they name, past the peak and the mean limit
fn card_at(q: vec2f) -> vec4f {
  var v = 0.0;
  for (var k = 0u; k < p.ncard; k++) {
    let r = card[k * 2u];
    if (q.x >= r.x && q.y >= r.y && q.x < r.x + r.z && q.y < r.y + r.w) { v = card[k * 2u + 1u].x / p.paper_nits; }
  }
  return out(vec3f(v));
}

// how much of an entry is empty, where the ground shows: a cell of the first state; a block by its
// share of live cells as it is drawn, at its gain; past the cells there are, all of it
fn empty_of(i: i32, j: i32) -> f32 {
  if (i < 0 || j < 0 || u32(i) >= p.w || u32(j) >= p.h) { return 1.0; }
  let v = hist[p.nb + u32(j) * p.w + u32(i)] & 0xffffu;
  if (p.mode >= 2u) { return 1.0 - min(f32(v) / 65535.0 * p.gain, 1.0); }
  return select(0.0, 1.0, v == 0u);
}

// the ground where the ground is on (`.k-ground`), in multiples of paper white; else black
fn ground_at(q: vec2f) -> vec3f {
  if ((p.flags & 8192u) == 0u) { return vec3f(0.0); }
  return ground_lin(q, vec2f(p.vw, p.vh));
}

// what shows where a cell is empty: the ground, and on it the crosses at the tiles' corners, mixed on sRGB
// values as the drawing composites them. The universe blurred behind the plates has none: there is no
// cross under a panel. (The ground is worked out once, on a cross or not: pixels beside one another are
// drawn together, and a part of them drawn another way costs all of them both)
var<private> uncrossed: bool;
fn floor_at(q: vec2f) -> vec3f {
  let crossed = !uncrossed && on_cross(q);
  var s = vec3f(0.0);
  if ((p.flags & 8192u) != 0u) { s = ground_srgb(q, vec2f(p.vw, p.vh)); } else if (!crossed) { return s; }
  if (crossed) { s = mix(s, p.cross_ink.rgb, p.cross_ink.a); }
  return srgb_to_lin(s);
}

// whether a device pixel's middle lies in the universe
fn inside(q: vec2f) -> bool {
  return q.x >= p.edge.x && q.y >= p.edge.y && q.x < p.edge.z && q.y < p.edge.w;
}

// the lattice over the light of cell i, j at a device pixel: on the first pixel of a cell, from four
// pixels a cell as Golly draws its grid, mixed in so that no pixel of a cell is lost
fn lattice(l: vec3f, pos: vec2f, i: i32, j: i32) -> vec3f {
  if ((p.flags & 4u) == 0u || p.cell < 4.0) { return l; }
  let lx = pos.x - (p.px0 + f32(i) * p.cell);
  let ly = pos.y - (p.py0 + f32(j) * p.cell);
  if (lx >= 1.0 && ly >= 1.0) { return l; }
  let heavy = (lx < 1.0 && (p.gx + i) % 10 == 0) || (ly < 1.0 && (p.gy + j) % 10 == 0);
  return mix(l, p.line.rgb, select(0.22, 0.45, heavy));
}

// a light held under the mean limit, on the mean as last summed (a limit set now is in force now), and
// under the peak, as the target wants it
fn held(light: vec3f) -> vec4f {
  var l = light;
  if (st[5] > p.limit) { l *= p.limit / st[5]; }
  let m = max(l.r, max(l.g, l.b));
  if (m > p.peak) { l *= p.peak / m; }
  return out(l);
}

@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f { return shade(pos.xy); }

// What most of a run is drawn by (`Resources::bare`): cells of whole pixels in all of the window, none of
// its pixels past the universe's edge, and nothing on them but the lattice, nor under them but the
// tiles' crosses. The same pixels as `shade` gives there, in three quarters of its time: an empty
// cell's one word says that it is empty.
@fragment fn bare(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let i = i32(floor((pos.x - p.px0) / p.cell));
  let j = i32(floor((pos.y - p.py0) / p.cell));
  let k = u32(j) * p.w + u32(i);
  var w = EMPTY;
  if (i >= 0 && j >= 0 && u32(i) < p.w && u32(j) < p.h) { w = lights[k]; }
  var l: vec3f;
  if (w == EMPTY) {
    l = floor_at(pos.xy);
  } else {
    l = unpack9e5(w);
    // (a cell that died and still glows: its light over the ground)
    if ((hist[p.nb + k] & 0xffffu) == 0u) { l = max(l + floor_at(pos.xy) - pal[0].rgb, vec3f(0.0)); }
  }
  return held(lattice(l, pos.xy, i, j));
}

// the blur's source, a quarter of the size a side: the mean of four of the 4 × 4 device pixels
// under a pixel, every second one each way (on a lattice two pixels apart across the screen)
@fragment fn quarter(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let o = floor(pos.xy) * 4.0;
  // (under the visual whose corner the universe is in, the ground alone: its cells are over it)
  if ((p.flags & 16384u) != 0u) { return out(ground_at(o + vec2f(2.0))); }
  uncrossed = true;
  return .25 * (shade(o + vec2f(.5, .5)) + shade(o + vec2f(2.5, .5)) + shade(o + vec2f(.5, 2.5)) + shade(o + vec2f(2.5, 2.5)));
}

// a device pixel, by its middle
fn shade(pos: vec2f) -> vec4f {
  if ((p.flags & 8u) != 0u) { return card_at(pos.xy); }
  // beside the corner the universe is in, the ground
  if (pos.x < p.win.x || pos.y < p.win.y || pos.x >= p.win.z || pos.y >= p.win.w) { return out(ground_at(pos)); }
  // nothing uploaded yet
  if (!(p.cell > 0.0) || p.w == 0u) { return out(vec3f(0.)); }
  var l: vec3f;
  // how much of the pixel is empty, where the ground shows instead of the first state's colour
  var empty = 0.0;
  if (p.cell >= 1.0 && fract(p.cell) == 0.0) {
    // whole pixels a cell: each pixel has its one cell
    let i = i32(floor((pos.x - p.px0) / p.cell));
    let j = i32(floor((pos.y - p.py0) / p.cell));
    l = entry_light(i, j);
    empty = empty_of(i, j);
    if ((p.flags & 512u) != 0u && p.cell >= 16.0 && i >= 0 && j >= 0 && u32(i) < p.w && u32(j) < p.h) {
      // the state's icon, over the ground, as Golly draws it; lit as the cell is
      let s = hist[p.nb + u32(j) * p.w + u32(i)] & 255u;
      if (s != 0u && s < p.states) {
        let n = p.isize;
        // the pixel's place among the cell's whole pixels (the first is the first whose middle is in
        // the cell), to the icon's pixels
        let lx = floor(pos.x) - ceil(p.px0 + f32(i) * p.cell - 0.5);
        let ly = floor(pos.y) - ceil(p.py0 + f32(j) * p.cell - 0.5);
        let tx = min(u32(max(lx, 0.0) * f32(n) / p.cell), n - 1u);
        let ty = min(u32(max(ly, 0.0) * f32(n) / p.cell), n - 1u);
        let t = icons[(s * n + ty) * n + tx];
        let rgba = vec4f(f32(t & 255u), f32((t >> 8u) & 255u), f32((t >> 16u) & 255u), f32(t >> 24u)) / 255.0;
        let own = pal[s].rgb;
        let y = vec3f(0.2126, 0.7152, 0.0722);
        let k = dot(l, y) / max(dot(own, y), 1e-6);
        var c = own;
        if ((p.flags & 1024u) != 0u) {
          c = select(pow((rgba.rgb + 0.055) / 1.055, vec3f(2.4)), rgba.rgb / 12.92, rgba.rgb <= vec3f(0.04045));
        }
        l = mix(pal[0].rgb, c * k, rgba.a);
        // what the icon leaves open is the ground
        empty = 1.0 - rgba.a;
      }
    }
    // a block's empty part is black, a cell's the first state's colour: either way the ground
    l = max(l + empty * (floor_at(pos.xy) - select(pal[0].rgb, vec3f(0.0), p.mode >= 2u)), vec3f(0.0));
    if (inside(pos.xy)) { l = lattice(l, pos.xy, i, j); }
  } else {
    // a pixel that stands for a fraction of a cell or of a block, or for several: the mean of
    // what it covers, by area
    // (the frame before, under a view gone far out, until the next has come: many of its entries in a
    // pixel, of which the two a side about its middle stand for all)
    let half = min(0.5, p.cell);
    let a = (pos.x - half - p.px0) / p.cell;
    let b = (pos.x + half - p.px0) / p.cell;
    let c = (pos.y - half - p.py0) / p.cell;
    let d = (pos.y + half - p.py0) / p.cell;
    // a pixel covers at most three entries a side (a block is at least 0.7 pixels): each of
    // the nine is weighed by how much of it the pixel covers
    let i0 = floor(a);
    let j0 = floor(c);
    let wx = clamp(vec3f(min(b, i0 + 1.0) - a, min(b, i0 + 2.0) - (i0 + 1.0), b - (i0 + 2.0)), vec3f(0.0), vec3f(1.0));
    let wy = clamp(vec3f(min(d, j0 + 1.0) - c, min(d, j0 + 2.0) - (j0 + 1.0), d - (j0 + 2.0)), vec3f(0.0), vec3f(1.0));
    let ix = i32(i0);
    let jy = i32(j0);
    let sum = (entry_light(ix, jy) * wx.x + entry_light(ix + 1, jy) * wx.y + entry_light(ix + 2, jy) * wx.z) * wy.x
      + (entry_light(ix, jy + 1) * wx.x + entry_light(ix + 1, jy + 1) * wx.y + entry_light(ix + 2, jy + 1) * wx.z) * wy.y
      + (entry_light(ix, jy + 2) * wx.x + entry_light(ix + 1, jy + 2) * wx.y + entry_light(ix + 2, jy + 2) * wx.z) * wy.z;
    l = sum / ((b - a) * (d - c));
    let e = (empty_of(ix, jy) * wx.x + empty_of(ix + 1, jy) * wx.y + empty_of(ix + 2, jy) * wx.z) * wy.x
      + (empty_of(ix, jy + 1) * wx.x + empty_of(ix + 1, jy + 1) * wx.y + empty_of(ix + 2, jy + 1) * wx.z) * wy.y
      + (empty_of(ix, jy + 2) * wx.x + empty_of(ix + 1, jy + 2) * wx.y + empty_of(ix + 2, jy + 2) * wx.z) * wy.z;
    empty = e / ((b - a) * (d - c));
    // a block's empty part is black, a cell's the first state's colour: either way the ground
    let z = select(pal[0].rgb, vec3f(0.0), p.mode >= 2u);
    l = max(l + empty * (floor_at(pos.xy) - z), vec3f(0.0));
  }
  // past the universe's edge there is no cell: no lattice, a faint hatch where cells would be
  if (!inside(pos.xy)) {
    let hatch = (i32(floor(pos.x)) + i32(floor(pos.y))) % 12 == 0;
    return out(ground_at(pos.xy) + select(vec3f(0.0), p.line.rgb * 0.18, hatch));
  }
  // the changed cells' overlay: the cell (zoomed out, the block) under the pixel's middle that
  // changed at the last new frame, mixed toward the overlay's colour by its strength
  if ((p.flags & 4096u) != 0u) {
    let ci = i32(floor((pos.x - p.px0) / p.cell));
    let cj = i32(floor((pos.y - p.py0) / p.cell));
    if (ci >= 0 && cj >= 0 && u32(ci) < p.w && u32(cj) < p.h) {
      let mark = chg[u32(cj) * p.w + u32(ci)];
      let a = mark & 15u;
      if (a != 0u && (mark >> 4u) == p.fresh) {
        let share = select(1.0, clamp(exp2(f32(a) - 15.0) * 16.0, 0.25, 1.0), p.mode >= 2u);
        l = mix(l, p.mark.rgb, p.mark.a * share);
      }
    }
  }
  return held(l);
}
"#;

/// The sparks, over the cells.
const SPARKS_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<storage, read> pal: array<vec4f, 256>;
struct Spark { a: vec4f, b: vec4f }
struct Shared { st: array<vec4f, 2>, sparks: array<Spark> }
@group(0) @binding(2) var<storage, read> sh: Shared;
struct O { @builtin(position) pos: vec4f, @location(0) c: vec3f };

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) k: u32) -> O {
  let s = sh.sparks[k];
  var o: O;
  let age = p.now - s.b.w;
  if (age < 0.0 || age > p.life || s.b.w <= 0.0) {
    o.pos = vec4f(2., 2., 0., 1.);
    o.c = vec3f(0.);
    return o;
  }
  let corner = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.), vec2f(0., 1.))[vi];
  let q = s.a.xy + (corner * 2.0 - 1.0) * 1.5;
  o.pos = vec4f(q.x / p.vw * 2. - 1., 1. - q.y / p.vh * 2., 0., 1.);
  let f = 1.0 - age / p.life;
  o.c = s.b.rgb * f * f;
  return o;
}

@fragment fn fs(i: O) -> @location(0) vec4f {
  let c = out(i.c);
  return vec4f(c.rgb, 0.);
}
"#;

const TEXT_WGSL: &str = r#"
struct S { size: vec2f, paper: f32, encode: f32 };
@group(0) @binding(0) var<uniform> screen: S;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct O { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) color: vec4f, @location(2) @interpolate(flat) light: f32 };
// a quad of negative width is a glyph turned a quarter against the clock (a ruler's number down
// the left edge): its texture's rows run up the screen, its box `rect.w` wide and `-rect.z` high
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) rect: vec4f, @location(1) uvr: vec4f, @location(2) color: vec4f, @location(3) light: f32) -> O {
  let c = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.), vec2f(0., 1.))[i];
  var q = rect.xy + c * rect.zw;
  if (rect.z < 0.) { q = rect.xy + vec2f(c.y * rect.w, (1. - c.x) * -rect.z); }
  var o: O;
  o.pos = vec4f(q.x / screen.size.x * 2. - 1., 1. - q.y / screen.size.y * 2., 0., 1.);
  o.uv = mix(uvr.xy, uvr.zw, c);
  o.color = color;
  o.light = light;
  return o;
}
fn lin1(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
// as egui's own shader blends text: the sRGB colour times the coverage, premultiplied; a quad
// lit past paper white, its colour in linear light times its light, by its coverage
@fragment fn fs(i: O) -> @location(0) vec4f {
  let a = textureSample(atlas, samp, i.uv).a * i.color.a;
  if (i.light < 0.0) {
    // a veil: the ground, or black; as much of what lies under it comes through as would on sRGB values
    let s = select(vec3f(0.0), ground_srgb(i.pos.xy, screen.size), i.light > -1.5);
    if (screen.encode > 0.5) { return vec4f(s * a, a); }
    let k = 1.0 - lin1(1.0 - a);
    return vec4f(srgb_to_lin(s) * k * screen.paper, k);
  }
  let g = i.color.rgb * a;
  if (screen.encode > 0.5) { return vec4f(g, a); }
  if (i.light > 1.0) {
    return vec4f(vec3f(lin1(i.color.r), lin1(i.color.g), lin1(i.color.b)) * i.light * a * screen.paper, a);
  }
  return vec4f(vec3f(lin1(g.r), lin1(g.g), lin1(g.b)) * screen.paper, a);
}
"#;

/// A part of the dial's squares as drawn, with what it was drawn from: its own inputs, the slot's
/// rectangle, the pixels a point and the atlas's size (where its white is), as bits.
type DialCache<K> = ((K, [u32; 4], [u32; 3]), Vec<Quad>);

/// The visuals' quads (`compose::vis`): a glyph or a flat mark from egui's atlas, or a picture
/// (the rule's icons) from the visuals' own, each with its light: a factor on its colour in linear
/// light, past paper white on a display in HDR.
const VIS_WGSL: &str = r#"
struct S { size: vec2f, paper: f32, encode: f32 };
@group(0) @binding(0) var<uniform> screen: S;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var pics: texture_2d<f32>;
@group(0) @binding(4) var near: sampler;
@group(0) @binding(5) var maps: texture_2d<f32>;
struct O { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) color: vec4f, @location(2) extra: vec4f };
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) rect: vec4f, @location(1) uvr: vec4f, @location(2) color: vec4f, @location(3) extra: vec4f) -> O {
  let c = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.), vec2f(0., 1.))[i];
  let q = rect.xy + c * rect.zw;
  var o: O;
  o.pos = vec4f(q.x / screen.size.x * 2. - 1., 1. - q.y / screen.size.y * 2., 0., 1.);
  o.uv = mix(uvr.xy, uvr.zw, c);
  o.color = color;
  o.extra = extra;
  return o;
}
fn lin1(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn srgb1(c: f32) -> f32 { return select(1.055 * pow(c, 1. / 2.4) - 0.055, c * 12.92, c <= 0.0031308); }
@fragment fn fs(i: O) -> @location(0) vec4f {
  var rgb = i.color.rgb;
  var a = i.color.a;
  var light = i.extra.y;
  // (both textures sampled, and the texels a pixel spans found, in uniform control flow: a map is
  // read by its texels, not sampled)
  let t = textureSample(pics, near, i.uv);
  let g = textureSample(atlas, samp, i.uv).a;
  let span = fwidth(i.uv);
  if (i.extra.x > 1.5) {
    // a map: its colour sRGB and its light in its fourth byte (`map_code`): drawn, lit (1) or at
    // the peak (2), and flashing as what changed does. A pixel or more a texel, the texel under
    // the pixel; smaller, the texels the pixel covers averaged in linear light (up to 8 × 8 of
    // them, evenly spread), within the map's own rows (its width and rows in the colour)
    let n = clamp(vec2i(ceil(span - vec2f(0.001))), vec2i(1), vec2i(8));
    let lo = vec2f(0., i.color.g);
    let hi = vec2f(i.color.r, i.color.b) - vec2f(1.);
    var acc = vec3f(0.);
    var drawn = 0.;
    var lvls = 0.;
    for (var yy = 0; yy < n.y; yy++) {
      for (var xx = 0; xx < n.x; xx++) {
        let p = i.uv + (vec2f(f32(xx), f32(yy)) + 0.5) / vec2f(n) * span - span * 0.5;
        let m = textureLoad(maps, vec2i(clamp(floor(p), lo, hi)), 0);
        let code = u32(round(m.a * 255.));
        if ((code & 128u) != 0u) {
          acc += vec3f(lin1(m.r), lin1(m.g), lin1(m.b));
          drawn += 1.;
          var lvl = select(0., select(0.5, 1., (code & 3u) == 2u), (code & 3u) != 0u);
          if ((code & 4u) != 0u) { lvl = max(lvl, i.extra.z); }
          lvls += lvl;
        }
      }
    }
    let all = f32(n.x * n.y);
    let c = acc / max(drawn, 1.);
    rgb = vec3f(srgb1(c.r), srgb1(c.g), srgb1(c.b));
    a = a * drawn / all;
    light = 1. + i.extra.y * lvls / max(drawn, 1.);
  } else if (i.extra.x > 0.5) {
    // a picture: its own colours, sRGB as the kit's
    rgb = rgb * t.rgb;
    a = a * t.a;
  } else {
    a = a * g;
  }
  if (screen.encode > 0.5) { return vec4f(rgb * a, a); }
  return vec4f(vec3f(lin1(rgb.r), lin1(rgb.g), lin1(rgb.b)) * a * screen.paper * light, a);
}
"#;

/// A network's mesh (`compose::vis::net`): its triangles tessellated once, each vertex's item's
/// colour and light read from the styles the frame wrote.
///
/// The hairlines among them ([`super::vis::pen::Brush::hairlines`]) are drawn in five goes, as one stroke of a
/// browser's, with the target's own opacity, which is 1 and means nothing there, to reckon in: it is made 0 under
/// them (`none`), then what all of them together cover of a pixel (`cover`), and no more than the stroke's own
/// strength (`cap`); then their colour is laid on by it and it is made 0 again, so that the next to cover the pixel
/// lays on nothing (`ink`), and at last it is 1 as it was (`whole`). By the colour of the plate they lie on
/// ([`super::halo::plate_shown`]) a target that blends in linear light is given the colour (`laid`) and the cover
/// (`comes_to`) that come there to what the drawings' browser makes of the stroke on sRGB values. The halo's mask, whose opacity is the
/// chrome's cover, is not drawn into: what lies under a plate is reckoned for the plate, and they lie on what comes
/// of the two.
const NET_WGSL: &str = r#"
struct S { size: vec2f, paper: f32, encode: f32 };
@group(0) @binding(0) var<uniform> screen: S;
@group(0) @binding(1) var<storage, read> styles: array<vec4f>;
// an item: its colour, then its light and the plate it lies on
struct O { @builtin(position) pos: vec4f, @location(0) color: vec4f, @location(1) light: f32, @location(2) @interpolate(flat) full: f32, @location(3) @interpolate(flat) plate: vec3f };
@vertex fn vs(@location(0) p: vec2f, @location(1) cov: f32, @location(2) item: u32) -> O {
  let c = styles[item * 2u];
  var o: O;
  o.pos = vec4f(p.x / screen.size.x * 2. - 1., 1. - p.y / screen.size.y * 2., 0., 1.);
  o.color = vec4f(c.rgb, c.a * cov);
  o.light = styles[item * 2u + 1u].x;
  o.plate = styles[item * 2u + 1u].yzw;
  o.full = c.a;
  return o;
}
fn lin1(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn lin3(c: vec3f) -> vec3f { return vec3f(lin1(c.r), lin1(c.g), lin1(c.b)); }
@fragment fn none(i: O) -> @location(0) vec4f { return vec4f(0.); }
@fragment fn whole(i: O) -> @location(0) vec4f { return vec4f(0., 0., 0., 1.); }
// the plate with the stroke's colour on it at `a`, as the browser has it, in linear light
fn on_plate(i: O, a: f32) -> vec3f { return lin3(i.color.rgb * a + i.plate * (1. - a)); }
// the colour that comes to that in linear light, laid on at the stroke's own strength (it may be under 0 in a channel)
fn laid(i: O) -> vec3f { return (on_plate(i, i.full) - lin3(i.plate) * (1. - i.full)) / max(i.full, 0.001); }
// the cover it is laid on at: the strength where the stroke covers the pixel whole, and between as bright as the browser's
fn comes_to(i: O) -> f32 {
  if (screen.encode > 0.5) { return i.color.a; }
  let y = vec3f(0.2126, 0.7152, 0.0722);
  let plate = dot(y, lin3(i.plate));
  let whole = dot(y, on_plate(i, i.full)) - plate;
  let part = dot(y, on_plate(i, i.color.a)) - plate;
  return select(i.color.a, i.full * clamp(part / whole, 0., 1.), abs(whole) > 0.0005);
}
@fragment fn cover(i: O) -> @location(0) vec4f { return vec4f(0., 0., 0., comes_to(i)); }
@fragment fn cap(i: O) -> @location(0) vec4f { return vec4f(0., 0., 0., i.full); }
@fragment fn ink(i: O) -> @location(0) vec4f {
  if (screen.encode > 0.5) { return vec4f(i.color.rgb, 0.); }
  return vec4f(laid(i) * screen.paper, 0.);
}
@fragment fn fs(i: O) -> @location(0) vec4f {
  let a = i.color.a;
  if (screen.encode > 0.5) { return vec4f(i.color.rgb * a, a); }
  return vec4f(vec3f(lin1(i.color.r), lin1(i.color.g), lin1(i.color.b)) * a * screen.paper * i.light, a);
}
"#;

/// A network's mesh on the device, and what it was made for.
struct NetMesh {
  /// what it was made of ([`super::vis::NetReq::key`])
  key: (String, usize, u64),
  verts: wgpu::Buffer,
  idx: wgpu::Buffer,
  n: u32,
  /// the stretches of its triangles that are hairlines, one a stroke
  hairs: Vec<std::ops::Range<u32>>,
  styles: wgpu::Buffer,
  group: wgpu::BindGroup,
  /// each item's colour, and its light and its plate, as they are at an opacity of 1, and the opacity
  /// they were written at
  flat: Vec<[f32; 4]>,
  alpha: f32,
}

impl NetMesh {
  /// Its styles sent, their colours' cover times `alpha`: where they are new (`flat`), or the
  /// opacity is.
  fn style(&mut self, queue: &wgpu::Queue, alpha: f32, flat: Option<Vec<[f32; 4]>>) {
    if flat.is_none() && self.alpha == alpha {
      return;
    }
    if let Some(f) = flat {
      self.flat = f;
    }
    self.alpha = alpha;
    let room = (self.styles.size() / 16) as usize;
    let n = self.flat.len().min(room);
    if alpha == 1.0 {
      queue.write_buffer(&self.styles, 0, bytes(&self.flat[..n]));
      return;
    }
    // (an item's colour, then its light)
    let faded: Vec<[f32; 4]> = self.flat[..n].iter().enumerate().map(|(i, s)| if i % 2 == 0 { [s[0], s[1], s[2], s[3] * alpha] } else { *s }).collect();
    queue.write_buffer(&self.styles, 0, bytes(&faded));
  }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Quad {
  rect: [f32; 4],
  uv: [f32; 4],
  color: [f32; 4],
  /// past 1, lit: its colour in linear light times this, past paper white on a display in HDR; [`VEIL`]
  /// and [`VEIL_BLACK`], a veil under words
  light: f32,
}

/// A quad that is the ground there, as strong as its colour's alpha says on sRGB values; and one that is black, as
/// an empty cell is where the ground is off.
const VEIL: f32 = -1.0;
const VEIL_BLACK: f32 = -2.0;

/// What the marks' quads are made for, beside what is marked ([`Marked`]): where both are the same, they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MarksFor {
  field: super::reticle::Field,
  /// where in the window that field is, in device pixels
  at: [u32; 2],
  lit: f32,
  /// the universe's ground is on
  ground: bool,
  atlas: [f32; 2],
  /// egui's build whose faces and glyphs they are set in
  build: u64,
}

impl Quad {
  /// Its left, top, right and bottom, as the shader lays it: one of negative width is a glyph turned a
  /// quarter, as wide as its fourth number and as high as its third.
  fn bounds(&self) -> [f32; 4] {
    let [x, y, w, h] = self.rect;
    let (w, h) = if w < 0.0 { (h, -w) } else { (w, h) };
    [x, y, x + w, y + h]
  }
}

pub(super) fn bytes<T: Copy>(v: &[T]) -> &[u8] {
  // SAFETY: `T` is a #[repr(C)] struct of f32 or a plain number with no padding, and the slice
  // is borrowed for the returned lifetime
  unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

fn srgb_to_linear(u: u8) -> f32 {
  let c = u as f32 / 255.0;
  if c <= 0.04045 {
    c / 12.92
  } else {
    ((c + 0.055) / 1.055).powf(2.4)
  }
}

/// The uniform of the cells' shaders, as [`p_wgsl`] lays it out: 56 words, then the crosses' and the dust's.
#[derive(Clone, Copy)]
struct Params {
  w: [u32; DUST_AT + super::dust::WORDS],
}
const DUST_AT: usize = 56 + super::lattice::WORDS;

impl Default for Params {
  fn default() -> Self {
    Params { w: [0; DUST_AT + super::dust::WORDS] }
  }
}

impl Params {
  fn u(&mut self, i: usize, v: u32) {
    self.w[i] = v;
  }
  fn i(&mut self, i: usize, v: i32) {
    self.w[i] = v as u32;
  }
  fn f(&mut self, i: usize, v: f32) {
    self.w[i] = v.to_bits();
  }
}

fn layout_entry(binding: u32, stages: wgpu::ShaderStages, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
  wgpu::BindGroupLayoutEntry { binding, visibility: stages, ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }, count: None }
}

fn ro() -> wgpu::BufferBindingType {
  wgpu::BufferBindingType::Storage { read_only: true }
}

fn rw() -> wgpu::BufferBindingType {
  wgpu::BufferBindingType::Storage { read_only: false }
}

/// The frame drawn before, as the compute pass needs it to compare.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Last {
  x: i64,
  y: i64,
  w: u32,
  h: u32,
  level: u32,
  mode: u32,
  epoch: u64,
  px0: f64,
  py0: f64,
  cell: f64,
  now: f64,
}

/// What the frame drawn last left on the device, as far as the next one builds on it.
#[derive(Clone, Debug)]
struct Left {
  /// which frame it was
  of: Weak<Frame>,
  /// the half of the cells' history written last, and what it is of
  half: usize,
  last: Option<Last>,
  /// what lit its cells besides their history, and whether some of them were blended
  lit_by: Option<LitBy>,
  blended: bool,
  /// the app's time the light was last summed at ([`SUMS_EVERY`])
  summed_at: f64,
}

/// A frame uploaded, until its commands went to the device ([`Resources::after_submit`]): what it leaves there is only then what the next
/// one builds on. One given up on the way (the window gave no texture to draw into, as while it is being resized) is let go of by the next
/// upload, which begins where the last one that went ended.
struct InHand {
  frame: Arc<Frame>,
  /// its cells are brought into the cells' buffer by its own commands: before they went it has those of the frame held
  copied: bool,
  leaves: Left,
}

/// What a cell's light is made of besides its history (`light_of` in the shaders): the palette, by the number it was sent at, whether what
/// changed glows, a rule of two states, the frame's mode and level, the gain and the peak.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LitBy {
  palette: u32,
  afterglow: bool,
  two: bool,
  mode: u32,
  level: u32,
  gain: f32,
  peak: f32,
}

/// The program's own submissions and presents to the device it shares with ghl, from any of its
/// threads: each takes this shared, and a configuration of a window's surface takes it alone
/// ([`hold_submits`]), as it takes ghl's (`ghl::GpuContext::hold_submits`). On Vulkan a
/// configuration that wgpu takes waits for the whole device to be idle (`vkDeviceWaitIdle`, as
/// wgpu-hal releases the old swapchain), during which no other thread may use the device's queue;
/// wgpu-core only checks beforehand that the queue is empty. A window resized while the universe
/// ran at full speed lost the device and brought the program down (2026-12-18), and an undocked
/// panel's thread submits and presents to the same queue as the main window's.
static SUBMITS: RwLock<()> = RwLock::new(());

/// Submit `cmds` to `queue` (`SUBMITS`).
pub fn submit<I: IntoIterator<Item = wgpu::CommandBuffer>>(queue: &wgpu::Queue, cmds: I) -> wgpu::SubmissionIndex {
  let _shared = SUBMITS.read().unwrap_or_else(|e| e.into_inner());
  queue.submit(cmds)
}

/// Present a window's frame (`SUBMITS`).
pub fn present(queue: &wgpu::Queue, frame: wgpu::SurfaceTexture) {
  let _shared = SUBMITS.read().unwrap_or_else(|e| e.into_inner());
  queue.present(frame);
}

/// The program's own submissions and presents held off until this is dropped (`SUBMITS`): for a
/// configuration of a window's surface. Not to be held on a thread that then submits.
#[must_use = "the submissions are held only while this lives"]
pub fn hold_submits() -> RwLockWriteGuard<'static, ()> {
  SUBMITS.write().unwrap_or_else(|e| e.into_inner())
}

/// A buffer read back, once wgpu lets it be read. Its mapping's callback is not waited for: a
/// configuration of the surface that wgpu refuses ("Failed to wait for GPU to come idle", where
/// another thread submits meanwhile, as ghl's do) drops the callbacks of the mappings that came
/// while it waited (wgpu-core 30, `Device::configure_surface`), and a buffer waiting for one
/// would wait for good. A view of a mapping still on its way is refused, and costs nothing else.
fn when_mapped(buf: &wgpu::Buffer) -> Option<wgpu::BufferView> {
  buf.slice(..).get_mapped_range().ok()
}

/// Whether a zoomed-out frame's blocks were made on the device, from the GPU's grid, and there are any: the host has no counts of them.
fn blocks_on_device(f: &Frame) -> bool {
  matches!(&f.gpu, Some(g) if matches!(g.layout, ghl::FrameLayout::Blocks { .. }) && g.params[2] > 0 && g.params[3] > 0)
}

/// Stats on their way back from the device: the frame they are of and its view, and whether its blocks were made there
/// ([`blocks_on_device`]).
struct Summed {
  frame: Weak<Frame>,
  view: View,
  blocks: bool,
}

/// The passes' times on the GPU, in a timing run: timestamps 0 and 1 the gather, 2 and 3 the
/// light, 4 and 5 egui's pass (the cells and the chrome), 6 and 7 the last pass, 8 and 9 the
/// chrome's halo (its mask and its spread), 10 and 11 the plates' backdrop, where they were made in
/// the frame.
pub struct Timing {
  pub set: wgpu::QuerySet,
  resolve: wgpu::Buffer,
  read: wgpu::Buffer,
  /// its times copied into `read`, which is mapped or on its way to it, and what was made in the
  /// frame they are of
  busy: bool,
  busy_made: Passes,
  /// what this frame made of what a frame may do without (its timestamps written)
  pub made: Passes,
  period: f32,
  /// a frame's times, ms: the gather, the light, egui's pass, the last pass, the halo, the backdrop
  /// (NaN where it was not made in the frame), and the frame whole, from its first pass's start to
  /// its last one's end
  pub samples: Vec<[f32; 7]>,
  frames: u64,
}

/// The passes that not every frame has.
#[derive(Clone, Copy, Debug, Default)]
pub struct Passes {
  pub gather: bool,
  pub halo: bool,
  pub backdrop: bool,
}

/// The timestamps of a frame ([`Timing`]).
const STAMPS: u32 = 12;
/// A frame in so many has its times read: a number that shares no factor with the frames of the sums
/// (one in eight) and of the glow (one in four), so that those are among them at their share.
const TIMED: u64 = 17;

impl Timing {
  pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Timing {
    let set = device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("pass times"), ty: wgpu::QueryType::Timestamp, count: STAMPS });
    let resolve = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("pass times"),
      size: 8 * STAMPS as u64,
      usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
      mapped_at_creation: false,
    });
    let read = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("pass times"),
      size: 8 * STAMPS as u64,
      usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
      mapped_at_creation: false,
    });
    Timing { set, resolve, read, busy: false, busy_made: Passes::default(), made: Passes::default(), period: queue.get_timestamp_period(), samples: Vec::new(), frames: 0 }
  }

  /// The frame's timestamps resolved; a frame in `TIMED` read back.
  pub fn resolve(&mut self, enc: &mut wgpu::CommandEncoder) -> bool {
    self.frames += 1;
    if let Some(view) = self.busy.then(|| when_mapped(&self.read)).flatten() {
      let t: Vec<u64> = view.as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
      let d = |a: usize| if t[a + 1] > t[a] { (t[a + 1] - t[a]) as f32 * self.period / 1e6 } else { 0.0 };
      let of = |made: bool, ms: f32| if made { ms } else { f32::NAN };
      let m = self.busy_made;
      let whole = t[7].saturating_sub(t[if m.gather { 0 } else { 2 }]) as f32 * self.period / 1e6;
      self.samples.push([of(m.gather, d(0)), d(2), d(4), d(6), of(m.halo, d(8)), of(m.backdrop, d(10)), whole]);
      drop(view);
      self.read.unmap();
      self.busy = false;
    }
    let made = std::mem::take(&mut self.made);
    enc.resolve_query_set(&self.set, 0..STAMPS, &self.resolve, 0);
    if !self.busy && self.frames.is_multiple_of(TIMED) {
      enc.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, 8 * STAMPS as u64);
      self.busy = true;
      self.busy_made = made;
      return true;
    }
    false
  }

  /// After the submit of a frame that copied its times out.
  pub fn map(&self) {
    self.read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
  }
}

/// How often a visual whose data still flash is made again, in the app's seconds: a frame of a
/// display at 120 Hz. The frames drawn between show its marks as they were made, at most that
/// much behind the flash's fall; what it is made of changed, it is made again at once.
pub const FLASH_STEP: f64 = 1.0 / 120.0;

/// A visual's marks as [`Resources::visuals`] last made them: what they were made of, the app's
/// time they were made at, and whether every flash in them had fallen back by then.
struct VisKept {
  key: VisKey,
  made: f64,
  settled: bool,
  marks: Vec<super::vis::VQuad>,
  /// how many of its marks, the first, lie under its vector marks (a chart's grid: `Pen::under`)
  under: u32,
  /// its foot, and what that was made of
  foot_key: FootKey,
  foot: Vec<super::vis::VQuad>,
  /// the opacity its marks were last laid at
  alpha: f32,
  /// where it has cells of the universe, and what lies over its marks: of what, for a body made when
  cells: Vec<super::vis::marks::CellsAt>,
  over_key: Option<(super::vis::marks::Over, f64)>,
  over: Vec<super::vis::VQuad>,
}

/// The tip and the probe's reading as last made, and of what: what they say, where, the pixels a
/// point, egui's atlas and the faces.
#[derive(Default)]
struct ReadsKept {
  key: Option<(super::vis::marks::Reads, f32, [f32; 2], u64)>,
  tip: Vec<super::vis::VQuad>,
  probe: Vec<super::vis::VQuad>,
}

/// Marks laid after those in `q`, at an opacity.
fn lay(q: &mut Vec<super::vis::VQuad>, marks: &[super::vis::VQuad], alpha: f32) {
  let from = q.len();
  q.extend_from_slice(marks);
  if alpha != 1.0 {
    for m in &mut q[from..] {
      m.color[3] *= alpha;
    }
  }
}

/// What a visual's marks are made of but the time: its panel, its step, its data as they came, the
/// pixels a point, the light, the rule's colours and pictures, egui's atlas and the faces.
#[derive(Clone, PartialEq)]
struct VisKey {
  rect: egui::Rect,
  step: usize,
  still: bool,
  head: f32,
  corner: Option<super::vis::CornerDraw>,
  got: Option<GotKey>,
  also: Option<GotKey>,
  ppp: f32,
  light: super::vis::Light,
  palette: Palette,
  pics: usize,
  atlas: [f32; 2],
  faces: u64,
  lit: Option<super::vis::marks::Thing>,
  picks: super::vis::marks::Picks,
  terms: bool,
  own: crate::vis_set::Own,
  /// the cell Transitions is about, the generation of the rows its word's cells take, and the
  /// generations of it kept
  taken: Option<(u64, i64, i64, usize, usize)>,
  /// drawn as the paper printed it: of what, and how far it is worked out
  print: Option<crate::app::vis_paper::PrintDraw>,
  /// how far what it plays by itself has come ([`super::vis::plays`])
  plays: Option<usize>,
  /// with nothing to show: why, as what, and round which words
  empty: Option<crate::app::empty::Empty>,
  gap: Option<super::vis::empty::Gap>,
}

/// A visual's data told apart: the allocations they and what goes with them are in, their
/// generation and the time they came.
#[derive(Clone, Copy, PartialEq)]
struct GotKey {
  data: usize,
  before: usize,
  derived: usize,
  generation: u64,
  at: f64,
}

/// What a visual's foot is made of ([`super::vis::draw_foot`]): its panel and step, its data's
/// generation, what fetching them took and how often they come, the generation the viewport has
/// come to where the visual is held still, the pixels a point and the faces.
#[derive(Clone, PartialEq)]
struct FootKey {
  rect: egui::Rect,
  step: usize,
  still: Option<u64>,
  got: Option<(u64, f64, Option<f64>, Option<crate::app::visuals::Rhythm>)>,
  behind: Option<f64>,
  own: crate::vis_set::Own,
  print: Option<crate::app::vis_paper::PrintDraw>,
  ppp: f32,
  atlas: [f32; 2],
  faces: u64,
}

impl FootKey {
  fn of(d: &crate::app::visuals::VisDraw, ppp: f32, atlas: [f32; 2], faces: u64) -> FootKey {
    FootKey { rect: d.rect, step: d.step, still: d.still.then_some(d.viewport), got: d.got.as_ref().map(|g| (g.generation, g.took, g.aside, g.rhythm)), behind: d.behind, own: d.own.clone(), print: d.print.clone(), ppp, atlas, faces }
  }
}

impl GotKey {
  fn of(g: &crate::app::visuals::Got) -> GotKey {
    let ptr = |a: &Arc<dyn std::any::Any + Send + Sync>| Arc::as_ptr(a) as *const u8 as usize;
    GotKey { data: ptr(&g.data), before: g.before.as_ref().map_or(0, ptr), derived: g.derived.as_ref().map_or(0, ptr), generation: g.generation, at: g.at }
  }
}

impl VisKey {
  fn of(d: &crate::app::visuals::VisDraw, ppp: f32, live: &Live, atlas: [f32; 2], faces: u64, plays: Option<usize>) -> VisKey {
    VisKey {
      rect: d.rect,
      step: d.step,
      still: d.still,
      head: d.head,
      corner: d.corner.clone(),
      got: d.got.as_ref().map(GotKey::of),
      also: d.also.as_ref().map(GotKey::of),
      ppp,
      light: live.vis_light,
      palette: live.palette.clone(),
      pics: live.pics.as_ref().map_or(0, |p| Arc::as_ptr(p) as usize),
      atlas,
      faces,
      lit: d.lit,
      // (what a visual has no mark for does not have it made again)
      picks: d.picks,
      terms: d.terms,
      own: d.own.clone(),
      taken: d.taken.as_ref().map(|t| (t.generation, t.x0, t.y, t.cell, t.before.len())),
      print: d.print.clone(),
      plays,
      empty: d.empty.clone(),
      gap: None,
    }
  }
}

/// Everything the program draws with, kept in egui's callback resources.
pub struct Resources {
  encoding: Encoding,
  /// the target is of half floats: paper white is the value the levels give it, else 1
  float: bool,
  paper: f32,
  // the compute pass: a frame on the device gathered (cell by cell, or by its bit-planes, where this
  // frame has them), then each cell against the frame before
  gather: wgpu::ComputePipeline,
  gather_planes: wgpu::ComputePipeline,
  by_planes: bool,
  update: wgpu::ComputePipeline,
  scatter: wgpu::ComputePipeline,
  finish: wgpu::ComputePipeline,
  drift: wgpu::ComputePipeline,
  frame_layout: wgpu::BindGroupLayout,
  gather_layout: wgpu::BindGroupLayout,
  compute_layout: wgpu::BindGroupLayout,
  frame0: Option<wgpu::BindGroup>,
  /// the cells the gate picked is one for, over them
  gate: super::gate::GatePass,
  /// the pattern in hand, over those
  hand: super::hand::HandPass,
  // the cells and the sparks; the cells where nothing is on them (`bare` in the shader), and whether
  // that is so in this frame; the cells at a quarter of the size, for the blur behind the panels
  cells: wgpu::RenderPipeline,
  cells_bare: wgpu::RenderPipeline,
  bare: bool,
  cells_quarter: wgpu::RenderPipeline,
  cells_layout: wgpu::BindGroupLayout,
  /// the motes behind them
  dust: super::dust::DustPass,
  sparks_pipe: wgpu::RenderPipeline,
  sparks_layout: wgpu::BindGroupLayout,
  params: wgpu::Buffer,
  palette: wgpu::Buffer,
  host: wgpu::Buffer,
  /// each cell's state and how long ago it changed, in two halves: the frame before's, and this
  /// one's; where the view stands, one half, written over itself
  hist: wgpu::Buffer,
  /// each cell's light this frame
  lights: wgpu::Buffer,
  /// what changed at the last new frame (`chg` in the shaders), and that frame's number: it comes
  /// again after 2^28 of them, six days at 500 a second
  chg: wgpu::Buffer,
  fresh_frame: u32,
  /// what the frame drawn last left there, the frame uploaded since, and whether that one's commands are recorded
  left: Left,
  in_hand: Option<InHand>,
  recorded: bool,
  /// the overlays' rectangles as quads, and how many; and the quads as last sent: kept for their
  /// room, and to tell where the chrome among them is
  ov_quads: wgpu::Buffer,
  ov_n: u32,
  ov_q: Vec<Quad>,
  /// the last of them, the rulers', the reticle's and the cursor's, as they were made last, and what of and for
  marks_q: Vec<Quad>,
  marks_of: Option<(Marked, MarksFor)>,
  /// the accent of what was drawn last ([`Resources::draws`])
  accent: Option<egui::Color32>,
  /// how many of them, at their beginning, are a wash over cells, of which there is no halo
  washes: u32,
  /// where the rulers', their numbers' and the cursor's quads start among the overlays': drawn
  /// over the chrome's halo, which is drawn over the overlays' marks
  ov_marks: u32,
  /// the corner of the window the universe was last put in ([`Live::corner`])
  corner: Option<[u32; 4]>,
  /// the chrome's halo (`.k-glow`), and what egui's meshes cover of the target, of the build it was
  /// found for
  pub halo: super::halo::Halo,
  chrome_cover: Option<(super::halo::Made, Cover)>,
  /// every pass over the whole of its target, and every cell written at every frame, whatever is seen
  /// and whatever changed: what the tests hold the pictures against. The program never asks for it
  pub whole: bool,
  /// the frame's stats, then the ring of sparks
  stats: wgpu::Buffer,
  card: wgpu::Buffer,
  /// the blend's changed cells and their counts, and how many this frame
  blend: wgpu::Buffer,
  nblend: u32,
  /// the icons as last sent, and which
  icons: wgpu::Buffer,
  icons_key: String,
  gather_group: Option<wgpu::BindGroup>,
  compute_group: Option<wgpu::BindGroup>,
  cells_group: Option<wgpu::BindGroup>,
  sparks_group: Option<wgpu::BindGroup>,
  /// the dispatch this frame needs, in workgroups (none: nothing to do)
  pending: Option<(u32, u32, u32)>,
  frames: u32,
  /// whether this frame's light is summed (`SUMS_EVERY`)
  sums: bool,
  /// the stats read back: buffers to copy into, which are mapped or on their way to it, and the newest read
  readback: Vec<(wgpu::Buffer, Option<Summed>)>,
  next_readback: usize,
  /// the read buffer the commands just recorded copy into, to be mapped once they went, and what of
  to_map: Option<(usize, Summed)>,
  latest: Arc<Mutex<Option<LightStats>>>,
  /// stats read since the frame's thread last took them
  fresh: Option<LightStats>,
  /// the palette as last written, in linear light, whether each state glows in the fourth place
  /// the colours and the states that glow the palette's buffer has
  palette_of: Option<(Palette, Vec<bool>)>,
  /// how many palettes were sent
  palettes: u32,
  /// the frame whose cells the cells' buffer has, or that has them in buffers of its own: kept until another is, so that those are not
  /// written meanwhile
  held: Option<Arc<Frame>>,
  /// a zoomed-out frame too large to send in one draw, sent a part a draw into `host_back`
  /// while the frame before is drawn, how many of its bytes are there, and the most live cells of a block among them
  host_back: wgpu::Buffer,
  staged: Option<(Arc<Frame>, u64, u32)>,
  /// the part of the staged frame this draw sends, by what is there once it went, and the belt it goes through: its chunks are
  /// used again once the device has copied from them, so a part allocates nothing
  due: Option<(u64, u32)>,
  /// the draws the newest frame takes to send: 1, or more for a zoomed-out frame too large for
  /// one (the engine is asked for frames no faster than they are shown)
  pub parts: u32,
  /// where frames the renderer lets go of are dropped (`let_go`); none: here
  pub let_go: Option<mpsc::Sender<Arc<Frame>>>,
  belt: wgpu::util::StagingBelt,
  /// the share of live cells in the densest block of the frame drawn, for the gain: found once a
  /// frame, as it is sent (none for a frame of cells). That of a frame whose blocks were made on the device
  /// is counted there, and comes back with its stats: until then, that of the frame before stands
  pub densest: Option<f64>,
  /// the frame whose stats came back last, and its view; and whether the one drawn has any cells to be counted
  counted: (Weak<Frame>, Option<View>),
  countable: bool,
  /// the frame whose cells the cells' buffer has: none, where it was made anew, or a gather writes it
  host_of: Weak<Frame>,
  /// the bytes of `host_back` to copy into `host` before this draw's passes: the staged frame
  /// is all there
  copy_back: Option<u64>,
  /// the frame in hand is a zoomed-out one reduced on the device (`FrameLayout::Blocks`), to be copied into the
  /// cells' buffer before the passes read it: its count words' bytes, and whether its mean colours follow them
  blocks_due: Option<(u64, bool)>,
  /// paint the sparks
  sparks_on: bool,
  /// in a timing run: the passes' times on the GPU
  pub timing: Option<Timing>,
  text: wgpu::RenderPipeline,
  text_layout: wgpu::BindGroupLayout,
  text_uniform: wgpu::Buffer,
  sampler: wgpu::Sampler,
  atlas: Option<(wgpu::BindGroup, [f32; 2])>,
  quads: wgpu::Buffer,
  quad_cap: usize,
  /// the dial's squares as last drawn, in three parts that change at their own pace: the ring that
  /// turns, the band with its needle, the ring of the seconds. Each is drawn again only when what it
  /// was drawn from is another
  dial_ring: Option<DialCache<u32>>,
  dial_band: Option<DialCache<super::dial::Band>>,
  dial_held: Option<DialCache<Vec<crate::app::scene::HeldSecond>>>,
  /// the slots' quads of the frame before: their list is written over, not grown anew at every frame
  slot_quads: Vec<Quad>,
  /// what the screen's uniform has ([`Resources::write_screen`])
  screen: Option<[f32; 4]>,
  ranges: HashMap<Slot, std::ops::Range<u32>>,
  /// how the last build placed the slots, and its faces
  pub slots: Vec<SlotPlace>,
  pub faces: Vec<Face>,
  /// a visual's body was drawn anew for the frame uploaded last
  vis_drawn: bool,
  /// egui's builds taken, counted: the build a visual's marks or the chrome's halo were made with
  pub builds: u64,
  /// the lamps that are on, as the last build placed them: drawn past paper white on a display in
  /// HDR, from an atlas of their own (`LampCallback`)
  pub lamps: Vec<LitLamp>,
  /// the wires under a page of settings that light runs along, likewise
  pub wires: controls::wire::Feed,
  sent: controls::wire::Sent,
  /// where the chrome set the words of the visuals with nothing to show, as the last build placed them
  pub gaps: Vec<(crate::vis::VisId, super::vis::empty::Gap)>,
  lamp_atlas: Option<LampAtlas>,
  lamp_quads: wgpu::Buffer,
  lamp_ranges: Vec<std::ops::Range<u32>>,
  /// what the lamps' quads were made of: the build that placed them, the levels, the target and its scale
  lamps_of: Option<(u64, crate::app::light::Levels, [u32; 2], u32)>,
  /// the visuals (`compose::vis`): their pipeline, their pictures, their quads and each one's range
  vis: wgpu::RenderPipeline,
  vis_layout: wgpu::BindGroupLayout,
  vis_group: Option<wgpu::BindGroup>,
  near: wgpu::Sampler,
  /// each visual's maps, and the texture of a visual without any
  maps: HashMap<crate::vis::VisId, VisMaps>,
  no_maps: wgpu::Texture,
  pics: (wgpu::Texture, String),
  atlas_view: Option<wgpu::TextureView>,
  vis_quads: wgpu::Buffer,
  /// each visual's quads among them: its body's, and its foot's (the feet after every body)
  vis_ranges: HashMap<crate::vis::VisId, std::ops::Range<u32>>,
  vis_feet: HashMap<crate::vis::VisId, std::ops::Range<u32>>,
  /// what lies over each visual's marks; the tip of the mark read, and the reading in the probe's panel
  vis_over: HashMap<crate::vis::VisId, std::ops::Range<u32>>,
  tip: std::ops::Range<u32>,
  probe_reading: std::ops::Range<u32>,
  reads_kept: ReadsKept,
  /// how many of each visual's body's quads, its first, are drawn under its vector marks
  vis_under: HashMap<crate::vis::VisId, u32>,
  /// the visuals' quads of the last frame: kept for their room, as a frame's tens of thousands of
  /// quads in fresh vectors cost their pages' first touches every frame (a visual's own are kept
  /// with it, [`VisKept`])
  vis_q: Vec<super::vis::VQuad>,
  /// each visual's marks as last made, and what they were made of ([`VisKept`])
  vis_kept: HashMap<crate::vis::VisId, VisKept>,
  net: wgpu::RenderPipeline,
  /// what draws the hairlines, in their order
  net_hairs: [wgpu::RenderPipeline; 5],
  net_layout: wgpu::BindGroupLayout,
  nets: HashMap<crate::vis::VisId, NetMesh>,
  /// the blur behind the panels
  backdrop: Backdrop,
}

impl Resources {
  pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, paper: f32) -> Resources {
    Resources::with_ramp(device, format, paper, Ramp::Dithered)
  }

  /// The same, the ground's ramp as `ramp` says.
  pub fn with_ramp(device: &wgpu::Device, format: wgpu::TextureFormat, paper: f32, ramp: Ramp) -> Resources {
    let p_wgsl = p_wgsl();
    let common = format!("{p_wgsl}\n{}", COMMON_WGSL.replace("__LIT__", &format!("{LIT:.1}")));
    let cs = wgpu::ShaderStages::COMPUTE;
    let fs = wgpu::ShaderStages::FRAGMENT;
    let vfs = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let uniform = wgpu::BufferBindingType::Uniform;
    // the compute pass: the frame (group 0) and ours (group 1)
    let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("ghl frame"), entries: &ghl::gpu::frames::GpuFrame::layout_entries(cs) });
    let gather_layout =
      device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("gather"), entries: &[layout_entry(0, cs, uniform), layout_entry(1, cs, rw())] });
    let compute_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("light"),
      entries: &[
        layout_entry(0, cs, uniform),
        layout_entry(1, cs, ro()),
        layout_entry(2, cs, ro()),
        layout_entry(3, cs, rw()),
        layout_entry(4, cs, rw()),
        layout_entry(5, cs, rw()),
        layout_entry(6, cs, ro()),
        layout_entry(7, cs, rw()),
      ],
    });
    let compute = |label: &str, src: String, layouts: &[Option<&wgpu::BindGroupLayout>], entries: &[&str]| -> Vec<wgpu::ComputePipeline> {
      let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) });
      let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: layouts, immediate_size: 0 });
      entries
        .iter()
        .map(|e| {
          device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(e),
            layout: Some(&pl),
            module: &module,
            entry_point: Some(e),
            compilation_options: Default::default(),
            cache: None,
          })
        })
        .collect()
    };
    let gather = compute("gather", format!("{}\n{p_wgsl}\n{GATHER_WGSL}", ghl::frame_wgsl(0)), &[Some(&frame_layout), Some(&gather_layout)], &["gather"]).remove(0);
    let gather_planes =
      compute("gather by planes", format!("{}\n{p_wgsl}\n{GATHER_PLANES_WGSL}", ghl::frame_wgsl(0)), &[Some(&frame_layout), Some(&gather_layout)], &["gather_planes"]).remove(0);
    let mut v = compute(
      "light",
      format!("{common}\n{LIGHT_WORD_WGSL}\n{}", UPDATE_WGSL.replace("__SPARKS__", &SPARKS.to_string())),
      &[Some(&compute_layout)],
      &["update", "finish", "drift", "scatter"],
    );
    let (scatter, drift, finish, update) = (v.remove(3), v.remove(2), v.remove(1), v.remove(0));

    let cells_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("cells"),
      entries: &[
        layout_entry(0, vfs, uniform),
        layout_entry(1, fs, ro()),
        layout_entry(2, fs, ro()),
        layout_entry(3, fs, ro()),
        layout_entry(4, fs, ro()),
        layout_entry(5, fs, ro()),
        layout_entry(6, fs, ro()),
        layout_entry(7, fs, ro()),
      ],
    });
    let src = format!("{p_wgsl}\n{LIGHT_WORD_WGSL}\n{OUT_WGSL}\n{}\n{}\n{CELLS_WGSL}\n{}", ground_wgsl(ramp), super::lattice::WGSL, super::dust::wgsl());
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cells"), source: wgpu::ShaderSource::Wgsl(src.into()) });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("cells"), bind_group_layouts: &[Some(&cells_layout)], immediate_size: 0 });
    let target = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
    let cells_of = |entry: &str| {
      device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("cells"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(entry), compilation_options: Default::default(), targets: &target }),
        multiview_mask: None,
        cache: None,
      })
    };
    let (cells, cells_bare, cells_quarter) = (cells_of("fs"), cells_of("bare"), cells_of("quarter"));
    let dust = super::dust::DustPass::new(device, &module, &pl, &target);

    let sparks_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("sparks"),
      entries: &[layout_entry(0, vfs, uniform), layout_entry(1, fs, ro()), layout_entry(2, wgpu::ShaderStages::VERTEX, ro())],
    });
    let src = format!("{p_wgsl}\n{OUT_WGSL}\n{SPARKS_WGSL}");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sparks"), source: wgpu::ShaderSource::Wgsl(src.into()) });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("sparks"), bind_group_layouts: &[Some(&sparks_layout)], immediate_size: 0 });
    let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
    let target = [Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::COLOR })];
    let sparks_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("sparks"),
      layout: Some(&pl),
      vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
      primitive: wgpu::PrimitiveState::default(),
      depth_stencil: None,
      multisample: Default::default(),
      fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &target }),
      multiview_mask: None,
      cache: None,
    });

    let storage = |label: &str, size: u64, extra: wgpu::BufferUsages| {
      device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | extra,
        mapped_at_creation: false,
      })
    };
    let none = wgpu::BufferUsages::empty();
    let params = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("cells params"),
      size: std::mem::size_of::<Params>() as u64,
      usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    let palette = storage("palette", 256 * 16, none);
    let host = storage("host cells", 4 * 1024 * 1024, none);
    let hist = storage("cells' history", 16 * 1024 * 1024, none);
    let lights = storage("cells' light", 16 * 1024 * 1024, none);
    let chg = storage("cells changed", 16 * 1024 * 1024, none);
    let stats = storage("light stats and sparks", 32 + SPARKS * 32, wgpu::BufferUsages::COPY_SRC);
    let card = storage("test card", 64 * 32, none);
    let blend = storage("blend", 64 * 1024, none);
    let icons = storage("icons", 16, none);
    let readback = (0..3)
      .map(|_| {
        (
          device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light stats read"),
            size: 32,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
          }),
          None,
        )
      })
      .collect();

    let tmodule = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("slots"), source: wgpu::ShaderSource::Wgsl(format!("{}{TEXT_WGSL}", ground_wgsl(ramp)).into()) });
    let text_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("slots"),
      entries: &[
        layout_entry(0, vfs, uniform),
        wgpu::BindGroupLayoutEntry {
          binding: 1,
          visibility: fs,
          ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
          count: None,
        },
        wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
      ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("slots"), bind_group_layouts: &[Some(&text_layout)], immediate_size: 0 });
    let ttarget = [Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })];
    let text = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("slots"),
      layout: Some(&pl),
      vertex: wgpu::VertexState {
        module: &tmodule,
        entry_point: Some("vs"),
        compilation_options: Default::default(),
        buffers: &[Some(wgpu::VertexBufferLayout {
          array_stride: std::mem::size_of::<Quad>() as u64,
          step_mode: wgpu::VertexStepMode::Instance,
          attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32],
        })],
      },
      primitive: wgpu::PrimitiveState::default(),
      depth_stencil: None,
      multisample: Default::default(),
      fragment: Some(wgpu::FragmentState { module: &tmodule, entry_point: Some("fs"), compilation_options: Default::default(), targets: &ttarget }),
      multiview_mask: None,
      cache: None,
    });
    let vmodule = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("visuals"), source: wgpu::ShaderSource::Wgsl(VIS_WGSL.into()) });
    let tex = |binding| wgpu::BindGroupLayoutEntry {
      binding,
      visibility: fs,
      ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
      count: None,
    };
    let vis_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("visuals"),
      entries: &[
        layout_entry(0, vfs, uniform),
        tex(1),
        wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        tex(3),
        wgpu::BindGroupLayoutEntry { binding: 4, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        tex(5),
      ],
    });
    let vpl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("visuals"), bind_group_layouts: &[Some(&vis_layout)], immediate_size: 0 });
    let vis = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("visuals"),
      layout: Some(&vpl),
      vertex: wgpu::VertexState {
        module: &vmodule,
        entry_point: Some("vs"),
        compilation_options: Default::default(),
        buffers: &[Some(wgpu::VertexBufferLayout {
          array_stride: std::mem::size_of::<super::vis::VQuad>() as u64,
          step_mode: wgpu::VertexStepMode::Instance,
          attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
        })],
      },
      primitive: wgpu::PrimitiveState::default(),
      depth_stencil: None,
      multisample: Default::default(),
      fragment: Some(wgpu::FragmentState { module: &vmodule, entry_point: Some("fs"), compilation_options: Default::default(), targets: &ttarget }),
      multiview_mask: None,
      cache: None,
    });
    let near = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Nearest, min_filter: wgpu::FilterMode::Nearest, ..Default::default() });
    let nmodule = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("networks"), source: wgpu::ShaderSource::Wgsl(NET_WGSL.into()) });
    let net_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("networks"),
      entries: &[layout_entry(0, vfs, uniform), layout_entry(1, wgpu::ShaderStages::VERTEX, ro())],
    });
    let npl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("networks"), bind_group_layouts: &[Some(&net_layout)], immediate_size: 0 });
    // the hairlines' five goes ([`NET_WGSL`])
    let by = |src_factor, dst_factor, operation| wgpu::BlendComponent { src_factor, dst_factor, operation };
    let more = by(wgpu::BlendFactor::One, wgpu::BlendFactor::One, wgpu::BlendOperation::Add);
    let least = by(wgpu::BlendFactor::One, wgpu::BlendFactor::One, wgpu::BlendOperation::Min);
    let laid = by(wgpu::BlendFactor::DstAlpha, wgpu::BlendFactor::OneMinusDstAlpha, wgpu::BlendOperation::Add);
    let spent = by(wgpu::BlendFactor::Zero, wgpu::BlendFactor::Zero, wgpu::BlendOperation::Add);
    let goes = |blend, write_mask| [Some(wgpu::ColorTargetState { format, blend, write_mask })];
    let hairs = [
      ("none", goes(None, wgpu::ColorWrites::ALPHA)),
      ("cover", goes(Some(wgpu::BlendState { color: more, alpha: more }), wgpu::ColorWrites::ALPHA)),
      ("cap", goes(Some(wgpu::BlendState { color: least, alpha: least }), wgpu::ColorWrites::ALPHA)),
      ("ink", goes(Some(wgpu::BlendState { color: laid, alpha: spent }), wgpu::ColorWrites::ALL)),
      ("whole", goes(None, wgpu::ColorWrites::ALPHA)),
    ];
    let net_of = |entry: &str, targets: &[Option<wgpu::ColorTargetState>]| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("networks"),
      layout: Some(&npl),
      vertex: wgpu::VertexState {
        module: &nmodule,
        entry_point: Some("vs"),
        compilation_options: Default::default(),
        buffers: &[Some(wgpu::VertexBufferLayout {
          array_stride: std::mem::size_of::<super::vis::net::MVert>() as u64,
          step_mode: wgpu::VertexStepMode::Vertex,
          attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32, 2 => Uint32],
        })],
      },
      primitive: wgpu::PrimitiveState::default(),
      depth_stencil: None,
      multisample: Default::default(),
      fragment: Some(wgpu::FragmentState { module: &nmodule, entry_point: Some(entry), compilation_options: Default::default(), targets }),
      multiview_mask: None,
      cache: None,
    });
    let net = net_of("fs", &ttarget);
    let net_hairs = hairs.map(|(entry, target)| net_of(entry, &target));
    let pics = (pics_texture(device, 1, 1), String::new());
    let vis_quads = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("visuals"),
      size: 1 << 16,
      usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    let text_uniform = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("slots"),
      size: 16,
      usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let quad_cap = 16384;
    let quads = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("slot glyphs"),
      size: (quad_cap * std::mem::size_of::<Quad>()) as u64,
      usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    let backdrop = Backdrop::new(device, format);
    let halo = super::halo::Halo::new(device, format, &backdrop.layout, ramp);
    let mut r = Resources {
      encoding: Encoding::of(format),
      float: matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rgba32Float),
      paper,
      gather,
      gather_planes,
      by_planes: false,
      update,
      scatter,
      finish,
      drift,
      frame_layout,
      gather_layout,
      compute_layout,
      frame0: None,
      gate: super::gate::GatePass::new(device, format),
      hand: super::hand::HandPass::new(device, format, ramp),
      cells,
      cells_bare,
      bare: false,
      cells_quarter,
      cells_layout,
      dust,
      sparks_pipe,
      sparks_layout,
      params,
      palette,
      host,
      hist,
      lights,
      chg,
      fresh_frame: 0,
      left: Left { of: Weak::new(), half: 0, last: None, lit_by: None, blended: false, summed_at: f64::NEG_INFINITY },
      in_hand: None,
      recorded: true,
      ov_q: Vec::new(),
      marks_q: Vec::new(),
      washes: 0,
      marks_of: None,
      accent: None,
      ov_quads: device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("overlays"),
        size: 64 * 1024,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      }),
      ov_n: 0,
      ov_marks: 0,
      corner: None,
      halo,
      chrome_cover: None,
      whole: false,
      stats,
      card,
      blend,
      nblend: 0,
      icons,
      icons_key: String::new(),
      gather_group: None,
      compute_group: None,
      cells_group: None,
      sparks_group: None,
      pending: None,
      frames: 0,
      sums: false,
      readback,
      next_readback: 0,
      to_map: None,
      latest: Arc::new(Mutex::new(None)),
      fresh: None,
      palette_of: None,
      palettes: 0,
      held: None,
      host_back: device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("host counts, a part a draw"),
        size: 4,
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      }),
      staged: None,
      due: None,
      parts: 1,
      let_go: None,
      belt: wgpu::util::StagingBelt::new(device.clone(), PART),
      densest: None,
      counted: (Weak::new(), None),
      countable: false,
      host_of: Weak::new(),
      copy_back: None,
      blocks_due: None,
      sparks_on: false,
      timing: None,
      text,
      text_layout,
      text_uniform,
      sampler,
      atlas: None,
      quads,
      quad_cap,
      dial_ring: None,
      dial_band: None,
      dial_held: None,
      slot_quads: Vec::new(),
      screen: None,
      ranges: HashMap::new(),
      slots: Vec::new(),
      lamps: Vec::new(),
      wires: Default::default(),
      sent: Default::default(),
      gaps: Vec::new(),
      lamp_atlas: None,
      lamp_quads: device.create_buffer(&wgpu::BufferDescriptor { label: Some("lamps"), size: 64 * 64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
      lamp_ranges: Vec::new(),
      lamps_of: None,
      faces: Vec::new(),
      vis_drawn: false,
      builds: 0,
      vis,
      vis_layout,
      vis_group: None,
      near,
      maps: HashMap::new(),
      no_maps: maps_texture(device, 1, 1),
      pics,
      atlas_view: None,
      vis_quads,
      vis_ranges: HashMap::new(),
      vis_feet: HashMap::new(),
      vis_over: HashMap::new(),
      tip: 0..0,
      probe_reading: 0..0,
      reads_kept: ReadsKept::default(),
      vis_under: HashMap::new(),
      vis_q: Vec::new(),
      vis_kept: HashMap::new(),
      net,
      net_hairs,
      net_layout,
      nets: HashMap::new(),
      backdrop,
    };
    r.make_groups(device);
    r
  }

  /// The bind groups of the buffers as they are now: one a direction of the history's ping-pong.
  fn make_groups(&mut self, device: &wgpu::Device) {
    fn e(b: u32, buf: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
      wgpu::BindGroupEntry { binding: b, resource: buf.as_entire_binding() }
    }
    self.gather_group =
      Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("gather"), layout: &self.gather_layout, entries: &[e(0, &self.params), e(1, &self.host)] }));
    self.compute_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("light"),
      layout: &self.compute_layout,
      entries: &[e(0, &self.params), e(1, &self.palette), e(2, &self.host), e(3, &self.hist), e(4, &self.stats), e(5, &self.lights), e(6, &self.blend), e(7, &self.chg)],
    }));
    self.cells_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("cells"),
      layout: &self.cells_layout,
      entries: &[e(0, &self.params), e(1, &self.palette), e(2, &self.lights), e(3, &self.stats), e(4, &self.card), e(5, &self.icons), e(6, &self.hist), e(7, &self.chg)],
    }));
    self.sparks_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("sparks"),
      layout: &self.sparks_layout,
      entries: &[e(0, &self.params), e(1, &self.palette), e(2, &self.stats)],
    }));
  }

  pub fn set_paper(&mut self, paper: f32) {
    self.paper = paper;
  }

  /// egui's font atlas, bound again whenever egui makes it anew.
  pub fn bind_atlas(&mut self, device: &wgpu::Device, renderer: &egui_wgpu::Renderer) {
    let Some(t) = renderer.texture(&egui::TextureId::default()).and_then(|t| t.texture.as_ref()) else { return };
    let view = t.create_view(&Default::default());
    let size = [t.width() as f32, t.height() as f32];
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("slots"),
      layout: &self.text_layout,
      entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: self.text_uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
      ],
    });
    self.atlas = Some((group, size));
    self.atlas_view = Some(view);
    self.bind_vis(device);
  }

  /// The visuals' bind group: the screen, egui's atlas, the pictures, and a visual's maps (none);
  /// the groups of the visuals with maps made again with it.
  fn bind_vis(&mut self, device: &wgpu::Device) {
    self.vis_group = self.vis_bind(device, &self.no_maps);
    let groups: Vec<_> = self.maps.iter().map(|(id, m)| (*id, self.vis_bind(device, &m.tex))).collect();
    for (id, g) in groups {
      if let Some(m) = self.maps.get_mut(&id) {
        m.group = g;
      }
    }
  }

  fn vis_bind(&self, device: &wgpu::Device, maps: &wgpu::Texture) -> Option<wgpu::BindGroup> {
    let view = self.atlas_view.as_ref()?;
    let pics = self.pics.0.create_view(&Default::default());
    let maps = maps.create_view(&Default::default());
    Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("visuals"),
      layout: &self.vis_layout,
      entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: self.text_uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&pics) },
        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.near) },
        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&maps) },
      ],
    }))
  }

  /// A visual's maps on the device: its texture grown where they no longer fit (what it held
  /// copied across), the maps made this frame written into it.
  fn vis_maps(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: crate::vis::VisId, uses: Vec<super::vis::MapUse>) {
    if uses.is_empty() {
      self.maps.remove(&id);
      return;
    }
    let most = device.limits().max_texture_dimension_2d;
    let w = uses.iter().map(|u| u.w).max().unwrap_or(1).min(most);
    let h = uses.iter().map(|u| u.y0 + u.h).max().unwrap_or(1).min(most);
    if self.maps.get(&id).is_none_or(|m| m.size.0 < w || m.size.1 < h) {
      let old = self.maps.remove(&id);
      let size = (w.next_power_of_two().clamp(64, most), h.next_power_of_two().clamp(64, most));
      let tex = maps_texture(device, size.0, size.1);
      let mut have = Vec::new();
      if let Some(o) = old {
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("visual's maps") });
        enc.copy_texture_to_texture(
          wgpu::TexelCopyTextureInfo { texture: &o.tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
          wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
          wgpu::Extent3d { width: o.size.0.min(size.0), height: o.size.1.min(size.1), depth_or_array_layers: 1 },
        );
        submit(queue, [enc.finish()]);
        have = o.have;
      }
      let group = self.vis_bind(device, &tex);
      self.maps.insert(id, VisMaps { tex, size, have, group });
    }
    let Some(m) = self.maps.get_mut(&id) else { return };
    for u in &uses {
      let Some(px) = &u.px else { continue };
      if u.w > m.size.0 || u.y0 + u.h > m.size.1 {
        continue;
      }
      queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &m.tex, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: u.y0, z: 0 }, aspect: wgpu::TextureAspect::All },
        px,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * u.w), rows_per_image: Some(u.h) },
        wgpu::Extent3d { width: u.w, height: u.h, depth_or_array_layers: 1 },
      );
    }
    m.have = uses.iter().map(|u| (u.key, u.y0, u.w, u.h)).collect();
    // the pixels, written to the queue, for the next maps to be built in
    for u in uses {
      if let Some(px) = u.px {
        super::vis::give_back(px);
      }
    }
  }

  /// The visuals of `live` as quads, a range a visual, drawn by each one's [`VisCallback`]. What
  /// each took to make, in seconds of `clock`, is returned. A visual's body is made again only
  /// where what it is made of changed, or where what changed in its data still flashes
  /// ([`FLASH_STEP`]); its foot, where its numbers changed. The quads are sent where any were made
  /// again: the feet alone where only they were.
  pub fn visuals(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, live: &Live, ppp: f32, now: f64, clock: &dyn Fn() -> f64) -> Vec<(crate::vis::VisId, f64)> {
    self.draws(live);
    let mut times = Vec::new();
    self.vis_drawn = false;
    if live.visuals.is_empty() {
      self.vis_ranges.clear();
      self.vis_feet.clear();
      self.vis_over.clear();
      self.vis_under.clear();
      self.vis_kept.clear();
      (self.tip, self.probe_reading, self.reads_kept) = (0..0, 0..0, ReadsKept::default());
      return times;
    }
    // the pictures, sent again where the rule changed
    if let Some(p) = &live.pics {
      if p.key != self.pics.1 && p.w > 0 && p.h > 0 {
        let t = pics_texture(device, p.w, p.h);
        queue.write_texture(
          wgpu::TexelCopyTextureInfo { texture: &t, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
          &p.rgba,
          wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * p.w), rows_per_image: Some(p.h) },
          wgpu::Extent3d { width: p.w, height: p.h, depth_or_array_layers: 1 },
        );
        self.pics = (t, p.key.clone());
        self.bind_vis(device);
      }
    }
    let Some((_, atlas)) = self.atlas else {
      self.vis_ranges.clear();
      self.vis_feet.clear();
      self.vis_over.clear();
      (self.tip, self.probe_reading) = (0..0, 0..0);
      return times;
    };
    let (mut bodies, mut feet, mut faded) = (false, false, false);
    // the tip and the probe's reading, made again where what they say or where changed
    let reads_key = (live.reads.clone(), ppp, atlas, self.builds);
    if self.reads_kept.key.as_ref() != Some(&reads_key) {
      feet = true;
      let made = |draw: &dyn Fn(&mut super::vis::Pen)| {
        let mut pen = super::vis::Pen::new(&self.faces, ppp, atlas, live.pics.as_deref(), live.vis_light, now, &live.palette);
        draw(&mut pen);
        pen.drawn().q
      };
      let tip = live.reads.tip.as_ref().map(|t| made(&|p| super::vis::marks::draw_tip(p, t))).unwrap_or_default();
      let probe = live.reads.probe.as_ref().map(|(r, v)| made(&|p| {
        super::vis::marks::draw_reading(p, *r, v);
      })).unwrap_or_default();
      self.reads_kept = ReadsKept { key: Some(reads_key), tip, probe };
    }
    for d in &live.visuals {
      // (an opacity that changed: its marks are as they were, and laid anew)
      if let Some(k) = self.vis_kept.get_mut(&d.id) {
        faded |= std::mem::replace(&mut k.alpha, d.alpha) != d.alpha;
      }
      if let Some(m) = self.nets.get_mut(&d.id) {
        m.style(queue, d.alpha, None);
      }
      let t0 = clock();
      let plays = super::vis::plays(d, now);
      let gap = self.gaps.iter().find(|g| g.0 == d.id && d.empty.is_some()).map(|g| g.1);
      let key = VisKey { gap, ..VisKey::of(d, ppp, live, atlas, self.builds, plays.map(|p| p.0)) };
      let foot_key = FootKey::of(d, ppp, atlas, self.builds);
      // (a flash falls back from the time its data came, or the generation it plays did: those of every
      // part past it, the marks stay as they are made now)
      let came = [d.got.as_ref().map(|g| g.at), d.also.as_ref().map(|g| g.at), plays.map(|p| p.1)];
      let settled = came.into_iter().flatten().all(|at| now - at >= live.vis_light.fall);
      let kept = self.vis_kept.get(&d.id);
      let body_kept = kept.is_some_and(|k| k.key == key && (k.settled || (!settled && now - k.made < FLASH_STEP)));
      let foot_kept = kept.is_some_and(|k| k.foot_key == foot_key);
      let over_kept = body_kept && kept.is_some_and(|k| k.over_key.as_ref().is_some_and(|o| o.0 == d.over && o.1 == k.made));
      if body_kept && foot_kept && over_kept {
        times.push((d.id, clock() - t0));
        continue;
      }
      let mut k = self.vis_kept.remove(&d.id).unwrap_or_else(|| VisKept { key: key.clone(), made: now, settled, marks: Vec::new(), under: 0, foot_key: foot_key.clone(), foot: Vec::new(), alpha: d.alpha, cells: Vec::new(), over_key: None, over: Vec::new() });
      if !body_kept {
        bodies = true;
        let have = self.maps.get(&d.id).map(|m| m.have.clone()).unwrap_or_default();
        let mut pen = super::vis::Pen::new(&self.faces, ppp, atlas, live.pics.as_deref(), live.vis_light, now, &live.palette).into_buffer(std::mem::take(&mut k.marks));
        pen.maps_have = &have;
        pen.gap = gap;
        super::vis::draw_body(&mut pen, d);
        let drawn = pen.drawn();
        // (one with no flash in it has nothing to fall back: it stays until its data change)
        let settled = settled || !drawn.falls;
        // (the marks under its vector marks first: they are drawn before them)
        let under = drawn.under.len() as u32;
        let marks = if under == 0 {
          drawn.q
        } else {
          let mut m = drawn.under;
          m.extend_from_slice(&drawn.q);
          m
        };
        k.cells = drawn.cells_at;
        k.under = under;
        self.vis_maps(device, queue, d.id, drawn.maps);
        // a network: its mesh made where it is new, its styles with the body
        match drawn.net {
          Some(nr) => self.net_mesh(device, queue, d.id, &nr, ppp, d.alpha),
          None => {
            self.nets.remove(&d.id);
          }
        }
        (k.key, k.made, k.settled, k.marks) = (key, now, settled, marks);
      }
      if !foot_kept || !body_kept {
        feet = true;
        let mut pen = super::vis::Pen::new(&self.faces, ppp, atlas, live.pics.as_deref(), live.vis_light, now, &live.palette).into_buffer(std::mem::take(&mut k.foot));
        super::vis::draw_foot(&mut pen, d);
        (k.foot_key, k.foot) = (foot_key, pen.drawn().q);
      }
      if !over_kept {
        feet = true;
        let mut pen = super::vis::Pen::new(&self.faces, ppp, atlas, live.pics.as_deref(), live.vis_light, now, &live.palette).into_buffer(std::mem::take(&mut k.over));
        super::vis::marks::draw_over(&mut pen, &k.cells, &d.over);
        (k.over_key, k.over) = (Some((d.over.clone(), k.made)), pen.drawn().q);
      }
      self.vis_kept.insert(d.id, k);
      times.push((d.id, clock() - t0));
    }
    // the visuals no longer open forgotten; the bodies laid end to end, then the feet, and sent
    // where any were made again, or the visuals or their order changed
    let ids: Vec<crate::vis::VisId> = live.visuals.iter().map(|d| d.id).collect();
    self.vis_kept.retain(|id, _| ids.contains(id));
    let mut order = self.vis_ranges.iter().map(|(id, r)| (r.start, *id)).collect::<Vec<_>>();
    order.sort_unstable_by_key(|&(start, _)| start);
    let same_order = order.len() == ids.len() && order.iter().zip(&ids).all(|((_, a), b)| a == b);
    if same_order && !bodies && !feet && !faded {
      return times;
    }
    self.vis_drawn = bodies;
    let mut q = std::mem::take(&mut self.vis_q);
    // (the bodies as they were where only feet were made again: those after them written anew)
    let from = if same_order && !bodies && !faded { self.vis_ranges.values().map(|r| r.end).max().unwrap_or(0) as usize } else { 0 };
    q.truncate(from);
    if from == 0 {
      q.clear();
      self.vis_ranges.clear();
      self.vis_under.clear();
      for id in &ids {
        let Some(k) = self.vis_kept.get(id) else { continue };
        let start = q.len() as u32;
        lay(&mut q, &k.marks, k.alpha);
        self.vis_ranges.insert(*id, start..q.len() as u32);
        self.vis_under.insert(*id, k.under);
      }
    }
    let tail = q.len();
    self.vis_feet.clear();
    for id in &ids {
      let Some(k) = self.vis_kept.get(id) else { continue };
      let start = q.len() as u32;
      lay(&mut q, &k.foot, k.alpha);
      self.vis_feet.insert(*id, start..q.len() as u32);
    }
    self.vis_over.clear();
    for id in &ids {
      let Some(k) = self.vis_kept.get(id) else { continue };
      let start = q.len() as u32;
      lay(&mut q, &k.over, k.alpha);
      self.vis_over.insert(*id, start..q.len() as u32);
    }
    for (made, range) in [(&self.reads_kept.tip, &mut self.tip), (&self.reads_kept.probe, &mut self.probe_reading)] {
      let start = q.len() as u32;
      q.extend_from_slice(made);
      *range = start..q.len() as u32;
    }
    if !q.is_empty() {
      let size = std::mem::size_of::<super::vis::VQuad>();
      let need = (q.len() * size) as u64;
      // (a buffer made anew has none of the bodies: they are sent too)
      let mut at = tail;
      if need > self.vis_quads.size() {
        self.vis_quads = device.create_buffer(&wgpu::BufferDescriptor {
          label: Some("visuals"),
          size: need.next_power_of_two(),
          usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
          mapped_at_creation: false,
        });
        at = 0;
      }
      let at = if from == 0 { 0 } else { at };
      if at < q.len() {
        queue.write_buffer(&self.vis_quads, (at * size) as u64, bytes(&q[at..]));
      }
    }
    self.vis_q = q;
    times
  }

  /// A visual's network on the device: tessellated again where its key changed, its styles written,
  /// at an opacity.
  fn net_mesh(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: crate::vis::VisId, nr: &super::vis::NetReq, ppp: f32, alpha: f32) {
    use wgpu::util::DeviceExt;
    let key = nr.key();
    let fresh = self.nets.get(&id).is_none_or(|m| m.key != key);
    if fresh {
      let m = super::vis::net::mesh(&nr.geo, &nr.info, nr.at, ppp, nr.sw, &nr.extra, &nr.hairs);
      if m.idx.is_empty() {
        self.nets.remove(&id);
        return;
      }
      let verts = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("network"), contents: bytes(&m.verts), usage: wgpu::BufferUsages::VERTEX });
      let idx = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("network"), contents: bytes(&m.idx), usage: wgpu::BufferUsages::INDEX });
      let styles = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("network's styles"),
        size: (m.items.max(1) * 32) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      });
      let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("network"),
        layout: &self.net_layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.text_uniform.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: styles.as_entire_binding() }],
      });
      self.nets.insert(id, NetMesh { key, verts, idx, n: m.idx.len() as u32, hairs: m.hairs, styles, group, flat: Vec::new(), alpha });
    }
    let [r, g, b] = super::halo::plate_shown(self.halo.on);
    if let Some(m) = self.nets.get_mut(&id) {
      m.style(queue, alpha, Some(nr.styles().flat_map(|(c, l)| [*c, [*l, r, g, b]]).collect()));
    }
  }

  /// The app's time a visual's body was last made at ([`Resources::visuals`]; for tests).
  pub fn visual_made(&self, v: crate::vis::VisId) -> Option<f64> {
    self.vis_kept.get(&v).map(|k| k.made)
  }

  /// How many quads a visual drew (for tests).
  pub fn visual_quads(&self, v: crate::vis::VisId) -> u32 {
    [self.vis_ranges.get(&v), self.vis_feet.get(&v)].into_iter().flatten().map(|r| r.end - r.start).sum()
  }

  /// How many quads lie over a visual's marks, and are in the tip and in the probe's reading (for
  /// tests).
  pub fn over_quads(&self, v: crate::vis::VisId) -> [u32; 3] {
    let n = |r: Option<&std::ops::Range<u32>>| r.map_or(0, |r| r.end - r.start);
    [n(self.vis_over.get(&v)), n(Some(&self.tip)), n(Some(&self.probe_reading))]
  }

  /// The frame uploaded before this one let go of, where its commands never went to the device: nothing it would have left there counts.
  fn give_up(&mut self) {
    (self.pending, self.due, self.copy_back, self.blocks_due, self.to_map) = (None, None, None, None, None);
    if let Some(h) = self.in_hand.take() {
      let_go(h.frame, self.let_go.as_ref());
    }
    self.recorded = false;
  }

  /// What this thread draws next is of `live`, and has its accent: with another than the last had, what was kept of its marks is made again.
  fn draws(&mut self, live: &Live) {
    let accent = live.light.levels.accent;
    super::theme::set_accent(accent);
    if std::mem::replace(&mut self.accent, accent) != accent {
      self.vis_kept.clear();
      (self.reads_kept, self.marks_of) = (ReadsKept::default(), None);
    }
  }

  /// What a window of one panel shows of this frame, whose visuals follow ([`Resources::visuals`]): its numbers and its lamps. It has no
  /// universe in it and no halo, which are the main window's.
  pub fn upload_panel(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, live: &Live, size: [u32; 2], ppp: f32) {
    self.draws(live);
    self.backdrop.frame += 1;
    debug_assert!(!live.light.levels.hdr, "a panel's window has no HDR output (`App::panel_lighting`)");
    self.paper = if self.float { live.light.levels.paper_value() } else { 1.0 };
    self.halo.on = false;
    self.write_slots(queue, &live.dynamic, size, ppp);
    self.write_lamps(device, queue, &live.light.levels, size, ppp);
  }

  /// This frame's cells, light and numbers, into the buffers: `size` the target in pixels, `ppp`
  /// pixels a point. Its passes are recorded by [`Resources::encode`], and [`Resources::after_submit`] is
  /// to be called once they went to the device: until then it counts for nothing.
  pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, live: &Live, size: [u32; 2], ppp: f32) {
    self.draws(live);
    self.give_up();
    self.read_stats();
    // the plates' backdrops are counted afresh at each build of egui's meshes, and the universe
    // under them is drawn into its texture once in each frame
    self.backdrop.frame += 1;
    self.backdrop.due = true;
    self.corner = live.corner;
    let Some(f) = self.frame_to_draw(device, &live.frame) else {
      // the first frame is still being sent: nothing to draw yet
      self.write_slots(queue, &live.dynamic, size, ppp);
      self.write_lamps(device, queue, &live.light.levels, size, ppp);
      return;
    };
    let f = &f;
    // a frame already on the device is not sent again: a paused universe, or the engine slower
    // than the display. (One sent in parts is copied into the cells' buffer once it is all there; the one drawn
    // meanwhile is written again where that buffer was made anew for a frame that was then given up)
    let fresh = self.copy_back.is_none() && self.host_of.as_ptr() != Arc::as_ptr(f);
    if fresh && !blocks_on_device(f) {
      self.densest = crate::app::light::densest(f);
    }
    let v = f.view;
    let lt = &live.light;
    let (mode, w, h) = match (&f.gpu, &f.pixels) {
      (Some(g), _) if matches!(g.layout, ghl::FrameLayout::Blocks { .. }) => {
        // a zoomed-out view's blocks, reduced on the device from the GPU's grid: their live cells
        // and mean colours, laid out as the host cuts them, copied into the cells' buffer on the
        // device (`encode`), where the host would have sent them
        self.frame0 = None;
        let colours = matches!(g.layout, ghl::FrameLayout::Blocks { colours: true });
        let (nx, ny) = (g.params[2], g.params[3]);
        let n = nx as u64 * ny as u64 * 4;
        if fresh {
          self.grow_host(device, if colours { 2 * n } else { n }.max(4));
          self.blocks_due = Some((n, colours));
        }
        (if colours { 3 } else { 2 }, nx, ny)
      }
      (Some(g), _) => {
        self.frame0 = Some(g.bind_group(device, &self.frame_layout));
        self.by_planes = !self.whole && g.layout == ghl::FrameLayout::Cells;
        let (w, h) = ((g.rect.w as u32).min(v.w), (g.rect.h as u32).min(v.h));
        // room for its states, gathered a word a cell
        self.grow_host(device, w.div_ceil(4) as u64 * 4 * h as u64);
        self.host_of = Weak::new();
        (0u32, w, h)
      }
      (None, Pixels::Cells(c)) if !c.is_empty() => {
        self.frame0 = None;
        if fresh {
          let mut b = c.clone();
          b.resize(c.len().div_ceil(4) * 4, 0);
          self.write_host(device, queue, &b);
          self.host_of = Arc::downgrade(f);
        }
        (1, v.w, v.h)
      }
      (None, Pixels::Counts(c)) if !c.is_empty() => {
        self.frame0 = None;
        if fresh {
          self.write_host(device, queue, bytes(c));
          self.host_of = Arc::downgrade(f);
        }
        (2, v.w, v.h)
      }
      (None, Pixels::Colours { live, mean }) if !live.is_empty() => {
        // the live cells of each block, then their mean colour
        self.frame0 = None;
        if fresh {
          self.grow_host(device, (live.len() + mean.len()) as u64 * 4);
          queue.write_buffer(&self.host, 0, bytes(live));
          queue.write_buffer(&self.host, live.len() as u64 * 4, bytes(mean));
          self.host_of = Arc::downgrade(f);
        }
        (3, v.w, v.h)
      }
      _ => {
        self.frame0 = None;
        (1, 0, 0)
      }
    };
    self.countable = w > 0 && h > 0;
    // a frame other than the one drawn last: what changed is kept for the changed cells' overlay
    let new_frame = self.left.of.as_ptr() != Arc::as_ptr(f);
    let copied = self.copy_back.is_some() || self.blocks_due.is_some();
    if !copied {
      if let Some(old) = self.held.replace(f.clone()) {
        let_go(old, self.let_go.as_ref());
      }
    }
    let p = &live.placed;
    // the frame's view may lag the placed one by a frame: draw the frame where its own view lies,
    // at its own blocks' size where the view has gone past a power of two meanwhile (drawn at the
    // view's, it stood shifted and at half or twice its size until the next frame came)
    let (px0, py0, cell) = place_frame(&v, p);

    // the history: grown to twice the frame's cells, compared with the frame before where it can be
    // a word a cell, in two halves
    let need = (w as u64 * h as u64 * 4).max(4);
    if 2 * need > self.hist.size() {
      let cap = (2 * need).next_power_of_two();
      self.hist = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cells' history"),
        size: cap,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      });
      self.lights = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cells' light"),
        size: cap / 2,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      });
      self.chg = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cells changed"),
        size: cap / 2,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      });
      // (gone, whether this frame is drawn or given up)
      self.left.last = None;
      self.make_groups(device);
    }
    let half = (self.hist.size() / 8) as u32;
    let now = lt.now;
    let (sx, sy, reset, pw, ph, dt, dpx, dpy) = match self.left.last {
      Some(l) if l.level == v.level && l.mode.min(1) == mode.min(1) && l.mode / 2 == mode / 2 && l.epoch == lt.epoch && (l.cell - cell).abs() < 1e-9 => {
        let (sx, sy) = (v.x as i128 - l.x as i128, v.y as i128 - l.y as i128);
        let far = sx.abs() > i32::MAX as i128 / 2 || sy.abs() > i32::MAX as i128 / 2;
        let dt = (now - l.now).clamp(0.0, 1.0) as f32;
        // where the cell that was at the old corner is now, in pixels
        let dpx = (px0 - sx as f64 * cell - l.px0) as f32;
        let dpy = (py0 - sy as f64 * cell - l.py0) as f32;
        (sx.clamp(-1 << 30, 1 << 30) as i32, sy.clamp(-1 << 30, 1 << 30) as i32, far, l.w, l.h, dt, dpx, dpy)
      }
      _ => (0, 0, true, 0, 0, 0.0, 0.0, 0.0),
    };
    let last = Last { x: v.x, y: v.y, w, h, level: v.level, mode, epoch: lt.epoch, px0, py0, cell, now };
    // each entry where it was: the history is written over itself, and what stands is left
    let stands = !self.whole && !reset && (sx, sy, pw, ph) == (0, 0, w, h);
    let flip = if stands { self.left.half } else { self.left.half ^ 1 };
    self.frames = self.frames.wrapping_add(1);
    if new_frame {
      self.fresh_frame = (self.fresh_frame + 1) & ((1 << 28) - 1);
    }

    let l = &lt.levels;
    // what stands is lit anew where anything but its history changed what lights it, where the frame
    // before was blended (its cells that changed were lit by that), and for each new zoomed-out frame,
    // whose blocks' counts and colours say more than their history keeps of them
    let palette_new = !self.palette_of.as_ref().is_some_and(|(p, g)| Arc::ptr_eq(p, &live.palette) && *g == lt.glows);
    self.palettes = self.palettes.wrapping_add(palette_new as u32);
    let lit_by = LitBy { palette: self.palettes, afterglow: l.afterglow, two: lt.two, mode, level: v.level, gain: lt.gain, peak: l.peak_ratio() };
    let relight = self.left.lit_by != Some(lit_by) || self.left.blended || (new_frame && mode >= 2);
    let paper = if self.float { l.paper_value() } else { 1.0 };
    self.paper = paper;
    let enc = if self.encoding == Encoding::Linear { 0u32 } else { 1 };
    // whole pixels a cell, or a block a pixel: else the fragment shader filters the cells' light
    let fine = !(cell >= 1.0 && cell.fract() == 0.0);
    // the changed cells' overlay, where it is shown: its colour and its strength
    let changed_on = live.overlays.iter().find(|d| d.ov == crate::app::overlays::Ov::Changed).map(|d| (d.colour, d.fill.max(0.2)));
    // the frame's light and what is lit are summed a frame in eight, the first among them, and
    // any frame drawn after a pause of the sums: a window that draws only what changed may draw a
    // few frames a second, and the guard against flashing reads every one of those
    let sums = self.frames % 8 == 1 || now - self.left.summed_at >= SUMS_EVERY;
    let summed_at = if sums { now } else { self.left.summed_at };
    self.sums = sums;
    let flags = (l.afterglow as u32)
      | ((reset as u32) << 1)
      | ((lt.grid as u32) << 2)
      | ((l.card as u32) << 3)
      | ((l.sparks as u32) << 4)
      | ((lt.two as u32) << 5)
      | ((l.hdr as u32) << 6)
      | ((fine as u32) << 7)
      | ((sums as u32) << 8)
      | ((new_frame as u32) << 11)
      | ((changed_on.is_some() as u32) << 12)
      | ((l.ground as u32) << 13)
      | ((live.corner.is_some() as u32) << 14)
      | ((stands as u32) << 15)
      | ((relight as u32) << 16);
    let line = super::theme::Ink::grid();
    let mut q = Params::default();
    if let Some((c, a)) = changed_on {
      q.f(44, srgb_to_linear(c[0]));
      q.f(45, srgb_to_linear(c[1]));
      q.f(46, srgb_to_linear(c[2]));
      q.f(47, a);
    }
    q.u(0, mode);
    q.u(1, w);
    q.u(2, h);
    q.u(3, enc);
    q.f(4, px0 as f32);
    q.f(5, py0 as f32);
    q.f(6, cell as f32);
    q.f(7, paper);
    q.u(8, v.level);
    q.u(9, flags);
    q.i(10, sx);
    q.i(11, sy);
    q.u(12, pw);
    q.u(13, ph);
    q.u(14, lt.card.len().min(32) as u32);
    q.u(15, self.frames);
    q.f(16, dt);
    q.f(17, l.fall);
    q.f(18, l.peak_ratio());
    q.f(19, lt.gain);
    q.f(20, l.mean / l.paper);
    q.f(21, size[0] as f32);
    q.f(22, size[1] as f32);
    // the chance a changed cell gives off a spark, from how many changed in the frame before
    let [wx, wy, ww, wh] = live.corner.unwrap_or([0, 0, size[0], size[1]]);
    let changed = self.stats().map_or(0.0, |s| s.changed * ww as f32 * wh as f32 / (cell * cell).max(1e-6) as f32);
    q.f(23, if changed > SPARK_BUDGET { SPARK_BUDGET / changed } else { 1.0 });
    q.f(24, l.paper);
    q.f(25, dpx);
    q.f(26, dpy);
    q.f(27, now as f32);
    q.i(28, v.x.rem_euclid(10) as i32);
    q.i(29, v.y.rem_euclid(10) as i32);
    q.f(30, SPARK_LIFE);
    q.u(31, self.fresh_frame);
    q.f(32, srgb_to_linear(line.r()));
    q.f(33, srgb_to_linear(line.g()));
    q.f(34, srgb_to_linear(line.b()));
    q.f(35, 1.0);
    // the half written this frame, and the one the frame before's cells are in: the other, or the same
    let (this, other) = if flip == 0 { (0, half) } else { (half, 0) };
    q.u(36, if stands { this } else { other });
    q.u(37, this);
    // how far a cell falls back in this frame, in 4,095ths of the fall
    q.u(38, ((dt / l.fall.max(0.001)) * 4095.0).ceil().min(4095.0) as u32);
    q.u(39, w * h);
    // the blend: the cells that changed within the frame's generations, on plain cells
    self.nblend = 0;
    if let (Some(Ok(b)), 1) = (&f.blend, mode) {
      let words: Vec<u32> = match &b.counts {
        ghl::blend::BlendCells::Live(c) => b.changed.iter().zip(c).flat_map(|(&k, &n)| [k, n as u32]).collect(),
        ghl::blend::BlendCells::Lifted(c) => b.changed.iter().zip(c).flat_map(|(&k, &n)| [k, n]).collect(),
      };
      if !words.is_empty() {
        let need = (words.len() * 4) as u64;
        if need > self.blend.size() {
          self.blend = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blend"),
            size: need.next_power_of_two(),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
          });
          self.make_groups(device);
        }
        queue.write_buffer(&self.blend, 0, bytes(&words));
        self.nblend = (words.len() / 2) as u32;
      }
      q.u(41, b.generations);
    }
    q.u(40, self.nblend);
    // the icons, sent again where the rule or their size changed
    let mut icons = 0u32;
    if let Some(ic) = &live.icons {
      if ic.key != self.icons_key {
        let words: Vec<u32> = ic.pixels.iter().map(|c| u32::from_le_bytes(*c)).collect();
        let need = (words.len() * 4) as u64;
        if need > self.icons.size() {
          self.icons = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("icons"),
            size: need.next_power_of_two(),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
          });
          self.make_groups(device);
        }
        queue.write_buffer(&self.icons, 0, bytes(&words));
        self.icons_key = ic.key.clone();
      }
      q.u(42, ic.size);
      icons = (1 << 9) | ((ic.multicolour as u32) << 10);
    }
    q.u(9, flags | icons);
    q.u(43, live.palette.len().min(256) as u32);
    let edges = universe_edges(&live.placed);
    for (i, e) in edges.into_iter().enumerate() {
      q.f(48 + i, e);
    }
    // cells of whole pixels in all of the window, and nothing of what the general shader looks for
    let in_all = live.corner.is_none() && edges[0] <= 0.0 && edges[1] <= 0.0 && edges[2] >= size[0] as f32 && edges[3] >= size[1] as f32;
    self.bare = !self.whole && mode < 2 && w > 0 && !fine && in_all && !l.card && changed_on.is_none() && live.icons.is_none();
    for (i, e) in [wx, wy, wx + ww, wy + wh].into_iter().enumerate() {
      q.f(52 + i, e as f32);
    }
    q.w[56..DUST_AT].copy_from_slice(&super::lattice::words(lt.crosses.as_ref(), &live.placed, edges, size));
    q.w[DUST_AT..].copy_from_slice(&super::dust::words(lt.dust.as_ref()));
    self.dust.upload(device, queue, lt.dust.as_ref(), size, ppp);
    queue.write_buffer(&self.params, 0, bytes(&q.w));
    // the palette, where it changed
    if palette_new {
      let pal: Vec<f32> = (0..256)
        .flat_map(|s| {
          let c = live.palette.get(s).copied().unwrap_or([0, 0, 0, 255]);
          let glows = lt.glows.get(s).copied().unwrap_or(true);
          [srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]), if glows { 1.0 } else { 0.0 }]
        })
        .collect();
      queue.write_buffer(&self.palette, 0, bytes(&pal));
      self.palette_of = Some((live.palette.clone(), lt.glows.clone()));
    }
    if !lt.card.is_empty() {
      let c: Vec<f32> = lt.card.iter().take(32).flat_map(|p| [p.rect[0], p.rect[1], p.rect[2], p.rect[3], p.nits, 0.0, 0.0, 0.0]).collect();
      queue.write_buffer(&self.card, 0, bytes(&c));
    }
    self.sparks_on = l.sparks;
    self.halo.on = l.halo;
    self.halo.ground = l.ground;
    self.pending = (w > 0 && h > 0).then(|| (w.div_ceil(16), h.div_ceil(16), w.div_ceil(4).div_ceil(8)));
    let leaves = Left { of: Arc::downgrade(f), half: flip, last: Some(last), lit_by: Some(lit_by), blended: self.nblend > 0, summed_at };
    self.in_hand = Some(InHand { frame: f.clone(), copied, leaves });
    self.write_slots(queue, &live.dynamic, size, ppp);
    self.write_lamps(device, queue, &live.light.levels, size, ppp);
  }

  /// The screen's size, paper white's value and the target's encoding, for the slots, the
  /// visuals and the lamps, sent where they are not what was sent last.
  fn write_screen(&mut self, queue: &wgpu::Queue, size: [u32; 2]) {
    let enc = if self.encoding == Encoding::Linear { 0.0 } else { 1.0 };
    let now = [size[0] as f32, size[1] as f32, self.paper, enc];
    if self.screen != Some(now) {
      queue.write_buffer(&self.text_uniform, 0, bytes(&now));
      self.screen = Some(now);
    }
  }

  /// The lamps that are on as quads of the visuals' pipeline, a range a lamp: each pictogram from
  /// the lamps' atlas (made again where a lamp's mask is new), and its bar, in its light
  /// ([`lamp_light`]).
  fn write_lamps(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, levels: &crate::app::light::Levels, size: [u32; 2], ppp: f32) {
    self.write_screen(queue, size);
    // (they stand still between two builds of the chrome, in the same light)
    let of = (self.builds, size, ppp.to_bits());
    if self.lamps_of.as_ref().is_some_and(|(b, l, s, p)| (*b, *s, *p) == of && l == levels) {
      return;
    }
    self.lamps_of = Some((of.0, levels.clone(), of.1, of.2));
    self.lamp_ranges.clear();
    if self.lamps.is_empty() {
      return;
    }
    let fresh = self.lamp_atlas.as_ref().is_none_or(|a| self.lamps.iter().any(|l| !a.at.contains_key(&l.mask.key)));
    if fresh {
      self.lamp_atlas = LampAtlas::new(device, queue, &self.lamps);
      self.bind_lamps(device);
    }
    let Some(a) = &self.lamp_atlas else { return };
    let (aw, ah) = (a.w as f32, a.h as f32);
    let white = [1.0 / aw, 1.0 / ah, 1.0 / aw, 1.0 / ah];
    let mut q: Vec<super::vis::VQuad> = Vec::with_capacity(self.lamps.len() * 2);
    for l in &self.lamps {
      let start = q.len() as u32;
      let (mut color, light) = lamp_light(levels, l.colour);
      color[3] *= l.alpha;
      if let Some(&(x, y)) = a.at.get(&l.mask.key) {
        let px = l.mask.px as f32;
        let c = l.icon.center() * ppp;
        let (x0, y0) = ((c.x - px / 2.0).round(), (c.y - px / 2.0).round());
        let uv = [x as f32 / aw, y as f32 / ah, (x as f32 + px) / aw, (y as f32 + px) / ah];
        q.push(super::vis::VQuad { rect: [x0, y0, px, px], uv, color, extra: [0.0, light, 0.0, 0.0] });
      }
      if let Some(b) = l.bar {
        let (x0, y0, x1, y1) = ((b.min.x * ppp).round(), (b.min.y * ppp).round(), (b.max.x * ppp).round(), (b.max.y * ppp).round());
        q.push(super::vis::VQuad { rect: [x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)], uv: white, color, extra: [0.0, light, 0.0, 0.0] });
      }
      self.lamp_ranges.push(start..q.len() as u32);
    }
    let need = (q.len() * std::mem::size_of::<super::vis::VQuad>()) as u64;
    if need > self.lamp_quads.size() {
      self.lamp_quads = device.create_buffer(&wgpu::BufferDescriptor { label: Some("lamps"), size: need.next_power_of_two(), usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    }
    queue.write_buffer(&self.lamp_quads, 0, bytes(&q));
  }

  /// The lamps' bind group: the visuals' own, with the lamps' atlas where egui's is.
  fn bind_lamps(&mut self, device: &wgpu::Device) {
    let Some(a) = &mut self.lamp_atlas else { return };
    let view = a.tex.create_view(&Default::default());
    let pics = self.pics.0.create_view(&Default::default());
    let maps = self.no_maps.create_view(&Default::default());
    a.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
      label: Some("lamps"),
      layout: &self.vis_layout,
      entries: &[
        wgpu::BindGroupEntry { binding: 0, resource: self.text_uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&pics) },
        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.near) },
        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&maps) },
      ],
    }));
  }

  fn grow_host(&mut self, device: &wgpu::Device, size: u64) {
    if size > self.host.size() {
      // (it has nobody's cells, whether this frame is drawn or given up)
      self.host_of = Weak::new();
      self.host = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("host cells"),
        size: size.next_power_of_two(),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      });
      self.make_groups(device);
    }
  }

  fn write_host(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, b: &[u8]) {
    self.grow_host(device, b.len() as u64);
    queue.write_buffer(&self.host, 0, b);
  }

  /// The frame this draw shows. The newest, unless it is a zoomed-out frame too large to send in
  /// one draw: such a frame is sent `PART` bytes a draw while the frame before is drawn, and
  /// shown once it is all there (it is in `host` once `copy_back` is done); frames that come
  /// meanwhile are passed over.
  fn frame_to_draw(&mut self, device: &wgpu::Device, newest: &Arc<Frame>) -> Option<Arc<Frame>> {
    self.parts = sent_in_parts(newest).map_or(1, |s| ((s[0].len() + s[1].len()) as u64 * 4).div_ceil(PART) as u32);
    if sent_in_parts(newest).is_none() {
      // a frame sent whole takes the place of one being sent
      if let Some((f, ..)) = self.staged.take() {
        let_go(f, self.let_go.as_ref());
      }
      return Some(newest.clone());
    }
    if self.staged.is_none() && !self.held.as_ref().is_some_and(|h| Arc::ptr_eq(h, newest)) {
      self.staged = Some((newest.clone(), 0, 0));
    }
    let Some((frame, done, mut most)) = self.staged.clone() else {
      return Some(newest.clone());
    };
    // (what is said to be there is moved on as the part went: `after_submit`)
    let Some(segs) = sent_in_parts(&frame) else { unreachable!("a staged frame is sent in parts") };
    let total = (segs[0].len() + segs[1].len()) as u64 * 4;
    if total > self.host_back.size() {
      self.host_back = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("host counts, a part a draw"),
        size: total.next_power_of_two(),
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      });
    }
    // the next part, sent as the passes are recorded; the live counts come first, and their
    // largest in it is kept for the gain
    let end = (done + PART).min(total);
    let live_end = segs[0].len() as u64 * 4;
    if done < live_end {
      let words = &segs[0][(done / 4) as usize..(end.min(live_end) / 4) as usize];
      most = most.max(words.iter().copied().max().unwrap_or(0));
    }
    self.due = Some((end, most));
    if end < total {
      // the frame before, meanwhile; before any, nothing
      return self.held.clone();
    }
    self.grow_host(device, total);
    self.copy_back = Some(total);
    self.densest = (frame.view.level > 0).then(|| most as f64 / (4f64).powi(frame.view.level.min(60) as i32));
    Some(frame)
  }

  /// The compute pass of the frame last uploaded, into `enc`, once: each cell against the frame
  /// before, the light summed, the sparks moved and given off, and the stats copied out to be
  /// read.
  pub fn encode(&mut self, enc: &mut wgpu::CommandEncoder) {
    if std::mem::replace(&mut self.recorded, true) {
      return;
    }
    // this draw's part of a frame sent a part a draw, from the frame into the belt
    if let (Some((f, from, _)), Some((to, _))) = (&self.staged, self.due) {
      let from = *from;
      if let Some(segs) = sent_in_parts(f) {
        let mut at = 0u64;
        for seg in segs {
          let (a, b) = (at, at + seg.len() as u64 * 4);
          let (lo, hi) = (from.max(a), to.min(b));
          if let Some(size) = wgpu::BufferSize::new(hi.saturating_sub(lo)) {
            let mut view = self.belt.write_buffer(enc, &self.host_back, lo, size);
            view.copy_from_slice(bytes(&seg[((lo - a) / 4) as usize..((hi - a) / 4) as usize]));
          }
          at = b;
        }
      }
      self.belt.finish();
    }
    // a frame sent a part a draw, all there: into the cells' buffer before the passes read it
    if let Some(n) = self.copy_back {
      enc.copy_buffer_to_buffer(&self.host_back, 0, &self.host, 0, n);
    }
    // a frame of blocks on the device: its counts, and its mean colours after them (the frame is
    // held until the next one is drawn, after this is submitted, so its buffers stay as they are)
    if let (Some((n, colours)), Some(h)) = (self.blocks_due, &self.in_hand) {
      if let (Some(g), true) = (&h.frame.gpu, n > 0) {
        enc.copy_buffer_to_buffer(&g.buffers[1], 0, &self.host, 0, n);
        if colours {
          enc.copy_buffer_to_buffer(&g.buffers[2], 0, &self.host, n, n);
        }
      }
    }
    let Some((gx, gy, words)) = self.pending else { return };
    let h8 = (gy * 16).div_ceil(8);
    let (Some(group), Some(gather)) = (&self.compute_group, &self.gather_group) else { return };
    // the stats of this frame start from nothing; the largest change and the ring of sparks go on
    let sums = self.sums;
    if sums {
      enc.clear_buffer(&self.stats, 0, Some(16));
    }
    let mut gathered = false;
    // in a timing run, each pass's time on the GPU: the gather, the rest
    let ts =
      |b: u32| self.timing.as_ref().map(|t| wgpu::ComputePassTimestampWrites { query_set: &t.set, beginning_of_pass_write_index: Some(b), end_of_pass_write_index: Some(b + 1) });
    if let Some(f) = &self.frame0 {
      gathered = true;
      let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("gather"), timestamp_writes: ts(0) });
      pass.set_pipeline(if self.by_planes { &self.gather_planes } else { &self.gather });
      pass.set_bind_group(0, f, &[]);
      pass.set_bind_group(1, gather, &[]);
      pass.dispatch_workgroups(if self.by_planes { words.div_ceil(8) } else { words }, h8, 1);
    }
    {
      let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("light"), timestamp_writes: ts(2) });
      pass.set_bind_group(0, group, &[]);
      if self.sparks_on {
        pass.set_pipeline(&self.drift);
        pass.dispatch_workgroups((SPARKS as u32).div_ceil(64), 1, 1);
      }
      pass.set_pipeline(&self.update);
      pass.dispatch_workgroups(gx, gy, 1);
      if self.nblend > 0 {
        pass.set_pipeline(&self.scatter);
        pass.dispatch_workgroups(self.nblend.div_ceil(64), 1, 1);
      }
      if sums {
        pass.set_pipeline(&self.finish);
        pass.dispatch_workgroups(1, 1, 1);
      }
    }
    if let Some(t) = &mut self.timing {
      t.made.gather = gathered;
    }
    // the stats out, into a buffer that is not being read, at each frame summed
    if !sums {
      return;
    }
    self.read_stats();
    let n = self.readback.len();
    if let Some(i) = (0..n).map(|k| (self.next_readback + k) % n).find(|&i| self.readback[i].1.is_none()) {
      enc.copy_buffer_to_buffer(&self.stats, 0, &self.readback[i].0, 0, 32);
      // the largest change is read: it starts again
      enc.clear_buffer(&self.stats, 28, Some(4));
      self.to_map = self.in_hand.as_ref().map(|h| (i, Summed { frame: Arc::downgrade(&h.frame), view: h.frame.view, blocks: blocks_on_device(&h.frame) }));
    }
  }

  /// The stats that are back from the device, the oldest first.
  fn read_stats(&mut self) {
    let n = self.readback.len();
    for k in 0..n {
      let i = (self.next_readback + k) % n;
      let (buf, of) = &mut self.readback[i];
      let Some(view) = of.as_ref().and_then(|_| when_mapped(buf)) else { continue };
      let w: Vec<u32> = view.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
      drop(view);
      buf.unmap();
      let Some(of) = of.take() else { continue };
      let s = LightStats { changed: w[7] as f32 / 65535.0, mean: f32::from_bits(w[5]), scale: f32::from_bits(w[4]), empty: w[3] == 0 };
      *self.latest.lock().expect("lock poisoned") = Some(s);
      self.fresh = Some(s);
      // (those of a frame of another level say nothing of the one drawn now, nor do any of one the host cut, which has its own count)
      let now = self.in_hand.as_ref().map(|h| &h.frame).or(self.held.as_ref());
      if of.blocks && now.is_some_and(|f| blocks_on_device(f) && f.view.level == of.view.level) {
        self.densest = Some(w[3] as f64 / (4f64).powi(of.view.level.min(60) as i32));
      }
      self.counted = (of.frame, Some(of.view));
    }
  }

  /// After the frame's commands went to the device: what they leave there is what the next frame builds on, and the stats they
  /// copy out are mapped, to be read at a later one.
  pub fn after_submit(&mut self) {
    self.belt.recall();
    if !self.recorded {
      return;
    }
    // (the part sent is there; the last one's frame is the one in hand, and its cells are in their buffer)
    let whole = self.copy_back.take().is_some();
    if whole || self.blocks_due.is_some() {
      self.host_of = self.in_hand.as_ref().map_or(Weak::new(), |h| Arc::downgrade(&h.frame));
    }
    if let (Some((to, most)), Some(s)) = (self.due.take(), &mut self.staged) {
      (s.1, s.2) = (to, most);
    }
    if whole {
      self.staged = None;
    }
    self.blocks_due = None;
    if let Some(h) = self.in_hand.take() {
      self.left = h.leaves;
      if h.copied {
        if let Some(old) = self.held.replace(h.frame) {
          let_go(old, self.let_go.as_ref());
        }
      }
    }
    if let Some((i, summed)) = self.to_map.take() {
      let (buf, of) = &mut self.readback[i];
      buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
      *of = Some(summed);
      self.next_readback = (i + 1) % self.readback.len();
    }
  }

  /// The cells the last frame drew blended (for tests).
  pub fn blended(&self) -> u32 {
    self.nblend
  }

  /// Whether a mark of a visual, as drawn last, still falls back from a flash: a frame is to be drawn for it, whether or not
  /// anything new has come.
  pub fn falling(&self) -> bool {
    self.vis_kept.values().any(|k| !k.settled)
  }

  /// Whether a zoomed-out frame too large for one draw is being sent: it is shown only after more
  /// draws, whether or not anything else changes.
  pub fn sending(&self) -> bool {
    self.staged.is_some()
  }

  /// Whether what the device counts of the frame drawn last is still to come back: whether any of its cells lives and, where its blocks
  /// were made there, how dense the densest is, which the gain waits for. It comes with a draw that follows, whether or not anything else
  /// changes: owed for each new view, and for each frame of a universe that `stands`, after which no other comes.
  pub fn counting(&self, stands: bool) -> bool {
    self.countable && self.held.as_ref().is_some_and(|f| self.counted.1 != Some(f.view) || stands && self.counted.0.as_ptr() != Arc::as_ptr(f))
  }

  /// The stats read back since this was last asked, once.
  pub fn take_stats(&mut self) -> Option<LightStats> {
    self.fresh.take()
  }

  /// The newest stats read back.
  pub fn stats(&self) -> Option<LightStats> {
    *self.latest.lock().expect("lock poisoned")
  }

  /// The slots' texts as glyph quads from egui's atlas, a range of them a slot.
  fn write_slots(&mut self, queue: &wgpu::Queue, d: &Dynamic, size: [u32; 2], ppp: f32) {
    self.ranges.clear();
    let Some((_, [aw, ah])) = self.atlas else { return };
    let mut q = std::mem::take(&mut self.slot_quads);
    q.clear();
    if self.wires.dashes.is_empty() {
      self.sent.forget();
    }
    // the egui atlas's white texel: a quad sampled there is its colour alone
    let white = [0.5 / aw, 0.5 / ah, 0.5 / aw, 0.5 / ah];
    // a bar of a chart, `wide` across, as an SVG draws it: its whole pixels, and the next at its share; its colour at `k` mixed once with `on`, what the
    // chart lies on, as a drawing mixes it, whichever way the target blends
    let bar = |q: &mut Vec<Quad>, x: f32, (top, foot): (f32, f32), wide: f32, (c, k, on): (egui::Color32, f32, egui::Color32), light: f32| {
      let mixed = |k: f32| {
        let m = super::theme::over(super::theme::at(c, k), on);
        [m.r() as f32 / 255.0, m.g() as f32 / 255.0, m.b() as f32 / 255.0, 1.0]
      };
      let full = wide.floor().max(1.0);
      q.push(Quad { light, rect: [x.floor(), top, full, foot - top], uv: white, color: mixed(k) });
      let part = wide - full;
      if part > 0.05 {
        q.push(Quad { light, rect: [x.floor() + full, top, 1.0, foot - top], uv: white, color: mixed(k * part) });
      }
    };
    for s in &self.slots {
      if s.slot == Slot::Strip {
        // the frames' chart (as the main window's drawing has it): a bar a frame, 1.6 points wide
        // every 2.5 from the slot's left, the newest the last there is room for, in the glow's colour,
        // standing on the slot's lower edge and as tall as its lateness against twice the display's
        // interval at its upper edge; a late one in the warm colour, the others in the second holo
        // blue at four fifths
        let Some(strip) = &d.strip else { continue };
        let start = q.len() as u32;
        let (x0, y0) = (s.rect.min.x * ppp, s.rect.min.y * ppp);
        let (w, h) = (s.rect.width() * ppp, s.rect.height() * ppp);
        let (pitch, bw) = (2.5 * ppp, (1.6 * ppp).max(1.0));
        let places = (w / pitch) as usize;
        let n = places.min(strip.bars.len());
        let (ok, hot, glow) = ((s.color, 0.8, s.on), (super::theme::Ink::hot(), 1.0, s.on), (super::theme::Ink::glow(), 1.0, s.on));
        let bars = &strip.bars[strip.bars.len() - n..];
        for (k, &(ms, _)) in bars.iter().enumerate() {
          let bh = ((ms / strip.top_ms.max(0.001)).min(1.0) * h).max(1.0);
          // (the newest is lit where the display has the light)
          let (c, light) = if k + 1 == n {
            (glow, d.lit.max(1.0))
          } else if ms > strip.late_ms {
            (hot, 1.0)
          } else {
            (ok, 1.0)
          };
          let foot = (y0 + h).round();
          let top = (y0 + h - bh).round().min(foot - 1.0);
          if q.len() + 2 < self.quad_cap {
            bar(&mut q, x0 + (places - n + k) as f32 * pitch, (top, foot), bw, c, light);
          }
        }
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if let Slot::Minute(of) = s.slot {
        // the last minutes of a figure, as the instruments' drawing has them: a mark a quarter of a second, as wide and as far apart as the frames'
        // chart's, the newest at the right and lit; from the slot's lower edge up, or for the population, which has no none, at its height
        let Some(m) = d.minutes.iter().find(|m| m.of == of) else { continue };
        let start = q.len() as u32;
        let (pitch, bw) = (crate::app::readings::PITCH * ppp, (1.6 * ppp).max(1.0));
        let (x0, y0, h) = (s.rect.min.x * ppp, s.rect.min.y * ppp, s.rect.height() * ppp);
        let places = ((s.rect.width() * ppp / pitch) + 0.01) as usize;
        let n = places.min(m.marks.len());
        let foot = (y0 + h).round();
        let mut was = None;
        for (k, &(share, own)) in m.marks[m.marks.len() - n..].iter().enumerate() {
          let own = own.map_or(s.color, |c| egui::Color32::from_rgb(c[0], c[1], c[2]));
          let (ink, a, light) = if k + 1 == n { (super::theme::Ink::glow(), 1.0, d.lit.max(1.0)) } else { (own, 0.8, 1.0) };
          let x = x0 + (places - n + k) as f32 * pitch;
          let top = y0 + h - share.clamp(0.0, 1.0) * h;
          if q.len() + 4 >= self.quad_cap {
            break;
          }
          if of == crate::app::readings::Minute::Population {
            // (a trace: a dot at its height, and a hairline up or down to it from the one before)
            let t = (top - bw / 2.0).round();
            if let Some(w) = was.replace(t).filter(|w: &f32| (w - t).abs() > 1.0) {
              bar(&mut q, x, (w.min(t), w.max(t)), ppp.floor().max(1.0), (own, 0.35, s.on), 1.0);
            }
            bar(&mut q, x, (t, t + bw.round().max(1.0)), bw, (ink, a, s.on), light);
          } else {
            bar(&mut q, x, (top.round().min(foot - 1.0), foot), bw, (ink, a, s.on), light);
          }
        }
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if s.slot == Slot::Swatch {
        // the state's swatch: its colour, a border of the slot's colour round it; the border alone where the cursor is over no cell
        let start = q.len() as u32;
        let (x, y, w, h) = ((s.rect.min.x * ppp).round(), (s.rect.min.y * ppp).round(), (s.rect.width() * ppp).round(), (s.rect.height() * ppp).round());
        let ink = s.color.to_srgba_unmultiplied();
        let b = [ink[0] as f32 / 255.0, ink[1] as f32 / 255.0, ink[2] as f32 / 255.0, 1.0];
        let t = ppp.round().max(1.0);
        for r in [[x, y, w, t], [x, y + h - t, w, t], [x, y, t, h], [x + w - t, y, t, h]] {
          q.push(Quad { light: 1.0, rect: r, uv: white, color: b });
        }
        if let Some(sw) = d.swatch {
          q.push(Quad { light: 1.0, rect: [x + t, y + t, w - 2.0 * t, h - 2.0 * t], uv: white, color: [sw[0] as f32 / 255.0, sw[1] as f32 / 255.0, sw[2] as f32 / 255.0, 1.0] });
        }
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if s.slot == Slot::Hit {
        // the flash along a key's foot: white, at the peak as its action is done, and less of it from then on
        let Some((k, light)) = d.hit else { continue };
        let start = q.len() as u32;
        let (x0, y0, x1, y1) = ((s.rect.min.x * ppp).round(), (s.rect.min.y * ppp).round(), (s.rect.max.x * ppp).round(), (s.rect.max.y * ppp).round());
        q.push(Quad { light: light.max(1.0), rect: [x0, y0, x1 - x0, y1 - y0], uv: white, color: [1.0, 1.0, 1.0, k] });
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if s.slot == Slot::Bar {
        // a warm bar (`.k-bar-hot`): lit
        let start = q.len() as u32;
        let c = s.color.to_srgba_unmultiplied();
        let (x0, y0, x1, y1) = ((s.rect.min.x * ppp).round(), (s.rect.min.y * ppp).round(), (s.rect.max.x * ppp).round(), (s.rect.max.y * ppp).round());
        q.push(Quad { light: d.lit.max(1.0), rect: [x0, y0, x1 - x0, y1 - y0], uv: white, color: [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0] });
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if s.slot == Slot::Dial {
        // the dial's moving parts (`compose::dial`), the needle at its light
        let Some(dial) = &d.dial else { continue };
        let start = q.len() as u32;
        let at = [s.rect.min.x.to_bits(), s.rect.min.y.to_bits(), s.rect.max.x.to_bits(), s.rect.max.y.to_bits()];
        let on = [ppp.to_bits(), aw.to_bits(), ah.to_bits()];
        let quads = |m: Vec<super::dial::Mark>| m.into_iter().map(|m| Quad { light: m.light, rect: m.rect, uv: white, color: m.rgba }).collect::<Vec<Quad>>();
        let ring_key = (dial.turn.to_bits(), at, on);
        if self.dial_ring.as_ref().is_none_or(|(k, _)| *k != ring_key) {
          self.dial_ring = Some((ring_key, quads(super::dial::ring_marks(dial.turn, s.rect, ppp))));
        }
        let band_key = (super::dial::Band::of(dial), at, on);
        if self.dial_band.as_ref().is_none_or(|(k, _)| *k != band_key) {
          self.dial_band = Some((band_key, quads(super::dial::band_marks(band_key.0, s.rect, ppp))));
        }
        if self.dial_held.as_ref().is_none_or(|((h, a, o), _)| *h != dial.held || (*a, *o) != (at, on)) {
          self.dial_held = Some(((dial.held.clone(), at, on), quads(super::dial::held_marks(&dial.held, s.rect, ppp))));
        }
        // (the light in the circuit moves at every frame while the run plays: a few short lines, drawn
        // anew, the band and the rings kept, some two thousand squares copied whole)
        let current = quads(super::dial::current_marks(dial, s.rect, ppp));
        for part in [self.dial_ring.as_ref().map(|p| &p.1), self.dial_band.as_ref().map(|p| &p.1), self.dial_held.as_ref().map(|p| &p.1), Some(&current)].into_iter().flatten() {
          let room = self.quad_cap.saturating_sub(q.len() + 2);
          q.extend_from_slice(&part[..part.len().min(room)]);
        }
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if s.slot == Slot::Wires {
        let start = q.len() as u32;
        let since = d.pulse.and_then(|(now, ends)| self.sent.under_way(self.wires.whole, now, ends));
        for m in since.iter().flat_map(|&s| super::dial::pulse_marks(&self.wires, s, d.lit.max(1.0), ppp)) {
          if q.len() + 2 < self.quad_cap {
            q.push(Quad { light: m.light, rect: m.rect, uv: white, color: m.rgba });
          }
        }
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      if matches!(s.slot, Slot::Spin | Slot::Waits(_) | Slot::Working | Slot::Awaits(_)) {
        // the spinner (`.k-spin`): a hairline circle of the slot's height at 15 % of the chrome,
        // its quarter in the slot's colour, the quarter the dynamic names (0 the upper left, then
        // clockwise), each pixel as much as the circle covers it
        let Some(k) = d.get(s.slot).and_then(|t| t.parse::<u8>().ok()) else { continue };
        let start = q.len() as u32;
        let side = (s.rect.height() * ppp).round().max(3.0);
        let (x0, y0) = ((s.rect.min.x * ppp).round(), (s.rect.min.y * ppp).round());
        let c = s.color.to_srgba_unmultiplied();
        let arc = [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0];
        let t = super::theme::Ink::chrome();
        let track = [t.r() as f32 / 255.0, t.g() as f32 / 255.0, t.b() as f32 / 255.0, super::theme::strength("--k-s3")];
        // (the quarter's side of each axis: +1 right or down)
        let (sx, sy) = match k % 4 {
          0 => (-1.0, -1.0),
          1 => (1.0, -1.0),
          2 => (1.0, 1.0),
          _ => (-1.0, 1.0),
        };
        let mid = side / 2.0;
        // a ring one pixel wide whose outer edge is the slot's
        let r = mid - 0.5;
        for j in 0..side as usize {
          for i in 0..side as usize {
            let (dx, dy) = (i as f32 + 0.5 - mid, j as f32 + 0.5 - mid);
            let cover = (1.0 - ((dx * dx + dy * dy).sqrt() - r).abs()).clamp(0.0, 1.0);
            if cover < 0.02 || q.len() + 2 >= self.quad_cap {
              continue;
            }
            let on = (0.5 + dx * sx).clamp(0.0, 1.0) * (0.5 + dy * sy).clamp(0.0, 1.0);
            let px = [x0 + i as f32, y0 + j as f32, 1.0, 1.0];
            if on < 1.0 {
              q.push(Quad { light: 1.0, rect: px, uv: white, color: [track[0], track[1], track[2], track[3] * cover * (1.0 - on)] });
            }
            if on > 0.0 {
              q.push(Quad { light: 1.0, rect: px, uv: white, color: [arc[0], arc[1], arc[2], cover * on] });
            }
          }
        }
        self.ranges.insert(s.slot, start..q.len() as u32);
        continue;
      }
      let Some(text) = d.get(s.slot) else { continue };
      let Some(main) = self.faces.get(s.face as usize) else { continue };
      // an exponent's digits: a caption's at 64 % of it and raised 0.29 of its size, as the
      // drawings' `up()` sets them; another's in the body's, raised 0.35 of a line
      let up = s.face == FaceId::VisCap;
      let small = self.faces.get(if up { FaceId::CapUp } else { FaceId::BodyUp } as usize).unwrap_or(main);
      let nums = s.nums.and_then(|f| self.faces.get(f as usize));
      let start = q.len() as u32;
      let c = s.color.to_srgba_unmultiplied();
      let color = [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0];
      let chars: Vec<char> = text.chars().collect();
      // which of the characters are a number's, set in the numbers' face where the slot has one:
      // a digit, or a comma or a point between two, and not of a run of digits that touches a
      // letter (a name's: `hutton32b`), as `theme::job` sets them
      let numeric: Vec<bool> = {
        let digit = |i: usize| {
          let c = chars[i];
          c.is_ascii_digit() || (matches!(c, ',' | '.') && i > 0 && i + 1 < chars.len() && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit())
        };
        let mut out: Vec<bool> = (0..chars.len()).map(|i| nums.is_some() && digit(i)).collect();
        let mut i = 0;
        while i < out.len() {
          if !out[i] {
            i += 1;
            continue;
          }
          let a = i;
          while i < out.len() && out[i] {
            i += 1;
          }
          let joins = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '-'));
          if joins(a.checked_sub(1).and_then(|k| chars.get(k))) || joins(chars.get(i)) {
            out[a..i].iter_mut().for_each(|n| *n = false);
          }
        }
        out
      };
      // the text's width in `face`, raised digits in the smaller face and numbers in theirs
      let width_in = |face: &Face| -> f32 {
        let mut raised = false;
        let mut last: Option<(usize, *const Face)> = None;
        let mut w = 0.0;
        for (i, &ch) in chars.iter().enumerate() {
          if raises(&chars, i) {
            raised = true;
            continue;
          }
          if raised && !exponent(&chars, i) {
            raised = false;
          }
          let f = if raised { small } else if numeric[i] { nums.unwrap_or(face) } else { face };
          let Some(k) = f.slot(ch).or_else(|| f.slot('?')) else { continue };
          if let Some((p, pf)) = last {
            if std::ptr::eq(pf, f) {
              w += f.kern(p, k);
            }
          }
          last = Some((k, f));
          w += f.glyphs[k].advance;
        }
        w
      };
      // the generation in the largest of its faces it fits in whole, and so the cursor's coordinates: a number is never cut short
      let face = if matches!(s.slot, Slot::Generation | Slot::Probe(0..=2)) {
        let mut pick = main;
        for f in [s.face, FaceId::Big, FaceId::VisRead, FaceId::Read, FaceId::VisLabelNum, FaceId::Cap] {
          let Some(cand) = self.faces.get(f as usize) else { continue };
          if cand.height > main.height + 0.5 {
            continue;
          }
          pick = cand;
          if width_in(cand) <= s.rect.width() + 0.5 {
            break;
          }
        }
        pick
      } else {
        main
      };
      // (a number and the unit after it are placed as one)
      let after = s.unit.as_ref().map_or(0.0, |u| u.gap + u.width);
      let end = s.rect.max.x - after;
      let width = width_in(face) + after;
      let mut x = match s.align {
        egui::Align::Max => (s.rect.max.x - width).max(s.rect.min.x),
        egui::Align::Center => (s.rect.center().x - width / 2.0).max(s.rect.min.x),
        egui::Align::Min => s.rect.min.x,
      };
      // (a smaller face than its own in the middle of the line)
      let mut top = s.rect.min.y + (main.height - face.height) / 2.0 + face.baseline;
      if let Some(l) = s.lead {
        // the row of points goes on up to the words
        let c = [l.ink.r(), l.ink.g(), l.ink.b()].map(|v| v as f32 / 255.0);
        let mut at = l.next.x;
        while at < x - controls::Lead::CLEAR && q.len() < self.quad_cap {
          q.push(Quad { light: 1.0, rect: [(at * ppp).round(), (l.next.y * ppp).round(), ppp.round().max(1.0), ppp.round().max(1.0)], uv: white, color: [c[0], c[1], c[2], 1.0] });
          at += controls::Lead::APART;
        }
      }
      // a slot two lines high or more takes a text too long for a line onto the next, at a space
      let wraps = s.rect.height() >= face.height * 1.9;
      let mut raised = false;
      let mut last: Option<(usize, *const Face)> = None;
      // the line's glyphs so far, each its advance and whether it drew a quad: a text cut at the
      // slot's end gives up its last ones for an ellipsis
      let mut line: Vec<(f32, bool)> = Vec::new();
      for (ci, &ch) in chars.iter().enumerate() {
        if wraps && ch == ' ' {
          let word: f32 = chars[ci + 1..].iter().take_while(|c| **c != ' ').filter_map(|c| face.glyph(*c).map(|g| g.advance)).sum();
          let space = face.glyph(' ').map_or(0.0, |g| g.advance);
          if x + space + word > s.rect.max.x + 0.5 && top + face.height <= s.rect.max.y - face.height + face.baseline + 0.5 {
            x = s.rect.min.x;
            top += face.height;
            line.clear();
            last = None;
            continue;
          }
        }
        if raises(&chars, ci) {
          raised = true;
          continue;
        }
        if raised && !exponent(&chars, ci) {
          raised = false;
        }
        let (f, lift) = if raised && up {
          (small, main.size * 0.288)
        } else if raised && !std::ptr::eq(small, face) {
          (small, face.height * 0.35)
        } else if raised {
          (face, face.height * 0.35)
        } else if numeric[ci] {
          (nums.unwrap_or(face), 0.0)
        } else {
          (face, 0.0)
        };
        let Some(k) = f.slot(ch).or_else(|| f.slot('?')) else { continue };
        let g = &f.glyphs[k];
        if let Some((p, pf)) = last {
          if std::ptr::eq(pf, f) {
            x += f.kern(p, k);
          }
        }
        last = Some((k, f));
        if wraps && !line.is_empty() && x + g.advance > s.rect.max.x + 0.5 && top + face.height <= s.rect.max.y - face.height + face.baseline + 0.5 {
          // (a word longer than a line, a file's path, is broken where the line ends)
          x = s.rect.min.x;
          top += face.height;
          line.clear();
        }
        if x + g.advance > end + 0.5 {
          if let Some(e) = face.glyph('…') {
            while x + e.advance > end + 0.5 {
              let Some((a, drew)) = line.pop() else { break };
              x -= a;
              if drew {
                q.pop();
              }
            }
            if x + e.advance <= end + 0.5 && e.uv_max[0] > e.uv_min[0] && q.len() < self.quad_cap {
              let (px, py) = (((x + e.offset.x) * ppp).round(), ((top + e.offset.y) * ppp).round());
              let (gw, gh) = ((e.uv_max[0] - e.uv_min[0]) as f32, (e.uv_max[1] - e.uv_min[1]) as f32);
              q.push(Quad { light: 1.0, rect: [px, py, gw, gh], uv: [e.uv_min[0] as f32 / aw, e.uv_min[1] as f32 / ah, e.uv_max[0] as f32 / aw, e.uv_max[1] as f32 / ah], color });
            }
          }
          break;
        }
        let drew = g.uv_max[0] > g.uv_min[0] && q.len() < self.quad_cap;
        line.push((g.advance, drew));
        if g.uv_max[0] > g.uv_min[0] && q.len() < self.quad_cap {
          let (px, py) = (((x + g.offset.x) * ppp).round(), ((top - lift + g.offset.y) * ppp).round());
          let (gw, gh) = ((g.uv_max[0] - g.uv_min[0]) as f32, (g.uv_max[1] - g.uv_min[1]) as f32);
          q.push(Quad { light: 1.0, rect: [px, py, gw, gh], uv: [g.uv_min[0] as f32 / aw, g.uv_min[1] as f32 / ah, g.uv_max[0] as f32 / aw, g.uv_max[1] as f32 / ah], color });
        }
        x += g.advance;
      }
      if let Some(u) = &s.unit {
        let color = u.color.to_srgba_unmultiplied().map(|v| v as f32 / 255.0);
        for (x, g) in u.from(x + u.gap, ppp).filter(|(_, g)| g.uv_max[0] > g.uv_min[0]) {
          if q.len() < self.quad_cap {
            let (px, py) = (((x + g.offset.x) * ppp).round(), ((top + g.offset.y) * ppp).round());
            let (gw, gh) = ((g.uv_max[0] - g.uv_min[0]) as f32, (g.uv_max[1] - g.uv_min[1]) as f32);
            q.push(Quad { light: 1.0, rect: [px, py, gw, gh], uv: [g.uv_min[0] as f32 / aw, g.uv_min[1] as f32 / ah, g.uv_max[0] as f32 / aw, g.uv_max[1] as f32 / ah], color });
          }
        }
      }
      self.ranges.insert(s.slot, start..q.len() as u32);
    }
    if !q.is_empty() {
      queue.write_buffer(&self.quads, 0, bytes(&q));
    }
    self.slot_quads = q;
    self.write_screen(queue, size);
  }

  /// The texts of the slots as they would be drawn, for tests: where each slot is and what it
  /// says.
  pub fn slot_texts(&self, d: &Dynamic) -> Vec<(Slot, Rect, String)> {
    self.slots.iter().filter_map(|s| d.get(s.slot).map(|t| (s.slot, s.rect, t.to_string()))).collect()
  }
}

/// The universe, under everything: its compute pass (where the frame's thread has not recorded
/// it yet), its cells, its sparks.
///
/// egui prepares its callbacks only when it builds new meshes, and the frame's thread paints the
/// meshes it has at every frame: what has to be done at every frame is done by that thread
/// ([`Resources::frame_passes`]), and is done here only where nothing did it first (a window
/// drawn once, as the tests draw it).
pub struct CellsCallback;

impl CallbackTrait for CellsCallback {
  fn prepare(&self, _: &wgpu::Device, _: &wgpu::Queue, sd: &ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut CallbackResources) -> Vec<wgpu::CommandBuffer> {
    if let Some(r) = res.get_mut::<Resources>() {
      r.encode(enc);
      // the universe's callback is prepared first: the plates of these meshes are counted from here
      let b = &mut r.backdrop;
      b.verts.clear();
      b.ranges.clear();
      b.verts_frame = b.frame;
      b.size = sd.size_in_pixels;
      b.under = None;
    }
    Vec::new()
  }

  fn finish_prepare(&self, device: &wgpu::Device, _: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, res: &mut CallbackResources) -> Vec<wgpu::CommandBuffer> {
    // the universe into its texture, and the plates' blur of it, once every plate is counted
    if let Some(r) = res.get_mut::<Resources>() {
      let size = r.backdrop.size;
      r.draw_backdrop(device, enc, size);
    }
    Vec::new()
  }

  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    r.draw_universe(pass, info.screen_size_px);
  }
}

/// The universe in the corner of the visual that has the middle (`vis.middle`), over that visual's
/// plate and marks: its cells, its sparks, and every mark over them. Its clip is the corner.
pub struct CornerCallback;

impl CallbackTrait for CornerCallback {
  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    r.draw_corner(pass, info.screen_size_px);
  }
}

impl Resources {
  /// The cells, the sparks, the overlays' marks, the chrome's halo, and the rulers and the cursor
  /// into `pass`, over a target of `size` pixels; into the halo's mask, the rulers and the cursor
  /// alone, which are of the chrome. Where the universe is in a visual's corner, the ground and the
  /// halo: the rest is drawn there, over the visual ([`Resources::draw_corner`]).
  pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, size: [u32; 2]) {
    // the whole target: the fragment shader takes framebuffer coordinates
    pass.set_viewport(0.0, 0.0, size[0] as f32, size[1] as f32, 0.0, 1.0);
    let split = self.ov_marks.min(self.ov_n);
    let marks = if self.corner.is_some() { 0..0 } else { split..self.ov_n };
    let lines = (marks.start + self.washes).min(marks.end);
    if self.halo.masking {
      self.draw_marks(pass, lines..marks.end);
      return;
    }
    self.draw_cells(pass);
    if self.corner.is_none() {
      if let Some(cells) = &self.cells_group {
        self.dust.draw(pass, cells);
      }
      self.draw_sparks(pass);
      self.gate.draw(pass);
      // the overlays' marks, over the cells and the sparks; the pattern in hand; what lies under the marks;
      // the chrome's halo; the rulers, their numbers and the cursor; then egui's pass draws the chrome over them
      self.draw_marks(pass, 0..split);
      self.hand.draw(pass);
      self.draw_marks(pass, marks.start..lines);
    }
    self.halo.draw(pass);
    self.draw_marks(pass, lines..marks.end);
  }

  /// The universe in the corner it is in, into `pass`, whose scissor is that corner, over a target
  /// of `size` pixels. Nothing into the halo's mask: no halo lies over cells.
  pub fn draw_corner(&self, pass: &mut wgpu::RenderPass<'_>, size: [u32; 2]) {
    if self.corner.is_none() || self.halo.masking {
      return;
    }
    pass.set_viewport(0.0, 0.0, size[0] as f32, size[1] as f32, 0.0, 1.0);
    self.draw_cells(pass);
    self.draw_sparks(pass);
    self.gate.draw(pass);
    let split = self.ov_marks.min(self.ov_n);
    self.draw_marks(pass, 0..split);
    self.hand.draw(pass);
    self.draw_marks(pass, split..self.ov_n);
  }

  fn draw_cells(&self, pass: &mut wgpu::RenderPass<'_>) {
    if let Some(group) = &self.cells_group {
      pass.set_pipeline(if self.bare { &self.cells_bare } else { &self.cells });
      pass.set_bind_group(0, group, &[]);
      pass.draw(0..3, 0..1);
    }
  }

  fn draw_sparks(&self, pass: &mut wgpu::RenderPass<'_>) {
    if let (true, Some(g)) = (self.sparks_on, &self.sparks_group) {
      pass.set_pipeline(&self.sparks_pipe);
      pass.set_bind_group(0, g, &[]);
      pass.draw(0..6, 0..SPARKS as u32);
    }
  }

  fn draw_marks(&self, pass: &mut wgpu::RenderPass<'_>, range: std::ops::Range<u32>) {
    if let (false, Some((group, _))) = (range.is_empty(), &self.atlas) {
      pass.set_pipeline(&self.text);
      pass.set_bind_group(0, group, &[]);
      pass.set_vertex_buffer(0, self.ov_quads.slice(..));
      pass.draw(0..6, range);
    }
  }

  /// The overlays' marks of `live` as quads over a target of `size` pixels (`ppp` pixels a
  /// point), into their buffer: drawn with the cells. What each overlay took to make, in seconds
  /// of `clock`, is returned: the renderer asks no clock of its own.
  pub fn overlays(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, live: &Live, size: [u32; 2], ppp: f32, clock: &dyn Fn() -> f64) -> Vec<(crate::app::overlays::Ov, f64)> {
    self.draws(live);
    let mut times = Vec::new();
    let frame = self.in_hand.as_ref().map_or(&live.frame, |h| &h.frame).clone();
    // the gate's cells in the warm colour, as this target takes one
    let hot = super::theme::Ink::hot();
    let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let ink = [hot.r(), hot.g(), hot.b()].map(|c| c as f32 / 255.0).map(|c| if self.encoding == Encoding::Linear { lin(c) * self.paper } else { c });
    self.gate.upload(device, queue, live.gate.as_ref(), &live.placed, ink);
    let grid = super::theme::Ink::grid();
    let drawn = super::hand::Drawn {
      placed: &live.placed,
      screen: size,
      palette: &self.palette,
      states: live.palette.len().min(256) as u32,
      icons: live.icons.as_deref(),
      icon_pixels: &self.icons,
      grid: live.light.grid,
      line: [grid.r(), grid.g(), grid.b()].map(srgb_to_linear),
      ground: live.light.levels.ground,
      gain: live.light.gain,
      paper: self.paper,
      encoded: self.encoding == Encoding::Gamma,
    };
    self.hand.upload(device, queue, live.hand.as_ref(), &drawn);
    let Some((_, [aw, ah])) = self.atlas else {
      (self.ov_n, self.marks_of) = (0, None);
      return times;
    };
    let white = [0.5 / aw, 0.5 / ah, 0.5 / aw, 0.5 / ah];
    // (in a visual's corner the marks are made for its size, and then put there)
    let ([x0, y0, w, h], field) = match live.corner {
      Some(c) => (c, super::reticle::Field::corner([c[2], c[3]], ppp)),
      None => ([0, 0, size[0], size[1]], super::reticle::Field::window(size, ppp)),
    };
    let made_for = MarksFor { field, at: [x0, y0], lit: live.vis_light.lit, ground: live.light.levels.ground, atlas: [aw, ah], build: self.builds };
    let stand = !self.whole && self.marks_of.as_ref().is_some_and(|(m, f)| *f == made_for && *m == live.dynamic.marks);
    if !stand {
      self.make_marks(&live.dynamic.marks, made_for, ppp);
    }
    // with no overlay's marks before them, then or now, they lie in the buffer as they are
    if stand && live.overlays.is_empty() && self.ov_marks == 0 {
      return times;
    }
    let mut q = std::mem::take(&mut self.ov_q);
    q.clear();
    let faces = &self.faces;
    let (size, placed) = ([w, h], live.placed.moved(-(x0 as f64), -(y0 as f64)));
    for d in &live.overlays {
      let t0 = clock();
      let mut labels: Vec<Quad> = Vec::new();
      let rects = super::overlay::rects(&frame, &placed, std::slice::from_ref(d), size, &mut |text, x, y, c| {
        if let [Some(words), Some(nums)] = [FaceId::VisBody, FaceId::VisBodyNum].map(|f| faces.get(f as usize)) {
          labels.extend(glyph_quads([words, nums], text, x / ppp, y / ppp + words.baseline, c, [aw, ah], ppp));
        }
      });
      for (_, rs) in rects {
        q.extend(rs.into_iter().map(|r| Quad { light: 1.0, rect: [r.x, r.y, r.w, r.h], uv: white, color: r.rgba }));
      }
      q.extend(labels);
      times.push((d.ov, clock() - t0));
    }
    if live.corner.is_some() {
      for v in &mut q {
        v.rect[0] += x0 as f32;
        v.rect[1] += y0 as f32;
      }
    }
    // over the overlays (and the chrome's halo), the rulers, the reticle and the cell cursor
    self.ov_marks = q.len() as u32;
    q.extend_from_slice(&self.marks_q);
    self.ov_n = q.len() as u32;
    if !q.is_empty() {
      let need = (q.len() * std::mem::size_of::<Quad>()) as u64;
      if need > self.ov_quads.size() {
        self.ov_quads = device.create_buffer(&wgpu::BufferDescriptor {
          label: Some("overlays"),
          size: need.next_power_of_two(),
          usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
          mapped_at_creation: false,
        });
      }
      queue.write_buffer(&self.ov_quads, 0, bytes(&q));
    }
    self.ov_q = q;
    times
  }

  /// The quads of what is marked over the cells and along the window's edges. (Every pixel of the reticle's rings is worked out here,
  /// and they turn eight times a second: made at each frame, they were a seventh of all that a frame took.)
  fn make_marks(&mut self, marks: &Marked, made_for: MarksFor, ppp: f32) {
    let MarksFor { field, at, lit, ground, atlas, .. } = made_for;
    let white = [0.5 / atlas[0], 0.5 / atlas[1], 0.5 / atlas[0], 0.5 / atlas[1]];
    let q = &mut self.marks_q;
    q.clear();
    let m = super::reticle::marks_on(marks, &field);
    let flat = |r: super::overlay::Rect4| Quad { light: 1.0, rect: [r.x, r.y, r.w, r.h], uv: white, color: r.rgba };
    q.extend(m.washes.into_iter().map(flat));
    q.extend(m.veils.into_iter().map(|r| Quad { light: if ground { VEIL } else { VEIL_BLACK }, ..flat(r) }));
    self.washes = q.len() as u32;
    q.extend(m.frames.into_iter().map(flat));
    q.extend(m.rulers.into_iter().map(flat));
    for l in m.labels {
      use super::reticle::Says;
      let [words, digits] = match l.says {
        Says::Ruler => [FaceId::RulerWords, FaceId::Ruler],
        Says::Place => [FaceId::Ruler; 2],
        Says::Size => [FaceId::Size; 2],
        Says::State => [FaceId::VisLabelNum; 2],
      }
      .map(|f| self.faces.get(f as usize));
      let (Some(words), Some(digits)) = (words, digits) else { continue };
      let set = if l.up { glyph_quads_up } else { glyph_quads };
      let wide = |c: char| if c.is_ascii_digit() { digits } else { words }.glyph(c).map_or(0.0, |g| g.advance);
      let x = if l.end { l.x - l.text.chars().map(wide).sum::<f32>() } else { l.x };
      q.extend(set([words, digits], &l.text, x, l.y, l.rgba, atlas, ppp));
    }
    // (what a panel follows is framed lit: ui/spec.html, Visuals, in general: Light)
    q.extend(m.held.into_iter().map(|r| Quad { light: lit, ..flat(r) }));
    q.extend(m.padlocks.into_iter().map(flat));
    q.extend(m.cursor.into_iter().map(flat));
    q.extend(m.focus.into_iter().map(|r| Quad { light: lit, ..flat(r) }));
    for v in q {
      v.rect[0] += at[0] as f32;
      v.rect[1] += at[1] as f32;
    }
    self.marks_of = Some((marks.clone(), made_for));
  }

  /// Whether the gate's cells are marked (for tests).
  pub fn gate_marked(&self) -> bool {
    self.gate.on()
  }

  /// How many quads the overlays drew (for tests).
  pub fn overlay_quads(&self) -> u32 {
    self.ov_n
  }
}

/// The visuals' pictures: RGBA, sampled as their sRGB bytes (the shader takes them as the kit's
/// colours).
/// A visual's maps on the device ([`super::vis::MapUse`]): the texture, its size, the maps it
/// holds (key, top row, width, height), its bind group.
struct VisMaps {
  tex: wgpu::Texture,
  size: (u32, u32),
  have: Vec<(u64, u32, u32, u32)>,
  group: Option<wgpu::BindGroup>,
}

fn maps_texture(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
  device.create_texture(&wgpu::TextureDescriptor {
    label: Some("visual's maps"),
    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: wgpu::TextureFormat::Rgba8Unorm,
    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
    view_formats: &[],
  })
}

fn pics_texture(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
  device.create_texture(&wgpu::TextureDescriptor {
    label: Some("visuals' pictures"),
    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: wgpu::TextureFormat::Rgba8Unorm,
    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    view_formats: &[],
  })
}

/// The universe's edges in device pixels, for a window placed as `p`: the left of its first
/// cell, the top, and the right and bottom of its last; within ±2^24 pixels, far past any window.
fn universe_edges(p: &crate::app::view::Placed) -> [f32; 4] {
  const HALF: i128 = 1 << 61;
  let l = p.view.level.min(62) as i32;
  let at = |n: i128, first: i64, px0: f64| {
    let blocks = (n - (first as i128) * (1i128 << l)) as f64 / (2f64).powi(l);
    (px0 + blocks * p.cell_px).clamp(-16_777_216.0, 16_777_216.0) as f32
  };
  [at(-HALF, p.view.x, p.px0), at(-HALF, p.view.y, p.py0), at(HALF, p.view.x, p.px0), at(HALF, p.view.y, p.py0)]
}

/// Where a frame of view `v` is drawn over a window placed as `p`: the device pixel of its first
/// block's corner, and the pixels a block of it is drawn with. A block of a level other than the
/// placed view's is as many of the view's blocks as it holds cells.
fn place_frame(v: &ghl::live::View, p: &crate::app::view::Placed) -> (f64, f64, f64) {
  let (lv, lp) = (v.level.min(62) as i32, p.view.level.min(62) as i32);
  // the frame's corner less the view's, in cells, then in the view's blocks
  let off = |f: i64, q: i64| ((f as i128) * (1i128 << lv) - (q as i128) * (1i128 << lp)) as f64 / (2f64).powi(lp);
  (p.px0 + off(v.x, p.view.x) * p.cell_px, p.py0 + off(v.y, p.view.y) * p.cell_px, p.cell_px * (2f64).powi(lv - lp))
}

/// Whether the character at `i` has what follows it raised, and is not drawn: a `^` before an exponent. (Another is a name's own.)
fn raises(chars: &[char], i: usize) -> bool {
  chars[i] == '^' && i + 1 < chars.len() && exponent(chars, i + 1)
}

/// Whether the character at `i` is an exponent's, after a `^`: a digit, or a minus at its start.
fn exponent(chars: &[char], i: usize) -> bool {
  chars[i].is_ascii_digit() || (matches!(chars[i], '-' | '−') && i > 0 && chars[i - 1] == '^')
}

/// A line of text as glyph quads from egui's atlas, from `x` on the baseline `y` in points, its digits in
/// the second of `faces` and the rest in the first: each letter on the pixel nearest where it belongs.
fn glyph_quads(faces: [&Face; 2], text: &str, x: f32, y: f32, color: [f32; 4], atlas: [f32; 2], ppp: f32) -> Vec<Quad> {
  let mut q = Vec::new();
  let mut at = x;
  for ch in text.chars() {
    let face = faces[ch.is_ascii_digit() as usize];
    let Some(g) = face.glyph(ch).or_else(|| face.glyph('?')) else { continue };
    if g.uv_max[0] > g.uv_min[0] {
      let (px, py) = (((at + g.offset.x) * ppp).round(), ((y + g.offset.y) * ppp).round());
      let (gw, gh) = ((g.uv_max[0] - g.uv_min[0]) as f32, (g.uv_max[1] - g.uv_min[1]) as f32);
      q.push(Quad {
        light: 1.0,
        rect: [px, py, gw, gh],
        uv: [g.uv_min[0] as f32 / atlas[0], g.uv_min[1] as f32 / atlas[1], g.uv_max[0] as f32 / atlas[0], g.uv_max[1] as f32 / atlas[1]],
        color,
      });
    }
    at += g.advance;
  }
  q
}

/// [`glyph_quads`] turned a quarter against the clock (the text shader's quads of negative width): its
/// baseline from `(x, y)` points up the screen.
fn glyph_quads_up(faces: [&Face; 2], text: &str, x: f32, y: f32, color: [f32; 4], atlas: [f32; 2], ppp: f32) -> Vec<Quad> {
  let mut q = Vec::new();
  let mut at = 0.0;
  for ch in text.chars() {
    let face = faces[ch.is_ascii_digit() as usize];
    let Some(g) = face.glyph(ch).or_else(|| face.glyph('?')) else { continue };
    if g.uv_max[0] > g.uv_min[0] {
      let (gw, gh) = ((g.uv_max[0] - g.uv_min[0]) as f32, (g.uv_max[1] - g.uv_min[1]) as f32);
      // along the baseline `at + offset.x`, across it `offset.y`: turned, across is to the right
      // and along is up
      let (px, py) = (((x + g.offset.y) * ppp).round(), ((y - at - g.offset.x) * ppp).round() - gw);
      q.push(Quad {
        light: 1.0,
        rect: [px, py, -gw, gh],
        uv: [g.uv_min[0] as f32 / atlas[0], g.uv_min[1] as f32 / atlas[1], g.uv_max[0] as f32 / atlas[0], g.uv_max[1] as f32 / atlas[1]],
        color,
      });
    }
    at += g.advance;
  }
  q
}

/// A visual's marks, where the chrome drew its plate.
pub struct VisCallback {
  pub vis: crate::vis::VisId,
}

impl CallbackTrait for VisCallback {
  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    let vp = info.screen_size_px;
    pass.set_viewport(0.0, 0.0, vp[0] as f32, vp[1] as f32, 0.0, 1.0);
    let group = r.maps.get(&self.vis).and_then(|m| m.group.as_ref()).or(r.vis_group.as_ref());
    let body = r.vis_ranges.get(&self.vis).cloned().unwrap_or(0..0);
    // the marks that lie under its vector marks (a chart's grid), then those (the network, the
    // curves), then the rest of its body and its foot
    let under = r.vis_under.get(&self.vis).copied().unwrap_or(0).min(body.len() as u32);
    let quads = |pass: &mut wgpu::RenderPass<'static>, range: std::ops::Range<u32>| {
      if let (Some(group), false) = (group, range.is_empty()) {
        pass.set_pipeline(&r.vis);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, r.vis_quads.slice(..));
        pass.draw(0..6, range);
      }
    };
    quads(pass, body.start..body.start + under);
    if let Some(m) = r.nets.get(&self.vis) {
      pass.set_bind_group(0, &m.group, &[]);
      pass.set_vertex_buffer(0, m.verts.slice(..));
      pass.set_index_buffer(m.idx.slice(..), wgpu::IndexFormat::Uint32);
      // in their order, each stroke of hairlines among them in its five goes (and none of those into the halo's mask)
      let mut draw = |pipe: &wgpu::RenderPipeline, range: std::ops::Range<u32>| {
        if !range.is_empty() {
          pass.set_pipeline(pipe);
          pass.draw_indexed(range, 0, 0..1);
        }
      };
      let mut at = 0;
      for h in &m.hairs {
        draw(&r.net, at..h.start);
        if !r.halo.masking {
          r.net_hairs.iter().for_each(|p| draw(p, h.clone()));
        }
        at = h.end;
      }
      draw(&r.net, at..m.n);
    }
    quads(pass, body.start + under..body.end);
    for more in [&r.vis_feet, &r.vis_over] {
      if let Some(range) = more.get(&self.vis) {
        quads(pass, range.clone());
      }
    }
  }
}

/// What is drawn of the mark read beside its visual: the tip, over everything, or the reading in the
/// probe's panel.
pub struct ReadsCallback {
  pub probe: bool,
}

impl CallbackTrait for ReadsCallback {
  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    let range = if self.probe { r.probe_reading.clone() } else { r.tip.clone() };
    let (Some(group), false) = (r.vis_group.as_ref(), range.is_empty()) else { return };
    let vp = info.screen_size_px;
    pass.set_viewport(0.0, 0.0, vp[0] as f32, vp[1] as f32, 0.0, 1.0);
    pass.set_pipeline(&r.vis);
    pass.set_bind_group(0, group, &[]);
    pass.set_vertex_buffer(0, r.vis_quads.slice(..));
    pass.draw(0..6, range);
  }
}

/// A slot's number, where the chrome left room for it.
pub struct SlotCallback {
  pub slot: Slot,
}

impl CallbackTrait for SlotCallback {
  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    let (Some((group, _)), Some(range)) = (&r.atlas, r.ranges.get(&self.slot)) else { return };
    if range.is_empty() {
      return;
    }
    let vp = info.screen_size_px;
    pass.set_viewport(0.0, 0.0, vp[0] as f32, vp[1] as f32, 0.0, 1.0);
    pass.set_pipeline(&r.text);
    pass.set_bind_group(0, group, &[]);
    pass.set_vertex_buffer(0, r.quads.slice(..));
    pass.draw(0..6, range.clone());
  }
}

/// A lamp that is on, as the chrome placed it (points): its pictogram's square, its bar, its
/// family's colour (sRGB) and its pictogram's coverage.
#[derive(Clone, Debug)]
pub struct LitLamp {
  pub icon: egui::Rect,
  pub bar: Option<egui::Rect>,
  pub colour: egui::Color32,
  pub mask: Arc<super::icons::Mask>,
  /// how much of it is drawn: a visual that comes or goes (`vis.show`); else 1
  pub alpha: f32,
}

/// A lamp's colour and light (ui/kit, `.k-lamp.is-on`): on a display in HDR its family's colour as
/// bright as the peak lets that colour be, its strongest primary at the peak; without, the colour
/// two fifths of the way to white, as the kit's light picture shows it in SDR.
pub fn lamp_light(levels: &crate::app::light::Levels, c: egui::Color32) -> ([f32; 4], f32) {
  let f = |v: u8| v as f32 / 255.0;
  if levels.hdr {
    let most = srgb_to_linear(c.r()).max(srgb_to_linear(c.g())).max(srgb_to_linear(c.b())).max(1e-3);
    let light = (levels.peak / levels.paper.max(1e-3) / most).max(1.0);
    return ([f(c.r()), f(c.g()), f(c.b()), 1.0], light);
  }
  let s = super::kit::lamp_sdr(c);
  ([f(s.r()), f(s.g()), f(s.b()), 1.0], 1.0)
}

/// The lamps' masks packed in a texture of their own: a white block at its corner (the bars), then
/// each mask, a pixel apart.
struct LampAtlas {
  tex: wgpu::Texture,
  w: u32,
  h: u32,
  at: HashMap<String, (u32, u32)>,
  group: Option<wgpu::BindGroup>,
}

impl LampAtlas {
  fn new(device: &wgpu::Device, queue: &wgpu::Queue, lamps: &[LitLamp]) -> Option<LampAtlas> {
    const W: u32 = 256;
    let mut masks: Vec<&Arc<super::icons::Mask>> = lamps.iter().map(|l| &l.mask).collect();
    masks.sort_by(|a, b| a.key.cmp(&b.key));
    masks.dedup_by(|a, b| a.key == b.key);
    let (mut x, mut y, mut row) = (4u32, 0u32, 2u32);
    let mut at = HashMap::new();
    for m in &masks {
      if x + m.px > W {
        x = 0;
        y += row + 1;
        row = 0;
      }
      at.insert(m.key.clone(), (x, y));
      x += m.px + 1;
      row = row.max(m.px);
    }
    let h = y + row;
    let mut px = vec![0u8; (W * h * 4) as usize];
    let mut put = |x: u32, y: u32, a: u8| px[((y * W + x) * 4) as usize..][..4].copy_from_slice(&[255, 255, 255, a]);
    for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
      put(i, j, 255);
    }
    for m in &masks {
      let (x0, y0) = at[&m.key];
      for j in 0..m.px {
        for i in 0..m.px {
          put(x0 + i, y0 + j, m.alpha[(j * m.px + i) as usize]);
        }
      }
    }
    let tex = pics_texture(device, W, h);
    queue.write_texture(
      wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
      &px,
      wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * W), rows_per_image: Some(h) },
      wgpu::Extent3d { width: W, height: h, depth_or_array_layers: 1 },
    );
    Some(LampAtlas { tex, w: W, h, at, group: None })
  }
}

/// A lamp that is on, where the chrome drew it: its pictogram and its bar in their light.
pub struct LampCallback {
  pub i: usize,
}

impl CallbackTrait for LampCallback {
  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    let (Some(group), Some(range)) = (r.lamp_atlas.as_ref().and_then(|a| a.group.as_ref()), r.lamp_ranges.get(self.i)) else { return };
    if range.is_empty() {
      return;
    }
    let vp = info.screen_size_px;
    pass.set_viewport(0.0, 0.0, vp[0] as f32, vp[1] as f32, 0.0, 1.0);
    pass.set_pipeline(&r.vis);
    pass.set_bind_group(0, group, &[]);
    pass.set_vertex_buffer(0, r.lamp_quads.slice(..));
    pass.draw(0..6, range.clone());
  }
}

/// The blur behind the panels (a backdrop blur): the universe is drawn a second time, at a quarter
/// of the size a side (each pixel the mean of four of the sixteen under it, `quarter` of the
/// cells' shader), and blurred there (a Gaussian of some 14 pixels across the screen); each
/// panel's plate has the blurred copy drawn under its own polygon before its translucent fill, so
/// the cells behind a panel are a haze and its words read on it. The universe on the screen is
/// drawn as it is without a plate: no copy of it at the frame's size is made, on a device the
/// engines share with the frames; and the quarter is drawn and blurred where a plate reads it alone
/// ([`Backdrop::under`]).
const BLUR_WGSL: &str = r#"
struct S { size: vec2f, paper: f32, encode: f32 };
@group(0) @binding(0) var<uniform> screen: S;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
struct O { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> O {
  let p = array<vec2f, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.))[i];
  var o: O;
  o.pos = vec4f(p, 0., 1.);
  o.uv = vec2f((p.x + 1.) * .5, (1. - p.y) * .5);
  return o;
}
// a Gaussian of sigma 3.5 texels, one direction a pass
fn gauss(uv: vec2f, d: vec2f) -> vec4f {
  let w = array<f32, 8>(.1140, .1060, .0853, .0594, .0358, .0187, .0084, .0033);
  let t = d / vec2f(textureDimensions(src));
  var c = textureSample(src, samp, uv) * w[0];
  for (var k = 1; k < 8; k++) {
    c += (textureSample(src, samp, uv + t * f32(k)) + textureSample(src, samp, uv - t * f32(k))) * w[k];
  }
  return c;
}
@fragment fn across(i: O) -> @location(0) vec4f { return gauss(i.uv, vec2f(1., 0.)); }
@fragment fn down_the(i: O) -> @location(0) vec4f { return gauss(i.uv, vec2f(0., 1.)); }
// a plate's backdrop: its polygon, in pixels, filled with the blurred universe under it, at the
// plate's opacity (1, but for one that comes or goes)
struct P { @builtin(position) pos: vec4f, @location(0) a: f32 };
@vertex fn pvs(@location(0) p: vec3f) -> P {
  return P(vec4f(p.x / screen.size.x * 2. - 1., 1. - p.y / screen.size.y * 2., 0., 1.), p.z);
}
@fragment fn pfs(i: P) -> @location(0) vec4f {
  return vec4f(textureSample(src, samp, i.pos.xy / screen.size).rgb * i.a, i.a);
}
"#;

/// The blur's textures for a frame of one size: the universe at a quarter of it, twice (drawn and
/// blurred down into a, blurred across into b).
struct BlurTargets {
  size: [u32; 2],
  a: wgpu::TextureView,
  b: wgpu::TextureView,
  /// read from a, from b
  g_a: wgpu::BindGroup,
  g_b: wgpu::BindGroup,
}

/// The backdrop blur's pipelines, its textures, and this frame's plates.
struct Backdrop {
  format: wgpu::TextureFormat,
  layout: wgpu::BindGroupLayout,
  across: wgpu::RenderPipeline,
  down_the: wgpu::RenderPipeline,
  plate: wgpu::RenderPipeline,
  /// what lies under a plate taken out of what is drawn there, by the plate's opacity: in the halo's mask, which has
  /// the chrome as it is seen
  taken: wgpu::RenderPipeline,
  targets: Option<BlurTargets>,
  /// the plates' triangles this frame (pixels, and the plate's opacity), each plate's by its key,
  /// and their buffer
  verts: Vec<[f32; 3]>,
  ranges: HashMap<u64, std::ops::Range<u32>>,
  buffer: Option<wgpu::Buffer>,
  /// the frame the plates are of (`Resources::upload` counts them)
  frame: u64,
  verts_frame: u64,
  /// whether the universe's blurred quarter was made this frame, and whether plates were added
  /// since the buffer was written
  drawn: bool,
  dirty: bool,
  /// a frame uploaded and its universe's quarter not yet blurred: egui prepares its
  /// callbacks only when its meshes change, while the frame's thread paints them at every frame,
  /// so the universe is drawn here once a frame by whichever comes first
  due: bool,
  /// the target's size in pixels at the last build of egui's meshes
  size: [u32; 2],
  /// where the quarter is made ([`Backdrop::under`]), and for a target of what size; none, the plates
  /// were counted anew since
  under: Option<([u32; 2], Vec<[u32; 4]>)>,
}

/// How far from a plate the quarter is made, in pixels: seven of its pixels, which the blur reads
/// each way, and two for a plate's own reading between them and a plate's edge within one.
const UNDER: f32 = 4.0 * (7.0 + 2.0);

impl Backdrop {
  fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Backdrop {
    let fs = wgpu::ShaderStages::FRAGMENT;
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("backdrop"),
      entries: &[
        layout_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
        wgpu::BindGroupLayoutEntry {
          binding: 1,
          visibility: fs,
          ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
          count: None,
        },
        wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
      ],
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("backdrop"), source: wgpu::ShaderSource::Wgsl(BLUR_WGSL.into()) });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("backdrop"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let target = [Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })];
    let full = |entry: &str| {
      device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("backdrop"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(entry), compilation_options: Default::default(), targets: &target }),
        multiview_mask: None,
        cache: None,
      })
    };
    let (across, down_the) = (full("across"), full("down_the"));
    let over = |label: &str, blend: wgpu::BlendState| {
      device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
          module: &module,
          entry_point: Some("pvs"),
          compilation_options: Default::default(),
          buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3] })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
          module: &module,
          entry_point: Some("pfs"),
          compilation_options: Default::default(),
          targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
      })
    };
    let plate = over("a plate's backdrop", wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
    let out = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
    let taken = over("what lies under a plate, taken out", wgpu::BlendState { color: out, alpha: out });
    Backdrop {
      format,
      layout,
      across,
      down_the,
      plate,
      taken,
      targets: None,
      verts: Vec::new(),
      ranges: HashMap::new(),
      buffer: None,
      frame: 0,
      verts_frame: u64::MAX,
      drawn: false,
      due: false,
      size: [0, 0],
      under: None,
      dirty: false,
    }
  }

  /// Where the quarter of a target of `size` pixels is drawn and blurred: under the plates and as far
  /// round them as the blur reads, as rectangles of its own pixels (left, top, width, height) that do
  /// not overlap.
  fn under(&mut self, size: [u32; 2]) -> &[[u32; 4]] {
    if self.under.as_ref().is_none_or(|(of, _)| *of != size) {
      let mut c = Cover::new(size, 32, UNDER);
      for r in self.ranges.values() {
        let plate = &self.verts[r.start as usize..r.end as usize];
        let end = |k: usize, of: fn(f32, f32) -> f32| plate.iter().map(|v| v[k]).reduce(of).unwrap_or(f32::NAN);
        c.add([end(0, f32::min), end(1, f32::min), end(0, f32::max), end(1, f32::max)]);
      }
      let quarter = |[x0, y0, x1, y1]: [u32; 4]| [x0 / 4, y0 / 4, x1.div_ceil(4) - x0 / 4, y1.div_ceil(4) - y0 / 4];
      self.under = Some((size, c.rects().into_iter().map(quarter).collect()));
    }
    &self.under.as_ref().expect("found").1
  }

  /// The textures for a frame of `size` pixels, made again where it changed.
  fn targets(&mut self, device: &wgpu::Device, size: [u32; 2], uniform: &wgpu::Buffer, sampler: &wgpu::Sampler) -> &BlurTargets {
    if self.targets.as_ref().is_none_or(|t| t.size != size) {
      let tex = |w: u32, h: u32| {
        device
          .create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
          })
          .create_view(&Default::default())
      };
      let (qw, qh) = (size[0].div_ceil(4), size[1].div_ceil(4));
      let (a, b) = (tex(qw, qh), tex(qw, qh));
      let group = |v: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
          label: Some("backdrop"),
          layout: &self.layout,
          entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(v) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
          ],
        })
      };
      let (g_a, g_b) = (group(&a), group(&b));
      self.targets = Some(BlurTargets { size, a, b, g_a, g_b });
    }
    self.targets.as_ref().expect("made")
  }
}

/// A pass of `pipe` reading `group` into the rectangles `within` of `target`, black elsewhere; its
/// end timed into `end`'s query.
fn screen_pass(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, group: &wgpu::BindGroup, within: &[[u32; 4]], end: Option<(&wgpu::QuerySet, u32)>) {
  let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
    label: Some("backdrop"),
    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
      view: target,
      depth_slice: None,
      resolve_target: None,
      ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
    })],
    depth_stencil_attachment: None,
    timestamp_writes: end.map(|(q, i)| wgpu::RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: None, end_of_pass_write_index: Some(i) }),
    occlusion_query_set: None,
    multiview_mask: None,
  });
  pass.set_pipeline(pipe);
  pass.set_bind_group(0, group, &[]);
  draw_within(&mut pass, within);
}

/// A full-screen triangle drawn in the rectangles `within` (left, top, width, height) of the pass's
/// target alone.
fn draw_within(pass: &mut wgpu::RenderPass<'_>, within: &[[u32; 4]]) {
  for r in within {
    pass.set_scissor_rect(r[0], r[1], r[2], r[3]);
    pass.draw(0..3, 0..1);
  }
}

impl Resources {
  /// The universe of the frame last uploaded at a quarter of the size, blurred, for the plates,
  /// into `enc` before egui's pass: once a frame, by the frame's thread after
  /// [`Resources::encode`], or by the universe's callback where egui's meshes were built anew
  /// and nothing made it first. Without a plate on screen, nothing.
  fn draw_backdrop(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, size: [u32; 2]) {
    if !std::mem::take(&mut self.backdrop.due) {
      return;
    }
    self.backdrop.drawn = false;
    if self.cells_group.is_none() || size[0] == 0 || size[1] == 0 || self.backdrop.ranges.is_empty() {
      return;
    }
    self.backdrop.targets(device, size, &self.text_uniform, &self.sampler);
    let t = self.backdrop.targets.take().expect("made");
    let within = if self.whole { vec![[0, 0, size[0].div_ceil(4), size[1].div_ceil(4)]] } else { self.backdrop.under(size).to_vec() };
    let set = self.timing.as_mut().map(|t| {
      t.made.backdrop = true;
      t.set.clone()
    });
    if let Some(group) = &self.cells_group {
      let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("the universe at a quarter of the size, for the backdrop"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
          view: &t.a,
          depth_slice: None,
          resolve_target: None,
          ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: set.as_ref().map(|q| wgpu::RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: Some(10), end_of_pass_write_index: None }),
        occlusion_query_set: None,
        multiview_mask: None,
      });
      pass.set_viewport(0.0, 0.0, size[0].div_ceil(4) as f32, size[1].div_ceil(4) as f32, 0.0, 1.0);
      pass.set_pipeline(&self.cells_quarter);
      pass.set_bind_group(0, group, &[]);
      draw_within(&mut pass, &within);
    }
    screen_pass(enc, &t.b, &self.backdrop.across, &t.g_a, &within, None);
    screen_pass(enc, &t.a, &self.backdrop.down_the, &t.g_b, &within, set.as_ref().map(|q| (q, 11)));
    self.backdrop.targets = Some(t);
    self.backdrop.drawn = true;
  }

  /// The frame's own passes, before egui's, at every frame the window draws: the compute pass of
  /// the frame last uploaded, and the universe under the plates, blurred. egui prepares its
  /// callbacks only when it builds new meshes, so nothing a frame needs is left to them.
  pub fn frame_passes(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, size: [u32; 2]) {
    self.encode(enc);
    self.draw_backdrop(device, enc, size);
  }

  /// The universe into `pass`, as it is with no plate on screen.
  fn draw_universe(&self, pass: &mut wgpu::RenderPass<'_>, size: [u32; 2]) {
    self.draw(pass, size);
  }

  /// The rectangles of the target the chrome's halo can be in: round every triangle of egui's meshes and
  /// every callback's own rectangle, found once a build (`made`; `None`, at every call), and round what the
  /// renderer draws itself, which does not keep to those: the rulers, their numbers and the cursor, a slot's
  /// number longer than its room, a visual's caption over its top edge, the tip of the mark read.
  fn halo_where(&mut self, prims: &[egui::ClippedPrimitive], sd: &ScreenDescriptor, made: Option<super::halo::Made>) -> Vec<[u32; 4]> {
    let (size, ppp) = (sd.size_in_pixels, sd.pixels_per_point);
    if self.whole {
      return vec![[0, 0, size[0], size[1]]];
    }
    let kept = self.chrome_cover.take().filter(|(of, _)| made.is_some_and(|m| m.same(of)));
    let (of, chrome) = kept.unwrap_or_else(|| {
      // (a pixel more: egui rounds a clip to whole pixels)
      let mut c = Cover::new(size, 16, super::halo::reach(ppp) + 1.0);
      c.add_prims(prims, ppp);
      (made.unwrap_or(super::halo::Made { build: self.builds, size, ppp, at: 0.0 }), c)
    });
    let mut all = chrome.clone();
    self.chrome_cover = Some((of, chrome));
    for q in self.ov_q.get((self.ov_marks + self.washes) as usize..).unwrap_or_default() {
      all.add(q.bounds());
    }
    // (a slot's quads, and a visual's, lie together: the box round them all)
    let round = |quads: &mut dyn Iterator<Item = [f32; 4]>| quads.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let within = |r: &std::ops::Range<u32>| r.start as usize..r.end as usize;
    for r in self.ranges.values() {
      if let Some(b) = round(&mut self.slot_quads.get(within(r)).unwrap_or_default().iter().map(Quad::bounds)) {
        all.add(b);
      }
    }
    for r in self.vis_ranges.values().chain(self.vis_feet.values()).chain(self.vis_over.values()).chain([&self.tip, &self.probe_reading]) {
      if let Some(b) = round(&mut self.vis_q.get(within(r)).unwrap_or_default().iter().map(|q| [q.rect[0], q.rect[1], q.rect[0] + q.rect[2], q.rect[1] + q.rect[3]])) {
        all.add(b);
      }
    }
    // (a visual's network is a mesh within its panel)
    for r in self.vis_kept.values().map(|v| v.key.rect) {
      all.add([r.min.x * ppp, r.min.y * ppp, r.max.x * ppp, r.max.y * ppp]);
    }
    all.rects()
  }
}

/// The chrome's halo for the frame egui's `prims` draw (`.k-glow`, [`super::halo`]), into `enc`
/// before egui's own pass: egui's meshes drawn once more into the halo's mask, the universe and the
/// plates' backdrops keeping out, then spread; [`Resources::draw`] paints it over the universe and
/// under the rulers, and each plate's backdrop under its fill. Made again with each build of egui's
/// and each size, and else at most every [`super::halo::Halo::every`]: the slots' numbers, the
/// visuals, the lamps, the rulers and the cursor change without egui's meshes changing, and the
/// halo of what they drew is at most that much behind them, or twice that where a visual is drawn anew
/// in the frame it is due in and frames come fast enough for the next to make it (`now`, seconds of the frames' clock; `None`, made at every call, as the
/// tests draw). A frame that draws it as it was leaves one owed ([`super::halo::Halo::owed`]). It is made and drawn where the chrome is, and as far
/// round it as it reaches (`Resources::halo_where`).
pub fn chrome_halo(
  renderer: &mut egui_wgpu::Renderer,
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  enc: &mut wgpu::CommandEncoder,
  prims: &mut [egui::ClippedPrimitive],
  sd: &ScreenDescriptor,
  now: Option<f64>,
) {
  let (mask, set, clips) = {
    let Some(r) = renderer.callback_resources.get_mut::<Resources>() else { return };
    if !r.halo.on || sd.size_in_pixels[0] == 0 || sd.size_in_pixels[1] == 0 {
      r.halo.drawn = false;
      r.halo.made = None;
      return;
    }
    // the screen's uniform, which the halo reads, written here as well: the slots write it only
    // where egui's atlas is bound
    r.write_screen(queue, sd.size_in_pixels);
    let mask = r.halo.prepare(device, queue, sd.size_in_pixels, sd.pixels_per_point, &r.text_uniform);
    let made = now.map(|at| super::halo::Made { build: r.builds, size: sd.size_in_pixels, ppp: sd.pixels_per_point, at });
    // (whether frames come at least twice as often as it is made, as they do on a fast display alone)
    let close = made.is_some_and(|m| m.at - std::mem::replace(&mut r.halo.frame_at, m.at) < 0.5 * r.halo.every);
    if let (true, Some(m), Some(was)) = (r.halo.drawn, made, r.halo.made) {
      // (not in the frame that has the visuals' new data to draw, which has work enough, but in the next)
      let after = if r.vis_drawn && close { 2.0 * r.halo.every } else { r.halo.every };
      if m.same(&was) && m.at - was.at < after {
        r.halo.behind = true;
        return;
      }
    }
    r.halo.behind = false;
    r.halo.made = made;
    r.halo.drawn = false;
    r.halo.masking = true;
    // (what stands apart has none: clipped to nothing while the chrome's coverage is taken, it is passed over)
    let clips: Vec<(usize, Rect)> = standing_apart(prims).into_iter().map(|i| (i, std::mem::replace(&mut prims[i].clip_rect, Rect::NOTHING))).collect();
    let rects = r.halo_where(prims, sd, made);
    r.halo.keep_to(device, queue, &rects);
    let set = r.timing.as_mut().map(|t| {
      t.made.halo = true;
      t.set.clone()
    });
    (mask, set, clips)
  };
  {
    let mut pass = enc
      .begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("the chrome's coverage, for its halo"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
          view: &mask,
          depth_slice: None,
          resolve_target: None,
          ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })],
        timestamp_writes: set.as_ref().map(|q| wgpu::RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: Some(8), end_of_pass_write_index: None }),
        ..Default::default()
      })
      .forget_lifetime();
    renderer.render(&mut pass, prims, sd);
  }
  for (i, clip) in clips {
    prims[i].clip_rect = clip;
  }
  if let Some(r) = renderer.callback_resources.get_mut::<Resources>() {
    r.halo.masking = false;
    r.halo.spread(enc, set.as_ref());
  }
}

/// The two marks in egui's order between which lies what stands apart ([`apart`]): they draw nothing.
fn marks_apart() -> &'static [egui::epaint::PaintCallback; 2] {
  struct Mark;
  impl CallbackTrait for Mark {
    fn paint(&self, _: PaintCallbackInfo, _: &mut wgpu::RenderPass<'static>, _: &CallbackResources) {}
  }
  static MARKS: OnceLock<[egui::epaint::PaintCallback; 2]> = OnceLock::new();
  MARKS.get_or_init(|| [(); 2].map(|()| egui_wgpu::Callback::new_paint_callback(Rect::NOTHING, Mark)))
}

/// What `draw` draws in `ui`, where it `is` a window opened over the main window's chrome (the settings, the Rules window): it
/// stands apart from that chrome, and has no halo, as its drawing has none (`.k-glow` is the main window's alone). The chrome
/// it covers keeps its own, as if nothing were over it.
pub fn apart<R>(ui: &mut egui::Ui, is: bool, draw: impl FnOnce(&mut egui::Ui) -> R) -> R {
  let [begins, ends] = marks_apart();
  if is {
    ui.painter().add(begins.clone());
  }
  let r = draw(ui);
  if is {
    ui.painter().add(ends.clone());
  }
  r
}

fn is_mark(p: &egui::ClippedPrimitive, m: &egui::epaint::PaintCallback) -> bool {
  matches!(&p.primitive, egui::epaint::Primitive::Callback(c) if Arc::ptr_eq(&c.callback, &m.callback))
}

/// Whether what comes before `p` and what comes after it are told apart by it ([`apart`]): neither may go past it.
pub fn parts_the_chrome(p: &egui::ClippedPrimitive) -> bool {
  marks_apart().iter().any(|m| is_mark(p, m))
}

/// Those of `prims` that stand apart ([`apart`]).
fn standing_apart(prims: &[egui::ClippedPrimitive]) -> Vec<usize> {
  let [begins, ends] = marks_apart();
  let is = is_mark;
  let mut within = false;
  let mut v = Vec::new();
  for (i, p) in prims.iter().enumerate() {
    within = (within || is(p, begins)) && !is(p, ends);
    if within {
      v.push(i);
    }
  }
  v
}

/// A plate's backdrop: the blurred universe under its polygon (in points), drawn before its fill,
/// at the plate's opacity.
pub struct BackdropCallback {
  pub poly: Vec<egui::Pos2>,
  pub alpha: f32,
  /// the plate of a window that stands apart ([`apart`]): no halo shows through it
  pub apart: bool,
}

impl BackdropCallback {
  fn key(&self) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    for p in &self.poly {
      (p.x.to_bits(), p.y.to_bits()).hash(&mut h);
    }
    h.finish()
  }
}

impl CallbackTrait for BackdropCallback {
  fn prepare(&self, _: &wgpu::Device, _: &wgpu::Queue, sd: &ScreenDescriptor, _: &mut wgpu::CommandEncoder, res: &mut CallbackResources) -> Vec<wgpu::CommandBuffer> {
    let Some(r) = res.get_mut::<Resources>() else { return Vec::new() };
    let b = &mut r.backdrop;
    if b.verts_frame != b.frame {
      b.verts.clear();
      b.ranges.clear();
      b.verts_frame = b.frame;
    }
    let s = sd.pixels_per_point;
    let start = b.verts.len() as u32;
    for i in 1..self.poly.len().saturating_sub(1) {
      for p in [self.poly[0], self.poly[i], self.poly[i + 1]] {
        b.verts.push([p.x * s, p.y * s, self.alpha]);
      }
    }
    b.ranges.insert(self.key(), start..b.verts.len() as u32);
    b.dirty = true;
    b.under = None;
    Vec::new()
  }

  fn finish_prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, _: &mut wgpu::CommandEncoder, res: &mut CallbackResources) -> Vec<wgpu::CommandBuffer> {
    let Some(r) = res.get_mut::<Resources>() else { return Vec::new() };
    let b = &mut r.backdrop;
    // (once a frame, by the first plate to finish: every plate's triangles are in by now)
    if !b.dirty || b.verts.is_empty() {
      return Vec::new();
    }
    b.dirty = false;
    let need = std::mem::size_of_val(b.verts.as_slice()) as u64;
    if b.buffer.as_ref().is_none_or(|x| x.size() < need) {
      b.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("plates' backdrops"),
        size: need.next_power_of_two().max(4096),
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      }));
    }
    if let Some(x) = &b.buffer {
      queue.write_buffer(x, 0, bytes(&b.verts));
    }
    Vec::new()
  }

  fn paint(&self, info: PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &CallbackResources) {
    let Some(r) = res.get::<Resources>() else { return };
    let b = &r.backdrop;
    let (Some(t), Some(buf), Some(range)) = (&b.targets, &b.buffer, b.ranges.get(&self.key())) else { return };
    if !b.drawn || range.is_empty() {
      return;
    }
    let vp = info.screen_size_px;
    pass.set_viewport(0.0, 0.0, vp[0] as f32, vp[1] as f32, 0.0, 1.0);
    // a backdrop is the universe's, and is not in the chrome's coverage; but it hides what lies under the plate (a panel,
    // the rulers), which is then not in it either. Else, with the chrome's halo, the halo over the backdrop, as it lies
    // under the drawing's plates and shows through their fills (`halo::Halo::draw_plate`); without, the backdrop alone
    if !r.halo.masking && r.halo.draw_plate(pass, buf, range.clone(), &t.g_a, self.apart) {
      return;
    }
    pass.set_pipeline(if r.halo.masking { &b.taken } else { &b.plate });
    pass.set_bind_group(0, &t.g_a, &[]);
    pass.set_vertex_buffer(0, buf.slice(..));
    pass.draw(range.clone(), 0..1);
  }
}

#[cfg(test)]
mod tests {
  use super::{place_frame, universe_edges};
  use crate::app::view::Placed;
  use ghl::live::View;

  /// spec: view.zoom
  #[test]
  fn a_frame_a_level_behind_the_view_is_drawn_where_its_cells_are_at_their_size() {
    // the view: blocks of 8 cells from cell 80, its first block's edge at -3.5 px, 2 px a block
    let p = Placed { view: View { x: 10, y: -4, w: 100, h: 50, level: 3 }, px0: -3.5, py0: 1.0, cell_px: 2.0 };
    // a frame of the same view: where the view says
    assert_eq!(place_frame(&p.view, &p), (-3.5, 1.0, 2.0));
    // a frame a block to the right, of the same level: a block over
    assert_eq!(place_frame(&View { x: 11, ..p.view }, &p), (-1.5, 1.0, 2.0));
    // a frame of blocks of 4 from cell 76 (the view before a zoom out): half a block left, at
    // half the size
    assert_eq!(place_frame(&View { x: 19, y: -8, w: 200, h: 100, level: 2 }, &p), (-4.5, 1.0, 1.0));
    // and of blocks of 16 from cell 64 (before a zoom in): two blocks left, at twice the size
    assert_eq!(place_frame(&View { x: 4, y: -2, w: 50, h: 25, level: 4 }, &p), (-7.5, 1.0, 4.0));
    // at the universe's corner and the top level, exactly
    let far = Placed { view: View { x: -(1 << 61), y: (1 << 61) - 1, w: 4, h: 4, level: 0 }, px0: 0.0, py0: 0.0, cell_px: 64.0 };
    assert_eq!(place_frame(&far.view, &far), (0.0, 0.0, 64.0));
    let top = View { x: -1, y: 0, w: 1, h: 1, level: 62 };
    let (x, _, c) = place_frame(&top, &far);
    assert_eq!((x, c), (-(1i128 << 61) as f64 * 64.0, 64.0 * (2f64).powi(62)));
  }

  /// spec: view.edge
  #[test]
  fn the_universe_ends_where_its_edge_cells_are_drawn() {
    // the view's first cell is the universe's first, its last cell 4 cells on at 64 px a cell
    let low = Placed { view: View { x: -(1 << 61), y: -(1 << 61), w: 30, h: 17, level: 0 }, px0: 10.0, py0: -20.0, cell_px: 64.0 };
    assert_eq!(&universe_edges(&low)[..2], &[10.0, -20.0]);
    let high = Placed { view: View { x: (1 << 61) - 4, y: 0, w: 30, h: 17, level: 0 }, px0: -8.0, py0: 0.0, cell_px: 64.0 };
    assert_eq!(universe_edges(&high)[2], -8.0 + 4.0 * 64.0);
    // the whole universe in a block of 2^62 cells, 1 px: one pixel wide
    let all = Placed { view: View { x: -1, y: -1, w: 2, h: 2, level: 62 }, px0: 960.0, py0: 540.0, cell_px: 1.0 };
    assert_eq!(universe_edges(&all), [960.5, 540.5, 961.5, 541.5]);
    // and far off, held a long way past any window
    let origin = Placed { view: View { x: 0, y: 0, w: 30, h: 17, level: 0 }, px0: 0.0, py0: 0.0, cell_px: 8.0 };
    assert_eq!(universe_edges(&origin), [-16_777_216.0, -16_777_216.0, 16_777_216.0, 16_777_216.0]);
  }
}
