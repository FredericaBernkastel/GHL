//! Phase 4, holding the visuals still (ui/spec.html, Visuals, in general: Their data are of a
//! generation; vis.freeze): what they are drawn from stays while the run goes on, their corners
//! say so, and let go they are of the current generation in the next frame.

use crate::common;

use std::{sync::Arc, time::Duration};

use common::{e2e::*, vis::*, *};
use ghl_ui::{
  app::{
    view::{Scale, ViewState},
    vis_eng::CellsData,
    vis_lanes::LanesData,
    visuals::{word_rows, Fetch, WordKept},
    App, AppConfig, Command, PanelCmd,
  },
  board::Lock,
  layout::{PanelId, Shown},
  vis::{VisId, WordData, DRAWN},
};

/// What each open visual is drawn from: its data and its second part's.
type Held = Vec<(VisId, *const u8, *const u8, u64)>;

fn held(a: &App) -> Held {
  let ptr = |g: &Option<ghl_ui::app::visuals::Got>| g.as_ref().map_or(std::ptr::null(), |g| Arc::as_ptr(&g.data) as *const u8);
  let mut v: Held = a.visual_draws().iter().map(|d| (d.id, ptr(&d.got), ptr(&d.also), d.got.as_ref().map_or(0, |g| g.generation))).collect();
  v.sort_by_key(|x| x.0 as usize);
  v
}

/// Step `n` generations one at a time, each shown.
fn steps(a: &mut App, n: u64) {
  for _ in 0..n {
    a.session.settle();
    let g = a.session.status().generation;
    a.apply(Command::act("run.step"));
    wait(a, Duration::from_secs(10), |a, f| a.long.is_none() && f.generation == g + 1).expect("stepped");
  }
}

fn tick(a: &mut App) {
  let t = a.now + 1.0 / 60.0;
  a.tick(t);
}

/// The generations kept of the word a visual shows, as it is drawn from them.
fn kept(a: &App, v: VisId) -> Vec<u64> {
  let g = drawn(a, v).and_then(|d| d.got).expect("its data");
  g.derived.and_then(|d| d.downcast_ref::<WordKept>().map(|k| k.paths.iter().map(|p| p.0).collect())).expect("what was kept")
}

/// spec: vis.freeze
#[test]
fn f_h_holds_every_visual_as_it_is_while_the_universe_goes_on_and_again_they_are_of_now_at_once() {
  let mut a = squares(&[VisId::Word, VisId::Paths, VisId::Selection]);
  for v in [VisId::TableLoads, VisId::Strips, VisId::Tiles, VisId::Events, VisId::Races, VisId::Holder, VisId::Film] {
    open(&mut a, v);
  }
  wait(&mut a, Duration::from_secs(30), |a, _| a.visual_draws().iter().all(|d| d.got.is_some())).expect("the data of them all");
  steps(&mut a, 3);
  for v in [VisId::Word, VisId::Paths] {
    until(&mut a, v, WORD);
  }
  let (before, history) = (held(&a), kept(&a, VisId::Paths));
  let g0 = a.session.status().generation;
  assert_eq!(before.len(), 10);
  keys(&mut a, "fh");
  assert!(said(&a).contains("held still"), "{}", said(&a));
  assert_eq!(a.switch("vis.hold"), Some(true), "its menu's line is ticked");
  assert_eq!(held(&a), before, "held on what each showed");
  // the universe goes on: a step at a time, and running; nothing the visuals are drawn from changes
  steps(&mut a, 5);
  assert_eq!(held(&a), before);
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(20), |a, f| {
    assert_eq!(held(a), before, "while it runs too");
    f.generation > g0 + 40
  })
  .expect("the universe goes on");
  a.apply(Command::act("run.play"));
  a.session.settle();
  wait(&mut a, Duration::from_secs(10), |a, f| f.generation == a.session.status().generation).expect("stood");
  steps(&mut a, 5);
  let g = a.session.status().generation;
  assert_eq!(held(&a), before);
  // let go: of the current generation in the next frame, no fetch waited for
  wait(&mut a, Duration::from_secs(20), |a, _| a.visuals.got.get(&Fetch::Word).is_some_and(|x| x.generation == g)).expect("its data have come underneath");
  keys(&mut a, "fh");
  assert_eq!(a.switch("vis.hold"), Some(false));
  tick(&mut a);
  for v in [VisId::Word, VisId::Paths] {
    assert_eq!(drawn(&a, v).and_then(|d| d.got).map(|x| x.generation), Some(g), "{}", v.name());
  }
  assert_eq!(word_cells(&a, VisId::Word), cells(&a, WORD), "the engine's cells now");
  // and what they keep of the run has no gap: every generation stepped by itself while they were
  // held is in it
  let now = kept(&a, VisId::Paths);
  assert!(now.starts_with(&history), "{now:?} after {history:?}");
  assert!((g0 + 1..=g0 + 5).chain(g - 4..=g).all(|x| now.contains(&x)), "{now:?}: from {g0} to {g}");
}

