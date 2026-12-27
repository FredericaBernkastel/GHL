//! The state of the interface, the commands, and what each command does (ui/spec.html, How it is
//! built and held: the chain a gesture travels). A command is one value of one type; the
//! scenario tests enter here, apply commands to an [`App`] with a session and no window, and read
//! the outcome in the universe and in the state.
//!
//! This module names no window, no GPU, no clock and no file: time comes in as seconds from the
//! caller, files through [`crate::patterns`], the GPU through the hook the platform gives
//! ([`Hooks::session`]), and what only the platform can do (Windows' dialog, the window's own
//! buttons) goes out as [`Request`]s.

pub mod arrangements;
pub mod arrangements_page;
mod begin;
pub mod colours;
pub mod cross;
pub mod edit;
pub mod empty;
pub mod files_page;
pub mod in_view;
pub mod light;
pub mod lively;
pub mod locks;
mod look_page;
pub mod marks;
pub mod overlays;
pub mod pace;
pub mod pages;
pub mod palette;
pub mod probe;
pub mod rate;
pub mod readings;
pub mod refusal;
pub mod rest;
pub mod save;
pub mod saver;
pub mod saver_dialog;
pub mod scene;
pub mod show;
pub mod steps;
pub mod still;
pub mod turn;
pub mod values;
pub mod view;
pub mod vis_eng;
pub mod vis_film;
pub mod vis_epoch;
pub mod vis_lanes;
pub mod vis_lengths;
pub mod vis_memo;
pub mod vis_open;
pub mod awaits;
pub mod vis_paper;
pub mod vis_race;
pub mod vis_results;
mod vis_settings;
pub mod vis_table;
pub mod visuals;

mod input;
pub mod keeping;
pub mod keys_page;
pub mod message;
mod middle;
mod open;
mod panels;
pub mod rules_window;
mod run;
pub mod settings_tree;
pub mod settings_window;
pub mod typing;

use std::{
  collections::HashMap,
  path::PathBuf,
  sync::{Arc, Mutex},
  time::Duration,
};

use egui::{pos2, vec2, Pos2, Vec2};
use ghl::{
  live::{Frame, RaisedCap, Session, SessionConfig, Speed, Status},
  Config, EngineKind, Pattern, Rule, Universe,
};

pub use crate::gesture::Snapping;
use begin::Seen;
use settings_tree::Spot;

use crate::{
  gesture::Gesture,
  keep::Keeper,
  keys::{Arg, Dir, Group, Key, Keymap, Mods, Press, Printed},
  layout::{self, Board, Edges, Layout, PanelId, Shown},
  patterns::{self, Folder, Header, Opened, RuleAt},
  settings::Settings,
  work::Job,
};
pub use controls::{At, Edit, Go};
pub use input::hint_labels;
pub use message::{About, Message};
pub use palette::{Ask, Palette, PaletteRow};
pub use refusal::Refusal;
pub use settings_window::{SettingCmd, SettingsWindow};
pub use view::{Scale, ViewState};

/// What the platform hands the app to do with every new session: attach the GPU's engines and
/// the frame device. Tests give none, or their own.
#[derive(Clone, Default)]
pub struct Hooks {
  pub session: Option<SessionHook>,
  /// the device a copy of the universe is timed on, where there is one (Run lengths)
  pub gpu: Option<GpuHook>,
  /// today's date (`2026-12-23`), for what is measured here
  pub today: Option<TodayHook>,
}

/// The day on this machine's clock, as a log's folder is named by it.
pub type TodayHook = Arc<dyn Fn() -> String + Send + Sync>;

/// What is done with every new session (the platform's: the GPU and the frame device).
pub type SessionHook = Arc<dyn Fn(&Session) + Send + Sync>;

/// The GPU's device the platform shares with the engines, for universes of the app's own beside
/// the session's (the copies Run lengths times).
pub type GpuHook = Arc<dyn Fn() -> Option<ghl::GpuContext> + Send + Sync>;

/// A pattern being read, where it is read from, and what the view of it is.
struct Opening {
  job: Job<Result<Opened, Refusal>>,
  of: PathBuf,
  seen: Seen,
  /// said once it is open
  note: Option<String>,
  /// under another rule than the file's own
  other_rule: bool,
  /// it is what the program was started with: an empty universe stands in for it
  first: bool,
  /// and it plays from its first frame
  play: bool,
}

/// What the library's headers job hands back: each file and what its header says.
type Headers = Vec<(PathBuf, Header)>;

/// The box of the live cells, where it was asked for, with the generation and the population the
/// session had then; and the cell under the cursor with its state.
type Watch = (Option<(Option<ghl::Rect>, (u64, u128))>, Option<((i64, i64), u8)>);

/// How the app starts.
pub struct AppConfig {
  /// a pattern named on the command line; else the one of the last run ([`crate::settings::Here::last`]), else the default preset
  pub open: Option<PathBuf>,
  /// the rule it runs under in place of its own, by its name or its file; the speed, in place of the last run's (`own.start`)
  pub rule: Option<String>,
  pub speed: Option<Asked>,
  /// it plays from the first frame; the window is fullscreen; nothing is there but the universe
  pub play: bool,
  pub fullscreen: bool,
  pub clean: bool,
  /// the program is the screensaver's settings and nothing else ([`saver_dialog`])
  pub dialog: bool,
  /// the longest the start waits for its pattern to be read: a larger one is read on with the window open (`None`: as long as it takes)
  pub waits: Option<Duration>,
  /// what keeps the settings (`None`: nothing does)
  pub keep: Option<Keeper>,
  pub settings: Settings,
  /// the window in points, and pixels a point
  pub size: Vec2,
  pub scale: f32,
  /// the display's refresh interval
  pub frame_interval: Duration,
  pub hooks: Hooks,
  /// seconds since the program started, at its start
  pub now: f64,
  /// where soups get a seed when none is asked for
  pub seed: u64,
  /// the engines a universe is made with (tests choose the host's)
  pub engines: Config,
  /// zoomed-out frames reduced on the window's device where the GPU holds the state
  /// (`SessionConfig::blocks_on_device`), not cut on the host from the state read back
  pub blocks_on_device: bool,
  /// overlays of one's own, as functions of a build of one's own (`Overlay::Custom`)
  pub own_overlays: Vec<overlays::BuiltOverlay>,
}

impl Default for AppConfig {
  fn default() -> Self {
    AppConfig {
      open: None,
      rule: None,
      speed: None,
      play: false,
      fullscreen: false,
      clean: false,
      dialog: false,
      waits: None,
      keep: None,
      settings: Settings::default(),
      size: vec2(1920.0, 1080.0),
      scale: 1.0,
      frame_interval: Duration::from_millis(2),
      hooks: Hooks::default(),
      now: 0.0,
      seed: 1,
      engines: Config::default(),
      blocks_on_device: true,
      own_overlays: Vec::new(),
    }
  }
}

/// A command: an action of the key table with its argument or its value, or what a pointer, the
/// window or the platform did.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
  /// an action, as a key or a click gives it
  Act(String, Arg),
  /// an action given its value, as typed in the palette
  Value(String, String),
  /// a key, to go through the keymap
  Key(Press),
  /// a key from the platform with the letters it types: they go to a text field, where that had the keys as it was pressed
  Typed(Option<Press>, Option<String>),
  /// a key let go of (a held arrow stops)
  KeyUp(Key),
  /// the window lost the focus: what is let go of now it is not told, so every key counts as let go of
  KeysUp,
  /// the main window has the keyboard, as it may not have had while a panel's own window did
  KeysHere,
  /// characters typed, for a text field
  Text(String),
  /// what is held with a key, as it changes: Shift, Ctrl, Alt
  Mods(Mods),
  /// the pointer
  Pointer(PointerCmd),
  /// a panel's chrome: its head dragged, an edge, a button, a chain
  Panel(PanelCmd),
  /// a row of the drawer clicked, a folder opened
  Drawer(DrawerCmd),
  /// the Rules window: a rule chosen, its text turned (`rules.open`)
  Rules(rules_window::RulesCmd),
  /// a row of the palette clicked; the wheel turned over them, the keys so many on; and a press beside it, which closes it
  PaletteRow(usize),
  PaletteAlong(isize),
  PaletteOff,
  /// where the pointer put the caret in the field that is typed into: the palette's, the drawer's, the Rules window's
  Caret(At),
  /// a control named by its hint letters, or clicked: the control's index in the last build
  Control(usize),
  /// a setting changed in the settings window
  Setting(SettingCmd),
  /// the window's size changed: points, pixels a point
  Resize(Vec2, f32),
  /// a file dropped on the window
  Drop(PathBuf),
  /// Windows' dialog answered
  Dialog(Option<PathBuf>),
  /// and the one that asks where the pattern is to be saved
  SaveTo(Option<PathBuf>),
  /// the program was copied to be Windows' screensaver, and Windows told of it; or why not
  Installed(Result<(), String>),
  /// and the one for a folder
  Folder(files_page::Of, Option<PathBuf>),
  /// a button of the question that is up, by its rank among them (`edit.unsaved`)
  Answer(usize),
  /// the graphics device was lost and made again
  DeviceLost(String),
  /// the display's refresh interval
  Interval(Duration),
  /// Windows' animation effects are on, or off: then nothing of the program's own moves by itself
  Motion(bool),
  /// the main window is minimized, or back
  Minimized(bool),
  /// the window is as large as its display, or not
  Maximized(bool),
  /// one of Windows' buttons of the strip, or the strip dragged
  Window(Request),
  /// a menu of the strip named by its hint letters: the palette with its rows first
  Menu(String),
  /// the display the window is on, as Windows says it
  Display(light::Display),
  /// what the renderer measured of the frame it drew
  Stats(light::LightStats),
  /// a frame presented, as the platform measured it (`probe.frames`)
  Presented(probe::Presented),
  /// where the GPU's kernels came from, as the platform's device says (`probe.kernels`)
  Kernels(Option<probe::Kernels>),
  /// what the frames' thread took to draw each overlay's marks, ms (`overlay.cost`)
  OverlayDrawn(Vec<(overlays::Ov, f64)>),
  /// what each visual took the frames' thread to draw, in ms (`vis.cost`)
  VisDrawn(Vec<(crate::vis::VisId, f64)>),
  /// an overlay's lamp clicked: it is turned on or off
  Overlay(overlays::Ov),
  /// the chrome handed the reading to the clipboard (`probe.copy`)
  Copied,
  /// the clipboard's text, as a field asked for it
  Paste(String),
  /// a switch, breaker or source of the dial's circuit clicked (`probe.hold-switch`,
  /// `probe.race-among`)
  Circuit(CircuitCmd),
  /// a speed asked on the dial's scale, pressed or dragged to (`probe.dial-set`)
  Ask(Asked),
}

