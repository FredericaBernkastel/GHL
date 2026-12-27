//! A universe behind a thread of its own, driven the way a front end drives one: played and
//! paused, stepped a generation at a time, edited, rewound to where it started, at a speed that
//! changes while it runs, and read as frames of a viewport that are published as they are
//! stepped, up to several hundred a second.
//!
//! ```no_run
//! use ghl::{live::{Session, SessionConfig, Speed, View}, Config, Pattern, Rule, Universe};
//! let mut u = Universe::new(Rule::named("B3/S23")?, Config::default())?;
//! u.load(&Pattern::load("glider.rle")?.pattern, (0, 0))?;
//! let s = Session::new(u, SessionConfig { view: View::cells(-64, -64, 256, 256), ..Default::default() });
//! s.set_speed(Speed::PerSecond(60.0));
//! s.play();
//! let frame = s.frame();                 // the newest frame; never waits for the engine
//! s.pause();
//! s.step(1);                             // a keypress
//! s.edit(vec![((3, 3), 1)]);
//! s.rewind();                            // the state it was started (or last edited at its start) with
//! # Ok::<(), ghl::Error>(())
//! ```
//!
//! The session's thread owns the universe. Every call here queues a command and returns at once;
//! commands that change what is shown (pause, a step, an edit, a rewind, a new speed) interrupt
//! the stride in progress, so they take effect within the time the engine needs to see an
//! interrupt, whatever the stride's length. What the universe learned is never thrown away for
//! them: an interrupted stride of the recursion leaves its results memoized, and a rewind goes to
//! a kept root of the same quadtree.
//!
//! A frame is cut from whatever holds the state (the quadtree, the tiles of plain cells, the
//! GPU's grid) at the cost of the cells in view. With overlays, it also carries what the engines
//! show of themselves ([`Overlay`]).

use std::{
  any::Any,
  collections::VecDeque,
  sync::{
    atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    mpsc, Arc, Condvar, Mutex,
  },
  time::{Duration, Instant},
};

use crate::{
  io::Pattern,
  kept::{Copied, Copying, Held, Kept, Shelf},
  query::{EngineKind, Rect, StepReport},
  universe::{Interrupt, Snapshot, Universe},
};

/// How fast a playing session advances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Speed {
  /// So many generations a second: one at a time up to the frame rate, above it in strides of a
  /// power of two (which the recursion memoizes best) at even intervals. A universe that cannot
  /// keep the pace runs as fast as it can; [`Status::rate`] says how fast that is.
  PerSecond(f64),
  /// `2^k` generations per frame (Golly's step exponent): the way to cross long times with the
  /// recursion.
  Stride(u32),
  /// As many generations as fit a frame, in strides that adapt to the frame's time.
  Max,
}

/// What a frame shows: `w × h` pixels, each a block of `2^level` cells a side; pixel `(i, j)`
/// starts at cell `((x + i) << level, (y + j) << level)`. At level 0 a pixel is a cell and `x`,
/// `y` are cell coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct View {
  pub x: i64,
  pub y: i64,
  pub w: u32,
  pub h: u32,
  pub level: u32,
}

impl View {
  /// A view of single cells with its corner at cell `(x, y)`.
  pub fn cells(x: i64, y: i64, w: u32, h: u32) -> View {
    View { x, y, w, h, level: 0 }
  }
  /// The cells in view, cut at the coordinates' ends (a view of 2^62 cells a pixel reaches past
  /// them).
  pub fn rect(&self) -> Rect {
    let l = self.level.min(63);
    let cut = |v: i128| v.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
    let (x0, y0) = (cut((self.x as i128) << l), cut((self.y as i128) << l));
    let (x1, y1) = (cut((self.x as i128 + self.w as i128) << l), cut((self.y as i128 + self.h as i128) << l));
    Rect::from_corners(x0, y0, x1, y1)
  }
  pub fn pixels(&self) -> usize {
    self.w as usize * self.h as usize
  }
}

/// A frame's pixels, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pixels {
  /// level 0: the state of each cell
  Cells(Vec<u8>),
  /// above: the live cells in each block
  Counts(Vec<u32>),
  /// above, for a rule of more than two states once the front end gave a palette
  /// ([`Session::set_palette`]): the live cells in each block and the mean of their colours in
  /// linear light, RGB9E5 ([`crate::blocks`]; a block without live cells has no colour to read)
  Colours { live: Vec<u32>, mean: Vec<u32> },
}

/// What an engine shows of itself in a frame, on request.
#[derive(Clone)]
pub enum Overlay {
  /// the rectangle of the live cells
  BoundingBox,
  /// the host's tiles of plain cells in view: which exist, which were stepped in the last
  /// generation and how many of their strips, which the next generation steps
  CellTiles,
  /// the cells the events evaluate next (rules without a gate network)
  Events,
  /// the quadtree's nodes of side `2^level` in view, by ID: equal IDs are equal content. Brings the
  /// state into the quadtree for every frame: free while the recursion runs, the cost of the
  /// universe per frame while plain cells or the GPU hold the state
  Nodes { level: u32 },
  /// the GPU's dense grid and the flags of its active tiles (a read-back per frame)
  GpuTiles,
  /// per tile of the last sweep's level in view, whether the window of the 2×2 tiles that ends at
  /// it was memoized at the frame's generation: a hit, a miss (computed when it is next asked
  /// for) or empty ([`Universe::outcome_tiles`]). Brings the state into the quadtree for every
  /// frame, as `Nodes` does
  Outcomes,
  /// anything else, computed on the session's thread with the universe at the frame's generation:
  /// marks, or data for a front end's visual in [`Layer::payload`] ([`Layer::of`])
  Custom(LayerFn),
}

/// Makes an overlay's layer for a frame, on the session's thread ([`Overlay::Custom`]).
pub type LayerFn = Arc<dyn Fn(&mut Universe, &View) -> Layer + Send + Sync>;

impl std::fmt::Debug for Overlay {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Overlay::BoundingBox => write!(f, "BoundingBox"),
      Overlay::CellTiles => write!(f, "CellTiles"),
      Overlay::Events => write!(f, "Events"),
      Overlay::Nodes { level } => write!(f, "Nodes {{ level: {level} }}"),
      Overlay::GpuTiles => write!(f, "GpuTiles"),
      Overlay::Outcomes => write!(f, "Outcomes"),
      Overlay::Custom(_) => write!(f, "Custom"),
    }
  }
}

/// A mark of an overlay: a rectangle of cells with what it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
  pub rect: Rect,
  /// what the mark is, by overlay (see [`Layer`])
  pub kind: u32,
  /// a number that goes with it: an ID, a count, a mask
  pub value: u64,
}

/// One overlay of a frame.
///
/// * `bounding box`: one mark.
/// * `cell tiles`: a mark per tile of 64×64 cells; `kind` 0 exists, 1 stepped in the last
///   generation, 2 stepped and on the list for the next, 3 not stepped but on the list; `value`:
///   the mask of the strips stepped (of sixteen, the top strip the lowest bit) in the low 16 bits,
///   the mask of the strips that changed above.
/// * `events`: a mark per cell on the list.
/// * `nodes`: a mark per node, `value` its ID; `kind` 0 empty, 1 not.
/// * `gpu tiles`: kind 0 the grid, 1 where cells may be live, 2 the tiles of the last dispatch,
///   3 a tile with a flag (`value`: its flags).
/// * `outcomes`: a mark per tile that is not empty; `kind` 0 a hit, 1 a miss; `value` the tiles'
///   level.
///
/// An [`Overlay::Custom`] layer may carry anything else in `payload`: what a front end's visual
/// fetches from the universe, computed on the session's thread at the frame's generation and
/// handed over with the frame (no marks needed). Read it back with [`Layer::data`].
#[derive(Clone, Default)]
pub struct Layer {
  pub name: String,
  pub marks: Vec<Mark>,
  /// lines for a legend
  pub text: Vec<String>,
  /// what the layer took on the session's thread, with the frame it came with (set by the session
  /// for every overlay, a custom one as well: what its closure returns is overwritten)
  pub took: Duration,
  /// a payload of a custom overlay, shared by every copy of the frame; the built-in overlays carry
  /// none
  pub payload: Option<Arc<dyn Any + Send + Sync>>,
}

impl Layer {
  /// A layer that carries `value` and nothing else, for a custom overlay that fetches data.
  pub fn of<T: Any + Send + Sync>(name: impl Into<String>, value: T) -> Layer {
    Layer { name: name.into(), payload: Some(Arc::new(value)), ..Default::default() }
  }

  /// The payload as a `T`, if there is one of that type.
  pub fn data<T: Any + Send + Sync>(&self) -> Option<&T> {
    self.payload.as_deref()?.downcast_ref()
  }
}

impl std::fmt::Debug for Layer {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Layer")
      .field("name", &self.name)
      .field("marks", &self.marks)
      .field("text", &self.text)
      .field("took", &self.took)
      .field("payload", &self.payload.as_ref().map(|_| ".."))
      .finish()
  }
}

/// Two layers are equal when their marks, text and time are and they share one payload (or carry
/// none): a payload is compared by identity, not by value.
impl PartialEq for Layer {
  fn eq(&self, o: &Layer) -> bool {
    self.name == o.name
      && self.marks == o.marks
      && self.text == o.text
      && self.took == o.took
      && match (&self.payload, &o.payload) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
      }
  }
}

impl Eq for Layer {}

/// A published frame.
#[derive(Clone, Debug)]
pub struct Frame {
  /// counts the frames of a session from 1; 0: none yet
  pub seq: u64,
  pub generation: u64,
  pub view: View,
  pub pixels: Pixels,
  pub layers: Vec<Layer>,
  /// what held the state the frame was cut from
  pub holder: EngineKind,
  /// the time to cut the frame, overlays included
  pub render: Duration,
  pub at: Instant,
  /// the frame's cells on the front end's device, where the session was given one and the view
  /// is of single cells ([`SessionConfig::frame_device`]): `pixels` is then empty, and nothing was
  /// cut cell by cell. Draw it with [`crate::frame_wgsl`], submitted on the device's queue before
  /// the frame is let go of ([`crate::gpu::frames`] says why). A zoomed-out view's frame comes on
  /// the device as well where [`SessionConfig::blocks_on_device`] asks for it and the GPU holds
  /// the state: its layout is then [`crate::gpu::frames::FrameLayout::Blocks`], its pixels the
  /// kind (counts or colours) the frame would have had, empty
  #[cfg(feature = "gpu")]
  pub gpu: Option<crate::gpu::frames::GpuFrame>,
  /// the generations since the frame before, counted per cell, where the session was asked for
  /// them ([`Session::set_blend`]): `Err` says why the frame shows only its last generation
  pub blend: Option<Result<crate::blend::Blend, crate::blend::NoBlend>>,
}

/// Where a session stands; a copy, refreshed after every stride and command.
#[derive(Clone, Debug)]
pub struct Status {
  pub running: bool,
  pub generation: u64,
  pub speed: Speed,
  /// generations a second over the last half second of playing
  pub rate: f64,
  /// frames published a second, over the same time
  pub frame_rate: f64,
  /// the engine of the last stride, and what holds the state
  pub engine: Option<EngineKind>,
  pub holder: EngineKind,
  /// the last stride: generations and time
  pub stride: (u64, Duration),
  /// live cells; refreshed a few times a second
  pub population: u128,
  /// generations still to run of the steps asked for, falling stride by stride (a pause drops them)
  pub pending_steps: u64,
  /// the generation a rewind goes back to
  pub origin: u64,
  pub frames: u64,
  /// strides cut short by a command
  pub interrupts: u64,
  /// the races held among the engines while playing, and those not held for the pause they
  /// would have taken ([`SessionConfig::race_pause`])
  pub races: crate::Races,
  /// the GPU's engines: there, being compiled, or why not
  pub gpu: GpuState,
  /// what the session does beside its strides that takes a visible time, for a front end to show
  /// (a spinner with its text): the GPU's kernels being compiled, a race in the background, a
  /// reclaim in parts, the recursion catching up with content new to it ([`crate::Activity`]); empty
  /// when nothing is
  pub background: Vec<crate::Activity>,
  /// the last [`LONG_STRIDES`] strides that took longer than a frame's interval, the oldest first,
  /// with what they spent their time on: none is lost between two frames that read the status,
  /// as long as fewer than that many came between them (their `seq` tells)
  pub long_strides: Vec<LongStride>,
  /// the engine the run is held on, while the hold is in force ([`Session::hold`])
  pub held: Option<EngineKind>,
  /// the last hold asked for that the universe refused, and why; cleared by the next hold or
  /// release that takes ([`Session::hold`])
  pub hold_refused: Option<(EngineKind, String)>,
  /// the engines left out of the race ([`Session::race_among`], [`crate::Universe::left_out`]), in
  /// the order of [`crate::RACE_ENGINES`]: no stride or trial goes to them unless the run is held
  /// on one; empty while every engine races
  pub left_out: Vec<EngineKind>,
  /// the last choice of the race's engines that the universe refused, and why; cleared by the next
  /// choice that takes ([`Session::race_among`])
  pub among_refused: Option<String>,
  /// the session's thread stopped on a panic, with its message ([`Session::stopped`]): no stride,
  /// frame or command follows, `running` is false, no steps are pending and nothing is in the
  /// background
  pub stopped: Option<String>,
  /// the generation at which the run stopped at the universe's edge ([`crate::Universe::edge`]): a
  /// live cell came to it, the run paused and the steps asked for were dropped. Cleared by an edit,
  /// a rewind, a restore or a load, and once a stride runs again
  pub edge: Option<u64>,
  /// the universe stands at the end of the count, generation 2^62 ([`crate::END`]): a run that
  /// came to it paused there and dropped the steps asked for, and play and steps run nothing more
  /// (a rewind goes back from there)
  pub end: bool,
}

