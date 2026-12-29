//! Light (ui/spec.html, Light): every level a frame is drawn at, read back from the frame as the
//! swapchain would have it, in scRGB half floats (1.0 = 80 nits) or in 8-bit sRGB.

use crate::common;

use common::{gpu::*, *};
use ghl_ui::{
  app::{
    light::{Display, LightStats, LIT},
    pages::{Field, Section},
    App, Command, Message,
  },
  compose::post::{self, Post, PostParams},
  keys::Key,
};

const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// A pattern of `w × h` live cells, every one.
fn filled(w: u32, h: u32) -> std::path::PathBuf {
  let rows: String = (0..h).map(|_| format!("{w}o$")).collect();
  scratch(&format!("filled-{w}x{h}.rle"), format!("x = {w}, y = {h}, rule = B3/S23\n{rows}!\n").as_bytes())
}

/// An app of 320 × 180 at `px` pixels a cell, centred on cell `(cx, cy)`.
fn at(app: &mut App, px: u32, cx: i64, cy: i64) {
  app.view = ghl_ui::app::ViewState::centred(cx, cy, ghl_ui::app::Scale::Px(px));
  app.send_view();
  settle(app);
}

/// The device pixel of the middle of cell `(x, y)`.
fn px_of(app: &App, x: i64, y: i64) -> (u32, u32) {
  let (w, h) = app.viewport_px();
  let (px, py) = app.view.pixel_of(w, h, x, y);
  (px as u32, py as u32)
}

/// A step of one generation, at `t` seconds: the frame that shows it, with the time it is drawn at.
fn step_at(app: &mut App, t: f64) {
  app.apply(Command::act("run.step"));
  settle(app);
  app.tick(t);
}

/// spec: light.card
#[test]
fn the_test_cards_steps_read_back_at_the_nits_they_name() {
  let mut app = hdr_app(&scratch("card-glider.rle", GLIDER.as_bytes()), 640.0, 360.0);
  app.apply(Command::act("light.card"));
  assert!(app.card);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  let card = app.lighting(1.0).card;
  assert_eq!(card.iter().filter(|p| p.label && p.rect[3] < 200.0).count(), 10 + 11, "ten steps and eleven patches");
  for p in &card {
    // a patch away from the square inside it; the square at its middle
    let (fx, fy) = if p.label && p.nits >= 500.0 && p.rect[1] > card[0].rect[1] + 1.0 { (0.1, 0.1) } else { (0.5, 0.5) };
    let (x, y) = ((p.rect[0] + p.rect[2] * fx) as u32, (p.rect[1] + p.rect[3] * fy) as u32);
    let got = pic.nits(x, y);
    assert!((got - p.nits).abs() <= p.nits * 0.002, "the patch of {} nits reads {got:.1}", p.nits);
  }
  // the steps from 100 to 1000 nits, each with its number in the chrome
  let steps: Vec<f32> = card.iter().take(10).map(|p| p.nits).collect();
  assert_eq!(steps, (1..=10).map(|k| k as f32 * 100.0).collect::<Vec<_>>());
  assert_eq!(app.scene().card.len(), 21, "a number on every step and patch");
}

/// spec: light.hdr
#[test]
fn hdr_output_needs_a_display_in_hdr_and_keeps_paper_white_as_it_was() {
  // a display without HDR: the control is dimmed and says why
  let mut sdr = app_sized(320.0, 180.0);
  assert!(sdr.can("light.hdr").is_err_and(|w| w.contains("not in HDR")));
  let page = sdr.page(Section::Light);
  assert!(page.iter().find(|s| s.name == "HDR output").is_some_and(|s| s.enabled.is_err()));
  sdr.apply(Command::act("light.hdr"));
  assert!(matches!(sdr.message, Some(Message::Refusal(_))), "refused in a sentence");
  // on one in HDR, a cell at paper white goes out at the display's SDR white
  let block = filled(4, 4);
  let mut hdr = hdr_app(&block, 320.0, 180.0);
  assert!(hdr.levels().hdr, "on where the display is in HDR");
  at(&mut hdr, 8, 2, 2);
  let mut off = Offscreen::new(&hdr, F16);
  let pic = off.render(&mut hdr);
  let (x, y) = px_of(&hdr, 1, 1);
  assert!((pic.nits(x, y) - 200.0).abs() < 0.5, "paper white at 200 nits: {}", pic.nits(x, y));
  // and the same cell without HDR is the target's white
  hdr.apply(Command::act("light.hdr"));
  assert!(!hdr.levels().hdr);
  let mut off = Offscreen::new(&hdr, SRGB);
  let pic = off.render(&mut hdr);
  assert_eq!(pic.at(x, y)[..3], [255.0, 255.0, 255.0]);
}

/// spec: light.paper
#[test]
fn paper_white_moves_everything_not_lit_between_80_and_400_nits() {
  let mut app = hdr_app(&filled(4, 4), 320.0, 180.0);
  assert_eq!(app.paper(), 200.0, "Windows' SDR white at first");
  press(&mut app, Key::Char('l'));
  press(&mut app, Key::Up);
  assert_eq!(app.paper(), 220.0);
  at(&mut app, 8, 2, 2);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  let (x, y) = px_of(&app, 1, 1);
  assert!((pic.nits(x, y) - 220.0).abs() < 0.5, "{}", pic.nits(x, y));
  for _ in 0..20 {
    press(&mut app, Key::Char('l'));
    press(&mut app, Key::Up);
  }
  assert_eq!(app.paper(), 400.0, "no more than 400");
  for _ in 0..40 {
    press(&mut app, Key::Char('l'));
    press(&mut app, Key::Down);
  }
  assert_eq!(app.paper(), 80.0, "no less than 80");
}

/// The glider at eight pixels a cell, HDR on, drawn once at the start.
fn glider_lit() -> (App, Offscreen) {
  let mut app = hdr_app(&scratch("lit-glider.rle", GLIDER.as_bytes()), 320.0, 180.0);
  // no lattice: every pixel of a dead cell that never changed is dark
  undressed(&mut app.settings);
  at(&mut app, 8, 1, 1);
  app.tick(1.0);
  let mut off = Offscreen::new(&app, F16);
  off.render(&mut app);
  (app, off)
}

/// The cells of the view that changed between two moments, as the universe says, and those live
/// that did not.
/// Cells of the view, by their coordinates.
type Cells = Vec<(i64, i64)>;

fn changes(app: &App, before: &[u8]) -> (Cells, Cells) {
  let now = states(app);
  let mut changed = Vec::new();
  let mut kept = Vec::new();
  for y in -2..6 {
    for x in -2..6 {
      let i = ((y + 2) * 8 + x + 2) as usize;
      if before[i] != now[i] {
        changed.push((x, y));
      } else if now[i] != 0 {
        kept.push((x, y));
      }
    }
  }
  (changed, kept)
}

fn states(app: &App) -> Vec<u8> {
  app.session.with(|u| {
    let mut out = vec![0u8; 64];
    u.read_region(ghl::Rect::new(-2, -2, 8, 8), &mut out);
    out
  })
}

