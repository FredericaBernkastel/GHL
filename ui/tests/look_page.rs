//! The page of the look (`own.look`): the accent, the size and the light of the chrome, in force at once everywhere; and what no look takes away.

use egui::vec2;
use ghl_ui::{
  app::{
    pages::{Field, Section, Value},
    App, AppConfig, Command, SettingCmd,
  },
  compose::theme::Ink,
  keys::Key,
  layout::{PanelId, MIN_H, MIN_W},
  look,
  settings::{Rgb, Settings, Theme},
  vis::VisId,
};

use crate::common::{self, app, app_sized, e2e::*, press, type_text, vis::control};

const LOOK: Section = Section::Look;

/// An accent of a person's own, as the drawing of the page has it.
const VIOLET: Rgb = Rgb([0x8F, 0x7B, 0xFF]);

fn place(a: &App, name: &str) -> usize {
  a.page(LOOK).iter().position(|s| s.name == name).unwrap_or_else(|| panic!("{name}"))
}

fn set(a: &mut App, name: &str, v: Value) {
  let i = place(a, name);
  a.apply(Command::Setting(SettingCmd::Set(LOOK, i, v)));
}

fn shot(h: &mut egui_kittest::Harness<'static, World>, rs: &egui_wgpu::RenderState) -> image::RgbaImage {
  prepare(h, rs);
  h.render().expect("the window rendered")
}

/// Where a picture has exactly the colour `c`.
fn of(img: &image::RgbaImage, c: Rgb) -> Vec<(u32, u32)> {
  img.enumerate_pixels().filter(|(_, _, p)| p.0[..3] == c.0).map(|(x, y, _)| (x, y)).collect()
}

/// spec: own.look
#[test]
fn an_accent_is_everywhere_with_the_next_frame_and_what_means_something_keeps_its_colour() {
  let mut a = app_sized(1920.0, 1080.0);
  a.settings_at(LOOK);
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  let was = shot(&mut h, &rs);
  let shipped = look::shipped_accent();
  assert!(of(&was, shipped).len() > 40 && of(&was, VIOLET).is_empty(), "guard: {} of the shipped accent", of(&was, shipped).len());
  set(&mut h.state_mut().app, "Accent", Value::Colour(VIOLET));
  h.run_steps(1);
  let now = shot(&mut h, &rs);
  assert!(of(&now, VIOLET).len() > 40, "{} of the new one", of(&now, VIOLET).len());
  // (the settings' window shows the shipped one beside a changed one, in the picker alone, which is closed)
  assert_eq!(of(&now, shipped), [], "and none of the old");
  // the engines' colours, the light of what changed, the warnings': where they were
  for name in ["recursion", "tiles", "events", "gpu"] {
    let c = Rgb::of(Ink::eng(name));
    assert_eq!(of(&was, c), of(&now, c), "{name}");
  }
  // the cells, and the space round them, away from the chrome and its light
  let app = &h.state().app;
  let chrome: Vec<egui::Rect> = app.layout.panels.iter().filter(|p| p.shown.on_screen()).map(|p| p.rect.expand(40.0)).collect();
  let mut seen = 0;
  for (x, y) in (200..1080 - 40).step_by(3).flat_map(|y| (60..1860).step_by(3).map(move |x| (x, y))) {
    if !chrome.iter().any(|r| r.contains(egui::pos2(x as f32, y as f32))) {
      assert_eq!(was.get_pixel(x, y), now.get_pixel(x, y), "at {x}, {y}");
      seen += 1;
    }
  }
  assert!(seen > 5000, "guard: {seen} places of the universe");
  // and the shipped one again
  set(&mut h.state_mut().app, "Accent", Value::Shipped);
  assert_eq!(h.state().app.settings.theme, Theme::default());
  h.run_steps(1);
  let again = shot(&mut h, &rs);
  assert_eq!(of(&again, shipped), of(&was, shipped));
}