/// spec: vis.freeze
#[test]
fn a_held_visual_says_so_in_its_corner_and_how_far_the_universe_has_gone_on() {
  // (on plain cells, whose strips are then there to be held)
  let mut a = squares_on_cells(&[VisId::Word]);
  open(&mut a, VisId::Strips);
  open(&mut a, VisId::Lanes);
  open(&mut a, VisId::RunLengths);
  wait(&mut a, Duration::from_secs(20), |a, _| a.visual_draws().iter().all(|d| d.got.is_some())).expect("their data");
  // (Run lengths has something to hold once a length is timed)
  a.apply(Command::act("vis.time"));
  wait(&mut a, Duration::from_secs(20), |a, _| a.empty_of(VisId::RunLengths).is_none()).expect("a timing taken");
  a.apply(Command::act("vis.time"));
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  assert!(foot(&mut h, VisId::Word).starts_with("generation 2,048 | "), "{}", foot(&mut h, VisId::Word));
  keys(&mut h.state_mut().app, "fh");
  h.run_steps(2);
  // held, and the universe where it was: nothing to say of how far
  assert_eq!(foot(&mut h, VisId::Word), "generation 2,048 · held still");
  let step = |h: &mut H, n: u64| {
    steps(&mut h.state_mut().app, n);
    h.run_steps(2);
  };
  step(&mut h, 1);
  assert_eq!(foot(&mut h, VisId::Word), "generation 2,048 · held still | 1 generation behind");
  step(&mut h, 2);
  assert_eq!(foot(&mut h, VisId::Word), "generation 2,048 · held still | 3 generations behind");
  // (no GPU here: Lanes has no data to be of a generation, and says why in their place, held or not)
  assert_eq!(foot(&mut h, VisId::Lanes), "");
  assert!(h.state().app.empty_of(VisId::Lanes).is_some());
  // Run lengths is of a copy's timings, not of a generation of the run
  assert!(foot(&mut h, VisId::RunLengths).ends_with("timings taken · held still"), "{}", foot(&mut h, VisId::RunLengths));
  let a = &mut h.state_mut().app;
  a.apply(Command::value("run.step-n", "12345"));
  wait(a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2051 + 12345).expect("stepped");
  // at every size: whole where it fits, short where it does not, and inside the panel always
  for (step, size) in VisId::Word.info().steps.iter().enumerate() {
    place(&mut h.state_mut().app, VisId::Word, 700.0, 80.0, *size);
    h.run_steps(2);
    assert_eq!(drawn(&h.state().app, VisId::Word).unwrap().step, step);
    let t = foot(&mut h, VisId::Word);
    assert!(t == "generation 2,048 · held still | 12,348 generations behind" || t == "generation 2,048 · held still | 12,348 behind", "at step {step}: {t}");
  }
  place(&mut h.state_mut().app, VisId::Word, 700.0, 80.0, vec(190.0, 120.0));
  h.run_steps(2);
  let t = foot(&mut h, VisId::Word);
  assert!(t.starts_with("generation 2,048 · held still"), "{t}");
  // back at an earlier generation: the visuals are ahead of it
  let a = &mut h.state_mut().app;
  place(a, VisId::Word, 700.0, 80.0, VisId::Word.info().steps[1]);
  a.apply(Command::act("run.rewind"));
  wait(a, Duration::from_secs(20), |_, f| f.generation == 0).expect("at the start");
  h.run_steps(2);
  assert_eq!(foot(&mut h, VisId::Word), "generation 2,048 · held still | 2,048 generations ahead", "a rewind lets nothing go");
  keys(&mut h.state_mut().app, "fh");
  wait(&mut h.state_mut().app, Duration::from_secs(20), |a, _| drawn(a, VisId::Word).and_then(|d| d.got).is_some_and(|g| g.generation == 0)).expect("of the start");
  h.run_steps(1);
  assert!(foot(&mut h, VisId::Word).starts_with("generation 0 | "), "{}", foot(&mut h, VisId::Word));
}