/// What the dial's circuit was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum CircuitCmd {
  /// an engine's switch to the hold's bus: hold the run on it; the race's source, or the switch
  /// closed: let it go
  Hold(Option<EngineKind>),
  /// an engine's breaker to the race's bus: open it (the engine left out of the race) or close it
  Breaker(EngineKind),
}

impl Command {
  /// Whether a person did it, and not the window, the display or the program's own drawing, which tell the app of themselves: a frame that
  /// was drawn is no reason for the next.
  pub fn by_a_person(&self) -> bool {
    use Command::*;
    match self {
      Act(..) | Value(..) | Key(_) | Typed(..) | KeyUp(_) | Text(_) | Mods(_) | Pointer(_) | Drawer(_) | Rules(_) | PaletteRow(_) | PaletteAlong(_) | PaletteOff => true,
      Caret(_) | Control(_) | Setting(_) | Drop(_) | Dialog(_) | SaveTo(_) | Folder(..) | Answer(_) | Window(_) | Menu(_) | Overlay(_) | Copied | Paste(_) | Circuit(_) | Ask(_) => true,
      // (what is under the pointer as the chrome was built last, and what a window of a panel's own says of itself)
      Panel(p) => !matches!(p, PanelCmd::Read(_) | PanelCmd::Window(..) | PanelCmd::Maximized(..)),
      KeysUp | KeysHere | Resize(..) | DeviceLost(_) | Interval(_) | Motion(_) | Minimized(_) | Maximized(_) | Display(_) | Installed(_) => false,
      Stats(_) | Presented(_) | Kernels(_) | OverlayDrawn(_) | VisDrawn(_) => false,
    }
  }
  /// Whether it goes on while a question is up (`edit.unsaved`): what answers it, what the window says of itself, a look about in the universe,
  /// a gesture that ends, and what would be asked about in its place.
  fn while_asked(&self) -> bool {
    use Command::*;
    match self {
      Key(_) | Typed(..) | KeyUp(_) | Mods(_) | Answer(_) | Window(_) | Drop(_) | Dialog(_) | SaveTo(_) | Folder(..) => true,
      Pointer(p) => !matches!(p, PointerCmd::Press(_) | PointerCmd::Held(_) | PointerCmd::Click(_) | PointerCmd::Right(_)),
      Panel(p) => matches!(p, PanelCmd::To(..) | PanelCmd::End | PanelCmd::AimTo(..) | PanelCmd::AimEnd | PanelCmd::AimOff | PanelCmd::Over(..)) || !self.by_a_person(),
      _ => !self.by_a_person(),
    }
  }
  /// Whether it goes to the screensaver's settings where they are all the program is ([`saver_dialog`]): a key, what is typed, a setting, and what
  /// the window says of itself.
  fn of_the_dialog(&self) -> bool {
    use Command::*;
    match self {
      Act(a, _) => matches!(a.as_str(), "own.ok" | "own.cancel" | "frame.quit"),
      Key(_) | Typed(..) | KeyUp(_) | KeysUp | KeysHere | Text(_) | Mods(_) | Paste(_) | Copied | Setting(_) | Answer(_) | Window(_) => true,
      Resize(..) | DeviceLost(_) | Interval(_) | Motion(_) | Minimized(_) | Maximized(_) | Display(_) | Stats(_) | Presented(_) | Kernels(_) | OverlayDrawn(_) | VisDrawn(_) => true,
      Value(..) | Pointer(_) | Drawer(_) | Rules(_) | PaletteRow(_) | PaletteAlong(_) | PaletteOff | Caret(_) | Control(_) | Panel(_) => false,
      Drop(_) | Dialog(_) | SaveTo(_) | Installed(_) | Folder(..) | Menu(_) | Overlay(_) | Circuit(_) | Ask(_) => false,
    }
  }
  pub fn act(a: &str) -> Command {
    Command::Act(a.to_string(), Arg::None)
  }
  pub fn arg(a: &str, arg: Arg) -> Command {
    Command::Act(a.to_string(), arg)
  }
  pub fn value(a: &str, v: &str) -> Command {
    Command::Value(a.to_string(), v.to_string())
  }
  pub fn key(k: Key) -> Command {
    Command::Key(Press::plain(k))
  }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PointerCmd {
  /// where it is, in points (`None`: it left the window), and whether the cells are what is under
  /// it there: no panel, strip, menu or window of the program's
  Move(Option<Pos2>, bool),
  /// its button went down in the viewport, went with it to another place, and came up: what is in hand takes these
  /// (`edit.draw`), and else they are nothing by themselves
  Press(Pos2),
  Held(Pos2),
  Release,
  /// a click in the viewport
  Click(Pos2),
  /// a drag in the viewport: points moved
  Drag(Vec2),
  /// the wheel: notches, at a point
  Wheel(f32, Pos2),
  /// the wheel with Ctrl held: notches of a quarter of a power of two (a pixel a cell above one
  /// pixel a cell), at a point
  Nudge(f32, Pos2),
  /// the right button, at a point
  Right(Pos2),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PanelCmd {
  /// a drag taken by a panel's head (move) or an edge (resize), at a point
  Begin(PanelId, Edges, Pos2),
  /// the pointer during the drag, snapping or not (Ctrl held)
  To(Pos2, Snapping),
  End,
  /// one of a panel's buttons: "settings", "min", "max", "undock", "close"
  Button(PanelId, &'static str),
  /// the chain between two panels clicked
  Chain(PanelId, PanelId),
  /// a panel opened from its lamp, its menu row or the palette
  Open(PanelId),
  /// a visual's lamp clicked: opened, or closed where it is open; one that cannot be shown is
  /// refused with why
  Toggle(PanelId),
  /// a panel focused by a click
  Focus(PanelId),
  /// a panel pressed where it is in front: in front of every other
  Raise(PanelId),
  /// the padlock in a panel's head clicked: shut on the cells the panel shows, or opened
  Lock(PanelId),
  /// the place named beside a shut padlock clicked: the viewport goes to it
  Goto(PanelId),
  /// the paper's mark in the head of a visual drawn as printed clicked: the live one again
  Paper(PanelId),
  /// the control of a visual with nothing to show clicked: what would fill it (`vis.nodata`)
  Fill(PanelId, crate::nodata::Fill),
  /// the button at the universe's corner in the visual that has the middle: both put back
  Back(PanelId),
  /// an undocked panel's window has this size, in points; and whether it is as large as its display
  Window(PanelId, Vec2),
  Maximized(PanelId, bool),
  /// the pointer came into an undocked panel's window, or left it
  Over(PanelId, bool),
  /// the pointer over a visual's panel, at a point of the window the panel is in; or over none
  Read(Option<(PanelId, Pos2)>),
  /// a click on a visual's panel at a point: what the mark there stands for is picked
  Pick(PanelId, Pos2),
  /// a padlock taken by the pointer, at a point; the pointer with it, over the cells or not; let
  /// go; and let go unseen, which changes nothing
  AimBegin(PanelId, Pos2),
  AimTo(Pos2, bool),
  AimEnd,
  AimOff,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawerCmd {
  /// a row clicked: a folder opens or closes, a file opens
  Row(usize),
  /// the drawer's list sorted by a column (its last step)
  Sort(u8),
  /// the field focused by a click
  Field,
}

/// Where the focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
  Universe,
  Panel(PanelId),
}

/// What the head of an undocked panel's window asks of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnWindow {
  Drag,
  Minimize,
  MaximizeToggle,
  /// in front of the others, with the keyboard
  Front,
}

/// What only the platform can do, asked by a command.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
  /// Windows' own dialog for choosing a pattern, in this folder
  FileDialog(Option<PathBuf>),
  /// and for where to save one: the path proposed
  SaveDialog(PathBuf),
  /// and for a folder that patterns or rules are looked for in (`own.settings`)
  FolderDialog(files_page::Of),
  /// a file or a folder shown where it is, in Windows' Explorer
  Show(PathBuf),
  /// the program made Windows' screensaver, and Windows' own settings of them opened; [`Command::Installed`] says how that went
  Install,
  Fullscreen(bool),
  Minimize,
  MaximizeToggle,
  /// the strip dragged: Windows moves the window
  DragWindow,
  /// the same of the window an undocked panel has
  Of(PanelId, OwnWindow),
  Quit,
  /// the pointer shown or hidden over the window
  Pointer(bool),
  /// what is on screen saved: a PNG in standard range at this path, and with HDR on a second
  /// file in the display's range beside it
  Shot(PathBuf),
  /// this text on the clipboard; and what is there asked for ([`Command::Paste`]), an empty text where there is none
  Copy(String),
  Paste,
  /// the main window in front, where it is minimized or behind another: it has something to ask
  Front,
}

/// The open pattern.
#[derive(Clone, Debug)]
pub struct Doc {
  /// the file it came from; `None` for a soup
  pub path: Option<PathBuf>,
  pub name: String,
  pub rule: Rule,
  /// where its rule is from
  pub rule_at: RuleAt,
  /// the box of its cells as opened
  pub size: (u64, u64),
  pub tick: Option<u64>,
  /// the soup's size (width, height) and seed, where it is one
  pub soup: Option<((u32, u32), u64)>,
  /// how the cells the run began with are to be had again
  pub start: Start,
}

/// How the cells a run began with are to be had again, for a copy of them beside the session.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
  /// from the file the pattern was opened from
  File(PathBuf),
  /// a soup of the app's own, by its size and its seed
  Soup((u32, u32), u64),
  /// a soup of the paper's harness, by its side and its seed
  Bench(usize, u32),
  /// as macrocell text, and where its root's corner lies: the cells there were as the rule was changed in the middle of a run
  Cells(Arc<str>, (i64, i64)),
  /// none: a new universe
  Empty,
  /// as a hand changed them where the run begins
  Edited(save::Edited),
}

impl Start {
  /// The cells, under a rule of `states` states: read from the disk, or made again. (On a thread of a job's.)
  pub fn pattern(&self, states: u32, rule_dirs: &[PathBuf], progress: &crate::work::Progress) -> Result<ghl::Pattern, String> {
    match self {
      Start::File(p) => patterns::open(p, rule_dirs, progress).map(|o| o.pattern).map_err(|r| r.stopped()),
      Start::Soup(size, seed) => Ok(ghl::Pattern::Cells(patterns::soup(*size, states, *seed))),
      Start::Bench(side, seed) => Ok(ghl::Pattern::Cells(crate::results::harness_soup(*side, *seed))),
      Start::Cells(t, _) => ghl::Macrocell::parse(t).map(ghl::Pattern::Macrocell).map_err(refusal::told),
      Start::Empty => Ok(ghl::Pattern::Cells(patterns::nothing())),
      Start::Edited(e) => e.pattern(),
    }
  }
}

