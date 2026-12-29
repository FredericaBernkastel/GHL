//! End to end through the chrome: the app's scene built by egui in a kittest harness, controls
//! found by their names and clicked, what was done applied to the app, and the window rendered
//! with the program's own cells and numbers to a picture (`tests/snapshots`, lossless WebP).
#![allow(dead_code, reason = "each test file uses a part of these helpers")]

use std::{
  path::{Path, PathBuf},
  sync::Arc,
};

use egui_kittest::{kittest::Queryable, Harness};
use ghl_ui::{
  app::{App, Command},
  compose::{
    chrome::Chrome,
    gpu::{Live, Ramp, Resources},
  },
};

/// What the harness holds: the app, and the chrome that draws it.
pub struct World {
  pub app: App,
  pub chrome: Chrome,
  pub out_slots: Vec<ghl_ui::compose::chrome::SlotPlace>,
  pub faces: Vec<ghl_ui::compose::chrome::Face>,
  /// the panel whose edges the chrome lit at its last build, and which
  pub lit_edges: Option<(ghl_ui::board::PanelId, ghl_ui::board::Edges)>,
  /// the lamps that are on, for the program's drawing to light
  pub lamps: Vec<ghl_ui::compose::gpu::LitLamp>,
  /// where the words of the visuals with nothing to show stand
  pub gaps: Vec<(ghl_ui::vis::VisId, ghl_ui::compose::vis::empty::Gap)>,
  /// the wires under a page of settings that carry
  pub wires: controls::wire::Feed,
  /// the term whose definition is in a tip, and where the tip is
  pub term: Option<(&'static str, egui::Rect)>,
  pub t: f64,
  /// slots written as given instead of as the app has them: what no test can make the engines do
  /// at the moment it renders (the drawing's line of work in the background)
  pub pinned: Vec<(ghl_ui::app::scene::Slot, String)>,
  /// the colour of the state under the cursor as given
  pub swatch: Option<[u8; 3]>,
  /// the dial's moving parts as given instead of as the app has them: a rate no test can make the
  /// engines hold at the moment it renders
  pub dial: Option<ghl_ui::app::scene::DialDraw>,
  /// what of the dial stands, changed as given before the chrome draws it: the room of a figure
  /// and the engine of a run no test can make the engines have at the moment it renders
  pub dial_scene: Option<fn(&mut ghl_ui::app::scene::DialScene)>,
  /// the scene changed as given before the chrome draws it: words of a run no test can make the engines have at the moment
  /// it renders ([`super::drawing`])
  pub scene: Option<SceneFn>,
  /// the window is an undocked panel's, and not the main one
  pub window: Option<ghl_ui::board::PanelId>,
  /// the dust is drawn (`own.dressing`): where a mote is follows from the seconds the universe has played, which no two runs of a test have alike
  pub dust: bool,
  /// [`ProgramRenderer`]'s
  pub sent: Arc<std::sync::Mutex<ghl_ui::compose::textures::Sent>>,
}

/// A change of the scene before the chrome draws it.
pub type SceneFn = Arc<dyn Fn(&mut ghl_ui::app::scene::Scene)>;

/// A harness over `app`, at the app's size and scale, rendering with wgpu.
pub fn harness(app: App) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  let rs = super::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup());
  harness_on(app, rs)
}

/// [`harness`] on a device the test made: the one its app's engines run on, as the program has
/// them on the window's ([`gpu_render_state`]).
pub fn harness_on(app: App, rs: egui_wgpu::RenderState) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  let size = app.size;
  harness_of(app, rs, None, size)
}

/// A harness over the window of its own an undocked panel has, `size` points large, as the
/// program gives it its size and draws it.
pub fn harness_window(app: App, id: ghl_ui::board::PanelId, size: egui::Vec2) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  harness_window_on(app, id, size, super::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup()))
}

/// [`harness_window`], drawn from its first frame on by a chrome that has drawn another window.
#[allow(dead_code)]
pub fn harness_window_by(chrome: Chrome, mut app: App, id: ghl_ui::board::PanelId, size: egui::Vec2) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  app.apply(Command::Panel(ghl_ui::app::PanelCmd::Window(id, size)));
  harness_by(chrome, app, super::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup()), Some(id), size)
}

fn harness_window_on(mut app: App, id: ghl_ui::board::PanelId, size: egui::Vec2, rs: egui_wgpu::RenderState) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  app.apply(Command::Panel(ghl_ui::app::PanelCmd::Window(id, size)));
  harness_of(app, rs, Some(id), size)
}

