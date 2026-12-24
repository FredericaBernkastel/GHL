//! The chrome: everything egui lays out over the universe, built from a [`Scene`] (ui/spec.html,
//! Anatomy of the window). It names every control in AccessKit's tree by its action's label, so
//! that hint letters and tests find it by name, and it hands back what a person did as
//! [`Command`]s; it calls nothing and asks no clock.
//!
//! The numbers that change by themselves are not laid out here: a [`Slot`] is left for each, a
//! paint callback in egui's order, which the renderer writes at every frame
//! ([`super::gpu`]).

use egui::{pos2, vec2, Align, Align2, Color32, Id, Layout as ELayout, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use super::{
  gpu::{CellsCallback, CornerCallback, SlotCallback},
  icons::{Icon, Icons, SIDE},
  kit::Bar,
  line::{self, Metrics},
  theme::{self, Ink},
};
use crate::{
  app::{
    hint_labels,
    scene::{DrawerLine, Scene, Slot},
    Command, Control, DrawerCmd, Focus, PanelCmd, PointerCmd, Request, SettingCmd, Snapping,
  },
  layout::{Edges, PanelBox, PanelId, Shown, HEAD, RIGHT_W, SEP_W, STRIP, TOOL_GAP, TOOL_W, WINDOW_BUTTONS_W},
};

mod nodata;
mod rules;

/// The characters a slot's text is written with: the renderer finds each in egui's atlas, and
/// draws one that is not here as `?` (∞, the generation at the end of the count, was).
/// How much larger than the drawing's a lamp's pictogram is drawn at most (the console at its most).
const ICON_MOST: f32 = 1.15;

pub const CHARSET: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~×·◜◝◞◟∞…–";

/// What the line of the engines' background work says, where a person asks (its tooltip).
pub const BACKGROUND_ABOUT: &str = "What the engines are doing in the background, and for how long. GPU kernels compiling: \
the rule's programs for the graphics card are being built, up to a minute the first time a rule is seen and moments after \
that; the universe plays on the processor meanwhile. Racing: another engine runs beside the one playing, to find out \
whether it is faster; the one playing goes on. Reclaiming memory, catching up on new content: the generation stands \
still while they last. Growing the memo's tables: the memory of results made larger before a step would have to.";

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
  /// the numbers of the state line and the pattern's line
  Num = 1,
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
}

/// Every face, in the order of [`FaceId`].
const FACES: [FaceId; 25] = [
  FaceId::Big,
  FaceId::Num,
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
];