/// The speed asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
  /// 2^e generations a second; below 0, a generation every 2^-e seconds, down to [`SLOWEST`]
  PerSecond(i32),
  Max,
  /// 2^k generations a frame
  Stride(u32),
}

impl Asked {
  pub fn speed(self) -> Speed {
    match self {
      Asked::PerSecond(e) => Speed::PerSecond((2f64).powi(e)),
      Asked::Max => Speed::Max,
      Asked::Stride(k) => Speed::Stride(k),
    }
  }

  /// The speed of so many generations a second, down to the ladder's slowest rung, as the brackets go (`run.slow`).
  pub fn per_second(g: f64) -> Asked {
    let slowest = SLOWEST as f64;
    Asked::PerSecond(g.max(slowest.exp2()).log2().round().clamp(slowest, run::TOP_RUNG as f64) as i32)
  }

  /// The speed a text asks for, as the playlist and the command line take one: `4,096`, `64 a second` or `64/s`, `1/4`, `16 ticks` where the pattern
  /// has a tick (`tick`), `2^10 a frame` or `2^10/frame`, `max`. None where it is empty; and why it is no speed, where it is none.
  pub fn typed(text: &str, tick: Option<u64>) -> Result<Option<Asked>, String> {
    Asked::read(text, tick).map(|a| a.map(|a| a.0))
  }

  /// The same of a text that has to name one of the ladder's speeds: with one between two of them, both are named.
  pub fn exactly(text: &str) -> Result<Option<Asked>, String> {
    let asked = Asked::read(text, None)?;
    if let Some((Asked::PerSecond(e), Some(g))) = asked {
      let of = |e: i32| Asked::PerSecond(e).written();
      let (slowest, fastest) = (SLOWEST, run::TOP_RUNG);
      let at = g.log2();
      if g != 2f64.powi(e) {
        return Err(match () {
          _ if at < slowest as f64 => format!("the slowest speed is {}", of(slowest)),
          _ if at > fastest as f64 => format!("the fastest speed is {}", of(fastest)),
          _ => format!("a speed is a power of two: {} or {}", of(at.floor() as i32), of(at.ceil() as i32)),
        });
      }
    }
    Ok(asked.map(|a| a.0))
  }

  /// The speed a text asks for, and of one of so many generations a second how many it asks for.
  fn read(text: &str, tick: Option<u64>) -> Result<Option<(Asked, Option<f64>)>, String> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
      return Ok(None);
    }
    if t == "max" {
      return Ok(Some((Asked::Max, None)));
    }
    let of = |every: &[&str]| every.iter().find_map(|e| t.strip_suffix(e)).map(str::trim);
    if let Some(k) = of(&["a frame", "/frame", "/ frame"]) {
      return values::power_of_two(k).map(|k| Some((Asked::Stride(k), None)));
    }
    let g = of(&["gen/s", "a second", "/second", "/ second", "/s", "/ s"]).unwrap_or(&t);
    let g = if let Some(g) = values::fraction(g) { g } else { values::count(g, tick)? as f64 };
    Ok(Some((Asked::per_second(g), Some(g))))
  }

  /// The speed as [`Asked::typed`] reads it again.
  pub fn written(self) -> String {
    match self {
      Asked::Max => "max".into(),
      Asked::Stride(k) => format!("2^{k} a frame"),
      Asked::PerSecond(e) if e < 0 => format!("1/{} a second", 1u64 << -e),
      Asked::PerSecond(e) => format!("{} a second", values::group(1u64 << e)),
    }
  }
}

/// A run to a generation in flight, or a step of many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Long {
  pub from: u64,
  pub to: u64,
}

/// A control on screen as the last build of the chrome laid it out: its name, where it is, and
/// what a click on it does. Hint letters and tests find controls here.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
  pub label: String,
  pub rect: egui::Rect,
  pub command: Command,
}

/// Following what moves: the middle of the box of the live cells when following began (in
/// half cells), the whole cells the view has moved since, and the box it went by last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Follow {
  pub start: Option<(i128, i128)>,
  pub moved: (i128, i128),
  pub at: Option<ghl::Rect>,
}

/// The drawer's list: the folders, which are open, the field that narrows it, the chosen row.
#[derive(Clone, Debug, Default)]
pub struct Library {
  pub roots: Vec<Folder>,
  pub filter: Edit,
  pub selected: usize,
  /// the field has the keys
  pub typing: bool,
  /// sorted by: 0 name, 1 rule, 2 size, 3 date
  pub sort: u8,
  pub headers: HashMap<PathBuf, Header>,
}

/// A row of the drawer's list as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawerRow {
  pub depth: usize,
  pub name: String,
  pub path: PathBuf,
  pub folder: bool,
  pub open: bool,
  pub count: usize,
  pub size: u64,
  pub modified: u64,
}

