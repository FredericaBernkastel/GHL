//! A window with nobody at it (ui/spec.html, At rest). The loop of the frames' thread, its window left out, over the app in
//! every state a person leaves it in: over a universe that stands it comes to sleep, nobody wakes it, and what is on screen
//! then is what would be there however long one waited; and whatever there is a reason for is drawn. The loop's looks and its
//! wakes are the program's own ([`Looks`], [`Wakes`]). (The program itself, its threads' processor time: `tests/window.rs`.)

use std::{
  sync::Arc,
  time::{Duration, Instant},
};

use egui_kittest::kittest::Queryable;
use ghl::EngineKind;
use ghl_ui::app::saver::By;
use ghl_ui::{
  app::{
    light::{Display, LightStats},
    overlays::{BuiltOverlay, Ov},
    probe::Presented,
    rest::{Looks, Next, Renders, Wakes, Watched, ATTENTION, LONGEST, LOOK},
    scene::{Dynamic, Scene, Slot},
    visuals::Fetch,
    App, AppConfig, Command, PanelCmd,
  },
  board::{PanelId, VisBoard},
  keys::Key,
  vis::VisId,
};

use crate::common::{self, e2e::*, vis::*, *};

/// The frames' thread's loop over an app, with the window left out and the frames counted.
struct Loop {
  looks: Looks,
  wakes: Arc<Wakes>,
  /// the chrome egui built last: what is on screen of it
  built: Option<Arc<Scene>>,
  /// the time on the app's clock that nobody waited for here
  ahead: f64,
  frames: u32,
  looked: u32,
}

impl Loop {
  fn over(a: &App) -> Loop {
    // (one for a test: an app is told once whom to wake, and a test goes on with it in another loop)
    thread_local!(static WAKES: Arc<Wakes> = Arc::new(Wakes::default()));
    let wakes = WAKES.with(Arc::clone);
    let (w, f) = (wakes.clone(), wakes.clone());
    let _ = a.visuals.wake.set(Arc::new(move || w.kick("work that is over")));
    a.session.on_frame(Arc::new(move || f.published()));
    Loop { looks: Looks::default(), wakes, built: None, ahead: 0.0, frames: 0, looked: 0 }
  }

  /// The loop until it sleeps and nobody woke it for `still` seconds: the seconds till it slept, or what it last did where it
  /// is awake `most` seconds from now.
  fn asleep(&mut self, a: &mut App, most: f64, still: f64) -> Result<f64, String> {
    self.looks.woken(a.now);
    self.goes_on(a, most, still)
  }

  /// The same, of a thread nobody woke but who did (`Loop::hand`, the session, work that is over).
  fn goes_on(&mut self, a: &mut App, most: f64, still: f64) -> Result<f64, String> {
    let (t0, base) = (Instant::now(), a.now);
    let mut slept: Option<f64> = None;
    let mut meshes = false;
    loop {
      let now = base + t0.elapsed().as_secs_f64();
      a.tick(now);
      let (f, st) = a.frame();
      let says = a.dynamic(&f, &st);
      let look = self.looks.look(a, &st, f.seq, &says, Renders { meshes: std::mem::take(&mut meshes), ..Default::default() });
      // (the event loop's thread is told of a chrome that is to be built, and says when it is)
      if a.chrome_dirty || self.built.is_none() {
        self.built = Some(a.build());
        self.wakes.built();
        meshes = true;
      }
      if now - base > most {
        return Err(format!("{:?} for {}, {} frames and {} looks in {most} s; what runs in the background: {:?}", look.next, look.why(), self.frames, self.looked, st.background));
      }
      let most = match look.next {
        Next::Draw => {
          (self.frames, slept) = (self.frames + 1, None);
          self.looks.presented(f.seq, says);
          // (each frame is told the app, with what its drawing took and what it measured: none of that is a reason for the next)
          a.apply(Command::Presented(Presented { at: now, late_ms: 2.0, work_ms: 0.5, held_ms: 0.0, display_ms: 1.0, generation: f.generation, cause: None }));
          a.apply(Command::Stats(LightStats::default()));
          a.apply(Command::OverlayDrawn(Vec::new()));
          a.apply(Command::VisDrawn(Vec::new()));
          std::thread::sleep(Duration::from_millis(2));
          continue;
        }
        Next::Look => {
          (self.looked, slept) = (self.looked + 1, None);
          Duration::from_secs_f64(LOOK)
        }
        Next::Sleep => {
          let from = *slept.get_or_insert(now);
          if now - from >= still {
            return Ok(from - base);
          }
          Duration::from_secs_f64((from + still - now).max(0.001))
        }
      };
      let woken = self.wakes.sleep(Some(most));
      if woken.outside.is_some() {
        self.looks.woken(base + t0.elapsed().as_secs_f64());
        slept = None;
      }
    }
  }

  /// `secs` go by over a window that sleeps: nobody looks at the app.
  fn pass(&mut self, secs: f64) {
    self.ahead += secs;
  }

  /// A person's hand, after the time that went by: as the window's thread hands a command on.
  fn hand(&mut self, a: &mut App, c: Command) {
    let now = a.now + std::mem::take(&mut self.ahead);
    a.hand(now, c);
    self.wakes.kick("a command");
  }

  /// One look, and what is drawn for it if anything is: whether a frame was.
  fn draws(&mut self, a: &mut App) -> bool {
    let (f, st) = a.frame();
    let says = a.dynamic(&f, &st);
    let look = self.looks.look(a, &st, f.seq, &says, Renders::default());
    let draws = look.next == Next::Draw;
    if draws {
      self.looks.presented(f.seq, says);
    }
    if a.chrome_dirty {
      self.built = Some(a.build());
    }
    draws
  }
}

/// The app comes to rest within `most` seconds, and what is on screen then does not go out of date: looked at an hour later, no
/// frame is wanted, and the chrome and the readouts are what they were. (What is worked out beside it may be ready while it
/// sleeps, which wakes it: then it is to rest again.)
fn rests(a: &mut App, most: f64, what: &str) -> Loop {
  let mut l = Loop::over(a);
  for _ in 0..20 {
    let t = l.asleep(a, most, 0.3).unwrap_or_else(|why| panic!("{what}: awake after {most} s: {why}"));
    assert!(t >= ATTENTION, "guard: it was looked at for a while: {t} s");
    match later(a, &l) {
      Ok(()) => return l,
      // (somebody woke it meanwhile: it rests again)
      Err(_) if l.wakes.sleep(Some(Duration::ZERO)).outside.is_some() => {}
      Err(why) => panic!("{what}: {why}"),
    }
  }
  panic!("{what}: woken again and again");
}

