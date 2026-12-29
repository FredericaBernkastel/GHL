//! Reading the marks of a visual, and picking what they stand for (ui/spec.html, Visuals, in
//! general: what every visual has): every mark drawn has a reading, its value is the engine's own,
//! the pointer and the arrows find it, and what is picked is marked wherever it is drawn.

use crate::common;

use std::time::Duration;

use common::{e2e::*, vis::*, *};
use egui::{pos2, vec2, Rect};
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    scene::{AwayMark, CellMark, MarkKind},
    visuals::VisDraw,
    App, Command, Focus, PanelCmd,
  },
  board::{Lock, PanelId},
  compose::vis::{
    self,
    marks::{Ask, Framed, Mark, Thing},
  },
  keys::{Dir, Key},
  vis::{VisId, DRAWN},
};

/// The visuals that are drawn, but those of a copy timed.
fn built() -> Vec<VisId> {
  ghl_ui::vis::ALL.iter().map(|i| i.id).filter(|&v| ghl_ui::app::visuals::fetches(v)).collect()
}

/// What a visual answers.
fn ask(h: &mut H, d: &VisDraw, ask: Ask) -> Option<Mark> {
  with_pen(h, |pen| vis::asked(pen, d, ask))
}

/// Every mark of a visual (of a map of many cells, some), and the marks drawn that none of them has:
/// what each is and where.
fn read_all(h: &mut H, d: &VisDraw) -> (Vec<Mark>, Vec<Rect>) {
  read_most(h, d, 4096)
}

fn read_most(h: &mut H, d: &VisDraw, most: usize) -> (Vec<Mark>, Vec<Rect>) {
  with_pen(h, |pen| {
    pen.ask_beside(most);
    pen.note_plain();
    vis::draw_body(pen, d);
    let marks = pen.answers();
    let plain = pen.plain_marks();
    // where a mark reads, a point at a time: a bar as tall as it is, a point of a chart as far as its
    // ring and its spark
    let r = d.rect.expand(40.0);
    let (w, hh) = (r.width() as usize + 1, r.height() as usize + 1);
    let mut read = vec![false; w * hh];
    for m in marks.iter().filter(|m| !m.reading.term) {
      let near = if matches!(m.framed, Framed::Point(_)) { 8.0 } else { 4.0 };
      let q = m.rect.expand(near).intersect(r);
      if !q.is_positive() {
        continue;
      }
      for y in (q.min.y - r.min.y) as usize..=((q.max.y - r.min.y) as usize).min(hh - 1) {
        for x in (q.min.x - r.min.x) as usize..=((q.max.x - r.min.x) as usize).min(w - 1) {
          read[y * w + x] = true;
        }
      }
    }
    let white = 0.5 / 1024.0;
    let ppp = pen.ppp;
    let missed = pen
      .quads()
      .iter()
      .enumerate()
      // (letters are not marks, and the ground under cells is wider than one)
      .filter(|(i, q)| !(q.extra[0] == 0.0 && q.uv[0] != white) && !plain.iter().any(|p| p.contains(i)))
      .map(|(_, q)| Rect::from_min_size(pos2(q.rect[0], q.rect[1]) / ppp, vec2(q.rect[2], q.rect[3]) / ppp))
      .filter(|q| {
        let c = q.center();
        !r.contains(c) || !read[(c.y - r.min.y) as usize * w + (c.x - r.min.x) as usize]
      })
      // (of a map of many thousand cells every so many are asked: some of them lie on it)
      .filter(|q| q.area() < 4096.0 || !marks.iter().any(|m| q.contains(m.rect.center())))
      .collect();
    (marks, missed)
  })
}

/// A visual as it is drawn at a step, in a panel of the step's least size, or as the main window's
/// drawing has it: from the data it has now.
fn at_step(d: &VisDraw, step: usize) -> VisDraw {
  let size = match step {
    DRAWN => match d.id {
      VisId::Tiles => vec2(288.0, 334.0),
      VisId::Selection => vec2(288.0, 256.0),
      _ => vec2(352.0, 300.0),
    },
    s => d.id.info().steps[s],
  };
  VisDraw { rect: Rect::from_min_size(pos2(100.0, 100.0), size), step, corner: None, head: 100.0 + size.x, ..d.clone() }
}

fn steps_of(v: VisId) -> Vec<usize> {
  (0..4).chain(v.drawn().map(|_| DRAWN)).collect()
}

/// A visual as it is drawn once its data have come, those of what it shows now.
fn settled(h: &mut H, v: VisId) -> VisDraw {
  wait(&mut h.state_mut().app, Duration::from_secs(20), |a, _| drawn(a, v).is_some_and(|d| d.got.is_some())).unwrap_or_else(|| panic!("{}'s data", v.name()));
  for _ in 0..4 {
    let a = &mut h.state_mut().app;
    a.session.settle();
    a.tick(a.now + 0.02);
  }
  drawn(&h.state().app, v).expect("drawn")
}

/// Every visual open over `h`'s universe whose data are there, at every step: everything it draws
/// that carries something has a reading, and every reading says something.
fn every_mark_reads(h: &mut H, what: &str, must: &[VisId]) {
  h.run_steps(3);
  let mut wrong: Vec<String> = Vec::new();
  for v in built() {
    if h.state().app.vis_disabled(v).is_some() {
      assert!(!must.contains(&v), "{what}: {} cannot be opened", v.name());
      continue;
    }
    open(&mut h.state_mut().app, v);
    // (as large as shows the most of it: its data are those of its last step)
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "max")));
    let d = settled(h, v);
    for step in steps_of(v) {
      let d = at_step(&d, step);
      let at = format!("{what}: {} at step {step}", v.name());
      let (marks, missed) = read_all(h, &d);
      if !missed.is_empty() {
        wrong.push(format!("{at}: {} marks drawn have no reading, as at {:?}", missed.len(), &missed[..missed.len().min(6)]));
      }
      if must.contains(&v) && marks.iter().all(|m| m.reading.term) {
        wrong.push(format!("{at}: nothing in it reads"));
      }
      if let Ok(dir) = std::env::var("MARKS_OUT") {
        // (for a person to read: some of what each says)
        let mut seen: Vec<String> = Vec::new();
        let k = marks.len().div_ceil(400).max(1);
        for m in marks.iter().step_by(k) {
          seen.push(format!("{:?}\t{}", m.thing, m.reading.text()));
        }
        std::fs::write(std::path::Path::new(&dir).join(format!("{what} {} {step}.txt", v.name())), seen.join("\n")).expect("written");
      }
      for m in &marks {
        let r = &m.reading;
        let words = [Some(&r.value), Some(&r.name), r.against.as_ref()];
        for w in words.into_iter().flatten() {
          assert!(!w.trim().is_empty() && !w.contains("  ") && !w.contains("NaN") && !w.contains("inf ") && w.trim() == w, "{at}: \"{w}\" in {r:?}");
        }
        assert!(m.rect.is_finite(), "{at}: {m:?}");
      }
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "close")));
  }
  assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn vis_id(v: VisId) -> PanelId {
  PanelId::Vis(v)
}

const OF_THE_WORD: [VisId; 6] = [VisId::Network, VisId::GateRows, VisId::Word, VisId::BitPlanes, VisId::Paths, VisId::TableLoads];

