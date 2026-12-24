//! What a visual draws with, and the rule it cannot draw without: a point of data reads.
//!
//! A visual has a [`Pen`]. It writes words with it, which are read as they stand. It has no way to lay
//! ink: every fill, ring, picture and curve is a method of [`Brush`], and a `Brush` is made here alone, for
//! one of two things:
//!
//! - a point of data ([`Datum`]), which gives its reading: the tip under the pointer, what the arrows
//!   stop at, what a click picks ([`Pen::mark`] and those beside it: rows and columns of marks, a chart's
//!   series, wires, points);
//! - what carries nothing, called by its name ([`Plain`]: an axis, a ground, a key's swatch).
//!
//! So a visual whose points have no readings does not compile, and one that called its points an axis
//! would say so in its own source. What the readings say is the visual's business; that they are there is
//! the compiler's.

use std::{borrow::Cow, hash::Hasher, ops::Range, sync::Arc};

use egui::{epaint::Shape, pos2, Pos2, Rect, Stroke};

use super::{
  net::{self, Style},
  raised, CellsAt, FaceId, Icons, MapUse, Part, Picks, Pics, Reading, Thing, VQuad, Wide, RAISED,
};
use crate::{
  compose::chrome::Face,
  terms::{self, Among},
  vis_set::{self, Decl, Own},
};

pub mod marks;

use marks::Asking;

/// A point of data as a visual draws it: what it reads, and the thing it stands for, which is picked where
/// it is clicked. A closure that gives a [`Reading`] is one that stands for nothing; [`of`] joins the two.
pub trait Datum {
  fn reading(&self) -> Reading;
  fn thing(&self) -> Option<Thing> {
    None
  }
  /// The same point, lent to its mark by the list it is in.
  fn lent(&self) -> Lent<'_, Self>
  where
    Self: Sized,
  {
    Lent(self)
  }
}

/// A point of data lent ([`Datum::lent`]).
pub struct Lent<'d, D>(&'d D);

impl<D: Datum> Datum for Lent<'_, D> {
  fn reading(&self) -> Reading {
    self.0.reading()
  }
  fn thing(&self) -> Option<Thing> {
    self.0.thing()
  }
}

impl<F: Fn() -> Reading> Datum for F {
  fn reading(&self) -> Reading {
    self()
  }
}

/// A reading with the thing its mark stands for ([`of`]).
pub struct Of<F>(Option<Thing>, F);

/// A point of data that stands for a thing.
pub fn of<F: Fn() -> Reading>(thing: impl Into<Option<Thing>>, read: F) -> Of<F> {
  Of(thing.into(), read)
}

impl<F: Fn() -> Reading> Datum for Of<F> {
  fn reading(&self) -> Reading {
    self.1()
  }
  fn thing(&self) -> Option<Thing> {
    self.0
  }
}

/// What a visual draws that is no point of its data, each kind by its name ([`Pen::plain`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plain {
  /// an axis, its ticks and its grid
  Axis,
  /// what marks stand on or in: the black under cells, the bed of a bar, the line round a picture
  Ground,
  /// a hairline of the page: under a heading, between two groups
  Rule,
  /// a key's swatch: what a colour or a shape stands for
  Key,
  /// a picture of the words written beside it: a state's icon before its number
  Beside,
  /// a frame, a ring or a light on a mark that reads: the one picked, the cursor's, what just changed
  Over,
  /// a line that joins marks that read
  Join,
  /// the instrument of a visual with nothing to show, and the open line through it
  Unlit,
}

/// How bright a visual's light goes, as factors of paper white: what carries, lit; what changed,
/// the peak in its own colour; and the time a change falls back over (ui/spec.html, Light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
  pub lit: f32,
  pub peak: f32,
  /// seconds
  pub fall: f64,
}

impl Light {
  /// No light: a display without HDR, where nothing is lit and nothing is lost.
  pub const NONE: Light = Light { lit: 1.0, peak: 1.0, fall: 0.1 };
  /// The factor of a mark lit at `lit`: 0 none, 0.5 lit, 1 the peak, as the drawings' light canvas has it. (One that
  /// flashes and falls back is the pen's to draw: [`Pen::falling`].)
  pub fn at(&self, lit: f32) -> f32 {
    self.factor(lit, 0.0)
  }
  fn factor(&self, lit: f32, flash: f32) -> f32 {
    1.0 + (self.peak - 1.0) * lit.max(flash)
  }
  /// How much of a flash is left `since` seconds after what flashes changed.
  fn left(&self, since: f64) -> f32 {
    (1.0 - since / self.fall).max(0.0) as f32
  }
  /// A mark lit, at three times paper white.
  pub fn lit(&self) -> f32 {
    self.lit
  }
}