/// spec: light.activity
#[test]
fn a_cell_that_changed_glows_five_times_as_bright_and_falls_back_in_the_fall() {
  let (mut app, mut off) = glider_lit();
  let before = states(&app);
  step_at(&mut app, 2.0);
  let (changed, kept) = changes(&app, &before);
  assert!(!changed.is_empty() && !kept.is_empty());
  let pic = off.render(&mut app);
  for &(x, y) in &changed {
    // born or died, in a rule of two states: pure white, five times paper white
    let (px, py) = px_of(&app, x, y);
    let n = pic.nits(px, py);
    assert!((n - LIT * 200.0).abs() < 2.0, "the changed cell {x},{y} is at {n:.0} nits");
    let c = pic.at(px, py);
    assert!((c[0] - c[1]).abs() < 1e-3 && (c[1] - c[2]).abs() < 1e-3, "white");
  }
  for &(x, y) in &kept {
    let (px, py) = px_of(&app, x, y);
    assert!((pic.nits(px, py) - 200.0).abs() < 0.5, "a cell that kept its state is at paper white");
  }
  // it falls back over the fall, never brighter than in the frame before
  let (px, py) = px_of(&app, changed[0].0, changed[0].1);
  let mut last = f32::MAX;
  for k in 1..=12 {
    app.tick(2.0 + k as f64 * 0.01);
    let n = off.render(&mut app).nits(px, py);
    assert!(n <= last + 0.01, "never brighter: {n} after {last}");
    last = n;
  }
  let lit_now = states(&app)[((changed[0].1 + 2) * 8 + changed[0].0 + 2) as usize] != 0;
  assert!((last - if lit_now { 200.0 } else { 0.0 }).abs() < 0.5, "back at its light at paper white after a tenth of a second: {last}");
  // a still life shows no glow at all
  let mut block = hdr_app(&filled(2, 2), 320.0, 180.0);
  at(&mut block, 8, 1, 1);
  let mut off = Offscreen::new(&block, F16);
  off.render(&mut block);
  step_at(&mut block, 3.0);
  let pic = off.render(&mut block);
  assert!(pic.px.iter().all(|c| c[0].max(c[1]).max(c[2]) * 80.0 <= 200.5), "a block glows nowhere");
}

/// spec: light.activity
#[test]
fn in_a_rule_of_many_states_a_changed_cell_glows_in_its_own_colour() {
  let mut app = App::new(ghl_ui::app::AppConfig { open: Some(ghl_ui::patterns::counter()), size: egui::vec2(640.0, 360.0), engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
  app.apply(Command::Display(Display::hdr(1000.0, 200.0)));
  assert!(app.doc.rule.states() > 2, "the default preset's rule has many states");
  // the whole counter in view, a pixel a cell
  at(&mut app, 1, 95, 98);
  app.tick(1.0);
  let mut off = Offscreen::new(&app, F16);
  off.render(&mut app);
  let (pw, ph) = app.viewport_px();
  let v = app.view.placed(pw, ph).view;
  let rect = ghl::Rect::new(v.x, v.y, v.w as u64, v.h as u64);
  let read = |a: &App| {
    a.session.with(move |u| {
      let mut out = vec![0u8; (rect.w * rect.h) as usize];
      u.read_region(rect, &mut out);
      out
    })
  };
  let before = read(&app);
  // the counter's signals move a cell a few generations: sixteen of them between two frames
  app.apply(Command::value("run.step-n", "16"));
  settle(&mut app);
  wait(&mut app, std::time::Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == 16).expect("generation 16");
  app.tick(2.0);
  let after = read(&app);
  let pic = off.render(&mut app);
  let pal = app.settings.palettes.of(&app.doc.rule);
  let lin = |u: u8| {
    let c = u as f32 / 255.0;
    if c <= 0.04045 {
      c / 12.92
    } else {
      ((c + 0.055) / 1.055).powf(2.4)
    }
  };
  let p = app.view.placed(pw, ph);
  let mut seen = 0;
  for (k, (&b, &a)) in before.iter().zip(&after).enumerate() {
    if a == b || a == 0 {
      continue;
    }
    let (i, j) = ((k as u32 % v.w) as f64, (k as u32 / v.w) as f64);
    // the first pixel whose middle is in the cell
    let (x, y) = ((p.px0 + i * p.cell_px - 0.5).ceil() as u32, (p.py0 + j * p.cell_px - 0.5).ceil() as u32);
    if x >= off.size[0] || y >= off.size[1] {
      continue;
    }
    let c = pal[a as usize];
    let want = [lin(c[0]), lin(c[1]), lin(c[2])];
    let m = want[0].max(want[1]).max(want[2]);
    // five times its colour at paper white, or until its strongest primary is at the peak
    let factor = (1000.0 / 200.0 / m).min(LIT);
    let got = pic.at(x, y);
    for ch in 0..3 {
      let w = want[ch] * factor * 200.0 / 80.0;
      assert!((got[ch] - w).abs() <= w * 0.01 + 0.01, "state {a}: channel {ch} is {} not {w}: its hue and saturation kept", got[ch]);
    }
    seen += 1;
  }
  assert!(seen > 0, "some cell changed into a live state in view");
}

/// spec: light.peak
#[test]
fn nothing_is_brighter_than_the_peak() {
  let (mut app, mut off) = glider_lit();
  app.apply(Command::value("light.peak", "600 nits"));
  assert_eq!(app.peak(), 600.0);
  step_at(&mut app, 2.0);
  let pic = off.render(&mut app);
  let top = pic.px.iter().map(|c| c[0].max(c[1]).max(c[2]) * 80.0).fold(0.0, f32::max);
  assert!((top - 600.0).abs() < 1.0, "the changed cells reach the peak and stop there: {top}");
  // no more than the display's own, and 1000 at the most
  app.apply(Command::value("light.peak", "1200"));
  assert!(matches!(app.message, Some(Message::Refusal(_))), "1200 nits refused");
  assert_eq!(app.peak(), 600.0);
}

/// spec: light.states
#[test]
fn a_change_into_a_state_switched_off_keeps_its_light_at_paper_white() {
  let (mut app, mut off) = glider_lit();
  // only the dead state glows: a cell born is at paper white, one that died glows white
  app.apply(Command::value("light.states", "0"));
  assert!(!app.glows(1) && app.glows(0));
  let page = app.page(Section::Light);
  assert!(matches!(&page.iter().find(|s| s.name == "Which states glow").unwrap().field, Field::States(v) if v == &vec![true, false]));
  let before = states(&app);
  step_at(&mut app, 2.0);
  let now = states(&app);
  let pic = off.render(&mut app);
  let (changed, _) = changes(&app, &before);
  for (x, y) in changed {
    let born = now[((y + 2) * 8 + x + 2) as usize] != 0;
    let (px, py) = px_of(&app, x, y);
    let n = pic.nits(px, py);
    if born {
      assert!((n - 200.0).abs() < 0.5, "a cell born into a state switched off is at paper white: {n}");
    } else {
      assert!((n - 1000.0).abs() < 2.0, "a cell that died into a state switched on glows: {n}");
    }
  }
  app.apply(Command::value("light.states", "all"));
  assert!(app.glows(1), "every state again");
}

/// spec: light.limit
#[test]
fn a_frame_bright_all_over_is_dimmed_as_a_whole_under_the_mean_limit() {
  let mut app = hdr_app(&filled(400, 300), 320.0, 180.0);
  at(&mut app, 1, 200, 150);
  app.apply(Command::value("light.limit", "100"));
  assert_eq!(app.settings.light.mean, 100.0);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  // every pixel is a live cell at paper white, 200 nits: held to a mean of 100
  let (x, y) = (160, 90);
  assert!((pic.nits(x, y) - 100.0).abs() < 1.0, "{}", pic.nits(x, y));
  let mean: f32 = pic.px.iter().map(|c| c[1] * 80.0).sum::<f32>() / pic.px.len() as f32;
  assert!(mean <= 100.5, "the frame's mean is under the limit: {mean}");
  // a frame under the limit is left as it is
  app.apply(Command::value("light.limit", "250"));
  let pic = off.render(&mut app);
  assert!((pic.nits(x, y) - 200.0).abs() < 0.5);
  // the limit's range
  app.apply(Command::value("light.limit", "50"));
  assert!(matches!(app.message, Some(Message::Refusal(_))));
}

/// spec: light.flash
#[test]
fn a_large_area_lit_and_let_fall_more_than_three_times_a_second_is_held_down() {
  let (mut app, mut off) = glider_lit();
  assert!(app.levels().afterglow);
  // the renderer says a third of the viewport changed, five times a second
  let mut t = 10.0;
  for _ in 0..6 {
    app.tick(t);
    app.apply(Command::Stats(LightStats { changed: 0.33, mean: 50.0, scale: 1.0, empty: false }));
    app.tick(t + 0.1);
    app.apply(Command::Stats(LightStats { changed: 0.0, mean: 50.0, scale: 1.0, empty: false }));
    t += 0.2;
  }
  assert!(!app.levels().afterglow, "the light of what changed is held down");
  assert!(app.readout_words().extras.iter().any(|e| e.contains("would flash")), "and the state line says so");
  // the cells that change are drawn at their own light meanwhile
  app.tick(t);
  let before = states(&app);
  step_at(&mut app, t + 0.01);
  let pic = off.render(&mut app);
  let (changed, _) = changes(&app, &before);
  let (px, py) = px_of(&app, changed[0].0, changed[0].1);
  assert!(pic.nits(px, py) <= 200.5, "no glow: {}", pic.nits(px, py));
  // two quiet seconds, and it glows again
  app.tick(t + 3.0);
  assert!(app.levels().afterglow);
  // switched off, nothing is held down
  app.apply(Command::act("light.flash"));
  assert!(!app.settings.light.flash_guard);
}

/// spec: light.sparks
#[test]
fn a_changed_cell_gives_off_sparks_that_drift_off_and_fade_within_half_a_second() {
  let (mut app, mut off) = glider_lit();
  app.apply(Command::act("light.sparks"));
  assert!(app.levels().sparks);
  off.render(&mut app);
  let before = states(&app);
  step_at(&mut app, 2.0);
  off.render(&mut app);
  let now = states(&app);
  let (changed, _) = changes(&app, &before);
  assert!(!changed.is_empty());
  let p = app.view.placed(off.size[0] as f64, off.size[1] as f64);
  // pixels of cells that are dead and never changed: only a spark lights one
  let dark = |pic: &Picture| -> usize {
    let mut n = 0;
    for y in 0..pic.h {
      for x in 0..pic.w {
        let i = ((x as f64 + 0.5 - p.px0) / p.cell_px).floor() as i64 + p.view.x;
        let j = ((y as f64 + 0.5 - p.py0) / p.cell_px).floor() as i64 + p.view.y;
        let inside = (-2..6).contains(&i) && (-2..6).contains(&j);
        let k = ((j + 2) * 8 + i + 2) as usize;
        let quiet = !inside || (now[k] == 0 && before[k] == 0);
        if quiet && pic.at(x, y)[0] > 0.01 {
          n += 1;
        }
      }
    }
    n
  };
  app.tick(2.15);
  let pic = off.render(&mut app);
  assert!(dark(&pic) > 0, "sparks drift off the cells that changed, over the universe");
  app.tick(2.7);
  let pic = off.render(&mut app);
  assert_eq!(dark(&pic), 0, "and are gone within half a second");
  // a still life gives off none
  let mut block = hdr_app(&filled(2, 2), 320.0, 180.0);
  block.apply(Command::act("light.sparks"));
  undressed(&mut block.settings);
  at(&mut block, 8, 1, 1);
  let mut off = Offscreen::new(&block, F16);
  block.tick(1.0);
  off.render(&mut block);
  step_at(&mut block, 2.0);
  block.tick(2.1);
  let pic = off.render(&mut block);
  let lit = pic.px.iter().filter(|c| c[0] > 0.01).count();
  assert_eq!(lit as u32, 4 * 8 * 8, "the block's four cells and nothing else");
}

/// spec: light.sdr
#[test]
fn without_hdr_a_lit_thing_is_white_or_its_own_colour_and_a_picture_is_in_standard_range() {
  let mut app = App::new(ghl_ui::app::AppConfig {
    open: Some(scratch("sdr-glider.rle", GLIDER.as_bytes())),
    size: egui::vec2(320.0, 180.0),
    engines: ghl::Config::cpu(),
    settings: on_black(),
    ..Default::default()
  });
  assert!(!app.levels().hdr && !app.levels().afterglow, "a display without HDR: no light added");
  at(&mut app, 8, 1, 1);
  app.tick(1.0);
  let mut off = Offscreen::new(&app, SRGB);
  off.render(&mut app);
  let before = states(&app);
  step_at(&mut app, 2.0);
  let pic = off.render(&mut app);
  let now = states(&app);
  let (changed, _) = changes(&app, &before);
  for (x, y) in changed {
    let (px, py) = px_of(&app, x, y);
    let want = if now[((y + 2) * 8 + x + 2) as usize] != 0 { 255.0 } else { 0.0 };
    assert_eq!(pic.at(px, py)[..3], [want, want, want], "a changed cell is drawn at its own colour, no brighter");
  }
  // a picture of the screen: paper white is white, what is brighter clips, eight bits of sRGB
  let rgb = [[2.5f32, 2.5, 2.5], [12.5, 0.0, 0.0], [1.25, 1.25, 1.25], [0.0, 0.0, 0.0]];
  let px = post::standard_range(&rgb, 2.5);
  assert_eq!(&px[..4], &[255, 255, 255, 255]);
  assert_eq!(&px[4..8], &[255, 0, 0, 255], "brighter than white clips");
  assert_eq!(px[8], 188, "half of paper white is 188 in sRGB");
  assert_eq!(&px[12..16], &[0, 0, 0, 255]);
  let path = std::env::temp_dir().join(format!("ghl-ui-shot-{}.png", std::process::id()));
  ghl_ui::files::write_png(&path, 2, 2, &px).expect("the PNG is written");
  let d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).expect("it is there")));
  let r = d.read_info().expect("a PNG");
  assert_eq!((r.info().bit_depth, r.info().color_type), (png::BitDepth::Eight, png::ColorType::Rgba), "standard range");
}