/// spec: vis.hover
#[test]
fn every_mark_drawn_of_the_squares_on_plain_cells_reads_its_value() {
  let (mut h, _rs) = harness(squares_on_cells(&[]));
  let must = [&OF_THE_WORD[..], &[VisId::Gate, VisId::WireShare, VisId::Strips, VisId::Tiles, VisId::Selection, VisId::Holder, VisId::Film]].concat();
  every_mark_reads(&mut h, "the squares", &must);
}

/// spec: vis.hover
#[test]
fn every_mark_drawn_of_a_soup_of_life_and_of_a_turmite_reads_its_value() {
  let size = vec2(1920.0, 1080.0);
  let mut a = App::new(ghl_ui::app::AppConfig { size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("file.soup", "256 B3/S23 7"));
  hold(&mut a, ghl::EngineKind::HostCells);
  a.apply(Command::value("run.step-n", "64"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 64).expect("stepped");
  a.cursor = Some((120, 100));
  let (mut h, _rs) = harness(a);
  every_mark_reads(&mut h, "Life", &OF_THE_WORD);

  let mut a = app_with(golly("Turmites/Highway2074575.rle"));
  hold(&mut a, ghl::EngineKind::Host);
  a.apply(Command::value("run.step-n", "3000"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 3000).expect("stepped");
  hold(&mut a, ghl::EngineKind::HostCells);
  for g in 3001..=3003 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |_, f| f.generation == g).expect("stepped");
  }
  let bb = a.session.with(|u| u.bounding_box()).unwrap();
  a.cursor = Some((bb.x + bb.w as i64 / 2, bb.y + bb.h as i64 / 2));
  let (mut h, _rs) = harness(a);
  every_mark_reads(&mut h, "a turmite", &[VisId::Events, VisId::Word]);
}

// ---- the pointer ----------------------------------------------------------------------------------

/// The middle of what a visual draws for a thing, by its own marks.
fn mark_of(h: &mut H, v: VisId, t: Thing) -> Mark {
  let d = drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} is drawn", v.name()));
  let all = read_all(h, &d).0;
  all.into_iter().find(|m| m.thing == Some(t) && m.framed == Framed::Box).unwrap_or_else(|| panic!("{} draws {t:?}", v.name()))
}

fn read(h: &H) -> Option<(VisId, Mark)> {
  h.state().app.marks.read.as_ref().map(|r| (r.vis, r.mark.clone()))
}

/// spec: vis.hover
#[test]
fn the_pointer_over_a_cell_of_word_reads_its_state_in_a_tip_at_it() {
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 300.0, vec2(860.0, 480.0));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let states = cells(&h.state().app, WORD);
  let i = states.iter().position(|&s| s != 0).expect("a live cell in the word");
  let m = mark_of(&mut h, VisId::Word, Thing::Cell(WORD.x + i as i64, WORD.y));
  hover(&mut h, m.rect.center());
  let (v, got) = read(&h).expect("a mark is read");
  assert_eq!((v, got.thing), (VisId::Word, m.thing));
  assert_eq!(got.reading.value, format!("state {}", states[i]));
  assert_eq!(got.reading.name, format!("cell x {}, y 300", WORD.x + i as i64));
  // for a reader of the screen, the same words; and no other visual, nor the head, reads
  h.get_by_label(&got.reading.text());
  picture(&mut h, &rs, "vis_read_word");
  let r = h.state().app.layout.panel(vis(VisId::Word)).unwrap().rect;
  hover(&mut h, pos2(r.max.x - 200.0, r.min.y + 20.0));
  assert_eq!(read(&h), None, "in its head there is none");
  assert!(h.query_by_label(&got.reading.text()).is_none());
  // off the panel, and off the window
  hover(&mut h, m.rect.center());
  assert!(read(&h).is_some());
  hover(&mut h, pos2(300.0, 900.0));
  assert_eq!(read(&h), None);
  hover(&mut h, m.rect.center());
  h.event(egui::Event::PointerGone);
  h.run_steps(2);
  assert_eq!(read(&h), None);
}

/// The number a reading's words begin with.
fn number(t: &str) -> u64 {
  t.chars().take_while(|c| c.is_ascii_digit() || *c == ',').filter(|c| *c != ',').collect::<String>().parse().unwrap_or_else(|_| panic!("a number: {t}"))
}

/// A visual at a step, and all it reads.
fn all_at(h: &mut H, v: VisId, step: usize) -> Vec<Mark> {
  let d = drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} is drawn", v.name()));
  read_most(h, &at_step(&d, step), usize::MAX).0.into_iter().filter(|m| !m.reading.term).collect()
}

