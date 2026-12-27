//! A gallery of the panels: each at many sizes, on several rules and patterns, rendered through
//! the program's own drawing to pictures for a person to look at, with an audit of where each
//! visual's marks fall in its body. Nothing here asserts: it is run on demand.
//!
//!     GALLERY_OUT=dir [GALLERY_CASES=life,codd] [GALLERY_PANELS=Word,Frames] [GALLERY_SIZES=steps|all] [GALLERY_HISTORY=80] [GALLERY_PLAY=4]
//!     cargo test --offline --test alone -- gallery:: --ignored --nocapture
//!
//! A picture a panel and size, `CASE_PANEL_WxH.png`, cropped to the panel; and `audit.tsv`: for a
//! visual, its body, the box of its marks, how much of the body's width and height they span, and
//! how many lie outside the panel.

use crate::common;

use std::{path::PathBuf, time::Duration};

use common::{e2e::*, *};
use egui::{vec2, Vec2};
use ghl_ui::{
  app::{App, AppConfig, Command},
  board::{PanelId, Place, Shown, Side},
  compose::vis::{Light, Pen},
};

struct Case {
  name: &'static str,
  path: PathBuf,
  generation: u64,
}

fn cases() -> Vec<Case> {
  let g = |name, rel: &str, generation| Case { name, path: golly(rel), generation };
  vec![
    Case { name: "squares", path: hutton32("misc/squares.rle"), generation: 20480 },
    Case { name: "counter", path: ghl_ui::patterns::counter(), generation: 600 },
    g("boustrophedon", "Self-Rep/JvN/Boustrophedon-replicator.rle", 300),
    g("codd", "Self-Rep/Codd/gates-demo.rle", 200),
    g("devore", "Self-Rep/Devore/Devore-rep.rle", 200),
    g("loops", "Loops/Langtons-Loops.rle", 200),
    g("evoloop", "Loops/Evoloop-finite.rle", 200),
    g("wireworld", "WireWorld/primes.mc", 200),
    g("life", "Life/Guns/2c5-spaceship-gun-p416.rle", 200),
    g("generations", "Generations/banner.rle", 60),
    g("turmite", "Turmites/AlienCounter.rle", 400),
  ]
}

/// The sizes a panel is drawn at: each step's least, between each two, and narrow, flat and large.
fn sizes(id: PanelId, all: bool) -> Vec<Vec2> {
  let s = id.steps();
  let last = *s.last().expect("a step");
  let mut v: Vec<Vec2> = s.to_vec();
  if all {
    for k in 1..s.len() {
      v.push(((s[k - 1] + s[k]) / 2.0).round());
    }
    v.push(vec2(s[0].x, last.y));
    v.push(vec2(last.x, s[0].y + 40.0));
    v.push((last * 1.3).round().min(vec2(1920.0, 1012.0)));
    if matches!(id, PanelId::Vis(_)) {
      v.push(vec2(1920.0, 1012.0));
    }
    v.push(vec2(1100.0, 1000.0));
  }
  v.dedup();
  v
}

fn env_list(k: &str) -> Option<Vec<String>> {
  std::env::var(k).ok().filter(|v| !v.is_empty()).map(|v| v.split(',').map(|s| s.trim().to_lowercase()).collect())
}

fn panel_name(id: PanelId) -> String {
  match id {
    PanelId::Vis(v) => format!("{v:?}"),
    other => format!("{other:?}"),
  }
}

/// Every panel open alone at `size`, its top left at 40, 40 under the strip.
fn place_alone(app: &mut App, id: PanelId, size: Vec2) {
  for p in app.settings.board.panels.iter_mut() {
    p.shown = Shown::Closed;
  }
  app.settings.board.panel_mut(id).shown = Shown::Open;
  app.settings.board.panel_mut(id).place = Place { ax: Side::Start, ay: Side::Start, dx: 40.0, dy: 40.0, w: size.x, h: size.y };
  app.relayout();
}

