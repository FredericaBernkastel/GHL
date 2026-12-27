//! The dust behind the cells (ui/spec.html, The look; `own.dressing`): motes in two layers, strewn as the main window's drawing has them, each
//! layer going a few points to and fro while the universe plays. It says nothing: it is dressing and nothing else.
//!
//! A mote lies on the universe's ground, as the crosses do: a live cell is over it, and so is all that is drawn over the cells. It is a few pixels
//! drawn after the cells, on those alone that show the ground, so that the cells' shader knows nothing of it and a frame's time does not go with
//! the window's size.

use super::theme::Ink;
use crate::app::light::{Dust, DUST_GOES};

/// The field the motes are strewn over, in points: the drawing's window. A larger window has as many of it side by side as it takes.
const FIELD: (usize, usize) = (2560, 1440);
/// How many each layer has in it.
const EACH: usize = 90;
/// How large they are: their radii, in points.
const RADII: [f32; 3] = [0.7, 1.0, 1.4];
/// How much of a layer's ink covers what it lies on.
const COVER: [f32; 2] = [0.5, 0.3];

/// What the cells' uniform has of the dust, in words ([`FIELDS`]).
pub const WORDS: usize = 8;

/// How far each layer has gone, in device pixels: across and down of the first, then of the second; and the motes' colour, sRGB.
pub const FIELDS: &str = r#"
  dust: vec4f,
  dust_ink: vec4f,
"#;

/// A mote, in the shader of the cells, which knows what is under it.
pub const WGSL: &str = r#"
struct Mote { @builtin(position) pos: vec4f, @location(0) @interpolate(flat) at: vec3f, @location(1) @interpolate(flat) cover: f32 };

// `m`: its middle and its radius in device pixels before it went anywhere, and its layer
@vertex fn vs_mote(@builtin(vertex_index) vi: u32, @location(0) m: vec4f) -> Mote {
  let corner = array<vec2f, 6>(vec2f(-1., -1.), vec2f(1., -1.), vec2f(-1., 1.), vec2f(1., -1.), vec2f(1., 1.), vec2f(-1., 1.))[vi];
  let second = m.w > 0.5;
  let c = m.xy + select(p.dust.xy, p.dust.zw, second);
  let q = c + corner * (m.z + 1.0);
  return Mote(vec4f(q.x / p.vw * 2. - 1., 1. - q.y / p.vh * 2., 0., 1.), vec3f(c, m.z), select(__FIRST__, __SECOND__, second));
}

// whether an entry shows the ground alone: no live cell, no light of one that died, no mark of a change
fn shows_ground(i: i32, j: i32) -> bool {
  if (i < 0 || j < 0 || u32(i) >= p.w || u32(j) >= p.h) { return true; }
  let k = u32(j) * p.w + u32(i);
  if ((hist[p.nb + k] & 0xffffu) != 0u) { return false; }
  let w = lights[k];
  if (w != EMPTY && any(unpack9e5(w) > select(pal[0].rgb, vec3f(0.), p.mode >= 2u))) { return false; }
  return (p.flags & 4096u) == 0u || (chg[k] & 15u) == 0u || (chg[k] >> 4u) != p.fresh;
}

fn lin_to_srgb(l: vec3f) -> vec3f { return select(1.055 * pow(l, vec3f(1. / 2.4)) - 0.055, l * 12.92, l <= vec3f(0.0031308)); }

@fragment fn mote(m: Mote) -> @location(0) vec4f {
  let q = m.pos.xy;
  // (the share of the pixel it covers: of 64 points of it, those within)
  var n = 0;
  for (var k = 0; k < 64; k++) { n += i32(distance(q + (vec2f(f32(k % 8), f32(k / 8)) - 3.5) / 8.0, m.at.xy) <= m.at.z); }
  let a = m.cover * f32(n) / 64.0;
  if (n == 0 || !(p.cell > 0.0) || p.w == 0u) { discard; }
  // (the entries the pixel lies on: one, or where they are of no whole pixels up to three each way)
  let lo = vec2i(floor((q - 0.5 - vec2f(p.px0, p.py0)) / p.cell));
  let hi = vec2i(floor((q + 0.499 - vec2f(p.px0, p.py0)) / p.cell));
  let within = inside(q);
  for (var j = lo.y; within && j <= hi.y; j++) {
    for (var i = lo.x; i <= hi.x; i++) {
      if (!shows_ground(i, j)) { discard; }
    }
  }
  // mixed on sRGB values, as the drawing composites it, and under the lattice's lines
  var l = floor_at(q);
  if (!within && (i32(floor(q.x)) + i32(floor(q.y))) % 12 == 0) { l += p.line.rgb * 0.18; }
  l = srgb_to_lin(mix(lin_to_srgb(l), p.dust_ink.rgb, a));
  if (within) { l = lattice(l, q, i32(floor((q.x - p.px0) / p.cell)), i32(floor((q.y - p.py0) / p.cell))); }
  return held(l);
}
"#;

/// The words of [`FIELDS`] for the dust `d`; all nothing where there is none.
pub fn words(d: Option<&Dust>) -> [u32; WORDS] {
  let Some(d) = d else { return [0; WORDS] };
  let ink = Ink::chrome2();
  let [r, g, b] = [ink.r(), ink.g(), ink.b()].map(|v| v as f32 / 255.0);
  let [[ax, ay], [bx, by]] = d.gone;
  [ax, ay, bx, by, r, g, b, 1.0].map(f32::to_bits)
}