/// spec: own.shot
#[test]
fn f12_saves_a_png_named_by_pattern_and_generation_with_the_displays_range_beside_it() {
  let mut app = hdr_app(&scratch("shot-glider.rle", GLIDER.as_bytes()), 320.0, 180.0);
  app.apply(Command::value("run.step-n", "7"));
  settle(&mut app);
  wait(&mut app, std::time::Duration::from_secs(30), |a, f| a.long.is_none() && f.generation == 7).expect("generation 7");
  press(&mut app, Key::F(12));
  let shot = app.requests.iter().find_map(|r| if let ghl_ui::app::Request::Shot(p) = r { Some(p.clone()) } else { None }).expect("the picture is asked for");
  let name = shot.file_name().unwrap().to_string_lossy().to_string();
  assert!(name.starts_with("shot-glider") && name.contains(" 7") && name.ends_with(".png"), "{name}");
  // the file in the display's range: a Radiance HDR file, linear, read back as written
  let path = std::env::temp_dir().join(format!("ghl-ui-shot-{}.hdr", std::process::id()));
  ghl_ui::files::write_hdr(&path, 2, 1, &[[12.5, 2.5, 0.0], [0.0, 0.0, 0.0]]).expect("written");
  let b = std::fs::read(&path).unwrap();
  assert!(b.starts_with(b"#?RADIANCE"));
  let px = &b[b.len() - 8..b.len() - 4];
  let e = px[3] as i32 - 128;
  let r = (px[0] as f32 + 0.5) * 2f32.powi(e - 8);
  assert!((r - 12.5).abs() < 0.1, "1000 nits is kept: {r}");
}

