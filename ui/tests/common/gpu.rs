//! The universe drawn off screen and read back: the program's own cells' pipeline, into a target
//! of a format the test chooses (scRGB half floats, as an HDR swapchain has them, or 8-bit
//! sRGB), at times the test chooses.
#![allow(dead_code, reason = "each test file uses a part of these helpers")]

use std::sync::{Arc, OnceLock};

use egui::vec2;
use ghl_ui::{
  app::{self, App},
  compose::gpu::{BackdropCallback, CellsCallback, LampCallback, LitLamp, Live, Resources},
};

/// The instance every test's device is asked of: one for the program, made before the first device and never let go. The
/// driver is unloaded with the last instance there is, and where tests make and drop one each, side by side, that is
/// again and again: it fell over threads of its own that were still running.
pub fn instance() -> &'static wgpu::Instance {
  static ONE: OnceLock<wgpu::Instance> = OnceLock::new();
  ONE.get_or_init(|| pollster::block_on(egui_kittest::wgpu::default_wgpu_setup().new_instance()))
}

/// A device of a test's own with egui's renderer on it, as the harness makes one
/// (`egui_kittest::wgpu::create_render_state`), of the program's one [`instance`].
pub fn render_state(setup: egui_wgpu::WgpuSetup) -> egui_wgpu::RenderState {
  super::no_layers();
  let config = egui_wgpu::WgpuConfiguration { wgpu_setup: setup, ..Default::default() };
  pollster::block_on(egui_wgpu::RenderState::create(&config, instance(), None, egui_wgpu::RendererOptions::PREDICTABLE)).expect("a device for the test")
}

/// A device, the program's drawing on it, and a target to read back.
pub struct Offscreen {
  pub device: wgpu::Device,
  pub queue: wgpu::Queue,
  pub res: Resources,
  pub format: wgpu::TextureFormat,
  target: wgpu::Texture,
  pub size: [u32; 2],
  /// the device's adapter, for a `ghl::GpuContext` of the engines on the same device
  pub info: wgpu::AdapterInfo,
  /// egui's renderer of [`Offscreen::paint`], with drawing of its own in its resources
  painter: Option<egui_wgpu::Renderer>,
  /// the frames' clock the chrome's halo is made by, as the window's thread gives it (seconds);
  /// `None`, made at every paint
  pub halo_clock: Option<f64>,
  /// the gain is that of the frame drawn before, as the window's thread has it ([`Resources::densest`]), and not of the very frame drawn
  pub gain_after: bool,
}

/// A frame read back: linear values for a float target, 0 to 255 for an 8-bit one.
pub struct Picture {
  pub w: u32,
  pub h: u32,
  pub px: Vec<[f32; 4]>,
}

impl Picture {
  pub fn at(&self, x: u32, y: u32) -> [f32; 4] {
    self.px[(y * self.w + x) as usize]
  }
  /// The value at a pixel in nits, for a scRGB target (1.0 = 80 nits): the strongest primary.
  pub fn nits(&self, x: u32, y: u32) -> f32 {
    let c = self.at(x, y);
    c[0].max(c[1]).max(c[2]) * 80.0
  }
}

pub fn f16(b: u16) -> f32 {
  let (s, e, m) = (b >> 15, ((b >> 10) & 31) as i32, (b & 1023) as f32);
  let v = if e == 0 {
    m * 2f32.powi(-24)
  } else if e == 31 {
    f32::INFINITY
  } else {
    (1.0 + m / 1024.0) * 2f32.powi(e - 15)
  };
  if s == 1 {
    -v
  } else {
    v
  }
}

impl Offscreen {
  /// A target of the app's viewport size, in `format`.
  pub fn new(app: &App, format: wgpu::TextureFormat) -> Offscreen {
    let rs = render_state(egui_kittest::wgpu::default_wgpu_setup());
    rs.device.set_device_lost_callback(|r, m| eprintln!("the test's device was lost: {r:?}: {m}"));
    let (w, h) = app.window_px();
    let size = [w as u32, h as u32];
    let target = rs.device.create_texture(&wgpu::TextureDescriptor {
      label: Some("off screen"),
      size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format,
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
      view_formats: &[],
    });
    let res = Resources::new(&rs.device, format, 1.0);
    Offscreen { device: rs.device.clone(), queue: rs.queue.clone(), res, format, target, size, info: rs.adapter.get_info(), painter: None, halo_clock: None, gain_after: false }
  }

