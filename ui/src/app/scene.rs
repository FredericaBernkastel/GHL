//! What the chrome draws, taken from the app at a build: everything that changes only when a
//! person does something. What changes by itself, every frame (the generation, the rates, the
//! population, how far a long step is), is not in it: those are [`Dynamic`], written into the
//! slots the chrome leaves by the program's own renderer, so that egui need not build while the
//! universe plays (ui/spec.html, How it is built and held: the toolkit, option A).

use super::{empty::Nothing, *};
use crate::{
  keys::{key_name, Place},
  layout::{Seam, TOOL_KINDS},
};

/// A row of a menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuRow {
  pub action: String,
  pub label: String,
  pub icon: String,
  pub key: Option<String>,
  pub enabled: Result<(), String>,
  /// a switch, and where it stands
  pub on: Option<bool>,
}

/// A tool of the strip.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
  pub kind: usize,
  pub action: String,
  pub label: String,
  pub icon: String,
  pub key: Option<String>,
  pub on: Option<bool>,
  pub enabled: Result<(), String>,
  /// its tip's second line (`keys.tip`): where a switch stands, the speed a speed's tool asks
  /// now, why a tool cannot run; none for an action that is neither
  pub status: Option<String>,
  /// the tip says the rate had after its line, as the dial says it ([`Slot::TipRate`])
  pub rate: bool,
}

/// A key on the keys panel.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyCap {
  pub key: String,
  pub label: String,
  pub icon: String,
}

/// A row of the drawer, with what the library knows of its file.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawerLine {
  pub row: DrawerRow,
  pub rule: Option<String>,
  pub size: Option<(u64, u64)>,
  pub population: Option<u128>,
  /// the pattern that is open
  pub current: bool,
}

/// The readout's words: the state line and the pattern's line, without their numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadoutWords {
  /// the state line's start: the speed, and the run it is: "full speed · 2nd run, after a rewind"
  pub state: String,
  /// after it: what else is in force
  pub extras: Vec<String>,
  /// the engine the run is held on, in its colour (sRGB), for as long as the hold lasts
  pub held: Option<(String, [u8; 3])>,
  pub ticks: bool,
  /// the pattern's file
  pub file: String,
  /// its size and its rule: "650 × 423 cells · Hutton32, 32 states"
  pub about: String,
  /// the run so far, for the last step
  pub run: Vec<String>,
  /// how the CPU and the GPU compute the rule, as the engine chose: "Hutton32b · CPU: network, 317 gates · GPU: LUT"
  pub forms: String,
}

/// How each platform computes a rule, as the engine chose it (`Rule::forms`): its network with its gates, its LUT, or
/// its rule tree. Of the running universe's rule (`Universe::rule`), which carries a choice the configuration forced.
pub fn forms_words(rule: &ghl::Rule) -> String {
  let one = |f: ghl::rule::Form| match f {
    ghl::rule::Form::Network { gates } => format!("network, {} gates", values::group(gates as u64)),
    ghl::rule::Form::Lut => "LUT".to_string(),
    ghl::rule::Form::RuleTree => "rule tree".to_string(),
  };
  let f = rule.forms();
  format!("{} · CPU: {} · GPU: {}", rule.name(), one(f.cpu), one(f.gpu))
}

/// Everything the chrome draws, at a build.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
  pub size: Vec2,
  pub scale: f32,
  pub layout: Layout,
  pub title: String,
  pub menus: Vec<(String, Vec<MenuRow>)>,
  pub tools: Vec<Tool>,
  /// the rate had as the scene was built: the room a tip gives the rate it says live
  pub rate: f64,
  pub focus: Focus,
  /// what wears the focus mark ([`App::focus_mark`]): a panel its bar, warm and at its left
  pub focus_mark: Option<Focus>,
  pub readout: ReadoutWords,
  pub drawer: Vec<DrawerLine>,
  pub drawer_selected: usize,
  pub drawer_filter: String,
  pub drawer_typing: bool,
  pub drawer_rules: bool,
  pub drawer_sort: u8,
  pub drawer_ready: bool,
  /// the Rules window, while it is on the board
  pub rules: Option<Arc<super::rules_window::RulesScene>>,
  /// the panels whose buttons show
  pub buttons: Vec<PanelId>,
  pub chains: Vec<(PanelId, PanelId, Pos2, bool)>,
  pub seams: Vec<Seam>,
  pub palette: Option<(String, String, Vec<PaletteRow>, usize)>,
  pub keys_panel: Option<(String, Vec<KeyCap>)>,
  pub message: Option<(String, bool)>,
  /// what is said of a view with no live cell in it (`view.lost`)
  pub nothing: Option<Nothing>,
  pub hints: Option<String>,
  pub pointer_off: bool,
  pub settings: Option<SettingsScene>,
  pub moving: Option<PanelId>,
  /// the panel in hand of the pointer
  pub dragging: Option<PanelId>,
  pub linking: bool,
  /// the lamps of the closed panels
  pub closed: Vec<PanelId>,
  /// nothing but the universe
  pub clean: bool,
  /// in the clean view, the last key's name and how strong it still is
  pub key_shown: Option<(String, f32)>,
  /// the screensaver's entry's name, fading
  pub saver_name: Option<(String, f32)>,
  /// the screensaver's visuals (`vis.show`), from back to front, each with how much of it is drawn
  pub show: Vec<(PanelId, f32)>,
  /// the test card's labels: where each is in points, and what it says
  pub card: Vec<(egui::Rect, String)>,
  /// the console: the overlays' lamps and legend
  pub console: ConsoleScene,
  /// the run's instruments' names, a line each (their values are `Slot::Instrument`)
  pub instruments: Vec<String>,
  /// the probe's lines' names (their values are `Slot::Probe`)
  pub probe: Vec<String>,
  /// a reading to hand to the clipboard (`probe.copy`)
  pub copy: Option<String>,
  /// the display's interval, ms: the frames' chart is drawn on it and on twice it
  pub frame_ms: f32,
  /// the engines' log as shown, the newest last, and each kind with whether it is shown
  pub log: Vec<String>,
  pub log_kinds: Vec<(&'static str, bool)>,
  /// the generations and frames a second, four samples a second, the oldest first (the engines'
  /// chart)
  pub rates: Vec<(f32, f32)>,
  /// the tile under the cursor as the probe last read it (the probe's picture)
  pub tile: Option<TileScene>,
  /// what of the dial stands, where it is on the board
  pub dial: Option<DialScene>,
  /// the visuals on screen that have nothing to show, each with why and what would fill it (`vis.nodata`)
  pub empties: Vec<(crate::vis::VisId, super::empty::Empty)>,
  /// Selection drawn as the main window's drawing has it: its miniature and its rectangle in the
  /// universe, joined by two dashed lines
  pub sel_lead: Option<SelLead>,
  /// the word the network computes, joined to its cells over the network the same way
  pub word_lead: Option<WordLead>,
  /// the padlocks of the panels drawn that have one, and the one in the pointer's hand (`vis.lock`)
  pub padlocks: Vec<super::locks::Padlock>,
  pub aim: Option<super::locks::Aim>,
  /// the visuals held still (`vis.freeze`): each one's mark, in its head
  pub stills: Vec<super::still::StillMark>,
  /// the visuals drawn as the paper printed them (`vis.paper`): each one's mark, in its head
  pub prints: Vec<super::vis_paper::PrintMark>,
  /// the mark read of a visual, where one is (`vis.hover`)
  pub reading: Option<ReadScene>,
  /// the engines as the Engines panel at its smallest has them (`viseng.holder`): a row a family,
  /// what it did
  pub engine_rows: Vec<super::vis_race::EngineRow>,
}

/// The mark read, as far as the chrome has a part in it: the visual's panel, what a reader of the
/// screen says, and whether the mark stands for a thing a click picks.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadScene {
  pub panel: PanelId,
  pub text: String,
  pub picks: bool,
}

/// Selection as the main window's drawing has it (callout 9), in points: its miniature, and the
/// rectangle it shows where the universe shows it (none where it is off the screen). Two dashed
/// lines in the warm colour join the rectangle's right corners to the miniature's left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelLead {
  pub picture: egui::Rect,
  pub on_screen: Option<egui::Rect>,
  /// its panel is locked on the rectangle: it is framed as a held place is (`Marked::held`)
  pub held: bool,
}

