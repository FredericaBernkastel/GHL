//! A person's settings: one file, with its version, kept apart from any pattern's file (ui/spec.html,
//! Patterns, and what is remembered about them). What a person adds to a pattern (its tick, its
//! kept views) is kept here under the pattern's path; nothing is ever written into a pattern.

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::layout::Board;

pub const VERSION: u32 = 1;
/// The recent list's length.
pub const RECENT: usize = 20;

/// A view kept under a digit: its centre, its scale and its cursor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
  pub cx: i64,
  pub cy: i64,
  pub fx: f64,
  pub fy: f64,
  /// the scale: positive, pixels a cell; negative, -k for 2^k cells a pixel
  pub scale: i32,
  pub cursor: Option<(i64, i64)>,
}

/// What a person has added to one pattern.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Notes {
  pub tick: Option<u64>,
  pub kept: BTreeMap<u8, Kept>,
}

/// A pattern opened, for the recent list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
  pub path: PathBuf,
  pub rule: String,
}

/// The readout's settings (its section of the settings window).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReadoutSettings {
  /// the tick count beside the generation, where the pattern has a tick
  pub ticks: bool,
  /// the population in the pattern's line
  pub population: bool,
}

impl Default for ReadoutSettings {
  fn default() -> Self {
    ReadoutSettings { ticks: true, population: true }
  }
}

/// The dial's settings (the settings' Panels › Dial).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DialSettings {
  /// the needle lit by the glow's light, where the display has the light
  pub needle_glows: bool,
}

impl Default for DialSettings {
  fn default() -> Self {
    DialSettings { needle_glows: true }
  }
}

/// The drawer's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawerSettings {
  /// each file's rule at the right
  pub rules: bool,
  /// the folders of patterns, in order
  pub folders: Vec<PathBuf>,
}

/// Light (ui/spec.html, Light): how the frame is lit on the display. A level in nits that is
/// `None` follows the display: Windows' SDR white, the display's own peak.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightSettings {
  /// HDR output where the display is in HDR
  pub hdr: bool,
  /// paper white, 80 to 400 nits
  pub paper: Option<f32>,
  /// the peak, paper white to 1000 nits
  pub peak: Option<f32>,
  /// the mean limit, 100 to 1000 nits
  pub mean: f32,
  /// light what changed, and the fall in seconds (0.05 to 1)
  pub afterglow: bool,
  pub fall: f32,
  /// the instruments' glow, none (0) to the reference's 3.4
  pub glow: f32,
  pub sparks: bool,
  /// the chrome's halo: a soft light of the holo blue around it, as the main window's drawing has
  /// it (`.k-glow`)
  pub halo: bool,
  /// the universe's ground: empty cells and the space past the pattern on the kit's ramp of deep
  /// navy, as the drawings have it (`.k-ground`); off, pure black
  pub ground: bool,
  /// keep large areas from flashing
  pub flash_guard: bool,
  /// by rule, the states a change into which does not glow
  pub dark_states: BTreeMap<String, Vec<u8>>,
}

impl Default for LightSettings {
  fn default() -> Self {
    LightSettings {
      hdr: true,
      paper: None,
      peak: None,
      mean: 250.0,
      afterglow: true,
      fall: 0.1,
      glow: 1.0,
      sparks: false,
      halo: true,
      ground: true,
      flash_guard: true,
      dark_states: BTreeMap::new(),
    }
  }
}

/// Scale (ui/spec.html, Scale and antialiasing): what is drawn when cells are large.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScaleSettings {
  /// the lattice between cells from four pixels a cell; under that, the crosses at the tiles' corners
  pub grid: bool,
  /// each state's icon from sixteen pixels a cell, where the rule has icons
  pub icons: bool,
  /// a cell shows the states it held over the frame's generations
  pub blend: bool,
}

impl Default for ScaleSettings {
  fn default() -> Self {
    ScaleSettings { grid: true, icons: true, blend: false }
  }
}

