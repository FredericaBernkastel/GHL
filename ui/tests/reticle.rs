//! The cell cursor and the rulers as a person sees them (ui/spec.html, Anatomy of the window: the
//! universe; the main window's drawing, its callout 3): the window rendered and read back, on an
//! empty stretch of the universe, where every pixel that is not black is a mark.

mod common;

use common::{e2e::*, *};
use egui::vec2;
use ghl::Config;
use ghl_ui::{
  app::{
    scene::{CursorMark, Dynamic},
    App, AppConfig, Command,
  },
  board::{PanelId, Shown},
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
  settings.light.halo = false;
  settings.light.ground = false;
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
  // C takes the cursor away, and every mark of it
  {
    let a = &mut h.state_mut().app;
    ch(a, 'c');
    assert!(a.cursor.is_none(), "guard: the cursor is off");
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
fn the_reticle_about_the_cursor_turns_with_the_clock_and_comes_round_again() {
  let at = |turn: f32| {
    let d = Dynamic { cursor: Some(CursorMark { cell: [1000.0, 600.0, 5.0, 5.0], word: [1000.0, 600.0, 160.0, 5.0], turn }), ..Default::default() };
    reticle::marks(&d, [1920, 1080], 1.0).cursor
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
  assert_ne!(at(4.5), still, "four seconds and a half on, it has turned");
  // its rings turn in 72 and in 40 seconds: in 360 both have come round
  let again = at(360.0);
  assert_eq!(again.len(), still.len(), "come round, the same marks");
  for (a, b) in again.iter().zip(&still) {
    assert!((a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3 && (a.rgba[3] - b.rgba[3]).abs() < 1e-3, "come round, the same marks: {a:?} and {b:?}");
  }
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
  h.state_mut().app.settings.scale.grid = false;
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
    let labels = a.dynamic(&a.session.frame(), &a.session.status()).rulers.expect("the rulers are shown").top;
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
    // the left ruler, below the readout: its long ticks the same distance apart
    let left: Vec<f64> = runs(((300.0 * s) as i64..(hh - 4.0 * s) as i64).map(|y| (y, ink(px(img, 2.5 * s, y as f64))))).into_iter().filter(|&y| ink(px(img, 9.5 * s, y))).collect();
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
  assert!(a.dynamic(&a.session.frame(), &a.session.status()).rulers.is_none(), "the clean view keeps the universe alone, with no rulers");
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
