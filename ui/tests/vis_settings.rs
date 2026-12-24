//! Each visual's own settings (ui/spec.html, Making it one's own; `vis.settings`): what a visual
//! declares is in its section, a value given is in its drawing with the next frame, on every board, and
//! is put back alone; nothing declared does nothing, and nothing drawn with it leaves its place.

use crate::common::{self, faults, session};

use std::{
  hash::{Hash, Hasher},
  sync::Arc,
  time::Duration,
};

use common::{e2e::*, vis::*, *};
use egui::{pos2, vec2, Rect, Vec2};
use faults::*;
use ghl_ui::{
  app::{
    pages::{Field, Section, Value},
    vis_race::SesData,
    vis_results::{EpochCost, EpochWas, Measured},
    visuals::{Fetch, VisDraw},
    App, Command, Focus, PanelCmd, SettingCmd,
  },
  board::PanelId,
  compose::vis::{self, marks::Thing},
  keys::Key,
  settings::Settings,
  vis::{VisId, WordData, DRAWN},
  vis_set::{self, Decl, Kind},
};

/// The visuals that have a panel.
fn panelled() -> Vec<VisId> {
  ghl_ui::vis::ALL.iter().map(|i| i.id).filter(|&v| ghl_ui::app::visuals::fetches(v)).collect()
}

fn section(v: VisId) -> Section {
  Section::Panel(PanelId::Vis(v))
}

/// Give a visual's setting a value, as its section does; or put it back.
fn give(a: &mut App, v: VisId, d: &Decl, to: Option<i32>) {
  let row = a.page(section(v)).iter().position(|s| s.name == d.name).unwrap_or_else(|| panic!("{}: \"{}\" is in its section", v.name(), d.name));
  let value = match (to, d.kind) {
    (None, _) => Value::Shipped,
    (Some(n), Kind::Switch) => Value::Bool(n == 1),
    (Some(n), Kind::Choice(_)) => Value::Index(n as usize),
    (Some(n), Kind::Number { .. }) => Value::Num(n as f32),
  };
  a.apply(Command::Setting(SettingCmd::Set(section(v), row, value)));
}

/// The sizes a visual is drawn at to find what a setting does: each step's least, larger ones where
/// histories have their room, and maximized.
fn sizes(v: VisId) -> Vec<(Vec2, usize)> {
  let s = v.info().steps;
  let mut out = Vec::new();
  for k in 0..4 {
    out.push(s[k]);
    out.push(vec2(s[k].x * 1.1, s[k].y * 1.8));
  }
  out.push(vec2(1920.0, 1012.0));
  out.push(vec2(2560.0, 1372.0));
  out.push(vec2(368.0, 400.0));
  out.into_iter().map(|z| (z, ghl_ui::vis::shown_step(v, ghl_ui::layout::step_for(vis(v), z), z))).collect()
}

fn sized(d: &VisDraw, (size, step): (Vec2, usize)) -> VisDraw {
  let rect = Rect::from_min_size(pos2(100.0, 100.0), size);
  VisDraw { rect, step, corner: None, head: rect.max.x, ..d.clone() }
}

/// A drawing told by all of it: its marks, its words, its curves and their colours.
fn fingerprint(h: &mut H, d: &VisDraw) -> u64 {
  with_pen(h, |pen| {
    vis::draw(pen, d);
    let mut s = std::collections::hash_map::DefaultHasher::new();
    let mut put = |v: &[f32]| v.iter().for_each(|f| f.to_bits().hash(&mut s));
    for q in pen.quads().iter().chain(pen.under()) {
      put(&q.rect);
      put(&q.color);
      put(&q.extra);
      put(&q.uv);
    }
    for m in pen.maps() {
      if let Some(px) = &m.px {
        put(&[px.iter().map(|&b| b as u64).fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b)) as f32, m.w as f32, m.h as f32]);
      }
    }
    if let Some(n) = pen.net() {
      n.extra.len().hash(&mut s);
      for (c, l) in n.styles() {
        c.iter().chain([l]).for_each(|f| f.to_bits().hash(&mut s));
      }
      for e in &n.extra {
        let r = e.visual_bounding_rect();
        [r.min.x, r.min.y, r.max.x, r.max.y].iter().for_each(|f| f.to_bits().hash(&mut s));
      }
    }
    s.finish()
  })
}