/// A panel in a window of its own and the drawing under the chrome (the marks of the universe) have it as well.
/// spec: own.look
#[test]
fn a_window_of_a_panels_own_and_the_marks_on_the_cells_have_the_accent_too() {
  let mut a = app_sized(1280.0, 720.0);
  a.settings.theme.accent = Some(VIOLET);
  let id = PanelId::Vis(VisId::Word);
  a.settings.board.panel_mut(id).shown = ghl_ui::board::Shown::Undocked;
  a.focus = ghl_ui::app::Focus::Panel(id);
  let (mut h, rs) = harness_window(a, id, vec2(640.0, 420.0));
  h.run_steps(4);
  let img = shot(&mut h, &rs);
  assert_eq!(of(&img, look::shipped_accent()), []);
  // the universe has the keys: the reticle's dashes are of it, and nothing else on screen is another
  let mut at = egui::Pos2::ZERO;
  let mut with = |a: Option<Rgb>| {
    let mut b = app_sized(1280.0, 720.0);
    b.settings.theme.accent = a;
    let (mut h, rs) = harness(b);
    h.run_steps(4);
    let live = live_of(&mut h);
    let [x, y] = live.dynamic.marks.reticle.expect("the universe has the focus").at;
    at = egui::pos2(x, y);
    shot(&mut h, &rs)
  };
  let (was, now) = (with(None), with(Some(VIOLET)));
  let other: Vec<(u32, u32)> = was.enumerate_pixels().filter(|(x, y, p)| *p != now.get_pixel(*x, *y)).map(|(x, y, _)| (x, y)).collect();
  assert!(other.len() > 40, "{} pixels are another colour", other.len());
  for (x, y) in other {
    assert!(at.distance(egui::pos2(x as f32 + 0.5, y as f32 + 0.5)) < 80.0, "{x}, {y}, with the reticle about {at:?}");
  }
}

/// spec: own.look
#[test]
fn an_accent_that_cannot_be_read_or_is_anothers_colour_is_refused_and_says_what_would_do() {
  let mut a = app();
  a.settings_at(LOOK);
  for (hex, why) in [
    ("#123A5C", "its words would stand at 1.5 to 1 on a plate, of 4.5 at the least"),
    ("#56B4E9", "it is 0.00 from the colour of the events, of 0.10 at the least"),
    ("#E8A010", "it is 0.01 from the colour of plain cells, of 0.10 at the least"),
  ] {
    a.apply(Command::Setting(SettingCmd::Type(LOOK, place(&a, "Accent"))));
    type_text(&mut a, hex);
    let p = a.scene().settings.unwrap().picker.clone().expect("the picker, open");
    assert_eq!((p.wrong.as_deref(), p.over, p.typing), (Some(why), true, true), "{hex}");
    // Enter does not take it: it is typed on, or left
    press(&mut a, Key::Enter);
    assert!(a.settings_window.as_ref().unwrap().typing.is_some());
    press(&mut a, Key::Escape);
    assert_eq!((a.settings.theme.accent, a.settings_window.as_ref().map(|w| w.picking)), (None, Some(false)), "{hex}");
  }
  // one that can be is taken, and is there after the program is started again
  a.apply(Command::Setting(SettingCmd::Type(LOOK, place(&a, "Accent"))));
  type_text(&mut a, "8f7bff");
  press(&mut a, Key::Enter);
  assert_eq!(a.settings.theme.accent, Some(VIOLET));
  assert_eq!(common::reopened(&a.settings).theme, a.settings.theme);
  // a file of settings may name one that cannot be: it is refused there, not drawn
  let text = |c: &str| format!("version = 2\n[theme]\naccent = \"{c}\"\n");
  let read = |t: &str| ghl_ui::keep::settings_of(t, &ghl_ui::keep::Roots::here()).map(|(s, ..)| s.theme.accent);
  assert_eq!(read(&text("#8F7BFF")), Ok(Some(VIOLET)));
  let (line, why) = read(&text("#56B4E9")).unwrap_err();
  assert_eq!(line, Some(3));
  assert!(why.contains("the events"), "{why}");
}

/// By the pointer: the colour opens its picker over the page, and each move in it is in force.
/// spec: own.look
#[test]
fn the_accents_picker_follows_the_pointer_and_stops_where_a_colour_cannot_be_had() {
  let mut a = app_sized(1920.0, 1080.0);
  a.settings_at(LOOK);
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  click(&mut h, "Accent: #45E6D6");
  h.run_steps(3);
  assert!(h.state().app.scene().settings.unwrap().picker.is_some());
  let ring = control(&h, "Accent: its hue");
  let at = |deg: f32| ring.center() + 80.0 * egui::Vec2::angled((deg - 90.0).to_radians());
  // round the ring, held: in force at each place that can be, and the last such one stays where it cannot
  h.hover_at(at(174.0));
  h.drag_at(at(174.0));
  let mut had = std::collections::BTreeSet::new();
  let mut refused = 0;
  for k in 0..72 {
    let deg = 174.0 + 5.0 * k as f32;
    h.hover_at(at(deg));
    h.run_steps(1);
    let a = &h.state().app;
    let p = a.scene().settings.unwrap().picker.clone().expect("open while it is held");
    let now = a.settings.theme.accent_now();
    assert_eq!(look::accent_wrong(now), None, "{now} at {deg}");
    if p.wrong.is_some() {
      refused += 1;
      assert_ne!(Rgb::of(p.now.colour()), now);
    } else {
      had.insert(now.0);
    }
  }
  h.drop_at(at(174.0));
  h.run_steps(2);
  // (as strong and as bright as the shipped one, three hues in four are too near a colour that means something)
  assert!(had.len() > 10 && refused > 5, "{} taken, {refused} not", had.len());
  assert!(h.state().app.message.is_none(), "a hand that passes over one is told of it in the picker: {}", h.state().app.said());
  // a press beside it closes it, and what was chosen stays
  let now = h.state().app.settings.theme.clone();
  let beside = h.state().app.layout.panel(PanelId::Settings).unwrap().rect.center_bottom() - vec2(0.0, 90.0);
  h.hover_at(beside);
  h.drag_at(beside);
  h.drop_at(beside);
  h.run_steps(3);
  let a = &h.state().app;
  assert!(a.scene().settings.unwrap().picker.is_none() && a.settings.theme == now);
}