/// Whether what is on screen, the chrome as egui built it last, is what would be there now, and a second, a minute and an hour
/// later.
fn later(a: &mut App, l: &Loop) -> Result<(), String> {
  let said: Dynamic = l.looks.said().cloned().expect("a frame was drawn");
  let before: Scene = (**l.built.as_ref().expect("the chrome was built")).clone();
  let t = a.now;
  // (how many frames were shown in the last second is told with each of them, and the last says that there are none)
  if said.counts_frames() {
    return Err(format!("it goes on saying how many frames there were: {:?}", said.slots.iter().filter(|(s, _)| s.counts()).collect::<Vec<_>>()));
  }
  a.probe.log.frames.clear();
  let dirty = a.chrome_dirty;
  a.tick(t);
  a.chrome_dirty = dirty || a.scene() != before;
  for later in [0.0, 1.0, 60.0, 3600.0] {
    if later > 0.0 {
      a.tick(t + later);
    }
    let (f, st) = a.frame();
    let (d, s) = (a.dynamic(&f, &st), a.stirs(&st, f.seq, f.seq));
    if s.draws(false) {
      let of = first_difference(&format!("{before:#?}"), &format!("{:#?}", a.scene()));
      return Err(format!("{later} s later a frame is wanted: {s:?}; in the chrome: {of}"));
    }
    let words = |d: &Dynamic| d.slots.iter().filter(|(s, _)| !s.of_frames()).cloned().collect::<Vec<_>>();
    if words(&said) != words(&d) {
      return Err(format!("the readouts {later} s later: {}", first_difference(&format!("{:#?}", words(&said)), &format!("{:#?}", words(&d)))));
    }
    if said.dial != d.dial || said.marks != d.marks {
      return Err(format!("the dial or the marks {later} s later: {}", first_difference(&format!("{said:#?}"), &format!("{d:#?}"))));
    }
    let now = a.scene();
    if before != now {
      return Err(format!("the chrome {later} s later: {}", first_difference(&format!("{before:#?}"), &format!("{now:#?}"))));
    }
  }
  Ok(())
}

/// The first line in which two descriptions differ, and what it stands in.
fn first_difference(a: &str, b: &str) -> String {
  let deep = |l: &str| l.len() - l.trim_start().len();
  let mut within: Vec<&str> = Vec::new();
  for (x, y) in a.lines().zip(b.lines()) {
    within.retain(|l| deep(l) < deep(x).min(deep(y)));
    if x != y {
      return format!("{}: {} against {}", within.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" "), x.trim(), y.trim());
    }
    within.push(x);
  }
  "their lengths".into()
}

/// spec: frame.rest
#[test]
fn a_universe_just_opened_comes_to_rest_and_so_does_one_stepped_by_hand() {
  for a in [&mut app_default(), &mut app_shipped(1600.0, 900.0), &mut app_with(golly("Turmites/Highway2074575.rle"))] {
    let name = a.doc.name.clone();
    rests(a, 30.0, &format!("{name}, just opened"));
    a.apply(Command::act("run.step"));
    let l = rests(a, 30.0, &format!("{name}, stepped"));
    assert!(l.frames > 0, "guard: the step was drawn");
  }
}

/// spec: frame.rest
#[test]
fn a_cell_cursor_a_selection_and_a_locked_panel_come_to_rest() {
  let mut a = app_shipped(1600.0, 900.0);
  a.apply(Command::act("view.cursor"));
  assert!(a.cursor.is_some(), "guard: a cell cursor is placed");
  rests(&mut a, 20.0, "a cell cursor");
  press(&mut a, Key::Right);
  a.apply(Command::KeyUp(Key::Right));
  rests(&mut a, 20.0, "the cursor a cell on");
  a.apply(Command::act("run.step"));
  rests(&mut a, 20.0, "a step under the cursor");
  a.apply(Command::act("vis.lock-all"));
  rests(&mut a, 20.0, "every panel locked");
  a.apply(Command::act("vis.hold"));
  rests(&mut a, 20.0, "every visual held still");
}

/// spec: frame.rest
#[test]
fn whatever_is_in_hand_over_a_universe_that_stands_it_comes_to_rest() {
  let mut a = app_shipped(1600.0, 900.0);
  a.apply(Command::act("edit.draw"));
  rests(&mut a, 20.0, "the pencil");
  press(&mut a, Key::Enter);
  a.apply(Command::KeyUp(Key::Enter));
  assert!(rests(&mut a, 20.0, "a cell drawn").frames > 0 && a.unsaved().is_some());
  a.apply(Command::act("edit.undo"));
  rests(&mut a, 20.0, "and taken back");
  a.apply(Command::act("edit.state"));
  rests(&mut a, 20.0, "the rule's states");
  press(&mut a, Key::Escape);
  press(&mut a, Key::Escape);
  a.apply(Command::act("edit.all"));
  rests(&mut a, 20.0, "a selection");
  a.apply(Command::act("edit.copy"));
  a.apply(Command::act("edit.turn-right"));
  rests(&mut a, 20.0, "turned, and copied");
  a.apply(Command::act("edit.paste"));
  a.apply(Command::Paste("x = 3, y = 1, rule = Hutton32b\n2IL!\n".into()));
  assert!(a.pattern_in_hand().is_some(), "guard: in hand");
  rests(&mut a, 20.0, "a pattern in hand");
  press(&mut a, Key::Enter);
  a.apply(Command::act("file.save"));
  assert!(a.palette.is_some(), "guard: a name is asked for");
  rests(&mut a, 20.0, "a name asked for");
  press(&mut a, Key::Escape);
  a.apply(Command::value("file.new", "B3/S23"));
  assert!(a.question.is_some(), "guard: a question");
  rests(&mut a, 20.0, "a question");
}

/// spec: frame.rest
#[test]
fn a_run_paused_comes_to_rest_whichever_engine_holds_the_state() {
  for k in [EngineKind::HostCells, EngineKind::Host] {
    let mut a = app_shipped(1600.0, 900.0);
    hold(&mut a, k);
    // (at full speed the recursion is at the end of the count in a moment)
    a.apply(Command::value("run.stride", "2^2"));
    a.apply(Command::act("run.play"));
    run_for(&mut a, 1.5);
    assert!(a.session.status().running, "guard: it plays");
    // (while it plays it does not sleep)
    let l = Loop::over(&a).asleep(&mut a, 1.0, 0.3);
    assert!(l.is_err(), "it slept over a run on {}", k.name());
    a.apply(Command::act("run.play"));
    wait(&mut a, Duration::from_secs(20), |a, _| !a.session.status().running).expect("paused");
    rests(&mut a, 30.0, &format!("paused on {}", k.name()));
  }
}

