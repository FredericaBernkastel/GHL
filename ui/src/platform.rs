//! The platform: the only module that names the window, its events, the swapchain, the clock,
//! Windows' own dialog and its power requests (ui/spec.html, How it is built and held: the code's
//! shape). Three threads besides the session's:
//!
//! * the event loop's (this one): keys and the pointer become commands at once, applied to the
//!   app; it never waits for the display, so a key reaches the universe as it comes;
//! * egui's: it builds the chrome from the app's scene when input comes or the scene changed, and
//!   hands its meshes over (option A of ui/docs/egui-fork.md);
//! * the frame's: one frame a refresh of the display, presented in Fifo with a latency of one;
//!   each frame takes the session's newest frame, uploads egui's last meshes once, writes the
//!   cells and the numbers, and draws. Paused with nothing moving, it draws nothing.
//!
//! (And while frames are drawn, one thread a display that waits for its refreshes: `refresh.rs`.)

use std::{
  collections::HashMap,
  path::PathBuf,
  sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc, Arc, Mutex, OnceLock, Weak,
  },
  time::{Duration, Instant},
};

use egui::vec2;
use ghl::GpuContext;
use ghl_ui::{
  app::{
    self,
    light::{self, Display},
    pages::Section,
    rate::{Due, Paced},
    rest::{Looks, Next, Renders, Wakes, Watched, LOOK},
    saver::{By, Ends, Heard, Whose},
    App, AppConfig, Command, Hooks, OwnWindow, PanelCmd, Request,
  },
  compose::{
    chrome::{saver_dialog, Chrome, Face, SlotPlace},
    gpu::{self, Live, Resources},
    join,
    post::{self, Post, PostParams},
    textures,
  },
  files,
  keys::{Key, Mods, Press},
  keep::{Keeper, Places},
  layout::{PanelId, Shown},
  look,
  settings::Settings,
  start::{self, Args, FramesFault, Step},
};
use winit::{
  application::ApplicationHandler,
  dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
  event::{ElementState, MouseButton, WindowEvent},
  event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
  keyboard::{Key as WKey, KeyCode, ModifiersState, NamedKey, PhysicalKey},
  monitor::MonitorHandle,
  window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId, WindowLevel},
};

use crate::refresh::Refreshes;

/// What the other threads send the event loop.
enum Wake {
  /// egui built: what it says to the window, what a person did, the controls, when it wants to
  /// build again
  Built(Box<Built>),
  /// the scene changed by itself (work done, a refusal): egui should build
  Scene,
  /// Windows' dialog answered
  Dialog(Option<PathBuf>),
  /// and the one that asks where a pattern is to be saved
  SaveTo(Option<PathBuf>),
  /// the program is Windows' screensaver, or why not
  Installed(Result<(), String>),
  /// and the one for a folder of patterns, or of rules
  Folder(app::files_page::Of, Option<PathBuf>),
  /// the device was lost: the frame's thread made another
  Lost(String),
  /// the frame's thread took the spare surface after a loss, or found none: another is made
  Surface,
  /// the timing run is over
  Done,
  /// the frame's thread ended (panicked, or returned) while the program was not leaving
  FramesGone(String),
}

/// What a build of egui says to the event loop: what to tell the window, what a person did, the
/// controls, when egui wants to build again.
struct Built {
  target: Option<PanelId>,
  platform: egui::PlatformOutput,
  intents: Vec<Command>,
  controls: Vec<app::Control>,
  repaint: Duration,
}

/// A build of egui for the frame's thread.
struct Meshes {
  prims: Vec<egui::ClippedPrimitive>,
  /// every texture is among them, and not only what is new of each: for a device made anew
  whole: bool,
  textures: egui::TexturesDelta,
  ppp: f32,
  slots: Vec<SlotPlace>,
  faces: Vec<Face>,
  lamps: Vec<ghl_ui::compose::gpu::LitLamp>,
  gaps: Vec<(ghl_ui::vis::VisId, ghl_ui::compose::vis::empty::Gap)>,
  wires: controls::wire::Feed,
}

impl Drop for Meshes {
  /// A build nobody drew (its window closed, the program leaving): its textures go unapplied.
  fn drop(&mut self) {
    self.textures.clear();
  }
}

/// Which window a build is for: the main one, or an undocked panel's.
enum Target {
  Main,
  Panel { id: PanelId, ctx: egui::Context, meshes: Arc<Mutex<Option<Meshes>>>, busy: Arc<AtomicBool> },
}

struct Job {
  target: Target,
  raw: egui::RawInput,
  scene: Arc<app::scene::Scene>,
  /// the device was made anew: egui's textures go to it again, whole
  reset: bool,
}

/// A panel undocked into a window of its own: its window, its egui, its frame's thread.
struct Undocked {
  window: Arc<Window>,
  ctx: egui::Context,
  state: egui_winit::State,
  meshes: Arc<Mutex<Option<Meshes>>>,
  busy: Arc<AtomicBool>,
  quit: Arc<AtomicBool>,
  resized: Arc<Mutex<Option<PhysicalSize<u32>>>>,
  /// the window is away while the screensaver plays: nothing is drawn into it
  away: Arc<AtomicBool>,
  thread: Option<std::thread::JoinHandle<()>>,
  /// how many times its own size the chrome is drawn (`App::magnified`), for which its least size is
  large: f32,
  dirty: bool,
  /// when its egui asked to be built again
  next_build: Option<Instant>,
  /// where the pointer is in it, and whether that is the border the window is sized by
  cursor: Option<PhysicalPosition<f64>>,
  on_border: bool,
}

impl Undocked {
  /// The window away, or back where it was: hidden and shown as Windows does it without giving it
  /// the keyboard, which the main window has. Whether it was not so before.
  fn put_away(&mut self, away: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNA};
    if self.away.swap(away, Ordering::SeqCst) == away {
      return false;
    }
    let h = handle_of(&self.window);
    if h != 0 {
      // SAFETY: a plain Win32 call on a window of this thread's, alive while `self.window` is
      unsafe { ShowWindow(h as _, if away { SW_HIDE } else { SW_SHOWNA }) };
    }
    self.dirty = true;
    true
  }
}

/// A window as Windows names it, asked on the event loop's thread, which alone is told; 0: it has no such name.
fn handle_of(w: &Window) -> isize {
  use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
  match w.window_handle().map(|h| h.as_raw()) {
    Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
    _ => 0,
  }
}

/// The device everything draws with, kept for the windows made later and made anew after a loss.
#[derive(Clone)]
struct Device {
  instance: wgpu::Instance,
  adapter: wgpu::Adapter,
  device: wgpu::Device,
  queue: wgpu::Queue,
}

/// What the threads share.
struct Shared {
  app: Mutex<App>,
  /// egui's newest build, not yet taken by the frame's thread
  meshes: Mutex<Option<Meshes>>,
  /// wakes the frame's thread, and the threads of the undocked panels' windows
  wakes: Wakes,
  /// the window's size changed: (pixels, pixels a point)
  resized: Mutex<Option<(PhysicalSize<u32>, f32)>>,
  quit: AtomicBool,
  /// the frames presented, for the timing run, the generation each showed, and the frame
  /// thread's own work in each (ms)
  presents: Mutex<Vec<Instant>>,
  shown: Mutex<Vec<u64>>,
  work: Mutex<Vec<f64>>,
  /// each present's lateness after the first (ms): from the later of the present before and the
  /// frame thread's waking from a wait with nothing new to draw. While frames come one after
  /// another it is the gap between two; a picture that stands is not drawn again, and the time
  /// it stands is no frame's lateness
  late: Mutex<Vec<f64>>,
  /// the measured stretch's time waited with nothing new to draw (µs)
  idle_us: AtomicU64,
  egui_busy: AtomicBool,
  /// the device the engines share, for the hook (made anew after a loss)
  gpu: Arc<Mutex<Option<GpuContext>>>,
  device: Mutex<Option<Device>>,
  /// a loss of the device to come back from, and why
  lost: Mutex<Option<String>>,
  /// a second surface of the main window, never configured, for the device made after a loss:
  /// winit gives the window's handle only on the event loop's thread, and the surface the lost
  /// device configured cannot be given to another
  spare: Mutex<Option<wgpu::Surface<'static>>>,
  /// which device is the current one: a lost one's callback that comes late counts for nothing
  epoch: AtomicU64,
  /// frames presented in undocked panels' windows
  panel_frames: AtomicU64,
  /// the window is left alone (`--rest`): what wakes it, and what it draws a frame for, is said on standard error
  alone: AtomicBool,
  started: Instant,
  frames: AtomicU64,
  /// the window moved: the display it is on may be another
  display_moved: AtomicBool,
  /// the display the window is on and every display, by name
  monitors: Mutex<(String, Vec<String>)>,
  /// a picture of the screen asked for, and where it goes
  shot: Mutex<Option<PathBuf>>,
  /// the timing run: the engines' reclaims when its measured stretch began, and how often the
  /// engine holding the universe changed in it
  reclaims_from: Mutex<Option<u64>>,
  holder_switches: AtomicU64,
  /// a universe that plays fullscreen keeps the display on: but for the screensaver that Windows started, whose display goes off when Windows has it to
  keeps_display: bool,
  /// the main window as Windows names it, and for how much of the timing run's measured stretch another had the foreground
  hwnd: isize,
  behind_us: AtomicU64,
  /// the frames' thread's place among the machine's threads, as the timing run's log says it
  frames_class: Mutex<String>,
  /// the timing run's longest gap between two frames and where its time went
  worst_frame: Mutex<Option<WorstFrame>>,
  /// the timing run's warm-up, before it settled ([`SETTLE_AT_MOST`]): each present's time and
  /// generation, the frame that settled it the last
  warm_presents: Mutex<Vec<Instant>>,
  warm_shown: Mutex<Vec<u64>>,
  warm_late: Mutex<Vec<f64>>,
  /// the seconds the warm-up took, and whether the run settled in them (or ran out of time)
  settled: Mutex<Option<(f64, bool)>>,
  /// the longest the warm-up may take, in seconds ([`SETTLE_AT_MOST`], `--settle-at-most`)
  settle_at_most: f64,
  /// the timing run's zoom plan ([`Args::zoom_plan`])
  zoom_plan: Vec<(f64, i32)>,
  /// the timing run measures what each rate of the frames costs ([`Args::rates`])
  rates: AtomicBool,
  /// `--bench`: when play was asked for and the generation then ([`Args::bench`]); before that,
  /// play is due at the first frame presented
  bench: Mutex<Option<(Instant, u64)>>,
  bench_due: AtomicBool,
}

impl Shared {
  /// `what` came from outside: the frame's thread looks at the app, now and for a while after ([`ghl_ui::app::rest`]).
  fn kick(&self, what: &'static str) {
    self.wakes.kick(what);
  }
  /// A command for the app, which may not have been looked at for a while: with the time it came at.
  fn hand(&self, c: Command) {
    self.app.lock().expect("lock poisoned").hand(self.now(), c);
  }
  fn now(&self) -> f64 {
    self.started.elapsed().as_secs_f64()
  }
}

pub fn run() {
  let mut words = std::env::args();
  let program = PathBuf::from(words.next().unwrap_or_default());
  let args = match Args::parse(&program, &words.collect::<Vec<_>>()) {
    Ok(a) => a,
    Err(why) => refused(&why),
  };
  if args.help {
    answer!("{}", start::HELP);
    return;
  }
  if !args.opens.is_empty() {
    opens(&args);
    return;
  }
  let by = args.saver_by();
  if matches!(by, Some(By::Windows | By::Preview)) {
    crate::terminal::unseen();
    no_input_method();
  }
  if by == Some(By::Preview) {
    // (a person is at Windows' settings: a picture there does not get in their way)
    below_normal();
  } else {
    // the event loop's thread takes the app's lock the frame's thread takes every frame: below the
    // engines' threads it could be put off while it holds it, and the frame with it
    above_normal();
  }
  // a timing run starts from the board as shipped and leaves a person's settings alone
  let start = args.begun(Places::own());
  if let Err(why) = args.rule_known(&start.0) {
    refused(&why);
  }
  let event_loop = EventLoop::<Wake>::with_user_event().build().expect("an event loop");
  event_loop.set_control_flow(ControlFlow::Wait);
  let proxy = event_loop.create_proxy();
  let mut p = Platform {
    args,
    start: Some(start),
    proxy,
    window: None,
    shared: None,
    egui: None,
    state: None,
    jobs: None,
    mods: ModifiersState::empty(),
    cursor: None,
    on_border: false,
    egui_cursor: egui::CursorIcon::Default,
    dirty: true,
    next_build: None,
    frame_thread: None,
    undocked: HashMap::new(),
    reset: false,
    ends: Ends::default(),
    keyless: false,
    dark: Vec::new(),
    place: None,
  };
  event_loop.run_app(&mut p).expect("the event loop");
}

struct Platform {
  args: Args,
  /// the settings the program starts with, and what keeps them
  start: Option<(Settings, Option<Keeper>)>,
  proxy: EventLoopProxy<Wake>,
  window: Option<Arc<Window>>,
  shared: Option<Arc<Shared>>,
  egui: Option<egui::Context>,
  state: Option<egui_winit::State>,
  jobs: Option<mpsc::Sender<Job>>,
  mods: ModifiersState,
  cursor: Option<PhysicalPosition<f64>>,
  /// the pointer on the window's own border, which sizes the window
  on_border: bool,
  /// the cursor egui asked for last, put back when the pointer comes off the border
  egui_cursor: egui::CursorIcon,
  /// input egui has not seen yet
  dirty: bool,
  next_build: Option<Instant>,
  frame_thread: Option<std::thread::JoinHandle<()>>,
  undocked: HashMap<PanelId, Undocked>,
  /// the next build gives egui's textures to a device made anew
  reset: bool,
  /// a screensaver that Windows started: what its windows heard, and those of them that are over the displays it does not play on, black
  ends: Ends,
  /// its window has lost the keyboard, and to whom is not known yet
  keyless: bool,
  dark: Vec<Window>,
  /// the window's place, its size and whether it was maximized, as last seen while it was neither minimized nor fullscreen
  /// ([`Platform::note_place`])
  place: Option<(i32, i32, u32, u32, bool)>,
}

/// A device of `adapter` with what the engines need: all of its limits, and the pipeline cache
/// where it has one. wgpu's own handler of errors no scope caught panics; this one says them, so
/// that a device lost under the engines is a loss to come back from, not the end of the program.
fn request(adapter: &wgpu::Adapter) -> Option<(wgpu::Device, wgpu::Queue)> {
  let features = adapter.features() & (wgpu::Features::PIPELINE_CACHE | wgpu::Features::TIMESTAMP_QUERY);
  let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
    label: Some("the window's"),
    required_features: features,
    required_limits: adapter.limits(),
    ..Default::default()
  }))
  .ok()?;
  device.on_uncaptured_error(Arc::new(|e: wgpu::Error| say!("ghl-ui: wgpu: {e}")));
  Some((device, queue))
}

/// Vulkan first, DX12 second: a device the engines' kernels compile on and the window draws with.
fn device(window: Arc<Window>) -> (wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter, wgpu::Device, wgpu::Queue) {
  for backends in [wgpu::Backends::VULKAN, wgpu::Backends::DX12] {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::from_env().unwrap_or(backends);
    desc.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    let instance = wgpu::Instance::new(desc);
    let Ok(surface) = instance.create_surface(window.clone()) else { continue };
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
      power_preference: wgpu::PowerPreference::HighPerformance,
      compatible_surface: Some(&surface),
      ..Default::default()
    })) else {
      continue;
    };
    let Some((device, queue)) = request(&adapter) else { continue };
    return (instance, surface, adapter, device, queue);
  }
  let why = "No graphics card here can draw the window: neither Vulkan nor Direct3D 12 has a device for it.";
  crate::terminal::ends("no GPU device on Vulkan or DX12", why, None);
  std::process::exit(EXIT_NO_DEVICE);
}

/// The window's device for the engines to run on: none where a processor draws the window, on which they would be
/// slower than on the processor itself. (Given none, they look for a card of their own, and say that there is none.)
fn engines_device(device: &wgpu::Device, queue: &wgpu::Queue, info: wgpu::AdapterInfo) -> Option<GpuContext> {
  (info.device_type != wgpu::DeviceType::Cpu).then(|| GpuContext::from_device(device.clone(), queue.clone(), info))
}

/// The frame thread's sections, a frame at a time, in a timing run's measured stretch (ms): the
/// app's lock (the wait for it and the work under it), upload, the compute pass recorded, egui and
/// the last pass recorded, submit, after submit, poll; then the wait for the app's lock alone,
/// the wait for the swapchain's next texture, and the present.
static PROF: Mutex<Vec<[f32; 10]>> = Mutex::new(Vec::new());