  /// Another drawing on the same device, of the same size and format: for what is drawn by both.
  pub fn on(o: &Offscreen) -> Offscreen {
    let (device, queue) = (o.device.clone(), o.queue.clone());
    let res = Resources::new(&device, o.format, 1.0);
    let target = device.create_texture(&wgpu::TextureDescriptor {
      label: Some("off screen"),
      size: wgpu::Extent3d { width: o.size[0], height: o.size[1], depth_or_array_layers: 1 },
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: o.format,
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
      view_formats: &[],
    });
    Offscreen { device, queue, res, format: o.format, target, size: o.size, info: o.info.clone(), painter: None, halo_clock: None, gain_after: o.gain_after }
  }

  /// With egui's white texel bound, which the overlays' marks and the rulers' are drawn from: without it a frame has its
  /// cells alone.
  pub fn with_marks(mut self) -> Offscreen {
    let mut r = egui_wgpu::Renderer::new(&self.device, self.format, egui_wgpu::RendererOptions::PREDICTABLE);
    let white = egui::epaint::ImageDelta::full(egui::ColorImage::filled([1, 1], egui::Color32::WHITE), egui::TextureOptions::NEAREST);
    r.update_texture(&self.device, &self.queue, egui::TextureId::default(), &white);
    self.res.bind_atlas(&self.device, &r);
    self
  }

  /// The app's newest frame drawn at the app's time, read back.
  pub fn render(&mut self, app: &mut App) -> Picture {
    let frame = app.session.frame();
    self.render_frame(app, frame)
  }

  /// A frame uploaded and its passes recorded, as the window's thread does before it has a texture to draw into.
  fn begun(&mut self, app: &mut App, frame: Arc<ghl::live::Frame>) -> wgpu::CommandEncoder {
    let before = self.gain_after.then_some(self.res.densest);
    let live = live(app, frame, before);
    self.res.upload(&self.device, &self.queue, &live, self.size, 1.0);
    self.res.overlays(&self.device, &self.queue, &live, self.size, 1.0, &|| 0.0);
    self.res.visuals(&self.device, &self.queue, &live, 1.0, app.now, &|| 0.0);
    let mut enc = self.device.create_command_encoder(&Default::default());
    self.res.encode(&mut enc);
    enc
  }

  /// A frame given up there: the window gave no texture, and nothing of what was recorded goes to the device.
  pub fn give_up(&mut self, app: &mut App, frame: Arc<ghl::live::Frame>) {
    drop(self.begun(app, frame));
  }

