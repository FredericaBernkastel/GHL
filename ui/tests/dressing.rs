//! The dressing (`own.dressing`): the dust, the lattice floor, the rings and the corner marks, each on or off by itself; and with all of them off
//! nothing on screen but readings and controls.

use egui::{pos2, vec2, Rect};
use ghl_ui::{
  app::{
    light::{Dust, DUST_GOES},
    pages::{Section, Value},
    App, AppConfig, Command, Focus, PanelCmd, SettingCmd,
  },
  board::Shown,
  compose::theme::{from_linear, Ink},
  layout::{PanelId, STRIP},
  vis::VisId,
};

use crate::common::{
  self,
  e2e::*,
  gpu::{Offscreen, Picture},
  scratch, settle,
};

const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The four, as their page names them.
const FOUR: [&str; 4] = ["Dust", "Lattice floor", "Rings", "Corner marks"];

fn switch(a: &mut App, name: &str, on: bool) {
  let i = a.page(Section::Look).iter().position(|s| s.name == name).unwrap_or_else(|| panic!("{name}"));
  a.apply(Command::Setting(SettingCmd::Set(Section::Look, i, Value::Bool(on))));
}

/// The motes of the main window's drawing: where each is, how large, and in which of its two layers.
fn drawn() -> Vec<(f32, f32, f32, usize)> {
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("the specification");
  let svg = spec.split_once(r#"<svg class="lay dust""#).expect("the drawing's dust").1.split_once("</svg>").unwrap().0;
  let number = |s: &str, name: &str| s.split_once(&format!(r#"{name}=""#)).unwrap().1.split_once('"').unwrap().0.parse::<f32>().unwrap();
  let layers: Vec<&str> = svg.split("<g ").skip(1).collect();
  assert_eq!(layers.len(), 2);
  layers.iter().enumerate().flat_map(|(k, g)| g.split("<circle ").skip(1).map(move |c| (number(c, "cx"), number(c, "cy"), number(c, "r"), k))).collect()
}

/// What of a pixel a disc covers.
fn covered((x, y): (u32, u32), (cx, cy, r): (f32, f32, f32)) -> f32 {
  let of = |k: u32| (k as f32 + 0.5) / 16.0;
  (0..256).filter(|k| (x as f32 + of(k % 16) - cx).hypot(y as f32 + of(k / 16) - cy) <= r).count() as f32 / 256.0
}

/// An app of a pattern in a window with every panel closed, the four on.
fn bare(path: std::path::PathBuf, w: f32, h: f32) -> App {
  let size = vec2(w, h);
  let mut s = common::apart(size);
  s.board.panels.iter_mut().for_each(|p| p.shown = Shown::Closed);
  App::new(AppConfig { open: Some(path), size, engines: ghl::Config::cpu(), settings: s, ..Default::default() })
}

fn dust(a: &App) -> Option<Dust> {
  a.lighting(1.0).dust
}

fn differ(a: &Picture, b: &Picture) -> Vec<(u32, u32)> {
  (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))).filter(|&(x, y)| a.at(x, y) != b.at(x, y)).collect()
}

/// spec: own.dressing
#[test]
fn the_dust_is_the_drawings_and_lies_on_the_ground_alone() {
  // soup in the middle, the universe empty round it
  let mut a = bare(scratch("dust.rle", b"x = 3, y = 3, rule = B3/S23\nbob$2bo$3o!\n"), 2560.0, 1440.0);
  a.apply(Command::value("file.soup", "600 B3/S23 7"));
  settle(&mut a);
  let motes = drawn();
  assert_eq!(motes.len(), 180);
  for (scale, format) in [("2 px", SRGB), ("2 px", F16), ("1 px", SRGB), ("5 px", SRGB), ("2^1", SRGB)] {
    a.apply(Command::value("view.scale", scale));
    settle(&mut a);
    let mut off = Offscreen::new(&a, format);
    let mut shot = |a: &mut App| loop {
      let p = off.render(a);
      if !off.res.sending() {
        return p;
      }
    };
    switch(&mut a, "Dust", true);
    let on = shot(&mut a);
    switch(&mut a, "Dust", false);
    let without = shot(&mut a);
    (a.settings.dressing.floor, a.settings.scale.grid) = (false, false);
    let nothing = shot(&mut a);
    (a.settings.dressing.floor, a.settings.scale.grid) = (true, true);
    // the second layer comes as the first goes: at the start of a run the one stands where it was drawn, the other as far off as it goes
    let gone = |k: usize| if k == 1 { DUST_GOES } else { [0.0; 2] };
    let at: Vec<(f32, f32, f32, f32)> = motes.iter().map(|&(x, y, r, k)| (x + gone(k)[0], y + gone(k)[1], r, [0.5, 0.3][k])).collect();
    let srgb = |c: [f32; 4]| if format == F16 { c.map(|v| 255.0 * from_linear(v)) } else { c };
    let ink = Ink::chrome2();
    let ink = [ink.r(), ink.g(), ink.b()].map(f32::from);
    let (mut seen, mut hidden) = (0, 0);
    let mut told = std::collections::HashSet::new();
    for &(cx, cy, r, share) in &at {
      let mut any = false;
      for (x, y) in ((cy - 3.0) as u32..=(cy + 3.0) as u32).flat_map(|y| ((cx - 3.0) as u32..=(cx + 3.0) as u32).map(move |x| (x, y))) {
        // (one that lies over another is mixed onto that: they are read by themselves)
        let others = at.iter().filter(|m| m.0 != cx || m.1 != cy).any(|m| (m.0 - cx).hypot(m.1 - cy) < 6.0);
        if x >= on.w || y >= on.h || y < STRIP as u32 || others {
          continue;
        }
        let c = covered((x, y), (cx, cy, r));
        let (is, under) = (srgb(on.at(x, y)), srgb(without.at(x, y)));
        let c0 = srgb(nothing.at(x, y));
        let (ground, lined) = (c0[2] < 60.0 && c0[1] < 40.0, c0 != under);
        if is != under {
          any = true;
          assert!(ground, "{scale}: {x}, {y} was {under:?}, no ground, and is {is:?}");
          for k in 0..3 {
            let want = under[k] + (ink[k] - under[k]) * share * c;
            // (a line of the lattice is over it, a cross under it: there is less of it there)
            let fits = if lined { is[k] >= under[k] - 1.0 && is[k] <= want + 2.5 } else { (is[k] - want).abs() <= 2.5 };
            assert!(fits, "{scale}: {x}, {y}: {is:?}, not {want} of {under:?}, {c} covered");
          }
        }
        told.insert((x, y));
      }
      seen += usize::from(any);
      hidden += usize::from(!any);
    }
    assert!(seen > 90 && hidden > 5, "{scale}: guard: {seen} motes seen, {hidden} under cells or off the window");
    // nothing anywhere else
    let near = |(x, y): (u32, u32)| at.iter().any(|m| (m.0 - x as f32 - 0.5).hypot(m.1 - y as f32 - 0.5) < 3.0);
    let more: Vec<_> = differ(&on, &without).into_iter().filter(|p| !told.contains(p) && !near(*p)).collect();
    assert!(more.is_empty(), "{scale}: {} pixels far from every mote: {:?}", more.len(), &more[..more.len().min(5)]);
  }
}

/// spec: own.dressing
#[test]
fn the_dust_goes_with_the_seconds_the_universe_has_played_and_stands_while_it_stands() {
  let mut a = bare(ghl_ui::patterns::counter(), 1280.0, 720.0);
  let first = dust(&a).expect("as shipped there is some");
  a.tick(a.now + 90.0);
  assert_eq!(dust(&a), Some(first), "a minute and a half over a universe that stands");
  a.moved = 27.0;
  let there = dust(&a).unwrap();
  assert_eq!(there.gone[0], DUST_GOES, "the first layer, gone all its way");
  let at = |a: &mut App, s: f64| {
    a.moved = s;
    dust(a).unwrap().gone
  };
  // to and fro, never further, and no leap anywhere
  let mut was = at(&mut a, 0.0);
  for k in 1..5000 {
    let now = at(&mut a, k as f64 / 20.0);
    for (l, w) in now.iter().zip(&was) {
      assert!((0.0..=16.0).contains(&l[0]) && (-10.0..=0.0).contains(&l[1]) && (l[0] - w[0]).abs() < 0.06 && (l[1] - w[1]).abs() < 0.06, "{l:?} after {w:?}");
    }
    was = now;
  }
  // a second and a quarter of a point at the most: the ground does not run past the eyes
  a.moved = 0.0;
  // as large on a display of twice the pixels, and as far as it goes there in points
  a.apply(Command::Resize(vec2(1280.0, 720.0), 2.0));
  a.moved = 27.0;
  assert_eq!(dust(&a).unwrap().gone[0], DUST_GOES.map(|v| 2.0 * v));
}

/// Neither where the universe is alone (the clean view, the screensaver), nor on the test card, nor where a visual has the window.
/// spec: own.dressing
#[test]
fn there_is_no_dust_and_no_cross_where_the_program_shows_none_of_its_own() {
  let mut a = common::app_shipped(1920.0, 1080.0);
  a.apply(Command::value("view.scale", "2 px"));
  let has = |a: &App| (dust(a).is_some(), a.lighting(1.0).crosses.is_some());
  assert_eq!(has(&a), (true, true));
  a.apply(Command::act("full.clean"));
  assert!(a.clean, "guard");
  assert_eq!(has(&a), (false, false), "the clean view");
  a.apply(Command::act("full.clean"));
  a.apply(Command::act("light.card"));
  assert_eq!(has(&a), (false, false), "the test card");
  a.apply(Command::act("light.card"));
  assert_eq!(has(&a), (true, true));
  let id = PanelId::Vis(VisId::Word);
  a.apply(Command::Panel(PanelCmd::Open(id)));
  a.apply(Command::Panel(PanelCmd::Focus(id)));
  a.apply(Command::act("vis.middle"));
  assert!(a.layout.corner.is_some(), "guard: the universe is in its corner");
  assert_eq!(has(&a), (false, false), "in a visual's corner");
}

/// Each switch by itself, on the whole window: what goes with it is where that is, and nothing else changes; and with all four off the
/// universe's ground has nothing on it.
/// spec: own.dressing
#[test]
fn each_of_the_four_goes_by_itself_and_without_them_the_ground_has_nothing_on_it() {
  let mut a = common::app_sized(1920.0, 1080.0);
  a.settings.board.panels.iter_mut().for_each(|p| p.shown = Shown::Closed);
  (a.settings.theme.halo, a.settings.theme.glow) = (false, 0.0);
  a.relayout();
  a.apply(Command::value("view.scale", "2 px"));
  a.focus = Focus::Universe;
  settle(&mut a);
  let (mut h, rs) = harness(a);
  h.state_mut().dust = true;
  let shot = |h: &mut egui_kittest::Harness<'static, World>, on: [bool; 4]| {
    for (name, on) in FOUR.into_iter().zip(on) {
      switch(&mut h.state_mut().app, name, on);
    }
    h.run_steps(2);
    prepare(h, &rs);
    h.render().expect("the window rendered")
  };
  let all = shot(&mut h, [true; 4]);
  let none = shot(&mut h, [false; 4]);
  let live = live_of(&mut h);
  let [rx, ry] = live.dynamic.marks.reticle.expect("the universe has the focus").at;
  let (w, hi) = (all.width(), all.height());
  let diff = |a: &image::RgbaImage, b: &image::RgbaImage| -> Vec<(u32, u32)> { a.enumerate_pixels().filter(|(x, y, p)| *p != b.get_pixel(*x, *y)).map(|(x, y, _)| (x, y)).collect() };
  let mut by_one: Vec<std::collections::HashSet<(u32, u32)>> = Vec::new();
  for k in 0..4 {
    let mut on = [true; 4];
    on[k] = false;
    let gone = diff(&all, &shot(&mut h, on));
    assert!(gone.len() > 40, "{}: {} pixels", FOUR[k], gone.len());
    by_one.push(gone.into_iter().collect());
  }
  let c = 12.0;
  let corners = [Rect::from_min_size(pos2(w as f32 - c, STRIP + 2.0), vec2(c, c)), Rect::from_min_size(pos2(w as f32 - c, hi as f32 - c), vec2(c, c))];
  let at = |(x, y): (u32, u32)| pos2(x as f32 + 0.5, y as f32 + 0.5);
  assert!(by_one[2].iter().all(|&p| at(p).distance(pos2(rx, ry)) < 52.0), "the rings are about the cursor");
  assert!(by_one[3].iter().all(|&p| corners.iter().any(|r| r.contains(at(p)))), "the corner marks are at the corners");
  assert!(by_one[0].is_disjoint(&by_one[2]) || by_one[0].intersection(&by_one[2]).count() < 20);
  // what the four together take away is what each takes away
  let together: std::collections::HashSet<_> = diff(&all, &none).into_iter().collect();
  let union: std::collections::HashSet<_> = by_one.iter().flatten().copied().collect();
  assert!(union.difference(&together).count() < 20 && together.difference(&union).count() < 20, "{} by all, {} by each", together.len(), union.len());
  // without them: the ground is the ground, wherever no cell, no ruler and no part of the chrome is; and four ticks say where the keys are
  let lamps = h.state().app.layout.lamps().map(|r| r.expand(4.0));
  let tab = h.state().app.layout.tab.map(|t| t.rect.expand(4.0));
  let (mut ground, mut ticks) = (0, 0);
  for (x, y, p) in none.enumerate_pixels() {
    let q = at((x, y));
    if q.x < 24.0 || q.y < STRIP + 24.0 || lamps.is_some_and(|r| r.contains(q)) || tab.is_some_and(|r| r.contains(q)) {
      continue;
    }
    if q.distance(pos2(rx, ry)) < 52.0 {
      ticks += u32::from(p.0[..3] == [Ink::accent().r(), Ink::accent().g(), Ink::accent().b()]);
      continue;
    }
    let cell = |p: &image::Rgba<u8>| p.0[..3].iter().any(|c| *c > 60);
    let beside = none.get_pixel(if x + 3 < w { x + 3 } else { x - 3 }, y);
    if !cell(p) && !cell(beside) {
      // (the ground's own light goes over it slowly, a level or two of dither about it: nothing in it has an edge)
      assert!((0..3).all(|k| p.0[k].abs_diff(beside.0[k]) <= 3), "{x}, {y}: {:?}, beside it {beside:?}", p.0);
      ground += 1;
    }
  }
  assert!(ground > 500_000 && (24..=40).contains(&ticks), "{ground} pixels of ground, {ticks} of the ticks");
}