/// spec: frame.rest
#[test]
fn a_run_of_the_engines_racing_paused_comes_to_rest() {
  let mut a = app_shipped(1600.0, 900.0);
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  for k in 0..3 {
    run_for(&mut a, 1.0);
    a.apply(Command::act("run.play"));
    wait(&mut a, Duration::from_secs(20), |a, _| !a.session.status().running).expect("paused");
    rests(&mut a, 30.0, &format!("paused the {k}th time"));
    a.apply(Command::act("run.play"));
  }
}

/// spec: frame.rest
#[test]
fn a_run_on_the_gpu_paused_comes_to_rest_with_its_kernels_compiled() {
  let (_rs, hooks) = gpu_render_state();
  let size = vec(1600.0, 900.0);
  let mut a = App::new(ghl_ui::app::AppConfig { open: Some(hutton32("misc/squares.rle")), size, settings: settings(), hooks, ..Default::default() });
  // (asleep while the kernels are compiled? no: that is work with an end, whose line is in the readout)
  let compiling = matches!(a.session.status().gpu, ghl::live::GpuState::Compiling);
  rests(&mut a, 120.0, "opened with a GPU");
  let ghl::live::GpuState::Ready { .. } = a.session.status().gpu else {
    eprintln!("no GPU's engines here: {:?}", a.session.status().gpu);
    assert!(!matches!(a.session.status().gpu, ghl::live::GpuState::Compiling), "it rests while the kernels are compiled");
    return;
  };
  assert!(compiling, "guard: they were compiled while it was looked at");
  hold(&mut a, EngineKind::GpuSharedTile);
  a.apply(Command::act("run.max"));
  a.apply(Command::act("run.play"));
  run_for(&mut a, 2.0);
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(20), |a, _| !a.session.status().running).expect("paused");
  rests(&mut a, 40.0, "paused on the GPU's tiles");
}

/// Each board of visuals as shipped: over a universe just stepped, whose replays play once.
fn board_rests(d: usize) {
  let b = VisBoard::shipped()[d - 1].clone().expect("a board as shipped");
  let mut a = squares_on_cells(&[]);
  keys(&mut a, &format!("f{d}"));
  let open = a.open_visuals();
  let name = b.name.unwrap_or_default();
  assert!(!open.is_empty(), "guard: {name} opened its visuals");
  rests(&mut a, 40.0, &format!("the board {name}"));
  a.apply(Command::act("run.step"));
  let l = rests(&mut a, 40.0, &format!("the board {name}, stepped"));
  assert!(l.frames > 0, "guard: the step was drawn");
  // and what they show then is of the generation the universe stands at
  let g = a.session.status().generation;
  for v in open {
    let of = |f: Fetch| a.visuals.got.get(&f).map(|g| g.generation);
    // (the paper's logs are of no generation, and the machine's rates of none)
    if let Some(at) = a.fetch_of(v).filter(|f| !matches!(f, Fetch::Logs | Fetch::Rates)).and_then(of) {
      assert_eq!(at, g, "{} on the board {name}", v.name());
    }
  }
}

/// spec: frame.rest
#[test]
fn the_first_two_boards_of_visuals_come_to_rest() {
  board_rests(1);
  board_rests(2);
}

/// spec: frame.rest
#[test]
fn the_next_two_boards_of_visuals_come_to_rest() {
  board_rests(3);
  board_rests(4);
}

/// spec: frame.rest
#[test]
fn the_last_two_boards_of_visuals_come_to_rest() {
  board_rests(5);
  board_rests(6);
}

/// spec: frame.rest
#[test]
fn every_visual_comes_to_rest_and_every_one_as_the_paper_printed_it() {
  let mut a = squares_on_cells(&[]);
  // (four at a time: their threads beside the run work side by side)
  let all: Vec<VisId> = ghl_ui::vis::ALL.iter().map(|i| i.id).filter(|&v| a.vis_disabled(v).is_none()).collect();
  for four in all.chunks(4) {
    let names: Vec<&str> = four.iter().map(|v| v.name()).collect();
    for &v in four {
      open(&mut a, v);
    }
    rests(&mut a, 60.0, &names.join(", "));
    for &v in four {
      a.apply(Command::Panel(PanelCmd::Paper(common::vis::vis(v))));
    }
    rests(&mut a, 90.0, &format!("{} as printed", names.join(", ")));
    for &v in four {
      a.apply(Command::Panel(PanelCmd::Button(common::vis::vis(v), "close")));
    }
  }
}

/// spec: frame.rest
#[test]
fn what_is_drawn_over_the_cells_comes_to_rest() {
  let mut a = squares_on_cells(&[]);
  for ov in Ov::BUILT_IN {
    a.overlay_on(ov);
    a.apply(Command::act("run.step"));
    rests(&mut a, 40.0, &format!("{ov:?} over the cells"));
    a.overlay_off(ov);
  }
}

/// spec: frame.rest
#[test]
fn the_window_rests_under_an_open_menu_the_palette_the_settings_and_the_rules() {
  let mut a = app_shipped(1600.0, 900.0);
  // the pointer on a cell, on a panel, and gone
  let free = (0..90).flat_map(|y| (0..160).map(move |x| egui::pos2(x as f32 * 10.0 + 3.0, y as f32 * 10.0 + 3.0))).find(|&p| common::vis::free(&a, p)).expect("a place with nothing over the cells");
  let panel = a.layout.panels.iter().find(|p| p.id == PanelId::Readout).expect("the readout").rect.center();
  for (at, what) in [(Some(free), "on a cell"), (Some(panel), "on a panel"), (None, "gone")] {
    a.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(at, at == Some(free))));
    rests(&mut a, 20.0, &format!("the pointer {what}"));
  }
  a.apply(Command::act("keys.palette"));
  rests(&mut a, 20.0, "the palette");
  type_text(&mut a, "grid");
  rests(&mut a, 20.0, "words typed in the palette");
  press(&mut a, Key::Escape);
  a.settings_at(ghl_ui::app::pages::Section::Light);
  rests(&mut a, 20.0, "the settings");
  // on a display in HDR light runs along the wires of that page: for a while after a person's hand, and then no more
  a.apply(Command::Display(Display::hdr(1000.0, 280.0)));
  a.page_wired(None, true);
  press(&mut a, Key::Down);
  let mut l = Loop::over(&a);
  let t = l.asleep(&mut a, 20.0, 0.3).expect("the settings with light in their wires");
  assert!((11.0..14.0).contains(&t) && l.frames > 500, "twelve seconds of it: {t} s, {} frames", l.frames);
  a.page_wired(None, false);
  press(&mut a, Key::Up);
  assert!(Loop::over(&a).asleep(&mut a, 20.0, 0.3).expect("no wire of the page drawn") < 3.0);
  press(&mut a, Key::Escape);
  a.apply(Command::act("rules.open"));
  rests(&mut a, 60.0, "the Rules window");
}

