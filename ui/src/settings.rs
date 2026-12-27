//! A person's settings ([`Settings`], which they carry from one machine to another) and what this machine remembers of their
//! last run ([`Here`]): two files, kept apart from any pattern's (ui/spec.html, What is kept, and where; their text: [`crate::keep`]).
//! What a person adds to a pattern (its tick, its kept views) is kept here under the pattern's path; nothing is ever written
//! into a pattern.
//!
//! What a file leaves out is as shipped: every table here has its shipped values, every list a person adds to under names is
//! empty as shipped, and what follows something else (the display, the kit) is `None`.

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
  app::{colours::Palettes, overlays::On},
  layout::Board,
};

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
#[serde(default)]
pub struct Notes {
  #[serde(with = "wide::maybe")]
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
#[serde(default)]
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
#[serde(default)]
pub struct DrawerSettings {
  /// each file's rule at the right
  pub rules: bool,
}

impl Default for DrawerSettings {
  fn default() -> Self {
    DrawerSettings { rules: true }
  }
}

/// The folders the program looks in, in order: the library's own as shipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folders {
  /// of patterns: the drawer's
  pub patterns: Vec<PathBuf>,
  /// of rules, looked in after the pattern's own folder
  pub rules: Vec<PathBuf>,
}

impl Default for Folders {
  fn default() -> Self {
    let (patterns, rules) = crate::patterns::known_folders();
    Folders { patterns, rules }
  }
}

/// A colour as a person gives it and as it is written: sRGB, `#45E6D6`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
  pub fn of(c: egui::Color32) -> Rgb {
    Rgb([c.r(), c.g(), c.b()])
  }
  pub fn ink(self) -> egui::Color32 {
    egui::Color32::from_rgb(self.0[0], self.0[1], self.0[2])
  }
}

impl std::fmt::Display for Rgb {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let [r, g, b] = self.0;
    write!(f, "#{r:02X}{g:02X}{b:02X}")
  }
}

impl From<Rgb> for String {
  fn from(c: Rgb) -> String {
    c.to_string()
  }
}

impl TryFrom<String> for Rgb {
  type Error = String;
  fn try_from(t: String) -> Result<Rgb, String> {
    let hex = t.strip_prefix('#').unwrap_or(&t);
    let of = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
    match (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()), of(0), of(2), of(4)) {
      (true, Some(r), Some(g), Some(b)) => Ok(Rgb([r, g, b])),
      _ => Err(format!("is \"{t}\", and is a colour as #45E6D6")),
    }
  }
}

/// The look of the chrome (ui/spec.html, Making it one's own: `own.look`), all a person may change of it. No colour that means something is
/// here, an engine's, a state's or a warning's; and the accent, whichever it is, stays the colour of what has the focus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
  /// `None`: the kit's own
  pub accent: Option<Rgb>,
  /// how large the chrome's points are, of what Windows' scale makes them
  pub size: f32,
  /// the instruments' glow, none (0) to the reference's 3.4
  pub glow: f32,
  /// the chrome's halo: a soft light of the holo blue around it, as the main window's drawing has
  /// it (`.k-glow`)
  pub halo: bool,
  /// the universe's ground: empty cells and the space past the pattern on the kit's ramp of deep
  /// navy, as the drawings have it (`.k-ground`); off, pure black
  pub ground: bool,
}

impl Theme {
  /// The least and the most of [`Theme::size`].
  pub const SIZE: (f32, f32) = (0.75, 2.0);
}

impl Default for Theme {
  fn default() -> Self {
    Theme { accent: None, size: 1.0, glow: 1.0, halo: true, ground: true }
  }
}

/// What is drawn that is neither a reading nor a control (`own.dressing`), each of it on or off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dressing {
  /// motes behind the cells, drifting while the universe plays
  pub dust: bool,
  /// a cross at every tile's corner, where no lines are drawn between the cells
  pub floor: bool,
  /// the three about the cell cursor, turning while the universe plays
  pub rings: bool,
  /// the marks at the corners of the window
  pub corners: bool,
}