/// What a pen has drawn. Nothing but this module adds to it.
#[derive(Default)]
struct Canvas {
  q: Vec<VQuad>,
  under: Vec<VQuad>,
  maps: Vec<MapUse>,
  net: Option<NetReq>,
  /// something of it flashed and falls back: it is to be drawn again until that has fallen
  falls: bool,
  /// the marks that carry nothing, as ranges of `q`: kept only where a test asks for them
  plain: Option<Vec<Range<usize>>>,
  /// it answers a question, and draws nothing
  mute: bool,
}

/// What a visual came to, for the renderer: its marks, those drawn under its vector marks, those, the
/// pictures it uses, and where it has cells of the universe.
pub struct Drawn {
  pub q: Vec<VQuad>,
  pub under: Vec<VQuad>,
  pub maps: Vec<MapUse>,
  pub net: Option<NetReq>,
  pub cells_at: Vec<CellsAt>,
  /// whether a mark of it flashed and falls back: else it stays as it is until its data change
  pub falls: bool,
}

/// A visual's vector marks, and its network under them where it has one: the network's layout, where it
/// stands and how thick its wires are, the shapes beside it, and every item's style this frame. Its mesh is
/// made again where [`NetReq::key`] changes.
#[derive(Clone)]
pub struct NetReq {
  name: String,
  pub geo: Arc<net::Geo>,
  pub info: Arc<crate::vis::NetInfo>,
  pub at: (f32, f32),
  pub sw: f32,
  /// the styles of the network's own items
  own: Vec<Style>,
  pub extra: Vec<Shape>,
  /// those of the shapes that are hairlines ([`Brush::hairlines`]), by their number, in order
  pub hairs: Vec<usize>,
  /// the shapes' styles
  beside: Vec<Style>,
  /// the shapes' geometry, hashed as they came
  shaped: u64,
}

impl Default for NetReq {
  fn default() -> NetReq {
    NetReq {
      name: String::new(),
      geo: Arc::new(net::Geo::default()),
      info: Arc::new(crate::vis::NetInfo::default()),
      at: (0.0, 0.0),
      sw: 1.0,
      own: Vec::new(),
      extra: Vec::new(),
      hairs: Vec::new(),
      beside: Vec::new(),
      shaped: 0,
    }
  }
}

impl NetReq {
  /// What its mesh is of: the network by its layout's name, and the shapes by their geometry. A colour or
  /// a light is a style, and makes no mesh anew.
  pub fn key(&self) -> (String, usize, u64) {
    (self.name.clone(), self.extra.len(), self.shaped)
  }
  /// Every item's style: the network's, then the shapes'.
  pub fn styles(&self) -> impl Iterator<Item = &Style> {
    self.own.iter().chain(&self.beside)
  }
}

/// A shape's geometry added to a hash: its points and its widths, not its colours.
fn hash_shape(h: &mut impl Hasher, s: &Shape) {
  let mut p = |v: f32| h.write_u32(v.to_bits());
  match s {
    Shape::Circle(c) => [c.center.x, c.center.y, c.radius, c.stroke.width, (c.fill.a() > 0) as u8 as f32].into_iter().for_each(p),
    Shape::LineSegment { points, stroke } => {
      points.iter().for_each(|q| [q.x, q.y].into_iter().for_each(&mut p));
      p(stroke.width);
    }
    Shape::Path(l) => {
      l.points.iter().for_each(|q| [q.x, q.y].into_iter().for_each(&mut p));
      [l.stroke.width, l.closed as u8 as f32, (l.fill.a() > 0) as u8 as f32, l.points.len() as f32].into_iter().for_each(p);
    }
    Shape::CubicBezier(c) => {
      c.points.iter().for_each(|q| [q.x, q.y].into_iter().for_each(&mut p));
      p(c.stroke.width);
    }
    Shape::Vec(v) => v.iter().for_each(|s| hash_shape(h, s)),
    other => h.write(format!("{other:?}").as_bytes()),
  }
}

/// A hasher of a few words a shape, quick on thousands of them.
#[derive(Default)]
struct Quick(u64);
impl Hasher for Quick {
  fn finish(&self) -> u64 {
    self.0
  }
  fn write(&mut self, b: &[u8]) {
    b.iter().for_each(|&v| self.write_u32(v as u32));
  }
  fn write_u32(&mut self, v: u32) {
    let x = (self.0 ^ v as u64).wrapping_mul(0x517C_C1B7_2722_0A95);
    self.0 = x ^ (x >> 32);
  }
}