/// Write an image of scRGB values into a texture of the post pass's scene, run the pass, and
/// read the result back.
fn post_run(scene: &[[f32; 4]], size: [u32; 2], p: &PostParams) -> Vec<[f32; 4]> {
  let rs = render_state(egui_kittest::wgpu::default_wgpu_setup());
  let (device, queue) = (&rs.device, &rs.queue);
  let mut post = Post::new(device, size);
  let half = |v: f32| -> u16 {
    // to a half float, for values in range
    let b = v.to_bits();
    let s = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 127 + 15;
    if v == 0.0 || e <= 0 {
      return s;
    }
    s | ((e as u16) << 10) | ((b >> 13) & 0x3ff) as u16
  };
  let bytes: Vec<u8> = scene.iter().flat_map(|c| c.iter().flat_map(|v| half(*v).to_le_bytes())).collect();
  queue.write_texture(
    wgpu::TexelCopyTextureInfo { texture: post.scene(), mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
    &bytes,
    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 8), rows_per_image: Some(size[1]) },
    wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
  );
  let target = device.create_texture(&wgpu::TextureDescriptor {
    label: None,
    size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: F16,
    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    view_formats: &[],
  });
  let view = target.create_view(&Default::default());
  let mut enc = device.create_command_encoder(&Default::default());
  post.run(device, queue, &mut enc, &view, F16, p);
  let row = (size[0] * 8).div_ceil(256) * 256;
  let buf = device.create_buffer(&wgpu::BufferDescriptor {
    label: None,
    size: (row * size[1]) as u64,
    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    mapped_at_creation: false,
  });
  enc.copy_texture_to_buffer(
    wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
    wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(size[1]) } },
    wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
  );
  queue.submit([enc.finish()]);
  buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
  let _ = device.poll(wgpu::PollType::wait_indefinitely());
  let data = buf.slice(..).get_mapped_range().unwrap();
  let f = |b: u16| {
    let (s, e, m) = (b >> 15, ((b >> 10) & 31) as i32, (b & 1023) as f32);
    let v = if e == 0 { m * 2f32.powi(-24) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 {
      -v
    } else {
      v
    }
  };
  let mut out = Vec::new();
  for y in 0..size[1] {
    for x in 0..size[0] {
      let o = (y * row + x * 8) as usize;
      out.push(std::array::from_fn(|k| f(u16::from_le_bytes([data[o + 2 * k], data[o + 2 * k + 1]]))));
    }
  }
  out
}

/// spec: light.glow
#[test]
fn line_work_spreads_light_by_the_strength_set_and_the_cells_never_glow() {
  let size = [512u32, 256];
  // the chrome on the left: a plate with a bright line; the universe on the right: lit cells
  let mut scene = vec![[0.0f32, 0.0, 0.0, 1.0]; 512 * 256];
  for y in 120..124 {
    for x in 40..200 {
      scene[y * 512 + x] = [10.0, 10.0, 10.0, 1.0];
    }
  }
  for y in 100..140 {
    for x in 400..440 {
      scene[y * 512 + x] = [12.5, 12.5, 12.5, 1.0];
    }
  }
  let chrome = vec![[0.0, 0.0, 256.0, 256.0]];
  let p = |glow: f32, chrome: Vec<[f32; 4]>| PostParams { hdr: true, paper: 2.5, peak: 12.5, glow, chrome, refresh: true };
  let none = post_run(&scene, size, &p(0.0, chrome.clone()));
  assert_eq!(none.iter().map(|c| c[0]).collect::<Vec<_>>(), scene.iter().map(|c| c[0]).collect::<Vec<_>>(), "no glow: the scene as it is");
  let full = post_run(&scene, size, &p(3.4, chrome.clone()));
  let half = post_run(&scene, size, &p(1.7, chrome));
  // beside the line, light spreads, by the strength set
  let at = |v: &[[f32; 4]], x: usize, y: usize| v[y * 512 + x][0];
  let (g1, g2) = (at(&full, 120, 150) - at(&scene, 120, 150), at(&half, 120, 150) - at(&scene, 120, 150));
  assert!(g1 > 0.01, "the line spreads light about it: {g1}");
  assert!((g1 / g2 - 2.0).abs() < 0.05, "twice as strong, twice the light: {g1} {g2}");
  // the cells are a source of nothing: with no chrome over them, nothing is added anywhere
  let clean = post_run(&scene, size, &PostParams { hdr: true, paper: 2.5, peak: 12.5, glow: 3.4, chrome: Vec::new(), refresh: true });
  for (a, b) in clean.iter().zip(&scene) {
    assert!((a[0] - b[0]).abs() < 1e-3, "the cells drawn without glow");
  }
}

/// spec: light.paper
#[test]
fn the_settings_windows_light_page_has_every_level_and_switch() {
  let (mut h, rs) = common::e2e::harness(app());
  h.state_mut().app.apply(Command::Display(Display::hdr(1037.0, 280.0)));
  h.state_mut().app.settings_at(Section::Light);
  common::e2e::snapshot(&mut h, &rs, "settings_light");
  assert_eq!(h.state().app.settings.light, ghl_ui::settings::LightSettings::default(), "drawing the page changes no setting");
  let page: Vec<String> = h.state().app.page(Section::Light).iter().map(|s| s.name.clone()).collect();
  for name in ["HDR output", "Paper white", "Peak", "Mean limit", "Light what changed", "Fall", "Sparks", "Keep large areas from flashing", "Test card"] {
    assert!(page.iter().any(|n| n == name), "{name} on the page: {page:?}");
  }
  // (the chrome's own light is a matter of its look)
  let look: Vec<String> = h.state().app.page(Section::Look).iter().map(|s| s.name.clone()).collect();
  for name in ["Glow", "Halo", "Ground"] {
    assert!(look.iter().any(|n| n == name) && !page.iter().any(|n| n == name), "{name} on the page of the look alone: {look:?}");
  }
  // (a switch is called by its setting's name, an amount is a scale and a figure)
  for label in ["HDR output", "Paper white, its scale", "Peak, its scale", "Mean limit, its scale", "Light what changed", "Fall, its scale"] {
    assert!(common::e2e::has(&h, label), "{label} in view");
  }
  // the keys walk it: down to paper white, a step right raises it; and the last of it is brought into view, in a window that is less high
  let mut low = app();
  low.apply(Command::Resize(egui::vec2(1280.0, 640.0), 1.0));
  low.apply(Command::Display(Display::hdr(1037.0, 280.0)));
  low.settings_at(Section::Light);
  let (mut h, _rs) = common::e2e::harness(low);
  h.run_steps(3);
  press(&mut h.state_mut().app, Key::Down);
  press(&mut h.state_mut().app, Key::Right);
  assert_eq!(h.state().app.paper(), 300.0);
  assert!(!common::e2e::has(&h, "Test card"), "guard: further down than the window is high");
  for _ in 0..page.len() {
    press(&mut h.state_mut().app, Key::Down);
  }
  h.run_steps(3);
  assert!(common::e2e::has(&h, "Test card"));
}

/// The kit's ground (`.k-ground`) at the device pixel `(x, y)` of a window `w` × `h` pixels, as
/// sRGB values: `radial-gradient(ellipse 80% 78% at 50% 42%, #041A2A 0%, #020C14 55%, #000 100%)`.
fn ground_at(x: u32, y: u32, w: f32, h: f32) -> [f32; 3] {
  let (qx, qy) = (x as f32 + 0.5, y as f32 + 0.5);
  let t = (((qx - 0.5 * w) / (0.8 * w)).powi(2) + ((qy - 0.42 * h) / (0.78 * h)).powi(2)).sqrt();
  let mix = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
  let (c0, c1, c2) = ([4.0, 26.0, 42.0], [2.0, 12.0, 20.0], [0.0, 0.0, 0.0]);
  if t < 0.55 {
    mix(c0, c1, t / 0.55)
  } else {
    mix(c1, c2, ((t - 0.55) / 0.45).clamp(0.0, 1.0))
  }
}

/// The window's size in device pixels, and places of it whose cell is empty and all the cells about it, away from the strip,
/// the rulers and every panel (and the halo around them).
fn empty_places(app: &App) -> ((u32, u32), Vec<(u32, u32)>) {
  let (wf, hf) = app.viewport_px();
  let (w, hh) = (wf as u32, hf as u32);
  let panels: Vec<egui::Rect> = app.layout.panels.iter().filter(|p| p.shown.on_screen()).map(|p| p.rect.expand(30.0)).collect();
  let mut places = Vec::new();
  for gy in 0..24 {
    for gx in 0..40 {
      let (x, y) = (40 + gx * (w - 80) / 40, 74 + gy * (hh - 100) / 24);
      if panels.iter().any(|r| r.contains(egui::pos2(x as f32, y as f32))) {
        continue;
      }
      let (cx, cy) = app.view.cell_at(wf, hf, x as f64 + 0.5, y as f64 + 0.5);
      let st: Vec<u8> = app.session.with(move |u| {
        let mut st = vec![0u8; 9];
        u.read_region(ghl::Rect { x: cx - 1, y: cy - 1, w: 3, h: 3 }, &mut st);
        st
      });
      if st.iter().all(|&s| s == 0) {
        places.push((x, y));
      }
    }
  }
  assert!(places.len() >= 40, "guard: places of empty universe to read: {}", places.len());
  ((w, hh), places)
}