impl Default for Dressing {
  fn default() -> Self {
    Dressing { dust: true, floor: true, rings: true, corners: true }
  }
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
  pub sparks: bool,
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
      sparks: false,
      flash_guard: true,
      dark_states: BTreeMap::new(),
    }
  }
}

/// Scale (ui/spec.html, Scale and antialiasing): what is drawn when cells are large.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScaleSettings {
  /// the lattice between cells from four pixels a cell (the crosses at the tiles' corners under that: [`Dressing::floor`])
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

/// Frames a second, as many as a person may ask for: from [`Fps::LEAST`] to [`Fps::MOST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

/// How many frames a second a universe is drawn with while it plays (`view.cap`; what each costs the run: `app::rate`). Written
/// `"display"`, or as the number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FrameCap {
  /// one a refresh of the display the window is on, whichever that is
  #[default]
  Display,
  /// at most so many, whatever the display shows: fewer, or more
  At(Fps),
}

impl Serialize for FrameCap {
  fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
    match self {
      FrameCap::Display => s.serialize_str("display"),
      FrameCap::At(f) => s.serialize_u32(f.0),
    }
  }
}

impl<'de> Deserialize<'de> for FrameCap {
  fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<FrameCap, D::Error> {
    struct Read;
    impl serde::de::Visitor<'_> for Read {
      type Value = FrameCap;
      fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"display\", or a number from {} to {}", Fps::LEAST.0, Fps::MOST.0)
      }
      fn visit_str<E: serde::de::Error>(self, t: &str) -> Result<FrameCap, E> {
        if t == "display" { Ok(FrameCap::Display) } else { Err(E::invalid_value(serde::de::Unexpected::Str(t), &self)) }
      }
      fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<FrameCap, E> {
        let at = u32::try_from(n).ok().filter(|n| (Fps::LEAST.0..=Fps::MOST.0).contains(n));
        at.map(|n| FrameCap::At(Fps(n))).ok_or_else(|| E::invalid_value(serde::de::Unexpected::Signed(n), &self))
      }
      fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<FrameCap, E> {
        self.visit_i64(i64::try_from(n).unwrap_or(i64::MAX))
      }
    }
    d.deserialize_any(Read)
  }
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

/// What is on screen beside the universe, kept under a name (`own.layout`): the panels, the visuals, the overlays and the instruments, where
/// they stand and how.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Arrangement {
  /// no cells that a padlock holds are in it: those are a pattern's
  pub board: Board,
  /// the board as shipped it was laid out from ([`Settings::board_as_shipped`])
  pub board_as_shipped: u32,
  pub overlays: Vec<On>,
  /// the legend beside the console's lamps
  pub legend: bool,
}

impl Default for Arrangement {
  fn default() -> Self {
    Arrangement { board: Board::default(), board_as_shipped: crate::board::SHIPPED, overlays: Vec::new(), legend: false }
  }
}

