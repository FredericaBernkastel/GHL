//! The chrome: everything egui lays out over the universe, built from a [`Scene`] (ui/spec.html,
//! Anatomy of the window). It names every control in AccessKit's tree by its action's label, so
//! that hint letters and tests find it by name, and it hands back what a person did as
//! [`Command`]s; it calls nothing and asks no clock.
//!
//! The numbers that change by themselves are not laid out here: a [`Slot`] is left for each, a
//! paint callback in egui's order, which the renderer writes at every frame
//! ([`super::gpu`]).

use controls::{Ctl, Instrument, Pen, Seen, Stand, Tip};
use egui::{pos2, vec2, Align, Color32, Id, Layout as ELayout, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use super::{
  gpu::{CellsCallback, CornerCallback, SlotCallback},
  icons::{Icon, Icons},
  kit::Bar,
  line::{self, Metrics},
  theme::{self, Ink},
};
use crate::{
  app::{
    awaits::Await,
    hint_labels,
    scene::{DrawerLine, Scene, Slot},
    Command, Control, DrawerCmd, Focus, OwnWindow, PanelCmd, PointerCmd, Request, Snapping,
  },
  keys::{Arg, Group, Printed},
  layout::{Edges, PanelBox, PanelId, Shown, HEAD, RIGHT_W, SEP_W, STRIP, TOOL_GAP, TOOL_W},
};

mod boards;
mod drawer;
mod instruments;
mod keys;
mod nodata;
mod over;
mod rules;
pub mod saver_dialog;
mod settings;
mod settings_colours;
mod settings_keys;
mod settings_tiles;
mod strip;

use over::plate_under;
pub use settings::control_of;

/// How much larger than the drawing's a lamp's pictogram is drawn at most (the console at its most).
const ICON_MOST: f32 = 1.15;

/// The characters a slot's text is written with: the renderer finds each in egui's atlas, and
/// draws one that is not here as `?` (∞, the generation at the end of the count, was).
pub const CHARSET: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~×·◜◝◞◟∞…–";

/// What the line of the engines' background work says, where a person asks (its tooltip).
pub const BACKGROUND_ABOUT: &str = "What the engines are doing in the background, and for how long. GPU kernels compiling: \
the rule's programs for the graphics card are being built, up to a minute the first time a rule is seen and moments after \
that; the universe plays on the processor meanwhile. Racing: another engine runs beside the one playing, to find out \
whether it is faster; the one playing goes on. Reclaiming memory, catching up on new content: the generation stands \
still while they last.";

/// A face of the slots: its glyphs in egui's atlas, at the build's scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
  /// from the top of a line to its baseline, in points
  pub baseline: f32,
  pub height: f32,
  /// the font's ascent and its height, ascent and descent, as CSS lays a line out with them
  pub ascent: f32,
  pub font_height: f32,
  /// the font's size, in points
  pub size: f32,
  /// the font's kerning, where a pair has one: what egui adds between the two (the visuals' faces),
  /// a row a glyph of the first, by the second's (`glyphs.len()` square, or none where unkerned)
  pub kern: Vec<f32>,
  pub glyphs: Vec<Glyph>,
  /// each glyph's place in `glyphs` by its character's code (`u16::MAX` where it has none): a
  /// letter found at once, as the visuals' many words a frame need
  pub index: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
  pub chr: char,
  pub uv_min: [u16; 2],
  pub uv_max: [u16; 2],
  pub offset: Vec2,
  pub advance: f32,
}

impl Glyph {
  /// A letter as egui laid it out.
  fn of(g: &egui::epaint::text::Glyph) -> Glyph {
    Glyph { chr: g.chr, uv_min: g.uv_rect.min, uv_max: g.uv_rect.max, offset: g.uv_rect.offset, advance: g.advance_width }
  }
}

impl Face {
  pub fn glyph(&self, c: char) -> Option<&Glyph> {
    self.slot(c).map(|k| &self.glyphs[k])
  }
  /// A character's place among the glyphs.
  pub fn slot(&self, c: char) -> Option<usize> {
    match self.index.get(c as usize) {
      Some(&k) if k != u16::MAX => Some(k as usize),
      _ => None,
    }
  }
  /// The kerning between the glyphs at places `a` and `b`, in points.
  pub fn kern(&self, a: usize, b: usize) -> f32 {
    self.kern.get(a * self.glyphs.len() + b).copied().unwrap_or(0.0)
  }
  /// The index of the glyphs' characters ([`Face::index`]), made once they are all in.
  fn indexed(mut self) -> Face {
    let top = self.glyphs.iter().map(|g| g.chr as usize + 1).max().unwrap_or(0);
    self.index = vec![u16::MAX; top];
    for (k, g) in self.glyphs.iter().enumerate().rev() {
      self.index[g.chr as usize] = k as u16;
    }
    self
  }
  /// The width of `chars` digits.
  pub fn digits(&self, chars: usize) -> f32 {
    self.glyph('0').map_or(10.0, |g| g.advance) * chars as f32
  }
}

/// The faces slots are written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaceId {
  /// the generation, the largest thing on screen
  Big = 0,
  /// the raised digits of the words a slot is written in, but a caption's ([`FaceId::CapUp`]): 64 % of the body's 12, a number's
  /// face at 0.92 of that
  BodyUp = 1,
  /// a readout's number (`.k-readout.k-small>b`: 24 pixels)
  Read = 2,
  /// a number among a caption's words (`.k-cap .k-n`)
  Cap = 3,
  // the visuals' faces (`ui/tools/vis/vis.css`), drawn by the renderer
  /// `.k-cap`, `.k-tag`: Rajdhani 600 at 10
  VisCap = 4,
  /// a number among a caption's words: Share Tech Mono at 0.92 of 10
  VisCapNum = 5,
  /// `.k-body`, a term's definition: Rajdhani 500 at 12
  VisBody = 6,
  /// a number among the body's words
  VisBodyNum = 7,
  /// the one reading of a small panel (`.v-read>b`: Share Tech Mono at 34)
  VisRead = 8,
  /// a term's name (`dt`: Rajdhani 600 at 15)
  VisLabel = 9,
  /// a number of a list (`.v-kv>b`: Share Tech Mono at 15)
  VisLabelNum = 10,
  /// a key's number (`.v-key>b`: Share Tech Mono at 10)
  VisKeyNum = 11,
  /// a word as the engine holds it, in hexadecimal (`.k-file`: Cascadia Mono at 11.5)
  VisMono = 12,
  /// a name of the visuals' larger lists (`.k-label`: Rajdhani 500 at 15)
  VisLabel500 = 13,
  /// the network's larger words (`INK` at 12: Rajdhani 600)
  VisCap12 = 14,
  /// a number of a table of numbers (`table.v-num .k-n`: Share Tech Mono at 12, its whole size)
  VisTdNum = 15,
  /// a number among a larger list's name (`.k-label .k-n`: Share Tech Mono at 0.92 of 15)
  VisLabel500Num = 16,
  /// a ruler's number (the main window's drawing: Share Tech Mono at 0.92 of 9), drawn by the
  /// renderer
  Ruler = 17,
  /// the generation, the one number the window is about (`.k-readout.k-large>b`: Share Tech Mono
  /// at 100): its digits and signs alone
  Display = 18,
  /// the dial's figure's digits (a number at 30, `.k-n`: Share Tech Mono at 0.92 of it): its
  /// digits and signs alone
  DialFigure = 19,
  /// the dial's frames a second (a number at 20)
  DialFps = 20,
  /// a caption's raised digits, an exponent (the drawings' `up()`: 64 % of the caption's 10, a
  /// number's face at 0.92 of that)
  CapUp = 21,
  /// the dial's figure's words, its times sign (Rajdhani 300 at 30)
  DialWords = 22,
  /// the figure's power of ten, raised (64 % of its 30, a number's face at 0.92 of that)
  DialUp = 23,
  /// what a ruler's number has beside its digits, its sign first (Rajdhani 600 at 9)
  RulerWords = 24,
  /// the size of what is selected or in hand, in cells (Share Tech Mono at 13)
  Size = 25,
}

/// Every face, in the order of [`FaceId`].
const FACES: [FaceId; 26] = [
  FaceId::Big,
  FaceId::BodyUp,
  FaceId::Read,
  FaceId::Cap,
  FaceId::VisCap,
  FaceId::VisCapNum,
  FaceId::VisBody,
  FaceId::VisBodyNum,
  FaceId::VisRead,
  FaceId::VisLabel,
  FaceId::VisLabelNum,
  FaceId::VisKeyNum,
  FaceId::VisMono,
  FaceId::VisLabel500,
  FaceId::VisCap12,
  FaceId::VisTdNum,
  FaceId::VisLabel500Num,
  FaceId::Ruler,
  FaceId::Display,
  FaceId::DialFigure,
  FaceId::DialFps,
  FaceId::CapUp,
  FaceId::DialWords,
  FaceId::DialUp,
  FaceId::RulerWords,
  FaceId::Size,
];

/// Every face, `letters` in the one names are written in besides its own.
fn faces(ui: &Ui, letters: &str) -> Vec<Face> {
  FACES.iter().map(|&f| face(ui, font_of(f), if f == FaceId::VisBody { letters } else { "" })).collect()
}

/// The font of the face at place `i` of a build's faces ([`Out::faces`]).
pub fn face_font(i: usize) -> Option<egui::FontId> {
  FACES.get(i).map(|&f| font_of(f))
}

/// A slot as a build placed it. A number that changes by itself is written in a monospace face,
/// at the right of its slot where it grows and shrinks (a rate, a count), so that none of its
/// digits moves; the generation, which only grows, from the left.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotPlace {
  pub slot: Slot,
  pub rect: Rect,
  pub face: FaceId,
  pub color: Color32,
  pub align: Align,
  /// the face of the numbers among its words, where they have their own (`.k-cap .k-n`)
  pub nums: Option<FaceId>,
  /// the colour of what it lies on: a mark at a strength is mixed with it once
  pub on: Color32,
  /// the row of points that leads up to its words, for the part of it that depends on them
  pub lead: Option<controls::Lead>,
  /// what stands after its number
  pub unit: Option<Unit>,
}

/// The unit after a slot's number (`FPS`). The renderer places the two as one, so the chrome need not know how many digits the number has.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
  /// its letters, each with where it stands after a whole pixel, for the word to begin on it, and a quarter, a half and three quarters of one past
  /// it: a letter's image is the one for the fraction of a pixel its place has ([`line::laid`])
  glyphs: [Vec<(f32, Glyph)>; 4],
  pub width: f32,
  pub color: Color32,
  /// from the number's end to the word's beginning, in points
  pub gap: f32,
}

impl Unit {
  fn set(p: &egui::Painter, word: &str, font: egui::FontId, color: Color32, gap: f32) -> Unit {
    let job = egui::text::LayoutJob::simple_singleline(word.into(), font, Color32::WHITE);
    let ppp = p.ctx().pixels_per_point();
    let glyphs = std::array::from_fn(|k| {
      let g = line::laid(p, k as f32 / 4.0 / ppp, 0.0, job.clone()).1;
      g.rows.iter().flat_map(|r| r.row.glyphs.iter().map(|gl| (r.pos.x + gl.pos.x, Glyph::of(gl)))).collect()
    });
    Unit { glyphs, width: line::width(p, &job), color, gap }
  }

  /// Its letters for the word to begin at `x`, each with where it stands (points).
  pub fn from(&self, x: f32, ppp: f32) -> impl Iterator<Item = (f32, &Glyph)> {
    let quarters = (x * ppp * 4.0).round() as i64;
    let whole = quarters.div_euclid(4) as f32 / ppp;
    self.glyphs[quarters.rem_euclid(4) as usize].iter().map(move |(dx, g)| (whole + dx, g))
  }
}

/// What a build hands back.
#[derive(Default)]
pub struct Out {
  pub intents: Vec<Command>,
  pub controls: Vec<Control>,
  pub slots: Vec<SlotPlace>,
  pub faces: Vec<Face>,
  /// the panel whose edges are lit, and which: the pointer on the band that takes them, or
  /// holding it
  pub lit_edges: Option<(PanelId, Edges)>,
  /// the lamps that are on, for the renderer to light (`gpu::LampCallback`)
  pub lamps: Vec<crate::compose::gpu::LitLamp>,
  /// where the words of the visuals with nothing to show stand, for the renderer to draw their instruments round
  /// (`compose::vis::empty`)
  pub gaps: Vec<(crate::vis::VisId, crate::compose::vis::empty::Gap)>,
  /// the term whose definition is in a tip, and where the tip is (`vis.terms`)
  pub term: Option<(&'static str, Rect)>,
  /// the wires under a page of settings that carry, for the renderer to have light run along ([`Slot::Wires`])
  pub wires: controls::wire::Feed,
  /// how many places a row has of what stands side by side on a page of settings ([`crate::app::App::page_per`])
  pub per: Option<usize>,
}

/// The chrome's own state between builds.
#[derive(Default)]
pub struct Chrome {
  icons: Icons,
  /// the window it draws, by egui's context: its fonts and its icons are in there
  of: Option<egui::Context>,
  mono: Option<Vec<u8>>,
  last_pointer: (Option<Pos2>, bool),
  /// the visual's panel the pointer was over and where, in the main window; and in each undocked
  /// visual's own
  last_read: Option<(PanelId, Pos2)>,
  last_read_in: std::collections::HashMap<PanelId, Pos2>,
}

/// What the visuals and the rulers write: the letters, the figures and the signs of their words
/// (Rajdhani has no spinner's quarter circles, which the chrome's numbers' faces draw from
/// Cascadia Mono). A command without a key is told by its name between quotes ([`crate::keys::Printed::said`]).
pub const VIS_CHARSET: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~×·–−—≈…“”‘’";

/// What the generation's own face writes: a number, the end of the count, and what stands for a
/// sign it lacks (a glyph of 100 points is not made for every letter).
const DISPLAY_CHARSET: &str = " ,0123456789∞…?";
/// The dial's figure's characters: a rate's digits.
const DIAL_CHARSET: &str = " .,-0123456789";
/// And what it has beside them.
const DIAL_WORDS_CHARSET: &str = " ×?";

fn face(ui: &Ui, font: egui::FontId, letters: &str) -> Face {
  // (the rulers' words are the visuals' letters, set without kerning)
  let ruler = font == font_of(FaceId::RulerWords);
  let vis = !ruler && (matches!(&font.family, egui::FontFamily::Name(n) if &**n == "semibold") || font.size == 34.0 || is_vis_font(&font));
  let display = font == font_of(FaceId::Display);
  let dial = font == font_of(FaceId::DialFigure);
  let charset = if display {
    DISPLAY_CHARSET
  } else if dial {
    DIAL_CHARSET
  } else if font == font_of(FaceId::DialWords) {
    DIAL_WORDS_CHARSET
  } else if vis || ruler {
    VIS_CHARSET
  } else {
    CHARSET
  };
  // a letter a row, each at the start of its row: every glyph's image is the one egui makes at a
  // whole pixel. (egui keeps a glyph's image in four bins of a pixel's fraction; laid out in one
  // line, each letter's image was the one for the fraction its place in that line had, and the
  // renderer, which sets glyphs on whole pixels, drew it moved by as much, up to three quarters
  // of a pixel: "visu al", "b and".) A letter alone has its own advance, no neighbour's kerning
  let more = letters.chars().filter(|c| !charset.contains(*c));
  let rows = charset.chars().chain(more).map(String::from).collect::<Vec<_>>().join("\n");
  let g = ui.painter().layout_no_wrap(rows, font.clone(), Color32::WHITE);
  let mut f = Face { height: g.rows.first().map_or(0.0, |r| r.row.size.y), size: font.size, ..Default::default() };
  for (k, row) in g.rows.iter().enumerate() {
    for gl in &row.row.glyphs {
      // (a line's metrics are the font's, the same for every letter in it)
      if k == 0 {
        f.baseline = row.pos.y + gl.pos.y;
        f.ascent = gl.font_ascent;
        f.font_height = gl.font_height;
      }
      f.glyphs.push(Glyph::of(gl));
    }
  }
  let mut f = f.indexed();
  if vis {
    // every pair of the visuals' letters once, in one line, a space after each pair. The shaper
    // kerns by the advance of a pair's first: what that is past the letter's own advance is the
    // pair's kerning. Where egui puts the second is a whole pixel, not the kerning: read as
    // kerning, its rounding moved each digit by up to a point by its neighbours, and a number
    // shifted as it changed
    let chars: Vec<char> = VIS_CHARSET.chars().filter(|c| !c.is_whitespace()).collect();
    let mut pairs = String::with_capacity(chars.len() * chars.len() * 2);
    for &a in &chars {
      for &b in &chars {
        pairs.push(a);
        pairs.push(b);
        pairs.push(' ');
      }
    }
    let g = ui.painter().layout_no_wrap(pairs, font, Color32::WHITE);
    if let Some(row) = g.rows.first() {
      let gl = &row.row.glyphs;
      let triples = || (0..gl.len().saturating_sub(1)).step_by(3).map(|k| (&gl[k], &gl[k + 1]));
      let n = f.glyphs.len();
      for (a, b) in triples() {
        let (Some(i), Some(j)) = (f.slot(a.chr), f.slot(b.chr)) else { continue };
        // (a pair the shaper set as one glyph, a ligature such as fi: its first carries both
        // letters' advances and its second none. The renderer sets letters one by one: read as
        // kerning, it put a letter's width of space between the two)
        if b.advance_width.abs() < 0.01 && f.glyphs[j].advance > 0.01 {
          continue;
        }
        let kern = a.advance_width - f.glyphs[i].advance;
        if kern.abs() > 0.01 {
          f.kern.resize(n * n, 0.0);
          f.kern[i * n + j] = kern;
        }
      }
    }
  }
  f
}

/// Whether a font is one of the visuals' (their faces are kerned).
fn is_vis_font(font: &egui::FontId) -> bool {
  FACES[4..=FaceId::Ruler as usize].iter().any(|&f| font_of(f) == *font)
}

fn font_of(f: FaceId) -> egui::FontId {
  match f {
    FaceId::Big => egui::FontId::new(theme::size("--k-t-big"), theme::numbers()),
    FaceId::BodyUp => egui::FontId::new(theme::size("--k-t-body") * 0.64 * theme::NUM_SCALE, theme::numbers()),
    FaceId::Read => egui::FontId::new(24.0, theme::numbers()),
    FaceId::Cap => egui::FontId::new(theme::size("--k-t-cap") * theme::NUM_SCALE, theme::numbers()),
    FaceId::VisCap => egui::FontId::new(theme::size("--k-t-cap"), theme::semibold()),
    FaceId::VisCapNum => egui::FontId::new(theme::size("--k-t-cap") * theme::NUM_SCALE, theme::numbers()),
    FaceId::VisBody => egui::FontId::new(theme::size("--k-t-body"), egui::FontFamily::Proportional),
    FaceId::VisBodyNum => egui::FontId::new(theme::size("--k-t-body") * theme::NUM_SCALE, theme::numbers()),
    FaceId::VisRead => egui::FontId::new(34.0, theme::numbers()),
    FaceId::VisLabel => egui::FontId::new(theme::size("--k-t-label"), theme::semibold()),
    FaceId::VisLabelNum => egui::FontId::new(theme::size("--k-t-label"), theme::numbers()),
    FaceId::VisKeyNum => egui::FontId::new(theme::size("--k-t-cap"), theme::numbers()),
    FaceId::VisMono => egui::FontId::new(11.5, egui::FontFamily::Monospace),
    FaceId::VisLabel500 => egui::FontId::new(theme::size("--k-t-label"), egui::FontFamily::Proportional),
    FaceId::VisCap12 => egui::FontId::new(12.0, theme::semibold()),
    FaceId::VisTdNum => egui::FontId::new(theme::size("--k-t-body"), theme::numbers()),
    FaceId::VisLabel500Num => egui::FontId::new(theme::size("--k-t-label") * theme::NUM_SCALE, theme::numbers()),
    FaceId::Ruler => egui::FontId::new(9.0 * theme::NUM_SCALE, theme::numbers()),
    FaceId::Display => egui::FontId::new(theme::size("--k-t-display"), theme::numbers()),
    FaceId::DialFigure => egui::FontId::new(30.0 * theme::NUM_SCALE, theme::numbers()),
    FaceId::DialFps => egui::FontId::new(20.0 * theme::NUM_SCALE, theme::numbers()),
    FaceId::CapUp => egui::FontId::new(theme::size("--k-t-cap") * 0.64 * theme::NUM_SCALE, theme::numbers()),
    FaceId::DialWords => egui::FontId::new(30.0, theme::light_face()),
    FaceId::DialUp => egui::FontId::new(30.0 * 0.64 * theme::NUM_SCALE, theme::numbers()),
    FaceId::RulerWords => egui::FontId::new(9.0, theme::semibold()),
    FaceId::Size => egui::FontId::new(13.0, theme::numbers()),
  }
}

impl Chrome {
  /// A chrome with Cascadia Mono's bytes for file names, where Windows has it.
  pub fn new(mono: Option<Vec<u8>>) -> Chrome {
    Chrome { mono, ..Default::default() }
  }

