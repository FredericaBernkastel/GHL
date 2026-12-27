//! What the tests of the visuals share: the squares of the drawings with visuals open over them,
//! what each shows and is drawn from, and the pointer over the window.

use std::time::Duration;

use egui::{pos2, Pos2, Rect};
use egui_kittest::{kittest::Queryable, Harness};
use ghl_ui::{
  app::{
    vis_eng::CellsData,
    vis_lanes::LanesData,
    visuals::{Fetch, VisDraw},
    App, AppConfig, Command, Message, PanelCmd,
  },
  board::Lock,
  compose::vis::{Light, Part, Pen, Wide},
  layout::{PanelId, Place, Side, STRIP},
  vis::{VisId, WordData},
};

use super::{apart, ch, e2e::*, hold, hutton32, vec, wait};

pub type H = Harness<'static, World>;

/// The word the drawings show, and another the squares have live cells about.
pub const WORD: Lock = Lock { x: 544, y: 300, w: 32, h: 1 };
pub const OTHER: (i64, i64) = (610, 310);

pub fn vis(v: VisId) -> PanelId {
  PanelId::Vis(v)
}

pub fn open(app: &mut App, v: VisId) {
  app.apply(Command::Panel(PanelCmd::Open(vis(v))));
}

/// `v` put at a place by itself: a panel it is linked to stays where it is, and the two are linked no more.
pub fn place(app: &mut App, v: VisId, x: f32, y: f32, size: egui::Vec2) {
  app.settings.board.links.retain(|l| l.0 != vis(v) && l.1 != vis(v));
  app.settings.board.panel_mut(vis(v)).place = Place { ax: Side::Start, ay: Side::Start, dx: x, dy: y, w: size.x, h: size.y };
  app.relayout();
}