/// A person's settings, to be carried with them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
  /// what this machine remembers, in a file of its own
  #[serde(skip)]
  pub here: Here,
  pub pointer_off: bool,
  /// the frames a second of a run (`view.cap`); what they cost: `frame_costs`
  pub frames: FrameCap,
  /// the look and the dressing (`own.look`, `own.dressing`)
  pub theme: Theme,
  pub dressing: Dressing,
  /// the keys changed, by the action: a key as the table of the keys writes one (`Ctrl+K`, `V 3`), or none (`own.keys`)
  pub keys: BTreeMap<String, String>,
  /// the colours changed, by the rule's name and the state (`own.colours`)
  pub palettes: Palettes,
  pub light: LightSettings,
  pub scale: ScaleSettings,
  pub engines: EngineSettings,
  pub screen: ScreenSettings,
  pub folders: Folders,
  pub readout: ReadoutSettings,
  pub dial: DialSettings,
  pub drawer: DrawerSettings,
  /// the instruments' settings (ui/spec.html, Probe and instruments)
  pub probe: crate::app::probe::ProbeSettings,
  /// what the panels do together (the settings' Panels)
  pub panels: PanelSettings,
  /// the overlays' styles, the sets kept under a digit, one's own (ui/spec.html, Overlays)
  pub overlays: crate::app::overlays::OverlaySettings,
  /// the visuals' own settings, each under its gear
  pub vis: VisSettings,
  /// the arrangements kept, by their names (`own.layout`)
  pub layouts: BTreeMap<String, Arrangement>,
  /// the overlays that are on, the last drawn over the others
  pub overlays_on: Vec<On>,
  pub board: Board,
  /// the board as shipped that `board` was laid out from (`board::SHIPPED`); 0, a board not yet
  /// laid out for a window (none kept, or one kept from an older board as shipped): the program
  /// lays it out as shipped for the window it starts in
  pub board_as_shipped: u32,
  /// what was added to a pattern, by its path, or its name where it has none
  pub patterns: BTreeMap<String, Notes>,
  /// what the frames cost the universe they were measured on last (`view.cap-cost`)
  pub frame_costs: crate::app::rate::Costs,
}

/// What this machine remembers of a person's last run, beside the settings they carry with them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Here {
  /// the window as it was left: its rectangle in pixels, and whether it was maximized
  pub window: Option<(i32, i32, u32, u32, bool)>,
  /// the universe that was open (`own.resume`)
  pub last: Option<Last>,
  pub last_folder: Option<PathBuf>,
  /// the folders of the drawer that are open
  pub open_folders: Vec<PathBuf>,
  /// the pattern whose cells the board's locks are of (`vis.lock`, `app::locks::pattern_key`):
  /// another one opened opens them all
  pub locks_of: Option<String>,
  pub recent: Vec<Recent>,
  /// patterns timed here as the benchmark times them, each with its day (`visres.again`)
  pub measured: Vec<crate::app::vis_results::Measured>,
}

/// The universe that was open, as the next start brings it back: at generation 0 of its file, paused (`own.resume`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Last {
  pub cells: LastCells,
  /// the rule a hand gave it in place of the one its file names: a rule's name, or its file
  pub rule: Option<String>,
  pub view: Kept,
  /// the speed asked for, as the palette takes one ("4,096", "2^10 a frame", "max")
  pub speed: String,
}

/// Where the cells of the universe that was open are to be had from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LastCells {
  File(PathBuf),
  Soup {
    size: (u32, u32),
    #[serde(with = "wide")]
    seed: u64,
  },
  /// a soup of the paper's harness, by the name its logs have for it
  Bench { name: String, side: usize, seed: u32 },
  /// no cell: a new universe
  Empty,
}

/// A count as large as 64 bits hold, where a file's own whole numbers end at 2^63 - 1: a larger one is written as text.
pub(crate) mod wide {
  use serde::{de, Deserializer, Serializer};

  pub fn serialize<S: Serializer>(n: &u64, s: S) -> Result<S::Ok, S::Error> {
    match i64::try_from(*n) {
      Ok(n) => s.serialize_i64(n),
      Err(_) => s.serialize_str(&n.to_string()),
    }
  }

  pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    struct Read;
    impl de::Visitor<'_> for Read {
      type Value = u64;
      fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("u64")
      }
      fn visit_u64<E: de::Error>(self, n: u64) -> Result<u64, E> {
        Ok(n)
      }
      fn visit_i64<E: de::Error>(self, n: i64) -> Result<u64, E> {
        u64::try_from(n).map_err(|_| E::invalid_value(de::Unexpected::Signed(n), &self))
      }
      fn visit_str<E: de::Error>(self, t: &str) -> Result<u64, E> {
        t.parse().map_err(|_| E::invalid_value(de::Unexpected::Str(t), &self))
      }
    }
    d.deserialize_any(Read)
  }

  /// The same of a count there may be none of.
  pub mod maybe {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(n: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
      match n {
        Some(n) => super::serialize(n, s),
        None => s.serialize_none(),
      }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
      #[derive(Deserialize)]
      struct One(#[serde(with = "super")] u64);
      Ok(Option::<One>::deserialize(d)?.map(|n| n.0))
    }
  }
}

