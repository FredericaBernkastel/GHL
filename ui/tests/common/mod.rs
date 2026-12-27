//! What the scenarios share: an app with a session and no window, keys pressed, frames waited
//! for, and the cells of a frame against the universe's own.
#![allow(dead_code, reason = "each test file uses a part of these helpers")]

mod fell;
pub mod drawing;
pub mod e2e;
pub mod faults;
pub mod gpu;
pub mod session;
pub mod vis;

use std::{
  path::PathBuf,
  sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
  },
  time::{Duration, Instant},
};

use egui::vec2;
use ghl::{
  live::{Frame, Pixels},
  Config, Rect,
};
use ghl_ui::{
  app::{App, AppConfig, Command},
  keys::{Key, Mods, Press},
  settings::Settings,
  vis::VisId,
};

/// An app at 1920 × 1080 points, a point a pixel, on the host's engines, with Hutton32b's 8-bit
/// counter open: the universe the tests were written for, a tick of 272 generations. Its board is
/// the board as shipped with the readout, the drawer and the console open (`apart`).
pub fn app() -> App {
  app_sized(1920.0, 1080.0)
}

pub fn app_sized(w: f32, h: f32) -> App {
  let size = vec2(w, h);
  App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: Config::cpu(), settings: apart(size), ..Default::default() })
}

/// The counter on the whole board as shipped, laid out for `w` × `h`.
pub fn app_shipped(w: f32, h: f32) -> App {
  App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec2(w, h), engines: Config::cpu(), settings: settings(), ..Default::default() })
}

/// An app as the program starts with nothing named: the default preset, on the whole board as
/// shipped.
pub fn app_default() -> App {
  App::new(AppConfig { size: vec2(1920.0, 1080.0), engines: Config::cpu(), settings: settings(), ..Default::default() })
}

/// An app with a pattern of its own, on the board of [`app`].
pub fn app_with(path: PathBuf) -> App {
  let size = vec2(1920.0, 1080.0);
  App::new(AppConfig { open: Some(path), size, engines: Config::cpu(), settings: apart(size), ..Default::default() })
}

/// The settings as shipped with the board as shipped laid out for a window of `size`, but for the
/// readout, the drawer and the console its panels closed: the board the scenarios of the panels,
/// the strip and the universe were written on, nothing else in their way.
pub fn apart(size: egui::Vec2) -> Settings {
  use ghl_ui::board::{Board, PanelId, Shown, SHIPPED};
  let mut s = settings();
  s.board = Board::shipped_in(size);
  s.board_as_shipped = SHIPPED;
  for p in &mut s.board.panels {
    if !matches!(p.id, PanelId::Readout | PanelId::Drawer | PanelId::Console) {
      p.shown = Shown::Closed;
    }
  }
  s
}

/// The settings as shipped, with nothing a person kept.
pub fn settings() -> Settings {
  no_layers();
  Settings::default()
}

/// The settings as the next start has them: both their files written, and read again.
pub fn reopened(s: &Settings) -> Settings {
  let roots = ghl_ui::keep::Roots::here();
  let mut back = read_settings(&ghl_ui::keep::settings_text(s, &roots).expect("the settings as text"));
  let here = ghl_ui::keep::here_text(&s.here).expect("what the machine remembers as text");
  back.here = ghl_ui::keep::here_of(&here).unwrap_or_else(|(line, why)| panic!("line {line:?}: {why}\n{here}"));
  back
}

/// The settings a file with this text has: every line of it is one.
pub fn read_settings(text: &str) -> Settings {
  let (s, strangers) = ghl_ui::keep::settings_of(text, &ghl_ui::keep::Roots::here()).unwrap_or_else(|(line, why)| panic!("line {line:?}: {why}\n{text}"));
  assert_eq!(strangers, [], "{text}");
  s
}

/// The Vulkan layers other programs put into every process (RivaTuner's overlay, OBS's capture) left
/// out of this one: they fall over devices made and let go on several threads at once, as a test
/// program makes them and the program does not. Before the first device, whoever makes it: the driver
/// stays loaded from here on ([`gpu::instance`]).
pub fn no_layers() {
  static ONCE: std::sync::Once = std::sync::Once::new();
  ONCE.call_once(|| {
    std::env::set_var("VK_LOADER_LAYERS_DISABLE", "~implicit~");
    // (and the kernels the tests compile kept apart from the program's: many devices of one process write that file)
    if std::env::var_os("GHL_KERNEL_CACHE").is_none() {
      std::env::set_var("GHL_KERNEL_CACHE", concat!(env!("CARGO_TARGET_TMPDIR"), "/kernels"));
    }
    fell::say();
    gpu::instance();
  });
}