/// What the renderer gives a visual to draw with.
pub struct Pen<'a> {
  /// what is drawn so far, and what is asked of it: this module's alone
  canvas: Canvas,
  asking: Option<Box<Asking>>,
  /// a mark is being drawn: what is written is of it
  within: bool,
  faces: &'a [Face],
  /// device pixels a point
  pub ppp: f32,
  /// egui's atlas: its size, its white texel
  atlas: [f32; 2],
  white: [f32; 4],
  icons: Option<Icons>,
  pub light: Light,
  /// the app's time now, seconds
  pub now: f64,
  /// the rule's colours, sRGB
  pub palette: Cow<'a, [[u8; 4]]>,
  /// the maps the renderer holds already ([`Brush::map`])
  pub maps_have: &'a [(u64, u32, u32, u32)],
  /// a visual maximized: its parts ([`Pen::wide`]), and where each begins among the marks
  /// ([`Pen::part`]); a test holds each part's marks inside it
  pub wide: Option<Wide>,
  pub parts: Vec<(Part, usize)>,
  /// where its left column ends, over the universe's corner (`vis.middle`)
  pub(super) column_ends: Option<f32>,
  /// the right edge of that corner
  pub corner_ends: Option<f32>,
  /// the runs of words and numbers written, each with where it starts on its baseline and how wide
  /// it is: kept only where a test asks for them
  pub words: Option<Vec<(String, Pos2, f32)>>,
  /// where it has cells of the universe ([`Pen::cells`])
  pub cells_at: Vec<CellsAt>,
  /// the word's cells as a network's drawing has them over the network, now: where the dashed lines
  /// from the word in the universe end
  pub word_at: Option<Rect>,
  /// the thing whose wire or fibre is lit: the one read, by the pointer or the visual's own cursor
  pub lit: Option<Thing>,
  /// the things picked, marked where the drawing has them
  pub picks: Picks,
  /// the universe has the focus: the cursor's marks are in the focus colour and lit
  pub focus: bool,
  /// the visual is drawn as the paper printed it: nothing of the universe on screen is beside it
  pub printed: bool,
  /// where the chrome set the words of a visual with nothing to show ([`super::empty`])
  pub gap: Option<super::empty::Gap>,
  /// whose words it writes ([`crate::terms`]); whether their terms are underlined; those underlined, or
  /// asked after, so far; and whether what is written now is a term's own definition
  pub among: Among,
  pub underline: bool,
  pub(super) terms_seen: Vec<&'static str>,
  pub(super) defining: bool,
  /// what was changed of the visual's own settings (`vis.settings`), and what tells its maps apart from
  /// those drawn with others (empty as shipped)
  pub own: Own,
  own_key: String,
}

impl<'a> Pen<'a> {
  pub fn new(faces: &'a [Face], ppp: f32, atlas: [f32; 2], pics: Option<&'a Pics>, light: Light, now: f64, palette: &'a [[u8; 4]]) -> Pen<'a> {
    let white = [0.5 / atlas[0], 0.5 / atlas[1], 0.5 / atlas[0], 0.5 / atlas[1]];
    Pen {
      canvas: Canvas::default(),
      asking: None,
      within: false,
      faces,
      ppp,
      atlas,
      white,
      icons: pics.map(Pics::icons),
      light,
      now,
      palette: Cow::Borrowed(palette),
      maps_have: &[],
      wide: None,
      parts: Vec::new(),
      column_ends: None,
      corner_ends: None,
      words: None,
      cells_at: Vec::new(),
      word_at: None,
      lit: None,
      picks: Picks::default(),
      focus: true,
      printed: false,
      gap: None,
      among: Among::All,
      underline: false,
      terms_seen: Vec::new(),
      defining: false,
      own: Own::default(),
      own_key: String::new(),
    }
  }

  /// A pen whose marks go into a buffer used before.
  pub fn into_buffer(mut self, mut q: Vec<VQuad>) -> Pen<'a> {
    q.clear();
    self.canvas.q = q;
    self
  }

  /// What it drew.
  pub fn drawn(self) -> Drawn {
    let c = self.canvas;
    Drawn { q: c.q, under: c.under, maps: c.maps, net: c.net, cells_at: self.cells_at, falls: c.falls }
  }

  /// The factor of a mark lit at `lit` ([`Light::at`]) that flashed at the peak `since` seconds ago, where it `changed`,
  /// and falls back over the fall. This is the one way to a light that moves by itself, so that what is drawn is known
  /// to need drawing again ([`Drawn::falls`]); a visual with none is drawn once for its data.
  pub fn falling(&mut self, lit: f32, changed: bool, since: f64) -> f32 {
    let flash = if changed { self.light.left(since) } else { 0.0 };
    self.canvas.falls |= flash > 0.0;
    self.light.factor(lit, flash)
  }

  /// Whether what changed `since` seconds ago is falling back still, for a mark that is there only as long.
  pub fn fresh(&mut self, since: f64) -> bool {
    let fresh = self.light.left(since) > 0.0;
    self.canvas.falls |= fresh;
    fresh
  }

