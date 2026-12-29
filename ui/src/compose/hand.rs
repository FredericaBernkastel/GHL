//! The pattern in hand over the universe, not set down yet (`edit.paste`): its cells as the universe's own are drawn, in the rule's colours and
//! with its icons on the ground, its first cell at the cell cursor. Where it is empty the universe under it is seen, as setting it down leaves
//! what is there.

use std::sync::Arc;

use super::gate::origin;
use crate::app::{light::IconUpload, view::Placed};

/// The pattern in hand as a frame shows it.
#[derive(Clone)]
pub struct InHand {
  /// which one it is: its cells are sent once
  pub id: u64,
  pub grid: Arc<ghl::Grid>,
  /// the cell its upper left corner is on
  pub at: (i64, i64),
}

const WGSL: &str = r#"
struct H {
  // where its first cell's corner lies, in device pixels; how many of them a cell takes; the gain of a view zoomed out
  origin: vec2f, cell: f32, gain: f32,
  size: vec2u, isize: u32, states: u32,
  // the lattice's phase, whether it is drawn, whether the icons have colours of their own
  gx: i32, gy: i32, grid: u32, multicolour: u32,
  screen: vec2f, paper: f32, encode: f32,
  // the lattice's colour; and whether the ground is on
  line: vec3f, ground: f32,
};
@group(0) @binding(0) var<uniform> h: H;
@group(0) @binding(1) var<storage, read> cells: array<u32>;
// the rule's colours in linear light; its icons, as the cells' own shader has them
@group(0) @binding(2) var<storage, read> pal: array<vec4f, 256>;
@group(0) @binding(3) var<storage, read> icons: array<u32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let c = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.), vec2f(0., 1.))[i];
  // (what of it is in the window, and a pixel more where it is smaller than one)
  let a = clamp(floor(h.origin), vec2f(0.), h.screen);
  let b = clamp(ceil(h.origin + vec2f(h.size) * h.cell), vec2f(0.), h.screen);
  let q = mix(a, max(b, a), c);
  return vec4f(q.x / h.screen.x * 2. - 1., 1. - q.y / h.screen.y * 2., 0., 1.);
}
fn state(c: vec2i) -> u32 {
  if (c.x < 0 || c.y < 0 || c.x >= i32(h.size.x) || c.y >= i32(h.size.y)) { return 0u; }
  let k = u32(c.y) * h.size.x + u32(c.x);
  return (cells[k >> 2u] >> ((k & 3u) * 8u)) & 255u;
}
fn srgb(c: vec3f) -> vec3f { return select(1.055 * pow(c, vec3f(1. / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308)); }
// a light covering `a` of a pixel, as the target takes it
fn out(l: vec3f, a: f32) -> vec4f {
  if (h.encode > 0.5) { return vec4f(srgb(clamp(l * a, vec3f(0.), vec3f(1.))), a); }
  return vec4f(l * a * h.paper, a);
}
@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let at = (p.xy - h.origin) / h.cell;
  if (h.cell < 1. || fract(h.cell) != 0.) {
    // several cells to a pixel, or parts of some: the mean colour of those that live, by their share, at the view's gain (of more than
    // sixteen a side as many samples)
    let n = select(4, clamp(i32(ceil(1. / h.cell)), 1, 16), h.cell < 1.);
    var sum = vec3f(0.);
    var live = 0.;
    for (var y = 0; y < n; y++) {
      for (var x = 0; x < n; x++) {
        let s = state(vec2i(floor(at + ((vec2f(f32(x), f32(y)) + 0.5) / f32(n) - 0.5) / h.cell)));
        if (s != 0u) { sum += pal[s].rgb; live += 1.; }
      }
    }
    if (live <= 0.) { discard; }
    return out(sum / live, min(live / f32(n * n) * h.gain, 1.));
  }
  let c = vec2i(floor(at));
  let s = state(c);
  if (s == 0u) { discard; }
  // the pixel's place among its cell's whole pixels: the first is the first whose middle is in the cell
  let l = floor(p.xy) - ceil(h.origin + vec2f(c) * h.cell - 0.5);
  var light = pal[s].rgb;
  if (h.isize > 0u && s < h.states) {
    let t = min(vec2u(max(l, vec2f(0.)) * f32(h.isize) / h.cell), vec2u(h.isize - 1u));
    let w = icons[(s * h.isize + t.y) * h.isize + t.x];
    let rgba = vec4f(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u), f32(w >> 24u)) / 255.;
    if (h.multicolour != 0u) { light = select(pow((rgba.rgb + 0.055) / 1.055, vec3f(2.4)), rgba.rgb / 12.92, rgba.rgb <= vec3f(0.04045)); }
    // (what the icon leaves open is the ground, not the cell it will take the place of)
    light = mix(select(vec3f(0.), ground_lin(p.xy, h.screen), h.ground > 0.5), light, rgba.a);
  }
  if (h.grid != 0u && h.cell >= 4. && (l.x < 1. || l.y < 1.)) {
    let heavy = (l.x < 1. && (h.gx + c.x) % 10 == 0) || (l.y < 1. && (h.gy + c.y) % 10 == 0);
    light = mix(light, h.line, select(0.22, 0.45, heavy));
  }
  return out(light, 1.);
}
"#;

