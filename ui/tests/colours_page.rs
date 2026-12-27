//! The page of a rule's colours (`own.colours`): a state given one is drawn in it wherever cells are drawn, now and in every later run.

use egui::vec2;
use ghl_ui::{
  app::{
    light,
    pages::{Section, Value},
    settings_window::Part,
    view::{Scale, ViewState},
    App, AppConfig, Command, Focus, PanelCmd, SettingCmd,
  },
  compose::gpu::Resources,
  keys::Key,
  layout::PanelId,
  settings::{Rgb, Settings},
};

use crate::common::{self, app, app_with, e2e::*, press, scratch, type_text, vis::control};

const PAGE: Section = Section::Colours;
const NEW: Rgb = Rgb([0x2E, 0x6B, 0xFF]);
/// Near, a pixel a cell, and four cells a pixel.
const SCALES: [Scale; 3] = [Scale::Px(8), Scale::Px(1), Scale::Cells(2)];

fn cmd(a: &mut App, c: SettingCmd) {
  a.apply(Command::Setting(c));
}

/// A square of 256 cells of one state, of the rule `rule`.
fn square(name: &str, rule: &str, letter: char) -> std::path::PathBuf {
  let row = format!("256{letter}");
  let cells = vec![row; 256].join("$");
  scratch(name, format!("x = 256, y = 256, rule = {rule}\n{cells}!\n").as_bytes())
}

/// Nothing of the program's own over the cells in the middle: no lattice, and the keys elsewhere, so that no reticle is there; and their light not held
/// down where a window is full of them.
fn bare(a: &mut App) {
  common::undressed(&mut a.settings);
  a.settings.light.mean = light::MEAN.1;
  a.focus = Focus::Panel(PanelId::Readout);
}

/// The colour in the middle of the square, as the window shows it at `scale` with that in its own middle, away from every panel.
fn middle(h: &mut egui_kittest::Harness<'static, World>, rs: &egui_wgpu::RenderState, scale: Scale) -> Rgb {
  let a = &mut h.state_mut().app;
  a.view = ViewState::centred(128, 128, scale);
  a.send_view();
  common::settle(a);
  h.run_steps(3);
  prepare(h, rs);
  let mut img = h.render().expect("the window rendered");
  // (a zoomed-out frame is shown once all of it is sent)
  while rs.renderer.read().callback_resources.get::<Resources>().expect("prepared").sending() {
    prepare(h, rs);
    img = drawn_again(h, rs);
  }
  let p = img.get_pixel(img.width() / 2 + 3, img.height() / 2 + 3).0;
  Rgb([p[0], p[1], p[2]])
}

/// Whether a cell is drawn in the colour `is`: its light has nine bits a channel on its way to the window.
fn same(a: Rgb, is: Rgb) -> bool {
  a.0.iter().zip(is.0).all(|(a, b)| a.abs_diff(b) <= 1)
}

/// spec: own.colours
#[test]
fn a_state_given_a_colour_is_drawn_in_it_wherever_its_cells_are_drawn_and_in_every_later_run() {
  let file = square("colours-nine.rle", "Hutton32", 'I');
  let mut a = app_with(file.clone());
  bare(&mut a);
  let own = {
    let c = a.palette()[9];
    Rgb([c[0], c[1], c[2]])
  };
  assert_ne!(own, NEW);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  for s in SCALES {
    let c = middle(&mut h, &rs, s);
    assert!(same(c, own), "guard: at {s:?}: {c}, of {own}");
  }
  let a = &mut h.state_mut().app;
  a.set(PAGE, 8, Value::Colour(NEW));
  assert_eq!((a.palette()[9], a.linear_palette()[9]), ([NEW.0[0], NEW.0[1], NEW.0[2], 255], NEW.0.map(|u| ghl_ui::compose::theme::to_linear(u as f32 / 255.0))));
  for s in SCALES {
    let c = middle(&mut h, &rs, s);
    assert!(same(c, NEW), "at {s:?}: {c}");
  }
  // of the rule and not of the file: another pattern of it has it, one of another rule has its own; and so has a later run
  let settings = common::reopened(&h.state().app.settings);
  let run = |file: std::path::PathBuf| {
    let size = vec2(640.0, 480.0);
    App::new(AppConfig { open: Some(file), size, engines: ghl::Config::cpu(), settings: Settings { palettes: settings.palettes.clone(), ..common::apart(size) }, ..Default::default() })
  };
  let mut b = run(ghl_ui::patterns::preset());
  assert_eq!((b.doc.rule.name().to_string(), b.palette()[9][..3].to_vec()), ("Hutton32".to_string(), NEW.0.to_vec()));
  let mut c = run(square("colours-other.rle", "Nobili32", 'I'));
  assert_ne!(c.palette()[9][..3], NEW.0, "{}", c.doc.rule.name());
  // put back it is the rule's own, and nothing is kept of it
  let a = &mut h.state_mut().app;
  a.set(PAGE, 8, Value::Shipped);
  assert_eq!(a.settings.palettes, Default::default());
  let c = middle(&mut h, &rs, SCALES[2]);
  assert!(same(c, own), "{c}, of {own}");
}

/// A rule of two states: the engines give the share of the live cells, which is drawn in the live one's colour.
/// spec: own.colours
#[test]
fn a_rule_of_two_states_is_drawn_in_the_colour_given_too() {
  let mut a = app_with(square("colours-life.rle", "B3/S012345678", 'o'));
  bare(&mut a);
  assert_eq!(a.page(PAGE).len(), 1, "one that is not empty");
  a.set(PAGE, 0, Value::Colour(NEW));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  for s in SCALES {
    let c = middle(&mut h, &rs, s);
    assert!(same(c, NEW), "at {s:?}: {c}");
  }
}