/// The visuals' own settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisSettings {
  /// the minutes Run lengths' timing may take, all of it (`viseng.lengths`)
  pub lengths_minutes: u32,
  /// the boards of visuals kept under the digits 1 to 9 in place of the shipped ones (`vis.boards`)
  pub boards: BTreeMap<u8, crate::board::VisBoard>,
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
    VisSettings { lengths_minutes: crate::app::vis_lengths::LIMIT_SHIPPED, boards: BTreeMap::new(), own: BTreeMap::new() }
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

impl Settings {
  /// What the settings window shows as `from` has it. Where the panels stand, what was added to a pattern and what was measured stay as they
  /// are, and so does what this machine remembers: a field is on one side here or on the other, by its name.
  pub fn take_declared(&mut self, from: &Settings) {
    let Settings {
      here: _,
      pointer_off: _,
      frames,
      theme,
      dressing,
      keys,
      palettes,
      light,
      scale,
      engines,
      screen,
      folders,
      readout,
      dial,
      drawer,
      probe,
      panels,
      overlays,
      vis,
      layouts,
      overlays_on: _,
      board: _,
      board_as_shipped: _,
      patterns: _,
      frame_costs: _,
    } = from.clone();
    (self.frames, self.theme, self.dressing, self.keys, self.palettes) = (frames, theme, dressing, keys, palettes);
    (self.light, self.scale, self.engines, self.screen, self.folders) = (light, scale, engines, screen, folders);
    (self.readout, self.dial, self.drawer, self.probe, self.panels) = (readout, dial, drawer, probe, panels);
    (self.overlays, self.vis, self.layouts) = (overlays, vis, layouts);
  }
  pub fn notes(&self, path: &str) -> Option<&Notes> {
    self.patterns.get(path)
  }
  pub fn notes_mut(&mut self, path: &str) -> &mut Notes {
    self.patterns.entry(path.to_string()).or_default()
  }
}

impl Here {
  /// A pattern opened: first in the recent list, which keeps twenty.
  pub fn opened(&mut self, path: PathBuf, rule: String) {
    self.recent.retain(|r| r.path != path);
    self.recent.insert(0, Recent { path, rule });
    self.recent.truncate(RECENT);
  }
}

impl Here {
  /// Every path in it as `f` turns it.
  pub(crate) fn paths(&mut self, f: &dyn Fn(&str) -> String) {
    let turn = |p: &mut PathBuf| *p = PathBuf::from(f(&p.to_string_lossy()));
    self.last_folder.iter_mut().chain(&mut self.open_folders).chain(self.recent.iter_mut().map(|r| &mut r.path)).for_each(turn);
    if let Some(Last { cells: LastCells::File(p), .. }) = &mut self.last {
      turn(p);
    }
  }
}

impl Settings {
  /// Every path in it as `f` turns it, but for those this machine remembers.
  pub(crate) fn paths(&mut self, f: &dyn Fn(&str) -> String) {
    let turn = |p: &mut PathBuf| *p = PathBuf::from(f(&p.to_string_lossy()));
    self.folders.patterns.iter_mut().chain(&mut self.folders.rules).for_each(turn);
    self.patterns = std::mem::take(&mut self.patterns).into_iter().map(|(k, n)| (f(&k), n)).collect();
    self.screen.playlist.iter_mut().for_each(|e| e.pattern = f(&e.pattern));
    if let Some(p) = &mut self.frame_costs.file {
      *p = f(p);
    }
  }

