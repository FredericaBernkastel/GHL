//! The icons (ui/spec.html, Icons): Lucide and Lucide Lab, as the specification defines them,
//! rasterized for the scale they are drawn at with a stroke of one device pixel.

use std::{collections::HashMap, sync::Arc};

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

/// [`rasterize`] `dx`, `dy` pixels into a raster a pixel larger each way: the icon as a browser
/// draws it where its corner falls between pixels.
pub fn rasterize_at(name: &str, px: u32, dx: f32, dy: f32) -> Option<Vec<u8>> {
  let text = svg(name)?;
  let stroke = format!("stroke-width=\"{:.4}\"", 24.0 / px as f32);
  let text = text.replace("stroke-width=\"1\"", &stroke).replace("currentColor", "#ffffff");
  let tree = resvg::usvg::Tree::from_str(&text, &resvg::usvg::Options::default()).ok()?;
  let mut pixmap = resvg::tiny_skia::Pixmap::new(px + 1, px + 1)?;
  let s = px as f32 / tree.size().width();
  resvg::render(&tree, resvg::tiny_skia::Transform::from_row(s, 0.0, 0.0, s, dx, dy), &mut pixmap.as_mut());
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

/// A pictogram's coverage, `px` pixels a side: what the renderer lights past paper white (a lamp
/// that is on), from the same raster as its texture.
#[derive(Debug)]
pub struct Mask {
  pub key: String,
  pub px: u32,
  pub alpha: Vec<u8>,
}

/// An icon as egui draws it: its place on a sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
  sheet: egui::TextureId,
  uv: egui::Rect,
}

impl Icon {
  /// It, `side` points a side.
  pub fn image(self, side: f32) -> egui::Image<'static> {
    egui::Image::new(egui::load::SizedTexture::new(self.sheet, egui::vec2(side, side))).uv(self.uv)
  }
  /// It in `r`, in the colour `tint`.
  pub fn paint(self, p: &egui::Painter, r: egui::Rect, tint: egui::Color32) {
    p.image(self.sheet, r, self.uv, tint);
  }
}

/// Icons beside one another in one texture: each in one of its own, it parted the chrome before it from the chrome after it into two
/// draws (the program joins draws of one texture).
struct Sheet {
  texture: egui::TextureHandle,
  options: egui::TextureOptions,
  side: usize,
  /// where the next one goes, and how high the row it is in has become
  next: [usize; 2],
  row: usize,
}

impl Sheet {
  /// A sheet's side at one pixel a point: room for some two hundred icons of 16.
  const SIDE: usize = 256;

  fn new(ctx: &egui::Context, options: egui::TextureOptions, least: usize, ppp: f32) -> Sheet {
    // (a power of two: every texel's middle is a number as it is)
    let side = ((Sheet::SIDE as f32 * ppp).ceil() as usize).max(least).next_power_of_two();
    let blank = egui::ColorImage::filled([side, side], egui::Color32::TRANSPARENT);
    Sheet { texture: ctx.load_texture("icons", blank, options), options, side, next: [0, 0], row: 0 }
  }

  /// `rgba`, `px` pixels a side, where there is room; its edge once more round it, as a texture of its own had it past its own.
  fn put(&mut self, px: usize, rgba: &[u8]) -> Option<Icon> {
    let with = px + 2;
    if self.next[0] + with > self.side {
      self.next = [0, self.next[1] + self.row];
      self.row = 0;
    }
    let [x, y] = self.next;
    if x + with > self.side || y + with > self.side {
      return None;
    }
    let texels = rgba.as_chunks::<4>().0;
    let at = |i: usize| i.clamp(1, px) - 1;
    let framed: Vec<u8> = (0..with * with).flat_map(|i| texels[at(i / with) * px + at(i % with)]).collect();
    self.texture.set_partial([x, y], egui::ColorImage::from_rgba_premultiplied([with, with], &framed), self.options);
    self.next[0] += with;
    self.row = self.row.max(with);
    let of = |v: usize| v as f32 / self.side as f32;
    let uv = egui::Rect::from_min_max(egui::pos2(of(x + 1), of(y + 1)), egui::pos2(of(x + 1 + px), of(y + 1 + px)));
    Some(Icon { sheet: self.texture.id(), uv })
  }
}

/// The icons as egui draws them, made for one scale.
#[derive(Default)]
pub struct Icons {
  ppp: f32,
  sheets: Vec<Sheet>,
  loaded: HashMap<String, Icon>,
  masks: HashMap<String, Arc<Mask>>,
}

impl Icons {
  /// `name` at the context's scale (made on first use, made again when the scale changes).
  pub fn get(&mut self, ctx: &egui::Context, name: &str) -> Option<Icon> {
    self.get_at(ctx, name, SIDE)
  }

  /// `rgba`, `px` pixels a side, on the first sheet of its filter with room for it, under `key`.
  fn put(&mut self, ctx: &egui::Context, key: String, px: u32, rgba: &[u8], options: egui::TextureOptions) -> Option<Icon> {
    let px = px as usize;
    let there = self.sheets.iter_mut().filter(|s| s.options == options).find_map(|s| s.put(px, rgba));
    let icon = there.or_else(|| {
      let mut s = Sheet::new(ctx, options, px + 2, self.ppp);
      let i = s.put(px, rgba);
      self.sheets.push(s);
      i
    })?;
    self.loaded.insert(key, icon);
    Some(icon)
  }