/// The session's thread stopped on a panic ([`Session::try_read`]); its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped(pub String);

impl std::fmt::Display for Stopped {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "the session's thread stopped: {}", self.0)
  }
}

impl std::error::Error for Stopped {}

/// A mutex's value whoever panicked while holding it: a session's thread that stopped on a panic
/// leaves its locks to the front end as they were.
fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
  m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The message of a caught panic.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
  payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic".to_string())
}

/// How long after the last stride of the steps asked for a paused session keeps a trial that is on:
/// a key held or pressed again asks for the next generation sooner.
const STANDS: Duration = Duration::from_millis(250);

/// The long strides a status keeps ([`Status::long_strides`]).
pub const LONG_STRIDES: usize = 16;

/// A stride that took longer than a frame's interval ([`Status::long_strides`]).
#[derive(Clone, Debug, PartialEq)]
pub struct LongStride {
  /// counts the session's long strides from 1
  pub seq: u64,
  /// the generation it ended at
  pub generation: u64,
  /// its time
  pub wall: Duration,
  /// the work of the kinds that make a stride long that ran meanwhile, the longest first
  /// ([`crate::StepReport::parts`]); empty where the engine's own steps took the time
  pub parts: Vec<(crate::Part, Duration)>,
  /// when it ended
  pub at: Instant,
}

/// Where a session's GPU engines stand.
#[derive(Clone, Debug, PartialEq)]
pub enum GpuState {
  /// the universe runs on the host's engines alone
  None,
  /// the rule's kernels are being compiled on a thread of their own ([`Session::attach_gpu`]);
  /// the session plays on meanwhile
  Compiling,
  /// the GPU's active tiles join the duels; the seconds its kernels took to get ready
  Ready { seconds: f64 },
  /// no GPU, or its kernels failed
  Failed(String),
}

/// How a session starts.
#[derive(Clone, Debug)]
pub struct SessionConfig {
  pub view: View,
  pub speed: Speed,
  /// the least time between two frames: the display's refresh interval (2 ms for 500 Hz)
  pub frame_interval: Duration,
  /// a new view is shown with the next frame; when a stride has been running this long since it
  /// was asked for, the stride is interrupted for it (every other stride at most, so that the
  /// universe still advances)
  pub view_patience: Duration,
  pub overlays: Vec<Overlay>,
  /// a colour per state in linear light, for the frames of zoomed-out views ([`Session::set_palette`])
  pub palette: Option<Vec<[f32; 3]>>,
  /// count the generations within each frame ([`Session::set_blend`])
  pub blend: bool,
  /// the longest a race of the engines may hold a frame up ([`Universe::set_race_pause`]);
  /// `None`: a frame interval, 8 ms at the least and 50 ms at the most
  pub race_pause: Option<Duration>,
  /// the device the front end draws with: frames of single cells are made on it
  /// ([`Universe::device_frame`], [`Frame::gpu`]) instead of being cut cell by cell on the
  /// session's thread. The universe's GPU, if it has one, should be on the same device
  /// ([`crate::GpuContext::from_device`]), so that the frames of its state are copies made on it
  #[cfg(feature = "gpu")]
  pub frame_device: Option<crate::GpuContext>,
  /// with a frame device, zoomed-out frames are made on it as well where the GPU holds the state:
  /// their blocks reduced from its grid ([`Universe::device_blocks`], [`Frame::gpu`] of layout
  /// [`crate::gpu::frames::FrameLayout::Blocks`]), so that the state stays on the GPU and a race in
  /// the background goes on, where a frame cut on the host carried the whole state to the host's
  /// quadtree every frame. Off by default: a front end that draws such frames turns it on
  #[cfg(feature = "gpu")]
  pub blocks_on_device: bool,
  /// the priority of the session's thread, and of the threads its strides wait for
  pub priority: Priority,
  /// how many of the session's threads may run raised at once, its own included ([`RaisedCap`]:
  /// no cap unless asked for)
  pub raised_cap: RaisedCap,
}

/// The priority of a session's thread among the machine's threads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Priority {
  /// above the threads of normal priority (Windows' `THREAD_PRIORITY_ABOVE_NORMAL`), so that where
  /// every core is busy the frames do not wait a scheduler's quantum (some 30 ms) for a core; the
  /// threads a stride waits for get the same, the challengers of a race run below normal. Where
  /// every core is busy a thread of another program that waited some seconds for a core is lifted
  /// to 15 for a quantum, and takes the core of one at this priority: a frame now and then comes
  /// two clock ticks late. (On Linux an unprivileged thread cannot be raised, and this is `Normal`.)
  AboveNormal,
  /// the priority the thread is made with
  Normal,
  /// the highest of the process's class (Windows' `THREAD_PRIORITY_TIME_CRITICAL`, 15): where
  /// every core is busy, the scheduler lifts a thread that waited some seconds for a core to 15 for
  /// a quantum, and one of equal priority does not take the core from the session's thread. The
  /// threads a stride waits for get the same, and hold each core they run on at 15 as long as they
  /// compute.
  TimeCritical,
  /// above normal, and in the multimedia class scheduler's task "Games" (Windows' own way for the
  /// threads of games and players: the realtime range for most of each of its periods, the rest,
  /// a fifth by default, left to the others); the threads a stride waits for join it as well.
  /// Where the scheduler refuses (it says so once on standard error), as
  /// [`Priority::AboveNormal`]. The default: on a machine whose every core was busy it kept every
  /// frame within 18.7 ms where above normal lost one of 52.6 ms to another program's lifted
  /// thread (as [`Priority::TimeCritical`] did, which leaves the rest of the machine nothing).
  #[default]
  Mmcss,
}

impl Priority {
  /// The priority named `above`, `normal`, `critical` or `mmcss`: what `GHL_PRIORITY` may name for
  /// [`SessionConfig::default`].
  pub fn named(name: &str) -> Option<Priority> {
    match name {
      "above" => Some(Priority::AboveNormal),
      "normal" => Some(Priority::Normal),
      "critical" => Some(Priority::TimeCritical),
      "mmcss" => Some(Priority::Mmcss),
      _ => None,
    }
  }
  /// The thread priority the session's thread is set to, if any.
  fn level(self) -> Option<crate::prio::Level> {
    match self {
      Priority::AboveNormal | Priority::Mmcss => Some(crate::prio::ABOVE_NORMAL),
      Priority::TimeCritical => Some(crate::prio::TIME_CRITICAL),
      Priority::Normal => None,
    }
  }
}

/// How many of a session's threads may run raised at once (above normal priority, or in the
/// multimedia class scheduler: [`Priority`]), the session's own included
/// ([`SessionConfig::raised_cap`]). With a cap, the pools of its strides (the recursion's workers
/// where [`crate::Config::threads`] asks for them, plain cells' tiles, the brute force's bands) are
/// as large as the places left, and a thread made past them runs at normal priority. Off by default
/// (the user's choice of 2026-12-09): under four busy programs on four logical processors the
/// frames came as well without it as with it (research/logs/2026-12-08/reclaim-keep, batch 10), and
/// it costs plain cells and the brute force a thread of the four there, up to a quarter. A front end
/// offers it as a setting. `GHL_RAISED_CAP` (`none`, `leave-one` or a number), where it is set,
/// stands in for every session's, for runs that compare them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RaisedCap {
  /// no cap: every pool as large as the machine
  #[default]
  Off,
  /// one fewer than the machine's logical processors (one at the least), so that where every core
  /// is busy one is left to the front end's frames thread
  LeaveOne,
  /// this many at the most (one at the least)
  Places(usize),
}

impl RaisedCap {
  /// The places the session has, `None` for no cap (`GHL_RAISED_CAP` in its place where it is set).
  pub(crate) fn places(self) -> Option<usize> {
    match crate::prio::cap_override().unwrap_or(self) {
      RaisedCap::Off => None,
      RaisedCap::LeaveOne => Some(crate::prio::leave_one()),
      RaisedCap::Places(n) => Some(n.max(1)),
    }
  }
}

impl Default for SessionConfig {
  fn default() -> Self {
    SessionConfig {
      view: View::cells(0, 0, 256, 256),
      speed: Speed::PerSecond(30.0),
      frame_interval: Duration::from_micros(16_667),
      view_patience: Duration::from_millis(50),
      overlays: Vec::new(),
      palette: None,
      blend: false,
      race_pause: None,
      #[cfg(feature = "gpu")]
      frame_device: None,
      #[cfg(feature = "gpu")]
      blocks_on_device: false,
      // (`GHL_PRIORITY`, where it is set, for runs that compare the priorities: [`Priority::named`])
      priority: std::env::var("GHL_PRIORITY").ok().and_then(|p| Priority::named(p.trim())).unwrap_or_default(),
      raised_cap: RaisedCap::Off,
    }
  }
}

/// What a front end has done to the universe on the session's thread, and what it only looks at there.
type Change = Box<dyn FnOnce(&mut Universe) + Send>;
type Look = Box<dyn FnOnce(&Universe) + Send>;

enum Cmd {
  #[cfg(feature = "gpu")]
  FrameDevice(Option<Box<crate::GpuContext>>),
  Play,
  Pause,
  Step(u64),
  Speed(Speed),
  View(View),
  FrameInterval(Duration),
  RacePause(Option<Duration>),
  Hold(Option<EngineKind>),
  RaceAmong(Vec<EngineKind>),
  Edit(Vec<((i64, i64), u8)>),
  Paste(Box<Pattern>, (i64, i64)),
  ClearRect(Rect),
  Clear,
  Rewind,
  SetOrigin,
  Keep(Kept),
  GoTo(Kept),
  /// a kept state for a universe of its own ([`Session::copy_of`])
  CopyOf(Kept, mpsc::Sender<CopiedState>),
  /// the last clone of the handle with this number was dropped ([`Kept`])
  LetGo(u64),
  Overlays(Vec<Overlay>),
  Palette(Option<Vec<[f32; 3]>>),
  Blend(bool),
  With(Change),
  /// a look at the universe that changes nothing ([`Session::read`])
  Read(Look),
  /// one that waits for a recursion in flight to be home ([`Session::read_when_home`])
  ReadHome(Look),
  /// a change of the universe's engines or limits that leaves its cells as they are: not an edit
  Engines(Change),
  /// answered once nothing is left to do of what was asked before, and a frame shows it
  Settle(mpsc::Sender<()>),
  Quit,
}

type FrameHook = Arc<dyn Fn() + Send + Sync>;

/// A kept state as the session's thread hands it out: the rule, the lattice its quadtree is on, the
/// state and its generation.
type CopiedState = (crate::Rule, u32, Copied, u64);

/// A state in the quadtree whose nodes are read out between the strides ([`Session::copy_of`]).
struct CopyOut {
  of: Snapshot,
  work: Option<Box<Copying>>,
  asked: Instant,
  to: mpsc::Sender<CopiedState>,
}

/// How long the nodes of a kept state are read out in turns, and waited for while the recursion is
/// out with them, before they are read in one go.
const COPY_PATIENCE: Duration = Duration::from_secs(1);
/// Such a turn between two strides of a run.
const COPY_TURN: Duration = Duration::from_micros(500);

struct Shared {
  queue: Mutex<VecDeque<Cmd>>,
  wake: Condvar,
  interrupt: Interrupt,
  frame: Mutex<Arc<Frame>>,
  frame_cv: Condvar,
  /// called on the session's thread after each new frame, and at a change of the status that none
  /// follows ([`Session::on_frame`])
  frame_hooks: Mutex<Vec<FrameHook>>,
  status: Mutex<Status>,
  /// the GPU's kernels being compiled ([`Session::attach_gpu`]): since when, and the rule's gates
  compiling: Mutex<Option<(Instant, Option<usize>)>>,
  /// when a view was asked for that no frame shows yet (nanoseconds since `epoch`, 0: none)
  view_asked: AtomicU64,
  /// a stride is running, and may be interrupted for a view
  striding: AtomicBool,
  view_grace: AtomicBool,
  epoch: Instant,
  patience: Duration,
  /// the session's thread stopped on a panic: its message ([`Session::stopped`]); set under the
  /// queue's lock, where every command is refused from then on
  stopped: Mutex<Option<String>>,
}

impl Shared {
  /// Call the front end's hooks ([`Session::on_frame`]).
  fn tell(&self) {
    for hook in locked(&self.frame_hooks).iter() {
      hook();
    }
  }