/// spec: vis.hover
#[test]
fn what_the_marks_read_is_what_the_engine_has() {
  let v = [VisId::Word, VisId::GateRows, VisId::BitPlanes, VisId::Paths, VisId::TableLoads, VisId::Tiles, VisId::Strips, VisId::Selection];
  let (mut h, _rs) = harness(squares_on_cells(&v));
  h.run_steps(3);
  // the engine's own answers: the word and its next generation, the cells about it, the tiles
  let w = h.state().app.session.with(|u| u.word(WORD.x, WORD.y));
  let tiles = h.state().app.session.with(|u| u.cell_tiles(ghl::Rect::new(-4096, -4096, 1 << 14, 1 << 14)));
  let at = |i: usize| Thing::Cell(WORD.x + i as i64, WORD.y);
  let state = |s: u8| if s == 0 { "state 0, empty".to_string() } else { format!("state {s}") };

  // Word: a cell now, and one generation on
  let marks = all_at(&mut h, VisId::Word, 2);
  for i in 0..32 {
    let of: Vec<&Mark> = marks.iter().filter(|m| m.thing == Some(at(i))).collect();
    assert_eq!(of[0].reading.value, state(w.cells[i]), "cell {i} now");
    assert_eq!(of[1].reading.value, state(w.next[i]), "cell {i} one generation on");
    let against = of[0].reading.against.clone().expect("what it is weighed against");
    assert_eq!(against, if w.cells[i] == w.next[i] { "the same one generation on".to_string() } else { format!("state {} one generation on", w.next[i]) });
  }

  // Gate rows: an input's bit is a plane of the cell's state, an output's one of the next state's
  let app = &h.state().app;
  let net = app.visuals.nets.named(app.doc.rule.name()).expect("the rule's network");
  let marks = all_at(&mut h, VisId::GateRows, 2);
  // (its last row where it has two: an output stands among the gates and again at the end)
  let bits = |s: usize| -> Vec<u8> {
    let v: Vec<u8> = marks.iter().filter(|m| m.thing == Some(Thing::Gate(s))).map(|m| (m.reading.value == "1") as u8).collect();
    assert!(v.len() == 32 || v.len() == 64 && v[..32] == v[32..], "signal {s}: {} bits", v.len());
    v[v.len() - 32..].to_vec()
  };
  for k in 0..net.out.len() {
    let c = net.names.iter().position(|n| *n == format!("c{k}")).expect("the cell's own plane");
    assert_eq!(bits(c), w.cells.iter().map(|s| s >> k & 1).collect::<Vec<_>>(), "plane {k} of the cells");
    assert_eq!(bits(net.out[k]), w.next.iter().map(|s| s >> k & 1).collect::<Vec<_>>(), "plane {k} of the next generation");
  }
  // and the planes themselves
  let marks = all_at(&mut h, VisId::BitPlanes, 1);
  for i in 0..32 {
    let of: Vec<&Mark> = marks.iter().filter(|m| m.thing == Some(at(i))).collect();
    let v = of[1..].iter().enumerate().fold(0u8, |v, (k, m)| v | ((m.reading.value == "1") as u8) << k);
    assert_eq!((of[0].reading.value.clone(), v), (state(w.cells[i]), w.cells[i]), "cell {i} plane by plane");
  }

  // Paths: how many cells take each state's path; the table's loads: each cell's entry
  let marks = all_at(&mut h, VisId::Paths, 2);
  for s in 0..32u8 {
    let n = w.cells.iter().filter(|c| **c == s).count();
    let m = marks.iter().find(|m| m.reading.name == format!("the kernel's path for state {s}")).unwrap_or_else(|| panic!("state {s}'s path"));
    assert_eq!(
      m.reading.value,
      match n {
        0 => "no cell takes it".to_string(),
        1 => "1 cell takes it".to_string(),
        n => format!("{n} cells take it"),
      }
    );
  }
  let entries = w.entries.clone().expect("a table");
  let marks = all_at(&mut h, VisId::TableLoads, 2);
  for (i, &e) in entries.iter().enumerate() {
    let m = marks.iter().find(|m| m.thing == Some(at(i)) && m.reading.value.starts_with("entry ")).unwrap_or_else(|| panic!("cell {i}'s load"));
    assert_eq!(number(&m.reading.value[6..]), e, "cell {i}");
    assert_eq!(m.reading.against, Some(format!("on cache line {}, page {}", ghl_ui::app::values::group(e >> 6), ghl_ui::app::values::group(e >> 12))));
  }

  // Tiles: a tile's live cells, counted in the universe, and its strips as it reports them
  let marks = all_at(&mut h, VisId::Tiles, 2);
  assert!(tiles.len() > 40, "guard: plain cells hold the squares: {}", tiles.len());
  for t in &tiles {
    let m = marks.iter().find(|m| m.thing == Some(Thing::Tile(t.x, t.y))).unwrap_or_else(|| panic!("the tile at {}, {}", t.x, t.y));
    let live = cells(&h.state().app, ghl_ui::board::Lock::tile(t.x, t.y)).iter().filter(|c| **c != 0).count() as u64;
    assert_eq!(number(&m.reading.value), live, "the tile at {}, {}", t.x, t.y);
    let want = t.stepped.map_or("asleep: no strip stepped".to_string(), |(n, c)| format!("{} strips stepped, {} changed", (n & 0xFFFF).count_ones(), c.count_ones()));
    assert!(m.reading.name.ends_with(&want), "{:?}: {want}", m.reading);
  }
  // Strips: the newest bar is the sum of theirs
  let sum: u32 = tiles.iter().filter_map(|t| t.stepped).map(|s| (s.0 & 0xFFFF).count_ones()).sum();
  let marks = all_at(&mut h, VisId::Strips, 0);
  let newest = marks.iter().filter(|m| m.reading.value.ends_with("strips stepped")).max_by(|a, b| a.rect.min.x.total_cmp(&b.rect.min.x)).expect("a bar");
  assert_eq!(number(&newest.reading.value), sum as u64);
  // Selection: its live cells by state, as many as there are in the tile under the cursor
  let tile = ghl_ui::board::Lock::tile(545, 300);
  let of = cells(&h.state().app, tile);
  let marks = all_at(&mut h, VisId::Selection, 3);
  let live = of.iter().filter(|c| **c != 0).count();
  for s in 1..32u8 {
    let n = of.iter().filter(|c| **c == s).count();
    let bar = marks.iter().find(|m| m.reading.name == format!("in state {s}"));
    assert_eq!(bar.map_or(0, |m| number(&m.reading.value)), n as u64, "cells in state {s}");
    if let Some(m) = bar {
      assert_eq!(m.reading.against, Some(format!("of the {} live: {:.1} %", ghl_ui::app::values::group(live as u64), 100.0 * n as f64 / live as f64)));
    }
  }
}

/// spec: vis.hover
#[test]
fn a_reading_is_of_the_data_drawn_moves_on_with_them_and_asks_nothing_while_they_stand() {
  let (mut h, _rs) = harness(squares(&[VisId::Word]));
  h.run_steps(3);
  // a cell of the word that changes in the next generation
  let w = h.state().app.session.with(|u| u.word(WORD.x, WORD.y));
  let i = (0..32).find(|&i| w.cells[i] != w.next[i]).expect("a cell that changes");
  let cell = Thing::Cell(WORD.x + i as i64, WORD.y);
  let m = mark_of(&mut h, VisId::Word, cell);
  hover(&mut h, m.rect.center());
  assert_eq!(read(&h).expect("read").1.reading.value, format!("state {}", w.cells[i]));
  // it stands: the drawing is asked no more, however long
  let asks = h.state().app.marks.asks;
  h.run_steps(20);
  assert_eq!(h.state().app.marks.asks, asks, "a reading that stands asks nothing");
  // a generation on: read anew, with no move of the pointer
  h.state_mut().app.apply(Command::act("run.step"));
  until(&mut h.state_mut().app, VisId::Word, WORD);
  h.run_steps(2);
  let (_, m) = read(&h).expect("read");
  assert_eq!((m.thing, m.reading.value), (Some(cell), format!("state {}", w.next[i])));
  assert!(h.state().app.marks.asks > asks);
}

/// A picture of the window with nothing in it of this machine's time: what the engines do beside the
/// run, and its spinner, left out.
fn picture(h: &mut H, rs: &egui_wgpu::RenderState, name: &str) {
  use ghl_ui::app::scene::Slot;
  crate::common::opened_long_ago(&mut h.state_mut().app);
  h.state_mut().pinned = vec![(Slot::Background, String::new()), (Slot::Spin, String::new())];
  pin_fetches(&mut h.state_mut().app);
  snapshot(h, rs, name);
}

// ---- the keys -------------------------------------------------------------------------------------

fn focus(h: &mut H, v: VisId) {
  h.state_mut().app.apply(Command::Panel(PanelCmd::Focus(vis(v))));
  h.run_steps(1);
}

fn key(h: &mut H, k: Key) {
  press(&mut h.state_mut().app, k);
  h.run_steps(1);
}

