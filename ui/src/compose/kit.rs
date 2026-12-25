//! The kit's pieces as the chrome draws them (ui/spec.html, The kit; The main window, drawn): the
//! float plate with its cut corners and its bar, the readout's box with its corner marks, and the
//! console's honeycomb as the drawing has it (`data/hive.json`, exported from the specification by
//! ui/tools/export_hive.py).

use std::sync::OnceLock;

use controls::Pen;
use egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke, Ui};
use serde::Deserialize;

use super::theme::{self, Ink};
use crate::board::PanelId;

/// `--k-cut`: the side of a plate's cut corner.
pub const CUT: f32 = 12.0;
/// `--k-bar`: the width of a plate's bar.
pub const BAR: f32 = 4.0;

/// A float plate (`.k-plate.k-float.k-s2`): the chrome at a tenth over the ground at 82 %, its
/// corners cut where asked, a bar of the second chrome down its right edge where asked. Under it,
/// the universe blurred (`gpu::BackdropCallback`): what lies behind a panel is a haze its words
/// read on.
pub fn float_plate(p: &Painter, r: Rect, cut_tl: bool, cut_br: bool, bar_right: bool) {
  plate(p, r, cut_tl, cut_br, if bar_right { Bar::Right } else { Bar::None });
}

/// The plate of a window that stands apart from the main window's chrome (`gpu::apart`): a float plate
/// with two corners cut, and no halo behind it.
pub fn window_plate(p: &Painter, r: Rect, bar: Bar) {
  cut_plate(p, r, true, true, bar, true);
}

/// The bar at a plate's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
  None,
  /// of the second chrome, down its right edge (`.k-bar-r`)
  Right,
  /// the same down its left (`.k-bar-l`)
  Left,
  /// of the warm colour, down its left (`.k-bar-l.k-bar-hot`): the instrument in use
  LeftHot,
}

/// [`float_plate`] with the bar asked for.
pub fn plate(p: &Painter, r: Rect, cut_tl: bool, cut_br: bool, bar: Bar) {
  cut_plate(p, r, cut_tl, cut_br, bar, false);
}

fn cut_plate(p: &Painter, r: Rect, cut_tl: bool, cut_br: bool, bar: Bar, apart: bool) {
  let (tl, br) = (if cut_tl { CUT } else { 0.0 }, if cut_br { CUT } else { 0.0 });
  // (a corner not cut is one point: of two on one another egui sets each in by another way, and a line of the ground
  // shows across the plate between them)
  let mut poly = vec![pos2(r.min.x + tl, r.min.y), pos2(r.max.x, r.min.y), pos2(r.max.x, r.max.y - br)];
  if cut_br {
    poly.push(pos2(r.max.x - br, r.max.y));
  }
  poly.push(pos2(r.min.x, r.max.y));
  if cut_tl {
    poly.push(pos2(r.min.x, r.min.y + tl));
  }
  p.add(egui_wgpu::Callback::new_paint_callback(r, super::gpu::BackdropCallback { poly: poly.clone(), alpha: p.opacity(), apart }));
  p.add(Shape::convex_polygon(poly, plate_fill(), Stroke::NONE));
  if matches!(bar, Bar::Left | Bar::LeftHot) {
    // the bar follows the cut: its upper end is the corner's slope
    let x1 = r.min.x + BAR;
    p.add(Shape::convex_polygon(vec![pos2(r.min.x, r.min.y + tl), pos2(x1, r.min.y + (tl - BAR).max(0.0)), pos2(x1, r.max.y), pos2(r.min.x, r.max.y)], if bar == Bar::Left { Ink::chrome2() } else { Ink::hot() }, Stroke::NONE));
  }
  if bar == Bar::Right {
    // the bar follows the cut: its lower end is the corner's slope
    let x0 = r.max.x - BAR;
    let bottom = |x: f32| if br > 0.0 { r.max.y - (x - (r.max.x - br)).max(0.0) } else { r.max.y };
    p.add(Shape::convex_polygon(vec![pos2(x0, r.min.y), pos2(r.max.x, r.min.y), pos2(r.max.x, bottom(r.max.x)), pos2(x0, bottom(x0))], Ink::chrome2(), Stroke::NONE));
  }
}

pub use controls::draw::float as plate_fill;

/// A readout's box (`.k-readout`): the chrome at a twentieth, a square of two pixels of the second
/// chrome at each corner.
pub fn readout_box(ui: &Ui, r: Rect) {
  let pen = Pen::of(ui);
  pen.p.rect_filled(r, 0.0, pen.veil(Ink::chrome(), theme::strength("--k-s1")));
  let c = Ink::chrome2();
  for (x, y) in [(r.min.x, r.min.y), (r.max.x - 2.0, r.min.y), (r.min.x, r.max.y - 2.0), (r.max.x - 2.0, r.max.y - 2.0)] {
    pen.p.rect_filled(Rect::from_min_size(pos2(x, y), egui::vec2(2.0, 2.0)), 0.0, c);
  }
}