  fn send(&self, cmd: Cmd, interrupt: bool) {
    let mut q = locked(&self.queue);
    if locked(&self.stopped).is_some() {
      // (nobody takes it: dropped, a call waiting for its answer hears so at once)
      drop(q);
      drop(cmd);
      return;
    }
    q.push_back(cmd);
    if interrupt {
      // under the queue's lock: the thread takes the flag down only with the commands it was raised for
      self.interrupt.raise();
    }
    drop(q);
    self.wake.notify_one();
  }

  /// A view to show: when it was asked for is noted under the queue's lock, with the command, so
  /// that the note stands as long as a view waits in the queue or for its frame (the thread takes
  /// it down under the same lock: `Engine::view_shown`).
  fn send_view(&self, view: View) {
    let mut q = locked(&self.queue);
    if locked(&self.stopped).is_some() {
      return;
    }
    let now = self.epoch.elapsed().as_nanos() as u64 + 1;
    let _ = self.view_asked.compare_exchange(0, now, SeqCst, SeqCst);
    q.push_back(Cmd::View(view));
    drop(q);
    self.wake.notify_one();
  }
}

/// A universe on a thread of its own ([module](self)).
pub struct Session {
  shared: Arc<Shared>,
  thread: Option<std::thread::JoinHandle<Option<Universe>>>,
}