/// spec: vis.hover
/// spec: vis.cross
#[test]
fn the_arrows_go_from_mark_to_mark_of_the_visual_with_the_focus_and_enter_picks() {
  let mut a = squares(&[VisId::Word]);
  a.cursor = None;
  place(&mut a, VisId::Word, 700.0, 300.0, vec2(860.0, 480.0));
  wait(&mut a, Duration::from_secs(10), |a, _| shows(a, VisId::Word).is_some()).expect("a word followed");
  let (mut h, _rs) = harness(a);
  away(&mut h);
  // with the focus on the universe the arrows are the view's
  let view = h.state().app.view;
  h.state_mut().app.focus = Focus::Universe;
  h.state_mut().app.apply(Command::Key(ghl_ui::keys::Press::plain(Key::Right)));
  h.state_mut().app.apply(Command::KeyUp(Key::Right));
  h.run_steps(2);
  assert!(h.state().app.view != view && read(&h).is_none());
  // on the visual: in from the left, then along
  focus(&mut h, VisId::Word);
  assert_eq!(read(&h), None, "nothing is read before an arrow");
  key(&mut h, Key::Right);
  let (_, first) = read(&h).expect("the first mark from the left");
  assert!(h.state().app.marks.read.as_ref().unwrap().keys);
  // (up as far as it goes, the row above the word now, and down into the word's own)
  let mut m = first;
  for _ in 0..60 {
    key(&mut h, Key::Up);
    let next = read(&h).expect("a mark").1;
    if next.rect == m.rect {
      break;
    }
    m = next;
  }
  key(&mut h, Key::Down);
  m = read(&h).expect("a mark").1;
  let Some(Thing::Cell(x, y)) = m.thing else { panic!("a cell of the word: {m:?}") };
  for (k, dx, dy) in [(Key::Right, 1, 0), (Key::Right, 1, 0), (Key::Down, 0, 1), (Key::Left, -1, 0), (Key::Up, 0, -1)] {
    let Some(Thing::Cell(x, y)) = read(&h).expect("a mark").1.thing else { panic!("a cell") };
    key(&mut h, k);
    assert_eq!(read(&h).expect("a mark").1.thing, Some(Thing::Cell(x + dx, y + dy)), "{k:?}");
  }
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 1, y)));
  // with Shift, each mark along in its turn: down the column of cells, then the next
  press_mods(&mut h.state_mut().app, Key::Right, ghl_ui::keys::Mods { shift: true, ..ghl_ui::keys::Mods::NONE });
  h.run_steps(1);
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 1, y + 1)));
  press_mods(&mut h.state_mut().app, Key::Left, ghl_ui::keys::Mods { shift: true, ..ghl_ui::keys::Mods::NONE });
  h.run_steps(1);
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 1, y)));
  // held, an arrow goes on as Windows repeats it
  h.state_mut().app.apply(Command::Key(ghl_ui::keys::Press { repeat: true, ..ghl_ui::keys::Press::plain(Key::Right) }));
  h.run_steps(1);
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 2, y)));
  // Enter picks it: the viewport's cursor is on that cell, and the same word goes on being shown
  key(&mut h, Key::Enter);
  assert_eq!(h.state().app.cursor, Some((x + 2, y)));
  h.run_steps(3);
  assert_eq!(read(&h).expect("still read").1.thing, Some(Thing::Cell(x + 2, y)));
  // the pointer, moved onto another mark, has it; an arrow then goes on from there
  let other = mark_of(&mut h, VisId::Word, Thing::Cell(x + 9, y));
  hover(&mut h, other.rect.center());
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 9, y)));
  assert!(!h.state().app.marks.read.as_ref().unwrap().keys);
  key(&mut h, Key::Left);
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 8, y)));
  // and with the pointer away, the visual's own cursor is what is read
  h.event(egui::Event::PointerGone);
  h.run_steps(2);
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 8, y)));
  // another panel with the focus: nothing of this one is read; back, its cursor is where it was
  h.state_mut().app.apply(Command::Panel(PanelCmd::Focus(PanelId::Drawer)));
  h.run_steps(1);
  assert_eq!(read(&h), None);
  focus(&mut h, VisId::Word);
  assert_eq!(read(&h).unwrap().1.thing, Some(Thing::Cell(x + 8, y)));
  // Esc puts the cursor away, then lets go of the cell picked
  key(&mut h, Key::Escape);
  assert_eq!((read(&h), h.state().app.cursor), (None, Some((x + 2, y))));
  key(&mut h, Key::Escape);
  assert_eq!(h.state().app.cursor, None);
  // Enter with nothing read says so
  key(&mut h, Key::Enter);
  let s = said(&h.state().app);
  assert!(s.contains("Nothing picked") && s.contains("Word"), "{s}");
}

/// spec: vis.hover
#[test]
fn every_mark_of_every_visual_has_its_turn_and_the_plain_arrows_reach_most() {
  let (mut h, _rs) = harness(squares_on_cells(&[]));
  h.run_steps(3);
  let mut wrong = Vec::new();
  for v in built() {
    if h.state().app.vis_disabled(v).is_some() || v == VisId::RunLengths {
      continue;
    }
    open(&mut h.state_mut().app, v);
    let d = settled(&mut h, v);
    for step in steps_of(v) {
      let d = at_step(&d, step);
      let marks: Vec<Mark> = read_all(&mut h, &d).0.into_iter().filter(|m| m.framed != Framed::Line).collect();
      let groups: std::collections::BTreeSet<usize> = marks.iter().filter(|m| !m.reading.term).map(|m| m.group).collect();
      // each group's first mark is the next after the place just before it, one way and the other
      // (level with it along the way, a hair beside)
      for g in &groups {
        let m = marks.iter().find(|m| m.group == *g).unwrap();
        for (dir, by) in [(Dir::Right, vec2(0.0, -0.02)), (Dir::Left, vec2(0.0, 0.02)), (Dir::Down, vec2(-0.02, 0.0)), (Dir::Up, vec2(0.02, 0.0))] {
          let got = ask(&mut h, &d, Ask::Turn { from: m.rect.translate(by), group: None, dir });
          let same = got.as_ref().is_some_and(|n| (n.rect.center() - m.rect.center()).length() < 0.1);
          if !same {
            wrong.push(format!("{} at step {step}: {:?} at {:?} has no turn {dir:?}: {:?}", v.name(), m.reading.value, m.rect, got.map(|n| (n.reading.value, n.rect))));
          }
        }
      }
      // the plain arrows: from outside, on each side; then from marks of every group reached
      let mut reached: std::collections::BTreeSet<usize> = Default::default();
      let mut todo: Vec<usize> = Vec::new();
      let dirs = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];
      for dir in dirs {
        match ask(&mut h, &d, Ask::Next { from: ghl_ui::app::marks::entry(d.rect, dir), group: None, dir }) {
          Some(m) => todo.push(m.group),
          None if !marks.is_empty() => wrong.push(format!(
            "{} at step {step}: {dir:?} finds nothing to read from {:?}: {:?}",
            v.name(),
            ghl_ui::app::marks::entry(d.rect, dir),
            marks.iter().map(|m| m.rect).step_by(marks.len().div_ceil(9)).collect::<Vec<_>>()
          )),
          None => {}
        }
      }
      while let Some(g) = todo.pop() {
        if !reached.insert(g) || groups.is_subset(&reached) {
          continue;
        }
        let of: Vec<Rect> = marks.iter().filter(|m| m.group == g).map(|m| m.rect).collect();
        let k = of.len().div_ceil(24).max(1);
        for r in of.iter().step_by(k).chain(of.last()) {
          for dir in dirs {
            if let Some(m) = ask(&mut h, &d, Ask::Next { from: *r, group: Some(g), dir }).filter(|m| !reached.contains(&m.group)) {
              todo.push(m.group);
            }
          }
        }
      }
      let left = groups.difference(&reached).count();
      if left * 3 > groups.len() * 2 {
        wrong.push(format!("{} at step {step}: the arrows alone leave {left} of {} groups", v.name(), groups.len()));
      }
    }
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "close")));
  }
  assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---- one selection, shared ------------------------------------------------------------------------

/// Where a visual has a cell, by the lattices it keeps for the marks drawn over it.
fn has_cell(h: &mut H, v: VisId, r: ghl::Rect) -> Vec<Rect> {
  let d = drawn(&h.state().app, v).unwrap_or_else(|| panic!("{} is drawn", v.name()));
  with_pen(h, |pen| {
    vis::draw_body(pen, &d);
    pen.cells_at.iter().filter_map(|c| c.of(r)).collect()
  })
}