/// The interface.
pub struct App {
  /// what each key does, a person's own keys among them; and the keys as they are printed, wherever one is
  pub keymap: Keymap,
  pub printed: Arc<Printed>,
  pub session: Arc<Session>,
  pub doc: Doc,
  pub view: ViewState,
  /// the window, in points, and pixels a point: both as large as the chrome is drawn (`own.look`)
  pub size: Vec2,
  pub scale: f32,
  /// and as Windows has it: its size in points at the display's own scale, and that
  window: (Vec2, f32),
  pub layout: Layout,
  pub asked: Asked,
  pub playing: bool,
  pub long: Option<Long>,
  pub focus: Focus,
  /// what had the keys in the main window before a panel in a window of its own took them
  focus_here: Focus,
  pub palette: Option<Palette>,
  pub group: Option<Group>,
  /// P L was pressed: an arrow names the side to link
  pub linking: bool,
  /// P M: the focused panel in hand, and the board before
  pub moving: Option<(PanelId, Board)>,
  pub message: Option<Message>,
  /// how much of the work under way the message row said was done when it was drawn last, and when that was
  work_said: (Option<u64>, f64),
  /// hint letters are on: what was typed of them so far
  pub hints: Option<String>,
  pub controls: Vec<Control>,
  pub mods: Mods,
  /// the keys panel shown without Alt held (`keys.help`)
  pub help: bool,
  /// the cell cursor: the cell clicked, or put there and moved by keys
  pub cursor: Option<(i64, i64)>,
  /// the pointer in points, while it is over the window, and whether it is over the cells there;
  /// the cell under it as those who follow it have it, and since when ([`App::cursor_cell`])
  pub pointer: Option<Pos2>,
  on_cells: bool,
  pointed: Option<(i64, i64)>,
  pointed_at: f64,
  /// the undocked panel whose window the pointer is in
  over: Option<PanelId>,
  pub follow: Option<Follow>,
  pub last: Option<Command>,
  pub settings: Settings,
  /// what keeps them, and what stands in its way
  pub keeping: keeping::Keeping,
  /// the board as the program laid it out for this window: a person has made nothing of it
  board_laid: Option<Board>,
  /// the reading of a start's own universe, while the screensaver plays: it goes on after it
  meanwhile: Option<Opening>,
  /// the universe is the preset in place of one that could not be had again: that one is still the last a person had open ([`App::last_open`])
  stands_in: bool,
  /// what was on screen before the last arrangement was brought back, where nothing keeps it
  arranged_from: Option<crate::settings::Arrangement>,
  pub library: Library,
  pub settings_window: Option<SettingsWindow>,
  /// the program is the screensaver's settings alone, as Windows asks for them
  pub dialog: Option<Box<saver_dialog::Dialog>>,
  /// the program is being copied to be Windows' screensaver
  installs: bool,
  /// how the settings window's tree and pages were left
  pub settings_folds: settings_window::Folds,
  /// the settings as the program ships them
  shipped: Settings,
  /// a panel in hand: moved or sized by the pointer
  pub drag: Option<Gesture>,
  /// a padlock in hand: its panel is locked on the cells it is let go over (`vis.lock-aim`)
  pub aim: Option<locks::Aim>,
  /// the windows of the undocked panels: each one's size, in points
  pub windows: HashMap<PanelId, Vec2>,
  /// and those of them that are as large as their display
  pub windows_max: Vec<PanelId>,
  /// when the pointer was last over each panel
  pub hovered: HashMap<PanelId, f64>,
  pub requests: Vec<Request>,
  pub fullscreen: bool,
  /// the window is as large as its display
  pub maximized: bool,
  /// anything the chrome draws changed since it was last built
  pub chrome_dirty: bool,
  /// the lights under way through the dial's circuit: when each left its source, and which that was; and, while the run plays, where in its
  /// second the ring will be as one that leaves now comes to it ([`App::light_leaves`])
  lights: std::collections::VecDeque<(f64, crate::compose::dial::circuit::Source)>,
  light_due: Option<f64>,
  /// when a person last did something ([`Command::by_a_person`])
  person_at: f64,
  /// whether a wire that carries is drawn under the settings' page ([`App::page_wired`])
  wired: settings_window::Wired,
  /// how many places a row of what stands side by side on the settings' page has ([`App::page_per`])
  per_row: usize,
  /// the arrangements of its page as small windows; and what is in the folders its page names
  minis: arrangements_page::Minis,
  folders_seen: files_page::Seen,
  /// Selection's leads and the word's as the chrome last drew them
  leads_shown: (Option<scene::SelLead>, Option<scene::WordLead>),
  pub quit: bool,
  /// the box of the live cells, as last asked, and when
  pub bbox: Option<(Option<ghl::Rect>, f64)>,
  pub now: f64,
  pub started: f64,
  /// arrows held: since when, and the time the last steady move was made to
  held: HashMap<Dir, (f64, f64)>,
  opening: Option<Opening>,
  scanning: Option<Job<Vec<Folder>>>,
  heading: Option<Job<Headers>>,
  /// with how often a hand had changed the cells then ([`edit::Editing::count`])
  bbox_job: Option<(Job<Result<Watch, ghl::live::Stopped>>, u64)>,
  /// the generation and the population the box was read at
  bbox_of: Option<(u64, u128)>,
  /// how often it is asked for
  bbox_pace: run::BoxPace,
  /// what the chrome says of a view with no live cell in it, where it is one
  nothing_said: Option<empty::Nothing>,
  /// the state under the cursor, as last read, and of which cell; when it was last asked for
  pub under_cursor: Option<((i64, i64), u8)>,
  under_asked: f64,
  /// the rectangle selected (`edit.select`): Selection shows it; none, the tile under the cursor
  pub selected: Option<ghl::Rect>,
  /// what is in hand over the universe, and the steps that can be taken back (ui/spec.html, Editing)
  pub edit: edit::Editing,
  /// the question that is up: it has the keys until it is answered (`edit.unsaved`)
  pub question: Option<save::Question>,
  /// the pattern on its way to a file, and what is asked of that (`edit.save`)
  pub saving: save::Saving,
  hooks: Hooks,
  /// the display's refresh interval
  frame_interval: Duration,
  /// the time between two frames the session was told last ([`App::pace_session`])
  cut: Duration,
  /// the frames the window has presented, and what a run past the display's rate keeps of them (`view.cap`)
  presents: u64,
  reach: rate::Reach,
  /// when a person last moved the view ([`App::moved_by_hand`])
  hand_at: f64,
  /// the rates of the frames being measured on the run (`view.cap-cost`), and the settings that show them, where they do
  pub turns: Option<rate::Turns>,
  rates_shown: Option<rate::Shown>,
  /// why the last measurement of them on this universe found nothing, and which rate was in force
  unmeasured: Option<(rate::Rate, String)>,
  /// since when the universe plays as fast as it can
  full_since: Option<f64>,
  /// the main window is minimized: nobody sees its frames
  minimized: bool,
  /// the draws the renderer takes to send one frame (`set_frame_parts`)
  frame_parts: u32,
  engines: Config,
  /// the cap on its raised threads the session open now was made with (`run.leave-one`: the
  /// setting is read when a session is made)
  pub raised_cap: RaisedCap,
  /// zoomed-out frames reduced on the device ([`AppConfig::blocks_on_device`])
  pub blocks_on_device: bool,
  /// the kinds of work in the background as last noted, each with the app's time it was first
  /// seen, and that time (`frame.background`, [`App::note_background`])
  background: Vec<(std::mem::Discriminant<ghl::Activity>, f64)>,
  background_now: f64,
  seed: u64,
  /// the run so far, for the readout's last step: (seconds, generation, rate, holder)
  pub history: Vec<(f64, u64, f64, EngineKind)>,
  /// the holder of the state, and since when
  pub holder: (EngineKind, f64),
  /// the display the window is on
  pub display: light::Display,
  /// the test card in place of the universe
  pub card: bool,
  /// nothing but the universe
  pub clean: bool,
  /// in the clean view, the name of the last key's action and when it was pressed
  pub key_shown: Option<(String, f64)>,
  pub flash: light::FlashGuard,
  /// the renderer's last measure of a frame, and since when it has seen no live cell in the window, where it sees none
  pub stats: light::LightStats,
  pub empty_since: Option<f64>,
  /// the view the session was given last
  sent: Option<ghl::live::View>,
  /// since when the session has had generations to step that were asked for, by whatever asked for them
  pub steps_since: Option<f64>,
  /// the gain of a zoomed-out view, a power of two
  pub gain: u32,
  pub saver: Option<saver::Saver>,
  playlist_files: saver::Files,
  /// counts the universes and the rewinds: the light of what changed starts again at each
  pub epoch: u64,
  /// the rewinds since the pattern was opened: the run it is in is one more (the state line's
  /// "2nd run, after a rewind")
  pub rewinds: u32,
  /// the last rate the first run had before it was rewound: the dial's notch, from the second run
  /// on
  pub first_rate: Option<f64>,
  /// the last rate had while running
  last_rate: f64,
  /// what held the state at each of the last seconds the universe played since the pattern was opened, the oldest
  /// first (the dial's inner ring), and how long it had played when it was last noted
  pub holders: std::collections::VecDeque<EngineKind>,
  holders_at: f64,
  /// what of the dial stands, as the chrome last drew it: drawn again when it changes
  dial_seen: Option<scene::DialScene>,
  /// the colours of the open rule's states, and the universe they are of ([`App::palette`])
  colours: Option<(u64, Arc<Vec<[u8; 4]>>)>,
  /// the seconds the universe has played
  pub played: f64,
  /// Windows' animation effects are on; and the seconds the universe has played with them on: what turns and drifts while it plays, and stands
  /// while it stands (the reticle's rings, the dust)
  motion: bool,
  pub moved: f64,
  /// the degrees the dial's ring has turned, at its speed of the rate had (`scene::dial_turn_speed`)
  pub dial_turned: f64,
  /// where the session's GPU stood when the engines were last read: read again when it moves
  engines_gpu: Option<ghl::live::GpuState>,
  /// the generation last seen in a frame, and when it changed
  pub changed_at: (u64, f64),
  /// with the blend on, why the frame shown has none (the recursion leapt, it was zoomed out…)
  pub blend_note: Option<&'static str>,
  /// a timing run's folder for a picture of each screensaver entry, ten seconds after its name
  /// has faded (`--shots`)
  pub saver_shots: Option<PathBuf>,
  /// how the CPU and the GPU compute the running rule, as the universe holds it (`Universe::rule().forms()`: a choice
  /// the configuration forced included), in the readout's words
  pub forms: [String; 2],
  /// the instruments' rows as they stood at the last tick, but for their figures ([`App::rows`])
  rows_were: Vec<scene::RowsScene>,
  /// the overlays shown, in the order they are drawn, and what each cost (ui/spec.html, Overlays)
  pub overlays: overlays::Overlays,
  /// the probe's readings, the frames' log, the engines' memory and kernels (ui/spec.html, Probe and instruments)
  pub probe: probe::Probe,
  /// the visuals of phase 4: what is fetched for them, and what came back
  pub visuals: visuals::Visuals,
  /// the digit of the board of visuals asked for or kept last (`vis.boards`)
  board_last: Option<u8>,
  /// what panels wait for, and since when (`awaits.rs`)
  awaits: Vec<(awaits::Await, f64)>,
  /// the keys that are down, and the one whose action was done last while the keys panel stays, with when
  down: Vec<Key>,
  key_hit: Option<(Key, f64)>,
  /// how long what the engine says of each overlay shown was, for the lines the legend has for it
  said_long: Vec<usize>,
  said_of: Vec<overlays::Ov>,
  /// the visuals' marks: the one read, the visuals' own cursors, the things picked; and what of them was
  /// drawn last
  pub marks: marks::Marks,
  marks_drawn: marks::MarksDrawn,
  /// since when nothing goes on: no run, no work of the engines', no timing (`None` while something does); and how it
  /// stood at the tick before
  stands: Option<f64>,
  stands_as: Option<rest::Standing>,
  /// the chrome egui built last, or builds: what is on screen of it ([`App::build`])
  built: Option<Arc<scene::Scene>>,
  /// the guard against flashing held the light of what changed at the tick before: the readout says so
  guarded: bool,
  /// of what kind the readout's words of the GPU were when the state line was built last
  gpu_said: Option<std::mem::Discriminant<ghl::live::GpuState>>,
  /// what is kept of the window's view while the universe is in a visual's corner (`vis.middle`)
  cornered: Option<middle::Cornered>,
  /// the Rules window: the library's rules, and the one chosen as far as it is read
  pub rules: rules_window::RulesWindow,
  /// a reading to hand to the clipboard, once the chrome has built (`probe.copy`)
  pub copy: Option<String>,
  /// the session's thread stopped, and the message row has said so (`frame.engines-stopped`)
  pub stopped: Option<String>,
  /// the generation the run stopped at the universe's edge, once the message row has said so
  /// (`run.edge`)
  pub edge: Option<u64>,
}

/// Every action the program has: one for every row of the key table, and no other.
pub const ACTIONS: &[&str] = &[
  "run.play",
  "run.step",
  "run.tick",
  "run.set-tick",
  "run.step-n",
  "run.slower",
  "run.faster",
  "run.max",
  "run.stride",
  "run.rewind",
  "run.origin",
  "run.goto",
  "view.pan",
  "view.page",
  "view.zoom-in",
  "view.zoom-out",
  "view.fit",
  "view.one",
  "view.cursor",
  "view.follow",
  "view.goto",
  "view.keep",
  "view.recall",
  "view.scale",
  "view.frames",
  "keys.palette",
  "keys.help",
  "keys.hints",
  "keys.repeat",
  "keys.pointer",
  "own.layout",
  "own.arrange",
  "own.keys",
  "own.look",
  "own.dressing",
  "own.colours",
  "frame.next",
  "frame.prev",
  "frame.left",
  "full.toggle",
  "full.clean",
  "full.saver",
  "frame.quit",
  "file.open",
  "file.reload",
  "file.recent",
  "file.library",
  "file.rule",
  "file.soup",
  "rules.open",
  "file.new",
  "file.save",
  "overlay.bbox",
  "overlay.tiles",
  "overlay.events",
  "overlay.nodes",
  "overlay.gpu",
  "overlay.outcomes",
  "overlay.changed",
  "overlay.legend",
  "overlay.set",
  "overlay.none",
  "vis.find",
  "vis.mark",
  "vis.turn",
  "vis.pick",
  "vis.board",
  "vis.hold",
  "vis.paper",
  "vis.middle",
  "vis.none",
  "vis.lock-all",
  "vis.time",
  "vis.again",
  "vis.case",
  "vis.level-up",
  "vis.level-down",
  "light.hdr",
  "light.paper-up",
  "light.paper-down",
  "light.peak",
  "light.activity",
  "light.glow",
  "light.sparks",
  "light.card",
  "light.states",
  "light.limit",
  "light.flash",
  "probe.hud",
  "probe.frames",
  "probe.dial",
  "probe.race",
  "probe.engine",
  "probe.log",
  "probe.copy",
  "edit.draw",
  "edit.state",
  "edit.take",
  "edit.set",
  "edit.stroke",
  "edit.select",
  "edit.all",
  "edit.clear",
  "edit.copy",
  "edit.paste",
  "edit.turn-right",
  "edit.turn-left",
  "edit.mirror-x",
  "edit.mirror-y",
  "edit.undo",
  "edit.redo",
  "own.shot",
  "own.window",
  "own.find",
  "own.ok",
  "own.cancel",
  "own.reset",
  "panel.settings",
  "panel.min",
  "panel.max",
  "panel.undock",
  "panel.close",
  "panel.move",
  "panel.link",
  "panel.lock",
  "panel.goto",
];

/// The default preset's starting speed: 64 generations a second.
pub const START: Asked = Asked::PerSecond(6);
/// The slowest rung of the speeds a second (`run.slow`): a generation every 16 s. The library
/// paces slower still; below this a person steps by hand, and a window in which nothing moves
/// for longer reads as stopped.
pub const SLOWEST: i32 = -4;

fn universe(opened: &Opened, engines: &Config) -> Result<Universe, Refusal> {
  let no = |e| Refusal::Unreadable { file: patterns::file_name(&opened.path), why: refusal::told(e) };
  let mut u = Universe::new(opened.rule.clone(), engines.clone()).map_err(no)?;
  u.load(&opened.pattern, opened.at).map_err(no)?;
  Ok(u)
}