/// spec: light.ground
#[test]
fn the_grounds_ramp_is_dithered_so_that_it_has_no_rings() {
  use common::e2e::*;
  use ghl_ui::{
    compose::gpu::{Ramp, Resources},
    layout::PanelId,
  };
  // how far the mean of a patch of 4 x 4 pixels, one round of the dither, is from the ramp there, over the places of empty
  // universe: a ramp in its steps is a quarter of a level off, a dithered one hardly at all
  let off = |ramp: Option<Ramp>| {
    let mut a = app();
    undressed(&mut a.settings);
    a.focus = ghl_ui::app::Focus::Panel(PanelId::Readout);
    let (mut h, rs) = harness(a);
    h.run_steps(4);
    // (the program's own drawing, or one with the ramp asked for)
    let res = match ramp {
      None => Resources::new(&rs.device, rs.target_format, 1.0),
      Some(r) => Resources::with_ramp(&rs.device, rs.target_format, 1.0, r),
    };
    rs.renderer.write().callback_resources.insert(res);
    prepare(&mut h, &rs);
    let shot = h.render().expect("a render");
    let ((w, hh), places) = empty_places(&h.state().app);
    let (mut sum, mut n) = (0.0f32, 0);
    for &(x, y) in &places {
      let patch: Vec<(u32, u32)> = (0..16).map(|i| (x + i % 4, y + i / 4)).collect();
      // (green and blue: red is a level or two in all)
      for k in 1..3 {
        let mean = |f: &dyn Fn(u32, u32) -> f32| patch.iter().map(|&(x, y)| f(x, y)).sum::<f32>() / 16.0;
        let want = mean(&|x, y| ground_at(x, y, w as f32, hh as f32)[k]);
        if want > 1.0 {
          sum += (mean(&|x, y| shot.get_pixel(x, y).0[k] as f32) - want).abs();
          n += 1;
        }
      }
    }
    assert!(n >= 40, "guard: patches of the ramp to read: {n}");
    sum / n as f32
  };
  let (shipped, plain) = (off(None), off(Some(Ramp::Plain)));
  assert!(shipped < 0.08, "the program's ramp is {shipped} of a level off");
  assert!(plain > 0.15, "guard: the ramp in its steps is {plain} of a level off");
}

/// spec: light.ground
#[test]
fn empty_cells_stand_on_the_kits_ground_or_on_black_and_the_visuals_keep_the_first_state_black() {
  use common::e2e::*;
  use ghl_ui::{
    app::pages::Value,
    layout::PanelId,
  };
  // the ground's own pixels: from four pixels a cell the lattice lies on the cells' first pixels
  // (`scale.grid`), and while the universe has the focus its reticle over them
  let mut a = app();
  undressed(&mut a.settings);
  a.focus = ghl_ui::app::Focus::Panel(PanelId::Readout);
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  let shot = |h: &mut egui_kittest::Harness<'static, World>| {
    prepare(h, &rs);
    h.render().expect("a render")
  };
  let on = shot(&mut h);
  assert!(h.state().app.settings.theme.ground, "on as shipped");
  let ((w, hh), places) = empty_places(&h.state().app);
  let mut blue = 0.0f32;
  for &(x, y) in &places {
    let want = ground_at(x, y, w as f32, hh as f32);
    let got = on.get_pixel(x, y).0;
    // (within a level: the rounding's half, and the halves of two ways to reckon it)
    for k in 0..3 {
      assert!((got[k] as f32 - want[k]).abs() <= 1.0, "at {x}, {y}: the ground {want:?}, drawn {got:?}");
    }
    blue = blue.max(got[2] as f32);
  }
  assert!(blue >= 20.0, "guard: places where the ramp is well above black, its deepest blue {blue}");
  // switched off on the page of the look: pure black there at the next frame
  let i = h.state().app.page(Section::Look).iter().position(|s| s.name == "Ground").expect("the ground's switch on the page of the look");
  h.state_mut().app.set(Section::Look, i, Value::Bool(false));
  assert!(!h.state().app.settings.theme.ground, "the switch sets it");
  h.run_steps(2);
  let off = shot(&mut h);
  for &(x, y) in &places {
    assert_eq!(off.get_pixel(x, y).0, [0, 0, 0, 255], "at {x}, {y}: black with the ground off");
  }
}

/// spec: light.halo
#[test]
fn the_chrome_has_a_halo_of_the_holo_blue_and_the_settings_turn_it_off() {
  use common::e2e::*;
  use ghl_ui::app::{pages::Value, scene::Slot};
  let (mut h, rs) = harness(app_sized(1920.0, 1080.0));
  h.run_steps(4);
  let shot = |h: &mut egui_kittest::Harness<'static, World>| {
    prepare(h, &rs);
    h.render().expect("a render")
  };
  let on = shot(&mut h);
  assert!(h.state().app.settings.theme.halo, "on as shipped");
  // switched off on the page of the look
  let i = h.state().app.page(Section::Look).iter().position(|s| s.name == "Halo").expect("the halo's switch on the page of the look");
  assert!(matches!(h.state().app.page(Section::Look)[i].field, Field::Switch(true)));
  h.state_mut().app.set(Section::Look, i, Value::Bool(false));
  assert!(!h.state().app.settings.theme.halo, "the switch sets it");
  h.run_steps(2);
  let off = shot(&mut h);
  let px = |img: &image::RgbaImage, x: f32, y: f32| img.get_pixel(x as u32, y as u32).0.map(|c| c as i32);
  // beside the readout's generation, in the gap a figure's width wide after its last: lit by the
  // halo in the holo blue (blue over red), and dark without it
  let g = h.state().out_slots.iter().find(|s| s.slot == Slot::Generation).map(|s| s.rect).expect("the generation's slot");
  let row = g.center().y;
  let lit: Vec<(f32, [i32; 4], [i32; 4])> = (0..60).map(|k| g.min.x + k as f32).map(|x| (x, px(&on, x, row), px(&off, x, row))).filter(|(_, a, b)| a != b).collect();
  assert!(!lit.is_empty(), "the halo lights what is around the generation's figures");
  for (x, a, b) in &lit {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    assert!(d[2] > 0 && d[2] >= d[0], "at {x}: the holo blue added, not white: {a:?} over {b:?}");
  }
  // the whole: what the halo adds is near the chrome alone, and with it off nothing is added
  let changed = on.pixels().zip(off.pixels()).filter(|(a, b)| a != b).count();
  assert!(changed > 1000, "the chrome all around has its halo: {changed} pixels");
  let size = h.state().app.size;
  let far = |x: f32, y: f32| h.state().app.layout.panels.iter().filter(|p| p.shown != ghl_ui::layout::Shown::Closed).all(|p| !p.rect.expand(16.0).contains(egui::pos2(x, y)));
  let (cx, cy) = (size.x * 0.6, size.y * 0.6);
  assert!(far(cx, cy), "guard: a place of the universe away from every panel");
  assert_eq!(px(&on, cx, cy), px(&off, cx, cy), "the universe away from the chrome as it is");
}