/// The word the network computes and its cells over the network, in points: the word where the
/// universe shows it, and the row of its cells now. Two dashed lines in the warm colour join the ends
/// of the one to the ends of the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WordLead {
  pub word: egui::Rect,
  pub row: egui::Rect,
}

/// The tile under the cursor as drawn (`probe.tile`): where it is, its 64 × 64 cells, their
/// colours, the cell under the cursor within it, and its strips stepped and changed.
#[derive(Clone, Debug, PartialEq)]
pub struct TileScene {
  pub x: i64,
  pub y: i64,
  pub cells: Vec<u8>,
  pub palette: Vec<[u8; 4]>,
  pub cursor: Option<(i64, i64)>,
  pub strips: Option<(u16, u16)>,
}

/// The settings window as drawn: the section shown, the setting focused, every section's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsScene {
  pub section: pages::Section,
  pub focused: usize,
  pub sub: usize,
  pub typing: Option<String>,
  pub sections: Vec<(pages::Section, Vec<pages::Setting>)>,
}

/// A slot the chrome leaves for a number that changes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
  Generation,
  Ticks,
  Had,
  Fps,
  Population,
  Engine,
  Progress,
  RunTime,
  /// what the engines do in the background (`frame.background`)
  Background,
  /// the spinner before it (`.k-spin`): the quarter it stands at, 0 the upper left and on clockwise
  Spin,
  /// the same in a visual whose data are on their way (`vis.nodata`)
  Waits(crate::vis::VisId),
  /// a line of the run's instruments, its value (`probe.hud`)
  Instrument(u8),
  /// a line of the probe's readings under the cursor (`probe.cell`, `probe.tile`, `probe.node`)
  Probe(u8),
  /// a number of the frame strip: 0 the last frame's time, 1 the median, 2 the 99th percentile,
  /// 3 the worst, 4 the late ones, 5 the causes (`probe.frames`)
  FrameStat(u8),
  /// the frame strip's bars (`Dynamic::strip`)
  Strip,
  /// the engine's line of the legend of the overlay shown `n`th (`overlay.legend`)
  Legend(u8),
  /// what an overlay costs a frame, by its place among the lamps (`overlay.cost`)
  Cost(u8),
  /// how far off the pattern is, where the view shows none of it (`view.lost`)
  Lost,
  /// the swatch of the state under the cursor (`Dynamic::swatch`)
  Swatch,
  /// the bar of the panel that has the focus, or of the circuit while it computes the word under the
  /// cursor: lit where the display has the light (`Dynamic::lit`)
  Bar,
  /// the dial's moving parts: its band, needle and notch, its inner ring, the ring that turns and
  /// the circuit's current (`Dynamic::dial`)
  Dial,
  /// the dial's figure: the rate had in three significant digits and, where it has one, the ten
  /// whose power it is (`4.45 × 10`)
  DialRate,
  /// the figure's power of ten, raised after it (`4`)
  DialPower,
  /// under the figure, the frames the display presented a second
  DialFps,
  /// in a speed's tool's tip, the rate had as the dial says it: `4.45 × 10^4 generations a second
  /// had`
  TipRate,
}

impl Slot {
  /// Whether its text follows from the frames presented: such a slot is drawn anew with the next
  /// frame, and is never itself a reason to draw one (it would be one at every frame).
  pub fn of_frames(self) -> bool {
    matches!(self, Slot::FrameStat(_) | Slot::Strip | Slot::DialFps)
  }
}

/// The run's instrument whose value follows from the frames presented (`Slot::FrameStat(8)`).
pub const FRAMES_A_SECOND: &str = "Frames a second";

/// The frame strip as drawn: a bar a frame, the lateness that is late, the top of the scale (ms).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
  /// each frame's lateness (ms), and its cause's colour where it was late and has one
  pub bars: Vec<(f32, Option<[u8; 3]>)>,
  pub late_ms: f32,
  pub top_ms: f32,
}

/// What the renderer writes at every frame: the slots' texts, and the marks that move by themselves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dynamic {
  pub slots: Vec<(Slot, String)>,
  pub marks: Marked,
  /// how bright what is lit stands, as a factor of paper white
  pub lit: f32,
  /// the frame strip, where the frames' panel is shown
  pub strip: Option<Strip>,
  /// the colour of the state under the cursor, sRGB, for its swatch
  pub swatch: Option<[u8; 3]>,
  /// the dial's moving parts, where the dial is shown
  pub dial: Option<DialDraw>,
}

/// What is marked over the cells and along the window's edges. All that the marks drawn of it say is in here, so that they stand,
/// as they were made, for as long as it is the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marked {
  /// the cell cursor, where one is on
  pub cursor: Option<CursorMark>,
  /// the reticle, while the universe has the focus: about the cell cursor, or where none is in sight in
  /// the middle of what is seen of the universe
  pub reticle: Option<Reticle>,
  /// the rulers along the window's top and left edges, where they are shown
  pub rulers: Option<Rulers>,
  /// the places panels are locked on, and the one a padlock is held over
  pub held: Vec<HeldMark>,
  /// the cells framed for the visuals, and what points to those out of view
  pub cells: Vec<CellMark>,
  pub away: Vec<AwayMark>,
}

/// Cells framed in the viewport because a panel is locked on them (`vis.lock`), in device pixels:
/// the first whole pixel across and down, and past the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldMark {
  pub x0: f32,
  pub y0: f32,
  pub x1: f32,
  pub y1: f32,
  /// a panel is locked on them (a padlock at their corner); else one held over them would be
  pub shut: bool,
}

/// Whose a mark in the viewport is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
  /// what is picked, in a visual or in the viewport
  Picked,
  /// what the mark of a visual that is read stands for
  Read,
  /// what the visuals follow
  Followed,
  /// the cell cursor (at an edge alone: in view it has its own marks)
  Cursor,
}

/// Cells framed in the viewport for the visuals (`vis.cross`), in device pixels, as [`HeldMark`] has
/// them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellMark {
  pub x0: f32,
  pub y0: f32,
  pub x1: f32,
  pub y1: f32,
  pub kind: MarkKind,
}

/// A mark at the edge of what is seen of the universe that points to something out of view: where it
/// stands, in device pixels, which way it points (a length of 1), and what it points to.
#[derive(Clone, Debug, PartialEq)]
pub struct AwayMark {
  pub at: [f32; 2],
  pub dir: [f32; 2],
  pub kind: MarkKind,
  pub words: String,
}

/// The dial's scale (`probe.dial`): logarithmic from the slowest rung of the ladder, a generation
/// every 16 s, to 2^40 a second; a rate past it stands at 2^40. Then the scale is cut, and its end
/// is as fast as the frames allow (max), [`DIAL_JUMP`] degrees on.
pub const DIAL_SCALE: (i32, i32) = (crate::app::SLOWEST, 40);
/// The degrees of the scale from 2^40, across its cut, to max at its end.
pub const DIAL_JUMP: f32 = 24.0;
/// The share of the scale up to 2^40: the logarithmic part of its three quarters of a turn.
pub const DIAL_TOP: f32 = (270.0 - DIAL_JUMP) / 270.0;

/// The speed a press on the dial's scale asks for at `deg` degrees (as `compose::dial::angle`
/// has them, clockwise from three o'clock): the rung nearest it, from the slowest to 2^40, and as
/// fast as the frames allow past the middle of the cut; under the dial, between its ends, the
/// nearer end (`probe.dial-set`).
pub fn dial_rung_at(deg: f32) -> Asked {
  use crate::compose::dial::{A0, A1, CUT};
  let mut a = deg.rem_euclid(360.0);
  if a < A0 {
    a += 360.0;
  }
  if a > A1 {
    a = if a - A1 < A0 + 360.0 - a { A1 } else { A0 };
  }
  if a >= (CUT.0 + CUT.1) / 2.0 {
    return Asked::Max;
  }
  let (lo, hi) = DIAL_SCALE;
  let share = (a - A0) / (A1 - A0) / DIAL_TOP;
  Asked::PerSecond(((lo as f32 + share * (hi - lo) as f32).round() as i32).clamp(lo, hi))
}