/// Whether the window opens the pattern at `path` as its start opens it (the file read, its rule
/// found, its universe made and the pattern loaded into it), or the refusal it would show
/// (`ghl-ui --opens`: research/tools/bench_ui.py schedules only what opens).
pub fn opens(path: &std::path::Path, rule_dirs: &[PathBuf], engines: &Config) -> Result<(), Refusal> {
  let opened = patterns::open(path, rule_dirs, &crate::work::Progress::default())?;
  universe(&opened, engines).map(|_| ())
}

impl App {
  /// The interface at its start: the pattern named, the universe of the last run, or the default preset (`begin`), at generation 0,
  /// paused. Nothing waits for the GPU: the hook attaches it on a thread of its own.
  pub fn new(cfg: AppConfig) -> App {
    App::begin(cfg).0
  }

  /// [`App::new`], and why what was to be opened was not, where it was not.
  pub fn begin(mut cfg: AppConfig) -> (App, Option<Refusal>) {
    let begun = cfg.dialog.then(|| cfg.settings.clone());
    let keymap = Keymap::with(&cfg.settings.keys).unwrap_or_default();
    // a board not yet laid out for a window (a first start, or one kept from before there was a board as
    // shipped) is laid out as shipped for this one, and one from an older board as shipped gains what
    // this one has; the rest of the settings are kept
    let laid = cfg.settings.board_as_shipped == 0;
    if cfg.settings.board_as_shipped < crate::board::SHIPPED {
      cfg.settings.board.bring_up(cfg.settings.board_as_shipped, cfg.size / look_page::chrome_size(cfg.size, cfg.settings.theme.size));
      cfg.settings.board_as_shipped = crate::board::SHIPPED;
    }
    // a board kept by an earlier release gains this one's panels
    cfg.settings.board.complete();
    let board_laid = laid.then(|| cfg.settings.board.clone());
    // the memo's limit as the settings have it (`run.memory`), else as the engines were given it
    cfg.engines.host_memory_limit = cfg.settings.engines.host_memory(cfg.engines.host_memory_limit);
    let visuals = visuals::Visuals::default();
    let begin::First { u, doc, other_rule, seen, asked, opening, refused } = begin::first(&cfg, &visuals.wake);
    let settings = cfg.settings;
    let menu_names: Vec<&str> = keymap.menus().iter().map(|m| m.0).collect();
    let layout = layout::layout(cfg.size, cfg.scale, &settings.board, &menu_names, settings.panels.overlap);
    let bb = u.bounding_box();
    let doc = Doc { size: bb.map_or((0, 0), |b| (b.w, b.h)), ..doc };
    let forms = scene::forms_words(&u.rule());
    let raised_cap = settings.engines.raised_cap();
    // (whether the driver can show more frames than the display has refreshes is known once the window is there)
    let cut = rate::Paced::by(settings.frames, cfg.frame_interval, false).every(cfg.frame_interval);
    let session = Arc::new(Session::new(
      u,
      SessionConfig { speed: asked.speed(), frame_interval: cut, raised_cap, blocks_on_device: cfg.blocks_on_device, ..Default::default() },
    ));
    let mut app = App {
      forms,
      printed: Arc::new(keymap.printed()),
      keymap,
      session,
      doc,
      view: ViewState::centred(0, 0, Scale::Px(1)),
      size: cfg.size,
      scale: cfg.scale,
      window: (cfg.size, cfg.scale),
      layout,
      asked,
      playing: false,
      long: None,
      focus: Focus::Universe,
      focus_here: Focus::Universe,
      palette: None,
      group: None,
      linking: false,
      moving: None,
      message: opening.as_ref().map(|o| Message::Work { what: format!("Reading {}", patterns::file_name(&o.of)), done: 0, total: 0 }),
      work_said: (None, f64::NEG_INFINITY),
      hints: None,
      controls: Vec::new(),
      mods: Mods::NONE,
      help: false,
      cursor: None,
      pointer: None,
      on_cells: false,
      pointed: None,
      pointed_at: f64::NEG_INFINITY,
      over: None,
      follow: None,
      last: None,
      settings,
      keeping: keeping::Keeping::of(cfg.keep),
      board_laid,
      meanwhile: None,
      stands_in: refused.is_some(),
      arranged_from: None,
      library: Library::default(),
      settings_window: None,
      dialog: None,
      installs: false,
      settings_folds: Default::default(),
      shipped: Settings::default(),
      drag: None,
      aim: None,
      windows: HashMap::new(),
      windows_max: Vec::new(),
      hovered: HashMap::new(),
      requests: Vec::new(),
      fullscreen: cfg.fullscreen,
      maximized: false,
      chrome_dirty: true,
      lights: Default::default(),
      light_due: None,
      person_at: f64::NEG_INFINITY,
      wired: Default::default(),
      per_row: 1,
      minis: Default::default(),
      folders_seen: Default::default(),
      leads_shown: (None, None),
      quit: false,
      bbox: Some((bb, cfg.now)),
      now: cfg.now,
      started: cfg.now,
      held: HashMap::new(),
      opening,
      scanning: None,
      heading: None,
      bbox_job: None,
      bbox_of: None,
      bbox_pace: run::BoxPace::NEW,
      nothing_said: None,
      under_cursor: None,
      under_asked: f64::NEG_INFINITY,
      selected: None,
      edit: Default::default(),
      question: None,
      saving: Default::default(),
      hooks: cfg.hooks,
      frame_interval: cfg.frame_interval,
      cut,
      presents: 0,
      reach: rate::Reach::default(),
      hand_at: f64::NEG_INFINITY,
      turns: None,
      rates_shown: None,
      unmeasured: None,
      full_since: None,
      minimized: false,
      frame_parts: 1,
      engines: cfg.engines,
      raised_cap,
      blocks_on_device: cfg.blocks_on_device,
      background: Vec::new(),
      background_now: 0.0,
      seed: cfg.seed,
      history: Vec::new(),
      holder: (EngineKind::Host, cfg.now),
      display: light::Display::default(),
      card: false,
      clean: false,
      key_shown: None,
      flash: light::FlashGuard::default(),
      stats: light::LightStats::default(),
      empty_since: None,
      sent: None,
      steps_since: None,
      gain: 0,
      saver: None,
      playlist_files: saver::Files::default(),
      epoch: 0,
      rewinds: 0,
      first_rate: None,
      last_rate: 0.0,
      holders: std::collections::VecDeque::new(),
      holders_at: 0.0,
      dial_seen: None,
      colours: None,
      played: 0.0,
      motion: true,
      moved: 0.0,
      dial_turned: 0.0,
      engines_gpu: None,
      changed_at: (0, cfg.now),
      blend_note: None,
      saver_shots: None,
      overlays: overlays::Overlays { built: cfg.own_overlays, ..Default::default() },
      probe: probe::Probe::default(),
      rows_were: Vec::new(),
      visuals,
      board_last: None,
      awaits: Vec::new(),
      down: Vec::new(),
      key_hit: None,
      said_long: Vec::new(),
      said_of: Vec::new(),
      marks: marks::Marks::default(),
      marks_drawn: Default::default(),
      stands: None,
      stands_as: None,
      built: None,
      guarded: false,
      gpu_said: None,
      cornered: None,
      rules: Default::default(),
      copy: None,
      stopped: None,
      edge: None,
    };
    if let Some(begun) = begun {
      app.dialog_begun(begun);
      if !app.sized() {
        app.relayout();
      }
      app.session_started();
      return (app, None);
    }
    app.overlays.list = app.settings.overlays_on.iter().copied().filter(|o| app.has_overlay(o.ov)).collect();
    app.saving.other_rule = other_rule && app.opening.is_none();
    if app.opening.is_none() {
      if let Some(p) = app.doc.path.clone() {
        app.settings.here.opened(p, app.doc.rule.name().to_string());
      }
      app.locks_opened();
    }
    // (a visual kept in the middle has the universe in its corner from the start; and a chrome that is not of its own size has other points)
    if !app.sized() {
      app.relayout();
    }
    if cfg.clean {
      app.set_clean(true);
    }
    app.see(if app.opening.is_some() { Seen::Whole } else { seen }, bb);
    app.session_started();
    app.scan_library();
    if let Some(r) = refused.clone() {
      app.refuse(r);
    }
    app.say_unread();
    app.say_gave_way();
    if cfg.play && app.opening.is_none() {
      app.act("run.play", Arg::None);
    }
    (app, refused)
  }

  /// A new session: the view and the speed given, the hook run; a rule of more than two states
  /// gets its colours, so that zoomed out a block is the mean of its cells' colours; the blend as
  /// set.
  fn session_started(&mut self) {
    // Film's strip is of this session's run: begun at its origin before its overlay is asked for
    // (the thread of the session before keeps its own)
    self.visuals.film_state = Arc::new(Mutex::new(vis_film::FilmState::begun(self.session.status().origin)));
    self.visuals.film = Default::default();
    self.send_view();
    self.session.set_speed(self.asked.speed());
    self.session.set_palette((self.doc.rule.states() > 2).then(|| self.linear_palette()));
    self.session.set_blend(self.settings.scale.blend);
    self.ask_overlays();
    if let Some(ms) = self.settings.probe.race_pause_ms {
      self.session.set_race_pause(Some(Duration::from_micros((ms * 1e3).round() as u64)));
    }
    if let Some(h) = self.hooks.session.clone() {
      h(&self.session);
    }
    self.holder = (self.session.status().holder, self.now);
    self.history.clear();
  }