  /// What it has drawn so far, to look at: its marks; those under its vector marks; those, with its
  /// network; the pictures it uses.
  pub fn quads(&self) -> &[VQuad] {
    &self.canvas.q
  }
  pub fn under(&self) -> &[VQuad] {
    &self.canvas.under
  }
  pub fn net(&self) -> Option<&NetReq> {
    self.canvas.net.as_ref()
  }
  pub fn maps(&self) -> &[MapUse] {
    &self.canvas.maps
  }
  /// Keep from here on which marks carry nothing (a test), and those kept, as ranges of its marks.
  pub fn note_plain(&mut self) {
    self.canvas.plain = Some(Vec::new());
  }
  pub fn plain_marks(&self) -> &[Range<usize>] {
    self.canvas.plain.as_deref().unwrap_or(&[])
  }

  /// The visual's own settings, for what is drawn from here on.
  pub fn set_own(&mut self, own: &Own) {
    use std::hash::Hash;
    self.own = own.clone();
    self.own_key = if own.is_empty() {
      String::new()
    } else {
      let mut h = std::collections::hash_map::DefaultHasher::new();
      own.hash(&mut h);
      format!(" set {:x}", h.finish())
    };
  }

  /// Whether a switch of the visual's settings is on: none that shows something of the run on screen,
  /// where the visual is the paper's.
  pub fn on(&self, d: &Decl) -> bool {
    self.own.get(d) != 0 && !(self.printed && vis_set::of_the_run(d))
  }

  /// The visual is drawn as the paper printed it, or it is not: with the colours and the icons of the
  /// paper's rule, where that is another than the one running.
  pub fn of_the_paper(&mut self, print: Option<&crate::app::vis_paper::PrintDraw>) {
    self.printed = print.is_some();
    if let Some(own) = print.and_then(|p| p.states.as_ref()) {
      self.palette = Cow::Owned(own.palette.to_vec());
      self.icons = own.icons;
    }
  }

  /// The choice of one of the visual's settings, or its number.
  pub fn opt(&self, d: &Decl) -> i32 {
    self.own.get(d)
  }

  /// The marks from here on are of `part`.
  pub fn part(&mut self, part: Part) {
    self.parts.push((part, self.canvas.q.len()));
  }

  /// Draws what carries nothing, by its name: an axis, a ground, a key's swatch.
  pub fn plain<R>(&mut self, _what: Plain, draw: impl FnOnce(&mut Brush<'_, 'a>) -> R) -> R {
    let from = self.canvas.q.len();
    let r = draw(&mut Brush { pen: self });
    let to = self.canvas.q.len();
    if let Some(p) = &mut self.canvas.plain {
      p.push(from..to);
    }
    r
  }

  /// The black ground cells stand on.
  pub fn ground(&mut self, x: f32, y: f32, w: f32, h: f32) {
    self.plain(Plain::Ground, |ink| ink.fill(x, y, w, h, [0.0, 0.0, 0.0, 1.0], 1.0));
  }

  pub(super) fn face(&self, f: FaceId) -> Option<&'a Face> {
    self.faces.get(f as usize)
  }

  /// Whether the rule's cells are drawn with icons.
  pub fn has_icons(&self) -> bool {
    self.icons.is_some_and(|i| i.any())
  }

  /// A run of one face from `x` on the baseline `base` (points): its glyphs, `spacing` points
  /// after each; its width.
  #[allow(clippy::too_many_arguments, reason = "a run of glyphs: which, where, and how it is lit")]
  pub(super) fn run(&mut self, face: FaceId, text: &str, x: f32, base: f32, color: [f32; 4], light: f32, spacing: f32) -> f32 {
    let Some(f) = self.face(face) else { return 0.0 };
    if !self.defining && face != FaceId::VisMono && (self.asking.is_some() || self.underline) {
      self.terms_in(face, text, x, base, spacing);
    }
    if self.canvas.mute {
      let w = self.width(face, text, spacing);
      if let Some(v) = &mut self.words {
        v.push((text.to_string(), pos2(x, base), w));
      }
      return w;
    }
    let s = self.ppp;
    let mut at = x;
    let mut last: Option<usize> = None;
    for ch in text.chars() {
      // a raised digit (`32⁵`): the face has none, so its own digit, smaller and raised
      let (ch, scale) = match raised(ch) {
        Some(d) => (d, RAISED),
        None => (ch, 1.0),
      };
      let Some(k) = f.slot(ch).or_else(|| f.slot('?')) else { continue };
      let g = &f.glyphs[k];
      if let Some(p) = last {
        at += f.kern(p, k);
      }
      last = Some(k);
      if g.uv_max[0] > g.uv_min[0] {
        let (w, h) = ((g.uv_max[0] - g.uv_min[0]) as f32, (g.uv_max[1] - g.uv_min[1]) as f32);
        // a glyph's offset is from the baseline's pen position, in points; its texels are pixels
        let lift = if scale < 1.0 { f.ascent * 0.42 } else { 0.0 };
        let gx = ((at + g.offset.x * scale) * s).round();
        let gy = ((base - lift + g.offset.y * scale) * s).round();
        let uv = [g.uv_min[0] as f32 / self.atlas[0], g.uv_min[1] as f32 / self.atlas[1], g.uv_max[0] as f32 / self.atlas[0], g.uv_max[1] as f32 / self.atlas[1]];
        self.canvas.q.push(VQuad { rect: [gx, gy, (w * scale).round(), (h * scale).round()], uv, color, extra: [0.0, light, 0.0, 0.0] });
      }
      at += g.advance * scale + spacing;
    }
    if let Some(w) = &mut self.words {
      w.push((text.to_string(), pos2(x, base), at - x));
    }
    at - x
  }

  /// The width of `text` in `face`.
  pub fn width(&self, face: FaceId, text: &str, spacing: f32) -> f32 {
    let Some(f) = self.face(face) else { return 0.0 };
    let mut w = 0.0;
    let mut last: Option<usize> = None;
    for c in text.chars() {
      let (c, scale) = match raised(c) {
        Some(d) => (d, RAISED),
        None => (c, 1.0),
      };
      let Some(k) = f.slot(c).or_else(|| f.slot('?')) else { continue };
      w += f.glyphs[k].advance * scale + spacing + last.map_or(0.0, |p| f.kern(p, k));
      last = Some(k);
    }
    w
  }
}