/// Whether a visual's data are of the generation shown (an instrument's are its scene's).
fn ready(app: &App, id: PanelId) -> bool {
  if id == PanelId::Probe {
    return app.probe.tile.is_some();
  }
  let PanelId::Vis(v) = id else { return true };
  let g = app.session.status().generation;
  let up = app.visuals.params.lock().unwrap().up;
  if ghl_ui::app::visuals::Fetch::of(v) == Some(ghl_ui::app::visuals::Fetch::Word)
    && !app.visual_draws().into_iter().find(|d| d.id == v).is_some_and(|d| d.got.as_ref().is_some_and(|got| got.data.downcast_ref::<ghl_ui::vis::WordData>().is_some_and(|w| w.up == up)))
  {
    return false;
  }
  app.visual_draws().into_iter().find(|d| d.id == v).is_some_and(|d| d.got.as_ref().is_some_and(|got| got.generation == g) && (ghl_ui::app::visuals::Fetch::also(v).is_none() || d.also.is_some()))
}

#[test]
#[ignore = "a gallery for a person to look at: run on demand"]
fn gallery() {
  let out = PathBuf::from(std::env::var("GALLERY_OUT").unwrap_or_else(|_| concat!(env!("CARGO_TARGET_TMPDIR"), "/gallery").into()));
  std::fs::create_dir_all(&out).expect("the gallery's folder");
  let want_cases = env_list("GALLERY_CASES");
  let want_panels = env_list("GALLERY_PANELS");
  let all = std::env::var("GALLERY_SIZES").map_or(true, |v| v != "steps");
  let window = vec2(2560.0, 1440.0);
  let mut audit = String::from("case\tpanel\tsize\tstep\tbody\tmarks\tspan_w\tspan_h\toutside\n");
  let panels: Vec<PanelId> = PanelId::all()
    .filter(|id| match id {
      PanelId::Vis(v) => ghl_ui::app::visuals::fetches(*v),
      _ => true,
    })
    .filter(|id| want_panels.as_ref().is_none_or(|w| w.contains(&panel_name(*id).to_lowercase())))
    .collect();
  for case in cases() {
    if want_cases.as_ref().is_some_and(|w| !w.iter().any(|c| c == case.name)) {
      continue;
    }
    let mut a = App::new(AppConfig { open: Some(case.path.clone()), size: window, engines: ghl::Config::cpu(), settings: apart(window), ..Default::default() });
    if let Some(ghl_ui::app::Message::Refusal(r)) = &a.message {
      eprintln!("{}: refused: {r:?}", case.name);
      continue;
    }
    // (GALLERY_GEN: another generation to start from)
    let generation = std::env::var("GALLERY_GEN").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(case.generation);
    a.apply(Command::value("run.step-n", &generation.to_string()));
    if wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == generation).is_none() {
      eprintln!("{}: did not reach generation {}", case.name, generation);
    }
    // the word the visuals follow with no cursor: the cursor is put on it, for the probe too
    place_alone(&mut a, PanelId::Vis(ghl_ui::vis::VisId::Word), ghl_ui::vis::VisId::Word.info().steps[1]);
    let (mut h, rs) = harness(a);
    for _ in 0..3000 {
      if h.state().app.library_ready() && ready(&h.state().app, PanelId::Vis(ghl_ui::vis::VisId::Word)) {
        break;
      }
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(10));
    }
    let word = h.state().app.visual_draws().into_iter().find_map(|d| d.got).and_then(|g| g.data.downcast_ref::<ghl_ui::vis::WordData>().map(|d| (d.x0 + 16, d.y)));
    // a history of the word: generations fetched one by one, as a run steps under it
    let history = std::env::var("GALLERY_HISTORY").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(80);
    for _ in 0..history {
      h.state_mut().app.cursor = word;
      h.state_mut().app.apply(Command::value("run.step-n", "1"));
      for _ in 0..300 {
        h.run_steps(1);
        let app = &h.state().app;
        if app.long.is_none() && ready(app, PanelId::Vis(ghl_ui::vis::VisId::Word)) {
          break;
        }
        std::thread::sleep(Duration::from_millis(2));
      }
    }
    eprintln!("{}: rule {}, the word at {word:?}", case.name, h.state().app.doc.rule.name());
    // overlays turned on (GALLERY_OVERLAYS: their actions, as overlay.tiles), and the console's legend said
    if let Some(ovs) = env_list("GALLERY_OVERLAYS") {
      for o in &ovs {
        h.state_mut().app.apply(Command::act(o));
      }
      for _ in 0..50 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(10));
      }
      let app = &h.state().app;
      let frame = app.session.frame();
      for o in &app.overlays.list {
        eprintln!("legend: {}: {:?}; cost {:?}", ghl_ui::app::overlays::ov_name(app, o.ov), app.legend(o.ov, &frame), app.overlays.cost(o.ov));
      }
      for l in h.state().app.console_scene().lamps.iter().filter(|l| l.on) {
        eprintln!("lit: {} ({:?})", l.name, l.action);
      }
    }
    // a run of a few seconds, for the instruments' charts (GALLERY_PLAY seconds), then paused
    let play = std::env::var("GALLERY_PLAY").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    if play > 0.0 {
      h.state_mut().app.apply(Command::act("run.play"));
      let t0 = std::time::Instant::now();
      while t0.elapsed().as_secs_f64() < play {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(4));
      }
      h.state_mut().app.apply(Command::act("run.play"));
      h.run_steps(2);
    }
    for &id in &panels {
      let mut tiles: Vec<image::RgbaImage> = Vec::new();
      for size in sizes(id, all) {
        {
          let app = &mut h.state_mut().app;
          place_alone(app, id, size);
          app.cursor = word;
        }
        for _ in 0..500 {
          h.run_steps(1);
          if ready(&h.state().app, id) {
            break;
          }
          std::thread::sleep(Duration::from_millis(10));
        }
        h.run_steps(3);
        prepare(&mut h, &rs);
        let image = h.render().expect("the window rendered");
        let w = h.state();
        let Some(p) = w.app.layout.panel(id).copied() else { continue };
        let ppp = w.app.scale;
        let r = p.rect.expand(6.0);
        let (x0, y0) = ((r.min.x * ppp).max(0.0) as u32, (r.min.y * ppp).max(0.0) as u32);
        let (cw, ch) = (((r.width() * ppp) as u32).min(image.width() - x0), ((r.height() * ppp) as u32).min(image.height() - y0));
        let crop = image::imageops::crop_imm(&image, x0, y0, cw, ch).to_image();
        let name = format!("{}_{}_{}x{}.png", case.name, panel_name(id), size.x, size.y);
        crop.save(out.join(&name)).expect("the picture saved");
        tiles.push(crop);
        // the audit: a visual's marks against its body
        if let PanelId::Vis(v) = id {
          if let Some(d) = w.app.visual_draws().into_iter().find(|d| d.id == v) {
            let palette = w.app.settings.palettes.of(&w.app.doc.rule);
            let pics = w.app.visuals.pics.as_ref().map(|p| p.1.clone());
            let mut pen = Pen::new(&w.faces, ppp, [1024.0, 1024.0], pics.as_deref(), Light { lit: 1.0, peak: 1.0, fall: 0.1 }, 0.0, &palette);
            ghl_ui::compose::vis::draw(&mut pen, &d);
            let body = ghl_ui::compose::vis::body(d.rect, d.step);
            let foot_from = pen.parts.iter().find(|q| q.0 == ghl_ui::compose::vis::Part::Panel).map_or(pen.quads().len(), |q| q.1);
            let mut marks = egui::Rect::NOTHING;
            let mut outside = 0;
            for (k, q) in pen.quads().iter().enumerate() {
              let mr = egui::Rect::from_min_size(egui::pos2(q.rect[0], q.rect[1]) / ppp, vec2(q.rect[2], q.rect[3]) / ppp);
              if !d.rect.expand(1.0).contains_rect(mr) {
                outside += 1;
              }
              // (the foot is the panel's, after the body)
              if (k < foot_from || pen.parts.is_empty()) && mr.max.y <= body.max.y + 1.0 {
                marks = marks.union(mr);
              }
            }
            if let Some(nr) = pen.net() {
              if let Some(gp) = nr.geo.p {
                marks = marks.union(egui::Rect::from_min_size(egui::pos2(nr.at.0, nr.at.1), vec2(gp.w, gp.h)));
              }
            }
            let (sw, sh) = (marks.width() / body.width(), marks.height() / body.height());
            audit.push_str(&format!(
              "{}\t{}\t{}x{}\t{}\t{:.0},{:.0} {:.0}x{:.0}\t{:.0},{:.0} {:.0}x{:.0}\t{:.2}\t{:.2}\t{}\n",
              case.name,
              panel_name(id),
              size.x,
              size.y,
              d.step + 1,
              body.min.x,
              body.min.y,
              body.width(),
              body.height(),
              marks.min.x,
              marks.min.y,
              marks.width(),
              marks.height(),
              sw,
              sh,
              outside
            ));
          }
        }
      }
      sheet(&tiles).save(out.join(format!("sheet_{}_{}.png", case.name, panel_name(id)))).expect("the sheet saved");
    }
    std::fs::write(out.join("audit.tsv"), &audit).expect("the audit written");
  }
  std::fs::write(out.join("audit.tsv"), &audit).expect("the audit written");
  eprintln!("gallery in {}", out.display());
}

