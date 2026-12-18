//! The chrome's halo (ui/spec.html, Light; the kit's `.k-glow`): a soft light of the holo blue
//! around everything the chrome draws, its line work, plates, words and numbers, as the main
//! window's drawing has it: `drop-shadow(0 0 4px)` of the holo blue at 70 % over the chrome's
//! layer, so a Gaussian of a deviation of four points under the chrome's own coverage, over the
//! universe and never on a cell.
//!
//! egui's meshes are drawn a second time into a mask, with the universe and the plates' backdrops
//! left out (`gpu::chrome_halo`), so that the mask holds the chrome's coverage alone, the slots'
//! numbers, the visuals, the lamps, the rulers and the cursor among it; the mask is spread across
//! and down, and the universe's callback paints the halo after the cells and the overlays and
//! before the rulers, which egui's own pass then covers with the chrome. Off in the settings, none
//! of it runs.

/// The share of the holo blue the halo is drawn at, where the chrome covers a pixel whole.
pub const STRENGTH: f32 = 0.7;
/// The halo's softness: the Gaussian's deviation in points (in `drop-shadow()` the length is the
/// deviation itself, not a blur radius as in `box-shadow`).
pub const SIGMA: f32 = 4.0;

const HALO_WGSL: &str = r#"
struct S { size: vec2f, paper: f32, encode: f32 };
struct H { sigma: f32, strength: f32, pad: vec2f, tint: vec4f };
@group(0) @binding(0) var<uniform> screen: S;
@group(0) @binding(1) var<uniform> h: H;
@group(0) @binding(2) var src: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = array<vec2f, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.))[i];
  return vec4f(p, 0., 1.);
}

// the coverage at `pos` spread along `d`: a Gaussian of h.sigma pixels, nothing outside the target;
// `chan` 3 reads the mask's alpha, 0 a spread's first channel
fn spread(pos: vec2f, d: vec2i, chan: i32) -> f32 {
  let n = i32(ceil(h.sigma * 3.0));
  let size = vec2i(textureDimensions(src));
  let p = vec2i(floor(pos));
  var sum = 0.0;
  var total = 0.0;
  for (var k = -n; k <= n; k++) {
    let w = exp(-f32(k * k) / (2.0 * h.sigma * h.sigma));
    total += w;
    let q = p + d * k;
    if (all(q >= vec2i(0)) && all(q < size)) {
      let t = textureLoad(src, q, 0);
      sum += select(t.r, t.a, chan == 3) * w;
    }
  }
  return sum / total;
}

@fragment fn across(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(spread(pos.xy, vec2i(1, 0), 3), 0., 0., 1.);
}
@fragment fn down_the(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(spread(pos.xy, vec2i(0, 1), 0), 0., 0., 1.);
}