/// A device whose window is a float target.
fn float_target() -> egui_wgpu::RenderState {
  let mut rs = super::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup());
  rs.target_format = wgpu::TextureFormat::Rgba16Float;
  *rs.renderer.write() = egui_wgpu::Renderer::new(&rs.device, rs.target_format, egui_wgpu::RendererOptions::PREDICTABLE);
  rs
}

/// [`harness`] for a display in HDR (`app` told of one: `Command::Display`): the window drawn into a float target, which [`nits`]
/// reads back.
pub fn harness_hdr(app: App) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  harness_on(app, float_target())
}

/// [`harness_window`] for a display in HDR, likewise.
pub fn harness_window_hdr(app: App, id: ghl_ui::board::PanelId, size: egui::Vec2) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  harness_window_on(app, id, size, float_target())
}

/// The window of [`harness_hdr`] as it is now, filled ([`prepare`]) and read back.
pub fn nits(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState) -> super::gpu::Picture {
  prepare(h, rs);
  let w = h.state();
  rs.renderer.write().set_paper_white(if w.window.is_some() { w.app.panel_lighting().levels } else { w.app.levels() }.paper_value());
  let (w, hh, px) = window_bytes(rs, &h.ctx, h.output(), false, None).expect("the window rendered");
  let c = |b: &[u8]| super::gpu::f16(u16::from_le_bytes([b[0], b[1]]));
  super::gpu::Picture { w, h: hh, px: px.as_chunks::<8>().0.iter().map(|p| [c(&p[0..]), c(&p[2..]), c(&p[4..]), c(&p[6..])]).collect() }
}

fn harness_of(app: App, rs: egui_wgpu::RenderState, window: Option<ghl_ui::board::PanelId>, size: egui::Vec2) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  harness_by(Chrome::new(ghl_ui::files::windows_font("CascadiaMono.ttf")), app, rs, window, size)
}

fn harness_by(chrome: Chrome, app: App, rs: egui_wgpu::RenderState, window: Option<ghl_ui::board::PanelId>, size: egui::Vec2) -> (Harness<'static, World>, egui_wgpu::RenderState) {
  rs.device.set_device_lost_callback(|r, m| eprintln!("the test's device was lost: {r:?}: {m}"));
  let ppp = app.scale;
  // (the app's clock goes on from where the test left it, and never back: not after the test has run it on
  // between two passes either)
  let t = app.now;
  let world = World { app, chrome, out_slots: Vec::new(), faces: Vec::new(), lit_edges: None, lamps: Vec::new(), gaps: Vec::new(), wires: Default::default(), term: None, t, pinned: Vec::new(), swatch: None, dial: None, dial_scene: None, scene: None, window, dust: false, sent: Default::default() };
  // (as the window's own thread says it of the window's scene)
  let linear = rs.target_format == wgpu::TextureFormat::Rgba16Float;
  let h = Harness::builder().with_size(size).with_pixels_per_point(ppp).renderer(ProgramRenderer { rs: rs.clone(), sent: world.sent.clone() }).build_ui_state(
    move |ui, w: &mut World| {
      controls::draw::blends_in_linear(ui.ctx(), linear);
      w.t = w.t.max(w.app.now) + 1.0 / 60.0;
      w.app.tick(w.t);
      let mut scene = w.app.scene();
      if let (Some(f), Some(d)) = (w.dial_scene, scene.dial.as_mut()) {
        f(d);
      }
      if let Some(f) = &w.scene {
        f(&mut scene);
      }
      let out = match w.window {
        // (the window whole, as the program's is: kittest leaves a margin round what it builds)
        Some(id) => {
          let whole = egui::UiBuilder::new().max_rect(ui.ctx().content_rect());
          let mut ui = ui.new_child(whole);
          ui.set_clip_rect(ui.ctx().content_rect());
          w.chrome.panel_window(&mut ui, &scene, id)
        }
        None => w.chrome.ui(ui, &scene),
      };
      every_key_is_printed(ui.ctx());
      w.app.controls = out.controls;
      w.out_slots = out.slots;
      if w.app.wants_faces() {
        w.app.take_faces(&out.faces);
      }
      w.faces = out.faces;
      w.lit_edges = out.lit_edges;
      w.lamps = out.lamps;
      w.gaps = out.gaps;
      w.app.page_wired(w.window, !out.wires.dashes.is_empty());
      w.app.page_per(w.window, out.per);
      w.wires = out.wires;
      w.term = out.term;
      w.app.chrome_dirty = false;
      for c in out.intents {
        w.app.apply(c);
      }
    },
    world,
  );
  (h, rs)
}

