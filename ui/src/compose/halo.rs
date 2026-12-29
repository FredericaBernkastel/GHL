//! The chrome's halo (ui/spec.html, Light; the kit's `.k-glow`): a soft light of the holo blue
//! around everything the chrome draws, its line work, plates, words and numbers, as the main
//! window's drawing has it. The drawing holds its chrome in one group under
//! `drop-shadow(0 0 4px)` of the holo blue at 70 %: the group's coverage spread by a Gaussian of
//! a deviation of four pixels (measured on the drawing's own pictures, the chrome alone over black
//! and over white: a Gaussian of four, not a blur radius of four, nothing beyond the window), in
//! the holo blue at 70 % of it, laid under the group and over the universe, and composited on
//! sRGB-encoded values, as a browser composites.
//!
//! egui's meshes are drawn a second time into a mask, with the universe and the plates' backdrops
//! left out (`gpu::chrome_halo`), so that the mask holds the chrome's coverage alone, the slots'
//! numbers, the visuals, the lamps, the rulers and the cursor among it; the mask is spread across
//! and down, where the chrome is and as far round it as the halo reaches ([`super::cover`]): beyond,
//! it is nothing. The halo is then drawn under the chrome twice: by the universe's callback, after the
//! cells and the overlays and before the rulers, and by each plate's backdrop, over the universe
//! blurred under its polygon, so that it shows through a plate's fill as it does in the drawing.
//! egui's own pass covers it with the chrome. Off in the settings, none of it runs. A window opened
//! over the chrome (the settings, the Rules window) stands apart from the group, as its drawing does:
//! it is in no mask, and no halo shows through its plate (`gpu::apart`).
//!
//! Its colour is written for the target. On a target that keeps sRGB values (the tests' pictures)
//! the holo blue times its share is laid under the chrome, premultiplied, and egui's shapes
//! composite over it on those values, as the drawing's do. The window's scene is in linear light,
//! where the chrome's fills, drawn over the halo, would let through more of it than the drawing's
//! (a disc of 80 % shows the halo through it half again as bright, and more): there the mask's
//! colour and coverage at each pixel are the chrome that will lie over it, and the halo is written
//! as what makes that chrome, composited over it in linear light, show the drawing's colour, the
//! chrome over the halo on sRGB values. Exact over the universe's ground (the kit's ramp of navy, or
//! black), whose colour at each pixel the halo knows, and under a plate, where what lies under it
//! (the universe blurred) is known; over the universe's cells, near it.

/// The share of the holo blue the halo is drawn at, where the chrome covers a pixel whole.
pub const STRENGTH: f32 = 0.7;
/// The halo's softness: the Gaussian's deviation in points (in `drop-shadow()` the length is the
/// deviation itself, not a blur radius as in `box-shadow`: measured, the drawing's halo is a
/// Gaussian of a deviation of 4.0 pixels at one pixel a point).
pub const SIGMA: f32 = 4.0;
/// How far the Gaussian is taken, in deviations each side.
const REACH: f32 = 3.0;
/// The most pixels it is taken to each side: its weights are the uniform's, a word each (a deviation of
/// four points reaches them past five pixels a point).
const WEIGHTS: usize = 64;

/// How far the halo reaches from the chrome, in pixels, at `ppp` pixels a point.
pub fn reach(ppp: f32) -> f32 {
  (SIGMA * ppp * REACH).ceil().min((WEIGHTS - 1) as f32)
}

/// A float plate as it comes to on the screen over the universe's black, in sRGB values: its fill, and through it the halo of the
/// plate's own cover, where the halo is `on`.
pub fn plate_shown(on: bool) -> [f32; 3] {
  let [r, g, b, a] = super::kit::plate_fill().to_array().map(|c| c as f32 / 255.0);
  let tint = super::theme::Ink::holo().to_array().map(|c| c as f32 / 255.0);
  let through = if on { (1.0 - a) * a * STRENGTH } else { 0.0 };
  [r + tint[0] * through, g + tint[1] * through, b + tint[2] * through]
}