impl Session {
  /// Take the universe onto a thread of its own. Its state as it is now is where a rewind goes.
  pub fn new(universe: Universe, config: SessionConfig) -> Session {
    let interrupt = universe.interrupt();
    let holder = universe.holder();
    let first = Frame {
      seq: 0,
      generation: universe.generation(),
      view: config.view,
      pixels: Pixels::Cells(Vec::new()),
      layers: Vec::new(),
      holder,
      render: Duration::ZERO,
      at: Instant::now(),
      #[cfg(feature = "gpu")]
      gpu: None,
      blend: None,
    };
    let gpu = if universe.has_gpu() { GpuState::Ready { seconds: 0.0 } } else { GpuState::None };
    let status = Status { running: false, generation: universe.generation(), speed: config.speed, rate: 0.0, frame_rate: 0.0, engine: None, holder, stride: (0, Duration::ZERO), population: 0, pending_steps: 0, origin: universe.generation(), frames: 0, interrupts: 0, races: Default::default(), gpu, background: Vec::new(), long_strides: Vec::new(), held: None, hold_refused: None, left_out: universe.left_out(), among_refused: None, stopped: None, edge: None, end: universe.generation() >= crate::END };
    let shared = Arc::new(Shared {
      queue: Mutex::new(VecDeque::new()),
      wake: Condvar::new(),
      interrupt,
      frame: Mutex::new(Arc::new(first)),
      frame_cv: Condvar::new(),
      frame_hooks: Mutex::new(Vec::new()),
      status: Mutex::new(status),
      compiling: Mutex::new(None),
      view_asked: AtomicU64::new(0),
      striding: AtomicBool::new(false),
      view_grace: AtomicBool::new(false),
      epoch: Instant::now(),
      patience: config.view_patience,
      stopped: Mutex::new(None),
    });
    let sh = shared.clone();
    let priority = config.priority;
    let thread = std::thread::Builder::new()
      .name("ghl-session".into())
      .spawn(move || {
        if let Some(level) = priority.level() {
          crate::prio::set_current(level);
        }
        let _mmcss = if priority == Priority::Mmcss { crate::prio::Mmcss::join() } else { None };
        let raised = config.raised_cap.places();
        // (where the session caps its raised threads: the first of their places, and the pools
        // of its strides as large as the places left, `prio::Places`)
        let _place = raised.filter(|_| priority.level().is_some()).map(crate::prio::Raised::hold);
        let sh2 = sh.clone();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || Sim::new(universe, sh2, config).run())) {
          Ok(u) => Some(u),
          Err(payload) => {
            // the panic was printed by the hook; what waits on the session is let go of: the
            // commands queued are dropped with their answers' channels, later ones are refused,
            // and the status says why
            let why = panic_text(&*payload);
            let queued: Vec<Cmd> = {
              let mut q = locked(&sh.queue);
              *locked(&sh.stopped) = Some(why.clone());
              q.drain(..).collect()
            };
            drop(queued);
            *locked(&sh.compiling) = None;
            {
              // (nothing goes on, and nothing asked for will come)
              let mut st = locked(&sh.status);
              (st.running, st.pending_steps, st.rate, st.frame_rate) = (false, 0, 0.0, 0.0);
              st.background.clear();
              if st.gpu == GpuState::Compiling {
                st.gpu = GpuState::Failed("the session's thread stopped".into());
              }
              st.stopped = Some(why);
            }
            sh.frame_cv.notify_all();
            sh.wake.notify_all();
            // (one of the hooks may be what panicked)
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sh.tell()));
            None
          }
        }
      })
      .expect("the session's thread");
    // (and from here, by its handle, before it first runs: on a busy machine a thread of normal
    // priority waits a quantum or more for its first run)
    if let Some(level) = priority.level() {
      crate::prio::set_thread(&thread, level);
    }
    Session { shared, thread: Some(thread) }
  }

  fn send(&self, cmd: Cmd, interrupt: bool) {
    self.shared.send(cmd, interrupt);
  }

  /// Compile the rule's GPU kernels on a thread of their own and give them to the universe when
  /// they are ready; the session plays on the host meanwhile. `ctx`: a device shared with the
  /// front end, or `None` for one of the library's own. The first time a rule is seen its
  /// kernels can take the driver a minute; later runs load them from the kernel cache
  /// ([`crate::GpuContext::kernel_cache`]). [`Status::gpu`] says where it stands.
  #[cfg(feature = "gpu")]
  pub fn attach_gpu(&self, ctx: Option<crate::GpuContext>) {
    let (rule, config) = self.read(|u| (u.rule(), u.config()));
    self.shared.status.lock().unwrap().gpu = GpuState::Compiling;
    *self.shared.compiling.lock().unwrap() = Some((Instant::now(), rule.network().map(|n| n.gates().len())));
    let sh = self.shared.clone();
    let spawned = std::thread::Builder::new().name("ghl-kernels".into()).spawn(move || {
      let t = Instant::now();
      // (`GHL_KERNEL_DELAY_MS`: a compile that takes this long more, to see a front end's report
      // of it where the driver's own cache makes it quick)
      if let Some(ms) = std::env::var("GHL_KERNEL_DELAY_MS").ok().and_then(|v| v.trim().parse::<u64>().ok()) {
        std::thread::sleep(Duration::from_millis(ms));
      }
      // (a device that is lost, or whose errors its owner does not take, panics in wgpu instead of
      // answering: the kernels failed then as well)
      let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ctx.map_or_else(crate::GpuContext::new, Ok).and_then(|c| crate::gpu::GpuCore::new(c, &rule, &config))));
      match made.map_err(|p| panic_text(&*p)).and_then(|r| r.map_err(|e| e.message().to_string())) {
        Ok(gpu) => {
          let seconds = t.elapsed().as_secs_f64();
          let done = sh.clone();
          sh.send(
            Cmd::Engines(Box::new(move |u| {
              u.attach_gpu(gpu);
              done.status.lock().unwrap().gpu = GpuState::Ready { seconds };
              *done.compiling.lock().unwrap() = None;
            })),
            false,
          );
        }
        Err(why) => {
          // (by the session's thread as well: it takes the compiling off its background, and tells
          // a front end that waits for it)
          let done = sh.clone();
          sh.send(
            Cmd::Engines(Box::new(move |_| {
              done.status.lock().unwrap().gpu = GpuState::Failed(why);
              *done.compiling.lock().unwrap() = None;
            })),
            false,
          );
        }
      }
    });
    if let Err(e) = spawned {
      locked(&self.shared.status).gpu = GpuState::Failed(e.to_string());
      *locked(&self.shared.compiling) = None;
    }
  }

  /// The bytes the host's memo may hold ([`crate::Config::host_memory_limit`]; 8 GB unless the
  /// universe was made with another): from the next stride on ([`Universe::set_host_memory_limit`]).
  pub fn set_host_memory_limit(&self, bytes: u64) {
    self.send(Cmd::Engines(Box::new(move |u| u.set_host_memory_limit(bytes))), false);
  }

  pub fn play(&self) {
    self.send(Cmd::Play, false);
  }
  /// Stop after the stride in progress is cut short: at once, as a front end sees it. A step
  /// that is still running stops too: the generations it has not run are dropped
  /// ([`Status::pending_steps`] reads 0 from the next status on), and the universe stays at the
  /// generation it reached.
  pub fn pause(&self) {
    self.send(Cmd::Pause, true);
  }
  /// Advance exactly `generations` and stay paused (a playing session pauses first). A step runs
  /// in strides that fill a frame, as at full speed, the last ending at the generation asked for:
  /// a frame and a status after each show how far it is ([`Status::generation`],
  /// [`Status::pending_steps`]), and a new view is shown meanwhile as while it plays. A key's
  /// single generation is one stride, on the screen at once. Steps asked for while one runs add
  /// up; [`Session::pause`] drops what is left of them, so a step of a million generations is no
  /// mode: it stops where it is.
  pub fn step(&self, generations: u64) {
    self.send(Cmd::Step(generations), true);
  }
  pub fn set_speed(&self, speed: Speed) {
    self.send(Cmd::Speed(speed), true);
  }
  /// Show another part of the universe, or the same at another scale, from the next frame on.
  pub fn set_view(&self, view: View) {
    self.shared.send_view(view);
  }
  /// The display's refresh interval: the least time between two frames.
  pub fn set_frame_interval(&self, interval: Duration) {
    self.send(Cmd::FrameInterval(interval), false);
  }
  /// The longest a race of the engines may hold a frame up, from the next stride on, kept across
  /// changes of the frame interval ([`SessionConfig::race_pause`]); `None`: a frame's interval,
  /// within 8 and 50 ms, as a session has it where it was given none. A race that would take
  /// longer is not held ([`Status::races`] counts those).
  pub fn set_race_pause(&self, pause: Option<Duration>) {
    self.send(Cmd::RacePause(pause), false);
  }
  /// Hold the run on `engine` from the next stride on, or let it go (`None`): every stride goes
  /// to that engine and no other is tried against it until then ([`Universe::hold`]). The status
  /// says which hold is in force ([`Status::held`]), or why the universe refused it
  /// ([`Status::hold_refused`]); [`Session::engines`] says beforehand which can hold it.
  pub fn hold(&self, engine: Option<EngineKind>) {
    self.send(Cmd::Hold(engine), true);
  }
  /// Race only `engines` from the next stride on, or every engine again (all of them given): the
  /// others take no stride and no trial, as if the rule or the machine left them out
  /// ([`Universe::race_among`]). The hold is apart from it: a run is held on any engine, one left
  /// out included ([`Session::hold`]), and let go of it races among these. The status says which
  /// are left out ([`Status::left_out`]), or why the universe refused the choice
  /// ([`Status::among_refused`]): an empty set, an engine that does not race, or none that can run
  /// here. The choice is the universe's, kept until another is made: a front end that makes it per
  /// pattern gives every engine back when another opens.
  pub fn race_among(&self, engines: &[EngineKind]) {
    self.send(Cmd::RaceAmong(engines.to_vec()), true);
  }
  /// The engines a run can be held on, each with why not where it cannot ([`Universe::engines`]),
  /// a GPU engine with where the session's GPU stands ([`Status::gpu`]): its kernels being
  /// compiled, or why it failed.
  pub fn engines(&self) -> Vec<(EngineKind, Result<(), String>)> {
    let gpu = self.status().gpu;
    self
      .read(|u| u.engines())
      .into_iter()
      .map(|(k, r)| {
        let r = match (&r, &gpu) {
          (Err(_), GpuState::Compiling) if k.on_gpu() => Err("the GPU's kernels are being compiled".to_string()),
          (Err(_), GpuState::Failed(why)) if k.on_gpu() => Err(format!("the GPU failed: {why}")),
          _ => r,
        };
        (k, r)
      })
      .collect()
  }
  /// Make frames on the front end's device from the next frame on, or cut them cell by cell
  /// again (`None`): [`SessionConfig::frame_device`].
  #[cfg(feature = "gpu")]
  pub fn set_frame_device(&self, ctx: Option<crate::GpuContext>) {
    self.send(Cmd::FrameDevice(ctx.map(Box::new)), false);
  }
  /// Set cells: `((x, y), state)`. Edits made at the generation a rewind goes to change what it
  /// goes to.
  pub fn edit(&self, cells: Vec<((i64, i64), u8)>) {
    self.send(Cmd::Edit(cells), true);
  }
  /// Paste a pattern with its corner at `origin`.
  pub fn paste(&self, pattern: Pattern, origin: (i64, i64)) {
    self.send(Cmd::Paste(Box::new(pattern), origin), true);
  }
  pub fn clear_rect(&self, rect: Rect) {
    self.send(Cmd::ClearRect(rect), true);
  }
  /// Remove every cell; generation 0 is where a rewind goes from then on.
  pub fn clear(&self) {
    self.send(Cmd::Clear, true);
  }
  /// Back to the state the session started with (as edited at that generation, or the one
  /// [`Session::set_origin`] named), paused or playing as it was. The memo stays.
  pub fn rewind(&self) {
    self.send(Cmd::Rewind, true);
  }
  /// The current state is where a rewind goes from now on.
  pub fn set_origin(&self) {
    self.send(Cmd::SetOrigin, true);
  }
  /// Keep the state as it stands when this command's turn comes, for [`Session::go_to`]: the way
  /// back from the edits sent after it, and with one more after them the way forward again. The
  /// call returns at once, and the run goes on: where plain cells or the GPU hold the state, it
  /// is copied as it is and made ready on another thread ([`crate::kept`]). Two kept with nothing
  /// changed between them are one.
  ///
  /// The state is let go of with the last clone of the handle. Hundreds can be kept: they share
  /// what is the same in them. What they take is bounded all the same ([`Kept::is_gone`]).
  pub fn keep(&self) -> Kept {
    let shared = Arc::downgrade(&self.shared);
    let kept = Kept::new(Box::new(move |id| {
      if let Some(s) = shared.upgrade() {
        s.send(Cmd::LetGo(id), false);
      }
    }));
    self.send(Cmd::Keep(kept.clone()), false);
    kept
  }
  /// Go to a kept state and its generation, playing or paused as before; steps asked for before
  /// are dropped. What the engines learned stays. It counts as an edit: at the generation a
  /// rewind goes to, it changes what a rewind brings back. A state of another session, or one
  /// that is gone ([`Kept::is_gone`]), changes nothing. The call returns at once.
  pub fn go_to(&self, kept: &Kept) {
    self.send(Cmd::GoTo(kept.clone()), true);
  }
  /// A universe of its own with the cells and the generation of a kept state, under the same rule
  /// and on the host's engines ([`crate::Config::cpu`]): to save it, to measure it, to run it
  /// elsewhere. The session's universe, its origin and its steps stay as they are.
  ///
  /// It is made on the caller's thread, which waits for it: a front end calls it on a thread that
  /// draws nothing. The run goes on meanwhile. A state kept as blocks costs the session's thread
  /// nothing; one in the quadtree is read out half a millisecond at a time between the strides, and
  /// what is left of it after a second at once.
  ///
  /// # Errors
  ///
  /// The state is gone ([`Kept::is_gone`]) or another session's, or the session's thread stopped.
  pub fn copy_of(&self, kept: &Kept) -> crate::Result<Universe> {
    let gone = || crate::Error::Config("the kept state is gone, or is another session's".into());
    let (tx, rx) = mpsc::channel();
    self.send(Cmd::CopyOf(kept.clone(), tx), false);
    let Ok((rule, align, state, generation)) = rx.recv() else {
      // (no answer: the session has no such state, or no thread)
      return Err(self.stopped().map_or_else(gone, |why| crate::Error::Config(Stopped(why).to_string())));
    };
    Universe::of_kept(rule, align, state, generation)?.ok_or_else(gone)
  }
  pub fn set_overlays(&self, overlays: Vec<Overlay>) {
    self.send(Cmd::Overlays(overlays), false);
  }
  /// The colours of the states in linear light, one per state (black for states it does not
  /// give), for zoomed-out views of a rule of more than two states: their frames then carry the
  /// mean colour of each block's live cells ([`Pixels::Colours`]) besides its count, from whatever
  /// holds the state. `None`: counts alone ([`Pixels::Counts`]), as for a rule of two states.
  pub fn set_palette(&self, palette: Option<Vec<[f32; 3]>>) {
    self.send(Cmd::Palette(palette), false);
  }
  /// Count the generations within each frame of single cells ([`Frame::blend`], [`crate::blend`]):
  /// while plain cells step them, up to [`crate::blend::MAX_BLEND`] a frame, each cell's states
  /// over the frame's generations come with the frame (for a rule of more than two states in the
  /// colours of [`Session::set_palette`], else the rule's own). A frame the recursion or the GPU
  /// leapt to says so, as does one of more generations. It costs a look at the view's tiles a
  /// generation and a note per cell that changed.
  pub fn set_blend(&self, on: bool) {
    self.send(Cmd::Blend(on), false);
  }

  /// Run `f` with the universe on the session's thread, between two strides, and wait for it:
  /// anything this interface has no command for that may change the universe. It counts as an
  /// edit: the stride in progress is cut short for it, a pace of generations a second starts its
  /// clock again, and a paused session warms its engines again. To read (the bounding box,
  /// statistics, saving a file) use [`Session::read`], which is none of these.
  pub fn with<R: Send + 'static>(&self, f: impl FnOnce(&mut Universe) -> R + Send + 'static) -> R {
    self.try_with(f).unwrap_or_else(|e| panic!("{e}"))
  }

  /// [`Session::with`], or why not: the session's thread stopped ([`Session::stopped`]).
  pub fn try_with<R: Send + 'static>(&self, f: impl FnOnce(&mut Universe) -> R + Send + 'static) -> Result<R, Stopped> {
    let (tx, rx) = mpsc::channel();
    self.send(
      Cmd::With(Box::new(move |u| {
        let _ = tx.send(f(u));
      })),
      true,
    );
    rx.recv().map_err(|_| self.stopped_now())
  }

  /// Read the universe on the session's thread and wait for it: `f` gets it as it stands between
  /// two strides (the stride in progress ends first, at its frame's deadline at the latest), and
  /// nothing of the session's course changes: the stride is not cut short, a pace of generations a
  /// second keeps its clock (a read every quarter of a second restarted a pace of 4 generations a
  /// second before it ran one, through [`Session::with`]), and the engines' pace and races go on.
  pub fn read<R: Send + 'static>(&self, f: impl FnOnce(&Universe) -> R + Send + 'static) -> R {
    self.try_read(f).unwrap_or_else(|e| panic!("{e}"))
  }

  /// [`Session::read`], or why not: the session's thread stopped ([`Session::stopped`]).
  pub fn try_read<R: Send + 'static>(&self, f: impl FnOnce(&Universe) -> R + Send + 'static) -> Result<R, Stopped> {
    let (tx, rx) = mpsc::channel();
    self.send(
      Cmd::Read(Box::new(move |u| {
        let _ = tx.send(f(u));
      })),
      false,
    );
    rx.recv().map_err(|_| self.stopped_now())
  }

  /// [`Session::read`] for a look that can wait: while the recursion is out in flight with the
  /// state, `f` is called at its next time home (after a landing the session shows, a pause),
  /// and no step is given up for it. A read of the quadtree through [`Session::read`] brings the
  /// recursion home within a frame, at the cost of the step it is in: one every quarter of a
  /// second (a front end's box of the live cells) let no step longer than that land but through
  /// what its attempts left in the memo. What a front end asks again and again goes through
  /// here; the caller's thread waits for as long as the step takes.
  pub fn read_when_home<R: Send + 'static>(&self, f: impl FnOnce(&Universe) -> R + Send + 'static) -> R {
    self.try_read_when_home(f).unwrap_or_else(|e| panic!("{e}"))
  }

  /// [`Session::read_when_home`], or why not: the session's thread stopped ([`Session::stopped`]).
  pub fn try_read_when_home<R: Send + 'static>(&self, f: impl FnOnce(&Universe) -> R + Send + 'static) -> Result<R, Stopped> {
    let (tx, rx) = mpsc::channel();
    self.send(
      Cmd::ReadHome(Box::new(move |u| {
        let _ = tx.send(f(u));
      })),
      false,
    );
    rx.recv().map_err(|_| self.stopped_now())
  }

  /// Wait until every command sent so far was carried out, the steps asked for were run, and a
  /// frame and the status show the result. (A playing session goes on meanwhile.)
  pub fn settle(&self) {
    self.try_settle().unwrap_or_else(|e| panic!("{e}"))
  }

  /// [`Session::settle`], or why not: the session's thread stopped ([`Session::stopped`]).
  pub fn try_settle(&self) -> Result<(), Stopped> {
    let (tx, rx) = mpsc::channel();
    self.send(Cmd::Settle(tx), false);
    rx.recv().map_err(|_| self.stopped_now())
  }

  /// The session's thread stopped on a panic, and its message: nothing runs, every command is
  /// refused, and a call that waits for an answer gets none ([`Session::try_read`], ...: `Err`;
  /// [`Session::read`], ...: a panic with the message).
  pub fn stopped(&self) -> Option<String> {
    locked(&self.shared.stopped).clone()
  }

  fn stopped_now(&self) -> Stopped {
    Stopped(self.stopped().unwrap_or_else(|| "it ended".to_string()))
  }

  /// The newest frame. Never waits for the engine; a front end calls this once per refresh.
  pub fn frame(&self) -> Arc<Frame> {
    self.nudge_for_view();
    locked(&self.shared.frame).clone()
  }

  /// The next frame after frame `seq`, waiting for it at most `timeout`.
  pub fn frame_after(&self, seq: u64, timeout: Duration) -> Option<Arc<Frame>> {
    self.nudge_for_view();
    let g = locked(&self.shared.frame);
    let (g, _) = self.shared.frame_cv.wait_timeout_while(g, timeout, |f| f.seq <= seq).unwrap_or_else(|e| e.into_inner());
    (g.seq > seq).then(|| g.clone())
  }

  /// Have `f` called after every new frame, on the session's thread, once the frame is out (what
  /// [`Session::frame`] returns, and what wakes [`Session::frame_after`]), and where the status
  /// changes with no frame to follow: what went on in the background of a session that stands still
  /// is over ([`Status::background`]), or its thread stopped ([`Status::stopped`]). It is for a front end
  /// that sleeps while nothing new is shown and wants a wake instead of a thread of its own
  /// waiting in `frame_after`, which would hold the session. It runs in the session's time
  /// between strides, so it should only note the frame and wake whoever draws (set a flag, notify
  /// a condvar), and it must not call into this session. Hooks stay for the session's life.
  pub fn on_frame(&self, f: Arc<dyn Fn() + Send + Sync>) {
    locked(&self.shared.frame_hooks).push(f);
  }

  /// A stride that has kept a new view waiting past the session's patience is interrupted, once.
  fn nudge_for_view(&self) {
    let asked = self.shared.view_asked.load(SeqCst);
    if asked == 0 || !self.shared.striding.load(SeqCst) || self.shared.view_grace.load(SeqCst) {
      return;
    }
    let waited = (self.shared.epoch.elapsed().as_nanos() as u64).saturating_sub(asked);
    if waited > self.shared.patience.as_nanos() as u64 && !self.shared.view_grace.swap(true, SeqCst) {
      // the queue's lock, as for every interrupt (see `send`)
      let _q = locked(&self.shared.queue);
      self.shared.interrupt.raise();
    }
  }

  pub fn status(&self) -> Status {
    locked(&self.shared.status).clone()
  }

  /// The engines' traced records since the last call, the oldest first: the strides, races,
  /// trials, the recursion's flight and reclaims, the GPU's engines, events that took long and
  /// late frames, with their fields ([`crate::TraceRecord`]), as `GHL_TRACE`, `GHL_GPU_TRACE` and
  /// `GHL_SLOW` print them. The first call starts the keeping, for the whole process (records are
  /// the process's, of every session in it); a ring keeps the last [`crate::TRACE_RING`] between
  /// two calls. A record costs the thread that makes it its formatting and a lock; strides are
  /// recorded from a millisecond up and the GPU's lines of every epoch not at all, so that the
  /// ring holds seconds of the rarer kinds. [`crate::stop_records`] ends the keeping.
  pub fn trace(&self) -> Vec<crate::TraceRecord> {
    crate::trace::start_records();
    crate::trace::take_records()
  }

  /// End the session and take the universe back.
  pub fn close(mut self) -> Universe {
    self.send(Cmd::Quit, true);
    let u = self.thread.take().expect("a running session").join().expect("the session's thread");
    u.unwrap_or_else(|| panic!("{}", self.stopped_now()))
  }
}

impl Drop for Session {
  fn drop(&mut self) {
    if let Some(t) = self.thread.take() {
      self.send(Cmd::Quit, true);
      let _ = t.join();
    }
  }
}