/// The speed a rung of the dial's scale stands for, in words: "2^12 generations a second", "a
/// generation every 4 seconds", "as fast as the frames allow".
pub fn dial_rung_words(a: Asked) -> String {
  match a {
    Asked::PerSecond(0) => "1 generation a second".to_string(),
    Asked::PerSecond(e) if e < 0 => format!("A generation every {} seconds", 1u64 << (-e).min(62)),
    Asked::PerSecond(e) => format!("2^{e} generations a second"),
    Asked::Max => "As fast as the frames allow".to_string(),
    Asked::Stride(k) => format!("2^{k} generations a frame"),
  }
}

/// Where `rate` generations a second stands on the dial's scale: 0 at its start (and for no rate),
/// [`DIAL_TOP`] at 2^40 and past it; 1, past the cut, is the speed asked as max.
pub fn dial_share(rate: f64) -> f32 {
  let (lo, hi) = (DIAL_SCALE.0 as f64, DIAL_SCALE.1 as f64);
  // (no rate, or none to read: at the start)
  if rate.is_nan() || rate <= 0.0 {
    return 0.0;
  }
  ((rate.log2().clamp(lo, hi) - lo) / (hi - lo)) as f32 * DIAL_TOP
}

/// Where the dial draws a share of its scale: to a 2048th of it, a fifth of a pixel at the band's
/// radius as drawn, so that a rate that wavers by a percent or so leaves the band and the needle
/// where they are and asks for no frame.
pub fn dial_drawn(share: f32) -> f32 {
  (share * 2048.0).round() / 2048.0
}

/// A rate as the dial writes it: three significant digits, and its power of ten where that is
/// not 0 (`4.45` and `Some(4)` for 44,491; `0` and none for no rate).
pub fn dial_figure(rate: f64) -> (String, Option<i32>) {
  if rate.is_nan() || rate <= 0.0 || rate.is_infinite() {
    return ("0".into(), None);
  }
  let mut e = rate.log10().floor() as i32;
  let mut digits = format!("{:.2}", rate / 10f64.powi(e));
  // (9.996 is 10.00: one more power of ten)
  if digits.starts_with("10") {
    e += 1;
    digits = format!("{:.2}", rate / 10f64.powi(e));
  }
  (digits, (e != 0).then_some(e))
}

/// The seconds the dial's inner ring holds, a mark each.
pub const HELD_KEPT: usize = 60;
/// The readout says that the GPU is ready until the pattern has played for so many seconds (over a universe that stands it
/// goes on saying so: no frame is drawn to take it away).
pub const GPU_READY_SHOWN: f64 = 10.0;

/// The fastest the dial's ring turns, in degrees a second: at 2^40 generations a second and past
/// it, once round in twelve seconds.
pub const DIAL_TURN_MOST: f64 = 30.0;

/// How fast the dial's ring turns at `rate` generations a second, in degrees a second: in
/// proportion to where the rate stands on the scale's logarithm, from still at the slowest rung (and
/// with no rate) to [`DIAL_TURN_MOST`] at 2^40.
pub fn dial_turn_speed(rate: f64) -> f64 {
  let (lo, hi) = (DIAL_SCALE.0 as f64, DIAL_SCALE.1 as f64);
  if rate.is_nan() || rate <= 0.0 {
    return 0.0;
  }
  DIAL_TURN_MOST * (rate.log2().clamp(lo, hi) - lo) / (hi - lo)
}

/// Where the dial draws its ring that has turned `turn` degrees: to a fifth of a degree, some half a
/// pixel at its radius, so that it asks for a frame only when it has moved by that.
pub fn dial_turn(turn: f64) -> f32 {
  ((turn.rem_euclid(360.0) * 5.0).floor() / 5.0) as f32
}

/// The dial as the chrome draws what of it stands: its engine's name and colour, and the speed
/// asked, where it is on the scale and in words (`probe.dial`); the room its figures take; its
/// circuit (`probe.circuit`).
#[derive(Clone, Debug, PartialEq)]
pub struct DialScene {
  pub engine: String,
  pub engine_colour: [u8; 3],
  /// where on the scale the speed asked is ([`dial_share`]), at its end for as fast as the frames
  /// allow; none for a speed by frames
  pub asked: Option<f32>,
  /// "asked: 2^6", "asked: max", "asked: 2^12 a frame"
  pub asked_words: String,
  /// the speed asked, for the name of the scale its mark stands on (`probe.dial-set`)
  pub ask: Asked,
  pub room: DialRoom,
  pub circuit: Circuit,
}

/// The room the dial's figures take: the signs of the rate had, those of its power of ten where it has one, and
/// those of the frames a second. The figures are written at every frame (`Slot::DialRate` and the two beside it) in
/// digits all as wide, so one of as many signs stands where the last one stood. The scene has none of them: a figure
/// in it would have the chrome built again for every digit of a rate that never stands still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialRoom {
  pub rate: usize,
  pub power: Option<usize>,
  pub fps: usize,
}

impl DialRoom {
  pub fn of(rate: f64, fps: f64) -> DialRoom {
    let (digits, power) = dial_figure(rate);
    DialRoom { rate: digits.chars().count(), power: power.map(|e| e.to_string().chars().count()), fps: format!("{fps:.0}").chars().count() }
  }
}

/// The dial's circuit as drawn (`probe.circuit`): each engine of the race, whether it is in it and
/// what the rule or the machine says of it; the hold; the engine that holds the state.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
  /// in `ghl::RACE_ENGINES`' order
  pub engines: Vec<CircuitEngine>,
  /// the engine the run is held on, while the hold is in force
  pub held: Option<EngineKind>,
  /// the engine that holds the state: the output is lit from it
  pub holder: EngineKind,
}

/// An engine of the dial's circuit.
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitEngine {
  pub kind: EngineKind,
  /// why the rule or the machine leaves it out, where they do: its wires dashed, no switch
  pub off: Option<String>,
  /// its breaker closed: a stride may go to it (`Status::left_out` has it not)
  pub member: bool,
}

impl Circuit {
  /// Where an engine stands among the circuit's, the recursion's place for one that is not of the
  /// race (its cycle's).
  pub fn index(k: EngineKind) -> usize {
    ghl::RACE_ENGINES.iter().position(|e| *e == k).unwrap_or(0)
  }

  /// Whose breaker is closed and which can run, in the engines' order.
  pub fn fed(&self) -> Vec<bool> {
    self.engines.iter().map(|e| e.member && e.off.is_none()).collect()
  }
}

/// The circuit's current as the renderer moves it, while the run plays (`Slot::Dial`).
#[derive(Clone, Debug, PartialEq)]
pub struct Current {
  /// [`Circuit::fed`]
  pub fed: Vec<bool>,
  /// the engine held ([`Circuit::index`]), while the hold is in force
  pub held: Option<usize>,
  /// the engine that holds the state, and its colour, sRGB: the pulse's
  pub holder: usize,
  pub colour: [u8; 3],
  /// the sparks' phase, a share of the way to the next (`compose::dial::circuit::FLOW`)
  pub flow: f32,
  /// the pulse's phase in its second, from the inner ring's last mark; none in the second's last
  /// three tenths, where it has run in
  pub pulse: Option<f32>,
  /// the light of the sparks and the pulse: the factor on their colours in linear light
  pub light: f32,
}

/// The dial's moving parts as the renderer draws them (`Slot::Dial`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialDraw {
  /// where the rate had stands on the scale ([`dial_share`]): the band's end and the needle
  pub had: f32,
  /// where the first run stood, from the second run on: the notch
  pub first: Option<f32>,
  /// the band's colour, sRGB: the engine of the last stride's
  pub engine: [u8; 3],
  /// the inner ring's marks, a second each, the oldest first: the colour of the engine that held
  /// the state in that second and whether it holds it now; none for a second before the pattern
  /// was opened (no marks at the first step, where the ring is not drawn)
  pub held: Vec<Option<([u8; 3], bool)>>,
  /// where the ring that turns stands, in degrees clockwise
  pub turn: f32,
  /// the needle's light: the factor on its colour in linear light (1, paper white)
  pub light: f32,
  /// the circuit's current, while the run plays
  pub current: Option<Current>,
}