fn faces(ui: &Ui) -> Vec<Face> {
  FACES.iter().map(|&f| face(ui, font_of(f))).collect()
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
/// Cascadia Mono).
const VIS_CHARSET: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~×·–−—≈…";

/// What the generation's own face writes: a number, the end of the count, and what stands for a
/// sign it lacks (a glyph of 100 points is not made for every letter).
const DISPLAY_CHARSET: &str = " ,0123456789∞…?";
/// The dial's figure's characters: a rate's digits.
const DIAL_CHARSET: &str = " .,-0123456789";
/// And what it has beside them.
const DIAL_WORDS_CHARSET: &str = " ×?";

fn face(ui: &Ui, font: egui::FontId) -> Face {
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
  let rows = charset.chars().map(String::from).collect::<Vec<_>>().join("\n");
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
      f.glyphs.push(Glyph { chr: gl.chr, uv_min: gl.uv_rect.min, uv_max: gl.uv_rect.max, offset: gl.uv_rect.offset, advance: gl.advance_width });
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
    FaceId::Big => theme::num_of(&theme::big()),
    // as the numbers among words are set (theme::job): a tenth under the words' size
    FaceId::Num => egui::FontId::new(theme::body().size * theme::NUM_SCALE, theme::numbers()),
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
    let mut b = Build { ctx: ctx.clone(), scene, out: Out::default(), icons: &mut self.icons, field: None, plated: false };
    b.out.faces = faces(ui);
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, Ink::plate());
    let p = PanelBox { id, rect, shown: Shown::Undocked, step: crate::layout::step_for(id, rect.size()), z: 0, middle: false };
    if let PanelId::Vis(_) = id {
      // (its marks read and picked as in the main window)
      let r = ui.interact(rect, Id::unique("marks"), Sense::click());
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
    let mut b = Build { ctx: ctx.clone(), scene, out: Out::default(), icons: &mut self.icons, field: None, plated: false };
    b.out.faces = faces(ui);
    b.universe(ui);
    b.card();
    if scene.clean {
      // nothing but the universe: the screensaver's visuals as they come and go, its entry's name as
      // it fades, a key's name for a second
      b.show();
      b.over_clean();
      b.palette();
      b.settings();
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
    b.keys_panel();
    b.settings();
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

/// A key in its brackets, as the kit's `.k-key` sets it: 600 at `size`, the brackets and their
/// spaces in the chrome, the key in the glow.
fn key_job(key: &str, size: f32) -> egui::text::LayoutJob {
  let f = egui::FontId::new(size, theme::semibold());
  let mut job = egui::text::LayoutJob::default();
  job.append("[ ", 0.0, egui::TextFormat { font_id: f.clone(), color: Ink::chrome(), ..Default::default() });
  job.append(key, 0.0, egui::TextFormat { font_id: f.clone(), color: Ink::glow(), ..Default::default() });
  job.append(" ]", 0.0, egui::TextFormat { font_id: f, color: Ink::chrome(), ..Default::default() });
  job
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

/// A lamp's light as the kit draws it lit (`.k-lamp.is-on`: its family's light picture): its
/// colour two fifths of the way to white.
fn lit(c: Color32) -> Color32 {
  crate::compose::kit::lamp_sdr(c)
}

/// A readout's parts: its number's slot, whether a state's swatch goes before it, its name, and
/// its small line.
struct Readout<'a> {
  value: Slot,
  swatch: bool,
  name: &'a str,
  small: &'a [ReadoutBit],
}

/// A part of a readout's small line: words of the chrome's, or a number of the renderer's.
enum ReadoutBit {
  Text(String),
  Num(Slot, usize),
}

/// What an icon button is: its icon, its action's label and key, whether it is a switch that is on,
/// whether it can run now (and why not), and what a click does.
struct Btn<'a> {
  icon: &'a str,
  label: &'a str,
  key: Option<&'a str>,
  on: bool,
  enabled: Result<(), String>,
  command: Command,
}

/// One build.
struct Build<'a> {
  ctx: egui::Context,
  scene: &'a Scene,
  out: Out,
  icons: &'a mut Icons,
  /// the palette's field as the strip drew it: its list drops from it
  field: Option<Rect>,
  /// the panel being drawn has a plate, and its bar is on it ([`Build::plate`])
  plated: bool,
}

/// Under the cursor as the main window's drawing has it: the panel's width, and in it the state's box's; and the least
/// that box needs, 14 before its swatch of 13, 7 between, two digits of 24 and as much after them as to clear the edge.
const PROBE_W: f32 = 219.0;
const STATE_W: f32 = 77.0;
const STATE_LEAST: f32 = 64.0;

impl Build<'_> {
  fn area(&self, id: impl std::hash::Hash + std::fmt::Debug, at: Pos2, order: Order) -> egui::Area {
    egui::Area::new(Id::unique(id)).fixed_pos(at).order(order).constrain(false).interactable(true)
  }

  fn control(&mut self, r: &egui::Response, label: &str, command: Command) {
    let enabled = r.enabled();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    self.out.controls.push(Control { label: label.to_string(), rect: r.rect, command: command.clone() });
    if r.clicked() {
      self.out.intents.push(command);
    }
  }

  fn icon(&mut self, name: &str) -> Option<Icon> {
    self.icons.get(&self.ctx, name)
  }

  /// [`Build::icon`] drawn `side` points a side.
  fn icon_at(&mut self, name: &str, side: f32) -> Option<Icon> {
    self.icons.get_at(&self.ctx, name, side)
  }

  /// An icon button: its action's label for its name, its key in its tip.
  fn icon_button(&mut self, ui: &mut Ui, b: Btn<'_>) -> egui::Response {
    let Btn { icon, label, key, on, enabled, command } = b;
    let tint = if on { Ink::accent() } else { Ink::ink() };
    let img = self.icon(icon).map(|t| t.image(SIDE).tint(tint));
    let btn = match img {
      Some(i) => egui::Button::image(i),
      None => egui::Button::new(label.chars().next().map(String::from).unwrap_or_default()),
    }
    .selected(on)
    .min_size(vec2(26.0, 26.0));
    let ok = enabled.is_ok();
    let mut r = ui.add_enabled(ok, btn);
    let tip = match (&enabled, key) {
      (Err(why), _) => format!("{label}: {why}"),
      (Ok(()), Some(k)) => format!("{label}  {k}"),
      (Ok(()), None) => label.to_string(),
    };
    r = if ok { r.on_hover_text(tip) } else { r.on_disabled_hover_text(tip) };
    self.control(&r, label, command);
    r
  }

  /// A slot for a number the renderer writes, `chars` digits wide.
  fn slot(&mut self, ui: &mut Ui, slot: Slot, face: FaceId, chars: usize, color: Color32) -> Rect {
    let f = &self.out.faces[face as usize];
    let size = vec2(f.digits(chars), f.height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot }));
    let align = if matches!(slot, Slot::Generation) { Align::Min } else { Align::Max };
    self.out.slots.push(SlotPlace { slot, rect, face, color, align, nums: None });
    rect
  }

  // ---- the universe ---------------------------------------------------------------------

  fn universe(&mut self, _ui: &mut Ui) {
    let size = self.scene.size;
    let scene = self.scene;
    let inner = self.area("universe", Pos2::ZERO, Order::Background).show(&self.ctx.clone(), |ui| {
      let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
      ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, CellsCallback));
      // (in a visual's corner it is not the window's: `Build::corner`)
      if scene.layout.corner.is_some() {
        return resp;
      }
      resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The universe"));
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
    let r = ui.interact(c.cells, Id::unique("corner"), Sense::click_and_drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "The universe"));
    ui.painter().with_clip_rect(c.cells).add(egui_wgpu::Callback::new_paint_callback(c.cells, CornerCallback));
    self.universe_input(&r);
    let b = crate::compose::vis::corner_button(c.head);
    let label = format!("Put {} and the universe back", p.id.name());
    let resp = ui.interact(b, Id::unique("corner back"), Sense::click()).on_hover_text(format!("{label}  F M"));
    let over = resp.hovered();
    ui.painter().rect_filled(b, 0.0, Ink::chrome().gamma_multiply(theme::strength(if over { "--k-s4" } else { "--k-s2" })));
    if let Some(t) = self.icon_at("focus", 12.0) {
      t.image(12.0).tint(if over { Ink::ink() } else { Ink::ink3() }).paint_at(ui, Rect::from_center_size(b.center(), vec2(12.0, 12.0)));
    }
    self.control(&resp, &label, Command::Panel(PanelCmd::Back(p.id)));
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
  /// place, a drag moves the view, the wheel zooms, the right button opens the palette.
  fn universe_input(&mut self, r: &egui::Response) {
    if self.scene.pointer_off {
      return;
    }
    if r.clicked() {
      if let Some(p) = r.interact_pointer_pos() {
        self.out.intents.push(Command::Pointer(PointerCmd::Click(p)));
      }
    }
    if r.secondary_clicked() {
      if let Some(p) = r.interact_pointer_pos() {
        self.out.intents.push(Command::Pointer(PointerCmd::Right(p)));
      }
    }
    if r.dragged() {
      let d = r.drag_delta();
      if d != Vec2::ZERO {
        self.out.intents.push(Command::Pointer(PointerCmd::Drag(d)));
      }
    }
    if r.hovered() {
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

  // ---- the top strip ----------------------------------------------------------------------

  /// The top strip as the main window's drawing has it (`.win .top`): on a float plate as wide as
  /// the window, the universe blurred under it as under every panel, the rulers' line its lower
  /// edge; the program's name and the menus at its left, the
  /// tools in its middle, the palette's field and the file's name at its right, Windows' three
  /// buttons at its right end. Dragging it where nothing else is moves the window.
  fn strip(&mut self) {
    let s = self.scene;
    let rect = s.layout.strip_rect;
    let ctx = self.ctx.clone();
    self.area("strip", Pos2::ZERO, Order::Middle).show(&ctx, |ui| {
      ui.set_min_size(rect.size());
      crate::compose::kit::float_plate(ui.painter(), rect, false, false, false);
      // dragging the strip moves the window, as Windows' title bar does
      let drag = ui.interact(rect, Id::unique("strip drag"), Sense::click_and_drag());
      if drag.drag_started() {
        self.out.intents.push(Command::Window(Request::DragWindow));
      }
      if drag.double_clicked() {
        self.out.intents.push(Command::Window(Request::MaximizeToggle));
      }
      let mid = rect.center().y;
      // the program's name, 24 in; 14 after it the menus (`.win .top`: padding 24, gap 14)
      let mut x = 24.0 + self.brand(ui, pos2(24.0, mid)) + 14.0;
      let menus = s.menus.clone();
      if s.layout.strip.menu_button {
        self.menu_title(ui, x, "Menus", |b, ui| {
          for (name, rows) in &menus {
            ui.menu_button(name, |ui| b.menu_rows(ui, rows));
          }
        });
      } else {
        for (name, rows) in &menus {
          x = self.menu_title(ui, x, name, |b, ui| b.menu_rows(ui, rows));
        }
      }
      self.tools(ui);
      // the right end, from the right: Windows' buttons, the file's name, the palette's field, and
      // before it the line of what runs in the background
      self.window_buttons(ui, rect);
      let mut right = rect.max.x - RIGHT_W;
      if s.layout.strip.file_name {
        // (as much of it as leaves the field, and the line before it, clear of the tools)
        use crate::layout::{tools_width, BACKGROUND_W, FIELD_W, STRIP_GAP};
        let strip = &s.layout.strip;
        let end = if strip.tool_kinds > 0 { strip.tools_x + tools_width(strip.tool_kinds) } else { x };
        let line = if strip.background { 20.0 + BACKGROUND_W } else { 0.0 };
        right = self.file_name(ui, right, mid, right - 20.0 - FIELD_W - line - STRIP_GAP - end) - 20.0;
      }
      let field = self.palette_field(ui, right, mid);
      self.field = Some(field);
      if s.layout.strip.background {
        self.background_line(ui, field.min.x - 20.0, mid);
      }
      self.corners(ui);
    });
  }

  /// The program's name with its left at `at.x`, on the strip's middle: Rajdhani Bold at the
  /// label's size in the ink, letter-spaced .16 em, on a line of 1.2 (`.win .top .brand`). Its
  /// width as CSS counts it, the spacing after its last letter in it.
  fn brand(&mut self, ui: &Ui, at: Pos2) -> f32 {
    let size = theme::size("--k-t-label");
    let font = egui::FontId::new(size, theme::bold());
    let spacing = 0.16 * size;
    let plain = ui.painter().layout_no_wrap("GHL".to_string(), font.clone(), Ink::ink()).size().x;
    let mut job = egui::text::LayoutJob::default();
    for ch in "GHL".chars() {
      job.append(&ch.to_string(), 0.0, egui::TextFormat { font_id: font.clone(), color: Ink::ink(), extra_letter_spacing: spacing, ..Default::default() });
    }
    set_line(ui.painter(), at.x, Align::Min, (at.y, size * 1.2), job);
    plain + 3.0 * spacing
  }

  /// A menu's title (`.k-menu > span`): 28 high on the strip's middle, 10 either side of its name
  /// (Rajdhani Medium at the label's size in the ink, on a line of 1); while its menu is open the
  /// chrome at 30 % under it and its name in the glow (`.is-on`). A click opens its menu under it,
  /// with `rows` in it. Where it ends.
  fn menu_title(&mut self, ui: &mut Ui, x: f32, name: &str, rows: impl FnOnce(&mut Self, &mut Ui)) -> f32 {
    let font = theme::kit_font("--k-t-label");
    let job = |c: Color32| egui::text::LayoutJob::simple_singleline(name.to_string(), font.clone(), c);
    let mid = STRIP / 2.0;
    let r = Rect::from_min_size(pos2(x, mid - 14.0), vec2(line::width(ui.painter(), &job(Ink::ink())) + 20.0, 28.0));
    let resp = ui.interact(r, Id::unique(("menu", name)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let menu = egui::Popup::menu(&resp);
    let open = menu.is_open();
    if open {
      ui.painter().rect_filled(r, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s4")));
    }
    set_line(ui.painter(), r.min.x + 10.0, Align::Min, (mid, font.size), job(if open { Ink::glow() } else { Ink::ink() }));
    menu.show(|ui| rows(self, ui));
    // a menu's title is a control: its hint letters show its rows in the palette
    self.out.controls.push(Control { label: name.to_string(), rect: r, command: Command::Menu(name.to_string()) });
    r.max.x
  }

  /// The tools (`.k-tools`), from the layout's place: each a square of 32 six under the strip's
  /// top, its upper right corner cut by 8, its icon of 24 in its middle (`.k-tool`); the chrome at
  /// 15 % under the glow, a switch that is on the hot colour under the ground's, one that cannot
  /// run now the chrome at 5 % under the third ink. Between two kinds a hairline of the second
  /// chrome at 70 %, 20 high (`.k-sep`). Resting on one shows its tip under the strip.
  fn tools(&mut self, ui: &mut Ui) {
    let s = self.scene;
    let tools = s.tools.clone();
    let x0 = s.layout.strip.tools_x;
    let mid = STRIP / 2.0;
    for (i, t) in tools.iter().enumerate() {
      let x = x0 + i as f32 * (TOOL_W + TOOL_GAP) + t.kind as f32 * SEP_W;
      if i > 0 && tools[i - 1].kind != t.kind {
        // 7 after the gap that follows the kind's last tool
        ui.painter().rect_filled(Rect::from_min_size(pos2(x - TOOL_GAP - 8.0, mid - 10.0), vec2(1.0, 20.0)), 0.0, theme::at(Ink::chrome2(), 0.7));
      }
      let r = Rect::from_min_size(pos2(x, mid - TOOL_W / 2.0), vec2(TOOL_W, TOOL_W));
      let ok = t.enabled.is_ok();
      let on = t.on == Some(true);
      let label = if t.action == "run.play" && t.icon == "pause" { "Pause".to_string() } else { t.label.clone() };
      let id = Id::unique(("tool", t.action.as_str()));
      let resp = if ok { ui.interact(r, id, Sense::click()) } else { ui.add_enabled_ui(false, |ui| ui.interact(r, id, Sense::hover())).inner };
      let (fill, ink) = if !ok {
        (theme::at(Ink::chrome(), theme::strength("--k-s1")), Ink::ink3())
      } else if on {
        (Ink::hot(), Ink::bg())
      } else {
        (theme::at(Ink::chrome(), theme::strength(if resp.hovered() { "--k-s4" } else { "--k-s3" })), Ink::glow())
      };
      let cut = 8.0;
      let poly = vec![r.min, pos2(r.max.x - cut, r.min.y), pos2(r.max.x, r.min.y + cut), r.max, pos2(r.min.x, r.max.y)];
      ui.painter().add(egui::Shape::convex_polygon(poly, fill, Stroke::NONE));
      self.icon_crisp(ui, &t.icon, r.min + vec2(4.0, 4.0), 24.0, ink);
      self.tip(&resp, x.floor() + 8.0, &label, t.key.as_deref(), t.status.as_deref(), t.rate);
      self.control(&resp, &label, Command::act(&t.action));
    }
  }

  /// A control's tip (`.k-tip`), while egui would show one for `resp` (after the pointer has
  /// rested on it, and as long as it stays; a tool that cannot run shows its own too), hung from
  /// the strip's lower edge at `x`: the ground's colour with the chrome at 30 % over it, a hairline
  /// of the glow along its top, 9 14 10 12 in (top, right, bottom, left); the control's name and
  /// its key on a line of 1.1 (600 at the label's size in the ink, the key in its brackets,
  /// `.k-key`, 12 after it); under them, 5 lower, `status` (500 at the body's size in the second
  /// ink, on a line of 1.25), and after it, where `rate`, the rate had ([`Slot::TipRate`]).
  #[allow(clippy::too_many_arguments)]
  fn tip(&mut self, resp: &egui::Response, x: f32, label: &str, key: Option<&str>, status: Option<&str>, rate: bool) {
    // egui's tooltip, for when to show it and for a reader of the screen (the name and the key,
    // two apart, as egui's own tip was named), with nothing of its own drawn
    let named = match key {
      Some(k) => format!("{label}  {k}"),
      None => label.to_string(),
    };
    let mut tooltip = if resp.enabled() { egui::Tooltip::for_enabled(resp) } else { egui::Tooltip::for_disabled(resp) };
    tooltip.popup = tooltip.popup.frame(egui::Frame::NONE);
    let shown = tooltip.show(|ui| {
      let (_, r) = ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
      r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Tooltip, true, &named));
      if let Some(t) = status {
        let (_, r) = ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, t));
      }
    });
    if shown.is_none() {
      return;
    }
    let ctx = self.ctx.clone();
    let size = self.scene.layout.size;
    let label_size = theme::size("--k-t-label");
    let body = theme::size("--k-t-body");
    let name_font = egui::FontId::new(label_size, theme::semibold());
    let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("tool tip")));
    let name = p.layout_no_wrap(label.to_string(), name_font, Ink::ink());
    let keys = key.map(|k| p.layout_job(key_job(k, body)));
    // (its numbers in the numbers' face, as the drawing's `.k-n`)
    let line = status.map(|t| p.layout_job(theme::job(&if rate { format!("{t} · ") } else { t.to_string() }, theme::kit_font("--k-t-body"), Ink::ink2())));
    // the rate's room: its words with three significant digits and its power of ten, of as many
    // digits as the rate's now (its digits are all as wide)
    let face = self.out.faces[FaceId::VisBody as usize].clone();
    let rate_w = if rate {
      let e = crate::app::scene::dial_figure(self.scene.rate).1.unwrap_or(1);
      let words = format!("0.00 × 10{} generations a second had", e.unsigned_abs());
      // as the renderer sets them: the numbers in theirs, the words in the body's face
      let num = &self.out.faces[FaceId::VisBodyNum as usize];
      words.chars().map(|c| if c.is_ascii_digit() || c == '.' { num.digits(1) } else { face.glyph(c).map_or(num.digits(1), |g| g.advance) }).sum::<f32>().ceil() + 1.0
    } else {
      0.0
    };
    let row1 = name.size().x + keys.as_ref().map_or(0.0, |k| 12.0 + k.size().x);
    let row2 = line.as_ref().map_or(0.0, |l| l.size().x) + rate_w;
    let w = (12.0 + row1.max(row2) + 14.0).round();
    let h1 = label_size * 1.1;
    let h = 9.0 + h1 + if line.is_some() || rate { 5.0 + body * 1.25 } else { 0.0 } + 10.0;
    let x = x.min(size.x - w - 4.0).max(0.0);
    let r = Rect::from_min_size(pos2(x, STRIP), vec2(w, h));
    p.rect_filled(r, 0.0, Ink::bg());
    p.rect_filled(r, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s4")));
    p.rect_filled(Rect::from_min_size(r.min, vec2(w, 1.0)), 0.0, Ink::glow());
    // the name and the key on one baseline, the name's line centred in its line box
    let top = css_top(&name, r.min.y + 9.0 + h1 / 2.0, h1);
    let base = top + name.rows.first().and_then(|rw| rw.row.glyphs.first()).map_or(label_size * 0.8, |g| g.pos.y);
    let nw = name.size().x;
    p.galley(pos2(r.min.x + 12.0, top), name, Ink::ink());
    if let Some(k) = keys {
      let kb = k.rows.first().and_then(|rw| rw.row.glyphs.first()).map_or(body * 0.8, |g| g.pos.y);
      p.galley(pos2(r.min.x + 12.0 + nw + 12.0, base - kb), k, Ink::glow());
    }
    let mid2 = r.min.y + 9.0 + h1 + 5.0 + body * 1.25 / 2.0;
    let mut lx = r.min.x + 12.0;
    if let Some(l) = line {
      let t2 = css_top(&l, mid2, body * 1.25);
      lx += l.size().x;
      p.galley(pos2(r.min.x + 12.0, t2), l, Ink::ink2());
    }
    if rate {
      let rect = Rect::from_min_size(pos2(lx, mid2 - face.height / 2.0), vec2(rate_w, face.height));
      p.add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot: Slot::TipRate }));
      self.out.slots.push(SlotPlace { slot: Slot::TipRate, rect, face: FaceId::VisBody, color: Ink::ink2(), align: Align::Min, nums: Some(FaceId::VisBodyNum) });
    }
  }

  /// A tip of the dial's (`.k-tip`, as [`Build::tip`] draws one), while egui would show one for
  /// `resp`: its name (a power of two raised, as the scale's names), and under it `body`, hung
  /// from the pointer clear of the dial's figure about `c`: above the pointer over the dial's upper
  /// half, under it over the lower (`probe.dial-hover`).
  fn dial_tip(&mut self, resp: &egui::Response, label: &str, body: Option<&str>, c: Pos2) {
    let mut tooltip = egui::Tooltip::for_enabled(resp);
    tooltip.popup = tooltip.popup.frame(egui::Frame::NONE);
    let shown = tooltip.show(|ui| {
      let (_, r) = ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
      r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Tooltip, true, label));
      if let Some(t) = body {
        let (_, r) = ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, t));
      }
    });
    let (Some(_), Some(at)) = (shown, self.ctx.pointer_hover_pos()) else { return };
    let size = self.scene.layout.size;
    let label_size = theme::size("--k-t-label");
    let body_size = theme::size("--k-t-body");
    let name_font = egui::FontId::new(label_size, theme::semibold());
    let p = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("dial tip")));
    // the name's width as it is set, measured where nothing is drawn
    let mut quiet = p.clone();
    quiet.set_invisible();
    let nw = svg_text(&quiet, 0.0, 0.0, label, name_font.clone(), Ink::ink(), Align::Min).width();
    let line = body.map(|t| p.layout_job(theme::job(t, theme::kit_font("--k-t-body"), Ink::ink2())));
    let w = (12.0 + nw.max(line.as_ref().map_or(0.0, |l| l.size().x)) + 14.0).round();
    let h1 = label_size * 1.1;
    let h = 9.0 + h1 + if line.is_some() { 5.0 + body_size * 1.25 } else { 0.0 } + 10.0;
    let min = if at.y < c.y { pos2(at.x + 12.0, at.y - 8.0 - h) } else { pos2(at.x + 12.0, at.y + 16.0) };
    let min = pos2(min.x.min(size.x - w - 4.0).max(0.0), min.y.min(size.y - h - 4.0).max(0.0));
    let ppp = self.ctx.pixels_per_point();
    let r = Rect::from_min_size(((min.to_vec2() * ppp).round() / ppp).to_pos2(), vec2(w, h));
    p.rect_filled(r, 0.0, Ink::bg());
    p.rect_filled(r, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s4")));
    p.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 1.0)), 0.0, Ink::glow());
    // the name on its line's baseline, set as the scale's names are
    let base = line::base(&name_font, r.min.y + 9.0, h1, ppp);
    svg_text(&p, r.min.x + 12.0, base, label, name_font, Ink::ink(), Align::Min);
    if let Some(l) = line {
      let t2 = css_top(&l, r.min.y + 9.0 + h1 + 5.0 + body_size * 1.25 / 2.0, body_size * 1.25);
      p.galley(pos2(r.min.x + 12.0, t2), l, Ink::ink2());
    }
  }

  /// Windows' three buttons (`svg.winbtn`, 140 wide at the strip's right end): minimize, maximize
  /// or restore, quit, each a drawing of one pixel's line in the second chrome.
  fn window_buttons(&mut self, ui: &mut Ui, strip: Rect) {
    let x0 = strip.max.x - WINDOW_BUTTONS_W;
    let third = WINDOW_BUTTONS_W / 3.0;
    let buttons = [
      ("Minimize the window", None, Command::Window(Request::Minimize)),
      ("Maximize or restore the window", None, Command::Window(Request::MaximizeToggle)),
      ("Quit", Some("Ctrl+Q"), Command::act("frame.quit")),
    ];
    for (i, (label, key, cmd)) in buttons.into_iter().enumerate() {
      let r = Rect::from_min_size(pos2(x0 + i as f32 * third, 0.0), vec2(third, STRIP));
      let resp = ui.interact(r, Id::unique(("window button", i)), Sense::click());
      if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s3")));
      }
      self.tip(&resp, r.min.x + 8.0, label, key, None, false);
      self.control(&resp, label, cmd);
    }
    let p = ui.painter();
    let line = Stroke::new(1.0, Ink::chrome2());
    p.line_segment([pos2(x0 + 20.5, 22.5), pos2(x0 + 31.5, 22.5)], line);
    p.rect_stroke(Rect::from_min_max(pos2(x0 + 64.5, 14.5), pos2(x0 + 74.5, 24.5)), 0.0, line, StrokeKind::Middle);
    p.line_segment([pos2(x0 + 108.5, 14.5), pos2(x0 + 118.5, 24.5)], line);
    p.line_segment([pos2(x0 + 118.5, 14.5), pos2(x0 + 108.5, 24.5)], line);
  }

  /// The file's name (`.k-file`: Cascadia Mono at 11.5 points in the second holo blue, on a line of
  /// 1.2), ending at `right` on the strip's middle; one longer than `room` is cut short, the whole of it
  /// in its tip. Where it begins.
  fn file_name(&mut self, ui: &mut Ui, right: f32, mid: f32, room: f32) -> f32 {
    let font = egui::FontId::new(11.5, egui::FontFamily::Monospace);
    let job = one_line(ui.painter(), &self.scene.title, &font, Ink::holo2(), room);
    let cut = job.text != self.scene.title;
    let r = set_line(ui.painter(), right, Align::Max, (mid, font.size * 1.2), job);
    if cut {
      ui.interact(r, Id::unique("file name"), Sense::hover()).on_hover_text(&self.scene.title);
    }
    r.min.x
  }

  /// The palette's field (`.k-field.is-strong.pal`), ending at `right`: 23 high on the strip's
  /// middle (its top on a whole pixel, as the drawing's fill is), the chrome at 30 % with its upper
  /// right corner cut by 6; 12 in, the search icon of 16, then 10 apart the action's name (500 at
  /// the body's size in the ink) and its key in brackets (`.k-key`). While the palette is open,
  /// what is typed in it instead of the name. Its rectangle.
  fn palette_field(&mut self, ui: &mut Ui, right: f32, mid: f32) -> Rect {
    let s = self.scene;
    let body = theme::size("--k-t-body");
    let typed = match &s.palette {
      Some((_, t, ..)) if !t.is_empty() => Some(t.clone()),
      _ => None,
    };
    let text = typed.clone().unwrap_or_else(|| "Find a command".to_string());
    let g = ui.painter().layout_no_wrap(text, theme::kit_font("--k-t-body"), Ink::ink());
    let k = ui.painter().layout_job(key_job("Ctrl+K", body));
    // as wide as the layout has it, its name's or what is typed's room between the icon and the key
    let w = crate::layout::FIELD_W;
    let room = w - 12.0 - 16.0 - 10.0 - 10.0 - k.size().x - 12.0;
    let r = Rect::from_min_max(pos2(right - w, (mid - 11.5).round()), pos2(right, mid + 11.5));
    let resp = ui.interact(r, Id::unique("palette field"), Sense::click());
    let p = ui.painter();
    let cut = 6.0;
    let edge = mid - 11.5;
    let poly = vec![r.min, pos2(r.max.x - cut + (r.min.y - edge), r.min.y), pos2(r.max.x, edge + cut), r.max, pos2(r.min.x, r.max.y)];
    p.add(egui::Shape::convex_polygon(poly, theme::at(Ink::chrome(), theme::strength("--k-s4")), Stroke::NONE));
    self.icon_crisp(ui, "search", pos2(r.min.x + 12.0, mid - 8.0), 16.0, Ink::ink());
    let p = ui.painter();
    let tx = r.min.x + 38.0;
    // what is typed past its room shows its end, the caret after it
    let gw = g.size().x.min(room);
    let shift = (g.size().x - room).max(0.0);
    let clip = Rect::from_min_max(pos2(tx, r.min.y), pos2(tx + room + 2.0, r.max.y));
    p.with_clip_rect(clip).galley(pos2(tx - shift, css_top(&g, mid, body)), g, Ink::ink());
    if typed.is_some() {
      p.rect_filled(Rect::from_min_size(pos2(tx + gw + 1.0, mid - 6.0), vec2(1.0, 12.0)), 0.0, Ink::accent());
    }
    let kt = css_top(&k, mid, body);
    p.galley(pos2(tx + room + 10.0, kt), k, Ink::glow());
    self.control(&resp, "Find a command", Command::act("keys.palette"));
    r
  }

  /// What the engines do in the background (`frame.background`), ending at `right`: a line the
  /// renderer writes at every frame, empty while nothing runs, so that it never has the strip built
  /// again, and the spinner 3 before it.
  fn background_line(&mut self, ui: &Ui, right: f32, mid: f32) {
    let face = self.out.faces[FaceId::Num as usize].clone();
    let chars = ((crate::layout::BACKGROUND_W - 12.0) / face.digits(1)).floor() as usize;
    let w = face.digits(chars);
    let rect = Rect::from_min_size(pos2(right - w, mid - face.height / 2.0), vec2(w, face.height));
    self.slot_at(ui, rect, Slot::Background, FaceId::Num, Ink::ink2(), Align::Min);
    let spin = Rect::from_center_size(pos2(rect.min.x - 7.5, mid), vec2(9.0, 9.0));
    self.slot_at(ui, spin, Slot::Spin, FaceId::Num, Ink::hot(), Align::Min);
    let r = ui.interact(rect.union(spin), Id::unique("background"), Sense::hover()).on_hover_text(BACKGROUND_ABOUT);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "What the engines are doing in the background"));
  }

  /// The screen's corners (`.k-corner`, the second chrome): a right triangle of the cut's size in
  /// the upper right corner under the strip, and one in the lower right corner; the lower left
  /// corner is the console's.
  fn corners(&mut self, ui: &Ui) {
    let size = self.scene.layout.size;
    let c = theme::size("--k-cut");
    let p = ui.painter();
    let top = STRIP + 2.0;
    p.add(egui::Shape::convex_polygon(vec![pos2(size.x - c, top), pos2(size.x, top), pos2(size.x, top + c)], Ink::chrome2(), Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![pos2(size.x, size.y - c), pos2(size.x, size.y), pos2(size.x - c, size.y)], Ink::chrome2(), Stroke::NONE));
  }

  /// An icon `side` points a side, its top left at `at`, drawn as a browser draws it there: where
  /// `at` falls between device pixels, rasterized that far into its pixels, so that its strokes on
  /// the 24-unit grid land where the drawing's do.
  fn icon_crisp(&mut self, ui: &Ui, name: &str, at: Pos2, side: f32, tint: Color32) {
    let ppp = self.ctx.pixels_per_point();
    let (dx, dy) = (at.x * ppp, at.y * ppp);
    if let Some((t, px)) = self.icons.get_at_offset(&self.ctx, name, side, dx - dx.floor(), dy - dy.floor()) {
      let r = Rect::from_min_size(pos2(dx.floor() / ppp, dy.floor() / ppp), vec2(px as f32 / ppp, px as f32 / ppp));
      t.paint(ui.painter(), r, tint);
    }
  }

  fn menu_rows(&mut self, ui: &mut Ui, rows: &[crate::app::scene::MenuRow]) {
    ui.set_min_width(340.0);
    for r in rows {
      let key = r.key.clone().unwrap_or_default();
      let label = match (&r.enabled, r.on) {
        (Err(why), _) => format!("{}   ({why})", r.label),
        (Ok(()), Some(true)) => format!("{}   (on)", r.label),
        _ => r.label.clone(),
      };
      let img = self.icon(&r.icon).map(|t| t.image(SIDE).tint(Ink::ink()));
      let text = theme::job(&label, theme::body(), Ink::ink());
      let mut btn = match img {
        Some(i) => egui::Button::image_and_text(i, text),
        None => egui::Button::new(text),
      };
      btn = btn.shortcut_text(theme::job(&key, theme::mono(), Ink::ink2())).min_size(vec2(ui.available_width(), 22.0));
      let resp = ui.add_enabled(r.enabled.is_ok(), btn);
      let clicked = resp.clicked();
      let enabled = r.enabled.is_ok();
      let rl = r.label.clone();
      resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, &rl));
      self.out.controls.push(Control { label: r.label.clone(), rect: resp.rect, command: Command::act(&r.action) });
      if clicked {
        self.out.intents.push(Command::act(&r.action));
        ui.close();
      }
    }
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
      let sense = if p.shown == Shown::Max { Sense::click() } else { Sense::click_and_drag() };
      let grip = ui.interact(head, Id::unique(("grip", p.id)), sense);
      grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TitleBar, p.shown != Shown::Max, format!("Move {name}")));
      self.drag_intents(&grip, p.id, Edges::MOVE);
      // (drawn under its head alone, a visual's body takes a click of its own)
      let body = (above > 0.0).then(|| ui.interact(rect, Id::unique(("marks", p.id)), Sense::click()));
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

  /// Whether a panel wears the focus mark ([`crate::app::App::focus_mark`]).
  fn has_focus(&self, id: PanelId) -> bool {
    self.scene.focus_mark == Some(Focus::Panel(id))
  }

  /// A panel's float plate, cut at two corners, with its bar: `bar`, or while the panel has the focus
  /// the warm one at its left, as the drawing's instrument in use has it (`.k-bar-l.k-bar-hot`). One
  /// plate has a warm bar at a time: `bar` is a warm one's own only while no panel has the focus. A window
  /// without a bar (the Rules window) shows its focus as the palette does, by the caret in its field; as its
  /// head alone it has none, and wears the bar.
  fn plate(&mut self, ui: &Ui, id: PanelId, r: Rect, bar: Bar) {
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

  /// What a panel shows: each draws its own plate and head, as the main window's drawing has
  /// them, and the readout has neither.
  fn content(&mut self, ui: &mut Ui, p: &PanelBox) {
    let area = p.rect;
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(ELayout::top_down(Align::Min)));
    // (a visual drawn on no plate draws its head over its top edge and its key under its foot)
    let above = p.vis_above();
    let clip = if above > 0.0 { Rect::from_min_max(pos2(area.min.x, area.min.y - above), pos2(area.max.x, area.max.y + crate::vis::BELOW)) } else { area };
    cui.set_clip_rect(clip);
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

  /// A slot in a face, `chars` digits wide, written from `align`.
  fn slot_in(&mut self, ui: &mut Ui, slot: Slot, face: FaceId, chars: usize, color: Color32, align: Align) -> Rect {
    let f = &self.out.faces[face as usize];
    let size = vec2(f.digits(chars).min(ui.available_width().max(8.0)), f.height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot }));
    self.out.slots.push(SlotPlace { slot, rect, face, color, align, nums: None });
    rect
  }

  /// A slot at a rectangle of its own.
  fn slot_at(&mut self, ui: &Ui, rect: Rect, slot: Slot, face: FaceId, color: Color32, align: Align) {
    self.slot_nums(ui, rect, slot, face, None, color, align);
  }

  /// [`Build::slot_at`] with the numbers among its words in `nums`.
  #[allow(clippy::too_many_arguments)]
  fn slot_nums(&mut self, ui: &Ui, rect: Rect, slot: Slot, face: FaceId, nums: Option<FaceId>, color: Color32, align: Align) {
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot }));
    self.out.slots.push(SlotPlace { slot, rect, face, color, align, nums });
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

  /// A slot as wide as what is left of the line and `lines` lines high: its text wraps at spaces.
  fn tall_slot(&mut self, ui: &mut Ui, slot: Slot, lines: usize, color: Color32) -> Rect {
    let f = &self.out.faces[FaceId::Num as usize];
    let size = vec2(ui.available_width().max(8.0), f.height * lines.max(1) as f32);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, SlotCallback { slot }));
    self.out.slots.push(SlotPlace { slot, rect, face: FaceId::Num, color, align: Align::Min, nums: None });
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

  /// A button that hands the reading on screen to the clipboard (`probe.copy`).
  fn copy_button(&mut self, ui: &mut Ui) {
    self.icon_button(ui, Btn { icon: "copy", label: "Copy the reading", key: Some("Ctrl+C"), on: false, enabled: Ok(()), command: Command::act("probe.copy") });
  }

  /// The inside of a plate (`.k-panel`: 14 16 14 20).
  fn inside(r: Rect) -> Rect {
    Rect::from_min_max(pos2(r.min.x + 20.0, r.min.y + 14.0), pos2(r.max.x - 16.0, r.max.y - 14.0))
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
    let more = if step >= 2 { 3.0 * self.out.faces[FaceId::Num as usize].height + 12.0 } else { 0.0 };
    let h = (cui.available_height() - more).max(60.0);
    let (chart, _) = cui.allocate_exact_size(vec2(cui.available_width(), h), Sense::hover());
    self.frame_chart(&cui, chart);
    if step >= 2 {
      cui.add_space(12.0);
      self.slot_in(&mut cui, Slot::FrameStat(1), FaceId::Num, 24, Ink::ink2(), Align::Min);
      let w = cui.available_width();
      let (r, _) = cui.allocate_exact_size(vec2(w, self.out.faces[FaceId::Num as usize].height), Sense::hover());
      self.slot_at(&cui, r, Slot::FrameStat(4), FaceId::Num, Ink::ink2(), Align::Min);
      let (r, _) = cui.allocate_exact_size(vec2(w, self.out.faces[FaceId::Num as usize].height), Sense::hover());
      self.slot_at(&cui, r, Slot::FrameStat(5), FaceId::Num, Ink::ink3(), Align::Min);
    }
  }

  /// The frames' chart (`.k-stage`): the frame's interval and twice it as dashed lines with their
  /// ms at the left, a bar a frame to the right of them, drawn by the renderer (`Slot::Strip`).
  fn frame_chart(&mut self, ui: &Ui, chart: Rect) {
    let p = ui.painter();
    let interval = self.scene.frame_ms;
    let (x0, y1) = (chart.min.x + 34.0, chart.max.y - 4.0);
    let per_ms = (chart.height() - 14.0) / (2.0 * interval);
    for k in [1.0f32, 2.0] {
      let y = (y1 - k * interval * per_ms).round() + 0.5;
      // dashed: 2 on, 4 off, the chrome at 28 %
      let mut x = x0;
      while x < chart.max.x {
        p.line_segment([pos2(x, y), pos2((x + 2.0).min(chart.max.x), y)], Stroke::new(1.0, theme::at(Ink::chrome(), 0.28)));
        x += 6.0;
      }
      let ms = k * interval;
      let label = if (ms - ms.round()).abs() < 0.05 { format!("{ms:.0} ms") } else { format!("{ms:.1} ms") };
      svg_text(p, x0 - 6.0, y1 - ms * per_ms + 3.5, &label, theme::kit_cap(), Ink::ink3(), Align::Max);
    }
    // the bars stand on the base line, as tall as twice the interval at the upper line
    let bars = Rect::from_min_max(pos2(x0, y1 - 2.0 * interval * per_ms), pos2(chart.max.x, y1));
    self.slot_at(ui, bars, Slot::Strip, FaceId::Num, Ink::holo2(), Align::Min);
  }

  /// The run's instruments (`probe.hud`): on a float plate, the tag head and a row a reading: as
  /// many of the readings as the height holds, at its smallest who holds the state alone (who
  /// holds the state first, then the rates, the rest in their order), shown in their order, never
  /// a row cut; where the height is left after them all, the generations a second of the last
  /// minute as a chart.
  fn engines_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    if step == 0 {
      self.engine_rows(ui, rect);
      return;
    }
    self.plate(ui, PanelId::Engines, rect, Bar::Right);
    let inner = Self::inside(rect);
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut cui, "cpu", "Engines");
    cui.add_space(6.0);
    let names = self.scene.instruments.clone();
    // the names' column as wide as the widest name, up to two fifths of the width; narrower than
    // 260 points, each name over its value, which then has the whole width and three lines
    let w = cui.available_width();
    let stacked = w < 260.0;
    let widest = names.iter().map(|n| cui.painter().layout_job(theme::job(n, theme::cap(), Ink::ink3())).size().x).fold(0.0f32, f32::max);
    let name_w = (widest + 10.0).clamp(100.0, (w * 0.4).max(100.0));
    let fh = self.out.faces[FaceId::Num as usize].height;
    let lines = if stacked { 3 } else { 2 };
    let spacing = cui.spacing().item_spacing.y;
    let row = if stacked { 16.0 + 2.0 + spacing } else { 0.0 } + fh * lines as f32 + spacing;
    let buttons = if step >= 1 { 30.0 } else { 0.0 };
    let most = ((cui.available_height() - buttons) / row).floor().max(1.0) as usize;
    let mut order: Vec<usize> = [4usize, 0, 3, 2, 1, 5, 6, 7].into_iter().filter(|&i| i < names.len()).collect();
    order.extend(8..names.len());
    let mut shown: Vec<usize> = order.into_iter().take(most).collect();
    shown.sort_unstable();
    for i in shown {
      if let Some(n) = names.get(i) {
        let slot = if n == crate::app::scene::FRAMES_A_SECOND { Slot::FrameStat(8) } else { Slot::Instrument(i as u8) };
        if stacked {
          cui.add(egui::Label::new(theme::job(n, theme::cap(), Ink::ink3())).truncate());
          cui.add_space(2.0);
          self.tall_slot(&mut cui, slot, lines, Ink::ink());
        } else {
          cui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(name_w, 16.0), ELayout::left_to_right(Align::Center), |ui| {
              ui.set_min_width(name_w);
              ui.add(egui::Label::new(theme::job(n, theme::cap(), Ink::ink3())).truncate());
            });
            self.tall_slot(ui, slot, lines, Ink::ink());
          });
        }
      }
    }
    if step >= 1 {
      cui.horizontal(|ui| {
        self.icon_button(ui, Btn { icon: "flag", label: "Race the engines now", key: Some("X"), on: false, enabled: Ok(()), command: Command::act("probe.race") });
        self.copy_button(ui);
      });
      cui.add_space(14.0);
      let room = cui.available_rect_before_wrap();
      if room.height() >= 96.0 {
        self.rates_chart(&cui, room);
      }
    }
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
      line::cut(&p, &mut words, rect.max.x - 14.0 - wx + 1.0);
      set_line(&p, wx, Align::Min, (mid, body.size * 1.2), words);
      y += 30.0;
    }
  }

  /// The generations a second of the last minute (`Scene::rates`), four samples a second, as bars
  /// across `r` with the newest at the right, on a scale up to the minute's most; the frames a
  /// second as a line over them on a scale of their own; their words and numbers over the chart.
  fn rates_chart(&mut self, ui: &Ui, r: Rect) {
    let rates = &self.scene.rates;
    let p = ui.painter();
    let top_g = rates.iter().map(|x| x.0).fold(0.0f32, f32::max);
    let top_f = rates.iter().map(|x| x.1).fold(0.0f32, f32::max);
    let now = rates.last().copied().unwrap_or((0.0, 0.0));
    let words = format!(
      "generations a second, the last minute: now {}, at most {} · line: frames a second, now {:.0}, at most {:.0}",
      crate::app::values::rate(now.0 as f64),
      crate::app::values::rate(top_g as f64),
      now.1,
      top_f
    );
    let g = p.layout_job(theme::job_wrapped(&words, theme::kit_cap(), Ink::ink2(), r.width()));
    let wh = g.size().y;
    p.galley(r.min, g, Ink::ink2());
    let c = Rect::from_min_max(pos2(r.min.x, r.min.y + wh + 6.0), r.max);
    if c.height() < 24.0 {
      return;
    }
    p.rect_filled(c, 0.0, theme::at(Ink::chrome(), 0.06));
    let n = crate::app::probe::RATES_KEPT;
    let bw = c.width() / n as f32;
    let x0 = c.max.x - rates.len() as f32 * bw;
    for (i, &(gr, _)) in rates.iter().enumerate() {
      if top_g <= 0.0 || gr <= 0.0 {
        continue;
      }
      let h = (gr / top_g * (c.height() - 2.0)).max(1.0);
      let x = x0 + i as f32 * bw;
      p.rect_filled(Rect::from_min_max(pos2(x, c.max.y - h), pos2((x + bw - 1.0).max(x + 1.0), c.max.y)), 0.0, theme::at(Ink::holo2(), 0.85));
    }
    if top_f > 0.0 {
      let pts: Vec<Pos2> = rates.iter().enumerate().map(|(i, &(_, f))| pos2(x0 + (i as f32 + 0.5) * bw, c.max.y - 1.0 - f / top_f * (c.height() - 4.0))).collect();
      p.add(egui::Shape::line(pts, Stroke::new(1.0, Ink::hot())));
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
    let line = theme::kit_font("--k-t-cap");
    let sh = line.size * 1.3;
    let beside = if small.is_empty() { 0.5 } else { 0.0 };
    let h = 12.0 + num + beside + 2.0 + lh + if small.is_empty() { 0.0 } else { 2.0 + sh } + 12.0;
    let r = Rect::from_min_size(at, vec2(w, h));
    crate::compose::kit::readout_box(ui.painter(), r);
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
    if !small.is_empty() {
      self.on_baseline(ui, pos2(r.min.x + 14.0, y + lh + 2.0), sh, small, &line, Ink::ink3());
    }
    h
  }

  /// Under the cursor (`probe.cell`, `probe.tile`, `probe.node`), as the main window's drawing
  /// has it: no plate, a tag head, the cursor and the state with its swatch side by side, the tile
  /// under them; larger, the node as well.
  fn probe_panel(&mut self, ui: &mut Ui, rect: Rect, _step: usize) {
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut cui, "crosshair-2-dot", "Under the cursor");
    // (the cursor is a visual's own: what its mark reads, which the renderer writes)
    if self.scene.reading.is_some() {
      cui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, crate::compose::gpu::ReadsCallback { probe: true }));
      return;
    }
    let w = rect.width();
    let top = rect.min.y + 26.0;
    // the cursor and the state, side by side, eight apart: the state's box as wide as the drawing
    // has it for its swatch and two digits, the cursor's what that leaves; in a panel narrower than
    // the drawing's the state's gives up what lies after its digits, so that the cursor's keeps its room
    let state_w = (STATE_W - (PROBE_W - w).max(0.0)).max(STATE_LEAST);
    let cw = w - state_w - 8.0;
    let h1 = self.readout_at(&cui, pos2(rect.min.x, top), cw, Readout { value: Slot::Probe(0), swatch: false, name: "cursor", small: &[] });
    self.readout_at(&cui, pos2(rect.min.x + cw + 8.0, top), state_w, Readout { value: Slot::Probe(1), swatch: true, name: "state", small: &[] });
    // the rows below as the height holds them, whatever the step (a box with its small line is
    // 78 points tall), and the tile's picture in what is left
    const BOX: f32 = 78.0;
    let t2 = rect.min.y + 100.0f32.max(26.0 + h1 + 10.0);
    if rect.max.y - t2 < BOX {
      return;
    }
    let h2 = self.readout_at(
      &cui,
      pos2(rect.min.x, t2),
      w,
      Readout {
        value: Slot::Probe(3),
        swatch: false,
        name: "tile",
        small: &[ReadoutBit::Num(Slot::Probe(4), 2), ReadoutBit::Text(" of 16 strips stepped · ".into()), ReadoutBit::Num(Slot::Probe(5), 2), ReadoutBit::Text(" changed".into())],
      },
    );
    let mut below = t2 + h2;
    if rect.max.y - (t2 + h2 + 8.0) >= BOX + 38.0 {
      let t3 = t2 + h2 + 8.0;
      let h3 = self.readout_at(&cui, pos2(rect.min.x, t3), w, Readout { value: Slot::Probe(6), swatch: false, name: "node", small: &[ReadoutBit::Num(Slot::Probe(7), 40)] });
      let at = pos2(rect.min.x, t3 + h3 + 8.0);
      let mut b = cui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(at, vec2(w, 30.0))).layout(ELayout::left_to_right(Align::Center)));
      self.copy_button(&mut b);
      below = at.y + 30.0;
    }
    // the tile under the cursor as cells, in the height left
    let room = Rect::from_min_max(pos2(rect.min.x, below + 14.0), rect.max);
    if room.height() >= 96.0 {
      self.tile_picture(&cui, room);
    }
  }

  /// The tile under the cursor (`Scene::tile`) in `r`: its 64 × 64 cells at the most whole points
  /// a cell that fit, in their states' colours on black, centred; the cell under the cursor framed
  /// in the warm colour; at its left its sixteen strips of four rows, lit where stepped in the last
  /// generation and warm where they came out changed; its words under it.
  fn tile_picture(&mut self, ui: &Ui, r: Rect) {
    let Some(t) = self.scene.tile.clone() else { return };
    debug_assert!(ui.max_rect().height() >= crate::app::probe::TILE_FROM, "another tile would not be drawn");
    let p = ui.painter();
    let words = format!("the tile at {}, {}: 64 × 64 cells · its 16 strips at its left: lit, stepped; warm, changed", t.x, t.y);
    let g = p.layout_job(theme::job_wrapped(&words, theme::kit_cap(), Ink::ink3(), r.width()));
    let wh = g.size().y + 6.0;
    // whole points a cell where a point or more fits, else the cells averaged into less
    let fit = (r.width() - 10.0).min(r.height() - wh) / 64.0;
    let side = if fit >= 1.0 { fit.floor() } else { fit };
    if side < 0.75 {
      return;
    }
    let s = 64.0 * side;
    let x0 = r.min.x + ((r.width() - s - 10.0) / 2.0).floor() + 10.0;
    let y0 = r.min.y;
    p.rect_filled(Rect::from_min_size(pos2(x0, y0), vec2(s, s)), 0.0, Color32::BLACK);
    for (i, &c) in t.cells.iter().enumerate() {
      if c == 0 {
        continue;
      }
      let col = t.palette.get(c as usize).map_or(Color32::WHITE, |q| Color32::from_rgb(q[0], q[1], q[2]));
      let (cx, cy) = ((i % 64) as f32, (i / 64) as f32);
      p.rect_filled(Rect::from_min_size(pos2(x0 + cx * side, y0 + cy * side), vec2(side, side)), 0.0, col);
    }
    if let Some((cx, cy)) = t.cursor {
      let (dx, dy) = (cx - t.x, cy - t.y);
      if (0..64).contains(&dx) && (0..64).contains(&dy) {
        let c = Rect::from_min_size(pos2(x0 + dx as f32 * side, y0 + dy as f32 * side), vec2(side, side)).expand(1.0);
        p.rect_stroke(c, 0.0, Stroke::new(1.0, Ink::hot()), egui::StrokeKind::Outside);
      }
    }
    // the strips, four rows each, at the left
    for k in 0..16u16 {
      let (stepped, changed) = t.strips.map_or((false, false), |(a, b)| (a >> k & 1 == 1, b >> k & 1 == 1));
      let col = if changed { Ink::hot() } else if stepped { Ink::holo2() } else { theme::at(Ink::chrome(), 0.18) };
      let y = y0 + k as f32 * 4.0 * side;
      p.rect_filled(Rect::from_min_max(pos2(x0 - 8.0, y + 1.0), pos2(x0 - 4.0, y + 4.0 * side - 1.0)), 0.0, col);
    }
    // (its words centred under it)
    let gx = (x0 - 10.0 + (s + 10.0 - g.size().x) / 2.0).clamp(r.min.x, (r.max.x - g.size().x).max(r.min.x));
    p.galley(pos2(gx, y0 + s + 6.0), g, Ink::ink3());
  }

  /// The console (`vis.lamps`), as the main window's drawing has it: no plate, the head, and the
  /// honeycomb, an island an area of every visual and overlay, outlined, its word in a tag, each
  /// lamp its pictogram in its family's colour, lit with a bar under it; a visual's lamp waits for
  /// its phase. At its smallest the lit lamps alone; maximized, every overlay with its name and what
  /// it costs a frame.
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
    crate::compose::kit::hive_outline(cui.painter(), at, hive, k);
    for t in &hive.tags {
      // (centred in its cells as CSS centres a line: `.k-hive>.k-tag`, a grid's place-items)
      let r = Rect::from_min_size(pos2(at.x + t.x * k, at.y + t.y * k), vec2(t.w * k, 20.0 * k));
      let font = egui::FontId::new(theme::size("--k-t-cap") * k, theme::semibold());
      // (CSS centres the word with the letter-spacing after its last letter, on a line of 1.2 that the cell centres)
      set_line(cui.painter(), r.center().x - font.size * 0.06 / 2.0, Align::Center, (r.center().y, font.size * 1.2), theme::tag_job_at(&t.word, k));
    }
    for h in &hive.lamps {
      let cell = Rect::from_min_size(pos2(at.x + h.x * k, at.y + h.y * k), vec2(20.0, 20.0) * k);
      match c.lamps.iter().find(|l| l.action == Some(h.key.as_str())) {
        Some(l) => {
          // (a lamp is its family's colour, as the drawing has it: the box and the changed cells
          // the results' glow, the nodes and the hits the recursion's pink)
          let f = crate::compose::kit::family_colour(&h.family);
          let l = crate::app::scene::LampScene { colour: [f.r(), f.g(), f.b()], ..l.clone() };
          self.timed_lamp(&cui, cell, 22.0 * k, &l, Some(&h.svg), sc, timed.then_some(th))
        }
        None => {
          let Some(l) = c.visuals.iter().find(|l| l.item == h.key) else { continue };
          self.visual_lamp(&cui, Rect::from_center_size(cell.center(), vec2(20.0, 20.0) * sc).min, h, l, sc);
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
        self.timed_lamp(&cui, cell, step, l, None, sc, timed.then_some(th));
      }
    }
  }

  /// An overlay's lamp in its cell, its pictogram `sc` times the drawing's: with `th`, its cost a
  /// frame under it (`Slot::Cost`, `width` wide), the two in the cell's middle, red past the
  /// frame's budget.
  #[allow(clippy::too_many_arguments)]
  fn timed_lamp(&mut self, ui: &Ui, cell: Rect, width: f32, l: &crate::app::scene::LampScene, svg: Option<&str>, sc: f32, th: Option<f32>) {
    let side = 20.0 * sc;
    let top = cell.center().y - (side + th.unwrap_or(0.0)) / 2.0;
    self.lamp_at(ui, pos2(cell.center().x - side / 2.0, top), l, svg, sc);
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

  /// The legend of the overlays shown (`overlay.legend`): each one's colour, its name, what its
  /// marks stand for and the engine's own line.
  fn legend_rows(&mut self, ui: &mut Ui, c: &crate::app::scene::ConsoleScene) {
    ui.add_space(6.0);
    for (i, (col, name, key, among)) in c.legend.iter().enumerate() {
      let color = Color32::from_rgb(col[0], col[1], col[2]);
      ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, color);
        ui.label(theme::job(name, theme::cap(), Ink::ink()));
      });
      self.defined(ui, key, *among, Ink::ink3());
      let f = &self.out.faces[FaceId::Cap as usize];
      let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), f.height * 2.0), Sense::hover());
      self.slot_at(ui, r, Slot::Legend(i as u8), FaceId::Cap, Ink::ink2(), Align::Min);
    }
  }

  /// Words of the chrome's with the paper's terms in them defined (`vis.terms`): while the pointer is
  /// over the words each term's first use is dotted under, and the one it is on gives its definition
  /// in a tip under it.
  fn defined(&mut self, ui: &mut Ui, text: &str, among: crate::terms::Among, color: Color32) {
    let mut job = theme::job(text, theme::cap(), color);
    job.wrap.max_width = ui.available_width();
    let galley = ui.painter().layout_job(job);
    let (r, words) = ui.allocate_exact_size(galley.size(), Sense::hover());
    words.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    ui.painter().galley(r.min, galley.clone(), color);
    let over = ui.rect_contains_pointer(r);
    let at = |i: usize| galley.pos_from_cursor(egui::text::CCursor::new(text[..i].chars().count()));
    let mut seen: Vec<&str> = Vec::new();
    for (range, term) in crate::terms::find(text, among) {
      // the lines it lies on: a term of two words may be broken between them
      let mut lines: Vec<Rect> = Vec::new();
      for (k, ch) in text[range.clone()].char_indices() {
        let (a, b) = (at(range.start + k), at(range.start + k + ch.len_utf8()));
        let to = if b.min.y > a.min.y + 1.0 { a.min.x } else { b.min.x };
        match lines.last_mut() {
          Some(l) if (l.min.y - a.min.y).abs() < 1.0 => l.max.x = l.max.x.max(to),
          _ => lines.push(Rect::from_min_max(a.min, pos2(to, a.max.y))),
        }
      }
      let first = !seen.contains(&term.name);
      seen.push(term.name);
      for l in lines.iter().map(|l| l.translate(r.min.to_vec2())) {
        if over && first {
          let mut x = l.min.x;
          while x < l.max.x {
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, l.max.y - 1.0), vec2(1.0, 1.0)), 0.0, Ink::chrome2());
            x += 3.0;
          }
        }
        if ui.rect_contains_pointer(l) {
          self.term_tip(l, term);
        }
      }
    }
  }

  /// A term's definition in a tip (`.k-tip`): its name (600 at the label's size) over it, in the body's
  /// size, on the ground with the chrome's fill and a hairline of the glow along its top; under the
  /// word at `at`, or over it where there is no room under it.
  fn term_tip(&mut self, at: Rect, term: &crate::terms::Term) {
    let size = self.scene.layout.size;
    let p = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("term tip")));
    let name = p.layout_no_wrap(term.name.to_string(), egui::FontId::new(theme::size("--k-t-label"), theme::semibold()), Ink::ink());
    let mut job = theme::job(term.means, theme::kit_font("--k-t-body"), Ink::ink2());
    job.wrap.max_width = 300.0;
    let means = p.layout_job(job);
    let (w, h) = (12.0 + name.size().x.max(means.size().x) + 14.0, 9.0 + name.size().y + 4.0 + means.size().y + 10.0);
    let x = at.min.x.min(size.x - w - 4.0).max(4.0);
    let y = if at.max.y + 6.0 + h <= size.y - 4.0 { at.max.y + 6.0 } else { at.min.y - 6.0 - h };
    let r = Rect::from_min_size(pos2(x.round(), y.round()), vec2(w.round(), h.round()));
    p.rect_filled(r, 0.0, Ink::bg());
    p.rect_filled(r, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s4")));
    p.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 1.0)), 0.0, Ink::glow());
    let below = r.min.y + 9.0 + name.size().y + 4.0;
    p.galley(pos2(r.min.x + 12.0, r.min.y + 9.0), name, Ink::ink());
    p.galley(pos2(r.min.x + 12.0, below), means, Ink::ink2());
    self.out.term = Some((term.name, r));
  }

  /// The height the legend's rows take at `inner` points wide ([`Build::legend_rows`]).
  fn legend_height(&self, c: &crate::app::scene::ConsoleScene, inner: f32) -> f32 {
    let measure = egui::Painter::new(self.ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
    let gap = self.ctx.global_style().spacing.item_spacing.y;
    let slot = self.out.faces[FaceId::Cap as usize].height * 2.0;
    6.0 + c
      .legend
      .iter()
      .map(|(_, name, key, _)| {
        let name_h = measure.layout_job(theme::job(name, theme::cap(), Ink::ink())).size().y.max(10.0);
        let mut job = theme::job(key, theme::cap(), Ink::ink3());
        job.wrap.max_width = inner;
        name_h + measure.layout_job(job).size().y + slot + 3.0 * gap
      })
      .sum::<f32>()
  }

  /// The legend beside the console where the console is not large enough to hold it (O L): a
  /// float plate over its upper edge. Whether it is drawn.
  fn legend_plate(&mut self) -> bool {
    let s = self.scene;
    let c = s.console.clone();
    if !c.legend_on || c.legend.is_empty() {
      return false;
    }
    let Some(p) = s.layout.panel(PanelId::Console).filter(|p| matches!(p.shown, Shown::Open)) else { return false };
    // as tall as its rows hold: each overlay's name, what its marks stand for wrapped to the
    // plate's width, and the engine's two lines
    let w = p.rect.width().max(296.0);
    let h = self.legend_height(&c, w - 28.0) + 20.0;
    let r = Rect::from_min_size(pos2(p.rect.min.x, p.rect.min.y - h - 6.0), vec2(w, h));
    let ctx = self.ctx.clone();
    self.area("legend", r.min, Order::Middle).show(&ctx, |ui| {
      ui.set_min_size(r.size());
      crate::compose::kit::float_plate(ui.painter(), r, true, false, false);
      let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(14.0, 10.0))).layout(ELayout::top_down(Align::Min)));
      self.legend_rows(&mut cui, &c);
    });
    true
  }

  /// A lamp of an overlay at `at` (`.k-lamp`): its pictogram, inset by two, in its overlay's
  /// colour, at half the saturation while off; lit, at its full colour with a bar under it. A click
  /// turns the overlay on or off.
  fn lamp_at(&mut self, ui: &Ui, at: Pos2, l: &crate::app::scene::LampScene, svg: Option<&str>, k: f32) {
    let rect = Rect::from_min_size(at, vec2(20.0, 20.0) * k);
    let base = Color32::from_rgb(l.colour[0], l.colour[1], l.colour[2]);
    // lit, its family's light (`--lamp`: the colour lifted toward white); off, muted; disabled, grey
    let col = if l.disabled.is_some() {
      crate::compose::kit::disabled(base)
    } else if l.on {
      lit(base)
    } else {
      crate::compose::kit::off(base)
    };
    let side = (16.0 * k).round();
    let icon = Rect::from_center_size(rect.center(), vec2(side, side));
    // (`.k-hive>.k-lamp.is-on::after`: 5 in from each side, 1 up from the bottom, 2 high)
    let bar = Rect::from_min_max(pos2(rect.min.x + 5.0 * k, rect.max.y - 3.0 * k), pos2(rect.max.x - 5.0 * k, rect.max.y - k));
    if l.on && l.disabled.is_none() {
      let mask = match svg {
        Some(svg) => self.icons.mask_svg(&self.ctx, l.action.unwrap_or("own"), svg, side),
        None => self.icons.mask(&self.ctx, l.icon),
      };
      self.lit_lamp(ui, icon, Some(bar), base, mask);
    } else {
      let tex = match svg {
        Some(svg) => self.icons.get_svg(&self.ctx, l.action.unwrap_or("own"), svg, side),
        None => self.icon(l.icon),
      };
      if let Some(t) = tex {
        t.image(side).tint(col).paint_at(ui, icon);
      }
    }
    if let Some(why) = &l.disabled {
      // (nothing to press, and no letter to type in the keys' mode: its tip says why)
      let label = format!("{}: disabled", l.name);
      let r = ui.interact(rect, Id::unique(("lamp", l.index)), Sense::hover()).on_hover_text(format!("{}: {why}", l.name));
      r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, &label));
      return;
    }
    let label = format!("{}{}", l.name, if l.on { ": on" } else { ": off" });
    let tip = match &l.key {
      Some(k) => format!("{label}  {k}"),
      None => label.clone(),
    };
    let resp = ui.interact(rect, Id::unique(("lamp", l.index)), Sense::click()).on_hover_text(tip);
    self.control(&resp, &label, Command::Overlay(l.ov));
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

  /// A visual's lamp (phase 4): its pictogram in its family's colour, off; while the visuals wait
  /// for their phase, it says so and does nothing.
  fn visual_lamp(&mut self, ui: &Ui, at: Pos2, h: &crate::compose::kit::HiveLamp, l: &crate::app::scene::VisLampScene, k: f32) {
    let rect = Rect::from_min_size(at, vec2(20.0, 20.0) * k);
    let base = crate::compose::kit::family_colour(&h.family);
    // lit while the visual is open, muted while closed; one that cannot be shown grey, with why
    let col = if l.disabled.is_some() {
      crate::compose::kit::disabled(base)
    } else if l.on {
      lit(base)
    } else {
      crate::compose::kit::off(base)
    };
    let side = (16.0 * k).round();
    let icon = Rect::from_center_size(rect.center(), vec2(side, side));
    if l.on {
      let bar = Rect::from_min_max(pos2(rect.min.x + 5.0 * k, rect.max.y - 3.0 * k), pos2(rect.max.x - 5.0 * k, rect.max.y - k));
      let mask = self.icons.mask_svg(&self.ctx, &h.key, &h.svg, side);
      self.lit_lamp(ui, icon, Some(bar), base, mask);
    } else if let Some(t) = self.icons.get_svg(&self.ctx, &h.key, &h.svg, side) {
      t.image(side).tint(col).paint_at(ui, icon);
    }
    // (an overlay's lamp can have the name of a visual's: the events' have both)
    let name = l.vis.map_or(h.title.clone(), |v| format!("{} visual", v.name()));
    if let Some(why) = &l.disabled {
      let label = format!("{name}: disabled");
      let r = ui.interact(rect, Id::unique(("vis-lamp", &h.key)), Sense::hover()).on_hover_text(format!("{}: {why}", h.title));
      r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, &label));
      return;
    }
    let cmd = match (l.vis, l.act) {
      (Some(v), _) => Command::Panel(PanelCmd::Toggle(PanelId::Vis(v))),
      (None, Some(a)) => Command::act(a),
      _ => return,
    };
    let label = format!("{name}{}", if l.on { ": on" } else { ": off" });
    let resp = ui.interact(rect, Id::unique(("vis-lamp", &h.key)), Sense::click()).on_hover_text(format!("{}  ({label})", h.title));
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

  /// What the engines did (`probe.log`): on a float plate, the tag head, a switch a kind; a line a
  /// record, the newest at the bottom.
  fn log_panel(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    self.plate(ui, PanelId::Log, rect, Bar::Right);
    let inner = Self::inside(rect);
    let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(ELayout::top_down(Align::Min)));
    self.tag_head(&mut cui, "logs", "What the engines did");
    cui.add_space(6.0);
    let s = self.scene;
    if step >= 1 {
      cui.horizontal_wrapped(|ui| {
        for (i, (name, on)) in s.log_kinds.iter().enumerate() {
          let r = ui.selectable_label(*on, theme::job(name, theme::cap(), if *on { Ink::ink() } else { Ink::ink3() }));
          let label = format!("Show {name}");
          self.control(&r, &label, Command::Setting(SettingCmd::Set(crate::app::pages::Section::Panel(PanelId::Log), i, crate::app::pages::Value::Bool(!*on))));
        }
      });
    }
    if s.log.is_empty() {
      // (in the middle of the room the records would take)
      let room = cui.available_rect_before_wrap();
      let g = cui.painter().layout_job(theme::job_wrapped("Nothing yet: the engines' records come as they run.", theme::cap(), Ink::ink3(), room.width()));
      let at = pos2(room.min.x + ((room.width() - g.size().x) / 2.0).max(0.0), room.min.y + ((room.height() - g.size().y) / 2.0).max(0.0));
      cui.painter().galley(at, g, Ink::ink3());
      return;
    }
    egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(&mut cui, |ui| {
      for l in &s.log {
        ui.label(theme::job(l, theme::mono(), Ink::ink2()));
      }
    });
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
        let resp = ui.interact(zone, Id::unique(("edge", p.id, words, i)), Sense::drag()).on_hover_cursor(cursor);
        if i == 0 {
          resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, format!("Size {name} by its {words}")));
        }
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
          painter.line_segment(line, Stroke::new(6.0, Ink::accent().gamma_multiply(0.22)));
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
      ("settings", "The panel's settings", "settings", "P S"),
      ("external-link", "Undock the panel into a window of its own, or dock it", "undock", "P U"),
      ("minus", "Minimize the panel to its head, or open it", "min", "P ↓"),
      ("square", "Maximize the panel, or put it back", "max", "P ↑"),
      ("x", "Close the panel", "close", "P X"),
    ];
    // (a window opened for a while has no settings)
    let names = &names[p.id.is_window() as usize..];
    let row = Self::buttons_row(p, names.len());
    let bg = Ink::chrome().gamma_multiply(theme::strength("--k-s2"));
    let bg_on = Ink::chrome().gamma_multiply(theme::strength("--k-s4"));
    for (i, &(icon, label, which, key)) in names.iter().enumerate() {
      let b = Rect::from_min_size(pos2(row.min.x + i as f32 * (CTL + CTL_GAP), row.min.y), vec2(CTL, CTL));
      let id = p.id;
      let label = format!("{label} ({})", id.name());
      let resp = ui.interact(b, Id::unique(("ctl", id, which)), Sense::click()).on_hover_text(format!("{label}  {key}"));
      let over = resp.hovered();
      ui.painter().rect_filled(b, 0.0, if over { bg_on } else { bg });
      if let Some(t) = self.icon_at(icon, 12.0) {
        t.image(12.0).tint(if over { Ink::ink() } else { Ink::ink3() }).paint_at(ui, Rect::from_center_size(b.center(), vec2(12.0, 12.0)));
      }
      self.control(&resp, &label, Command::Panel(PanelCmd::Button(id, which)));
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
    let sense = if s.pointer_off { Sense::click() } else { Sense::click_and_drag() };
    let resp = ui.interact(b, Id::unique(("padlock", p.id)), sense);
    let resp = resp.on_hover_text(format!("{label}  P K\nDrag it onto the cells to lock the panel there"));
    let over = resp.hovered() || aimed;
    let (fill, ink) = match (l.place.is_some(), over) {
      (true, _) => (Ink::hot(), Ink::bg()),
      (false, true) => (Ink::chrome().gamma_multiply(theme::strength("--k-s4")), Ink::ink()),
      (false, false) => (Ink::chrome().gamma_multiply(theme::strength("--k-s2")), Ink::ink3()),
    };
    ui.painter().rect_filled(b, 0.0, fill);
    if let Some(t) = self.icon_at(if l.place.is_some() { "lock" } else { "lock-open" }, 12.0) {
      t.image(12.0).tint(ink).paint_at(ui, Rect::from_center_size(b.center(), vec2(12.0, 12.0)));
    }
    self.control(&resp, &label, Command::Panel(PanelCmd::Lock(p.id)));
    // the place, up to six before the padlock (and before the snowflake of a panel held still, left
    // of it): a way there
    if let Some(at) = &l.place {
      let left = if s.stills.iter().any(|m| m.panel == p.id) { flake.min.x } else { b.min.x };
      let g = ui.painter().layout_no_wrap(at.clone(), egui::FontId::new(theme::size("--k-t-cap"), theme::semibold()), Ink::hot());
      let r = Rect::from_min_max(pos2(left - 6.0 - g.size().x, b.min.y), pos2(left - 6.0, b.max.y));
      if self.head_end(ui, p).is_some_and(|end| end + 12.0 <= r.min.x) {
        let words = format!("Go to {at} ({name})");
        let go = ui.interact(r, Id::unique(("lock place", p.id)), Sense::click()).on_hover_text(format!("{words}  P G"));
        let ink = if go.hovered() { Ink::glow() } else { Ink::hot() };
        if go.hovered() {
          ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let top = css_top(&g, b.center().y, theme::size("--k-t-cap"));
        ui.painter().galley_with_override_text_color(pos2(r.min.x, top), g, ink);
        self.control(&go, &words, Command::Panel(PanelCmd::Goto(p.id)));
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
    let resp = ui.interact(b, Id::unique(("still", p.id)), Sense::click()).on_hover_text(format!("{label}  F H"));
    ui.painter().rect_filled(b, 0.0, Ink::hot());
    // (thirteen points: of an odd size, its level arm is one row of pixels and not two half ones)
    if let Some(t) = self.icon_at("snowflake", 13.0) {
      t.image(13.0).tint(Ink::bg()).paint_at(ui, Rect::from_min_size(b.min + vec2(2.0, 3.0), vec2(13.0, 13.0)));
    }
    self.control(&resp, &label, Command::act("vis.hold"));
  }

  /// The mark of a visual drawn as the paper printed it (`vis.paper`): the paper's icon in its head, warm
  /// as a shut padlock is, in the padlock's place, for it follows nothing here; the figure named before it
  /// where the head has the room. Its tip says which figure; a click brings the live one back.
  fn printed(&mut self, ui: &mut Ui, p: &PanelBox) {
    let Some(m) = self.scene.prints.iter().find(|m| m.panel == p.id) else { return };
    let [b, _] = super::vis::head_marks(p);
    let label = format!("As the paper printed it, {}: bring the live one back ({})", m.figure, p.id.name());
    let resp = ui.interact(b, Id::unique(("printed", p.id)), Sense::click()).on_hover_text(format!("{label}  F P"));
    ui.painter().rect_filled(b, 0.0, Ink::hot());
    if let Some(t) = self.icon_at("file-chart-column", 12.0) {
      t.image(12.0).tint(Ink::bg()).paint_at(ui, Rect::from_center_size(b.center(), vec2(12.0, 12.0)));
    }
    self.control(&resp, &label, Command::Panel(PanelCmd::Paper(p.id)));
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

  /// Where a panel's `n` small buttons stand.
  fn buttons_row(p: &PanelBox, n: usize) -> Rect {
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
        let (r, resp) = ui.allocate_exact_size(vec2(CTL, CTL), Sense::click());
        let label = format!("Link {} and {}", a.name(), b.name());
        let resp = resp.on_hover_text(format!("{label}  P L"));
        let (fill, ink) = match (linked, resp.hovered()) {
          (true, false) => (Ink::hot(), Ink::bg()),
          (true, true) => (Ink::ink(), Ink::bg()),
          (false, over) => (theme::at(Ink::chrome(), theme::strength(if over { "--k-s5" } else { "--k-s4" })), if over { Ink::ink() } else { Ink::ink3() }),
        };
        ui.painter().rect_filled(r, 0.0, fill);
        if let Some(t) = self.icon_at("link", 12.0) {
          t.image(12.0).tint(ink).paint_at(ui, Rect::from_center_size(r.center(), vec2(12.0, 12.0)));
        }
        self.control(&resp, &label, Command::Panel(PanelCmd::Chain(a, b)));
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
    let scale = (hover.is_some_and(on_band) || pressed_on || ctx.is_being_dragged(id)).then(|| ui.interact(pic, id, Sense::click_and_drag()));
    if let Some(r) = &scale {
      r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Ask for a speed on the dial's scale"));
    }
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
    p.circle_filled(c, 150.0 * k, Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 204));
    // the scale: a fine arc to the cut and from it to the end, a mark every two rungs, longer every
    // ten and at the end; a stroke across each end of the cut, at 45° to the marks there
    let (lo, hi) = crate::app::scene::DIAL_SCALE;
    let at = |e: i32| angle(crate::app::scene::dial_share(2f64.powi(e)));
    let fine = |a0: f32, a1: f32| -> Vec<Pos2> {
      let n = ((a1 - a0) / 2.0).ceil().max(2.0) as usize;
      (0..=n).map(|i| polar(R, a0 + (a1 - a0) * i as f32 / n as f32)).collect()
    };
    let faint = Stroke::new(hair, chrome.gamma_multiply(0.4));
    p.add(egui::Shape::line(fine(angle(0.0), CUT.0), faint));
    p.add(egui::Shape::line(fine(CUT.1, A1), faint));
    if over {
      // under the pointer, the scale in the accent
      let lit = Stroke::new(hair, Ink::accent().gamma_multiply(0.7));
      p.add(egui::Shape::line(fine(angle(0.0), CUT.0), lit));
      p.add(egui::Shape::line(fine(CUT.1, A1), lit));
    }
    let tick = Stroke::new(hair, chrome.gamma_multiply(0.8));
    for e in (lo..=hi).step_by(2) {
      let len = if e % 10 == 0 { 9.0 } else { 4.0 };
      p.line_segment([polar(R, at(e)), polar(R + len, at(e))], tick);
    }
    p.line_segment([polar(R, A1), polar(R + 9.0, A1)], tick);
    let slant = ((CUT.0 + CUT.1) / 2.0 + 45.0).to_radians();
    for a in [CUT.0, CUT.1] {
      let m = polar(R, a);
      let v = vec2(slant.cos(), slant.sin()) * 6.0 * k;
      p.line_segment([m - v, m + v], tick);
    }
    // the band, the notch, the needle, the rings and the current, over the scale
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
    let fps_face = &self.out.faces[FaceId::DialFps as usize];
    let w_fps = fps_face.digits(d.room.fps);
    let unit = p.layout_no_wrap("FPS".into(), cap.clone(), Ink::ink3());
    let fx = c.x - (w_fps + 5.0 + unit.size().x) / 2.0;
    let fbase = line(c.y + 45.0);
    let (fb, fh) = (fps_face.baseline, fps_face.height);
    self.slot_at(ui, Rect::from_min_size(pos2(fx, fbase - fb), vec2(w_fps.ceil() + 1.0, fh)), Slot::DialFps, FaceId::DialFps, Ink::ink(), Align::Min);
    svg_text(&p, fx + w_fps + 5.0, fbase, "FPS", cap, Ink::ink3(), Align::Min);
    if full {
      self.dial_circuit(ui, c, k, &d.circuit);
    }
  }

  /// The dial's circuit (`probe.circuit`), as the main window's drawing has it, in the dial's
  /// hairlines about its middle `c`, `k` points a unit of the drawing: the race's bus over the
  /// engines and the hold's under them, the race's λ and the pin at their left, lit while each
  /// feeds; each engine's breaker up to the race's bus and its switch down to the hold's; the
  /// output's rail under the engines' plates, lit from the engine that holds the state on into the
  /// inner ring. The sources that feed and the engines that run are lamps: lit past white where the
  /// display has the light, a halo of their colour round them. A click on a switch holds the run
  /// on its engine (on the closed one, or on the race's source, lets it go); on the pin's source,
  /// holds it on the engine that runs now; on a breaker, opens or closes it.
  fn dial_circuit(&mut self, ui: &mut Ui, c: Pos2, k: f32, cir: &crate::app::scene::Circuit) {
    use crate::app::CircuitCmd;
    use crate::compose::dial::circuit as g;
    let p = ui.painter().clone();
    let hair = 1.0 / ui.ctx().pixels_per_point();
    let at = |x: f32, y: f32| pos2(c.x + (x - 160.0) * k, c.y + (y - 160.0) * k);
    let (chrome, holo, ink3, bg) = (Ink::chrome(), Ink::holo(), Ink::ink3(), Ink::bg());
    let wire = |pts: &[(f32, f32)], col: Color32, op: f32| {
      p.add(egui::Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), Stroke::new(hair, col.gamma_multiply(op))));
    };
    let dashed = |a: (f32, f32), b: (f32, f32), col: Color32, op: f32| {
      p.extend(egui::Shape::dashed_line(&[at(a.0, a.1), at(b.0, b.1)], Stroke::new(hair, col.gamma_multiply(op)), 2.0 * k, 2.0 * k));
    };
    let junction = |x: f32, y: f32, col: Color32, op: f32| p.circle_filled(at(x, y), 1.5 * k, col.gamma_multiply(op));
    let contact = |x: f32, y: f32, col: Color32, op: f32| p.circle(at(x, y), 1.6 * k, bg, Stroke::new(hair, col.gamma_multiply(op)));
    // contacts at y0 and y1 and a blade: closed, between them; open, lifted off the far one
    let switch = |x: f32, y0: f32, y1: f32, closed: bool, col: Color32, live: bool, up: bool| {
      let op = if live { 1.0 } else if closed { 0.75 } else { 0.5 };
      if closed {
        wire(&[(x, y0 + 1.6), (x, y1 - 1.6)], col, op);
      } else if up {
        wire(&[(x + 0.6, y1 - 1.5), (x + 5.5, y0 + 0.5)], col, op);
      } else {
        wire(&[(x + 0.6, y0 + 1.5), (x + 5.5, y1 - 0.5)], col, op);
      }
      contact(x, y0, col, op);
      contact(x, y1, col, op);
    };
    let colour = |e: ghl::EngineKind| {
      let [r, gg, b] = crate::app::scene::engine_colour(e);
      Color32::from_rgb(r, gg, b)
    };
    let race_on = cir.held.is_none();
    // the sources, lit while each feeds
    for (name, y, on) in [("race", g::YR, race_on), ("pin", g::YH, !race_on)] {
      let r = Rect::from_center_size(at(g::SX, y), vec2(g::SOURCE, g::SOURCE) * k);
      p.rect(r, 0.0, bg, Stroke::new(hair, if on { holo } else { chrome.gamma_multiply(0.4) }), StrokeKind::Middle);
      self.circuit_pictogram(ui, name, at(g::SX, y), g::SOURCE_PICTOGRAM * k, holo, if on { 1.0 } else { 0.45 }, on);
    }
    // the race's bus, live while the engines race; the hold's, lit from the pin to the engine held
    wire(&[(g::SX + g::SOURCE / 2.0, g::YR), (g::END, g::YR)], if race_on { holo } else { chrome }, if race_on { 0.95 } else { 0.4 });
    wire(&[(g::END, g::YR - 3.5), (g::END, g::YR + 3.5)], if race_on { holo } else { chrome }, if race_on { 0.95 } else { 0.4 });
    match cir.held.map(crate::app::scene::Circuit::index) {
      Some(h) => {
        wire(&[(g::SX + g::SOURCE / 2.0, g::YH), (g::x(h), g::YH)], holo, 0.95);
        wire(&[(g::x(h), g::YH), (g::END, g::YH)], chrome, 0.4);
      }
      None => wire(&[(g::SX + g::SOURCE / 2.0, g::YH), (g::END, g::YH)], chrome, 0.4),
    }
    wire(&[(g::END, g::YH - 3.5), (g::END, g::YH + 3.5)], chrome, 0.4);
    // the output: a rail under the engines' plates, lit from the one that holds the state, in its
    // colour, on into the inner ring's newest mark
    let hi = crate::app::scene::Circuit::index(cir.holder);
    let hc = colour(cir.holder);
    wire(&[(g::x(0), g::CY), (g::x(hi), g::CY)], chrome, 0.35);
    wire(&[(g::x(hi), g::CY), (g::x(hi) + g::PLATE / 2.0, g::CY)], hc, 0.95);
    wire(&g::output(hi), hc, 0.95);
    // what a click works shows that it is one (`probe.dial-hover`): the accent's corners round
    // it, what it works drawn in the accent, the pointer a hand, a tip clear of the figure
    let ppp = ui.ctx().pixels_per_point();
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
      p.rect_filled(Rect::from_center_size(at(x, g::CY), vec2(g::PLATE, g::PLATE) * k), 0.0, bg);
      let col = colour(e.kind);
      let pic = crate::compose::kit::circuit_name(e.kind);
      if let Some(why) = &e.off {
        // left out by the rule or the machine: dashed, no switch; its tip says why
        dashed((x, g::YR), (x, g::CY - 8.0), ink3, 0.35);
        dashed((x, g::CY + 8.0), (x, g::YH), ink3, 0.35);
        self.circuit_pictogram(ui, pic, at(x, g::CY), g::PICTOGRAM * k, ink3, 0.35, false);
        let r = Rect::from_center_size(at(x, (g::YR + g::YH) / 2.0), vec2(12.0 * k, (g::YH - g::YR) * k));
        let r = ui.interact(r, Id::unique(("circuit off", i)), Sense::hover());
        self.dial_tip(&r, name, Some(why), c);
        continue;
      }
      let pinned = cir.held == Some(e.kind);
      let fed = e.member && race_on;
      // where a click works: the breaker, the engine's pictogram (its breaker too), the switch
      let breaker = ui.interact(Rect::from_min_max(at(x - 6.0, g::YR - 2.0), at(x + 6.0, g::CY - 7.0)), Id::unique(("circuit breaker", i)), Sense::click()).on_hover_cursor(hand);
      let plate = ui.interact(Rect::from_center_size(at(x, g::CY), vec2(g::PLATE + 2.0, g::PLATE + 2.0) * k), Id::unique(("circuit engine", i)), Sense::click()).on_hover_cursor(hand);
      let sw = ui.interact(Rect::from_min_max(at(x - 6.0, g::CY + 7.0), at(x + 6.0, g::YH + 2.0)), Id::unique(("circuit switch", i)), Sense::click()).on_hover_cursor(hand);
      let lit_breaker = breaker.hovered() || plate.hovered();
      // the breaker, up to the race's bus
      junction(x, g::YR, if fed { holo } else { chrome }, if fed { 1.0 } else { 0.5 });
      wire(&[(x, g::YR), (x, g::YR + 3.0)], if fed { holo } else { chrome }, if fed { 0.95 } else { 0.4 });
      switch(x, g::YR + 4.6, g::YR + 11.4, e.member, if lit_breaker { accent } else { col }, fed || lit_breaker, true);
      wire(&[(x, g::YR + 13.0), (x, g::CY - 8.0)], col, if fed { 0.95 } else if e.member { 0.6 } else { 0.35 });
      // the engine: a lamp while it runs
      self.circuit_pictogram(ui, pic, at(x, g::CY), g::PICTOGRAM * k, col, if fed || pinned { 1.0 } else { 0.45 }, fed || pinned);
      // the switch, down to the hold's bus
      let (hw, ho) = if pinned { (holo, 0.95) } else { (chrome, 0.4) };
      wire(&[(x, g::CY + 8.0), (x, g::YH - 13.0)], hw, ho);
      switch(x, g::YH - 11.4, g::YH - 4.6, pinned, if sw.hovered() { accent } else { hw }, pinned || sw.hovered(), false);
      wire(&[(x, g::YH - 3.0), (x, g::YH)], hw, ho);
      junction(x, g::YH, if pinned { holo } else { chrome }, if pinned { 1.0 } else { 0.5 });
      if breaker.hovered() {
        corners(x - 4.0, g::YR + 2.5, x + 8.0, g::YR + 13.5);
      }
      if plate.hovered() {
        corners(x - 9.5, g::CY - 9.5, x + 9.5, g::CY + 9.5);
      }
      if sw.hovered() {
        corners(x - 4.0, g::YH - 13.5, x + 8.0, g::YH - 2.5);
      }
      // what a click does: the breaker opens or closes (from the pictogram too), the switch holds
      // the run here or lets it go
      let (label, body) = if e.member {
        (format!("Leave {name} out of the race"), "Its breaker opens; a click again closes it")
      } else {
        (format!("Take {name} back into the race"), "Its breaker closes; a click again opens it")
      };
      self.dial_tip(&breaker, &label, Some(body), c);
      self.control(&breaker, &label, Command::Circuit(CircuitCmd::Breaker(e.kind)));
      self.dial_tip(&plate, &label, Some(body), c);
      let words = format!("{name}: {}", if e.member { "leave it out of the race" } else { "take it back into the race" });
      plate.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
      if plate.clicked() {
        self.out.intents.push(Command::Circuit(CircuitCmd::Breaker(e.kind)));
      }
      let (label, cmd) = if pinned { (format!("Let the run go from {name}: the engines race again"), CircuitCmd::Hold(None)) } else { (format!("Hold the run on {name}"), CircuitCmd::Hold(Some(e.kind))) };
      self.dial_tip(&sw, &label, None, c);
      self.control(&sw, &label, Command::Circuit(cmd));
    }
    // the sources: the race's lets a hold go; the pin's holds the run on the engine that runs now
    let half = g::SOURCE / 2.0 + 2.5;
    let race = Rect::from_center_size(at(g::SX, g::YR), vec2(g::SOURCE, g::SOURCE) * k);
    let r = ui.interact(race, Id::unique("circuit race"), Sense::click());
    if race_on {
      self.dial_tip(&r, "The engines race among those whose breakers are closed", None, c);
    } else {
      let r = r.on_hover_cursor(hand);
      if r.hovered() {
        corners(g::SX - half, g::YR - half, g::SX + half, g::YR + half);
        p.rect_stroke(race, 0.0, Stroke::new(hair, accent), StrokeKind::Middle);
      }
      let label = "Let the run go: the engines race again";
      self.dial_tip(&r, label, None, c);
      self.control(&r, label, Command::Circuit(CircuitCmd::Hold(None)));
    }
    let pin = Rect::from_center_size(at(g::SX, g::YH), vec2(g::SOURCE, g::SOURCE) * k);
    let label = format!("Hold the run on {}, the engine that holds the state now", cir.holder.name());
    let r = ui.interact(pin, Id::unique("circuit pin"), Sense::click()).on_hover_cursor(hand);
    if r.hovered() {
      corners(g::SX - half, g::YH - half, g::SX + half, g::YH + half);
      p.rect_stroke(pin, 0.0, Stroke::new(hair, accent), StrokeKind::Middle);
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
    if lit {
      // (the drawing's drop shadow of 3 at four fifths, as a soft square round the pictogram)
      ui.painter().add(egui::epaint::RectShape::filled(r, 0.0, col.gamma_multiply(0.35)).with_blur_width(6.0));
      let mask = self.icons.mask_svg(&self.ctx, &key, svg, side);
      self.lit_lamp(ui, r, None, col, mask);
    } else if let Some(t) = self.icons.get_svg(&self.ctx, &key, svg, side) {
      t.image(side).tint(col.gamma_multiply(op)).paint_at(ui, r);
    }
  }

  /// The readout (`frame.status`), as the main window's drawing has it: the generation on its
  /// plate (`.k-readout`; from the second step `.k-large`, the one number the window is about),
  /// its name, the state line and the line of what runs in the background with its spinner; from
  /// the second step the pattern's three lines under the plate (`.about`), and at the last the run
  /// so far under those. A larger panel gives its plate the room: the number stays at its top, the
  /// lines at its foot.
  fn readout(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let w = self.scene.readout.clone();
    let plate = readout_plate(rect, step);
    let large = step >= 1;
    crate::compose::kit::readout_box(ui.painter(), plate);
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
    let mut job = theme::job(&w.state, cap.clone(), Ink::ink3());
    if let Some((words, c)) = &w.held {
      append_job(&mut job, theme::job(&format!(" · {words}"), cap.clone(), Color32::from_rgb(c[0], c[1], c[2])));
    }
    for e in &w.extras {
      append_job(&mut job, theme::job(&format!(" · {e}"), cap.clone(), Ink::ink3()));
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
    let r = ui.interact(plate, Id::unique("readout-work"), Sense::hover()).on_hover_text(BACKGROUND_ABOUT);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "What the engines are doing in the background"));
    if !large {
      return;
    }
    // the pattern (`.about`: 4 in from the plate, 10.5 under it, its lines 3 apart): its file, its
    // size and rule, and the population with the scale, which the renderer writes
    let (ax0, ax1) = (plate.min.x + 4.0, rect.max.x - 4.0);
    let top = plate.max.y + ABOUT_GAP;
    let mono = egui::FontId::new(11.5, egui::FontFamily::Monospace);
    let job = one_line(&p, &w.file, &mono, Ink::holo2(), ax1 - ax0);
    said(ui, &p, ax0, (top + 6.9, 13.8), job);
    let body = theme::kit_font("--k-t-body");
    let mut job = theme::job(&w.about, body.clone(), Ink::ink2());
    line::cut(&p, &mut job, ax1 - ax0);
    let y = top + 13.8 + 3.0;
    said(ui, &p, ax0, (y + 7.2, 14.4), job);
    let y = y + 14.4 + 3.0;
    self.slot_on_line(ui, Slot::Population, FaceId::VisCap, Some(FaceId::VisCapNum), (ax0, ax1), y, 12.0, Ink::ink3(), Align::Min);
    if step < 2 {
      return;
    }
    // the run so far, the pattern's caption's lines: who held it, the speed asked, the speed had and
    // the frames a second, the time since the start and the engine of the last stride, how the
    // platforms compute the rule
    let mut y = top + ABOUT_H + RUN_GAP;
    let capf = theme::kit_cap();
    let text = |ui: &Ui, p: &egui::Painter, y: f32, t: &str| {
      let mut job = theme::job(t, capf.clone(), Ink::ink3());
      line::cut(p, &mut job, ax1 - ax0);
      said(ui, p, ax0, (y + 6.0, 12.0), job);
    };
    for l in &w.run {
      text(ui, &p, y, l);
      y += RUN_LINE;
    }
    let half = (ax0 + ax1) / 2.0;
    self.slot_on_line(ui, Slot::Had, FaceId::VisCap, Some(FaceId::VisCapNum), (ax0, half - 8.0), y, 12.0, Ink::ink3(), Align::Min);
    self.slot_on_line(ui, Slot::Fps, FaceId::VisCap, Some(FaceId::VisCapNum), (half, ax1), y, 12.0, Ink::ink3(), Align::Min);
    y += RUN_LINE;
    self.slot_on_line(ui, Slot::RunTime, FaceId::VisCap, Some(FaceId::VisCapNum), (ax0, half - 8.0), y, 12.0, Ink::ink3(), Align::Min);
    self.slot_on_line(ui, Slot::Engine, FaceId::VisCap, Some(FaceId::VisCapNum), (half, ax1), y, 12.0, Ink::ink3(), Align::Min);
    y += RUN_LINE;
    text(ui, &p, y, &w.forms);
  }

  /// The library of patterns (`file.library`), as the main window's drawing has it (`.drawer`):
  /// on a float plate cut at two corners with its bar, the head, the field that narrows the list,
  /// and the tree (`.k-tree`), a row of 24 points a folder or a file, the open pattern's marked.
  /// At its smallest step the open pattern's folder alone, its field only while it is typed in;
  /// at its largest each file's rule, size and date in columns under heads that sort by them.
  fn drawer(&mut self, ui: &mut Ui, rect: Rect, step: usize) {
    let s = self.scene;
    self.plate(ui, PanelId::Drawer, rect, Bar::Right);
    // (`.drawer`: 14 4 14 0; its head and its field 20 in from the left and 12 from the right)
    let inner = Rect::from_min_max(pos2(rect.min.x, rect.min.y + 14.0), pos2(rect.max.x - 4.0, rect.max.y - 14.0));
    let (left, right) = (inner.min.x + 20.0, inner.max.x - 12.0);
    let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(left, inner.min.y), pos2(right, inner.min.y + 30.0))).layout(ELayout::top_down(Align::Min)));
    self.kit_head(&mut hui, "library", "Patterns");
    if rect.height() <= HEAD {
      return; // minimized: its head on its plate, all there is of it
    }
    let mut y = inner.min.y + 30.0 + 8.0;
    if step >= 1 || s.drawer_typing || !s.drawer_filter.is_empty() {
      let h = theme::size("--k-field");
      self.drawer_field(ui, Rect::from_min_max(pos2(left, y), pos2(right, y + h)));
      y += h + 8.0;
    }
    let cols = (step >= 2).then(|| Columns::of(inner.max.x - 10.0));
    if let (Some(c), true) = (&cols, s.drawer_ready) {
      self.drawer_heads(ui, Rect::from_min_max(pos2(inner.min.x, y), pos2(inner.max.x, y + TREE_ROW)), c);
      y += TREE_ROW;
    }
    let tree = Rect::from_min_max(pos2(inner.min.x, y), inner.max);
    let say = if !s.drawer_ready {
      Some("Reading the library…".to_string())
    } else if s.drawer.is_empty() && !s.drawer_filter.is_empty() {
      Some(format!("No pattern's name holds \u{201c}{}\u{201d}.", s.drawer_filter))
    } else {
      None
    };
    if let Some(t) = say {
      let g = ui.painter().layout_job(theme::job_wrapped(&t, theme::kit_font("--k-t-cap"), Ink::ink3(), tree.width() - 40.0));
      ui.painter().galley(pos2(left, tree.min.y + 8.0), g, Ink::ink3());
      return;
    }
    let mut tui = ui.new_child(egui::UiBuilder::new().max_rect(tree).layout(ELayout::top_down(Align::Min)));
    tui.set_clip_rect(tree.intersect(ui.clip_rect()));
    tui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    // the row chosen by the keys kept in view as it moves, and the open pattern's as it opens, two
    // rows from the list's ends where it can be, so that its neighbours show
    let chosen = (s.focus == Focus::Panel(PanelId::Drawer)).then_some(s.drawer_selected);
    let current = s.drawer.iter().position(|l| l.current);
    let seen = Id::unique("drawer-in-view");
    let now = (chosen, current, s.drawer.len());
    let goal = (self.ctx.data(|d| d.get_temp::<(Option<usize>, Option<usize>, usize)>(seen)) != Some(now)).then(|| chosen.or(current)).flatten();
    self.ctx.data_mut(|d| d.insert_temp(seen, now));
    let out = egui::ScrollArea::vertical()
      .id_salt("drawer-tree")
      .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
      .auto_shrink([false, false])
      .show(&mut tui, |ui| {
        for (i, l) in s.drawer.iter().enumerate() {
          let (row, resp) = ui.allocate_exact_size(vec2(tree.width(), TREE_ROW), Sense::click());
          if goal == Some(i) {
            ui.scroll_to_rect(row.expand2(vec2(0.0, 2.0 * TREE_ROW)), None);
          }
          self.drawer_row(ui, row, &resp, l, step, cols.as_ref(), chosen == Some(i));
          let tip = match (l.size, l.population) {
            (Some((w, h)), Some(p)) => format!("{}: {w} × {h} cells, population {p}", l.row.name),
            _ => l.row.name.clone(),
          };
          let resp = resp.on_hover_text(tip);
          self.control(&resp, &l.row.name, Command::Drawer(DrawerCmd::Row(i)));
        }
      });
    // its scroll bar (`.k-scroll`: three points of the second chrome at 55 %, two from the edge)
    let (view, whole) = (out.inner_rect.height(), out.content_size.y);
    if whole > view + 0.5 {
      let top = out.inner_rect.min.y + out.state.clamped_offset().y / whole * view;
      ui.painter().rect_filled(Rect::from_min_size(pos2(inner.max.x - 5.0, top), vec2(3.0, view * view / whole)), 0.0, theme::at(Ink::chrome2(), 0.55));
    }
  }

  /// The drawer's field (`.k-field.filter`): the chrome at 15 % (30 % while it is typed in), its
  /// upper right corner cut, the filter's icon and the words typed, or what typing does.
  fn drawer_field(&mut self, ui: &mut Ui, r: Rect) {
    let s = self.scene;
    let resp = ui.interact(r, Id::unique("drawer-field"), Sense::click());
    let p = ui.painter();
    let cut = 6.0;
    let poly = vec![r.min, pos2(r.max.x - cut, r.min.y), pos2(r.max.x, r.min.y + cut), r.max, pos2(r.min.x, r.max.y)];
    let strength = theme::strength(if s.drawer_typing { "--k-s4" } else { "--k-s3" });
    p.add(egui::Shape::convex_polygon(poly, theme::at(Ink::chrome(), strength), Stroke::NONE));
    let mid = r.center().y;
    if let Some(t) = self.icon("list-filter") {
      t.image(16.0).tint(Ink::ink()).paint_at(ui, Rect::from_min_size(pos2(r.min.x + 12.0, mid - 8.0), vec2(16.0, 16.0)));
    }
    let (text, color) = if s.drawer_filter.is_empty() { ("type to narrow", Ink::ink3()) } else { (s.drawer_filter.as_str(), Ink::ink()) };
    let x = r.min.x + 36.0;
    let body = theme::kit_font("--k-t-body");
    let job = one_line(ui.painter(), text, &body, color, r.max.x - 12.0 - x);
    let wide = set_line(ui.painter(), x, Align::Min, (mid, body.size), job).width();
    let w = if s.drawer_filter.is_empty() { 0.0 } else { wide };
    if s.drawer_typing {
      ui.painter().rect_filled(Rect::from_min_size(pos2(x + w + 1.0, mid - 6.0), vec2(1.0, 12.0)), 0.0, Ink::accent());
    }
    self.control(&resp, "Narrow the patterns", Command::Drawer(DrawerCmd::Field));
  }

  /// The heads of the drawer's columns at its largest step (`.k-tag`), each sorting the files by
  /// its column; the one they are sorted by in the ink, with its chevron.
  fn drawer_heads(&mut self, ui: &mut Ui, r: Rect, c: &Columns) {
    let s = self.scene;
    let heads = [("Name", r.min.x + 48.0, Align::Min), ("Rule", c.rule, Align::Min), ("Size", c.size, Align::Max), ("Date", c.date, Align::Min)];
    for (i, (name, x, align)) in heads.into_iter().enumerate() {
      let on = s.drawer_sort == i as u8;
      let color = if on { Ink::ink() } else { Ink::ink3() };
      let mut job = theme::tag_job(name);
      for sec in &mut job.sections {
        sec.format.color = color;
      }
      let cap = theme::kit_cap();
      let at = set_line(ui.painter(), x, align, (r.center().y, cap.size * 1.2), job);
      let (x0, w) = (at.min.x, at.width());
      if on {
        if let Some(t) = self.icon_at("chevron-down", 12.0) {
          let cx = if align == Align::Max { x0 - 8.0 } else { x0 + w + 8.0 };
          t.image(12.0).tint(color).paint_at(ui, Rect::from_center_size(pos2(cx, r.center().y), vec2(12.0, 12.0)));
        }
      }
      let hit = Rect::from_min_max(pos2(x0 - 4.0, r.min.y), pos2(x0 + w + 16.0, r.max.y));
      let resp = ui.interact(hit, Id::unique(("drawer-sort", i)), Sense::click());
      self.control(&resp, &format!("Sort by {}", name.to_lowercase()), Command::Drawer(DrawerCmd::Sort(i as u8)));
    }
  }

  /// A row of the drawer's tree (`.k-tree > div`): 8 in and 14 more a level, a folder's chevron
  /// (12, ink3), its icon or a file's (16, the second holo blue), its name (Rajdhani 500 12, a
  /// file's Cascadia Mono 11.5 in the second holo blue) cut with an ellipsis, and at the right
  /// what it holds or its rule (600 10, ink3). The open pattern's on the chrome at 30 % with a hot
  /// bar of three at its left; the row the keys chose outlined in the accent.
  #[allow(clippy::too_many_arguments)]
  fn drawer_row(&mut self, ui: &Ui, row: Rect, resp: &egui::Response, l: &DrawerLine, step: usize, cols: Option<&Columns>, chosen: bool) {
    let p = ui.painter();
    if l.current {
      p.rect_filled(row, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s4")));
      p.rect_filled(Rect::from_min_size(row.min, vec2(3.0, row.height())), 0.0, Ink::hot());
    } else if resp.hovered() {
      p.rect_filled(row, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s1")));
    }
    if chosen {
      p.rect_stroke(row, 0.0, Stroke::new(1.0, Ink::accent()), StrokeKind::Inside);
    }
    let mid = row.center().y;
    let x0 = row.min.x + 8.0 + l.row.depth as f32 * 14.0;
    if l.row.folder {
      if let Some(t) = self.icon_at(if l.row.open { "chevron-down" } else { "chevron-right" }, 12.0) {
        t.image(12.0).tint(Ink::ink3()).paint_at(ui, Rect::from_min_size(pos2(x0, mid - 6.0), vec2(12.0, 12.0)));
      }
    }
    if let Some(t) = self.icon(if l.row.folder { "folder" } else { "file" }) {
      t.image(16.0).tint(Ink::holo2()).paint_at(ui, Rect::from_min_size(pos2(x0 + 18.0, mid - 8.0), vec2(16.0, 16.0)));
    }
    let right = row.max.x - 10.0;
    let p = ui.painter();
    // what stands at its right, from the right: a folder's count, a file's rule or its columns, on a line of
    // the caption's as high as its size
    let mut name_end = right;
    let cap = theme::kit_cap();
    let put = |job: egui::text::LayoutJob, x: f32, align: Align| -> f32 { set_line(p, x, align, (mid, cap.size), job).min.x };
    let named = |rule: &str| one_line(p, rule, &cap, Ink::ink3(), 200.0);
    let figures = |t: String| egui::text::LayoutJob::simple_singleline(t, egui::FontId::new(cap.size, theme::numbers()), Ink::ink3());
    if l.row.folder {
      name_end = put(theme::job(&crate::app::values::group(l.row.count as u64), cap.clone(), Ink::ink3()), right, Align::Max);
    } else if let Some(c) = cols {
      put(figures(date(l.row.modified)), c.date, Align::Min);
      put(figures(format!("{} KB", crate::app::values::group(l.row.size.div_ceil(1024)))), c.size, Align::Max);
      if let Some(rule) = &l.rule {
        put(named(rule), c.rule, Align::Min);
      }
      name_end = c.rule;
    } else if step >= 1 && self.scene.drawer_rules {
      if let Some(rule) = &l.rule {
        name_end = put(named(rule), right, Align::Max);
      }
    }
    let (font, color) = if l.row.folder {
      (theme::kit_font("--k-t-body"), Ink::ink())
    } else {
      (egui::FontId::new(11.5, egui::FontFamily::Monospace), if l.current { Ink::ink() } else { Ink::holo2() })
    };
    let x = x0 + 40.0;
    set_line(p, x, Align::Min, (mid, font.size), one_line(p, &l.row.name, &font, color, name_end - 6.0 - x));
  }

  /// The drawer's tab (`.k-grip`): the chrome at 30 % on the drawer's edge, its outer corners cut by 8, the
  /// drawer's icon of 12 in its middle in the second ink. A click puts the drawer away; the tab then stands at
  /// the window's edge, and a click brings the drawer back. Whether there is one.
  fn tab(&mut self) -> bool {
    let Some(t) = self.scene.layout.tab else { return false };
    let away = self.scene.layout.panel(PanelId::Drawer).is_none_or(|p| p.shown == Shown::Closed);
    let ctx = self.ctx.clone();
    self.area("drawer tab", t.rect.min, Order::Middle).show(&ctx, |ui| {
      // (a drag on it is its own too, and moves nothing: the edge under it is sized beside the tab, not through it)
      let (r, resp) = ui.allocate_exact_size(t.rect.size(), Sense::click_and_drag());
      let resp = resp.on_hover_text(if away { "Bring the drawer of patterns back  Ctrl+1" } else { "Put the drawer of patterns away  Ctrl+1" });
      let over = resp.hovered();
      let (near, far) = if t.mirrored { (r.max.x, r.min.x) } else { (r.min.x, r.max.x) };
      let poly = vec![pos2(near, r.min.y), pos2(far, r.min.y + 8.0), pos2(far, r.max.y - 8.0), pos2(near, r.max.y)];
      ui.painter().add(egui::Shape::convex_polygon(poly, theme::at(Ink::chrome(), theme::strength(if over { "--k-s5" } else { "--k-s4" })), Stroke::NONE));
      if let Some(i) = self.icon_at("panel-left", 12.0) {
        i.image(12.0).tint(if over { Ink::ink() } else { Ink::ink2() }).paint_at(ui, Rect::from_center_size(r.center(), vec2(12.0, 12.0)));
      }
      self.control(&resp, "Grip: the drawer of patterns", Command::act("frame.left"));
    });
    true
  }

  /// The lamps of closed panels, in the lower left corner: a click opens the panel where it was.
  /// Whether there are any.
  fn lamps(&mut self) -> bool {
    let s = self.scene;
    let Some(row) = s.layout.lamps() else { return false };
    let ctx = self.ctx.clone();
    self.area("lamps", row.min, Order::Middle).show(&ctx, |ui| {
      ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = crate::layout::LAMP_GAP;
        for id in s.closed.clone() {
          let label = format!("Open the {}", id.name().to_lowercase());
          self.icon_button(ui, Btn { icon: id.icon(), label: &label, key: None, on: false, enabled: Ok(()), command: Command::Panel(PanelCmd::Open(id)) });
        }
      });
    });
    true
  }

  // ---- what drops over the universe -------------------------------------------------------

  fn message(&mut self) {
    let s = self.scene;
    let Some((text, refusal)) = &s.message else { return };
    let r = s.layout.message;
    let ctx = self.ctx.clone();
    self.area("message", r.min, Order::Foreground).show(&ctx, |ui| {
      ui.set_width(r.width());
      egui::Frame::new().fill(Ink::plate()).stroke(Stroke::new(1.0, if *refusal { Ink::warn() } else { Ink::line() })).inner_margin(8.0).show(ui, |ui| {
        ui.set_width(r.width() - 16.0);
        ui.horizontal_wrapped(|ui| {
          let l = ui.label(theme::job(text, theme::body(), Ink::ink()));
          l.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
          if !*refusal {
            self.slot(ui, Slot::Progress, FaceId::Num, 30, Ink::ink2());
          }
        });
      });
    });
  }

  fn palette(&mut self) {
    let s = self.scene;
    let Some((prompt, text, rows, selected)) = &s.palette else { return };
    // under the field as the strip drew it, as wide and as high as the layout has it
    let r = s.layout.palette;
    let r = self.field.map_or(r, |f| Rect::from_min_size(pos2(f.min.x.min(s.layout.size.x - r.width()).max(0.0), r.min.y), r.size()));
    let ctx = self.ctx.clone();
    self.area("palette", r.min, Order::Foreground).show(&ctx, |ui| {
      egui::Frame::new().fill(Ink::plate()).stroke(Stroke::new(1.0, Ink::accent())).inner_margin(8.0).show(ui, |ui| {
        ui.set_width(r.width() - 16.0);
        ui.label(theme::job(prompt, theme::cap(), Ink::ink3()));
        let line = ui.label(theme::job(&format!("{text}|"), theme::label(), Ink::ink()));
        line.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "The palette's line"));
        ui.separator();
        let max_rows = ((r.height() - 80.0) / 22.0).max(3.0) as usize;
        let start = selected.saturating_sub(max_rows.saturating_sub(1));
        for (i, row) in rows.iter().enumerate().skip(start).take(max_rows) {
          let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
          if i == *selected {
            ui.painter().rect_filled(rect, 0.0, Ink::accent().gamma_multiply(0.2));
          }
          let color = if row.enabled.is_ok() { Ink::ink() } else { Ink::ink3() };
          let mut x = rect.min.x + 4.0;
          let icon = match row.svg {
            // (a visual's own pictogram, as its lamp has it)
            Some((key, svg)) => self.icons.get_svg(&self.ctx, key, svg, SIDE),
            None => (!row.icon.is_empty()).then(|| self.icon(&row.icon)).flatten(),
          };
          if let Some(t) = icon {
            t.paint(ui.painter(), Rect::from_min_size(pos2(x, rect.center().y - SIDE / 2.0), vec2(SIDE, SIDE)), color);
            x += SIDE + 6.0;
          }
          let label = match &row.enabled {
            Err(why) => format!("{}  ({why})", row.label),
            Ok(()) => row.label.clone(),
          };
          // (cut short with an ellipsis where it is longer than the row: a path, a why)
          let right = rect.max.x - 4.0 - row.key.as_ref().map_or(0.0, |k| ui.painter().layout_job(theme::job(k, theme::mono(), color)).size().x + 10.0);
          let mut job = theme::job(&label, theme::body(), color);
          job.wrap = egui::text::TextWrapping { max_width: (right - x).max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
          let g = ui.painter().layout_job(job);
          ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color);
          if let Some(k) = &row.key {
            paint(ui.painter(), pos2(rect.max.x - 4.0, rect.center().y), Align2::RIGHT_CENTER, k, theme::mono(), Ink::ink2());
          }
          self.control(&resp, &row.label, Command::PaletteRow(i));
        }
      });
    });
  }

  fn keys_panel(&mut self) {
    let s = self.scene;
    let Some((title, caps)) = &s.keys_panel else { return };
    let r = s.layout.keys_panel;
    let ctx = self.ctx.clone();
    self.area("keys panel", r.min, Order::Foreground).show(&ctx, |ui| {
      egui::Frame::new().fill(Ink::plate().gamma_multiply(0.96)).stroke(Stroke::new(1.0, Ink::holo())).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(r.width() - 20.0);
        ui.label(theme::job(title, theme::label(), Ink::ink()));
        ui.separator();
        let cols = ((r.width() - 20.0) / 300.0).floor().max(1.0) as usize;
        egui::Grid::new("keys grid").num_columns(cols * 2).spacing(vec2(10.0, 4.0)).show(ui, |ui| {
          for (i, c) in caps.iter().enumerate() {
            ui.label(theme::job(&c.key, theme::mono(), Ink::accent()));
            let l = ui.label(theme::job(&c.label, theme::body(), Ink::ink()));
            let text = format!("{} {}", c.key, c.label);
            l.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
            if (i + 1) % cols == 0 {
              ui.end_row();
            }
          }
        });
      });
    });
  }

  fn settings(&mut self) {
    use crate::app::pages::{Field, Value};
    let s = self.scene;
    let ctx = self.ctx.clone();
    // the setting that has the keys is brought into view when it comes to have them, and not held there: the wheel goes past it
    let kept = Id::unique("settings: brought into view");
    let Some(crate::app::scene::SettingsScene { section, focused, sub, typing, sections }) = &s.settings else {
      ctx.data_mut(|d| d.remove::<(crate::app::pages::Section, usize)>(kept));
      return;
    };
    let w = 820.0f32.min(s.size.x - 32.0);
    let h = (s.size.y - crate::layout::STRIP - 120.0).max(240.0);
    let at = pos2((s.size.x - w) / 2.0, crate::layout::STRIP + 60.0);
    // (a list longer than its room has all of that room at once: by itself egui gives it what the
    // window had a frame before, and the window grew a little every frame)
    let scroll = || egui::ScrollArea::vertical().max_height(h - 120.0).min_scrolled_height(h - 120.0).auto_shrink([false, true]);
    self.area("settings", at, Order::Foreground).show(&ctx, |ui| super::gpu::apart(ui, true, |ui| {
      egui::Frame::new().fill(Ink::plate()).stroke(Stroke::new(1.0, Ink::accent())).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(w - 20.0);
        ui.label(theme::job("Settings", theme::head(), Ink::ink()));
        ui.separator();
        let cols = ui.horizontal_top(|ui| {
          ui.vertical(|ui| {
            ui.set_width(196.0);
            scroll().id_salt("sections").show(ui, |ui| {
              for (id, items) in sections {
                // (the visuals under theirs; a section with a changed setting has the warm mark)
                let vis = matches!(id, crate::app::pages::Section::Panel(PanelId::Vis(_)));
                let changed = items.iter().any(|s| s.shipped.is_some());
                ui.horizontal(|ui| {
                  ui.add_space(if vis { 14.0 } else { 0.0 });
                  let r = ui.selectable_label(id == section, theme::job(id.name(), theme::body(), Ink::ink()));
                  if id == section {
                    r.scroll_to_me(None);
                  }
                  if changed {
                    let (_, at) = ui.allocate_space(vec2(6.0, 6.0));
                    ui.painter().rect_filled(at, 0.0, Ink::hot());
                  }
                  self.control(&r, &format!("Settings: {}", id.name().to_lowercase()), Command::Setting(SettingCmd::Section(*id)));
                });
              }
            });
          });
          // the line between the two columns, drawn once both are laid out over the row's height.
          // (egui's separator in a row takes the height the row had a frame before, and the row
          // takes the separator's: the window grew by its footer every frame, off the screen)
          let (_, gap) = ui.allocate_space(vec2(6.0, 0.0));
          ui.vertical(|ui| {
            let Some((_, items)) = sections.iter().find(|(id, _)| id == section) else { return };
            scroll().show(ui, |ui| {
              // (the ring round the first row stands out of it by three)
              ui.add_space(3.0);
              let mut group = "";
              for (i, st) in items.iter().enumerate() {
                if st.group != group {
                  group = st.group;
                  if i > 0 {
                    ui.add_space(8.0);
                  }
                  ui.label(theme::job(&group.to_uppercase(), theme::cap(), Ink::ink2()));
                  ui.add_space(2.0);
                }
                let enabled = st.enabled.is_ok();
                let ink = if enabled { Ink::ink() } else { Ink::ink3() };
                let set = |v: Value| Command::Setting(SettingCmd::Set(*section, i, v));
                let row = ui.vertical(|ui| {
                  match &st.field {
                    Field::Note => {
                      ui.label(theme::job(&st.name, theme::body(), Ink::ink2()));
                    }
                    Field::Switch(on) => {
                      let mut v = *on;
                      let r = ui.add_enabled(enabled, egui::Checkbox::new(&mut v, theme::job(&st.name, theme::body(), ink)));
                      if r.changed() {
                        self.out.intents.push(set(Value::Bool(v)));
                      }
                      self.out.controls.push(Control { label: st.name.clone(), rect: r.rect, command: set(Value::Bool(!on)) });
                    }
                    Field::Number { value, min, max, step, unit } => {
                      ui.horizontal(|ui| {
                        ui.label(theme::job(&st.name, theme::body(), ink));
                        let mut v = *value;
                        // drawn as it is: a value is written only when a person drags or clicks it
                        let r = ui.add_enabled(enabled, egui::Slider::new(&mut v, *min..=*max).show_value(false).clamping(egui::SliderClamping::Never));
                        let name = st.name.clone();
                        r.widget_info(|| egui::WidgetInfo::slider(enabled, *value as f64, &name));
                        if r.changed() && (r.dragged() || r.clicked()) {
                          let v = ((v / step).round() * step).clamp(*min, *max);
                          self.out.intents.push(set(Value::Num(v)));
                        }
                        let text = format!("{} {unit}", crate::app::values::decimal(*value as f64, 2));
                        ui.label(theme::job(&text, theme::body(), ink));
                        self.out.controls.push(Control { label: st.name.clone(), rect: r.rect, command: set(Value::Num((value + step).min(*max))) });
                      });
                    }
                    Field::States(on) => {
                      ui.label(theme::job(&st.name, theme::body(), ink));
                      ui.horizontal_wrapped(|ui| {
                        for (k, g) in on.iter().enumerate() {
                          let b = egui::Button::new(theme::job(&k.to_string(), theme::cap(), if *g { Ink::on_accent() } else { Ink::ink2() }))
                            .fill(if *g { Ink::accent().gamma_multiply(0.7) } else { Color32::TRANSPARENT })
                            .min_size(vec2(24.0, 20.0));
                          let r = ui.add_enabled(enabled, b);
                          if i == *focused && k == *sub {
                            ui.painter().rect_stroke(r.rect.expand(1.0), 0.0, Stroke::new(1.0, Ink::hot()), StrokeKind::Outside);
                          }
                          let label = format!("State {k} glows");
                          r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *g, &label));
                          self.out.controls.push(Control { label: label.clone(), rect: r.rect, command: set(Value::Toggle(k as u8)) });
                          if r.clicked() {
                            self.out.intents.push(set(Value::Toggle(k as u8)));
                          }
                        }
                      });
                    }
                    Field::Choice { index, options } => {
                      button_row(ui, theme::body(), |ui| {
                        ui.label(theme::job(&st.name, theme::body(), ink));
                        let text = options.get(*index).cloned().unwrap_or_default();
                        let r = ui.add_enabled(enabled, egui::Button::new(theme::job(&format!("{text}  ›"), theme::body(), ink)));
                        let next = Value::Index((index + 1) % options.len().max(1));
                        self.control(&r, &st.name, set(next));
                      });
                    }
                    Field::Rate(r) => {
                      ui.label(theme::job(&st.name, theme::body(), ink));
                      self.rate_scale(ui, r, st.shipped.is_some(), |at| set(Value::Num(at)));
                    }
                    Field::Text(t) => {
                      button_row(ui, theme::mono(), |ui| {
                        ui.label(theme::job(&st.name, theme::body(), ink));
                        let editing = i == *focused && typing.is_some();
                        let text = if editing {
                          format!("{}|", typing.clone().unwrap_or_default())
                        } else if t.is_empty() {
                          st.empty.to_string()
                        } else {
                          t.clone()
                        };
                        // (one longer than its field shows its end while it is typed, else its beginning)
                        let cell = ui.painter().layout_no_wrap("0".into(), theme::mono(), ink).size().x.max(1.0);
                        let room = ((ui.available_width() - 2.0 * ui.spacing().button_padding.x - 2.0) / cell).floor().max(8.0) as usize;
                        let shown = in_letters(&text, room, editing);
                        let b = egui::Button::new(theme::job(&shown, theme::mono(), if editing { Ink::ink() } else { Ink::ink2() }))
                          .stroke(Stroke::new(1.0, if editing { Ink::accent() } else { Ink::line() }))
                          .min_size(vec2(320.0, 22.0));
                        let r = ui.add_enabled(enabled, b);
                        self.control(&r, &st.name, Command::Setting(SettingCmd::Type(*section, i)));
                      });
                    }
                    Field::Button => {
                      let r = ui.add_enabled(enabled, egui::Button::new(theme::job(&st.name, theme::body(), ink)));
                      self.control(&r, &st.name, set(Value::Press));
                    }
                  }
                  let about = match &st.enabled {
                    Err(why) => format!("{} ({why})", st.about),
                    Ok(()) => st.about.clone(),
                  };
                  if !about.trim().is_empty() {
                    ui.label(theme::job(about.trim(), theme::cap(), Ink::ink3()));
                  }
                  // changed: the shipped value, and the way back to it
                  if let Some(was) = &st.shipped {
                    button_row(ui, theme::cap(), |ui| {
                      ui.label(theme::job(&format!("as shipped: {was}"), theme::cap(), Ink::hot()));
                      let r = ui.add(egui::Button::new(theme::job("Put back", theme::cap(), Ink::ink())));
                      self.control(&r, &format!("Put back: {}", st.name), set(Value::Shipped));
                    });
                  }
                });
                if st.shipped.is_some() {
                  let r = row.response.rect;
                  ui.painter().rect_filled(egui::Rect::from_min_max(pos2(r.min.x - 5.0, r.min.y), pos2(r.min.x - 3.0, r.max.y)), 0.0, Ink::hot());
                }
                if i == *focused && st.field != Field::Note {
                  ui.painter().rect_stroke(row.response.rect.expand(2.0), 0.0, Stroke::new(1.0, Ink::accent()), StrokeKind::Outside);
                  let had = ctx.data_mut(|d| {
                    let had = d.get_temp(kept);
                    d.insert_temp(kept, (*section, i));
                    had
                  });
                  if had != Some((*section, i)) {
                    ui.scroll_to_rect(row.response.rect.expand(3.0), None);
                  }
                }
                ui.add_space(4.0);
              }
            });
          });
          gap
        });
        let r = cols.response.rect;
        ui.painter().vline(cols.inner.center().x, r.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
        ui.separator();
        ui.horizontal(|ui| {
          let ok = ui.button("OK");
          self.control(&ok, "OK: close the settings and keep what was changed", Command::Setting(SettingCmd::Close(true)));
          let cancel = ui.button("Cancel");
          self.control(&cancel, "Cancel: take back what was changed since the settings opened", Command::Setting(SettingCmd::Close(false)));
          ui.label(theme::job("Up and Down: a setting · Left and Right: its value · Space: its switch · Delete: as shipped · Page Up and Page Down: a section", theme::cap(), Ink::ink3()));
        });
      });
    }));
  }

  /// The frames a second as the settings' drawing has them (`.k-rate`): a scale of equal ratios in the slider's ticks, each as high as the
  /// speed left at its rate, where that is known; the one chosen a glowing post, warm where it is not as shipped, with what there is to say
  /// of it over it; the display's own marked; and under it the common ones by name, with how much slower the run is at each. `set`
  /// chooses the rate at a place of the scale.
  fn rate_scale(&mut self, ui: &mut Ui, s: &crate::app::rate::RateScale, changed: bool, set: impl Fn(f32) -> Command) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), RATE_SCALE), Sense::hover());
    let p = ui.painter().clone();
    let (body, cap) = (theme::kit_font("--k-t-body"), theme::kit_font("--k-t-cap"));
    let num = egui::FontId::new(body.size, theme::numbers());
    let (x0, x1) = (rect.min.x + 56.0, rect.max.x - 24.0);
    let x = |at: f32| x0 + (x1 - x0) * at;
    let (over, top) = (rect.min.y + 9.0, rect.min.y + 26.0);
    let base = top + RATE_HIGH;
    let (names, losses) = (base + 17.0, base + 32.0);
    let (chosen, own, most) = (s.scale.at(s.fps), s.scale.at(s.own), s.scale.at(s.most));
    let faint = theme::at(Ink::chrome2(), 0.45);
    let pale = if s.elsewhere { theme::at(Ink::holo2(), 0.5) } else { Ink::holo2() };
    let warm = if changed { Ink::hot() } else { Ink::ink() };

    let mut at = x0;
    while at <= x1 {
      let t = (at - x0) / (x1 - x0);
      let high = s.left(t).map_or(6.0, |l| (l * RATE_HIGH).max(2.0));
      let colour = if t > most { theme::at(Ink::chrome2(), 0.2) } else if t <= chosen { pale } else { faint };
      p.rect_filled(Rect::from_min_max(pos2(at, base - high), pos2(at + 1.4, base)), 0.0, colour);
      at += 5.8;
    }
    // the pointer anywhere over it has the post there, held by the rate it comes by
    let resp = ui.interact(Rect::from_min_max(pos2(x0 - 8.0, rect.min.y), pos2(x1 + 8.0, base + 8.0)), ui.scope_id().with("frames a second"), Sense::drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, s.fps as f64, crate::app::rate::FRAMES));
    let there = |q: egui::Pos2| s.held((q.x - x0) / (x1 - x0), RATE_HOLDS / (x1 - x0));
    if let Some(at) = resp.interact_pointer_pos().map(there).filter(|&at| s.scale.fps(at) != s.fps) {
      self.out.intents.push(set(at));
    }

    // over the post, what there is to say of the rate chosen; over the display's own its mark, with its name where there is room
    let line = |mid: f32, f: &egui::FontId| (mid, f.size * 1.2);
    let clear = |a: egui::Rangef, taken: &[egui::Rangef]| taken.iter().all(|b| a.max + 6.0 <= b.min || b.max + 6.0 <= a.min);
    let centred = |x: f32, w: f32| egui::Rangef::point(x.clamp(rect.min.x + w / 2.0, rect.max.x - w / 2.0)).expand(w / 2.0);
    // (digits in the numbers' face, words in the text's)
    let face = |t: &str| if t.starts_with(|c: char| c.is_ascii_digit()) { num.clone() } else { body.clone() };
    let mut said = theme::job(&s.name, face(&s.name), warm);
    for (text, colour) in [(&s.beside, Ink::ink3()), (&s.cost, warm)] {
      if !text.is_empty() {
        said.append(text, 8.0, egui::TextFormat { font_id: body.clone(), color: colour, ..Default::default() });
      }
    }
    let at = centred(x(chosen), p.layout_job(said.clone()).size().x);
    set_line(&p, at.min, Align::Min, line(over, &body), said);
    let mut taken = vec![at];
    p.add(egui::Shape::convex_polygon(vec![pos2(x(own) - 3.5, top - 8.0), pos2(x(own) + 3.5, top - 8.0), pos2(x(own), top - 3.0)], Ink::ink3(), Stroke::NONE));
    // (under the pointer, what is there to be chosen, with a thin line of its own)
    let under = resp.hover_pos().filter(|_| !resp.is_pointer_button_down_on()).map(there).filter(|&at| s.scale.fps(at) != s.fps);
    let mut told = vec![(own, "display".to_string(), Ink::ink3())];
    if let Some(at) = under {
      p.vline(x(at), egui::Rangef::new(top - 2.0, base + 3.0), Stroke::new(1.0, Ink::ink2()));
      told.insert(0, (at, s.said(at), Ink::ink2()));
    }
    for (at, text, colour) in told {
      let job = theme::job(&text, cap.clone(), colour);
      let r = centred(x(at), p.layout_job(job.clone()).size().x);
      if clear(r, &taken) {
        set_line(&p, r.min, Align::Min, line(over, &cap), job);
        taken.push(r);
      }
    }
    p.rect_filled(Rect::from_min_max(pos2(x(chosen) - 1.5, top - 2.0), pos2(x(chosen) + 1.5, base + 3.0)), 0.0, if changed { Ink::hot() } else { Ink::glow() });

    // under it the rates that hold the post, each with a mark; those with a name, the display's own first, then the one chosen and the
    // ends, where two would stand in one another's way
    let mut stops: Vec<&crate::app::rate::RateStop> = s.stops.iter().collect();
    let ends = [s.stops.first(), s.stops.last()].map(|t| t.map(|t| t.fps));
    stops.sort_by_key(|t| (t.fps != s.own, t.fps != s.fps, !ends.contains(&Some(t.fps))));
    let mut taken = Vec::new();
    for t in stops {
      let (at, on) = (s.scale.at(t.fps), t.fps == s.fps);
      p.vline(x(at), egui::Rangef::new(base + 3.0, base + if t.name.is_some() { 8.0 } else { 6.0 }), Stroke::new(1.0, if t.name.is_some() { Ink::chrome2() } else { faint }));
      let Some(name) = &t.name else { continue };
      let colour = if t.off { Ink::ink3() } else if on { warm } else { Ink::ink2() };
      let job = theme::job(name, face(name), colour);
      let r = centred(x(at), p.layout_job(job.clone()).size().x);
      if !clear(r, &taken) {
        continue;
      }
      taken.push(r);
      let label = if t.fps >= crate::settings::Fps::MOST.get() { "No cap on the frames".to_string() } else { format!("{name} frames a second") };
      let whole = Rect::from_x_y_ranges(r.expand(4.0), egui::Rangef::new(base + 9.0, rect.max.y));
      let resp = ui.interact(whole, ui.scope_id().with(("frames a second", t.fps)), if t.off { Sense::hover() } else { Sense::click() });
      resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, !t.off, on, &label));
      if !t.off {
        if resp.hovered() {
          p.rect_filled(whole, 0.0, theme::at(Ink::chrome(), theme::strength("--k-s1")));
        }
        self.out.controls.push(Control { label, rect: whole, command: set(at) });
        if resp.clicked() {
          self.out.intents.push(set(at));
        }
      }
      set_line(&p, r.min, Align::Min, line(names, &num), job);
      if let Some(l) = &t.loss {
        set_line(&p, r.center(), Align::Center, line(losses, &cap), theme::job(l, cap.clone(), if on { warm } else { Ink::ink3() }));
      }
    }
    let known = s.stops.iter().any(|t| t.loss.is_some());
    for (mid, head) in [(names, "a second")].into_iter().chain(known.then_some((losses, "slower"))) {
      set_line(&p, rect.min.x, Align::Min, line(mid, &cap), theme::job(head, cap.clone(), Ink::ink3()));
    }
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
    let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Background, Id::unique("card")));
    for (r, text) in &s.card {
      // under the patch, where it is dark
      paint(&painter, pos2(r.center().x, r.max.y + 4.0), Align2::CENTER_TOP, text, theme::cap(), Ink::ink());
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

  /// Over the clean view: the last key's name for a second, the screensaver's entry's name as
  /// it fades.
  fn over_clean(&mut self) {
    let s = self.scene;
    let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("clean")));
    if let Some((k, a)) = &s.key_shown {
      paint(&painter, pos2(s.size.x / 2.0, s.size.y - 48.0), Align2::CENTER_CENTER, k, theme::head(), Ink::ink().gamma_multiply(*a));
    }
    if let Some((n, a)) = &s.saver_name {
      paint(&painter, pos2(32.0, s.size.y - 48.0), Align2::LEFT_CENTER, n, theme::head(), Ink::ink2().gamma_multiply(*a));
    }
  }

  /// Hint letters on every control in view, on top of everything.
  fn hints(&mut self) {
    let Some(typed) = &self.scene.hints else { return };
    let labels = hint_labels(self.out.controls.len());
    let painter = self.ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::unique("hints")));
    for (c, l) in self.out.controls.iter().zip(labels) {
      if !l.starts_with(typed.as_str()) {
        continue;
      }
      let at = c.rect.left_top();
      let g = painter.layout_no_wrap(l.to_uppercase(), theme::cap(), Ink::on_accent());
      let r = Rect::from_min_size(at, g.size() + vec2(6.0, 2.0));
      painter.rect_filled(r, 0.0, Ink::accent());
      painter.galley(at + vec2(3.0, 1.0), g, Ink::on_accent());
    }
  }
}