  /// What was changed of a visual that is none, or in a setting it has not: their names in the file.
  pub(crate) fn unknown(&self) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for (item, own) in &self.vis.own {
      let at = ["vis".to_string(), "own".into(), item.clone()];
      match crate::vis::ALL.iter().find(|i| i.item == item) {
        None => out.push(at.to_vec()),
        Some(i) => {
          let has = crate::vis_set::of(i.id);
          out.extend(own.kept().filter(|(k, _)| !has.iter().any(|d| d.key == *k)).map(|(k, _)| [&at[..], &[k.to_string()]].concat()));
        }
      }
    }
    out
  }

  /// The first setting that is what it cannot be: its place in the file, and what it is and can be, as the rest of a sentence that begins
  /// with its name.
  pub(crate) fn wrong(&self) -> Option<(Vec<String>, String)> {
    let mut c = Check(None);
    self.check(&mut c);
    c.0
  }

  fn check(&self, c: &mut Check) {
    use crate::app::{light, overlays, probe, vis_lengths};
    // (a field of its own that is not named here is one that can be anything its type can)
    let Settings { here: _, pointer_off: _, frames: _, theme, dressing: _, keys, palettes, light: l, scale: _, engines, screen, folders: _, readout: _, dial: _, drawer: _, probe: p, panels: _, overlays: o, vis, layouts, overlays_on, board, board_as_shipped: _, patterns, frame_costs: _ } = self;
    if let Some(a) = theme.accent {
      c.that(&["theme", "accent"], crate::look::accent_wrong(a).map(|why| format!("is {a}, and {why}")));
    }
    c.range(&["theme", "size"], theme.size, Theme::SIZE);
    c.range(&["theme", "glow"], theme.glow, (0.0, light::GLOW_MAX));
    if let Err((action, why)) = crate::keys::Keymap::with(keys) {
      c.that(&["keys", &action], Some(why));
    }
    for (rule, states) in &palettes.0 {
      c.that(&["palettes", rule, "0"], states.contains_key(&0).then(|| "is the empty state's, which is the dark of the universe".to_string()));
    }
    for (k, v, range) in [("mean", Some(l.mean), light::MEAN), ("fall", Some(l.fall), light::FALL), ("paper", l.paper, light::PAPER), ("peak", l.peak, (light::PAPER.0, light::MAX_PEAK))] {
      c.range(&["light", k], v.unwrap_or(range.0), range);
    }
    c.one_of(&["engines", "host_memory_mb"], engines.host_memory_mb, &HOST_MEMORY_MB);
    for (i, e) in screen.playlist.iter().enumerate() {
      let i = i.to_string();
      c.range(&["screen", "playlist", &i, "minutes"], e.minutes as f32, (1.0, 240.0));
      if let EntryView::Kept(d) = e.view {
        c.range(&["screen", "playlist", &i, "view", "Kept"], d as f32, (1.0, 9.0));
      }
    }
    c.range(&["probe", "strip_secs"], p.strip_secs, probe::STRIP_SECS);
    let ms: Vec<f32> = probe::PAUSES.iter().flatten().copied().collect();
    c.one_of(&["probe", "race_pause_ms"], p.race_pause_ms, &ms);
    c.range(&["overlays", "nodes_level"], o.nodes_level as f32, (*overlays::LEVELS.start() as f32, *overlays::LEVELS.end() as f32));
    for (i, (_, s)) in o.styles.iter().enumerate() {
      let i = i.to_string();
      c.range(&["overlays", "styles", &i, "1", "fill"], s.fill, (0.0, 1.0));
      c.range(&["overlays", "styles", &i, "1", "line"], s.line, overlays::LINES);
      c.range(&["overlays", "styles", &i, "1", "least"], s.least as f32, (*overlays::LEAST.start() as f32, *overlays::LEAST.end() as f32));
    }
    for (i, own) in o.own.iter().enumerate() {
      c.range(&["overlays", "own", &i.to_string(), "level"], own.level as f32, (*overlays::LEVELS.start() as f32, *overlays::LEVELS.end() as f32));
    }
    for (d, set) in &o.sets {
      c.digit(&["overlays", "sets"], *d);
      set.iter().enumerate().for_each(|(i, on)| c.range(&["overlays", "sets", &d.to_string(), &i.to_string(), "strength"], on.strength, (0.0, 1.0)));
    }
    overlays_on.iter().enumerate().for_each(|(i, on)| c.range(&["overlays_on", &i.to_string(), "strength"], on.strength, (0.0, 1.0)));
    c.one_of(&["vis", "lengths_minutes"], Some(vis.lengths_minutes), &vis_lengths::LIMITS);
    for (d, b) in &vis.boards {
      c.digit(&["vis", "boards"], *d);
      for (i, place) in b.visuals.iter().enumerate().filter_map(|(i, v)| Some((i, v.place?))) {
        c.place(&["vis", "boards", &d.to_string(), "visuals", &i.to_string(), "place"], place);
      }
    }
    for (item, own) in &vis.own {
      let Some(info) = crate::vis::ALL.iter().find(|i| i.item == item) else { continue };
      let has = crate::vis_set::of(info.id);
      for (k, v) in own.kept() {
        let Some(d) = has.iter().find(|d| d.key == k) else { continue };
        let of = d.values();
        c.that(&["vis", "own", item, k], (!d.allows(v)).then(|| format!("is {v}, and goes from {} to {}", of.start(), of.end())));
      }
    }
    for (name, a) in layouts {
      c.that(&["layouts", name], name.trim().is_empty().then(|| "is an arrangement without a name".to_string()));
      c.board(&["layouts", name, "board"], &a.board);
      a.overlays.iter().enumerate().for_each(|(i, on)| c.range(&["layouts", name, "overlays", &i.to_string(), "strength"], on.strength, (0.0, 1.0)));
    }
    c.board(&["board"], board);
    for (of, n) in patterns {
      c.that(&["patterns", of, "tick"], (n.tick == Some(0)).then(|| "is 0, and is a generation at the least".to_string()));
      for (d, k) in &n.kept {
        c.digit(&["patterns", of, "kept"], *d);
        for (x, v) in [("fx", k.fx), ("fy", k.fy)] {
          c.range(&["patterns", of, "kept", &d.to_string(), x], v as f32, (0.0, 1.0));
        }
      }
    }
  }
}

