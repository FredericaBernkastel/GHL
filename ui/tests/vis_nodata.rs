//! A visual with nothing to show (ui/spec.html, vis.nodata): what it says, that the control under its words
//! fills it, that its unlit instrument leaves the words alone at every size, and its pictures.

use std::time::Duration;

use crate::common::{self, e2e::*, vis::*, *};
use egui::{pos2, vec2, Rect, Vec2};
use egui_kittest::kittest::Queryable;
use ghl::EngineKind;
use ghl_ui::{
  app::{App, AppConfig, Command, PanelCmd},
  board::PanelId,
  compose::vis as draw,
  nodata::{Fill, Kind, NoData, Part},
  vis::{VisId, DRAWN},
};

const SECS: fn(u64) -> Duration = Duration::from_secs;

fn why(a: &App, v: VisId) -> Option<NoData> {
  a.empty_of(v).map(|e| e.why)
}

/// The turmite of the drawing, some generations on, with `open`ed visuals over it.
fn turmite(size: Vec2, opened: &[VisId]) -> App {
  let mut a = App::new(AppConfig { open: Some(golly("Turmites/Highway2074575.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, EngineKind::HostCells);
  a.apply(Command::value("run.step-n", "64"));
  wait(&mut a, SECS(30), |a, f| a.long.is_none() && f.generation == 64).expect("stepped");
  assert!(a.doc.rule.network().is_none(), "guard: a rule without a gate network");
  for &v in opened {
    open(&mut a, v);
  }
  a
}

/// Until `v` says `d`, or (`None`) has something to show.
fn says(a: &mut App, v: VisId, d: Option<&NoData>) {
  if wait(a, SECS(20), |a, _| why(a, v).as_ref().map(NoData::head) == d.map(NoData::head)).is_none() {
    panic!("{}: said {:?}, and not {:?}", v.name(), why(a, v), d);
  }
}

/// spec: vis.nodata
#[test]
fn under_a_rule_without_a_network_each_visual_of_one_says_what_it_lacks_and_offers_what_would_fill_it() {
  use VisId::*;
  let mut a = turmite(vec2(1920.0, 1080.0), &[Network, GateRows, Gate, WireShare, Transitions, Strips, Tiles]);
  let rule = a.doc.rule.clone();
  let want = [
    (Network, NoData::no_network(&rule)),
    (GateRows, NoData::no_network(&rule)),
    (Gate, NoData::no_network(&rule)),
    (WireShare, NoData::no_network(&rule)),
    (Transitions, NoData::no_transitions(&rule)),
    (Strips, NoData::stepped_by_events(&rule, Part::Strips)),
    (Tiles, NoData::stepped_by_events(&rule, Part::Tiles)),
  ];
  for (v, d) in &want {
    says(&mut a, *v, Some(d));
    assert_eq!(why(&a, *v).as_ref(), Some(d), "{}", v.name());
    assert_eq!(d.kind(), Kind::Rule);
    assert!(d.why().expect("a sentence").text().starts_with(rule.name()), "the rule named: {}", d.line());
  }
  // the events have what the strips lack: the control opens them, and is gone while they are open
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(has(&h, &NoData::no_network(&rule).said()), "read out whole, of what kind it is first");
  assert_eq!(h.query_all_by_label("Show Events").count(), 2, "Strips' and Tiles'");
  h.query_all_by_label("Show Events").next().expect("a control").click();
  h.run_steps(3);
  let a = &mut h.state_mut().app;
  assert!(a.vis_on(Events), "opened by the control");
  says(a, Events, None);
  assert_eq!(why(a, Strips).and_then(|d| d.fill()), None, "nothing to press once they are there");
  // and another pattern has what the others lack: the library
  h.run_steps(2);
  h.query_all_by_label("Open another pattern").next().expect("a control").click();
  h.run_steps(3);
  assert!(h.state().app.library.typing, "the library's patterns, by name");
}

/// spec: vis.nodata
#[test]
fn a_rule_with_a_network_has_strips_where_its_events_would_be() {
  let mut a = squares_on_cells(&[VisId::Events]);
  let rule = a.doc.rule.clone();
  says(&mut a, VisId::Events, Some(&NoData::stepped_in_strips(&rule)));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  click(&mut h, "Show Strips");
  let a = &mut h.state_mut().app;
  assert!(a.vis_on(VisId::Strips));
  says(a, VisId::Strips, None);
}

/// spec: vis.nodata
#[test]
fn a_visual_of_another_engines_state_takes_the_run_to_it() {
  let mut a = squares(&[VisId::Tiles, VisId::MemoTable]);
  hold(&mut a, EngineKind::Host);
  a.apply(Command::act("run.step"));
  wait(&mut a, SECS(20), |_, f| f.generation == 2049).expect("a step of the recursion");
  says(&mut a, VisId::Tiles, Some(&NoData::held_by(EngineKind::Host, Part::Tiles)));
  says(&mut a, VisId::MemoTable, None);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  click(&mut h, "Switch to plain cells");
  let a = &mut h.state_mut().app;
  a.apply(Command::act("run.step"));
  wait(a, SECS(20), |a, f| f.generation == 2050 && a.session.status().holder == EngineKind::HostCells).expect("held on plain cells");
  says(a, VisId::Tiles, None);
  // (the table is as it was while it keeps what it had: the memo's own is gone with another universe)
  a.visuals.got.remove(&ghl_ui::app::visuals::Fetch::Table);
  let table = why(a, VisId::MemoTable);
  assert!(table.is_none() || table.as_ref().is_some_and(|d| d.head() == "Plain cells hold the state"), "{table:?}");
}

/// spec: vis.nodata
#[test]
fn no_control_is_offered_that_would_be_refused_or_do_nothing() {
  // the GPU's lanes where the session has no GPU: nothing to press
  let mut a = squares_on_cells(&[]);
  open(&mut a, VisId::Lanes);
  says(&mut a, VisId::Lanes, Some(&NoData::held_by(EngineKind::HostCells, Part::Workgroups)));
  assert_eq!(why(&a, VisId::Lanes).and_then(|d| d.fill()), None, "no GPU's engines to switch to");
  // the film of a run that plays
  let mut a = app_with(common::scratch("glider-plays.rle", common::GLIDER.as_bytes()));
  open(&mut a, VisId::Film);
  says(&mut a, VisId::Film, Some(&NoData::no_pictures(10)));
  assert_eq!(why(&a, VisId::Film).and_then(|d| d.fill()), Some(Fill::Play));
  a.apply(Command::act("run.play"));
  wait(&mut a, SECS(10), |a, _| a.session.status().running).expect("playing");
  if let Some(d) = why(&a, VisId::Film) {
    assert_eq!(d.fill(), None, "it plays already");
  }
}

/// spec: vis.nodata
#[test]
fn the_memos_levels_without_a_table_lead_to_those_that_have_one() {
  // (Life: its base tiles are of 16 cells a side, the smallest level a person can ask for)
  let mut a = app_with(common::scratch("glider-levels.rle", common::GLIDER.as_bytes()));
  open(&mut a, VisId::MemoTable);
  hold(&mut a, EngineKind::Host);
  a.apply(Command::value("run.step-n", "64"));
  wait(&mut a, SECS(20), |a, f| a.long.is_none() && f.generation == 64).expect("a step of the recursion");
  a.set_nodes_level(30);
  says(&mut a, VisId::MemoTable, Some(&NoData::above_root(30, 0)));
  let Some(Fill::Root(root)) = why(&a, VisId::MemoTable).and_then(|d| d.fill()) else { panic!("{:?}", why(&a, VisId::MemoTable)) };
  a.apply(Command::Panel(PanelCmd::Fill(PanelId::Vis(VisId::MemoTable), Fill::Root(root))));
  assert_eq!(a.settings.overlays.nodes_level, root, "the whole way at one press, from sixteen levels above");
  says(&mut a, VisId::MemoTable, None);
  a.set_nodes_level(4);
  says(&mut a, VisId::MemoTable, Some(&NoData::base_level(4)));
  let level = a.settings.overlays.nodes_level;
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  click(&mut h, "One level up");
  let a = &mut h.state_mut().app;
  assert_eq!(a.settings.overlays.nodes_level, level + 1);
  says(a, VisId::MemoTable, None);
}

/// spec: vis.nodata
#[test]
fn a_film_is_empty_until_the_run_passes_its_first_picture_and_its_control_plays_it() {
  let mut a = app_with(common::scratch("glider-film.rle", common::GLIDER.as_bytes()));
  open(&mut a, VisId::Film);
  says(&mut a, VisId::Film, Some(&NoData::no_pictures(10)));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(h.state().app.empty_of(VisId::Film).is_some_and(|e| e.key.as_deref() == Some("Space")), "its key beside it");
  click(&mut h, "Play");
  let a = &mut h.state_mut().app;
  assert!(a.session.status().running, "played");
  a.apply(Command::act("run.max"));
  says(a, VisId::Film, None);
}

/// A press of the control under the words of `v`.
fn press(a: &mut App, v: VisId, f: Fill) {
  a.apply(Command::Panel(PanelCmd::Fill(PanelId::Vis(v), f)));
}

fn steps_to(a: &mut App, n: u64) {
  let g = a.session.status().generation + n;
  a.apply(Command::value("run.step-n", &n.to_string()));
  wait(a, SECS(60), |a, f| a.long.is_none() && f.generation == g).expect("stepped");
}

/// The visuals that can have nothing to show.
const MAY_BE_EMPTY: [VisId; 19] = {
  use VisId::*;
  [Network, GateRows, Gate, WireShare, TableLoads, Transitions, MemoEntry, MemoTable, Learning, Waves, Floor, Strips, Tiles, Selection, Events, Lanes, Races, Film, RunLengths]
};

/// Every control offered, in every state a visual can be asked in: none is refused, none leaves the panel as it
/// is, and a few of them, one after the other, come to the data (or to the library, or another visual).
///
/// spec: vis.nodata
#[test]
fn every_control_offered_does_something_in_every_state_of_a_run() {
  fn glider() -> App {
    let size = vec2(3840.0, 2160.0);
    let mut a = App::new(AppConfig { open: Some(common::scratch("glider-states.rle", common::GLIDER.as_bytes())), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
    a.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(None, false)));
    a
  }
  fn on(e: EngineKind, n: u64) -> App {
    let mut a = glider();
    hold(&mut a, e);
    steps_to(&mut a, n);
    a
  }
  fn plays(mut a: App) -> App {
    a.apply(Command::act("run.play"));
    wait(&mut a, SECS(10), |a, _| a.session.status().running).expect("playing");
    a
  }
  type State = (&'static str, fn() -> App);
  let states: [State; 11] = [
    ("just opened", glider),
    ("the recursion ran it", || on(EngineKind::Host, 64)),
    ("plain cells ran it", || on(EngineKind::HostCells, 8)),
    ("nodes far over its root", || {
      let mut a = on(EngineKind::Host, 64);
      a.set_nodes_level(30);
      a
    }),
    ("nodes no table is of", || {
      let mut a = on(EngineKind::Host, 64);
      a.set_nodes_level(4);
      a
    }),
    ("it plays at the speed shipped", || plays(glider())),
    ("it plays held on plain cells", || {
      let mut a = on(EngineKind::HostCells, 8);
      a.apply(Command::act("run.max"));
      plays(a)
    }),
    ("a long step of it", || {
      let mut a = on(EngineKind::HostCells, 8);
      a.apply(Command::value("run.step-n", &(1u64 << 40).to_string()));
      wait(&mut a, SECS(10), |a, _| a.session.status().pending_steps > 0).expect("stepping");
      a
    }),
    ("at the end of the count", || {
      let mut a = glider();
      a.apply(Command::act("run.max"));
      let mut a = plays(a);
      wait(&mut a, SECS(60), |a, _| a.session.status().end).expect("the end of the count");
      a
    }),
    ("nothing lives", || {
      let mut a = App::new(AppConfig { open: Some(common::scratch("dies.rle", b"x = 1, y = 1, rule = B3/S23\no!\n")), size: vec2(3840.0, 2160.0), engines: ghl::Config::cpu(), settings: apart(vec2(3840.0, 2160.0)), ..Default::default() });
      steps_to(&mut a, 8);
      wait(&mut a, SECS(10), |a, _| a.bbox.is_some_and(|b| b.0.is_none())).expect("its box is none");
      a
    }),
    ("out of view", || {
      let mut a = on(EngineKind::HostCells, 8);
      a.apply(Command::value("view.goto", "100000, 100000"));
      a.cursor = None;
      a
    }),
  ];
  let mut bad = Vec::new();
  let mut seen = Vec::new();
  for (name, make) in states {
    // every visual of the state at once: what each says, and offers
    let mut a = make();
    for (k, v) in MAY_BE_EMPTY.into_iter().enumerate() {
      open(&mut a, v);
      place(&mut a, v, 20.0 + 760.0 * (k % 5) as f32, 60.0 + 500.0 * (k / 5) as f32, vec2(740.0, 480.0));
    }
    a.relayout();
    run_for(&mut a, 0.8);
    let said: Vec<(VisId, NoData)> = MAY_BE_EMPTY.into_iter().filter_map(|v| Some((v, why(&a, v)?))).collect();
    drop(a);
    for (v, d) in said {
      let what = |d: &NoData| format!("{name}, {}: {} <{:?}>", v.name(), d.line(), d.fill());
      // (the same reason and control in the same state is pressed once)
      if d.fill().is_none() || seen.contains(&(name, d.clone())) {
        continue;
      }
      seen.push((name, d.clone()));
      let mut a = make();
      open(&mut a, v);
      place(&mut a, v, 20.0, 60.0, vec2(740.0, 480.0));
      if wait(&mut a, SECS(10), |a, _| why(a, v).is_some_and(|w| w.fill().is_some())).is_none() {
        continue;
      }
      for turn in 0..5 {
        let Some(d) = why(&a, v) else { break };
        let Some(f) = d.fill() else { break };
        a.message = None;
        let view = a.view;
        press(&mut a, v, f);
        if let Some(ghl_ui::app::Message::Refusal(r)) = &a.message {
          bad.push(format!("{}: refused: {} {}", what(&d), r.asked(), r.stopped()));
          break;
        }
        match f {
          Fill::Open => {
            assert!(a.library.typing, "{}", what(&d));
            break;
          }
          Fill::Show(o) => {
            assert!(a.vis_on(o), "{}", what(&d));
            break;
          }
          // (a glider that plays has left the view again before anybody looks)
          Fill::Fit if a.session.status().running || a.session.status().pending_steps > 0 => {
            assert_ne!(a.view, view, "{}", what(&d));
            break;
          }
          _ => {}
        }
        let mut filled = false;
        let went = wait(&mut a, SECS(8), |a, _| {
          let now = why(a, v);
          filled = now.is_none();
          now.as_ref() != Some(&d)
        });
        if went.is_none() {
          bad.push(format!("{}: pressed, and the panel is as it was (press {})", what(&d), turn + 1));
          break;
        }
        // (its data are there; those of a glider that plays leave the view again)
        if filled {
          break;
        }
        // (a control in place of another settles within some frames)
        run_for(&mut a, 0.3);
        if turn == 4 && why(&a, v).is_some_and(|d| d.fill().is_some()) {
          bad.push(format!("{}: five presses, and {:?}", what(&d), why(&a, v)));
        }
      }
    }
  }
  eprintln!("{} controls pressed", seen.len());
  assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), seen.len(), bad.join("\n"));
  assert!(seen.len() >= 20, "guard: {} controls", seen.len());
}

/// spec: vis.nodata
#[test]
fn a_step_that_computed_nothing_has_its_numbers_and_says_there_are_no_windows() {
  // (a block: the memo has every window of it after a step or two)
  let mut a = app_with(common::scratch("block-floor.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n"));
  let v = VisId::Floor;
  hold(&mut a, EngineKind::Host);
  open(&mut a, v);
  place(&mut a, v, 620.0, 120.0, v.info().steps[1]);
  let settled = |a: &mut App| {
    steps_to(a, 64);
    wait(a, SECS(5), |a, _| {
      let g = a.visuals.got.get(&ghl_ui::app::visuals::Fetch::Step);
      g.is_some_and(|g| g.generation == a.session.status().generation && g.data.downcast_ref::<ghl_ui::app::vis_memo::StepData>().is_some_and(|d| d.why.is_none() && d.totals()[3] == 0))
    })
  };
  assert!((0..6).any(|_| settled(&mut a).is_some()), "guard: a step that computed nothing");
  for step in [1, 2] {
    place(&mut a, v, 620.0, 120.0, v.info().steps[step]);
    says(&mut a, v, Some(&NoData::none_at_floor()));
    assert_eq!(why(&a, v).and_then(|d| d.fill()), None);
  }
  assert!(!a.shows_something(v), "the screensaver passes it over");
  let (mut h, _rs) = harness(a);
  let body = |h: &mut H, size: Option<usize>| {
    let a = &mut h.state_mut().app;
    match size {
      Some(k) => place(a, v, 620.0, 120.0, v.info().steps[k]),
      None => a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max"))),
    }
    h.run_steps(3);
    assert_eq!(why(&h.state().app, v), None, "{size:?}: its numbers are there");
    written(h, v, draw::draw_body)
  };
  let small = body(&mut h, Some(0));
  assert!(small.contains("computed") && small.contains("asked for at the floor"), "{small}");
  let max = body(&mut h, None);
  assert!(max.contains(&NoData::none_at_floor().line()), "in the place of the windows: {max}");
}

/// spec: vis.nodata
#[test]
fn events_keep_their_run_while_another_engine_holds_the_state() {
  let v = VisId::Events;
  let mut a = turmite(vec2(1920.0, 1080.0), &[v]);
  place(&mut a, v, 620.0, 120.0, v.info().steps[2]);
  for _ in 0..24 {
    steps_to(&mut a, 1);
  }
  says(&mut a, v, None);
  let holder = NoData::held_by(EngineKind::Host, Part::Events);
  hold(&mut a, EngineKind::Host);
  steps_to(&mut a, 64);
  let went = wait(&mut a, SECS(10), |a, _| {
    let d = a.visuals.got.get(&ghl_ui::app::visuals::Fetch::Events).and_then(|g| g.data.downcast_ref::<ghl_ui::app::vis_eng::EventsData>());
    d.is_some_and(|d| d.why.as_ref().map(NoData::head) == Some(holder.head()))
  });
  assert!(went.is_some(), "guard: the recursion holds the state");
  assert_eq!(why(&a, v), None, "the run so far is still there to show");
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let body = written(&mut h, v, draw::draw_body);
  assert!(body.contains(holder.head()) && body.contains("cells evaluated, a generation"), "the chart, and who holds the state now: {body}");
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
  h.run_steps(3);
  let body = written(&mut h, v, draw::draw_body);
  assert!(body.contains(holder.head()) && !body.contains("no cell's neighbourhood changed"), "{body}");
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
  // too small for its run, it has nothing left to show
  for step in [0, 1] {
    let a = &mut h.state_mut().app;
    place(a, v, 620.0, 120.0, v.info().steps[step]);
    says(a, v, Some(&holder));
  }
}

/// spec: vis.nodata
#[test]
fn the_cell_cursors_control_puts_it_on_live_cells_that_are_seen() {
  // a node where nothing has lived, looked at through a cursor put there: that is a person's to move, and put away it is as if
  // there were none (the visual follows what happens)
  let mut a = squares(&[]);
  hold(&mut a, EngineKind::Host);
  steps_to(&mut a, 8);
  open(&mut a, VisId::MemoEntry);
  a.cursor = Some((1 << 20, 1 << 20));
  let level = a.settings.overlays.nodes_level;
  says(&mut a, VisId::MemoEntry, Some(&NoData::no_node(level)));
  assert_eq!(why(&a, VisId::MemoEntry).and_then(|d| d.fill()), None);
  a.apply(Command::act("view.cursor"));
  says(&mut a, VisId::MemoEntry, None);
  {
    let v = VisId::Selection;
    let mut a = squares(&[]);
    hold(&mut a, EngineKind::Host);
    steps_to(&mut a, 8);
    a.cursor = None;
    open(&mut a, v);
    // (the panel over the middle of the pattern)
    place(&mut a, v, 620.0, 164.0, vec2(448.0, 318.0));
    wait(&mut a, SECS(10), |a, _| why(a, v).is_some_and(|d| d.fill() == Some(Fill::Cursor))).unwrap_or_else(|| panic!("{}: {:?}", v.name(), why(&a, v)));
    assert_eq!(a.empty_of(v).expect("nothing to show").key, None, "the key places the cursor under the pointer, which is another place");
    let panel = a.layout.panel(PanelId::Vis(v)).expect("open").rect;
    let (mut h, rs) = harness(a);
    h.run_steps(3);
    let all: Vec<_> = h.query_all_by_label("Cell cursor").map(|n| n.rect()).collect();
    let at = all.iter().map(|r| r.center()).find(|at| panel.contains(*at)).unwrap_or_else(|| {
      look(&mut h, &rs, &format!("cursors_control_{}", v.item()));
      panic!("{}: the panel's control: {all:?} in {panel:?}, {:?}", v.name(), h.state().app.empty_of(v))
    });
    click_at(&mut h, at);
    let a = &mut h.state_mut().app;
    let c = a.cursor.expect("a cell cursor");
    let on = at_cell(a, c);
    assert!(a.layout.panels.iter().filter(|p| p.shown.on_screen()).all(|p| !p.rect.contains(on)) && Rect::from_min_size(egui::Pos2::ZERO, a.size).contains(on), "{}: {c:?} at {on:?} is seen", v.name());
    let state = a.session.with(move |u| {
      let mut cell = [0u8];
      u.read_region(ghl::Rect::new(c.0, c.1, 1, 1), &mut cell);
      cell[0]
    });
    assert_ne!(state, 0, "{}: {c:?} lives", v.name());
    says(a, v, None);
  }
}

/// spec: vis.nodata
#[test]
fn a_universe_where_nothing_lives_is_not_one_out_of_view() {
  let mut a = app_with(common::scratch("dies-all.rle", b"x = 1, y = 1, rule = B3/S23\no!\n"));
  for v in [VisId::Gate, VisId::WireShare, VisId::Cost] {
    open(&mut a, v);
  }
  steps_to(&mut a, 8);
  for v in [VisId::Gate, VisId::WireShare] {
    says(&mut a, v, Some(&NoData::nothing_alive()));
  }
  let lut = |a: &App| a.visuals.got.get(&ghl_ui::app::visuals::Fetch::Lut).and_then(|g| g.data.downcast_ref::<ghl_ui::vis::LutData>()).and_then(|d| d.why.clone());
  assert!(wait(&mut a, SECS(10), |a, _| lut(a) == Some(NoData::nothing_alive())).is_some(), "{:?}", lut(&a));
  // and one out of view is fitted into it
  let mut a = app_with(common::scratch("glider-far.rle", common::GLIDER.as_bytes()));
  open(&mut a, VisId::Gate);
  a.apply(Command::value("view.goto", "100000, 100000"));
  says(&mut a, VisId::Gate, Some(&NoData::none_in_view()));
  assert_eq!(a.empty_of(VisId::Gate).expect("nothing").key.as_deref(), Some("0"), "the viewport has the focus: its key works");
  a.apply(Command::Panel(PanelCmd::Focus(PanelId::Vis(VisId::Gate))));
  let e = a.empty_of(VisId::Gate).expect("nothing");
  assert_eq!((e.why.fill(), e.key), (Some(Fill::Fit), None), "in a panel it does nothing, and is not shown");
  press(&mut a, VisId::Gate, Fill::Fit);
  says(&mut a, VisId::Gate, None);
}

/// spec: vis.nodata
#[test]
fn a_run_of_the_recursion_is_never_said_to_have_no_step() {
  for at_once in [true, false] {
    let mut a = squares(&[]);
    if !at_once {
      // (what was said while plain cells held the state stays till there is a step, or till it is said to wait)
      open(&mut a, VisId::Waves);
      hold(&mut a, EngineKind::HostCells);
      steps_to(&mut a, 1);
      a.visuals.got.remove(&ghl_ui::app::visuals::Fetch::Step);
    }
    hold(&mut a, EngineKind::Host);
    a.apply(Command::act("run.max"));
    a.apply(Command::act("run.play"));
    run_for(&mut a, 1.0);
    if at_once {
      open(&mut a, VisId::Waves);
    }
    let mut said: Vec<String> = Vec::new();
    wait(&mut a, SECS(3), |a, _| {
      if let Some(d) = why(a, VisId::Waves) {
        if said.last() != Some(&d.line()) {
          said.push(d.line());
        }
      }
      false
    });
    assert!(said.iter().all(|t| !t.contains("No step")), "{said:?}");
    assert_eq!(why(&a, VisId::Waves), None, "its steps are there");
  }
}

/// spec: vis.nodata
#[test]
fn a_universe_too_large_to_try_a_step_of_says_that_none_was_recorded() {
  // (a soup of 2,048 cells a side: its next step does not fit the time a frame has for trying it)
  let mut a = app_with(common::scratch("glider-soup.rle", common::GLIDER.as_bytes()));
  a.apply(Command::value("file.soup", "2048 B3/S23 7"));
  wait(&mut a, SECS(20), |a, _| a.session.status().population > 300_000).expect("the soup");
  hold(&mut a, EngineKind::Host);
  steps_to(&mut a, 512);
  open(&mut a, VisId::Waves);
  if wait(&mut a, SECS(10), |a, _| why(a, VisId::Waves).is_some_and(|d| d.head() == NoData::no_step().head())).is_none() {
    // (a machine that tries it in time has its data)
    assert_eq!(why(&a, VisId::Waves), None);
    return;
  }
  assert_eq!(why(&a, VisId::Waves), Some(NoData::no_step()));
}

/// spec: vis.nodata
#[test]
fn races_say_why_there_is_none_and_lead_to_one() {
  // held: no race is, whatever is asked, until the run is let go
  let mut a = squares(&[VisId::Races]);
  a.visuals.got.clear();
  hold(&mut a, EngineKind::HostCells);
  let mut a = {
    // (another session's: nothing of the run up to here was raced)
    drop(a);
    let size = vec2(1920.0, 1080.0);
    let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
    open(&mut a, VisId::Races);
    a
  };
  hold(&mut a, EngineKind::HostCells);
  a.apply(Command::act("run.play"));
  says(&mut a, VisId::Races, Some(&NoData::no_race_while_held(EngineKind::HostCells)));
  assert_eq!(why(&a, VisId::Races).expect("none").line(), "No race while the run is held. Every stride goes to plain cells until it is released");
  assert_eq!(why(&a, VisId::Races).and_then(|d| d.fill()), Some(Fill::Release));
  press(&mut a, VisId::Races, Fill::Release);
  // let go, it plays at the speed shipped, in strides too short to race in
  says(&mut a, VisId::Races, Some(&NoData::no_race()));
  wait(&mut a, SECS(5), |a, _| why(a, VisId::Races).and_then(|d| d.fill()) == Some(Fill::Full)).unwrap_or_else(|| panic!("{:?}", why(&a, VisId::Races)));
  press(&mut a, VisId::Races, Fill::Full);
  says(&mut a, VisId::Races, None);
}

/// spec: vis.nodata
#[test]
fn held_still_a_visual_offers_nothing_that_it_would_not_show() {
  let mut a = app_with(common::scratch("glider-still.rle", common::GLIDER.as_bytes()));
  hold(&mut a, EngineKind::Host);
  open(&mut a, VisId::MemoTable);
  steps_to(&mut a, 64);
  a.set_nodes_level(4);
  says(&mut a, VisId::MemoTable, Some(&NoData::base_level(4)));
  assert_eq!(why(&a, VisId::MemoTable).and_then(|d| d.fill()), Some(Fill::LevelUp));
  a.apply(Command::act("vis.hold"));
  assert_eq!(why(&a, VisId::MemoTable).and_then(|d| d.fill()), None, "it goes on showing what it had");
  a.apply(Command::act("vis.hold"));
  assert_eq!(why(&a, VisId::MemoTable).and_then(|d| d.fill()), Some(Fill::LevelUp));
  // (another visual, open in its head alone, is brought back)
  let mut a = turmite(vec2(1920.0, 1080.0), &[VisId::Strips, VisId::Events]);
  let rule = a.doc.rule.clone();
  says(&mut a, VisId::Strips, Some(&NoData::stepped_by_events(&rule, Part::Strips)));
  assert_eq!(why(&a, VisId::Strips).and_then(|d| d.fill()), None, "Events is seen");
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(VisId::Events), "min")));
  run_for(&mut a, 0.1);
  assert_eq!(why(&a, VisId::Strips).and_then(|d| d.fill()), Some(Fill::Show(VisId::Events)));
  press(&mut a, VisId::Strips, Fill::Show(VisId::Events));
  assert_eq!(a.layout.panel(PanelId::Vis(VisId::Events)).map(|p| p.shown), Some(ghl_ui::board::Shown::Open));
}

