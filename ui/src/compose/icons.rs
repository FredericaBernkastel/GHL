//! The icons (ui/spec.html, Icons): Lucide and Lucide Lab, as the specification defines them,
//! rasterized for the scale they are drawn at with a stroke of one device pixel.

use std::collections::HashMap;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// The side an icon is drawn at, in points.
pub const SIDE: f32 = 16.0;

/// An icon's SVG, by name.
pub fn svg(name: &str) -> Option<&'static str> {
  ICONS.binary_search_by(|(n, _)| (*n).cmp(name)).ok().map(|i| ICONS[i].1)
}

/// White on transparent, `px` pixels a side, its stroke one pixel wide: premultiplied RGBA.
pub fn rasterize(name: &str, px: u32) -> Option<Vec<u8>> {
  let text = svg(name)?;
  // Lucide draws on a 24-unit grid: a stroke of 24/px units is one pixel
  let stroke = format!("stroke-width=\"{:.4}\"", 24.0 / px as f32);
  let text = text.replace("stroke-width=\"1\"", &stroke).replace("currentColor", "#ffffff");
  let tree = resvg::usvg::Tree::from_str(&text, &resvg::usvg::Options::default()).ok()?;
  let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
  let s = px as f32 / tree.size().width();
  resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pixmap.as_mut());
  Some(pixmap.take())
}

/// An SVG drawn as it is, white on transparent, `px` pixels a side: the console's pictograms, whose
/// strokes are the drawing's own (1.5 on a 24-unit grid, a pixel at 16).
pub fn rasterize_svg(text: &str, px: u32) -> Option<Vec<u8>> {
  let tree = resvg::usvg::Tree::from_str(text, &resvg::usvg::Options::default()).ok()?;
  let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
  let s = px as f32 / tree.size().width();
  resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pixmap.as_mut());
  Some(pixmap.take())
}

/// The icons as egui textures, made for one scale.
#[derive(Default)]
pub struct Icons {
  ppp: f32,
  loaded: HashMap<String, egui::TextureHandle>,
}

impl Icons {
  /// The texture of `name` at the context's scale (made on first use, made again when the scale
  /// changes).
  pub fn get(&mut self, ctx: &egui::Context, name: &str) -> Option<egui::TextureId> {
    let ppp = ctx.pixels_per_point();
    if (ppp - self.ppp).abs() > 1e-3 {
      self.loaded.clear();
      self.ppp = ppp;
    }
    if let Some(t) = self.loaded.get(name) {
      return Some(t.id());
    }
    let px = (SIDE * ppp).round().max(8.0) as u32;
    let rgba = rasterize(name, px)?;
    let image = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba);
    let t = ctx.load_texture(format!("icon {name}"), image, egui::TextureOptions::NEAREST);
    let id = t.id();
    self.loaded.insert(name.to_string(), t);
    Some(id)
  }

  /// The texture of a pictogram given as SVG, `side` points a side, under `key`.
  pub fn get_svg(&mut self, ctx: &egui::Context, key: &str, svg: &str, side: f32) -> Option<egui::TextureId> {
    let ppp = ctx.pixels_per_point();
    if (ppp - self.ppp).abs() > 1e-3 {
      self.loaded.clear();
      self.ppp = ppp;
    }
    let k = format!("svg {key} {side}");
    if let Some(t) = self.loaded.get(&k) {
      return Some(t.id());
    }
    let px = (side * ppp).round().max(4.0) as u32;
    let rgba = rasterize_svg(svg, px)?;
    let image = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba);
    let t = ctx.load_texture(k.clone(), image, egui::TextureOptions::LINEAR);
    let id = t.id();
    self.loaded.insert(k, t);
    Some(id)
  }
}