/// Seconds since the frames' clock was first read: what the chrome's halo is made by.
fn frames_clock() -> f64 {
  static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
  T0.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// The passes' times on the GPU in a timing run, ms: the gather, the light, egui's pass, the last,
/// the chrome's halo and the plates' backdrop (where they were made), and the frame whole.
static GPU_TIMES: Mutex<Vec<[f32; 7]>> = Mutex::new(Vec::new());

/// egui's builds in a timing run's measured stretch, ms each: the chrome made (`run_ui`) and
/// tessellated, on egui's thread
static EGUI_BUILDS: Mutex<Vec<f32>> = Mutex::new(Vec::new());
/// a timing run's measured stretch has begun: egui's thread times its builds
static MEASURING: AtomicBool = AtomicBool::new(false);

/// The sections' medians, 99th percentiles and longest.
fn prof_line() -> String {
  let v = PROF.lock().expect("lock poisoned").clone();
  if v.is_empty() {
    return String::new();
  }
  let g = GPU_TIMES.lock().expect("lock poisoned").clone();
  let mut gpu = String::new();
  if !g.is_empty() {
    gpu.push_str("; on the GPU (median/p99/mean ms):");
    for (k, name) in ["gather", "light", "egui", "last", "halo", "backdrop", "frame"].iter().enumerate() {
      // (what was not made in the frame sampled left out)
      let mut c: Vec<f32> = g.iter().map(|x| x[k]).filter(|t| !t.is_nan()).collect();
      if c.is_empty() {
        continue;
      }
      c.sort_by(f32::total_cmp);
      gpu.push_str(&format!(" {name} {:.3}/{:.3}/{:.3}", c[c.len() / 2], c[(c.len() - 1) * 99 / 100], c.iter().sum::<f32>() / c.len() as f32));
    }
  }
  let names = ["lock", "upload", "compute", "draw", "submit", "after", "poll", "lock's wait", "texture's wait", "present"];
  let mut out = String::from("sections (median/p99/longest ms):");
  for (k, name) in names.iter().enumerate() {
    let mut c: Vec<f32> = v.iter().map(|x| x[k]).collect();
    c.sort_by(f32::total_cmp);
    out.push_str(&format!(" {name} {:.3}/{:.3}/{:.3}", c[c.len() / 2], c[(c.len() - 1) * 99 / 100], c[c.len() - 1]));
  }
  let mut b = EGUI_BUILDS.lock().expect("lock poisoned").clone();
  if !b.is_empty() {
    b.sort_by(f32::total_cmp);
    let sum: f32 = b.iter().sum();
    out.push_str(&format!(
      "; egui's builds (median/p99/longest ms, count, total ms) {:.3}/{:.3}/{:.3} {} {:.1}",
      b[b.len() / 2],
      b[(b.len() - 1) * 99 / 100],
      b[b.len() - 1],
      b.len(),
      sum
    ));
  }
  out + &gpu
}

/// A file shown where it is, in Windows' Explorer; or a folder, opened. (On a thread of its own: a program takes a moment to be started.)
fn show(at: PathBuf) {
  use std::os::windows::process::CommandExt;
  std::thread::spawn(move || {
    // (Explorer takes the path after `/select,` in quotes of its own, and no other way; no path has one in it)
    let of = if at.is_dir() { format!("\"{}\"", at.display()) } else { format!("/select,\"{}\"", at.display()) };
    if let Err(e) = std::process::Command::new("explorer.exe").raw_arg(of).spawn() {
      say!("ghl-ui: Explorer did not start: {e}");
    }
  });
}

/// The program given to Windows as its screensaver: copied to a file Windows takes for one, and Windows' own settings of them opened at that.
/// (Some 30 MB are written: not on the window's thread.)
fn install() -> Result<(), String> {
  use std::os::windows::process::CommandExt;
  let (own, scr) = (std::env::current_exe().map_err(|e| e.to_string())?, files::screensaver());
  if own != scr {
    files::copy(&own, &scr)?;
  }
  let (program, words) = files::installs(&scr);
  std::process::Command::new(program).raw_arg(words).spawn().map(|_| ()).map_err(|e| format!("Windows' own program for it did not start: {e}"))
}

/// Whether Windows' animation effects are on (Settings, Accessibility, Visual effects). They are where it does not say.
fn animates() -> bool {
  use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
  let mut on = 1i32;
  // SAFETY: it writes a BOOL where it is told to, which is there for as long as the call
  let told = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
  told == 0 || on != 0
}

/// The rectangle a maximized window has when it is not (`GetWindowPlacement`).
fn restored(w: &Window) -> Option<(i32, i32, u32, u32)> {
  use windows_sys::Win32::{
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::WindowsAndMessaging::{GetWindowPlacement, WINDOWPLACEMENT},
  };
  let h = handle_of(w);
  // SAFETY: each fills the struct it is given, which says its size, for a window of this program's
  let (placed, of) = unsafe {
    let mut placed: WINDOWPLACEMENT = std::mem::zeroed();
    placed.length = size_of::<WINDOWPLACEMENT>() as u32;
    let mut of: MONITORINFO = std::mem::zeroed();
    of.cbSize = size_of::<MONITORINFO>() as u32;
    if h == 0 || GetWindowPlacement(h as _, &mut placed) == 0 || GetMonitorInfoW(MonitorFromWindow(h as _, MONITOR_DEFAULTTONEAREST), &mut of) == 0 {
      return None;
    }
    (placed.rcNormalPosition, of)
  };
  // (it is told from the corner of what the taskbar leaves of the display, and not of the display)
  let (dx, dy) = (of.rcWork.left - of.rcMonitor.left, of.rcWork.top - of.rcMonitor.top);
  let (wide, high) = (u32::try_from(placed.right - placed.left).ok()?, u32::try_from(placed.bottom - placed.top).ok()?);
  (wide > 0 && high > 0).then_some((placed.left + dx, placed.top + dy, wide, high))
}

/// Whether enough of a window kept at `(x, y)` with this size lies on a display at `at` for a person to take hold of it.
fn on_display((x, y, w, h): (i32, i32, u32, u32), at: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> bool {
  let over = |a: i32, len: u32, b: i32, of: u32| (a as i64 + len as i64).min(b as i64 + of as i64) - (a as i64).max(b as i64);
  over(x, w, at.x, size.width) >= 64 && over(y, h, at.y, size.height) >= 32
}

/// The display a window is on, and every display, by name.
fn monitors_of(w: &Window) -> (String, Vec<String>) {
  let name = w.current_monitor().and_then(|m| m.name()).unwrap_or_default();
  let all = w.available_monitors().filter_map(|m| m.name()).collect();
  (name, all)
}

fn date() -> String {
  // the day on this machine's clock: a log's folder is named by it
  // SAFETY: GetLocalTime fills the struct it is given and keeps nothing
  let t = unsafe {
    let mut t = std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>();
    windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
    t
  };
  format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// What the screensaver played in a timing run: its entries, how many of them it played, each
/// play in turn with what opened, for how long, why it was left, and its frames (`times`: each
/// present, in seconds of the app's clock).
fn saver_summary(s: &ghl_ui::app::saver::Saver, now: f64, times: &[f64]) -> String {
  let mut seen: Vec<usize> = s.played.iter().filter(|p| p.opened).map(|p| p.entry).collect();
  seen.sort_unstable();
  seen.dedup();
  let failed = s.played.iter().filter(|p| !p.opened).count();
  let plays: Vec<String> = s
    .played
    .iter()
    .map(|p| {
      let (until, why) = p.left.unwrap_or((now, "the run ended"));
      let gaps: Vec<f64> = times.windows(2).filter(|w| w[1] > p.from && w[1] <= until).map(|w| (w[1] - w[0]) * 1e3).collect();
      let frames = if gaps.is_empty() {
        String::new()
      } else {
        let late = gaps.iter().filter(|&&g| g > 3.0).count();
        let worst = gaps.iter().copied().fold(0.0, f64::max);
        // of the late ones, those of its first two seconds: the pattern opened and set going
        let early = times.windows(2).filter(|w| w[1] > p.from && w[1] <= (p.from + 2.0).min(until) && (w[1] - w[0]) * 1e3 > 3.0).count();
        format!(
          ", {:.0} fps, {:.2} % over 3 ms ({late}, {early} in its first 2 s), worst {worst:.1} ms",
          gaps.len() as f64 / gaps.iter().sum::<f64>() * 1e3,
          late as f64 / gaps.len() as f64 * 100.0
        )
      };
      let beside = if p.shown.is_empty() {
        String::new()
      } else {
        format!(", beside it {}", p.shown.iter().map(|v| v.name()).collect::<Vec<_>>().join(", "))
      };
      format!(
        "{}{} for {:.0} s, {why}, {} generations on {}{beside}{frames}",
        p.name,
        if p.opened { "" } else { " (not its pattern: it did not open)" },
        until - p.from,
        p.generations.1.saturating_sub(p.generations.0),
        p.holder
      )
    })
    .collect();
  format!("entries {}, played {}, plays {}, not opened {failed}\t{}", s.entries.len(), seen.len(), s.played.len(), plays.join("; "))
}

/// Keep the display on while a universe plays fullscreen (Windows turns it off after its idle
/// time otherwise, and then paces presents at some 64 a second); a paused universe and a window
/// let it sleep (ui/spec.html, Fullscreen and screensaver).
fn keep_display(on: bool) {
  use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
  // SAFETY: a plain Win32 call with flags; ES_CONTINUOUS alone undoes it
  unsafe {
    SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
  }
}

/// Hold the system's timer at a millisecond while a universe plays: Windows' default tick is often
/// 15.6 ms here, and every timed wait in the program and the library would wake on it.
fn hold_timer(on: bool) {
  use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
  static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
  if on == HELD.swap(on, Ordering::SeqCst) {
    return;
  }
  // SAFETY: a plain Win32 call with a period; HELD keeps the request and its release paired
  unsafe {
    if on {
      timeBeginPeriod(1);
    } else {
      timeEndPeriod(1);
    }
  }
}

/// Wake the display for a timing run: Windows turns an idle display off and then presents at
/// some 64 frames a second, whatever the program asks. A nudge of the pointer by nothing is input
/// as Windows counts it, and the display is held on from then.
fn wake_display() {
  use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT};
  let nudge = |dx: i32| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
  let inputs = [nudge(1), nudge(-1)];
  // SAFETY: two plain INPUT records of the size given; SendInput reads them and keeps nothing
  unsafe {
    SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
  }
  keep_display(true);
  hold_timer(true);
}

/// A key of winit's as the keymap reads it: letters by character, punctuation by place.
fn press_of(e: &winit::event::KeyEvent, mods: ModifiersState) -> Option<Press> {
  let m = Mods { ctrl: mods.control_key(), shift: mods.shift_key(), alt: mods.alt_key() };
  let named = |k: &NamedKey| -> Option<Key> {
    Some(match k {
      NamedKey::Space => Key::Space,
      NamedKey::Enter => Key::Enter,
      NamedKey::Escape => Key::Escape,
      NamedKey::Tab => Key::Tab,
      NamedKey::Backspace => Key::Backspace,
      NamedKey::Delete => Key::Delete,
      NamedKey::Insert => Key::Insert,
      NamedKey::Home => Key::Home,
      NamedKey::End => Key::End,
      NamedKey::PageUp => Key::PageUp,
      NamedKey::PageDown => Key::PageDown,
      NamedKey::ArrowLeft => Key::Left,
      NamedKey::ArrowRight => Key::Right,
      NamedKey::ArrowUp => Key::Up,
      NamedKey::ArrowDown => Key::Down,
      NamedKey::F1 => Key::F(1),
      NamedKey::F2 => Key::F(2),
      NamedKey::F3 => Key::F(3),
      NamedKey::F4 => Key::F(4),
      NamedKey::F5 => Key::F(5),
      NamedKey::F6 => Key::F(6),
      NamedKey::F7 => Key::F(7),
      NamedKey::F8 => Key::F(8),
      NamedKey::F9 => Key::F(9),
      NamedKey::F10 => Key::F(10),
      NamedKey::F11 => Key::F(11),
      NamedKey::F12 => Key::F(12),
      _ => return None,
    })
  };
  let by_place = |c: KeyCode| -> Option<char> {
    Some(match c {
      KeyCode::BracketLeft => '[',
      KeyCode::BracketRight => ']',
      KeyCode::Backslash => '\\',
      KeyCode::Quote => '\'',
      KeyCode::Comma => ',',
      KeyCode::Period => '.',
      KeyCode::Equal => '=',
      KeyCode::Minus => '-',
      KeyCode::Semicolon => ';',
      KeyCode::Slash => '/',
      KeyCode::Backquote => '`',
      KeyCode::Digit0 => '0',
      KeyCode::Digit1 => '1',
      KeyCode::Digit2 => '2',
      KeyCode::Digit3 => '3',
      KeyCode::Digit4 => '4',
      KeyCode::Digit5 => '5',
      KeyCode::Digit6 => '6',
      KeyCode::Digit7 => '7',
      KeyCode::Digit8 => '8',
      KeyCode::Digit9 => '9',
      _ => return None,
    })
  };
  let key = match (&e.logical_key, e.physical_key) {
    (WKey::Named(n), _) => named(n)?,
    (_, PhysicalKey::Code(c)) if by_place(c).is_some() => Key::Char(by_place(c)?),
    (WKey::Character(s), _) => {
      let c = s.chars().next()?;
      if c.is_alphabetic() {
        Key::Char(c.to_lowercase().next()?)
      } else {
        Key::Char(c)
      }
    }
    _ => return None,
  };
  Some(Press { key, mods: m, repeat: e.repeat })
}

impl Platform {
  fn shared(&self) -> &Arc<Shared> {
    self.shared.as_ref().expect("the window is open")
  }

  /// Apply a command to the app; the frame's thread draws what it changed.
  fn apply(&mut self, c: Command) {
    let sh = self.shared();
    sh.hand(c);
    sh.kick("a command");
  }

  /// What the app asked of the platform.
  fn requests(&mut self, el: &ActiveEventLoop) {
    let sh = self.shared().clone();
    let reqs: Vec<Request> = std::mem::take(&mut sh.app.lock().expect("lock poisoned").requests);
    let Some(w) = self.window.clone() else { return };
    for r in reqs {
      match r {
        Request::FileDialog(folder) => {
          let proxy = self.proxy.clone();
          let w2 = w.clone();
          std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().add_filter("Patterns and rules", &["rle", "mc", "gz", "rule", "table", "tree"]).set_parent(&*w2);
            if let Some(f) = folder {
              d = d.set_directory(f);
            }
            let _ = proxy.send_event(Wake::Dialog(d.pick_file()));
          });
        }
        Request::SaveDialog(to) => {
          let proxy = self.proxy.clone();
          let w2 = w.clone();
          std::thread::spawn(move || {
            let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // (the kind proposed first: a name typed without an ending takes that one's)
            let mut kinds: [(&str, &[&str]); 2] = [("Run length encoded", &["rle", "rle.gz"]), ("Macrocell", &["mc", "mc.gz"])];
            if name.ends_with(".mc") || name.ends_with(".mc.gz") {
              kinds.reverse();
            }
            let mut d = rfd::FileDialog::new().set_file_name(name).set_parent(&*w2);
            for (kind, endings) in kinds {
              d = d.add_filter(kind, endings);
            }
            if let Some(f) = to.parent() {
              d = d.set_directory(f);
            }
            let _ = proxy.send_event(Wake::SaveTo(d.save_file()));
          });
        }
        Request::FolderDialog(of) => {
          let proxy = self.proxy.clone();
          let w2 = w.clone();
          std::thread::spawn(move || {
            let _ = proxy.send_event(Wake::Folder(of, rfd::FileDialog::new().set_parent(&*w2).pick_folder()));
          });
        }
        Request::Show(at) => show(at),
        Request::Install => {
          let proxy = self.proxy.clone();
          std::thread::spawn(move || drop(proxy.send_event(Wake::Installed(install()))));
        }
        Request::Fullscreen(on) => {
          // on the display the settings name, else the one the window is on
          let monitor = display_named(el, &sh.app.lock().expect("lock poisoned").settings);
          w.set_fullscreen(on.then_some(Fullscreen::Borderless(monitor)));
        }
        Request::Pointer(shown) => w.set_cursor_visible(shown),
        Request::Shot(path) => {
          *sh.shot.lock().expect("lock poisoned") = Some(path);
          sh.kick("a picture asked for");
        }
        Request::Minimize => w.set_minimized(true),
        Request::MaximizeToggle => w.set_maximized(!w.is_maximized()),
        Request::DragWindow => {
          let _ = w.drag_window();
        }
        Request::Of(id, what) => {
          let Some(w) = self.undocked.get(&id).map(|u| &u.window) else { continue };
          match what {
            OwnWindow::Drag => drop(w.drag_window()),
            OwnWindow::Minimize => w.set_minimized(true),
            OwnWindow::MaximizeToggle => w.set_maximized(!w.is_maximized()),
            OwnWindow::Front => {
              w.set_minimized(false);
              w.focus_window();
            }
          }
        }
        Request::Copy(t) => {
          if let Some(s) = &mut self.state {
            s.set_clipboard_text(t);
          }
        }
        Request::Paste => {
          let t = self.state.as_mut().and_then(|s| s.clipboard_text()).unwrap_or_default();
          self.apply(Command::Paste(t));
        }
        Request::Front => {
          if w.is_minimized() == Some(true) {
            w.set_minimized(false);
          }
          if !w.has_focus() {
            w.focus_window();
          }
        }
        Request::Quit => self.quit(el),
      }
    }
  }

  /// A key pressed or let go of in one of the program's windows, and the letters it types.
  fn typed(&mut self, k: &winit::event::KeyEvent) {
    let press = press_of(k, self.mods);
    if k.state != ElementState::Pressed {
      if let Some(p) = press {
        self.apply(Command::KeyUp(p.key));
      }
      return;
    }
    let text = k.text.as_ref().filter(|t| !self.mods.control_key() && !self.mods.alt_key() && t.chars().all(|c| !c.is_control()));
    if press.is_some() || text.is_some() {
      self.apply(Command::Typed(press, text.map(|t| t.to_string())));
    }
  }

  /// Leave: no window is left behind by a stride in flight; the settings are written and the
  /// compiled kernels kept for the next start.
  fn quit(&mut self, el: &ActiveEventLoop) {
    // (first of all: once hidden, a window that Windows minimized does not say so any more, and its place would be that of its icon)
    self.note_place();
    let sh = self.shared().clone();
    for w in self.window.iter().map(|w| &**w).chain(&self.dark) {
      w.set_visible(false);
    }
    self.dark.clear();
    sh.quit.store(true, Ordering::SeqCst);
    sh.kick("the end");
    if let Some(t) = self.frame_thread.take() {
      let _ = t.join();
    }
    for (_, mut u) in self.undocked.drain() {
      u.quit.store(true, Ordering::SeqCst);
      sh.wakes.ring();
      if let Some(t) = u.thread.take() {
        let _ = t.join();
      }
    }
    if let Some(g) = sh.gpu.lock().expect("lock poisoned").as_ref() {
      let _ = g.save_kernels();
    }
    sh.app.lock().expect("lock poisoned").keep_last();
    keep_display(false);
    hold_timer(false);
    el.exit();
  }

  /// Where the window is now, for the next start: but not where the command line put it. A minimized one is off every display, a few pixels large and
  /// not said to be maximized: it keeps the place it had; and so does one that is fullscreen, and goes back to it. One as large as its display is
  /// told by the size it has otherwise, on that display.
  fn note_place(&mut self) {
    let own = self.args.size.is_none() && self.args.display.is_none() && !self.args.configure;
    let Some(w) = self.window.as_ref().filter(|w| own && w.is_minimized() != Some(true) && w.fullscreen().is_none()) else { return };
    let (p, s) = (w.outer_position().unwrap_or_default(), w.inner_size());
    let whole = w.is_maximized();
    let (x, y, wide, high) = if whole { restored(w).unwrap_or((p.x, p.y, s.width, s.height)) } else { (p.x, p.y, s.width, s.height) };
    let now = Some((x, y, wide, high, whole));
    if std::mem::replace(&mut self.place, now) != now {
      if let (Some(sh), Some(now)) = (&self.shared, now) {
        sh.app.lock().expect("lock poisoned").placed_at(now);
      }
    }
  }

  /// egui builds when input came, the scene changed, or egui asked to by now.
  fn maybe_build(&mut self) {
    let Some(sh) = self.shared.clone() else { return };
    if sh.egui_busy.load(Ordering::Acquire) {
      return;
    }
    let due = self.next_ask().is_some_and(|t| Instant::now() >= t);
    let scene_dirty = sh.app.lock().expect("lock poisoned").chrome_dirty;
    if !(self.dirty || due || scene_dirty) {
      return;
    }
    let (Some(w), Some(state)) = (self.window.clone(), self.state.as_mut()) else { return };
    let mut raw = state.take_egui_input(&w);
    raw.time = Some(sh.now());
    let (scene, large) = {
      let mut a = sh.app.lock().expect("lock poisoned");
      (a.build(), a.magnified())
    };
    look::magnify(&mut raw, large);
    self.dirty = false;
    self.next_build = None;
    sh.egui_busy.store(true, Ordering::Release);
    let reset = std::mem::take(&mut self.reset);
    if let Some(j) = &self.jobs {
      let _ = j.send(Job { target: Target::Main, raw, scene: scene.clone(), reset });
    }
    // the undocked panels' windows, from the same scene
    for (id, u) in self.undocked.iter_mut() {
      if u.busy.load(Ordering::Acquire) {
        continue;
      }
      u.next_build = None;
      let mut raw = u.state.take_egui_input(&u.window);
      raw.time = Some(sh.now());
      look::magnify(&mut raw, large);
      u.dirty = false;
      u.busy.store(true, Ordering::Release);
      if let Some(j) = &self.jobs {
        let _ = j.send(Job { target: Target::Panel { id: *id, ctx: u.ctx.clone(), meshes: u.meshes.clone(), busy: u.busy.clone() }, raw, scene: scene.clone(), reset });
      }
    }
  }

  /// The sooner of egui's asks to be built again, over the main window's and the undocked panels'.
  fn next_ask(&self) -> Option<Instant> {
    self.undocked.values().map(|u| u.next_build).chain([self.next_build]).flatten().min()
  }

  /// A window for every undocked panel, and none for a panel docked again; while the screensaver
  /// plays they are away, and no new one is made (one that Windows started never has any).
  fn sync_undocked(&mut self, el: &ActiveEventLoop) {
    let Some(sh) = self.shared.clone() else { return };
    let (board, away, large) = {
      let a = sh.app.lock().expect("lock poisoned");
      (a.settings.board.clone(), a.saver.is_some(), a.magnified())
    };
    // (its head is drawn here, as the main window's strip is: Windows' own has no part in it; and it is no smaller than on the board: what a
    // panel holds is laid out for its least size)
    let head = controls::TitleBar::HIGH;
    let least_of = |id: PanelId| id.min_size().max(vec2(240.0, 120.0));
    let logical = |s: egui::Vec2| LogicalSize::new((s.x * large) as f64, ((s.y + head) * large) as f64);
    // (one given the middle of the main window is there the while)
    let want: Vec<PanelId> = board.panels.iter().filter(|p| p.shown == Shown::Undocked && board.in_middle() != Some(p.id)).map(|p| p.id).collect();
    let gone: Vec<PanelId> = self.undocked.keys().copied().filter(|id| !want.contains(id)).collect();
    for id in gone {
      // (what is held as it goes may be let go of with nobody told: the window that has the keyboard next says what is held then)
      self.mods = Default::default();
      if let Some(mut u) = self.undocked.remove(&id) {
        u.quit.store(true, Ordering::SeqCst);
        sh.wakes.ring();
        if let Some(t) = u.thread.take() {
          let _ = t.join();
        }
      }
    }
    for (id, u) in self.undocked.iter_mut() {
      if u.put_away(away) {
        sh.wakes.ring();
      }
      if std::mem::replace(&mut u.large, large) != large {
        u.window.set_min_inner_size(Some(logical(least_of(*id))));
      }
    }
    if away {
      return;
    }
    for id in want {
      if self.undocked.contains_key(&id) {
        continue;
      }
      let Some(dev) = sh.device.lock().expect("lock poisoned").clone() else { return };
      let place = board.panel(id).place;
      let least = least_of(id);
      let attrs = Window::default_attributes()
        .with_title(format!("GHL: {}", id.name()))
        .with_decorations(false)
        .with_min_inner_size(logical(least))
        .with_inner_size(logical(vec2(place.w, place.h).max(least)));
      let window = match el.create_window(attrs) {
        Ok(w) => w,
        Err(e) => {
          say!("ghl-ui: no window for the {}: {e}", id.name());
          continue;
        }
      };
      let window = Arc::new(window);
      // the surface is made here: the window's handle is the event loop's thread's
      let surface = match dev.instance.create_surface(window.clone()) {
        Ok(s) => s,
        Err(e) => {
          say!("ghl-ui: no surface for the {}'s window: {e}", id.name());
          continue;
        }
      };
      let ctx = egui::Context::default();
      controls::draw::blends_in_linear(&ctx, true);
      let state = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, None);
      let meshes = Arc::new(Mutex::new(None));
      let quit = Arc::new(AtomicBool::new(false));
      let resized = Arc::new(Mutex::new(None));
      let away = Arc::new(AtomicBool::new(false));
      let refreshes = Refreshes::of(handle_of(&window));
      let thread = {
        let (sh, w, m, q, r, a) = (sh.clone(), window.clone(), meshes.clone(), quit.clone(), resized.clone(), away.clone());
        std::thread::Builder::new().name(format!("frames of the {}", id.name())).spawn(move || panel_thread(sh, dev, surface, id, w, refreshes, m, q, r, a)).ok()
      };
      // (the size it was given: what its panel shows is fetched for that)
      let size = window.inner_size().to_logical::<f32>(window.scale_factor());
      self.apply(Command::Panel(PanelCmd::Window(id, vec2(size.width, size.height))));
      self.undocked.insert(id, Undocked { window, ctx, state, meshes, busy: Arc::new(AtomicBool::new(false)), quit, resized, away, thread, large, dirty: true, next_build: None, cursor: None, on_border: false });
      self.dirty = true;
    }
  }

  /// A point of an undocked panel's window, in the main window's points, and whether the main
  /// window is what is there: no undocked panel's window lies over it.
  fn in_main(&self, id: PanelId, at: egui::Pos2) -> Option<(egui::Pos2, bool)> {
    let (u, w) = (&self.undocked.get(&id)?.window, self.window.as_ref()?);
    let (from, to) = (u.inner_position().ok()?, w.inner_position().ok()?);
    let large = self.undocked.get(&id)?.large as f64;
    let (x, y) = (from.x as f64 + at.x as f64 * large * u.scale_factor(), from.y as f64 + at.y as f64 * large * u.scale_factor());
    let covered = self.undocked.values().any(|o| {
      let s = o.window.inner_size();
      o.window.inner_position().is_ok_and(|p| (p.x as f64..(p.x as f64 + s.width as f64)).contains(&x) && (p.y as f64..(p.y as f64 + s.height as f64)).contains(&y))
    });
    let s = w.scale_factor() * large;
    Some((egui::pos2(((x - to.x as f64) / s) as f32, ((y - to.y as f64) / s) as f32), !covered))
  }

  /// A resize from the window's edge.
  fn edge(&self, w: &Window) -> Option<ResizeDirection> {
    edge(w, self.cursor)
  }
}