  /// `name` drawn `side` points a side, its stroke one pixel at that size as the
  /// kit's icons have it (`vector-effect: non-scaling-stroke`): an icon of 16 drawn at 12 loses
  /// pixels, and at 24 its strokes grow uneven.
  pub fn get_at(&mut self, ctx: &egui::Context, name: &str, side: f32) -> Option<Icon> {
    self.at_scale(ctx);
    let key = if side == SIDE { name.to_string() } else { format!("{name} {side}") };
    if let Some(t) = self.loaded.get(&key) {
      return Some(*t);
    }
    let px = (side * self.ppp).round().max(8.0) as u32;
    let rgba = rasterize(name, px)?;
    self.put(ctx, key, px, &rgba, egui::TextureOptions::NEAREST)
  }

  /// [`Icons::get_at`] for an icon whose corner falls `dx`, `dy` device pixels into a pixel (each
  /// to a quarter): rasterized that far in, on a raster a pixel larger each way, so that it is
  /// drawn from the whole pixel before its corner as a browser draws it. The icon and its side in
  /// pixels.
  pub fn get_at_offset(&mut self, ctx: &egui::Context, name: &str, side: f32, dx: f32, dy: f32) -> Option<(Icon, u32)> {
    self.at_scale(ctx);
    let px = (side * self.ppp).round().max(8.0) as u32;
    let (qx, qy) = (((dx * 4.0).round() as u32).min(3), ((dy * 4.0).round() as u32).min(3));
    if qx == 0 && qy == 0 {
      return self.get_at(ctx, name, side).map(|t| (t, px));
    }
    let key = format!("{name} {side} +{qx}/4 +{qy}/4");
    if let Some(t) = self.loaded.get(&key) {
      return Some((*t, px + 1));
    }
    let rgba = rasterize_at(name, px, qx as f32 / 4.0, qy as f32 / 4.0)?;
    self.put(ctx, key, px + 1, &rgba, egui::TextureOptions::NEAREST).map(|i| (i, px + 1))
  }

  /// A picture of `px` pixels a side, premultiplied RGBA, under `key`: drawn a pixel a pixel, or each of its pixels as large as it is drawn.
  pub fn picture(&mut self, ctx: &egui::Context, key: &str, px: u32, rgba: &[u8]) -> Option<Icon> {
    self.at_scale(ctx);
    let k = format!("picture {key}");
    if let Some(t) = self.loaded.get(&k) {
      return Some(*t);
    }
    self.put(ctx, k, px, rgba, egui::TextureOptions::NEAREST)
  }

  /// A pictogram given as SVG, `side` points a side, under `key`.
  pub fn get_svg(&mut self, ctx: &egui::Context, key: &str, svg: &str, side: f32) -> Option<Icon> {
    self.at_scale(ctx);
    let k = format!("svg {key} {side}");
    if let Some(t) = self.loaded.get(&k) {
      return Some(*t);
    }
    let px = (side * self.ppp).round().max(4.0) as u32;
    let rgba = rasterize_svg(svg, px)?;
    self.put(ctx, k, px, &rgba, egui::TextureOptions::LINEAR)
  }

  /// The coverage of `name` at the context's scale, as [`Icons::get`] draws it.
  pub fn mask(&mut self, ctx: &egui::Context, name: &str) -> Option<Arc<Mask>> {
    self.at_scale(ctx);
    let px = (SIDE * self.ppp).round().max(8.0) as u32;
    let k = format!("icon {name} {px}");
    self.mask_of(k, px, || rasterize(name, px))
  }

  /// The coverage of a pictogram given as SVG, as [`Icons::get_svg`] draws it.
  pub fn mask_svg(&mut self, ctx: &egui::Context, key: &str, svg: &str, side: f32) -> Option<Arc<Mask>> {
    self.at_scale(ctx);
    let px = (side * self.ppp).round().max(4.0) as u32;
    let k = format!("svg {key} {px}");
    self.mask_of(k, px, || rasterize_svg(svg, px))
  }

  fn mask_of(&mut self, k: String, px: u32, raster: impl FnOnce() -> Option<Vec<u8>>) -> Option<Arc<Mask>> {
    if let Some(m) = self.masks.get(&k) {
      return Some(m.clone());
    }
    let rgba = raster()?;
    let m = Arc::new(Mask { key: k.clone(), px, alpha: rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect() });
    self.masks.insert(k, m.clone());
    Some(m)
  }

  /// Everything made again at a new scale.
  fn at_scale(&mut self, ctx: &egui::Context) {
    let ppp = ctx.pixels_per_point();
    if (ppp - self.ppp).abs() > 1e-3 {
      self.loaded.clear();
      self.sheets.clear();
      self.masks.clear();
      self.ppp = ppp;
    }
  }
}
