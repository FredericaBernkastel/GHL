//! The overlays (ui/spec.html, Overlays): what an engine holds, drawn over the cells it holds it
//! about. The state is a list, in the order they are drawn, each with the strength of its fills;
//! the session is asked for the engine's overlays in it (`Session::set_overlays`) and hands each
//! frame's layers back with the frame; the changed cells are the renderer's own, from the two
//! frames it has. A set of the list is kept under a digit.

use std::{
  collections::BTreeMap,
  sync::{Arc, Mutex},
};

use ghl::live::{Layer, Mark, Overlay, View};
use serde::{Deserialize, Serialize};

use super::*;

/// The strength of a fill as shipped: a quarter, so that the cells under it keep their light.
pub const FILL: f32 = 0.25;
/// The most the fills of every overlay together take of a cell's light: the cells keep half.
pub const FILLS_MOST: f32 = 0.5;
/// The levels of the quadtree that can be looked at: from the smallest base tile's up.
pub const LEVELS: std::ops::RangeInclusive<u32> = 3..=30;
/// The digits a set is kept under.
pub const SETS: usize = 9;

/// An overlay of the program: the engine's, the interface's own (the changed cells), or one a
/// person made (by a mapping in the settings, or by a function in a build of their own).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Ov {
  Bbox,
  Tiles,
  Events,
  Nodes,
  Gpu,
  Outcomes,
  Changed,
  /// the visuals drawn over the cells (ui/spec.html, Visuals: where a visual is drawn): the GPU's
  /// last epoch, each tile by the dispatches that stepped it (`viseng.epoch`), and the rectangle
  /// each dispatch had to cover (`viseng.cone`). Opened by name as visuals are, not from the
  /// console's lamps of the overlays
  Epoch,
  Cone,
  /// one's own: a mapping of the settings (`OverlaySettings::own`), by its index
  Own(u8),
  /// one's own: a function a build of one's own registered (`AppConfig::own_overlays`), by its index
  Built(u8),
}

impl Ov {
  /// Whose words its legend is in: a tile of the GPU's grid is not one of plain cells.
  pub fn among(self) -> crate::terms::Among {
    match self {
      Ov::Gpu | Ov::Epoch | Ov::Cone => crate::terms::Among::Gpu,
      Ov::Nodes | Ov::Outcomes => crate::terms::Among::Memo,
      _ => crate::terms::Among::All,
    }
  }

  pub const BUILT_IN: [Ov; 7] = [Ov::Bbox, Ov::Tiles, Ov::Events, Ov::Nodes, Ov::Gpu, Ov::Outcomes, Ov::Changed];

  /// Its action in the key table.
  pub fn action(self) -> Option<&'static str> {
    Some(match self {
      Ov::Bbox => "overlay.bbox",
      Ov::Tiles => "overlay.tiles",
      Ov::Events => "overlay.events",
      Ov::Nodes => "overlay.nodes",
      Ov::Gpu => "overlay.gpu",
      Ov::Outcomes => "overlay.outcomes",
      Ov::Changed => "overlay.changed",
      Ov::Epoch | Ov::Cone | Ov::Own(_) | Ov::Built(_) => return None,
    })
  }
  pub fn of_action(a: &str) -> Option<Ov> {
    Ov::BUILT_IN.into_iter().find(|o| o.action() == Some(a))
  }
  /// The overlay a visual drawn over the cells is: opened by name as the visuals are, turned on
  /// and off with no panel of its own (ui/spec.html, Visuals: where a visual is drawn).
  pub fn over_cells(id: crate::board::PanelId) -> Option<Ov> {
    match id {
      crate::board::PanelId::Vis(v) => match v {
        crate::vis::VisId::Epoch => Some(Ov::Epoch),
        crate::vis::VisId::LightCone => Some(Ov::Cone),
        crate::vis::VisId::Quadtree => Some(Ov::Nodes),
        crate::vis::VisId::Computed => Some(Ov::Outcomes),
        _ => None,
      },
      _ => None,
    }
  }
  /// The name of a built-in overlay, as the table of the overlays has it.
  pub fn builtin_name(self) -> &'static str {
    match self {
      Ov::Bbox => "Box of the live cells",
      Ov::Tiles => "Tiles and strips",
      Ov::Events => "Events",
      Ov::Nodes => "Nodes by ID",
      Ov::Gpu => "The GPU's grid",
      Ov::Outcomes => "Hit or missed",
      Ov::Changed => "Changed cells",
      Ov::Epoch => "Epoch",
      Ov::Cone => "Light cone",
      Ov::Own(_) | Ov::Built(_) => "One's own",
    }
  }
  /// The lamp's word, under its pictogram.
  pub fn word(self) -> &'static str {
    match self {
      Ov::Bbox => "Box",
      Ov::Tiles => "Tiles",
      Ov::Events => "Events",
      Ov::Nodes => "Nodes",
      Ov::Gpu => "Grid",
      Ov::Outcomes => "Hits",
      Ov::Changed => "Changed",
      Ov::Epoch => "Epoch",
      Ov::Cone => "Cone",
      Ov::Own(_) | Ov::Built(_) => "Own",
    }
  }
  pub fn icon(self) -> &'static str {
    match self {
      Ov::Bbox => "square-dashed",
      Ov::Tiles => "layout-grid",
      Ov::Events => "zap",
      Ov::Nodes => "network",
      Ov::Gpu => "gpu",
      Ov::Outcomes => "target",
      Ov::Changed => "diff",
      Ov::Epoch => "grid-3x3",
      Ov::Cone => "triangle",
      Ov::Own(_) => "square-function",
      Ov::Built(_) => "file-code",
    }
  }
  /// The island of the console its lamp stands in: one word an area.
  pub fn island(self) -> &'static str {
    match self {
      Ov::Bbox | Ov::Changed => "Cells",
      Ov::Tiles | Ov::Events => "Tiles",
      Ov::Nodes | Ov::Outcomes => "Memo",
      Ov::Gpu | Ov::Epoch | Ov::Cone => "GPU",
      Ov::Own(_) | Ov::Built(_) => "Own",
    }
  }
  /// Its colour, sRGB: an engine's overlay is in that engine's colour (ui/spec.html, Overlays: the
  /// rules for the hard cases).
  pub fn colour(self) -> [u8; 3] {
    match self {
      // the interface's own: the holo blue and the accent
      Ov::Bbox => [0x82, 0xBE, 0xE9],
      Ov::Changed => [0x45, 0xE6, 0xD6],
      // the tiles' orange, the events' blue, the recursion's pink, the GPU's vermilion
      Ov::Tiles => [0xE6, 0x9F, 0x00],
      Ov::Events => [0x56, 0xB4, 0xE9],
      Ov::Nodes | Ov::Outcomes => [0xCC, 0x79, 0xA7],
      Ov::Gpu | Ov::Epoch | Ov::Cone => [0xD5, 0x5E, 0x00],
      Ov::Own(_) | Ov::Built(_) => [0xC6, 0xDB, 0xE0],
    }
  }
  /// The name the session's layer has, to find a frame's layer for it.
  pub fn layer_name(self) -> String {
    match self {
      Ov::Bbox => "bounding box".into(),
      Ov::Tiles => "cell tiles".into(),
      Ov::Events => "events".into(),
      Ov::Nodes => "nodes".into(),
      Ov::Gpu => "gpu tiles".into(),
      Ov::Outcomes => "outcomes".into(),
      Ov::Changed => "changed".into(),
      // (the two draw from one layer: the epoch's record, with the marks of the tiles in view)
      Ov::Epoch | Ov::Cone => super::vis_epoch::EPOCH_LAYER.into(),
      Ov::Own(i) => format!("own {i}"),
      Ov::Built(i) => format!("built {i}"),
    }
  }
}