/// The first thing found wrong, by its place.
struct Check(Option<(Vec<String>, String)>);

impl Check {
  fn that(&mut self, at: &[&str], wrong: Option<String>) {
    if let (None, Some(why)) = (&self.0, wrong) {
      self.0 = Some((at.iter().map(|k| k.to_string()).collect(), why));
    }
  }
  fn range(&mut self, at: &[&str], v: f32, (lo, hi): (f32, f32)) {
    // (what is no number is in no range)
    self.that(at, (!(lo..=hi).contains(&v)).then(|| format!("is {v}, and goes from {lo} to {hi}")));
  }
  fn digit(&mut self, at: &[&str], d: u8) {
    self.that(&[at, &[&d.to_string()]].concat(), (!(1..=9).contains(&d)).then(|| "is under none of the digits 1 to 9".to_string()));
  }
  fn one_of<T: PartialEq + std::fmt::Display>(&mut self, at: &[&str], v: Option<T>, of: &[T]) {
    let Some(v) = v.filter(|v| !of.contains(v)) else { return };
    let of: Vec<String> = of.iter().map(|o| o.to_string()).collect();
    self.that(at, Some(format!("is {v}, and has to be one of {}", of.join(", "))));
  }
  fn place(&mut self, at: &[&str], p: crate::board::Place) {
    let far = 100_000.0;
    for (k, v, lo) in [("dx", p.dx, -far), ("dy", p.dy, -far), ("w", p.w, 1.0), ("h", p.h, 1.0)] {
      self.range(&[at, &[k]].concat(), v, (lo, far));
    }
  }
  fn board(&mut self, at: &[&str], b: &Board) {
    for (i, p) in b.panels.iter().enumerate() {
      let n = i.to_string();
      self.place(&[at, &["panels", &n, "place"]].concat(), p.place);
      self.that(&[at, &["panels", &n]].concat(), b.panels[..i].iter().any(|q| q.id == p.id).then(|| format!("is {} once more", p.id.name())));
    }
  }
}