/// The engines' threads beside the frames' (ui/spec.html, Transport).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSettings {
  /// one processor left for drawing: the engines' raised threads are one fewer than the
  /// machine's logical processors ([`ghl::live::RaisedCap::LeaveOne`]); off, no cap
  pub leave_one: bool,
  /// the most the engines' memo takes of the computer's memory, in MB (`run.memory`); `None`:
  /// as the library ships it ([`ghl::Config::host_memory_limit`], 8 GB)
  pub host_memory_mb: Option<u64>,
}

/// The limits of the engines' memo a person can choose, in MB: Golly's own default to the
/// library's ([`EngineSettings::host_memory_mb`]).
pub const HOST_MEMORY_MB: [u64; 5] = [512, 1024, 2048, 4096, 8192];

impl EngineSettings {
  /// The memo's limit in bytes under these settings, `shipped` where none is chosen.
  pub fn host_memory(&self, shipped: u64) -> u64 {
    self.host_memory_mb.map_or(shipped, |mb| mb << 20)
  }
  /// The cap a session made under these settings is given ([`ghl::live::SessionConfig::raised_cap`]).
  pub fn raised_cap(&self) -> ghl::live::RaisedCap {
    if self.leave_one {
      ghl::live::RaisedCap::LeaveOne
    } else {
      ghl::live::RaisedCap::Off
    }
  }
}

/// Frames a second, as many as a person may ask for: from [`Fps::LEAST`] to [`Fps::MOST`]. (A settings file that says another
/// number gives the nearest of these.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "f64", into = "u32")]
pub struct Fps(u32);

impl Fps {
  pub const LEAST: Fps = Fps(30);
  pub const MOST: Fps = Fps(2000);

  pub fn new(n: u32) -> Fps {
    Fps(n.clamp(Fps::LEAST.0, Fps::MOST.0))
  }
  pub fn get(self) -> u32 {
    self.0
  }
  /// The time between two of so many.
  pub fn every(self) -> std::time::Duration {
    std::time::Duration::from_secs_f64(1.0 / self.0 as f64)
  }
}

impl From<f64> for Fps {
  fn from(n: f64) -> Fps {
    // (one below nothing is nothing, and one past the largest number that)
    Fps::new(n.round() as u32)
  }
}

impl From<Fps> for u32 {
  fn from(f: Fps) -> u32 {
    f.0
  }
}

/// How many frames a second a universe is drawn with while it plays (`view.cap`; what each costs the run: `app::rate`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FrameCap {
  /// one a refresh of the display the window is on, whichever that is
  #[default]
  Display,
  /// at most so many, whatever the display shows: fewer, or more
  At(Fps),
}

/// How an entry of the playlist shows its universe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryView {
  /// fitted to the display
  Fitted,
  /// following what moves
  Following,
  /// a view kept under a digit for the pattern
  Kept(u8),
}

impl EntryView {
  pub const CHOICES: [EntryView; 11] = [
    EntryView::Fitted,
    EntryView::Following,
    EntryView::Kept(1),
    EntryView::Kept(2),
    EntryView::Kept(3),
    EntryView::Kept(4),
    EntryView::Kept(5),
    EntryView::Kept(6),
    EntryView::Kept(7),
    EntryView::Kept(8),
    EntryView::Kept(9),
  ];
  pub fn name(self) -> String {
    match self {
      EntryView::Fitted => "fitted".into(),
      EntryView::Following => "following what moves".into(),
      EntryView::Kept(d) => format!("the view kept as {d}"),
    }
  }
}

/// An entry of the screensaver's playlist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
  /// a path, or a soup as the palette takes one ("soup 512 B3/S23 7"); empty: the 8-bit counter, at its tick
  pub pattern: String,
  /// a speed as the palette takes one ("4,096", "2^10 a frame"); empty: the pattern's tick
  /// sixteen times a second where it has one, else 64 generations a second
  pub speed: String,
  pub view: EntryView,
  /// the visuals that come beside it in turn: by name, or a board of them ("Holder, Races",
  /// "board 3"; `app::vis_open::visuals_named`); empty: none
  #[serde(default)]
  pub visuals: String,
  /// 1 to 240
  pub minutes: u32,
}

impl Default for Entry {
  fn default() -> Self {
    Entry { pattern: String::new(), speed: String::new(), view: EntryView::Fitted, visuals: String::new(), minutes: 10 }
  }
}

