//! The cells for which the gate picked gives a one, marked over the viewport (`visrule.gate`,
//! `vis.cross`): the gate's word for every word of the cells in view, as the visuals' data have them, a
//! bit a cell on the device, and one pass over the cells. A cell marked is tinted, never
//! hidden; from six pixels a cell the cells marked beside one another have one line round them, inside
//! them, and are tinted less; smaller than a pixel, the cells a pixel covers are averaged.

use std::sync::Arc;

use crate::{app::view::Placed, vis::ViewData};

/// The strength of the marks' tint over a cell; where the cells are large enough for a line round
/// those marked, that of the tint within it, and of the line.
pub const FILL: f32 = 0.45;
pub const WITHIN: f32 = 0.3;
pub const LINE: f32 = 0.95;
/// The pixels a cell is drawn with from which there is a line.
pub const LINED: f32 = 6.0;
/// Of marks of another generation than the frame's: the last that were counted, on their way out.
pub const OLDER: f32 = 0.5;

/// The marks of a frame.
#[derive(Clone)]
pub struct GateMask {
  /// the data they are of ([`ViewData`])
  pub data: Arc<dyn std::any::Any + Send + Sync>,
  /// their strength: 1 where they are of the generation the frame shows, else [`OLDER`]
  pub strength: f32,
  /// whether the cells past those counted are marked: nothing lives there, and the gate is one on
  /// empty cells
  pub outside: bool,
}

impl GateMask {
  pub fn view(&self) -> Option<&ViewData> {
    self.data.downcast_ref::<ViewData>().filter(|d| d.w > 0 && d.h > 0 && d.ones.len() >= d.w / 32 * d.h)
  }
}

const WGSL: &str = r#"
struct G { origin: vec2f, cell: f32, fill: f32, size: vec2u, line: f32, lined: f32, color: vec4f, outside: vec4f };
@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var ones: texture_2d<u32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0., 1.);
}
fn one(c: vec2i) -> f32 {
  if (c.x < 0 || c.y < 0 || c.x >= i32(g.size.x) || c.y >= i32(g.size.y)) { return g.outside.x; }
  let w = textureLoad(ones, vec2i(c.x / 32, c.y), 0).r;
  return f32((w >> (u32(c.x) & 31u)) & 1u);
}
@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f {
  let at = (p.xy - g.origin) / g.cell;
  var a = 0.;
  if (g.cell >= 1.) {
    let c = vec2i(floor(at));
    a = one(c) * g.fill;
    if (g.lined > 0. && a > 0.) {
      // a pixel in from the cell's edge has the line where the cell beside it there is not marked (at
      // a corner, the one across it)
      let f = fract(at) * g.cell;
      let d = select(vec2i(0), vec2i(1), f >= vec2f(g.cell - 1.)) - select(vec2i(0), vec2i(1), f < vec2f(1.));
      if (one(c + vec2i(d.x, 0)) * one(c + vec2i(0, d.y)) * one(c + d) < 1.) { a = g.line; }
    }
  } else {
    let n = clamp(i32(ceil(1. / g.cell)), 1, 8);
    for (var y = 0; y < n; y++) {
      for (var x = 0; x < n; x++) {
        a += one(vec2i(floor(at + ((vec2f(f32(x), f32(y)) + 0.5) / f32(n) - 0.5) / g.cell)));
      }
    }
    a = a / f32(n * n) * g.line;
  }
  if (a <= 0.) { discard; }
  return vec4f(g.color.rgb * a, a);
}
"#;

/// The marks on the device.
pub struct GatePass {
  pipe: wgpu::RenderPipeline,
  layout: wgpu::BindGroupLayout,
  uniform: wgpu::Buffer,
  /// the data drawn last, and their bits
  held: Option<(Arc<dyn std::any::Any + Send + Sync>, wgpu::BindGroup)>,
  on: bool,
}

impl GatePass {
  pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> GatePass {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("the gate's cells"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("the gate's cells"),
      entries: &[
        wgpu::BindGroupLayoutEntry {
          binding: 0,
          visibility: wgpu::ShaderStages::FRAGMENT,
          ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
          count: None,
        },
        wgpu::BindGroupLayoutEntry {
          binding: 1,
          visibility: wgpu::ShaderStages::FRAGMENT,
          ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
          count: None,
        },
      ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("the gate's cells"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
      label: Some("the gate's cells"),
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
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("the gate's cells"),
      size: 64,
      usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
      mapped_at_creation: false,
    });
    GatePass { pipe, layout, uniform, held: None, on: false }
  }

  /// This frame's marks: their bits sent where they are new, and where they lie on the target.
  /// `color`: as the target takes it (linear and at paper white's light, or sRGB).
  pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mask: Option<&GateMask>, placed: &Placed, color: [f32; 3]) {
    let Some((m, d)) = mask.and_then(|m| Some((m, m.view()?))) else {
      (self.on, self.held) = (false, None);
      return;
    };
    let most = device.limits().max_texture_dimension_2d as usize;
    let (tw, th) = ((d.w / 32).min(most), d.h.min(most));
    if self.held.as_ref().is_none_or(|h| !Arc::ptr_eq(&h.0, &m.data)) {
      let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the gate's cells"),
        size: wgpu::Extent3d { width: tw as u32, height: th as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
      });
      let words: Vec<u8> = d.ones[..d.w / 32 * d.h].iter().flat_map(|w| w.to_le_bytes()).collect();
      queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &words,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((d.w / 8) as u32), rows_per_image: Some(d.h as u32) },
        wgpu::Extent3d { width: tw as u32, height: th as u32, depth_or_array_layers: 1 },
      );
      let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("the gate's cells"),
        layout: &self.layout,
        entries: &[
          wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
          wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())) },
        ],
      });
      self.held = Some((m.data.clone(), group));
    }
    let (x, y, cell) = origin(placed, d.x, d.y);
    let lined = cell as f32 >= LINED;
    let mut u = Vec::with_capacity(64);
    for f in [x as f32, y as f32, cell as f32, if lined { WITHIN } else { FILL } * m.strength] {
      u.extend_from_slice(&f.to_le_bytes());
    }
    u.extend_from_slice(&((tw * 32) as u32).to_le_bytes());
    u.extend_from_slice(&(th as u32).to_le_bytes());
    for f in [LINE * m.strength, lined as u32 as f32, color[0], color[1], color[2], 1.0, m.outside as u32 as f32, 0.0, 0.0, 0.0] {
      u.extend_from_slice(&f.to_le_bytes());
    }
    queue.write_buffer(&self.uniform, 0, &u);
    self.on = true;
  }

  /// The marks into `pass`, whose viewport is the whole target.
  pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
    if let (true, Some((_, group))) = (self.on, &self.held) {
      pass.set_pipeline(&self.pipe);
      pass.set_bind_group(0, group, &[]);
      pass.draw(0..3, 0..1);
    }
  }

  /// Whether marks are drawn (for tests).
  pub fn on(&self) -> bool {
    self.on
  }
}

/// Where cell `(x, y)`'s corner lies on the window, in device pixels, and how many of them a cell takes.
pub fn origin(p: &Placed, x: i64, y: i64) -> (f64, f64, f64) {
  let k = p.view.level.min(62);
  let s = (1u64 << k) as f64;
  let off = |c: i64, from: i64| (c as i128 - from as i128 * (1i128 << k)) as f64 / s;
  (p.px0 + off(x, p.view.x) * p.cell_px, p.py0 + off(y, p.view.y) * p.cell_px, p.cell_px / s)
}