/// A row that is as tall from its start as a button in `face` is: egui centres a thing on the height
/// its row has when it is added, and words before a taller button would stand above the button's.
fn button_row(ui: &mut egui::Ui, face: egui::FontId, add: impl FnOnce(&mut egui::Ui)) {
  let tall = ui.painter().layout_job(theme::job("A0", face, Ink::ink())).size().y + 2.0 * ui.spacing().button_padding.y;
  ui.horizontal(|ui| {
    ui.set_min_height(tall);
    add(ui);
  });
}

/// `text` in at most `room` letters of a face whose letters are as wide as one another: where it is
/// longer, its beginning and an ellipsis, or (`end`) an ellipsis and its end.
fn in_letters(text: &str, room: usize, end: bool) -> String {
  let n = text.chars().count();
  if n <= room {
    text.to_string()
  } else if end {
    std::iter::once('…').chain(text.chars().skip(n + 1 - room)).collect()
  } else {
    text.chars().take(room - 1).chain(std::iter::once('…')).collect()
  }
}

/// A row of the drawer's tree (`.k-tree > div`).
const TREE_ROW: f32 = 24.0;

/// The settings' scale of the frames a second (`.k-rate`): how high it is with what is written over and under it, how high its
/// ticks are where nothing of the speed is lost, and how near the pointer comes to a rate that holds the post.
const RATE_SCALE: f32 = 102.0;
const RATE_HIGH: f32 = 36.0;
const RATE_HOLDS: f32 = 6.0;

