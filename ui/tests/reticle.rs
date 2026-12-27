//! The cell cursor and the rulers as a person sees them (ui/spec.html, Anatomy of the window: the
//! universe; the main window's drawing, its callout 3): the window rendered and read back, on an
//! empty stretch of the universe, where every pixel that is not black is a mark.

use crate::common;

use common::{e2e::*, *};
use egui::vec2;
use ghl::Config;
use egui_kittest::kittest::Queryable;
use ghl_ui::{
  app::{
    scene::{CursorMark, Marked, Reticle},
    App, AppConfig, Command, Focus,
  },
  board::{PanelId, Place, Shown},
  compose::reticle,
  keys::Key,
  layout::STRIP,
};

type H = egui_kittest::Harness<'static, World>;

/// The counter at 1920 × 1080 with the readout alone open, the view gone to `(x, y)` with the
/// cursor on it: far from the counter, so that the cells around it are empty.
fn far(x: i64, y: i64) -> (H, egui_wgpu::RenderState) {
  let size = vec2(1920.0, 1080.0);
  let mut settings = apart(size);
  for p in &mut settings.board.panels {
    if p.id != PanelId::Readout {
      p.shown = Shown::Closed;
    }
  }
  // the marks' own pixels, without the chrome's halo around them (`light.halo`), on black
  // (`light.ground`)
  settings.theme.halo = false;
  settings.theme.ground = false;
  let app = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: Config::cpu(), settings, ..Default::default() });
  let (mut h, rs) = harness(app);
  h.state_mut().app.apply(Command::value("view.goto", &format!("{x},{y}")));
  assert_eq!(h.state().app.cursor, Some((x, y)), "guard: the cursor is on the cell gone to");
  (h, rs)
}

fn shot(h: &mut H, rs: &egui_wgpu::RenderState) -> image::RgbaImage {
  h.run_steps(3);
  prepare(h, rs);
  h.render().expect("a render")
}

fn px(img: &image::RgbaImage, x: f64, y: f64) -> [u8; 4] {
  img.get_pixel(x.floor().clamp(0.0, img.width() as f64 - 1.0) as u32, y.floor().clamp(0.0, img.height() as f64 - 1.0) as u32).0
}

/// The focus colour, or a share of it over black: green and blue well over red.
fn accent(p: [u8; 4]) -> bool {
  let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
  g >= 60 && b >= 60 && g > 2 * r && b > 2 * r
}

/// Any mark of the chrome's blues over black: blue well over red.
fn ink(p: [u8; 4]) -> bool {
  let (r, b) = (p[0] as i32, p[2] as i32);
  b >= 40 && b > r + 20
}

/// The first pixel of the focus colour from `(x, y)` going `step` at a time, and how far it is.
fn first_accent(img: &image::RgbaImage, x: f64, y: f64, step: (f64, f64), most: usize) -> Option<f64> {
  (1..=most).find(|&i| accent(px(img, x + step.0 * i as f64, y + step.1 * i as f64))).map(|i| i as f64)
}

/// Where the cursor's cell lies on the target: its middle and its side, in device pixels.
fn cell_px(h: &H) -> (f64, f64, f64) {
  let a = &h.state().app;
  let (w, hh) = a.viewport_px();
  let (x, y) = a.cursor.expect("a cursor");
  let (cx, cy) = a.view.pixel_of(w, hh, x, y);
  (cx, cy, (1.0 / a.view.scale.cells_per_px()).max(1.0))
}