  /// Fonts and style on the context: once, before the first build.
  pub fn install(&mut self, ctx: &egui::Context) {
    // (a panel undocked again has another window, and that an egui of its own: nothing it kept is of this one)
    if self.of.as_ref() != Some(ctx) {
      let mono = self.mono.take();
      theme::install(ctx, mono.clone());
      *self = Chrome { of: Some(ctx.clone()), mono, ..Default::default() };
    }
  }

  /// Build one panel filling a window of its own (an undocked panel): its content alone, at the
  /// step of detail the window's size fits, and the padlock of a visual that has one.
  pub fn panel_window(&mut self, ui: &mut Ui, scene: &Scene, id: PanelId) -> Out {
    let ctx = ui.ctx().clone();
    self.install(&ctx);
    theme::set_accent(scene.accent);
    let mut b = Build { ctx: ctx.clone(), scene, keys: &scene.keys, out: Out::default(), icons: &mut self.icons, field: None, plated: false, halo: false, own: true };
    b.out.faces = faces(ui, &scene.letters);
    // (its window's own head, then the panel as the board has it, on the ground's colour)
    ui.painter().rect_filled(ui.max_rect(), 0.0, Ink::bg());
    let rect = crate::layout::in_own_window(ui.max_rect().size());
    b.title_bar(ui, Rect::from_min_max(ui.max_rect().min, pos2(rect.max.x, rect.min.y)), id);
    let p = PanelBox { id, rect, shown: Shown::Undocked, step: crate::layout::step_for(id, rect.size()), z: 0, middle: false };
    if let PanelId::Vis(_) = id {
      // (its marks read and picked as in the main window)
      let r = Instrument::Marks.at(ui, rect, Id::unique("marks"), "");
      if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked()) {
        b.out.intents.push(Command::Panel(PanelCmd::Pick(id, at)));
      }
      let at = ctx.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p) && !scene.pointer_off);
      if at != self.last_read_in.get(&id).copied() {
        match at {
          Some(at) => {
            self.last_read_in.insert(id, at);
            b.out.intents.push(Command::Panel(PanelCmd::Read(Some((id, at)))));
          }
          None => drop(self.last_read_in.remove(&id)),
        }
      }
      b.read_node(ui, &p);
    }
    b.content(ui, &p);
    // (its window has the keyboard: a panel on no plate says so as it does on the board)
    if b.has_focus(id) && !b.plated {
      b.bar_beside(ui, rect);
    }
    controls::draw::stand_on(ui, b.ground(id));
    b.still(ui, &p);
    b.padlock(ui, &p);
    b.printed(ui, &p);
    b.tip_of_mark(rect);
    if scene.aim.is_some_and(|a| a.id == id) && !ctx.input(|i| i.pointer.any_down()) {
      b.out.intents.push(Command::Panel(PanelCmd::AimOff));
    }
    b.out
  }

  /// Build the chrome of `scene` in `ui` (the whole window).
  pub fn ui(&mut self, ui: &mut Ui, scene: &Scene) -> Out {
    let ctx = ui.ctx().clone();
    self.install(&ctx);
    theme::set_accent(scene.accent);
    let mut b = Build { ctx: ctx.clone(), scene, keys: &scene.keys, out: Out::default(), icons: &mut self.icons, field: None, plated: false, halo: scene.halo, own: false };
    b.out.faces = faces(ui, &scene.letters);
    if let Some(d) = &scene.dialog {
      b.saver_dialog(d);
      return b.out;
    }
    b.universe(ui);
    b.card();
    if scene.clean {
      // nothing but the universe: the screensaver's visuals as they come and go, its entry's name as
      // it fades, a key's name for a second
      b.show();
      b.over_clean();
      b.palette();
      b.question();
      return b.out;
    }
    // a visual maximized, or in the middle, covers the board: the panels under it are not drawn
    let covered = scene.layout.cover().is_some();
    if !covered {
      b.sel_lead();
      b.word_lead();
    }
    // from back to front: the panel handled last is drawn over the others and takes the pointer
    // where they overlap
    let mut layers = Vec::new();
    for p in scene.layout.drawn() {
      b.panel(p);
      layers.push(egui::LayerId::new(Order::Middle, panel_area(p.id)));
    }
    // (a chain over its two panels and under what is in front of them, the drawer's tab over the drawer; and the
    // lamps of the closed ones, and its tab while it is away, under them all: a panel put there covers them)
    for (x, y) in b.chains() {
      let on = layers.iter().rposition(|l| [x, y].iter().any(|&id| *l == egui::LayerId::new(Order::Middle, panel_area(id))));
      layers.insert(on.map_or(layers.len(), |i| i + 1), egui::LayerId::new(Order::Middle, chain_area(x, y)));
    }
    if !covered && b.tab() {
      let on = layers.iter().rposition(|l| *l == egui::LayerId::new(Order::Middle, panel_area(PanelId::Drawer)));
      layers.insert(on.map_or(0, |i| i + 1), egui::LayerId::new(Order::Middle, Id::unique("drawer tab")));
    }
    if !covered && b.lamps() {
      layers.insert(0, egui::LayerId::new(Order::Middle, Id::unique("lamps")));
    }
    // a drag whose panel went from under the pointer (a key closed it) ends when the button is up
    if scene.dragging.is_some() && !ctx.input(|i| i.pointer.any_down()) {
      b.out.intents.push(Command::Panel(PanelCmd::End));
    }
    // and so does one of a padlock, let go where the padlock did not see it: it locks nothing. One
    // of an undocked panel is its own window's: the line that joins it to the pointer goes on here
    if let Some(a) = &scene.aim {
      if scene.layout.panel(a.id).is_some_and(|p| p.shown == Shown::Undocked) {
        aim_line(&ctx, a.from, a.at);
      } else if !ctx.input(|i| i.pointer.any_down()) {
        b.out.intents.push(Command::Panel(PanelCmd::AimOff));
      }
    }
    b.strip();
    // (over the panels in their places the overlays' legend, and it under a panel maximized or a window opened over
    // the board; the strip under them all: egui raises what is clicked, and its corner marks then stood over them)
    if !covered && b.legend_plate() {
      let over = scene.layout.drawn().iter().rev().take_while(|p| p.shown == Shown::Max || p.id.is_window()).count();
      layers.insert(layers.len() - over, egui::LayerId::new(Order::Middle, Id::unique("legend")));
    }
    layers.insert(0, egui::LayerId::new(Order::Middle, Id::unique("strip")));
    stack(&ctx, &layers);
    b.message();
    b.palette();
    b.question();
    b.keys_panel();
    b.tip_of_mark(Rect::from_min_size(Pos2::ZERO, scene.size));
    b.hints();
    if let Some(t) = &scene.copy {
      ctx.copy_text(t.clone());
      b.out.intents.push(Command::Copied);
    }
    // the pointer, for the panels' buttons, the zoom about it and the cell under it
    let p = ctx.input(|i| i.pointer.latest_pos());
    let over = p.is_some_and(|at| b.on_cells(at));
    if (p, over) != self.last_pointer {
      self.last_pointer = (p, over);
      b.out.intents.push(Command::Pointer(PointerCmd::Move(p, over)));
    }
    // and for the visuals' marks: which one it is over, and where
    let on = p.filter(|_| !scene.pointer_off).and_then(|at| b.visual_at(at).map(|id| (id, at)));
    if on != self.last_read {
      self.last_read = on;
      b.out.intents.push(Command::Panel(PanelCmd::Read(on)));
    }
    b.out
  }
}

impl Build<'_> {
  /// A panel's picture: a visual's is its lamp's pictogram, as its head has it.
  fn pic_of(&self, id: PanelId) -> controls::Pic<'static> {
    let lamp = crate::compose::kit::hive().lamps.iter().find(|l| crate::vis::VisId::of_item(&l.key).is_some_and(|v| id == PanelId::Vis(v)));
    lamp.map_or(controls::Pic::Icon(id.icon()), |l| controls::Pic::Svg(&l.key, &l.svg))
  }

  /// The head of the window of its own a panel has (`.k-titlebar`): dragged, it moves the window; pressed twice, the window is as large as its
  /// display, or as it was; the way back onto the board, which closing the window is too (`frame.panel-undock`).
  fn title_bar(&mut self, ui: &mut Ui, r: Rect, id: PanelId) {
    let back = format!("Put the {} back onto the board", id.name().to_lowercase());
    let maximized = self.scene.windows_max.contains(&id);
    let t = controls::TitleBar { pic: self.pic_of(id), title: id.name(), back: &back, maximized, stand: Stand::default() }.show(ui, self.icons, r);
    let of = |w: OwnWindow| Command::Window(Request::Of(id, w));
    if t.bar.drag_started() {
      self.out.intents.push(of(OwnWindow::Drag));
    } else if t.bar.double_clicked() {
      self.out.intents.push(of(OwnWindow::MaximizeToggle));
    }
    let dock = Command::Panel(PanelCmd::Button(id, "undock"));
    let size = if maximized { "Restore the window" } else { "Maximize the window" };
    for (b, label, key, command) in [
      (&t.back, back.as_str(), self.keys.of("panel.undock"), dock.clone()),
      (&t.minimize, "Minimize the window", None, of(OwnWindow::Minimize)),
      (&t.maximize, size, None, of(OwnWindow::MaximizeToggle)),
      (&t.close, "Close the window: its panel goes back onto the board", None, dock),
    ] {
      self.given(b, label, command);
      self.tells(b, &Tip::new(label).key(key), None);
    }
  }
}

/// The line that joins a padlock in the pointer's hand to the pointer, over everything.
fn aim_line(ctx: &egui::Context, from: Pos2, to: Pos2) {
  let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("aim")));
  painter.extend(egui::Shape::dashed_line(&[from, to], Stroke::new(1.0, Ink::hot()), 3.0, 3.0));
}

/// A panel's area: its layer among the panels.
fn panel_area(id: PanelId) -> Id {
  Id::unique(("panel", id))
}

/// The area of the chain on the seam of two panels.
fn chain_area(a: PanelId, b: PanelId) -> Id {
  Id::unique(("chain", a, b))
}

/// The panels' layers put in the board's order, `want` from back to front. egui raises the layers
/// asked for over the others at the end of a pass, keeping the order they had among themselves,
/// so the fewest from the top of `want` are raised that make the order right; where none can in
/// one pass (a board loaded over another), the lowest layer out of its place is put right, a pass
/// at a time.
fn stack(ctx: &egui::Context, want: &[egui::LayerId]) {
  let have: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().filter(|l| want.contains(l)).collect());
  if have == want {
    return;
  }
  for k in (0..want.len()).rev() {
    let top = &want[k..];
    let below: Vec<egui::LayerId> = have.iter().copied().filter(|l| !top.contains(l)).collect();
    let raised: Vec<egui::LayerId> = have.iter().copied().filter(|l| top.contains(l)).collect();
    if below == want[..k] && raised == top {
      for &l in top {
        ctx.move_to_top(l);
      }
      return;
    }
  }
  if let Some(i) = (0..want.len()).find(|&i| have.get(i) != Some(&want[i])) {
    for &l in have.iter().filter(|l| **l != want[i] && !want[..i].contains(l)) {
      ctx.move_to_top(l);
    }
    ctx.request_repaint();
  }
}

/// Where a galley's top goes for its line to stand on a line box `line` high about `mid` as the browser sets it that the drawings are
/// drawn in ([`super::line`]). (The line is its largest face's: a number among words does not move them.)
fn css_top(g: &egui::Galley, mid: f32, line: f32) -> f32 {
  let Some(gl) = g.rows.first().and_then(|r| r.row.glyphs.iter().max_by(|a, b| a.font_height.total_cmp(&b.font_height))) else { return mid - g.size().y / 2.0 };
  let m = Metrics { ascent: gl.font_ascent, height: gl.font_height };
  line::on_pixel(mid - line / 2.0 + m.baseline(line, g.pixels_per_point), g.pixels_per_point) - gl.pos.y
}

/// `job` painted on a line box `line` high about `mid`, as the browser sets it: from `x`, about it or up to it. Where its words lie
/// across, over the line's height.
fn set_line(p: &egui::Painter, x: f32, align: Align, (mid, line): (f32, f32), job: egui::text::LayoutJob) -> Rect {
  let ppp = p.ctx().pixels_per_point();
  let base = line::on_pixel(mid - line / 2.0 + line::of(&job).baseline(line, ppp), ppp);
  let r = line::put(p, x, align, base, job);
  Rect::from_min_max(pos2(r.min.x, mid - line / 2.0), pos2(r.max.x, mid + line / 2.0))
}