const HALO_WGSL: &str = r#"
struct S { size: vec2f, paper: f32, encode: f32 };
// `fill`: a float plate's, in linear light as egui draws it, premultiplied; `w`: the Gaussian's weights,
// from the middle out, the whole of them (both sides) 1 in sum
struct H { strength: f32, reach: f32, ground: f32, pad: f32, tint: vec4f, fill: vec4f, w: array<vec4f, 16> };
@group(0) @binding(0) var<uniform> screen: S;
@group(0) @binding(1) var<uniform> h: H;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var mask: texture_2d<f32>;
// a plate's backdrop: the universe blurred (the backdrop's own group)
@group(1) @binding(1) var bsrc: texture_2d<f32>;
@group(1) @binding(2) var bsamp: sampler;

// a rectangle of the target that holds chrome or its halo, in pixels: left, top, right, bottom
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) r: vec4u) -> @builtin(position) vec4f {
  let c = array<vec2f, 6>(vec2f(0., 0.), vec2f(1., 0.), vec2f(0., 1.), vec2f(1., 0.), vec2f(1., 1.), vec2f(0., 1.))[i];
  let p = mix(vec2f(r.xy), vec2f(r.zw), c);
  return vec4f(p.x / screen.size.x * 2. - 1., 1. - p.y / screen.size.y * 2., 0., 1.);
}

// a plate's polygon, in pixels, and its opacity, as its backdrop is drawn
struct P { @builtin(position) pos: vec4f, @location(0) a: f32 };
@vertex fn pvs(@location(0) p: vec3f) -> P {
  return P(vec4f(p.x / screen.size.x * 2. - 1., 1. - p.y / screen.size.y * 2., 0., 1.), p.z);
}

// the coverage at `q`, nothing outside the target; `chan` 3 reads the mask's alpha, 0 a spread's
// first channel
fn cover_at(q: vec2i, chan: i32) -> f32 {
  if (any(q < vec2i(0)) || any(q >= vec2i(textureDimensions(src)))) { return 0.0; }
  let t = textureLoad(src, q, 0);
  return select(t.r, t.a, chan == 3);
}

// the coverage at `pos` spread along `d` by the Gaussian's weights
fn spread(pos: vec2f, d: vec2i, chan: i32) -> f32 {
  let p = vec2i(floor(pos));
  var sum = cover_at(p, chan) * h.w[0].x;
  for (var k = 1; k <= i32(h.reach); k++) {
    sum += (cover_at(p - d * k, chan) + cover_at(p + d * k, chan)) * h.w[k / 4][k % 4];
  }
  return sum;
}

@fragment fn across(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(spread(pos.xy, vec2i(1, 0), 3), 0., 0., 1.);
}
@fragment fn down_the(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  return vec4f(spread(pos.xy, vec2i(0, 1), 0), 0., 0., 1.);
}