/// spec: vis.nodata
#[test]
fn a_switch_over_a_universe_that_stands_is_followed_by_play() {
  let mut a = squares(&[]);
  hold(&mut a, EngineKind::Host);
  steps_to(&mut a, 8);
  open(&mut a, VisId::Tiles);
  says(&mut a, VisId::Tiles, Some(&NoData::held_by(EngineKind::Host, Part::Tiles)));
  press(&mut a, VisId::Tiles, Fill::SwitchTo(EngineKind::HostCells));
  wait(&mut a, SECS(10), |a, _| why(a, VisId::Tiles).and_then(|d| d.fill()) == Some(Fill::Play)).unwrap_or_else(|| panic!("{:?}", why(&a, VisId::Tiles)));
  press(&mut a, VisId::Tiles, Fill::Play);
  says(&mut a, VisId::Tiles, None);
}

/// spec: vis.nodata
#[test]
fn the_lamp_in_the_head_is_out_while_there_is_nothing_to_show() {
  let v = VisId::Lanes;
  let mut a = squares_on_cells(&[VisId::Tiles]);
  open(&mut a, v);
  place(&mut a, v, 620.0, 120.0, v.info().steps[1]);
  place(&mut a, VisId::Tiles, 620.0, 620.0, VisId::Tiles.info().steps[1]);
  says(&mut a, v, Some(&NoData::held_by(EngineKind::HostCells, Part::Workgroups)));
  let (mut h, _rs) = harness(a);
  h.run_steps(4);
  let lit = |h: &H, v: VisId| {
    let r = h.state().app.layout.panel(PanelId::Vis(v)).expect("open").rect;
    h.state().lamps.iter().filter(|l| r.contains(l.icon.center())).count()
  };
  assert_eq!((lit(&h, v), lit(&h, VisId::Tiles)), (0, 1), "out over nothing, lit over data");
}