/// An overlay in the list: what it is and the strength of its fills.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct On {
  pub ov: Ov,
  pub strength: f32,
}

/// How an overlay draws (its section of the settings window).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
  /// the strength a fill has when the overlay is turned on
  pub fill: f32,
  /// the width of its lines, in pixels
  pub line: f32,
  /// the scales it is drawn at: from `2^-least` cells a pixel up (0: one cell a pixel); zoomed out
  /// further its marks are averaged into the pixels they fall in
  pub least: i32,
  /// marks: what it marks, where an overlay can mark more than one thing (the tiles' corner
  /// marks for the next generation; the GPU's tiles' flags; the empty nodes)
  pub marks: bool,
}

impl Default for Style {
  fn default() -> Self {
    Style { fill: FILL, line: 1.0, least: 12, marks: true }
  }
}

/// Where an overlay of one's own reads its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnField {
  /// a tile of plain cells: its strips stepped in the last generation (of sixteen)
  TileStrips,
  /// a tile of plain cells: on the list for the next generation (0 or 1)
  TileNext,
  /// a node of the recursion: its ID (equal content, equal number)
  NodeId,
  /// a node of the recursion: whether it is empty (0) or not (1)
  NodeLive,
  /// a cell: its state
  CellState,
}

impl OwnField {
  pub const ALL: [OwnField; 5] = [OwnField::TileStrips, OwnField::TileNext, OwnField::NodeId, OwnField::NodeLive, OwnField::CellState];
  pub fn name(self) -> &'static str {
    match self {
      OwnField::TileStrips => "a tile's strips stepped",
      OwnField::TileNext => "a tile on the next generation's list",
      OwnField::NodeId => "a node's ID",
      OwnField::NodeLive => "a node live or empty",
      OwnField::CellState => "a cell's state",
    }
  }
  /// The range of its number, for the ramp: (least, most), `None` where it is an ID (hashed).
  pub fn range(self) -> Option<(f64, f64)> {
    match self {
      OwnField::TileStrips => Some((0.0, 16.0)),
      OwnField::TileNext | OwnField::NodeLive => Some((0.0, 1.0)),
      OwnField::NodeId => None,
      OwnField::CellState => Some((0.0, 255.0)),
    }
  }
}

/// A colour ramp of an overlay of one's own: from one colour to another, sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ramp {
  /// the dark of the universe to the accent
  Accent,
  /// blue to orange, through grey: the paper's diverging ramp
  Diverging,
  /// the engines' pink to the tiles' orange
  Engines,
}

impl Ramp {
  pub const ALL: [Ramp; 3] = [Ramp::Accent, Ramp::Diverging, Ramp::Engines];
  pub fn name(self) -> &'static str {
    match self {
      Ramp::Accent => "dark to the accent",
      Ramp::Diverging => "blue, grey, orange",
      Ramp::Engines => "pink to orange",
    }
  }
  /// The colour at `t` in 0..=1, sRGB, in what is being drawn: the accent is that one's.
  pub fn at(self, t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: [u8; 3], b: [u8; 3], t: f32| [0, 1, 2].map(|k| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t).round() as u8);
    match self {
      Ramp::Accent => {
        let a = crate::compose::theme::Ink::accent();
        mix([0x0F, 0x23, 0x30], [a.r(), a.g(), a.b()], t)
      }
      Ramp::Diverging => {
        if t < 0.5 {
          mix([0x56, 0xB4, 0xE9], [0x8F, 0xA9, 0xC9], t * 2.0)
        } else {
          mix([0x8F, 0xA9, 0xC9], [0xE6, 0x9F, 0x00], t * 2.0 - 1.0)
        }
      }
      Ramp::Engines => mix([0xCC, 0x79, 0xA7], [0xE6, 0x9F, 0x00], t),
    }
  }
}

/// An overlay of one's own, made in the settings: a field mapped to a ramp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnOverlay {
  pub name: String,
  pub field: OwnField,
  pub ramp: Ramp,
  /// the level of the nodes read, for a node's field
  pub level: u32,
}

/// The overlays' settings: each one's style, the sets kept under a digit, one's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
  pub styles: Vec<(Ov, Style)>,
  /// the sets, under the digits 1 to 9
  pub sets: BTreeMap<u8, Vec<On>>,
  pub own: Vec<OwnOverlay>,
  /// the level of the nodes the nodes' overlay outlines, as a power of two of cells a side
  pub nodes_level: u32,
  /// the legend beside the console's lamps (`overlay.legend`)
  pub legend: bool,
}

impl Default for OverlaySettings {
  fn default() -> Self {
    OverlaySettings { styles: Vec::new(), sets: BTreeMap::new(), own: Vec::new(), nodes_level: 5, legend: false }
  }
}

impl OverlaySettings {
  pub fn style(&self, ov: Ov) -> Style {
    self.styles.iter().find(|(o, _)| *o == ov).map_or_else(Style::default, |(_, s)| *s)
  }
  pub fn style_mut(&mut self, ov: Ov) -> &mut Style {
    if !self.styles.iter().any(|(o, _)| *o == ov) {
      self.styles.push((ov, Style::default()));
    }
    &mut self.styles.iter_mut().find(|(o, _)| *o == ov).expect("just added").1
  }
}

/// A function of a build of one's own that makes an overlay's layer, with its name
/// (`Overlay::Custom` as the library has it).
#[derive(Clone)]
pub struct BuiltOverlay {
  pub name: String,
  pub f: ghl::live::LayerFn,
}

impl std::fmt::Debug for BuiltOverlay {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "BuiltOverlay({})", self.name)
  }
}