  /// A frame of the app's session drawn at the app's time, read back.
  pub fn render_frame(&mut self, app: &mut App, frame: Arc<ghl::live::Frame>) -> Picture {
    let mut enc = self.begun(app, frame);
    let view = self.target.create_view(&Default::default());
    {
      let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("off screen"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
          view: &view,
          depth_slice: None,
          resolve_target: None,
          ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
      });
      self.res.draw(&mut pass, self.size);
    }
    let pic = self.read_back(enc);
    self.res.after_submit();
    pic
  }

  /// The app's newest frame drawn as the window's frame thread draws it: egui's callbacks (the
  /// universe under everything, and the plate of a panel over `plate`, in pixels) prepared only
  /// where `build` says egui built its meshes anew, and painted at every frame, after the frame's
  /// own work. The drawing is a second one, of its own, kept between calls.
  pub fn paint(&mut self, app: &mut App, plate: egui::Rect, build: bool) -> Picture {
    let full = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(self.size[0] as f32, self.size[1] as f32));
    let poly = vec![plate.left_top(), plate.right_top(), plate.right_bottom(), plate.left_bottom()];
    let prims = vec![
      egui::ClippedPrimitive { clip_rect: full, primitive: egui::epaint::Primitive::Callback(egui_wgpu::Callback::new_paint_callback(full, CellsCallback)) },
      egui::ClippedPrimitive { clip_rect: full, primitive: egui::epaint::Primitive::Callback(egui_wgpu::Callback::new_paint_callback(plate, BackdropCallback { poly, alpha: 1.0, apart: false })) },
    ];
    self.paint_prims(app, prims, build, Vec::new(), false)
  }

  /// The universe painted with lamps that are on over it, as the chrome hands them to the drawing:
  /// each one's callback where it lies (one point a pixel).
  pub fn paint_lamps(&mut self, app: &mut App, lamps: Vec<LitLamp>) -> Picture {
    let full = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(self.size[0] as f32, self.size[1] as f32));
    let mut prims = vec![egui::ClippedPrimitive { clip_rect: full, primitive: egui::epaint::Primitive::Callback(egui_wgpu::Callback::new_paint_callback(full, CellsCallback)) }];
    for (i, l) in lamps.iter().enumerate() {
      let r = l.bar.map_or(l.icon, |b| l.icon.union(b)).expand(1.0);
      prims.push(egui::ClippedPrimitive { clip_rect: r, primitive: egui::epaint::Primitive::Callback(egui_wgpu::Callback::new_paint_callback(r, LampCallback { i })) });
    }
    self.paint_prims(app, prims, true, lamps, false)
  }

  /// The universe with `shapes` of egui's over it (meshes, and callbacks such as a plate's
  /// backdrop; one point a pixel), the chrome's halo made from them first, as the window's thread
  /// makes it (`gpu::chrome_halo`).
  pub fn paint_chrome(&mut self, app: &mut App, shapes: Vec<egui::ClippedPrimitive>) -> Picture {
    let full = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(self.size[0] as f32, self.size[1] as f32));
    let mut prims = vec![egui::ClippedPrimitive { clip_rect: full, primitive: egui::epaint::Primitive::Callback(egui_wgpu::Callback::new_paint_callback(full, CellsCallback)) }];
    prims.extend(shapes);
    self.paint_prims(app, prims, true, Vec::new(), true)
  }

  fn paint_prims(&mut self, app: &mut App, mut prims: Vec<egui::ClippedPrimitive>, build: bool, lamps: Vec<LitLamp>, halo: bool) -> Picture {
    let live = live(app, app.session.frame(), None);
    let (device, queue, format, size) = (self.device.clone(), self.queue.clone(), self.format, self.size);
    let r = self.painter.get_or_insert_with(|| {
      let mut r = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::PREDICTABLE);
      r.callback_resources.insert(Resources::new(&device, format, 1.0));
      // egui's texture of white for its meshes' plain colours (the font atlas, in the program)
      r.update_texture(
        &device,
        &queue,
        egui::TextureId::default(),
        &egui::epaint::ImageDelta::full(egui::ColorImage::filled([1, 1], egui::Color32::WHITE), egui::TextureOptions::NEAREST),
      );
      r
    });
    if let Some(res) = r.callback_resources.get_mut::<Resources>() {
      res.lamps = lamps;
    }
    // egui's white at paper white, as the window sets it each frame
    if format == wgpu::TextureFormat::Rgba16Float {
      r.set_paper_white(live.light.levels.paper_value());
    }
    let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: 1.0 };
    let mut enc = device.create_command_encoder(&Default::default());
    // as the frame's thread: egui's new build first, then the frame's upload and its passes
    let mut cmds = Vec::new();
    if build {
      cmds = r.update_buffers(&device, &queue, &mut enc, &prims, &sd);
    }
    {
      let res = r.callback_resources.get_mut::<Resources>().expect("the painter's drawing");
      res.upload(&device, &queue, &live, size, 1.0);
      res.overlays(&device, &queue, &live, size, 1.0, &|| 0.0);
      res.visuals(&device, &queue, &live, 1.0, app.now, &|| 0.0);
      res.frame_passes(&device, &mut enc, size);
    }
    if halo {
      ghl_ui::compose::gpu::chrome_halo(r, &device, &queue, &mut enc, &mut prims, &sd, self.halo_clock);
    }
    let view = self.target.create_view(&Default::default());
    {
      let mut pass = enc
        .begin_render_pass(&wgpu::RenderPassDescriptor {
          label: Some("off screen, painted"),
          color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
          })],
          ..Default::default()
        })
        .forget_lifetime();
      r.render(&mut pass, &prims, &sd);
    }
    queue.submit(cmds);
    let pic = self.read_back(enc);
    if let Some(res) = self.painter.as_mut().and_then(|r| r.callback_resources.get_mut::<Resources>()) {
      res.after_submit();
    }
    pic
  }

  /// The drawing of [`Offscreen::paint`] and the calls like it, once one was made.
  pub fn painted(&mut self) -> Option<&mut Resources> {
    self.painter.as_mut().and_then(|r| r.callback_resources.get_mut::<Resources>())
  }

  /// The target read back after the work in `enc`.
  fn read_back(&mut self, mut enc: wgpu::CommandEncoder) -> Picture {
    let px = self.format.block_copy_size(None).expect("a plain format");
    let row = (self.size[0] * px).div_ceil(256) * 256;
    let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("read back"),
      size: (row * self.size[1]) as u64,
      usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
      mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
      wgpu::TexelCopyTextureInfo { texture: &self.target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
      wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(self.size[1]) } },
      wgpu::Extent3d { width: self.size[0], height: self.size[1], depth_or_array_layers: 1 },
    );
    self.queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    let data = buf.slice(..).get_mapped_range().expect("the read back maps");
    let float = self.format == wgpu::TextureFormat::Rgba16Float;
    let mut out = Vec::with_capacity((self.size[0] * self.size[1]) as usize);
    for y in 0..self.size[1] {
      for x in 0..self.size[0] {
        let o = (y * row + x * px) as usize;
        if float {
          let c = |k: usize| f16(u16::from_le_bytes([data[o + 2 * k], data[o + 2 * k + 1]]));
          out.push([c(0), c(1), c(2), c(3)]);
        } else {
          out.push([data[o] as f32, data[o + 1] as f32, data[o + 2] as f32, data[o + 3] as f32]);
        }
      }
    }
    drop(data);
    buf.unmap();
    Picture { w: self.size[0], h: self.size[1], px: out }
  }
}