/// The cell cursor as the renderer draws it (ui/spec.html, the main window's drawing, its
/// callout 3): the cell framed, the word of 32 cells it lies in framed, a mark on each ruler; about
/// it, while the universe has the focus, the reticle ([`Reticle`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CursorMark {
  /// the cell: its left, top, width and height, in device pixels
  pub cell: [f32; 4],
  /// the word it lies in, the same way
  pub word: [f32; 4],
}

/// The reticle: the universe's mark of the focus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reticle {
  /// its middle, in device pixels
  pub at: [f32; 2],
  /// the side of the cell it is about (0, about none)
  pub cell: f32,
  /// where its rings have turned to: the seconds the universe has played, an eighth at a time (a step of
  /// its outer ring under a point), within 360 (both rings come round in it)
  pub turn: f32,
}

/// The rulers: a tick at the left (top) edge of every cell a power of two of cells apart, the
/// fewest that lie at least 128 points apart, numbered; and four shorter ones between, where
/// they fall on whole cells.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rulers {
  pub top: Vec<Tick>,
  pub left: Vec<Tick>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
  /// the device pixel of the cell's left (top) edge
  pub px: f32,
  /// a long tick, numbered
  pub label: Option<String>,
}

/// The fewest points the rulers' numbered ticks lie apart.
pub const RULER_STEP: f64 = 128.0;

/// A ruler's number for cell `n`, its numbered ticks `step` cells apart: the cell as the readout
/// writes a coordinate, with no thousands marked (a comma there parts x from y), and a minus sign;
/// where the ticks lie 2^16 cells apart or more, the step's power of two times a whole number
/// (3·2^40).
pub fn ruler_label(n: i128, step: i128) -> String {
  let sign = if n < 0 { "\u{2212}" } else { "" };
  // near the universe's edge, the power and the cells off it: 2^61−14, not 19 digits
  if step < 1 << 16 {
    if let Some(t) = values::near_power(n, '\u{2212}') {
      return t;
    }
  }
  if step >= 1 << 16 {
    let e = step.trailing_zeros();
    return match n / step {
      0 => "0".into(),
      1 | -1 => format!("{sign}2^{e}"),
      k => format!("{sign}{}\u{b7}2^{e}", k.unsigned_abs()),
    };
  }
  format!("{sign}{}", n.unsigned_abs())
}

impl Dynamic {
  pub fn get(&self, s: Slot) -> Option<&str> {
    self.slots.iter().find(|x| x.0 == s).map(|x| x.1.as_str())
  }
  /// Whether two frames' readouts differ in what is a reason to draw: every slot but those that
  /// follow from the frames presented (`Slot::of_frames`), the cursor. (Asked at every frame: nothing is copied for it.)
  pub fn differs(&self, other: &Dynamic) -> bool {
    fn own(d: &Dynamic) -> impl Iterator<Item = &(Slot, String)> {
      d.slots.iter().filter(|(s, _)| !s.of_frames())
    }
    self.marks.cursor != other.marks.cursor || self.marks.reticle != other.marks.reticle || self.dial != other.dial || !own(self).eq(own(other))
  }
}

/// The console as drawn: a lamp for every overlay (the chrome places them as the main window's
/// drawing does, with the visuals' lamps beside them), and the legend of those shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConsoleScene {
  pub lamps: Vec<LampScene>,
  /// the visuals' lamps, by the item each stands for
  pub visuals: Vec<VisLampScene>,
  /// each overlay shown: its colour, its name, the key line; the engine's line is `Slot::Legend`;
  /// and whose words the key is in (`vis.terms`)
  pub legend: Vec<([u8; 3], String, String, crate::terms::Among)>,
  pub legend_on: bool,
}

/// A visual's lamp in the console (`vis.lamps`): lit while the visual is open, and disabled with
/// why where it cannot be shown.
#[derive(Clone, Debug, PartialEq)]
pub struct VisLampScene {
  pub item: &'static str,
  pub vis: Option<crate::vis::VisId>,
  /// what its click does, where it is no visual's: `visres.again`, a timing begun or stopped
  pub act: Option<&'static str>,
  pub on: bool,
  pub disabled: Option<String>,
}

/// A lamp of the console.
#[derive(Clone, Debug, PartialEq)]
pub struct LampScene {
  pub ov: super::overlays::Ov,
  /// its action in the key table, for a built-in overlay
  pub action: Option<&'static str>,
  pub name: String,
  pub word: &'static str,
  pub icon: &'static str,
  pub colour: [u8; 3],
  pub on: bool,
  /// its key, where it has one
  pub key: Option<String>,
  /// its place among the lamps, for its cost's slot
  pub index: u8,
  /// why it cannot be shown for this universe at all, where it cannot: the lamp is disabled
  pub disabled: Option<String>,
  /// what it was measured to cost a frame is more than a frame's budget
  pub over: bool,
}

fn engine_name(k: EngineKind) -> &'static str {
  k.name()
}

/// An engine's colour, sRGB: the recursion's pink, the plain cells' orange, the GPU's vermilion.
pub fn engine_colour(k: EngineKind) -> [u8; 3] {
  match k {
    EngineKind::Host | EngineKind::Cycle => [0xCC, 0x79, 0xA7],
    EngineKind::HostCells => [0xE6, 0x9F, 0x00],
    _ => [0xD5, 0x5E, 0x00],
  }
}

impl App {
  /// The speed asked, as the state line says it.
  pub fn asked_words(&self) -> String {
    match self.asked {
      Asked::PerSecond(e) => format!("{} asked", values::per_second(e)),
      Asked::Max => "max".into(),
      Asked::Stride(k) => format!("2^{k} a frame"),
    }
  }

  /// Note what runs in the background at the app's time `now` (seconds since the start), each
  /// kind of work with the time it was first seen: the app asks no clock, and how long a work
  /// has run is the app's time since then ([`App::background_words`]).
  pub fn note_background(&mut self, st: &Status, now: f64) {
    let kinds: Vec<_> = st.background.iter().filter(|a| super::rest::goes_on(a, st)).map(std::mem::discriminant).collect();
    self.background.retain(|(k, _)| kinds.contains(k));
    for k in kinds {
      if !self.background.iter().any(|(seen, _)| *seen == k) {
        self.background.push((k, now));
      }
    }
    self.background_now = now;
  }

  /// What the engines do in the background, as the strip's line says it (`frame.background`):
  /// the work that holds the GPU or the generation back longest, with a spinner and how long it
  /// has run since it was noted ([`App::note_background`]); `None` while nothing runs. The memo's
  /// tables grown ahead of need are left out until one is half way to doubling inside a step:
  /// they are grown all the time a universe grows, and a line always turning would say nothing.
  pub fn background_words(&self, st: &Status) -> Option<String> {
    use ghl::Activity;
    let rank = |a: &Activity| match a {
      Activity::CompilingKernels { .. } => 0,
      Activity::CatchingUp { .. } => 1,
      Activity::Reclaiming { .. } => 2,
      Activity::Racing { .. } => 3,
      Activity::Growing { .. } => 4,
      _ => 5,
    };
    let a = st.background.iter().filter(|a| super::rest::goes_on(a, st) && !matches!(a, Activity::Growing { urgency } if *urgency < 0.5)).min_by_key(|a| rank(a))?;
    let seen = self.background.iter().find(|(k, _)| *k == std::mem::discriminant(a)).map_or(self.background_now, |s| s.1);
    let secs = (self.background_now - seen).max(0.0);
    let text = match a {
      Activity::CompilingKernels { .. } => format!("compiling GPU kernels · {secs:.0} s"),
      Activity::CatchingUp { .. } => format!("catching up on new content · {secs:.1} s"),
      Activity::Reclaiming { turns, .. } => format!("reclaiming memory · part {turns} · {secs:.1} s"),
      Activity::Racing { challengers, .. } => match challengers.as_slice() {
        [one] => format!("racing {} · {secs:.0} s", one.name()),
        many => format!("racing {} engines · {secs:.0} s", many.len()),
      },
      Activity::Growing { urgency } => format!("growing the memo's tables · {:.0} %", urgency * 100.0),
      _ => "busy in the background".to_string(),
    };
    Some(text)
  }

  /// The quarter the spinner before the background's line stands at (`Slot::Spin`): a quarter
  /// turn an eighth of a second.
  pub fn spin_quarter(&self) -> u8 {
    ((self.background_now.max(0.0) * 8.0) as usize % 4) as u8
  }