/// spec: vis.freeze
#[test]
fn a_held_visual_has_a_snowflake_in_its_head_whose_click_lets_them_all_go_on() {
  let a = squares(&[VisId::Word, VisId::Events]);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let flake = |v: VisId, g: &str| format!("Held still at generation {g}: let the visuals go on ({})", v.name());
  assert!(!has(&h, &flake(VisId::Word, "2,048")));
  away(&mut h);
  keys(&mut h.state_mut().app, "fh");
  h.run_steps(2);
  // there whether or not the pointer is over the panel, at the left of the padlock's place where
  // the visual has one and in it where it has none
  let word = control(&h, &flake(VisId::Word, "2,048"));
  let events = control(&h, &flake(VisId::Events, "2,048"));
  for v in [VisId::Word, VisId::Events] {
    let r = h.state().app.layout.panel(vis(v)).unwrap().rect;
    hover(&mut h, r.center());
    let gear = control(&h, &format!("The panel's settings ({})", v.name()));
    let f = if v == VisId::Word { word } else { events };
    assert_eq!((f.width(), f.height(), f.min.y), (18.0, 18.0, gear.min.y), "{}", v.name());
    let right = if v == VisId::Word { control(&h, "Lock the panel on the cells it shows (Word)").min.x - 2.0 } else { gear.min.x - 8.0 };
    assert_eq!(f.max.x, right, "{}", v.name());
  }
  // with a place locked beside it, the place's name is left of both, and nothing overlaps
  h.state_mut().app.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  h.run_steps(2);
  let name = control(&h, "Go to x 544, y 300 (Word)");
  assert!((word.min.x - name.max.x - 6.0).abs() < 0.5, "{name:?} six before {word:?}");
  // minimized: its head has it still, and a click lets every visual go on
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "min")));
  h.run_steps(2);
  let f = control(&h, &flake(VisId::Word, "2,048"));
  click_at(&mut h, f.center());
  assert_eq!(h.state().app.switch("vis.hold"), Some(false));
  assert!(!has(&h, &flake(VisId::Word, "2,048")) && !has(&h, &flake(VisId::Events, "2,048")));
}