/// What the frame's thread hands the drawing for `frame` of `app`, at the app's time; `before`, the densest block of the frame drawn before,
/// for the gain (none: this frame's own).
fn live(app: &mut App, frame: Arc<ghl::live::Frame>, before: Option<Option<f64>>) -> Live {
  let st = app.session.status();
  let gain = match before {
    Some(d) => app.set_densest(d),
    None => app.update_gain(&frame),
  };
  let light = app.lighting(gain);
  let placed = app.placed();
  let icons = app.icons_for(placed.cell_px).map(Arc::new);
  let vis_light = app.vis_light(&light.levels);
  let palette = app.palette();
  Live {
    frame: frame.clone(),
    placed,
    corner: app.corner_px(),
    palette,
    light,
    icons,
    dynamic: app.dynamic(&frame, &st),
    overlays: app.overlay_draws(),
    visuals: app.visual_draws(),
    pics: app.vis_pics(),
    vis_light,
    reads: app.reads(None),
    gate: app.gate_mask(),
    hand: app.pattern_in_hand(),
  }
}

/// An app of `w × h` points on the host's engines, with a pattern of its own, and the display in
/// HDR at a peak of 1000 nits with an SDR white of 200 (the levels of The look).
/// On black: the light read is the cells' alone.
pub fn hdr_app(pattern: &std::path::Path, w: f32, h: f32) -> App {
  let mut a = App::new(app::AppConfig { open: Some(pattern.to_path_buf()), size: vec2(w, h), engines: ghl::Config::cpu(), settings: super::on_black(), ..Default::default() });
  a.apply(app::Command::Display(app::light::Display::hdr(1000.0, 200.0)));
  a
}