/// The settings as shipped with the universe's ground switched to pure black: for a test that
/// reads the light of a cell or a lamp, so that what it reads is that light alone (the ground has a
/// test of its own, `light.ground`).
#[allow(dead_code)]
pub fn on_black() -> Settings {
  let mut s = settings();
  s.theme.ground = false;
  (s.dressing.dust, s.dressing.corners) = (false, false);
  s
}

/// Nothing on the universe's ground but its cells: no lattice (`scale.grid`), and none of the dressing that lies there (`own.dressing`).
pub fn undressed(s: &mut Settings) {
  s.scale.grid = false;
  (s.dressing.dust, s.dressing.floor, s.dressing.corners) = (false, false, false);
}

/// A key pressed, with the letters it types, as the platform gives them.
fn typed(app: &mut App, p: Press) {
  let text = match p.key {
    Key::Char(c) => Some(c.to_string()),
    Key::Space => Some(" ".to_string()),
    _ => None,
  };
  app.apply(Command::Typed(Some(p), text.filter(|_| !p.mods.ctrl && !p.mods.alt)));
}

pub fn press(app: &mut App, k: Key) {
  typed(app, Press::plain(k));
}

pub fn press_mods(app: &mut App, k: Key, mods: Mods) {
  typed(app, Press::new(k, mods));
}

pub fn ch(app: &mut App, c: char) {
  typed(app, Press::ch(c));
}

/// Characters typed into a text field, as the platform gives them: each a press and its text.
pub fn type_text(app: &mut App, t: &str) {
  for c in t.chars() {
    app.apply(Command::Typed(Some(Press::plain(Key::Char(c.to_ascii_lowercase()))), Some(c.to_string())));
  }
}

/// Wait until `pred` holds of the newest frame, ticking the app as a window would. `timeout` only bounds a test that
/// fails: ten seconds or more, for three others run beside it.
pub fn wait(app: &mut App, timeout: Duration, mut pred: impl FnMut(&App, &Frame) -> bool) -> Option<Arc<Frame>> {
  let t0 = Instant::now();
  let base = app.now;
  loop {
    app.tick(base + t0.elapsed().as_secs_f64());
    let f = app.session.frame();
    if pred(app, &f) {
      return Some(f);
    }
    if t0.elapsed() > timeout {
      return None;
    }
    std::thread::sleep(Duration::from_millis(1));
  }
}

/// Wait for the session to have done every command sent, and a frame to show it.
pub fn settle(app: &mut App) -> Arc<Frame> {
  app.session.settle();
  app.session.frame()
}

/// The cells of a frame of single cells, and what the universe holds in the same view.
pub fn frame_and_universe(app: &App, f: &Frame) -> (Vec<u8>, Vec<u8>) {
  let Pixels::Cells(c) = &f.pixels else { panic!("a frame of single cells, cut on the host") };
  let v = f.view;
  let rect = Rect::new(v.x, v.y, v.w as u64, v.h as u64);
  let want = app.session.with(move |u| {
    let mut out = vec![0u8; (rect.w * rect.h) as usize];
    u.read_region(rect, &mut out);
    out
  });
  (c.clone(), want)
}

/// The research's patterns folder.
pub fn research(rel: &str) -> PathBuf {
  ghl_ui::files::repo().join("research").join("patterns").join(rel)
}

/// Hutton32-Computer's patterns, as the repository holds them (the submodule `research/hutton32-computer`).
#[allow(dead_code)]
pub fn hutton32(rel: &str) -> PathBuf {
  ghl_ui::files::repo().join("research").join("hutton32-computer").join(rel)
}

/// Golly's collection of patterns, as the repository holds it (the submodule `research/golly`).
pub fn golly(rel: &str) -> PathBuf {
  ghl_ui::files::repo().join("research").join("golly").join("Patterns").join(rel)
}

/// The program itself, as cargo built it for the tests.
pub const GHL_UI: &str = env!("CARGO_BIN_EXE_ghl-ui");

/// A folder of the test's own in the place of the one with the settings of whoever runs the tests: what a start of the program has for `APPDATA`.
pub fn nobodys() -> PathBuf {
  let d = scratch("nobody", b"").with_file_name("appdata");
  std::fs::create_dir_all(&d).expect("a scratch folder");
  d
}

/// A start of the program `exe`, by nobody: it neither reads the settings of whoever runs the tests nor writes any there. (Every start in a test is
/// one of these: `lint::no_test_starts_the_program_with_a_persons_settings`.)
pub fn starts(exe: impl AsRef<std::path::Path>) -> std::process::Command {
  let mut c = std::process::Command::new(exe.as_ref());
  c.env("APPDATA", nobodys());
  c
}