/// The two the main window's drawing has without a foot say it in a line of their own.
/// spec: vis.freeze
#[test]
fn a_held_visual_with_no_foot_says_so_in_its_own_words_clear_of_the_marks_in_its_head() {
  let mut a = squares_on_cells(&[VisId::Tiles, VisId::Selection]);
  place(&mut a, VisId::Tiles, 500.0, 100.0, vec(288.0, 334.0));
  place(&mut a, VisId::Selection, 900.0, 140.0, vec(288.0, 256.0));
  assert!([VisId::Tiles, VisId::Selection].iter().all(|&v| drawn(&a, v).unwrap().step == DRAWN), "guard: drawn as on the board");
  until(&mut a, VisId::Selection, Lock::tile(545, 300));
  let (mut h, _rs) = harness(a);
  h.run_steps(2);
  let whole = |h: &mut H, v: VisId| written(h, v, |pen, d| ghl_ui::compose::vis::draw(pen, d));
  assert!(whole(&mut h, VisId::Tiles).contains("the ring: tile 8, 4, under the cursor"), "{}", whole(&mut h, VisId::Tiles));
  let title = |h: &mut H| {
    // the words over its edge: what they say, and where they end
    let end = std::cell::Cell::new(0.0f32);
    let t = written(h, VisId::Selection, |pen, d| {
      ghl_ui::compose::vis::draw(pen, d);
      let w = pen.words.as_mut().unwrap();
      w.retain(|w| w.1.y < d.rect.min.y);
      end.set(w.iter().map(|w| w.1.x + w.2).fold(0.0, f32::max));
    });
    (t.replace(" | ", " "), end.get())
  };
  let said = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
  assert_eq!(said(&title(&mut h).0), "Selection · tile 8, 4");
  // held: its marks take the head's right end, and its words stand clear of them
  keys(&mut h.state_mut().app, "fh");
  steps(&mut h.state_mut().app, 1);
  h.run_steps(2);
  assert!(whole(&mut h, VisId::Tiles).contains("the ring: tile 8, 4 · held at 2,048"), "{}", whole(&mut h, VisId::Tiles));
  assert!(whole(&mut h, VisId::Selection).contains("HELD AT 2,048"), "{}", whole(&mut h, VisId::Selection));
  let flake = |h: &H| control(h, "Held still at generation 2,048: let the visuals go on (Selection)");
  let (held, held_end) = title(&mut h);
  assert!(held_end + 6.0 <= flake(&h).min.x, "{held}, to {held_end}; the snowflake at {:?}", flake(&h));
  assert_eq!(said(&held), "Selection · tile 8, 4");
  // with its padlock shut the same, whichever of the two marks is there
  h.state_mut().app.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Selection))));
  h.run_steps(2);
  assert_eq!(title(&mut h).0, held);
  keys(&mut h.state_mut().app, "fh");
  h.run_steps(2);
  let (locked, locked_end) = title(&mut h);
  let padlock = control(&h, "Locked on 64 × 64 at 512, 256: let the panel follow the cursor again (Selection)");
  assert!(locked_end + 6.0 <= padlock.min.x, "{locked}, to {locked_end}; the padlock at {padlock:?}");
  // over a smaller picture, whose head is shorter: as much of it as stands clear of the padlock
  place(&mut h.state_mut().app, VisId::Selection, 900.0, 140.0, vec(288.0, 240.0));
  h.run_steps(2);
  let (short, end) = title(&mut h);
  let padlock = control(&h, "Locked on 64 × 64 at 512, 256: let the panel follow the cursor again (Selection)");
  assert!(end + 6.0 <= padlock.min.x, "{short}, to {end}; the padlock at {padlock:?}");
  assert_eq!(said(&short), "tile 8, 4");
  // (which the whole of it would not)
  h.state_mut().app.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Selection))));
  h.run_steps(2);
  let (whole, end) = title(&mut h);
  assert!(said(&whole) == "Selection · tile 8, 4" && end > padlock.min.x, "{whole}, to {end}");
}

/// spec: vis.freeze
#[test]
fn held_still_the_cursor_and_the_selection_move_no_visual_and_a_padlock_moves_only_its_own() {
  let mut a = squares(&[VisId::Word, VisId::BitPlanes, VisId::Selection]);
  let tile = Lock::tile(545, 300);
  until(&mut a, VisId::Selection, tile);
  keys(&mut a, "fh");
  let before = held(&a);
  a.cursor = Some(OTHER);
  a.selected = Some(ghl::Rect::new(500, 280, 144, 88));
  steps(&mut a, 2);
  assert_eq!(held(&a), before, "the place is held as the moment is");
  // P K on a held panel: the cells it shows, and it goes on showing them as they were
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  assert_eq!(a.lock_of(VisId::Word), Some(WORD), "locked on what it shows, not on what the cursor is on");
  steps(&mut a, 2);
  assert_eq!(held(&a), before);
  // its padlock let go over other cells: the panel shows those, held at the first generation they
  // came at, and the others are as they were
  a.view = ViewState::centred(500, 400, Scale::Px(4));
  a.apply(Command::Panel(PanelCmd::AimBegin(vis(VisId::Word), egui::pos2(710.0, 90.0))));
  a.apply(Command::Panel(PanelCmd::AimTo(at_cell(&a, (500, 400)), true)));
  a.apply(Command::Panel(PanelCmd::AimEnd));
  let there = Lock::word(500, 400);
  assert_eq!(a.lock_of(VisId::Word), Some(there));
  wait(&mut a, Duration::from_secs(20), |a, _| shows(a, VisId::Word) == Some(there)).expect("the cells it was let go over");
  let g = a.session.status().generation;
  let aimed = held(&a);
  assert_eq!(aimed.iter().filter(|x| x.0 != VisId::Word).collect::<Vec<_>>(), before.iter().filter(|x| x.0 != VisId::Word).collect::<Vec<_>>());
  steps(&mut a, 3);
  assert_eq!(held(&a), aimed, "held from then on");
  assert_eq!(drawn(&a, VisId::Word).and_then(|d| d.got).map(|x| x.generation), Some(g));
  // opened: nothing changes until they are let go; then each follows as it does
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  steps(&mut a, 1);
  assert_eq!(held(&a), aimed);
  keys(&mut a, "fh");
  for (v, l) in [(VisId::Word, Lock::word(OTHER.0, OTHER.1)), (VisId::BitPlanes, Lock::word(OTHER.0, OTHER.1)), (VisId::Selection, Lock { x: 500, y: 280, w: 144, h: 88 })] {
    until(&mut a, v, l);
  }
}