/// Words as a drawing's `<text>` sets them: their baseline at `y` on a whole pixel, from `x`,
/// about it or up to it (`anchor`); a number in the numbers' face at 0.92 of the size (the
/// drawings' `.k-n`: a digit, or a point or a comma between two, of no run that touches a letter);
/// an exponent after a `^` (its digits, a minus at its start) at 64 % and raised 0.29 of the size,
/// as the drawings' `up()`. Where they lie.
fn svg_text(p: &egui::Painter, x: f32, y: f32, text: &str, font: egui::FontId, color: Color32, anchor: Align) -> Rect {
  let chars: Vec<char> = text.chars().collect();
  let n = chars.len();
  let digit = |i: usize| {
    let c = chars[i];
    c.is_ascii_digit() || (matches!(c, ',' | '.') && i > 0 && i + 1 < n && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit())
  };
  let mut num: Vec<bool> = (0..n).map(digit).collect();
  let mut i = 0;
  while i < n {
    if !num[i] {
      i += 1;
      continue;
    }
    let a = i;
    while i < n && num[i] {
      i += 1;
    }
    let joins = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '-'));
    if joins(a.checked_sub(1).and_then(|k| chars.get(k))) || joins(chars.get(i)) {
      num[a..i].iter_mut().for_each(|v| *v = false);
    }
  }
  // the runs: their words, whether raised, whether a number's
  let mut runs: Vec<(String, bool, bool)> = Vec::new();
  let mut up = false;
  for (i, &ch) in chars.iter().enumerate() {
    if ch == '^' {
      up = true;
      continue;
    }
    if up && !(ch.is_ascii_digit() || (matches!(ch, '-' | '−') && i > 0 && chars[i - 1] == '^')) {
      up = false;
    }
    let number = num[i] || up;
    match runs.last_mut() {
      Some((t, u, m)) if *u == up && *m == number => t.push(ch),
      _ => runs.push((ch.to_string(), up, number)),
    }
  }
  let font_of = |up: bool, number: bool| {
    let size = font.size * if up { 0.64 } else { 1.0 };
    if number {
      egui::FontId::new(size * theme::NUM_SCALE, theme::numbers())
    } else {
      egui::FontId::new(size, font.family.clone())
    }
  };
  let set: Vec<_> = runs.iter().map(|(t, up, number)| (*up, egui::text::LayoutJob::simple_singleline(t.clone(), font_of(*up, *number), color))).collect();
  let width: f32 = set.iter().map(|(_, j)| line::width(p, j)).sum();
  let mut at = match anchor {
    Align::Min => x,
    Align::Center => x - width / 2.0,
    Align::Max => x - width,
  };
  let ppp = p.ctx().pixels_per_point();
  let mut bounds = Rect::NOTHING;
  for (up, job) in set {
    let base = line::on_pixel(if up { y - font.size * 0.288 } else { y }, ppp);
    let r = line::put(p, at, Align::Min, base, job);
    bounds = bounds.union(r);
    at = r.max.x;
  }
  bounds
}

/// A readout's parts: its number's slot, whether a state's swatch goes before it, its name, and
/// its small line.
struct Readout<'a> {
  value: Slot,
  swatch: bool,
  name: &'a str,
  /// what else, in a line under it
  small: Option<Slot>,
}

/// A part of a readout's small line: words of the chrome's, or a number of the renderer's.
enum ReadoutBit {
  Text(String),
  Num(Slot, usize),
}

/// The picture of a lamp: an icon of the set by its name, or a pictogram of the honeycomb's own by its key.
#[derive(Clone, Copy)]
enum LampPic<'a> {
  Icon(&'a str),
  Svg(&'a str, &'a str),
}

/// How a lamp is drawn: its pictogram in its colour, `k` times the drawing's size; and the middle of its cell in the honeycomb, with how many times the
/// drawing's that is.
struct LampLook<'a> {
  colour: Color32,
  pic: LampPic<'a>,
  k: f32,
  cell: (Pos2, f32),
}

/// One build.
struct Build<'a> {
  ctx: egui::Context,
  scene: &'a Scene,
  /// the keys as they are printed now: no key but a field's own (Enter, Esc, the arrows) is written in the chrome's code
  keys: &'a Printed,
  out: Out,
  icons: &'a mut Icons,
  /// the palette's field as the strip drew it: its list drops from it
  field: Option<Rect>,
  /// the panel being drawn has a plate, and its bar is on it ([`Build::plate`])
  plated: bool,
  /// the chrome's halo is made in this window, and shows through its plates
  halo: bool,
  /// a panel's own window, not the main one
  own: bool,
}

/// Under the cursor as the main window's drawing has it: the panel's width, and in it the state's box's; and the least
/// that box needs, 14 before its swatch of 13, 7 between, two digits of 24 and as much after them as to clear the edge.
/// The most digits there is room for of the frames a second under the dial's figure.
const FPS_DIGITS: usize = 6;
const PROBE_W: f32 = 219.0;
const STATE_W: f32 = 77.0;
const STATE_LEAST: f32 = 64.0;
/// How high a readout with a line under it is.
const TILE_HIGH: f32 = 78.0;