/// What an overlay is drawn with: its place in the list and how it draws.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayDraw {
  pub ov: Ov,
  /// the session's layer it is drawn from
  pub layer: String,
  /// its colour, sRGB
  pub colour: [u8; 3],
  /// its fills' strength, the fills of every overlay together already held to half a cell's light
  pub fill: f32,
  /// its lines' width in device pixels
  pub line: f32,
  /// the farthest zoomed out its marks are drawn one by one: `2^least` cells a pixel
  pub least: i32,
  /// whether it draws its secondary marks (see the overlay's settings)
  pub marks: bool,
  /// the epochs' overlays: the record their replay is of, and the dispatch it shows now (`None`:
  /// the whole epoch)
  pub replay: Option<(u64, Option<usize>)>,
  /// for one's own made in the settings: the ramp its number is drawn in, and whether the number
  /// is an ID (hashed to a tint)
  pub ramp: Option<(Ramp, bool)>,
  /// how much of it is drawn: all of it (1), but for one that comes or goes (`vis.show`)
  pub alpha: f32,
}

/// What an overlay cost in the last frames that had it, measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cost {
  /// on the session's thread, to make its layer (ms)
  pub session: f64,
  /// on the frames' thread, to turn its marks into what is drawn (ms)
  pub frames: f64,
  /// the frames it was measured over
  pub n: u32,
  /// every measure since it was first on, summed: (session ms, its count, drawing ms, its count)
  pub totals: (f64, u64, f64, u64),
}

impl Cost {
  pub fn total(&self) -> f64 {
    self.session + self.frames
  }
  /// A measure taken into the running mean of the last frames.
  pub fn add(&mut self, session: f64, frames: f64) {
    let k = (self.n.min(15) + 1) as f64;
    self.session += (session - self.session) / k;
    self.frames += (frames - self.frames) / k;
    self.n = self.n.saturating_add(1);
  }
  /// A layer's time on the session's thread, measured with its frame.
  pub fn add_session(&mut self, ms: f64) {
    let f = self.frames;
    self.add(ms, f);
    self.totals.0 += ms;
    self.totals.1 += 1;
  }
  /// What the frames' thread took to draw it, measured with a frame.
  pub fn add_frames(&mut self, ms: f64) {
    let s = self.session;
    self.add(s, ms);
    self.totals.2 += ms;
    self.totals.3 += 1;
  }
  /// The means of every measure since it was first on: (session ms, drawing ms).
  pub fn means(&self) -> (f64, f64) {
    (self.totals.0 / self.totals.1.max(1) as f64, self.totals.2 / self.totals.3.max(1) as f64)
  }
}

/// The overlays' state in the interface: the list shown, the costs measured.
#[derive(Clone, Debug, Default)]
pub struct Overlays {
  pub list: Vec<On>,
  pub costs: Vec<(Ov, Cost)>,
  /// functions of a build of one's own, from the platform
  pub built: Vec<BuiltOverlay>,
  /// the frame whose layers' times were last taken into the costs
  pub costed: u64,
}

impl Overlays {
  pub fn on(&self, ov: Ov) -> bool {
    self.list.iter().any(|o| o.ov == ov)
  }
  pub fn cost(&self, ov: Ov) -> Option<Cost> {
    self.costs.iter().find(|(o, _)| *o == ov).map(|c| c.1)
  }
  pub fn cost_mut(&mut self, ov: Ov) -> &mut Cost {
    if !self.costs.iter().any(|(o, _)| *o == ov) {
      self.costs.push((ov, Cost::default()));
    }
    &mut self.costs.iter_mut().find(|(o, _)| *o == ov).expect("just added").1
  }
  /// The factor every fill is drawn with: the fills together, each as much as `drawn` says there is
  /// of it, take no more than half of a cell's light (ui/spec.html, Overlays: over the cells, never
  /// instead of them).
  pub fn fill_factor(&self, drawn: impl Fn(Ov) -> f32) -> f32 {
    let sum: f32 = self.list.iter().map(|o| o.strength.max(0.0) * drawn(o.ov)).sum();
    if sum <= FILLS_MOST {
      1.0
    } else {
      FILLS_MOST / sum
    }
  }
}

/// The hue of the accent in what is being drawn, in degrees.
pub fn accent_hue() -> f32 {
  controls::Hsv::of(crate::compose::theme::Ink::accent(), Default::default()).h
}

/// A tint for an ID, the same all run long and anywhere: a hue from the ID's hash, kept away from
/// the four engines' hues and the accent's, which is `accent` (ui/spec.html, Overlays: a tint for an ID), sRGB.
pub fn id_tint(id: u64, accent: f32) -> [u8; 3] {
  let mut h = id.wrapping_mul(0x9E37_79B9_7F4A_7C15);
  h ^= h >> 29;
  // hues kept clear: the GPU's vermilion (22°), the tiles' orange (41°), the events' blue (202°),
  // the recursion's pink (326°), the accent (as shipped 174°): thirty degrees around each
  let clear = [22.0, 41.0, 202.0, 326.0, accent];
  let mut hue = (h % 3600) as f32 / 10.0;
  for _ in 0..8 {
    let near = clear.iter().any(|&c| {
      let d = (hue - c).abs();
      d.min(360.0 - d) < 15.0
    });
    if !near {
      break;
    }
    hue = (hue + 31.0) % 360.0;
  }
  let light = 0.55 + ((h >> 12) % 4) as f32 * 0.07;
  hsl(hue, 0.55, light)
}