/// Every visual open in turn over the squares, stepped a few times by hand so that there is a history
/// and wires whose share has just moved; the session's visuals over the session of the drawings.
fn over_the_squares() -> H {
  let mut a = squares_on_cells(&[]);
  a.cursor = Some((WORD.x + 6, WORD.y));
  // (with run lengths the strip has not come to yet)
  let s = session::drawings_session(45.0);
  let mut film = (*s.film).clone();
  film.frames.truncate(6);
  a.visuals.session_pin = Some(Arc::new(SesData { lengths: Some(Arc::new(session::drawings_lengths(18.0))), film: Arc::new(film), ..s }));
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  h
}

/// `v` open maximized with its data, and those of the generations before.
fn opened(h: &mut H, v: VisId) -> VisDraw {
  let a = &mut h.state_mut().app;
  // (the memo's are of the recursion, whose steps here are of eight generations)
  let by = if of_the_memo(v) { "8" } else { "1" };
  if of_the_memo(v) {
    hold(a, ghl::EngineKind::Host);
  }
  open(a, v);
  a.apply(Command::Panel(PanelCmd::Button(vis(v), "max")));
  wait(a, Duration::from_secs(30), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{}'s data", v.name()));
  for _ in 0..12 {
    let g = a.session.status().generation;
    a.apply(Command::value("run.step-n", by));
    // (the session, the paper's logs and the rates of this machine are of no generation)
    let of_one = |f: &Fetch| !matches!(f, Fetch::Session | Fetch::Logs | Fetch::Here | Fetch::Epochs | Fetch::Rates);
    wait(a, Duration::from_secs(10), |a, f| f.generation > g && a.visuals.got.iter().all(|(k, x)| x.generation > g || !of_one(k)))
      .unwrap_or_else(|| panic!("{}: stepped", v.name()));
  }
  drawn(a, v).expect("drawn")
}

/// Its data with what the squares on plain cells have none of: epochs of the GPU's, one after another; a
/// case of bench-xl timed here.
fn filled(h: &mut H, v: VisId) -> VisDraw {
  let a = &mut h.state_mut().app;
  match v {
    VisId::GpuCost => {
      let before = (1..4).map(|k| EpochWas { generation: 1024 * k, side: 512.0 + 96.0 * k as f64, each: 1e-5 * (1.0 + k as f64 / 4.0) }).collect();
      let d = EpochCost {
        generation: 4096,
        why: None,
        w: 1024,
        h: 768,
        k: 16,
        gens: 512,
        took: 0.012,
        kernel: "tiles".into(),
        rule: "Hutton32".into(),
        planes: 5,
        gates: Some(342),
        before,
      };
      a.visuals.got.get_mut(&Fetch::Epochs).expect("read").data = Arc::new(d);
      // (looked at once more: it has something to show)
      a.tick(a.now + 0.02);
      assert!(a.empty_of(v).is_none(), "guard: its costs are there");
    }
    VisId::XlRatio | VisId::XlRate => {
      let c = ghl_ui::results::results().xl.iter().find(|c| c.cpu.is_some() && c.gpu.is_some() && c.golly.is_some() && c.boxed.is_some()).expect("a case both ran");
      let b = c.boxed.as_ref().unwrap();
      let run = |r: &ghl_ui::results::Run| Some((1.5 * r.0, r.1));
      a.settings.measured = vec![Measured {
        date: "2026-12-23".into(),
        name: c.name.clone(),
        file: Some(c.file.clone()),
        rule: c.rule.clone(),
        kind: c.kind,
        gens: c.gens,
        boxed: (b.0, b.1),
        cpu: run(c.cpu.as_ref().unwrap()),
        gpu: run(c.gpu.as_ref().unwrap()),
        beside: false,
      }];
      for _ in 0..3 {
        a.tick(a.now + 0.02);
      }
    }
    _ => {}
  }
  drawn(a, v).expect("drawn")
}

fn shut(h: &mut H, v: VisId) {
  let a = &mut h.state_mut().app;
  a.apply(Command::Panel(PanelCmd::Button(vis(v), "close")));
  if of_the_memo(v) {
    hold(a, ghl::EngineKind::HostCells);
  }
}

fn of_the_memo(v: VisId) -> bool {
  matches!(Fetch::of(v), Some(Fetch::Step | Fetch::Table | Fetch::Node))
}

/// What a setting changes that no still drawing of the data at hand shows: how often they come, which
/// step a panel draws, the pace a dispatch is played at, rows that are fetched anew. Each has a test of
/// its own.
fn elsewhere(v: VisId, d: &Decl) -> bool {
  [&vis_set::RATE, &vis_set::RATE_SESSION, &vis_set::DETAIL, &vis_set::SPEED].iter().any(|o| **o == *d) || v == VisId::Lanes && (*d == vis_set::TINT)
}

/// spec: vis.settings
/// spec: vis.rules
/// spec: own.reset
#[test]
fn every_setting_changes_its_drawing_and_nothing_else_keeps_it_in_its_place_and_is_put_back_alone() {
  let mut h = over_the_squares();
  let mut wrong = Vec::new();
  let mut tried = 0;
  for v in panelled() {
    if h.state().app.vis_disabled(v).is_some() {
      continue;
    }
    opened(&mut h, v);
    let was = filled(&mut h, v);
    // (a visual that has nothing to show here is drawn the same whatever is set: the GPU's tiles, on the host's engines)
    if h.state().app.empty_of(v).is_some() {
      assert_eq!(v, VisId::Lanes);
      shut(&mut h, v);
      continue;
    }
    let at = sizes(v);
    let shipped: Vec<u64> = at.iter().map(|&z| fingerprint(&mut h, &sized(&was, z))).collect();
    for d in vis_set::of(v).into_iter().filter(|d| !elsewhere(v, d)) {
      let values: Vec<i32> = d.values().filter(|&n| n != d.shipped).collect();
      let mut seen: Vec<Vec<u64>> = vec![shipped.clone()];
      for n in values {
        tried += 1;
        give(&mut h.state_mut().app, v, d, Some(n));
        let now = drawn(&h.state().app, v).expect("drawn");
        assert!(Arc::ptr_eq(&now.got.as_ref().unwrap().data, &was.got.as_ref().unwrap().data), "the same data, drawn at once");
        let what = format!("{}, \"{}\" {}", v.name(), d.name, d.words(n));
        let prints: Vec<u64> = at.iter().map(|&z| fingerprint(&mut h, &sized(&now, z))).collect();
        // (rows above and below the word: more than the data have come with the next fetch)
        let of_rows = *d == vis_set::ROWS;
        if !of_rows && seen.contains(&prints) {
          wrong.push(format!("{what}: draws what another value draws"));
        }
        seen.push(prints);
        for &z in &at {
          wrong.extend(faults(&mut h, &sized(&now, z), &format!("{what} at {} × {} (step {})", z.0.x, z.0.y, z.1)));
        }
        // its section says what was changed and from what
        let page = h.state().app.page(section(v));
        let row = page.iter().find(|s| s.name == d.name).unwrap();
        assert_eq!(row.shipped.as_deref(), Some(d.words(d.shipped).as_str()), "{what}");
        assert_eq!(page.iter().filter(|s| s.shipped.is_some()).count(), 1, "{what}: and no other");
        // put back alone: the drawing as it was
        give(&mut h.state_mut().app, v, d, None);
        assert!(h.state().app.settings.vis.own.is_empty(), "{what}: nothing is kept of it");
        let back = drawn(&h.state().app, v).unwrap();
        assert_eq!(at.iter().map(|&z| fingerprint(&mut h, &sized(&back, z))).collect::<Vec<_>>(), shipped, "{what}: put back");
      }
    }
    // the first of them and the last together: one put back leaves the other
    let of = vis_set::of(v);
    let (a, b) = (of[0], of[of.len() - 1]);
    let other = |d: &Decl| d.values().find(|&n| n != d.shipped).unwrap();
    let app = &mut h.state_mut().app;
    give(app, v, a, Some(other(a)));
    give(app, v, b, Some(other(b)));
    give(app, v, a, None);
    assert_eq!((app.settings.vis.get(v, a), app.settings.vis.get(v, b)), (a.shipped, other(b)), "{}", v.name());
    give(app, v, b, None);
    shut(&mut h, v);
  }
  assert!(tried > 60, "guard: {tried}");
  assert!(wrong.is_empty(), "{} of {tried}:\n{}", wrong.len(), wrong.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

/// spec: vis.settings
#[test]
fn a_colour_that_means_something_is_no_setting_and_each_visual_has_its_section_open_or_not() {
  let a = app();
  let sections = Section::all();
  for v in panelled() {
    assert!(sections.contains(&section(v)), "{}", v.name());
    let page = a.page(section(v));
    assert!(page.len() >= 4, "{}", v.name());
    // its heads in their order, each once
    let mut heads: Vec<&str> = page.iter().map(|s| s.group).collect();
    heads.dedup();
    let order = ["What it shows", "Scales", "Labels", "Colours", "Rate", "Detail"];
    let places: Vec<usize> = heads.iter().map(|h| order.iter().position(|o| o == h).unwrap_or_else(|| panic!("{}: {h}", v.name()))).collect();
    assert!(places.windows(2).all(|w| w[0] < w[1]), "{}: {heads:?}", v.name());
    // whether its step follows its size, for every one of them; no colour of an engine or a state
    assert!(page.iter().any(|s| s.name == "Its step of detail"), "{}", v.name());
    for s in page.iter().filter(|s| s.group == "Colours") {
      let t = s.name.to_lowercase();
      assert!(!t.contains("engine") && !t.contains("state"), "{}: {}", v.name(), s.name);
    }
  }
  for ov in [ghl_ui::app::overlays::Ov::Epoch, ghl_ui::app::overlays::Ov::Cone] {
    assert!(sections.contains(&Section::Overlay(ov)) && a.page(Section::Overlay(ov)).len() >= 4, "{ov:?}");
  }
  // no section twice
  for (k, s) in sections.iter().enumerate() {
    assert!(!sections[..k].contains(s), "{}", s.name());
  }
}

/// spec: vis.settings
#[test]
fn a_change_is_drawn_with_the_next_frame_kept_on_every_board_and_taken_back_by_cancel() {
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 200.0, vec2(860.0, 480.0));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let words = |h: &mut H| written(h, VisId::Word, |pen, d| vis::draw(pen, d));
  assert!(words(&mut h).contains("newest on top"));
  give(&mut h.state_mut().app, VisId::Word, &vis_set::HISTORY, Some(0));
  // (no fetch between: the scene of the very next frame has it)
  assert!(!words(&mut h).contains("newest on top"), "drawn without it");
  h.run_steps(1);
  // another board that has it, a window of its own, and the board again
  let a = &mut h.state_mut().app;
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "close")));
  a.apply(Command::arg("vis.board", ghl_ui::keys::Arg::Digit(1)));
  tick_until_drawn(a, VisId::Word);
  assert!(!words(&mut h).contains("newest on top"), "and on the board under 1");
  // the file has it, by the visual's own name and the setting's, and nothing of what is as shipped
  let a = &h.state().app;
  let json = a.settings.to_json();
  assert!(json.contains("\"visrule.cells\"") && json.contains("\"history\": 0"), "{}", &json[..400]);
  assert_eq!(Settings::from_json(&json).vis, a.settings.vis);
  // changed again while the settings are open, and cancelled: as it was when they opened
  let a = &mut h.state_mut().app;
  a.apply(Command::Setting(SettingCmd::Section(section(VisId::Word))));
  a.settings_at(section(VisId::Word));
  give(a, VisId::Word, &vis_set::NEXT, Some(0));
  give(a, VisId::Word, &vis_set::HISTORY, None);
  assert_eq!((a.settings.vis.get(VisId::Word, &vis_set::NEXT), a.settings.vis.get(VisId::Word, &vis_set::HISTORY)), (0, 1));
  a.apply(Command::act("own.cancel"));
  assert_eq!((a.settings.vis.get(VisId::Word, &vis_set::NEXT), a.settings.vis.get(VisId::Word, &vis_set::HISTORY)), (1, 0));
}