/// spec: view.cursor
#[test]
fn the_cell_cursor_frames_its_cell_and_its_word_marks_both_rulers_and_goes_with_the_arrows() {
  // the first cell of a word, so that the word runs to the right of it
  let (mut h, rs) = far(4096, 4096);
  let s = h.state().app.scale as f64;
  let img = shot(&mut h, &rs);
  let (cx, cy, c) = cell_px(&h);
  // the cell framed two points out from its sides, on all four
  let box_at = c / 2.0 + 2.0 * s;
  for (dir, name) in [((-1.0, 0.0), "left"), ((1.0, 0.0), "right"), ((0.0, -1.0), "above"), ((0.0, 1.0), "below")] {
    let d = first_accent(&img, cx, cy, dir, 40).unwrap_or_else(|| panic!("no frame {name} the cell at {cx},{cy}"));
    assert!((d - box_at).abs() <= 1.5 * s, "the cell's frame {name} it is {d} pixels from its middle, not {box_at}");
  }
  // the word of 32 cells framed: its top edge runs the word's length, and stops past its end
  let top = cy - c / 2.0 - 4.0 * s;
  let (left, right) = (cx - c / 2.0, cx - c / 2.0 + 32.0 * c);
  let along: Vec<bool> = ((left as i64 + 2)..(right as i64 - 2)).map(|x| accent(px(&img, x as f64, top)) || accent(px(&img, x as f64, top - 1.0))).collect();
  let lit = along.iter().filter(|&&b| b).count();
  assert!(lit as f64 >= 0.95 * along.len() as f64, "the word's frame runs its 32 cells: {lit} of {} pixels lit", along.len());
  let past = ((right + 8.0 * s) as i64..(right + 60.0 * s) as i64).filter(|&x| accent(px(&img, x as f64, top)) || accent(px(&img, x as f64, top - 1.0))).count();
  assert_eq!(past, 0, "and it stops at the word's end");
  // a mark on each ruler where the cursor is
  for y in [STRIP as f64 + 3.0, STRIP as f64 + 10.0] {
    assert!(accent(px(&img, cx, y * s)), "the top ruler marks the cursor's column at {cx}: {:?}", px(&img, cx, y * s));
  }
  for x in [3.0, 10.0] {
    assert!(accent(px(&img, x * s, cy)), "the left ruler marks the cursor's row at {cy}: {:?}", px(&img, x * s, cy));
  }
  // the arrows take the frame and the marks with the cursor, a cell at a time
  {
    let a = &mut h.state_mut().app;
    for _ in 0..3 {
      press(a, Key::Right);
      a.apply(Command::KeyUp(Key::Right));
    }
  }
  let img = shot(&mut h, &rs);
  let (nx, ny, _) = cell_px(&h);
  assert!((nx - (cx + 3.0 * c)).abs() < 0.5 && (ny - cy).abs() < 0.5, "guard: three cells to the right, the view still");
  let d = first_accent(&img, nx, ny, (-1.0, 0.0), 40).expect("the frame went with the cursor");
  assert!((d - box_at).abs() <= 1.5 * s, "framed where it went: {d}");
  assert!(accent(px(&img, nx, (STRIP as f64 + 6.0) * s)), "the top ruler's mark went with it");
  assert!(!accent(px(&img, cx, (STRIP as f64 + 6.0) * s)), "and left the column it was in");
  // C takes the cursor away, and every mark of it (a panel with the focus: without one the reticle rests
  // in the middle of what is seen)
  {
    let a = &mut h.state_mut().app;
    ch(a, 'c');
    assert!(a.cursor.is_none(), "guard: the cursor is off");
    press(a, Key::Tab);
  }
  let img = shot(&mut h, &rs);
  let near = (-60..=60).flat_map(|dy| (-60..=60).map(move |dx| (dx, dy))).filter(|&(dx, dy)| accent(px(&img, nx + dx as f64, ny + dy as f64))).count();
  assert_eq!(near, 0, "no mark is left about the cell");
  assert!(!accent(px(&img, nx, (STRIP as f64 + 6.0) * s)) && !accent(px(&img, 6.0 * s, ny)), "nor on the rulers");
}