/// The session's thread.
struct Sim {
  u: Universe,
  sh: Arc<Shared>,
  running: bool,
  speed: Speed,
  view: View,
  interval: Duration,
  /// the pause a race of the engines may take, where the session was given one
  race_pause: Option<Duration>,
  overlays: Vec<Overlay>,
  /// the front end's colours for zoomed-out frames of a rule of many states
  palette: Option<Vec<[f32; 3]>>,
  /// the generations within a frame are counted
  blend: bool,
  /// where a rewind goes; `origin_dirty`: the state was edited at that generation since it was kept
  origin: Snapshot,
  origin_gen: u64,
  origin_dirty: bool,
  /// the states kept for the front end ([`Session::keep`]), the snapshots of those let go of that
  /// wait for the recursion to be home, and the reclaim for which some were let go of last
  shelf: Shelf,
  released: Vec<Snapshot>,
  thinned: Option<u64>,
  /// states being read out for universes of their own ([`Session::copy_of`]), the first first
  copies: VecDeque<CopyOut>,
  /// the generations of the steps asked for that are left, and the generation they end at
  /// (while any are left): the count follows from where the universe stands, since a read
  /// between two strides can bring the recursion home with generations no stride reported
  pending: u64,
  step_end: u64,
  /// the state or the view changed since the last frame
  dirty: bool,
  /// when the next stride of a paced speed is due
  due: Instant,
  /// the clock of a pace in generations a second: when it was set, and the generation then
  clock: (Instant, u64),
  last_frame: Instant,
  /// the last frame was shown while playing (a gap is a late frame only between two such)
  last_frame_playing: bool,
  seq: u64,
  quit: bool,
  /// buffers of frames nobody holds any more
  spare: Vec<Pixels>,
  render_avg: Duration,
  // the rates' window
  win_start: Instant,
  win_gens: u64,
  win_frames: u64,
  /// the generation the window's count stands at (a recursion in flight lands generations no
  /// report holds, when something brings it home: the count goes by where the universe stands)
  gen_seen: u64,
  /// looks at the universe that wait for a recursion in flight to be home
  /// ([`Session::read_when_home`])
  reads: Vec<Look>,
  rate: f64,
  /// when the generation last advanced, and to what: the last half second's, three at the least
  /// ([`Sim::rate_now`])
  advanced: VecDeque<(Instant, u64)>,
  frame_rate: f64,
  last_report: (u64, Duration, Option<EngineKind>),
  /// the last strides longer than a frame's interval ([`Status::long_strides`]), and their count
  long: VecDeque<LongStride>,
  long_seq: u64,
  /// a hold's outcome for the status: `Some(None)` a hold that took, `Some(Some(..))` one refused
  hold_refused: Option<Option<(EngineKind, String)>>,
  /// a choice of the race's engines for the status: `Some(None)` one that took, `Some(Some(..))`
  /// one refused, with why
  among_refused: Option<Option<String>>,
  /// the generation at which the run stopped at the universe's edge ([`Status::edge`])
  edge: Option<u64>,
  population: u128,
  population_at: Instant,
  /// the generation and the changes the population was counted at ([`Sim::report_slow`])
  population_of: Option<(u64, u64)>,
  /// changes of the state other than strides (edits, a clear, a rewind), counted
  changes: u64,
  interrupts: u64,
  /// callers of [`Session::settle`]
  waiters: Vec<mpsc::Sender<()>>,
  /// since when a paused session with its steps done stands with a trial on or a recursion in
  /// flight (`None`: not seen since the last stride)
  still: Option<Instant>,
  /// the state was set anew (a start, a rewind, a paste): the engine of single generations is
  /// got ready when nothing else is asked for
  cold: bool,
  /// frames on the front end's device
  /// zoomed-out frames on the frame device ([`SessionConfig::blocks_on_device`])
  #[cfg(feature = "gpu")]
  blocks_on_device: bool,
  #[cfg(feature = "gpu")]
  frames: Option<crate::gpu::frames::FrameStore>,
}

impl Sim {
  fn new(mut u: Universe, sh: Arc<Shared>, config: SessionConfig) -> Sim {
    let origin = u.snapshot();
    let now = Instant::now();
    u.set_race_pause(config.race_pause.unwrap_or_else(|| race_pause_of(config.frame_interval)));
    // (frame after frame, and the quadtree read only for a frame of new generations: the
    // recursion's steps run to their ends across the strides)
    u.set_flight_across_calls(true);
    Sim {
      origin_gen: origin.generation,
      origin,
      origin_dirty: false,
      shelf: Shelf::default(),
      released: Vec::new(),
      thinned: None,
      copies: VecDeque::new(),
      u,
      sh,
      running: false,
      speed: config.speed,
      view: config.view,
      interval: config.frame_interval,
      race_pause: config.race_pause,
      overlays: config.overlays,
      palette: config.palette,
      blend: config.blend,
      pending: 0,
      step_end: 0,
      dirty: true,
      due: now,
      clock: (now, 0),
      last_frame: now - Duration::from_secs(1),
      last_frame_playing: false,
      seq: 0,
      quit: false,
      spare: Vec::new(),
      render_avg: Duration::ZERO,
      win_start: now,
      win_gens: 0,
      gen_seen: 0,
      reads: Vec::new(),
      win_frames: 0,
      advanced: VecDeque::new(),
      rate: 0.0,
      frame_rate: 0.0,
      last_report: (0, Duration::ZERO, None),
      long: VecDeque::new(),
      long_seq: 0,
      hold_refused: None,
      among_refused: None,
      edge: None,
      population: 0,
      population_at: now - Duration::from_secs(1),
      population_of: None,
      changes: 0,
      interrupts: 0,
      waiters: Vec::new(),
      still: None,
      cold: true,
      #[cfg(feature = "gpu")]
      blocks_on_device: config.blocks_on_device,
      #[cfg(feature = "gpu")]
      frames: config.frame_device.and_then(|c| crate::gpu::frames::FrameStore::new(c).ok()),
    }
  }

  fn run(mut self) -> Universe {
    while !self.quit {
      self.commands(None);
      if self.quit {
        break;
      }
      let worked = self.work();
      if worked {
        self.still = None;
      }
      // what came while the stride ran is carried out before its frame is cut: a view asked for
      // meanwhile (a stride is interrupted for one, once) is in that frame, not behind the next
      // stride
      self.commands(None);
      if self.quit {
        break;
      }
      let now = Instant::now();
      // a frame when the state or the view changed: at once while paused, at the display's pace
      // while playing
      // (a frame an eighth of the interval early is on time: strides paced at the display's own
      // rate come a hair before or after it)
      if self.dirty && (!self.running || now + self.interval / 8 >= self.last_frame + self.interval) {
        self.publish();
      } else if self.dirty && self.running && self.speed == Speed::Max {
        // a stride at full speed fills its frame's time but for a rest: wait that out, and show it
        self.wait_until(self.last_frame + self.interval);
        if self.sh.queue.lock().unwrap().is_empty() {
          self.publish();
        }
      }
      self.reads_home();
      self.tend_kept();
      self.copy_out();
      if self.stands() && !self.waiters.is_empty() && self.u.chasing() {
        // (who waits for the session to settle sees a universe at rest)
        self.rest();
      }
      self.report();
      if self.pending == 0 && !self.dirty {
        for w in self.waiters.drain(..) {
          let _ = w.send(());
        }
      }
      if !worked {
        self.idle();
      }
    }
    // (who waits for a look is answered before the session ends)
    for f in std::mem::take(&mut self.reads) {
      f(&self.u);
    }
    // (the universe goes back to its owner without the states kept here)
    self.released.append(&mut self.shelf.clear());
    for s in std::mem::take(&mut self.released) {
      self.u.release(s);
    }
    self.u
  }

  /// A turn of reading a kept state out of the quadtree ([`Session::copy_of`]), where the
  /// recursion's engine is home. After a second of turns, or of waiting for it, it is brought home
  /// and the rest is read at once: a run of the recursion at full speed has it out for as long as
  /// its steps take.
  fn copy_out(&mut self) {
    let Some(c) = self.copies.front_mut() else { return };
    let late = c.asked.elapsed() >= COPY_PATIENCE;
    if late && !self.u.host_home() {
      let before = self.u.generation();
      self.u.bring_home();
      if self.u.generation() != before {
        self.dirty = true;
        self.count_generations();
      }
    }
    if !self.u.host_home() {
      return;
    }
    let Some(c) = self.copies.front_mut() else { return };
    let until = (!late).then(|| Instant::now() + COPY_TURN);
    match self.u.copy_turn(&c.of, c.work.take(), until) {
      Some(Err(work)) => c.work = Some(work),
      Some(Ok(nodes)) => {
        let state = (self.u.rule(), self.u.config().align_log2, Copied::Nodes(nodes), c.of.generation);
        // (who asked may have gone)
        let _ = c.to.send(state);
        self.copies.pop_front();
      }
      // (let go of meanwhile: the answer's channel closes)
      None => {
        self.copies.pop_front();
      }
    }
  }

  /// The states kept for the front end: the older ones are let go of where the memo has no room
  /// beside them, and the quadtree's nodes of those let go of are freed once the recursion is home
  /// (it holds the kept states while it is out, and is not brought home for this).
  fn tend_kept(&mut self) {
    if let Some(at) = self.u.crowded().filter(|&at| self.thinned != Some(at)) {
      self.thinned = Some(at);
      self.released.append(&mut self.shelf.thin());
    }
    if !self.released.is_empty() && self.u.host_home() {
      for s in std::mem::take(&mut self.released) {
        self.u.release(s);
      }
    }
  }

  /// The looks that waited for the recursion to be home, once it is: after a frame that showed
  /// its landing, after a pause.
  fn reads_home(&mut self) {
    if !self.reads.is_empty() && !self.u.flying() {
      for f in std::mem::take(&mut self.reads) {
        f(&self.u);
      }
    }
  }

  /// Carry out the commands queued; with `wait`, sleep until one comes or the time is over.
  fn commands(&mut self, wait: Option<Option<Instant>>) {
    let cmds: Vec<Cmd> = {
      let mut q = self.sh.queue.lock().unwrap();
      if let (true, Some(until)) = (q.is_empty(), wait) {
        match until {
          None => q = self.sh.wake.wait_while(q, |q| q.is_empty()).unwrap(),
          Some(t) => {
            let left = t.saturating_duration_since(Instant::now());
            q = self.sh.wake.wait_timeout_while(q, left, |q| q.is_empty()).unwrap().0;
          }
        }
      }
      let cmds: Vec<Cmd> = q.drain(..).collect();
      if !cmds.is_empty() {
        // the interrupts raised so far were for these
        self.sh.interrupt.clear();
      }
      cmds
    };
    let mut viewed = false;
    for c in cmds {
      match c {
        Cmd::Play => {
          if !self.running {
            self.running = true;
            self.clock_reset();
            self.window_reset();
          }
        }
        Cmd::Pause => {
          // a long step stops where it is: the generations it has not run are dropped (the
          // recursion comes home from its flight, with what it landed since the last frame)
          self.rest();
          self.running = false;
          self.pending = 0;
        }
        Cmd::Step(n) => {
          if self.running {
            // (the steps count from where the run stands)
            self.rest();
          }
          self.running = false;
          let at = self.u.generation();
          self.step_end = if self.pending > 0 { self.step_end } else { at }.saturating_add(n);
          self.pending = self.step_end.saturating_sub(at);
        }
        Cmd::Speed(s) => {
          if s != self.speed {
            // other strides: the engine stayed with shows itself again
            self.u.race_soon();
          }
          self.speed = s;
          self.clock_reset();
          self.window_reset();
        }
        Cmd::View(v) => {
          viewed = true;
          if v != self.view {
            self.view = v;
            self.dirty = true;
          }
        }
        #[cfg(feature = "gpu")]
        Cmd::FrameDevice(ctx) => {
          self.frames = ctx.and_then(|c| crate::gpu::frames::FrameStore::new(*c).ok());
          self.dirty = true;
        }
        Cmd::FrameInterval(d) => {
          self.interval = d.max(Duration::from_micros(100));
          self.u.set_race_pause(self.race_pause.unwrap_or_else(|| race_pause_of(self.interval)));
        }
        Cmd::RacePause(p) => {
          self.race_pause = p;
          self.u.set_race_pause(p.unwrap_or_else(|| race_pause_of(self.interval)));
        }
        Cmd::Hold(k) => {
          self.hold_refused = Some(match self.u.hold(k) {
            Ok(()) => None,
            Err(why) => k.map(|k| (k, why)),
          });
          // (the engines race again from a released hold, and none was tried while it lasted)
          if k.is_none() {
            self.u.race_soon();
          }
        }
        Cmd::RaceAmong(engines) => {
          self.among_refused = Some(self.u.race_among(&engines).err());
        }
        Cmd::Edit(cells) => {
          self.u.set_cells(&cells);
          self.shelf.edited(&cells);
          self.touched();
        }
        Cmd::Paste(p, origin) => {
          // a pattern the rule cannot hold is not pasted; the universe is as it was
          let _ = self.u.load(&p, origin);
          self.edited();
          self.cold = true;
        }
        Cmd::ClearRect(r) => {
          self.u.clear_rect(r);
          self.edited();
        }
        Cmd::Clear => {
          self.u.clear();
          self.shelf.changed();
          self.changes += 1;
          self.origin_gen = 0;
          self.origin_dirty = true;
          self.pending = 0;
          self.clock_reset();
          self.dirty = true;
        }
        Cmd::Rewind => {
          self.edge = None;
          self.shelf.changed();
          self.changes += 1;
          // edits made at the origin and not yet kept are the origin: nothing to go back from
          if !(self.origin_dirty && self.u.generation() == self.origin_gen) {
            self.u.restore(&self.origin).expect("the session's kept state");
          }
          self.pending = 0;
          self.clock_reset();
          self.dirty = true;
          self.cold = true;
        }
        Cmd::SetOrigin => {
          self.origin_gen = self.u.generation();
          self.origin_dirty = true;
          self.keep_origin();
        }
        Cmd::Keep(kept) => {
          let before = self.u.generation();
          self.shelf.keep(&mut self.u, &kept);
          if self.u.generation() != before {
            // (a recursion in flight came home for it, at a landing)
            self.dirty = true;
            self.count_generations();
          }
        }
        Cmd::GoTo(kept) => self.go_to(&kept),
        Cmd::CopyOf(kept, to) => match (self.shelf.get(&kept), kept.generation()) {
          (Some(Held::Packed(p)), Some(generation)) => {
            let _ = to.send((self.u.rule(), self.u.config().align_log2, Copied::Packed(p), generation));
          }
          (Some(Held::Tree(of)), _) => self.copies.push_back(CopyOut { of, work: None, asked: Instant::now(), to }),
          // (none: the answer's channel closes)
          _ => {}
        },
        Cmd::LetGo(id) => self.released.extend(self.shelf.let_go(id, false)),
        Cmd::Overlays(o) => {
          self.overlays = o;
          self.dirty = true;
        }
        Cmd::Palette(p) => {
          self.palette = p;
          self.dirty = true;
        }
        Cmd::Blend(on) => {
          self.blend = on;
          if !on {
            self.u.blend_end();
          }
          self.dirty = true;
        }
        Cmd::With(f) => {
          f(&mut self.u);
          self.edited();
          self.cold = true;
        }
        // (neither is an edit: the paced clock goes on, and nothing is warmed again)
        Cmd::Read(f) => f(&self.u),
        Cmd::ReadHome(f) => {
          if self.u.flying() {
            self.reads.push(f);
          } else {
            f(&self.u);
          }
        }
        Cmd::Engines(f) => f(&mut self.u),
        Cmd::Settle(tx) => self.waiters.push(tx),
        Cmd::Quit => self.quit = true,
      }
    }
    if viewed && !self.dirty {
      // the view asked for is the one shown: no frame is owed for it
      self.view_shown();
    }
  }