fn tick_until_drawn(a: &mut App, v: VisId) {
  wait(a, Duration::from_secs(20), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{} on the board", v.name()));
}

/// spec: vis.settings
#[test]
fn the_rows_about_the_word_are_as_many_as_asked_and_as_fit() {
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 200.0, vec2(860.0, 480.0));
  let rows = |a: &App| drawn(a, VisId::Word).and_then(|d| Some(d.got?.data.downcast_ref::<WordData>()?.up));
  wait(&mut a, Duration::from_secs(10), |a, _| rows(a) == Some(1)).expect("one, as its step has it");
  give(&mut a, VisId::Word, &vis_set::ROWS, Some(6));
  wait(&mut a, Duration::from_secs(10), |a, _| rows(a) == Some(8)).expect("eight fetched, the universe standing");
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  // as many as fit its panel are drawn, the word in their middle, and all of them maximized
  let shown = |h: &mut H| {
    let d = drawn(&h.state().app, VisId::Word).unwrap();
    with_pen(h, |pen| {
      pen.ask_beside(16384);
      vis::draw_body(pen, &d);
      let ys: std::collections::BTreeSet<i64> = pen.answers().into_iter().filter_map(|m| if let Some(Thing::Cell(_, y)) = m.thing { Some(y) } else { None }).collect();
      (*ys.first().unwrap(), *ys.last().unwrap())
    })
  };
  let (a0, b0) = shown(&mut h);
  assert!(300 - a0 == b0 - 300 && (2..=8).contains(&(b0 - 300)), "{a0} to {b0}: more than its step's one, no more than asked");
  let d = drawn(&h.state().app, VisId::Word).unwrap();
  assert_eq!(faults(&mut h, &d, "eight rows"), Vec::<String>::new());
  let a = &mut h.state_mut().app;
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "max")));
  give(a, VisId::Word, &vis_set::ROWS, Some(1));
  wait(a, Duration::from_secs(10), |a, _| rows(a) == Some(0)).expect("none, maximized too");
  let d = drawn(&h.state().app, VisId::Word).unwrap();
  assert_eq!(faults(&mut h, &d, "no rows"), Vec::<String>::new());
}