/// Pictures side by side in rows no wider than 2,600 pixels, twelve apart, on black.
fn sheet(tiles: &[image::RgbaImage]) -> image::RgbaImage {
  let (max_w, gap) = (2600u32, 12u32);
  let mut places = Vec::new();
  let (mut x, mut y, mut row_h, mut w) = (0u32, 0u32, 0u32, 0u32);
  for t in tiles {
    if x > 0 && x + t.width() > max_w {
      x = 0;
      y += row_h + gap;
      row_h = 0;
    }
    places.push((x, y));
    x += t.width() + gap;
    w = w.max(x);
    row_h = row_h.max(t.height());
  }
  let mut img = image::RgbaImage::from_pixel(w.max(1), (y + row_h).max(1), image::Rgba([0, 0, 0, 255]));
  for (t, &(x, y)) in tiles.iter().zip(&places) {
    image::imageops::overlay(&mut img, t, x as i64, y as i64);
  }
  img
}

/// The chrome's surfaces that are no panels, each in a window of the drawing's size: the menus, the palette in each of its states, the message
/// row in each of its kinds, the keys panel, the letters that name controls, the shelf of closed panels, the legend, the question before every
/// setting is put back; and panels in windows of their own.
///
///     GALLERY_OUT=dir cargo test --offline --test alone -- gallery::the_chromes --ignored
#[test]
#[ignore = "pictures to look at: GALLERY_OUT"]
fn the_chromes_own_surfaces() {
  let Some(out) = std::env::var_os("GALLERY_OUT").map(PathBuf::from) else { return };
  std::fs::create_dir_all(&out).expect("the pictures' folder");
  let app = || {
    let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size: vec2(1920.0, 1080.0), engines: ghl::Config::cpu(), ..Default::default() });
    a.apply(Command::value("run.step-n", "3392"));
    wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 3392).expect("stepped");
    a
  };
  let shown = |name: &str, h: &mut egui_kittest::Harness<'static, World>, rs: &egui_wgpu::RenderState| {
    for _ in 0..400 {
      if h.state().app.library_ready() {
        break;
      }
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(10));
    }
    h.run_steps(4);
    prepare(h, rs);
    h.render().expect("the window rendered").save(out.join(format!("{name}.png"))).expect("a picture");
  };
  let one = |name: &str, make: &dyn Fn(&mut egui_kittest::Harness<'static, World>)| {
    let (mut h, rs) = harness(app());
    h.run_steps(3);
    make(&mut h);
    shown(name, &mut h, &rs);
  };
  one("rest", &|_| {});
  one("menu_view", &|h| click_button(h, "View"));
  one("menu_run", &|h| click_button(h, "Run"));
  let palette = |h: &mut egui_kittest::Harness<'static, World>, t: &str| {
    apply(h, Command::act("keys.palette"));
    apply(h, Command::Text(t.into()));
  };
  one("palette", &|h| palette(h, ""));
  one("palette_found", &|h| palette(h, "vis"));
  one("palette_none", &|h| palette(h, "nothing like it"));
  one("palette_value", &|h| {
    apply(h, Command::act("run.step-n"));
    apply(h, Command::Text("3 ticks".into()));
  });
  one("palette_files", &|h| {
    apply(h, Command::act("file.open"));
    apply(h, Command::Text("squa".into()));
  });
  one("message", &|h| apply(h, Command::act("probe.copy")));
  one("refusal", &|h| apply(h, Command::value("file.rule", "Nonesuch")));
  one("keys", &|h| apply(h, Command::Mods(ghl_ui::keys::Mods::ALT)));
  one("keys_shift", &|h| apply(h, Command::Mods(ghl_ui::keys::Mods { shift: true, ..ghl_ui::keys::Mods::ALT })));
  one("keys_group", &|h| apply(h, Command::Key(ghl_ui::keys::Press::ch('o'))));
  one("hints", &|h| apply(h, Command::act("keys.hints")));
  one("shelf", &|h| {
    for id in [PanelId::Readout, PanelId::Dial, PanelId::Probe] {
      apply(h, Command::Panel(ghl_ui::app::PanelCmd::Button(id, "close")));
    }
  });
  one("legend", &|h| {
    for a in ["overlay.tiles", "overlay.bbox", "overlay.legend"] {
      apply(h, Command::act(a));
    }
  });
  // the console at the window's right edge, at its left, and in a small window's middle: the legend is where there is room for it
  for (name, x, y) in [("legend_right", 1550.0, 250.0), ("legend_left", 20.0, 250.0), ("legend_middle", 800.0, 300.0)] {
    one(name, &|h| {
      let app = &mut h.state_mut().app;
      let size = app.size;
      let p = app.settings.board.panel_mut(PanelId::Console);
      p.place = Place::of(egui::Rect::from_min_size(egui::pos2(x, y), vec2(p.place.w, p.place.h)), size);
      for a in ["overlay.tiles", "overlay.nodes", "overlay.outcomes", "overlay.legend"] {
        apply(h, Command::act(a));
      }
      apply(h, Command::Panel(ghl_ui::app::PanelCmd::Focus(PanelId::Console)));
    });
  }
  one("keys_help", &|h| apply(h, Command::act("keys.help")));
  one("palette_clean", &|h| {
    apply(h, Command::act("full.clean"));
    apply(h, Command::act("file.open"));
    apply(h, Command::Text("squa".into()));
  });
  one("settings_ask", &|h| {
    let app = &mut h.state_mut().app;
    app.settings.theme.halo = !app.settings.theme.halo;
    apply(h, Command::act("own.window"));
    h.run_steps(3);
    apply(h, Command::Setting(ghl_ui::app::SettingCmd::AskAll));
  });
  one("rules", &|h| {
    apply(h, Command::act("rules.open"));
    for _ in 0..300 {
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(10));
    }
  });
  for (id, size) in [(PanelId::Drawer, vec2(420.0, 520.0)), (PanelId::Vis(ghl_ui::vis::VisId::Word), vec2(560.0, 420.0)), (PanelId::Engines, vec2(460.0, 560.0))] {
    let mut a = app();
    a.apply(Command::Panel(ghl_ui::app::PanelCmd::Open(id)));
    a.apply(Command::Panel(ghl_ui::app::PanelCmd::Button(id, "undock")));
    let (mut h, rs) = harness_window(a, id, size);
    for _ in 0..100 {
      h.run_steps(1);
      std::thread::sleep(Duration::from_millis(10));
    }
    shown(&format!("undocked_{}", panel_name(id)), &mut h, &rs);
  }
}