impl Entry {
  /// The playlist as shipped: the 8-bit counter, then a universe of each kind the library
  /// holds — the two movies of Hutton32's computers, Life's metapixels far zoomed out, and a
  /// soup that plays until it settles. Paths are in the library's folders (`research/patterns`,
  /// `research/hutton32-computer`, then Golly's collection, `research/golly/Patterns`).
  pub fn shipped() -> Vec<Entry> {
    let e = |pattern: &str, speed: &str, minutes| Entry { pattern: pattern.into(), speed: speed.into(), minutes, ..Entry::default() };
    vec![
      e("", "", 10),
      e("32x32 movie/32x32 movie.mc", "max", 10),
      e("HashLife/Metacell/metapixel-galaxy.mc.gz", "4,096", 10),
      e("16x16 movie/16x16 movie.mc", "max", 10),
      e("soup 1440 B3/S23", "1,024", 5),
    ]
  }
}

/// Fullscreen and the screensaver (ui/spec.html, Fullscreen and screensaver).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenSettings {
  /// the display fullscreen opens on, by name; `None`: the one the window is on
  pub display: Option<String>,
  /// the playlist; empty: the list as shipped
  pub playlist: Vec<Entry>,
  pub shuffle: bool,
}

impl ScreenSettings {
  /// The playlist as it plays: the list as shipped where none is set.
  pub fn entries(&self) -> Vec<Entry> {
    if self.playlist.is_empty() {
      Entry::shipped()
    } else {
      self.playlist.clone()
    }
  }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
  pub version: u32,
  pub recent: Vec<Recent>,
  pub patterns: BTreeMap<String, Notes>,
  pub board: Board,
  /// the board as shipped that `board` was laid out from (`board::SHIPPED`); 0, a board not yet
  /// laid out for a window (none kept, or one kept from an older board as shipped): the program
  /// lays it out as shipped for the window it starts in
  #[serde(default)]
  pub board_as_shipped: u32,
  /// the folders of rules, looked in after the pattern's own folder
  pub rule_folders: Vec<PathBuf>,
  pub last_folder: Option<PathBuf>,
  pub pointer_off: bool,
  pub readout: ReadoutSettings,
  pub dial: DialSettings,
  pub drawer: DrawerSettings,
  /// the folders of the drawer that are open
  pub open_folders: Vec<PathBuf>,
  /// the window as it was left: maximized, or its rectangle in pixels
  pub window: Option<(i32, i32, u32, u32, bool)>,
  pub light: LightSettings,
  pub scale: ScaleSettings,
  /// the frames a second of a run (`view.cap`), and what they cost the universe they were measured on last (`view.cap-cost`)
  pub frames: FrameCap,
  pub frame_costs: crate::app::rate::Costs,
  pub screen: ScreenSettings,
  pub engines: EngineSettings,
  /// the overlays' styles, the sets kept under a digit, one's own (ui/spec.html, Overlays)
  pub overlays: crate::app::overlays::OverlaySettings,
  /// the instruments' settings (ui/spec.html, Probe and instruments)
  pub probe: crate::app::probe::ProbeSettings,
  /// what the panels do together (the settings' Panels)
  pub panels: PanelSettings,
  /// the visuals' own settings, each under its gear
  pub vis: VisSettings,
  /// the pattern whose cells the board's locks are of (`vis.lock`, `app::locks::pattern_key`):
  /// another one opened opens them all
  #[serde(default)]
  pub locks_of: Option<String>,
  /// patterns timed here as the benchmark times them, each with its day (`visres.again`)
  #[serde(default)]
  pub measured: Vec<crate::app::vis_results::Measured>,
}

/// The visuals' own settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisSettings {
  /// the minutes Run lengths' timing may take, all of it (`viseng.lengths`)
  pub lengths_minutes: u32,
  /// the boards of visuals kept under the digits 1 to 9 in place of the shipped ones (`vis.boards`)
  pub boards: Vec<Option<crate::board::VisBoard>>,
  /// what was changed of how each visual draws, by its item (`vis.settings`; `vis_set`)
  pub own: BTreeMap<String, crate::vis_set::Own>,
}