/// The Rules window with its list alone, with a rule's page and no room for the circuit's picture, and with the picture. What it does not show it
/// does not wait for.
/// spec: frame.rest, rules.open
#[test]
fn the_rules_window_rests_at_every_size_whatever_it_has_no_room_for() {
  let window = egui::vec2(2560.0, 1440.0);
  let [list, page, whole] = *PanelId::Rules.steps() else { panic!("guard: its three steps") };
  for (step, size, net) in [(0, list, (0, 0)), (1, page, (0, 0)), (2, whole, (0, 0)), (2, whole, (640, 240))] {
    // (it opens at the pattern's rule, which has a circuit)
    let mut a = app_shipped(window.x, window.y);
    a.settings.board.panel_mut(PanelId::Rules).place = ghl_ui::board::Place::of(egui::Rect::from_min_size(egui::pos2(200.0, 200.0), size), window);
    a.apply(Command::act("rules.open"));
    // (as the window drawn tells it)
    a.apply(Command::Rules(ghl_ui::app::rules_window::RulesCmd::Room(40, net)));
    wait(&mut a, Duration::from_secs(120), |a, _| a.rules_ready(false)).expect("read");
    rests(&mut a, 15.0, &format!("the Rules window of {size:?}, its circuit on {net:?}"));
    let there = a.layout.there();
    let b = there.iter().find(|b| b.id == PanelId::Rules).expect("open");
    assert_eq!(b.step, step, "guard: the window's step at {size:?}");
    assert_eq!(a.rules.page.picture.is_some(), net.0 > 0, "guard: its circuit is drawn where it has room");
  }
}

/// spec: frame.rest
#[test]
fn a_key_held_wakes_it_and_one_let_go_of_elsewhere_does_not_go_on() {
  let mut a = app_sized(1600.0, 900.0);
  rests(&mut a, 20.0, "just opened");
  press(&mut a, Key::Right);
  assert!(Loop::over(&a).asleep(&mut a, 2.5, 0.3).is_err(), "an arrow held pans for as long as it is held");
  // (the window lost the focus: nobody will say that the arrow was let go of)
  a.apply(Command::KeysUp);
  let before = a.view;
  rests(&mut a, 20.0, "the focus lost with an arrow held");
  assert_eq!(a.view, before, "and the view stays");
}

/// spec: frame.rest
#[test]
fn a_result_that_comes_late_is_drawn_and_then_it_rests() {
  // a visual whose data are worked out beside the run come after the frame they were asked in
  let mut a = squares(&[]);
  rests(&mut a, 30.0, "before");
  let seq = a.session.frame().seq;
  open(&mut a, VisId::Network);
  let mut l = rests(&mut a, 30.0, "Network opened");
  assert!(a.shown_of(VisId::Network).0.is_some(), "guard: its data came");
  let drawn = a.visuals.got.news();
  assert_eq!(a.visuals.news_drawn, drawn, "and were drawn (frame {seq} on)");
  // and data that come while it sleeps are drawn though no frame of the session's comes with them
  let g = a.visuals.got[&ghl_ui::app::visuals::Fetch::Word].clone();
  a.visuals.got.insert(ghl_ui::app::visuals::Fetch::Word, g);
  let frames = l.frames;
  l.asleep(&mut a, 20.0, 0.3).expect("asleep again");
  assert!(l.frames > frames, "new data are drawn");
}

/// The longest replays there are, over a universe that stands: Epoch's of as many dispatches as are replayed at all, and Lanes'
/// at its slowest. Each plays to its end, and the window sleeps over the end of it.
/// spec: frame.rest
#[test]
fn a_replay_plays_once_and_to_its_end() {
  let (_rs, hooks) = gpu_render_state();
  let size = vec(1600.0, 900.0);
  let mut s = apart(size);
  s.vis.set(VisId::Lanes, &ghl_ui::vis_set::SPEED, ghl_ui::vis_set::SPEED_LEAST);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, settings: s, hooks, ..Default::default() });
  wait(&mut a, Duration::from_secs(120), |a, _| !matches!(a.session.status().gpu, ghl::live::GpuState::Compiling)).expect("the GPU's kernels");
  if !matches!(a.session.status().gpu, ghl::live::GpuState::Ready { .. }) {
    eprintln!("no GPU's engines here");
    return;
  }
  hold(&mut a, EngineKind::GpuSharedTile);
  open(&mut a, VisId::Lanes);
  a.overlay_on(Ov::Epoch);
  a.apply(Command::value("run.step-n", "20000"));
  wait(&mut a, Duration::from_secs(60), |a, _| a.long.is_none() && a.session.status().pending_steps == 0).expect("stepped");
  let base = a.now;
  let slept = base + Loop::over(&a).asleep(&mut a, LONGEST + 60.0, 0.3).unwrap_or_else(|w| panic!("Lanes and Epoch: {w}"));
  // (from when what is replayed came: the graphics card may have other work before that)
  let came = a.visuals.got[&Fetch::Lanes].at.max(base);
  assert!(slept - came < LONGEST + 1.5 * ATTENTION, "it came {:.2} s in, and played for {:.2} s", came - base, slept - came);
  let f = a.session.frame();
  let rec = f.layers.iter().find_map(|l| l.data::<ghl_ui::app::vis_epoch::EpochRecord>()).expect("the epoch over the cells");
  assert!(rec.recorded() >= 32, "guard: a long replay: {} dispatches", rec.recorded());
  assert_eq!(a.epoch_shown(rec), None, "the whole epoch, at its end");
  let g = a.visuals.got[&Fetch::Lanes].clone();
  let d = g.data.downcast_ref::<ghl_ui::app::vis_lanes::LanesData>().expect("Lanes' dispatch");
  let last = d.shown(f64::MAX / 4.0, 1);
  assert!(last > 0, "guard: a dispatch of some generations");
  assert_eq!(d.shown(a.now - g.at, ghl_ui::vis_set::SPEED_LEAST), last, "its last generation");
}

/// The picture at rest is the picture an hour later, pixel for pixel: nothing on it was cut short on its way.
/// spec: frame.rest
#[test]
fn the_picture_at_rest_is_the_picture_an_hour_later() {
  let mut a = squares_on_cells(&[]);
  keys(&mut a, "f1");
  a.apply(Command::act("run.step"));
  let mut l = Loop::over(&a);
  let (mut h, rs) = harness(a);
  // egui's builds, and none asked for by egui itself in the end
  h.run_steps(8);
  l.asleep(&mut h.state_mut().app, 40.0, 0.3).expect("asleep");
  h.run_steps(4);
  prepare(&mut h, &rs);
  let at_rest = drawn_again(&h, &rs);
  let app = &mut h.state_mut().app;
  let t = app.now;
  app.tick(t + 3600.0);
  prepare_after(&mut h, &rs, false);
  let later = drawn_again(&h, &rs);
  let off = at_rest.pixels().zip(later.pixels()).filter(|(a, b)| a != b).count();
  assert_eq!(off, 0, "pixels that are others an hour later");
}