/// spec: vis.nodata
#[test]
fn what_is_timed_raced_and_selected_by_hand_is_asked_for_in_its_empty_panel() {
  // (run on one engine at a time, and then released: a run of them all races by itself, sooner or later)
  let mut a = squares_on_cells(&[VisId::RunLengths, VisId::Selection, VisId::Races]);
  a.session.hold(None);
  a.cursor = None;
  a.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(None, false)));
  says(&mut a, VisId::RunLengths, Some(&NoData::not_timed()));
  says(&mut a, VisId::Races, Some(&NoData::no_race()));
  assert_eq!(why(&a, VisId::Races).and_then(|d| d.fill()), Some(Fill::Play), "a race is of a run: played first");
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  click(&mut h, "Time them");
  let a = &mut h.state_mut().app;
  says(a, VisId::RunLengths, None);
  a.apply(Command::act("vis.time"));
}

/// spec: vis.nodata
#[test]
fn a_visual_opened_shows_its_data_with_no_word_of_waiting_before() {
  // (they come within a frame or two: words between are a flicker)
  let mut a = squares(&[]);
  open(&mut a, VisId::Network);
  assert_eq!(why(&a, VisId::Network), None);
  let t0 = a.now;
  let came = wait(&mut a, SECS(10), |a, _| {
    assert!(why(a, VisId::Network).is_none() || a.now - t0 > 0.2, "{:?} after {:.3} s", why(a, VisId::Network), a.now - t0);
    drawn(a, VisId::Network).is_some_and(|d| d.got.is_some())
  });
  assert!(came.is_some(), "its data");
  // and with none for longer than that it says that it waits
  a.visuals.got.clear();
  a.visuals.fetching.clear();
  a.visuals.waits = vec![(VisId::Network, a.now - 1.0)];
  assert_eq!(why(&a, VisId::Network), Some(NoData::waiting()));
}