impl Build<'_> {
  fn area(&self, id: impl std::hash::Hash + std::fmt::Debug, at: Pos2, order: Order) -> egui::Area {
    egui::Area::new(Id::unique(id)).fixed_pos(at).order(order).constrain(false).interactable(true)
  }

  fn control(&mut self, r: &egui::Response, label: &str, command: Command) {
    let enabled = r.enabled();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    self.given(r, label, command);
  }

  fn icon(&mut self, name: &str) -> Option<Icon> {
    self.icons.get(&self.ctx, name)
  }

  /// [`Build::icon`] drawn `side` points a side.
  fn icon_at(&mut self, name: &str, side: f32) -> Option<Icon> {
    self.icons.get_at(&self.ctx, name, side)
  }

  // ---- the universe ---------------------------------------------------------------------

  fn universe(&mut self, _ui: &mut Ui) {
    let size = self.scene.size;
    let scene = self.scene;
    let inner = self.area("universe", Pos2::ZERO, Order::Background).show(&self.ctx.clone(), |ui| {
      let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
      ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, CellsCallback));
      // (in a visual's corner it is not the window's: `Build::corner`)
      if scene.layout.corner.is_some() {
        return ui.interact(rect, Id::unique("universe, behind"), Sense::hover());
      }
      let resp = Instrument::Cells.at(ui, rect, Id::unique("universe, its cells"), "The universe");
      self.nothing(ui);
      resp
    });
    if scene.layout.corner.is_none() {
      self.universe_input(&inner.inner);
    }
  }

  /// The universe in the corner of the visual that has the middle (`vis.middle`): its cells, worked
  /// by the pointer as the window's are; and at the right of its heading (the renderer's) a small
  /// button that puts both back.
  fn corner(&mut self, ui: &mut Ui, p: &PanelBox) {
    let s = self.scene;
    let Some(c) = s.layout.corner.filter(|c| c.id == p.id) else { return };
    let r = Instrument::Cells.at(ui, c.cells, Id::unique("corner"), "The universe");
    ui.painter().with_clip_rect(c.cells).add(egui_wgpu::Callback::new_paint_callback(c.cells, CornerCallback));
    self.universe_input(&r);
    let b = crate::compose::vis::corner_button(c.head);
    let label = format!("Put {} and the universe back", p.id.name());
    let resp = Ctl::new(&label, "focus").at(ui, self.icons, b.min);
    self.tells(&resp, &Tip::new(&label).key(self.keys.of("vis.middle")), None);
    self.given(&resp, &label, Command::Panel(PanelCmd::Back(p.id)));
  }

  /// The visual whose panel is what is under a point: no other panel, no menu, nothing else of the
  /// chrome over it; and not the universe in its corner.
  fn visual_at(&self, at: Pos2) -> Option<PanelId> {
    if self.scene.layout.corner.is_some_and(|c| c.cells.contains(at)) {
      return None;
    }
    let top = self.ctx.layer_id_at(at)?;
    let is = |p: &&PanelBox| matches!(p.id, PanelId::Vis(_)) && top == egui::LayerId::new(Order::Middle, panel_area(p.id));
    self.scene.layout.drawn().into_iter().find(is).map(|p| p.id)
  }

  /// The mark read of a visual, for a reader of the screen: a node in its panel that says it.
  fn read_node(&mut self, ui: &Ui, p: &PanelBox) {
    let Some(r) = self.scene.reading.as_ref().filter(|r| r.panel == p.id) else { return };
    let node = ui.interact(Rect::from_min_size(p.rect.min, vec2(1.0, 1.0)), Id::unique(("reading", p.id)), Sense::hover());
    node.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, &r.text));
    if r.picks && ui.rect_contains_pointer(p.rect) {
      ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
  }

  /// The tip of the mark read, over everything: the renderer's, whose words change with the data.
  fn tip_of_mark(&mut self, window: Rect) {
    if self.scene.reading.is_none() {
      return;
    }
    let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("mark tip")));
    painter.add(egui_wgpu::Callback::new_paint_callback(window, crate::compose::gpu::ReadsCallback { probe: false }));
  }

  /// Whether the universe itself is what is under a point: no panel, no strip, and nothing else of
  /// the chrome. (In the corner of the visual that has the middle, that visual's own layer is what
  /// is there.)
  fn on_cells(&self, at: Pos2) -> bool {
    let top = self.ctx.layer_id_at(at);
    match self.scene.layout.corner {
      Some(c) => c.cells.contains(at) && top == Some(egui::LayerId::new(Order::Middle, panel_area(c.id))),
      None => at.y >= STRIP && top == Some(egui::LayerId::new(Order::Background, Id::unique("universe"))),
    }
  }

  /// What the pointer does over the universe, `r` where it is drawn: a click is the cell cursor's
  /// place, a drag moves the view, the wheel zooms, the right button opens the palette. With something in
  /// hand the primary button is its ([`Build::hand_input`]).
  fn universe_input(&mut self, r: &egui::Response) {
    if self.scene.pointer_off {
      return;
    }
    let hand = self.scene.readout.hand.is_some();
    if r.clicked() && !hand {
      if let Some(p) = r.interact_pointer_pos() {
        self.out.intents.push(Command::Pointer(PointerCmd::Click(p)));
      }
    }
    if r.secondary_clicked() {
      if let Some(p) = r.interact_pointer_pos() {
        self.out.intents.push(Command::Pointer(PointerCmd::Right(p)));
      }
    }
    if r.dragged() && !(hand && r.dragged_by(egui::PointerButton::Primary)) {
      let d = r.drag_delta();
      if d != Vec2::ZERO {
        self.out.intents.push(Command::Pointer(PointerCmd::Drag(d)));
      }
    }
    // (the button let go of is told last: what is told before it of a press that set something down is of that press)
    self.hand_input(r, hand);
    if r.hovered() {
      if hand {
        r.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
      }
      let (notches, at) = self.ctx.input(|i| {
        let n: f32 = i
          .events
          .iter()
          .filter_map(
            |e| if let egui::Event::MouseWheel { delta, unit, .. } = e { Some(if *unit == egui::MouseWheelUnit::Point { delta.y / 40.0 } else { delta.y }) } else { None },
          )
          .sum();
        (n, i.pointer.hover_pos())
      });
      if notches.abs() >= 0.5 {
        if let Some(at) = at {
          let fine = self.ctx.input(|i| i.modifiers.ctrl);
          self.out.intents.push(Command::Pointer(if fine { PointerCmd::Nudge(notches, at) } else { PointerCmd::Wheel(notches, at) }));
        }
      }
    }
  }

  /// The primary button for what is in hand: where it went down over the universe, each place the pointer came to with it down, in their order
  /// (a pencil draws through all of them); and that it came up again, whatever is in hand by then.
  fn hand_input(&mut self, r: &egui::Response, hand: bool) {
    let ours = r.is_pointer_button_down_on() || r.clicked() || r.drag_stopped();
    let told: Vec<PointerCmd> = self.ctx.input(|i| {
      i.events
        .iter()
        .filter_map(|e| match *e {
          egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if ours && hand => Some(PointerCmd::Press(pos)),
          egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: false, .. } => Some(PointerCmd::Release),
          egui::Event::PointerMoved(pos) if ours && hand => Some(PointerCmd::Held(pos)),
          _ => None,
        })
        .collect()
    });
    self.out.intents.extend(told.into_iter().map(Command::Pointer));
  }

  // ---- panels -----------------------------------------------------------------------------

  fn panel(&mut self, p: &PanelBox) {
    let s = self.scene;
    let rect = p.rect;
    let ctx = self.ctx.clone();
    let name = p.id.name();
    egui::Area::new(panel_area(p.id)).fixed_pos(rect.min).order(Order::Middle).constrain(false).interactable(true).show(&ctx, |ui| super::gpu::apart(ui, p.id.is_window(), |ui| {
      ui.set_min_size(rect.size());
      ui.set_max_size(rect.size());
      let painter = ui.painter().clone();
      if p.id.is_window() && p.shown != Shown::Max {
        // (`drop-shadow(0 18px 40px #000)`: it stands over the board, not in it)
        painter.add(egui::epaint::Shadow { offset: [0, 18], blur: 80, spread: 0, color: Color32::BLACK }.as_shape(rect, 0.0));
      }
      if s.moving == Some(p.id) {
        painter.rect_stroke(rect.expand(2.0), 0.0, Stroke::new(1.0, Ink::hot()), StrokeKind::Outside);
      }
      // the panel, for a reader of the screen: its name over its whole rectangle
      let whole = ui.interact(rect, Id::unique(("panel-node", p.id)), Sense::hover());
      whole.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Pane, true, name));
      // moved by its head, or anywhere where it has none; a maximized panel is the window, and
      // is not moved
      let above = p.vis_above();
      let head = if above > 0.0 {
        Rect::from_min_max(pos2(rect.min.x, rect.min.y - above), pos2(rect.max.x, rect.min.y))
      } else if p.id.has_head() {
        Rect::from_min_size(rect.min, vec2(rect.width(), HEAD))
      } else {
        rect
      };
      let held = if p.shown == Shown::Max { Instrument::FixedHead } else { Instrument::Head };
      let grip = held.at(ui, head, Id::unique(("grip", p.id)), &format!("Move {name}"));
      self.drag_intents(&grip, p.id, Edges::MOVE);
      // (drawn under its head alone, a visual's body takes a click of its own)
      let body = (above > 0.0).then(|| Instrument::Marks.at(ui, rect, Id::unique(("marks", p.id)), ""));
      for r in std::iter::once(&grip).chain(&body).filter(|r| r.clicked()) {
        self.out.intents.push(Command::Panel(PanelCmd::Focus(p.id)));
        if let (PanelId::Vis(_), Some(at)) = (p.id, r.interact_pointer_pos()) {
          self.out.intents.push(Command::Panel(PanelCmd::Pick(p.id, at)));
        }
      }
      self.read_node(ui, p);
      self.plated = false;
      self.content(ui, p);
      if self.has_focus(p.id) && !self.plated {
        self.bar_beside(ui, rect);
      }
      controls::draw::stand_on(ui, self.ground(p.id));
      self.corner(ui, p);
      // over the content: the edges it is sized by (while it is open), then its buttons
      if p.shown == Shown::Open {
        self.edges(ui, p);
      }
      if s.buttons.contains(&p.id) {
        self.buttons(ui, p);
      }
      self.still(ui, p);
      self.padlock(ui, p);
      self.printed(ui, p);
    }));
    // pressed anywhere where it is in front, a panel comes in front for good (egui raises its
    // layer for the pass; the board keeps it so)
    let layer = egui::LayerId::new(Order::Middle, panel_area(p.id));
    let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.press_origin()).flatten());
    if pressed.is_some_and(|at| rect.contains(at) && ctx.layer_id_at(at) == Some(layer)) && !s.layout.is_front(p.id) {
      self.out.intents.push(Command::Panel(PanelCmd::Raise(p.id)));
    }
  }

  /// The colour a float plate of this window comes to.
  fn under(&self) -> Color32 {
    plate_under(self.halo)
  }

  /// The colour what is drawn of a panel after its content stands on: its plate's, or where it has none the universe's.
  fn ground(&self, id: PanelId) -> Color32 {
    if self.plated {
      plate_under(self.halo && !id.is_window())
    } else {
      Ink::bg()
    }
  }

  /// Whether a panel wears the focus mark ([`crate::app::App::focus_mark`]).
  fn has_focus(&self, id: PanelId) -> bool {
    self.scene.focus_mark == Some(Focus::Panel(id))
  }

  /// A panel's float plate, cut at two corners, with its bar: `bar`, or while the panel has the focus
  /// the warm one at its left, as the drawing's instrument in use has it (`.k-bar-l.k-bar-hot`). One
  /// plate has a warm bar at a time: `bar` is a warm one's own only while no panel has the focus. A window
  /// without a bar (the Rules window) shows its focus as the palette does, by the caret in its field; as its
  /// head alone it has none, and wears the bar.
  fn plate(&mut self, ui: &mut Ui, id: PanelId, r: Rect, bar: Bar) {
    let bar = match (self.scene.focus_mark, bar) {
      (_, Bar::None) if r.height() > HEAD => Bar::None,
      (Some(Focus::Panel(p)), _) if p == id => Bar::LeftHot,
      (Some(Focus::Panel(_)), Bar::LeftHot) => Bar::Left,
      _ => bar,
    };
    if id.is_window() {
      crate::compose::kit::window_plate(ui.painter(), r, bar);
    } else {
      crate::compose::kit::plate(ui.painter(), r, true, true, bar);
    }
    if bar == Bar::LeftHot {
      // (its upper end is the corner's slope, which stands unlit)
      let lit = Rect::from_min_max(pos2(r.min.x, r.min.y + crate::compose::kit::CUT), pos2(r.min.x + crate::compose::kit::BAR, r.max.y));
      self.slot_at(ui, lit, Slot::Bar, FaceId::Cap, Ink::hot(), Align::Min);
    }
    self.plated = true;
    controls::draw::stand_on(ui, self.ground(id));
  }

  /// The warm bar of a panel on no plate, while it has the focus: as tall as the panel, four from its
  /// left edge; of one at the window's left edge, inside it.
  fn bar_beside(&mut self, ui: &Ui, r: Rect) {
    let w = crate::compose::kit::BAR;
    let x = if r.min.x >= 2.0 * w { r.min.x - 2.0 * w } else { r.min.x };
    let bar = Rect::from_min_max(pos2(x, r.min.y), pos2(x + w, r.max.y));
    ui.painter().rect_filled(bar, 0.0, Ink::hot());
    self.slot_at(ui, bar, Slot::Bar, FaceId::Cap, Ink::hot(), Align::Min);
  }

  /// Where something waited for will stand in `r`: what is done, and how long that takes, under a spinner.
  fn waits(&mut self, ui: &Ui, r: Rect, of: Await, what: &str, way: &str) {
    if let Some(at) = controls::working(ui, r, what, way) {
      self.slot_at(ui, at, Slot::Awaits(of), FaceId::Cap, Ink::hot(), Align::Min);
    }
  }

  /// The same in a line of words from `x` on, its middle at `mid`.
  fn waits_in_line(&mut self, ui: &Ui, (x, mid): (f32, f32), room: f32, of: Await, words: &str) {
    let at = controls::doing(ui, x, mid, words, room);
    self.slot_at(ui, at, Slot::Awaits(of), FaceId::Cap, Ink::hot(), Align::Min);
  }

  /// What a panel shows: each draws its own plate and head, as the main window's drawing has
  /// them, and the readout has neither.
  fn content(&mut self, ui: &mut Ui, p: &PanelBox) {
    let area = p.rect;
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(ELayout::top_down(Align::Min)));
    // (a visual drawn on no plate draws its head over its top edge and its key under its foot)
    let above = p.vis_above();
    let clip = if above > 0.0 { Rect::from_min_max(pos2(area.min.x, area.min.y - above), pos2(area.max.x, area.max.y + crate::vis::BELOW)) } else { area };
    cui.set_clip_rect(clip);
    controls::draw::stand_on(&mut cui, Ink::bg());
    match p.id {
      PanelId::Readout => self.readout(&mut cui, p.rect, p.step),
      PanelId::Dial => self.dial(&mut cui, p.rect, p.step),
      PanelId::Drawer => self.drawer(&mut cui, p.rect, p.step),
      PanelId::Frames => self.frames_panel(&mut cui, p.rect, p.step),
      PanelId::Engines => self.engines_panel(&mut cui, p.rect, p.step),
      PanelId::Probe => self.probe_panel(&mut cui, p.rect, p.step),
      PanelId::Console => self.console(&mut cui, p.rect, p.step),
      PanelId::Log => self.log_panel(&mut cui, p.rect, p.step),
      PanelId::Rules => self.rules_panel(&mut cui, p.rect, p.step),
      PanelId::Settings => self.settings_panel(&mut cui, p.rect, p.step),
      PanelId::Boards => self.boards_panel(&mut cui, p.rect, p.step),
      PanelId::Vis(v) => self.vis_panel(&mut cui, p.rect, p.vis_step(), v),
    }
  }

  /// A line of words and numbers on one baseline, on a line box of `font`, `high` high, its top left at
  /// `at`: the words the chrome's in `color`, the numbers the renderer's in the caption's face.
  fn on_baseline(&mut self, ui: &Ui, at: Pos2, high: f32, parts: &[ReadoutBit], font: &egui::FontId, color: Color32) {
    let p = ui.painter();
    let base = line::base(font, at.y, high, ui.ctx().pixels_per_point());
    let face = self.out.faces[FaceId::Cap as usize].clone();
    let mut x = at.x;
    for b in parts {
      match b {
        ReadoutBit::Text(t) => x = line::put(p, x, Align::Min, base, theme::job(t, font.clone(), color)).max.x,
        ReadoutBit::Num(slot, chars) => {
          let w = face.digits(*chars);
          let r = Rect::from_min_size(pos2(x, base - face.baseline), vec2(w, face.height));
          // its last digit in place as it grows and shrinks, against the words after it
          self.slot_at(ui, r, *slot, FaceId::Cap, color, Align::Max);
          x += w;
        }
      }
    }
  }

  /// A slot at a rectangle of its own.
  fn slot_at(&mut self, ui: &Ui, rect: Rect, slot: Slot, face: FaceId, color: Color32, align: Align) {
    self.slot_nums(ui, rect, slot, face, None, color, align);
  }

  /// [`Build::slot_at`] with the numbers among its words in `nums`.
  #[allow(clippy::too_many_arguments)]
  fn slot_nums(&mut self, ui: &Ui, rect: Rect, slot: Slot, face: FaceId, nums: Option<FaceId>, color: Color32, align: Align) {
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot }));
    self.out.slots.push(SlotPlace { slot, rect, face, color, align, nums, on: ui.visuals().panel_fill, lead: None, unit: None });
  }

  /// A slot in `face` on a CSS line box `line` high from `top`, from `x0` to `x1`: its baseline
  /// where CSS sets the line's.
  #[allow(clippy::too_many_arguments)]
  fn slot_on_line(&mut self, ui: &Ui, slot: Slot, face: FaceId, nums: Option<FaceId>, (x0, x1): (f32, f32), top: f32, line: f32, color: Color32, align: Align) -> Rect {
    let f = &self.out.faces[face as usize];
    let ppp = ui.ctx().pixels_per_point();
    let base = line::on_pixel(top + Metrics { ascent: f.ascent, height: f.font_height }.baseline(line, ppp), ppp);
    let rect = Rect::from_min_size(pos2(x0, base - f.baseline), vec2((x1 - x0).max(1.0), f.height));
    self.slot_nums(ui, rect, slot, face, nums, color, align);
    rect
  }

  /// A large head (`.k-head`: a line of 30 points, its icon of 24 and its name centred on it, ten
  /// apart): the icon in the second holo blue, the name in the glow's colour.
  fn kit_head(&mut self, ui: &mut Ui, icon: &str, name: &str) {
    let font = theme::kit_font("--k-t-head");
    let line = font.size;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), line), Sense::hover());
    let mid = row.center().y;
    if let Some(t) = self.icon_at(icon, 24.0) {
      t.image(24.0).tint(Ink::holo2()).paint_at(ui, Rect::from_center_size(pos2(row.min.x + 12.0, mid), vec2(24.0, 24.0)));
    }
    set_line(ui.painter(), row.min.x + 34.0, Align::Min, (mid, line), theme::job(name, font.clone(), Ink::glow()));
  }

  /// A tag head (`.k-tag.th`): its small icon and its name in capitals, eight apart, on a row of
  /// 16 points, centred on it as CSS centres a line.
  fn tag_head(&mut self, ui: &mut Ui, icon: &str, name: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    if let Some(t) = self.icon(icon) {
      t.image(16.0).tint(Ink::ink3()).paint_at(ui, Rect::from_min_size(row.min, vec2(16.0, 16.0)));
    }
    let cap = egui::FontId::new(theme::size("--k-t-cap"), theme::semibold());
    set_line(ui.painter(), row.min.x + 24.0, Align::Min, (row.center().y, cap.size * 1.2), theme::tag_job(name));
  }

  /// The inside of a plate (`.k-panel`: 14 16 14 20).
  fn inside(r: Rect) -> Rect {
    crate::layout::inside(r)
  }

  /// Every frame's time (`probe.frames`), as the main window's drawing has it: on a float plate cut
  /// at two corners with its bar, the head, "99 % within … ms · worst … ms", and a bar a frame on
  /// the frame's interval and twice it; at its smallest the line alone; maximized, the median, the
  /// late frames and their causes as well.
  fn frames_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    self.plate(ui, PanelId::Frames, rect, Bar::Right);
    let inner = Self::inside(rect);
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(ELayout::top_down(Align::Min)));
    cui.spacing_mut().item_spacing.y = 0.0;
    self.kit_head(&mut cui, "activity", "Frames");
    cui.add_space(8.0);
    let (row, _) = cui.allocate_exact_size(vec2(cui.available_width(), theme::kit_cap().size * 1.2), Sense::hover());
    self.on_baseline(
      &cui,
      row.min,
      row.height(),
      &[
        ReadoutBit::Text("99 % within ".into()),
        ReadoutBit::Num(Slot::FrameStat(6), 4),
        ReadoutBit::Text(" ms · worst ".into()),
        ReadoutBit::Num(Slot::FrameStat(7), 4),
        ReadoutBit::Text(" ms".into()),
      ],
      &theme::kit_cap(),
      Ink::ink2(),
    );
    // (the chart wherever the height holds it, the first step too)
    if cui.available_height() < 8.0 + 48.0 {
      return;
    }
    cui.add_space(8.0);
    let more = if step >= 2 { self.frame_facts_high(cui.painter(), inner.width()) + 14.0 } else { 0.0 };
    let h = (cui.available_height() - more).max(60.0);
    let (chart, _) = cui.allocate_exact_size(vec2(cui.available_width(), h), Sense::hover());
    self.frame_chart(&cui, chart);
    if step >= 2 {
      self.frame_facts(&mut cui, Rect::from_min_max(pos2(inner.min.x, chart.max.y + 14.0), inner.max));
    }
  }

  /// The frames' chart (`.k-stage`): the frame's interval and twice it as dashed lines with their
  /// ms at the left, a bar a frame to the right of them, drawn by the renderer (`Slot::Strip`).
  fn frame_chart(&mut self, ui: &Ui, chart: Rect) {
    let pen = Pen::of(ui);
    let interval = self.scene.frame_ms;
    let (x0, y1) = (chart.min.x + 34.0, chart.max.y - 4.0);
    let per_ms = (chart.height() - 14.0) / (2.0 * interval);
    for k in [1.0f32, 2.0] {
      pen.dashes(x0, chart.max.x, (y1 - k * interval * per_ms).round(), (2.0, 4.0), pen.mix(Ink::chrome(), 0.28));
      let ms = k * interval;
      let label = if (ms - ms.round()).abs() < 0.05 { format!("{ms:.0} ms") } else { format!("{ms:.1} ms") };
      svg_text(&pen.p, x0 - 6.0, y1 - ms * per_ms + 3.5, &label, theme::kit_cap(), Ink::ink3(), Align::Max);
    }
    // the bars stand on the base line, as tall as twice the interval at the upper line
    let bars = Rect::from_min_max(pos2(x0, y1 - 2.0 * interval * per_ms), pos2(chart.max.x, y1));
    self.slot_at(ui, bars, Slot::Strip, FaceId::Cap, Ink::holo2(), Align::Min);
  }

  /// The engines at the Engines panel's smallest (`viseng.holder`), as the main window's drawing
  /// has them: on no plate, a tag head, and a row a family of engines (`.k-row.k-eng`: 28 high, two
  /// apart, eight under the head): a bar of three in its colour four in from the row's top and
  /// bottom, its name in the numbers' face at the label's size in its colour fourteen in, and what
  /// it did twelve after it in the body's face in the second ink, cut short with an ellipsis.
  fn engine_rows(&mut self, ui: &mut Ui, rect: Rect) {
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut cui, "cpu", "Engines");
    let p = cui.painter().clone();
    let name_font = egui::FontId::new(theme::size("--k-t-label"), theme::numbers());
    let body = theme::kit_font("--k-t-body");
    let mut y = rect.min.y + 26.0;
    for r in &self.scene.engine_rows {
      if y + 28.0 > rect.max.y + 0.5 {
        break;
      }
      let c = Ink::eng(r.family.colour());
      p.rect_filled(Rect::from_min_size(pos2(rect.min.x, y + 4.0), vec2(3.0, 20.0)), 0.0, c);
      let mid = y + 14.0;
      let name = egui::text::LayoutJob::simple_singleline(r.family.name().to_string(), name_font.clone(), c);
      let wx = set_line(&p, rect.min.x + 14.0, Align::Min, (mid, name_font.size), name).max.x + 12.0;
      let mut words = theme::job(&r.words, body.clone(), Ink::ink2());
      // (the panel stands on whole pixels, its width cut to them: words that reach less than one into
      // its padding are whole, as the drawing has them)
      let cut = line::cut(&p, &mut words, rect.max.x - 14.0 - wx + 1.0).is_some();
      set_line(&p, wx, Align::Min, (mid, body.size * 1.2), words);
      let row = Rect::from_min_size(pos2(rect.min.x, y), vec2(rect.width(), 28.0));
      let resp = controls::said(&cui, row, &format!("{}: {}", r.family.name(), r.words));
      if cut {
        self.tells(&resp, &Tip::new(r.family.name()).body(Some(&r.words)), None);
      }
      y += 30.0;
    }
  }

  /// A readout (`.k-readout.k-small`) at the top left of `at`, `w` wide: its box with its corner
  /// marks, its number in the readouts' face (`Slot`), its name in the warm colour with " =", and
  /// what else under it. Its height.
  fn readout_at(&mut self, ui: &Ui, at: Pos2, w: f32, r: Readout<'_>) -> f32 {
    let Readout { value, swatch, name, small } = r;
    // the lines as CSS sets them: the number's 24 (line-height 1), the name's 1.1 of 12, the small
    // line's 1.3 of 10, two apart. The state's swatch stands on its number's baseline by its foot,
    // which puts that line half a pixel lower; a box beside the state's is as tall as it
    let num = 24.0;
    let label = egui::FontId::new(theme::size("--k-t-body"), theme::semibold());
    let lh = label.size * 1.1;
    let sh = theme::size("--k-t-cap") * 1.3;
    let beside = if small.is_none() { 0.5 } else { 0.0 };
    let h = 12.0 + num + beside + 2.0 + lh + if small.is_none() { 0.0 } else { 2.0 + sh } + 12.0;
    let r = Rect::from_min_size(at, vec2(w, h));
    crate::compose::kit::readout_box(ui, r);
    let mut x = r.min.x + 14.0;
    let y = r.min.y + 12.0 + if swatch { 0.5 } else { 0.0 };
    if swatch {
      // the state's swatch, 13 points with a border of the third ink, drawn by the renderer
      let s = Rect::from_min_size(pos2(x, y + (num - 13.0) / 2.0), vec2(13.0, 13.0));
      self.slot_at(ui, s, Slot::Swatch, FaceId::Read, Ink::ink3(), Align::Min);
      x += 13.0 + 7.0;
    }
    // (the number may run into the box's padding, as the drawing's does: not past its edge)
    self.slot_on_line(ui, value, FaceId::Read, None, (x, r.max.x - 2.0), y, num, Ink::ink(), Align::Min);
    let y = y + num + 2.0;
    set_line(ui.painter(), r.min.x + 14.0, Align::Min, (y + lh / 2.0, lh), theme::job(&format!("{name} ="), label.clone(), Ink::hot()));
    if let Some(small) = small {
      self.slot_on_line(ui, small, FaceId::VisCap, Some(FaceId::VisCapNum), (r.min.x + 14.0, r.max.x - 4.0), y + lh + 2.0, sh, Ink::ink3(), Align::Min);
    }
    h
  }

  /// The console (`vis.lamps`), as the main window's drawing has it: no plate, the head, and the
  /// honeycomb, an island an area of the visuals, the overlays, and one the panels, outlined, its word in a tag, each
  /// lamp its pictogram in its family's colour, lit with a bar under it. At its largest, every overlay
  /// with what it costs a frame.
  fn console(&mut self, ui: &mut Ui, rect: Rect, _step: usize) {
    let c = self.scene.console.clone();
    let inner = Rect::from_min_max(pos2(rect.min.x + 6.0, rect.min.y + 10.0), pos2(rect.max.x - 6.0, rect.max.y - 10.0));
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(ELayout::top_down(Align::Min)));
    cui.spacing_mut().item_spacing.y = 0.0;
    self.kit_head(&mut cui, "layers", "Overlays");
    cui.add_space(12.0);
    let hive = crate::compose::kit::hive();
    let at = pos2(inner.min.x + 4.0, cui.cursor().min.y);
    // the honeycomb as wide as the panel, its hairlines a pixel still, as tall as the height lets
    // it; at the least size it is the drawing's, a unit a pixel. Its pictograms grow to ICON_MOST and no
    // further, and where a cell holds one under its pictogram, each overlay's lamp says what it
    // costs a frame there: red past the frame's budget
    let th = self.out.faces[FaceId::VisKeyNum as usize].height;
    let own: Vec<_> = c.lamps.iter().filter(|l| l.action.is_none()).cloned().collect();
    let own_h = if own.is_empty() { 0.0 } else { 6.0 + 20.0 * ICON_MOST + th };
    let room = vec2(inner.width() - 8.0, inner.max.y - at.y - own_h);
    let kw = (room.x / hive.w).max(1.0);
    let k = if room.y >= hive.h * kw { kw } else { (room.y / hive.h).min(kw).max(1.0) };
    let sc = k.min(ICON_MOST);
    // (the timing and the pictogram of the row under it a few pixels apart)
    let timed = 20.0 * k - 18.0 * sc - th >= 3.0;
    crate::compose::kit::hive_outline(&Pen::of(&cui), at, hive, k);
    for t in &hive.tags {
      // (centred in its cells as CSS centres a line: `.k-hive>.k-tag`, a grid's place-items)
      let r = Rect::from_min_size(pos2(at.x + t.x * k, at.y + t.y * k), vec2(t.w * k, 20.0 * k));
      let font = egui::FontId::new(theme::size("--k-t-cap") * k, theme::semibold());
      // (CSS centres the word with the letter-spacing after its last letter, on a line of 1.2 that the cell centres)
      set_line(cui.painter(), r.center().x - font.size * 0.06 / 2.0, Align::Center, (r.center().y, font.size * 1.2), theme::tag_job_at(&t.word, k));
    }
    for h in &hive.lamps {
      let cell = Rect::from_min_size(pos2(at.x + h.x * k, at.y + h.y * k), vec2(20.0, 20.0) * k);
      match c.lamps.iter().find(|l| h.of == crate::compose::kit::LampOf::Overlay && l.action == Some(h.key.as_str())) {
        Some(l) => {
          // (a lamp is its family's colour, as the drawing has it: the box and the changed cells
          // the results' glow, the nodes and the hits the recursion's pink)
          let f = crate::compose::kit::family_colour(&h.family);
          let l = crate::app::scene::LampScene { colour: [f.r(), f.g(), f.b()], ..l.clone() };
          self.timed_lamp(&cui, cell, 22.0 * k, &l, Some(&h.svg), (sc, k), timed.then_some(th))
        }
        None => {
          let Some(l) = c.opens.iter().find(|l| l.item == h.key) else { continue };
          self.open_lamp(&cui, cell.center(), h, l, (sc, k));
        }
      }
    }
    // overlays of one's own: a row of their own under the hive
    if !own.is_empty() {
      let below = at.y + hive.h * k + 6.0;
      let cap = theme::kit_cap();
      set_line(cui.painter(), at.x + 1.0, Align::Min, (below + 10.0, cap.size * 1.2), theme::tag_job("Own"));
      let step = if timed { 40.0 } else { 22.0 };
      for (i, l) in own.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(at.x + 45.0 + i as f32 * step, below), vec2(20.0 * sc, 20.0 * sc + if timed { th } else { 0.0 }));
        self.timed_lamp(&cui, cell, step, l, None, (sc, sc), timed.then_some(th));
      }
    }
  }

  /// An overlay's lamp in its cell, its pictogram `sc` times the drawing's and its cell `ck` times: with `th`, its cost a
  /// frame under it (`Slot::Cost`, `width` wide), the two in the cell's middle, red past the
  /// frame's budget.
  #[allow(clippy::too_many_arguments)]
  fn timed_lamp(&mut self, ui: &Ui, cell: Rect, width: f32, l: &crate::app::scene::LampScene, svg: Option<&str>, (sc, ck): (f32, f32), th: Option<f32>) {
    let side = 20.0 * sc;
    let top = cell.center().y - (side + th.unwrap_or(0.0)) / 2.0;
    let pic = svg.map_or(LampPic::Icon(l.icon), |svg| LampPic::Svg(l.action.unwrap_or("own"), svg));
    let look = LampLook { colour: Color32::from_rgb(l.colour[0], l.colour[1], l.colour[2]), pic, k: sc, cell: (cell.center(), ck) };
    self.lamp_at(ui, pos2(cell.center().x - side / 2.0, top), l, &look);
    if let Some(th) = th {
      let r = Rect::from_min_size(pos2(cell.center().x - width / 2.0, top + side), vec2(width, th));
      let ink = if l.disabled.is_some() {
        Ink::ink3()
      } else if l.over {
        Ink::warn()
      } else {
        Ink::ink2()
      };
      self.slot_at(ui, r, Slot::Cost(l.index), FaceId::VisKeyNum, ink, Align::Center);
    }
  }

  /// A lamp of an overlay at `at` (`.k-lamp`): its pictogram, inset by two, in its overlay's colour; a click turns the overlay on or off.
  fn lamp_at(&mut self, ui: &Ui, at: Pos2, l: &crate::app::scene::LampScene, look: &LampLook<'_>) {
    let rect = Rect::from_min_size(at, vec2(20.0, 20.0) * look.k);
    let id = Id::unique(("lamp", l.index));
    if let Some(why) = &l.disabled {
      return self.dead_lamp(ui, rect, id, look, &l.name, &Tip::new(l.name.as_str()).why(Some(why)));
    }
    let label = format!("{}{}", l.name, if l.on { ": on" } else { ": off" });
    let resp = self.lamp(ui, rect, id, look, l.on);
    self.tells(&resp, &Tip::new(&label).key(l.key.as_deref()), None);
    self.control(&resp, &label, Command::Overlay(l.ov));
  }

  /// A lamp that can be pressed: off, its pictogram at half its colour's saturation; on, all of its colour, lit, with a bar under it; and under the
  /// pointer a hairline round its cell, and all of its colour, on or off.
  fn lamp(&mut self, ui: &Ui, rect: Rect, id: Id, look: &LampLook<'_>, on: bool) -> egui::Response {
    let resp = Instrument::Lamp.at(ui, rect, id, "");
    let over = resp.hovered() || resp.is_pointer_button_down_on();
    let k = look.k;
    let side = (16.0 * k).round();
    let icon = Rect::from_center_size(rect.center(), vec2(side, side));
    if on {
      // (`.k-hive>.k-lamp.is-on::after`: 5 in from each side, 1 up from the bottom, 2 high)
      let bar = Rect::from_min_max(pos2(rect.min.x + 5.0 * k, rect.max.y - 3.0 * k), pos2(rect.max.x - 5.0 * k, rect.max.y - k));
      let mask = match look.pic {
        LampPic::Svg(key, svg) => self.icons.mask_svg(&self.ctx, key, svg, side),
        LampPic::Icon(name) => self.icons.mask(&self.ctx, name),
      };
      self.lit_lamp(ui, icon, Some(bar), look.colour, mask);
    } else {
      self.lamp_pic(ui, icon, look.pic, if over { look.colour } else { crate::compose::kit::off(look.colour) });
    }
    if over {
      // (its cell in the honeycomb, half a pixel inside it: `ui/tools/kit.py`, `__LAMP_CELL__`)
      let (c, ck) = look.cell;
      let v = [(0.0, -12.5), (9.5, -6.4), (9.5, 6.4), (0.0, 12.5), (-9.5, 6.4), (-9.5, -6.4)].map(|(x, y)| c + vec2(x, y) * ck);
      ui.painter().add(egui::Shape::closed_line(v.to_vec(), Stroke::new(1.0, Ink::glow())));
    }
    resp
  }

  /// A lamp of what this universe cannot show: grey, with nothing to press and no letter to type in the keys' mode; its tip says why.
  fn dead_lamp(&mut self, ui: &Ui, rect: Rect, id: Id, look: &LampLook<'_>, name: &str, tip: &Tip<'_>) {
    let side = (16.0 * look.k).round();
    self.lamp_pic(ui, Rect::from_center_size(rect.center(), vec2(side, side)), look.pic, crate::compose::kit::disabled(&Pen::of(ui), look.colour));
    let label = format!("{name}: disabled");
    let r = ui.interact(rect, id, Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, &label));
    self.tells(&r, tip, None);
  }

  fn lamp_pic(&mut self, ui: &Ui, r: Rect, pic: LampPic<'_>, col: Color32) {
    let side = r.width();
    let tex = match pic {
      LampPic::Svg(key, svg) => self.icons.get_svg(&self.ctx, key, svg, side),
      LampPic::Icon(name) => self.icon(name),
    };
    if let Some(t) = tex {
      t.image(side).tint(col).paint_at(ui, r);
    }
  }

  /// A lamp that is on: its pictogram and its bar drawn by the renderer in the lamp's light, its
  /// family's colour at the top of the display's range on a display in HDR
  /// ([`crate::compose::gpu::lamp_light`]).
  fn lit_lamp(&mut self, ui: &Ui, icon: Rect, bar: Option<Rect>, base: Color32, mask: Option<std::sync::Arc<crate::compose::icons::Mask>>) {
    let Some(mask) = mask else { return };
    let clip = bar.map_or(icon, |b| icon.union(b)).expand(1.0);
    let i = self.out.lamps.len();
    self.out.lamps.push(crate::compose::gpu::LitLamp { icon, bar, colour: base, mask, alpha: ui.painter().opacity() });
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(clip, crate::compose::gpu::LampCallback { i }));
  }

  /// The lamp of a visual or of a panel about `at`, its pictogram `sc` times the drawing's in a cell `ck` times it: in its family's colour, lit while the
  /// thing is open; a click opens it where it was, or closes it.
  fn open_lamp(&mut self, ui: &Ui, at: Pos2, h: &crate::compose::kit::HiveLamp, l: &crate::app::scene::OpenLampScene, (sc, ck): (f32, f32)) {
    use crate::app::scene::LampDoes;
    let rect = Rect::from_center_size(at, vec2(20.0, 20.0) * sc);
    let look = &LampLook { colour: crate::compose::kit::family_colour(&h.family), pic: LampPic::Svg(&h.key, &h.svg), k: sc, cell: (at, ck) };
    let id = Id::unique(("vis-lamp", &h.key));
    // (an overlay's lamp can have the name of a visual's, and a panel's: the events' have both)
    let name = match l.does {
      Some(LampDoes::Opens(PanelId::Vis(v))) => format!("{} visual", v.name()),
      Some(LampDoes::Opens(id)) => format!("{} panel", id.name()),
      _ => h.title.clone(),
    };
    if let Some(why) = &l.disabled {
      return self.dead_lamp(ui, rect, id, look, &name, &Tip::new(&name).why(Some(why)).body(Some(&h.title)));
    }
    let cmd = match l.does {
      Some(LampDoes::Opens(id)) => Command::Panel(PanelCmd::Toggle(id)),
      Some(LampDoes::Act(a)) => Command::act(a),
      None => return,
    };
    let label = format!("{name}{}", if l.on { ": on" } else { ": off" });
    let resp = self.lamp(ui, rect, id, look, l.on);
    self.tells(&resp, &Tip::new(&label).key(l.key.as_deref()).body(Some(&h.title)), None);
    self.control(&resp, &label, cmd);
  }

  /// A visual's panel (phase 4), as its drawings have it: on a float plate cut at two corners
  /// with its bar, its head (at its smallest a tag with a lamp of 16, else the kit's head with a
  /// lamp of 24), and the rest drawn by the renderer (`compose::vis`): its body, its foot.
  fn vis_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize, v: crate::vis::VisId) {
    // drawn on no plate (Selection, as the main window's drawing has it): its head a caption over
    // its top edge, its icon of 16 in the caption's ink at the miniature's left (the renderer
    // writes its words)
    if let (crate::vis::DRAWN, Some(dr)) = (step, v.drawn()) {
      if !dr.plate {
        let left = self.scene.sel_lead.map_or_else(|| crate::compose::vis::sel::drawn_target(rect, 64, 64, self.scene.scale).min.x, |l| l.picture.min.x);
        if let Some(t) = self.icon_at(dr.icon, 16.0) {
          let at = pos2(left, rect.min.y - crate::vis::HEAD_ABOVE + 1.0);
          t.image(16.0).tint(Ink::ink2()).paint_at(ui, Rect::from_min_size(at, vec2(16.0, 16.0)));
        }
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, crate::compose::gpu::VisCallback { vis: v }));
        return self.empty_visual(ui, v, rect, step);
      }
    }
    // (the circuit's plate has the bar of the instrument in use, while it computes the word under the cursor)
    let circuit = step == crate::vis::DRAWN && v == crate::vis::VisId::Network;
    let bar = match (circuit, self.scene.empties.iter().any(|e| e.0 == v)) {
      (true, false) => Bar::LeftHot,
      (true, true) => Bar::Left,
      _ => Bar::Right,
    };
    self.plate(ui, PanelId::Vis(v), rect, bar);
    let pad = crate::compose::vis::padding(step);
    let at = if circuit { rect.min + crate::compose::vis::rule::CIRCUIT_HEAD } else { pos2(rect.min.x + pad[3], rect.min.y + pad[0]) };
    let info = v.info();
    let base = crate::compose::kit::family_colour(info.family);
    let hive = crate::compose::kit::hive();
    let svg = hive.lamps.iter().find(|h| h.key == info.item).map(|h| h.svg.clone());
    let (side, line) = if step == 0 { (16.0, 16.0) } else { (24.0, 30.0) };
    let mid = at.y + line / 2.0;
    // drawn as the main window's drawing has it: the kit's head, its icon in the second holo blue
    if let (crate::vis::DRAWN, Some(dr)) = (step, v.drawn()) {
      if let Some(t) = self.icon_at(dr.icon, 24.0) {
        t.image(24.0).tint(Ink::holo2()).paint_at(ui, Rect::from_center_size(pos2(at.x + 12.0, mid), vec2(24.0, 24.0)));
      }
      let font = theme::kit_font("--k-t-head");
      set_line(ui.painter(), at.x + 34.0, Align::Min, (mid, line), theme::job(dr.name, font.clone(), Ink::glow()));
      ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, crate::compose::gpu::VisCallback { vis: v }));
      return self.empty_visual(ui, v, rect, step);
    }
    // (its lamp, on while its panel is open: lit by the renderer; out where the visual has nothing to show)
    if let Some(svg) = svg.as_deref() {
      let r = Rect::from_min_size(pos2(at.x, mid - side / 2.0), vec2(side, side));
      if self.scene.empties.iter().any(|e| e.0 == v) {
        if let Some(t) = self.icons.get_svg(&self.ctx, info.item, svg, side - 4.0) {
          t.image(side - 4.0).tint(crate::compose::kit::off(base)).paint_at(ui, r.shrink(2.0));
        }
      } else {
        let mask = self.icons.mask_svg(&self.ctx, info.item, svg, side - 4.0);
        self.lit_lamp(ui, r.shrink(2.0), Some(Rect::from_min_max(pos2(r.min.x, r.max.y - 2.0), r.max)), base, mask);
      }
    }
    if step == 0 {
      let cap = theme::kit_cap();
      set_line(ui.painter(), at.x + side + 8.0, Align::Min, (mid, cap.size * 1.2), theme::tag_job(info.name));
    } else {
      let font = theme::kit_font("--k-t-head");
      set_line(ui.painter(), at.x + side + 10.0, Align::Min, (mid, line), theme::job(info.name, font.clone(), Ink::glow()));
    }
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, crate::compose::gpu::VisCallback { vis: v }));
    self.empty_visual(ui, v, rect, step);
  }

  /// Why a visual shows nothing, over its unlit instrument, where it has nothing to show (`vis.nodata`).
  fn empty_visual(&mut self, ui: &mut Ui, v: crate::vis::VisId, rect: Rect, step: usize) {
    let scene = self.scene;
    if let Some((_, e)) = scene.empties.iter().find(|e| e.0 == v) {
      self.no_data(ui, v, rect, step, e);
    }
  }

  fn drag_intents(&mut self, r: &egui::Response, id: PanelId, edges: Edges) {
    if self.scene.pointer_off {
      return;
    }
    if r.drag_started() {
      // taken where the button went down, then at once where the pointer is: egui starts a drag
      // only when the pointer has moved a few points, and the panel follows from the press
      let origin = self.ctx.input(|i| i.pointer.press_origin());
      if let (Some(from), Some(p)) = (origin.or(r.interact_pointer_pos()), r.interact_pointer_pos()) {
        let snapping = if self.ctx.input(|i| i.modifiers.ctrl) { Snapping::Off } else { Snapping::On };
        self.out.intents.push(Command::Panel(PanelCmd::Begin(id, edges, from)));
        self.out.intents.push(Command::Panel(PanelCmd::To(p, snapping)));
      }
    } else if r.dragged() {
      if let Some(p) = r.interact_pointer_pos() {
        let snapping = if self.ctx.input(|i| i.modifiers.ctrl) { Snapping::Off } else { Snapping::On };
        self.out.intents.push(Command::Panel(PanelCmd::To(p, snapping)));
      }
    }
    if r.drag_stopped() {
      self.out.intents.push(Command::Panel(PanelCmd::End));
    }
  }

  /// The edges and corners a panel is sized by, the corners over the edges: each a band across
  /// the line drawn (`layout::grab_zones`), and the edges it takes lit while the pointer is on it
  /// or holds it. The cursor says how it sizes the panel the whole time the pointer holds it,
  /// whether or not the pointer is still on the band.
  fn edges(&mut self, ui: &mut Ui, p: &PanelBox) {
    let size = self.scene.size;
    let under = Rect::from_min_max(pos2(0.0, crate::layout::STRIP), pos2(size.x, size.y));
    let name = p.id.name();
    let mut lit = None;
    for (e, words) in Edges::ALL {
      let cursor = match (e.left || e.right, e.top || e.bottom) {
        (true, false) => egui::CursorIcon::ResizeHorizontal,
        (false, _) => egui::CursorIcon::ResizeVertical,
        _ if e == Edges::UPPER_LEFT || e == Edges::LOWER_RIGHT => egui::CursorIcon::ResizeNwSe,
        _ => egui::CursorIcon::ResizeNeSw,
      };
      for (i, zone) in crate::layout::grab_zones(p.rect, e, under).into_iter().enumerate() {
        // (named once, however many bands it has)
        let label = if i == 0 { format!("Size {name} by its {words}") } else { String::new() };
        let resp = Instrument::Edge.at(ui, zone, Id::unique(("edge", p.id, words, i)), &label).on_hover_cursor(cursor);
        if resp.dragged() {
          ui.ctx().set_cursor_icon(cursor);
        }
        if resp.hovered() || resp.dragged() {
          lit = Some(e);
        }
        self.drag_intents(&resp, p.id, e);
      }
    }
    if let Some(e) = lit {
      self.out.lit_edges = Some((p.id, e));
      let r = p.rect;
      let painter = ui.painter();
      let lines = [
        (e.left, [r.left_top(), r.left_bottom()]),
        (e.right, [r.right_top(), r.right_bottom()]),
        (e.top, [r.left_top(), r.right_top()]),
        (e.bottom, [r.left_bottom(), r.right_bottom()]),
      ];
      for (on, line) in lines {
        if on {
          painter.line_segment(line, Stroke::new(2.0, Ink::accent()));
        }
      }
    }
  }

  /// The five small buttons (`.k-ctl`: squares of 18 points two apart, an icon of 12 in the third
  /// ink on the chrome's tenth), the gear first: at the right of the head, within the plate's
  /// padding, or in the readout's lower right corner, where it has no head. They take no room of
  /// their own, and lie inside the panel, clear of the bands that size it.
  fn buttons(&mut self, ui: &mut Ui, p: &PanelBox) {
    use crate::layout::{CTL, CTL_GAP};
    let names: [(&str, &str, &'static str, &str); 5] = [
      ("settings", "The panel's settings", "settings", "panel.settings"),
      ("external-link", "Undock the panel into a window of its own, or dock it", "undock", "panel.undock"),
      ("minus", "Minimize the panel to its head, or open it", "min", "panel.min"),
      ("square", "Maximize the panel, or put it back", "max", "panel.max"),
      ("x", "Close the panel", "close", "panel.close"),
    ];
    // (a window opened for a while has no settings)
    let names = &names[p.id.is_window() as usize..];
    let row = Self::buttons_row(p, names.len(), self.plated);
    for (i, &(icon, label, which, action)) in names.iter().enumerate() {
      let id = p.id;
      let label = format!("{label} ({})", id.name());
      let resp = Ctl::new(&label, icon).at(ui, self.icons, pos2(row.min.x + i as f32 * (CTL + CTL_GAP), row.min.y));
      self.tells(&resp, &Tip::new(&label).key(self.keys.of(action)), None);
      self.given(&resp, &label, Command::Panel(PanelCmd::Button(id, which)));
    }
  }

  /// The padlock of a panel that follows the cursor or the selection (`.k-lock`, `vis.lock`),
  /// eight before its five buttons (in a window of its own, which has none, where they would
  /// end), and like them: open, there while the pointer is over the panel;
  /// shut, a warm fill, there at all times, with the place it holds named before it where the head
  /// has the room (from the second step on; its tip names it at any). A click shuts it or opens
  /// it, one on the place goes there (`vis.lock-find`); dragged onto the cells, it locks the panel
  /// on those, a dashed line joining it to the pointer the while (`vis.lock-aim`).
  fn padlock(&mut self, ui: &mut Ui, p: &PanelBox) {
    let s = self.scene;
    let Some(l) = s.padlocks.iter().find(|l| l.panel == p.id) else { return };
    let own = p.shown == Shown::Undocked;
    let aimed = s.aim.is_some_and(|a| a.id == p.id);
    let over = if own { !s.pointer_off && ui.input(|i| i.pointer.has_pointer()) } else { s.buttons.contains(&p.id) };
    if l.place.is_none() && !aimed && !over {
      return;
    }
    let [b, flake] = super::vis::head_marks(p);
    let name = p.id.name();
    let label = match &l.place {
      Some(at) => format!("Locked on {at}: let the panel follow the cursor again ({name})"),
      None => format!("Lock the panel on the cells it shows ({name})"),
    };
    let seen = if aimed { Seen::Over } else { Seen::Live };
    let icon = if l.place.is_some() { "lock" } else { "lock-open" };
    let resp = Ctl::new(&label, icon).hot(l.place.is_some()).dragged(!s.pointer_off).stand(Stand::default().seen(seen)).at(ui, self.icons, b.min);
    self.tells(&resp, &Tip::new(&label).key(self.keys.of("panel.lock")).body(Some("Drag it onto the cells to lock the panel there")), None);
    self.given(&resp, &label, Command::Panel(PanelCmd::Lock(p.id)));
    // the place, up to six before the padlock (and before the snowflake of a panel held still, left
    // of it): a way there
    if let Some(at) = &l.place {
      let left = if s.stills.iter().any(|m| m.panel == p.id) { flake.min.x } else { b.min.x };
      let g = ui.painter().layout_no_wrap(at.clone(), egui::FontId::new(theme::size("--k-t-cap"), theme::semibold()), Ink::hot());
      let r = Rect::from_min_max(pos2(left - 6.0 - g.size().x, b.min.y), pos2(left - 6.0, b.max.y));
      if self.head_end(ui, p).is_some_and(|end| end + 12.0 <= r.min.x) {
        let words = format!("Go to {at} ({name})");
        let (go, under) = controls::zone(ui, r, &words, egui::Role::Link, Stand::default());
        let over = under != controls::Under::Rest;
        let ink = if over { Ink::glow() } else { Ink::hot() };
        if over {
          ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        self.tells(&go, &Tip::new(&words).key(self.keys.of("panel.goto")), None);
        let top = css_top(&g, b.center().y, theme::size("--k-t-cap"));
        ui.painter().galley_with_override_text_color(pos2(r.min.x, top), g, ink);
        self.given(&go, &words, Command::Panel(PanelCmd::Goto(p.id)));
      }
    }
    // dragged: over the cells where the universe itself is under the pointer, no panel and no
    // strip. From a window of its own, once out of it: what is there in the main window is the
    // program's to say (`Platform`, which knows where its windows lie)
    let ctx = ui.ctx().clone();
    let on_cells = |b: &Self, at: Pos2| if own { !p.rect.contains(at) } else { b.on_cells(at) };
    let at = resp.interact_pointer_pos();
    if resp.drag_started() {
      if let Some(at) = at {
        self.out.intents.push(Command::Panel(PanelCmd::AimBegin(p.id, at)));
      }
    }
    if let (true, Some(at)) = (resp.dragged(), at) {
      let over = on_cells(self, at);
      self.out.intents.push(Command::Panel(PanelCmd::AimTo(at, over)));
      if aimed {
        let over = if own { s.aim.is_some_and(|a| a.over) } else { over };
        ctx.set_cursor_icon(if over { egui::CursorIcon::Crosshair } else { egui::CursorIcon::NotAllowed });
        aim_line(&ctx, b.center(), at);
      }
    }
    if resp.drag_stopped() {
      if let Some(at) = at {
        let over = on_cells(self, at);
        self.out.intents.push(Command::Panel(PanelCmd::AimTo(at, over)));
      }
      self.out.intents.push(Command::Panel(PanelCmd::AimEnd));
    }
  }

  /// The mark of a visual held still (`vis.freeze`): a snowflake in its head, warm as a shut
  /// padlock is, there while the visuals are held. Its tip says from which generation; a click lets
  /// them all go on.
  fn still(&mut self, ui: &mut Ui, p: &PanelBox) {
    let Some(m) = self.scene.stills.iter().find(|m| m.panel == p.id) else { return };
    let [_, b] = super::vis::head_marks(p);
    let name = p.id.name();
    let label = match &m.generation {
      Some(g) => format!("Held still at generation {g}: let the visuals go on ({name})"),
      None => format!("Held still: let the visuals go on ({name})"),
    };
    // (thirteen points: of an odd size, its level arm is one row of pixels and not two half ones)
    let resp = Ctl::new(&label, "snowflake").hot(true).icon_side(13.0).at(ui, self.icons, b.min);
    self.tells(&resp, &Tip::new(&label).key(self.keys.of("vis.hold")), None);
    self.given(&resp, &label, Command::act("vis.hold"));
  }

  /// The mark of a visual drawn as the paper printed it (`vis.paper`): the paper's icon in its head, warm
  /// as a shut padlock is, in the padlock's place, for it follows nothing here; the figure named before it
  /// where the head has the room. Its tip says which figure; a click brings the live one back.
  fn printed(&mut self, ui: &mut Ui, p: &PanelBox) {
    let Some(m) = self.scene.prints.iter().find(|m| m.panel == p.id) else { return };
    let [b, _] = super::vis::head_marks(p);
    let label = format!("As the paper printed it, {}: bring the live one back ({})", m.figure, p.id.name());
    let resp = Ctl::new(&label, "file-chart-column").hot(true).at(ui, self.icons, b.min);
    self.tells(&resp, &Tip::new(&label).key(self.keys.of("vis.paper")), None);
    self.given(&resp, &label, Command::Panel(PanelCmd::Paper(p.id)));
    let g = ui.painter().layout_no_wrap(m.figure.to_string(), egui::FontId::new(theme::size("--k-t-cap"), theme::semibold()), Ink::hot());
    let left = b.min.x - 6.0 - g.size().x;
    if self.head_end(ui, p).is_some_and(|end| end + 12.0 <= left) {
      let top = css_top(&g, b.center().y, theme::size("--k-t-cap"));
      ui.painter().galley(pos2(left, top), g, Ink::hot());
    }
  }

  /// Where a visual's name ends in its head, where the head has room for more beside it: not at
  /// the first step, nor drawn on no plate (its caption names what it shows).
  fn head_end(&self, ui: &Ui, p: &PanelBox) -> Option<f32> {
    let PanelId::Vis(v) = p.id else { return None };
    let step = p.vis_step();
    let (name, before) = match (step, v.drawn()) {
      (0, _) => return None,
      (crate::vis::DRAWN, Some(d)) if !d.plate => return None,
      // (the circuit's line stands beside its name)
      (crate::vis::DRAWN, Some(_)) if v == crate::vis::VisId::Network => return None,
      (crate::vis::DRAWN, Some(d)) => (d.name, 34.0),
      _ => (v.name(), 34.0),
    };
    let w = ui.painter().layout_job(theme::job(name, theme::kit_font("--k-t-head"), Ink::glow())).size().x;
    Some(p.rect.min.x + crate::compose::vis::padding(step)[3] + before + w)
  }

  /// Where the `n` small buttons of a panel stand, one drawn on a plate or on none.
  fn buttons_row(p: &PanelBox, n: usize, plated: bool) -> Rect {
    use crate::layout::{CTL, CTL_GAP};
    let r = p.rect;
    let w = n as f32 * CTL + (n.max(1) - 1) as f32 * CTL_GAP;
    // the row's right end and its top, never on the band inside an edge that sizes the panel
    let (right, top) = match p.id {
      // the readout's in its plate's lower corner, over its last line
      PanelId::Readout => {
        let plate = readout_plate(r, p.step);
        (plate.max.x - 8.0, plate.max.y - 8.0 - CTL)
      }
      // the console's plate is its hive's: its head ten in
      PanelId::Console => (r.max.x - 8.0, r.min.y + 10.0),
      // the dial's in its upper right corner (`.k-ctl.corner`), clear of the bands that size it
      PanelId::Dial => (r.max.x - 8.0, r.min.y + 8.0),
      PanelId::Vis(_) => super::vis::head_right(p).into(),
      // an instrument's on no plate, at the end of its head's line and over the first of its rows (its boxes, its tiles)
      _ if !plated => (r.max.x - 8.0, r.min.y + 8.0),
      // the instruments' plates and the drawer's (`.k-panel`: 14 16 14 20; `.drawer>.hd`: 12 in
      // from its plate's 4)
      _ => (r.max.x - 16.0, r.min.y + 14.0),
    };
    Rect::from_min_size(pos2(right - w, top), vec2(w, CTL))
  }

  /// The chain on the seam of two panels that touch (`.k-link`): a square of a panel button's size on the
  /// middle of the stretch they share, warm and there at all times where the two are linked, else there while
  /// the pointer is over either. A click links them, or unlinks them. The two panels of each drawn.
  fn chains(&mut self) -> Vec<(PanelId, PanelId)> {
    use crate::layout::CTL;
    let s = self.scene;
    let mut drawn = Vec::new();
    for &(a, b, at, linked) in &s.chains {
      if !(linked || s.buttons.contains(&a) || s.buttons.contains(&b)) {
        continue;
      }
      drawn.push((a, b));
      let ctx = self.ctx.clone();
      let min = at - vec2(CTL, CTL) / 2.0;
      egui::Area::new(chain_area(a, b)).fixed_pos(min).order(Order::Middle).constrain(false).interactable(true).show(&ctx, |ui| {
        ui.set_min_size(vec2(CTL, CTL));
        controls::draw::stand_on(ui, self.under());
        let label = format!("Link {} and {}", a.name(), b.name());
        let resp = Ctl::new(&label, "link").hot(linked).strong().at(ui, self.icons, min);
        self.tells(&resp, &Tip::new(&label).key(self.keys.of("panel.link")), None);
        self.given(&resp, &label, Command::Panel(PanelCmd::Chain(a, b)));
      });
    }
    let seams = s.seams.clone();
    if !seams.is_empty() {
      let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("seams")));
      for seam in seams {
        painter.line_segment([seam.a, seam.b], Stroke::new(1.0, Ink::accent()));
      }
    }
    drawn
  }

  /// The dial (`probe.dial`), as the main window's drawing has it (its callout 5), on no plate:
  /// a disc, the scale of every speed to 2^40 with its marks, cut, and its end as fast as the
  /// frames allow; the mark of the speed asked; from the second step the scale's names, the engine
  /// over the figure, the words of the speed asked and the circuit (`probe.circuit`). Its band,
  /// needle, notch, rings and current are the renderer's (`compose::dial`), and its figures its
  /// slots. Larger, its picture grows with the panel's shorter side, its words at their sizes.
  fn dial(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    use crate::{
      app::{scene::dial_rung_at, Asked},
      compose::dial::{angle, A0, A1, BOX, CUT, R},
    };
    let Some(d) = self.scene.dial.clone() else { return };
    let side = rect.width().min(rect.height());
    let k = side / BOX;
    let c = rect.center();
    let full = step >= 1;
    let p = ui.painter().clone();
    let ppp = ui.ctx().pixels_per_point();
    let hair = 1.0 / ppp;
    let polar = |r: f32, deg: f32| {
      let (s, cs) = deg.to_radians().sin_cos();
      pos2(c.x + r * k * cs, c.y + r * k * s)
    };
    let chrome = Ink::chrome();
    let pic = Rect::from_center_size(c, vec2(side, side));
    // the scale as a control (`probe.dial-set`): over its band, from inside the speed had out to
    // its names, a press asks for the rung nearest the pointer, and held, the mark follows the
    // pointer from rung to rung, each asked as it is reached; a press elsewhere on the dial moves
    // it, as before. (Its widget is there only while the pointer is over the band or holds the
    // mark, so that the rest of the dial is the panel's grip.)
    let ctx = ui.ctx().clone();
    let layer = ui.layer_id();
    let on_band = |q: Pos2| {
      let v = q - c;
      let mut a = v.y.atan2(v.x).to_degrees().rem_euclid(360.0);
      if a < A0 {
        a += 360.0;
      }
      let r = v.length();
      a <= A1 && r >= (R - 16.0) * k && r <= R * k + 30.0 && ctx.layer_id_at(q) == Some(layer)
    };
    let rung_at = |q: Pos2| {
      let v = q - c;
      dial_rung_at(v.y.atan2(v.x).to_degrees())
    };
    let id = Id::unique("dial scale");
    let hover = ctx.pointer_hover_pos();
    // (the press's origin read first: no call on the context inside its input's lock)
    let origin = ctx.input(|i| i.pointer.primary_down().then(|| i.pointer.press_origin()).flatten());
    let pressed_on = origin.is_some_and(on_band);
    let scale = (hover.is_some_and(on_band) || pressed_on || ctx.is_being_dragged(id)).then(|| Instrument::Scale.at(ui, pic, id, "Ask for a speed on the dial's scale"));
    let held = scale.as_ref().is_some_and(|r| r.is_pointer_button_down_on() || r.dragged());
    let over = !held && scale.as_ref().is_some_and(|r| r.hovered()) && hover.is_some_and(on_band);
    let ghost = if over { hover.map(rung_at) } else { None };
    if held {
      if let Some(a) = scale.as_ref().and_then(|r| r.interact_pointer_pos()).map(rung_at) {
        if a != d.ask {
          self.out.intents.push(Command::Ask(a));
        }
      }
      ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if over {
      ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // the wheel over the dial halves or doubles the speed asked, as [ and ] do
    // (`probe.dial-wheel`); the universe under it neither zooms nor moves
    if ui.rect_contains_pointer(rect) {
      let n: f32 = ctx.input(|i| {
        i.events
          .iter()
          .filter_map(|e| if let egui::Event::MouseWheel { delta, unit, .. } = e { Some(if *unit == egui::MouseWheelUnit::Point { delta.y / 40.0 } else { delta.y }) } else { None })
          .sum()
      });
      if n.abs() >= 0.5 {
        let act = if n > 0.0 { "run.faster" } else { "run.slower" };
        for _ in 0..n.round().abs() as usize {
          self.out.intents.push(Command::act(act));
        }
      }
    }
    // the disc, the ground at four fifths
    let bg = Ink::bg();
    let pen = Pen::on(p.clone(), bg);
    p.circle_filled(c, 150.0 * k, pen.veil(bg, 0.8));
    // the scale: a fine arc to the cut and from it to the end, a mark every two rungs, longer every
    // ten and at the end; a stroke across each end of the cut, at 45° to the marks there
    let (lo, hi) = crate::app::scene::DIAL_SCALE;
    let at = |e: i32| angle(crate::app::scene::dial_share(2f64.powi(e)));
    let fine = |a0: f32, a1: f32| -> Vec<Pos2> {
      let n = ((a1 - a0) / 2.0).ceil().max(2.0) as usize;
      (0..=n).map(|i| polar(R, a0 + (a1 - a0) * i as f32 / n as f32)).collect()
    };
    // (the disc lets a fifth of what is under it through, and its strokes are as opaque as they are strong, for the halo round them)
    let faint = Stroke::new(hair, pen.veil(chrome, 0.4));
    p.add(egui::Shape::line(fine(angle(0.0), CUT.0), faint));
    p.add(egui::Shape::line(fine(CUT.1, A1), faint));
    if over {
      // under the pointer, the scale in the accent
      let lit = Stroke::new(hair, pen.veil(Ink::accent(), 0.7));
      p.add(egui::Shape::line(fine(angle(0.0), CUT.0), lit));
      p.add(egui::Shape::line(fine(CUT.1, A1), lit));
    }
    let tick = Stroke::new(hair, pen.veil(chrome, 0.8));
    // (on a dial larger than it is drawn its marks stay as long as they are there: its names, which do not grow, stand clear of them)
    let long = 9.0 / k.max(1.0);
    for e in (lo..=hi).step_by(2) {
      let len = if e % 10 == 0 { long } else { 4.0 / k.max(1.0) };
      p.line_segment([polar(R, at(e)), polar(R + len, at(e))], tick);
    }
    p.line_segment([polar(R, A1), polar(R + long, A1)], tick);
    let slant = ((CUT.0 + CUT.1) / 2.0 + 45.0).to_radians();
    for a in [CUT.0, CUT.1] {
      let m = polar(R, a);
      let v = vec2(slant.cos(), slant.sin()) * 6.0 * k;
      p.line_segment([m - v, m + v], tick);
    }
    // the circuit's wires, under the disc; then the band, the notch, the needle, the rings and the light in those wires; and over that what lies on
    // the disc: the words, the engines, the breakers
    if full {
      Self::dial_wires(ui, c, k, &d.circuit);
    }
    self.slot_at(ui, pic, Slot::Dial, FaceId::VisCap, Ink::ink(), Align::Center);
    let cap = egui::FontId::new(theme::size("--k-t-cap"), theme::semibold());
    if full {
      // named at 1, 2^10, 2^20, 2^30 and 2^40, and over the scale's last piece, max; a name the
      // mark or its ghost stands on gives way to it (the words under the scale say the speed)
      for e in [0, 10, 20, 30, 40] {
        if d.ask == Asked::PerSecond(e) || ghost == Some(Asked::PerSecond(e)) {
          continue;
        }
        let q = polar(R + 20.0 / k.max(1e-3), at(e));
        let words = if e == 0 { "1".to_string() } else { format!("2^{e}") };
        svg_text(&p, q.x, q.y + 3.5, &words, cap.clone(), Ink::ink3(), Align::Center);
      }
      let q = polar(R + 22.0 / k.max(1e-3), A1 - 9.0);
      svg_text(&p, q.x, q.y + 3.5, "max", cap.clone(), Ink::ink3(), Align::Center);
      svg_text(&p, c.x, c.y - 34.0, &d.engine, egui::FontId::new(15.0, theme::bold()), Color32::from_rgb(d.engine_colour[0], d.engine_colour[1], d.engine_colour[2]), Align::Center);
      let end = polar(R + 12.0 / k.max(1e-3), A1);
      svg_text(&p, end.x - 2.0, end.y + 25.0, &d.asked_words, cap.clone(), Ink::ink2(), Align::Center);
    }
    // the speed asked: a mark outside the scale pointing at it, as drawn at the scale's end and
    // turned with it elsewhere, in the accent while the pointer holds it; under the pointer over
    // the scale, a ghost of it in the accent's outline at the rung a press asks for
    let mark = |share: f32| {
      let a = angle(share);
      let tip = polar(R + 12.0 / k.max(1e-3), a);
      let (sn, cs) = (a - A1).to_radians().sin_cos();
      let turned = |x: f32, y: f32| pos2(tip.x + x * cs - y * sn, tip.y + x * sn + y * cs);
      vec![tip, turned(11.0, -2.0), turned(6.0, 8.0)]
    };
    let share_of = |a: Asked| match a {
      Asked::PerSecond(e) => crate::app::scene::dial_share(2f64.powi(e)),
      _ => 1.0,
    };
    if let Some(g) = ghost {
      p.add(egui::Shape::closed_line(mark(share_of(g)), Stroke::new(hair, Ink::accent())));
    }
    if let Some(s) = d.asked {
      p.add(egui::Shape::convex_polygon(mark(s), if held { Ink::accent() } else { Ink::ink() }, Stroke::NONE));
    }
    if let (Some(r), Some(g)) = (&scale, ghost) {
      self.dial_tip(r, &crate::app::scene::dial_rung_words(g), Some("A click asks for it; drag the mark, or turn the wheel"), c);
    }
    // the readings, 15 to 16 apart, ink to ink: the figure and its power of ten on one line at 30,
    // centred as a whole, gens/s under it, the frames a second with FPS after them
    let line = |y: f32| (y * ppp).round() / ppp;
    let faces = &self.out.faces;
    let (words, nums, up) = (&faces[FaceId::DialWords as usize], &faces[FaceId::DialFigure as usize], &faces[FaceId::DialUp as usize]);
    let (digits, power) = ("0".repeat(d.room.rate), d.room.power);
    let main = power.map_or(digits.clone(), |_| format!("{digits} × 10"));
    let w_main: f32 = main.chars().map(|ch| if ch.is_ascii_digit() || ch == '.' || ch == '-' { nums.digits(1) } else { words.glyph(ch).map_or(nums.digits(1), |g| g.advance) }).sum();
    let w_up = power.map_or(0.0, |n| up.digits(n));
    let x0 = c.x - (w_main + w_up) / 2.0;
    let base = line(c.y + 3.0);
    let (wb, ub) = (words.baseline, up.baseline);
    let (wh, uh) = (words.height, up.height);
    self.slot_nums(ui, Rect::from_min_size(pos2(x0, base - wb), vec2(w_main.ceil() + 1.0, wh)), Slot::DialRate, FaceId::DialWords, Some(FaceId::DialFigure), Ink::ink(), Align::Min);
    if power.is_some() {
      // (raised by .45 of its own size, as the drawing's `up()`)
      let ubase = line(c.y + 3.0 - 0.45 * 30.0 * 0.64);
      self.slot_at(ui, Rect::from_min_size(pos2(x0 + w_main, ubase - ub), vec2(w_up.ceil() + 1.0, uh)), Slot::DialPower, FaceId::DialUp, Ink::ink(), Align::Min);
    }
    svg_text(&p, c.x, c.y + 14.0, "gens/s", cap.clone(), Ink::ink3(), Align::Center);
    // (the frames a second and their unit are centred as one where they are written: the chrome is not built for their digits, as a frame drawn for
    // how many there were is one more of them)
    let fps_face = &self.out.faces[FaceId::DialFps as usize];
    let unit = Unit::set(&p, "FPS", cap, Ink::ink3(), 5.0);
    let half = (fps_face.digits(FPS_DIGITS) + unit.gap + unit.width) / 2.0;
    let at = Rect::from_min_size(pos2(c.x - half, line(c.y + 45.0) - fps_face.baseline), vec2(2.0 * half, fps_face.height));
    self.slot_at(ui, at, Slot::DialFps, FaceId::DialFps, Ink::ink(), Align::Center);
    if let Some(s) = self.out.slots.last_mut() {
      s.unit = Some(unit);
    }
    if full {
      self.dial_circuit(ui, c, k, &d.circuit);
    }
  }

  /// The wires of the dial's circuit under its disc, dashed (`compose::dial::circuit::wires`), each in its colour.
  fn dial_wires(ui: &Ui, c: Pos2, k: f32, cir: &crate::app::scene::Circuit) {
    use crate::compose::dial::circuit::{self as g, Of};
    let ppp = ui.ctx().pixels_per_point();
    let pen = controls::Pen::on(ui.painter().clone(), Ink::bg());
    let board = controls::wire::Board::sized(g::BOARD * k, 1.0 / ppp);
    let [r, gg, b] = crate::app::scene::engine_colour(cir.holder);
    for (d, of) in g::wires(&cir.wiring()) {
      let ink = match of {
        Of::Live(_) => Ink::holo(),
        Of::Dead => Ink::chrome(),
        Of::Out => Ink::ink3(),
        Of::Output => Color32::from_rgb(r, gg, b),
      };
      let (a, b) = g::placed(d.a, d.b, c, k, ppp);
      board.dash(&pen, &controls::wire::Dash { a, b, ..d }, ink);
    }
  }

  /// The dial's circuit (`probe.circuit`), as the main window's drawing has it, about the dial's middle `c`, `k` points a unit of the drawing. The disc
  /// is its board (`controls::wire::Board`), its wires hairlines of a pixel: the race's bus under it over the engines and the hold's under them, the
  /// race's λ and the pin at their left, lit while each feeds; each engine's breaker to the race's bus, a blade in two holes, and its switch to the
  /// hold's; the output's rail behind the engines' plates, from the engine that holds the state on into the inner ring. The sources that feed and the
  /// engines that run are lamps: lit past white where the display has the light, a halo of their colour round them. A click on a switch holds the run
  /// on its engine (on the closed one, or on the race's source, lets it go); on the pin's source, holds it on the engine that runs now; on a breaker,
  /// opens or closes it.
  fn dial_circuit(&mut self, ui: &mut Ui, c: Pos2, k: f32, cir: &crate::app::scene::Circuit) {
    use crate::app::CircuitCmd;
    use crate::compose::dial::circuit as g;
    use controls::wire::{Blade, Board};
    let p = ui.painter().clone();
    let ppp = ui.ctx().pixels_per_point();
    let hair = 1.0 / ppp;
    let at = |x: f32, y: f32| pos2(c.x + (x - 160.0) * k, c.y + (y - 160.0) * k);
    let (chrome, holo, ink3, bg) = (Ink::chrome(), Ink::holo(), Ink::ink3(), Ink::bg());
    let pen = controls::Pen::on(p.clone(), bg);
    let board = Board::sized(g::BOARD * k, hair);
    let colour = |e: ghl::EngineKind| {
      let [r, gg, b] = crate::app::scene::engine_colour(e);
      Color32::from_rgb(r, gg, b)
    };
    let w = cir.wiring();
    // the sources, lit while each feeds
    let race_on = cir.held.is_none();
    let boxed = |y: f32| pen.whole(Rect::from_center_size(at(g::SX, y), vec2(g::SOURCE + 1.0, g::SOURCE + 1.0) * k));
    for (name, y, on) in [("race", g::YR, race_on), ("pin", g::YH, !race_on)] {
      let r = boxed(y);
      p.rect_filled(r, 0.0, bg);
      p.rect_stroke(r, 0.0, Stroke::new(hair, if on { holo } else { pen.mix(chrome, 0.4) }), StrokeKind::Inside);
      self.circuit_pictogram(ui, name, at(g::SX, y), g::SOURCE_PICTOGRAM * k, holo, if on { 1.0 } else { 0.45 }, on);
    }
    // a blade between the holes over an engine's column at `y0` and `y1`: in both, or lifted off the second, to the right
    let blade = |x: f32, y0: f32, y1: f32, closed: bool, over: bool, ink: Color32| {
      let (a, b) = g::placed(pos2(x, y0), pos2(x, y1), c, k, ppp);
      let by = if over { 20.0 } else { 36.0 } * (y1 - y0).signum();
      board.breaker(&pen, a, b, if closed { Blade::Closed } else { Blade::Lifted(by) }, ink);
    };
    // what a click works shows that it is one (`probe.dial-hover`): the accent's corners round
    // it, what it works drawn in the accent, the pointer a hand, a tip clear of the figure
    let snap = |q: Pos2| pos2(((q.x * ppp).floor() + 0.5) / ppp, ((q.y * ppp).floor() + 0.5) / ppp);
    let corners = |x0: f32, y0: f32, x1: f32, y1: f32| {
      let n = 3.0;
      let s = Stroke::new(hair, Ink::accent());
      for [a, b, q] in [
        [(x0, y0 + n), (x0, y0), (x0 + n, y0)],
        [(x1 - n, y0), (x1, y0), (x1, y0 + n)],
        [(x1, y1 - n), (x1, y1), (x1 - n, y1)],
        [(x0 + n, y1), (x0, y1), (x0, y1 - n)],
      ] {
        p.add(egui::Shape::line(vec![snap(at(a.0, a.1)), snap(at(b.0, b.1)), snap(at(q.0, q.1))], s));
      }
    };
    let hand = egui::CursorIcon::PointingHand;
    let accent = Ink::accent();
    for (i, e) in cir.engines.iter().enumerate() {
      let x = g::x(i);
      let name = e.kind.name();
      p.rect_filled(pen.whole(Rect::from_center_size(at(x, g::CY), vec2(g::PLATE, g::PLATE) * k)), 0.0, bg);
      let col = colour(e.kind);
      let pic = crate::compose::kit::circuit_name(e.kind);
      if let Some(why) = &e.off {
        // left out by the rule or the machine: no holes, its wires faint; its tip says why
        self.circuit_pictogram(ui, pic, at(x, g::CY), g::PICTOGRAM * k, ink3, 0.35, false);
        let r = Rect::from_center_size(at(x, (g::YR + g::YH) / 2.0), vec2(12.0 * k, (g::YH - g::YR) * k));
        let r = ui.interact(r, Id::unique(("circuit off", i)), Sense::hover());
        self.dial_tip(&r, name, Some(why), c);
        continue;
      }
      let pinned = cir.held == Some(e.kind);
      let fed = w.fed(i);
      // where a click works: the breaker, the engine's pictogram (its breaker too), the switch
      let breaker = Instrument::Breaker.at(ui, Rect::from_min_max(at(x - 6.0, g::YR - 2.0), at(x + 6.0, g::CY - 7.0)), Id::unique(("circuit breaker", i)), "").on_hover_cursor(hand);
      let plate = Instrument::Breaker.at(ui, Rect::from_center_size(at(x, g::CY), vec2(g::PLATE + 2.0, g::PLATE + 2.0) * k), Id::unique(("circuit engine", i)), "").on_hover_cursor(hand);
      let sw = Instrument::Breaker.at(ui, Rect::from_min_max(at(x - 6.0, g::CY + 7.0), at(x + 6.0, g::YH + 2.0)), Id::unique(("circuit switch", i)), "").on_hover_cursor(hand);
      let lit_breaker = breaker.hovered() || plate.hovered();
      // the breaker, up to the race's bus
      let ink = if lit_breaker { accent } else { pen.mix(col, if fed { 1.0 } else if e.member { 0.7 } else { 0.5 }) };
      blade(x, g::CY - g::NEAR, g::CY - g::FAR, e.member, lit_breaker, ink);
      // the engine: a lamp while it runs
      self.circuit_pictogram(ui, pic, at(x, g::CY), g::PICTOGRAM * k, col, if fed || pinned { 1.0 } else { 0.45 }, fed || pinned);
      // the switch, down to the hold's bus
      let ink = if sw.hovered() { accent } else if pinned { holo } else { pen.mix(chrome, 0.8) };
      blade(x, g::CY + g::NEAR, g::CY + g::FAR, pinned, sw.hovered(), ink);
      if breaker.hovered() {
        corners(x - 4.5, g::CY - g::FAR - 4.0, x + 7.5, g::CY - g::NEAR + 4.0);
      }
      if plate.hovered() {
        corners(x - 9.5, g::CY - 9.5, x + 9.5, g::CY + 9.5);
      }
      if sw.hovered() {
        corners(x - 4.5, g::CY + g::NEAR - 4.0, x + 7.5, g::CY + g::FAR + 4.0);
      }
      // what a click does: the breaker opens or closes (from the pictogram too), the switch holds
      // the run here or lets it go
      let (label, body) = if e.member {
        (format!("Leave {name} out of the race"), "Its breaker opens; a click again closes it")
      } else {
        (format!("Take {name} back into the race"), "Its breaker closes; a click again opens it")
      };
      self.dial_tip(&breaker, &label, Some(body), c);
      // (its letters stand on the two of them, the breaker and the engine's pictogram, which is its button too)
      let does = Command::Circuit(CircuitCmd::Breaker(e.kind));
      breaker.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
      if breaker.clicked() || plate.clicked() {
        self.out.intents.push(does.clone());
      }
      self.out.controls.push(Control { label: label.clone(), rect: breaker.rect.union(plate.rect), command: does });
      self.dial_tip(&plate, &label, Some(body), c);
      let words = format!("{name}: {}", if e.member { "leave it out of the race" } else { "take it back into the race" });
      plate.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
      let (label, cmd) = if pinned { (format!("Let the run go from {name}: the engines race again"), CircuitCmd::Hold(None)) } else { (format!("Hold the run on {name}"), CircuitCmd::Hold(Some(e.kind))) };
      self.dial_tip(&sw, &label, None, c);
      self.control(&sw, &label, Command::Circuit(cmd));
    }
    // the sources: the race's lets a hold go; the pin's holds the run on the engine that runs now
    let half = g::SOURCE / 2.0 + 2.5;
    let race = boxed(g::YR);
    let r = Instrument::Breaker.at(ui, race, Id::unique("circuit race"), "");
    if race_on {
      self.dial_tip(&r, "The engines race among those whose breakers are closed", None, c);
    } else {
      let r = r.on_hover_cursor(hand);
      if r.hovered() {
        corners(g::SX - half, g::YR - half, g::SX + half, g::YR + half);
        p.rect_stroke(race, 0.0, Stroke::new(hair, accent), StrokeKind::Inside);
      }
      let label = "Let the run go: the engines race again";
      self.dial_tip(&r, label, None, c);
      self.control(&r, label, Command::Circuit(CircuitCmd::Hold(None)));
    }
    let pin = boxed(g::YH);
    let label = format!("Hold the run on {}, the engine that holds the state now", cir.holder.name());
    let r = Instrument::Breaker.at(ui, pin, Id::unique("circuit pin"), "").on_hover_cursor(hand);
    if r.hovered() {
      corners(g::SX - half, g::YH - half, g::SX + half, g::YH + half);
      p.rect_stroke(pin, 0.0, Stroke::new(hair, accent), StrokeKind::Inside);
    }
    self.dial_tip(&r, &label, None, c);
    self.control(&r, &label, Command::Circuit(CircuitCmd::Hold(Some(cir.holder))));
  }

  /// A pictogram of the dial's circuit at `mid`, `side` points a side, in `col` at `op`; `lit`: a
  /// lamp, lit past white where the display has the light, a halo of its colour round it.
  #[allow(clippy::too_many_arguments)]
  fn circuit_pictogram(&mut self, ui: &Ui, name: &str, mid: Pos2, side: f32, col: Color32, op: f32, lit: bool) {
    let Some(svg) = crate::compose::kit::circuit_pictogram(name) else { return };
    let side = side.round();
    let ppp = ui.ctx().pixels_per_point();
    let min = ((mid - vec2(side, side) / 2.0) * ppp).round() / ppp;
    let r = Rect::from_min_size(min, vec2(side, side));
    let key = format!("circuit {name}");
    let pen = Pen::on(ui.painter().clone(), Ink::bg());
    if lit {
      // (the drawing's drop shadow of 3 at four fifths, of a pictogram that covers half of its square)
      pen.glow(r, col, 0.4);
      let mask = self.icons.mask_svg(&self.ctx, &key, svg, side);
      self.lit_lamp(ui, r, None, col, mask);
    } else if let Some(t) = self.icons.get_svg(&self.ctx, &key, svg, side) {
      t.image(side).tint(pen.mix(col, op)).paint_at(ui, r);
    }
  }

  /// The readout (`frame.status`), as the main window's drawing has it: the generation in its box, from the second step large and with the pattern's three
  /// lines under it (`.about`); at its largest on a plate, with the rest a reading a row ([`Build::run_panel`]).
  fn readout(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    if step >= 2 {
      return self.run_panel(ui, rect);
    }
    let plate = readout_plate(rect, step);
    self.generation(ui, plate, step >= 1);
    if step == 0 {
      return;
    }
    let (w, p) = (self.scene.readout.clone(), ui.painter().clone());
    // the pattern (`.about`: 4 in from the plate, 10.5 under it, its lines 3 apart): its file, its
    // size and rule, and the population with the scale, which the renderer writes
    let (ax0, ax1) = (plate.min.x + 4.0, rect.max.x - 4.0);
    let top = plate.max.y + ABOUT_GAP;
    let mono = egui::FontId::new(11.5, egui::FontFamily::Monospace);
    // (before the name of one with edits not saved the kit's mark, its foot a point over the baseline)
    let before = if self.scene.unsaved { MARKED } else { 0.0 };
    let job = one_line(&p, &w.file, &mono, Ink::holo2(), ax1 - ax0 - before);
    if self.scene.unsaved {
      let base = line::base(&mono, top, 13.8, ui.ctx().pixels_per_point());
      self.unsaved_mark(ui, pos2(ax0 + 1.0 + 3.5, base - 1.0 - 3.5));
    }
    said(ui, &p, ax0 + before, (top + 6.9, 13.8), job);
    let body = theme::kit_font("--k-t-body");
    let mut job = theme::job(&w.about, body.clone(), Ink::ink2());
    line::cut(&p, &mut job, ax1 - ax0);
    let y = top + 13.8 + 3.0;
    said(ui, &p, ax0, (y + 7.2, 14.4), job);
    let y = y + 14.4 + 3.0;
    self.slot_on_line(ui, Slot::Population, FaceId::VisCap, Some(FaceId::VisCapNum), (ax0, ax1), y, 12.0, Ink::ink3(), Align::Min);
  }

  /// The generation in its box (`.k-readout`, or `.k-large`, the one number the window is about): its name, the state line, and the line of what runs in
  /// the background with its spinner.
  fn generation(&mut self, ui: &Ui, plate: Rect, large: bool) {
    let w = self.scene.readout.clone();
    crate::compose::kit::readout_box(ui, plate);
    // (`.k-readout` 12 16 12 14, its number 50 at a line of 1; `.k-large` 14 22 14 18, 100 at .9)
    let (t, r, b, l) = if large { (14.0, 22.0, 14.0, 18.0) } else { (12.0, 16.0, 12.0, 14.0) };
    let (x0, x1) = (plate.min.x + l, plate.max.x - r);
    let (face, line, ink) = if large { (FaceId::Display, 90.0, Ink::glow()) } else { (FaceId::Big, 50.0, Ink::ink()) };
    self.slot_on_line(ui, Slot::Generation, face, None, (x0, x1), plate.min.y + t, line, ink, Align::Min);
    // the lines at the plate's foot, two apart: the work's, the state line over it, the name over that
    let work = plate.max.y - b - 13.0;
    let state = work - 2.0 - 13.0;
    let label_h = theme::size("--k-t-label") * 1.1;
    let label = state - 2.0 - label_h;
    let p = ui.painter().clone();
    let ppp = ui.ctx().pixels_per_point();
    let lf = egui::FontId::new(theme::size("--k-t-label"), theme::semibold());
    let gw = said(ui, &p, x0, (label + label_h / 2.0, label_h), theme::job("generation =", lf.clone(), Ink::hot()));
    let gbase = line::base(&lf, label, label_h, ppp);
    if w.ticks {
      // the pattern's clock beside the name, on its baseline, at the plate's right
      let f = &self.out.faces[FaceId::VisCap as usize];
      let rect = Rect::from_min_size(pos2(x0 + gw + 8.0, gbase - f.baseline), vec2((x1 - x0 - gw - 8.0).max(1.0), f.height));
      self.slot_nums(ui, rect, Slot::Ticks, FaceId::VisCap, Some(FaceId::VisCapNum), Ink::ink3(), Align::Max);
    }
    // the state line: the speed and the run, the engine held in its colour, what else is in force;
    // one line, cut short at the plate's edge
    let cap = egui::FontId::new(theme::size("--k-t-cap"), egui::FontFamily::Proportional);
    let mut square = None;
    let mut job = match &w.hand {
      None => controls::raised(&w.state, cap.clone(), Ink::ink3()),
      // (what is in hand, in place of the speed: draw, its state's colour in a square of eight and its number)
      Some(h) => {
        let mut job = theme::job(h.mode, cap.clone(), Ink::hot());
        let space = line::width(&p, &theme::job("n n", cap.clone(), Color32::WHITE)) - line::width(&p, &theme::job("nn", cap.clone(), Color32::WHITE));
        let mut gap = space;
        if let Some([r, g, b]) = h.colour {
          square = Some((x0 + line::width(&p, &job) + space + 2.0, Color32::from_rgb(r, g, b)));
          gap += 2.0 + 8.0 + 1.0 + space;
        }
        controls::append_after(&mut job, gap, theme::figure(&h.figure, egui::FontId::new(11.0, theme::numbers()), &cap, Ink::ink()));
        if !h.then.is_empty() {
          controls::append(&mut job, theme::job(&format!(" · {}", h.then), cap.clone(), Ink::ink3()));
        }
        job
      }
    };
    if let Some((x, c)) = square {
      let y = line::base(&cap, state, 13.0, ppp) + 0.5;
      p.rect_filled(Rect::from_min_max(pos2(x, y - 8.0), pos2(x + 8.0, y)), 0.0, c);
    }
    if let Some((words, c)) = &w.held {
      controls::append(&mut job, theme::job(&format!(" · {words}"), cap.clone(), Color32::from_rgb(c[0], c[1], c[2])));
    }
    for e in &w.extras {
      controls::append(&mut job, theme::job(&format!(" · {e}"), cap.clone(), Ink::ink3()));
    }
    line::cut(&p, &mut job, x1 - x0);
    said(ui, &p, x0, (state + 6.5, 13.0), job);
    // the work: the spinner (9, its foot a pixel under the baseline) and the words after it
    let f = &self.out.faces[FaceId::Cap as usize];
    let base = work + Metrics { ascent: f.ascent, height: f.font_height }.baseline(13.0, ppp);
    let space = f.glyph(' ').map_or(4.6, |g| g.advance);
    let spin = Rect::from_min_size(pos2(x0, base + 1.0 - 9.0), vec2(9.0, 9.0));
    self.slot_at(ui, spin, Slot::Spin, FaceId::Cap, Ink::hot(), Align::Min);
    self.slot_on_line(ui, Slot::Background, FaceId::Cap, None, (x0 + 9.0 + 2.0 + space, x1), work, 13.0, Ink::ink2(), Align::Min);
    self.background_said(ui, Rect::from_min_max(pos2(plate.min.x, work), plate.max), "readout-work", None);
  }

  /// Selection's leads, as the main window's drawing has them (callout 9: `.k-lead`, over the
  /// universe and under the panels): the rectangle framed where the universe shows it, a line of
  /// the warm colour a point inside its edge, and from its right corners two dashed lines (3 on,
  /// 3 off) to the miniature's left corners. Drawn where the rectangle's right corners are on the
  /// universe and left of the miniature.
  fn sel_lead(&mut self) {
    let Some(l) = self.scene.sel_lead else { return };
    let Some(t) = l.on_screen else { return };
    let area = Rect::from_min_max(pos2(0.0, STRIP), pos2(self.scene.size.x, self.scene.size.y));
    let (a, b) = (pos2(t.max.x, t.min.y), pos2(t.max.x, t.max.y));
    if !(area.contains(a) && area.contains(b)) || t.max.x >= l.picture.min.x - 4.0 {
      return;
    }
    let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Background, Id::unique("selection leads"))).with_clip_rect(area);
    let stroke = Stroke::new(1.0, Ink::hot());
    // (the frame a half point in from the edge, a line of a point at least a point across; locked,
    // the renderer frames the place, just outside its cells)
    if !l.held {
      let inner = Rect::from_min_max(t.min, pos2(t.max.x.max(t.min.x + 1.0), t.max.y.max(t.min.y + 1.0)));
      painter.rect_stroke(inner, 0.0, stroke, StrokeKind::Inside);
    }
    for (from, to) in [(a, l.picture.left_top()), (b, l.picture.left_bottom())] {
      painter.extend(egui::Shape::dashed_line(&[from, to], stroke, 3.0, 3.0));
    }
  }

  /// The word's leads, as the main window's drawing has them: from the ends of the word where the
  /// universe shows it, two dashed lines (3 on, 3 off) in the warm colour to the ends of the row of its
  /// cells over the network, each from the edge that faces the other.
  fn word_lead(&mut self) {
    let Some(l) = self.scene.word_lead else { return };
    let area = Rect::from_min_max(pos2(0.0, STRIP), pos2(self.scene.size.x, self.scene.size.y));
    let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Background, Id::unique("word leads"))).with_clip_rect(area);
    let down = l.row.center().y >= l.word.center().y;
    // (from the word's frame, four out of its cells and three and a half past its ends)
    let word = Rect::from_min_max(pos2(l.word.min.x - 3.5, l.word.min.y - 4.0), pos2(l.word.max.x + 3.5, l.word.max.y + 4.0));
    let (from, to) = if down { ([word.left_bottom(), word.right_bottom()], [l.row.left_top(), l.row.right_top()]) } else { ([word.left_top(), word.right_top()], [l.row.left_bottom(), l.row.right_bottom()]) };
    for (a, b) in from.into_iter().zip(to) {
      painter.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.0, Ink::hot()), 3.0, 3.0));
    }
  }

  /// The test card's numbers, on its steps and patches.
  fn card(&mut self) {
    let s = self.scene;
    if s.card.is_empty() {
      return;
    }
    let pen = controls::Pen::on(self.ctx.layer_painter(egui::LayerId::new(Order::Background, Id::unique("card"))), Color32::BLACK);
    for (r, text) in &s.card {
      // under the patch, where it is dark
      pen.text(r.center().x, Align::Center, (r.max.y + 11.0, 14.4), theme::job(text, theme::kit_font("--k-t-body"), Ink::ink()));
    }
  }

  /// The screensaver's visuals (`vis.show`), each drawn as its panel is on the board and as far as it
  /// has come: with no button, and nothing of it the pointer's.
  fn show(&mut self) {
    let s = self.scene;
    let ctx = self.ctx.clone();
    for (p, alpha) in s.show.iter().filter_map(|(id, a)| Some((s.layout.there().iter().find(|p| p.id == *id)?, *a))) {
      let area = egui::Area::new(Id::unique(("shown beside", p.id))).fixed_pos(p.rect.min).order(Order::Middle).constrain(false).interactable(false).fade_in(false);
      area.show(&ctx, |ui| {
        ui.set_min_size(p.rect.size());
        ui.set_max_size(p.rect.size());
        ui.set_opacity(alpha);
        let whole = ui.interact(p.rect, Id::unique(("shown beside, its node", p.id)), Sense::hover());
        whole.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Pane, true, p.id.name()));
        self.content(ui, p);
        self.still(ui, p);
      });
    }
  }

  /// Over the clean view, as faint as they have become: the last key's name for a second, the screensaver's entry's name as it goes.
  fn over_clean(&mut self) {
    let s = self.scene;
    let p = self.ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("clean")));
    let pen = Pen::on(p.clone(), Ink::bg());
    let line = |x: f32, align: Align, text: &str, color: Color32, a: f32| {
      let font = theme::kit_font("--k-t-head");
      line::put(&p, x, align, s.size.y - 38.0, theme::job(text, font, pen.veil(color, a)));
    };
    if let Some((k, a)) = &s.key_shown {
      line(s.size.x / 2.0, Align::Center, k, Ink::glow(), *a);
    }
    if let Some((n, a)) = &s.saver_name {
      line(32.0, Align::Min, n, Ink::ink2(), *a);
    }
  }

}