fn hsl(h: f32, s: f32, l: f32) -> [u8; 3] {
  let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
  let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
  let m = l - c / 2.0;
  let (r, g, b) = match (h / 60.0) as u32 {
    0 => (c, x, 0.0),
    1 => (x, c, 0.0),
    2 => (0.0, c, x),
    3 => (0.0, x, c),
    4 => (x, 0.0, c),
    _ => (c, 0.0, x),
  };
  [r, g, b].map(|v| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// The layer of an overlay of one's own made in the settings: its field read in the view, a mark
/// per tile, node or cell, `value` the number mapped to the ramp.
pub fn own_layer(u: &mut ghl::Universe, view: &View, own: &OwnOverlay, key: String) -> Layer {
  let rect = view.rect();
  let mut marks = Vec::new();
  let mut most = 0u64;
  match own.field {
    OwnField::TileStrips | OwnField::TileNext => {
      for t in u.cell_tiles(rect) {
        let v = match own.field {
          // (the strips stepped are a mask, a bit a strip)
          OwnField::TileStrips => t.stepped.map_or(0, |s| (s.0 & 0xffff).count_ones() as u64),
          _ => t.active as u64,
        };
        most = most.max(v);
        marks.push(Mark { rect: ghl::Rect::new(t.x, t.y, 64, 64), kind: 0, value: v });
      }
    }
    OwnField::NodeId | OwnField::NodeLive => {
      let level = own.level.max(u.base_tile_log2());
      let (tx0, ty0, nx, _) = rect.tiles(level);
      let side = 1u64 << level;
      let ids = u.node_ids(rect, level);
      if ids.len() <= 1 << 20 {
        for (i, &id) in ids.iter().enumerate() {
          let x = (tx0 + (i % nx) as i64) << level;
          let y = (ty0 + (i / nx) as i64) << level;
          let v = if own.field == OwnField::NodeId { id as u64 } else { (id != 0) as u64 };
          most = most.max(v);
          marks.push(Mark { rect: ghl::Rect::new(x, y, side, side), kind: 0, value: v });
        }
      }
    }
    OwnField::CellState => {
      // a cell a mark only where the view is small enough to read: 512 × 512 cells at the most
      if rect.w * rect.h <= 512 * 512 {
        let mut cells = vec![0u8; (rect.w * rect.h) as usize];
        u.read_region(rect, &mut cells);
        for (i, &s) in cells.iter().enumerate() {
          if s != 0 {
            let x = rect.x + (i as u64 % rect.w) as i64;
            let y = rect.y + (i as u64 / rect.w) as i64;
            most = most.max(s as u64);
            marks.push(Mark { rect: ghl::Rect::new(x, y, 1, 1), kind: 0, value: s as u64 });
          }
        }
      }
    }
  }
  let text = vec![format!("{}: {} marks in view, the most {most}; {} from the least to the most", own.name, marks.len(), own.ramp.name())];
  Layer { name: key, marks, text, ..Default::default() }
}

impl App {
  /// The engine's overlays the session is asked for: those of the list it makes, in its order, and
  /// the box of the live cells where the view follows it.
  pub fn engine_overlays(&self) -> Vec<Overlay> {
    let mut v: Vec<Overlay> = Vec::new();
    let level = self.settings.overlays.nodes_level;
    let mut epoch = false;
    for o in &self.overlays.list {
      match o.ov {
        Ov::Bbox => v.push(Overlay::BoundingBox),
        Ov::Tiles => v.push(Overlay::CellTiles),
        Ov::Events => v.push(Overlay::Events),
        Ov::Nodes => {
          let (seen, ranked) = (self.visuals.ids_seen.clone(), self.visuals.pin.is_some());
          v.push(Overlay::Custom(Arc::new(move |u, view| super::vis_memo::nodes_layer(u, view, level, &mut seen.lock().expect("lock poisoned"), ranked))));
        }
        Ov::Gpu => v.push(Overlay::GpuTiles),
        // (while the universe runs, the step worked out last: one recorded now comes with a frame after this
        // one; one that stands makes no frame after it, and nothing waits for its thread: worked out here)
        Ov::Outcomes => {
          let Some((next, aside)) = self.next_step().zip(self.visuals.step_aside.clone()) else { continue };
          let (params, step) = (self.visuals.params.clone(), self.visuals.step_fetch.clone());
          let here = Mutex::new(None::<Arc<super::vis_memo::StepData>>);
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let running = params.lock().expect("lock poisoned").running;
            next(u, running);
            let mut d = aside.latest();
            if !running {
              let seen = step.lock().expect("lock poisoned").turn(u, running);
              let mut here = here.lock().expect("lock poisoned");
              let has = d.or_else(|| here.take()).filter(|d| d.seq == seen.seq);
              d = Some(has.unwrap_or_else(|| Arc::new(super::vis_memo::work(seen))));
              *here = d.clone();
            }
            super::vis_memo::outcomes_layer(u, view, d)
          })));
        }
        Ov::Changed => {}
        // (one layer for the two: the record taken once an epoch, the tiles in view marked from it)
        Ov::Epoch | Ov::Cone if !epoch => {
          epoch = true;
          let (state, params) = (self.visuals.epoch_fetch.clone(), self.visuals.params.clone());
          v.push(Overlay::Custom(Arc::new(move |u, view| {
            let running = params.lock().expect("lock poisoned").running;
            let rec = state.lock().expect("lock poisoned").turn(u, running);
            super::vis_epoch::epoch_layer(&rec, view)
          })));
        }
        Ov::Epoch | Ov::Cone => {}
        Ov::Own(i) => {
          if let Some(own) = self.settings.overlays.own.get(i as usize).cloned() {
            let key = o.ov.layer_name();
            v.push(Overlay::Custom(Arc::new(move |u, view| own_layer(u, view, &own, key.clone()))));
          }
        }
        Ov::Built(i) => {
          if let Some(b) = self.overlays.built.get(i as usize).cloned() {
            let key = o.ov.layer_name();
            v.push(Overlay::Custom(Arc::new(move |u, view| {
              let mut l = (b.f)(u, view);
              l.name = key.clone();
              l
            })));
          }
        }
      }
    }
    if self.follow.is_some() && !self.overlays.on(Ov::Bbox) {
      v.push(Overlay::BoundingBox);
    }
    // and the visuals' fetches, which draw nothing: the run's points with every frame, whatever is
    // open (what a visual keeps of the run is kept with it), and what the open visuals read
    v.push(super::vis_eng::run_overlay());
    v.push(super::vis_race::race_overlay(self.visuals.race_seen.clone()));
    v.push(super::vis_film::film_overlay(self.visuals.film_state.clone(), self.linear_palette()));
    v.extend(self.visual_overlays());
    v
  }

  /// The session asked for the engine's overlays and the visuals' fetches, made anew: each fetch
  /// reads what it is of again.
  pub(super) fn ask_overlays(&mut self) {
    if self.overlays.on(Ov::Outcomes) {
      self.visuals.begin_steps();
    }
    let asked = self.engine_overlays();
    self.visuals.asked = asked.clone();
    self.session.set_overlays(asked);
  }

  /// The level of the quadtree the nodes' overlay and the memo's visuals look at (`vismemo.level`): one for
  /// all of them.
  pub fn set_nodes_level(&mut self, level: u32) {
    let level = level.clamp(*LEVELS.start(), *LEVELS.end());
    if level == self.settings.overlays.nodes_level {
      return;
    }
    self.settings.overlays.nodes_level = level;
    self.chrome_dirty = true;
    if self.overlays.on(Ov::Nodes) {
      self.overlays_changed();
    }
  }

  /// F = and F -: the memo's visuals look at nodes twice as large, or half, from the base tile to the root;
  /// said with their side in cells.
  pub(super) fn level_by(&mut self, by: i32) -> bool {
    use super::{
      vis_memo::{side_text, NodeData, StepData, TableData},
      visuals::Fetch,
    };
    let level = self.settings.overlays.nodes_level;
    // (the base tile's level and the root's, where one of the memo's visuals has read this universe's)
    let got = |f: Fetch| self.visuals.got.get(&f).map(|g| &g.data);
    let step = got(Fetch::Step).and_then(|d| d.downcast_ref::<StepData>()).filter(|d| d.why.is_none());
    let table = got(Fetch::Table).and_then(|d| d.downcast_ref::<TableData>()).and_then(|d| d.levels.first().zip(d.levels.last()));
    let node = got(Fetch::Node).and_then(|d| d.downcast_ref::<NodeData>()).filter(|d| d.root > 0);
    let base = step.map(|d| d.rec.tile).or(table.map(|t| t.0.level));
    let root = step.map(|d| d.root).or(table.map(|t| t.1.level)).or(node.map(|d| d.root));
    let level = level.max(base.unwrap_or(0));
    let to = level.saturating_add_signed(by);
    let end = if by > 0 { root.filter(|&r| level >= r).map(|_| "it is the root, the whole of what the quadtree holds") } else { base.filter(|&b| level <= b).map(|_| "it is the base tile, the smallest square of the quadtree") };
    if let Some(why) = end.or((!LEVELS.contains(&to)).then_some("it is the last there is")) {
      let next = if by > 0 { "Go a level down [vis.level-down]" } else { "Go a level up [vis.level-up]" };
      self.refuse(Refusal::NotDone { tag: "Level not changed", what: String::new(), why: format!("the nodes are those of {} cells a side: {why}", side_text(level)), next: next.into() });
      return false;
    }
    self.level_to(to);
    true
  }

  /// The memo's visuals, and the overlay of the nodes, of the nodes of a level: said with their side.
  pub(super) fn level_to(&mut self, level: u32) {
    self.set_nodes_level(level);
    self.message = Some(Message::Note(About::Overlays, format!("The memo's visuals, and the overlay of the nodes: those of {} cells a side.", super::vis_memo::side_text(self.settings.overlays.nodes_level))));
    self.chrome_dirty = true;
  }

  /// The overlays changed: the session asked for the engine's, the chrome made again.
  pub fn overlays_changed(&mut self) {
    self.ask_overlays();
    self.chrome_dirty = true;
  }

  /// Turn an overlay on, at the end of the list with its style's strength, or off.
  pub fn toggle_overlay(&mut self, ov: Ov) -> bool {
    if let Some(i) = self.overlays.list.iter().position(|o| o.ov == ov) {
      self.overlays.list.remove(i);
      self.overlays_changed();
      return true;
    }
    if let Err(why) = self.overlay_refusal(ov) {
      let next = if self.overlay_disabled(ov).is_some() { "Show another" } else { "Pause first [run.play]" };
      self.refuse(Refusal::NotDone { tag: "Not shown", what: ov_name(self, ov), why, next: next.into() });
      return false;
    }
    // the nodes, or the hits, while another engine than the recursion holds the state: the state
    // is brought into the quadtree for every frame, and what that costs is measured before the
    // overlay is turned on. Measured on a thread of its own: the window never waits for the
    // session (a timing run that turned the nodes on while the universe played once stopped
    // answering)
    let holder = self.session.status().holder;
    if matches!(ov, Ov::Nodes | Ov::Outcomes) && holder != ghl::EngineKind::Host && self.overlays.cost(ov).is_none_or(|c| c.n == 0) {
      if self.probe.quadtree_cost.as_ref().is_some_and(|(o, _)| *o == ov) {
        return true;
      }
      let rect = self.placed().view.rect();
      let level = self.settings.overlays.nodes_level;
      let s = self.session.clone();
      let job = crate::work::Job::spawn(&self.visuals.wake, "what an overlay of the quadtree costs a frame", move |_| {
        s.try_with(move |u| {
          let ms = if ov == Ov::Nodes { crate::work::timed(|| u.node_ids(rect, level).len()).1 } else { crate::work::timed(|| u.outcome_tiles(rect).1.len()).1 };
          (ms * 1e3, u.holder())
        })
      });
      self.probe.quadtree_cost = Some((ov, job));
      self.message = Some(Message::Note(About::Measuring, format!("Measuring what {} costs a frame while {} holds the state…", ov_name(self, ov), holder.name())));
      return true;
    }
    self.overlay_on(ov);
    true
  }

  /// An overlay turned off, where it is on.
  pub fn overlay_off(&mut self, ov: Ov) {
    if let Some(i) = self.overlays.list.iter().position(|o| o.ov == ov) {
      self.overlays.list.remove(i);
      self.overlays_changed();
    }
  }

  /// An overlay turned on as it is, unasked what it costs: a timing run's, which measures that.
  pub fn overlay_on(&mut self, ov: Ov) {
    if !self.overlays.on(ov) {
      let strength = self.settings.overlays.style(ov).fill;
      self.overlays.list.push(On { ov, strength });
      self.overlays_changed();
    }
  }

  /// Why an overlay cannot be turned on now: one that would take a frame's whole time is refused
  /// while the universe plays, with its time, and offered for a paused one (ui/spec.html, Overlays).
  /// Why an overlay cannot be shown for this universe at all, where it cannot: the events step
  /// only a rule without a gate network, and only such a rule's plain cells have no tiles.
  pub fn overlay_disabled(&self, ov: Ov) -> Option<String> {
    use super::vis_open::Needs;
    let needs = match ov {
      Ov::Events => Needs::Events,
      Ov::Tiles => Needs::Tiles,
      Ov::Gpu | Ov::Epoch | Ov::Cone => Needs::Gpu,
      _ => return None,
    };
    needs.missing(self.doc.rule.network().is_some(), &self.session.status().gpu)
  }

  pub fn overlay_refusal(&self, ov: Ov) -> Result<(), String> {
    if let Some(why) = self.overlay_disabled(ov) {
      return Err(why);
    }
    let playing = self.session.status().running;
    let frame_ms = self.frame_time().as_secs_f64() * 1e3;
    if let (true, Some(c)) = (playing, self.overlays.cost(ov)) {
      if c.n > 0 && c.total() > frame_ms {
        return Err(format!("it took {:.1} ms a frame, more than a frame's {frame_ms:.1} ms: it is offered while the universe is paused", c.total()));
      }
    }
    Ok(())
  }

  /// What an overlay of the quadtree costs a frame, once its measure is in: said, and the overlay
  /// turned on, or refused while the universe plays where it costs more than a frame.
  pub(super) fn poll_quadtree_cost(&mut self) {
    let Some((ov, j)) = &mut self.probe.quadtree_cost else { return };
    let ov = *ov;
    let Some(got) = j.poll() else { return };
    self.probe.quadtree_cost = None;
    let (ms, holder) = match got {
      Ok(g) => g,
      Err(e) => {
        self.session_stopped(&e.0);
        return;
      }
    };
    self.overlays.cost_mut(ov).add_session(ms);
    let frame_ms = self.frame_time().as_secs_f64() * 1e3;
    if self.session.status().running && ms > frame_ms {
      self.refuse(Refusal::NotDone {
        tag: "Not shown",
        what: ov_name(self, ov),
        why: format!("while {} holds the state it costs {ms:.1} ms a frame, more than a frame's {frame_ms:.1} ms: it is offered while the universe is paused", holder.name()),
        next: "Pause first [run.play]".into(),
      });
      return;
    }
    self.message = Some(Message::Note(About::Overlays, format!(
      "{} costs {ms:.1} ms a frame while {} holds the state: the state is brought into the quadtree for every frame.",
      ov_name(self, ov),
      holder.name()
    )));
    self.overlay_on(ov);
  }

  pub(super) fn overlay_action(&mut self, a: &str, arg: Arg) -> bool {
    if let Some(ov) = Ov::of_action(a) {
      return self.toggle_overlay(ov);
    }
    match a {
      "overlay.none" => {
        self.overlays.list.clear();
        self.overlays_changed();
        true
      }
      "overlay.legend" => {
        self.settings.overlays.legend = !self.settings.overlays.legend;
        self.chrome_dirty = true;
        true
      }
      "overlay.set" => {
        let Arg::Digit(d) = arg else { return false };
        self.overlay_set(d)
      }
      _ => false,
    }
  }

  /// O and a digit: the set kept under it brought back, its overlays, their order and strengths;
  /// under a digit with no set, the overlays shown are kept there.
  pub fn overlay_set(&mut self, d: u8) -> bool {
    if !(1..=SETS as u8).contains(&d) {
      return false;
    }
    match self.settings.overlays.sets.get(&d).cloned() {
      Some(set) => {
        self.overlays.list = set;
        self.message = Some(Message::Note(About::Overlays, format!("Overlay set {d}: {}.", overlay_words(self))));
        self.overlays_changed();
      }
      None if self.overlays.list.is_empty() => {
        let next = "Show some overlays first, and the same keys keep them".into();
        self.refuse(Refusal::NotDone { tag: "Not shown", what: format!("overlay set {d}"), why: "nothing is kept under it, and no overlay is shown to keep".into(), next });
        return false;
      }
      None => {
        self.settings.overlays.sets.insert(d, self.overlays.list.clone());
        self.message = Some(Message::Note(About::Kept, format!("Kept as overlay set {d}: {}. {} brings them back.", overlay_words(self), Group::Overlays.digit(d.into()))));
        self.chrome_dirty = true;
      }
    }
    true
  }

  /// Keep the overlays shown as the set under `d`, in place of what it had.
  pub fn keep_overlay_set(&mut self, d: u8) {
    let d = d.clamp(1, SETS as u8);
    if self.overlays.list.is_empty() {
      self.settings.overlays.sets.remove(&d);
    } else {
      self.settings.overlays.sets.insert(d, self.overlays.list.clone());
    }
    self.chrome_dirty = true;
  }

  /// Draw `ov` above the others: last in the list.
  pub fn overlay_to_top(&mut self, ov: Ov) {
    if let Some(i) = self.overlays.list.iter().position(|o| o.ov == ov) {
      let o = self.overlays.list.remove(i);
      self.overlays.list.push(o);
      self.overlays_changed();
    }
  }

  /// Every overlay a lamp is drawn for: the built-in ones, one's own mappings, a build's own.
  pub fn every_overlay(&self) -> Vec<Ov> {
    let mut v: Vec<Ov> = Ov::BUILT_IN.to_vec();
    v.extend((0..self.settings.overlays.own.len().min(255)).map(|i| Ov::Own(i as u8)));
    v.extend((0..self.overlays.built.len().min(255)).map(|i| Ov::Built(i as u8)));
    v
  }

  /// What each of an overlay's marks stands for, a part a mark.
  pub fn marks_of(&self, ov: Ov) -> Vec<String> {
    let of: &[&str] = match ov {
      Ov::Bbox => &["a hairline round the live cells", "their width and height in cells"],
      Ov::Tiles => &[
        "tiles of 64 × 64 cells outlined, stronger where the last generation stepped them",
        "each strip of four rows it stepped, filled",
        "a bar at the left of a strip that came out changed",
        "a dot on a tile the next generation steps",
      ],
      Ov::Events => &["a dot on each cell the next generation evaluates"],
      Ov::Nodes => {
        let side = super::vis_memo::side_text(self.settings.overlays.nodes_level);
        return vec![
          format!("nodes of {side} cells a side, a tint an ID that several share"),
          "dark blue, an ID that is there once".into(),
          "framed white, one whose ID changed".into(),
          "outlined only, empty".into(),
        ];
      }
      Ov::Gpu => &["the GPU's grid outlined", "the box of its live cells dashed", "the tiles of the last dispatch filled, brighter where they changed"],
      Ov::Outcomes => &[
        "warm, what a step of the recursion computed at the floor, each window's middle framed",
        "blue, what it found in the memo, lighter the larger the window",
        "nothing, empty",
      ],
      Ov::Changed => &["each cell whose state differs from the frame before"],
      Ov::Epoch => &["tiles shaded by the dispatches that stepped them so far", "the dispatch's own framed, its rectangle dashed"],
      Ov::Cone => &["the dispatch's rectangle in the warm colour, those before it faint", "the live box at the start dashed"],
      Ov::Own(i) => return self.settings.overlays.own.get(i as usize).map(|o| format!("{} mapped {}", o.field.name(), o.ramp.name())).into_iter().collect(),
      Ov::Built(i) => return self.overlays.built.get(i as usize).map(|b| format!("{}, from a build of one's own", b.name)).into_iter().collect(),
    };
    of.iter().map(|t| t.to_string()).collect()
  }

  /// What an overlay's colours and marks stand for, in the engine's own words where the frame
  /// has its layer: a line of the key, then the engine's lines.
  pub fn legend(&self, ov: Ov, frame: &ghl::live::Frame) -> Vec<String> {
    let mut v = vec![self.marks_of(ov).join("; ")];
    let name = ov.layer_name();
    if let Some(l) = frame.layers.iter().find(|l| l.name == name) {
      // an overlay that cannot answer says why: the engine it reads does not hold the state
      let holder = frame.holder;
      let why = match ov {
        Ov::Tiles if l.marks.is_empty() && holder != ghl::EngineKind::HostCells => {
          Some(format!("the state is held by {}; tiles of plain cells show while the CPU's plain cells hold it", holder.name()))
        }
        Ov::Events if l.marks.is_empty() && holder != ghl::EngineKind::HostCells => {
          Some(format!("the state is held by {}; the events show while the CPU's plain cells step a rule without a network", holder.name()))
        }
        // the epoch's count at the dispatch the replay shows, or why there is no epoch
        Ov::Epoch | Ov::Cone => l.data::<super::vis_epoch::EpochRecord>().map(|rec| {
          let d = self.epoch_shown(rec);
          let w = if ov == Ov::Epoch { super::vis_epoch::epoch_words(rec, d) } else { super::vis_epoch::cone_words(rec, d) };
          if l.text.is_empty() {
            w
          } else {
            format!("{w}; {}", self.printed.said(&l.text.join("; ")))
          }
        }),
        _ => None,
      };
      // (the engine's words have a letter for the sign: "191 x 197 cells")
      v.push(why.unwrap_or_else(|| self.printed.said(&l.text.join("; ")).replace(" x ", " × ")));
    } else if ov == Ov::Changed {
      v.push("compared on the GPU, from the two frames it has".to_string());
    } else if self.overlays.on(ov) {
      v.push("not in this frame yet".to_string());
    }
    v.iter().map(|t| super::values::one(t).into_owned()).collect()
  }
}