/// The marks the viewport draws for the visuals.
fn viewport(h: &H) -> (Vec<CellMark>, Vec<AwayMark>) {
  let a = &h.state().app;
  (a.cell_marks(), a.away_marks())
}

/// The pixels a rectangle of cells covers in the window, as a mark of them does.
fn on_window(a: &App, r: ghl::Rect) -> [f32; 4] {
  let (p, q) = (at_cell(a, (r.x, r.y)), at_cell(a, (r.x + r.w as i64 - 1, r.y + r.h as i64 - 1)));
  let half = 0.5 / a.view.scale.cells_per_px() as f32 / a.scale;
  [p.x - half, p.y - half, q.x + half, q.y + half]
}

fn near(m: &CellMark, r: [f32; 4]) -> bool {
  [m.x0, m.y0, m.x1, m.y1].iter().zip(r).all(|(a, b)| (a - b).abs() <= 1.0)
}

/// The frames of what is selected, which the viewport has over the cells.
fn frames(h: &H) -> Vec<[f32; 4]> {
  marks(&h.state().app).frames.iter().map(|m| [m.x0, m.y0, m.x1, m.y1]).collect()
}

/// spec: vis.cross
#[test]
fn a_tile_picked_in_tiles_is_marked_in_the_viewport_and_shown_by_selection_and_again_is_gone_to() {
  let mut a = squares_on_cells(&[VisId::Tiles, VisId::Selection]);
  place(&mut a, VisId::Tiles, 640.0, 640.0, vec2(460.0, 420.0));
  place(&mut a, VisId::Selection, 1300.0, 640.0, vec2(460.0, 420.0));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  // a tile whose dot stands alone, other than the cursor's
  let d = drawn(&h.state().app, VisId::Tiles).expect("drawn");
  let marks = read_all(&mut h, &d).0;
  let dots: Vec<&Mark> = marks.iter().filter(|m| matches!(m.thing, Some(Thing::Tile(..))) && m.framed == Framed::Box).collect();
  let alone = |m: &Mark| dots.iter().filter(|o| (o.rect.center() - m.rect.center()).length() < 14.0).count() == 1;
  let m = (*dots.iter().find(|m| alone(m) && m.thing != Some(Thing::Tile(512, 256))).expect("a dot by itself")).clone();
  let Some(Thing::Tile(x, y)) = m.thing else { unreachable!() };
  // read first: the tile is framed in the viewport while the pointer is on its dot, and by Selection's
  // locator where that has it
  hover(&mut h, m.rect.center());
  let r = ghl::Rect::new(x, y, 64, 64);
  let want = on_window(&h.state().app, r);
  assert!(viewport(&h).0.iter().any(|k| k.kind == MarkKind::Read && near(k, want)), "{:?} for {want:?}", viewport(&h).0);
  assert_eq!(drawn(&h.state().app, VisId::Selection).unwrap().over.linked, Some(r));
  assert_eq!(h.state().app.selected, None, "nothing is picked by reading");
  // a click picks it
  click_at(&mut h, m.rect.center());
  assert_eq!(h.state().app.selected, Some(r));
  assert_eq!(h.state().app.focus, Focus::Panel(vis(VisId::Tiles)), "and gives the visual the focus");
  until(&mut h.state_mut().app, VisId::Selection, Lock::tile(x, y));
  hover(&mut h, pos2(300.0, 1000.0));
  let framed = frames(&h);
  assert!(framed.len() == 1 && framed[0].iter().zip(want).all(|(a, b)| (a - b).abs() <= 1.0), "{framed:?} for {want:?}");
  let over = drawn(&h.state().app, VisId::Tiles).unwrap();
  assert!(over.picks.has(Thing::Tile(x, y)) && over.over.picked == Some(r));
  assert_eq!(viewport(&h).1, vec![], "in view, nothing points to it");
  // (the head's buttons go a moment after the pointer left)
  run_for(&mut h.state_mut().app, 0.4);
  picture(&mut h, &rs, "vis_picked_tile");
  // out of view, a mark at the edge points to it
  let a = &mut h.state_mut().app;
  a.view.pan_px(-9000.0, 0.0);
  a.send_view();
  let away = h.state().app.away_marks();
  let k = away.iter().find(|k| k.kind == MarkKind::Selected).expect("a mark that points to it");
  assert!(k.dir[0].abs() > 0.95 && k.words == format!("tile {}, {}", x / 64, y / 64), "{k:?}");
  assert_eq!(frames(&h), Vec::<[f32; 4]>::new());
  // picked again, the viewport goes to it, at the scale it had
  let scale = h.state().app.view.scale;
  h.run_steps(2);
  click_at(&mut h, m.rect.center());
  let a = &h.state().app;
  assert_eq!((a.view.scale, a.selected), (scale, Some(r)));
  let c = at_cell(a, (x + 32, y + 32));
  assert!((c - pos2(960.0, 540.0)).length() < 40.0, "in the middle of the window: {c:?}");
  assert_eq!(a.away_marks().iter().filter(|k| k.kind == MarkKind::Selected).count(), 0);
  // the pointer gone, nothing is read: the click left no cursor of the visual's; but an arrow goes on
  // from the mark it was on
  h.event(egui::Event::PointerGone);
  h.run_steps(2);
  assert_eq!(read(&h), None);
  key(&mut h, Key::Up);
  assert!(read(&h).is_some_and(|(_, n)| n.rect.center().y < m.rect.center().y && (n.rect.center().x - m.rect.center().x).abs() < 60.0), "{:?}", read(&h));
  // Esc: the visual's cursor, then the tile
  key(&mut h, Key::Escape);
  assert_eq!((read(&h), h.state().app.selected), (None, Some(r)));
  key(&mut h, Key::Escape);
  assert_eq!(h.state().app.selected, None);
  assert_eq!(frames(&h), Vec::<[f32; 4]>::new());
}

/// spec: vis.cross
/// spec: visrule.gate
#[test]
fn a_gate_picked_in_the_network_is_the_one_every_visual_marks_and_gate_draws() {
  let mut a = squares(&[VisId::GateRows]);
  open(&mut a, VisId::Network);
  open(&mut a, VisId::Gate);
  place(&mut a, VisId::Network, 640.0, 60.0, VisId::Network.info().steps[1]);
  place(&mut a, VisId::GateRows, 640.0, 360.0, vec2(460.0, 420.0));
  place(&mut a, VisId::Gate, 1200.0, 360.0, vec2(460.0, 420.0));
  wait(&mut a, Duration::from_secs(20), |a, _| [VisId::Network, VisId::GateRows, VisId::Gate].iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  let shown = |a: &App| drawn(a, VisId::Gate).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<ghl_ui::vis::ViewData>().map(|d| (d.gate, d.count()))).expect("Gate's data");
  let own = shown(&a);
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let g = own.0 + 40;
  let m = mark_of(&mut h, VisId::Network, Thing::Gate(g));
  click_at(&mut h, m.rect.center());
  assert_eq!(h.state().app.picks().gate, Some(g));
  // Gate evaluates that one, as the network does every word of the cells in view
  wait(&mut h.state_mut().app, Duration::from_secs(10), |a, _| shown(a).0 == g).expect("the gate picked");
  let (_, n) = shown(&h.state().app);
  let share = mark_words(&mut h, VisId::Gate);
  assert!(share.contains(&ghl_ui::app::values::group(n)), "{share}");
  // and it is framed in the network and in the rows
  for v in [VisId::Network, VisId::GateRows] {
    assert!(drawn(&h.state().app, v).unwrap().picks.has(Thing::Gate(g)), "{}", v.name());
  }
  hover(&mut h, pos2(300.0, 1000.0));
  // (the panels the pointer was over keep their buttons for 0.3 s: the picture is of after that, whenever it left each)
  h.run_steps(24);
  assert!([VisId::Network, VisId::GateRows, VisId::Gate].iter().all(|&v| !h.state().app.buttons_shown(PanelId::Vis(v))), "no panel's buttons with the pointer away");
  picture(&mut h, &rs, "vis_picked_gate");
  // picked again it is let go: Gate goes back to the one it chose itself
  click_at(&mut h, m.rect.center());
  assert_eq!(h.state().app.picks().gate, None);
  wait(&mut h.state_mut().app, Duration::from_secs(10), |a, _| shown(a) == own).expect("its own");
  // a rule changed has another network: a gate picked is let go with it
  click_at(&mut h, m.rect.center());
  assert_eq!(h.state().app.picks().gate, Some(g));
  h.state_mut().app.apply(Command::value("file.rule", "Hutton32b"));
  assert_eq!(h.state().app.doc.rule.name(), "Hutton32b", "{}", said(&h.state().app));
  assert_eq!(h.state().app.picks().gate, None);
}