/// spec: light.halo
#[test]
fn the_halo_is_made_again_with_each_build_of_egui_and_between_builds_at_most_a_frame_of_120_hz_apart() {
  use ghl_ui::compose::halo::EVERY;
  let mut app = hdr_app(&filled(4, 4), 320.0, 180.0);
  let mut off = Offscreen::new(&app, F16);
  // the chrome painted with the frames' clock at `t`: when the halo was last made, and the picture
  let made = |t: f64, app: &mut App, off: &mut Offscreen| {
    off.halo_clock = Some(t);
    let pic = off.paint_chrome(app, Vec::new());
    (off.painted().and_then(|r| r.halo.made).map(|m| m.at), pic.px)
  };
  let owed = |t: f64, off: &mut Offscreen| off.painted().is_some_and(|r| r.halo.owed(t));
  let (first, pic) = made(1.0, &mut app, &mut off);
  assert_eq!(first, Some(1.0), "made at the first frame");
  assert!(!owed(3600.0, &mut off), "nothing was drawn since: none is owed, however long the window rests");
  let (kept, again) = made(1.0 + EVERY / 2.0, &mut app, &mut off);
  assert_eq!(kept, Some(1.0), "drawn again as made within a frame of 120 Hz");
  assert!(pic == again, "and the frame drawn with it is the frame drawn as it was made");
  let t = 1.0 + EVERY + 0.001;
  assert_eq!([1.0 + EVERY / 2.0, t].map(|t| owed(t, &mut off)), [false, true], "what that frame showed anew it may not lie round: a frame is owed for it, once it may be made again");
  assert_eq!(made(t, &mut app, &mut off).0, Some(t), "made again a frame of 120 Hz later");
  assert!(!owed(3600.0, &mut off), "and none is owed then");
  // egui's next build: made at once
  off.painted().expect("the drawing").builds += 1;
  let t = t + EVERY / 4.0;
  assert_eq!(made(t, &mut app, &mut off).0, Some(t), "made at once with egui's new build");
  // switched off: none kept, and made at once when on again
  app.settings.theme.halo = false;
  let t = t + EVERY / 4.0;
  assert_eq!(made(t, &mut app, &mut off).0, None, "none while off");
  app.settings.theme.halo = true;
  let t = t + EVERY / 4.0;
  assert_eq!(made(t, &mut app, &mut off).0, Some(t), "made at once when on again");
  // and round the chrome of that build, wherever that of the one before stood: a square at the left, then one at the right
  let square = |x: f32| {
    let mut m = egui::epaint::Mesh::default();
    m.add_colored_rect(egui::Rect::from_min_size(egui::pos2(x, 60.0), egui::vec2(40.0, 40.0)), ghl_ui::compose::theme::Ink::ink());
    let whole = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 180.0));
    vec![egui::ClippedPrimitive { clip_rect: whole, primitive: egui::epaint::Primitive::Mesh(m) }]
  };
  let at = [20.0, 240.0];
  let lit = at.map(|x| {
    off.painted().expect("the drawing").builds += 1;
    off.paint_chrome(&mut app, square(x))
  });
  app.settings.theme.halo = false;
  let bare = at.map(|x| off.paint_chrome(&mut app, square(x)));
  for (k, x) in at.into_iter().enumerate() {
    let beside = (62..98).filter(|&y| lit[k].at(x as u32 - 4, y) != bare[k].at(x as u32 - 4, y) && lit[k].at(x as u32 + 44, y) != bare[k].at(x as u32 + 44, y)).count();
    assert_eq!(beside, 36, "the halo at both sides of the square at {x}");
  }
}

/// spec: light.halo
#[test]
fn through_the_chrome_the_halo_in_linear_light_is_as_the_drawing_composites_it_on_srgb_values() {
  use egui::{
    epaint::{Mesh, Primitive},
    pos2, ClippedPrimitive, Color32, Rect,
  };
  use ghl_ui::compose::{
    gpu::BackdropCallback,
    theme::{self, Ink},
  };
  // the universe empty where the chrome lies (the block of cells in its middle), the display in
  // HDR at an SDR white of 200 nits; over it, as the chrome: a square of the ground at 80 %, as the
  // dial's disc is, and a float plate (its backdrop, and its fill as `kit::float_plate` draws it)
  let mut app = hdr_app(&filled(4, 4), 320.0, 180.0);
  at(&mut app, 8, 2, 2);
  let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(320.0, 180.0));
  let disc = Rect::from_min_max(pos2(20.0, 20.0), pos2(100.0, 100.0));
  let plate = Rect::from_min_max(pos2(220.0, 116.0), pos2(310.0, 172.0));
  let mesh = |r: Rect, c: Color32| {
    let mut m = Mesh::default();
    m.add_colored_rect(r, c);
    ClippedPrimitive { clip_rect: full, primitive: Primitive::Mesh(m) }
  };
  let shapes = || {
    let poly = vec![plate.left_top(), plate.right_top(), plate.right_bottom(), plate.left_bottom()];
    vec![
      mesh(disc, theme::at(Ink::bg(), 0.8)),
      ClippedPrimitive { clip_rect: plate, primitive: Primitive::Callback(egui_wgpu::Callback::new_paint_callback(plate, BackdropCallback { poly, alpha: 1.0, apart: false })) },
      mesh(plate, ghl_ui::compose::kit::plate_fill()),
    ]
  };
  // on the kit's ground and on black: the same chrome on a target that keeps sRGB values, as the
  // drawing composites, and on the window's, in linear light (1.0 = 80 nits)
  for ground in [true, false] {
    app.settings.theme.ground = ground;
    let mut srgb = Offscreen::new(&app, wgpu::TextureFormat::Rgba8Unorm);
    let bare = srgb.paint_chrome(&mut app, Vec::new());
    let drawn = srgb.paint_chrome(&mut app, shapes());
    let mut f16 = Offscreen::new(&app, F16);
    let lit = f16.paint_chrome(&mut app, shapes());
    let paper = app.paper() / 80.0;
    let enc = |l: f32| {
      let l = (l / paper).max(0.0);
      255.0 * if l <= 0.003_130_8 { 12.92 * l } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
    };
    // inside the square and the plate (deep, and two pixels in from an edge), and beside them (off
    // the hatch past the universe's edge, every twelfth diagonal)
    let at_px = [(61, 60), (22, 60), (25, 24), (16, 60), (62, 105), (265, 146), (222, 146), (216, 146), (265, 176)];
    for (x, y) in at_px {
      let under = if ground { ground_at(x, y, 320.0, 180.0) } else { [0.0; 3] };
      let b = bare.at(x, y);
      assert!((0..3).all(|k| (b[k] - under[k]).abs() <= 1.5), "guard: the universe is its ground at {x}, {y}: {b:?} against {under:?}");
      let (got, want) = (lit.at(x, y), drawn.at(x, y));
      for k in 0..3 {
        assert!((enc(got[k]) - want[k]).abs() <= 2.0, "at {x}, {y} on the ground {ground}: {:.1} in linear light, {} as drawn ({got:?} against {want:?})", enc(got[k]), want[k]);
      }
    }
    // and the halo is seen through the square as the drawing has it: the holo blue at 70 % of its
    // cover over the ground, the square letting a fifth through
    let (h, p) = (Ink::holo(), theme::at(Ink::bg(), 0.8));
    let deep = drawn.at(61, 60);
    let g = if ground { ground_at(61, 60, 320.0, 180.0)[2] } else { 0.0 };
    let want = p.b() as f32 + 0.2 * (0.7 * 0.8 * h.b() as f32 + (1.0 - 0.7 * 0.8) * g);
    assert!((deep[2] - want).abs() <= 2.0, "blue under the square {} against {want:.1} on the ground {ground}", deep[2]);
  }
}