/// spec: view.cursor
#[test]
fn at_sixty_four_pixels_a_cell_the_reticle_rings_the_cell_and_crosses_none_of_it() {
  let (mut h, rs) = far(4096, 4096);
  h.state_mut().app.apply(Command::value("view.scale", "64 px"));
  let s = h.state().app.scale as f64;
  let img = shot(&mut h, &rs);
  let (cx, cy, c) = cell_px(&h);
  assert_eq!(c, 64.0, "guard: 64 pixels a cell");
  // nothing of it inside the cell, short of the frame and the lattice at the cell's edges (the
  // drawing's rings, 24 to 46 points across, lay inside a cell this large)
  let inner = (c / 2.0 - 4.0 * s) as i64;
  let inside = (-inner..=inner).flat_map(|dy| (-inner..=inner).map(move |dx| (dx, dy))).filter(|&(dx, dy)| accent(px(&img, cx + dx as f64, cy + dy as f64))).count();
  assert_eq!(inside, 0, "no mark of the reticle inside the cell");
  // and its rings about the cell, past its corners
  let (r0, r1) = (c / 2.0 * std::f64::consts::SQRT_2 + 4.0 * s, c / 2.0 * std::f64::consts::SQRT_2 + 60.0 * s);
  let r = r1 as i64;
  let ring = (-r..=r)
    .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
    .filter(|&(dx, dy)| {
      let d = ((dx * dx + dy * dy) as f64).sqrt();
      (r0..=r1).contains(&d) && (dx.abs() as f64 > c / 2.0 + 6.0 * s || dy.abs() as f64 > c / 2.0 + 6.0 * s) && accent(px(&img, cx + dx as f64, cy + dy as f64))
    })
    .count();
  assert!(ring >= 200, "the rings about the cell: {ring} pixels of them");
}