/// The edge of `w` the pointer at `cursor` is on, where the window has no frame of Windows' own to be sized by.
fn edge(w: &Window, cursor: Option<PhysicalPosition<f64>>) -> Option<ResizeDirection> {
  let p = cursor?;
  if w.is_maximized() || w.fullscreen().is_some() || !w.is_resizable() {
    return None;
  }
  let s = w.inner_size();
  const E: f64 = 6.0;
  let (l, r, t, b) = (p.x < E, p.x > s.width as f64 - E, p.y < E, p.y > s.height as f64 - E);
  Some(match (l, r, t, b) {
    (true, _, true, _) => ResizeDirection::NorthWest,
    (_, true, true, _) => ResizeDirection::NorthEast,
    (true, _, _, true) => ResizeDirection::SouthWest,
    (_, true, _, true) => ResizeDirection::SouthEast,
    (true, ..) => ResizeDirection::West,
    (_, true, ..) => ResizeDirection::East,
    (_, _, true, _) => ResizeDirection::North,
    (_, _, _, true) => ResizeDirection::South,
    _ => return None,
  })
}

/// egui's thread: a job in, a build out, for the main window or an undocked panel's.
fn egui_thread(ctx: egui::Context, rx: mpsc::Receiver<Job>, sh: Arc<Shared>, proxy: EventLoopProxy<Wake>, mono: Option<Vec<u8>>) {
  // it holds the lock of the meshes the frame's thread takes, if only for a moment, and the
  // panels it builds should keep up with the frames
  above_normal();
  let mut chromes: HashMap<Option<PanelId>, Chrome> = HashMap::new();
  // (of the main window's: an undocked panel's window comes back to the board when the device is lost)
  let mut sent = textures::Sent::default();
  for job in rx {
    let (key, c) = match &job.target {
      Target::Main => (None, ctx.clone()),
      Target::Panel { id, ctx, .. } => (Some(*id), ctx.clone()),
    };
    let chrome = chromes.entry(key).or_insert_with(|| Chrome::new(mono.clone()));
    // (egui builds a frame twice where something was not as large as it thought, the second time without the events: what a person did is told
    // by the first)
    let (mut outcome, mut intents) = (None, Vec::new());
    let t_build = Instant::now();
    let full = c.run_ui(job.raw, |ui| {
      let mut out = match key {
        None => chrome.ui(ui, &job.scene),
        Some(id) => chrome.panel_window(ui, &job.scene, id),
      };
      intents.append(&mut out.intents);
      outcome = Some(out);
    });
    let out = outcome.unwrap_or_default();
    let prims = join::joined(c.tessellate(full.shapes, full.pixels_per_point), full.pixels_per_point);
    if MEASURING.load(Ordering::Relaxed) {
      EGUI_BUILDS.lock().expect("lock poisoned").push(t_build.elapsed().as_secs_f32() * 1e3);
    }
    let repaint = full.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |o| o.repaint_delay);
    // (what the visuals are laid out with, for the app to read their marks by)
    {
      let mut a = sh.app.lock().expect("lock poisoned");
      if key.is_none() && a.wants_faces() {
        a.take_faces(&out.faces);
      }
      a.page_wired(key, !out.wires.dashes.is_empty());
      a.page_per(key, out.per);
    }
    let (mut textures, mut whole) = (full.textures_delta, job.reset);
    if key.is_none() {
      sent.note(&textures);
      if job.reset {
        let free = std::mem::take(&mut textures.free);
        textures.clear();
        textures = sent.whole();
        textures.free = free;
      }
    }
    let (slot, busy) = match &job.target {
      Target::Main => (None, None),
      Target::Panel { meshes, busy, .. } => (Some(meshes.clone()), Some(busy.clone())),
    };
    {
      let mut g = match &slot {
        None => sh.meshes.lock().expect("lock poisoned"),
        Some(m) => m.lock().expect("lock poisoned"),
      };
      // a build the frame's thread has not taken: its textures go on with this one
      if let Some(mut old) = g.take() {
        whole |= old.whole;
        let mut t = std::mem::take(&mut old.textures);
        t.append(textures);
        textures = t;
      }
      *g = Some(Meshes { prims, textures, whole, ppp: full.pixels_per_point, slots: out.slots, faces: out.faces, lamps: out.lamps, gaps: out.gaps, wires: out.wires });
    }
    match busy {
      None => {
        sh.egui_busy.store(false, Ordering::Release);
        sh.wakes.built();
      }
      Some(b) => {
        b.store(false, Ordering::Release);
        sh.wakes.ring();
      }
    }
    let controls = if key.is_none() { out.controls } else { Vec::new() };
    let _ = proxy.send_event(Wake::Built(Box::new(Built { target: key, platform: full.platform_output, intents, controls, repaint })));
  }
}

/// The surface and what draws on it: egui and the universe into the scene, the scene through the
/// last pass to the swapchain.
struct Gpu {
  surface: wgpu::Surface<'static>,
  device: wgpu::Device,
  queue: wgpu::Queue,
  config: wgpu::SurfaceConfiguration,
  /// the swapchain's formats: scRGB where the surface offers it, and the one without HDR
  hdr_format: Option<wgpu::TextureFormat>,
  sdr_format: wgpu::TextureFormat,
  /// the swapchain is scRGB (half floats, the scene's format): with no glow to spread, egui and
  /// the universe draw straight into it
  float: bool,
  /// the surface offers HDR10: ten bits a primary, BT.2100's perceptual quantizer
  pq: bool,
  /// the swapchain takes light past paper white (HDR10, or scRGB)
  hdr: bool,
  /// the surface can show the newest of more frames than the display has refreshes, and the swapchain does (`view.cap`)
  mailbox: bool,
  past: bool,
  /// this frame copied its passes' times out (a timing run)
  timing_copied: bool,
  renderer: egui_wgpu::Renderer,
  post: Post,
  prims: Vec<egui::ClippedPrimitive>,
  ppp: f32,
  to_free: Vec<egui::TextureId>,
  /// the surface took `config`: no frame is asked of it until it has ([`Gpu::apply`])
  configured: bool,
  /// the window has a pixel to draw into: minimized it has none
  sized: bool,
  /// it was made anew after a loss, and waits for the build that has every texture of egui's
  bare: bool,
}

/// Whether a surface can be given more frames than the display has refreshes and show the newest at each, whole.
fn shows_the_newest(caps: &wgpu::SurfaceCapabilities) -> bool {
  caps.present_modes.contains(&wgpu::PresentMode::Mailbox)
}

/// How often a refused configuration of the surface is tried again in one go, a millisecond
/// apart, before the frame's loop takes it up again on its next turn.
const CONFIGURE_TRIES: u32 = 50;

/// The surface configured (its tries, [`Gpu::apply`]) with every submission to the device held off
/// meanwhile: ghl's, from any of its threads (`ghl::GpuContext::hold_submits`), and the program's
/// own (`gpu::hold_submits`). On Vulkan a configuration that wgpu takes waits for the whole device
/// to be idle (`vkDeviceWaitIdle`, as wgpu-hal releases the old swapchain), which no other thread
/// may submit or present during, and wgpu-core only checks beforehand that the queue is empty: a
/// window resized while the universe ran at full speed configured the surface again and again with
/// the engines submitting meanwhile, tries by the dozen, then the device lost and the program
/// brought down (2026-12-18, 32x32 movie.mc). Held, a configuration is taken at its first try.
fn configure_alone(gpu: &mut Gpu) -> bool {
  let _ghl = ghl::GpuContext::hold_submits();
  let _own = gpu::hold_submits();
  gpu.apply()
}

impl Gpu {
  fn new(surface: wgpu::Surface<'static>, adapter: &wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue, size: PhysicalSize<u32>) -> Gpu {
    let caps = surface.get_capabilities(adapter);
    let sdr_format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb)).unwrap_or(caps.formats[0]);
    let hdr_format = egui_wgpu::preferred_hdr_framebuffer_format(&caps);
    let pq = caps.format_capabilities.iter().any(|f| f.format == wgpu::TextureFormat::Rgb10a2Unorm && f.color_spaces.contains(wgpu::SurfaceColorSpaces::BT2100_PQ));
    let mailbox = shows_the_newest(&caps);
    let config = wgpu::SurfaceConfiguration {
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
      format: sdr_format,
      color_space: wgpu::SurfaceColorSpace::Srgb,
      width: size.width.max(1),
      height: size.height.max(1),
      present_mode: wgpu::PresentMode::Fifo,
      desired_maximum_frame_latency: 1,
      alpha_mode: wgpu::CompositeAlphaMode::Opaque,
      view_formats: vec![],
    };
    // egui and the universe draw in linear light into a scene of half floats, whatever the swapchain
    let mut renderer = egui_wgpu::Renderer::new(&device, post::SCENE, egui_wgpu::RendererOptions { dithering: false, ..Default::default() });
    let mut res = Resources::new(&device, post::SCENE, 1.0);
    res.let_go = Some(frames_let_go().clone());
    renderer.callback_resources.insert(res);
    let post = Post::new(&device, [config.width, config.height]);
    let mut g = Gpu {
      surface,
      device,
      queue,
      config,
      hdr_format,
      sdr_format,
      float: false,
      pq,
      hdr: false,
      mailbox,
      past: false,
      timing_copied: false,
      renderer,
      post,
      prims: Vec::new(),
      ppp: 1.0,
      to_free: Vec::new(),
      configured: false,
      sized: size.width > 0 && size.height > 0,
      bare: false,
    };
    g.configure(false, false);
    g
  }

  /// The swapchain for HDR output on or off, configured at the frame's next turn: on, HDR10 where the surface offers it (ten bits a
  /// primary, BT.2100's perceptual quantizer: measured, it presents in time more often than half
  /// floats, ui/spec.html Lessons), else scRGB; off, sRGB. And for a frame a refresh at the most, or for more (`past`): of those
  /// each refresh shows the newest, whole, with a third image to draw into while one is shown and one waits.
  fn configure(&mut self, hdr: bool, past: bool) {
    let (format, space) = match (hdr, self.pq, self.hdr_format) {
      (true, true, _) => (wgpu::TextureFormat::Rgb10a2Unorm, wgpu::SurfaceColorSpace::Bt2100Pq),
      (true, false, Some(f)) => (f, wgpu::SurfaceColorSpace::ExtendedSrgbLinear),
      _ => (self.sdr_format, wgpu::SurfaceColorSpace::Srgb),
    };
    self.config.format = format;
    self.config.color_space = space;
    self.float = format == post::SCENE;
    self.hdr = space != wgpu::SurfaceColorSpace::Srgb;
    self.past = past;
    (self.config.present_mode, self.config.desired_maximum_frame_latency) = if past && self.mailbox { (wgpu::PresentMode::Mailbox, 2) } else { (wgpu::PresentMode::Fifo, 1) };
    // (configured at the frame's next turn, [`configure_alone`])
    self.configured = false;
  }

  /// The surface's new size, configured at the frame's next turn ([`configure_alone`]).
  fn resize(&mut self, size: PhysicalSize<u32>) {
    // (one with no pixel is left as it was: its surface is not configured, and no frame is asked of it, until it has a size again)
    self.sized = size.width > 0 && size.height > 0;
    if !self.sized {
      return;
    }
    self.config.width = size.width;
    self.config.height = size.height;
    self.configured = false;
    self.post.resize(&self.device, [self.config.width, self.config.height]);
  }

  /// Configure the surface with `config`, trying again where wgpu refuses: it waits for the
  /// device to be idle first and refuses ("Failed to wait for GPU to come idle") if another
  /// thread submitted meanwhile, as the session's does when it makes the frames on this device.
  /// Called with every submission held off ([`configure_alone`]). A surface never configured
  /// makes wgpu panic when a frame is asked of it (batch 8,
  /// research/logs/2026-12-08/reclaim-keep), so `configured` says whether it took this one.
  fn apply(&mut self) -> bool {
    let mut why = None;
    for attempt in 0..CONFIGURE_TRIES {
      let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
      self.surface.configure(&self.device, &self.config);
      match pollster::block_on(scope.pop()) {
        None => {
          if attempt > 0 {
            say!(
              "ghl-ui: the surface took its configuration at try {} ({})",
              attempt + 1,
              why.map_or_else(String::new, |e: wgpu::Error| e.to_string().lines().last().unwrap_or("").trim().to_string())
            );
          }
          self.configured = true;
          return true;
        }
        Some(e) => {
          why = Some(e);
          std::thread::sleep(Duration::from_millis(1));
        }
      }
    }
    say!("ghl-ui: the surface refused its configuration {CONFIGURE_TRIES} times: {}", why.map_or_else(String::new, |e| e.to_string()));
    self.configured = false;
    false
  }

  /// The window's next texture to draw into, the surface configured first where it is to be. None: it was out of date, and is configured
  /// anew at the next asking; or what failed, where that says that the device may be gone.
  fn texture(&mut self) -> Result<wgpu::SurfaceTexture, Option<String>> {
    if !self.configured && !configure_alone(self) {
      return Err(Some("the surface refused its configuration".to_string()));
    }
    match self.surface.get_current_texture() {
      wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Ok(f),
      wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
        self.resize(PhysicalSize::new(self.config.width, self.config.height));
        Err(None)
      }
      other => Err(Some(format!("the surface failed: {other:?}"))),
    }
  }

  /// egui's new build: its textures, its meshes uploaded once.
  fn take(&mut self, m: Meshes, enc: &mut wgpu::CommandEncoder, paper: f32) -> Vec<wgpu::CommandBuffer> {
    // (egui's colours are written as so many times paper white with its buffers)
    self.renderer.set_paper_white(paper);
    let mut m = m;
    let (prims, mut textures, ppp, slots, faces, lamps) =
      (std::mem::take(&mut m.prims), std::mem::take(&mut m.textures), m.ppp, std::mem::take(&mut m.slots), std::mem::take(&mut m.faces), std::mem::take(&mut m.lamps));
    for (id, deltas) in &textures.set {
      for d in deltas {
        // a part of a texture this renderer never had (a device made anew): the whole comes
        if d.pos.is_some() && self.renderer.texture(id).is_none() {
          continue;
        }
        self.renderer.update_texture(&self.device, &self.queue, *id, d);
      }
    }
    // (egui's renderer passes over a mesh whose texture it has not, and tells a log nobody reads)
    let bare = prims.iter().filter(|p| matches!(&p.primitive, egui::epaint::Primitive::Mesh(m) if self.renderer.texture(&m.texture_id).is_none())).count();
    if bare > 0 {
      say!("ghl-ui: {bare} of the chrome's draws have no texture on the device, and are not drawn");
    }
    let atlas_new = textures.set.iter().any(|(id, _)| *id == egui::TextureId::default());
    let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [self.config.width, self.config.height], pixels_per_point: ppp };
    let cmds = self.renderer.update_buffers(&self.device, &self.queue, enc, &prims, &sd);
    let mut res = self.renderer.callback_resources.remove::<Resources>().expect("the program's resources");
    if atlas_new || res.faces.is_empty() {
      res.bind_atlas(&self.device, &self.renderer);
    }
    res.slots = slots;
    res.faces = faces;
    res.builds += 1;
    res.lamps = lamps;
    res.gaps = std::mem::take(&mut m.gaps);
    res.wires = std::mem::take(&mut m.wires);
    self.renderer.callback_resources.insert(res);
    self.prims = prims;
    self.ppp = ppp;
    self.to_free.extend(std::mem::take(&mut textures.free));
    // applied: the delta is told so before it goes
    textures.clear();
    cmds
  }

  /// egui's meshes and the universe into `view`, the chrome's halo made first.
  fn render(&mut self, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [self.config.width, self.config.height], pixels_per_point: self.ppp };
    gpu::chrome_halo(&mut self.renderer, &self.device, &self.queue, enc, &mut self.prims, &sd, Some(frames_clock()));
    let set = self.renderer.callback_resources.get::<Resources>().and_then(|r| r.timing.as_ref()).map(|t| t.set.clone());
    let mut pass = enc
      .begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("the window"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
          view,
          depth_slice: None,
          resolve_target: None,
          ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        timestamp_writes: set.as_ref().map(|q| wgpu::RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: Some(4), end_of_pass_write_index: Some(5) }),
        ..Default::default()
      })
      .forget_lifetime();
    self.renderer.render(&mut pass, &self.prims, &sd);
  }

  /// The frame into `target`: straight into an scRGB swapchain where there is no glow to
  /// spread, else into the scene, and the scene through the last pass.
  fn draw(&mut self, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, post: &PostParams) {
    if self.float && (post.glow <= 0.0 || post.chrome.is_empty()) {
      self.render(enc, target);
      return;
    }
    let scene = self.post.scene_view().clone();
    self.render(enc, &scene);
    let set = self.renderer.callback_resources.get::<Resources>().and_then(|r| r.timing.as_ref()).map(|t| t.set.clone());
    self.post.run_timed(&self.device, &self.queue, enc, target, self.config.format, post, set.as_ref());
    // the frame's times out, now and then
    let mut res = self.renderer.callback_resources.remove::<Resources>().expect("the program's resources");
    if let Some(t) = &mut res.timing {
      self.timing_copied = t.resolve(enc);
    }
    self.renderer.callback_resources.insert(res);
  }

  /// What is on screen, as the last pass leaves it in scRGB: a PNG in standard range at `path`,
  /// and with HDR on a Radiance file in the display's range beside it.
  fn shot(&mut self, post: &PostParams, path: &std::path::Path, hdr: bool) -> Result<(), String> {
    let (w, h) = (self.config.width, self.config.height);
    let tex = self.device.create_texture(&wgpu::TextureDescriptor {
      label: Some("a picture of the screen"),
      size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
      mip_level_count: 1,
      sample_count: 1,
      dimension: wgpu::TextureDimension::D2,
      format: post::SCENE,
      usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
      view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let row = (w * 8).div_ceil(256) * 256;
    let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
      label: Some("a picture of the screen"),
      size: (row * h) as u64,
      usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
      mapped_at_creation: false,
    });
    let mut enc = self.device.create_command_encoder(&Default::default());
    // the frame again into the scene, then in scRGB as it is, held under the peak: the standard
    // range is made from it here
    let scene = self.post.scene_view().clone();
    self.render(&mut enc, &scene);
    let p = PostParams { hdr: true, refresh: true, ..post.clone() };
    self.post.run(&self.device, &self.queue, &mut enc, &view, post::SCENE, &p);
    enc.copy_texture_to_buffer(
      wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
      wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
      wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    gpu::submit(&self.queue, [enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    let data = buf.slice(..).get_mapped_range().map_err(|e| format!("{e:?}"))?;
    let mut rgb = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
      for x in 0..w {
        let o = (y * row + x * 8) as usize;
        let c = |k: usize| f16(u16::from_le_bytes([data[o + 2 * k], data[o + 2 * k + 1]]));
        rgb.push([c(0), c(1), c(2)]);
      }
    }
    drop(data);
    buf.unmap();
    let png = post::standard_range(&rgb, post.paper);
    files::write_png(path, w, h, &png)?;
    if hdr {
      files::write_hdr(&path.with_extension("hdr"), w, h, &rgb)?;
    }
    Ok(())
  }
}

/// A half float, as its bits.
fn f16(b: u16) -> f32 {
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

/// The display the surface shows on, as Windows says it, with the names of every display.
fn display_of(surface: &wgpu::Surface, adapter: &wgpu::Adapter, monitors: &(String, Vec<String>)) -> Display {
  let info = surface.display_hdr_info(adapter);
  let lum = info.luminance.unwrap_or_default();
  let caps = surface.get_capabilities(adapter);
  let sdr_white = lum.sdr_white_nits.filter(|&n| n > 0.0).unwrap_or(80.0);
  let peak = lum.max_nits.filter(|&n| n > 0.0).unwrap_or(sdr_white);
  let hdr = egui_wgpu::preferred_hdr_framebuffer_format(&caps).is_some() && info.coarse.and_then(|c| c.high_dynamic_range) != Some(false) && peak > sdr_white + 1.0;
  Display {
    hdr,
    peak,
    full_frame: lum.max_full_frame_nits.filter(|&n| n > 0.0).unwrap_or(peak),
    sdr_white,
    bits: info.bits_per_color,
    past: shows_the_newest(&caps),
    name: monitors.0.clone(),
    all: monitors.1.clone(),
  }
}

/// The chrome's rectangles in pixels, which the instruments' glow comes from: the strip and the
/// panels drawn (in the clean view, the screensaver's visuals).
fn chrome_rects(a: &App) -> Vec<[f32; 4]> {
  let s = a.scale;
  a.glow_rects().into_iter().map(|r| [r.min.x * s, r.min.y * s, r.max.x * s, r.max.y * s]).collect()
}

/// The thread large frames are dropped on, out of the frame's way (`compose::gpu::let_go`).
fn frames_let_go() -> &'static mpsc::Sender<Arc<ghl::live::Frame>> {
  static LATER: std::sync::OnceLock<mpsc::Sender<Arc<ghl::live::Frame>>> = std::sync::OnceLock::new();
  LATER.get_or_init(|| {
    let (tx, rx) = mpsc::channel::<Arc<ghl::live::Frame>>();
    std::thread::Builder::new().name("frames let go".into()).spawn(move || rx.into_iter().for_each(drop)).expect("a thread to drop frames on");
    tx
  })
}

/// The calling thread above normal priority: over the engines' threads and other programs' of
/// normal priority, under the frame's thread (`THREAD_PRIORITY_HIGHEST`).
fn above_normal() {
  use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
  // SAFETY: the calling thread's pseudo-handle and a priority; a failure leaves it as it was
  unsafe {
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
  }
}

/// The faults a test asks of the frame's thread, from the command line.
#[derive(Clone, Copy, Debug, Default)]
struct Faults {
  /// the device destroyed this many seconds in (`--lose-after`)
  lose_after: Option<f64>,
  /// the thread failing this many seconds in (`--frames-fault`)
  frames: Option<(FramesFault, f64)>,
}

/// The whole program below normal priority: whatever else is at work goes first.
fn below_normal() {
  use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS};
  // SAFETY: the program's own pseudo-handle and a priority; a failure leaves it as it was
  unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) };
}

