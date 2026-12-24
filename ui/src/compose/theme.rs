//! The product's tokens (ui/spec.html, The kit), exported from the specification into
//! `data/tokens.json` and held equal to it by a test: colours, faces and sizes, as egui's style.

use std::{collections::BTreeMap, sync::OnceLock};

use egui::{Color32, FontFamily, FontId};

use super::line::Metrics;

pub const TOKENS: &str = include_str!("../../data/tokens.json");

/// The token block, parsed once.
pub fn tokens() -> &'static BTreeMap<String, String> {
  static T: OnceLock<BTreeMap<String, String>> = OnceLock::new();
  T.get_or_init(|| {
    let v: BTreeMap<String, BTreeMap<String, String>> = serde_json::from_str(TOKENS).expect("data/tokens.json, exported from ui/spec.html");
    v.get(".app").cloned().unwrap_or_default()
  })
}

/// A colour token, `#RRGGBB`.
pub fn color(name: &str) -> Color32 {
  let hex = tokens().get(name).map(|s| s.trim().trim_start_matches('#').to_string()).unwrap_or_default();
  let v = u32::from_str_radix(&hex, 16).unwrap_or(0xFF00FF);
  Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// A size token in pixels (`12px`), as points.
pub fn size(name: &str) -> f32 {
  tokens().get(name).and_then(|s| s.trim().trim_end_matches("px").parse().ok()).unwrap_or(12.0)
}

/// The kit's colours by role.
pub struct Ink;

/// A colour worked out once: the tokens are the build's, and the visuals ask for their colours
/// thousands of times a frame.
macro_rules! once {
  ($e:expr) => {{
    static C: OnceLock<Color32> = OnceLock::new();
    *C.get_or_init(|| $e)
  }};
}

impl Ink {
  pub fn bg() -> Color32 {
    once!(color("--c-bg"))
  }
  pub fn plate() -> Color32 {
    once!(color("--c-bg2"))
  }
  pub fn raised() -> Color32 {
    once!(color("--c-bg3"))
  }
  pub fn line() -> Color32 {
    once!(color("--c-line"))
  }
  pub fn ink() -> Color32 {
    once!(color("--c-ink"))
  }
  pub fn ink2() -> Color32 {
    once!(color("--c-ink2"))
  }
  pub fn ink3() -> Color32 {
    once!(color("--c-ink3"))
  }
  pub fn holo() -> Color32 {
    once!(color("--c-holo"))
  }
  pub fn accent() -> Color32 {
    once!(color("--c-accent"))
  }
  pub fn on_accent() -> Color32 {
    once!(color("--c-on-accent"))
  }
  pub fn warn() -> Color32 {
    once!(color("--c-warn"))
  }
  pub fn good() -> Color32 {
    once!(color("--c-good"))
  }
  pub fn hot() -> Color32 {
    once!(color("--c-hot"))
  }
  pub fn glow() -> Color32 {
    once!(color("--c-glow"))
  }
  pub fn holo2() -> Color32 {
    once!(color("--c-holo2"))
  }
  pub fn cool() -> Color32 {
    once!(color("--c-cool"))
  }
  /// An engine's colour: `recursion`, `tiles`, `events`, `gpu`.
  pub fn eng(name: &str) -> Color32 {
    color(&format!("--c-eng-{name}"))
  }
  /// `--k-chrome`: the holo blue at the chrome's light (`--k-l-chrome` of paper white), mixed in
  /// linear light toward black.
  pub fn chrome() -> Color32 {
    once!(dim_linear(Ink::holo(), light("--k-l-chrome")))
  }
  /// `--k-chrome2`: the second holo blue at the chrome's light.
  pub fn chrome2() -> Color32 {
    once!(dim_linear(Ink::holo2(), light("--k-l-chrome")))
  }
}

/// A level of light token (`--k-l-chrome`: 0.6).
pub fn light(name: &str) -> f32 {
  tokens().get(name).and_then(|s| s.trim().parse().ok()).unwrap_or(1.0)
}

/// A strength token (`--k-s2`: 10%), as a fraction.
pub fn strength(name: &str) -> f32 {
  tokens().get(name).and_then(|s| s.trim().trim_end_matches('%').parse::<f32>().ok()).map_or(0.1, |p| p / 100.0)
}

/// A level of sRGB (0 to 1) as linear light, and back.
pub fn to_linear(x: f32) -> f32 {
  if x <= 0.04045 {
    x / 12.92
  } else {
    ((x + 0.055) / 1.055).powf(2.4)
  }
}
pub fn from_linear(x: f32) -> f32 {
  (if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0)
}

/// `color-mix(in srgb-linear, c k*100%, #000)`: `c` toward black in linear light.
pub fn dim_linear(c: Color32, k: f32) -> Color32 {
  let lin = |u: u8| to_linear(u as f32 / 255.0);
  let enc = |x: f32| (from_linear(x) * 255.0).round() as u8;
  Color32::from_rgb(enc(lin(c.r()) * k), enc(lin(c.g()) * k), enc(lin(c.b()) * k))
}

/// `color-mix(in srgb, c p, transparent)`: `c` at the strength `p`.
pub fn at(c: Color32, p: f32) -> Color32 {
  Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (p.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// `top` over `under`, both premultiplied, composited once as the drawings composite layers: on
/// sRGB values. Drawn as one colour, it lies over what is under it as the two would in the
/// drawing, on a target in linear light too (`halo`).
pub fn over(top: Color32, under: Color32) -> Color32 {
  let k = 1.0 - top.a() as f32 / 255.0;
  let ch = |t: u8, u: u8| (t as f32 + u as f32 * k).round().min(255.0) as u8;
  Color32::from_rgba_premultiplied(ch(top.r(), under.r()), ch(top.g(), under.g()), ch(top.b(), under.b()), ch(top.a(), under.a()))
}

/// The kit's sizes as the main window's drawing sets them, for the instruments drawn after it: a
/// token's size in pixels, as points (`--k-t-head` 30, `--k-t-cap` 10, `--k-t-body` 12).
pub fn kit_font(token: &str) -> FontId {
  FontId::new(size(token), FontFamily::Proportional)
}

/// The kit's caption's face (`.k-cap`, `.k-tag`: 600 at `--k-t-cap`).
pub fn kit_cap() -> FontId {
  FontId::new(size("--k-t-cap"), semibold())
}

/// The kit's caption (`.k-cap`: 600, ink2), its tag (`.k-tag`: 600, uppercase, letter-spaced, ink3).
pub fn tag_job(text: &str) -> egui::text::LayoutJob {
  tag_job_at(text, 1.0)
}

/// [`tag_job`] drawn `k` times as large (the console's honeycomb, made larger).
pub fn tag_job_at(text: &str, k: f32) -> egui::text::LayoutJob {
  let mut job = egui::text::LayoutJob::default();
  let f = FontId::new(size("--k-t-cap") * k, semibold());
  for ch in text.to_uppercase().chars() {
    job.append(&ch.to_string(), 0.0, egui::TextFormat { font_id: f.clone(), color: Ink::ink3(), extra_letter_spacing: f.size * 0.06, ..Default::default() });
  }
  job
}

/// The faces: Rajdhani for words, Cascadia Mono for file names and numbers that line up.
pub fn body() -> FontId {
  FontId::new(size("--k-t-body") + 2.0, FontFamily::Proportional)
}
pub fn label() -> FontId {
  FontId::new(size("--k-t-label"), FontFamily::Proportional)
}
pub fn cap() -> FontId {
  FontId::new(size("--k-t-cap") + 2.0, FontFamily::Proportional)
}
pub fn num() -> FontId {
  FontId::new(size("--k-t-num") - 4.0, FontFamily::Proportional)
}
pub fn head() -> FontId {
  FontId::new(size("--k-t-head") - 8.0, FontFamily::Proportional)
}
pub fn big() -> FontId {
  FontId::new(size("--k-t-big"), FontFamily::Proportional)
}
pub fn mono() -> FontId {
  FontId::new(size("--k-t-body") + 1.0, FontFamily::Monospace)
}

/// Rajdhani SemiBold, the kit's weight 600.
pub fn semibold() -> FontFamily {
  FontFamily::Name("semibold".into())
}

/// Rajdhani at 700: the dial's engine.
pub fn bold() -> FontFamily {
  FontFamily::Name("bold".into())
}

/// Rajdhani at 300: the times sign of the dial's figure.
pub fn light_face() -> FontFamily {
  FontFamily::Name("light".into())
}

/// The family numbers are set in: Share Tech Mono (decided 2026-12-06), every digit as wide as the
/// others, so that a number that changes keeps the width and the place of each of its digits.
pub fn numbers() -> FontFamily {
  FontFamily::Name("numbers".into())
}

/// How large a number among words is set: Share Tech Mono's capitals stand at 0.70 of its size,
/// Rajdhani's at 0.64, so at 0.92 of the words' size its digits are as tall as their capitals.
pub const NUM_SCALE: f32 = 0.92;

/// The numbers' face at the size of `font`.
pub fn num_of(font: &FontId) -> FontId {
  FontId::new(font.size, numbers())
}

/// What a line of `font` is laid out with ([`super::line`]), as egui has it: the faces' own ascents and heights, a thousandth of
/// their size each, to a 32nd of a point.
pub fn metrics(font: &FontId) -> Metrics {
  let (ascent, descent) = match &font.family {
    f if *f == numbers() => (0.885, 0.242),
    FontFamily::Monospace => (0.9277, 0.2344),
    _ => (0.930, 0.346),
  };
  let ui = |v: f32| (v * font.size * 32.0).round() / 32.0;
  Metrics { ascent: ui(ascent), height: ui(ascent) + ui(descent) }
}

/// Whether the character at `i` belongs to a number: a digit, or a comma or a point between two.
fn numeric(chars: &[char], i: usize) -> bool {
  let c = chars[i];
  if c.is_ascii_digit() {
    return true;
  }
  matches!(c, ',' | '.') && i > 0 && i + 1 < chars.len() && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit()
}

/// Whether a character joins a run of digits to a name (`hutton32b`, `golly-5.1-win`): a run
/// that touches one is part of the name, set in the name's face.
fn joins(c: Option<&char>) -> bool {
  c.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '-'))
}

/// [`job`] wrapped at `width` points.
pub fn job_wrapped(text: &str, font: FontId, color: Color32, width: f32) -> egui::text::LayoutJob {
  let mut j = job(text, font, color);
  j.wrap.max_width = width.max(1.0);
  j
}

/// `text` laid out with its words in `font` and its numbers in the numbers' face, as tall as the
/// words' capitals and on their baseline.
pub fn job(text: &str, font: FontId, color: Color32) -> egui::text::LayoutJob {
  let chars: Vec<char> = text.chars().collect();
  let mono = FontId::new(font.size * NUM_SCALE, numbers());
  // egui sets the foot of a smaller face's line on the row's, a pixel or two under the words' baseline: the numbers' line is made
  // as high as puts the two baselines on one
  let (w, n) = (metrics(&font), metrics(&mono));
  let high = 2.0 * (n.ascent + w.height - w.ascent) - n.height;
  let mut job = egui::text::LayoutJob::default();
  let mut i = 0;
  while i < chars.len() {
    let n = numeric(&chars, i);
    let start = i;
    while i < chars.len() && numeric(&chars, i) == n {
      i += 1;
    }
    let run: String = chars[start..i].iter().collect();
    let in_name = n && (joins(start.checked_sub(1).and_then(|k| chars.get(k))) || joins(chars.get(i)));
    let (f, line_height) = if n && !in_name { (mono.clone(), Some(high)) } else { (font.clone(), None) };
    job.append(&run, 0.0, egui::TextFormat { font_id: f, color, line_height, ..Default::default() });
  }
  // (a number by itself has no words to stand beside: its line is its own)
  if job.sections.iter().all(|s| s.format.line_height.is_some()) {
    job.sections.iter_mut().for_each(|s| s.format.line_height = None);
  }
  job
}

/// Share Tech Mono (Carrois Type Design, SIL Open Font Licence 1.1), shipped with the program: the
/// numbers' face.
pub const SHARE_TECH_MONO: &[u8] = include_bytes!("../../fonts/share-tech-mono/ShareTechMono-Regular.ttf");

/// Rajdhani, shipped with the program.
pub const RAJDHANI_MEDIUM: &[u8] = include_bytes!("../../fonts/rajdhani/Rajdhani-Medium.ttf");
pub const RAJDHANI_SEMIBOLD: &[u8] = include_bytes!("../../fonts/rajdhani/Rajdhani-SemiBold.ttf");
pub const RAJDHANI_BOLD: &[u8] = include_bytes!("../../fonts/rajdhani/Rajdhani-Bold.ttf");
pub const RAJDHANI_LIGHT: &[u8] = include_bytes!("../../fonts/rajdhani/Rajdhani-Light.ttf");

/// The fonts and the style of the kit on an egui context. `mono`: Cascadia Mono's bytes, where
/// Windows has it.
pub fn install(ctx: &egui::Context, cascadia: Option<Vec<u8>>) {
  let mut fonts = egui::FontDefinitions::default();
  fonts.font_data.insert("rajdhani".into(), egui::FontData::from_static(RAJDHANI_MEDIUM).into());
  fonts.font_data.insert("rajdhani-semibold".into(), egui::FontData::from_static(RAJDHANI_SEMIBOLD).into());
  fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "rajdhani".into());
  // the kit's 600: captions, tags and the terms of the visuals (`.k-cap`, `.k-tag`, `dt`)
  fonts.families.insert(semibold(), vec!["rajdhani-semibold".into(), "rajdhani".into()]);
  // the kit's 700: the dial's engine
  fonts.font_data.insert("rajdhani-bold".into(), egui::FontData::from_static(RAJDHANI_BOLD).into());
  fonts.families.insert(bold(), vec!["rajdhani-bold".into(), "rajdhani".into()]);
  // and its 300: the times sign of the dial's figure
  fonts.font_data.insert("rajdhani-light".into(), egui::FontData::from_static(RAJDHANI_LIGHT).into());
  fonts.families.insert(light_face(), vec!["rajdhani-light".into(), "rajdhani".into()]);
  fonts.font_data.insert("share-tech-mono".into(), egui::FontData::from_static(SHARE_TECH_MONO).into());
  // the numbers' family: Share Tech Mono, and Rajdhani for a sign it lacks
  fonts.families.insert(numbers(), vec!["share-tech-mono".into(), "rajdhani".into()]);
  if let Some(m) = cascadia {
    fonts.font_data.insert("cascadia".into(), egui::FontData::from_owned(m).into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "cascadia".into());
    // the arrows of the keys and the signs the faces lack, last in the words' family
    fonts.families.entry(FontFamily::Proportional).or_default().push("cascadia".into());
    // and the numbers' signs neither of their faces has: the background line's spinner
    fonts.families.entry(numbers()).or_default().push("cascadia".into());
  }
  ctx.set_fonts(fonts);
  let mut style = (*ctx.global_style()).clone();
  let v = &mut style.visuals;
  *v = egui::Visuals::dark();
  v.panel_fill = Ink::plate();
  v.window_fill = Ink::plate();
  v.extreme_bg_color = color("--c-sunk");
  v.faint_bg_color = Ink::raised();
  v.override_text_color = Some(Ink::ink());
  v.window_stroke = egui::Stroke::new(1.0, Ink::line());
  v.selection.bg_fill = Ink::accent().gamma_multiply(0.35);
  v.selection.stroke = egui::Stroke::new(1.0, Ink::accent());
  v.hyperlink_color = Ink::accent();
  v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, Ink::line());
  v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, Ink::ink2());
  v.widgets.inactive.bg_fill = Ink::raised();
  v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
  v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, Ink::ink());
  v.widgets.hovered.bg_fill = Ink::holo().gamma_multiply(0.30);
  v.widgets.hovered.weak_bg_fill = Ink::holo().gamma_multiply(0.20);
  v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, Ink::holo());
  v.widgets.active.bg_fill = Ink::accent().gamma_multiply(0.4);
  v.widgets.active.weak_bg_fill = Ink::accent().gamma_multiply(0.3);
  for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
    w.corner_radius = egui::CornerRadius::ZERO;
  }
  v.window_corner_radius = egui::CornerRadius::ZERO;
  v.menu_corner_radius = egui::CornerRadius::ZERO;
  v.popup_shadow = egui::Shadow::NONE;
  v.window_shadow = egui::Shadow::NONE;
  style.text_styles.insert(egui::TextStyle::Body, body());
  style.text_styles.insert(egui::TextStyle::Button, body());
  style.text_styles.insert(egui::TextStyle::Small, cap());
  style.text_styles.insert(egui::TextStyle::Heading, head());
  style.text_styles.insert(egui::TextStyle::Monospace, mono());
  style.spacing.item_spacing = egui::vec2(6.0, 4.0);
  style.spacing.button_padding = egui::vec2(6.0, 3.0);
  // the tip: the pointer at rest for 0.4 s
  style.interaction.tooltip_delay = 0.4;
  style.interaction.show_tooltips_only_when_still = true;
  ctx.set_global_style(style);
}