/// spec: vis.settings
/// spec: vis.detail
#[test]
fn a_step_held_is_drawn_however_large_the_panel_and_a_small_one_draws_what_fits() {
  let mut a = squares(&[VisId::Strips]);
  place(&mut a, VisId::Strips, 700.0, 100.0, vec2(860.0, 600.0));
  let step = |a: &App| drawn(a, VisId::Strips).expect("drawn").step;
  tick_until_drawn(&mut a, VisId::Strips);
  assert_eq!(step(&a), 2);
  give(&mut a, VisId::Strips, &vis_set::DETAIL, Some(2));
  assert_eq!(step(&a), 1, "held at its second, at once");
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Strips), "max")));
  assert_eq!(step(&a), 1, "maximized too");
  let d = drawn(&a, VisId::Strips).unwrap();
  assert!(d.rect.width() > 1500.0, "{:?}", d.rect);
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Strips), "max")));
  // in a panel too small for it, the step that fits
  place(&mut a, VisId::Strips, 700.0, 100.0, vec2(300.0, 120.0));
  assert_eq!(step(&a), 0);
  // in the middle of the window, the universe beside it in a column of its own
  place(&mut a, VisId::Strips, 700.0, 100.0, vec2(860.0, 600.0));
  a.focus = Focus::Panel(vis(VisId::Strips));
  a.apply(Command::act("vis.middle"));
  let d = drawn(&a, VisId::Strips).unwrap();
  assert_eq!(d.step, 1);
  let c = d.corner.expect("the universe's corner");
  assert!(c.cells.max.x <= d.rect.min.x, "beside the visual: {:?} {:?}", c.cells, d.rect);
  a.apply(Command::act("vis.middle"));
  give(&mut a, VisId::Strips, &vis_set::DETAIL, None);
  assert_eq!(step(&a), 2, "and let go it follows its size");
}