/// No method of input comes with a window of the program's: a screensaver takes no words, and on the desktop of its own that Windows gives one
/// which asks for a password after it, the mark of such a method would stand over the picture.
fn no_input_method() {
  // SAFETY: it takes a number, here that of every thread of the program, and is called before there is a window; a failure leaves it as it was
  unsafe { windows_sys::Win32::UI::Input::Ime::ImmDisableIME(u32::MAX) };
}

/// The program does not start: what it was started with is wrong, and `why` is a sentence without its full stop.
fn refused(why: &str) -> ! {
  crate::terminal::ends(why, &format!("GHL has not started. {why}."), None);
  std::process::exit(EXIT_REFUSED);
}

/// The exit code of a program asked for a display there is not.
const EXIT_NO_DISPLAY: i32 = 2;
/// Of one started with arguments that are wrong.
const EXIT_REFUSED: i32 = 6;
/// The exit code of a program whose frame's thread ended while it was not leaving, and how that ended where it was a fault.
const EXIT_FRAMES_GONE: i32 = 3;
const PANICKED: &str = "panicked";
/// The exit code of a timing run in which no frame came for [`NO_FRAME_FOR`], with one to draw.
const EXIT_NO_FRAMES: i32 = 4;
/// The exit code of a program for which no graphics card has a device.
const EXIT_NO_DEVICE: i32 = 5;
/// A timing run's warm-up ends once it has played a second and shows generation 2^31 or more
/// (two of the recursion's strides of 2^30), as the library's bench has it
/// (ghl/examples/reclaimbench.rs), or after this many seconds whatever it shows (unless
/// `--settle-at-most` says otherwise).
const SETTLE_AT_MOST: f64 = 60.0;

/// A timing run in which no frame was presented for this long, and which has not come to its end, is ended ([`watch_frames`]), in seconds.
const NO_FRAME_FOR: f64 = 10.0;

/// On the frame's thread, dropped however it ends: if the program is not leaving, the event
/// loop is told, and ends the program with [`EXIT_FRAMES_GONE`].
struct FramesGone {
  sh: Arc<Shared>,
  proxy: EventLoopProxy<Wake>,
}

impl Drop for FramesGone {
  fn drop(&mut self) {
    if !self.sh.quit.load(Ordering::SeqCst) {
      let how = if std::thread::panicking() { PANICKED } else { "returned" };
      let _ = self.proxy.send_event(Wake::FramesGone(how.to_string()));
    }
  }
}

/// The keys of a step of the hand: a character each, the one after a `^` with Ctrl held.
fn pressed(keys: &str) -> Vec<Press> {
  let mut of = keys.chars();
  std::iter::from_fn(|| match of.next()? {
    '^' => of.next().map(|c| Press::new(Key::Char(c), Mods::CTRL)),
    c => Some(Press::ch(c)),
  })
  .collect()
}

/// How long after the last step of the hand the window is taken to be at rest, in seconds. (A step that begins a replay is
/// given a longer wait after it.)
const LEFT_ALONE_AFTER: f64 = 4.0;

/// `--rest`: the steps done, the window left alone, and the frames it presents in `secs`, its own and its panels', between two
/// lines on standard error; then the program ends.
fn left_alone(sh: &Shared, proxy: &EventLoopProxy<Wake>, steps: &[Step], secs: f64) {
  let wait = |s: f64| std::thread::sleep(Duration::from_secs_f64(s));
  wait(1.0);
  for s in steps {
    let cs = match s {
      Step::Wait(t) => {
        wait(*t);
        continue;
      }
      Step::Do(a, None) => vec![Command::act(a)],
      Step::Do(a, Some(v)) => vec![Command::value(a, v)],
      Step::Keys(k) => pressed(k).into_iter().map(Command::Key).collect(),
    };
    for c in cs {
      sh.hand(c);
    }
    sh.kick("the hand");
  }
  wait(LEFT_ALONE_AFTER);
  let frames = || (sh.frames.load(Ordering::Relaxed), sh.panel_frames.load(Ordering::Relaxed));
  let from = frames();
  say!("ghl-ui: left alone\tafter {} frames", from.0);
  sh.alone.store(true, Ordering::Relaxed);
  wait(secs);
  sh.alone.store(false, Ordering::Relaxed);
  let to = frames();
  say!("ghl-ui: rested\t{}\tframes, its panels' windows\t{}\tin {secs} s", to.0 - from.0, to.1 - from.1);
  // (whoever watches its threads from outside reads them before they end)
  wait(0.5);
  let _ = proxy.send_event(Wake::Done);
}

/// A timing run ends the program with [`EXIT_NO_FRAMES`] if no frame is presented for
/// [`NO_FRAME_FOR`], in its warm-up as in its measured stretch: from a thread of its own, since
/// the frame's thread may be the one that is stuck, and the event loop would wait for it to leave.
/// Over a run that can go no further (its last generation, the universe's edge) there is none to present, and it goes on to its time.
fn watch_frames(sh: Arc<Shared>) {
  let _ = std::thread::Builder::new().name("frames' watch".into()).spawn(move || {
    let mut seen = Watched::from(sh.now(), sh.frames.load(Ordering::Relaxed));
    // until the program leaves: the warm-up's length is not known beforehand
    while !sh.quit.load(Ordering::SeqCst) {
      std::thread::sleep(Duration::from_millis(250));
      let n = sh.frames.load(Ordering::Relaxed);
      if seen.stuck(sh.now(), n, &sh.wakes) >= NO_FRAME_FOR && !sh.quit.load(Ordering::SeqCst) {
        say!("ghl-ui: no frame for {NO_FRAME_FOR} s in the timing run, after {n} frames; leaving");
        std::process::exit(EXIT_NO_FRAMES);
      }
    }
  });
}

/// A timing run's longest gap between two frames, and where its time went (ms).
#[derive(Clone, Copy, Debug)]
struct WorstFrame {
  gap: f32,
  /// from the frame before to the start of this one's work: the top of the loop
  before: f32,
  /// this frame's sections (`PROF`)
  sections: [f32; 10],
  /// the seconds into the measured stretch it ended at
  at: f32,
}

/// Where the frames' thread asks to stand among the machine's threads.
#[derive(Clone, Copy, Debug)]
struct FramesPlace {
  /// in MMCSS's task "Games" as well as at the highest priority
  mmcss: bool,
  /// its priority within the task, where not the task's own: `AVRT_PRIORITY`, and its name
  priority: Option<(i32, &'static str)>,
}

/// A priority within an MMCSS task by its name (`AVRT_PRIORITY`).
fn mmcss_priority(name: &'static str) -> (i32, &'static str) {
  use windows_sys::Win32::System::Threading::{AVRT_PRIORITY_CRITICAL, AVRT_PRIORITY_HIGH, AVRT_PRIORITY_LOW, AVRT_PRIORITY_NORMAL};
  let at = match name {
    "low" => AVRT_PRIORITY_LOW,
    "high" => AVRT_PRIORITY_HIGH,
    "critical" => AVRT_PRIORITY_CRITICAL,
    _ => AVRT_PRIORITY_NORMAL,
  };
  (at, name)
}

/// The calling thread in the multimedia class scheduler's task "Games" while this lives
/// (`AvSetMmThreadCharacteristicsW`; no rights needed): the scheduler runs it in the realtime
/// range for most of each of its periods, the rest left to the other threads. Left when dropped,
/// on the thread that joined.
struct Games {
  handle: windows_sys::Win32::Foundation::HANDLE,
}

impl Games {
  /// Join; `None` where the scheduler refuses, its reason written to standard error.
  fn join() -> Option<Games> {
    use windows_sys::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
    let task: Vec<u16> = "Games\0".encode_utf16().collect();
    let mut index = 0u32;
    // SAFETY: a NUL-terminated UTF-16 task name, and a u32 the call writes the task's index to
    let handle = unsafe { AvSetMmThreadCharacteristicsW(task.as_ptr(), &mut index) };
    if handle.is_null() {
      say!("ghl-ui: the frames' thread could not join MMCSS's task \"Games\" ({}); it stays at the highest priority alone", std::io::Error::last_os_error());
      return None;
    }
    Some(Games { handle })
  }