/// What of the chrome egui draws asks for no build in the end either: a menu open, the palette, the settings, the Rules window, a
/// control's tip under a pointer that rests.
/// spec: frame.rest
#[test]
fn egui_asks_for_no_build_once_everything_stands() {
  let (mut h, _rs) = harness(app_shipped(1920.0, 1080.0));
  let quiet = |h: &mut H, what: &str| {
    // (kittest's steps are a quarter of a second each)
    let mut last = Vec::new();
    for _ in 0..24 {
      h.run_steps(1);
      last.push(h.output().viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |o| o.repaint_delay));
      if last.len() >= 4 && last[last.len() - 4..].iter().all(|d| *d > Duration::from_secs(3600)) {
        return;
      }
    }
    panic!("{what}: egui goes on asking to be built again: {last:?}");
  };
  quiet(&mut h, "the board as shipped");
  let gear = h.state().app.layout.panels.iter().find(|p| p.id == PanelId::Readout).expect("the readout").rect.center();
  hover(&mut h, gear);
  quiet(&mut h, "the pointer on the readout");
  for label in ["Play or pause", "Tiles and strips: off"] {
    let at = h.get_by_role_and_label(egui::Role::Button, label).rect().center();
    hover(&mut h, at);
    quiet(&mut h, &format!("the pointer on {label}, its tip shown"));
  }
  let nowhere = (0..200).map(|i| egui::pos2(10.0 * i as f32, 540.0)).find(|&p| common::vis::free(&h.state().app, p)).expect("a place with nothing over the cells");
  hover(&mut h, nowhere);
  quiet(&mut h, "the pointer on a cell");
  for (what, open) in [
    ("the palette", Command::act("keys.palette")),
    ("the keys", Command::act("keys.help")),
    ("the Rules window", Command::act("rules.open")),
  ] {
    apply(&mut h, open);
    quiet(&mut h, what);
    apply(&mut h, Command::Key(ghl_ui::keys::Press::plain(Key::Escape)));
  }
  h.state_mut().app.settings_at(ghl_ui::app::pages::Section::Light);
  quiet(&mut h, "the settings");
}

/// The chrome has nothing in it that follows from how many frames there were: built for that, it would be a frame more, and that one another.
/// spec: frame.rest
#[test]
fn no_number_of_frames_has_the_chrome_built_again() {
  let mut a = app_shipped(2560.0, 1440.0);
  for id in PanelId::ALL.into_iter().filter(|p| !matches!(p, PanelId::Rules | PanelId::Settings)) {
    a.apply(Command::Panel(PanelCmd::Open(id)));
  }
  rests(&mut a, 30.0, "every panel open");
  let open = |a: &App, id: PanelId| a.layout.panels.iter().any(|b| b.id == id && b.seen());
  assert!([PanelId::Dial, PanelId::Frames, PanelId::Engines, PanelId::Readout].iter().all(|p| open(&a, *p)), "guard: those that tell of frames");
  a.chrome_dirty = false;
  let (before, t) = (a.scene(), a.now);
  let mut told = std::collections::BTreeSet::new();
  let mut at = 0.0;
  // one a second, ten, two at once, and as many as the fastest display takes
  for (n, apart) in [(3, 1.0), (20, 0.1), (2, 0.002), (2, 0.0001), (600, 0.002), (1500, 0.001)] {
    for _ in 0..n {
      at += apart;
      a.apply(Command::Presented(Presented { at: t + at, late_ms: 0.1, work_ms: 0.3, held_ms: 0.0, display_ms: 1.0, generation: 0, cause: None }));
      a.tick(t + at);
      told.insert(a.frame_stats().shown_rate.round() as u64);
      assert!(!a.chrome_dirty, "{n} frames {apart} s apart: {}", first_difference(&format!("{before:#?}"), &format!("{:#?}", a.scene())));
    }
    at += 1.5;
  }
  assert!(told.contains(&1) && told.iter().any(|f| *f >= 1000), "guard: of one digit up to four: {told:?}");
}

/// Every reason there is a frame for, one at a time: with everything drawn there is none, the thing is done, and there is.
/// spec: frame.rest
#[test]
fn whatever_there_is_to_draw_is_drawn() {
  let mut a = squares_on_cells(&[]);
  open(&mut a, VisId::Network);
  let mut l = Loop::over(&a);
  type Done = (&'static str, fn(&mut App, &mut Loop));
  let all: [Done; 8] = [
    ("a frame of the session's", |a, _| {
      a.session.step(1);
      let seq = a.session.frame().seq;
      let t = Instant::now();
      while a.session.frame().seq == seq && t.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(1));
      }
    }),
    ("a chrome that is to be built", |a, _| a.chrome_dirty = true),
    ("the cell under the pointer", |a, _| {
      let at = (0..90).flat_map(|y| (0..160).map(move |x| egui::pos2(x as f32 * 10.0 + 3.0, y as f32 * 10.0 + 3.0))).find(|&p| common::vis::free(a, p)).expect("a place over the cells");
      a.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(Some(at), true)));
      a.chrome_dirty = false;
    }),
    ("data of a visual", |a, _| {
      let g = a.visuals.got[&Fetch::Word].clone();
      a.visuals.got.insert(Fetch::Word, g);
    }),
    // (on a display without the light for a glow, the sparks' alone)
    ("the glow of what changed", |a, _| {
      a.settings.light.sparks = true;
      a.changed_at.1 = a.now;
    }),
    ("the name of a key", |a, _| a.key_shown = Some(("Play or pause".into(), a.now))),
    ("a cell cursor", |a, _| a.cursor = Some((3, 4))),
    ("the readouts, a moment after somebody came", |a, l| {
      l.looks.woken(a.now);
      a.rewinds += 1;
      a.doc.name = "another.rle".into();
    }),
  ];
  for (what, done) in all {
    // everything of before drawn, and let go of
    a.key_shown = None;
    a.changed_at.1 = 0.0;
    l.asleep(&mut a, 30.0, 0.3).unwrap_or_else(|w| panic!("before {what}: {w}"));
    assert!(!l.draws(&mut a), "before {what}: nothing is left to draw");
    done(&mut a, &mut l);
    if !what.starts_with("the readouts") {
      assert!(l.draws(&mut a), "{what}: a frame is drawn for it");
      continue;
    }
    // (what the readouts say is the reason alone while somebody is there: the file's name stands in one)
    a.chrome_dirty = false;
    let (f, st) = a.frame();
    let says = a.dynamic(&f, &st);
    if l.looks.said().is_some_and(|s| s.differs(&says)) {
      assert!(l.draws(&mut a), "{what}: a frame is drawn for them");
    }
  }
  // an arrow held is every frame there can be, until it is let go of
  l.asleep(&mut a, 30.0, 0.3).expect("asleep");
  press(&mut a, Key::Right);
  for k in 0..40 {
    a.tick(a.now + 0.01);
    assert!(l.draws(&mut a), "look {k} with an arrow held");
  }
  a.apply(Command::KeysUp);
  // what the renderer has under way, which the app knows nothing of
  l.asleep(&mut a, 30.0, 0.3).expect("asleep");
  let (f, st) = a.frame();
  let says = a.dynamic(&f, &st);
  let none = Renders::default();
  assert_eq!(l.looks.look(&mut a, &st, f.seq, &says, none).next, Next::Sleep);
  for r in [Renders { meshes: true, ..none }, Renders { sending: true, ..none }, Renders { falling: true, ..none }, Renders { shot: true, ..none }, Renders { halo: true, ..none }] {
    assert_eq!(l.looks.look(&mut a, &st, f.seq, &says, r).next, Next::Draw, "{r:?}");
    // the frame drawn for it is owed until it is on screen: the window may have given nothing to draw it into
    assert_eq!(l.looks.look(&mut a, &st, f.seq, &says, none).next, Next::Draw, "{r:?}, and the frame was never shown");
    l.looks.presented(f.seq, says.clone());
    assert_eq!(l.looks.look(&mut a, &st, f.seq, &says, none).next, Next::Sleep, "{r:?}, and it was");
  }
  // another window size, or another device: everything again
  l.looks.forget();
  assert_eq!(l.looks.look(&mut a, &st, f.seq, &says, none).next, Next::Draw);
}