  /// Replace the universe with `u`, of the pattern `doc`: the old session closes (its thread
  /// joins), the new one starts paused.
  fn replace(&mut self, u: Universe, doc: Doc) {
    // (what the frames cost was being measured on the one before)
    self.stop_measuring();
    (self.unmeasured, self.full_since, self.reach) = (None, None, rate::Reach::default());
    self.forms = scene::forms_words(&u.rule());
    // (the cap as it is set now: a session reads it once, when it is made)
    self.raised_cap = self.settings.engines.raised_cap();
    self.cut = self.cut_every();
    let session = Arc::new(Session::new(
      u,
      SessionConfig {
        speed: self.asked.speed(),
        frame_interval: self.cut,
        raised_cap: self.raised_cap,
        blocks_on_device: self.blocks_on_device,
        ..Default::default()
      },
    ));
    let old = std::mem::replace(&mut self.session, session);
    drop(old);
    // what was still asked of the old one is no answer about the new: its cells' box, the readings
    // under the cursor, or that it had stopped
    (self.bbox_job, self.bbox_of, self.under_cursor) = (None, None, None);
    self.bbox_pace = run::BoxPace::NEW;
    (self.probe.job, self.probe.asked, self.probe.tile, self.probe.node, self.probe.node_held_by) = (None, None, None, None, None);
    (self.probe.engines_job, self.probe.quadtree_cost) = (None, None);
    // the visuals held still were of the old universe
    self.visuals.still = None;
    // (a gate picked is a rule's: another rule has another network, and so may one read again under its name)
    let of = |r: &Rule| (r.name().to_string(), r.network().map(|n| n.gates().len()));
    if of(&self.doc.rule) != of(&doc.rule) {
      self.marks.picks.gate = None;
    }
    // the word and the tile followed were of the old pattern: others are picked in the new one
    *self.visuals.lively.lock().expect("lock poisoned") = Default::default();
    *self.visuals.tile_follow.lock().expect("lock poisoned") = Default::default();
    self.visuals.cells = Default::default();
    // (what the renderer measured was the old one's)
    (self.stats, self.empty_since) = (Default::default(), None);
    // the memo and its steps were the old universe's
    self.marks.picks.node = None;
    self.visuals.forget_memo();
    self.edit.anew(doc.rule.states(), steps::Steps::default());
    self.name_no_more();
    self.doc = doc;
    self.locks_opened();
    self.playing = false;
    self.long = None;
    self.follow = None;
    self.stopped = None;
    self.edge = None;
    self.started = self.now;
    self.epoch += 1;
    self.rewinds = 0;
    self.first_rate = None;
    self.last_rate = 0.0;
    self.holders.clear();
    // (the engines of another universe: read again; every engine races in it)
    self.probe.engines = None;
    self.engines_gpu = None;
    (self.played, self.moved, self.holders_at) = (0.0, 0.0, 0.0);
    self.probe.minute.clear();
    self.rows_were.clear();
    self.said_of.clear();
    self.gain = 0;
    self.stands_in = false;
    self.session_started();
    self.chrome_dirty = true;
    self.keep_soon();
  }

  pub fn menu_names(&self) -> Vec<&str> {
    self.keymap.menus().iter().map(|m| m.0).collect()
  }

  /// The session's thread stopped: said once, in the message row, and every command that would
  /// wait for it refused from here (`App::act`); the last frame stays on screen. Found by the
  /// status at a tick, or by a call that waited for an answer and got none.
  pub(crate) fn session_stopped(&mut self, why: &str) {
    if self.stopped.is_some() {
      return;
    }
    self.stopped = Some(why.to_string());
    self.playing = false;
    self.long = None;
    self.follow = None;
    // (nothing that is in hand can be set down any more)
    self.edit.gone();
    // (the screensaver reads the universe as it goes from one entry to the next)
    self.saver_lost();
    self.refuse(Refusal::Stopped { asked: "The engines stopped".into(), why: why.to_string() });
  }

  /// The view as the session takes it, sent.
  pub fn send_view(&mut self) {
    let v = self.placed().view;
    if self.sent.replace(v) != Some(v) {
      // (what the renderer saw in the window was of the view before)
      self.empty_since = None;
    }
    self.session.set_view(v);
  }

  /// Whether an action can run now, and if not why (the menus and the palette dim it with the
  /// reason in its row).
  pub fn can(&self, action: &str) -> Result<(), String> {
    match action {
      "run.tick" if self.doc.tick.is_none() => Err("the pattern has no tick".into()),
      a if a.starts_with("edit.") => self.can_edit(a),
      "file.save" if self.saver.is_some() => Err("the screensaver has the universe".into()),
      "file.save" if self.saving.writes() => Err("a file is being written".into()),
      "file.save" if self.opening.is_some() => Err("another pattern is being read, and takes this one's place".into()),
      "file.reload" if self.doc.path.is_none() => Err("the pattern came from no file".into()),
      "panel.settings" | "panel.min" | "panel.max" | "panel.undock" | "panel.close" | "panel.move" | "panel.link" | "panel.lock" | "panel.goto"
        if !matches!(self.focus, Focus::Panel(_)) =>
      {
        Err("the focus is on the universe".into())
      }
      "vis.middle" => self.can_middle(),
      "vis.paper" => self.visual_meant().map(|_| ()),
      "vis.mark" | "vis.turn" | "vis.pick" if self.visual_focused().is_none() => Err("no visual has the focus".into()),
      "view.recall" if self.kept_count() == 0 => Err("no view is kept for this pattern".into()),
      "own.reset" if !self.on_a_changed_setting() => Err("the focus is on no changed setting".into()),
      "light.hdr" if !self.display.hdr => Err("the display is not in HDR".into()),
      "light.paper-up" | "light.paper-down" | "light.peak" if !self.levels().hdr => Err("HDR output is off".into()),
      // (strides that fill a frame's time, as these runs' are, are never looked at for a race asked for: `eng-race-asked`)
      "probe.race" if self.long.is_some() => Err("on the way to a generation the engines are tried one at a time".into()),
      "probe.race" if self.asked == Asked::Max => Err("at full speed the engines are tried one at a time".into()),
      _ => Ok(()),
    }
  }

  fn kept_count(&self) -> usize {
    self.doc.path.as_ref().and_then(|p| self.settings.notes(&p.display().to_string())).map_or(0, |n| n.kept.len())
  }

  /// Say a refusal: nothing changed.
  pub fn refuse(&mut self, r: Refusal) {
    self.message = Some(Message::Refusal(r));
    self.chrome_dirty = true;
  }

  /// Apply a command.
  pub fn apply(&mut self, cmd: Command) {
    if cmd.by_a_person() {
      self.person_at = self.now;
      self.keep_soon();
    }
    if self.question.is_some() && !cmd.while_asked() || self.dialog.is_some() && !cmd.of_the_dialog() {
      return;
    }
    match cmd {
      Command::Key(p) => self.key(p),
      Command::Typed(p, t) => {
        // (its letters are for the field there was as it went down, not for one it opens)
        let field = self.question.is_none() && self.hints.is_none() && self.place() == crate::keys::Place::Text;
        if let Some(p) = p {
          // (a key of the keyboard, which comes up again: one asked for by a press on the keys panel, or its letters, does not)
          self.note_down(p.key, true);
          self.key(p);
        }
        if let Some(t) = t.filter(|_| field) {
          self.text(&t);
        }
      }
      Command::KeyUp(k) => {
        self.note_down(k, false);
        if let Some(d) = Dir::of(k) {
          self.held.remove(&d);
        }
        self.let_go(k == Key::Enter, false);
      }
      // (the window lost the keyboard, and with it the hand: a panel in it stays where it is)
      Command::KeysUp => {
        self.hand_lets_go();
        self.pen_up();
        self.held.clear();
        self.chrome_dirty |= !self.down.is_empty();
        self.down.clear();
        if self.drag.is_some() {
          self.panel_cmd(PanelCmd::End);
        }
      }
      Command::Text(t) => self.text(&t),
      Command::Mods(m) => {
        // (what else is held matters while the keys panel is shown: it has the keys that go with that)
        self.chrome_dirty |= self.mods.alt != m.alt || (self.help || m.alt) && self.mods != m;
        // (Alt let go of sends it away, however it came up)
        self.help &= !self.mods.alt || m.alt;
        self.mods = m;
        self.let_go(false, !m.shift);
      }
      Command::KeysHere => self.keys_here(),
      Command::Act(a, arg) => {
        let repeatable = !matches!(a.as_str(), "keys.repeat" | "keys.palette" | "keys.help" | "keys.hints");
        let ok = self.act(&a, arg);
        if ok && repeatable {
          self.last = Some(Command::Act(a, arg));
        }
      }
      Command::Value(a, v) => {
        if self.with_value(&a, &v) {
          self.last = Some(Command::Value(a, v));
        }
      }
      Command::Pointer(p) => self.pointer_cmd(p),
      Command::Panel(p) => self.panel_cmd(p),
      Command::Drawer(d) => self.drawer_cmd(d),
      Command::Rules(c) => self.rules_cmd(c),
      Command::PaletteRow(i) => {
        if let Some(p) = &mut self.palette {
          p.selected = i;
        }
        self.palette_enter(true);
      }
      Command::Control(i) => {
        if let Some(c) = self.controls.get(i).cloned() {
          self.hints = None;
          self.chrome_dirty = true;
          self.apply(c.command);
        }
      }
      Command::PaletteAlong(by) => {
        let n = self.palette_rows().len();
        if let Some(p) = &mut self.palette {
          p.selected = p.selected.saturating_add_signed(by).min(n.saturating_sub(1));
          self.chrome_dirty = true;
        }
      }
      Command::PaletteOff => {
        self.palette = None;
        self.chrome_dirty = true;
      }
      Command::Caret(at) => {
        if let Some(e) = self.typed_into() {
          at.to(e);
          self.chrome_dirty = true;
        }
      }
      Command::Setting(s) => self.setting(s),
      Command::Resize(size, scale) => self.resize(size, scale),
      Command::Drop(path) => self.open_path(path),
      Command::Dialog(Some(path)) => self.open_path(path),
      Command::Dialog(None) => {}
      Command::SaveTo(path) => self.dialog_saves(path),
      Command::Installed(done) => self.installed(done),
      Command::Folder(of, Some(at)) => self.folder_chosen(of, at),
      Command::Folder(_, None) => {}
      Command::Answer(i) => self.answer(i),
      Command::DeviceLost(why) => self.device_lost(&why),
      Command::Motion(on) => {
        self.chrome_dirty |= on != self.motion;
        self.motion = on;
        if !on {
          self.lights.clear();
        }
      }
      Command::Interval(i) => {
        self.frame_interval = i;
        self.pace_session();
      }
      Command::Maximized(m) => {
        self.chrome_dirty |= self.maximized != m;
        self.maximized = m;
      }
      Command::Minimized(m) => {
        if self.minimized != m {
          self.minimized = m;
          self.pace_session();
        }
      }
      Command::Menu(name) => {
        let first: Vec<String> = self.keymap.rows.iter().filter(|r| r.menu() == name).map(|r| r.action.clone()).collect();
        self.palette = Some(Palette { first, ..Palette::commands() });
        self.chrome_dirty = true;
      }
      Command::Circuit(c) => self.circuit(c),
      Command::Ask(a) => self.ask_speed(a),
      Command::Window(Request::Quit) => {
        self.leave();
      }
      Command::Window(r) => self.requests.push(r),
      Command::Display(d) => {
        if d != self.display {
          self.display = d;
          self.chrome_dirty = true;
        }
      }
      Command::Stats(s) => self.light_stats(s),
      Command::Presented(p) => self.presented(p),
      Command::Kernels(k) => {
        if k != self.probe.kernels {
          self.probe.kernels = k;
        }
      }
      Command::Overlay(ov) => {
        self.toggle_overlay(ov);
      }
      Command::Paste(t) => {
        if !self.clipboard(&t) {
          self.paste(&t);
        }
      }
      Command::Copied => {
        if let Some(t) = self.copy.take() {
          let first = t.lines().next().unwrap_or_default().to_string();
          self.message = Some(Message::Note(About::Copied, format!("Copied: {first}{}", if t.lines().count() > 1 { " …" } else { "" })));
          self.chrome_dirty = true;
        }
      }
      Command::OverlayDrawn(v) => {
        for (ov, ms) in v {
          self.overlays.cost_mut(ov).add_frames(ms);
        }
      }
      Command::VisDrawn(v) => {
        for (id, ms) in v {
          self.visuals.drawn.insert(id, ms);
          self.visuals.draw_costs.entry(id).or_default().add(ms);
        }
      }
    }
    // the drawer's filter is typed into while the drawer has the focus: a click on another panel or
    // on a cell, or a key that goes to another, ends it; and so does the clean view, where the drawer
    // is not seen
    if self.library.typing && (self.put_away(PanelId::Drawer) || self.focus != Focus::Panel(PanelId::Drawer)) {
      self.library.typing = false;
      self.chrome_dirty = true;
    }
  }