impl Pen<'_> {
  /// The terms in a run of words written at `x` on the baseline `base` (`vis.terms`): each a mark
  /// that reads its definition; the first of each underlined, where the terms are shown. The keys
  /// stop at the first of each alone.
  fn terms_in(&mut self, face: FaceId, text: &str, x: f32, base: f32, spacing: f32) {
    for (r, t) in terms::find(text, self.among) {
      let first = !self.terms_seen.contains(&t.name);
      if first {
        self.terms_seen.push(t.name);
      }
      let x0 = x + self.width(face, &text[..r.start], spacing);
      let w = self.width(face, &text[r], spacing) - spacing;
      let (up, down) = self.face(face).map_or((8.0, 3.0), |f| (f.ascent * 0.8, f.font_height - f.ascent));
      let at = Rect::from_min_max(pos2(x0, base - up), pos2(x0 + w, base + down));
      // (one the keys pass over is counted all the same: a group of marks has one number, whatever the
      // question)
      match self.asking.as_deref_mut().filter(|a| !first && a.steps()) {
        Some(a) => a.pass(),
        // (its words are written by the run they are of)
        None => self.term(at, || Reading { value: t.name.to_string(), name: t.means.to_string(), against: None, term: true }),
      }
      if self.underline && first {
        let mut c = super::rgba(crate::compose::theme::Ink::ink3());
        c[3] *= 0.9;
        self.plain(Plain::Rule, |ink| ink.hline(x0, x0 + w, (base + 2.0).floor() + 0.5, Some((1.0, 2.0)), c, false));
      }
    }
  }
}

/// What lays the ink of one mark, or of what carries nothing: handed to the closure that draws it, and to
/// nothing else. Words are written through it as with the pen it is of.
pub struct Brush<'p, 'a> {
  pen: &'p mut Pen<'a>,
}

impl<'a> std::ops::Deref for Brush<'_, 'a> {
  type Target = Pen<'a>;
  fn deref(&self) -> &Pen<'a> {
    self.pen
  }
}
impl<'a> std::ops::DerefMut for Brush<'_, 'a> {
  fn deref_mut(&mut self) -> &mut Pen<'a> {
    self.pen
  }
}