/// A sentence that names a command between brackets has the command's key in their place where it is shown ([`ghl_ui::keys::Printed::said`]).
/// Nothing drawn has the brackets: `Open a pattern [file.open]`.
fn every_key_is_printed(ctx: &egui::Context) {
  fn texts(s: &egui::Shape, f: &mut dyn FnMut(&str)) {
    match s {
      egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, f)),
      egui::Shape::Text(t) => f(t.galley.text()),
      _ => {}
    }
  }
  let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
  let names = |t: &str| {
    t.match_indices(['[', '<']).any(|(i, _)| t[i + 1..].split([']', '>', ',']).next().and_then(|n| n.split_once('.')).is_some_and(|(a, b)| word(a) && word(b)))
  };
  for layer in ctx.memory(|m| m.layer_ids().collect::<Vec<_>>()) {
    ctx.graphics(|g| {
      for s in g.get(layer).iter().flat_map(|l| l.all_entries()) {
        texts(&s.shape, &mut |t| assert!(!names(t), "drawn with a command's name for its key: {t:?}"));
      }
    });
  }
}

/// The window drawn as the program draws it: kittest's own renderer, with the chrome's halo made
/// before egui's pass (`gpu::chrome_halo`), as the window's thread makes it.
pub struct ProgramRenderer {
  rs: egui_wgpu::RenderState,
  /// what egui's textures are, as the window's thread keeps it for a device made anew
  sent: Arc<std::sync::Mutex<ghl_ui::compose::textures::Sent>>,
}

impl egui_kittest::TestRenderer for ProgramRenderer {
  fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
    self.sent.lock().expect("lock poisoned").note(delta);
    let mut r = self.rs.renderer.write();
    // (in no order: each texture's deltas are its own)
    for (id, images) in delta.set.drain() {
      for image in images {
        r.update_texture(&self.rs.device, &self.rs.queue, id, &image);
      }
    }
    for id in delta.free.drain() {
      r.free_texture(&id);
    }
  }

  fn render(&mut self, ctx: &egui::Context, output: &egui::FullOutput) -> Result<image::RgbaImage, String> {
    let (w, h, px) = window_bytes(&self.rs, ctx, output, false, None)?;
    image::RgbaImage::from_raw(w, h, px).ok_or_else(|| "the picture's size".to_string())
  }
}

/// The window as egui last built it, drawn into a target of the device's format: its size, and its pixels row after row.
/// Its meshes are joined into few draws, as the window's thread has them (`compose::join`), or (`apart`) drawn as egui cuts them; the
/// halo is made anew, or (`clock`, the frames' clock) where the window's thread would make it at that time.
fn window_bytes(rs: &egui_wgpu::RenderState, ctx: &egui::Context, output: &egui::FullOutput, apart: bool, clock: Option<f64>) -> Result<(u32, u32, Vec<u8>), String> {
  let (device, queue) = (&rs.device, &rs.queue);
  let mut r = rs.renderer.write();
  let mut enc = device.create_command_encoder(&Default::default());
  let size = ctx.content_rect().size() * ctx.pixels_per_point();
  let sd = egui_wgpu::ScreenDescriptor { pixels_per_point: ctx.pixels_per_point(), size_in_pixels: [size.x.round() as u32, size.y.round() as u32] };
  let mut prims = ctx.tessellate(output.shapes.clone(), ctx.pixels_per_point());
  if !apart {
    prims = ghl_ui::compose::join::joined(prims, ctx.pixels_per_point());
  }
  let user = r.update_buffers(device, queue, &mut enc, &prims, &sd);
  let texture = device.create_texture(&wgpu::TextureDescriptor {
    label: Some("the window"),
    size: wgpu::Extent3d { width: sd.size_in_pixels[0], height: sd.size_in_pixels[1], depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: rs.target_format,
    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    view_formats: &[],
  });
  let view = texture.create_view(&Default::default());
  ghl_ui::compose::gpu::chrome_halo(&mut r, device, queue, &mut enc, &mut prims, &sd, clock);
  {
    let mut pass = enc
      .begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("the window"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
          view: &view,
          resolve_target: None,
          ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
          depth_slice: None,
        })],
        ..Default::default()
      })
      .forget_lifetime();
    r.render(&mut pass, &prims, &sd);
  }
  // the picture's rows, each padded to the copy's alignment
  let (w, h) = (sd.size_in_pixels[0], sd.size_in_pixels[1]);
  let wide = w * rs.target_format.block_copy_size(None).expect("a plain format");
  let row = wide.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
  let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("the window's pixels"), size: (row * h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
  enc.copy_texture_to_buffer(
    texture.as_image_copy(),
    wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
    wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
  );
  let index = queue.submit(user.into_iter().chain(std::iter::once(enc.finish())));
  if let Some(res) = r.callback_resources.get_mut::<Resources>() {
    res.after_submit();
  }
  buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
  device.poll(wgpu::PollType::Wait { submission_index: Some(index), timeout: Some(std::time::Duration::from_secs(10)) }).map_err(|e| format!("{e}"))?;
  let data = buf.slice(..).get_mapped_range().map_err(|e| format!("{e:?}"))?;
  let mut px = Vec::with_capacity((wide * h) as usize);
  for y in 0..h as usize {
    px.extend_from_slice(&data[y * row as usize..y * row as usize + wide as usize]);
  }
  drop(data);
  buf.unmap();
  Ok((w, h, px))
}