  /// The thread's priority within the task (`AvSetMmThreadPriority`); the task's own until set.
  fn set_priority(&self, priority: i32) -> std::io::Result<()> {
    use windows_sys::Win32::System::Threading::AvSetMmThreadPriority;
    // SAFETY: the handle this thread's join was given, and one of AVRT_PRIORITY's values
    if unsafe { AvSetMmThreadPriority(self.handle, priority) } == 0 {
      Err(std::io::Error::last_os_error())
    } else {
      Ok(())
    }
  }
}

impl Drop for Games {
  fn drop(&mut self) {
    use windows_sys::Win32::System::Threading::AvRevertMmThreadCharacteristics;
    // SAFETY: the handle AvSetMmThreadCharacteristicsW gave this thread, given back once
    unsafe {
      AvRevertMmThreadCharacteristics(self.handle);
    }
  }
}

/// How long the generation stood still in a timing run: the longest time in ms from a present
/// that shows a generation to the first present after it that shows another, and how many such
/// times were over 20 ms. `at` and `shown` are each present's time and generation.
fn stills(at: &[Instant], shown: &[u64]) -> (f64, usize) {
  let mut longest = 0.0f64;
  let mut over_20 = 0;
  let mut since: Option<(Instant, u64)> = None;
  for (&t, &g) in at.iter().zip(shown) {
    match since {
      Some((_, g0)) if g0 == g => {}
      Some((t0, _)) => {
        let ms = (t - t0).as_secs_f64() * 1e3;
        longest = longest.max(ms);
        over_20 += usize::from(ms > 20.0);
        since = Some((t, g));
      }
      None => since = Some((t, g)),
    }
  }
  (longest, over_20)
}

/// The frame's thread.
fn frame_thread(sh: Arc<Shared>, mut gpu: Gpu, window: Arc<Window>, proxy: EventLoopProxy<Wake>, measure: Option<f64>, faults: Faults, place: FramesPlace) {
  // told to the event loop however the thread ends, a panic included, unless the program is
  // leaving: a window without frames over a session at full speed is the worst way to fail
  let _gone = FramesGone { sh: sh.clone(), proxy: proxy.clone() };
  if measure.is_some() {
    watch_frames(sh.clone());
  }
  // above the engines' threads: a stride at full speed keeps every core busy, and a frame that
  // waits for a core is late
  {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
    // SAFETY: the calling thread's pseudo-handle and a priority; a failure leaves it as it was
    unsafe {
      SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
  }
  // in the multimedia class scheduler as well, unless asked not to, for as long as the thread
  // runs: where every core is busy, at the highest priority alone frames came 21 and 30 ms late,
  // in it none over 5.7 ms (batch 8, research/logs/2026-12-08/reclaim-keep)
  let _games = if place.mmcss {
    let joined = Games::join();
    let mut class = if joined.is_some() { "highest, in MMCSS Games".to_string() } else { "highest, MMCSS refused".to_string() };
    // and above the task's other threads, if asked: the engine's are in it too
    if let (Some(g), Some((priority, name))) = (&joined, place.priority) {
      match g.set_priority(priority) {
        Ok(()) => class.push_str(&format!(", {name}")),
        Err(e) => {
          say!("ghl-ui: the frames' thread could not take the priority {name} in MMCSS's task ({e}); it keeps the task's own");
          class.push_str(&format!(", {name} refused"));
        }
      }
    }
    *sh.frames_class.lock().expect("lock poisoned") = class;
    joined
  } else {
    None
  };
  let mut lose_after = faults.lose_after;
  let mut failures = 0u32;
  // the frames given up in a row, the window having given nothing to draw them into
  let mut given_up = 0u32;
  let mut icons: (Option<String>, Option<Arc<app::light::IconUpload>>) = (None, None);
  let mut display = false;
  let mut measure_from: Option<Instant> = None;
  let mut measured_holder: Option<ghl::EngineKind> = None;
  // the timing run: when it settled, and whether it is over
  let mut settled_at: Option<Instant> = None;
  // the zoom plan's next step, and the second being counted for its line: which second of the
  // measured stretch, its frames, and the generation shown at its first
  let mut plan_at = 0usize;
  let mut this_second: Option<(u64, u32, u64)> = None;
  let mut measure_done = false;
  // `--bench`: the second being counted (which, its frames, its latest in ms, the ms waited
  // with nothing new to draw), the frame
  // before, since when the generation shown stands and the longest it stood in this second, and
  // the next power of two the generations run have to reach
  let mut bench_second: Option<(u64, u32, f64, f64)> = None;
  let mut bench_prev: Option<Instant> = None;
  let mut bench_still: Option<(Instant, u64, f64)> = None;
  let mut bench_pow = 0u32;
  // the timing run's frame presented last, and its longest gap so far
  let mut last_present: Option<Instant> = None;
  let mut worst_gap = 0f32;
  // `--rates`: whether the page was asked to measure
  let mut rates_asked = false;
  let mut refreshes = Refreshes::of(sh.hwnd);
  let mut display_check = true;
  // the frame presented last, when the thread last woke from a wait with nothing new to draw
  // since, and the time waited so (`Shared::late`, `Shared::idle_us`)
  let mut prev_present: Option<Instant> = None;
  let mut woke: Option<Instant> = None;
  let mut idle = Duration::ZERO;
  // the waits for the app's lock since the frame presented last, outside a frame's work: part of
  // the next frame's lateness where that runs from the frame before (`probe.cause`)
  let mut held = Duration::ZERO;
  // what is on screen, and how long it stays awake with nothing new to draw
  let mut looks = Looks::default();
  looks.woken(sh.now());
  // what paces the frames, as of the last look at the app, and when the next is due where that is not the display (`view.cap`)
  let mut paced = Paced::Display;
  let mut due = Due::default();
  // something came that may be a hand, while this thread waited with nothing new to draw
  let mut hand = false;
  // what this thread measured, for the app at the next frame: each frame presented
  // (`probe.frames`), what each overlay took to draw (`overlay.cost`), the kernels' cache
  let mut reports: Vec<Command> = Vec::new();
  let mut kernels_told = false;
  loop {
    if sh.quit.load(Ordering::SeqCst) {
      if let Some(mut m) = sh.meshes.lock().expect("lock poisoned").take() {
        m.textures.clear();
      }
      return;
    }
    if let Some((size, _)) = sh.resized.lock().expect("lock poisoned").take() {
      gpu.resize(size);
      looks.forget();
    }
    // (an undecorated window that is minimized still has some pixels)
    let minimized = window.is_minimized() == Some(true);
    // the display: what it can show, at the start and after the window moved
    if display_check || sh.display_moved.swap(false, Ordering::AcqRel) {
      display_check = false;
      let names = sh.monitors.lock().expect("lock poisoned").clone();
      let d = display_of(&gpu.surface, &sh.device.lock().expect("lock poisoned").as_ref().expect("a device").adapter, &names);
      sh.hand(Command::Display(d));
    }
    // the frame's thread failing, as the test of `frame.stopped` makes it
    if let Some((kind, at)) = faults.frames {
      if sh.now() >= at {
        match kind {
          FramesFault::Panic => panic!("the frame's thread panics, as --frames-fault asked"),
          FramesFault::Stall => loop {
            std::thread::sleep(Duration::from_secs(1));
          },
        }
      }
    }
    // a driver reset, as the test of `frame.lost` makes one
    if lose_after.is_some_and(|t| sh.now() >= t) {
      lose_after = None;
      sh.epoch.fetch_add(1, Ordering::SeqCst);
      gpu.device.destroy();
      *sh.lost.lock().expect("lock poisoned") = Some("the device was destroyed, as a driver reset leaves it".into());
    }
    // the device was lost: a new one, its surface and renderer, and the engines told
    let lost = sh.lost.lock().expect("lock poisoned").take();
    if let Some(why) = lost {
      let t = Instant::now();
      let size = window.inner_size();
      if let Some(mut m) = sh.meshes.lock().expect("lock poisoned").take() {
        m.textures.clear();
      }
      let Some(old) = sh.device.lock().expect("lock poisoned").clone() else { return };
      // a surface of its own for the new device, the spare the event loop made (only its thread
      // has the window's handle): the old one still holds the swapchain the lost device made, and
      // wgpu 30, configuring it for another device, frees that swapchain's fence and semaphores
      // through the new device and hands it to the new one as the swapchain to replace; after a
      // real loss that was an access violation (research/logs/2026-12-12/bench-ui/v4-8g/cases/c015.err)
      let spare = sh.spare.lock().expect("lock poisoned").take();
      // another spare for the loss after this one, or the first if there was none
      let _ = proxy.send_event(Wake::Surface);
      let Some(surface) = spare else {
        std::thread::sleep(Duration::from_millis(100));
        *sh.lost.lock().expect("lock poisoned") = Some(why);
        continue;
      };
      let Some((device, queue)) = request(&old.adapter) else {
        say!("ghl-ui: no new device after the loss ({why})");
        *sh.spare.lock().expect("lock poisoned") = Some(surface);
        std::thread::sleep(Duration::from_millis(500));
        *sh.lost.lock().expect("lock poisoned") = Some(why);
        continue;
      };
      watch_loss(&sh, &device);
      *sh.gpu.lock().expect("lock poisoned") = engines_device(&device, &queue, old.adapter.get_info());
      *sh.device.lock().expect("lock poisoned") = Some(Device { instance: old.instance, adapter: old.adapter.clone(), device: device.clone(), queue: queue.clone() });
      // the old surface goes first: its drop unconfigures it with the device that configured it,
      // which a lost device still allows, and leaves the window no swapchain for the new one's to
      // replace
      drop(gpu);
      gpu = Gpu::new(surface, &old.adapter, device, queue, size);
      gpu.bare = true;
      looks.forget();
      {
        // the engines and the frames onto the new device, before a frame is drawn from it
        let mut a = sh.app.lock().expect("lock poisoned");
        a.hand(sh.now(), Command::DeviceLost(why.clone()));
        let _ = a.session.try_settle();
        if let Some(m) = &a.message {
          say!("ghl-ui: {}", m.text(&a.printed));
        }
      }
      let _ = proxy.send_event(Wake::Lost(format!("{why}; drawing again after {:.0} ms", t.elapsed().as_secs_f64() * 1e3)));
    }
    // the next frame is not due yet: asleep till it is, or till a hand may have come, which a look at the app says. (The last of
    // the wait is slept: one on the condition variable ends up to two ticks of the timer late, a sleep half a tick. A frame that is sent
    // in parts waits for none between two of them)
    let on_its_way = gpu.renderer.callback_resources.get::<Resources>().is_some_and(|r| r.sending());
    let by_hand = std::mem::take(&mut hand);
    if let Some(rest) = due.rest(paced, sh.now()).filter(|_| !on_its_way && !by_hand) {
      let (t, rest) = (Instant::now(), Duration::from_secs_f64(rest));
      let asked = match rest.checked_sub(SLEPT) {
        Some(d) if !d.is_zero() => {
          let woken = sh.wakes.between(d);
          if woken.outside.is_some() {
            looks.woken(sh.now());
          }
          woken.asked
        }
        _ => {
          std::thread::sleep(rest);
          false
        }
      };
      let now = Instant::now();
      idle += now - t;
      woke = Some(now);
      if !asked {
        continue;
      }
    }
    let t_work = Instant::now();
    let mut prof = [0f32; 10];
    let have_meshes = sh.meshes.lock().expect("lock poisoned").is_some();
    // what the renderer measured of the frame before, for the guard against flashing
    let (stats, densest, parts, sending, falling, halo) = {
      let mut res = gpu.renderer.callback_resources.remove::<Resources>().expect("the program's resources");
      let s = res.take_stats();
      let d = res.densest;
      let n = res.parts;
      let (sending, falling) = ((res.sending(), res.counting(false), res.counting(true)), res.falling());
      let halo = res.halo.owed(frames_clock());
      gpu.renderer.callback_resources.insert(res);
      (s, d, n, sending, falling, halo)
    };
    // what this frame draws, taken from the app under its lock
    let (live, (next, lasts), why, asks, running, post, shot, holder, scale, halted, (pace, past)) = {
      let t_lock = Instant::now();
      let mut a = sh.app.lock().expect("lock poisoned");
      prof[7] = t_lock.elapsed().as_secs_f32() * 1e3;
      // what the frames before measured, before the numbers of them are worked out: each frame presented, each overlay's drawing, the
      // kernels
      for c in reports.drain(..) {
        a.apply(c);
      }
      a.tick(sh.now());
      if let Some(s) = stats {
        a.apply(Command::Stats(s));
      }
      let (frame, st) = a.frame();
      let palette = a.palette();
      let (w, h) = (gpu.config.width as f64, gpu.config.height as f64);
      let gain = a.set_densest(densest);
      a.set_frame_parts(parts);
      let light = a.lighting(gain);
      let l = &light.levels;
      // the glow spread anew a frame in four, whenever egui built, and after a wait
      let refresh = have_meshes || woke.is_some() || sh.frames.load(Ordering::Relaxed).is_multiple_of(4);
      // the last pass writes scRGB where the swapchain is, held under the peak (paper white with
      // HDR output off); else sRGB clipped at paper white
      let paper = l.paper_value();
      let post = PostParams { hdr: l.hdr, paper, peak: if l.hdr { l.peak / light::SCRGB_NITS } else { paper }, glow: l.glow, chrome: chrome_rects(&a), refresh };
      let hdr_on = l.hdr;
      let placed = a.placed_in(w, h);
      let key = a.icons_key(placed.cell_px);
      if key != icons.0 {
        icons = (key, a.icons_for(placed.cell_px).map(Arc::new));
      }
      let vis_light = a.vis_light(&light.levels);
      let pics = a.vis_pics();
      let live = Live {
        frame: frame.clone(),
        placed,
        corner: a.corner_px(),
        palette,
        light,
        icons: icons.1.clone(),
        dynamic: a.dynamic(&frame, &st),
        overlays: a.overlay_draws(),
        visuals: a.visual_draws(),
        pics,
        vis_light,
        reads: a.reads(None),
        gate: a.gate_mask(),
        hand: a.pattern_in_hand(),
      };
      let shot = sh.shot.lock().expect("lock poisoned").take();
      // (more draws are owed while a frame is sent in parts, and while the card counts what is in it)
      let sending = sending.0 || if st.running || st.pending_steps > 0 { sending.1 } else { sending.2 };
      // whether there is anything new to draw
      let look = looks.look(&mut a, &st, frame.seq, &live.dynamic, Renders { meshes: have_meshes, sending, falling, shot: shot.is_some(), halo });
      // (the window left alone says why it draws all the same)
      let why = if look.next == Next::Draw && sh.alone.load(Ordering::Relaxed) { look.why() } else { String::new() };
      // (the run stopped where it can go no further, and at which generation: the end of the count,
      // or the universe's edge)
      let halted = if st.end { Some(("generations", ghl::END)) } else { st.edge.map(|g| ("edge", g)) };
      (live, (look.next, look.lasts()), why, a.chrome_dirty || !a.requests.is_empty(), st.running, post, shot.map(|p| (p, hdr_on)), st.holder, a.view.scale, halted, (a.paced(), a.past(gpu.past)))
    };
    paced = pace;
    prof[0] = t_work.elapsed().as_secs_f32() * 1e3;
    // the timing run's next moment, whatever is shown: the end of its warm-up or of its
    // measured stretch (a millisecond past it, the end being after it)
    let deadline = match (measure, measure_done) {
      (Some(secs), false) => match (*sh.bench.lock().expect("lock poisoned"), settled_at, measure_from) {
        (Some((from, _)), ..) => after(from, secs + 1e-3),
        // (`--rates` is over with its measurement, not at a moment)
        (None, Some(_), _) if sh.rates.load(Ordering::Relaxed) => None,
        (None, Some(s0), _) if !sh.bench_due.load(Ordering::SeqCst) => after(s0, secs + 1e-3),
        (None, None, Some(t0)) => after(t0, sh.settle_at_most + 1e-3),
        _ => None,
      },
      _ => None,
    };
    // drawn as well: the moment the timing run has come to, and every frame of `--bench`'s lead
    // (its play begins at one of them)
    let timed = deadline.is_some_and(|d| Instant::now() >= d)
      || (measure.is_some() && sh.bench_due.load(Ordering::SeqCst))
      // `--bench`: the frame that ends a run halted at the edge or the end of the count
      || (halted.is_some() && !measure_done && sh.bench.lock().expect("lock poisoned").is_some());
    // what the event loop's thread has to do for the app: it sleeps until it is told
    if asks {
      let _ = proxy.send_event(Wake::Scene);
    }
    // the display stays awake while a universe plays fullscreen; the timer is held while one plays
    let awake = running && window.fullscreen().is_some() && sh.keeps_display;
    if awake != display {
      display = awake;
      keep_display(display);
    }
    hold_timer(running);
    // nothing new to draw: asleep until something wakes this thread (a frame published does, `Session::on_frame`), and before
    // that only where something is due
    let sleep = match next {
      Next::Draw => None,
      Next::Look => Some(Some(Duration::from_secs_f64(LOOK))),
      Next::Sleep => Some(None),
    };
    if let Some(most) = sleep.filter(|_| !timed) {
      // (the timing run's next moment, and those of the faults a test asked for)
      let fault = faults.frames.map(|f| f.1).into_iter().chain(lose_after).map(|t| Duration::from_secs_f64((t - sh.now()).max(0.0)));
      let most = most.into_iter().chain(deadline.map(|d| d.saturating_duration_since(Instant::now()))).chain(fault).min();
      let t = Instant::now();
      let woken = sh.wakes.rest(most, halted.is_some());
      hand = woken.asked;
      if let Some(what) = woken.outside {
        looks.woken(sh.now());
        if sh.alone.load(Ordering::Relaxed) {
          say!("ghl-ui: {:.3} s: woken by {what}", sh.now());
        }
      }
      let now = Instant::now();
      idle += now - t;
      woke = Some(now);
      continue;
    }
    // (what came between two frames was no hand on the view: what there is to draw is owed, and drawn when a frame is due)
    if !timed && !on_its_way && shot.is_none() && due.rest(paced, sh.now()).is_some() {
      continue;
    }
    if !on_its_way {
      due.drawn(paced, sh.now());
    }
    // (the undocked panels' windows show the same app)
    sh.wakes.ring();
    // a minimized window: nobody sees what is drawn into it, and what it would show is owed. The app goes on, for those
    // windows, looked at now and then for as long as something stirs it, and else when something wakes this thread
    if minimized || !gpu.sized {
      if let Some((path, _)) = shot {
        sh.shot.lock().expect("lock poisoned").get_or_insert(path);
      }
      let t = Instant::now();
      std::thread::sleep(MINIMIZED);
      if !lasts && sh.wakes.sleep(deadline.map(|d| d.saturating_duration_since(Instant::now()))).outside.is_some() {
        looks.woken(sh.now());
      }
      let now = Instant::now();
      idle += now - t;
      woke = Some(now);
      continue;
    }
    if sh.alone.load(Ordering::Relaxed) {
      say!("ghl-ui: {:.3} s: a frame for {why}", sh.now());
    }
    // the swapchain follows HDR output: HDR10 (or scRGB) on, sRGB off; and whether more frames are drawn than the display shows
    if post.hdr != gpu.hdr || past != gpu.past {
      gpu.configure(post.hdr, past);
      if measure.is_some() {
        say!("ghl-ui: the swapchain is {:?} in {:?}, {:?}", gpu.config.format, gpu.config.color_space, gpu.config.present_mode);
      }
    }
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let mut cmds = Vec::new();
    // (after a loss, a build that was begun before it has the changes alone of textures this device never had)
    if let Some(m) = sh.meshes.lock().expect("lock poisoned").take().filter(|m| m.whole || !gpu.bare) {
      gpu.bare = false;
      cmds.extend(gpu.take(m, &mut enc, post.paper));
    }
    {
      let mut res = gpu.renderer.callback_resources.remove::<Resources>().expect("the program's resources");
      let t = Instant::now();
      res.upload(&gpu.device, &gpu.queue, &live, [gpu.config.width, gpu.config.height], gpu.ppp);
      // the overlays' marks, each one's time to make them reported to the app (`overlay.cost`)
      let clock = || t_work.elapsed().as_secs_f64();
      let drawn = res.overlays(&gpu.device, &gpu.queue, &live, [gpu.config.width, gpu.config.height], gpu.ppp, &clock);
      if !drawn.is_empty() {
        reports.push(Command::OverlayDrawn(drawn.into_iter().map(|(o, s)| (o, s * 1e3)).collect()));
      }
      // the visuals' marks, each one's time to make them reported to the app (`vis.cost`)
      let drawn = res.visuals(&gpu.device, &gpu.queue, &live, gpu.ppp, sh.now(), &clock);
      if !drawn.is_empty() {
        reports.push(Command::VisDrawn(drawn.into_iter().map(|(v, s)| (v, s * 1e3)).collect()));
      }
      prof[1] = t.elapsed().as_secs_f32() * 1e3;
      let t = Instant::now();
      res.frame_passes(&gpu.device, &mut enc, [gpu.config.width, gpu.config.height]);
      prof[2] = t.elapsed().as_secs_f32() * 1e3;
      gpu.renderer.callback_resources.insert(res);
    }
    let work_before = t_work.elapsed();
    let t_wait = Instant::now();
    let frame = match gpu.texture() {
      Ok(f) => f,
      Err(gone) => {
        // a surface that keeps failing is a device that is gone
        failures += gone.is_some() as u32;
        if let (Some(why), true) = (gone, failures >= 3) {
          failures = 0;
          sh.lost.lock().expect("lock poisoned").get_or_insert(why);
        }
        // nothing of this frame is on screen: it is owed (`Looks::look`), and at once; and so is the picture asked for of it
        due = Due::default();
        if let Some((path, _)) = shot {
          sh.shot.lock().expect("lock poisoned").get_or_insert(path);
        }
        given_up += 1;
        if given_up > SURFACE_TRIES {
          let t = Instant::now();
          sh.wakes.sleep(deadline.map(|d| d.saturating_duration_since(t)));
          looks.woken(sh.now());
          let now = Instant::now();
          idle += now - t;
          woke = Some(now);
        } else if given_up > 1 {
          std::thread::sleep(Duration::from_millis(5));
        }
        continue;
      }
    };
    (failures, given_up) = (0, 0);
    let waited = t_wait.elapsed();
    prof[8] = waited.as_secs_f32() * 1e3;
    let t_draw = Instant::now();
    let view = frame.texture.create_view(&Default::default());
    gpu.draw(&mut enc, &view, &post);
    prof[3] = t_draw.elapsed().as_secs_f32() * 1e3;
    let t = Instant::now();
    cmds.push(enc.finish());
    gpu::submit(&gpu.queue, cmds);
    prof[4] = t.elapsed().as_secs_f32() * 1e3;
    let t = Instant::now();
    {
      let mut res = gpu.renderer.callback_resources.remove::<Resources>().expect("the program's resources");
      res.after_submit();
      if let (true, Some(t)) = (std::mem::take(&mut gpu.timing_copied), &res.timing) {
        t.map();
      }
      if measure.is_some() && res.timing.is_none() && gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        res.timing = Some(ghl_ui::compose::gpu::Timing::new(&gpu.device, &gpu.queue));
      }
      // the samples read since the frame before, moved across: copying them all at every frame
      // grew the frame's work over an hour's run
      if let Some(t) = &mut res.timing {
        if !t.samples.is_empty() {
          GPU_TIMES.lock().expect("lock poisoned").append(&mut t.samples);
        }
      }
      gpu.renderer.callback_resources.insert(res);
    }
    prof[5] = t.elapsed().as_secs_f32() * 1e3;
    let work = work_before + t_draw.elapsed();
    refreshes.drawn();
    let t_present = Instant::now();
    gpu::present(&gpu.queue, frame);
    let presenting = t_present.elapsed();
    prof[9] = presenting.as_secs_f32() * 1e3;
    let t = Instant::now();
    let _ = gpu.device.poll(wgpu::PollType::Poll);
    prof[6] = t.elapsed().as_secs_f32() * 1e3;
    if let Some((path, hdr)) = shot {
      let said = match gpu.shot(&post, &path, hdr) {
        Ok(()) => format!("Saved as {}{}.", path.display(), if hdr { ", with the display's range beside it as a Radiance HDR file" } else { "" }),
        Err(e) => format!("What is on screen was not saved: {e}."),
      };
      let mut a = sh.app.lock().expect("lock poisoned");
      a.message = Some(app::Message::Note(app::About::Picture, said));
      a.chrome_dirty = true;
    }
    for id in gpu.to_free.drain(..) {
      gpu.renderer.free_texture(&id);
    }
    let shown_seq = live.frame.seq;
    let shown_generation = live.frame.generation;
    ghl_ui::compose::gpu::let_go(live.frame, Some(frames_let_go()));
    sh.frames.fetch_add(1, Ordering::Relaxed);
    let presented = Instant::now();
    // its lateness runs from the frame before unless the thread woke later, with nothing to draw
    // till then; the waits for the app since the frame before are part of it only in the first case
    let from_before = woke.is_none();
    let late = prev_present.map(|p| (presented - woke.map_or(p, |w| w.max(p))).as_secs_f64() * 1e3);
    let held_before = std::mem::take(&mut held);
    let idled = std::mem::take(&mut idle);
    prev_present = Some(presented);
    woke = None;
    // for the frame strip: its lateness and the frames' thread's own work in it; a late one with
    // the session's long strides that ended in its gap, which say what held it (`probe.cause`),
    // or else with the largest part of the frames' thread's own (`App::frames_own_cause`)
    let late_ms = late.unwrap_or(0.0) as f32;
    let t_lock = Instant::now();
    let st = {
      let a = sh.app.lock().expect("lock poisoned");
      (late_ms > a.late_ms()).then(|| a.session.status())
    };
    held += t_lock.elapsed();
    let cause = st.and_then(|st| {
      let from = presented.checked_sub(Duration::from_secs_f64(late_ms as f64 / 1e3 + 1e-3)).unwrap_or(presented);
      let strides: Vec<&ghl::live::LongStride> = st.long_strides.iter().filter(|s| s.at >= from && s.at <= presented).collect();
      App::cause_of(&strides)
    });
    let ms = |d: Duration| d.as_secs_f32() * 1e3;
    reports.push(Command::Presented(ghl_ui::app::probe::Presented {
      at: sh.now(),
      late_ms,
      work_ms: ms(work),
      held_ms: if from_before { ms(held_before) } else { 0.0 },
      display_ms: ms(waited + presenting),
      generation: shown_generation,
      cause,
    }));
    // where the GPU's kernels came from, once they are ready
    if !kernels_told {
      if let Some(k) = sh.gpu.lock().expect("lock poisoned").as_ref().and_then(|c| c.kernel_cache()) {
        if k.pipelines > 0 {
          kernels_told = true;
          reports.push(Command::Kernels(Some(ghl_ui::app::probe::Kernels { path: k.path.display().to_string(), loaded: k.loaded, pipelines: k.pipelines, seconds: k.seconds })));
        }
      }
    }
    if let (Some(secs), false) = (measure, measure_done) {
      let t0 = *measure_from.get_or_insert_with(|| {
        MEASURING.store(true, Ordering::Relaxed);
        // (where it did not come there as it was shown)
        if foreground() != sh.hwnd {
          in_front(&window);
        }
        // room for every frame of the run at up to 600 a second: a vector of a million entries
        // that grows copies itself, on this thread
        let n = (secs * 600.0) as usize + 1024;
        sh.presents.lock().expect("lock poisoned").reserve(n);
        sh.shown.lock().expect("lock poisoned").reserve(n);
        sh.work.lock().expect("lock poisoned").reserve(n);
        PROF.lock().expect("lock poisoned").reserve(n);
        let w = (sh.settle_at_most.min(SETTLE_AT_MOST) * 600.0) as usize + 1024;
        sh.warm_presents.lock().expect("lock poisoned").reserve(w);
        sh.warm_shown.lock().expect("lock poisoned").reserve(w);
        Instant::now()
      });
      let now = presented;
      let el = (now - t0).as_secs_f64();
      // the warm-up, kept apart, until the run has settled (`SETTLE_AT_MOST`, `--settle-at-most`);
      // the measured stretch starts with the frame that settled it, and its gap to the frame
      // before is the warm-up's
      if settled_at.is_none() {
        let mut warm = sh.warm_presents.lock().expect("lock poisoned");
        if let (false, Some(l)) = (warm.is_empty(), late) {
          sh.warm_late.lock().expect("lock poisoned").push(l);
        }
        warm.push(now);
        drop(warm);
        sh.warm_shown.lock().expect("lock poisoned").push(shown_generation);
        let settled = el >= 1.0 && shown_generation >= 1 << 31;
        if settled || el >= sh.settle_at_most {
          settled_at = Some(now);
          *sh.settled.lock().expect("lock poisoned") = Some((el, settled));
        }
      }
      if let Some(s0) = settled_at {
        let into = (now - s0).as_secs_f64();
        if measured_holder.is_none() {
          // the reclaims so far, asked of the session on a thread of its own: it answers between
          // two strides, and the frame does not wait for that
          let s = sh.app.lock().expect("lock poisoned").session.clone();
          let sh2 = sh.clone();
          std::thread::spawn(move || {
            if let Ok(r) = s.try_read(|u| u.stats().reclaims) {
              *sh2.reclaims_from.lock().expect("lock poisoned") = Some(r);
            }
          });
        }
        if measured_holder.is_some_and(|h| h != holder) {
          sh.holder_switches.fetch_add(1, Ordering::Relaxed);
        }
        measured_holder = Some(holder);
        if let Some(prev) = last_present {
          // (not while a benchmark's play is still to begin, `BENCH_LEAD` after its first frame: its window is on its way there)
          if !sh.bench_due.load(Ordering::Relaxed) && ![0, sh.hwnd].contains(&foreground()) {
            sh.behind_us.fetch_add((now - prev).as_micros() as u64, Ordering::Relaxed);
          }
          let gap = late.unwrap_or((now - prev).as_secs_f64() * 1e3);
          sh.late.lock().expect("lock poisoned").push(gap);
          sh.idle_us.fetch_add(idled.as_micros() as u64, Ordering::Relaxed);
          let gap = gap as f32;
          if gap > worst_gap {
            worst_gap = gap;
            let before = t_work.saturating_duration_since(prev).as_secs_f32() * 1e3;
            *sh.worst_frame.lock().expect("lock poisoned") = Some(WorstFrame { gap, before, sections: prof, at: into as f32 });
          }
        }
        last_present = Some(now);
        sh.presents.lock().expect("lock poisoned").push(now);
        PROF.lock().expect("lock poisoned").push(prof);
        // a line for each second gone by, where the run has a zoom plan: the scale shown, the
        // frames presented in it, the generations a second between the first frames of it and of
        // the next, and who held the universe
        if !sh.zoom_plan.is_empty() {
          let second = into as u64;
          match this_second.as_mut() {
            Some((at, frames, _)) if *at == second => *frames += 1,
            _ => {
              if let Some((at, frames, from)) = this_second.take() {
                let rate = shown_generation.saturating_sub(from) as f64 / (second - at) as f64;
                let background = live.dynamic.get(ghl_ui::app::scene::Slot::Background).unwrap_or("-");
                say!("ghl-ui: second\t{at}\tscale {}\tframes {frames}\tgenerations/s {rate:.3e}\tholder {}\tbackground {background}", scale.describe(), holder.name());
              }
              this_second = Some((second, 1, shown_generation));
            }
          }
        }
        // the zoom plan's steps whose seconds have come: each one's scale, as the palette sets it
        while let Some(&(t, k)) = sh.zoom_plan.get(plan_at) {
          if into < t {
            break;
          }
          plan_at += 1;
          let text = if k >= 0 { format!("2^{k}") } else { format!("{} px", 1u32 << (-k).min(6)) };
          let mut a = sh.app.lock().expect("lock poisoned");
          a.apply(Command::value("view.scale", &text));
          say!("ghl-ui: {into:.3} s into the measured stretch, the zoom plan's step to {}", a.view.scale.describe());
        }
        sh.shown.lock().expect("lock poisoned").push(shown_generation);
        sh.work.lock().expect("lock poisoned").push(work.as_secs_f64() * 1e3);
        // `--bench`: play begins with the first frame presented `BENCH_LEAD` after the window's
        // first one, and the run's clock with it. A window's first tenths of a second are its
        // own: the surface's configuration, the kernels' compilation and the window's activation
        // took 0.1 to 0.4 s of runs whose engine needs 10 ms, and bgolly's clock starts after its
        // load as well (research/logs/2026-12-12/bench-ui/v4-8g, v5-8g-check, v5-8g-trace).
        if into >= BENCH_LEAD && sh.bench_due.swap(false, Ordering::SeqCst) {
          let mut a = sh.app.lock().expect("lock poisoned");
          a.apply(Command::act("run.play"));
          let g0 = a.session.status().generation;
          *sh.bench.lock().expect("lock poisoned") = Some((now, g0));
          let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
          let (w, h) = a.window_px();
          say!("ghl-ui: bench-start\t{unix:.6}\t{g0}\t{}\t{}\t{w}x{h}\t{}\t{}x{}", a.doc.name, a.doc.rule.name(), a.view.scale.describe(), a.doc.size.0, a.doc.size.1);
          bench_monitor(a.session.clone(), sh.clone(), now);
        }
        let bench = *sh.bench.lock().expect("lock poisoned");
        let into = match bench {
          Some((from, _)) => (now - from).as_secs_f64(),
          None => into,
        };
        if let Some((_, g0)) = bench {
          let ran = shown_generation.saturating_sub(g0);
          while bench_pow < 64 && ran >= 1u64 << bench_pow {
            say!("ghl-ui: bench-milestone\t{bench_pow}\t{into:.4}");
            bench_pow += 1;
          }
          let gap = if bench_prev.is_some() { late.unwrap_or(0.0) } else { 0.0 };
          let idled = if bench_prev.is_some() { idled.as_secs_f64() * 1e3 } else { 0.0 };
          bench_prev = Some(now);
          let still = match bench_still.as_mut() {
            Some((since, g, longest)) => {
              let ms = (now - *since).as_secs_f64() * 1e3;
              *longest = longest.max(ms);
              if *g != shown_generation {
                *since = now;
                *g = shown_generation;
              }
              *longest
            }
            None => {
              bench_still = Some((now, shown_generation, 0.0));
              0.0
            }
          };
          let second = into as u64;
          match bench_second.as_mut() {
            Some((at, frames, worst, waited)) if *at == second => {
              *frames += 1;
              *worst = worst.max(gap);
              *waited += idled;
            }
            _ => {
              if let Some((_, frames, worst, waited)) = bench_second.take() {
                let worst = worst.max(gap);
                let waited = waited + idled;
                let background = live.dynamic.get(ghl_ui::app::scene::Slot::Background).unwrap_or("-");
                say!(
                  "ghl-ui: bench-second\t{into:.4}\t{shown_generation}\t{frames}\t{worst:.3}\t{still:.3}\t{}\t{}\t{background}\t{waited:.1}",
                  holder.name(),
                  scale.describe()
                );
              }
              bench_second = Some((second, 1, 0.0, 0.0));
              if let Some(s) = bench_still.as_mut() {
                s.2 = 0.0;
              }
            }
          }
          // the run ends at its time, at the end of the count, or where the universe stopped and
          // nothing more will run: at its edge (its readout alone shows nothing new then, so no
          // frame would come, and the run would idle to its time)
          let why = if into > secs {
            Some("time")
          } else if ran >= 1u64 << 62 {
            Some("generations")
          } else {
            // (once a frame shows the generation it stopped at)
            halted.filter(|&(_, g)| shown_generation >= g).map(|(w, _)| w)
          };
          if let Some(why) = why {
            say!("ghl-ui: bench-end\t{into:.4}\t{shown_generation}\t{why}");
            let _ = proxy.send_event(Wake::Done);
            measure_done = true;
          }
        }
        if sh.rates.load(Ordering::Relaxed) {
          let mut a = sh.app.lock().expect("lock poisoned");
          if !std::mem::replace(&mut rates_asked, true) {
            a.measure_all_rates();
          } else if a.turns.is_none() {
            for c in &a.settings.frame_costs.costs {
              say!("ghl-ui: rate\t{}\t{:.1}\t{:.4e}\t{:.4}\t{:.4}", c.fps, c.drawn, c.speed, c.share, c.spread);
            }
            // (the page as it stands then, in its own words: what the specification draws it from)
            for s in a.page(Section::Frames) {
              say!("ghl-ui: rates-page\t{}\t{}\t{}", s.name, s.about, s.shipped.unwrap_or_default());
              if let app::pages::Field::Rate(r) = s.field {
                say!("ghl-ui: rates-scale\t{}\t{}\t{}\t{}\t{}\t{}\t{}", r.fps, r.name, r.beside, r.cost, r.own, r.scale.fps(0.0), r.most);
                for t in &r.stops {
                  say!("ghl-ui: rates-stop\t{}\t{}\t{}", t.fps, t.name.as_deref().unwrap_or_default(), t.loss.as_deref().unwrap_or_default());
                }
                for (fps, left) in &r.speed {
                  say!("ghl-ui: rates-speed\t{fps}\t{left:.4}");
                }
              }
            }
            let _ = proxy.send_event(Wake::Done);
            measure_done = true;
          }
        } else if bench.is_none() && into > secs {
          let _ = proxy.send_event(Wake::Done);
          measure_done = true;
        }
      }
    }
    looks.presented(shown_seq, live.dynamic);
  }
}

/// A timing run's window above all others and with the foreground, as a person has it. One that a program in the background starts, a
/// script or a test, Windows leaves behind the windows there are: its frames then go by way of the compositor, and what is in front has
/// the longer turns on the processors.
fn in_front(w: &Window) {
  w.set_window_level(WindowLevel::AlwaysOnTop);
  w.focus_window();
}

/// The window takes the keyboard, where Windows lets it. (winit presses and lets go of Alt to be let, and a screensaver would hear that as a key.)
fn take_keyboard(w: &Window) {
  // SAFETY: a window of this thread's; one that may not have the foreground is left without it
  unsafe { windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(handle_of(w) as _) };
}

/// How large the inside of another program's window is, in pixels; `None`: there is no such window.
fn room_in(window: isize) -> Option<PhysicalSize<u32>> {
  let mut r = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: 0, bottom: 0 };
  // SAFETY: it fills the rectangle it is given, for a window that Windows named; one that is gone is said to be none
  let there = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(window as _, &mut r) } != 0;
  there.then(|| PhysicalSize::new((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32))
}