  /// An action with what its key gave it. `false` where it was refused.
  pub fn act(&mut self, action: &str, arg: Arg) -> bool {
    // with the session's thread stopped, nothing that runs the universe or waits for it: such a
    // command would wait for a thread that is gone
    if let Some(why) = &self.stopped {
      let waits = action.starts_with("run.") || action.starts_with("edit.") || matches!(action, "view.fit" | "full.saver" | "probe.engine" | "probe.race" | "file.save");
      if waits {
        let label = self.keymap.row(action).map_or(action.to_string(), |r| r.label.trim_end_matches('…').to_string());
        self.refuse(Refusal::Stopped { asked: format!("Not run: {label}"), why: why.clone() });
        return false;
      }
    }
    if !matches!(action, "keys.help" | "keys.hints" | "keys.palette") {
      // a refusal stays until the next command replaces it; a note goes at once
      if matches!(self.message, Some(Message::Note(..))) {
        self.message = None;
      }
    }
    self.chrome_dirty = true;
    // (a stroke is one step while the view, the pace and the pencil itself are all that is touched; anything else ends it)
    let draws_on = action.starts_with("view.") || action.starts_with("edit.") || matches!(action, "run.play" | "run.step" | "run.tick" | "run.slower" | "run.faster" | "run.max");
    if !draws_on {
      self.land_turn();
      self.pen_up();
    }
    if action.starts_with("run.") || action.starts_with("file.") || matches!(action, "probe.race" | "full.saver") {
      let played = self.playing;
      self.stop_measuring();
      // (Pause, over a universe that a measurement played: with the end of that it stands)
      if action == "run.play" && played && !self.playing {
        return true;
      }
    }
    if action == "run.rewind" {
      // (from there it can run)
      self.unmeasured = None;
    }
    match action {
      a if a.starts_with("run.") => self.run_action(a, arg),
      a if a.starts_with("view.") => self.view_action(a, arg),
      a if a.starts_with("file.") => self.file_action(a),
      a if a.starts_with("edit.") => self.edit_action(a, arg),
      "rules.open" => self.open_rules(),
      a if a.starts_with("panel.") => self.panel_action(a, arg),
      a if a.starts_with("light.") => self.light_action(a),
      a if a.starts_with("overlay.") => self.overlay_action(a, arg),
      a if a.starts_with("probe.") => self.probe_action(a),
      "keys.palette" => {
        self.palette = Some(Palette::commands());
        true
      }
      "keys.help" => {
        self.help = !self.help;
        true
      }
      "keys.hints" => {
        self.hints = if self.hints.is_some() { None } else { Some(String::new()) };
        true
      }
      "keys.repeat" => match self.last.clone() {
        Some(c) => {
          self.apply(c);
          true
        }
        None => false,
      },
      "keys.pointer" => {
        self.settings.pointer_off = !self.settings.pointer_off;
        self.message = Some(Message::Note(About::Pointer, if self.settings.pointer_off {
          "The pointer is switched off: everything is reached by keys, and the tips follow the focus.".into()
        } else {
          "The pointer is switched on again.".into()
        }));
        true
      }
      "frame.next" | "frame.prev" => {
        self.cycle_focus(action == "frame.next");
        true
      }
      "frame.left" => {
        self.toggle_drawer();
        true
      }
      "frame.quit" => {
        self.leave();
        true
      }
      "full.toggle" => {
        self.fullscreen = !self.fullscreen;
        self.requests.push(Request::Fullscreen(self.fullscreen));
        true
      }
      "full.clean" => {
        if self.saver.is_some() {
          self.stop_saver();
        } else {
          self.set_clean(!self.clean);
        }
        true
      }
      "full.saver" => {
        if self.saver.is_some() {
          self.stop_saver();
        } else {
          self.once_saved(save::Next::Saver);
        }
        true
      }
      "own.shot" => {
        self.requests.push(Request::Shot(self.shot_path()));
        true
      }
      "own.window" => {
        // (open already: it comes forward at the page it shows, with what was looked for)
        match self.focus {
          _ if self.settings_window.is_some() => self.settings_forward(),
          Focus::Panel(p) if !p.is_window() => self.open_settings(pages::Section::of_panel(p)),
          Focus::Panel(_) => self.open_settings(pages::Section::Panels),
          Focus::Universe => self.open_settings(pages::Section::Light),
        }
        true
      }
      "own.ok" | "own.cancel" => {
        let open = self.settings_window.is_some();
        self.setting(SettingCmd::Close(action == "own.ok"));
        open
      }
      "own.find" => {
        // (nothing is typed into a field that nobody sees: where the window is there, it comes forward)
        if self.settings_window.is_none() {
          self.open_settings(pages::Section::Light);
        } else {
          self.settings_forward();
        }
        self.setting(SettingCmd::Find(None));
        true
      }
      "own.reset" => self.on_a_changed_setting() && self.setting_as_shipped(),
      // (each page of the settings that a person looks for by what it does)
      "own.keys" => self.settings_open_at(Spot::Page(pages::Section::Keys)),
      "own.look" => self.settings_open_at(Spot::Group(pages::Section::Look, look_page::CHROME)),
      "own.dressing" => self.settings_open_at(Spot::Group(pages::Section::Look, look_page::DRESSING)),
      "own.colours" => self.settings_open_at(Spot::Page(pages::Section::Colours)),
      "own.layout" => {
        self.ask(action, palette::Ask::Arrangement);
        true
      }
      "own.arrange" => {
        self.ask(action, palette::Ask::Arranged);
        true
      }
      "vis.time" => self.time_lengths(),
      "vis.level-up" => self.level_by(1),
      "vis.level-down" => self.level_by(-1),
      "vis.again" => self.time_as_benchmark(),
      "vis.case" => {
        self.ask("vis.case", palette::Ask::Case);
        true
      }
      "vis.find" => {
        self.ask("vis.find", palette::Ask::Visual);
        true
      }
      "vis.board" => match arg {
        Arg::Digit(d) => self.show_board(d),
        // (from the menu or the palette, no digit named: the boards, each with its digit)
        _ => {
          self.open_settings(pages::Section::Visuals);
          true
        }
      },
      "vis.none" => self.close_visuals(),
      "vis.lock-all" => self.lock_all(),
      "vis.hold" => self.hold_visuals(),
      "vis.middle" => self.middle_action(),
      "vis.paper" => self.paper_action(),
      "vis.mark" | "vis.turn" => match (self.visual_focused(), arg) {
        (Some(v), Arg::Dir(d)) => {
          self.mark_next(v, d, action == "vis.turn");
          true
        }
        // (from the menu or the palette, no way named: on)
        (Some(v), _) => {
          self.mark_next(v, Dir::Right, action == "vis.turn");
          true
        }
        _ => false,
      },
      "vis.pick" => self.pick_read(),
      _ => false,
    }
  }