fn lin1(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
// the halo: the holo blue at its share of the spread coverage, premultiplied, as the slots' text
// is written to the target
@fragment fn draw(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let a = clamp(textureLoad(src, vec2i(floor(pos.xy)), 0).r, 0., 1.) * h.strength;
  let c = h.tint.rgb;
  if (screen.encode > 0.5) { return vec4f(c * a, a); }
  return vec4f(vec3f(lin1(c.r), lin1(c.g), lin1(c.b)) * a * screen.paper, a);
}
"#;

/// The halo's textures for a target of one size: the chrome's coverage (the target's format, as
/// egui draws it), and the coverage spread across, then down.
struct Targets {
  size: [u32; 2],
  mask: wgpu::TextureView,
  across: wgpu::TextureView,
  down: wgpu::TextureView,
  /// read from the mask, from the spread across, from the spread down
  g_mask: wgpu::BindGroup,
  g_across: wgpu::BindGroup,
  g_down: wgpu::BindGroup,
}

/// The halo's pipelines, its textures and its state this frame.
pub struct Halo {
  format: wgpu::TextureFormat,
  layout: wgpu::BindGroupLayout,
  uniform: wgpu::Buffer,
  across: wgpu::RenderPipeline,
  down_the: wgpu::RenderPipeline,
  draw: wgpu::RenderPipeline,
  targets: Option<Targets>,
  /// drawn at all (the settings' Light page)
  pub on: bool,
  /// egui's meshes are being drawn into the mask: the universe and the backdrops keep out of it
  pub masking: bool,
  /// the spread coverage is of this frame, and is drawn
  pub drawn: bool,
}

/// The spread's own format: one channel of half floats.
const SPREAD: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

impl Halo {
  /// The halo for targets of `format`, the screen's uniform at binding 0 being the slots' own.
  pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Halo {
    let fs = wgpu::ShaderStages::FRAGMENT;
    let uniform_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
      binding,
      visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
      ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
      count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
      label: Some("halo"),
      entries: &[
        uniform_entry(0),
        uniform_entry(1),
        wgpu::BindGroupLayoutEntry {
          binding: 2,
          visibility: fs,
          ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
          count: None,
        },
      ],
    });
    let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("halo"), size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("halo"), source: wgpu::ShaderSource::Wgsl(HALO_WGSL.into()) });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("halo"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let pipe = |entry: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
      device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("halo"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
          module: &module,
          entry_point: Some(entry),
          compilation_options: Default::default(),
          targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
      })
    };
    Halo {
      format,
      across: pipe("across", SPREAD, None),
      down_the: pipe("down_the", SPREAD, None),
      draw: pipe("draw", format, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
      layout,
      uniform,
      targets: None,
      on: true,
      masking: false,
      drawn: false,
    }
  }

  /// The textures for a target of `size` pixels (made again where it changed) and the halo's
  /// uniform for `ppp` pixels a point; the mask's view, for egui's meshes to be drawn into.
  pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2], ppp: f32, screen: &wgpu::Buffer) -> wgpu::TextureView {
    if self.targets.as_ref().is_none_or(|t| t.size != size) {
      let tex = |label: &str, format: wgpu::TextureFormat| {
        device
          .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
          })
          .create_view(&Default::default())
      };
      let (mask, across, down) = (tex("the chrome's coverage", self.format), tex("the halo across", SPREAD), tex("the halo", SPREAD));
      let group = |v: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
          label: Some("halo"),
          layout: &self.layout,
          entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(v) },
          ],
        })
      };
      let (g_mask, g_across, g_down) = (group(&mask), group(&across), group(&down));
      self.targets = Some(Targets { size, mask, across, down, g_mask, g_across, g_down });
    }
    let c = super::theme::Ink::holo();
    let u = [SIGMA * ppp, STRENGTH, 0.0, 0.0, c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0];
    queue.write_buffer(&self.uniform, 0, &u.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    self.targets.as_ref().expect("made").mask.clone()
  }

  /// The mask spread across and down, into `enc` after egui's meshes were drawn into it.
  pub fn spread(&mut self, enc: &mut wgpu::CommandEncoder) {
    let Some(t) = &self.targets else { return };
    pass(enc, &t.across, &self.across, &t.g_mask, "the halo across");
    pass(enc, &t.down, &self.down_the, &t.g_across, "the halo down");
    self.drawn = true;
  }

  /// The halo into `pass`, over the universe and under the chrome: nothing where it is off or
  /// was not spread this frame.
  pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
    let Some(t) = &self.targets else { return };
    if !self.on || !self.drawn {
      return;
    }
    pass.set_pipeline(&self.draw);
    pass.set_bind_group(0, &t.g_down, &[]);
    pass.draw(0..3, 0..1);
  }
}

/// A full-screen pass of `pipe` reading `group` into `target`.
fn pass(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, group: &wgpu::BindGroup, label: &str) {
  let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
    label: Some(label),
    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
      view: target,
      depth_slice: None,
      resolve_target: None,
      ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
    })],
    depth_stencil_attachment: None,
    timestamp_writes: None,
    occlusion_query_set: None,
    multiview_mask: None,
  });
  p.set_pipeline(pipe);
  p.set_bind_group(0, group, &[]);
  p.draw(0..3, 0..1);
}