/// The window that asked for the screensaver's settings, or the one it is a part of: where it is, and how large, in pixels; `None`: there is no such
/// window.
fn asking(window: isize) -> Option<(isize, PhysicalPosition<i32>, PhysicalSize<u32>)> {
  use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, GetWindowRect, GA_ROOT};
  let mut r = windows_sys::Win32::Foundation::RECT { left: 0, top: 0, right: 0, bottom: 0 };
  // SAFETY: both are asked of a window that Windows named, and say so where it is gone; the rectangle is filled by the call
  let whole = unsafe { GetAncestor(window as _, GA_ROOT) };
  // SAFETY: as above
  let there = !whole.is_null() && unsafe { GetWindowRect(whole, &mut r) } != 0;
  there.then(|| (whole as isize, PhysicalPosition::new(r.left, r.top), PhysicalSize::new((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32)))
}

/// Where the window of the screensaver's settings goes, and how large it is, in pixels: in the middle of the window that asked for them, else of
/// `display`; and all of it on one display.
fn dialog_place(el: &ActiveEventLoop, over: Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>, display: Option<&MonitorHandle>, s: &Settings) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
  let middle = |p: PhysicalPosition<i32>, s: PhysicalSize<u32>| (p.x + s.width as i32 / 2, p.y + s.height as i32 / 2);
  let within = |m: &MonitorHandle, at: (i32, i32)| {
    let (p, s) = (m.position(), m.size());
    (p.x..p.x + s.width as i32).contains(&at.0) && (p.y..p.y + s.height as i32).contains(&at.1)
  };
  let asked = over.map(|(p, s)| middle(p, s)).and_then(|at| el.available_monitors().find(|m| within(m, at)).map(|m| (m, at)));
  let (m, at) = asked.or_else(|| display.map(|m| (m.clone(), middle(m.position(), m.size()))))?;
  let (from, all, scale) = (m.position(), m.size(), m.scale_factor() as f32);
  // (nine tenths of the display: Windows' taskbar is on it too)
  let room = vec2(all.width as f32, all.height as f32) / scale * 0.9;
  let size = saver_dialog::fits(s.screen.entries().len(), s.theme.size, room) * scale;
  let size = PhysicalSize::new(size.x.round() as u32, size.y.round() as u32);
  let on = |at: i32, size: u32, from: i32, all: u32| (at - size as i32 / 2).min(from + all as i32 - size as i32).max(from);
  Some((PhysicalPosition::new(on(at.0, size.width, from.x, all.width), on(at.1, size.height, from.y, all.height)), size))
}

/// A window over all of the display `m`, which is black: the screensaver plays on another. It never has the keyboard, and is shown with the
/// window that plays.
fn dark(el: &ActiveEventLoop, m: &MonitorHandle) -> Option<Window> {
  use winit::platform::windows::WindowAttributesExtWindows;
  let of = Window::default_attributes().with_title("GHL").with_decorations(false).with_resizable(false).with_window_level(WindowLevel::AlwaysOnTop);
  let w = el.create_window(of.with_skip_taskbar(true).with_active(false).with_visible(false).with_position(m.position()).with_inner_size(m.size())).ok()?;
  w.set_cursor_visible(false);
  Some(w)
}

/// All of a window painted black.
fn blacken(w: &Window) {
  use windows_sys::Win32::Graphics::Gdi::{GetDC, PatBlt, ReleaseDC, BLACKNESS};
  let (h, size) = (handle_of(w), w.inner_size());
  // SAFETY: a window of this thread's, alive while `w` is; what is drawn on is given back
  unsafe {
    let on = GetDC(h as _);
    if !on.is_null() {
      PatBlt(on, 0, 0, size.width as i32, size.height as i32, BLACKNESS);
      ReleaseDC(h as _, on);
    }
  }
}

/// What a screensaver hears of an event of its window `w`, where that is anything to it.
fn heard(w: &Window, e: &WindowEvent) -> Option<Heard> {
  Some(match e {
    WindowEvent::KeyboardInput { event: k, is_synthetic, .. } => Heard::Key { down: k.state == ElementState::Pressed, again: k.repeat, made_up: *is_synthetic },
    WindowEvent::MouseInput { state, .. } => Heard::Button { down: *state == ElementState::Pressed },
    WindowEvent::MouseWheel { .. } => Heard::Wheel,
    WindowEvent::Touch(_) => Heard::Touch,
    WindowEvent::CursorMoved { position, .. } => {
      let at = w.inner_position().unwrap_or_default();
      Heard::Pointer(at.x as f64 + position.x, at.y as f64 + position.y)
    }
    WindowEvent::Focused(true) => Heard::Keyboard(Whose::Ours),
    // (that it is gone does not say where to: `Platform::whose_keyboard` asks)
    _ => return None,
  })
}

/// Whose window has the foreground, and the keyboard with it.
fn whose() -> Whose {
  use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
  let front = foreground();
  if front == 0 {
    return Whose::Nobodys;
  }
  let mut pid = 0;
  // SAFETY: it fills the number it is given; of a window that is gone by now it leaves 0, which is no program of a person's
  unsafe { GetWindowThreadProcessId(front as _, &mut pid) };
  match pid {
    0 => Whose::Nobodys,
    p if p == std::process::id() => Whose::Ours,
    _ => Whose::Anothers,
  }
}

/// The window that has the foreground, as Windows names it; 0 for the moment in which it goes from one to another. (Asked of Windows: a
/// window that has it before it is shown is told nothing of it.)
fn foreground() -> isize {
  // SAFETY: it takes nothing and gives a window's handle, which is only compared
  unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize }
}

/// Every panel closed but the readout, the visuals' panels with the rest (`--panels none`, and
/// `--bench` always).
fn readout_alone(a: &mut ghl_ui::app::App) {
  for id in PanelId::all().filter(|&p| p != PanelId::Readout) {
    if a.settings.board.panel(id).shown != Shown::Closed {
      a.apply(Command::Panel(PanelCmd::Button(id, "close")));
    }
  }
}

/// `--opens FILE...`: for each file a line on standard output, `opens`, the file and `ok` or the
/// refusal the window would show, opened as a timing run opens it (the settings as shipped, the
/// engines' memory as `--memory` gives it).
fn opens(args: &Args) {
  let dirs = Settings::default().folders.rules;
  let mut engines = ghl::Config::default();
  if let Some(mb) = args.memory {
    engines.host_memory_limit = mb << 20;
  }
  for path in &args.opens {
    let said = match ghl_ui::app::opens(path, &dirs, &engines) {
      Ok(()) => "ok".to_string(),
      Err(r) => r.sentence().replace(['\t', '\n'], " "),
    };
    answer!("opens\t{}\t{said}", path.display());
  }
}

/// The display a window is put on: the one named (as `--displays` lists it, by its place in that list, or `primary`), else
/// the primary one (where the system names none, the first). Err where none has that name.
fn chosen_display(el: &ActiveEventLoop, named: Option<&str>) -> Result<Option<MonitorHandle>, String> {
  let Some(n) = named.filter(|n| *n != "primary") else { return Ok(el.primary_monitor().or_else(|| el.available_monitors().next())) };
  let nth = n.parse::<usize>().ok().and_then(|n| el.available_monitors().nth(n.checked_sub(1)?));
  nth.or_else(|| el.available_monitors().find(|m| m.name().as_deref() == Some(n))).map(Some).ok_or_else(|| format!("no display {n:?}: `ghl-ui --displays` lists them"))
}

/// The display that fullscreen and the screensaver open on, as the settings name it (`full.display`): `None` where they name none, or one that
/// is not there.
fn display_named(el: &ActiveEventLoop, s: &Settings) -> Option<MonitorHandle> {
  let named = s.screen.display.as_deref()?;
  el.available_monitors().find(|m| m.name().as_deref() == Some(named))
}

/// `--displays`: every display, a line each on standard output, tab-separated after `display`:
/// its name, its position and size in physical pixels, its scale, its refresh rate in mHz (0
/// where not known), and `primary` or `-`.
fn list_displays(el: &ActiveEventLoop) {
  let primary = el.primary_monitor();
  for m in el.available_monitors() {
    let (p, s) = (m.position(), m.size());
    answer!(
      "display\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
      m.name().unwrap_or_default(),
      p.x,
      p.y,
      s.width,
      s.height,
      m.scale_factor(),
      m.refresh_rate_millihertz().unwrap_or(0),
      if primary.as_ref() == Some(&m) { "primary" } else { "-" }
    );
  }
}

/// The display a window lies on (its name), and whether it lies on it whole.
fn placement(w: &Window) -> (String, bool) {
  let Some(m) = w.current_monitor() else { return ("?".into(), false) };
  let (mp, ms) = (m.position(), m.size());
  let Ok(wp) = w.outer_position() else { return (m.name().unwrap_or_default(), false) };
  let ws = w.outer_size();
  let whole = wp.x >= mp.x
    && wp.y >= mp.y
    && i64::from(wp.x) + i64::from(ws.width) <= i64::from(mp.x) + i64::from(ms.width)
    && i64::from(wp.y) + i64::from(ws.height) <= i64::from(mp.y) + i64::from(ms.height);
  (m.name().unwrap_or_default(), whole)
}

/// `--bench`: the seconds a window shows its pattern before play begins.
const BENCH_LEAD: f64 = 0.5;

/// An overlay's second key, as its action names it.
fn overlay_word(c: char) -> &'static str {
  match c {
    'b' => "bbox",
    't' => "tiles",
    'e' => "events",
    'n' => "nodes",
    'g' => "gpu",
    'h' => "outcomes",
    'd' => "changed",
    _ => "?",
  }
}

/// `secs` after `t`, where that is a time.
fn after(t: Instant, secs: f64) -> Option<Instant> {
  Duration::try_from_secs_f64(secs).ok().and_then(|d| t.checked_add(d))
}

/// `--bench`: a line a second of what the session and its engines say of themselves, from a
/// thread of its own (the engines' figures are asked of the session, which answers between two
/// strides): the seconds since play, then the session's generation, its rate, the engine of the
/// last stride and who holds the universe, the last stride's generations and ms, the races
/// (held, chased, from the GPU, changed, leapt, not held), the GPU's state, the population, the
/// bytes of the host's memo, of its plain cells, of the GPU's grids, tables, tile store and
/// atlas, the host's nodes and tiles, the GPU's entries, the reclaims and those in parts, the
/// interrupts, the frames published, what goes on in the background, per engine its
/// generations and seconds since the universe was made, and the recursion in flight (king or
/// challenger, the generation of its last landing, log2 of its step in progress and that step's
/// ms so far; `-`: it is home).
fn bench_monitor(session: Arc<ghl::live::Session>, sh: Arc<Shared>, from: Instant) {
  let spawned = std::thread::Builder::new().name("bench".into()).spawn(move || {
    let mut next = from + Duration::from_secs(1);
    while !sh.quit.load(Ordering::SeqCst) {
      std::thread::sleep(next.saturating_duration_since(Instant::now()));
      next += Duration::from_secs(1);
      let st = session.status();
      let Ok(g) = session.try_read(|u| u.gauges()) else { break };
      let t = from.elapsed().as_secs_f64();
      let gpu = match &st.gpu {
        ghl::live::GpuState::None => "none".to_string(),
        ghl::live::GpuState::Compiling => "compiling".to_string(),
        ghl::live::GpuState::Ready { seconds } => format!("ready {seconds:.3}"),
        ghl::live::GpuState::Failed(why) => format!("failed {}", why.replace(['\t', '\n'], " ")),
      };
      let background = if st.background.is_empty() { "-".to_string() } else { st.background.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>().join("; ") };
      let engines = g.engines.iter().map(|(k, e)| format!("{}:{}:{:.4}", k.name(), e.generations, e.wall.as_secs_f64())).collect::<Vec<_>>().join(",");
      let flight = g.flight.map_or("-".to_string(), |f| {
        let step = match (f.step_log2, f.step_for) {
          (Some(k), Some(d)) => format!("{k}:{:.3}", d.as_secs_f64() * 1e3),
          _ => "-:-".to_string(),
        };
        format!("{}:{}:{step}", if f.king { "king" } else { "challenger" }, f.generation)
      });
      let (m, r) = (g.memory, st.races);
      say!(
        "ghl-ui: bench-gauges\t{t:.4}\t{}\t{:.4e}\t{}\t{}\t{}\t{:.3}\t{},{},{},{},{},{}\t{gpu}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{background}\t{engines}\t{flight}",
        st.generation,
        st.rate,
        st.engine.map_or("-", |e| e.name()),
        st.holder.name(),
        st.stride.0,
        st.stride.1.as_secs_f64() * 1e3,
        r.held,
        r.chased,
        r.from_gpu,
        r.changed,
        r.leapt,
        r.not_held,
        st.population,
        m.host,
        g.cells_bytes,
        m.grids,
        m.tables,
        m.tile_store,
        m.atlas,
        g.host_nodes,
        g.host_tiles,
        g.gpu_entries,
        g.reclaims,
        g.reclaims_in_parts,
        st.interrupts,
        st.frames
      );
    }
  });
  if let Err(e) = spawned {
    say!("ghl-ui: the bench's monitor did not start: {e}");
  }
}

/// Tell the threads when `device` is lost, unless the program is leaving.
fn watch_loss(sh: &Arc<Shared>, device: &wgpu::Device) {
  let sh2 = Arc::downgrade(sh);
  let epoch = sh.epoch.fetch_add(1, Ordering::SeqCst) + 1;
  device.set_device_lost_callback(move |reason, msg| {
    let Some(sh) = sh2.upgrade() else { return };
    if sh.quit.load(Ordering::SeqCst) || sh.epoch.load(Ordering::SeqCst) != epoch {
      return;
    }
    if let Some(c) = sh.gpu.lock().expect("lock poisoned").as_ref() {
      c.set_lost();
    }
    *sh.lost.lock().expect("lock poisoned") = Some(format!("{reason:?}: {msg}"));
    sh.kick("a lost device");
  });
}

/// The least time between two looks at the app of a window that is minimized while something stirs it: a run's frames would wake its
/// thread hundreds of times a second for nobody.
const MINIMIZED: Duration = Duration::from_millis(16);

/// The last of a wait between two frames of a capped run, which is slept and not waited on the condition variable: that one's
/// timeouts are whole milliseconds and end up to two ticks of the timer late.
const SLEPT: Duration = Duration::from_millis(2);

/// How often a surface that gives no texture to draw into is asked again, a few milliseconds apart, before its window waits for something
/// that wakes it: a window minimized may give none till it is back, which does.
const SURFACE_TRIES: u32 = 5;

/// The frame's thread of an undocked panel's window: its own surface on the shared device, at its
/// own display's rate, the panel's numbers written as in the main window.
#[allow(clippy::too_many_arguments, reason = "what a thread is given, once")]
fn panel_thread(
  sh: Arc<Shared>,
  dev: Device,
  surface: wgpu::Surface<'static>,
  id: PanelId,
  window: Arc<Window>,
  mut refreshes: Refreshes,
  meshes: Arc<Mutex<Option<Meshes>>>,
  quit: Arc<AtomicBool>,
  resized: Arc<Mutex<Option<PhysicalSize<u32>>>>,
  away: Arc<AtomicBool>,
) {
  let mut gpu = Gpu::new(surface, &dev.adapter, dev.device, dev.queue, window.inner_size());
  let t0 = Instant::now();
  // a frame each time there is something new to draw (`Shared::ring`), and none otherwise; a surface that gives no frame is asked
  // again a few times, and then at the next ring (one minimized gives none till it is back, which rings)
  let (mut heard, mut tries, mut falling) = (0, 0, false);
  loop {
    if tries > 0 && tries <= SURFACE_TRIES {
      std::thread::sleep(Duration::from_millis(5));
    } else if !falling || tries > 0 {
      (heard, tries) = (sh.wakes.listen(heard), 0);
    }
    if quit.load(Ordering::SeqCst) || sh.quit.load(Ordering::SeqCst) {
      if let Some(mut m) = meshes.lock().expect("lock poisoned").take() {
        m.textures.clear();
      }
      return;
    }
    if let Some(size) = resized.lock().expect("lock poisoned").take() {
      gpu.resize(size);
    }
    if away.load(Ordering::SeqCst) || !gpu.sized || window.is_minimized() == Some(true) {
      (tries, falling) = (0, false);
      continue;
    }
    let (live, post) = {
      let mut a = sh.app.lock().expect("lock poisoned");
      let (frame, st) = a.frame();
      let light = a.panel_lighting();
      let paper = light.levels.paper_value();
      // a visual: its data as they are now, its rule's colours and icons
      let visuals: Vec<_> = a.window_draw(id).into_iter().collect();
      let pics = if visuals.is_empty() { None } else { a.vis_pics() };
      let palette = a.palette();
      let post = PostParams { hdr: false, paper, peak: paper, glow: light.levels.glow, chrome: vec![[0.0, 0.0, gpu.config.width as f32, gpu.config.height as f32]], refresh: true };
      (
        Live {
          frame: frame.clone(),
          placed: a.view.placed(1.0, 1.0),
          corner: None,
          palette,
          dynamic: a.dynamic_in(&frame, &st, &light.levels),
          light,
          icons: None,
          overlays: Vec::new(),
          visuals,
          pics,
          vis_light: ghl_ui::compose::vis::Light::NONE,
          reads: a.reads(Some(id)),
          gate: None,
          hand: None,
        },
        post,
      )
    };
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    let mut cmds = Vec::new();
    if let Some(m) = meshes.lock().expect("lock poisoned").take() {
      cmds.extend(gpu.take(m, &mut enc, post.paper));
    }
    // (egui's first build is not there yet)
    if gpu.prims.is_empty() {
      tries = 0;
      continue;
    }
    {
      let mut res = gpu.renderer.callback_resources.remove::<Resources>().expect("the program's resources");
      res.upload_panel(&gpu.device, &gpu.queue, &live, [gpu.config.width, gpu.config.height], gpu.ppp);
      res.visuals(&gpu.device, &gpu.queue, &live, gpu.ppp, sh.now(), &|| t0.elapsed().as_secs_f64());
      // (its marks fall back from their flash whether or not the main window has a reason to draw)
      falling = res.falling();
      gpu.renderer.callback_resources.insert(res);
    }
    let Ok(frame) = gpu.texture() else {
      gpu.resize(window.inner_size());
      tries += 1;
      continue;
    };
    tries = 0;
    let view = frame.texture.create_view(&Default::default());
    gpu.draw(&mut enc, &view, &post);
    cmds.push(enc.finish());
    gpu::submit(&gpu.queue, cmds);
    refreshes.drawn();
    gpu::present(&gpu.queue, frame);
    sh.panel_frames.fetch_add(1, Ordering::Relaxed);
    for id in gpu.to_free.drain(..) {
      gpu.renderer.free_texture(&id);
    }
  }
}