/// spec: vis.freeze
#[test]
fn a_visual_opened_while_they_are_held_is_of_their_moment_or_of_the_first_that_comes_and_stays_so() {
  let mut a = squares(&[VisId::Word]);
  let g0 = a.session.status().generation;
  until(&mut a, VisId::Word, WORD);
  keys(&mut a, "fh");
  let before = held(&a);
  steps(&mut a, 4);
  // of the same data as one that is held: of the same generation as it
  open(&mut a, VisId::BitPlanes);
  tick(&mut a);
  let x = drawn(&a, VisId::BitPlanes).and_then(|d| d.got).expect("at once");
  assert_eq!((x.generation, shows(&a, VisId::BitPlanes)), (g0, Some(WORD)));
  // of others: the first that come, whole, and then held as well (at a size that draws where the rectangle lies)
  open(&mut a, VisId::Selection);
  place(&mut a, VisId::Selection, 1200.0, 500.0, VisId::Selection.info().steps[1]);
  let sel = |a: &App| drawn(a, VisId::Selection).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<CellsData>().cloned());
  wait(&mut a, Duration::from_secs(20), |a, _| sel(a).is_some_and(|d| d.sel.is_some() && d.locator.is_some())).expect("its cells and the universe about them");
  let first = held(&a);
  let at = sel(&a).unwrap().generation;
  assert!(at >= g0 + 4);
  steps(&mut a, 3);
  assert_eq!(held(&a), first);
  // closed and opened again, minimized and opened again: as it was
  for button in ["close", "min"] {
    a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), button)));
    steps(&mut a, 2);
    open(&mut a, VisId::Word);
    assert_eq!(a.layout.panel(vis(VisId::Word)).map(|p| p.shown), Some(Shown::Open));
    tick(&mut a);
    let now = held(&a);
    assert_eq!(now.iter().find(|x| x.0 == VisId::Word), before.iter().find(|x| x.0 == VisId::Word), "after {button}");
  }
  // in a window of its own, and docked again
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "undock")));
  a.apply(Command::Panel(PanelCmd::Window(vis(VisId::Word), vec(700.0, 500.0))));
  steps(&mut a, 1);
  let d = a.window_draw(vis(VisId::Word)).expect("drawn there");
  assert!(d.still && d.got.is_some_and(|g| g.generation == g0));
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "undock")));
  // every visual closed: they are held still, until F H
  keys(&mut a, "f0");
  assert!(a.visual_draws().is_empty());
  assert_eq!(a.switch("vis.hold"), Some(true));
  open(&mut a, VisId::Word);
  tick(&mut a);
  assert_eq!(drawn(&a, VisId::Word).and_then(|d| d.got).map(|x| x.generation), Some(g0));
  keys(&mut a, "fh");
  until(&mut a, VisId::Word, WORD);
}