/// What a visual writes, on a line.
fn mark_words(h: &mut H, v: VisId) -> String {
  written(h, v, vis::draw_body).replace(" | ", " ")
}

/// spec: vis.cross
#[test]
fn the_cell_under_the_viewports_cursor_is_marked_in_every_visual_that_shows_it() {
  let of = [VisId::Word, VisId::BitPlanes, VisId::Selection];
  let mut a = squares_on_cells(&of);
  open(&mut a, VisId::Network);
  open(&mut a, VisId::Gate);
  place(&mut a, VisId::Network, 640.0, 740.0, VisId::Network.info().steps[1]);
  place(&mut a, VisId::Gate, 1480.0, 700.0, vec2(420.0, 340.0));
  let all = [&of[..], &[VisId::Network, VisId::Gate]].concat();
  wait(&mut a, Duration::from_secs(20), |a, _| all.iter().all(|&v| drawn(a, v).is_some_and(|d| d.got.is_some()))).expect("their data");
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  // the cell cursor's: in each where its own mark of that cell is
  let cell = (545, 300);
  for v in all {
    let d = drawn(&h.state().app, v).unwrap();
    assert_eq!(d.over.cursor, Some(cell), "{}", v.name());
    let at = has_cell(&mut h, v, ghl::Rect::new(cell.0, cell.1, 1, 1));
    assert!(!at.is_empty(), "{} shows it", v.name());
    // (where it has marks of single cells)
    let own: Vec<Rect> = read_most(&mut h, &d, usize::MAX)
      .0
      .into_iter()
      .filter(|m| m.thing == Some(Thing::Cell(cell.0, cell.1)) && m.framed == Framed::Box && m.reading.name.starts_with("cell x ") && !m.reading.name.contains(" at generation"))
      .map(|m| m.rect)
      .collect();
    for r in own.iter().filter(|_| v == VisId::Word || v == VisId::Selection) {
      assert!(at.iter().any(|a| (a.center() - r.center()).length() < 0.6), "{}: {r:?} among {at:?}", v.name());
    }
    // and drawn over it, in the focus colour
    let quads = with_pen(&mut h, |pen| {
      vis::draw_body(pen, &d);
      let cells = std::mem::take(&mut pen.cells_at);
      let body = pen.quads().len();
      vis::marks::draw_over(pen, &cells, &d.over);
      pen.quads().len() - body
    });
    assert_eq!(quads, 4 * at.len(), "{}: a frame round each", v.name());
  }
  // with no cell cursor, the pointer's: over a live cell of the viewport, in the word followed
  h.state_mut().app.cursor = None;
  let at = at_cell(&h.state().app, (546, 299));
  assert!(free(&h.state().app, at) || h.state().app.cells_under(at), "guard: the cell is in view at {at:?}");
  h.state_mut().app.apply(Command::Pointer(ghl_ui::app::PointerCmd::Move(Some(at), true)));
  let under = h.state().app.cell_under(at);
  wait(&mut h.state_mut().app, Duration::from_secs(30), |a, _| a.cursor_cell() == Some(under)).expect("the pointer's cell");
  assert_eq!(drawn(&h.state().app, VisId::Word).unwrap().over.cursor, Some(under));
}

/// spec: vis.cross
#[test]
fn what_is_picked_out_of_view_is_pointed_to_from_the_edge_of_what_is_seen() {
  let mut a = squares_on_cells(&[VisId::Tiles]);
  place(&mut a, VisId::Tiles, 1400.0, 640.0, vec2(460.0, 420.0));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  // the cursor's cell and a tile, each out of view another way
  let a = &mut h.state_mut().app;
  a.selected = Some(Lock::tile(0, 128).rect());
  a.view = ghl_ui::app::ViewState::centred(400, 800, ghl_ui::app::Scale::Px(4));
  a.send_view();
  let away = a.away_marks();
  assert_eq!(away.iter().map(|k| (k.kind, k.words.as_str())).collect::<Vec<_>>(), [(MarkKind::Cursor, "x 545, y 300"), (MarkKind::Selected, "tile 0, 2")]);
  let (w, hh) = a.viewport_px();
  let free = a.layout.free;
  for k in &away {
    // in what no panel covers, and pointing the way the thing lies
    assert!(free.contains(pos2(k.at[0], k.at[1])), "{k:?} in {free:?}");
    let r = if k.kind == MarkKind::Cursor { (545, 300) } else { (32, 160) };
    let (px, py) = a.view.pixel_of(w, hh, r.0, r.1);
    let to = vec2(px as f32 - k.at[0], py as f32 - k.at[1]).normalized();
    assert!(to.dot(vec2(k.dir[0], k.dir[1])) > 0.9, "{k:?}: it lies {to:?}");
    assert!(k.dir[1] < 0.0, "above: {k:?}");
  }
  hover(&mut h, pos2(960.0, 1000.0));
  picture(&mut h, &rs, "vis_away");
  // in view again, both are framed and nothing points
  let a = &mut h.state_mut().app;
  a.view = ghl_ui::app::ViewState::centred(300, 260, ghl_ui::app::Scale::Px(2));
  a.send_view();
  assert_eq!(a.away_marks(), vec![]);
  assert_eq!(marks(a).frames.len(), 1);
  // not in the clean view, which is nothing but the universe, nor over the test card
  a.view = ghl_ui::app::ViewState::centred(400, 800, ghl_ui::app::Scale::Px(4));
  a.apply(Command::act("full.clean"));
  assert_eq!((a.away_marks(), a.cell_marks()), (vec![], vec![]));
  a.apply(Command::act("full.clean"));
  a.apply(Command::act("light.card"));
  assert_eq!(a.away_marks(), vec![]);
  a.apply(Command::act("light.card"));
  // the universe's far edge: a cell there is pointed to like any other
  a.cursor = Some((i64::MAX / 4, -5));
  let k = a.away_marks().into_iter().find(|k| k.kind == MarkKind::Cursor).expect("one");
  assert!(k.dir[0] > 0.99 && k.at.iter().all(|v| v.is_finite()), "{k:?}");
  // another pattern: neither is of it
  h.state_mut().app.apply(Command::value("file.soup", "64 B3/S23 1"));
  let a = &h.state().app;
  assert_eq!((a.cursor, a.selected, a.away_marks()), (None, None, vec![]));
}

