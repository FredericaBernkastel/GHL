//! Buttons: a word that does something, a tool that is an icon, and the small ones at a panel's head.

use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Response, Role, Sense, Ui, Vec2};

use crate::{
  draw::{between, Cut},
  face, focus_ring,
  icons::Icons,
  id_of, key_job, named, pen,
  theme::{self, Ink},
  touch, Pen, Stand, Under,
};

/// What a button is among those beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
  #[default]
  Plain,
  /// the one action a place asks for: warm
  Main,
  /// words alone, a fill under the pointer
  Quiet,
  /// an edge and no fill
  Line,
  /// what cannot be taken back
  Warn,
}

/// How high a button is, and what goes with that.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measure {
  high: f32,
  pad: f32,
  cut: f32,
  mark: f32,
  cap: bool,
}

const LARGE: Measure = Measure { high: 28.0, pad: 16.0, cut: 7.0, mark: 7.0, cap: false };
const SMALL: Measure = Measure { high: 23.0, pad: 11.0, cut: 6.0, mark: 5.0, cap: true };
const LOW: Measure = Measure { high: 20.0, pad: 8.0, cut: 6.0, mark: 5.0, cap: true };
const GAP: f32 = 7.0;
const ICON: f32 = 14.0;

/// A button (`.k-btn`): a plate with two opposite corners cut, its edge marked as a target's is.
#[derive(Clone, Copy, Debug)]
pub struct Button<'a> {
  name: &'a str,
  words: &'a str,
  icon: Option<&'a str>,
  key: Option<&'a str>,
  kind: Kind,
  measure: Measure,
  least: f32,
  stand: Stand<'a>,
}

impl<'a> Button<'a> {
  /// `name`: what it does; `words`: what is written on it.
  pub fn new(name: &'a str, words: &'a str) -> Self {
    Button { name, words, icon: None, key: None, kind: Kind::Plain, measure: LARGE, least: 0.0, stand: Stand::default() }
  }
  pub fn kind(mut self, kind: Kind) -> Self {
    self.kind = kind;
    self
  }
  /// 23 high, its words the caption's.
  pub fn small(mut self) -> Self {
    self.measure = SMALL;
    self
  }
  /// 20 high: beside the shipped value it puts back.
  pub fn low(mut self) -> Self {
    self.measure = LOW;
    self
  }
  pub fn icon(mut self, icon: &'a str) -> Self {
    self.icon = Some(icon);
    self
  }
  /// The key that does the same, written after its words.
  pub fn key(mut self, key: Option<&'a str>) -> Self {
    self.key = key;
    self
  }
  /// At least so wide.
  pub fn least(mut self, w: f32) -> Self {
    self.least = w;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  fn font(&self) -> egui::FontId {
    if self.measure.cap {
      face::cap()
    } else {
      face::body600()
    }
  }

  /// How wide what is on it is.
  fn within(&self, p: &Painter) -> f32 {
    let w = crate::line::width(p, &theme::job(self.words, self.font(), Color32::WHITE));
    let key = self.key.map_or(0.0, |k| GAP + 2.0 + crate::line::width(p, &key_job(k, self.key_size(), false)));
    w + self.icon.map_or(0.0, |_| ICON + GAP) + key
  }

  fn key_size(&self) -> f32 {
    theme::size(if self.measure.cap { "--k-t-cap" } else { "--k-t-body" })
  }

  /// How large it is.
  pub fn size(&self, p: &Painter) -> Vec2 {
    vec2((self.within(p) + 2.0 * self.measure.pad).max(self.least).round(), self.measure.high)
  }

  /// It, its upper left corner at `at`.
  pub fn at(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, self.size(ui.painter()));
    self.show(ui, icons, r)
  }