  /// Of what kind [`App::gpu_words`] are now, if any: the state line is built again when that changes.
  pub(super) fn gpu_said(&self, st: &Status) -> Option<std::mem::Discriminant<ghl::live::GpuState>> {
    use ghl::live::GpuState as G;
    let says = matches!(st.gpu, G::Compiling | G::Failed(_)) || matches!(st.gpu, G::Ready { .. } if self.played < GPU_READY_SHOWN);
    says.then(|| std::mem::discriminant(&st.gpu))
  }

  /// Where the GPU's engines stand, as the readout's state line says it: compiling (with the
  /// gates of the rule's network, where it has one), ready in the first ten seconds of play, or failed and
  /// why; `None` otherwise.
  pub fn gpu_words(&self, st: &Status) -> Option<String> {
    match &st.gpu {
      ghl::live::GpuState::Compiling => Some(
        match st.background.iter().find_map(|a| match a {
          ghl::Activity::CompilingKernels { gates: Some(g), .. } => Some(*g),
          _ => None,
        }) {
          Some(g) => format!("GPU kernels compiling ({} gates)", values::group(g as u64)),
          None => "GPU kernels compiling".to_string(),
        },
      ),
      ghl::live::GpuState::Ready { seconds } if self.played < GPU_READY_SHOWN => Some(format!("GPU ready in {seconds:.2} s")),
      ghl::live::GpuState::Failed(why) => Some(format!("no GPU: {why}")),
      _ => None,
    }
  }

  /// The readout's words now.
  pub fn readout_words(&self) -> ReadoutWords {
    let st = self.session.status();
    // (as the main window's drawing says it: the speed asked while it plays, "paused" or
    // "stepping" before it otherwise; the run it is, where it is not the first)
    let speed = match self.asked {
      Asked::Max => "full speed".to_string(),
      _ => self.asked_words(),
    };
    let mut state = if st.running {
      speed
    } else if self.long.is_some() {
      format!("stepping · {speed}")
    } else {
      format!("paused · {speed}")
    };
    if self.rewinds > 0 {
      state.push_str(&format!(" · {} run, after a rewind", values::ordinal(self.rewinds as u64 + 1)));
    }
    let mut extras = Vec::new();
    // a run held on one engine says so for as long as it lasts, in that engine's colour: the races
    // are off, and a person who forgot it would think the program had slowed down
    // (short, in the state line; why another engine runs it, where one does, with the extras: a
    // state line that wraps would run into the panel under the readout)
    let held = st.held.map(|h| (format!("held on {}", h.name()), engine_colour(h)));
    if let Some(h) = st.held.filter(|&h| h != st.holder) {
      extras.push(format!("{} runs it: the content suits {} not", st.holder.name(), h.name()));
    }
    if let Some((k, why)) = &st.hold_refused {
      extras.push(format!("not held on {}: {why}", k.name()));
    }
    if let Some(g) = self.gpu_words(&st) {
      extras.push(g);
    }
    if self.follow.is_some() {
      extras.push("following".into());
    }
    if let Some(n) = self.blend_note {
      extras.push(n.to_string());
    }
    if self.settings.light.flash_guard && self.flash.engaged(self.now) {
      extras.push("what changed is held at its own light: a large area would flash".into());
    }
    let d = &self.doc;
    let about = format!("{} × {} cells · {}, {} states", values::group(d.size.0), values::group(d.size.1), d.rule.name(), d.rule.states());
    let mut run = vec![format!("held by the {} since {:.1} s", engine_name(self.holder.0), (self.holder.1 - self.started).max(0.0)), format!("asked: {}", self.asked_words())];
    // a speed below one a second, said as the wait between two generations
    if let Asked::PerSecond(e) = self.asked {
      if let Some(w) = values::every(e) {
        run[1].push_str(&format!(", {w}"));
      }
    }
    if let Some(((w, h), seed)) = d.soup {
      run.push(if w == h { format!("soup of {w} cells a side, seed {seed}") } else { format!("soup of {w}×{h} cells, seed {seed}") });
    }
    ReadoutWords {
      state,
      extras,
      held,
      ticks: d.tick.is_some() && self.settings.readout.ticks,
      file: d.name.clone(),
      about,
      run,
      forms: self.forms.clone(),
    }
  }

  /// The scale the universe is drawn at, as the readout's caption says it: "3 pixels a cell", and
  /// the gain of a zoomed-out view.
  pub fn scale_words(&self) -> String {
    let gain = if self.gain > 0 && !matches!(self.view.scale, Scale::Px(_)) { format!(" ×{}", values::group(1u64 << self.gain.min(62))) } else { String::new() };
    format!("{}{gain}", self.view.scale.describe())
  }

  /// The menus: one a group of the key table, every action a row.
  pub fn menus(&self) -> Vec<(String, Vec<MenuRow>)> {
    self
      .keymap
      .menus()
      .into_iter()
      .map(|(name, rows)| {
        let rows = rows
          .into_iter()
          .map(|r| MenuRow { action: r.action.clone(), label: r.label.clone(), icon: r.icon.clone(), key: r.key.clone(), enabled: self.can(&r.action), on: self.switch(&r.action) })
          .collect();
        (name.to_string(), rows)
      })
      .collect()
  }

  /// Where a switch stands; `None` for an action that is not one.
  pub fn switch(&self, action: &str) -> Option<bool> {
    Some(match action {
      "run.play" => self.session.status().running,
      "view.cursor" => self.cursor.is_some(),
      "view.follow" => self.follow.is_some(),
      "vis.hold" => self.visuals.still.is_some(),
      "vis.middle" => self.settings.board.in_middle().is_some(),
      "vis.paper" => self.visual_meant().is_ok_and(|v| self.printed(v)),
      "frame.left" => self.layout.panel(PanelId::Drawer).is_some_and(|b| matches!(b.shown, Shown::Open | Shown::Min | Shown::Max)),
      "keys.hints" => self.hints.is_some(),
      "keys.pointer" => self.settings.pointer_off,
      "full.toggle" => self.fullscreen,
      "full.clean" => self.clean,
      "full.saver" => self.saver.is_some(),
      "run.max" => self.asked == Asked::Max,
      "light.hdr" => self.levels().hdr,
      "light.activity" => self.settings.light.afterglow,
      "light.sparks" => self.settings.light.sparks,
      "light.card" => self.card,
      "light.flash" => self.settings.light.flash_guard,
      "overlay.tiles" => self.overlays.on(crate::app::overlays::Ov::Tiles),
      _ => return None,
    })
  }

  /// The tools in the strip, a kind at a time as there is room.
  pub fn tools(&self) -> Vec<Tool> {
    let mut v = Vec::new();
    for (k, (_, actions)) in TOOL_KINDS.iter().enumerate().take(self.layout.strip.tool_kinds) {
      for a in actions.iter() {
        let Some(r) = self.keymap.row(a) else { continue };
        let playing = *a == "run.play" && self.session.status().running;
        // play is a switch too: on, and drawn as pause, while the pattern runs
        let on = self.switch(a);
        let enabled = self.can(a);
        let speed = matches!(*a, "run.slower" | "run.faster");
        let status = match (&enabled, on) {
          (Err(why), _) => Some(why.clone()),
          (Ok(()), Some(on)) if *a == "run.play" => Some(if on { "running" } else { "paused" }.to_string()),
          (Ok(()), Some(on)) => Some(if on { "on" } else { "off" }.to_string()),
          (Ok(()), None) if speed => Some(match self.asked {
            Asked::Max => "as fast as the frames allow".to_string(),
            _ => self.asked_words(),
          }),
          (Ok(()), None) => None,
        };
        v.push(Tool {
          kind: k,
          action: r.action.clone(),
          label: r.label.clone(),
          icon: if playing { "pause".into() } else { r.icon.clone() },
          key: r.key.clone(),
          on,
          rate: enabled.is_ok() && (speed || *a == "run.max"),
          enabled,
          status,
        });
      }
    }
    v
  }