/// spec: vis.cross
/// spec: visrule.drawn
#[test]
fn the_word_the_network_computes_is_joined_to_its_cells_over_the_network() {
  let mut a = squares(&[]);
  open(&mut a, VisId::Network);
  place(&mut a, VisId::Network, 620.0, 700.0, vec2(1204.0, 300.0));
  a.view = ghl_ui::app::ViewState::centred(500, 330, ghl_ui::app::Scale::Px(3));
  a.send_view();
  wait(&mut a, Duration::from_secs(20), |a, _| shows(a, VisId::Network) == Some(WORD)).expect("the word's data");
  let (mut h, rs) = harness(a);
  h.run_steps(4);
  let l = h.state().app.word_lead().expect("both are seen");
  let a = &h.state().app;
  // the word's own cells, and the row of them over the network, where the drawing says it is
  let want = on_window(a, WORD.rect());
  assert!([l.word.min.x, l.word.min.y, l.word.max.x, l.word.max.y].iter().zip(want).all(|(a, b)| (a - b).abs() <= 1.0), "{l:?} for {want:?}");
  let row: Vec<Rect> = {
    let d = drawn(a, VisId::Network).unwrap();
    read_most(&mut h, &d, usize::MAX)
      .0
      .into_iter()
      .filter(|m| m.framed == Framed::Box && m.reading.name.starts_with("cell x ") && !m.reading.name.contains("one generation on"))
      .map(|m| m.rect)
      .collect()
  };
  assert_eq!(row.len(), 32);
  let whole = row.iter().fold(Rect::NOTHING, |r, c| r.union(*c));
  assert!((whole.min - l.row.min).length() < 1.5 && (whole.max - l.row.max).length() < 1.5, "{whole:?} for {:?}", l.row);
  picture(&mut h, &rs, "vis_word_lead");
  // none where the word is out of view, under the panel, or the network closed
  let a = &mut h.state_mut().app;
  let view = a.view;
  a.view.pan_px(-4000.0, 0.0);
  assert_eq!(a.word_lead(), None);
  a.view = view;
  assert!(a.word_lead().is_some());
  place(a, VisId::Network, 620.0, 400.0, vec2(1204.0, 300.0));
  h.run_steps(2);
  let a = &mut h.state_mut().app;
  assert_eq!(a.word_lead(), None, "the word is under the panel");
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Network), "close")));
  assert_eq!(a.word_lead(), None);
}

// ---- what hides a visual, its window, the middle ----------------------------------------------------

/// A frame of the app's alone, with no build of the chrome.
fn tick(h: &mut H) {
  let a = &mut h.state_mut().app;
  a.tick(a.now + 0.01);
}

/// spec: vis.hover
#[test]
fn a_mark_is_read_only_where_the_visual_is_what_is_under_the_pointer() {
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 200.0, vec2(860.0, 480.0));
  // (another panel lies over a part of it)
  open(&mut a, VisId::Holder);
  place(&mut a, VisId::Holder, 1200.0, 230.0, VisId::Holder.info().steps[1]);
  let (mut h, _rs) = harness(a);
  h.run_steps(3);
  let cell = |h: &mut H, i: i64| mark_of(h, VisId::Word, Thing::Cell(WORD.x + i, WORD.y)).rect.center();
  let (seen, under) = (cell(&mut h, 2), cell(&mut h, 30));
  assert!(h.state().app.layout.panel(vis(VisId::Holder)).unwrap().rect.contains(under), "guard: the last cells are under the other panel");
  hover(&mut h, seen);
  assert_eq!(read(&h).map(|r| r.0), Some(VisId::Word));
  hover(&mut h, under);
  assert_ne!(read(&h).map(|r| r.0), Some(VisId::Word), "what is under another panel is not read");
  // the palette open: no mark is read, nor picked by a click that goes to the palette
  hover(&mut h, seen);
  h.state_mut().app.apply(Command::act("keys.palette"));
  h.run_steps(2);
  assert_eq!(read(&h), None);
  key(&mut h, Key::Escape);
  h.run_steps(2);
  assert!(read(&h).is_some(), "closed, the mark under the pointer is read again");
  // the clean view has no panels; and with the pointer switched off it reads nothing, the keys do
  h.state_mut().app.apply(Command::act("full.clean"));
  h.run_steps(2);
  assert_eq!(read(&h), None);
  h.state_mut().app.apply(Command::act("full.clean"));
  h.state_mut().app.apply(Command::act("keys.pointer"));
  h.run_steps(2);
  assert_eq!(read(&h), None);
  focus(&mut h, VisId::Word);
  key(&mut h, Key::Right);
  assert_eq!(read(&h).map(|r| r.0), Some(VisId::Word));
  h.state_mut().app.apply(Command::act("keys.pointer"));
  // a padlock in the pointer's hand: nothing is read meanwhile
  hover(&mut h, seen);
  h.state_mut().app.apply(Command::Panel(PanelCmd::AimBegin(vis(VisId::Word), seen)));
  tick(&mut h);
  assert_eq!(read(&h), None);
  h.state_mut().app.apply(Command::Panel(PanelCmd::AimOff));
  // the visual closed: gone with it, and none of it is kept
  h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "close")));
  h.run_steps(2);
  assert_ne!(read(&h).map(|r| r.0), Some(VisId::Word));
}

/// spec: vis.hover
/// spec: vis.cross
#[test]
fn in_a_window_of_its_own_a_visual_is_read_and_picked_and_its_tip_is_drawn_there() {
  let mut a = squares(&[VisId::Word]);
  a.apply(Command::Panel(PanelCmd::Button(vis(VisId::Word), "undock")));
  let size = vec2(900.0, 460.0);
  let (mut h, rs) = harness_window(a, vis(VisId::Word), size);
  h.run_steps(3);
  let d = h.state().app.window_draw(vis(VisId::Word)).expect("drawn in its window");
  let marks = read_all(&mut h, &d).0;
  let m = marks.iter().find(|m| m.thing == Some(Thing::Cell(WORD.x + 5, WORD.y)) && m.framed == Framed::Box).expect("a cell of the word").clone();
  hover(&mut h, m.rect.center());
  let (v, got) = read(&h).expect("read in its window");
  assert_eq!((v, got.thing), (VisId::Word, m.thing));
  // its tip is that window's, and stays in it; the main window has none
  let a = &h.state().app;
  let tip = a.reads(Some(vis(VisId::Word))).tip.expect("a tip");
  let r = with_pen(&mut h, |pen| vis::marks::tip_rect(pen, &tip));
  assert!(Rect::from_min_size(pos2(0.0, 0.0), size).contains_rect(r), "{r:?}");
  assert_eq!(h.state().app.reads(None).tip, None);
  picture(&mut h, &rs, "vis_read_window");
  // the main window's own pointer, over nothing there, does not take it away
  h.state_mut().app.apply(Command::Panel(PanelCmd::Read(None)));
  tick(&mut h);
  assert!(read(&h).is_some());
  click_at(&mut h, m.rect.center());
  assert_eq!(h.state().app.cursor, Some((WORD.x + 5, WORD.y)));
  // the pointer leaves the window
  h.state_mut().app.apply(Command::Panel(PanelCmd::Over(vis(VisId::Word), false)));
  tick(&mut h);
  assert_eq!(read(&h), None);
}