  /// It, its upper right corner at `at`.
  pub fn up_to(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> Response {
    let s = self.size(ui.painter());
    self.show(ui, icons, Rect::from_min_size(pos2(at.x - s.x, at.y), s))
  }

  /// It in `r`, what is on it in the middle.
  pub fn show(self, ui: &Ui, icons: &mut Icons, r: Rect) -> Response {
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    named(&resp, Role::Button, &self.stand, self.name);
    let pen = pen(ui, &self.stand);
    let m = self.measure;
    let (chrome, bg) = (Ink::chrome(), Ink::bg());
    let all = r.width().max(r.height());
    // its fill, its edge and how long the marks on that are, its words
    let mut long = match under {
      Under::Rest => m.mark,
      Under::Over => 12.0,
      Under::Down => all,
    };
    let lit = under != Under::Rest;
    let edge = |rest: Option<Color32>| if lit { Some(Ink::glow()) } else { rest };
    let faint = pen.mix(Ink::chrome2(), 0.75);
    let (fill, line, ink) = match (self.kind, under) {
      (Kind::Plain, Under::Rest) => (Some(pen.at(chrome, "--k-s4")), Some(faint), Ink::ink()),
      (Kind::Plain, Under::Over) => (Some(pen.at(chrome, "--k-s5")), edge(None), Ink::ink()),
      (Kind::Main, Under::Rest) => (Some(pen.ink(Ink::hot())), None, bg),
      (Kind::Main, Under::Over) => (Some(between(Color32::WHITE, 0.18, Ink::hot())), Some(Color32::WHITE), bg),
      (Kind::Main, Under::Down) => (Some(between(Color32::BLACK, 0.18, Ink::hot())), edge(None), bg),
      (Kind::Quiet, Under::Rest) => (None, None, Ink::ink2()),
      (Kind::Quiet, Under::Over) => (Some(pen.at(chrome, "--k-s3")), edge(None), Ink::ink()),
      (Kind::Line, Under::Rest) => (None, Some(faint), Ink::ink()),
      (Kind::Line, Under::Over) => (Some(pen.at(chrome, "--k-s3")), edge(None), Ink::ink()),
      (Kind::Warn, Under::Rest) => (Some(pen.mix(Ink::warn(), 0.2)), Some(pen.ink(Ink::warn())), Ink::warn()),
      (Kind::Warn, Under::Over) => (Some(pen.mix(Ink::warn(), 0.34)), Some(Ink::warn()), Ink::warn()),
      (Kind::Warn, Under::Down) => (Some(Ink::warn()), Some(Ink::warn()), bg),
      (_, Under::Down) => (Some(pen.at(chrome, "--k-s6")), edge(None), bg),
    };
    if self.kind == Kind::Line {
      long = all;
    }
    let cut = Cut::two(m.cut);
    if let Some(c) = fill {
      pen.cut(r, cut, c);
    }
    match (self.stand.focus, line) {
      (true, _) => focus_ring(&pen, r, cut),
      (false, Some(c)) => pen.marks(r, cut, long, c),
      _ => {}
    }
    let over = pen.over(fill.unwrap_or(pen.on));
    let mid = r.center().y;
    let mut x = r.center().x - self.within(&pen.p) / 2.0;
    if let Some(i) = self.icon {
      over.icon(icons, i, pos2(x, mid - ICON / 2.0), ICON, ink);
      x += ICON + GAP;
    }
    let font = self.font();
    x = over.text(x, Align::Min, (mid, font.size), theme::job(self.words, font, ink)).max.x;
    if let Some(k) = self.key {
      let size = self.key_size();
      over.text(x + GAP + 2.0, Align::Min, (mid, size), key_job(k, size, ink == bg));
    }
    resp
  }
}

/// A tool (`.k-tool`): an icon on a square whose upper right corner is cut; one that stays on is warm.
#[derive(Clone, Copy, Debug)]
pub struct Tool<'a> {
  name: &'a str,
  icon: &'a str,
  on: bool,
  small: bool,
  stand: Stand<'a>,
}

impl<'a> Tool<'a> {
  pub fn new(name: &'a str, icon: &'a str) -> Self {
    Tool { name, icon, on: false, small: false, stand: Stand::default() }
  }
  pub fn on(mut self, on: bool) -> Self {
    self.on = on;
    self
  }
  /// The field's height, its icon of 14: among small things.
  pub fn small(mut self) -> Self {
    self.small = true;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }
  /// Its side.
  pub fn side(&self) -> f32 {
    if self.small {
      23.0
    } else {
      32.0
    }
  }