impl VisSettings {
  /// What was changed of a visual's settings.
  pub fn own(&self, v: crate::vis::VisId) -> crate::vis_set::Own {
    self.own.get(v.info().item).cloned().unwrap_or_default()
  }
  /// The value of one of a visual's settings.
  pub fn get(&self, v: crate::vis::VisId, d: &crate::vis_set::Decl) -> i32 {
    self.own.get(v.info().item).map_or(d.shipped, |o| o.get(d))
  }
  pub fn set(&mut self, v: crate::vis::VisId, d: &crate::vis_set::Decl, value: i32) {
    let o = self.own.entry(v.info().item.to_string()).or_default();
    o.set(d, value);
    if o.is_empty() {
      self.own.remove(v.info().item);
    }
  }
}

impl Default for VisSettings {
  fn default() -> Self {
    VisSettings { lengths_minutes: crate::app::vis_lengths::LIMIT_SHIPPED, boards: Vec::new(), own: BTreeMap::new() }
  }
}

/// What the panels do together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSettings {
  /// where two panels come to overlap: both stay, the one handled last in front, or the other
  /// gives way
  pub overlap: crate::board::Overlap,
}

impl Default for Settings {
  fn default() -> Self {
    let (patterns, rules) = crate::patterns::known_folders();
    Settings {
      version: VERSION,
      recent: Vec::new(),
      patterns: BTreeMap::new(),
      board: Board::default(),
      board_as_shipped: 0,
      rule_folders: rules,
      last_folder: None,
      pointer_off: false,
      readout: ReadoutSettings::default(),
      dial: DialSettings::default(),
      drawer: DrawerSettings { rules: true, folders: patterns },
      open_folders: Vec::new(),
      window: None,
      light: LightSettings::default(),
      scale: ScaleSettings::default(),
      frames: FrameCap::default(),
      frame_costs: Default::default(),
      screen: ScreenSettings::default(),
      engines: EngineSettings::default(),
      overlays: Default::default(),
      probe: Default::default(),
      panels: PanelSettings::default(),
      vis: VisSettings::default(),
      locks_of: None,
      measured: Vec::new(),
    }
  }
}

impl Settings {
  /// What the settings window shows as `from` has it. Where the panels stand, what was opened and what was measured stay as they are: a field
  /// is on one side here or on the other, by its name.
  pub fn take_declared(&mut self, from: &Settings) {
    let Settings {
      version: _,
      recent: _,
      patterns: _,
      board: _,
      board_as_shipped: _,
      rule_folders: _,
      last_folder: _,
      pointer_off: _,
      readout,
      dial,
      drawer,
      open_folders: _,
      window: _,
      light,
      scale,
      frames,
      frame_costs: _,
      screen,
      engines,
      overlays,
      probe,
      panels,
      vis,
      locks_of: _,
      measured: _,
    } = from.clone();
    // (the folders of patterns are a person's own, and no page shows them)
    let DrawerSettings { rules, folders: _ } = drawer;
    self.drawer.rules = rules;
    (self.readout, self.dial, self.light, self.scale) = (readout, dial, light, scale);
    (self.frames, self.screen, self.engines, self.overlays, self.probe) = (frames, screen, engines, overlays, probe);
    (self.panels, self.vis) = (panels, vis);
  }
  /// From the file's text; a file of another version, or none, gives the defaults.
  pub fn from_json(text: &str) -> Settings {
    match serde_json::from_str::<Settings>(text) {
      Ok(s) if s.version == VERSION => s,
      _ => Settings::default(),
    }
  }
  pub fn to_json(&self) -> String {
    serde_json::to_string_pretty(self).unwrap_or_default()
  }
  pub fn notes(&self, path: &str) -> Option<&Notes> {
    self.patterns.get(path)
  }
  pub fn notes_mut(&mut self, path: &str) -> &mut Notes {
    self.patterns.entry(path.to_string()).or_default()
  }
  /// A pattern opened: first in the recent list, which keeps twenty.
  pub fn opened(&mut self, path: PathBuf, rule: String) {
    self.recent.retain(|r| r.path != path);
    self.recent.insert(0, Recent { path, rule });
    self.recent.truncate(RECENT);
  }
}