  /// The frame of the view asked for is out (or that view was the one shown): no stride is
  /// interrupted for it any more, unless another view came meanwhile and waits in the queue.
  fn view_shown(&self) {
    let q = self.sh.queue.lock().unwrap();
    if !q.iter().any(|c| matches!(c, Cmd::View(_))) {
      self.sh.view_asked.store(0, SeqCst);
    }
  }

  /// To a kept state ([`Session::go_to`]).
  fn go_to(&mut self, kept: &Kept) {
    let (Some(held), Some(generation)) = (self.shelf.get(kept), kept.generation()) else { return };
    match &held {
      Held::Tree(s) => self.u.restore(s).expect("a kept state"),
      Held::Packed(p) => match p.wait() {
        Some(state) => self.u.go_to_packed(&state, generation),
        None => {
          // (a GPU that was lost before the state had come from it)
          self.shelf.let_go(kept.0.id, true);
          return;
        }
      },
    }
    self.edited();
    self.shelf.went_to(held, generation);
    self.pending = 0;
    self.cold = true;
  }

  /// The universe was changed, by whatever.
  fn edited(&mut self) {
    self.shelf.changed();
    self.touched();
  }

  /// What a change of the state asks of the session.
  fn touched(&mut self) {
    self.dirty = true;
    self.changes += 1;
    // (an edit may take the cell at the edge back)
    self.edge = None;
    self.clock_reset();
    if self.u.generation() == self.origin_gen {
      self.origin_dirty = true;
    }
  }

  /// Before the universe leaves the origin's generation: keep the state as it was edited there.
  fn keep_origin(&mut self) {
    if self.origin_dirty && self.u.generation() == self.origin_gen {
      self.u.release(self.origin);
      self.origin = self.u.snapshot();
      self.origin_dirty = false;
    }
  }

  /// A stride, if one is due. Returns whether anything ran.
  fn work(&mut self) -> bool {
    let now = Instant::now();
    if self.pending > 0 {
      // what is left of the steps, from where the universe stands. (Counted down by what the
      // strides reported, a step ran past its end by every generation a landing between two
      // strides brought: 2216 of them on the counter's run to 2^20, the lead of a recursion that
      // had just become king in flight.)
      self.pending = self.step_end.saturating_sub(self.u.generation());
      if self.pending == 0 {
        self.dirty = true;
        self.count_generations();
      }
    }
    let rep = if self.pending > 0 {
      self.keep_origin();
      // the steps asked for, in strides that fill a frame as at full speed, up to what is left of
      // them: a frame after each shows how far a long step is, and a pause or a new view is taken
      // between them (a key's generation is one stride, at once)
      let budget = self.frame_budget();
      Some(self.stride(|u| u.steps(budget)))
    } else if self.running {
      match self.speed {
        Speed::Max => {
          self.keep_origin();
          let budget = self.frame_budget();
          Some(self.stride(|u| u.budget(budget)))
        }
        Speed::PerSecond(r) => {
          // a clock of generations: so many strides are due since it was set, and the universe is
          // run up to them
          let r = r.max(1e-6);
          let per_frame = r * self.interval.as_secs_f64();
          let s = if per_frame < 2.0 { 1u64 } else { 1u64 << (per_frame.log2().floor() as u32).min(40) };
          let period = s as f64 / r;
          let ticks = (now.duration_since(self.clock.0).as_secs_f64() / period).floor() as u64;
          let target = self.clock.1.saturating_add(ticks.saturating_mul(s));
          let have = self.u.generation();
          if target > have {
            self.keep_origin();
            let owed = target - have;
            let rep = if owed <= s {
              self.stride(|u| u.gens(owed))
            } else {
              // behind its pace: a frame's time of strides at once, as at full speed (where the
              // engine that keeps the pace is looked for), the generations owed at most
              let budget = self.frame_budget();
              self.stride(|u| u.within(budget, owed))
            };
            let have = self.u.generation();
            let cap = ((r * 0.25) as u64).max(2 * s);
            // (the stride took its time: the clock's target moved on meanwhile)
            let now = Instant::now();
            let ticks = (now.duration_since(self.clock.0).as_secs_f64() / period).floor() as u64;
            let target = self.clock.1.saturating_add(ticks.saturating_mul(s));
            if target.saturating_sub(have) > cap {
              // the universe does not keep the pace: no debt beyond a quarter of a second (and no
              // rest either: the clock is set so that the debt is the cap)
              self.clock = (now.checked_sub(Duration::from_secs_f64(cap as f64 / r)).unwrap_or(now), have);
            }
            // the next stride when the clock's target passes the generation again: at once as
            // long as the universe is behind
            let done = have.saturating_sub(self.clock.1) / s;
            self.due = self.clock.0 + Duration::from_secs_f64(period * (done.min(1 << 40) + 1) as f64).min(Duration::from_secs(1 << 30));
            Some(rep)
          } else {
            self.due = self.clock.0 + Duration::from_secs_f64(period * (ticks.min(1 << 40) + 1) as f64).min(Duration::from_secs(1 << 30));
            None
          }
        }
        Speed::Stride(k) => {
          if now >= self.due {
            self.keep_origin();
            let rep = self.stride(|u| u.gens(1u64 << k.min(62)));
            self.due = (self.due + self.interval).max(Instant::now());
            Some(rep)
          } else {
            None
          }
        }
      }
    } else {
      None
    };
    let Some(rep) = rep else { return false };
    if self.pending > 0 {
      self.pending = self.step_end.saturating_sub(self.u.generation());
    }
    if rep.generations > 0 || self.u.generation() != self.gen_seen {
      self.dirty = true;
      self.count_generations();
      let now = Instant::now();
      self.advanced.push_back((now, self.u.generation()));
      while self.advanced.len() > 3 && self.advanced.front().is_some_and(|a| now.duration_since(a.0) > Duration::from_millis(500)) {
        self.advanced.pop_front();
      }
      self.last_report = (rep.generations, rep.wall, rep.by_engine.iter().max_by_key(|e| e.1.generations).map(|e| e.0));
    }
    if rep.held && self.running {
      // the stride's time went to the memo (a reclaim's turn, a stride given up at its deadline
      // and taken up again by the next): the frame comes at the display's pace all the same, of
      // the universe as it stands, so that no frame waits for the memo
      self.dirty = true;
    }
    if rep.interrupted {
      self.interrupts += 1;
    }
    if rep.edge {
      // a live cell at the universe's edge: the run stops there, as a pause stops it
      self.edge = Some(self.u.generation());
      self.running = false;
      self.pending = 0;
      self.dirty = true;
    } else if rep.generations > 0 {
      self.edge = None;
    }
    if rep.end {
      // the end of the count: the run stops there too
      self.running = false;
      self.pending = 0;
      self.dirty = true;
    }
    true
  }

  /// The time a frame leaves for strides: what the frame's cutting takes comes off the interval.
  /// Where the cut takes more than half the interval (a frame cut cell by cell on this thread, of
  /// a large view), the strides get as long as the cut, up to the interval: a quarter of an
  /// interval a frame left them a sixth of the time and less (a cut of 2.2 ms on frames of 2 ms
  /// played 2^10 generations a frame, research/logs/2026-12-10/homework).
  fn frame_budget(&self) -> Duration {
    let floor = if self.render_avg > self.interval / 2 { self.render_avg.min(self.interval) } else { self.interval / 4 };
    self.interval.saturating_sub(self.render_avg + Duration::from_micros(60)).max(floor)
  }