/// The frames' thread asleep is woken by whoever has something for it, and a panel's window by the bell; a wake that comes between
/// a look and the wait is not lost.
/// spec: frame.rest
#[test]
fn a_thread_asleep_is_woken_by_each() {
  let w = Arc::new(Wakes::default());
  std::thread::scope(|s| {
    let t = s.spawn(|| w.sleep(None).outside);
    std::thread::sleep(Duration::from_millis(20));
    assert!(!t.is_finished(), "nobody woke it");
    w.kick("a frame of the session's");
    assert_eq!(t.join().expect("woken"), Some("a frame of the session's"));
    let t = s.spawn(|| w.sleep(None).outside);
    std::thread::sleep(Duration::from_millis(20));
    w.built();
    assert_eq!(t.join().expect("woken"), None, "a build of egui's comes from nobody outside");
    let t = s.spawn(|| w.listen(0));
    std::thread::sleep(Duration::from_millis(20));
    assert!(!t.is_finished(), "nobody rang");
    w.ring();
    assert_eq!(t.join().expect("rung"), 1);
    assert_eq!(w.listen(0), 1, "one that was busy meanwhile has heard it too");
  });
}

/// A timing run's watch lets one be that rests over a run that has come to its end, however long that is. One whose universe stands for
/// another reason, or that owes a frame and gives none, is no timing.
/// spec: frame.stopped, frame.rest
#[test]
fn a_timing_run_at_its_end_is_let_be_and_one_that_stopped_or_owes_a_frame_is_not() {
  let w = Arc::new(Wakes::default());
  let mut seen = Watched::from(1.0, 5);
  // (a thread takes its time to go to sleep on a busy machine, and one that nobody wakes, the test having failed, is not waited for for ever)
  const MOST: Duration = Duration::from_secs(20);
  let asleep = || std::thread::sleep(Duration::from_millis(300));
  assert_eq!(seen.stuck(4.0, 5, &w), 3.0, "neither a frame nor a rest");
  assert_eq!(seen.stuck(5.0, 6, &w), 0.0, "a frame");
  assert_eq!(seen.stuck(7.0, 6, &w), 2.0, "and none since");
  std::thread::scope(|s| {
    let t = s.spawn(|| w.rest(Some(MOST), true));
    asleep();
    assert_eq!([60.0, 3600.0].map(|now| seen.stuck(now, 6, &w)), [0.0; 2], "at its last generation, for an hour");
    w.kick("a key");
    t.join().expect("woken");
    assert_eq!(seen.stuck(3605.0, 6, &w), 5.0, "woken it owes a frame again");
    let t = s.spawn(|| w.rest(Some(MOST), false));
    asleep();
    assert_eq!(seen.stuck(3611.0, 6, &w), 11.0, "paused by a key, or its engines' thread gone");
    w.kick("a key");
    t.join().expect("woken");
    let t = s.spawn(|| w.sleep(Some(MOST)));
    asleep();
    assert_eq!(seen.stuck(3612.0, 6, &w), 12.0, "nothing to draw into");
    w.kick("the end");
    t.join().expect("woken");
  });
}

/// What lasts keeps the window looking, till its end and no longer.
/// spec: frame.rest
#[test]
fn what_goes_on_is_looked_at_till_it_is_over() {
  let mut a = squares_on_cells(&[]);
  let lasts = |a: &App| {
    let (f, st) = a.frame();
    a.stirs(&st, f.seq, f.seq).lasts()
  };
  let mut l = Loop::over(&a);
  l.asleep(&mut a, 30.0, 0.3).expect("asleep");
  assert!(!lasts(&a), "guard: nothing goes on");
  // a run, and steps asked for
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(10), |a, _| a.session.status().running).expect("playing");
  assert!(lasts(&a), "a run");
  a.apply(Command::act("run.play"));
  wait(&mut a, Duration::from_secs(10), |a, _| !a.session.status().running).expect("paused");
  a.apply(Command::value("run.step-n", &(1u64 << 40).to_string()));
  wait(&mut a, Duration::from_secs(10), |a, _| a.session.status().pending_steps > 0).expect("stepping");
  assert!(lasts(&a), "a step of many");
  press(&mut a, Key::Escape);
  a.session.pause();
  wait(&mut a, Duration::from_secs(10), |a, _| a.session.status().pending_steps == 0).expect("stopped");
  l.asleep(&mut a, 30.0, 0.3).expect("asleep");
  // the screensaver
  a.start_saver(By::Hand);
  assert!(lasts(&a), "the screensaver");
  a.stop_saver();
  l.asleep(&mut a, 60.0, 0.3).expect("asleep after the screensaver");
  // what the engines have in the background, by what of it goes on
  use ghl::Activity;
  let since = Instant::now();
  let (f, st) = a.frame();
  let with = |b: Vec<Activity>, st: &ghl::live::Status| a.stirs(&ghl::live::Status { background: b, ..st.clone() }, f.seq, f.seq).lasts();
  let racing = || Activity::Racing { since, stayed_with: EngineKind::Host, challengers: vec![EngineKind::HostCells] };
  for b in [racing(), Activity::Reclaiming { since, turns: 3 }, Activity::CompilingKernels { since, gates: None }] {
    assert!(with(vec![b.clone()], &st), "{b:?} comes to its end over a run that stopped");
  }
}