/// The console's honeycomb, as the main window's drawing has it.
#[derive(Clone, Debug, Deserialize)]
pub struct Hive {
  pub w: f32,
  pub h: f32,
  pub tags: Vec<HiveTag>,
  pub lamps: Vec<HiveLamp>,
  /// each island's outline, a closed path, in the hive's points
  pub outline: Vec<Vec<[f32; 2]>>,
}

/// An island's word and where it stands.
#[derive(Clone, Debug, Deserialize)]
pub struct HiveTag {
  pub word: String,
  pub x: f32,
  pub y: f32,
  pub w: f32,
}

/// What a lamp turns on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LampOf {
  Overlay,
  /// a visual, or a timing begun and stopped (`visres.again`)
  Visual,
  /// a panel that is no visual's
  Panel(PanelId),
}

/// A lamp: what it turns on (an overlay's action, a visual's item, a panel's action or item), its family's colour,
/// where it stands, its pictogram.
#[derive(Clone, Debug, Deserialize)]
pub struct HiveLamp {
  pub key: String,
  /// what it is called: the action's label, or the item's title
  pub title: String,
  pub of: LampOf,
  pub family: String,
  pub x: f32,
  pub y: f32,
  pub svg: String,
}

/// The hive of `data/hive.json`.
pub fn hive() -> &'static Hive {
  static H: OnceLock<Hive> = OnceLock::new();
  H.get_or_init(|| serde_json::from_str(include_str!("../../data/hive.json")).expect("data/hive.json, exported from ui/spec.html"))
}

/// The dial's circuit's pictograms (`data/circuit.json`, written by ui/tools/export_hive.py from
/// the drawing's own): an engine's by its name in the drawing (`host`, `host-cells`, `gpu-plain`,
/// `gpu-shared-tile`, `gpu-memo`), the sources' as `race` and `pin`; white on a 24-unit grid, a
/// stroke of a pixel at the size the drawing gives each.
pub fn circuit_pictogram(name: &str) -> Option<&'static str> {
  static C: OnceLock<std::collections::HashMap<String, String>> = OnceLock::new();
  C.get_or_init(|| serde_json::from_str(include_str!("../../data/circuit.json")).expect("data/circuit.json, from ui/tools/export_hive.py")).get(name).map(String::as_str)
}

/// The circuit's name of an engine's pictogram (`circuit_pictogram`).
pub fn circuit_name(k: ghl::EngineKind) -> &'static str {
  match k {
    ghl::EngineKind::HostCells => "host-cells",
    ghl::EngineKind::GpuPlain => "gpu-plain",
    ghl::EngineKind::GpuSharedTile => "gpu-shared-tile",
    ghl::EngineKind::GpuMemo => "gpu-memo",
    _ => "host",
  }
}

/// A lamp's colour by its family (`.k-lamp.is-…`).
pub fn family_colour(family: &str) -> Color32 {
  match family {
    "rule" => Ink::cool(),
    "memo" => Ink::eng("recursion"),
    "tiles" => Ink::eng("tiles"),
    "events" => Ink::eng("events"),
    "gpu" => Ink::eng("gpu"),
    "race" => Ink::holo(),
    "panel" => Ink::holo2(),
    _ => Ink::glow(),
  }
}

/// A lamp that is on, without HDR: its colour two fifths of the way to white, as the kit's light
/// picture (`.k-lamp.is-on`) shows it in SDR.
pub fn lamp_sdr(c: Color32) -> Color32 {
  let f = |v: u8| (v as f32 + (255.0 - v as f32) * 0.4).round() as u8;
  Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

/// A lamp disabled (`.k-lamp.is-disabled`): grey at half the light, under half strong on what `pen` draws on.
pub fn disabled(pen: &Pen, c: Color32) -> Color32 {
  let y = (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) * 0.55;
  let g = y.round().clamp(0.0, 255.0) as u8;
  pen.veil(Color32::from_rgb(g, g, g), 0.45)
}

/// A lamp that is off: its colour at half the saturation and four fifths the brightness
/// (`filter: saturate(.5) brightness(.8)`).
pub fn off(c: Color32) -> Color32 {
  let (r, g, b) = (c.r() as f32, c.g() as f32, c.b() as f32);
  let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  let f = |v: f32| ((y + (v - y) * 0.5) * 0.8).round().clamp(0.0, 255.0) as u8;
  Color32::from_rgb(f(r), f(g), f(b))
}

/// The outline of the hive's islands (`.k-hive>svg>path`: the chrome at half, a pixel wide), the
/// hive's top left at `at`. (On no plate, a mark's halo is as strong as the mark is opaque: half.)
pub fn hive_outline(pen: &Pen, at: Pos2, h: &Hive, k: f32) {
  let stroke = Stroke::new(1.0, pen.veil(Ink::chrome(), 0.5));
  for island in &h.outline {
    let pts: Vec<Pos2> = island.iter().map(|q| pos2(at.x + q[0] * k, at.y + q[1] * k)).collect();
    pen.p.add(Shape::closed_line(pts, stroke));
  }
}