/// The window as egui last built it, drawn with the program's drawing as it is now ([`prepare`]): kittest's own
/// `render` gives the picture it made of a build again, whatever changed in the drawing since.
#[allow(dead_code)]
pub fn drawn_again(h: &Harness<'static, World>, rs: &egui_wgpu::RenderState) -> image::RgbaImage {
  egui_kittest::TestRenderer::render(&mut ProgramRenderer { rs: rs.clone(), sent: Default::default() }, &h.ctx, h.output()).expect("the window rendered")
}

/// The same on a graphics device made anew, which has nothing but what it is given after a loss: egui's textures, whole.
#[allow(dead_code)]
pub fn drawn_on_a_new_device(h: &mut Harness<'static, World>) -> image::RgbaImage {
  let rs = super::gpu::render_state(egui_kittest::wgpu::default_wgpu_setup());
  let mut whole = h.state().sent.lock().expect("lock poisoned").whole();
  egui_kittest::TestRenderer::handle_delta(&mut ProgramRenderer { rs: rs.clone(), sent: Default::default() }, &mut whole);
  // (what is new to it is drawn, and has its light, by the first of two)
  for _ in 0..2 {
    prepare(h, &rs);
    drawn_again(h, &rs);
  }
  prepare(h, &rs);
  drawn_again(h, &rs)
}

/// The window drawn as its thread draws a frame for which egui built nothing anew, the frames' clock at `t`; when its halo was made, and
/// whether a frame is owed for that at `then`.
#[allow(dead_code)]
pub fn frame_at(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState, t: f64, then: f64) -> (Option<f64>, bool) {
  prepare_after(h, rs, false);
  window_bytes(rs, &h.ctx, h.output(), false, Some(t)).expect("the window rendered");
  let r = rs.renderer.read();
  let halo = &r.callback_resources.get::<Resources>().expect("the program's resources").halo;
  (halo.made.map(|m| m.at), halo.owed(then))
}

/// The bytes of the window as it is on its target, its meshes joined into few draws, and drawn as egui cuts them; and into how many the
/// two are drawn.
#[allow(dead_code)]
pub fn joined_and_apart(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState) -> [(usize, Vec<u8>); 2] {
  let prims = |apart: bool| {
    let (ctx, shapes) = (&h.ctx, h.output().shapes.clone());
    let p = ctx.tessellate(shapes, ctx.pixels_per_point());
    if apart { p } else { ghl_ui::compose::join::joined(p, ctx.pixels_per_point()) }.len()
  };
  let n = [prims(false), prims(true)];
  let mut draw = |apart: bool| {
    prepare(h, rs);
    window_bytes(rs, &h.ctx, h.output(), apart, None).expect("the window rendered").2
  };
  // (what changed since the picture before is drawn, and has its light, by the first of three)
  draw(false);
  let [a, b] = [draw(false), draw(true)];
  [(n[0], a), (n[1], b)]
}

/// Fill the program's drawing for the newest frame before a render: the cells, the palette,
/// the slots' texts.
pub fn prepare(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState) {
  prepare_after(h, rs, true);
}