/// Where the drawer's columns stand at its largest step, from the right end of its rows: the date
/// (ten digits of the numbers' face at 10), the size written to its right edge, the rule.
struct Columns {
  rule: f32,
  size: f32,
  date: f32,
}

impl Columns {
  fn of(right: f32) -> Self {
    let date = right - 52.0;
    let size = date - 16.0;
    Columns { rule: size - 56.0 - 16.0 - 84.0, size, date }
  }
}

/// The readout's pattern lines (`.about`): 10.5 under the plate, then three lines (13.8, 14.4
/// and 12 high) 3 apart.
const ABOUT_GAP: f32 = 10.5;
const ABOUT_H: f32 = 13.8 + 3.0 + 14.4 + 3.0 + 12.0;
/// What is left of the panel's whole points under the pattern's last line: the plate is then the
/// drawing's 166.5 in a panel of 224.
const ABOUT_REST: f32 = 0.8;
/// The run so far, at the readout's last step: 10 under the pattern, six caption lines 3 apart.
const RUN_GAP: f32 = 10.0;
const RUN_LINE: f32 = 15.0;
const RUN_LINES: f32 = 6.0;

/// The readout's plate in its panel at `step`: all of it at the first; from the second, what the
/// pattern's lines under it leave, and at the last the run so far under those.
fn readout_plate(r: Rect, step: usize) -> Rect {
  let below = match step {
    0 => 0.0,
    1 => ABOUT_GAP + ABOUT_H + ABOUT_REST,
    _ => ABOUT_GAP + ABOUT_H + RUN_GAP + RUN_LINES * RUN_LINE - 3.0 + ABOUT_REST,
  };
  Rect::from_min_max(r.min, pos2(r.max.x, (r.max.y - below).max(r.min.y + 1.0)))
}