impl App {
  /// How many letters what the engine says of each overlay shown has, to the next two dozen, so that a figure that grows by a digit is no new length.
  pub(super) fn legend_long(&self, frame: &ghl::live::Frame) -> Vec<usize> {
    let long = |ov: Ov| self.legend(ov, frame).get(1).map_or(0, |t| t.chars().count().next_multiple_of(24));
    self.overlays.list.iter().map(|o| long(o.ov)).collect()
  }
}

/// The overlays shown, as words.
fn overlay_words(a: &App) -> String {
  if a.overlays.list.is_empty() {
    return "none".into();
  }
  a.overlays.list.iter().map(|o| ov_name(a, o.ov)).collect::<Vec<_>>().join(", ")
}

/// An overlay's name: a built-in one's, or the name one's own was given.
pub fn ov_name(a: &App, ov: Ov) -> String {
  match ov {
    Ov::Own(i) => a.settings.overlays.own.get(i as usize).map_or("One's own".into(), |o| o.name.clone()),
    Ov::Built(i) => a.overlays.built.get(i as usize).map_or("One's own".into(), |b| b.name.clone()),
    o => o.builtin_name().to_string(),
  }
}

/// The scales an overlay can be drawn from, as the settings name them: `least` 0 is one cell a
/// pixel, `k` is 2^k cells a pixel.
pub fn scale_words(k: i32) -> String {
  match k {
    0 => "one cell a pixel".into(),
    k if k < 0 => format!("{} pixels a cell", 1u32 << (-k).min(6)),
    k => format!("2^{k} cells a pixel"),
  }
}