/// What the instrument of an empty visual writes and draws, against its panel and the words in it.
fn faults_of(h: &mut H, v: VisId, at: &str) -> Vec<String> {
  let mut out = Vec::new();
  let gap = h.state().gaps.iter().find(|g| g.0 == v).map(|g| g.1);
  let d = drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} is drawn", v.name()));
  assert!(d.empty.is_some(), "guard: {} has nothing to show, {at}", v.name());
  let Some(g) = gap else { return vec![format!("{} {at}: no words", v.name())] };
  let (words, quads) = with_pen(h, |pen| {
    pen.words = Some(Vec::new());
    pen.gap = Some(g);
    draw::draw(pen, &d);
    (pen.words.take().expect("asked for"), pen.quads().to_vec())
  });
  let own = g.words;
  // (a visual drawn on no plate has its head over its panel, as the main window's drawing has it)
  let over = h.state().app.layout.panel(PanelId::Vis(v)).map_or(0.0, |p| p.vis_above());
  let whole = Rect::from_min_max(pos2(d.rect.min.x, d.rect.min.y - over), d.rect.max);
  if !d.rect.expand(0.5).contains_rect(own) {
    out.push(format!("{} {at}: its words leave the panel: {own:?} of {:?}", v.name(), d.rect));
  }
  let boxes: Vec<(String, Rect)> = words.iter().map(|(t, p, w)| (t.clone(), Rect::from_min_max(pos2(p.x, p.y - 7.0), pos2(p.x + w, p.y + 1.0)))).collect();
  for (i, (t, r)) in boxes.iter().enumerate() {
    if !whole.expand(0.5).contains_rect(*r) {
      out.push(format!("{} {at}: {t:?} leaves the panel: {r:?}", v.name()));
    }
    if r.intersects(own) {
      out.push(format!("{} {at}: {t:?} is on the words", v.name()));
    }
    let on_line = (r.min.y..=r.max.y).contains(&g.y) && g.ring > 0.0 && !(r.min.x > g.left && r.max.x < g.right);
    if on_line && boxes.len() > 1 && matches!(v, VisId::Tiles | VisId::Strips | VisId::Events) && r.min.x > d.rect.min.x + 60.0 {
      out.push(format!("{} {at}: {t:?} is on the line", v.name()));
    }
    for (u, q) in &boxes[i + 1..] {
      if r.shrink(0.3).intersects(*q) {
        out.push(format!("{} {at}: {t:?} and {u:?} cross", v.name()));
      }
    }
  }
  let s = h.state().app.scale;
  for q in quads {
    let r = Rect::from_min_size(pos2(q.rect[0] / s, q.rect[1] / s), vec2(q.rect[2] / s, q.rect[3] / s));
    if !whole.expand(1.0).contains_rect(r) {
      out.push(format!("{} {at}: a mark leaves the panel: {r:?}", v.name()));
      break;
    }
    if r.intersects(own.shrink(1.0)) {
      out.push(format!("{} {at}: a mark is under the words: {r:?} in {own:?}", v.name()));
      break;
    }
  }
  out
}