  /// One stride with the bookkeeping around it: a new view may interrupt it once it ran long.
  fn stride(&mut self, f: impl FnOnce(&mut Stride<'_>) -> StepReport) -> StepReport {
    if self.dirty && self.sh.view_grace.load(SeqCst) {
      // the last stride was interrupted for a view, and this one will not be: the frame owed goes
      // out before it begins, at the display's pace
      let due = self.last_frame + self.interval;
      let left = due.saturating_duration_since(Instant::now());
      if !left.is_zero() {
        std::thread::sleep(left);
      }
      self.publish();
    }
    self.sh.striding.store(true, SeqCst);
    let pending = self.pending;
    let rep = f(&mut Stride { u: &mut self.u, pending });
    self.sh.striding.store(false, SeqCst);
    if rep.wall > self.interval {
      self.long_seq += 1;
      if self.long.len() >= LONG_STRIDES {
        self.long.pop_front();
      }
      self.long.push_back(LongStride { seq: self.long_seq, generation: self.u.generation(), wall: rep.wall, parts: rep.parts.clone(), at: Instant::now() });
    }
    if !rep.interrupted {
      // a stride ran to its end: the next one may be interrupted for a view again
      self.sh.view_grace.store(false, SeqCst);
    }
    rep
  }

  /// Nothing is asked of the universe: the session is paused, and its steps are done.
  fn stands(&self) -> bool {
    !self.running && self.pending == 0
  }

  /// The universe rests ([`Universe::rest`]): no engine runs on behind it. A recursion in flight
  /// brings what it landed since the last frame.
  fn rest(&mut self) {
    let before = self.u.generation();
    self.u.rest();
    self.still = None;
    self.dirty |= self.u.generation() != before;
    self.count_generations();
  }

  /// Nothing ran: sleep until the next stride or frame is due, or a command comes.
  fn idle(&mut self) {
    if !self.waiters.is_empty() && !self.dirty {
      return;
    }
    if !self.copies.is_empty() && self.u.host_home() {
      // (a state is being read out: the next turn at once)
      return;
    }
    if !self.running && self.pending == 0 && !self.dirty {
      if self.cold && self.sh.queue.lock().unwrap().is_empty() {
        // paused with nothing to do: the first key's generation need not load the tiles
        self.cold = false;
        self.u.warm();
        return;
      }
      if self.u.chasing() || self.u.flying() {
        // The steps asked for ended with a trial on, or a command's own strides did: only strides
        // judge one, so it would stay for good, in the status as well. It is kept for a moment, in
        // which the next key's generation may come (each would else begin a trial of its own, with
        // its copy of the state), then the universe rests. (The moment counts from the last
        // stride: a front end's looks, which come several times a second, do not prolong it)
        let until = *self.still.get_or_insert_with(Instant::now) + STANDS;
        self.commands(Some(Some(until)));
        if Instant::now() >= until && self.stands() {
          self.rest();
        }
        return;
      }
      if self.u.reclaiming() {
        // a reclaim in parts that the run left, whose turns came between its strides: nobody waits
        // for one now, and it goes on to its end, a command looked for after every turn
        self.u.reclaim_on(Duration::from_millis(2));
        return;
      }
      self.commands(Some(None));
      return;
    }
    let mut until = if self.running { self.due } else { Instant::now() };
    if self.dirty {
      until = until.min(self.last_frame + self.interval);
    }
    self.wait_until(until);
  }

  /// Sleep until `until` or until a command comes.
  fn wait_until(&mut self, until: Instant) {
    // in slices of a millisecond, between which the queue is looked at: a wait on the condition
    // variable with a timeout wakes up to a timer tick late (15 ms on Windows), a sleep does not.
    // The last stretch is spun, giving the core away at every turn
    loop {
      if !self.sh.queue.lock().unwrap().is_empty() {
        return;
      }
      let left = until.saturating_duration_since(Instant::now());
      if left <= Duration::from_micros(1500) {
        break;
      }
      std::thread::sleep((left - Duration::from_micros(1000)).min(Duration::from_millis(1)));
    }
    while Instant::now() < until && self.sh.queue.lock().unwrap().is_empty() {
      std::thread::yield_now();
    }
  }

  fn window_reset(&mut self) {
    self.win_start = Instant::now();
    self.win_gens = 0;
    self.win_frames = 0;
    self.gen_seen = self.u.generation();
  }

  /// The generations since the window's count was last brought up, into it (none across a
  /// rewind: the generation went back).
  fn count_generations(&mut self) {
    let g = self.u.generation();
    self.win_gens += g.saturating_sub(self.gen_seen);
    self.gen_seen = g;
  }

  /// The pace's clock starts here: at this time, from this generation. (What the rate was made of
  /// is of another course.)
  fn clock_reset(&mut self) {
    self.clock = (Instant::now(), self.u.generation());
    self.due = self.clock.0;
    self.advanced.clear();
  }

  /// Generations a second, from the times the generation advanced: over the last half second, or
  /// over the last three advances where they come less often (a pace of a generation every few
  /// seconds reads as such, not as 0 for windows without one and a burst for one with it), falling
  /// once none came for twice as long as they used to. 0 before two advances.
  fn rate_now(&self, now: Instant) -> f64 {
    let (Some(&(t0, g0)), Some(&(t1, g1))) = (self.advanced.front(), self.advanced.back()) else { return 0.0 };
    if self.advanced.len() < 2 || t1 <= t0 {
      return 0.0;
    }
    let gens = g1.saturating_sub(g0) as f64;
    let span = t1.duration_since(t0);
    let usual = span / (self.advanced.len() as u32 - 1);
    if now.duration_since(t1) > (usual * 2).max(Duration::from_millis(500)) {
      gens / now.duration_since(t0).as_secs_f64()
    } else {
      gens / span.as_secs_f64()
    }
  }

  /// Refresh the status.
  fn report(&mut self) {
    let now = Instant::now();
    let dt = now.duration_since(self.win_start);
    if dt >= Duration::from_millis(500) {
      self.frame_rate = self.win_frames as f64 / dt.as_secs_f64();
      self.window_reset();
    }
    self.rate = self.rate_now(now);
    self.report_slow();
    // (what is read of the universe is read before the status's lock is taken: a front end's
    // frames thread takes it every frame)
    let (generation, holder, races, held, left_out) = (self.u.generation(), self.u.holder(), self.u.races(), self.u.held(), self.u.left_out());
    let mut background = Vec::new();
    if let Some((since, gates)) = *self.sh.compiling.lock().unwrap() {
      background.push(crate::Activity::CompilingKernels { since, gates });
    }
    background.extend(self.u.background());
    let mut st = self.sh.status.lock().unwrap();
    // (no frame follows that would tell the front end)
    let over = self.stands() && !self.dirty && background.is_empty() && !st.background.is_empty();
    st.running = self.running;
    st.generation = generation;
    st.speed = self.speed;
    st.rate = if self.running { self.rate } else { 0.0 };
    st.frame_rate = self.frame_rate;
    st.engine = self.last_report.2;
    st.holder = holder;
    st.stride = (self.last_report.0, self.last_report.1);
    if st.long_strides.last().map(|l| l.seq) != self.long.back().map(|l| l.seq) {
      st.long_strides = self.long.iter().cloned().collect();
    }
    st.population = self.population;
    st.pending_steps = self.pending;
    st.origin = self.origin_gen;
    st.frames = self.seq;
    st.interrupts = self.interrupts;
    st.races = races;
    st.background = background;
    st.held = held;
    st.left_out = left_out;
    // (a rewind, a restore or a load leaves the generation the run stopped at)
    st.edge = self.edge.filter(|&g| g == generation);
    st.end = generation >= crate::END;
    if let Some(r) = self.hold_refused.take() {
      st.hold_refused = r;
    }
    if let Some(r) = self.among_refused.take() {
      st.among_refused = r;
    }
    drop(st);
    if over {
      self.sh.tell();
    }
  }

  /// The slower part of the status: what a front end shows a few times a second. The population is
  /// counted a few times a second while the run goes on, and once more as soon as the session
  /// comes to rest on a state it was not counted at (a run's last strides, an edit within a
  /// quarter of a second of the last count): nothing reports again until the next command.
  fn report_slow(&mut self) {
    let now = Instant::now();
    let of = (self.u.generation(), self.changes);
    let at_rest = !self.running && self.pending == 0 && self.population_of != Some(of);
    if now.duration_since(self.population_at) < Duration::from_millis(250) && !at_rest {
      return;
    }
    self.population = self.u.population_tracked();
    self.population_at = now;
    // (the recursion in flight answers with the population of its last time home: counted again
    // once it is home)
    self.population_of = (!self.u.flying()).then_some(of);
    #[cfg(feature = "gpu")]
    if let (false, Some(e)) = (self.u.has_gpu(), self.u.gpu_error()) {
      let mut st = self.sh.status.lock().unwrap();
      if matches!(st.gpu, GpuState::Ready { .. }) {
        st.gpu = GpuState::Failed(e);
      }
    }
  }

  /// The generations since the frame before, counted per cell of `view` ([`Session::set_blend`]),
  /// and the counting of the next frame's from here.
  fn blend_of(&mut self, view: &View) -> Result<crate::blend::Blend, crate::blend::NoBlend> {
    if view.level > 0 {
      self.u.blend_end();
      return Err(crate::blend::NoBlend::Zoomed);
    }
    let r = self.u.blend_take(self.palette.as_deref());
    // (a take starts the counting again for the view it had: a new view starts its own)
    if self.u.blend_rect() != Some(view.rect()) {
      self.u.blend_begin(view.rect());
      return Err(crate::blend::NoBlend::Still);
    }
    r
  }

  /// Cut a frame of the view and hand it out.
  fn publish(&mut self) {
    let t = Instant::now();
    let span = crate::trace::begin("cut");
    // (what a frame reads from the GPU or sends to a front end's device is the link's frames)
    let _for = crate::link::purpose(crate::link::Purpose::Frames);
    let view = self.view;
    let n = view.pixels().min(1 << 26);
    // on the front end's device, where it gave one: nothing is cut cell by cell
    let colours = self.u.rule().states() > 2;
    #[cfg(feature = "gpu")]
    let gpu = match (view.level, self.frames.as_mut()) {
      (0, Some(store)) => self.u.device_frame(view.rect(), store),
      (level, Some(store)) if self.blocks_on_device => {
        let blocks = crate::gpu::frames::Blocks { bx0: view.x, by0: view.y, level, nx: view.w, ny: view.h };
        self.u.device_blocks(blocks, store, self.palette.as_deref().filter(|_| colours))
      }
      _ => None,
    };
    #[cfg(feature = "gpu")]
    let on_device = gpu.is_some();
    #[cfg(not(feature = "gpu"))]
    let on_device = false;
    let pixels = if on_device {
      // (the kind of a frame made on the device, its pixels empty)
      if view.level == 0 {
        Pixels::Cells(Vec::new())
      } else if self.palette.is_some() && colours {
        Pixels::Colours { live: Vec::new(), mean: Vec::new() }
      } else {
        Pixels::Counts(Vec::new())
      }
    } else if view.level == 0 {
      let mut buf = match self.spare.iter().position(|p| matches!(p, Pixels::Cells(_))).map(|i| self.spare.swap_remove(i)) {
        Some(Pixels::Cells(b)) => b,
        _ => Vec::new(),
      };
      buf.resize(n, 0);
      if n == view.pixels() {
        self.u.read_region(view.rect(), &mut buf);
      }
      Pixels::Cells(buf)
    } else if let Some(pal) = self.palette.as_ref().filter(|_| colours) {
      let (mut live, mut mean) = match self.spare.iter().position(|p| matches!(p, Pixels::Colours { .. })).map(|i| self.spare.swap_remove(i)) {
        Some(Pixels::Colours { live, mean }) => (live, mean),
        _ => (Vec::new(), Vec::new()),
      };
      live.resize(n, 0);
      mean.resize(n, 0);
      if n == view.pixels() {
        self.u.colours(view.x, view.y, view.level, view.w as usize, view.h as usize, pal, &mut live, &mut mean);
      }
      Pixels::Colours { live, mean }
    } else {
      let mut buf = match self.spare.iter().position(|p| matches!(p, Pixels::Counts(_))).map(|i| self.spare.swap_remove(i)) {
        Some(Pixels::Counts(b)) => b,
        _ => Vec::new(),
      };
      buf.resize(n, 0);
      if n == view.pixels() {
        self.u.coverage(view.x, view.y, view.level, view.w as usize, view.h as usize, &mut buf);
      }
      Pixels::Counts(buf)
    };
    let blend = self.blend.then(|| self.blend_of(&view));
    let overlays = self.overlays.clone();
    let layers: Vec<Layer> = overlays
      .iter()
      .map(|o| {
        let t = Instant::now();
        let mut l = layer(&mut self.u, o, &view);
        l.took = t.elapsed();
        l
      })
      .collect();
    self.seq += 1;
    let render = t.elapsed();
    self.render_avg = if self.render_avg.is_zero() { render } else { (self.render_avg * 7 + render) / 8 };
    let frame = Arc::new(Frame {
      seq: self.seq,
      generation: self.u.generation(),
      view,
      pixels,
      layers,
      holder: self.u.holder(),
      render,
      at: Instant::now(),
      #[cfg(feature = "gpu")]
      gpu,
      blend,
    });
    let old = {
      let mut f = self.sh.frame.lock().unwrap();
      std::mem::replace(&mut *f, frame)
    };
    self.sh.frame_cv.notify_all();
    self.sh.tell();
    // the last frame's buffer serves again once nobody holds the frame
    if let Ok(old) = Arc::try_unwrap(old) {
      if self.spare.len() < 4 {
        self.spare.push(old.pixels);
      }
    }
    self.view_shown();
    span.end(|| format!("{} pixels at level {}", view.pixels(), view.level));
    let now = Instant::now();
    // (with `GHL_SLOW`: a frame more than 20 ms after the one before, with what ran in it)
    let gap = if self.running && self.last_frame_playing { now.duration_since(self.last_frame) } else { Duration::ZERO };
    crate::trace::late_frame(gap, self.u.generation());
    self.last_frame = now;
    self.last_frame_playing = self.running;
    self.win_frames += 1;
    self.dirty = false;
  }
}

/// What a stride runs: so many generations, the steps asked for, or a time budget.
struct Stride<'a> {
  u: &'a mut Universe,
  pending: u64,
}

impl Stride<'_> {
  fn gens(&mut self, n: u64) -> StepReport {
    self.u.advance(n)
  }
  fn steps(&mut self, d: Duration) -> StepReport {
    // strides within the budget, the steps asked for at most; a single generation by a key as
    // well: the engine that holds the state runs it
    self.u.step_within(d, self.pending)
  }
  fn budget(&mut self, d: Duration) -> StepReport {
    self.u.step_for(d)
  }
  fn within(&mut self, d: Duration, generations: u64) -> StepReport {
    self.u.step_within(d, generations)
  }
}

/// The pause a race may take where the session was given none: a frame, within 8 and 50 ms (a
/// display of 60 frames a second loses one frame to a race, one of 500 four).
fn race_pause_of(interval: Duration) -> Duration {
  interval.clamp(Duration::from_millis(8), Duration::from_millis(50))
}