/// What the program writes of a state beside its cells: the swatch in the readings of the cell under the cursor.
/// spec: own.colours
#[test]
fn the_readings_of_a_state_have_its_colour() {
  let mut a = app_with(square("colours-reading.rle", "Hutton32", 'I'));
  a.set(PAGE, 8, Value::Colour(NEW));
  a.apply(Command::act("view.cursor"));
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  common::run_for(&mut a, 0.5);
  let (mut h, rs) = harness(a);
  h.run_steps(6);
  prepare(&mut h, &rs);
  let img = h.render().expect("the window rendered");
  let r = h.state().app.layout.panel(PanelId::Probe).unwrap().rect;
  let within = |r: egui::Rect| img.enumerate_pixels().filter(|(x, y, p)| r.contains(egui::pos2(*x as f32, *y as f32)) && p.0[..3] == NEW.0).count();
  assert!(within(r) > 20, "the cell's readings: {}", within(r));
}

/// spec: own.colours
#[test]
fn the_states_stand_in_a_honeycomb_that_the_keys_go_through() {
  let mut a = app();
  a.settings_at(PAGE);
  a.page_per(None, Some(16));
  let s = a.scene().settings.unwrap();
  assert_eq!(s.page.holds.as_deref(), Some("32 states"));
  assert_eq!(s.page.of.clone().map(|o| o.concat()), Some(format!("of the rule {}: wherever its cells are drawn, in every run", a.doc.rule.name())));
  let state = |a: &App| a.scene().settings.unwrap().picker.as_ref().and_then(|p| p.state);
  assert_eq!((state(&a), a.settings_window.as_ref().unwrap().part), (Some(1), Part::Page), "the picker is there with the first, beside them");
  // sixteen in a row, the empty state the first of them: right, down a row, up again, no further than the last
  for (k, is) in [(Key::Right, 2), (Key::Down, 18), (Key::Down, 18), (Key::Left, 17), (Key::Up, 1), (Key::Up, 1), (Key::Left, 1), (Key::End, 31), (Key::Right, 31), (Key::Up, 15), (Key::Home, 1)] {
    press(&mut a, k);
    assert_eq!(state(&a), Some(is), "{k:?}");
  }
  // typed as it is written; what is none is said in the picker, and Esc leaves what it had
  press(&mut a, Key::Enter);
  type_text(&mut a, "2e6b");
  let p = a.scene().settings.unwrap().picker.clone().unwrap();
  assert!(p.typing && p.wrong.is_some(), "{p:?}");
  press(&mut a, Key::Enter);
  assert!(a.settings_window.as_ref().unwrap().typing.is_some(), "typed on");
  type_text(&mut a, "ff");
  let p = a.scene().settings.unwrap().picker.clone().unwrap();
  assert_eq!((p.wrong, Rgb::of(p.now.colour())), (None, NEW), "the picker is at it while it is typed");
  press(&mut a, Key::Enter);
  assert_eq!(a.palette()[1][..3], NEW.0);
  assert_eq!(a.scene().settings.unwrap().page.counts.1, 1, "one changed");
  // Delete the way back, and all of them at once
  press(&mut a, Key::Delete);
  assert_eq!(a.settings.palettes, Default::default());
  for i in [3, 5] {
    a.set(PAGE, i, Value::Colour(NEW));
  }
  cmd(&mut a, SettingCmd::Back);
  assert_eq!(a.settings.palettes, Default::default());
  // Cancel takes back what was given since the window opened, and the cells are drawn so
  a.set(PAGE, 3, Value::Colour(NEW));
  assert_eq!(a.palette()[4][..3], NEW.0);
  cmd(&mut a, SettingCmd::Close(false));
  assert_eq!(a.settings.palettes, Default::default());
  assert_ne!(a.palette()[4][..3], NEW.0);
}

/// spec: own.colours
#[test]
fn a_state_is_taken_and_coloured_by_the_pointer() {
  let mut a = common::app_sized(1920.0, 1080.0);
  a.settings_at(PAGE);
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  click(&mut h, "The colours: state 9");
  h.run_steps(3);
  assert_eq!(h.state().app.scene().settings.unwrap().picker.as_ref().and_then(|p| p.state), Some(9));
  // the plane of its hue: a drag, each move of it in force
  let plane = control(&h, "State 9: how strong and how bright");
  h.hover_at(plane.min + vec2(20.0, 20.0));
  h.drag_at(plane.min + vec2(20.0, 20.0));
  let mut had = std::collections::BTreeSet::new();
  for k in 1..8 {
    h.hover_at(plane.min + vec2(20.0 + 8.0 * k as f32, 20.0));
    h.run_steps(1);
    had.insert(h.state_mut().app.palette()[9]);
  }
  h.drop_at(plane.min + vec2(76.0, 20.0));
  h.run_steps(2);
  assert_eq!(had.len(), 7);
  // (there twice: in the picker, and in the list of what is changed)
  assert!(control(&h, "Put back: State 9").is_positive());
  click(&mut h, "State 9: put back");
  h.run_steps(2);
  assert_eq!(h.state().app.settings.palettes, Default::default());
}

/// The page as it is drawn: a state in a colour of a person's own.
pub fn drawn() -> App {
  let mut a = common::app_sized(1440.0, 1060.0);
  a.settings_at(PAGE);
  a.set(PAGE, 8, Value::Colour(NEW));
  cmd(&mut a, SettingCmd::On(PAGE, 8));
  a
}

/// spec: own.colours
#[test]
fn the_page_of_the_colours_as_drawn() {
  let (mut h, rs) = harness(drawn());
  h.run_steps(4);
  snapshot(&mut h, &rs, "colours_drawn");
}