  /// The keys panel: a group's second keys while it is open, else while Alt is held the keys
  /// of the place the focus is in.
  pub fn keys_panel(&self) -> Option<(String, Vec<KeyCap>)> {
    if let Some(g) = self.group {
      let caps = self.keymap.seconds(g).into_iter().map(|(k, _, r)| KeyCap { key: key_name(k), label: r.label.clone(), icon: r.icon.clone() }).collect();
      return Some((format!("{}, then:", g.name()), caps));
    }
    if self.alt {
      let place = self.place();
      let mut caps: Vec<KeyCap> = self
        .keymap
        .singles(place)
        .into_iter()
        .map(|(k, m, r)| {
          let mut key = key_name(k);
          if m.shift {
            key = format!("Shift+{key}");
          }
          if m.ctrl {
            key = format!("Ctrl+{key}");
          }
          KeyCap { key, label: r.label.clone(), icon: r.icon.clone() }
        })
        .collect();
      for g in Group::ALL {
        if place != Place::Text {
          caps.push(KeyCap { key: key_name(Key::Char(g.letter())), label: format!("{}…", g.name()), icon: String::new() });
        }
      }
      let where_ = match place {
        Place::Viewport => "the viewport",
        Place::Panel => "a panel",
        Place::Visual => "a visual",
        Place::Text => "a text field",
        Place::Settings => "the settings window",
      };
      return Some((format!("Keys for where the focus is: {where_}"), caps));
    }
    None
  }

  /// The scene the chrome is built from.
  pub fn scene(&self) -> Scene {
    let step = self.drawer_step();
    let current = self.doc.path.clone();
    let drawer = self
      .drawer_rows(step)
      .into_iter()
      .map(|row| {
        let h = self.library.headers.get(&row.path);
        DrawerLine {
          rule: h.and_then(|h| h.rule.clone()),
          size: h.and_then(|h| h.size),
          population: h.and_then(|h| h.population),
          current: current.as_ref() == Some(&row.path),
          row,
        }
      })
      .collect();
    let palette = self.palette.as_ref().map(|p| {
      let prompt = match &p.mode {
        palette::Mode::Commands => "Find a command".to_string(),
        palette::Mode::Value { action, ask } => format!("{}: {}", self.keymap.row(action).map_or(action.as_str(), |r| r.label.trim_end_matches('…')), ask.prompt()),
      };
      (prompt, p.text.clone(), self.palette_rows(), p.selected)
    });
    let message = self.message.as_ref().map(|m| (m.text(), matches!(m, Message::Refusal(_))));
    let settings = self.settings_window.as_ref().map(|w| SettingsScene {
      section: w.section,
      focused: w.focused,
      sub: w.sub,
      typing: w.typing.clone(),
      sections: pages::Section::all().into_iter().map(|p| (p, self.page(p))).collect(),
    });
    let card = if self.card {
      let f = self.layout.free;
      let s = self.scale;
      light::card((f.min.x * s, f.min.y * s, f.width() * s, f.height() * s))
        .into_iter()
        .filter(|p| p.label)
        .map(|p| (egui::Rect::from_min_size(pos2(p.rect[0] / s, p.rect[1] / s), vec2(p.rect[2] / s, p.rect[3] / s)), format!("{} nits", values::group(p.nits as u64))))
        .collect()
    } else {
      Vec::new()
    };
    Scene {
      size: self.size,
      scale: self.scale,
      layout: self.layout.clone(),
      title: self.doc.name.clone(),
      menus: self.menus(),
      tools: self.tools(),
      rate: self.session.status().rate,
      focus: self.focus,
      focus_mark: self.focus_mark(),
      readout: self.readout_words(),
      drawer,
      drawer_selected: self.library.selected,
      drawer_filter: self.library.filter.clone(),
      drawer_typing: self.library.typing,
      drawer_rules: self.settings.drawer.rules,
      drawer_sort: self.library.sort,
      drawer_ready: self.library_ready(),
      rules: self.rules_scene(),
      buttons: PanelId::all().filter(|&p| self.buttons_shown(p)).collect(),
      chains: if self.settings.pointer_off { Vec::new() } else { self.chains() },
      seams: self.drag.as_ref().map(|d| d.seams.clone()).unwrap_or_default(),
      palette,
      keys_panel: self.keys_panel(),
      message,
      nothing: self.nothing(),
      hints: self.hints.clone(),
      pointer_off: self.settings.pointer_off,
      settings,
      moving: self.moving.as_ref().map(|m| m.0),
      dragging: self.drag.as_ref().map(|g| g.panel),
      linking: self.linking,
      closed: self.layout.closed().collect(),
      clean: self.clean,
      key_shown: self.key_shown.as_ref().map(|(k, t)| (k.clone(), (1.0 - (self.now - t) / saver::KEY_SHOWN).clamp(0.0, 1.0) as f32)),
      saver_name: self.saver_name(),
      show: self.show_drawn(),
      card,
      console: self.console_scene(),
      instruments: self.instruments().into_iter().map(|(k, _)| k).collect(),
      probe: self.probe_lines().into_iter().map(|(k, _)| k).collect(),
      copy: self.copy.clone(),
      frame_ms: (self.frame_interval.as_secs_f64() * 1e3) as f32,
      log: if matches!(self.settings.board.panel(PanelId::Log).shown, Shown::Open | Shown::Max | Shown::Undocked) {
        self.log_lines(400).into_iter().map(|(_, l)| l).collect()
      } else {
        Vec::new()
      },
      log_kinds: super::probe::KINDS.iter().map(|&k| (super::probe::kind_name(k), !self.settings.probe.log_hidden.iter().any(|h| h == super::probe::kind_name(k)))).collect(),
      rates: self.probe.rates.iter().map(|&(g, f)| (g as f32, f as f32)).collect(),
      tile: self.probe.tile.as_ref().filter(|t| t.cells.len() == 64 * 64).map(|t| TileScene {
        x: t.x,
        y: t.y,
        cells: t.cells.clone(),
        palette: super::palette_of(&self.doc.rule),
        cursor: self.under_cursor.map(|c| c.0),
        strips: t.strips,
      }),
      dial: self.layout.there().iter().any(|b| b.id == PanelId::Dial && matches!(b.shown, Shown::Open | Shown::Max)).then(|| self.dial_scene()),
      empties: self.visuals.empties.clone(),
      sel_lead: self.sel_lead(),
      word_lead: self.word_lead(),
      padlocks: self.padlocks(),
      aim: self.aim,
      stills: self.stills(),
      prints: self.print_marks(),
      reading: self.marks.read.as_ref().map(|r| ReadScene { panel: PanelId::Vis(r.vis), text: r.mark.reading.text(), picks: r.mark.thing.is_some() }),
      engine_rows: self.visuals.engine_rows.clone(),
    }
  }

  /// What of the dial stands: the engine of the last stride (before the first, the holder), and
  /// the speed asked.
  pub fn dial_scene(&self) -> DialScene {
    let st = self.session.status();
    let engine = st.engine.unwrap_or(st.holder);
    let (asked, asked_words) = match self.asked {
      Asked::PerSecond(e) => (Some(dial_share(2f64.powi(e))), format!("asked: 2^{e}")),
      Asked::Max => (Some(1.0), "asked: max".to_string()),
      Asked::Stride(k) => (None, format!("asked: 2^{k} a frame")),
    };
    DialScene {
      engine: engine.name().to_string(),
      engine_colour: engine_colour(engine),
      asked,
      asked_words,
      ask: self.asked,
      room: DialRoom::of(st.rate, self.probe.log.shown_rate(self.now)),
      circuit: self.dial_circuit(&st),
    }
  }

  /// The dial's circuit as the status has it: which engines race, which the rule or the machine
  /// leaves out (as last read, `probe.engine`), the hold, the engine that holds the state.
  pub fn dial_circuit(&self, st: &Status) -> Circuit {
    let engines = ghl::RACE_ENGINES
      .iter()
      .map(|&k| {
        // (an engine left out of the race at its breaker is not the rule's or the machine's doing)
        let off = self.probe.engines.as_ref().and_then(|v| v.iter().find(|(e, _)| *e == k)).and_then(|(_, r)| r.as_ref().err()).filter(|w| w.as_str() != ghl::LEFT_OUT).cloned();
        CircuitEngine { kind: k, off, member: !st.left_out.contains(&k) }
      })
      .collect();
    Circuit { engines, held: st.held, holder: st.holder }
  }