fn lin1(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn lin3(c: vec3f) -> vec3f { return vec3f(lin1(c.r), lin1(c.g), lin1(c.b)); }
fn enc1(l: f32) -> f32 { return select(1.055 * pow(l, 1. / 2.4) - 0.055, l * 12.92, l <= 0.0031308); }
fn enc3(l: vec3f) -> vec3f { let m = max(l, vec3f(0.)); return vec3f(enc1(m.r), enc1(m.g), enc1(m.b)); }

// the halo's share at p: the spread coverage at h.strength
fn share(p: vec2i) -> f32 { return clamp(textureLoad(src, p, 0).r, 0., 1.) * h.strength; }

// on a target in linear light: what to lay under the chrome at p (in linear light, paper white 1)
// so that the chrome, drawn over it in linear light, shows `under` (sRGB, premultiplied) through
// itself as the drawing composites it, on sRGB values; the chrome is the mask's colour and cover
fn through(p: vec2i, under: vec3f) -> vec3f {
  let m = textureLoad(mask, p, 0);
  return beneath(vec4f(max(m.rgb / screen.paper, vec3f(0.)), m.a), under);
}
// the same under a chrome of one colour and cover, `c`
fn beneath(c: vec4f, under: vec3f) -> vec3f {
  let t = 1. - c.a;
  if (t < 1. / 512.) { return lin3(under); }
  return max((lin3(enc3(c.rgb) + t * under) - c.rgb) / t, vec3f(0.));
}

// the halo over the universe and under the chrome: the holo blue at its share, premultiplied. In
// linear light it lies over the ground (where the ground is on) as the drawing composites the two,
// on sRGB values: what it lets through of the ground is taken off what it lays down
@fragment fn draw(@builtin(position) pos: vec4f) -> @location(0) vec4f {
  let p = vec2i(floor(pos.xy));
  let a = share(p);
  let c = h.tint.rgb * a;
  if (screen.encode > 0.5) { return vec4f(c, a); }
  if (h.ground < 0.5) { return vec4f(through(p, c) * screen.paper, a); }
  let g = ground_srgb(pos.xy, screen.size);
  let x = through(p, c + g * (1. - a)) - lin3(g) * (1. - a);
  return vec4f(max(x, vec3f(0.)) * screen.paper, a);
}

// under a plate's fill: the universe blurred, and the halo over it, at the plate's opacity over
// what is there without it (the universe as it is, and the halo)
@fragment fn plate(i: P) -> @location(0) vec4f {
  let b = textureSample(bsrc, bsamp, i.pos.xy / screen.size).rgb;
  let p = vec2i(floor(i.pos.xy));
  let a = share(p);
  if (screen.encode > 0.5) { return vec4f((h.tint.rgb * a + b * (1. - a)) * i.a, i.a); }
  let under = h.tint.rgb * a + enc3(b / screen.paper) * (1. - a);
  return vec4f(through(p, under) * screen.paper * i.a, i.a);
}

// and under the fill of a window that stands apart, which is in no mask: the universe blurred alone
@fragment fn plate_apart(i: P) -> @location(0) vec4f {
  let b = textureSample(bsrc, bsamp, i.pos.xy / screen.size).rgb;
  if (screen.encode > 0.5) { return vec4f(b * i.a, i.a); }
  return vec4f(beneath(h.fill, enc3(b / screen.paper)) * screen.paper * i.a, i.a);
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
  /// over the universe (its callback), under a plate's fill (its backdrop), and that of a window's
  /// that stands apart (`gpu::apart`), which has the backdrop alone
  draw: wgpu::RenderPipeline,
  plate: wgpu::RenderPipeline,
  plate_apart: wgpu::RenderPipeline,
  targets: Option<Targets>,
  /// the rectangles it is spread and drawn in, and how many ([`Halo::keep_to`])
  rects: Option<wgpu::Buffer>,
  rects_n: u32,
  /// drawn at all (the settings' Light page)
  pub on: bool,
  /// the universe's ground is on: the halo lies over it as the drawing composites the two
  pub ground: bool,
  /// egui's meshes are being drawn into the mask: the universe and the backdrops keep out of it
  pub masking: bool,
  /// the spread coverage is made, and is drawn
  pub drawn: bool,
  /// what the mask and its spread were last made of ([`Made`]), and how long they are drawn
  /// again before they are made anew though egui's build is the same (seconds)
  pub made: Option<Made>,
  pub every: f64,
  /// a frame was drawn since with it as it was: what that frame showed anew it may not lie round
  pub behind: bool,
  /// when the last frame was drawn
  pub frame_at: f64,
}

/// What the halo's mask was made of: egui's build, the target's size and the pixels a point, and
/// the time it was made at (seconds of the frames' clock).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Made {
  pub build: u64,
  pub size: [u32; 2],
  pub ppp: f32,
  pub at: f64,
}

impl Made {
  /// Of the same build, size and scale.
  pub fn same(&self, o: &Made) -> bool {
    (self.build, self.size, self.ppp) == (o.build, o.size, o.ppp)
  }
}