/// What the instruments read in a minute of squares.rle, at 8,192 generations a second, at full speed, and at 16,384, as rows, charts and records: `ui/data/instruments.json`, from which
/// `ui/tools/mock_instruments.py` draws them at their larger sizes. It plays for some seventy seconds.
///
///     UPDATE_DATA=1 cargo test --offline --test alone -- gallery::what_the_instruments_read_in_a_minute --ignored
#[test]
#[ignore = "seventy seconds, for the drawing: UPDATE_DATA=1"]
fn what_the_instruments_read_in_a_minute() {
  use ghl_ui::app::{probe::Presented, readings::Whose};
  use serde_json::json;
  if std::env::var_os("UPDATE_DATA").is_none() {
    return;
  }
  let window = vec2(2560.0, 1440.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size: window, engines: ghl::Config::cpu(), ..Default::default() });
  for p in a.settings.board.panels.iter_mut() {
    p.shown = Shown::Closed;
  }
  let mut y = 40.0;
  for id in [PanelId::Readout, PanelId::Engines, PanelId::Probe, PanelId::Frames, PanelId::Log] {
    let p = a.settings.board.panel_mut(id);
    p.shown = Shown::Open;
    p.place = Place { ax: Side::Start, ay: Side::Start, dx: 40.0 + y, dy: 40.0, w: 800.0, h: 700.0 };
    y += 200.0;
  }
  a.relayout();
  a.cursor = Some((545, 300));
  let paces = [(0.0, ghl_ui::app::Asked::PerSecond(13)), (24.0, ghl_ui::app::Asked::Max), (42.0, ghl_ui::app::Asked::PerSecond(14))];
  a.apply(Command::act("run.play"));
  let start = std::time::Instant::now();
  let mut pace = 0;
  let t0 = a.now;
  let (mut last, mut seen) = (0.0, 0);
  let mut frames = serde_json::Value::Null;
  while start.elapsed() < Duration::from_secs(66) {
    let t = start.elapsed().as_secs_f64();
    if paces.get(pace).is_some_and(|p| t >= p.0) {
      a.apply(Command::Ask(paces[pace].1));
      pace += 1;
    }
    a.tick(t0 + t);
    let (f, _) = a.frame();
    if f.seq != seen {
      a.apply(Command::Presented(Presented { at: t0 + t, late_ms: ((t - last) * 1e3) as f32, work_ms: 0.4, held_ms: 0.0, display_ms: 1.0, generation: f.generation, cause: None }));
      (last, seen) = (t, f.seq);
    }
    // (the frames while plain cells keep a steady pace)
    if t > 21.0 && frames.is_null() {
      a.probe.stats = None;
      let (d, st) = (a.dynamic(&f, &a.session.status()), a.frame_stats());
      let get = |s| d.get(s).unwrap_or_default().to_string();
      let bars: Vec<_> = a.frame_bars(600).iter().map(|b| (b.0 * 100.0).round() / 100.0).collect();
      use ghl_ui::app::scene::Slot;
      frames = json!({"p99": get(Slot::FrameStat(6)), "worst": get(Slot::FrameStat(7)), "median": get(Slot::FrameStat(1)), "late": get(Slot::FrameStat(4)), "causes": get(Slot::FrameStat(5)),
        "interval": a.scene().frame_ms, "bars": bars, "shown": st.shown_rate.round()});
    }
    std::thread::sleep(Duration::from_micros(1500));
  }
  let rows = |a: &App, w: Whose| a.readings(w).into_iter().map(|r| json!({"group": r.group, "name": r.name, "value": r.value, "rank": r.rank})).collect::<Vec<_>>();
  let of = |a: &App| {
    let (slots, swatch) = a.probe_slots();
    json!({"rows": rows(a, Whose::Cursor), "large": slots.into_iter().map(|s| s.1).collect::<Vec<_>>(), "swatch": swatch, "holder": a.session.status().holder.name()})
  };
  let samples: Vec<_> = a.probe.minute.iter().map(|s| json!([s.rate.round(), s.shown.round(), s.population as u64, s.holder.name()])).collect();
  let scene = a.scene();
  let words = &scene.readout;
  let st = a.session.status();
  let d = a.dynamic(&a.session.frame(), &st);
  let get = |s| d.get(s).unwrap_or_default().to_string();
  use ghl_ui::app::scene::Slot;
  let mut all = json!({
    "engines": rows(&a, Whose::Engines), "run": rows(&a, Whose::Run), "samples": samples,
    "readout": {"generation": get(Slot::Generation), "ticks": get(Slot::Ticks), "state": words.state, "extras": words.extras, "work": get(Slot::Background)},
    "frames": frames,
    "log": scene.log.iter().rev().take(40).rev().map(|r| json!({"kind": ghl_ui::app::probe::kind_name(r.kind), "when": r.when, "words": r.words, "took": r.took})).collect::<Vec<_>>(),
    "log_kinds": scene.log_kinds,
  });
  // the cell, its tile and its node, read while each engine that can has the state
  a.apply(Command::act("run.play"));
  for (key, engine) in [("cells", ghl::EngineKind::HostCells), ("recursion", ghl::EngineKind::Host)] {
    a.apply(Command::value("probe.engine", engine.name()));
    a.apply(Command::value("run.step-n", "128"));
    wait(&mut a, Duration::from_secs(60), |a, _| a.session.status().pending_steps == 0 && a.session.status().holder == engine).expect("held on it");
    run_for(&mut a, 1.0);
    all["cursor"][key] = of(&a);
  }
  let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/instruments.json");
  std::fs::write(path, serde_json::to_string_pretty(&all).expect("text") + "\n").expect("written");
}