impl ApplicationHandler<Wake> for Platform {
  fn resumed(&mut self, el: &ActiveEventLoop) {
    if self.window.is_some() {
      return;
    }
    if self.args.list_displays {
      list_displays(el);
      std::process::exit(0);
    }
    let display = match chosen_display(el, self.args.display.as_deref()) {
      Ok(d) => d,
      Err(e) => {
        crate::terminal::ends(&e, &format!("There is {e}."), None);
        std::process::exit(EXIT_NO_DISPLAY);
      }
    };
    let start = self.start.take().unwrap_or_default();
    // Windows' settings ask for the screensaver in their little window: a child of it, its size
    let by = self.args.saver_by();
    let little = self.args.preview.map(|of| match (std::num::NonZeroIsize::new(of), room_in(of)) {
      (Some(parent), Some(room)) => (parent, room),
      _ => refused(&format!("there is no window {of} to draw the screensaver in")),
    });
    // the display that is covered whole: the one named on the command line, else the one the settings name
    let whole = self.args.display.as_ref().and(display.clone()).or_else(|| display_named(el, &start.0));
    let mut attrs = Window::default_attributes().with_title("GHL").with_decorations(false).with_min_inner_size(LogicalSize::new(640.0, 360.0)).with_visible(false);
    match (self.args.size, start.0.here.window) {
      // (over whatever there is, the taskbar among it)
      _ if by == Some(By::Windows) => attrs = attrs.with_window_level(WindowLevel::AlwaysOnTop),
      _ if self.args.configure => {
        use winit::platform::windows::WindowAttributesExtWindows;
        attrs = attrs.with_title("GHL screensaver").with_resizable(false).with_min_inner_size(PhysicalSize::new(1, 1));
        let over = self.args.over.and_then(asking);
        if let Some((at, size)) = dialog_place(el, over.map(|o| (o.1, o.2)), display.as_ref(), &start.0) {
          attrs = attrs.with_position(at).with_inner_size(size);
        }
        // (in front of the one that asked for it, for as long as both are there)
        if let Some((of, ..)) = over {
          attrs = attrs.with_owner_window(of);
        }
      }
      (Some((w, h)), _) => {
        attrs = attrs.with_inner_size(PhysicalSize::new(w, h));
        // wholly on one display, centred on it: where the system puts a window, it may lie across
        // two displays, and its frames then follow the timing of either (a timing run's numbers
        // with them)
        if let Some(m) = &display {
          let (p, s) = (m.position(), m.size());
          if w > s.width || h > s.height {
            say!("ghl-ui: a {w}x{h} window is larger than the display {} ({}x{}): it cannot lie on it whole", m.name().unwrap_or_default(), s.width, s.height);
          }
          let x = p.x + (s.width.saturating_sub(w) / 2) as i32;
          let y = p.y + (s.height.saturating_sub(h) / 2) as i32;
          attrs = attrs.with_position(PhysicalPosition::new(x, y));
        }
      }
      // (one kept for a display that is gone is none)
      (None, Some((x, y, w, h, max))) if self.args.display.is_none() && el.available_monitors().any(|m| on_display((x, y, w, h), m.position(), m.size())) => {
        attrs = attrs.with_position(PhysicalPosition::new(x, y)).with_inner_size(PhysicalSize::new(w, h)).with_maximized(max)
      }
      (None, _) => {
        attrs = attrs.with_maximized(true);
        // maximized on the display named
        if let (Some(m), Some(_)) = (&display, &self.args.display) {
          attrs = attrs.with_position(m.position());
        }
      }
    }
    if self.args.fullscreen && by != Some(By::Windows) {
      attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(whole.clone())));
    }
    if let Some((parent, room)) = little {
      let handle = winit::raw_window_handle::RawWindowHandle::Win32(winit::raw_window_handle::Win32WindowHandle::new(parent));
      // SAFETY: the parent is the settings' preview window, which outlives ours (closing it
      // destroys ours with it)
      attrs = unsafe { attrs.with_parent_window(Some(handle)) }
        .with_inner_size(room)
        .with_position(PhysicalPosition::new(0, 0))
        .with_maximized(false)
        .with_min_inner_size(PhysicalSize::new(1, 1));
    }
    let window = Arc::new(el.create_window(attrs).expect("a window"));
    if let Some(room) = little.and_then(|l| room_in(l.0.get())) {
      // (Windows gives a window in another program's the way that program has of counting pixels: what was measured before may be another size)
      let _ = window.request_inner_size(room);
    }
    if by == Some(By::Windows) {
      let on = whole.or(display);
      // (now, while it is hidden, and not as it is made: see `take_keyboard`)
      window.set_fullscreen(Some(Fullscreen::Borderless(on.clone())));
      window.set_cursor_visible(false);
      self.dark = el.available_monitors().filter(|m| Some(m) != on.as_ref()).filter_map(|m| dark(el, &m)).collect();
    }
    let (instance, surface, adapter, device, queue) = device(window.clone());
    let spare = instance.create_surface(window.clone()).map_err(|e| say!("ghl-ui: no spare surface for a loss of the device: {e}")).ok();
    let info = adapter.get_info();
    let size = window.inner_size();
    let scale = window.scale_factor() as f32;
    let interval = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).map_or(Duration::from_millis(2), |mhz| Duration::from_secs_f64(1000.0 / mhz as f64));

    if self.args.measure.is_some() {
      wake_display();
      say!("ghl-ui: {} on {:?}, {}x{} px at {scale}, a frame every {:.3} ms", info.name, info.backend, size.width, size.height, interval.as_secs_f64() * 1e3);
      // the display the window lies on, and whether wholly (research/tools/bench_ui.py checks it)
      let (on, whole) = placement(&window);
      say!("ghl-ui: placed\t{on}\t{}", if whole { "whole" } else { "across" });
    }
    // the engines share the window's device: frames of the GPU's state are copies made on it
    let gpu_slot: Arc<Mutex<Option<GpuContext>>> = Arc::new(Mutex::new(engines_device(&device, &queue, info)));
    let hook_slot = gpu_slot.clone();
    let timing_slot = gpu_slot.clone();
    // every frame a session publishes wakes the frames' thread, which sleeps with nothing new to
    // draw; the first session is made before the state they share, which is found at each frame
    let frames_of: Arc<OnceLock<Weak<Shared>>> = Arc::new(OnceLock::new());
    let hook_frames = frames_of.clone();
    let hooks = Hooks {
      session: Some(Arc::new(move |s: &ghl::live::Session| {
        if let Some(c) = hook_slot.lock().expect("lock poisoned").clone() {
          s.set_frame_device(Some(c.clone()));
          s.attach_gpu(Some(c));
        }
        let to = hook_frames.clone();
        // (on the session's thread, as it publishes: a flag set and a thread woken, no more)
        s.on_frame(Arc::new(move || {
          if let Some(sh) = to.get().and_then(Weak::upgrade) {
            sh.wakes.published();
          }
        }));
      })),
      // (the copies Run lengths times run on the window's device, as the session's engines do)
      gpu: Some(Arc::new(move || timing_slot.lock().expect("lock poisoned").clone())),
      today: Some(Arc::new(date)),
    };
    let started = Instant::now();
    let pts = vec2(size.width as f32 / scale, size.height as f32 / scale);
    let (app, wrong) = App::begin(AppConfig {
      size: pts,
      scale,
      frame_interval: interval,
      hooks,
      now: 0.0,
      seed: started.elapsed().as_nanos() as u64 ^ 0x5EED,
      own_overlays: crate::own::overlays(),
      blocks_on_device: !self.args.blocks_on_host,
      engines: {
        let mut c = ghl::Config::default();
        if let Some(mb) = self.args.memory {
          c.host_memory_limit = mb << 20;
        }
        if self.args.recursion {
          c.regime = Some(ghl::Regime::HostRecursion);
        }
        c
      },
      ..self.args.app(start)
    });
    // a timing run says why the pattern named did not open (the window then runs its preset); any other start with one that does not is none
    if let Some(r) = wrong {
      if self.args.timed() {
        say!("ghl-ui: refused\t{}", r.sentence().replace(['\t', '\n'], " "));
      } else if self.args.open.is_some() || self.args.rule.is_some() {
        drop((app, window));
        refused(&start::unstarted(&r));
      }
    }
    let shared = Arc::new(Shared {
      app: Mutex::new(app),
      meshes: Mutex::new(None),
      wakes: Wakes::default(),
      resized: Mutex::new(None),
      quit: AtomicBool::new(false),
      presents: Mutex::new(Vec::new()),
      late: Mutex::new(Vec::new()),
      idle_us: AtomicU64::new(0),
      shown: Mutex::new(Vec::new()),
      work: Mutex::new(Vec::new()),
      egui_busy: AtomicBool::new(false),
      gpu: gpu_slot,
      device: Mutex::new(Some(Device { instance, adapter: adapter.clone(), device: device.clone(), queue: queue.clone() })),
      lost: Mutex::new(None),
      spare: Mutex::new(spare),
      epoch: AtomicU64::new(0),
      panel_frames: AtomicU64::new(0),
      alone: AtomicBool::new(false),
      started,
      frames: AtomicU64::new(0),
      display_moved: AtomicBool::new(false),
      monitors: Mutex::new(monitors_of(&window)),
      shot: Mutex::new(None),
      reclaims_from: Mutex::new(None),
      holder_switches: AtomicU64::new(0),
      keeps_display: by != Some(By::Windows),
      hwnd: handle_of(&window),
      behind_us: AtomicU64::new(0),
      frames_class: Mutex::new("highest".to_string()),
      worst_frame: Mutex::new(None),
      warm_presents: Mutex::new(Vec::new()),
      warm_shown: Mutex::new(Vec::new()),
      warm_late: Mutex::new(Vec::new()),
      settled: Mutex::new(None),
      settle_at_most: self.args.settle_at_most.unwrap_or(SETTLE_AT_MOST),
      zoom_plan: self.args.zoom_plan.clone(),
      rates: AtomicBool::new(self.args.rates && self.args.measure.is_some()),
      bench: Mutex::new(None),
      bench_due: AtomicBool::new(false),
    });
    watch_loss(&shared, &device);
    let _ = frames_of.set(Arc::downgrade(&shared));
    // a visual worked out beside the run wakes the frames' thread when it is ready, as a frame does
    {
      let to = Arc::downgrade(&shared);
      let wake = shared.app.lock().expect("lock poisoned").visuals.wake.clone();
      let _ = wake.set(Arc::new(move || {
        if let Some(sh) = to.upgrade() {
          sh.kick("work that is over");
        }
      }));
    }
    if self.args.measure.is_some() {
      let mut a = shared.app.lock().expect("lock poisoned");
      if let Some(size) = &self.args.soup {
        a.apply(Command::value("file.soup", &format!("{size} B3/S23 1")));
      }
      if self.args.one {
        a.apply(Command::act("view.one"));
      }
      match self.args.stride {
        Some(k) => a.apply(Command::value("run.stride", &format!("2^{k}"))),
        None => a.apply(Command::act("run.max")),
      }
      if self.args.bench {
        // (play, and the run's clock, begin with the first frame the window presents)
        shared.bench_due.store(true, Ordering::SeqCst);
      } else {
        a.apply(Command::act("run.play"));
      }
    }
    {
      let mut a = shared.app.lock().expect("lock poisoned");
      a.apply(Command::Maximized(window.is_maximized()));
      a.apply(Command::Motion(animates()));
      if let Some(by) = by {
        a.saver_shots = self.args.shots.clone().filter(|_| self.args.measure.is_some());
        a.start_saver(by);
      }
    }
    // `--bench`: the readout alone, every other panel closed and with them the visuals, whose
    // fetches the engine would run between strides; no overlay is on in a timing run. What the
    // run measures is the universe and the frames that show it, not the instruments
    if self.args.bench {
      readout_alone(&mut shared.app.lock().expect("lock poisoned"));
    }
    // the overlays and the panels a timing run measures the cost of (with `--bench`, on top of the
    // readout alone: a diagnostic run's, research/tools/bench_ui.py's GHL_UI_ARGS)
    if !self.args.overlays.is_empty() || !self.args.panels.is_empty() {
      let mut a = shared.app.lock().expect("lock poisoned");
      for c in self.args.overlays.chars() {
        let ov = ghl_ui::app::overlays::Ov::BUILT_IN.into_iter().find(|o| o.action().is_some_and(|act| act.ends_with(&format!(".{}", overlay_word(c)))));
        match ov {
          // on as it is: what it costs is what the run measures
          Some(ov) => a.overlay_on(ov),
          None => say!("ghl-ui: --overlays takes the overlays' second keys: b t e n g h d; '{c}' is none"),
        }
      }
      for name in self.args.panels.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        if name == "none" {
          readout_alone(&mut a);
          continue;
        }
        // (a visual by its item, `:max` after it maximized)
        let (name, max) = name.strip_suffix(":max").map_or((name, false), |n| (n, true));
        match PanelId::all().find(|p| p.name().eq_ignore_ascii_case(name) || (name == "console" && *p == PanelId::Console) || matches!(p, PanelId::Vis(v) if v.item() == name)) {
          Some(id) => {
            a.apply(Command::Panel(PanelCmd::Open(id)));
            if max {
              a.apply(Command::Panel(PanelCmd::Button(id, "max")));
            }
          }
          None => say!("ghl-ui: --panels takes frames, engines, probe, log, console or none; '{name}' is none"),
        }
      }
    }
    if self.args.undock {
      let mut a = shared.app.lock().expect("lock poisoned");
      if a.settings.board.panel(PanelId::Drawer).shown != Shown::Undocked {
        a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "undock")));
      }
    }

    let ctx = egui::Context::default();
    controls::draw::blends_in_linear(&ctx, true);
    let state = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, &window, Some(scale), None, Some(device.limits().max_texture_dimension_2d as usize));
    let (tx, rx) = mpsc::channel::<Job>();
    let mono = files::windows_font("CascadiaMono.ttf");
    {
      let (c, sh, p) = (ctx.clone(), shared.clone(), self.proxy.clone());
      std::thread::Builder::new().name("egui".into()).spawn(move || egui_thread(c, rx, sh, p, mono)).expect("egui's thread");
    }
    let gpu = Gpu::new(surface, &adapter, device, queue, size);
    {
      let (sh, w, p, m) = (shared.clone(), window.clone(), self.proxy.clone(), self.args.measure);
      let g = FramesPlace { mmcss: !self.args.frames_highest && by != Some(By::Preview), priority: self.args.frames_mmcss_priority.map(mmcss_priority) };
      let l = Faults { lose_after: self.args.lose_after, frames: self.args.frames_fault };
      self.frame_thread = Some(std::thread::Builder::new().name("frames".into()).spawn(move || frame_thread(sh, gpu, w, p, m, l, g)).expect("the frame's thread"));
    }
    if let Some(secs) = self.args.rest {
      let (sh, p, steps) = (shared.clone(), self.proxy.clone(), self.args.hand.clone());
      std::thread::Builder::new().name("the hand".into()).spawn(move || left_alone(&sh, &p, &steps, secs)).expect("a thread");
    }
    window.set_visible(true);
    if self.args.measure.is_some() {
      in_front(&window);
    }
    if by == Some(By::Windows) {
      self.dark.iter().for_each(|w| w.set_visible(true));
      take_keyboard(&window);
      // (that it has it a window is told only where it was shown before)
      self.keyless = true;
    }
    self.window = Some(window);
    self.shared = Some(shared);
    self.egui = Some(ctx);
    self.state = Some(state);
    self.jobs = Some(tx);
    self.maybe_build();
  }

  fn user_event(&mut self, el: &ActiveEventLoop, e: Wake) {
    match e {
      Wake::Built(b) => {
        let Built { target, platform, intents, controls, repaint } = *b;
        match target {
          None => {
            let border = self.window.as_ref().and_then(|w| self.edge(w));
            self.egui_cursor = platform.cursor_icon;
            if let (Some(w), Some(s)) = (self.window.clone(), self.state.as_mut()) {
              s.handle_platform_output(&w, platform);
              // egui sets its cursor only when it changes: on the border, the border's stays
              if let Some(d) = border {
                w.set_cursor(border_icon(d));
              }
            }
          }
          Some(id) => {
            if let Some(u) = self.undocked.get_mut(&id) {
              let w = u.window.clone();
              u.state.handle_platform_output(&w, platform);
            }
          }
        }
        let sh = self.shared().clone();
        let did = !intents.is_empty();
        // (a padlock dragged out of an undocked panel's window: where it is in the main one)
        let place = |at| target.and_then(|id| self.in_main(id, at));
        {
          let mut a = sh.app.lock().expect("lock poisoned");
          if target.is_none() {
            a.controls = controls;
          }
          let now = sh.now();
          for c in intents {
            let c = match c {
              Command::Panel(PanelCmd::AimBegin(id, at)) => Command::Panel(PanelCmd::AimBegin(id, place(at).map_or(at, |p| p.0))),
              Command::Panel(PanelCmd::AimTo(at, over)) if target.is_some() => match place(at) {
                Some((at, seen)) => Command::Panel(PanelCmd::AimTo(at, over && seen && a.cells_under(at))),
                None => Command::Panel(PanelCmd::AimTo(at, false)),
              },
              c => c,
            };
            a.hand(now, c);
          }
        }
        // (a build that found nothing done wakes nobody: what it draws is on its way already, `Shared::built`)
        if did {
          sh.kick("what was done in the chrome");
        }
        // when egui asks for its next build of this window, if it does: a tip that comes up under a pointer that rests
        let next = (repaint < Duration::from_secs(3600)).then(|| Instant::now() + repaint);
        match target {
          None => self.next_build = next,
          Some(id) => {
            if let Some(u) = self.undocked.get_mut(&id) {
              u.next_build = next;
            }
          }
        }
      }
      Wake::Scene => {}
      Wake::Dialog(p) => self.apply(Command::Dialog(p)),
      Wake::SaveTo(p) => self.apply(Command::SaveTo(p)),
      Wake::Installed(done) => self.apply(Command::Installed(done)),
      Wake::Folder(of, p) => self.apply(Command::Folder(of, p)),
      Wake::Lost(why) => {
        // the undocked panels' windows drew on the lost device: they come back to the board
        let ids: Vec<PanelId> = self.undocked.keys().copied().collect();
        for id in ids {
          self.apply(Command::Panel(PanelCmd::Button(id, "undock")));
        }
        self.reset = true;
        self.dirty = true;
        say!("ghl-ui: the device was lost: {why}");
        self.sync_undocked(el);
      }
      Wake::Surface => {
        if let (Some(w), Some(sh)) = (self.window.clone(), self.shared.clone()) {
          let dev = sh.device.lock().expect("lock poisoned").clone();
          let mut spare = sh.spare.lock().expect("lock poisoned");
          if let (None, Some(dev)) = (spare.as_ref(), dev) {
            match dev.instance.create_surface(w) {
              Ok(s) => *spare = Some(s),
              Err(e) => say!("ghl-ui: no spare surface for a loss of the device: {e}"),
            }
          }
        }
      }
      Wake::Done => {
        self.report();
        self.quit(el);
        return;
      }
      Wake::FramesGone(how) => {
        // not by `quit`: a thread that panicked holding the app's lock left it poisoned
        self.shared().quit.store(true, Ordering::SeqCst);
        keep_display(false);
        hold_timer(false);
        let fault = crate::terminal::fault().filter(|_| how == PANICKED);
        crate::terminal::ends(&format!("the frame's thread {how}; the program ends"), "What draws GHL's window has stopped, and GHL ends with it.", fault);
        std::process::exit(EXIT_FRAMES_GONE);
      }
    }
    self.requests(el);
    self.maybe_build();
  }

  fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
    let Some(w) = self.window.clone() else { return };
    match self.args.saver_by() {
      // a picture in the settings' little window: what is done there is nothing to it
      Some(By::Preview) if !matches!(event, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::CloseRequested | WindowEvent::Destroyed) => return,
      // started by Windows: the first input ends it, and does nothing else
      Some(By::Windows) => {
        let dark = self.dark.iter().find(|d| d.id() == id);
        if dark.is_some() && event == WindowEvent::RedrawRequested {
          dark.into_iter().for_each(blacken);
        }
        let closed = dark.is_some() && event == WindowEvent::CloseRequested;
        if event == WindowEvent::Focused(false) {
          self.keyless = true;
        }
        let ended = heard(dark.unwrap_or(&w), &event).filter(|&h| self.ends.at(h));
        if closed || ended.is_some() {
          self.end_saver(el, ended);
          return;
        }
        if dark.is_some() {
          return;
        }
      }
      _ => {}
    }
    if id != w.id() {
      self.panel_window_event(el, id, event);
      return;
    }
    // (winit presses anew, for a window that gains the keyboard, every key that is held: the one that closed a panel's own window did what it does)
    if matches!(event, WindowEvent::KeyboardInput { is_synthetic: true, event: winit::event::KeyEvent { state: ElementState::Pressed, .. }, .. }) {
      return;
    }
    // egui sees the pointer and the window; the keys go to their commands here (Esc as well to
    // egui, which closes its menus)
    let to_egui = match &event {
      WindowEvent::KeyboardInput { event: k, .. } => matches!(k.logical_key, WKey::Named(NamedKey::Escape)),
      WindowEvent::RedrawRequested => false,
      // a press on the window's own border sizes the window, and nothing under it
      WindowEvent::MouseInput { state: ElementState::Pressed, .. } => self.edge(&w).is_none(),
      _ => true,
    };
    if to_egui {
      if let Some(s) = self.state.as_mut() {
        if s.on_window_event(&w, &event).repaint {
          self.dirty = true;
        }
      }
    }
    match event {
      // (the app asks first where edits would be lost, and says when to go)
      WindowEvent::CloseRequested => self.apply(Command::Window(Request::Quit)),
      WindowEvent::Destroyed => self.quit(el),
      WindowEvent::Resized(size) => {
        // (minimized, it is some pixels large, or none: that is no size of the board's, and what is drawn goes on being of the size before)
        let minimized = w.is_minimized() == Some(true);
        self.apply(Command::Minimized(minimized));
        if !minimized {
          let scale = w.scale_factor() as f32;
          *self.shared().resized.lock().expect("lock poisoned") = Some((size, scale));
          self.apply(Command::Resize(vec2(size.width as f32 / scale, size.height as f32 / scale), scale));
          self.apply(Command::Maximized(w.is_maximized()));
          self.note_place();
        }
        self.dirty = true;
      }
      WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
        let size = w.inner_size();
        let scale = scale_factor as f32;
        self.apply(Command::Resize(vec2(size.width as f32 / scale, size.height as f32 / scale), scale));
      }
      WindowEvent::ModifiersChanged(m) => {
        self.mods = m.state();
        let m = self.mods;
        self.apply(Command::Mods(Mods { ctrl: m.control_key(), shift: m.shift_key(), alt: m.alt_key() }));
      }
      WindowEvent::KeyboardInput { event: k, .. } => {
        // (Esc of an open menu closes that, which is egui's to do, and nothing under it)
        let menu = to_egui && self.state.as_ref().is_some_and(|s| egui::Popup::is_any_open(s.egui_ctx()));
        if !menu {
          self.typed(&k);
        }
        self.dirty = true;
      }
      WindowEvent::DroppedFile(p) => self.apply(Command::Drop(p)),
      WindowEvent::Occluded(o) if self.args.measure.is_some() => say!("ghl-ui: the window is {}", if o { "covered" } else { "uncovered" }),
      WindowEvent::Focused(f) => {
        if self.args.measure.is_some() {
          say!("ghl-ui: the window {} the focus", if f { "has" } else { "lost" });
        }
        // (a key let go of from now on is not told to it)
        self.apply(if f { Command::KeysHere } else { Command::KeysUp });
        // (Windows' own settings had the keyboard while they were changed)
        if f {
          self.apply(Command::Motion(animates()));
        }
      }
      WindowEvent::CursorMoved { position, .. } => {
        self.cursor = Some(position);
        let edge = self.edge(&w);
        if let Some(c) = window_cursor(edge, self.on_border, self.egui_cursor) {
          w.set_cursor(c);
        }
        self.on_border = edge.is_some();
      }
      WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
        if let Some(d) = self.edge(&w) {
          let _ = w.drag_resize_window(d);
        }
      }
      WindowEvent::Moved(_) => {
        if let Some(mhz) = w.current_monitor().and_then(|m| m.refresh_rate_millihertz()) {
          self.apply(Command::Interval(Duration::from_secs_f64(1000.0 / mhz as f64)));
        }
        *self.shared().monitors.lock().expect("lock poisoned") = monitors_of(&w);
        self.shared().display_moved.store(true, Ordering::Release);
        self.note_place();
        self.shared().kick("the window moved");
      }
      _ => {}
    }
    self.requests(el);
    self.maybe_build();
  }

  fn about_to_wait(&mut self, el: &ActiveEventLoop) {
    if self.shared.is_none() {
      return;
    }
    self.sync_undocked(el);
    self.requests(el);
    self.maybe_build();
    let again = self.whose_keyboard(el);
    // (until an event: input, or what the other threads have for this one to do, `Wake`; or until a build egui asked for)
    el.set_control_flow(match self.next_ask().into_iter().chain(again).min() {
      Some(t) => ControlFlow::WaitUntil(t.max(Instant::now() + Duration::from_millis(1))),
      None => ControlFlow::Wait,
    });
  }
}