/// The same, `built` off: a frame of the window's thread for which egui built nothing anew, so that what
/// the drawing kept of the frame before stands where it may.
pub fn prepare_after(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState, built: bool) {
  let live = live_of(h);
  let own = h.ctx.content_rect().size() * h.ctx.pixels_per_point();
  let w = h.state();
  let window = w.window.is_some();
  // (a window of one panel has a size of its own)
  let (pw, ph) = if window { (own.x.round() as f64, own.y.round() as f64) } else { w.app.window_px() };
  let mut r = rs.renderer.write();
  // (the ground without its dither, which made the kept pictures 40 % larger; `tests/light.rs` holds the dither)
  let mut res = r.callback_resources.remove::<Resources>().unwrap_or_else(|| Resources::with_ramp(&rs.device, rs.target_format, 1.0, Ramp::Plain));
  res.slots = w.out_slots.clone();
  res.faces = w.faces.clone();
  // (the faces given anew, as the window's thread takes egui's build: what was made with the
  // last is made again)
  res.builds += built as u64;
  res.lamps = w.lamps.clone();
  res.gaps = w.gaps.clone();
  res.wires = w.wires.clone();
  res.bind_atlas(&rs.device, &r);
  if window {
    res.upload_panel(&rs.device, &rs.queue, &live, [pw as u32, ph as u32], w.app.scale);
  } else {
    res.upload(&rs.device, &rs.queue, &live, [pw as u32, ph as u32], w.app.scale);
    res.overlays(&rs.device, &rs.queue, &live, [pw as u32, ph as u32], w.app.scale, &|| 0.0);
  }
  res.visuals(&rs.device, &rs.queue, &live, w.app.scale, w.app.now, &|| 0.0);
  r.callback_resources.insert(res);
}

/// What the program draws for the newest frame, as the window's thread gives it to its drawing:
/// what no test can hold the engines or this machine to pinned ([`prepare`]).
pub fn live_of(h: &mut Harness<'static, World>) -> Live {
  let w = h.state_mut();
  // (a session that has settled over a universe that stands has it at rest: no race left on by the last stride, which
  // the readout would time)
  if !w.app.session.status().running {
    w.app.session.settle();
  }
  let (frame, mut st) = w.app.frame();
  // The harness steps when the test says, not at a display's pace, so the session's frame rate
  // is how fast this machine ran the test: pinned, so the picture does not depend on it.
  st.frame_rate = 0.0;
  let gain = w.app.update_gain(&frame);
  // (a panel in a window of its own is lit as the program lights that)
  let mut light = if w.window.is_some() { w.app.panel_lighting() } else { w.app.lighting(gain) };
  light.dust = light.dust.filter(|_| w.dust);
  let pics = w.app.vis_pics();
  let palette = w.app.palette();
  let vis_light = w.app.vis_light(&light.levels);
  let w = h.state();
  let placed = w.app.placed();
  let icons = w.app.icons_for(placed.cell_px).map(Arc::new);
  // the reticle's rings turn with the clock, and the harness's clock runs as far as the library
  // took to read: pinned where they start
  let mut dynamic = w.app.dynamic_in(&frame, &st, &light.levels);
  if let Some(r) = &mut dynamic.marks.reticle {
    r.turn = 0.0;
  }
  // and so do the dial's ring and its seconds: its ring where it starts, its seconds each before
  // the pattern was opened
  if let Some(d) = &mut dynamic.dial {
    d.turn = 0.0;
    d.held.iter_mut().for_each(|h| *h = None);
    if let Some(p) = &w.dial {
      *d = p.clone();
    }
  }
  for (slot, text) in &w.pinned {
    dynamic.slots.retain(|(s, _)| s != slot);
    dynamic.slots.push((*slot, text.clone()));
  }
  dynamic.swatch = w.swatch.or(dynamic.swatch);
  // and what a visual's data took to fetch is this machine's time, under whatever else it runs:
  // pinned as tests/visuals.rs pins it
  let mut visuals = match w.window {
    Some(id) => w.app.window_draw(id).into_iter().collect(),
    None => w.app.visual_draws(),
  };
  for g in visuals.iter_mut().flat_map(|d| d.got.iter_mut().chain(d.also.iter_mut())) {
    g.took = 20e-6;
    if g.aside.is_some() {
      g.aside = Some(20e-6);
      g.rhythm = Some(ghl_ui::app::visuals::Rhythm { every: 1.0 / 60.0, frames: 8.0 });
    } else {
      g.rhythm = None;
    }
  }
  Live {
    frame: frame.clone(),
    placed,
    corner: w.app.corner_px(),
    palette,
    light,
    icons,
    dynamic,
    overlays: w.app.overlay_draws(),
    visuals,
    pics,
    vis_light,
    reads: w.app.reads(w.window),
    gate: if w.window.is_some() { None } else { w.app.gate_mask() },
    hand: if w.window.is_some() { None } else { w.app.pattern_in_hand() },
  }
}