/// The motes a window of `size` pixels, `ppp` of them a point, can have on it, wherever a layer has gone: each its middle and its radius in pixels,
/// and its layer.
fn motes(size: [u32; 2], ppp: f32) -> Vec<[f32; 4]> {
  let room = DUST_GOES[0].abs().max(DUST_GOES[1].abs()) + 2.0;
  let (w, h) = (size[0] as f32 / ppp, size[1] as f32 / ppp);
  // (the drawing's own numbers, in the order it draws them: tools/mock_main.py)
  let mut sk: u64 = 99;
  let mut next = || {
    sk = (sk * 1103515245 + 12345) & 0x7FFF_FFFF;
    sk
  };
  let mut field = Vec::with_capacity(2 * EACH);
  for layer in 0..2 {
    for _ in 0..EACH {
      let x = next() % FIELD.0 as u64;
      let v = next();
      field.push((x as f32, (v % FIELD.1 as u64) as f32, RADII[(v >> 9) as usize % 3], layer as f32));
    }
  }
  let (cols, rows) = ((w / FIELD.0 as f32).ceil() as usize, (h / FIELD.1 as f32).ceil() as usize);
  let mut v = Vec::new();
  for (row, col) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
    let (x0, y0) = ((col * FIELD.0) as f32, (row * FIELD.1) as f32);
    let there = field.iter().map(|&(x, y, r, layer)| (x0 + x, y0 + y, r, layer)).filter(|&(x, y, ..)| x < w + room && y < h + room);
    v.extend(there.map(|(x, y, r, layer)| [x * ppp, y * ppp, r * ppp, layer]));
  }
  v
}

/// What draws it.
pub(super) struct DustPass {
  pipe: wgpu::RenderPipeline,
  motes: Option<wgpu::Buffer>,
  n: u32,
  /// the window the motes are strewn for: its pixels, and how many of them a point has
  of: Option<([u32; 2], f32)>,
  on: bool,
}

impl DustPass {
  /// `cells`: the shader of the cells with [`WGSL`] in it, and the layout of what it reads.
  pub fn new(device: &wgpu::Device, cells: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, target: &[Option<wgpu::ColorTargetState>]) -> DustPass {
    let buffers = [Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x4] })];
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("dust"),
      layout: Some(layout),
      vertex: wgpu::VertexState { module: cells, entry_point: Some("vs_mote"), compilation_options: Default::default(), buffers: &buffers },
      primitive: wgpu::PrimitiveState::default(),
      depth_stencil: None,
      multisample: Default::default(),
      fragment: Some(wgpu::FragmentState { module: cells, entry_point: Some("mote"), compilation_options: Default::default(), targets: target }),
      multiview_mask: None,
      cache: None,
    });
    DustPass { pipe, motes: None, n: 0, of: None, on: false }
  }

  /// The dust of this frame, over a window of `size` pixels.
  pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, d: Option<&Dust>, size: [u32; 2], ppp: f32) {
    self.on = d.is_some();
    if !self.on || self.of == Some((size, ppp)) {
      return;
    }
    let v = motes(size, ppp);
    self.n = v.len() as u32;
    let bytes = super::gpu::bytes(&v);
    if self.motes.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) {
      self.motes = Some(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("dust"),
        size: bytes.len().max(16) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      }));
    }
    if let Some(b) = &self.motes {
      queue.write_buffer(b, 0, bytes);
    }
    self.of = Some((size, ppp));
  }

  /// It, into `pass`, over the cells drawn there; `cells`: what their shader reads.
  pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, cells: &wgpu::BindGroup) {
    if let (true, Some(b)) = (self.on, &self.motes) {
      pass.set_pipeline(&self.pipe);
      pass.set_bind_group(0, cells, &[]);
      pass.set_vertex_buffer(0, b.slice(..));
      pass.draw(0..6, 0..self.n);
    }
  }
}

/// [`WGSL`] with the layers' covers in it.
pub fn wgsl() -> String {
  WGSL.replace("__FIRST__", &format!("{:.3}", COVER[0])).replace("__SECOND__", &format!("{:.3}", COVER[1]))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_motes_are_the_drawings_and_a_larger_window_has_more_of_them() {
    let one = motes([2560, 1440], 1.0);
    assert_eq!(one.len(), 2 * EACH);
    assert!(RADII.iter().all(|r| one.iter().any(|m| m[2] == *r)));
    // (what tools/mock_main.py writes first: cx, cy, r)
    assert_eq!(one[..3], [[1120.0, 473.0, 0.7, 0.0], [2526.0, 959.0, 1.0, 0.0], [2188.0, 1429.0, 0.7, 0.0]], "the first of the drawing's");
    let small = motes([1280, 720], 1.0);
    assert!(small.len() < one.len() / 2 && small.iter().all(|m| m[0] < 1298.0 && m[1] < 738.0), "{}", small.len());
    let same = motes([2560, 1440], 2.0);
    assert_eq!(same.len(), small.len(), "as many a point");
    assert_eq!(motes([5120, 1440], 1.0).len(), 2 * one.len());
  }
}