  pub fn at(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, Vec2::splat(self.side()));
    // (one that cannot be used is drawn as such, not fainter)
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    named(&resp, Role::Button, &self.stand, self.name);
    let pen = Pen::of(ui);
    let (chrome, hot, bg) = (Ink::chrome(), Ink::hot(), Ink::bg());
    let (fill, ink, marks) = match (self.stand.off.is_some(), self.on, under) {
      (true, ..) => (pen.at(chrome, "--k-s1"), Ink::ink3(), None),
      (_, true, Under::Rest) => (hot, bg, None),
      (_, true, Under::Over) => (between(Color32::WHITE, 0.18, hot), bg, Some(Color32::WHITE)),
      (_, true, Under::Down) => (between(Color32::BLACK, 0.18, hot), bg, None),
      (_, false, Under::Rest) => (pen.at(chrome, "--k-s3"), Ink::glow(), None),
      (_, false, Under::Over) => (pen.at(chrome, "--k-s4"), Ink::ink(), Some(Ink::glow())),
      (_, false, Under::Down) => (pen.at(chrome, "--k-s6"), bg, None),
    };
    let cut = Cut::tr(if self.small { 6.0 } else { 8.0 });
    pen.cut(r, cut, fill);
    if let Some(c) = marks {
      pen.marks(r, cut, 7.0, c);
    }
    let side = if self.small { 14.0 } else { 24.0 };
    pen.icon(icons, self.icon, r.min + Vec2::splat((r.width() - side) / 2.0), side, ink);
    if self.stand.focus {
      focus_ring(&pen, r, cut);
    }
    resp
  }
}

/// One of several that a digit chooses (`.k-tile`): the digit cut out of a plate whose upper right corner is cut. The one in use is warm, one with
/// nothing under it faint. It may stand over the universe with no plate under it, which then shows through.
#[derive(Clone, Copy, Debug)]
pub struct Tile<'a> {
  name: &'a str,
  digit: &'a str,
  on: bool,
  empty: bool,
  stand: Stand<'a>,
}

impl<'a> Tile<'a> {
  /// A large one, and one of a set of nine.
  pub const LARGE: Vec2 = vec2(87.0, 56.0);
  pub const SMALL: Vec2 = vec2(44.0, 30.0);

  pub fn new(name: &'a str, digit: &'a str) -> Self {
    Tile { name, digit, on: false, empty: false, stand: Stand::default() }
  }
  pub fn on(mut self, on: bool) -> Self {
    self.on = on;
    self
  }
  pub fn empty(mut self, empty: bool) -> Self {
    self.empty = empty;
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  /// It in `r`, [`Tile::SMALL`] or [`Tile::LARGE`].
  pub fn show(self, ui: &Ui, r: Rect) -> Response {
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click(), &self.stand);
    let (on, able, name) = (self.on, self.stand.off.is_none(), self.name);
    resp.widget_info(|| egui::WidgetInfo::selected(Role::RadioButton, able, on, name));
    let pen = pen(ui, &self.stand);
    let (chrome, hot, bg) = (Ink::chrome(), Ink::hot(), Ink::bg());
    let k = |token: &str| theme::strength(token);
    let (fill, ink) = match (self.on, self.empty, under) {
      (true, _, Under::Rest) => (pen.ink(hot), bg),
      (true, _, Under::Over) => (between(Color32::WHITE, 0.18, hot), bg),
      (true, _, Under::Down) => (between(Color32::BLACK, 0.18, hot), bg),
      (_, true, Under::Rest) => (pen.veil(chrome, k("--k-s2")), Ink::ink3()),
      (_, true, Under::Over) => (pen.veil(chrome, k("--k-s4")), Ink::ink()),
      (_, false, Under::Rest) => (pen.veil(chrome, k("--k-s5")), bg),
      (_, false, Under::Over) => (pen.veil(chrome, k("--k-s6")), bg),
      (_, _, Under::Down) => (Ink::glow(), bg),
    };
    let large = r.height() > Self::SMALL.y;
    let cut = Cut::tr(if large { 14.0 } else { 8.0 });
    pen.cut(r, cut, fill);
    let size = if large { theme::size("--k-t-big") } else { 22.0 };
    pen.text(r.center().x, Align::Center, (r.center().y, size), face::plain(self.digit, face::num(size), pen.ink(ink)));
    if self.stand.focus {
      focus_ring(&pen, r, cut);
    }
    resp
  }
}