  /// A command given its value from the palette. `false` where the value was refused.
  pub fn with_value(&mut self, action: &str, text: &str) -> bool {
    self.chrome_dirty = true;
    self.land_turn();
    self.pen_up();
    if action.starts_with("run.") || action.starts_with("file.") || action == "probe.engine" {
      self.stop_measuring();
    }
    let label = self.keymap.row(action).map_or(action.to_string(), |r| r.label.trim_end_matches('…').to_string());
    let bad = |why: String| Refusal::Value { asked: format!("{label}, {}", text.trim()), why };
    match action {
      // (its row of the finder: an action, with no panel of its own)
      "vis.find" if text.trim() == vis_results::AGAIN => self.time_as_benchmark(),
      "vis.case" => match text.trim().parse::<usize>().ok().filter(|&k| crate::results::case(k).is_some()) {
        Some(k) => self.find_case(k),
        None => {
          self.refuse(bad("no case of the paper's logs has that name".into()));
          false
        }
      },
      "vis.find" => match crate::vis::VisId::of_item(text.trim()) {
        Some(v) => self.toggle_visual(v),
        None => {
          self.refuse(bad("there is no visual of that name".into()));
          false
        }
      },
      "own.layout" => self.keep_arrangement(text),
      "own.arrange" => match self.arrangement_named(text.trim()) {
        Some(k) => self.arrange(&k),
        None => {
          self.refuse(bad("no arrangement is kept under that name".into()));
          false
        }
      },
      "probe.engine" => match self.hold_value(text) {
        Ok(()) => true,
        Err(why) => {
          self.refuse(bad(why));
          false
        }
      },
      "run.step-n" => match values::count(text, self.doc.tick) {
        Ok(n) => self.step_n(n),
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "run.goto" => match values::count(text, self.doc.tick) {
        Ok(g) => self.run_to(g),
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "run.stride" => match values::power_of_two(text) {
        Ok(k) => {
          self.asked = Asked::Stride(k);
          self.session.set_speed(self.asked.speed());
          true
        }
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "run.set-tick" => match values::count(text, None) {
        Ok(0) => {
          self.refuse(bad("a tick of no generations".into()));
          false
        }
        Ok(t) => {
          self.doc.tick = Some(t);
          if let Some(p) = &self.doc.path {
            self.settings.notes_mut(&p.display().to_string()).tick = Some(t);
          }
          true
        }
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "view.goto" => match values::cell(text) {
        Ok((x, y)) => {
          self.goto_cell(x, y);
          true
        }
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "file.open" => {
        let p = crate::files::expand(text);
        self.open_path(p);
        true
      }
      "file.rule" => self.change_rule(text),
      "file.new" => self.new_universe(text),
      "file.save" => self.save_as(text),
      "edit.state" => match self.state_by(text) {
        Some(s) => {
          self.state_in_hand(s);
          true
        }
        None => {
          let why = format!("{} has no state of that number or name", self.doc.rule.name());
          self.refuse(Refusal::NotDone { tag: "Not taken", what: text.trim().to_string(), why, next: format!("Its states are 0 to {}", self.doc.rule.states().min(256) - 1) });
          false
        }
      },
      "file.soup" => match values::soup(text) {
        Ok((size, rule, seed)) => self.make_soup(size, rule.as_deref(), seed),
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "file.recent" => {
        let Ok(i) = text.trim().parse::<usize>() else {
          self.refuse(bad("no recent pattern has these letters".into()));
          return false;
        };
        self.open_recent(i);
        true
      }
      "view.scale" => match values::scale(text) {
        Ok(q) => {
          let s = if q < 0 { Scale::Px((-q) as u32) } else { Scale::of_fine(q) };
          let (w, h) = self.viewport_px();
          self.view.zoom_to(s, w, h, w / 2.0, h / 2.0);
          self.moved_by_hand();
          true
        }
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      "view.frames" => match self.rate_value(text) {
        Ok(()) => true,
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      a if a.starts_with("light.") => match self.light_value(a, text) {
        Ok(()) => true,
        Err(w) => {
          self.refuse(bad(w));
          false
        }
      },
      _ => false,
    }
  }

  /// The window's size changed: the cell at the viewport's centre stays there, at the same scale.
  pub fn resize(&mut self, size: Vec2, scale: f32) {
    self.window = (vec2(size.x.max(1.0), size.y.max(1.0)), scale);
    if self.sized() {
      // (by a person's hand on its border, it may be: it is drawn at every refresh meanwhile)
      self.moved_by_hand();
    }
  }

  /// The window in the points the chrome is laid out in, as large as that is drawn ([`App::magnified`]): whether they are others.
  pub(super) fn sized(&mut self) -> bool {
    let ((size, scale), k) = (self.window, self.magnified());
    let (size, scale) = (size / k, scale * k);
    if size == self.size && scale == self.scale {
      return false;
    }
    (self.size, self.scale) = (size, scale);
    self.relayout();
    self.show_resized();
    true
  }

  /// Done every frame: held arrows, following, work in flight, the hover's time.
  pub fn tick(&mut self, now: f64) {
    let dt = (now - self.now).max(0.0);
    self.now = now;
    self.held_arrows(now);
    // (a hand on the view, or off it again: the session's frames come at another pace)
    self.pace_session();
    self.point(now);
    self.poll_open();
    self.poll_edit();
    self.poll_start();
    self.poll_save();
    self.poll_library();
    self.poll_rules();
    self.poll_settings();
    self.poll_minis();
    self.poll_folders();
    self.poll_playlist();
    self.poll_keeping();
    self.poll_bbox(now);
    self.poll_probe(now);
    self.poll_stats(now);
    self.poll_log(now);
    self.poll_quadtree_cost();
    self.poll_engines();
    self.long_progress();
    if self.follow.is_some() {
      self.follow_step();
    }
    let st = self.session.status();
    if let Some(why) = &st.stopped {
      self.session_stopped(why);
    }
    self.steps_since = (st.pending_steps > 0).then(|| self.steps_since.unwrap_or(now));
    self.near_the_end(&st);
    self.at_the_edge(&st);
    self.reach_out();
    self.poll_rates();
    let times = self.visuals.again.as_ref().is_some_and(|a| !a.over()) || self.visuals.lengths.as_ref().is_some_and(|l| !l.over());
    self.note_standing(&st, times);
    self.note_minute(&st, now);
    // (a reading that came or went, or is another length, has the rows laid out anew: their figures alone do not)
    let rows = self.rows(&st);
    if rows != self.rows_were {
      self.rows_were = rows;
      self.chrome_dirty = true;
    }
    self.note_background(&st, now);
    // the guard against flashing lets go by itself, two seconds after the last flash
    let guarded = self.settings.light.flash_guard && self.flash.engaged(now);
    if guarded != self.guarded {
      self.guarded = guarded;
      self.chrome_dirty = true;
    }
    let said = self.gpu_said(&st);
    if said != self.gpu_said {
      self.gpu_said = said;
      self.chrome_dirty = true;
    }
    // Selection's leads follow the view and the rectangle, with no input to build the chrome anew
    let leads = (self.sel_lead(), self.word_lead());
    if leads != self.leads_shown {
      self.leads_shown = leads;
      self.chrome_dirty = true;
    }
    self.note_empties();
    self.note_nothing();
    if st.holder != self.holder.0 {
      self.holder = (st.holder, now);
    }
    // the dial: the last rate had, and what held the state, each second
    if st.running && st.rate > 0.0 {
      self.last_rate = st.rate;
    }
    if rest::Stir::runs(&st).is_some() {
      self.played += dt;
      self.moved += if self.motion { dt } else { 0.0 };
    }
    if self.played - self.holders_at >= 1.0 {
      self.holders_at = self.played;
      self.holders.push_back(st.holder);
      if self.holders.len() > scene::HELD_KEPT {
        self.holders.pop_front();
      }
    }
    self.light_leaves(&st, now);
    // the dial's ring turns at the speed of the rate had (still while paused)
    self.dial_turned = (self.dial_turned + dt * scene::dial_turn_speed(if st.running && self.motion { st.rate } else { 0.0 })).rem_euclid(360.0);
    // the dial's circuit and the Engines panel's rows say which engines the rule or the machine
    // leaves out: read once a pattern is open, and again when the GPU's kernels are ready or fail
    let shown = |id: PanelId| self.layout.there().iter().any(|b| b.id == id && b.seen());
    let (dial, engines) = (shown(PanelId::Dial), shown(PanelId::Engines));
    if (dial || engines) && self.engines_gpu.as_ref() != Some(&st.gpu) && self.probe.engines_job.is_none() {
      self.engines_gpu = Some(st.gpu.clone());
      let s = self.session.clone();
      self.probe.engines_job = Some(crate::work::Job::spawn(&self.visuals.wake, "the engines a run can be held on", move |_| s.engines()));
    }
    if dial {
      // what of it stands is the chrome's (its engine's name, the room of its figures, the
      // circuit): drawn again when it changes
      let d = self.dial_scene();
      if self.dial_seen.as_ref() != Some(&d) {
        self.dial_seen = Some(d);
        self.chrome_dirty = true;
      }
    }
    let frame = self.session.frame();
    let g = frame.generation;
    if g != self.changed_at.0 {
      self.changed_at = (g, now);
    }
    // (what the engine says of an overlay may take the legend another line: its place there is laid out again then, and keeps the lines it has had
    // while the same overlays are on, for the words go up and down in length)
    let mut long = if self.settings.overlays.legend && shown(PanelId::Console) { self.legend_long(&frame) } else { Vec::new() };
    let on: Vec<overlays::Ov> = self.overlays.list.iter().map(|o| o.ov).collect();
    if on == self.said_of {
      long.iter_mut().zip(&self.said_long).for_each(|(now, was)| *now = (*now).max(*was));
    }
    self.said_of = on;
    if long != self.said_long {
      self.said_long = long;
      self.chrome_dirty = true;
    }
    self.note_awaits();
    // the visuals: which fetch, what they read, and what came with the frame
    self.feed_visuals();
    self.take_visuals(&frame);
    self.session_visuals(&frame);
    self.results_visuals();
    self.print_visuals();
    self.still_filled();
    self.follow_rows();
    self.epochs_seen(&frame);
    self.read_marks();
    self.place_word_row();
    // what each overlay's layer took on the session's thread, with the frame it came with
    if frame.seq != self.overlays.costed {
      self.overlays.costed = frame.seq;
      for l in &frame.layers {
        if let Some(o) = self.overlays.list.iter().find(|o| o.ov.layer_name() == l.name) {
          let ov = o.ov;
          self.overlays.cost_mut(ov).add_session(l.took.as_secs_f64() * 1e3);
        }
      }
    }
    // with the blend on, the state line says when a frame has none, and why
    let note = match &frame.blend {
      Some(Err(ghl::blend::NoBlend::Leapt)) => Some("no blend: the recursion or the GPU leapt over the generations"),
      Some(Err(ghl::blend::NoBlend::Long)) => Some("no blend: more than 64 generations a frame"),
      Some(Err(ghl::blend::NoBlend::Zoomed)) => Some("no blend: zoomed out"),
      _ => None,
    };
    if note != self.blend_note {
      self.blend_note = note;
      self.chrome_dirty = true;
    }
    if self.saver.is_some() {
      self.saver_tick(dt);
      if self.saver_name().is_some() {
        self.chrome_dirty = true;
      }
    }
    if let Some((_, t)) = &self.key_shown {
      if now - t >= saver::KEY_SHOWN {
        self.key_shown = None;
      }
      self.chrome_dirty = true;
    }
    if st.running && self.history.last().is_none_or(|h| now - h.0 >= 0.1) {
      self.history.push((now, st.generation, st.rate, st.holder));
      if self.history.len() > 600 {
        self.history.remove(0);
      }
    }
    // the panels' buttons go 0.3 s after the pointer left
    let before = self.hovered.len();
    self.hovered.retain(|_, t| now - *t < 0.3 || *t == f64::INFINITY);
    if self.hovered.len() != before {
      self.chrome_dirty = true;
    }
    let _ = dt;
  }

  /// How many draws the renderer takes to send one frame: a zoomed-out frame of a block a pixel
  /// is too large to send in one (`compose::gpu::PART`). The session is asked for frames that
  /// much less often, so that it does not cut frames no one sees, at the cost of its strides.
  pub fn set_frame_parts(&mut self, n: u32) {
    let n = n.clamp(1, 64);
    if n != self.frame_parts {
      self.frame_parts = n;
      self.pace_session();
    }
  }

  /// The session's newest frame and status, together.
  pub fn frame(&self) -> (Arc<Frame>, Status) {
    let f = self.session.frame();
    (f, self.session.status())
  }

  /// Where `own.shot` saves: the pictures folder, the file named by pattern and generation.
  pub fn shot_path(&self) -> PathBuf {
    let stem = self.doc.name.split('.').next().unwrap_or("universe").to_string();
    crate::files::shots_folder().join(format!("{stem} at {}.png", self.session.frame().generation))
  }

  fn device_lost(&mut self, why: &str) {
    let st = self.session.status();
    self.message =
      Some(Message::Note(About::Graphics, format!("The graphics device was lost ({why}) and made again; the run goes on from generation {}, the last the host had.", values::group(st.generation))));
    if let Some(h) = self.hooks.session.clone() {
      h(&self.session);
    }
    self.chrome_dirty = true;
  }

  /// The end asked for: once no edit is lost by it.
  pub fn leave(&mut self) {
    self.once_saved(save::Next::Quit);
  }

  /// Leave: the settings to be written; the session closes with the app.
  pub fn close(self) -> Settings {
    self.settings
  }
}

/// The point at the middle of a rectangle, for tests and the platform.
pub fn mid(r: egui::Rect) -> Pos2 {
  pos2((r.min.x + r.max.x) / 2.0, (r.min.y + r.max.y) / 2.0)
}