/// spec: vis.settings
/// spec: vis.cost
#[test]
fn the_data_come_as_often_as_the_setting_says_and_the_foot_says_so() {
  let mut a = squares(&[VisId::Word, VisId::Gate]);
  place(&mut a, VisId::Word, 40.0, 100.0, vec2(860.0, 480.0));
  tick_until_drawn(&mut a, VisId::Word);
  a.apply(Command::act("run.play"));
  let count = |a: &mut App, f: Fetch, secs: f64| {
    let (t0, base) = (std::time::Instant::now(), a.now);
    let (mut n, mut last) = (0, None);
    while t0.elapsed().as_secs_f64() < secs {
      a.tick(base + t0.elapsed().as_secs_f64());
      let g = a.visuals.got.get(&f).map(|g| Arc::as_ptr(&g.data) as *const u8 as usize);
      if last.replace(g) != Some(g) {
        n += 1;
      }
      std::thread::sleep(Duration::from_millis(1));
    }
    n as f64 / secs
  };
  give(&mut a, VisId::Word, &vis_set::RATE, Some(3));
  run_for(&mut a, 0.6);
  let hz = count(&mut a, Fetch::Word, 3.0);
  assert!((1.0..=3.0).contains(&hz), "twice a second: {hz}");
  let foot = vis::cost_words(drawn(&a, VisId::Word).unwrap().got.as_ref().unwrap(), 1);
  assert!(foot.starts_with("2 Hz · "), "{foot} for {hz}, {:?}", a.visuals.got[&Fetch::Word].rhythm);
  // (the other visual's data are as they were)
  assert!(count(&mut a, Fetch::View, 1.0) > 8.0);
  // a second visual of the same data that asks for more has them as often, and so has the first
  open(&mut a, VisId::Paths);
  run_for(&mut a, 0.3);
  let hz = count(&mut a, Fetch::Word, 1.0);
  assert!(hz > 20.0, "as often as the one that asks most: {hz}");
  // the session's own
  open(&mut a, VisId::Holder);
  give(&mut a, VisId::Holder, &vis_set::RATE_SESSION, Some(2));
  run_for(&mut a, 0.6);
  let hz = count(&mut a, Fetch::Session, 3.0);
  assert!((1.0..=3.0).contains(&hz), "twice a second: {hz}");
}