/// The settings and the Rules window are opened over the main window's chrome and are not of it: neither's drawing has a halo.
/// spec: light.halo-settings
#[test]
fn a_window_opened_over_the_chrome_has_no_halo_and_the_chrome_it_covers_keeps_its_own() {
  use common::e2e::*;
  use ghl_ui::{app::PanelCmd, board::Edges, gesture::Snapping, layout::PanelId};
  type Open = (&'static str, fn(&mut App));
  let windows: [Open; 2] = [("the settings", |a| a.settings_at(Section::Light)), ("the Rules window", |a| a.apply(Command::act("rules.open")))];
  for (what, open) in windows {
    // the drawer dragged to where either window's left edge comes over it
    let mut a = app_sized(1920.0, 1080.0);
    let r = a.layout.panel(PanelId::Drawer).expect("the drawer").rect;
    let at = r.min + egui::vec2(60.0, 12.0);
    let to = at + egui::vec2(if what == "the settings" { 420.0 } else { 180.0 }, 150.0);
    for c in [PanelCmd::Begin(PanelId::Drawer, Edges::MOVE, at), PanelCmd::To(to, Snapping::Off), PanelCmd::End] {
      a.apply(Command::Panel(c));
    }
    // (the focus's frame off the drawer: a window takes the focus as it opens)
    a.focus = ghl_ui::app::Focus::Universe;
    let (mut h, rs) = harness(a);
    h.run_steps(4);
    let shots = |h: &mut egui_kittest::Harness<'static, World>| {
      [true, false].map(|halo| {
        h.state_mut().app.settings.theme.halo = halo;
        prepare(h, &rs);
        drawn_again(h, &rs)
      })
    };
    let (shut, dark) = shots(&mut h).into();
    open(&mut h.state_mut().app);
    h.run_steps(20);
    let (over, bare) = shots(&mut h).into();
    let shown = |id: PanelId| h.state().app.layout.panel(id).filter(|p| p.shown.on_screen()).map(|p| p.rect);
    let r = shown(PanelId::Rules).or(shown(PanelId::Settings)).expect("the window's rectangle");
    // (its plate has its upper left and its lower right corner cut)
    let cut = ghl_ui::compose::kit::CUT + 1.0;
    let is_within = |q: egui::Pos2| r.contains(q) && (q - r.min).x + (q - r.min).y >= cut && (r.max - q).x + (r.max - q).y >= cut;
    assert!(r.width() > 700.0 && r.height() > 500.0, "guard: {what}: {r:?}");
    let (mut beside, mut within) = (0, 0);
    for (x, y, p) in over.enumerate_pixels() {
      let q = [&bare, &shut, &dark].map(|i| i.get_pixel(x, y).0.map(i32::from));
      let ([b, s, d], p) = (q, p.0.map(i32::from));
      if is_within(egui::pos2(x as f32 + 0.5, y as f32 + 0.5)) {
        assert_eq!(p, b, "{what}: at {x}, {y}, within it: the halo changes nothing");
        within += 1;
        continue;
      }
      // as far from it as a halo reaches there is the chrome's own alone, as it is without the window: no more of it than the
      // shadow the window casts leaves
      if r.expand(12.0).contains(egui::pos2(x as f32, y as f32)) {
        for k in 0..3 {
          assert!(p[k] - b[k] <= s[k] - d[k] + 1, "{what}: at {x}, {y}, beside it: {p:?}, without the halo {b:?}; with the window shut {s:?} and {d:?}");
        }
        beside += u32::from(s != d);
      }
    }
    assert!(within > 300_000 && beside > 100, "guard: {what}: {within} pixels within it, {beside} beside it that the drawer's halo reaches");
  }
}

/// The plate of a window that stands apart, in linear light as on a target of sRGB values: the universe blurred shows through its
/// fill as the drawing composites the two, and no halo with it or around it.
/// spec: light.halo-settings
#[test]
fn the_plate_of_a_window_that_stands_apart_is_as_drawn_in_linear_light_too() {
  use ghl_ui::compose::{gpu::apart, kit};
  // live cells under the plate's middle, its ends over the ground alone
  let mut app = hdr_app(&filled(12, 12), 320.0, 180.0);
  app.settings.theme.ground = true;
  undressed(&mut app.settings);
  at(&mut app, 8, 6, 6);
  let plate = egui::Rect::from_min_max(egui::pos2(16.0, 50.0), egui::pos2(304.0, 130.0));
  // the shapes as egui makes them of the plate, and of one that is the main window's chrome
  let shapes = |is_apart: bool| {
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 180.0))), ..Default::default() };
    let out = ctx.run_ui(input, |ui| apart(ui, is_apart, |ui| if is_apart { kit::window_plate(ui.painter(), plate, kit::Bar::None) } else { kit::float_plate(ui.painter(), plate, true, true, false) }));
    let mut out = out;
    out.textures_delta.clear();
    ctx.tessellate(out.shapes, 1.0)
  };
  let mut srgb = Offscreen::new(&app, wgpu::TextureFormat::Rgba8Unorm);
  let bare = srgb.paint_chrome(&mut app, Vec::new());
  let drawn = srgb.paint_chrome(&mut app, shapes(true));
  let chrome = srgb.paint_chrome(&mut app, shapes(false));
  let lit = Offscreen::new(&app, F16).paint_chrome(&mut app, shapes(true));
  let paper = app.paper() / 80.0;
  let enc = |l: f32| 255.0 * ghl_ui::compose::theme::from_linear((l / paper).max(0.0));
  let fill = kit::plate_fill();
  let inside = plate.shrink(14.0);
  let (mut cells, mut halo) = (0, 0);
  for y in 0..drawn.h {
    for x in 0..drawn.w {
      let q = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
      let (d, b, c) = (drawn.at(x, y), bare.at(x, y), chrome.at(x, y));
      if !plate.expand(1.0).contains(q) {
        assert_eq!(d, b, "at {x}, {y}, beside the plate: the universe as it is");
        halo += usize::from(c != b);
      } else if inside.contains(q) {
        // (the fill lets less than a fifth of the haze through, and nothing is added to it)
        let least = [fill.r(), fill.g(), fill.b()].map(f32::from);
        let l = lit.at(x, y);
        // (over the ground alone; the haze of the cells is lighter there, where they are averaged as light is)
        let ground = !(70..250).contains(&x);
        for k in 0..3 {
          assert!(d[k] >= least[k] - 1.0 && d[k] <= least[k] + 255.0 * (1.0 - fill.a() as f32 / 255.0) + 1.0, "at {x}, {y}: {d:?} over {least:?}");
          let off = enc(l[k]) - d[k];
          assert!(off >= -1.5 && (off <= 1.5 || !ground), "at {x}, {y}: {:.1} in linear light, {} as drawn", enc(l[k]), d[k]);
        }
        cells += usize::from(d[1] > least[1] + 20.0);
        assert!(c[2] >= d[2], "guard: at {x}, {y}: the chrome's plate has its halo behind it: {c:?}, this one none: {d:?}");
      }
    }
  }
  assert!(cells > 500 && halo > 1000, "guard: {cells} pixels over the cells' haze, {halo} of the chrome's halo beside its plate");
}

/// Whether a cell in the window lives, which the box of the live cells does not say: it has room between them, and the frame goes past the
/// window's edges.
/// spec: view.lost
#[test]
fn the_renderer_sees_whether_any_cell_in_the_window_lives() {
  use ghl_ui::app::{Scale, ViewState};
  // two blocks of Life, 600 cells apart
  let mut a = hdr_app(&scratch("two-blocks.rle", b"x = 602, y = 2, rule = B3/S23\n2o598b2o$2o598b2o!\n"), 320.0, 180.0);
  let mut off = Offscreen::new(&a, F16);
  let mut empty = |a: &mut App, s: Scale, x: i64| {
    a.view = ViewState::centred(x, 0, s);
    a.send_view();
    settle(a);
    for _ in 0..12 {
      off.render(a);
      if !off.res.counting(true) {
        return off.res.stats().expect("summed").empty;
      }
    }
    panic!("nothing came back in twelve draws");
  };
  for (s, x, want) in [(Scale::Px(1), 300, true), (Scale::Px(1), 0, false), (Scale::Px(8), 300, true), (Scale::Px(8), 601, false), (Scale::Cells(2), 300, false), (Scale::Cells(1), 700, false), (Scale::Cells(1), 1000, true)] {
    assert_eq!(empty(&mut a, s, x), want, "{s:?} about {x}");
  }
  // five cells across: the first live one just past the window's right edge, and just in it
  let edge = (-20..20).find(|x| !empty(&mut a, Scale::Px(64), *x)).expect("a view that has it");
  let (w, h) = a.viewport_px();
  a.view = ViewState::centred(edge, 0, Scale::Px(64));
  assert_eq!(a.view.cell_at(w, h, w - 1.0, 0.0).0, 0, "the block's first column is the window's last");
  let v = { a.view = ViewState::centred(edge - 1, 0, Scale::Px(64)); a.placed().view };
  assert!(v.rect().contains(0, 0), "guard: the frame before has it, and the window did not");
}