/// What the mark of edits not saved takes before a file's name: a point, the mark's seven, seven.
const MARKED: f32 = 15.0;

/// How high the box of the generation is, and large (`.k-readout`, `.k-large`); and what lies between that and the pattern's lines under it.
const BOX: f32 = 123.0;
const BOX_LARGE: f32 = 166.5;
const ABOUT_GAP: f32 = 10.5;

/// The box of the generation in the readout's panel at `step`: at its largest inside the plate.
fn readout_plate(r: Rect, step: usize) -> Rect {
  let room = if step >= 2 { Build::inside(r) } else { r };
  Rect::from_min_size(room.min, vec2(room.width(), if step == 0 { r.height().min(BOX) } else { BOX_LARGE }))
}

/// A line of the readout painted from `x` on its line box ([`set_line`]), and named for a screen reader as what it says. How
/// wide it is.
fn said(ui: &Ui, p: &egui::Painter, x: f32, on: (f32, f32), job: egui::text::LayoutJob) -> f32 {
  let text = job.text.clone();
  let rect = set_line(p, x, Align::Min, on, job);
  ui.interact(rect, Id::unique(("readout line", &text)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
  rect.width()
}

/// `text` on one line of at most `width`, cut with an ellipsis where it is longer ([`line::cut`]), in
/// one face: a file's name keeps its digits in its own.
fn one_line(p: &egui::Painter, text: &str, font: &egui::FontId, color: Color32, width: f32) -> egui::text::LayoutJob {
  let mut j = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), color);
  line::cut(p, &mut j, width);
  j
}