/// How often the halo is made again where egui's build is the same: a frame of a display at
/// 120 Hz. The frames drawn between draw it as it was, its glow round a slot's number or a visual's
/// marks at most that much behind them, and as much again where the frame it would be made in has a
/// visual to draw anew and the next is close behind; a new build or a new size, it is made again at once.
pub const EVERY: f64 = 1.0 / 120.0;

/// The spread's own format: one channel of half floats.
const SPREAD: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

impl Halo {
  /// The halo for targets of `format`, the screen's uniform at binding 0 being the slots' own, and
  /// the plates' backdrops bound by `backdrop`.
  pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, backdrop: &wgpu::BindGroupLayout, ramp: super::gpu::Ramp) -> Halo {
    let fs = wgpu::ShaderStages::FRAGMENT;
    let uniform_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
      binding,
      visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
      ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
      count: None,
    };
    let texture_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
      binding,
      visibility: fs,
      ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
      count: None,
    };
    let layout =
      device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("halo"), entries: &[uniform_entry(0), uniform_entry(1), texture_entry(2), texture_entry(3)] });
    let uniform =
      device.create_buffer(&wgpu::BufferDescriptor { label: Some("halo"), size: 48 + 4 * WEIGHTS as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let src = format!("{}\n{HALO_WGSL}", super::gpu::ground_wgsl(ramp));
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("halo"), source: wgpu::ShaderSource::Wgsl(src.into()) });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("halo"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
    let pl_plate =
      device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("halo under a plate"), bind_group_layouts: &[Some(&layout), Some(backdrop)], immediate_size: 0 });
    let poly = [Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3] })];
    let rect = [Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Uint32x4] })];
    let pipe =
      |layout: &wgpu::PipelineLayout, vs: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], entry: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
          label: Some("halo"),
          layout: Some(layout),
          vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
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
    let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
    Halo {
      format,
      across: pipe(&pl, "vs", &rect, "across", SPREAD, None),
      down_the: pipe(&pl, "vs", &rect, "down_the", SPREAD, None),
      draw: pipe(&pl, "vs", &rect, "draw", format, over),
      plate: pipe(&pl_plate, "pvs", &poly, "plate", format, over),
      plate_apart: pipe(&pl_plate, "pvs", &poly, "plate_apart", format, over),
      layout,
      uniform,
      targets: None,
      rects: None,
      rects_n: 0,
      on: true,
      ground: true,
      masking: false,
      drawn: false,
      made: None,
      every: EVERY,
      behind: false,
      frame_at: f64::NEG_INFINITY,
    }
  }

  /// Whether a frame is owed for it at `now` (seconds of the frames' clock), whether or not anything else changes: it lies round what was
  /// there a frame or more ago, and is old enough to be made again. (So the window never rests with the glow of what stood there before
  /// about the last thing that changed, whatever else is drawn after it.)
  pub fn owed(&self, now: f64) -> bool {
    self.on && self.behind && self.made.is_none_or(|m| now - m.at >= self.every)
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
      // (the mask at 3 in each: the chrome's colour and cover, read where the halo is drawn)
      let group = |v: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
          label: Some("halo"),
          layout: &self.layout,
          entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(v) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&mask) },
          ],
        })
      };
      let (g_mask, g_across, g_down) = (group(&mask), group(&across), group(&down));
      self.targets = Some(Targets { size, mask, across, down, g_mask, g_across, g_down });
    }
    let c = super::theme::Ink::holo();
    let (sigma, reach) = (SIGMA * ppp, reach(ppp));
    let w: Vec<f32> = (0..WEIGHTS).map(|k| k as f32).map(|k| if k <= reach { (-(k * k) / (2.0 * sigma * sigma)).exp() } else { 0.0 }).collect();
    let total = w[0] + 2.0 * w[1..].iter().sum::<f32>();
    let mut u = vec![STRENGTH, reach, self.ground as u32 as f32, 0.0, c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0];
    let f = super::kit::plate_fill();
    u.extend([f.r(), f.g(), f.b()].map(|v| super::theme::to_linear(v as f32 / 255.0)));
    u.push(f.a() as f32 / 255.0);
    u.extend(w.iter().map(|w| w / total));
    queue.write_buffer(&self.uniform, 0, &u.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    self.targets.as_ref().expect("made").mask.clone()
  }

  /// The rectangles the mask is spread and the halo drawn in until they are given again: they hold
  /// every pixel within the halo's reach of what is in the mask, and none of them twice, for the halo
  /// is laid over what is there.
  pub fn keep_to(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, rects: &[[u32; 4]]) {
    let b: Vec<u8> = rects.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    self.rects_n = rects.len() as u32;
    if self.rects.as_ref().is_none_or(|r| r.size() < b.len() as u64) {
      self.rects = Some(device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("where the halo is"),
        size: (b.len() as u64).next_power_of_two().max(1024),
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
      }));
    }
    if let Some(r) = self.rects.as_ref().filter(|_| !b.is_empty()) {
      queue.write_buffer(r, 0, &b);
    }
  }

  /// The mask spread across and down, into `enc` after egui's meshes were drawn into it.
  pub fn spread(&mut self, enc: &mut wgpu::CommandEncoder, timing: Option<&wgpu::QuerySet>) {
    let (Some(t), Some(r)) = (&self.targets, &self.rects) else { return };
    pass(enc, &t.across, &self.across, &t.g_mask, (r, self.rects_n), "the halo across", None);
    pass(enc, &t.down, &self.down_the, &t.g_across, (r, self.rects_n), "the halo down", timing.map(|q| (q, 9)));
    self.drawn = true;
  }

  /// The spread coverage to draw from: none where the halo is off or was not spread this frame.
  fn ready(&self) -> Option<&Targets> {
    self.targets.as_ref().filter(|_| self.on && self.drawn)
  }

  /// The halo into `pass`, over the universe and under the chrome.
  pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
    let (Some(t), Some(r)) = (self.ready(), &self.rects) else { return };
    pass.set_pipeline(&self.draw);
    pass.set_bind_group(0, &t.g_down, &[]);
    pass.set_vertex_buffer(0, r.slice(..));
    pass.draw(0..6, 0..self.rects_n);
  }

  /// Under a plate's fill, over the triangles `range` of `poly` (its polygon, in pixels, with its
  /// opacity): the
  /// universe blurred, read through `backdrop` (the backdrop's own group), and the halo over it, but
  /// for the plate of a window that stands `apart`, in place of the backdrop alone. Not drawn, false:
  /// the backdrop draws itself.
  pub fn draw_plate(&self, pass: &mut wgpu::RenderPass<'_>, poly: &wgpu::Buffer, range: std::ops::Range<u32>, backdrop: &wgpu::BindGroup, apart: bool) -> bool {
    let Some(t) = self.ready() else { return false };
    pass.set_pipeline(if apart { &self.plate_apart } else { &self.plate });
    pass.set_bind_group(0, &t.g_down, &[]);
    pass.set_bind_group(1, backdrop, &[]);
    pass.set_vertex_buffer(0, poly.slice(..));
    pass.draw(range, 0..1);
    true
  }
}

/// A pass of `pipe` reading `group` into the rectangles `rects` of `target`, which is nothing elsewhere.
fn pass(
  enc: &mut wgpu::CommandEncoder,
  target: &wgpu::TextureView,
  pipe: &wgpu::RenderPipeline,
  group: &wgpu::BindGroup,
  (rects, n): (&wgpu::Buffer, u32),
  label: &str,
  end: Option<(&wgpu::QuerySet, u32)>,
) {
  let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
    label: Some(label),
    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
      view: target,
      depth_slice: None,
      resolve_target: None,
      ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
    })],
    depth_stencil_attachment: None,
    timestamp_writes: end.map(|(q, i)| wgpu::RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: None, end_of_pass_write_index: Some(i) }),
    occlusion_query_set: None,
    multiview_mask: None,
  });
  p.set_pipeline(pipe);
  p.set_bind_group(0, group, &[]);
  p.set_vertex_buffer(0, rects.slice(..));
  p.draw(0..6, 0..n);
}