/// One overlay of a frame, from the engines' own structures.
fn layer(u: &mut Universe, overlay: &Overlay, view: &View) -> Layer {
  let rect = view.rect();
  match overlay {
    Overlay::BoundingBox => {
      let b = u.bounding_box();
      Layer { name: "bounding box".into(), marks: b.iter().map(|&rect| Mark { rect, kind: 0, value: 0 }).collect(), text: vec![b.map_or("empty".into(), |b| format!("{} x {} cells", b.w, b.h))], ..Default::default() }
    }
    Overlay::CellTiles => {
      let tiles = u.cell_tiles(rect);
      let (mut stepped, mut strips, mut active) = (0u64, 0u64, 0u64);
      let marks = tiles
        .iter()
        .map(|t| {
          let (s, m) = t.stepped.unwrap_or((0, 0));
          stepped += t.stepped.is_some() as u64;
          strips += s.count_ones() as u64;
          active += t.active as u64;
          let kind = match (t.stepped.is_some(), t.active) {
            (false, false) => 0,
            (true, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
          };
          Mark { rect: Rect::new(t.x, t.y, 64, 64), kind, value: s as u64 | (m as u64) << 16 }
        })
        .collect();
      Layer { name: "cell tiles".into(), marks, text: vec![format!("{} tiles in view; the last generation stepped {stepped} of them ({strips} strips), the next steps {active}", tiles.len())], ..Default::default() }
    }
    Overlay::Events => {
      let cells = u.events(rect);
      Layer { name: "events".into(), text: vec![format!("{} cells in view are evaluated next", cells.len())], marks: cells.into_iter().map(|(x, y)| Mark { rect: Rect::new(x, y, 1, 1), kind: 0, value: 0 }).collect(), ..Default::default() }
    }
    Overlay::Nodes { level } => {
      let level = (*level).max(u.base_tile_log2());
      let (tx0, ty0, nx, ny) = rect.tiles(level);
      if !crate::query::tiles_fit(&rect, level) {
        return Layer { name: "nodes".into(), marks: Vec::new(), text: vec![format!("{} nodes of 2^{level} cells in view: too many to mark", nx as u128 * ny as u128)], ..Default::default() };
      }
      let ids = u.node_ids(rect, level);
      let empty = u.observer_empty(level);
      let side = 1u64 << level;
      let mut distinct: rustc_hash::FxHashSet<u32> = Default::default();
      let marks = ids
        .iter()
        .enumerate()
        .filter(|(_, &id)| id != crate::tile::NONE)
        .map(|(i, &id)| {
          distinct.insert(id);
          Mark { rect: Rect::new((tx0 + (i % nx) as i64) << level, (ty0 + (i / nx) as i64) << level, side, side), kind: (Some(id) != empty) as u32, value: id as u64 }
        })
        .collect();
      Layer { name: "nodes".into(), marks, text: vec![format!("{} nodes of 2^{level} cells in view, {} distinct", nx * ny, distinct.len())], ..Default::default() }
    }
    Overlay::GpuTiles => {
      #[cfg(feature = "gpu")]
      if let Some(g) = u.gpu_tiles() {
        let (tw, th) = (g.tile.0 as u64, g.tile.1 as u64);
        let mut marks = vec![Mark { rect: Rect::new(g.x, g.y, g.w, g.h), kind: 0, value: 0 }];
        if let Some((x0, y0, x1, y1)) = g.live {
          marks.push(Mark { rect: Rect::from_corners(x0, y0, x1, y1), kind: 1, value: 0 });
        }
        if let Some((a, b, c, d)) = g.dispatched {
          marks.push(Mark { rect: Rect::new(g.x + a as i64 * tw as i64, g.y + b as i64 * th as i64, (c - a) as u64 * tw, (d - b) as u64 * th), kind: 2, value: 0 });
        }
        let (mut changed, mut live) = (0u64, 0u64);
        for (i, &f) in g.flags.iter().enumerate() {
          if f == 0 {
            continue;
          }
          changed += (f & 1) as u64;
          live += (f >> 1 & 1) as u64;
          let r = Rect::new(g.x + (i as u32 % g.nx) as i64 * tw as i64, g.y + (i as u32 / g.nx) as i64 * th as i64, tw, th);
          if !r.intersect(&rect).is_empty() {
            marks.push(Mark { rect: r, kind: 3, value: f as u64 });
          }
        }
        let text = vec![format!("{}: a grid of {} x {} cells in {} x {} tiles of {tw} x {th}; {changed} tiles changed in the last dispatch, {live} hold live cells", g.kernel, g.w, g.h, g.nx, g.ny)];
        return Layer { name: "gpu tiles".into(), marks, text, ..Default::default() };
      }
      Layer { name: "gpu tiles".into(), marks: Vec::new(), text: vec!["the GPU does not hold the state".into()], ..Default::default() }
    }
    Overlay::Outcomes => {
      let (level, outcomes) = u.outcome_tiles(rect);
      let (tx0, ty0, nx, ny) = rect.tiles(level);
      if !crate::query::tiles_fit(&rect, level) {
        return Layer { name: "outcomes".into(), marks: Vec::new(), text: vec![format!("{} tiles of 2^{level} cells in view: too many to mark", nx as u128 * ny as u128)], ..Default::default() };
      }
      let side = 1u64 << level;
      let (mut hits, mut misses) = (0u64, 0u64);
      let marks = outcomes
        .iter()
        .enumerate()
        .filter(|(_, o)| **o != crate::inspect::Outcome::Empty)
        .map(|(i, o)| {
          let hit = *o == crate::inspect::Outcome::Hit;
          hits += hit as u64;
          misses += !hit as u64;
          Mark { rect: Rect::new((tx0 + (i % nx) as i64) << level, (ty0 + (i / nx) as i64) << level, side, side), kind: !hit as u32, value: level as u64 }
        })
        .collect();
      Layer { name: "outcomes".into(), marks, text: vec![format!("{} tiles of 2^{level} cells in view: {hits} hits, {misses} misses, the rest empty", outcomes.len())], ..Default::default() }
    }
    Overlay::Custom(f) => f(u, view),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A pace of generations a second goes on while the universe is read every tenth of a second:
  /// a read is no edit, and the pace's clock is not set again by it (through `with`, a read every
  /// quarter of a second kept a pace of 4 generations a second from running any).
  #[test]
  fn a_slow_pace_goes_on_through_reads() {
    let mut g = crate::Grid::new(8, 8);
    // a glider
    for (x, y) in [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)] {
      g.cells[y * 8 + x] = 1;
    }
    let mut u = crate::Universe::new(crate::Rule::named("B3/S23").unwrap(), crate::Config::cpu()).unwrap();
    u.load(&crate::Pattern::Cells(g), (0, 0)).unwrap();
    let s = Session::new(u, SessionConfig { speed: Speed::PerSecond(2.0), ..Default::default() });
    let g0 = s.read(|u| u.generation());
    s.play();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(3) {
      let _ = s.read(|u| u.bounding_box());
      std::thread::sleep(Duration::from_millis(100));
    }
    let ran = s.read(|u| u.generation()) - g0;
    s.pause();
    assert!((4..=8).contains(&ran), "{ran} generations in 3 s at 2 a second, read every 0.1 s");
  }

  /// At a pace of a generation every two seconds the status's rate reads that pace once two
  /// generations have passed, not 0 for most half-seconds and a burst for others.
  #[test]
  fn a_slow_pace_reads_as_such() {
    let mut u = crate::Universe::new(crate::Rule::named("B3/S23").unwrap(), crate::Config::cpu()).unwrap();
    let mut g = crate::Grid::new(8, 8);
    for (x, y) in [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)] {
      g.cells[y * 8 + x] = 1;
    }
    u.load(&crate::Pattern::Cells(g), (0, 0)).unwrap();
    let s = Session::new(u, SessionConfig { speed: Speed::PerSecond(0.5), ..Default::default() });
    let g0 = s.read(|u| u.generation());
    s.play();
    let t = Instant::now();
    while s.status().generation < g0 + 2 {
      assert!(t.elapsed() < Duration::from_secs(8), "two generations at a pace of 0.5 a second");
      std::thread::sleep(Duration::from_millis(20));
    }
    let mut seen = Vec::new();
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(3) {
      seen.push(s.status().rate);
      std::thread::sleep(Duration::from_millis(100));
    }
    s.pause();
    assert!(seen.iter().all(|&r| (0.3..=0.8).contains(&r)), "the rate at a pace of 0.5 a second: {seen:?}");
  }

  /// The host's memory limit changes on a live session, from the next stride (16 MB at the least),
  /// and a session that stands still does nothing in the background.
  #[test]
  fn a_live_sessions_memory_limit_and_background() {
    let u = crate::Universe::new(crate::Rule::named("B3/S23").unwrap(), crate::Config::cpu()).unwrap();
    let s = Session::new(u, SessionConfig::default());
    assert_eq!(s.read(|u| u.config().host_memory_limit), crate::Config::default().host_memory_limit);
    s.set_host_memory_limit(512 << 20);
    assert_eq!(s.read(|u| u.config().host_memory_limit), 512 << 20);
    s.set_host_memory_limit(1);
    assert_eq!(s.read(|u| u.config().host_memory_limit), 16 << 20, "16 MB at the least");
    s.settle();
    assert_eq!(s.status().background, Vec::new(), "a paused session's background");
    assert_eq!(s.read(|u| u.background()), Vec::new());
  }

  /// A run that stops in the middle of a reclaim in parts: the session runs the reclaim to its end
  /// while it stands still, and its background is empty after.
  #[test]
  fn a_reclaim_in_parts_ends_when_the_run_stops() {
    let config = crate::Config { regime: Some(crate::Regime::HostRecursion), detect_cycles: false, host_memory_limit: 16 << 20, ..crate::Config::cpu() };
    let mut u = crate::Universe::new(crate::Rule::named("B3/S23").unwrap(), config).unwrap();
    let mut g = crate::Grid::new(500, 400);
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for c in g.cells.iter_mut() {
      x ^= x << 13;
      x ^= x >> 7;
      x ^= x << 17;
      *c = (x % 100 < 35) as u8;
    }
    u.load(&crate::Pattern::Cells(g), (0, 0)).unwrap();
    let s = Session::new(u, SessionConfig::default());
    // (the run and its stop in one command: the session has given the reclaim no turn since)
    let (at, before) = s.with(|u| {
      // (the recursion comes home with every call, and the reclaim with it)
      u.set_flight_across_calls(false);
      let t = Instant::now();
      while !u.reclaiming() {
        assert!(t.elapsed() < Duration::from_secs(60), "no reclaim in parts in a memo of 16 MB");
        u.step_for(Duration::from_millis(2));
      }
      assert!(matches!(u.background()[..], [crate::Activity::Reclaiming { .. }]), "{:?}", u.background());
      ((u.generation(), u.fingerprint()), u.stats().reclaims_in_parts)
    });
    let t = Instant::now();
    while s.read(|u| u.reclaiming()) || !s.status().background.is_empty() {
      assert!(t.elapsed() < Duration::from_secs(20), "the reclaim stands: {:?}", s.status().background);
      std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(s.read(|u| (u.generation(), u.fingerprint())), at);
    assert_eq!(s.read(|u| u.stats().reclaims_in_parts), before + 1);
  }

  /// Kernels that a device refuses, by an error of its own or by a panic of wgpu's: the status says
  /// so, the compiling leaves the background of a session that stands still, and the front end is
  /// told once it has.
  #[cfg(feature = "gpu")]
  #[test]
  fn refused_kernels_leave_the_background() {
    for takes_errors in [false, true] {
      let Ok(ctx) = crate::GpuContext::new() else { return };
      if takes_errors {
        ctx.device.on_uncaptured_error(Arc::new(|_| {}));
      }
      ctx.device.destroy();
      kernels_refused_by(ctx);
    }
  }

  #[cfg(feature = "gpu")]
  fn kernels_refused_by(ctx: crate::GpuContext) {
    let u = crate::Universe::new(crate::Rule::named("B3/S23").unwrap(), crate::Config::cpu()).unwrap();
    let s = Session::new(u, SessionConfig::default());
    s.settle();
    let (told, of) = (Arc::new(Mutex::new(Vec::new())), Arc::downgrade(&s.shared));
    let t2 = told.clone();
    s.on_frame(Arc::new(move || {
      // (what a front end reads once it is woken)
      if let Some(sh) = of.upgrade() {
        let st = locked(&sh.status).clone();
        locked(&t2).push((st.gpu, st.background));
      }
    }));
    // (the compiling is in the background from the start, however soon it is refused)
    *locked(&s.shared.compiling) = Some((Instant::now(), None));
    s.settle();
    assert!(matches!(s.status().background[..], [crate::Activity::CompilingKernels { .. }]));
    s.attach_gpu(Some(ctx));
    let t = Instant::now();
    let over = |x: &(GpuState, Vec<crate::Activity>)| matches!(x.0, GpuState::Failed(_)) && x.1.is_empty();
    while !locked(&told).last().is_some_and(over) {
      assert!(t.elapsed() < Duration::from_secs(60), "the front end was told {:?}; the status: {:?}, {:?}", locked(&told), s.status().gpu, s.status().background);
      std::thread::sleep(Duration::from_millis(5));
    }
  }

  /// The pools of a session's strides: as large as the machine without a cap (the default), one
  /// fewer than the processors where the session leaves one, as many as given with a number of
  /// places, and as large as the machine again where the session's thread is not raised.
  #[test]
  fn a_sessions_pools_follow_its_cap() {
    if crate::prio::cap_override().is_some() {
      eprintln!("GHL_RAISED_CAP is set: every session's cap is that, skipping");
      return;
    }
    let pool = |raised_cap: RaisedCap, priority: Priority| {
      let u = crate::Universe::new(crate::Rule::named("B3/S23").unwrap(), crate::Config::cpu()).unwrap();
      let s = Session::new(u, SessionConfig { raised_cap, priority, ..Default::default() });
      s.with(|_| crate::prio::pool(64))
    };
    assert_eq!(SessionConfig::default().raised_cap, RaisedCap::Off);
    assert_eq!(pool(RaisedCap::Off, Priority::default()), 64, "no cap");
    assert_eq!(pool(RaisedCap::LeaveOne, Priority::default()), crate::prio::leave_one(), "one processor left");
    assert_eq!(pool(RaisedCap::Places(2), Priority::AboveNormal), 2, "two places");
    assert_eq!(pool(RaisedCap::LeaveOne, Priority::Normal), 64, "a session's thread at normal priority takes no place");
  }
}