/// A line of the readout painted from `x` on its line box ([`set_line`]), and named for a screen reader as what it says. How
/// wide it is.
fn said(ui: &Ui, p: &egui::Painter, x: f32, on: (f32, f32), job: egui::text::LayoutJob) -> f32 {
  let text = job.text.clone();
  let rect = set_line(p, x, Align::Min, on, job);
  ui.interact(rect, Id::unique(("readout line", &text)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
  rect.width()
}

/// `b`'s sections after `a`'s, as one job.
fn append_job(a: &mut egui::text::LayoutJob, b: egui::text::LayoutJob) {
  let at = a.text.len();
  a.text.push_str(&b.text);
  for mut sec in b.sections {
    sec.byte_range = (sec.byte_range.start + at)..(sec.byte_range.end + at);
    a.sections.push(sec);
  }
}

/// `text` on one line of at most `width`, cut with an ellipsis where it is longer ([`line::cut`]), in
/// one face: a file's name keeps its digits in its own.
fn one_line(p: &egui::Painter, text: &str, font: &egui::FontId, color: Color32, width: f32) -> egui::text::LayoutJob {
  let mut j = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), color);
  line::cut(p, &mut j, width);
  j
}

/// Text painted with its numbers in the monospace face, placed by `align` at `at`.
fn paint(painter: &egui::Painter, at: Pos2, align: Align2, text: &str, font: egui::FontId, color: Color32) {
  let g = painter.layout_job(theme::job(text, font, color));
  let r = align.anchor_size(at, g.size());
  painter.galley(r.min, g, color);
}

/// A day, from seconds since 1970: `2026-12-06`.
fn date(secs: u64) -> String {
  if secs == 0 {
    return String::new();
  }
  // civil from days (Howard Hinnant's algorithm)
  let z = (secs / 86_400) as i64 + 719_468;
  let era = z.div_euclid(146_097);
  let doe = z - era * 146_097;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let y = yoe + era * 400;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let d = doy - (153 * mp + 2) / 5 + 1;
  let m = if mp < 10 { mp + 3 } else { mp - 9 };
  format!("{}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}