/// The squares of the drawings at generation 2,048, the cursor on the word the drawings show, and
/// `open`ed visuals beside each other along the window's top.
pub fn squares(opened: &[VisId]) -> App {
  let size = vec(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  a.apply(Command::value("run.step-n", "2048"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2048).expect("stepped");
  open_beside(&mut a, opened);
  a
}

/// [`squares`] held on plain cells for its last generations, whose tiles and strips are then known
/// (and before those on the recursion: nothing is raced beside the run).
pub fn squares_on_cells(opened: &[VisId]) -> App {
  let size = vec(1920.0, 1080.0);
  let mut a = App::new(AppConfig { open: Some(hutton32("misc/squares.rle")), size, engines: ghl::Config::cpu(), settings: apart(size), ..Default::default() });
  hold(&mut a, ghl::EngineKind::Host);
  a.apply(Command::value("run.step-n", "2045"));
  wait(&mut a, Duration::from_secs(60), |a, f| a.long.is_none() && f.generation == 2045).expect("stepped");
  hold(&mut a, ghl::EngineKind::HostCells);
  for g in 2046..=2048 {
    a.apply(Command::act("run.step"));
    wait(&mut a, Duration::from_secs(10), |_, f| f.generation == g).expect("stepped");
  }
  open_beside(&mut a, opened);
  a
}

/// The cursor on the word the drawings show, and `opened` beside each other along the window's top.
fn open_beside(a: &mut App, opened: &[VisId]) {
  a.cursor = Some((545, 300));
  let mut x = 700.0;
  for &v in opened {
    open(a, v);
    // from its first picture on, a panel of the word shows the cursor's
    if v.info().part == ghl_ui::vis::Part::Word {
      wait(a, Duration::from_secs(20), |a, _| shows(a, v).is_some()).expect("its data");
      assert_eq!(shows(a, v), Some(WORD), "{} opened with the cursor placed", v.name());
    }
    let s = v.info().steps[1];
    place(a, v, x, 80.0, s);
    x += s.x + 20.0;
  }
  wait(a, Duration::from_secs(20), |a, _| {
    a.under_cursor.is_some_and(|u| u.0 == (545, 300)) && opened.iter().all(|&v| if v.locks() { shows(a, v).is_some() } else { drawn(a, v).is_some_and(|d| d.got.is_some()) })
  })
  .expect("what each shows");
}

/// Whether all a visual is drawn from has come: its data, and their second part where it has one, which is dear and comes less often.
pub fn whole(d: &VisDraw) -> bool {
  d.got.is_some() && (d.also.is_some() || Fetch::also(d.id).is_none())
}

/// What a panel is drawn from now.
pub fn drawn(a: &App, v: VisId) -> Option<VisDraw> {
  a.visual_draws().into_iter().find(|d| d.id == v)
}

/// The cells a panel shows, from what it is drawn from.
pub fn shows(a: &App, v: VisId) -> Option<Lock> {
  let got = drawn(a, v)?.got?;
  if let Some(d) = got.data.downcast_ref::<WordData>() {
    return Some(Lock { x: d.x0, y: d.y, w: 32, h: 1 });
  }
  if let Some(d) = got.data.downcast_ref::<CellsData>() {
    return d.sel.as_ref().map(|s| Lock::of(s.rect));
  }
  got.data.downcast_ref::<LanesData>()?.tile_rect().map(Lock::of)
}

/// Wait until `v` shows `l` at the generation the universe stands at.
pub fn until(a: &mut App, v: VisId, l: Lock) {
  a.session.settle();
  let g = a.session.status().generation;
  let r = wait(a, Duration::from_secs(20), |a, _| shows(a, v) == Some(l) && drawn(a, v).and_then(|d| d.got).is_some_and(|x| x.generation == g));
  assert!(r.is_some(), "{} on {l:?} at generation {g}: it shows {:?}", v.name(), shows(a, v));
}

/// The cells of `l` as the engine holds them.
pub fn cells(a: &App, l: Lock) -> Vec<u8> {
  let r = l.rect();
  a.session.with(move |u| {
    let mut out = vec![0u8; (r.w * r.h) as usize];
    u.read_region(r, &mut out);
    out
  })
}

/// The word a visual of the word shows, its cells.
pub fn word_cells(a: &App, v: VisId) -> Vec<u8> {
  drawn(a, v).and_then(|d| d.got).and_then(|g| g.data.downcast_ref::<WordData>().map(|d| d.word().to_vec())).expect("a word's data")
}

pub fn said(a: &App) -> String {
  match &a.message {
    Some(Message::Note(_, t)) => t.clone(),
    Some(Message::Refusal(r)) => format!("{} {}", r.asked(), r.stopped()),
    other => format!("{other:?}"),
  }
}

/// A leader and `c`, as a person presses them.
pub fn keys(a: &mut App, s: &str) {
  for c in s.chars() {
    ch(a, c);
  }
}

/// The middle of a cell in the window, in points.
pub fn at_cell(a: &App, (x, y): (i64, i64)) -> Pos2 {
  let ([left, top, w, h], s) = (a.universe_box(), a.scale as f64);
  let (px, py) = a.view.pixel_of(w, h, x, y);
  pos2(((left + px) / s) as f32, ((top + py) / s) as f32)
}

/// A cell of the universe with no panel over it at `at`.
pub fn free(a: &App, at: Pos2) -> bool {
  at.y > STRIP + 8.0 && at.x > 0.0 && at.x < a.size.x && at.y < a.size.y && a.layout.panels.iter().filter(|p| p.shown.on_screen()).all(|p| !p.rect.expand(30.0).contains(at))
}

pub fn hover(h: &mut H, at: Pos2) {
  h.hover_at(at);
  h.run_steps(2);
}

/// Press at `from` and hold.
pub fn press_at(h: &mut H, from: Pos2) {
  hover(h, from);
  h.drag_at(from);
  h.run_steps(1);
}

/// The pointer held, moved to `to` in four steps from `from`.
pub fn move_to(h: &mut H, from: Pos2, to: Pos2) {
  for i in 1..=4 {
    h.hover_at(from + (to - from) * (i as f32 / 4.0));
    h.run_steps(1);
  }
  h.run_steps(1);
}

pub fn release(h: &mut H, at: Pos2) {
  h.drop_at(at);
  h.run_steps(2);
}

pub fn click_at(h: &mut H, at: Pos2) {
  press_at(h, at);
  release(h, at);
}

/// Where a control is, by its name.
pub fn control(h: &H, label: &str) -> Rect {
  h.get_by_label(label).rect()
}

/// Let the pointer be away from every panel for longer than their buttons stay.
pub fn away(h: &mut H) {
  let at = (0..20).map(|i| pos2(1100.0 + 20.0 * i as f32, 1000.0)).find(|&p| free(&h.state().app, p)).expect("a place with no panel");
  h.hover_at(at);
  h.run_steps(30);
}

/// The words written by `draw` with a pen in the window's faces, a run after another; two that do
/// not join (a gap of six points or more, another line) apart by ` | `.
pub fn written(h: &mut H, v: VisId, draw: impl Fn(&mut Pen, &VisDraw)) -> String {
  let w = h.state();
  let d = match w.window {
    Some(id) => w.app.window_draw(id),
    None => drawn(&w.app, v),
  }
  .unwrap_or_else(|| panic!("{} is drawn", v.name()));
  written_of(h, &d, draw)
}

/// The same of a visual drawn as `d`.
pub fn written_of(h: &mut H, d: &VisDraw, draw: impl Fn(&mut Pen, &VisDraw)) -> String {
  let pics = h.state_mut().app.vis_pics();
  let w = h.state();
  let palette = w.app.settings.palettes.of(&w.app.doc.rule);
  let mut pen = Pen::new(&w.faces, w.app.scale, [1024.0, 1024.0], pics.as_deref(), Light::NONE, w.app.now, &palette);
  pen.words = Some(Vec::new());
  draw(&mut pen, d);
  let mut out = String::new();
  let mut end: Option<Pos2> = None;
  for (t, at, width) in pen.words.unwrap() {
    if end.is_some_and(|e| (e.y - at.y).abs() > 2.0 || (at.x - e.x).abs() > 6.0) {
      out += " | ";
    }
    out += &t;
    end = Some(pos2(at.x + width, at.y));
  }
  out
}

/// A visual as the frames' thread makes it, by a pen of the test's own in the window's faces: its
/// marks' rectangles in points, each with the part of the panel it is drawn in, and the rooms of
/// the three parts of a visual at its last step.
pub struct Made {
  pub draw: VisDraw,
  pub marks: Vec<(Part, Rect)>,
  pub wide: Option<Wide>,
}

pub fn made(h: &mut H, v: VisId) -> Made {
  // (one with nothing to show is drawn round its words, which the chrome sets: built before)
  let empty = drawn(&h.state().app, v).is_some_and(|d| d.empty.is_some());
  if empty {
    h.run_steps(2);
  }
  let pics = h.state_mut().app.vis_pics();
  let w = h.state();
  let gap = w.gaps.iter().find(|g| g.0 == v).map(|g| g.1).filter(|_| empty);
  let draw = drawn(&w.app, v).unwrap_or_else(|| panic!("{} is drawn", v.name()));
  let palette = w.app.settings.palettes.of(&w.app.doc.rule);
  let ppp = w.app.scale;
  let mut pen = Pen::new(&w.faces, ppp, [1024.0, 1024.0], pics.as_deref(), Light { lit: 1.0, peak: 1.0, fall: 0.1 }, w.app.now, &palette);
  pen.gap = gap;
  ghl_ui::compose::vis::draw(&mut pen, &draw);
  let rect_of = |q: &ghl_ui::compose::vis::VQuad| Rect::from_min_size(pos2(q.rect[0], q.rect[1]) / ppp, egui::vec2(q.rect[2], q.rect[3]) / ppp);
  // (before the first part begins the marks are the panel's; a chart's grid, a map and a network
  // are the middle's)
  let mut marks = Vec::new();
  let first = pen.parts.first().map_or(pen.quads().len(), |p| p.1);
  marks.extend(pen.quads()[..first].iter().map(|q| (Part::Panel, rect_of(q))));
  for (k, &(part, from)) in pen.parts.iter().enumerate() {
    let to = pen.parts.get(k + 1).map_or(pen.quads().len(), |p| p.1);
    marks.extend(pen.quads()[from..to].iter().map(|q| (part, rect_of(q))));
  }
  marks.extend(pen.under().iter().map(|q| (Part::Middle, rect_of(q))));
  if let Some(nr) = pen.net() {
    if let Some(p) = nr.geo.p {
      marks.push((Part::Middle, Rect::from_min_size(pos2(nr.at.0, nr.at.1), egui::vec2(p.w, p.h))));
    }
    marks.extend(nr.extra.iter().map(|s| (Part::Middle, s.visual_bounding_rect())));
  }
  marks.extend(gap.map(|g| (Part::Middle, g.words)));
  // (a chart's grid without a line has no place)
  marks.retain(|m| m.1.is_finite());
  Made { wide: pen.wide, marks, draw }
}

/// What a visual's foot says, its left part and its right.
pub fn foot(h: &mut H, v: VisId) -> String {
  written(h, v, ghl_ui::compose::vis::draw_foot)
}

/// A pen in the window's faces, and `draw` with it.
#[allow(dead_code)]
pub fn with_pen<T>(h: &mut H, draw: impl FnOnce(&mut ghl_ui::compose::vis::Pen) -> T) -> T {
  let pics = h.state_mut().app.vis_pics();
  let w = h.state();
  let palette = w.app.settings.palettes.of(&w.app.doc.rule);
  let mut pen =
    ghl_ui::compose::vis::Pen::new(&w.faces, w.app.scale, [1024.0, 1024.0], pics.as_deref(), ghl_ui::compose::vis::Light { lit: 3.0, peak: 5.0, fall: 0.1 }, w.app.now, &palette);
  draw(&mut pen)
}