/// spec: vis.nodata
#[test]
fn an_unlit_instrument_leaves_its_words_alone_at_every_size() {
  use VisId::*;
  let mut bad = Vec::new();
  let sizes = [(200.0, 60.0), (288.0, 104.0), (300.0, 160.0), (352.0, 300.0), (420.0, 300.0), (640.0, 240.0), (760.0, 520.0), (1204.0, 300.0), (1240.0, 382.0), (1800.0, 940.0)];
  let turmites = [Network, GateRows, Gate, WireShare, Transitions, Strips, Tiles];
  let cells = [Events, MemoEntry, MemoTable, Learning, Waves, Floor, Lanes];
  let still = [Film, Races, RunLengths];
  let size = vec2(1920.0, 1080.0);
  let glider = app_with(common::scratch("glider-unlit.rle", common::GLIDER.as_bytes()));
  let mut cases = vec![(turmite(size, &turmites), turmites.to_vec()), (squares_on_cells(&[]), cells.to_vec()), (glider, still.to_vec())];
  for (a, all) in &mut cases {
    for &v in all.iter() {
      open(a, v);
    }
    for &v in all.iter() {
      if wait(a, SECS(20), |a, _| a.empty_of(v).is_some()).is_none() {
        panic!("guard: {} has nothing to show here", v.name());
      }
    }
  }
  // and whatever is empty under rules that read nine cells, of two states and of 256: other rows, other reasons
  for (rule, least) in [("B3/S23", 6), ("Display256", 8)] {
    let mut a = app_with(common::scratch("glider-ruled.rle", common::GLIDER.as_bytes()));
    a.apply(Command::value("file.soup", &format!("64 {rule} 7")));
    assert_eq!(a.doc.rule.name(), rule);
    settle(&mut a);
    for v in MAY_BE_EMPTY {
      open(&mut a, v);
    }
    let known = |a: &App, v: VisId| a.empty_of(v).map_or(drawn(a, v).is_some_and(|d| d.got.is_some()), |e| e.why.kind() != ghl_ui::nodata::Kind::Coming);
    wait(&mut a, SECS(20), |a, _| MAY_BE_EMPTY.iter().all(|&v| known(a, v))).unwrap_or_else(|| panic!("{rule}: {:?}", MAY_BE_EMPTY.iter().filter(|&&v| !known(&a, v)).collect::<Vec<_>>()));
    let none: Vec<VisId> = MAY_BE_EMPTY.into_iter().filter(|&v| a.empty_of(v).is_some()).collect();
    assert!(none.len() >= least, "guard: {rule}: {none:?}");
    cases.push((a, none));
  }
  for (a, all) in cases {
    let (mut h, _rs) = harness(a);
    for &v in &all {
      for (w, tall) in sizes {
        let a = &mut h.state_mut().app;
        for &o in &all {
          if o != v {
            a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(o), "close")));
          }
        }
        open(a, v);
        place(a, v, 60.0, 80.0, vec2(w, tall));
        wait(a, SECS(5), |a, _| a.empty_of(v).is_some()).expect("still nothing to show");
        h.run_steps(3);
        bad.extend(faults_of(&mut h, v, &format!("{w} x {tall}")));
      }
      h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
      h.run_steps(3);
      bad.extend(faults_of(&mut h, v, "maximized"));
      h.state_mut().app.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
    }
  }
  assert!(bad.is_empty(), "{} faults: {:#?}", bad.len(), &bad[..bad.len().min(20)]);
}