/// A file in a folder of the test's own (each has a thread of its own: two that write a glider do not write the same one).
pub fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
  static TESTS: AtomicU32 = AtomicU32::new(0);
  thread_local!(static TEST: u32 = TESTS.fetch_add(1, Ordering::Relaxed));
  let dir = std::env::temp_dir().join(format!("ghl-ui-tests-{}", std::process::id())).join(TEST.with(u32::to_string));
  std::fs::create_dir_all(&dir).expect("a scratch folder");
  let p = dir.join(name);
  std::fs::write(&p, bytes).expect("a scratch file");
  p
}

/// A glider, heading down and right.
pub const GLIDER: &str = "#N Glider\nx = 3, y = 3, rule = B3/S23\nbob$2bo$3o!\n";

/// What the renderer draws over the cells of the newest frame.
pub fn marks(app: &App) -> ghl_ui::app::scene::Marked {
  app.dynamic(&app.session.frame(), &app.session.status()).marks
}

/// The generation the session is at, all commands done.
pub fn generation(app: &mut App) -> u64 {
  app.session.settle();
  app.session.status().generation
}

/// A minute after the pattern was opened, all of it played: the readout no longer says that the GPU is ready, which on another
/// machine took another time.
pub fn opened_long_ago(app: &mut App) {
  app.started = app.now - 60.0;
  app.played = 60.0;
}

/// Ticks of the app's clock, as frames would give them, for `secs`.
pub fn run_for(app: &mut App, secs: f64) {
  let t0 = Instant::now();
  let base = app.now;
  while t0.elapsed().as_secs_f64() < secs {
    app.tick(base + t0.elapsed().as_secs_f64());
    std::thread::sleep(Duration::from_millis(2));
  }
}

pub fn vec(w: f32, h: f32) -> egui::Vec2 {
  vec2(w, h)
}

/// The run held on `k`, once the session says so. (Plain cells are refused while a race tries them:
/// their tiles are out in its trial. Held on the recursion before, nothing is raced.)
#[allow(dead_code)]
pub fn hold(a: &mut App, k: ghl::EngineKind) {
  a.session.hold(Some(k));
  let held = wait(a, Duration::from_secs(20), |a, _| a.session.status().held == Some(k));
  assert!(held.is_some(), "held on {}: {:?}", k.name(), a.session.status().hold_refused);
}

/// The run of squares.rle up to generation 20,480 as a picture's chart of it has it: a point a
/// generation over the last [`SQUARES_LOG`], each generation stepped by plain cells alone on a
/// universe of the test's own, their counts exact and their time 25 µs a generation. (A session
/// races its engines, and which of them ran a generation, and so the counts of its log, turn on
/// the machine's load: a chart of the session's own log was not the same twice.)
#[allow(dead_code)]
pub fn squares_log() -> Vec<ghl_ui::app::vis_eng::RunPoint> {
  use std::sync::OnceLock;
  static LOG: OnceLock<Vec<ghl_ui::app::vis_eng::RunPoint>> = OnceLock::new();
  LOG.get_or_init(|| squares_run(SQUARES_LOG)).clone()
}

/// [`squares_log`] over the last `n` generations.
pub fn squares_run(n: u64) -> Vec<ghl_ui::app::vis_eng::RunPoint> {
  let loaded = ghl::Pattern::load(hutton32("misc/squares.rle")).expect("squares.rle");
  let rule = ghl::Rule::named(&loaded.rule).expect("its rule");
  let mut u = ghl::Universe::new(rule, ghl::Config::cpu()).expect("a universe");
  u.load(&loaded.pattern, (0, 0)).expect("loaded");
  u.hold(Some(ghl::EngineKind::Host)).expect("held on the recursion");
  u.step(20480 - n);
  u.hold(Some(ghl::EngineKind::HostCells)).expect("held on plain cells");
  let base = u.work();
  let mut v = Vec::new();
  for k in 0..=n {
    if k > 0 {
      u.step(1);
    }
    v.push(ghl_ui::app::vis_eng::RunPoint {
      generation: 20480 - n + k,
      work: u.work().since(&base),
      holder: ghl::EngineKind::HostCells,
      plain: (k > 0).then(|| ghl::EngineTime { generations: k, cell_updates: k as f64 * 650.0 * 423.0, wall: Duration::from_micros(25 * k) }),
      grid: None,
      ran: 25e-6 * k as f64,
      at: k as f64 / 60.0,
    });
  }
  v
}

/// The generations of [`squares_log`].
#[allow(dead_code)]
pub const SQUARES_LOG: u64 = 300;