/// spec: vis.settings
/// spec: own.reset
#[test]
fn by_the_keys_a_visuals_section_opens_a_value_steps_and_delete_puts_it_back() {
  // (on plain cells: which engine ran the squares else, and so what Strips has to draw, is a race's to say)
  let mut a = squares_on_cells(&[VisId::Strips]);
  place(&mut a, VisId::Strips, 60.0, 100.0, vec2(860.0, 600.0));
  tick_until_drawn(&mut a, VisId::Strips);
  a.focus = Focus::Panel(vis(VisId::Strips));
  keys(&mut a, "ps");
  let w = a.settings_window.as_ref().expect("the settings, open");
  assert_eq!((w.section, w.focused), (section(VisId::Strips), 0));
  // down to the axis along, and Right: linear
  let at = a.page(section(VisId::Strips)).iter().position(|s| s.name == "Generations run").unwrap();
  for _ in 0..at {
    press(&mut a, Key::Down);
  }
  assert_eq!(a.settings_window.as_ref().unwrap().focused, at);
  press(&mut a, Key::Right);
  assert_eq!(a.settings.vis.get(VisId::Strips, &vis_set::X_RUN), 1);
  // its first switch, by Space; and the window as it is then
  for _ in 0..at {
    press(&mut a, Key::Up);
  }
  press(&mut a, Key::Down);
  press(&mut a, Key::Space);
  assert_eq!(a.settings.vis.get(VisId::Strips, &vis_set::S_CHANGED), 0);
  pin_fetches(&mut a);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  snapshot(&mut h, &rs, "vis_settings_window");
  // by the pointer, the way back beside it
  let back = control(&h, "Put back: Strips changed");
  assert!(back.is_positive());
  let a = &mut h.state_mut().app;
  press(a, Key::Delete);
  assert_eq!(a.settings.vis.get(VisId::Strips, &vis_set::S_CHANGED), 1, "Delete: as shipped");
  assert_eq!(a.settings.vis.get(VisId::Strips, &vis_set::X_RUN), 1, "and it alone");
  // one as shipped already: nothing
  press(a, Key::Delete);
  assert_eq!(a.settings.vis.get(VisId::Strips, &vis_set::X_RUN), 1);
  let page = a.page(section(VisId::Strips));
  assert!(matches!(&page[at].field, Field::Choice { index: 1, options } if options.len() == 2));
  press_mods(a, Key::Enter, ghl_ui::keys::Mods { ctrl: true, ..ghl_ui::keys::Mods::NONE });
}