/// Run the harness until the library is read and the chrome is still, then render it with the
/// program's drawing.
pub fn snapshot(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState, name: &str) {
  webp_snapshot(&picture(h, rs), name);
}

/// The window's picture held to nothing, written beside the others under the target directory to be looked at.
#[allow(dead_code)]
pub fn look(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState, name: &str) {
  let image = picture(h, rs);
  to_look_at(&image, name);
}

fn to_look_at(image: &image::RgbaImage, name: &str) {
  let work: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("snapshots");
  std::fs::create_dir_all(&work).expect("the snapshots' working folder");
  image.save(work.join(format!("{name}.look.png"))).expect("the picture to look at");
}

fn picture(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState) -> image::RgbaImage {
  // (the drawer's rows with their rules: the files' headers read, as a window has them a moment
  // after it opens; the app's clock stands meanwhile, so that what fades or goes by itself is where the test left it
  // however long this machine reads)
  for _ in 0..3000 {
    let a = &mut h.state_mut().app;
    if a.headers_ready() {
      break;
    }
    a.tick(a.now);
    std::thread::sleep(std::time::Duration::from_millis(10));
  }
  h.run_steps(4);
  prepare(h, rs);
  h.render().expect("the window rendered")
}

/// A panel's own part of the window, rendered with the program's drawing.
#[allow(dead_code)]
pub fn panel_picture(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState, id: ghl_ui::board::PanelId, built: bool) -> image::RgbaImage {
  // (its part alone: what the window says over its top is no part of it)
  if h.state_mut().app.message.take().is_some() {
    h.state_mut().app.chrome_dirty = true;
    h.run_steps(2);
  }
  prepare_after(h, rs, built);
  let image = h.render().expect("the window rendered");
  let k = h.ctx.pixels_per_point();
  let r = h.state().app.layout.panels.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{}: its panel", id.name())).rect;
  let r = egui::emath::GuiRounding::round_to_pixels(egui::Rect::from_min_max(r.min * k, r.max * k), 1.0).intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(image.width() as f32, image.height() as f32)));
  image::imageops::crop_imm(&image, r.min.x as u32, r.min.y as u32, r.width() as u32, r.height() as u32).to_image()
}

/// [`panel_picture`] held to its kept picture, as [`snapshot`] holds the window's; or (`keep` off) only
/// written beside the others under the target directory, to be looked at.
#[allow(dead_code)]
pub fn snapshot_panel(h: &mut Harness<'static, World>, rs: &egui_wgpu::RenderState, id: ghl_ui::board::PanelId, name: &str, keep: bool) {
  h.run_steps(4);
  let part = panel_picture(h, rs, id, true);
  if keep {
    webp_snapshot(&part, name);
  } else {
    to_look_at(&part, name);
  }
}