/// One of the small buttons at a panel's head (`.k-ctl > i`): 18 square, an icon of 12; warm while what it says holds.
#[derive(Clone, Copy, Debug)]
pub struct Ctl<'a> {
  name: &'a str,
  icon: &'a str,
  hot: bool,
  side: f32,
  strong: bool,
  sense: Sense,
  stand: Stand<'a>,
}

impl<'a> Ctl<'a> {
  pub const SIDE: f32 = 18.0;

  pub fn new(name: &'a str, icon: &'a str) -> Self {
    Ctl { name, icon, hot: false, side: 12.0, strong: false, sense: Sense::click(), stand: Stand::default() }
  }
  pub fn hot(mut self, hot: bool) -> Self {
    self.hot = hot;
    self
  }
  /// Its icon `side` a side: an odd one keeps an odd icon's level arm on one row of pixels.
  pub fn icon_side(mut self, side: f32) -> Self {
    self.side = side;
    self
  }
  /// It can be taken along as well as pressed.
  pub fn dragged(mut self, is: bool) -> Self {
    self.sense = if is { Sense::click_and_drag() } else { Sense::click() };
    self
  }
  pub fn stand(mut self, stand: Stand<'a>) -> Self {
    self.stand = stand;
    self
  }

  /// Stronger at rest: it stands on no plate of its own (the chain on a seam).
  pub fn strong(mut self) -> Self {
    self.strong = true;
    self
  }

  pub fn at(self, ui: &Ui, icons: &mut Icons, at: Pos2) -> Response {
    let r = Rect::from_min_size(at, Vec2::splat(Self::SIDE));
    let (resp, under) = touch(ui, r, id_of(ui, self.name), self.sense, &self.stand);
    named(&resp, Role::Button, &self.stand, self.name);
    let pen = pen(ui, &self.stand);
    let (fill, ink) = match (self.hot, under) {
      (true, Under::Rest) => (Ink::hot(), Ink::bg()),
      (true, _) => (between(Color32::WHITE, 0.18, Ink::hot()), Ink::bg()),
      (false, Under::Rest) => (pen.at(Ink::chrome(), if self.strong { "--k-s4" } else { "--k-s2" }), Ink::ink3()),
      (false, _) => (pen.at(Ink::chrome(), if self.strong { "--k-s5" } else { "--k-s4" }), Ink::ink()),
    };
    pen.rect(r, fill);
    let over = pen.over(fill);
    over.icon(icons, self.icon, r.min + Vec2::splat(((Self::SIDE - self.side) / 2.0).ceil()), self.side, ink);
    resp
  }
}

/// The tab at a panel's edge that puts it away and brings it back (`.k-grip`): its outer corners cut by 8, an icon of 12 in its middle.
#[derive(Clone, Copy, Debug)]
pub struct Grip<'a> {
  name: &'a str,
  icon: &'a str,
  mirrored: bool,
}

impl<'a> Grip<'a> {
  pub fn new(name: &'a str, icon: &'a str) -> Self {
    Grip { name, icon, mirrored: false }
  }
  /// It stands at its panel's left edge.
  pub fn mirrored(mut self, is: bool) -> Self {
    self.mirrored = is;
    self
  }

  pub fn show(self, ui: &Ui, icons: &mut Icons, r: Rect) -> Response {
    // (a drag on it is its own too, and moves nothing: the edge under it is sized beside the tab, not through it)
    let (resp, under) = touch(ui, r, id_of(ui, self.name), Sense::click_and_drag(), &Stand::default());
    named(&resp, Role::Button, &Stand::default(), self.name);
    let pen = Pen::of(ui);
    let over = under != Under::Rest;
    let (near, far) = if self.mirrored { (r.max.x, r.min.x) } else { (r.min.x, r.max.x) };
    let fill = pen.at(Ink::chrome(), if over { "--k-s5" } else { "--k-s4" });
    pen.poly(vec![pos2(near, r.min.y), pos2(far, r.min.y + 8.0), pos2(far, r.max.y - 8.0), pos2(near, r.max.y)], fill);
    pen.over(fill).icon(icons, self.icon, r.center() - Vec2::splat(6.0), 12.0, if over { Ink::ink() } else { Ink::ink2() });
    resp
  }
}