/// The probe's readings of the cell under the cursor taken, where its panel is there: a picture made
/// before has their labels without their numbers.
#[allow(dead_code)]
pub fn probed(a: &mut App) {
  use ghl_ui::layout::PanelId;
  if !a.layout.panel(PanelId::Probe).is_some_and(|p| p.seen()) || a.cursor.is_none() {
    return;
  }
  wait(a, Duration::from_secs(10), |a, f| a.probe.job.is_none() && a.probe.asked.is_some_and(|(_, at, g)| at == a.cursor && g == f.generation)).expect("the probe's readings");
}

/// What the visuals show of time held for a picture: what each fetch took (its foot says it),
/// when its data came (a cell that changed has fallen back), and plain cells' own time in the
/// run's log, 20 µs a generation.
#[allow(dead_code)]
pub fn pin_fetches(a: &mut App) {
  a.visuals.pin = Some(20e-6);
  for p in &mut a.visuals.run.points {
    let g = p.generation;
    p.plain = p.plain.map(|t| ghl::EngineTime { generations: g, cell_updates: t.cell_updates, wall: Duration::from_micros(20 * g) });
  }
  a.visuals.run_shared = None;
  for g in a.visuals.got.values_mut() {
    g.took = 20e-6;
    g.at = -1e9;
  }
}

/// The app's log of the run held as [`squares_log`], with the visuals' measured times pinned
/// ([`pin_fetches`]): for a picture that charts the squares' run.
#[allow(dead_code)]
pub fn pin_squares_run(a: &mut App) {
  pin_run(a, squares_log());
}

/// [`pin_squares_run`] with a log of another length ([`squares_run`]).
#[allow(dead_code)]
pub fn pin_run(a: &mut App, points: Vec<ghl_ui::app::vis_eng::RunPoint>) {
  pin_fetches(a);
  let begun = a.visuals.run.begun;
  a.visuals.run = ghl_ui::app::vis_eng::RunLog { points, begun };
  a.visuals.run_shared = None;
  // what a visual keeps beside its data was made with the session's log
  let run = std::sync::Arc::new(a.visuals.run.clone());
  for g in a.visuals.got.values_mut() {
    if let Some(k) = g.derived.as_ref().and_then(|d| d.downcast_ref::<ghl_ui::app::vis_eng::CellsKept>()) {
      g.derived = Some(std::sync::Arc::new(ghl_ui::app::vis_eng::CellsKept { run: run.clone(), sel: k.sel.clone(), locator_at: k.locator_at }));
    }
  }
}

/// The app's clock moved on by `secs` in steps of `step`, faster than the real time the universe
/// plays in. A step waits until the universe has moved on a generation, the box the app asked for at
/// that step has come back, and the visuals have what they would have by then: data each that is
/// open, a word that lives those that follow one (where the last one died, another is picked a
/// second later, by the wall's clock), the GPU's epoch those drawn over the cells. It is what a
/// window's quarter of a second always holds (so no `step` is shorter than that while the universe
/// plays). Without the wait, a busy machine (the other tests drawing, a recursion in flight that the
/// box waits on) could let ten of the app's seconds pass with no box at all, and the saver would
/// leave a glider as settled, or a visual as having nothing to show.
pub fn run_clock(app: &mut App, secs: f64, step: f64) {
  let t0 = app.now;
  // (a hair over: rounded to less than a quarter of a second, one would ask for no box, and wait its three seconds for it)
  let step = step + 1e-9;
  let mut t = t0;
  while t < t0 + secs {
    t += step;
    let before = app.session.status().generation;
    app.tick(t);
    std::thread::sleep(Duration::from_millis(20));
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
      let st = app.session.status();
      let asked = app.bbox.is_some_and(|(_, at)| at >= t);
      let turns: Vec<VisId> = app.saver.iter().flat_map(|s| s.show.turns.iter().map(|t| t.vis)).collect();
      let of_word = |v: VisId| matches!(ghl_ui::app::visuals::Fetch::of(v), Some(ghl_ui::app::visuals::Fetch::Word));
      let data = app.open_visuals().iter().all(|&v| app.shown_of(v).0.is_some()) && turns.iter().all(|&v| !(of_word(v) || v.over_cells()) || app.shows_something(v));
      if !st.running || (st.generation != before && asked && data) {
        break;
      }
      std::thread::sleep(Duration::from_millis(2));
      app.tick(t);
    }
  }
}

/// Until the saver has opened its entry and set it going.
pub fn applied(app: &mut App) {
  for _ in 0..2000 {
    let t = app.now + 0.01;
    app.tick(t);
    if app.saver.as_ref().is_some_and(|s| s.applied) {
      return;
    }
    std::thread::sleep(Duration::from_millis(2));
  }
  panic!("the entry did not open");
}