/// A run paused in the middle of a reclaim of the memo in parts: the session runs it to its end, and then the window rests.
/// spec: frame.rest
#[test]
fn a_run_paused_in_a_reclaim_comes_to_rest() {
  let mut s = settings();
  s.engines.host_memory_mb = Some(64);
  let mut a = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size: vec(1600.0, 900.0), engines: ghl::Config::cpu(), settings: s, ..Default::default() });
  let mut met = 0;
  for seed in 1..=6 {
    a.apply(Command::value("file.soup", &format!("1024 B3/S23 {seed}")));
    a.session.hold(Some(EngineKind::Host));
    a.apply(Command::act("run.max"));
    for k in 0..8 {
      a.apply(Command::act("run.play"));
      run_for(&mut a, 0.11 + 0.05 * k as f64);
      a.apply(Command::act("run.play"));
      wait(&mut a, Duration::from_secs(20), |a, _| !a.session.status().running).expect("paused");
      if a.session.status().background.iter().any(|b| matches!(b, ghl::Activity::Reclaiming { .. })) {
        met += 1;
        Loop::over(&a).asleep(&mut a, 30.0, 0.3).unwrap_or_else(|w| panic!("soup {seed}, pause {k}: {w}"));
        assert!(a.session.status().background.is_empty(), "the memory is given back");
      }
      if met == 3 {
        return;
      }
    }
  }
  eprintln!("{met} pauses met a reclaim");
}

/// The time that goes by while the window sleeps is nobody's: a key that wakes it is held from then on.
/// spec: frame.rest
#[test]
fn a_key_after_a_minute_at_rest_is_a_key_of_now() {
  for rest in [0.0, 2.0, 60.0, 7200.0] {
    let mut a = app_sized(1600.0, 900.0);
    let mut l = Loop::over(&a);
    l.asleep(&mut a, 20.0, 0.3).expect("asleep");
    let (w, x) = (a.viewport_px().0, a.view.x.c);
    let across = a.view.cells_across(w) as i64;
    l.pass(rest);
    l.hand(&mut a, Command::Key(ghl_ui::keys::Press::plain(Key::Right)));
    let tapped = a.view.x.c - x;
    assert!(tapped > 0 && tapped < across, "guard: a tap moves the view a little: {tapped} of {across}");
    a.tick(a.now + LOOK);
    l.hand(&mut a, Command::KeyUp(Key::Right));
    l.goes_on(&mut a, 20.0, 0.3).expect("asleep again");
    assert_eq!(a.view.x.c - x, tapped, "after {rest} s at rest a tap is a tap");
    // the cell cursor alike
    l.hand(&mut a, Command::act("view.cursor"));
    l.goes_on(&mut a, 20.0, 0.3).expect("asleep");
    let c = a.cursor.expect("placed");
    l.pass(rest);
    l.hand(&mut a, Command::Key(ghl_ui::keys::Press::plain(Key::Right)));
    a.tick(a.now + LOOK);
    l.hand(&mut a, Command::KeyUp(Key::Right));
    assert_eq!(a.cursor, Some((c.0 + 1, c.1)), "one cell on");
  }
  // what is told from now on: a soup's own time, the time played, a key's name in the clean view
  let mut a = app_sized(1600.0, 900.0);
  let mut l = Loop::over(&a);
  l.asleep(&mut a, 20.0, 0.3).expect("asleep");
  l.pass(600.0);
  l.hand(&mut a, Command::value("file.soup", "64 B3/S23 1"));
  let played = a.readings(ghl_ui::app::readings::Whose::Run).into_iter().find(|r| r.name == "Played").expect("a reading").value;
  assert_eq!(played, "0.0 s", "of the universe that is there now");
  l.asleep(&mut a, 20.0, 0.3).expect("asleep");
  l.pass(600.0);
  l.hand(&mut a, Command::act("run.play"));
  a.tick(a.now + 0.02);
  assert!(a.played < 1.0, "played {} s", a.played);
  l.hand(&mut a, Command::act("run.play"));
  l.hand(&mut a, Command::act("full.clean"));
  l.asleep(&mut a, 20.0, 0.3).expect("asleep");
  l.pass(5.0);
  l.hand(&mut a, Command::Key(ghl_ui::keys::Press::ch('.')));
  a.tick(a.now + LOOK);
  assert!(a.scene().key_shown.is_some(), "the key's name is shown");
}

/// The visuals of the session follow what a person does to a universe that stands: a step, a rewind, a hold.
/// spec: frame.rest
#[test]
fn the_sessions_visuals_follow_a_person_over_a_universe_that_stands() {
  let mut a = squares_on_cells(&[]);
  open(&mut a, VisId::Holder);
  let mut l = Loop::over(&a);
  l.asleep(&mut a, 30.0, 0.3).expect("asleep");
  let says = |a: &App, what: &str| {
    let g = drawn(a, VisId::Holder).and_then(|d| d.got).expect("its data");
    let d = g.data.downcast_ref::<ghl_ui::app::vis_race::SesData>().expect("the session's");
    let st = a.session.status();
    let last = d.now_point().expect("a point");
    assert_eq!((last.generation, last.holder, d.circuit.held), (st.generation, st.holder, st.held), "{what}");
  };
  says(&a, "at rest");
  for k in 0..3 {
    l.hand(&mut a, Command::act("run.step"));
    l.goes_on(&mut a, 30.0, 0.3).expect("asleep");
    says(&a, &format!("step {k}"));
  }
  l.hand(&mut a, Command::act("run.rewind"));
  l.goes_on(&mut a, 30.0, 0.3).expect("asleep");
  says(&a, "rewound");
  a.session.hold(Some(EngineKind::Host));
  l.wakes.kick("a hold");
  l.goes_on(&mut a, 30.0, 0.3).expect("asleep");
  says(&a, "held on the recursion");
  l.hand(&mut a, Command::act("run.step"));
  l.goes_on(&mut a, 30.0, 0.3).expect("asleep");
  says(&a, "and stepped");
}

/// A visual turned to the paper's and back again, or closed, while the paper's is being made: it is made, and nobody waits for it.
/// spec: frame.rest
#[test]
fn a_print_nobody_waits_for_keeps_nobody_awake() {
  for close in [false, true] {
    let mut a = squares_on_cells(&[]);
    let v = common::vis::vis(VisId::Network);
    open(&mut a, VisId::Network);
    let mut l = Loop::over(&a);
    l.asleep(&mut a, 30.0, 0.3).expect("asleep");
    l.hand(&mut a, Command::Panel(PanelCmd::Paper(v)));
    a.tick(a.now + 0.02);
    l.hand(&mut a, if close { Command::Panel(PanelCmd::Button(v, "close")) } else { Command::Panel(PanelCmd::Paper(v)) });
    l.goes_on(&mut a, 60.0, 0.5).unwrap_or_else(|w| panic!("closed {close}: {w}"));
  }
}