/// spec: own.dressing
#[test]
fn without_its_rings_the_universe_still_says_that_it_has_the_keys() {
  let mut a = common::app_shipped(1920.0, 1080.0);
  a.focus = Focus::Universe;
  switch(&mut a, "Rings", false);
  a.moved = 7.0;
  let reticle = |a: &App| a.dynamic(&a.session.frame(), &a.session.status()).marks.reticle;
  let r = reticle(&a).expect("marked");
  assert_eq!((r.rings, r.turn), (false, 0.0), "and nothing of it moves");
  a.focus = Focus::Panel(PanelId::Readout);
  assert_eq!(reticle(&a), None);
  switch(&mut a, "Rings", true);
  a.focus = Focus::Universe;
  assert!(reticle(&a).unwrap().rings);
}

/// With Windows' animation effects off nothing of the program's own moves by itself, however long the universe plays: the dust, the rings, the
/// dial's ring and the light in its wires and the settings'. What the universe does is seen as ever.
/// spec: own.dressing
#[test]
fn with_windows_animation_effects_off_nothing_moves_by_itself() {
  let mut a = common::app_shipped(2560.0, 1440.0);
  a.focus = Focus::Universe;
  a.apply(Command::act("run.play"));
  let state = |a: &App| {
    let d = a.dynamic(&a.session.frame(), &a.session.status());
    let dial = d.dial.expect("the dial");
    (dust(a).unwrap().gone, d.marks.reticle.expect("marked").turn, dial.turn, dial.current.is_some_and(|c| !c.lights.is_empty()))
  };
  let mut played = 0.0;
  let mut play = |a: &mut App, secs: f64| {
    common::run_for(a, secs);
    assert!(a.played > played, "guard: the universe plays");
    played = a.played;
  };
  let first = state(&a);
  play(&mut a, 2.5);
  let moved = state(&a);
  assert!(moved.0 != first.0 && moved.1 > first.1 && moved.2 != first.2 && moved.3, "guard: with them on all of it moves: {moved:?} after {first:?}");
  a.apply(Command::Motion(false));
  let stands = state(&a);
  assert_eq!((stands.0, stands.1, stands.2, stands.3), (moved.0, moved.1, moved.2, false), "it stops where it is");
  let was = a.session.status().generation;
  play(&mut a, 2.5);
  assert_eq!(state(&a), stands);
  assert!(a.session.status().generation > was);
  // the wires of the settings' page tell what is on by their colour alone
  a.apply(Command::Display(ghl_ui::app::light::Display::hdr(1000.0, 200.0)));
  a.settings_at(Section::Light);
  let (mut h, _rs) = common::e2e::harness(a);
  h.run_steps(3);
  let pulse = |h: &egui_kittest::Harness<'static, common::e2e::World>| {
    let a = &h.state().app;
    a.dynamic(&a.session.frame(), &a.session.status()).pulse
  };
  assert_eq!(pulse(&h), None);
  h.state_mut().app.apply(Command::Motion(true));
  h.run_steps(1);
  assert!(pulse(&h).is_some(), "guard: a wire that carries is on the page");
}

/// By the keys: the command brings the page at its group, and the switches are there.
/// spec: own.dressing
#[test]
fn the_dressing_has_a_command_that_brings_its_switches() {
  let mut a = common::app();
  a.apply(Command::act("own.dressing"));
  let w = a.settings_window.as_ref().expect("the settings");
  assert_eq!(w.at, ghl_ui::app::settings_tree::Spot::Group(Section::Look, "Dressing"));
  let s = a.scene().settings.unwrap();
  let rows: Vec<String> = s.page.groups.iter().flat_map(|g| &g.rows).map(|(_, r)| r.setting.name.clone()).collect();
  assert_eq!(rows, FOUR);
  common::press(&mut a, ghl_ui::keys::Key::Space);
  assert!(!a.settings.dressing.dust);
}