/// spec: vis.hover
/// spec: vis.middle
#[test]
fn in_the_middle_a_visual_is_read_and_its_corner_is_the_universes() {
  let mut a = squares(&[VisId::Word]);
  a.apply(Command::Panel(PanelCmd::Focus(vis(VisId::Word))));
  keys(&mut a, "fm");
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  settled(&mut h, VisId::Word);
  h.run_steps(2);
  let c = h.state().app.layout.corner.expect("in the middle");
  let m = mark_of(&mut h, VisId::Word, Thing::Cell(WORD.x + 9, WORD.y - 2));
  hover(&mut h, m.rect.center());
  assert_eq!(read(&h).map(|r| r.1.thing), Some(m.thing));
  picture(&mut h, &rs, "vis_read_middle");
  // the cell it reads is framed in the corner's universe
  assert!(viewport(&h).0.iter().any(|k| k.kind == MarkKind::Read));
  hover(&mut h, c.cells.center());
  assert_eq!(read(&h), None, "over the corner the cells are pointed at");
}

// ---- the terms --------------------------------------------------------------------------------------

/// spec: vis.terms
#[test]
fn a_term_gives_its_definition_to_the_pointer_and_to_the_keys_and_is_dotted_while_the_visual_is_read() {
  let mut a = squares_on_cells(&[VisId::Strips]);
  place(&mut a, VisId::Strips, 700.0, 300.0, vec2(860.0, 480.0));
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let d = drawn(&h.state().app, VisId::Strips).unwrap();
  let marks = read_all(&mut h, &d).0;
  let of = |name: &str| marks.iter().find(|m| m.reading.term && m.reading.value == name).unwrap_or_else(|| panic!("{name} is said")).clone();
  let strip = of("Strip");
  assert_eq!(strip.reading.name, ghl_ui::terms::STRIP.means);
  // no line under it while the visual is not read
  away(&mut h);
  assert!(!drawn(&h.state().app, VisId::Strips).unwrap().terms);
  let lines = |h: &mut H| {
    let d = drawn(&h.state().app, VisId::Strips).unwrap();
    let w = with_pen(h, |pen| {
      vis::draw_body(pen, &d);
      pen.quads().len()
    });
    w
  };
  let bare = lines(&mut h);
  hover(&mut h, strip.rect.center());
  let (_, got) = read(&h).expect("the term is read");
  assert_eq!((got.reading.value.as_str(), got.reading.term), ("Strip", true));
  assert!(drawn(&h.state().app, VisId::Strips).unwrap().terms);
  assert!(lines(&mut h) > bare, "the terms are dotted");
  picture(&mut h, &rs, "vis_read_term");
  // with the keys: from the term to the marks beside it and back
  h.event(egui::Event::PointerGone);
  h.run_steps(2);
  assert!(!drawn(&h.state().app, VisId::Strips).unwrap().terms || h.state().app.focus == Focus::Panel(vis(VisId::Strips)));
  focus(&mut h, VisId::Strips);
  assert!(drawn(&h.state().app, VisId::Strips).unwrap().terms, "with the focus they are dotted too");
  let mut found = false;
  for _ in 0..40 {
    press_mods(&mut h.state_mut().app, Key::Down, ghl_ui::keys::Mods { shift: true, ..ghl_ui::keys::Mods::NONE });
    h.run_steps(1);
    found |= read(&h).is_some_and(|r| r.1.reading.term);
  }
  assert!(found, "a term has its turn among the marks");
  // Enter on a term picks nothing, and says why
  while !read(&h).is_some_and(|r| r.1.reading.term) {
    press_mods(&mut h.state_mut().app, Key::Up, ghl_ui::keys::Mods { shift: true, ..ghl_ui::keys::Mods::NONE });
    h.run_steps(1);
  }
  key(&mut h, Key::Enter);
  assert!(said(&h.state().app).contains("Not picked"), "{}", said(&h.state().app));
}

/// spec: vis.hover
/// spec: probe.copy
#[test]
fn the_probe_shows_the_reading_and_ctrl_c_copies_it() {
  let mut a = squares(&[VisId::Word]);
  place(&mut a, VisId::Word, 700.0, 300.0, vec2(860.0, 480.0));
  a.apply(Command::Panel(PanelCmd::Open(PanelId::Probe)));
  let p = a.layout.panel(PanelId::Probe).map(|p| p.rect).expect("the probe");
  let (mut h, rs) = harness(a);
  h.run_steps(3);
  let m = mark_of(&mut h, VisId::Word, Thing::Cell(WORD.x + 10, WORD.y));
  hover(&mut h, m.rect.center());
  let (at, r) = h.state().app.reads(None).probe.expect("in the probe");
  assert!(p.contains_rect(at) && r == read(&h).unwrap().1.reading, "{at:?} in {p:?}");
  picture(&mut h, &rs, "vis_read_probe");
  focus(&mut h, VisId::Word);
  hover(&mut h, m.rect.center());
  press_mods(&mut h.state_mut().app, Key::Char('c'), ghl_ui::keys::Mods::CTRL);
  assert_eq!(h.state().app.copy.as_deref(), Some(format!("Word: {}\nat generation 2,048", r.text()).as_str()));
  h.run_steps(2);
  assert!(said(&h.state().app).starts_with("Copied: Word: state "), "{}", said(&h.state().app));
  // away from the visual the probe has the cell under the cursor again
  hover(&mut h, pos2(300.0, 1000.0));
  assert_eq!(h.state().app.reads(None).probe, None);
}

/// How long a visual takes to answer a question, a pass of its drawing with nothing drawn: printed,
/// for a person to read (`cargo test --offline --test all -- how_long --ignored --nocapture`).
#[test]
#[ignore = "a measurement, printed"]
fn how_long_an_answer_takes() {
  let (mut h, _rs) = harness(squares_on_cells(&[]));
  h.run_steps(3);
  for v in built() {
    if h.state().app.vis_disabled(v).is_some() {
      continue;
    }
    open(&mut h.state_mut().app, v);
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "max")));
    let d = settled(&mut h, v);
    let mut out = format!("{:14}", v.name());
    for step in 0..4 {
      let d = at_step(&d, step);
      let b = vis::body(d.rect, d.step);
      let at = b.center();
      let mut least = [f64::INFINITY; 3];
      for _ in 0..20 {
        for (k, a) in [
          Ask::At(at),
          Ask::Next { from: Rect::from_center_size(at, vec2(4.0, 4.0)), group: None, dir: Dir::Right },
          Ask::Turn { from: Rect::from_center_size(at, vec2(4.0, 4.0)), group: None, dir: Dir::Right },
        ]
        .into_iter()
        .enumerate()
        {
          let t = std::time::Instant::now();
          ask(&mut h, &d, a);
          least[k] = least[k].min(t.elapsed().as_secs_f64() * 1e3);
        }
      }
      out += &format!("  | {:6.3} {:6.3} {:6.3}", least[0], least[1], least[2]);
    }
    println!("{out}   ms: at, next, turn, a step a column");
    h.state_mut().app.apply(Command::Panel(PanelCmd::Button(vis_id(v), "close")));
  }
}