/// The scales offered for an overlay: from 64 pixels a cell to 2^24 cells a pixel.
pub const LEAST: std::ops::RangeInclusive<i32> = -6..=24;
/// The widths its lines can have, in pixels.
pub const LINES: (f32, f32) = (1.0, 4.0);

impl App {
  /// The overlays' section: the legend, the sets, one's own.
  pub(super) fn overlays_page(&self, st: &crate::settings::Settings) -> Vec<pages::Setting> {
    use pages::{Field, Setting};
    let os = &st.overlays;
    let mut v = vec![Setting::new(
      "The legend beside the lamps",
      "Under the console's lamps, a line for each overlay shown saying what its colours and marks stand for [overlay.legend]",
      Field::Switch(os.legend),
    )
    .in_group("The legend")];
    for d in 1..=SETS as u8 {
      let kept = os.sets.get(&d);
      let key = Group::Overlays.digit(d.into());
      let about = match kept {
        Some(set) => format!("Holds {}. {key} brings it back; pressed, it holds the overlays shown now", set.iter().map(|o| ov_name(self, o.ov)).collect::<Vec<_>>().join(", ")),
        None => format!("Nothing yet. Pressed, it holds the overlays shown now; {key} brings them back"),
      };
      v.push(
        Setting::new(format!("Set {d}"), about, Field::Button)
          .press("Keep those shown")
          .in_group("Sets under the digits")
          .unless(self.overlays.list.is_empty().then_some("no overlay is shown to keep")),
      );
    }
    let fields: Vec<String> = OwnField::ALL.iter().map(|f| f.name().to_string()).collect();
    let ramps: Vec<String> = Ramp::ALL.iter().map(|r| r.name().to_string()).collect();
    for (i, own) in os.own.iter().enumerate() {
      let n = i + 1;
      let group = pages::numbered("One's own", n);
      let mut put = |s: Setting, short: &'static str| v.push(s.short(short).in_group(group));
      put(Setting::new(format!("Own {n}: name"), "What its lamp and its legend call it", Field::Text(own.name.clone())), "Name");
      put(
        Setting::new(
          format!("Own {n}: field"),
          "The number it reads, of a tile of plain cells, a node of the recursion or a cell",
          Field::Choice { index: OwnField::ALL.iter().position(|f| *f == own.field).unwrap_or(0), options: fields.clone() },
        ),
        "Field",
      );
      put(
        Setting::new(
          format!("Own {n}: colours"),
          "The ramp its number is drawn in, from the least in view to the most (an ID by its hash)",
          Field::Choice { index: Ramp::ALL.iter().position(|r| *r == own.ramp).unwrap_or(0), options: ramps.clone() },
        ),
        "Colours",
      );
      put(
        Setting::new(
          format!("Own {n}: level"),
          "For a node's field: the nodes' side, as a power of two of cells",
          Field::Number { value: own.level as f32, min: 4.0, max: 30.0, step: 1.0, unit: "" },
        ),
        "Level",
      );
      put(Setting::new(format!("Own {n}: remove"), "Take it off the list, and its lamp with it", Field::Button).press("Remove"), "The overlay");
    }
    v.push(
      Setting::new("Make an overlay of one's own", "A field of a tile, a node or a cell mapped onto a ramp of colours, drawn and costed like the others", Field::Button)
        .press("Make one")
        .in_group("One's own"),
    );
    for (i, b) in self.overlays.built.iter().enumerate() {
      v.push(Setting::new(format!("Built {}: {}", i + 1, b.name), "From a build of one's own (Overlay::Custom); its lamp turns it on", Field::Note).in_group("One's own"));
    }
    v
  }