/// `image` held to `tests/snapshots/{name}.webp`, a lossless WebP. The kept picture is decoded to
/// a PNG under the target directory, where kittest compares it with `image` as it compares any
/// snapshot, and leaves its `.new.png` and `.diff.png` when they differ; with `UPDATE_SNAPSHOTS`
/// set, the picture kittest keeps is encoded again into the WebP.
pub fn webp_snapshot(image: &image::RgbaImage, name: &str) {
  let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("snapshots").join(format!("{name}.webp"));
  let work: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("snapshots");
  std::fs::create_dir_all(&work).expect("the snapshots' working folder");
  let png = work.join(format!("{name}.png"));
  let _ = std::fs::remove_file(&png);
  if let Ok(bytes) = std::fs::read(&kept) {
    let (rgba, w, h) = zenwebp::oneshot::decode_rgba(&bytes).unwrap_or_else(|e| panic!("{} is no WebP: {e:?}", kept.display()));
    image::RgbaImage::from_raw(w, h, rgba).expect("whole rows").save(&png).expect("the kept picture as a PNG");
  }
  let result = egui_kittest::try_image_snapshot_options(image, name, &egui_kittest::SnapshotOptions::new().output_path(&work));
  // kittest kept a new picture: where the old one was moved aside, or there was none
  let updated = result.is_ok() && updating() && (work.join(format!("{name}.old.png")).exists() || !kept.exists());
  if updated {
    let cfg = zenwebp::LosslessConfig::new().with_quality(100.0).with_method(6).with_exact(true);
    let webp = zenwebp::EncodeRequest::lossless(&cfg, image.as_raw(), zenwebp::PixelLayout::Rgba8, image.width(), image.height())
      .encode()
      .unwrap_or_else(|e| panic!("{name} not encoded: {e:?}"));
    let (back, ..) = zenwebp::oneshot::decode_rgba(&webp).expect("the picture just encoded");
    assert!(back == **image, "{name}: the WebP decodes to the picture it was made of");
    std::fs::write(&kept, webp).expect("the snapshot kept");
    println!("Updated snapshot: {}", kept.display());
  }
  if let Err(e) = result {
    panic!("{e}");
  }
}

/// Whether the run keeps new pictures (`UPDATE_SNAPSHOTS`, as kittest reads it).
fn updating() -> bool {
  std::env::var("UPDATE_SNAPSHOTS").is_ok_and(|v| matches!(v.as_str(), "true" | "1" | "yes" | "on" | "force"))
}

/// Click the control named `label` and let the app take what it did.
pub fn click(h: &mut Harness<'static, World>, label: &str) {
  h.get_by_label(label).click();
  h.run_steps(3);
}

/// Click the menu row named `label`.
pub fn click_menu(h: &mut Harness<'static, World>, label: &str) {
  h.get_by_role_and_label(egui::Role::MenuItem, label).click();
  h.run_steps(3);
}

/// Click the button named `label` (a tool, a panel's button, a lamp).
pub fn click_button(h: &mut Harness<'static, World>, label: &str) {
  h.get_by_role_and_label(egui::Role::Button, label).click();
  h.run_steps(3);
}

/// Whether some node is named `label`.
pub fn has(h: &Harness<'static, World>, label: &str) -> bool {
  h.query_all_by_label(label).next().is_some()
}

/// Apply a command as a key would, and let the chrome build again.
pub fn apply(h: &mut Harness<'static, World>, c: Command) {
  h.state_mut().app.apply(c);
  h.run_steps(2);
}

/// A device for a test's window, and the engines' hook onto it: the app's session runs its GPU's
/// engines and makes its frames on the device the window draws with, as the program's does, and the device is asked
/// for what the program's is (`platform::request`): all of the adapter's limits, and its pipeline
/// cache and timestamps where it has them. (wgpu's default limits allow 256 invocations a
/// workgroup: the engines' active tile then takes a smaller shape than the program's.)
pub fn gpu_render_state() -> (egui_wgpu::RenderState, ghl_ui::app::Hooks) {
  let mut setup = egui_kittest::wgpu::default_wgpu_setup();
  if let egui_wgpu::WgpuSetup::CreateNew(c) = &mut setup {
    c.device_descriptor = std::sync::Arc::new(|adapter: &wgpu::Adapter| wgpu::DeviceDescriptor {
      label: Some("the test's window"),
      required_features: adapter.features() & (wgpu::Features::PIPELINE_CACHE | wgpu::Features::TIMESTAMP_QUERY),
      required_limits: adapter.limits(),
      ..Default::default()
    });
  }
  let rs = super::gpu::render_state(setup);
  let ctx = ghl::GpuContext::from_device(rs.device.clone(), rs.queue.clone(), rs.adapter.get_info());
  let beside = ctx.clone();
  // (and its frames made on the device, as the program's are: a view zoomed out made from the
  // host's quadtree brings the GPU's state home, and the GPU no longer holds it)
  let hooks = ghl_ui::app::Hooks {
    session: Some(std::sync::Arc::new(move |s: &ghl::live::Session| {
      s.set_frame_device(Some(ctx.clone()));
      s.attach_gpu(Some(ctx.clone()));
    })),
    // (for a universe timed beside the session's, as the program gives it)
    gpu: Some(std::sync::Arc::new(move || Some(beside.clone()))),
    today: None,
  };
  (rs, hooks)
}