/// The panel of `v` as its drawing has it, held to its kept picture.
fn pictured(mut a: App, v: VisId, size: Vec2, name: &str) {
  place(&mut a, v, 620.0, 120.0, size);
  pin_fetches(&mut a);
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  snapshot_panel(&mut h, &rs, PanelId::Vis(v), name, true);
}

/// spec: vis.nodata
#[test]
fn the_network_of_a_rule_without_one_as_drawn() {
  let window = vec2(2560.0, 1440.0);
  let v = VisId::Network;
  for (k, size) in [(DRAWN, vec2(1204.0, 300.0)), (0, v.info().steps[0]), (1, v.info().steps[1]), (2, v.info().steps[2])] {
    // (the word followed is one the turmite's trail lies in: its own bits stand in the rows)
    let mut a = turmite(window, &[v]);
    let rule = a.doc.rule.clone();
    says(&mut a, v, Some(&NoData::no_network(&rule)));
    pictured(a, v, size, &format!("vis_nodata_network_{}", if k == DRAWN { "drawn".to_string() } else { format!("step{}", k + 1) }));
  }
  let mut a = turmite(window, &[v]);
  let rule = a.doc.rule.clone();
  says(&mut a, v, Some(&NoData::no_network(&rule)));
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Vis(v), "max")));
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  snapshot_panel(&mut h, &rs, PanelId::Vis(v), "vis_nodata_network_step4", true);
}