  pub fn set_overlays_page(&mut self, i: usize, v: pages::Value) {
    use pages::Value;
    if i == 0 {
      if let Value::Bool(b) = v {
        self.settings.overlays.legend = b;
      }
      return;
    }
    if (1..=SETS).contains(&i) {
      self.keep_overlay_set(i as u8);
      return;
    }
    let own_first = SETS + 1;
    let n_own = self.settings.overlays.own.len();
    if i == own_first + n_own * OWN_FIELDS {
      let n = n_own + 1;
      self.settings.overlays.own.push(OwnOverlay { name: format!("Mine {n}"), field: OwnField::TileStrips, ramp: Ramp::Accent, level: 8 });
      return;
    }
    if i < own_first || i >= own_first + n_own * OWN_FIELDS {
      return;
    }
    let (k, f) = ((i - own_first) / OWN_FIELDS, (i - own_first) % OWN_FIELDS);
    if f == 4 {
      self.settings.overlays.own.remove(k);
      // the list's own overlays after it move down by one; its own is gone
      let k = k as u8;
      self.overlays.list.retain(|o| o.ov != Ov::Own(k));
      for o in &mut self.overlays.list {
        if let Ov::Own(j) = &mut o.ov {
          if *j > k {
            *j -= 1;
          }
        }
      }
      self.overlays_changed();
      return;
    }
    let Some(own) = self.settings.overlays.own.get_mut(k) else { return };
    match (f, v) {
      (0, Value::Text(t)) => own.name = t,
      (1, Value::Index(c)) => own.field = OwnField::ALL[c.min(OwnField::ALL.len() - 1)],
      (2, Value::Index(c)) => own.ramp = Ramp::ALL[c.min(Ramp::ALL.len() - 1)],
      (3, Value::Num(n)) => own.level = (n.round() as u32).clamp(4, 30),
      _ => {}
    }
    if self.overlays.on(Ov::Own(k as u8)) {
      self.overlays_changed();
    }
  }