/// spec: vis.freeze
#[test]
fn a_held_panel_made_larger_draws_what_it_has_and_let_go_what_its_size_wants() {
  let mut a = squares_on_cells(&[VisId::Word, VisId::Strips, VisId::Tiles]);
  keys(&mut a, "fh");
  let up = word_rows(1);
  assert_ne!(word_rows(3), up, "guard: a larger step has more rows");
  let (mut h, rs) = harness(a);
  for v in [VisId::Word, VisId::Strips, VisId::Tiles] {
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis(v), "max")));
    steps(&mut h.state_mut().app, 1);
    h.run_steps(2);
    let d = drawn(&h.state().app, v).expect("drawn");
    assert_eq!((d.step, d.got.as_ref().map(|g| g.generation)), (3, Some(2048)), "{}", v.name());
    prepare(&mut h, &rs);
    // every word it writes is inside it
    let words = written(&mut h, v, |pen, d| {
      ghl_ui::compose::vis::draw(pen, d);
      for (t, at, w) in pen.words.as_ref().unwrap() {
        assert!(d.rect.expand(1.0).contains(*at) && at.x + w <= d.rect.max.x + 1.0, "{}: “{t}” at {at:?}, {w} wide, in {:?}", d.id.name(), d.rect);
      }
    });
    assert!(words.contains("generation 2,048 · held still"), "{}: {words}", v.name());
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis(v), "max")));
  }
  let a = &mut h.state_mut().app;
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "max")));
  let rows = |a: &App| drawn(a, VisId::Word).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<WordData>().map(|w| w.up));
  assert_eq!(rows(a), Some(up));
  keys(a, "fh");
  wait(a, Duration::from_secs(20), |a, _| rows(a) == Some(word_rows(3))).expect("the rows of its size");
}

/// spec: vis.freeze
#[test]
fn another_pattern_lets_the_visuals_go_and_with_none_open_there_is_nothing_to_hold() {
  let mut a = squares(&[]);
  keys(&mut a, "fh");
  assert_eq!(a.switch("vis.hold"), Some(false));
  assert!(said(&a).contains("no visual is open"), "{}", said(&a));
  open(&mut a, VisId::Word);
  until(&mut a, VisId::Word, WORD);
  keys(&mut a, "fh");
  assert_eq!(a.switch("vis.hold"), Some(true));
  // read anew: the same cells again, and another universe
  a.apply(Command::value("file.open", &ghl_ui::patterns::counter().display().to_string()));
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.name.contains("counter") && a.message.is_none()).expect("the counter open");
  assert_eq!(a.switch("vis.hold"), Some(false), "what they were held on is gone");
  a.cursor = Some((10, 10));
  until(&mut a, VisId::Word, Lock::word(10, 10));
  steps(&mut a, 1);
  until(&mut a, VisId::Word, Lock::word(10, 10));
  // the screensaver has a universe of its own as well
  keys(&mut a, "fh");
  a.settings.screen.playlist = vec![ghl_ui::settings::Entry { pattern: "soup 128 B3/S23 5".into(), ..Default::default() }];
  a.start_saver(false);
  wait(&mut a, Duration::from_secs(20), |a, _| a.doc.soup.is_some() && a.saver.as_ref().is_some_and(|s| s.applied)).expect("the soup playing");
  assert_eq!(a.switch("vis.hold"), Some(false));
  a.stop_saver();
}