/// The engines' thread gone while the universe played, or took a long step: what they were at is over.
/// spec: frame.rest
#[test]
fn a_session_that_stopped_leaves_the_window_at_rest() {
  let failing = BuiltOverlay {
    name: "Fails at generation 3".into(),
    f: Arc::new(|u: &mut ghl::Universe, _: &ghl::live::View| {
      assert!(u.generation() < 3, "a fault of the overlay's own, at generation {}", u.generation());
      ghl::live::Layer::default()
    }),
  };
  for steps in [false, true] {
    let mut a = App::new(AppConfig { open: Some(scratch("stopped-at-rest.rle", GLIDER.as_bytes())), engines: ghl::Config::cpu(), settings: settings(), own_overlays: vec![failing.clone()], ..Default::default() });
    a.apply(Command::Overlay(Ov::Built(0)));
    a.apply(if steps { Command::value("run.step-n", "8") } else { Command::act("run.play") });
    wait(&mut a, Duration::from_secs(10), |a, _| a.stopped.is_some()).expect("the stop seen");
    Loop::over(&a).asleep(&mut a, 20.0, 0.3).unwrap_or_else(|w| panic!("stepping {steps}: {w}"));
    assert!(!a.frame().1.running && a.frame().1.pending_steps == 0, "nor does the dial show it running");
  }
}

/// What the instruments read as rows, at their largest, comes after the chrome was built, and their figures after the frame that stands: at rest the rows
/// laid out are those there are, and the figures drawn are of now, step after step; and after a run its charts end at none.
/// spec: frame.rest
#[test]
fn the_instruments_rows_and_their_charts_at_rest_are_of_now() {
  use ghl_ui::{
    app::readings::Whose,
    board::{Place, Shown},
  };
  let mut a = squares_on_cells(&[]);
  let window = a.size;
  for (id, x, w, h) in [(PanelId::Readout, 20.0, 460.0, 430.0), (PanelId::Engines, 500.0, 520.0, 560.0), (PanelId::Probe, 1040.0, 364.0, 530.0)] {
    let p = a.settings.board.panel_mut(id);
    (p.shown, p.place) = (Shown::Open, Place::of(egui::Rect::from_min_size(egui::pos2(x, 60.0), egui::vec2(w, h)), window));
    a.apply(Command::Panel(PanelCmd::Raise(id)));
  }
  let mut l = rests(&mut a, 30.0, "the instruments at their largest");
  let shows = a.scene().rows.iter().map(|r| (r.whose, r.rows.len() > 6)).collect::<Vec<_>>();
  assert_eq!(shows, [(Whose::Engines, true), (Whose::Cursor, true), (Whose::Run, true)], "guard: each has its rows");
  let tile = |a: &App| a.readings(Whose::Cursor).into_iter().map(|r| r.value).collect::<Vec<_>>();
  let mut others = 0;
  for k in 0..8 {
    let before = tile(&a);
    l.hand(&mut a, Command::act("run.step"));
    l.goes_on(&mut a, 30.0, 0.3).expect("asleep");
    others += (tile(&a) != before) as u32;
    assert_eq!(l.built.as_ref().expect("built").rows, a.scene().rows, "step {k}: the rows on screen are those there are");
    for r in a.readings(Whose::Cursor) {
      let drawn = l.looks.said().expect("a frame").get(Slot::Reading(Whose::Cursor, r.rank));
      assert_eq!(drawn, Some(r.value.as_str()), "step {k}: {}", r.name);
    }
  }
  assert_eq!(others, 8, "guard: they were read again after each step");
  a.apply(Command::act("run.max"));
  l.hand(&mut a, Command::act("run.play"));
  let _ = l.goes_on(&mut a, 1.4, 0.3);
  l.hand(&mut a, Command::act("run.play"));
  l.goes_on(&mut a, 30.0, 0.3).expect("asleep");
  let last = l.looks.said().cloned().expect("a frame");
  let now = a.dynamic(&a.session.frame(), &a.session.status());
  assert!(last.minutes.len() == 3 && last.minutes == now.minutes, "the charts on screen");
  assert!(last.minutes[0].marks.last().is_some_and(|m| m.0 == 0.0) && last.minutes[0].marks.iter().any(|m| m.0 > 0.0), "end at none");
  later(&mut a, &l).expect("and it stands");
}

/// The guard against flashing lets go two seconds after the last flash, and the readout says so no longer.
/// spec: frame.rest
#[test]
fn the_guard_against_flashing_is_waited_for() {
  let mut a = app_sized(1600.0, 900.0);
  let mut l = Loop::over(&a);
  l.asleep(&mut a, 20.0, 0.3).expect("asleep");
  let t = a.now;
  // a large area lit anew six times in a second, as the renderer's sums say it
  for k in 0..12 {
    a.tick(t + 0.09 * k as f64);
    a.apply(Command::Stats(LightStats { changed: if k % 2 == 0 { 0.9 } else { 0.0 }, mean: 0.0, scale: 1.0, empty: false }));
  }
  let says = |s: &Scene| s.readout.extras.iter().any(|e| e.contains("would flash"));
  assert!(says(&a.scene()), "guard: it is held");
  l.asleep(&mut a, 20.0, 0.3).expect("asleep");
  assert!(!says(l.built.as_ref().expect("built")), "on screen at rest");
  later(&mut a, &l).unwrap();
}

/// A window that loses the keyboard loses the hand on a panel with it, and the panel stays where it was brought.
/// spec: frame.rest
#[test]
fn a_panel_in_hand_as_the_focus_goes_is_let_go_of() {
  let mut a = app_shipped(1600.0, 900.0);
  let id = PanelId::Readout;
  let r = a.layout.panel(id).expect("open").rect;
  a.apply(Command::Panel(PanelCmd::Begin(id, ghl_ui::board::Edges::MOVE, r.min + egui::vec2(20.0, 10.0))));
  a.apply(Command::Panel(PanelCmd::To(r.min + egui::vec2(120.0, 60.0), ghl_ui::gesture::Snapping::Off)));
  assert!(a.drag.is_some(), "guard: in hand");
  let to = a.layout.panel(id).expect("open").rect;
  a.apply(Command::KeysUp);
  assert!(a.drag.is_none());
  assert_eq!(a.layout.panel(id).expect("open").rect, to);
  rests(&mut a, 20.0, "a panel let go of");
}