/// The main window's Selection, on no plate, with nothing selected: its name over its top edge as with a tile, the
/// contact's switch over the black its cells stand on.
///
/// spec: vis.nodata
#[test]
fn selection_with_nothing_selected_in_the_main_window() {
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(common::scratch("glider-shipped.rle", common::GLIDER.as_bytes())), size, engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
  hold(&mut a, EngineKind::Host);
  a.cursor = None;
  a.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(None, false)));
  steps_to(&mut a, 8192);
  says(&mut a, VisId::Selection, Some(&NoData::nothing_selected()));
  assert_eq!(drawn(&a, VisId::Selection).map(|d| d.step), Some(DRAWN), "guard: as the main window has it");
  pin_fetches(&mut a);
  let (mut h, rs) = harness(a);
  h.run_steps(5);
  let g = h.state().gaps.iter().find(|g| g.0 == VisId::Selection).expect("its words").1;
  let d = drawn(&h.state().app, VisId::Selection).expect("drawn");
  let words = with_pen(&mut h, |pen| {
    pen.words = Some(Vec::new());
    pen.gap = Some(g);
    draw::draw(pen, &d);
    pen.words.take().expect("asked for")
  });
  let name = words.iter().find(|w| w.0 == "Selection").unwrap_or_else(|| panic!("its name: {words:?}"));
  assert!(name.1.y < d.rect.min.y && name.1.y > d.rect.min.y - 28.0, "over its top edge: {name:?} of {:?}", d.rect);
  snapshot_panel(&mut h, &rs, PanelId::Vis(VisId::Selection), "vis_nodata_selection_drawn", true);
}