/// What the pattern is drawn with beside its cells: the universe's own buffers and measures at this frame.
pub struct Drawn<'a> {
  pub placed: &'a Placed,
  pub screen: [u32; 2],
  pub palette: &'a wgpu::Buffer,
  pub states: u32,
  /// the icons there are, where cells are drawn with them, and their buffer
  pub icons: Option<&'a IconUpload>,
  pub icon_pixels: &'a wgpu::Buffer,
  /// the lattice is drawn, in this colour (linear)
  pub grid: bool,
  pub line: [f32; 3],
  /// the universe's ground is on ([`super::gpu::ground_wgsl`]); else an empty cell is black
  pub ground: bool,
  /// the gain of a view with several cells to a pixel
  pub gain: f32,
  /// paper white's value, and whether the target takes sRGB values
  pub paper: f32,
  pub encoded: bool,
}

/// The pattern on the device.
pub struct HandPass {
  pipe: wgpu::RenderPipeline,
  layout: wgpu::BindGroupLayout,
  uniform: wgpu::Buffer,
  /// the cells sent last, and which pattern's they are
  cells: Option<(u64, wgpu::Buffer)>,
  group: Option<wgpu::BindGroup>,
}

impl HandPass {
  pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, ramp: super::gpu::Ramp) -> HandPass {
    let label = Some("the pattern in hand");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label, source: wgpu::ShaderSource::Wgsl(format!("{}{WGSL}", super::gpu::ground_wgsl(ramp)).into()) });
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
      binding,
      visibility,
      ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
      count: None,
    };
    let read = wgpu::BufferBindingType::Storage { read_only: true };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label,
      entries: &[
        entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
        entry(1, wgpu::ShaderStages::FRAGMENT, read),
        entry(2, wgpu::ShaderStages::FRAGMENT, read),
        entry(3, wgpu::ShaderStages::FRAGMENT, read),
      ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label,
      layout: Some(&pl),
      vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
      primitive: wgpu::PrimitiveState::default(),
      depth_stencil: None,
      multisample: Default::default(),
      fragment: Some(wgpu::FragmentState {
        module: &module,
        entry_point: Some("fs"),
        compilation_options: Default::default(),
        targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
      }),
      multiview_mask: None,
      cache: None,
    });
    let uniform = device.create_buffer(&wgpu::BufferDescriptor { label, size: 80, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    HandPass { pipe, layout, uniform, cells: None, group: None }
  }

  /// This frame's pattern: its cells sent where it is another, and where it lies.
  pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, hand: Option<&InHand>, d: &Drawn<'_>) {
    self.group = None;
    let Some(h) = hand else {
      self.cells = None;
      return;
    };
    let label = Some("the pattern in hand");
    if self.cells.as_ref().is_none_or(|c| c.0 != h.id) {
      let size = (h.grid.cells.len() as u64).div_ceil(4).max(1) * 4;
      let buf = device.create_buffer(&wgpu::BufferDescriptor { label, size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: true });
      buf.slice(..).get_mapped_range_mut().expect("mapped as it was made").slice(..h.grid.cells.len()).copy_from_slice(&h.grid.cells);
      buf.unmap();
      self.cells = Some((h.id, buf));
    }
    let Some((_, cells)) = &self.cells else { return };
    let (x, y, cell) = origin(d.placed, h.at.0, h.at.1);
    let icons = d.icons.filter(|_| cell >= 16.0);
    let phase = |v: i64| v.rem_euclid(10) as i32;
    let words: [u32; 20] = [
      (x as f32).to_bits(),
      (y as f32).to_bits(),
      (cell as f32).to_bits(),
      if cell < 1.0 { d.gain } else { 1.0 }.to_bits(),
      h.grid.w as u32,
      h.grid.h as u32,
      icons.map_or(0, |i| i.size),
      d.states,
      phase(h.at.0) as u32,
      phase(h.at.1) as u32,
      d.grid as u32,
      icons.is_some_and(|i| i.multicolour) as u32,
      (d.screen[0] as f32).to_bits(),
      (d.screen[1] as f32).to_bits(),
      d.paper.to_bits(),
      if d.encoded { 1.0f32 } else { 0.0 }.to_bits(),
      d.line[0].to_bits(),
      d.line[1].to_bits(),
      d.line[2].to_bits(),
      f32::from(u8::from(d.ground)).to_bits(),
    ];
    queue.write_buffer(&self.uniform, 0, &words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>());
    // (the palette's and the icons' buffers are made anew as they grow)
    let entries: Vec<_> =
      (0..).zip([&self.uniform, cells, d.palette, d.icon_pixels]).map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }).collect();
    self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor { label, layout: &self.layout, entries: &entries }));
  }

  /// The pattern into `pass`, whose viewport is the whole target.
  pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
    if let Some(group) = &self.group {
      pass.set_pipeline(&self.pipe);
      pass.set_bind_group(0, group, &[]);
      pass.draw(0..6, 0..1);
    }
  }
}