  /// The console's lamps, island by island, and the legend of the overlays shown.
  pub fn console_scene(&self) -> ConsoleScene {
    let mut lamps = Vec::new();
    for (i, ov) in self.every_overlay().into_iter().enumerate() {
      let key = ov.action().and_then(|a| self.keymap.row(a)).and_then(|r| r.key.clone()).filter(|k| !k.is_empty());
      lamps.push(LampScene {
        ov,
        action: ov.action(),
        name: super::overlays::ov_name(self, ov),
        word: ov.word(),
        icon: ov.icon(),
        colour: ov.colour(),
        on: self.overlays.on(ov),
        key,
        index: i.min(255) as u8,
        disabled: self.overlay_disabled(ov),
        over: self.overlays.cost(ov).is_some_and(|c| c.n > 0 && c.total() > self.frame_interval.as_secs_f64() * 1e3),
      });
    }
    let frame = self.session.frame();
    let legend =
      self.overlays.list.iter().map(|o| (o.ov.colour(), super::overlays::ov_name(self, o.ov), self.legend(o.ov, &frame).into_iter().next().unwrap_or_default(), o.ov.among())).collect();
    let visuals = crate::compose::kit::hive()
      .lamps
      .iter()
      .filter(|l| !l.action)
      .map(|l| {
        let vis = crate::vis::VisId::of_item(&l.key);
        let act = (l.key == super::vis_results::AGAIN).then_some("vis.again");
        let on = vis.is_some_and(|v| self.vis_on(v)) || act.is_some() && self.timing_as_benchmark();
        let disabled = match vis {
          Some(v) if !on => self.vis_disabled(v),
          None if act.is_none() => Some("the program does not draw it yet".to_string()),
          _ => None,
        };
        VisLampScene { item: &l.key, vis, act, on, disabled }
      })
      .collect();
    ConsoleScene { lamps, visuals, legend, legend_on: self.settings.overlays.legend }
  }

  /// What the renderer writes at this frame: the readout's numbers from the frame it is drawn
  /// over and the status of that moment.
  pub fn dynamic(&self, frame: &Frame, st: &Status) -> Dynamic {
    self.dynamic_in(frame, st, &self.levels())
  }

  /// Where the reticle is, in device pixels, and the side of the cell it is about: a cell cursor that is seen or, with that out of view or
  /// under a panel, none, in the middle (the universe's focus is marked wherever the cursor was left).
  pub(super) fn reticle_px(&self) -> (f64, f64, f32) {
    let (w, h) = self.viewport_px();
    let seen = |x: f64, y: f64| x >= 0.0 && y >= 0.0 && x < w && y < h && (self.layout.corner.is_some() || self.cells_under(pos2(x as f32, y as f32) / self.scale));
    match self.cursor.map(|(x, y)| self.view.pixel_of(w, h, x, y)).filter(|&(x, y)| seen(x, y)) {
      Some((x, y)) => (x, y, (1.0 / self.view.scale.cells_per_px()).max(1.0) as f32),
      None => {
        let (x, y) = self.middle_px();
        (x.round(), y.round(), 0.0)
      }
    }
  }

  /// [`App::dynamic`] for a window lit at `lv`: the main one's levels, or those of a panel in a window of its own
  /// ([`App::panel_lighting`]).
  pub fn dynamic_in(&self, frame: &Frame, st: &Status, lv: &super::light::Levels) -> Dynamic {
    let mut slots = vec![(Slot::Generation, values::generation(frame.generation))];
    if let Some(t) = self.doc.tick {
      let since = frame.generation.saturating_sub(st.origin);
      slots.push((Slot::Ticks, format!("{} ticks + {}", values::group(since / t), since % t)));
    }
    slots.push((Slot::Had, format!("{} had", values::rate(st.rate))));
    // (a speed's tool's tip, where one is up: the rate had as the dial says it)
    let (digits, power) = dial_figure(st.rate);
    slots.push((Slot::TipRate, power.map_or(format!("{digits} generations a second had"), |e| format!("{digits} × 10^{e} generations a second had"))));
    slots.push((Slot::Fps, format!("{:.0} fps", st.frame_rate)));
    // the readout's caption: the population, where it is shown, and the scale
    slots.push((
      Slot::Population,
      if self.settings.readout.population { format!("population {} · {}", values::group(st.population), self.scale_words()) } else { self.scale_words() },
    ));
    slots.push((Slot::Engine, st.engine.map_or(String::new(), |e| e.name().to_string())));
    slots.push((Slot::RunTime, format!("{:.1} s since the start", (self.now - self.started).max(0.0))));
    for (v, e) in &self.visuals.empties {
      if e.why.kind() == crate::nodata::Kind::Coming {
        slots.push((Slot::Waits(*v), ((self.now.max(0.0) * 8.0) as usize % 4).to_string()));
      }
    }
    match self.background_words(st) {
      Some(b) => {
        slots.push((Slot::Background, b));
        slots.push((Slot::Spin, self.spin_quarter().to_string()));
      }
      // where the line has the file's name's place, it shows the name while nothing runs
      None if self.layout.strip.background && !self.layout.strip.file_name => slots.push((Slot::Background, self.doc.name.clone())),
      None => {}
    }
    if let Some(Message::Work { done, total, .. }) = &self.message {
      if *total > 0 {
        slots.push((Slot::Progress, format!("{} of {}", values::group(*done), values::group(*total))));
      }
    }
    let (w, h) = self.viewport_px();
    let focus = self.focus_mark() == Some(Focus::Universe);
    let c = (1.0 / self.view.scale.cells_per_px()).max(1.0);
    let cursor = self.cursor.filter(|_| !self.card).map(|(x, y)| {
      let (px, py) = self.view.pixel_of(w, h, x, y);
      // the word: the 32 cells of the row the engines hold as one, the cursor's among them
      let x0 = x.div_euclid(32) * 32;
      let (wl, _) = self.view.pixel_of(w, h, x0, y);
      let (wr, _) = self.view.pixel_of(w, h, x0.saturating_add(31), y);
      let left = (wl - c / 2.0).min(px - c / 2.0);
      let right = (wr + c / 2.0).max(px + c / 2.0);
      CursorMark {
        cell: [(px - c / 2.0) as f32, (py - c / 2.0) as f32, c as f32, c as f32],
        word: [left as f32, (py - c / 2.0) as f32, (right - left) as f32, c as f32],
      }
    });
    let reticle = focus.then(|| {
      let turn = ((self.played * 8.0).floor() / 8.0).rem_euclid(360.0) as f32;
      let (x, y, cell) = self.reticle_px();
      Reticle { at: [x as f32, y as f32], cell, turn }
    });
    let rulers = (!self.clean && !self.card && self.layout.corner.is_none()).then(|| {
      let least = RULER_STEP * self.scale as f64;
      let ticks = |vertical: bool| {
        let (step, ticks) = self.view.ticks(if vertical { h } else { w }, vertical, least);
        ticks.into_iter().map(|(n, px, long)| Tick { px: px as f32, label: long.then(|| ruler_label(n, step)) }).collect()
      };
      Rulers { top: ticks(false), left: ticks(true) }
    });
    let shown = |id: PanelId| matches!(self.settings.board.panel(id).shown, Shown::Open | Shown::Max | Shown::Undocked);
    // the frame strip's numbers, as last worked out for the panels that show them
    let fs = self.probe.stats.map_or_else(|| self.frame_stats(), |s| s.1);
    if shown(PanelId::Engines) {
      for (i, (k, v)) in self.instruments_of(st, frame.generation, &fs).into_iter().enumerate() {
        // the frames shown a second follow from the frames presented: never itself a reason to
        // draw (it would be one at every frame)
        let slot = if k == FRAMES_A_SECOND { Slot::FrameStat(8) } else { Slot::Instrument(i.min(255) as u8) };
        slots.push((slot, v));
      }
    }
    let mut swatch = None;
    if shown(PanelId::Probe) {
      let (v, s) = self.probe_slots();
      slots.extend(v);
      swatch = s;
    }
    let mut strip = None;
    if shown(PanelId::Frames) || shown(PanelId::Engines) {
      let last = self.probe.log.frames.back().map_or(0.0, |p| p.late_ms);
      slots.push((Slot::FrameStat(0), format!("{last:.2} ms")));
      slots.push((Slot::FrameStat(1), format!("median {:.2} ms", fs.median)));
      slots.push((Slot::FrameStat(2), format!("p99 {:.2} ms", fs.p99)));
      slots.push((Slot::FrameStat(3), format!("worst {:.2} ms", fs.worst)));
      // the numbers alone, for the line "99 % within … ms · worst … ms"
      slots.push((Slot::FrameStat(6), values::four(fs.p99 as f64)));
      slots.push((Slot::FrameStat(7), values::four(fs.worst as f64)));
      slots.push((
        Slot::FrameStat(4),
        format!("{} late of {} in {:.0} s; {} shown a second", fs.late, values::group(fs.frames as u64), self.settings.probe.strip_secs, fs.shown_rate),
      ));
      let causes: Vec<String> = self.probe.log.causes.iter().map(|(c, n)| format!("{} {}", values::group(*n), c.words())).collect();
      slots.push((
        Slot::FrameStat(5),
        if self.probe.log.late_total == 0 {
          "no frame late yet".to_string()
        } else {
          format!("late since the start: {}{}", values::group(self.probe.log.late_total), if causes.is_empty() { String::new() } else { format!(": {}", causes.join(", ")) })
        },
      ));
      if shown(PanelId::Frames) {
        let late = self.late_ms();
        // (the chart's upper line is twice the display's interval: the lateness that is late)
        strip = Some(Strip { bars: self.frame_bars(600).into_iter().map(|(ms, c)| (ms, c.map(|c| c.colour()))).collect(), late_ms: late, top_ms: late });
      }
    }
    if shown(PanelId::Console) {
      for (i, o) in self.overlays.list.iter().enumerate() {
        let line = self.legend(o.ov, frame).into_iter().nth(1).unwrap_or_default();
        slots.push((Slot::Legend(i.min(255) as u8), line));
      }
      for (i, ov) in self.every_overlay().into_iter().enumerate() {
        // (under each lamp: its cost a frame where it was measured, a dash where not)
        let text = match self.overlays.cost(ov).filter(|c| c.n > 0) {
          Some(c) if self.overlay_disabled(ov).is_none() => cost_ms(c.total()),
          _ => "–".to_string(),
        };
        slots.push((Slot::Cost(i.min(255) as u8), text));
      }
    }
    let mut dial = None;
    if shown(PanelId::Dial) {
      let full = self.layout.panel(PanelId::Dial).is_some_and(|b| b.step >= 1);
      let (digits, power) = dial_figure(st.rate);
      slots.push((Slot::DialRate, power.map_or(digits.clone(), |_| format!("{digits} × 10"))));
      if let Some(e) = power {
        slots.push((Slot::DialPower, e.to_string()));
      }
      slots.push((Slot::DialFps, format!("{:.0}", fs.shown_rate)));
      let engine = st.engine.unwrap_or(st.holder);
      // (the inner ring from the second step)
      let held = if full {
        (0..HELD_KEPT).map(|i| (i + self.holders.len()).checked_sub(HELD_KEPT).and_then(|k| self.holders.get(k)).map(|&h| (engine_colour(h), h == st.holder))).collect()
      } else {
        Vec::new()
      };
      dial = Some(DialDraw {
        had: dial_drawn(dial_share(st.rate)),
        first: self.first_rate.map(|f| dial_drawn(dial_share(f))),
        engine: engine_colour(engine),
        held,
        turn: dial_turn(self.dial_turned),
        light: if self.settings.dial.needle_glows { self.vis_light(lv).lit } else { 1.0 },
        current: (full && st.running).then(|| {
          let c = self.dial_circuit(st);
          // (to a 48th of the way between two sparks, a quarter of a pixel; the pulse to a 60th of
          // its second)
          let flow = ((self.now / ghl_flow_seconds()).rem_euclid(1.0) * 48.0).floor() as f32 / 48.0;
          let t = ((self.played - self.holders_at).clamp(0.0, 1.0) * 60.0).floor() as f32 / 60.0;
          Current {
            fed: c.fed(),
            held: c.held.map(Circuit::index),
            holder: Circuit::index(c.holder),
            colour: engine_colour(c.holder),
            flow,
            pulse: (t < crate::compose::dial::circuit::PULSE_RUN).then_some(t),
            light: self.vis_light(lv).lit,
          }
        }),
      });
    }
    if let Some(far) = self.nothing_said.as_ref().and_then(|_| self.lost()?.far) {
      slots.push((Slot::Lost, far));
    }
    let held = if self.clean || self.card { Vec::new() } else { self.held_places().into_iter().filter_map(|(l, shut)| self.held_mark(l, shut)).collect() };
    let lit = self.vis_light(lv).lit;
    let marks = Marked { cursor, reticle, rulers, held, cells: self.cell_marks(), away: self.away_marks() };
    Dynamic { slots, marks, lit, strip, swatch, dial }
  }
}