impl Platform {
  /// A screensaver that Windows started has lost the keyboard: it ends where another program has it, and not where Windows took it for a moment, or
  /// for good, as on the desktop of its own it has where a password is asked for after it. When to look again, while nobody has it.
  fn whose_keyboard(&mut self, el: &ActiveEventLoop) -> Option<Instant> {
    if !self.keyless {
      return None;
    }
    let of = whose();
    if of == Whose::Nobodys {
      return Some(Instant::now() + Duration::from_millis(100));
    }
    self.keyless = false;
    let h = Heard::Keyboard(of);
    if self.ends.at(h) {
      self.end_saver(el, Some(h));
    }
    None
  }

  /// The screensaver that Windows started is over: by what its windows `heard`, else because one was closed.
  fn end_saver(&mut self, el: &ActiveEventLoop, heard: Option<Heard>) {
    say!("ghl-ui: the screensaver is ended: {}", heard.map_or("its window was closed".into(), |h| format!("{h:?}")));
    self.quit(el);
  }

  /// An event of an undocked panel's window: egui's, a resize, the keys as in the main window,
  /// and closing it docks the panel again.
  fn panel_window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
    // (a key let go of as its window went is told that window alone)
    if let WindowEvent::ModifiersChanged(m) = &event {
      self.mods = m.state();
    }
    if matches!(event, WindowEvent::KeyboardInput { is_synthetic: true, event: winit::event::KeyEvent { state: ElementState::Pressed, .. }, .. }) {
      return;
    }
    let Some((&panel, u)) = self.undocked.iter_mut().find(|(_, u)| u.window.id() == id) else { return };
    let w = u.window.clone();
    // (a press on the window's own border sizes the window, and nothing under it)
    let on_edge = edge(&w, u.cursor);
    let sizes = matches!(event, WindowEvent::MouseInput { state: ElementState::Pressed, .. }) && on_edge.is_some();
    if !sizes && !matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::RedrawRequested) && u.state.on_window_event(&w, &event).repaint {
      u.dirty = true;
      self.dirty = true;
    }
    match event {
      WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if sizes => {
        if let Some(d) = on_edge {
          let _ = w.drag_resize_window(d);
        }
      }
      WindowEvent::CursorMoved { position, .. } => {
        u.cursor = Some(position);
        let now = edge(&w, u.cursor);
        if let Some(c) = window_cursor(now, u.on_border, egui::CursorIcon::Default) {
          w.set_cursor(c);
        }
        u.on_border = now.is_some();
      }
      WindowEvent::CloseRequested => {
        self.apply(Command::Panel(PanelCmd::Button(panel, "undock")));
        self.sync_undocked(el);
      }
      WindowEvent::Resized(size) => {
        *u.resized.lock().expect("lock poisoned") = Some(size);
        self.shared().wakes.ring();
        let s = size.to_logical::<f32>(w.scale_factor());
        self.apply(Command::Panel(PanelCmd::Window(panel, vec2(s.width, s.height))));
        self.apply(Command::Panel(PanelCmd::Maximized(panel, w.is_maximized())));
        self.dirty = true;
      }
      WindowEvent::CursorEntered { .. } => self.apply(Command::Panel(PanelCmd::Over(panel, true))),
      WindowEvent::CursorLeft { .. } => self.apply(Command::Panel(PanelCmd::Over(panel, false))),
      // the keys typed in it are for its panel (`panel.lock`, `panel.undock`, ...)
      WindowEvent::Focused(true) => self.apply(Command::Panel(PanelCmd::Focus(panel))),
      // (as in the main window: a key let go of is told, and one let go of after the window lost the keyboard is not)
      WindowEvent::Focused(false) => self.apply(Command::KeysUp),
      WindowEvent::KeyboardInput { event: k, .. } => self.typed(&k),
      _ => {}
    }
    self.requests(el);
    self.maybe_build();
  }

  /// The timing run's summary: frames a second, each frame's lateness (`Shared::late`: the time
  /// between frames, where they come one after another), the late ones, how long the generation
  /// stood still, the share of the time with nothing new to draw; and its warm-up, apart.
  fn report(&self) {
    let sh = self.shared();
    let p = sh.presents.lock().expect("lock poisoned").clone();
    let mut d = sh.late.lock().expect("lock poisoned").clone();
    if p.len() < 2 || d.is_empty() {
      return;
    }
    let secs = (p[p.len() - 1] - p[0]).as_secs_f64();
    // (a run behind other windows is of another case than a person's: whoever reads its numbers is told. research/tools/bench_ui.py takes
    // `in front`, a tab and `all ` for a good run, and makes one again where anything else follows the tab)
    match sh.behind_us.load(Ordering::Relaxed) as f64 / 1e6 {
      b if b > 0.0 => say!("ghl-ui: in front\t{:.1} of {secs:.1} s: to be timed again", secs - b),
      _ => say!("ghl-ui: in front\tall of {secs:.1} s"),
    }
    // (so is a run in which the display's signal was lost, for whatever reason: its frames came at the waits' time limit)
    match crate::refresh::heard() {
      (_, 0) => {}
      (n, lost) => say!("ghl-ui: the display's refresh signal was lost: {lost} waits ended without it, {n} heard it: to be timed again"),
    }
    let fps = (p.len() - 1) as f64 / secs;
    let waited = sh.idle_us.load(Ordering::Relaxed) as f64 / 1e6;
    let idle = waited / secs * 100.0;
    // the rate while there was something new to draw: the display's, where the window keeps up
    let drawing = if secs - waited > 0.0 { (p.len() - 1) as f64 / (secs - waited) } else { fps };
    let over = d.iter().filter(|&&x| x > 3.0).count() as f64 / d.len() as f64 * 100.0;
    let over_20 = d.iter().filter(|&&x| x > 20.0).count();
    // the stills: from the first frame that shows a generation to the first that shows another,
    // the frames between held
    let shown = sh.shown.lock().expect("lock poisoned").clone();
    let (still, stills_over_20) = stills(&p, &shown);
    // the generations a second over the whole stretch: the session's own figure is of its last half
    // second, in which a pattern may be busier or quieter than it mostly is
    let over_the_run = shown.last().zip(shown.first()).map_or(0.0, |(b, a)| b.saturating_sub(*a) as f64) / secs;
    // the warm-up, apart: its frames count for the bound on gaps too
    let warm = {
      let at = sh.warm_presents.lock().expect("lock poisoned").clone();
      let gap = sh.warm_late.lock().expect("lock poisoned").iter().copied().fold(0.0, f64::max);
      let (still, _) = stills(&at, &sh.warm_shown.lock().expect("lock poisoned"));
      let settled = match *sh.settled.lock().expect("lock poisoned") {
        Some((t, true)) => format!("settled after {t:.3} s"),
        Some((t, false)) => format!("not settled in {t:.1} s"),
        None => "not settled".to_string(),
      };
      format!("{settled}\twarm-up's longest gap {gap:.3} ms\twarm-up's longest still {still:.3} ms")
    };
    // the reclaims in the measured stretch: the session answers when its stride ends
    let reclaims = {
      let s = sh.app.lock().expect("lock poisoned").session.clone();
      match (s.try_read(|u| u.stats().reclaims), *sh.reclaims_from.lock().expect("lock poisoned")) {
        (Ok(end), Some(from)) => end.saturating_sub(from).to_string(),
        _ => "unknown".to_string(),
      }
    };
    d.sort_by(f64::total_cmp);
    let at = |q: f64| d[((d.len() - 1) as f64 * q).round() as usize];
    let (a, st, saver) = {
      let a = sh.app.lock().expect("lock poisoned");
      let st = a.session.status();
      let times: Vec<f64> = p.iter().map(|t| t.duration_since(sh.started).as_secs_f64()).collect();
      (format!("{} ({}x{} px, {})", a.doc.name, a.window_px().0, a.window_px().1, a.view.scale.describe()), st, a.saver.as_ref().map(|s| saver_summary(s, a.now, &times)))
    };
    let mut work = sh.work.lock().expect("lock poisoned").clone();
    work.sort_by(f64::total_cmp);
    // the cap the session was made with, as the window asked for it; `GHL_RAISED_CAP`, where it is
    // set, stands in for it in the library, and is named beside it
    let blocks;
    let cap = {
      let a = sh.app.lock().expect("lock poisoned");
      blocks = if a.blocks_on_device { "on the device" } else { "cut on the host" };
      let asked = match a.raised_cap {
        ghl::live::RaisedCap::Off => "off".to_string(),
        ghl::live::RaisedCap::LeaveOne => "leave one".to_string(),
        ghl::live::RaisedCap::Places(n) => format!("{n} places"),
      };
      match std::env::var("GHL_RAISED_CAP") {
        Ok(v) if !v.trim().is_empty() => format!("{asked} (GHL_RAISED_CAP={} in its place)", v.trim()),
        _ => asked,
      }
    };
    let wk = |q: f64| work.get(((work.len().max(1) - 1) as f64 * q).round() as usize).copied().unwrap_or(0.0);
    let line = format!(
      "{a}\tframes {}\tfps {fps:.1}\tmedian {:.3} ms\tp99 {:.3} ms\tworst {:.3} ms\tover 3 ms {over:.2} %\tgenerations/s {:.3e}\tholder {}\tframe thread's work median {:.3} ms, p99 {:.3} ms\tover 20 ms {over_20}\tlongest still {still:.3} ms\tstills over 20 ms {stills_over_20}\treclaims {reclaims}\tholder switches {}\tsession thread {:?}\tframes thread {}\traised cap {cap}\tzoomed-out frames {blocks}\t{warm}\tidle {idle:.1} %\tfps while drawing {drawing:.1}\tgenerations/s over the run {over_the_run:.4e}\n",
      d.len(),
      at(0.5),
      at(0.99),
      d[d.len() - 1],
      st.rate,
      st.holder.name(),
      wk(0.5),
      wk(0.99),
      sh.holder_switches.load(Ordering::Relaxed),
      ghl::live::SessionConfig::default().priority,
      sh.frames_class.lock().expect("lock poisoned")
    );
    let line = if self.args.undock { format!("{}\tundocked window's frames {}\n", line.trim_end(), sh.panel_frames.load(Ordering::Relaxed)) } else { line };
    // what each overlay shown cost, its means over the run: on the session's thread, to draw
    let line = {
      let a = sh.app.lock().expect("lock poisoned");
      let costs: Vec<String> = a
        .overlays
        .list
        .iter()
        .filter_map(|o| a.overlays.cost(o.ov).map(|c| (o.ov, c)))
        .map(|(ov, c)| {
          let (s, d) = c.means();
          format!("{} {s:.3}/{d:.3}", ov.word().to_lowercase())
        })
        .collect();
      let panels: Vec<&str> = a.layout.panels.iter().filter(|p| matches!(p.shown, Shown::Open | Shown::Max)).map(|p| p.id.name()).collect();
      // what each visual open cost, its means over the run: its fetches on the session's thread
      // and beside the run, its drawing on the frames thread, and how often new data came
      let ms = |m: Option<f64>| m.map_or("-".to_string(), |m| format!("{m:.3}"));
      let visuals: Vec<String> = a
        .layout
        .panels
        .iter()
        .filter(|p| matches!(p.shown, Shown::Open | Shown::Max))
        .filter_map(|p| match p.id {
          PanelId::Vis(v) => Some((v, p.step)),
          _ => None,
        })
        .map(|(v, step)| {
          let fs: Vec<ghl_ui::app::visuals::FetchCost> =
            ghl_ui::app::visuals::Fetch::of(v).into_iter().chain(ghl_ui::app::visuals::Fetch::also(v)).filter_map(|f| a.visuals.fetch_costs.get(&f).copied()).collect();
          let sum = |f: &dyn Fn(&ghl_ui::app::visuals::FetchCost) -> Option<f64>| fs.iter().filter_map(f).reduce(|x, y| x + y);
          let rate = fs.iter().filter_map(|c| c.rate()).reduce(f64::min);
          format!(
            "{} step {} {}/{}/{} at {}",
            v.item(),
            step + 1,
            ms(sum(&|c| c.session.mean())),
            ms(sum(&|c| c.aside.mean())),
            ms(a.visuals.draw_costs.get(&v).and_then(|s| s.mean())),
            rate.map_or("-".to_string(), |r| format!("{r:.0} Hz"))
          )
        })
        .collect();
      // the late frames of the whole run and how many of them carried a cause (phase 3 ends when all
      // do), and the causes
      let log = &a.probe.log;
      let with: u64 = log.causes.iter().map(|c| c.1).sum();
      let causes: Vec<String> = log.causes.iter().map(|(c, n)| format!("{n} {}", c.words())).collect();
      format!(
        "{}\toverlays (session/draw ms) {}\tpanels {}\tvisuals (session/aside/draw ms, data) {}\tlate frames {}, with a cause {with}{}\n",
        line.trim_end(),
        if costs.is_empty() { "none".to_string() } else { costs.join(", ") },
        panels.join(", "),
        if visuals.is_empty() { "none".to_string() } else { visuals.join(", ") },
        log.late_total,
        if causes.is_empty() { String::new() } else { format!(" ({})", causes.join(", ")) }
      )
    };
    let line = match saver {
      Some(s) => format!("{}\t{s}\n", line.trim_end()),
      None => line,
    };
    answer!("{}", line.trim_end_matches('\n'));
    say!("{}", prof_line());
    if let Some(WorstFrame { gap, before, sections: p, at }) = *sh.worst_frame.lock().expect("lock poisoned") {
      // where the longest gap's time went: what the sections do not hold, the thread did not run
      // or waited elsewhere (the top of its loop, a frame it did not draw)
      let held: f32 = before + p[0] + p[1] + p[2] + p[3] + p[4] + p[5] + p[6] + p[8];
      say!(
        "the longest gap, {gap:.3} ms, {at:.3} s into the measured stretch: before its work {before:.3}, lock {:.3} (its wait {:.3}), upload {:.3}, compute {:.3}, draw {:.3}, texture's wait {:.3}, submit {:.3}, after {:.3}, poll {:.3}, the rest {:.3}",
        p[0],
        p[7],
        p[1],
        p[2],
        p[3],
        p[8],
        p[4],
        p[5],
        p[6],
        (gap - held).max(0.0)
      );
    }
    let path = self.args.log.clone().unwrap_or_else(|| files::repo().join("research").join("logs").join(date()).join("ui").join("measure.tsv"));
    if let Err(e) = files::append(&path, line.as_bytes()) {
      say!("ghl-ui: the log {}: {e}", path.display());
    }
  }
}

/// The cursor the window is given as the pointer moves, if any: on the window's own border, the
/// border's; coming off it, the one egui asked for last; anywhere else none, egui's own staying.
/// (egui sets its cursor only when the one it wants changes, so a cursor set here at every move
/// would hide egui's after its first frame.)
fn window_cursor(edge: Option<ResizeDirection>, was_on_border: bool, egui: egui::CursorIcon) -> Option<CursorIcon> {
  match (edge, was_on_border) {
    (Some(d), _) => Some(border_icon(d)),
    (None, true) => Some(winit_icon(egui)),
    (None, false) => None,
  }
}

/// The cursor of the window's border at a side or corner.
fn border_icon(d: ResizeDirection) -> CursorIcon {
  match d {
    ResizeDirection::East | ResizeDirection::West => CursorIcon::EwResize,
    ResizeDirection::North | ResizeDirection::South => CursorIcon::NsResize,
    ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::NwseResize,
    ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::NeswResize,
  }
}

/// egui's cursor as winit names it: those the chrome asks for, the arrow for the rest.
fn winit_icon(c: egui::CursorIcon) -> CursorIcon {
  use egui::CursorIcon as E;
  match c {
    E::PointingHand => CursorIcon::Pointer,
    E::Text => CursorIcon::Text,
    E::Grab => CursorIcon::Grab,
    E::Grabbing => CursorIcon::Grabbing,
    E::Move | E::AllScroll => CursorIcon::Move,
    E::NotAllowed | E::NoDrop => CursorIcon::NotAllowed,
    E::Crosshair => CursorIcon::Crosshair,
    E::Wait => CursorIcon::Wait,
    E::Progress => CursorIcon::Progress,
    E::ResizeHorizontal | E::ResizeEast | E::ResizeWest | E::ResizeColumn => CursorIcon::EwResize,
    E::ResizeVertical | E::ResizeNorth | E::ResizeSouth | E::ResizeRow => CursorIcon::NsResize,
    E::ResizeNwSe | E::ResizeNorthWest | E::ResizeSouthEast => CursorIcon::NwseResize,
    E::ResizeNeSw | E::ResizeNorthEast | E::ResizeSouthWest => CursorIcon::NeswResize,
    _ => CursorIcon::Default,
  }
}

#[cfg(test)]
mod tests {
  use super::stills;

  /// spec: frame.panel-resize
  #[test]
  fn the_window_sets_the_cursor_only_on_its_border_and_gives_egui_its_own_back() {
    use super::{window_cursor, CursorIcon, ResizeDirection};
    let (h, d) = (egui::CursorIcon::ResizeHorizontal, egui::CursorIcon::Default);
    // over a panel's edge, moving: egui's resize cursor stays, frame after frame
    assert_eq!(window_cursor(None, false, h), None, "nothing set over the window's inside: egui's own stays");
    // onto the border, along it, and off it again
    assert_eq!(window_cursor(Some(ResizeDirection::East), false, d), Some(CursorIcon::EwResize));
    assert_eq!(window_cursor(Some(ResizeDirection::SouthEast), true, d), Some(CursorIcon::NwseResize));
    assert_eq!(window_cursor(None, true, h), Some(CursorIcon::EwResize), "off the border, the cursor egui asked for");
    assert_eq!(window_cursor(None, true, d), Some(CursorIcon::Default));
  }
  use std::time::{Duration, Instant};

  #[test]
  fn a_still_runs_from_a_generation_shown_to_the_next_one_shown() {
    let t0 = Instant::now();
    let ms = |m: u64| t0 + Duration::from_millis(m);
    // generation 1 at 0 ms, held at 2 and 4, generation 2 at 25 (a still of 25 ms), then 3 at 27
    // and 4 at 29, the last held at 31 with no change after it
    let at = [ms(0), ms(2), ms(4), ms(25), ms(27), ms(29), ms(31)];
    let shown = [1, 1, 1, 2, 3, 4, 4];
    let (longest, over_20) = stills(&at, &shown);
    assert!((longest - 25.0).abs() < 1e-9, "{longest}");
    assert_eq!(over_20, 1);
    assert_eq!(stills(&at[..1], &shown[..1]), (0.0, 0));
  }

  #[test]
  fn a_thread_joins_mmcss_games_and_leaves_it() {
    // the scheduler needs no rights; it refuses only where its service is not running
    let joined = super::Games::join();
    assert!(joined.is_some(), "MMCSS refused the thread");
    drop(joined);
    let again = super::Games::join();
    assert!(again.is_some(), "the thread could not join again after leaving");
  }

  #[test]
  fn a_thread_in_mmcss_games_takes_each_priority_within_it() {
    let g = super::Games::join().expect("MMCSS took the thread");
    for name in ghl_ui::start::MMCSS {
      let (priority, said) = super::mmcss_priority(name);
      assert_eq!(said, name);
      g.set_priority(priority).unwrap_or_else(|e| panic!("the priority {name}: {e}"));
    }
  }
}
