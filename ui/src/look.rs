//! What a colour of the chrome may be (ui/spec.html, Making it one's own: a theme changes the chrome and nothing that means something): whether
//! words can be read in it on a plate, and whether it can be told from the colours that mean something else. And what egui is told of a window
//! whose chrome is larger than its own size.

use std::sync::OnceLock;

use egui::{Color32, Event, MouseWheelUnit, RawInput};

use crate::{
  compose::theme::{self, to_linear, Ink},
  settings::Rgb,
};

/// The least contrast of words with what they stand on (WCAG 2.2, 1.4.3).
pub const WORDS: f32 = 4.5;
/// The least distance of the accent from a colour with a meaning of its own, in OKLab: at a hundredth two colours side by side are told apart,
/// at ten times that one is not taken for the other alone.
pub const APART: f32 = 0.10;

/// A lit plate, the lightest ground the chrome's words stand on.
pub const PLATE: Color32 = Color32::from_rgb(0x0B, 0x1A, 0x24);

/// The kit's own accent.
pub fn shipped_accent() -> Rgb {
  Rgb::of(theme::shipped_accent())
}

/// The colours that mean something, or are the words': what each is of.
pub fn meanings() -> [(&'static str, Color32); 9] {
  [
    ("the recursion", Ink::eng("recursion")),
    ("plain cells", Ink::eng("tiles")),
    ("the events", Ink::eng("events")),
    ("the GPU", Ink::eng("gpu")),
    ("a warning", Ink::warn()),
    ("what is changed", Ink::hot()),
    ("what is well", Ink::good()),
    ("the words", Ink::ink()),
    ("the numbers", Ink::glow()),
  ]
}

fn linear(c: Color32) -> [f32; 3] {
  [c.r(), c.g(), c.b()].map(|u| to_linear(u as f32 / 255.0))
}

/// How bright `a` is of `b`, or `b` of `a`, whichever is the brighter (WCAG's contrast): 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
  let light = |c| {
    let [r, g, b] = linear(c);
    0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
  };
  let (a, b) = (light(a), light(b));
  a.max(b) / a.min(b)
}