impl Brush<'_, '_> {
  /// A flat rectangle, in points, at the pixels CSS would cover: its edges rounded to whole pixels.
  pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    if self.pen.canvas.mute || color[3] <= 0.0 {
      return;
    }
    let s = self.ppp;
    // (a side of one pixel has its pixel wherever it lies: its two ends, half way between pixels, may round to one)
    let side = |at: f32, long: f32| {
      let from = (at * s).round();
      (from, if (long * s - 1.0).abs() < 1e-3 { from + 1.0 } else { ((at + long) * s).round() })
    };
    let ((x0, x1), (y0, y1)) = (side(x, w), side(y, h));
    if x1 > x0 && y1 > y0 {
      let uv = self.white;
      self.pen.canvas.q.push(VQuad { rect: [x0, y0, x1 - x0, y1 - y0], uv, color, extra: [0.0, light, 0.0, 0.0] });
    }
  }

  /// A flat rectangle ([`Brush::fill`]) drawn under the visual's vector marks, as a drawing's grid lies under
  /// its lines.
  pub fn fill_under(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    let n = self.pen.canvas.q.len();
    self.fill(x, y, w, h, color, light);
    if self.pen.canvas.q.len() > n {
      let q = self.pen.canvas.q.pop().expect("the rectangle just drawn");
      self.pen.canvas.under.push(q);
    }
  }

  /// How thick a hairline is, in points: one pixel of the display, whatever its scale. (A point is a pixel and a
  /// quarter at 125 per cent, and a line as thick would be one pixel here and two there.)
  pub fn hair(&self) -> f32 {
    1.0 / self.ppp
  }

  /// A frame of one pixel round the outside of a rectangle of points.
  pub fn frame_round(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    let t = self.hair();
    self.frame(x - t, y - t, w + 2.0 * t, h + 2.0 * t, color, light);
  }

  /// A frame of one pixel round a rectangle of points, inside it.
  pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], light: f32) {
    let t = self.hair();
    self.fill(x, y, w, t, color, light);
    self.fill(x, y + h - t, w, t, color, light);
    self.fill(x, y + t, t, h - 2.0 * t, color, light);
    self.fill(x + w - t, y + t, t, h - 2.0 * t, color, light);
  }

  /// A line of one pixel across, its middle at `y`, from `x0` to `x1` (as SVG strokes a path of
  /// width 1): dashed from `x0` where `dash` (on, off) is given; under the vector marks or over them.
  pub fn hline(&mut self, x0: f32, x1: f32, y: f32, dash: Option<(f32, f32)>, c: [f32; 4], under: bool) {
    let (on, off) = dash.unwrap_or((x1 - x0, 0.0));
    let t = self.hair();
    let mut s = x0;
    while s < x1 {
      let e = (s + on).min(x1);
      if under {
        self.fill_under(s, y - t / 2.0, e - s, t, c, 1.0);
      } else {
        self.fill(s, y - t / 2.0, e - s, t, c, 1.0);
      }
      if off <= 0.0 {
        break;
      }
      s += on + off;
    }
  }

  /// A line of one pixel down, its middle at `x`, from `y0` to `y1` ([`Brush::hline`]).
  pub fn vline(&mut self, x: f32, y0: f32, y1: f32, dash: Option<(f32, f32)>, c: [f32; 4], under: bool) {
    let (on, off) = dash.unwrap_or((y1 - y0, 0.0));
    let t = self.hair();
    let mut s = y0;
    while s < y1 {
      let e = (s + on).min(y1);
      if under {
        self.fill_under(x - t / 2.0, s, t, e - s, c, 1.0);
      } else {
        self.fill(x - t / 2.0, s, t, e - s, c, 1.0);
      }
      if off <= 0.0 {
        break;
      }
      s += on + off;
    }
  }

  /// A ring of radius `r` and a line `w` wide about `(cx, cy)`, in points, each pixel at the share
  /// of it covered.
  pub fn ring(&mut self, cx: f32, cy: f32, r: f32, w: f32, color: [f32; 4], light: f32) {
    let s = self.ppp;
    let (px, py, r, w) = (cx * s, cy * s, r * s, w * s);
    let reach = (r + w).ceil() + 1.0;
    for j in (py - reach).floor() as i32..=(py + reach).ceil() as i32 {
      for i in (px - reach).floor() as i32..=(px + reach).ceil() as i32 {
        let d = egui::vec2(i as f32 + 0.5 - px, j as f32 + 0.5 - py).length();
        let a = ((d + 0.5).min(r + w / 2.0) - (d - 0.5).max(r - w / 2.0)).clamp(0.0, 1.0);
        if a > 0.02 {
          let mut c = color;
          c[3] *= a;
          self.fill(i as f32 / s, j as f32 / s, 1.0 / s, 1.0 / s, c, light);
        }
      }
    }
  }

  /// A line of a pixel through points, in flat marks: for one that moves, drawn with no mesh made anew.
  pub fn trace(&mut self, pts: &[Pos2], c: [f32; 4], light: f32) {
    let px = 1.0 / self.ppp;
    for w in pts.windows(2) {
      let (a, b) = (w[0], w[1]);
      let n = ((b.x - a.x).abs() / px).ceil().max(1.0) as usize;
      let y = |i: usize| a.y + (b.y - a.y) * i as f32 / n as f32;
      for i in 0..n {
        let x = a.x + (b.x - a.x) * i as f32 / n as f32;
        let (lo, hi) = (y(i).min(y(i + 1)), y(i).max(y(i + 1)));
        self.fill(x, lo, px, (hi - lo).max(px), c, light);
      }
    }
  }

  /// A spark (`V.spark`): a point of white at the peak, where something happens now.
  pub fn spark(&mut self, cx: f32, cy: f32) {
    if self.pen.canvas.mute {
      return;
    }
    let (l, uv) = (self.light.peak, self.white);
    // a disc of radius 1.6: its middle pixel whole, the pixels about it at their cover
    let s = self.ppp;
    let (px, py) = ((cx * s).floor(), (cy * s).floor());
    for (dx, dy, a) in
      [(0.0, 0.0, 1.0), (-1.0, 0.0, 0.62), (1.0, 0.0, 0.62), (0.0, -1.0, 0.62), (0.0, 1.0, 0.62), (-1.0, -1.0, 0.2), (1.0, -1.0, 0.2), (-1.0, 1.0, 0.2), (1.0, 1.0, 0.2)]
    {
      self.pen.canvas.q.push(VQuad { rect: [px + dx, py + dy, 1.0, 1.0], uv, color: [1.0, 1.0, 1.0, a], extra: [0.0, l, 0.0, 0.0] });
    }
  }

  /// State `s` drawn `size` points square with its top left at `(x, y)` (snapped to a pixel), as
  /// Golly draws a cell enlarged: its icon where the rule has icons and `size` is a whole multiple
  /// of one of Golly's sizes (7, 15, 31), every pixel of the icon a square of whole pixels, never
  /// enlarged between whole numbers; else, and for a rule without icons, a square of its colour.
  pub fn icon(&mut self, size: u32, s: u8, x: f32, y: f32, light: f32, alpha: f32) {
    if self.pen.canvas.mute {
      return;
    }
    let icon = self.icons.and_then(|p| [31u32, 15, 7].into_iter().filter(|b| size.is_multiple_of(*b)).find_map(|b| p.at(b, s).map(|at| (p, b, at))));
    let (x0, y0) = ((x * self.ppp).round(), (y * self.ppp).round());
    let side = size as f32 * self.ppp;
    match icon {
      Some((p, b, (ix, iy))) => {
        let (pw, ph) = (p.w as f32, p.h as f32);
        let uv = [ix as f32 / pw, iy as f32 / ph, (ix + b) as f32 / pw, (iy + b) as f32 / ph];
        self.pen.canvas.q.push(VQuad { rect: [x0, y0, side, side], uv, color: [1.0, 1.0, 1.0, alpha], extra: [1.0, light, 0.0, 0.0] });
      }
      None => {
        let c = self.palette.get(s as usize).copied().unwrap_or([255; 4]);
        let uv = self.white;
        self.pen.canvas.q.push(VQuad {
          rect: [x0, y0, side.round(), side.round()],
          uv,
          color: [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, alpha],
          extra: [0.0, light, 0.0, 0.0],
        });
      }
    }
  }

  /// Cells as pixels (`V.raster`): each `px` points square in its state's colour, the empty clear
  /// over the black ground; a cell whose colour changed since the generation before glows at the
  /// peak in its own colour and falls back. `before`: the same cells then.
  #[allow(clippy::too_many_arguments, reason = "cells: which, and where they are drawn")]
  pub fn raster(&mut self, cells: &[u8], cols: usize, x: f32, y: f32, px: f32, before: Option<&[u8]>, since: f64) {
    let rows = cells.len() / cols.max(1);
    self.ground(x, y, cols as f32 * px, rows as f32 * px);
    for (i, &s) in cells.iter().enumerate() {
      if s == 0 {
        continue;
      }
      let c = self.palette.get(s as usize).copied().unwrap_or([255; 4]);
      let changed = before.is_some_and(|b| b.get(i).is_some_and(|&o| o != s));
      let f = self.falling(0.0, changed, since);
      self.fill(x + (i % cols) as f32 * px, y + (i / cols) as f32 * px, px, px, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0], f);
    }
  }

  /// A map at `(x, y)`, `w × h` pixels of its own, each `scale` points square: its pixels are
  /// made by `build` (four bytes a pixel, [`MapUse`]) only where the renderer does not hold them
  /// under `key` already. What changed flashes from `since` seconds ago.
  #[allow(clippy::too_many_arguments, reason = "a picture: which, how large, and where it is drawn")]
  pub fn map(&mut self, key: u64, w: u32, h: u32, x: f32, y: f32, scale: f32, since: f64, build: impl FnOnce(&mut [u8])) {
    self.map_scaled(key, w, h, x, y, scale, scale, since, build)
  }

  /// [`Brush::map`] with pixels `sx × sy` points.
  #[allow(clippy::too_many_arguments, reason = "a picture: which, how large, and where it is drawn")]
  pub fn map_scaled(&mut self, key: u64, w: u32, h: u32, x: f32, y: f32, sx: f32, sy: f32, since: f64, build: impl FnOnce(&mut [u8])) {
    if self.pen.canvas.mute {
      return;
    }
    let key = if self.own_key.is_empty() {
      key
    } else {
      use std::hash::Hash;
      let mut h = std::collections::hash_map::DefaultHasher::new();
      (key, &self.own_key).hash(&mut h);
      h.finish()
    };
    let y0 = self.pen.canvas.maps.iter().map(|m| m.y0 + m.h).max().unwrap_or(0);
    let px = if self.maps_have.contains(&(key, y0, w, h)) {
      None
    } else {
      let mut b = super::spare((w * h * 4) as usize);
      build(&mut b);
      Some(b)
    };
    self.pen.canvas.maps.push(MapUse { key, y0, w, h, px });
    let s = self.ppp;
    let (x0, ya) = ((x * s).round(), (y * s).round());
    let (x1, yb) = (((x + w as f32 * sx) * s).round(), ((y + h as f32 * sy) * s).round());
    let flash = self.light.left(since);
    self.pen.canvas.falls |= flash > 0.0;
    let peak = self.light.peak;
    // (the colour carries the map's width and its rows in the atlas, which a pixel's texels keep within)
    self.pen.canvas.q.push(VQuad {
      rect: [x0, ya, x1 - x0, yb - ya],
      uv: [0.0, y0 as f32, w as f32, (y0 + h) as f32],
      color: [w as f32, y0 as f32, (y0 + h) as f32, 1.0],
      extra: [2.0, peak - 1.0, flash, 0.0],
    });
  }

  /// Cells `w × h` (a state each) as a map filling `r`: a cell in its state's colour, black where
  /// empty; whole pixels a cell where `r` gives a pixel or more, else averaged smaller.
  pub fn map_cells(&mut self, cells: &[u8], w: usize, h: usize, r: Rect) {
    let key = {
      use std::hash::Hash;
      let mut hs = std::collections::hash_map::DefaultHasher::new();
      (cells, w, h).hash(&mut hs);
      hs.finish()
    };
    let palette: Vec<[u8; 3]> = (0..256).map(|s| self.palette.get(s).map_or([255; 3], |c| [c[0], c[1], c[2]])).collect();
    let s = (r.width() / w as f32).min(r.height() / h as f32);
    // (nothing of it changed)
    self.map(key, w as u32, h as u32, r.min.x, r.min.y, s, f64::INFINITY, |px| {
      for (i, &c) in cells.iter().take(w * h).enumerate() {
        let col = if c == 0 { [0, 0, 0] } else { palette[c as usize] };
        px[i * 4..i * 4 + 4].copy_from_slice(&[col[0], col[1], col[2], super::map_code(0, false)]);
      }
    });
  }

  /// A vector mark (a curve, a disc, in points) drawn under the visual's others, in its style this frame:
  /// tessellated by the renderer again only where the geometry of the visual's changed.
  pub fn shape(&mut self, s: Shape, c: [f32; 4], light: f32) {
    if self.pen.canvas.mute {
      return;
    }
    let nr = self.pen.canvas.net.get_or_insert_default();
    let mut h = Quick(nr.shaped);
    hash_shape(&mut h, &s);
    nr.shaped = h.finish();
    nr.extra.push(s);
    nr.beside.push((c, light));
  }

  /// Lines of one colour as the kit strokes a fan's fibres (`.k-c-fib`), all of them at once: where they cross or run together
  /// it is no brighter, and on a plate they are what the drawings' browser makes of them, whatever the target blends in. Unlit.
  pub fn hairlines(&mut self, s: Shape, c: [f32; 4]) {
    self.shape(s, c, 1.0);
    if !self.pen.canvas.mute {
      let nr = self.pen.canvas.net.get_or_insert_default();
      nr.hairs.push(nr.extra.len() - 1);
      let mut h = Quick(nr.shaped);
      h.write_u32(1);
      nr.shaped = h.finish();
    }
  }

  /// A line through points, `width` thick, as a vector mark.
  pub fn polyline(&mut self, pts: Vec<Pos2>, width: f32, c: [f32; 4], light: f32) {
    if pts.len() >= 2 {
      self.shape(Shape::Path(egui::epaint::PathShape::line(pts, Stroke::new(width, egui::Color32::WHITE))), c, light);
    }
  }

  /// [`Brush::polyline`] in dashes.
  pub fn dashed(&mut self, pts: &[Pos2], width: f32, (on, off): (f32, f32), c: [f32; 4], light: f32) {
    for s in Shape::dashed_line(pts, Stroke::new(width, egui::Color32::WHITE), on, off) {
      self.shape(s, c, light);
    }
  }

  /// A disc, as a vector mark.
  pub fn disc(&mut self, at: Pos2, r: f32, c: [f32; 4], light: f32) {
    self.shape(Shape::circle_filled(at, r, egui::Color32::WHITE), c, light);
  }

  /// Discs of one radius, colour and light, as one vector mark.
  pub fn discs(&mut self, at: &[Pos2], r: f32, c: [f32; 4], light: f32) {
    self.shape(Shape::Vec(at.iter().map(|&p| Shape::circle_filled(p, r, egui::Color32::WHITE)).collect()), c, light);
  }

  /// A network, by its layout's name, where it stands, its wires `sw` thick, and the styles of its items.
  pub fn network(&mut self, name: String, geo: Arc<net::Geo>, info: Arc<crate::vis::NetInfo>, at: (f32, f32), sw: f32, styles: Vec<Style>) {
    if self.pen.canvas.mute {
      return;
    }
    let name = format!("{name}{}", self.own_key);
    let nr = self.pen.canvas.net.get_or_insert_default();
    (nr.name, nr.geo, nr.info, nr.at, nr.sw, nr.own) = (name, geo, info, at, sw, styles);
  }
}