/// spec: view.cursor
#[test]
fn the_reticle_about_the_cursor_turns_while_the_universe_plays_and_comes_round_again() {
  let at = |turn: f32| {
    let d = Marked {
      cursor: Some(CursorMark { cell: [1000.0, 600.0, 5.0, 5.0], framed: true, word: Some([1000.0, 600.0, 160.0, 5.0]) }),
      reticle: Some(Reticle { at: [1002.5, 602.5], cell: 5.0, rings: true, turn }),
      ..Default::default()
    };
    let m = reticle::marks(&d, [1920, 1080], 1.0);
    m.cursor.into_iter().chain(m.focus).collect::<Vec<_>>()
  };
  let still = at(0.0);
  assert!(!still.is_empty(), "the reticle is drawn");
  // every mark of the reticle within its outer ring
  let (mx, my) = (1002.5, 602.5);
  for r in &still {
    let far = ((r.x + r.w / 2.0 - mx).powi(2) + (r.y + r.h / 2.0 - my).powi(2)).sqrt();
    let in_word = r.x >= 995.0 && r.x + r.w <= 1166.0 && r.y >= 594.0 && r.y + r.h <= 611.0;
    assert!(far <= 49.0 || in_word, "a mark at {},{} lies past the reticle's outer ring", r.x, r.y);
  }
  assert_ne!(at(4.5), still, "after four seconds and a half of play it has turned");
  // its rings turn in 72 and in 40 seconds: in 360 both have come round
  let again = at(360.0);
  assert_eq!(again.len(), still.len(), "come round, the same marks");
  for (a, b) in again.iter().zip(&still) {
    assert!((a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3 && (a.rgba[3] - b.rgba[3]).abs() < 1e-3, "come round, the same marks: {a:?} and {b:?}");
  }
}

/// spec: view.cursor
#[test]
fn the_reticle_turns_by_the_seconds_the_universe_has_played_and_by_no_others() {
  let size = vec2(900.0, 600.0);
  let mut a = App::new(AppConfig { open: Some(common::scratch("glider-turns.rle", GLIDER.as_bytes())), size, engines: Config::cpu(), settings: apart(size), ..Default::default() });
  let turn = |a: &App| a.dynamic(&a.session.frame(), &a.session.status()).marks.reticle.expect("the universe has the focus").turn;
  let first = turn(&a);
  a.tick(a.now + 90.0);
  assert_eq!(turn(&a), first, "a minute and a half over a universe that stands");
  a.apply(Command::act("run.play"));
  settle(&mut a);
  for _ in 0..180 {
    a.tick(a.now + 1.0 / 60.0);
  }
  assert!((2.75..=3.0).contains(&(turn(&a) - first)), "three seconds of play: turned from {first} to {}", turn(&a));
  a.apply(Command::act("run.play"));
  settle(&mut a);
  a.tick(a.now + 0.01);
  let stood = turn(&a);
  a.tick(a.now + 90.0);
  assert_eq!(turn(&a), stood, "paused again");
}

/// The pixels of the focus colour between `r0` and `r1` from a point.
fn ring(img: &image::RgbaImage, (x, y): (f64, f64), r0: f64, r1: f64) -> usize {
  let r = r1.ceil() as i64;
  (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|&(dx, dy)| (r0..=r1).contains(&((dx * dx + dy * dy) as f64).sqrt()) && accent(px(img, x + dx as f64, y + dy as f64))).count()
}

/// Whether a pixel is the warm colour of the kit (#DA8B64), a step or two of rounding off it at most.
fn warm(p: [u8; 4]) -> bool {
  [0xDA, 0x8B, 0x64].iter().zip(p).all(|(&w, v)| (w - v as i32).abs() <= 2)
}

/// Where the readout's warm bar stands while it has the focus: on no plate, four out from its left edge, four wide and as tall as it.
fn readouts_bar(h: &H) -> egui::Rect {
  let r = h.state().app.layout.panel(PanelId::Readout).expect("open").rect;
  egui::Rect::from_min_max(egui::pos2(r.min.x - 8.0, r.min.y), egui::pos2(r.min.x - 4.0, r.max.y))
}

/// spec: frame.focus-drawn
#[test]
fn the_universe_with_the_focus_wears_its_reticle_a_panel_its_warm_bar_and_nothing_else_of_the_window_tells() {
  let (mut h, rs) = far(4096, 4096);
  assert_eq!(h.state().app.focus, Focus::Universe, "guard");
  let universe = shot(&mut h, &rs);
  // (no cell lives here: the words of an empty view, and under them its control, which names its key where the key works)
  let control = |h: &H| h.get_all_by_label("Fit the pattern").map(|n| n.rect()).find(|r| r.min.y > 100.0).expect("the control of an empty view");
  let mut controls = vec![control(&h)];
  let (cx, cy, c) = cell_px(&h);
  press(&mut h.state_mut().app, Key::Tab);
  assert_eq!(h.state().app.focus, Focus::Panel(PanelId::Readout), "guard: the readout has the focus");
  let panel = shot(&mut h, &rs);
  controls.push(control(&h));
  let bar = readouts_bar(&h);
  // the reticle's rings about the cursor while the universe has the focus, and none of them with the panel
  assert!(ring(&universe, (cx, cy), 22.0, 26.0) >= 20, "the inner ring in the focus colour");
  assert_eq!(ring(&panel, (cx, cy), 0.0, 60.0), 0, "with a panel focused nothing about the cursor is in the focus colour");
  // the panel's bar, warm from its foot to its head
  for y in bar.min.y as u32..bar.max.y as u32 {
    for x in bar.min.x as u32..bar.max.x as u32 {
      assert!(warm(panel.get_pixel(x, y).0), "the bar at {x}, {y}: {:?}", panel.get_pixel(x, y).0);
      assert!(!warm(universe.get_pixel(x, y).0), "none without the focus, at {x}, {y}");
    }
  }
  // and the two pictures are the same but for the reticle, the frames about the cursor, its marks on the rulers, the bar and that
  // control: no frame runs around the window, nor around the panel
  let word = {
    let a = &h.state().app;
    let (w, hh) = a.viewport_px();
    let (x, y) = a.cursor.expect("a cursor");
    let (left, _) = a.view.pixel_of(w, hh, x.div_euclid(32) * 32, y);
    (left - c / 2.0 - 6.0, left + 32.0 * c + 6.0)
  };
  for (i, (a, b)) in universe.pixels().zip(panel.pixels()).enumerate() {
    if a == b {
      continue;
    }
    let (x, y) = ((i as u32 % universe.width()) as f64, (i as u32 / universe.width()) as f64);
    let rings = ((x + 0.5 - cx).powi(2) + (y + 0.5 - cy).powi(2)).sqrt() <= 49.0;
    let frames = x >= word.0 && x <= word.1 && (y + 0.5 - cy).abs() <= c / 2.0 + 6.0;
    let rulers = (x - cx).abs() <= 2.0 && y <= STRIP as f64 + 14.0 || (y - cy).abs() <= 2.0 && x <= 14.0;
    let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
    assert!(rings || frames || rulers || bar.contains(at) || controls.iter().any(|c| c.expand(1.0).contains(at)), "the pixel at {x}, {y} tells who has the focus: {a:?} with the universe, {b:?} with the panel");
  }
}

/// spec: frame.focus-drawn, view.cursor
#[test]
fn with_no_cursor_in_sight_the_reticle_rests_in_the_middle_of_what_is_seen_and_c_puts_the_cursor_there() {
  let (mut h, rs) = far(4096, 4096);
  ch(&mut h.state_mut().app, 'c');
  assert!(h.state().app.cursor.is_none(), "guard: no cursor");
  let middle = |h: &H| {
    let f = h.state().app.layout.free.center();
    ((f.x as f64).round(), (f.y as f64).round())
  };
  let m = middle(&h);
  let img = shot(&mut h, &rs);
  let all = |img: &image::RgbaImage| img.pixels().filter(|p| accent(p.0)).count();
  assert!(ring(&img, m, 22.0, 26.0) >= 20, "its inner ring about the middle of the largest region no panel covers, {m:?}");
  assert_eq!(ring(&img, m, 22.0, 26.0), all(&img), "and nothing else in the focus colour: no cell framed, no mark on the rulers");
  // a panel over it: the middle is another, and the reticle goes there
  let at = egui::Rect::from_center_size(egui::pos2(m.0 as f32, m.1 as f32), vec2(500.0, 400.0));
  let app = &mut h.state_mut().app;
  let size = app.size;
  let p = app.settings.board.panel_mut(PanelId::Drawer);
  (p.place, p.shown) = (Place::of(at, size), Shown::Open);
  app.relayout();
  app.chrome_dirty = true;
  let n = middle(&h);
  assert!(!at.contains(egui::pos2(n.0 as f32, n.1 as f32)), "guard: the middle is elsewhere: {n:?}");
  let img = shot(&mut h, &rs);
  assert!(ring(&img, n, 22.0, 26.0) >= 20, "the reticle where the universe is seen, {n:?}");
  // C with the pointer nowhere over the universe: the cursor there
  ch(&mut h.state_mut().app, 'c');
  let (cx, cy, c) = cell_px(&h);
  assert!((cx - n.0).abs() <= c / 2.0 + 0.5 && (cy - n.1).abs() <= c / 2.0 + 0.5, "the cursor's cell at {cx}, {cy} is the one in the reticle at {n:?}");
  // the cursor out of sight, beyond the window or under the panel: the reticle is not lost with it
  for away in ["9000,4096", "under"] {
    let app = &mut h.state_mut().app;
    if away == "under" {
      let (w, hh) = app.viewport_px();
      app.cursor = Some(app.view.cell_at(w, hh, at.center().x as f64, at.center().y as f64));
    } else {
      app.view.pan_cells(4000, 0);
      app.send_view();
    }
    let img = shot(&mut h, &rs);
    assert!(ring(&img, n, 22.0, 26.0) >= 20, "{away}: the reticle rests in the middle");
  }
}

/// spec: frame.focus-drawn
#[test]
fn the_mark_of_the_focus_is_lit_where_the_display_has_the_headroom() {
  // a display of 1000 nits, paper white at 200: what is lit stands at three times paper white, its colour kept
  let size = vec2(1920.0, 1080.0);
  let mut settings = apart(size);
  settings.theme.halo = false;
  settings.theme.ground = false;
  let mut app = App::new(AppConfig { open: Some(ghl_ui::patterns::counter()), size, engines: Config::cpu(), settings, ..Default::default() });
  app.apply(Command::Display(ghl_ui::app::light::Display::hdr(1000.0, 200.0)));
  app.apply(Command::value("view.goto", "4096,4096"));
  let (mut h, rs) = harness_hdr(app);
  h.run_steps(3);
  let (cx, cy, c) = cell_px(&h);
  // the cell's frame, two points out from its left side
  let frame = |p: &common::gpu::Picture| (0..5).map(|k| p.nits((cx - c / 2.0 - 4.0) as u32 + k, cy as u32)).fold(0.0, f32::max);
  let linear = |v: u8| ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
  let on = nits(&mut h, &rs);
  let (accent, hot) = (linear(0xE6) * 200.0, linear(0xDA) * 200.0);
  assert!((frame(&on) - 3.0 * accent).abs() < 0.05 * accent, "the cursor's frame lit: {} nits, {accent} at paper white", frame(&on));
  press(&mut h.state_mut().app, Key::Tab);
  h.run_steps(3);
  let off = nits(&mut h, &rs);
  let bar = readouts_bar(&h).center();
  let at = off.nits(bar.x as u32, bar.y as u32);
  assert!((at - 3.0 * hot).abs() < 0.05 * hot, "the panel's bar lit: {at} nits, {hot} at paper white");
  assert!(frame(&off) < 200.0, "and the cursor's frame no more: {} nits", frame(&off));
}

/// The columns of a row (or the rows of a column) where the rulers' blue lies, in runs: each
/// run's middle.
fn runs(hits: impl Iterator<Item = (i64, bool)>) -> Vec<f64> {
  let mut out = Vec::new();
  let mut start: Option<i64> = None;
  let mut last = 0;
  for (i, hit) in hits {
    match (hit, start) {
      (true, None) => start = Some(i),
      (false, Some(s)) => {
        out.push((s + last) as f64 / 2.0);
        start = None;
      }
      _ => {}
    }
    last = i;
  }
  if let Some(s) = start {
    out.push((s + last) as f64 / 2.0);
  }
  out
}

/// spec: view.rulers
#[test]
fn the_rulers_number_the_cells_along_the_top_and_the_left_edge_and_go_with_them() {
  let (mut h, rs) = far(4096, 4096);
  // the ticks' own pixels: from four pixels a cell the lattice runs under the rulers, its heavy
  // lines as blue as a tick (`scale.grid`)
  undressed(&mut h.state_mut().app.settings);
  ch(&mut h.state_mut().app, 'c');
  let s = h.state().app.scale as f64;
  let check = |h: &H, img: &image::RgbaImage| -> (f64, f64) {
    let a = &h.state().app;
    let (w, hh) = a.viewport_px();
    let cpp = a.view.scale.cells_per_px();
    // every tick crosses the row just under the strip; the long ones alone reach a row by the
    // numbers, where the numbers lie right of their ticks and never on one: the top ruler's,
    // right of the readout
    let (band, deep) = ((STRIP as f64 + 2.5) * s, (STRIP as f64 + 9.5) * s);
    let from = (420.0 * s) as i64;
    // (short of the window's own border)
    let all = runs((from..(w - 4.0 * s) as i64).map(|x| (x, ink(px(img, x as f64, band)))));
    let top: Vec<f64> = all.iter().copied().filter(|&x| ink(px(img, x, deep))).collect();
    assert!(top.len() >= 4, "the top ruler has its long ticks: {top:?} of {all:?}");
    let gap = top[1] - top[0];
    assert!(gap >= 128.0 * s - 1.0 && gap < 256.0 * s, "long ticks at least 128 points apart, and fewer than twice that: {gap}");
    for pair in top.windows(2) {
      assert!((pair[1] - pair[0] - gap).abs() <= 1.0, "evenly: {top:?}");
    }
    // each on the left edge of a cell a power of two of cells apart, numbered by it
    let step = (gap * cpp).round() as i64;
    assert!(step.count_ones() == 1, "a power of two of cells apart: {step}");
    let labels = a.dynamic(&a.session.frame(), &a.session.status()).marks.rulers.expect("the rulers are shown").top;
    for &x in &top {
      let (cell, _) = a.view.cell_at(w, hh, x + 0.5, hh / 2.0);
      let left = a.view.pixel_of(w, hh, cell, 0).0 - 0.5 / cpp;
      assert!((left - x).abs() <= 1.0, "the tick at {x} lies on the left edge of cell {cell} ({left})");
      assert_eq!(cell.rem_euclid(step), 0, "on a cell {step} apart: {cell}");
      let words = labels.iter().find(|t| (t.px as f64 - left).abs() < 1.0).and_then(|t| t.label.clone()).expect("a number at each long tick");
      assert_eq!(words, cell.to_string().replace('-', "\u{2212}"), "numbered with its cell");
      let glyphs = ((x + 2.0 * s) as i64..(x + 30.0 * s) as i64).flat_map(|gx| (((STRIP as f64 + 5.0) * s) as i64..((STRIP as f64 + 12.0) * s) as i64).map(move |gy| (gx, gy))).filter(|&(gx, gy)| ink(px(img, gx as f64, gy as f64))).count();
      assert!(glyphs >= 6, "the number is drawn right of the tick at {x}: {glyphs} pixels");
    }
    // the short ticks between them, three to a step
    let fine = all.iter().filter(|&&x| x > top[0] && x < top[top.len() - 1] && !ink(px(img, x, deep))).count();
    assert_eq!(fine, 3 * (top.len() - 1), "three short ticks between each two long: {all:?}");
    // the left ruler, below the readout and the drawer's tab at the window's edge: its long ticks the same distance apart
    let from = a.layout.tab.map_or(300.0f64, |t| t.rect.max.y as f64 + 2.0).max(300.0);
    let left: Vec<f64> = runs(((from * s) as i64..(hh - 4.0 * s) as i64).map(|y| (y, ink(px(img, 2.5 * s, y as f64))))).into_iter().filter(|&y| ink(px(img, 9.5 * s, y))).collect();
    assert!(left.len() >= 2, "the left ruler has its long ticks: {left:?}");
    assert!((left[1] - left[0] - gap).abs() <= 1.0, "as far apart as the top's: {left:?}");
    for &y in &left {
      let (_, cell) = a.view.cell_at(w, hh, w / 2.0, y + 0.5);
      assert_eq!(cell.rem_euclid(step), 0, "the left ruler's tick at {y} on a cell {step} apart: {cell}");
      let glyphs = ((3.0 * s) as i64..(11.0 * s) as i64).flat_map(|gx| ((y - 30.0 * s) as i64..(y - 3.0 * s) as i64).map(move |gy| (gx, gy))).filter(|&(gx, gy)| ink(px(img, gx as f64, gy as f64))).count();
      assert!(glyphs >= 6, "its number is drawn above the tick at {y}, turned: {glyphs} pixels");
    }
    (top[0], gap)
  };
  let img = shot(&mut h, &rs);
  let (x0, gap) = check(&h, &img);
  // panned by ten cells, the ticks go with the cells
  let c = {
    let a = &h.state().app;
    1.0 / a.view.scale.cells_per_px()
  };
  {
    let a = &mut h.state_mut().app;
    a.view.pan_cells(-10, 0);
    a.send_view();
  }
  let img = shot(&mut h, &rs);
  let (x1, _) = check(&h, &img);
  let moved = ((x1 - x0) - 10.0 * c).rem_euclid(gap);
  assert!(moved < 1.0 || gap - moved < 1.0, "the ticks moved with the cells: from {x0} to {x1}, cells of {c}");
  // the clean view has no rulers
  h.state_mut().app.apply(Command::act("full.clean"));
  let a = &h.state().app;
  assert!(a.clean, "guard: the clean view");
  assert!(a.dynamic(&a.session.frame(), &a.session.status()).marks.rulers.is_none(), "the clean view keeps the universe alone, with no rulers");
}

/// spec: view.edge
#[test]
fn past_the_universes_edge_there_is_no_lattice_but_a_faint_hatch() {
  // the last column of cells, 64 pixels a cell: the universe ends a cell to the right of the
  // cursor's middle and a half
  let (mut h, rs) = far((1 << 61) - 1, 0);
  h.state_mut().app.apply(Command::value("view.scale", "64 px"));
  let img = shot(&mut h, &rs);
  let (cx, cy, c) = cell_px(&h);
  let edge = cx + c / 2.0;
  // rows clear of the cursor's marks and of the word's frame
  let rows: Vec<f64> = (0..120).map(|i| cy - 3.0 * c - i as f64).collect();
  let lit = |p: [u8; 4]| p[0].max(p[1]).max(p[2]) > 8;
  let line = |x: f64| rows.iter().filter(|&&y| lit(px(&img, x, y))).count() as f64 >= 0.9 * rows.len() as f64;
  let inside = ((edge - 400.0) as i64..(edge - 4.0) as i64).filter(|&x| line(x as f64)).count();
  let outside = ((edge + 4.0) as i64..(edge + 400.0) as i64).filter(|&x| line(x as f64)).count();
  assert!(inside >= 5, "the lattice inside: {inside} lines");
  assert_eq!(outside, 0, "none past the edge");
  let (mut n, mut on) = (0, 0);
  for &y in &rows {
    for x in (edge + 4.0) as i64..(edge + 400.0) as i64 {
      n += 1;
      on += lit(px(&img, x as f64, y)) as usize;
    }
  }
  let share = on as f64 / n as f64;
  assert!((0.04..0.2).contains(&share), "a faint hatch past it: {share:.3} of its pixels lit");
}