/// spec: vis.settings
#[test]
fn charts_on_linear_axes_and_with_a_line_put_away_as_a_picture() {
  let mut a = squares_on_cells(&[VisId::Strips, VisId::Tiles, VisId::Word]);
  a.cursor = Some((WORD.x + 6, WORD.y));
  place(&mut a, VisId::Strips, 40.0, 90.0, vec2(860.0, 520.0));
  place(&mut a, VisId::Tiles, 930.0, 90.0, vec2(760.0, 520.0));
  place(&mut a, VisId::Word, 40.0, 640.0, vec2(860.0, 420.0));
  for v in [VisId::Strips, VisId::Tiles, VisId::Word] {
    tick_until_drawn(&mut a, v);
  }
  give(&mut a, VisId::Strips, &vis_set::X_RUN, Some(1));
  give(&mut a, VisId::Strips, &vis_set::Y_STRIPS, Some(1));
  give(&mut a, VisId::Strips, &vis_set::S_TILES, Some(0));
  give(&mut a, VisId::Tiles, &vis_set::FIBRES, Some(0));
  give(&mut a, VisId::Tiles, &vis_set::X_LIVE, Some(1));
  give(&mut a, VisId::Word, &vis_set::LEGEND, Some(1));
  give(&mut a, VisId::Word, &vis_set::NEXT, Some(0));
  for _ in 0..4 {
    a.session.settle();
    a.tick(a.now + 0.02);
  }
  pin_squares_run(&mut a);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  snapshot(&mut h, &rs, "vis_settings_drawn");
  let _ = DRAWN;
}