/// spec: vis.nodata
#[test]
fn the_other_instruments_unlit() {
  use VisId::*;
  let window = vec2(2560.0, 1440.0);
  for (v, name) in [(GateRows, "rows"), (Gate, "gate"), (WireShare, "share"), (Transitions, "transitions"), (Strips, "strips"), (Tiles, "tiles")] {
    let mut a = turmite(window, &[v]);
    wait(&mut a, SECS(20), |a, _| a.empty_of(v).is_some()).expect("nothing to show");
    pictured(a, v, vec2(760.0, 460.0), &format!("vis_nodata_{name}"));
  }
  for (v, name) in [(Film, "film"), (Races, "races"), (RunLengths, "lengths")] {
    let mut a = App::new(AppConfig { open: Some(common::scratch("glider-drawn.rle", common::GLIDER.as_bytes())), size: window, engines: ghl::Config::cpu(), settings: apart(window), ..Default::default() });
    open(&mut a, v);
    wait(&mut a, SECS(20), |a, _| a.empty_of(v).is_some()).expect("nothing to show");
    pictured(a, v, vec2(760.0, 460.0), &format!("vis_nodata_{name}"));
  }
  for (v, name) in [(Events, "events"), (MemoEntry, "entry"), (MemoTable, "table"), (Learning, "learning"), (Waves, "waves"), (Floor, "floor"), (Lanes, "lanes")] {
    let size = window;
    let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
    hold(&mut a, EngineKind::HostCells);
    a.apply(Command::act("run.step"));
    wait(&mut a, SECS(20), |_, f| f.generation == 1).expect("a step of plain cells");
    open(&mut a, v);
    wait(&mut a, SECS(20), |a, _| a.empty_of(v).is_some()).unwrap_or_else(|| panic!("{} has something to show", v.name()));
    pictured(a, v, vec2(760.0, 460.0), &format!("vis_nodata_{name}"));
  }
}