/// Lanes plays its dispatch a generation at a time: held, it stands at the one it had come to.
/// spec: vis.freeze
#[test]
fn lanes_held_stands_at_the_generation_of_its_dispatch() {
  let size = vec(1920.0, 1080.0);
  let (rs, hooks) = gpu_render_state();
  let mut engines = ghl::Config::default();
  engines.tuning.gpu.tile_shape = Some((2, 48, 16));
  engines.tuning.gpu.k12 = false;
  engines.tuning.gpu.variant_trials = false;
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines, settings: apart(size), hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. } | ghl::live::GpuState::Failed(_)))
    .expect("the GPU's kernels made, or refused");
  if let ghl::live::GpuState::Failed(why) = a.session.status().gpu {
    eprintln!("no GPU's engines here ({why}): skipped");
    return;
  }
  a.session.hold(Some(ghl::EngineKind::GpuSharedTile));
  a.apply(Command::value("run.step-n", "2048"));
  wait(&mut a, Duration::from_secs(120), |a, f| a.long.is_none() && f.generation == 2048).expect("stepped");
  a.cursor = Some((545, 300));
  open(&mut a, VisId::Lanes);
  place(&mut a, VisId::Lanes, 700.0, 80.0, VisId::Lanes.info().steps[1]);
  let data = |a: &App| drawn(a, VisId::Lanes).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<LanesData>().cloned().map(|d| (d, g.at)));
  // three generations into the dispatch as it plays
  wait(&mut a, Duration::from_secs(60), |a, _| data(a).is_some_and(|(d, at)| d.why.is_none() && d.shown(a.now - at, 6) == 3)).expect("a dispatch playing");
  keys(&mut a, "fh");
  let (mut h, rs2) = harness_on(a, rs);
  for _ in 0..40 {
    h.run_steps(1);
    let a = &h.state().app;
    let (d, at) = data(a).expect("held");
    assert_eq!((d.shown(a.now - at, 6), d.frames.len(), d.ran.len()), (3, 4, 3), "at the generation it had come to");
  }
  let t = foot(&mut h, VisId::Lanes);
  assert!(t.contains("· 3 of 16 · held still"), "{t}");
  let mark = h.state().app.stills();
  let (d, _) = data(&h.state().app).unwrap();
  let word = |n: u64| ghl_ui::app::values::group(n);
  assert_eq!(mark.iter().find(|m| m.panel == vis(VisId::Lanes)).and_then(|m| m.generation.clone()), Some(word(d.generation + 3)));
  // let go, it plays the dispatch it has now
  keys(&mut h.state_mut().app, "fh");
  h.run_steps(1);
  assert!(data(&h.state().app).unwrap().0.frames.len() > 4);
  drop((h, rs2));
}

/// The visuals held as they are drawn on the board: with their feet, on a plate without one
/// (Tiles, its head says the generation), on none (Selection, its key does), one of them locked,
/// one minimized; the universe three generations on.
/// spec: vis.freeze
#[test]
fn held_visuals_as_drawn() {
  let size = vec(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, ghl::EngineKind::Host);
  a.apply(Command::value("run.step-n", "2042"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2042).expect("stepped");
  hold(&mut a, ghl::EngineKind::HostCells);
  a.cursor = Some((545, 300));
  crate::common::opened_long_ago(&mut a);
  a.view = ViewState::centred(560, 300, Scale::Px(4));
  a.send_view();
  a.apply(Command::Panel(PanelCmd::Button(PanelId::Drawer, "close")));
  steps(&mut a, 3);
  for (v, x, y, size) in [
    (VisId::Word, 1452.0, 80.0, VisId::Word.info().steps[1]),
    (VisId::Strips, 1452.0, 390.0, vec(352.0, 300.0)),
    (VisId::Tiles, 400.0, 560.0, vec(288.0, 334.0)),
    (VisId::Selection, 1500.0, 720.0, vec(300.0, 260.0)),
    (VisId::Paths, 400.0, 940.0, VisId::Paths.info().steps[0]),
    (VisId::BitPlanes, 1000.0, 900.0, VisId::BitPlanes.info().steps[1]),
  ] {
    open(&mut a, v);
    place(&mut a, v, x, y, size);
  }
  until(&mut a, VisId::Word, WORD);
  until(&mut a, VisId::Selection, Lock::tile(545, 300));
  a.apply(Command::Panel(PanelCmd::Lock(vis(VisId::Word))));
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::BitPlanes), "min")));
  wait(&mut a, Duration::from_secs(20), |a, _| a.visual_draws().iter().all(|d| d.got.as_ref().is_some_and(|g| g.generation == 2045))).expect("all of one generation");
  keys(&mut a, "fh");
  steps(&mut a, 3);
  a.message = None;
  let (mut h, rs) = harness(a);
  away(&mut h);
  assert_eq!(drawn(&h.state().app, VisId::Tiles).map(|d| d.step), Some(DRAWN));
  h.run_steps(30);
  snapshot(&mut h, &rs, "vis_held");
}