  /// An overlay's own section: what it marks and what it cost, the strength of its fills, the
  /// width of its lines, the scales it is drawn at.
  pub(super) fn overlay_page(&self, ov: Ov, settings: &crate::settings::Settings) -> Vec<pages::Setting> {
    use pages::{Field, Setting};
    let st = settings.overlays.style(ov);
    let cost = match self.overlays.cost(ov) {
      Some(c) if c.n > 0 => format!("It costs {:.2} ms a frame: {:.2} on the session's thread, {:.2} to draw.", c.total(), c.session, c.frames),
      _ => "Its cost is measured while it is shown.".into(),
    };
    let what = self.legend(ov, &self.session.frame()).into_iter().next().unwrap_or_default();
    let scales: Vec<String> = LEAST.map(scale_words).collect();
    let mut v = vec![
      Setting::new("What it marks", format!("{what}. {cost}"), Field::Note).icon("layers"),
      Setting::new(
        "Strength of its fills",
        "Over the cells, never instead of them: the fills of every overlay together keep half of a cell's light",
        Field::Number { value: st.fill, min: 0.0, max: 1.0, step: 0.05, unit: "" },
      ),
      Setting::new("Width of its lines", "In pixels of the display", Field::Number { value: st.line, min: LINES.0, max: LINES.1, step: 1.0, unit: "px" }),
      Setting::new(
        "Drawn up to",
        "The farthest zoomed out its marks are drawn one by one; further out they are averaged into the pixels they fall in",
        Field::Choice { index: LEAST.clone().position(|k| k == st.least).unwrap_or(0), options: scales },
      ),
      Setting::new(marks_words(ov), "", Field::Switch(st.marks)),
    ];
    if ov == Ov::Nodes {
      v.push(Setting::new(
        "Level of the nodes",
        "Their side, as a power of two of cells: the memo's visuals look at the same, a level up [vis.level-up] or down [vis.level-down]",
        Field::Number { value: settings.overlays.nodes_level as f32, min: *LEVELS.start() as f32, max: *LEVELS.end() as f32, step: 1.0, unit: "" },
      ));
    }
    v.push(
      Setting::new("Draw it above the others", "Last in the list, so drawn over every other overlay", Field::Button)
        .press("Raise it")
        .unless((!self.overlays.on(ov)).then_some("it is not shown")),
    );
    // the terms of its legend, defined: where the keys reach them (`vis.terms`)
    let mut seen: Vec<&str> = Vec::new();
    for (_, t) in crate::terms::find(&what, ov.among()) {
      if !seen.contains(&t.name) {
        seen.push(t.name);
        v.push(Setting::new(t.name, t.means, Field::Note).icon("library").in_group("Its terms"));
      }
    }
    v
  }

  pub fn set_overlay_page(&mut self, ov: Ov, i: usize, v: pages::Value) {
    use pages::Value;
    let nodes = ov == Ov::Nodes;
    let top = if nodes { 6 } else { 5 };
    match (i, v) {
      (1, Value::Num(n)) => {
        let n = (n * 20.0).round() / 20.0;
        self.settings.overlays.style_mut(ov).fill = n.clamp(0.0, 1.0);
        for o in &mut self.overlays.list {
          if o.ov == ov {
            o.strength = n.clamp(0.0, 1.0);
          }
        }
      }
      (2, Value::Num(n)) => self.settings.overlays.style_mut(ov).line = n.round().clamp(LINES.0, LINES.1),
      (3, Value::Index(k)) => self.settings.overlays.style_mut(ov).least = LEAST.clone().nth(k).unwrap_or(12),
      (4, Value::Bool(b)) => self.settings.overlays.style_mut(ov).marks = b,
      (5, Value::Num(n)) if nodes => self.set_nodes_level(n.round() as u32),
      (i, Value::Press) if i == top => self.overlay_to_top(ov),
      _ => {}
    }
  }
}

/// The fields an overlay of one's own has in the settings.
const OWN_FIELDS: usize = 5;

/// What an overlay's switch of marks turns on and off.
fn marks_words(ov: Ov) -> &'static str {
  match ov {
    Ov::Tiles => "A corner mark on the tiles the next generation steps",
    Ov::Nodes => "Empty nodes outlined",
    Ov::Gpu => "Each tile's flags of the last dispatch",
    Ov::Outcomes => "The windows computed framed, each its middle",
    Ov::Bbox => "Its width and height written on it",
    Ov::Events => "A dot on each cell",
    Ov::Changed => "Each cell that changed marked",
    Ov::Epoch => "The frames of the tiles the dispatch shown steps",
    Ov::Cone => "The rectangles of the dispatches before the one shown",
    Ov::Own(_) | Ov::Built(_) => "Its marks",
  }
}

impl App {
  /// The overlays shown as the renderer draws them, in the list's order; the fills together held
  /// to half a cell's light.
  pub fn overlay_draws(&self) -> Vec<OverlayDraw> {
    let k = self.overlays.fill_factor(|ov| self.overlay_alpha(ov));
    let frame = self.session.frame();
    let epoch = frame.layers.iter().find(|l| l.name == super::vis_epoch::EPOCH_LAYER).and_then(|l| l.data::<super::vis_epoch::EpochRecord>());
    self
      .overlays
      .list
      .iter()
      .map(|o| {
        let st = self.settings.overlays.style(o.ov);
        let ramp = match o.ov {
          Ov::Own(i) => self.settings.overlays.own.get(i as usize).map(|own| (own.ramp, own.field.range().is_none())),
          _ => None,
        };
        let replay = match o.ov {
          Ov::Epoch | Ov::Cone => epoch.map(|rec| (rec.seq, self.epoch_shown(rec))),
          _ => None,
        };
        OverlayDraw { ov: o.ov, layer: o.ov.layer_name(), colour: o.ov.colour(), fill: o.strength * k, line: st.line, least: st.least, marks: st.marks, ramp, replay, alpha: self.overlay_alpha(o.ov) }
      })
      .filter(|d| d.alpha > 0.0)
      .collect()
  }
}