/// Björn Ottosson's OKLab, in which as far apart is as different.
fn oklab(c: Color32) -> [f32; 3] {
  let [r, g, b] = linear(c);
  let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
  let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
  let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
  [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

fn between(a: [f32; 3], b: [f32; 3]) -> f32 {
  a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
}

/// How far apart two colours are.
pub fn apart(a: Color32, b: Color32) -> f32 {
  between(oklab(a), oklab(b))
}

/// A colour with a meaning of its own, and how far another is from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
  pub of: &'static str,
  pub colour: Color32,
  pub far: f32,
}

/// The colour with a meaning that `c` is nearest to. (A picker asks for every hue there is.)
pub fn nearest(c: Color32) -> Near {
  static OF: OnceLock<Vec<(&'static str, Color32, [f32; 3])>> = OnceLock::new();
  let of = OF.get_or_init(|| meanings().into_iter().map(|(of, m)| (of, m, oklab(m))).collect());
  let c = oklab(c);
  of.iter().map(|&(of, colour, m)| Near { of, colour, far: between(c, m) }).min_by(|a, b| a.far.total_cmp(&b.far)).expect("there are some")
}

/// Why `c` cannot be the accent, where it cannot: the rest of a sentence that begins with it.
pub fn accent_wrong(c: Rgb) -> Option<String> {
  let c = c.ink();
  let words = contrast(c, PLATE);
  if words < WORDS {
    return Some(format!("its words would stand at {words:.1} to 1 on a plate, of {WORDS} at the least"));
  }
  let Near { of, far, .. } = nearest(c);
  (far < APART).then(|| format!("it is {far:.2} from the colour of {of}, of {APART:.2} at the least"))
}

/// What a window says to egui, told as it is where the chrome is drawn `k` times its own size (`own.look`): each of its points is `k` of the
/// display's, so there are fewer of them, and the pointer is fewer of them from the corner. (egui's own factor is in force a build later than it is
/// set, with the pointer where it would have been: a window that is sized by hand would tremble.)
pub fn magnify(raw: &mut RawInput, k: f32) {
  if k == 1.0 {
    return;
  }
  let id = raw.viewport_id;
  if let Some(v) = raw.viewports.get_mut(&id) {
    v.native_pixels_per_point = Some(v.native_pixels_per_point.unwrap_or(1.0) * k);
  }
  raw.screen_rect = raw.screen_rect.map(|r| r / k);
  for e in &mut raw.events {
    match e {
      Event::PointerMoved(at) | Event::PointerButton { pos: at, .. } | Event::Touch { pos: at, .. } => *at = (at.to_vec2() / k).to_pos2(),
      Event::MouseWheel { unit: MouseWheelUnit::Point, delta, .. } => *delta /= k,
      _ => {}
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_window_of_a_larger_chrome_has_fewer_points_and_its_pointer_is_where_it_was() {
    use egui::{pos2, vec2, Rect};
    let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0))), ..Default::default() };
    raw.viewports.get_mut(&raw.viewport_id).expect("the window").native_pixels_per_point = Some(1.5);
    let wheel = |unit| Event::MouseWheel { unit, delta: vec2(0.0, 40.0), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown };
    raw.events = vec![Event::PointerMoved(pos2(960.0, 540.0)), wheel(MouseWheelUnit::Point), wheel(MouseWheelUnit::Line)];
    let was = raw.clone();
    magnify(&mut raw, 1.0);
    assert_eq!(format!("{raw:?}"), format!("{was:?}"));
    magnify(&mut raw, 1.25);
    assert_eq!((raw.screen_rect.map(|r| r.size()), raw.viewport().native_pixels_per_point), (Some(vec2(1536.0, 864.0)), Some(1.875)));
    assert_eq!(raw.events[0], Event::PointerMoved(pos2(768.0, 432.0)));
    assert!(matches!(raw.events[1..], [Event::MouseWheel { delta: a, .. }, Event::MouseWheel { delta: b, .. }] if a.y == 32.0 && b.y == 40.0), "a notch is a notch: {:?}", raw.events);
    let seen = |k| {
      let ctx = egui::Context::default();
      let (mut raw, mut at) = (was.clone(), None);
      magnify(&mut raw, k);
      let built = ctx.run_ui(raw, |ui| at = Some((ui.ctx().content_rect().size() * ui.ctx().pixels_per_point(), ui.ctx().pointer_latest_pos().unwrap_or_default().to_vec2() * ui.ctx().pixels_per_point())));
      { built }.textures_delta.clear();
      at.expect("built")
    };
    assert_eq!(seen(1.0), seen(1.25), "the same pixels");
  }

  #[test]
  fn the_colours_with_a_meaning_and_what_cannot_be_read_are_no_accent_and_the_kits_own_is_one() {
    let of = Rgb::of;
    assert_eq!(accent_wrong(shipped_accent()), None);
    assert!(contrast(Ink::accent(), Ink::bg()) > 12.9 && (contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 1e-3);
    for (name, c) in meanings() {
      assert!(accent_wrong(of(c)).is_some(), "{name}");
    }
    let dark = accent_wrong(Rgb([0x10, 0x40, 0x70])).expect("too dark");
    assert!(dark.contains("to 1 on a plate"), "{dark}");
    let near = accent_wrong(Rgb([0x5A, 0xB8, 0xEC])).expect("the events'");
    assert!(near.contains("the events"), "{near}");
    // (the figures the drawing was made with)
    assert!((apart(Ink::accent(), Ink::eng("events")) - 0.151).abs() < 2e-3 && (apart(Ink::accent(), Ink::warn()) - 0.380).abs() < 2e-3);
  }
}