/// What a plate covers is hidden by its backdrop: with the halo on, it is not seen through the plate either, on a target in linear
/// light, where the halo is written for what lies over it, as little as on one of sRGB values.
/// spec: light.halo
#[test]
fn what_a_plate_covers_is_not_seen_through_it_on_either_target() {
  use ghl_ui::compose::kit;
  let mut app = hdr_app(&filled(12, 12), 320.0, 180.0);
  app.settings.theme.ground = true;
  undressed(&mut app.settings);
  at(&mut app, 8, 6, 6);
  let plate = egui::Rect::from_min_max(egui::pos2(16.0, 40.0), egui::pos2(304.0, 140.0));
  let shapes = |covers: bool| {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 180.0))), ..Default::default() };
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(input, |ui| {
      if covers {
        // a panel of its own, and something bright on it
        let under = plate.shrink(20.0);
        kit::float_plate(ui.painter(), under, true, true, true);
        ui.painter().rect_filled(under.shrink(16.0), 0.0, egui::Color32::WHITE);
      }
      kit::float_plate(ui.painter(), plate, true, true, true);
    });
    out.textures_delta.clear();
    ctx.tessellate(out.shapes, 1.0)
  };
  let paper = app.paper() / 80.0;
  for format in [wgpu::TextureFormat::Rgba8Unorm, F16] {
    let shown = |p: [f32; 4]| if format == F16 { p.map(|l| 255.0 * ghl_ui::compose::theme::from_linear((l / paper).max(0.0))) } else { p };
    let mut off = Offscreen::new(&app, format);
    let alone = off.paint_chrome(&mut app, shapes(false));
    let over = off.paint_chrome(&mut app, shapes(true));
    for y in 0..over.h {
      for x in 0..over.w {
        let (o, a) = (shown(over.at(x, y)), shown(alone.at(x, y)));
        assert!((0..3).all(|k| (o[k] - a[k]).abs() <= 1.0), "{format:?}, at {x}, {y}: {o:?} over a panel, {a:?} over none");
      }
    }
  }
}

/// spec: light.card
#[test]
fn the_test_card_in_the_clean_view() {
  let (mut h, rs) = common::e2e::harness(app());
  h.state_mut().app.apply(Command::Display(Display::hdr(1037.0, 280.0)));
  h.state_mut().app.apply(Command::act("full.clean"));
  h.state_mut().app.apply(Command::act("light.card"));
  common::e2e::snapshot(&mut h, &rs, "card_clean");
  assert!(common::e2e::has(&h, "1,000 nits") || h.state().app.scene().card.iter().any(|c| c.1 == "1,000 nits"));
}

/// The universe painted as the window's frame thread paints it: egui's callbacks prepared once,
/// when egui built its meshes, and painted at every frame after, with a panel's plate over the
/// cells. With nothing else happening in the window (no input, no new meshes), each frame shows
/// the newest generation, around the plate and blurred under it.
#[test]
fn every_frame_shows_the_newest_cells_around_and_under_a_plate_with_the_window_left_alone() {
  let (mut app, mut off) = glider_lit();
  let (gx, gy) = px_of(&app, 1, 1);
  // a plate over the glider's left half
  let plate = egui::Rect::from_min_max(egui::pos2(gx as f32 - 60.0, gy as f32 - 50.0), egui::pos2(gx as f32 + 2.0, gy as f32 + 50.0));
  // egui builds its meshes twice (the window opened, a pointer moved), then not again
  off.paint(&mut app, plate, true);
  let first = off.paint(&mut app, plate, true);
  for k in 0..8 {
    step_at(&mut app, 2.0 + k as f64 * 0.5);
  }
  let painted = off.paint(&mut app, plate, false);
  let direct = off.render(&mut app);
  let inside = |x: u32, y: u32| plate.contains(egui::pos2(x as f32 + 0.5, y as f32 + 0.5));
  let (mut moved, mut under, mut wrong) = (0, 0, 0);
  for y in 0..first.h {
    for x in 0..first.w {
      let (a, b, d) = (first.at(x, y), painted.at(x, y), direct.at(x, y));
      if inside(x, y) {
        under += usize::from(a != b);
      } else {
        moved += usize::from(a != b);
        wrong += usize::from(b != d);
      }
    }
  }
  assert!(moved > 0, "around the plate, the cells are the newest frame's, not the first one's");
  assert!(under > 0, "under the plate, the blurred cells are the newest frame's");
  assert_eq!(wrong, 0, "around the plate, the frame painted is the frame drawn directly");
}

/// A lamp of the tiles' family (#E69F00) at the window's upper right, away from the glider: a
/// mask all pictogram, so that its middle is the colour alone, and its bar under it.
fn tiles_lamp() -> ghl_ui::compose::gpu::LitLamp {
  ghl_ui::compose::gpu::LitLamp {
    icon: egui::Rect::from_min_size(egui::pos2(260.0, 20.0), egui::vec2(16.0, 16.0)),
    bar: Some(egui::Rect::from_min_size(egui::pos2(265.0, 37.0), egui::vec2(6.0, 2.0))),
    colour: egui::Color32::from_rgb(0xE6, 0x9F, 0x00),
    mask: std::sync::Arc::new(ghl_ui::compose::icons::Mask { key: "test-square".into(), px: 16, alpha: vec![255; 256] }),
    alpha: 1.0,
  }
}

/// spec: vis.lamps
#[test]
fn a_lamp_that_is_on_stands_at_the_top_of_the_displays_range() {
  // a display in HDR, its peak 1000 nits and its paper white 200
  let (mut app, mut off) = glider_lit();
  let pic = off.paint_lamps(&mut app, vec![tiles_lamp()]);
  let lin = |u: u8| {
    let c = u as f32 / 255.0;
    if c <= 0.04045 {
      c / 12.92
    } else {
      ((c + 0.055) / 1.055).powf(2.4)
    }
  };
  for (x, y, what) in [(268, 28, "its pictogram"), (267, 37, "its bar")] {
    let n = pic.nits(x, y);
    assert!((n - 1000.0).abs() < 15.0, "{what}: its strongest primary at the peak, {n} nits");
    // the colour kept: green to red as the family's colour has them in linear light, no blue
    let c = pic.at(x, y);
    assert!((c[1] / c[0] - lin(0x9F) / lin(0xE6)).abs() < 0.01 && c[2] < 0.01, "{what}: its own colour, {c:?}");
  }
  assert!(pic.nits(250, 28) < 1.0, "and nothing beside it");
  // on a display without HDR: the colour two fifths of the way to white, at paper white
  let mut app = App::new(ghl_ui::app::AppConfig { open: Some(scratch("sdr-lamp.rle", GLIDER.as_bytes())), size: egui::vec2(320.0, 180.0), engines: ghl::Config::cpu(), settings: on_black(), ..Default::default() });
  assert!(!app.levels().hdr, "guard: no HDR");
  at(&mut app, 8, 1, 1);
  app.tick(1.0);
  let mut off = Offscreen::new(&app, SRGB);
  let pic = off.paint_lamps(&mut app, vec![tiles_lamp()]);
  let want = ghl_ui::compose::kit::lamp_sdr(egui::Color32::from_rgb(0xE6, 0x9F, 0x00));
  let got = pic.at(268, 28);
  for (g, w) in got[..3].iter().zip([want.r(), want.g(), want.b()]) {
    assert!((g - w as f32).abs() <= 1.0, "two fifths of the way to white: {got:?}, {want:?}");
  }
}

/// The light's sums, read back from the device, keep coming frame after frame: a read buffer is
/// read once wgpu lets it be, mapped again, and never waits for its mapping's callback (which a
/// refused configuration of the surface drops, `compose::gpu::when_mapped`).
/// spec: light.limit
#[test]
fn the_lights_sums_keep_coming_back_frame_after_frame() {
  let (mut app, mut off) = glider_lit();
  let mut got = 0;
  for k in 0..24 {
    step_at(&mut app, 2.0 + k as f64 * 0.05);
    off.render(&mut app);
    got += usize::from(off.res.take_stats().is_some());
  }
  // a sum is copied out at a frame and read at a later one, through a ring of three buffers
  assert!(got >= 20, "sums read back in {got} of 24 frames");
}