/// The seconds a spark of the dial's current takes to move to where the next stood.
fn ghl_flow_seconds() -> f64 {
  crate::compose::dial::circuit::FLOW_SECONDS as f64
}

/// A cost a frame in milliseconds, in six characters at most: "0.34ms", "12.5ms", "125ms".
pub fn cost_ms(ms: f64) -> String {
  match ms {
    m if m < 9.995 => format!("{m:.2}ms"),
    m if m < 99.95 => format!("{m:.1}ms"),
    m => format!("{m:.0}ms"),
  }
}

impl App {
  /// Selection drawn as the main window's drawing has it, where it is ([`SelLead`]): from its
  /// panel and the rectangle its data show, placed by the view.
  pub fn sel_lead(&self) -> Option<SelLead> {
    use crate::vis::VisId;
    let b = self.layout.panel(PanelId::Vis(VisId::Selection)).filter(|b| b.shown == Shown::Open && !self.clean && !self.hidden(b.id))?;
    if !crate::compose::vis::sel::is_drawn(VisId::Selection, b.step, b.rect.size()) {
      return None;
    }
    let got = self.shown_of(VisId::Selection).0?;
    let d = got.data.downcast_ref::<super::vis_eng::CellsData>()?;
    let r = d.sel.as_ref()?.rect;
    let picture = crate::compose::vis::sel::drawn_target(b.rect, r.w, r.h, self.scale);
    // where the universe shows it: from its first cell's corner to its last's, in points
    let (w, h) = self.viewport_px();
    let c = 1.0 / self.view.scale.cells_per_px();
    let (ax, ay) = self.view.pixel_of(w, h, r.x, r.y);
    let (bx, by) = self.view.pixel_of(w, h, r.x.saturating_add(r.w as i64 - 1), r.y.saturating_add(r.h as i64 - 1));
    let s = self.scale as f64;
    let on = egui::Rect::from_min_max(egui::pos2(((ax - c / 2.0) / s) as f32, ((ay - c / 2.0) / s) as f32), egui::pos2(((bx + c / 2.0) / s) as f32, ((by + c / 2.0) / s) as f32));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2((w / s) as f32, (h / s) as f32));
    let on_screen = (on.is_finite() && screen.intersects(on)).then_some(on);
    Some(SelLead { picture, on_screen, held: self.lock_of(VisId::Selection).is_some() })
  }

  /// Where the viewport shows the cells a panel is locked on: the pixels whose middles are in them,
  /// as the cells are drawn; none where none of them is in the viewport (in the window, under its
  /// strip).
  pub(super) fn held_mark(&self, l: crate::board::Lock, shut: bool) -> Option<HeldMark> {
    let (w, h) = self.viewport_px();
    let c = 1.0 / self.view.scale.cells_per_px();
    let (ax, ay) = self.view.pixel_of(w, h, l.x, l.y);
    let edge = |mid: f64, cells: u64| (((mid - c / 2.0) - 0.5).ceil(), ((mid - c / 2.0 + cells as f64 * c) - 0.5).ceil());
    let ((x0, x1), (y0, y1)) = (edge(ax, l.w), edge(ay, l.h));
    let strip = if self.layout.corner.is_some() { 0.0 } else { (crate::layout::STRIP * self.scale) as f64 };
    if x1 < 0.0 || y1 < strip || x0 > w || y0 > h {
      return None;
    }
    // (an end far outside the window is as well a little outside it: the sizes stay a float's)
    let near = |v: f64, most: f64| v.clamp(-4096.0, most + 4096.0) as f32;
    Some(HeldMark { x0: near(x0, w), y0: near(y0, h), x1: near(x1, w), y1: near(y1, h), shut })
  }
}