/// spec: own.look
#[test]
fn at_another_size_the_chrome_is_laid_out_anew_and_a_cell_is_the_pixels_it_was() {
  let mut a = app_sized(1920.0, 1080.0);
  let (view, px) = (a.view, a.viewport_px());
  let slider = |a: &App| a.page(LOOK)[place(a, "Size")].clone();
  assert!(matches!(slider(&a).field, Field::Number { value: 100.0, min: 75.0, max: 200.0, .. }), "{:?}", slider(&a).field);
  set(&mut a, "Size", Value::Num(125.0));
  assert_eq!((a.size, a.scale, a.magnified()), (vec2(1536.0, 864.0), 1.25, 1.25));
  assert_eq!((a.view, a.viewport_px()), (view, px), "the cells, the pixels they were");
  let inside = |a: &App| {
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, a.size).expand(0.5);
    a.layout.panels.iter().filter(|p| p.shown.on_screen()).all(|p| window.contains_rect(p.rect))
  };
  assert!(inside(&a));
  // of a display at 200 %, and in a window as small as it can be: no larger than its least layout has room for, and the setting says so
  a.apply(Command::Resize(vec2(1280.0, 720.0), 2.0));
  assert_eq!((a.size, a.scale), (vec2(1024.0, 576.0), 2.5));
  set(&mut a, "Size", Value::Num(200.0));
  a.apply(Command::Resize(vec2(MIN_W, MIN_H), 1.0));
  assert_eq!((a.size, a.magnified()), (vec2(MIN_W, MIN_H), 1.0));
  assert!(slider(&a).about.ends_with("; this window has room for 100 %"), "{}", slider(&a).about);
  assert_eq!(a.settings.theme.size, 2.0, "as it was asked, for a larger window");
  a.apply(Command::Resize(vec2(3840.0, 2160.0), 1.0));
  assert_eq!((a.size, a.scale), (vec2(1920.0, 1080.0), 2.0));
  assert!(inside(&a) && !slider(&a).about.contains("room"));
  // smaller, there is more on it
  set(&mut a, "Size", Value::Num(75.0));
  assert_eq!((a.size, a.scale), (vec2(5120.0, 2880.0), 0.75));
  // the size kept is the first frame's
  let b = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), settings: Settings { theme: Theme { size: 1.5, ..Default::default() }, ..common::apart(vec2(1920.0, 1080.0)) }, ..Default::default() });
  assert_eq!((b.size, b.scale), (vec2(1280.0, 720.0), 1.5));
  assert!(inside(&b));
}

/// The slider of the size moves what the hand is on: it is set as that lets go of it.
/// spec: own.look
#[test]
fn the_size_is_set_as_the_hand_lets_go_of_it() {
  let mut a = app_sized(1920.0, 1080.0);
  a.settings_at(LOOK);
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  let r = control(&h, "Size, its scale");
  let at = |k: f32| egui::pos2(r.min.x + k * r.width(), r.center().y);
  h.hover_at(at(0.2));
  h.drag_at(at(0.2));
  h.run_steps(2);
  for k in [0.3, 0.45, 0.6] {
    h.hover_at(at(k));
    h.run_steps(2);
    let a = &h.state().app;
    assert_eq!((a.settings.theme.size, a.size), (1.0, vec2(1920.0, 1080.0)), "held at {k}");
  }
  h.drop_at(at(0.6));
  h.run_steps(2);
  let a = &h.state().app;
  assert_eq!((a.settings.theme.size, a.size), (1.5, vec2(1280.0, 720.0)));
}

/// The page as it is drawn: another accent, its picker open.
pub fn drawn() -> App {
  let mut a = app_sized(1440.0, 1060.0);
  a.settings_at(LOOK);
  a.settings.theme = Theme { accent: Some(VIOLET), glow: 1.0, ..Default::default() };
  a.apply(Command::Setting(SettingCmd::Picker(LOOK, place(&a, "Accent"))));
  a
}

/// spec: own.look
#[test]
fn the_page_of_the_look_as_drawn() {
  let (mut h, rs) = harness(drawn());
  h.run_steps(4);
  snapshot(&mut h, &rs, "look_drawn");
}
