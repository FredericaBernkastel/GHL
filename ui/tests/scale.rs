//! Scale and antialiasing (ui/spec.html): what a pixel shows at every scale, read back from the
//! frame in linear light (8-bit sRGB would round the half-greys).

use crate::common;

use common::{gpu::*, *};
use egui::vec2;
use ghl_ui::app::{App, AppConfig, Command, PointerCmd, Scale, ViewState};

const F16: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// An app of `w × h` points with a pattern of its own, on the host's engines, without HDR: paper
/// white is 1.0 in the target. On black (`light.ground`), without the lattice and its crosses
/// (`scale.grid`, `scale.crosses`): a pixel read is its cells' light alone.
fn sized(path: std::path::PathBuf, w: f32, h: f32) -> App {
  let mut s = on_black();
  undressed(&mut s);
  App::new(AppConfig { open: Some(path), size: vec2(w, h), engines: ghl::Config::cpu(), settings: s, ..Default::default() })
}

fn view(app: &mut App, scale: Scale, cx: i64, cy: i64) {
  app.view = ViewState::centred(cx, cy, scale);
  app.send_view();
  settle(app);
}

/// A checkerboard of 2^16 cells a side, as a macrocell: an 8 × 8 leaf, and a node of four of the
/// one below at every level up to 16.
fn checkerboard() -> std::path::PathBuf {
  let mut s = String::from("[M2] (ghl-ui tests)\n#R B3/S23\n");
  for r in 0..8 {
    s.push_str(if r % 2 == 0 { "*.*.*.*." } else { ".*.*.*.*" });
    s.push('$');
  }
  s.push('\n');
  for k in 4..=16 {
    let c = k - 3;
    s.push_str(&format!("{k} {c} {c} {c} {c}\n"));
  }
  scratch("checkerboard.mc", s.as_bytes())
}

/// spec: scale.density
#[test]
fn a_checkerboard_at_a_pixel_for_64_cells_a_side_is_an_even_half_grey_at_every_pan_offset() {
  let mut app = sized(checkerboard(), 640.0, 360.0);
  let b = app.session.with(|u| u.bounding_box()).expect("a checkerboard");
  assert_eq!((b.w, b.h), (65536, 65536));
  let (cx, cy) = (b.x + 32768, b.y + 32768);
  view(&mut app, Scale::Cells(6), cx, cy);
  let mut off = Offscreen::new(&app, F16);
  // a cell at a time across a block, and a few fractions of a pixel, both ways
  for k in 0..70 {
    if k > 0 {
      if k % 7 == 0 {
        app.view.pan_px(0.37, 0.21);
      } else {
        app.view.pan_cells(1, if k % 3 == 0 { 1 } else { 0 });
      }
      app.send_view();
      settle(&mut app);
    }
    let pic = off.render(&mut app);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for y in 2..pic.h - 2 {
      for x in 2..pic.w - 2 {
        let c = pic.at(x, y);
        lo = lo.min(c[0].min(c[1]).min(c[2]));
        hi = hi.max(c[0].max(c[1]).max(c[2]));
      }
    }
    assert!((lo - 0.5).abs() < 0.001 && (hi - 0.5).abs() < 0.001, "at offset {k}: between {lo} and {hi}, not an even half of paper white");
  }
  assert_eq!(app.gain, 0, "half its cells live: no gain");
}

/// spec: scale.steady
#[test]
fn a_pan_by_one_pixel_of_a_zoomed_out_view_only_moves_the_picture() {
  let mut app = sized(research("hutton32b/hutton32b_8bit_counter.rle"), 640.0, 360.0);
  for k in [1u32, 3] {
    view(&mut app, Scale::Cells(k), 95, 98);
    let mut off = Offscreen::new(&app, F16);
    let a = off.render(&mut app);
    app.view.pan_px(1.0, 0.0);
    app.send_view();
    settle(&mut app);
    let b = off.render(&mut app);
    for y in 0..a.h {
      for x in 0..a.w - 1 {
        assert_eq!(b.at(x, y), a.at(x + 1, y), "at 2^{k} cells a pixel, pixel {x},{y} is its right neighbour's of before");
      }
    }
  }
}

/// spec: scale.any
#[test]
fn between_two_powers_of_two_a_pixel_is_the_mean_of_what_it_covers() {
  let mut app = sized(research("hutton32b/hutton32b_8bit_counter.rle"), 640.0, 360.0);
  app.apply(Command::value("file.soup", "256 B3/S23 7"));
  settle(&mut app);
  let live = app.session.with(|u| u.population()) as f64;
  // by name
  app.apply(Command::value("view.scale", "3 pixels a cell"));
  assert_eq!(app.view.scale, Scale::Px(3));
  app.apply(Command::value("view.scale", "2^10"));
  assert_eq!(app.view.scale, Scale::Cells(10));
  app.apply(Command::value("view.scale", "0.5 cells a pixel"));
  assert!(matches!(app.message, Some(ghl_ui::app::Message::Refusal(_))), "above one pixel a cell a scale is whole");
  app.apply(Command::value("view.scale", "1.5 cells a pixel"));
  let Scale::Fine(q) = app.view.scale else { panic!("a scale between two powers of two: {:?}", app.view.scale) };
  let cpp = app.view.scale.cells_per_px();
  assert!((cpp - 1.5).abs() < 0.01, "{cpp}");
  view(&mut app, Scale::Fine(q), 128, 128);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  // every live cell gives its light to the pixels it covers, by area: the sum is the cells over
  // the area of a pixel, and no pixel is brighter than white
  let sum: f64 = pic.px.iter().map(|c| c[1] as f64).sum();
  let want = live / (cpp * cpp);
  assert!((sum - want).abs() / want < 0.01, "the picture's light {sum:.1}, the cells' {want:.1}");
  assert!(pic.px.iter().all(|c| c[1] <= 1.0005));
  // the wheel with Ctrl: a quarter of a power of two a notch, a pixel a cell above one
  app.apply(Command::Pointer(PointerCmd::Nudge(1.0, egui::pos2(320.0, 180.0))));
  let z = app.view.scale.cells_per_px();
  assert!((z / cpp - 2f64.powf(-0.25)).abs() < 0.01, "{z}");
  app.view.scale = Scale::Px(3);
  app.apply(Command::Pointer(PointerCmd::Nudge(1.0, egui::pos2(320.0, 180.0))));
  assert_eq!(app.view.scale, Scale::Px(4));
}

/// spec: scale.gain
#[test]
fn a_sparse_universe_far_out_is_lifted_by_a_gain_the_readout_says() {
  let mut app = sized(scratch("gain-glider.rle", GLIDER.as_bytes()), 640.0, 360.0);
  view(&mut app, Scale::Cells(20), 1, 1);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  let top = pic.px.iter().map(|c| c[1]).fold(0.0, f32::max);
  assert!((0.5..=1.0).contains(&top), "five cells in a block of 2^40 are seen, between half of paper white and white: {top}");
  assert_eq!(app.gain, 37, "lifted by 2^37");
  let words = app.scale_words();
  assert!(words.contains("×137,438,953,472"), "the readout says by how much: {words}");
  // a dense view is not lifted
  view(&mut app, Scale::Px(4), 1, 1);
  off.render(&mut app);
  assert_eq!(app.gain, 0);
  assert!(!app.scale_words().contains("×137"), "and says none");
}

/// spec: scale.large
#[test]
fn past_a_pixel_a_cell_cells_are_sharp_squares_of_whole_pixels() {
  let mut app = sized(research("hutton32b/hutton32b_8bit_counter.rle"), 640.0, 360.0);
  view(&mut app, Scale::Px(3), 95, 98);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  let (pw, ph) = app.viewport_px();
  let p = app.view.placed(pw, ph);
  assert_eq!(p.cell_px, 3.0);
  // every pixel of a cell's square is the same
  for j in 0..(ph as i64 / 3 - 1) {
    for i in 0..(pw as i64 / 3 - 1) {
      // the first pixel whose middle is in the cell
      let (x0, y0) = ((p.px0 + i as f64 * 3.0 - 0.5).ceil(), (p.py0 + j as f64 * 3.0 - 0.5).ceil());
      if x0 < 0.0 || y0 < 0.0 {
        continue;
      }
      let (x0, y0) = (x0 as u32, y0 as u32);
      if x0 + 3 > pic.w || y0 + 3 > pic.h {
        continue;
      }
      let c = pic.at(x0, y0);
      for (dx, dy) in [(1, 0), (2, 0), (0, 1), (1, 1), (2, 2), (0, 2)] {
        assert_eq!(pic.at(x0 + dx, y0 + dy), c, "cell {i},{j}");
      }
    }
  }
}

/// spec: scale.grid
#[test]
fn from_four_pixels_a_cell_the_lattice_lies_between_cells_heavier_every_ten() {
  let rows: String = (0..30).map(|_| "30o$").collect();
  let mut app = sized(scratch("grid-block.rle", format!("x = 30, y = 30, rule = B3/S23\n{rows}!\n").as_bytes()), 320.0, 180.0);
  app.settings.scale.grid = true;
  view(&mut app, Scale::Px(10), 15, 15);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  let (pw, ph) = app.viewport_px();
  let p = app.view.placed(pw, ph);
  let first = |cell: i64| (p.px0 + (cell - p.view.x) as f64 * 10.0) as u32;
  let firsty = |cell: i64| (p.py0 + (cell - p.view.y) as f64 * 10.0) as u32;
  // inside a live cell: white; its first column: the lattice mixed in, still nearer white
  let (x, y) = (first(13) + 5, firsty(13) + 5);
  assert_eq!(pic.at(x, y)[1], 1.0);
  let light = pic.at(first(13), y)[1];
  let heavy = pic.at(first(10), y)[1];
  assert!(light < 1.0 && light > 0.5, "a line, and no pixel of the cell lost to it: {light}");
  assert!(heavy < light && heavy > 0.5, "heavier every ten cells: {heavy}");
  // switched off, there is none
  app.settings.scale.grid = false;
  let pic = off.render(&mut app);
  assert_eq!(pic.at(first(13), y)[1], 1.0);
  app.settings.scale.grid = true;
  // from four pixels a cell, where Golly draws its grid, a line on the cell's first column; at
  // three, none
  for (n, drawn) in [(4u32, true), (3, false)] {
    view(&mut app, Scale::Px(n), 15, 15);
    let pic = off.render(&mut app);
    let p = app.view.placed(pw, ph);
    let x = (p.px0 + (13 - p.view.x) as f64 * n as f64).ceil() as u32;
    let y = (p.py0 + (13 - p.view.y) as f64 * n as f64).ceil() as u32 + n / 2;
    let g = pic.at(x, y)[1];
    if drawn {
      assert!(g < 1.0 && g > 0.5, "a line at {n} pixels a cell, and no pixel of the cell lost to it: {g}");
      assert_eq!(pic.at(x + 1, y)[1], 1.0, "the cell's other pixels are its own at {n} pixels a cell");
    } else {
      assert_eq!(g, 1.0, "no lattice at {n} pixels a cell");
    }
  }
}

/// A view gone out by several powers of two at once has the frame before in it until the next has come, many of its cells in a pixel: as light as the
/// next will be, cells and ground.
/// spec: scale.density
#[test]
fn the_frame_before_is_as_light_under_a_view_gone_far_out() {
  let file = scratch("half.rle", format!("x = 320, y = 360, rule = B3/S012345678\n{}!\n", "320o$".repeat(360)).as_bytes());
  let mut app = sized(file, 640.0, 360.0);
  app.settings.theme.ground = true;
  for k in [1, 2, 3, 5] {
    // the left half of the window live, the right half empty, at a pixel a cell
    view(&mut app, Scale::Px(1), 320, 180);
    let before = app.session.frame();
    let mut off = Offscreen::new(&app, F16);
    off.render_frame(&mut app, before.clone());
    app.view = ViewState::centred(320, 180, Scale::Cells(k));
    let was = off.render_frame(&mut app, before);
    app.send_view();
    settle(&mut app);
    let mut is = off.render(&mut app);
    while off.res.sending() {
      is = off.render(&mut app);
    }
    for (x, what) in [(320 - (160 >> k), "live"), (320 + (160 >> k), "empty")] {
      let (a, b) = (was.at(x, 180), is.at(x, 180));
      assert!(if what == "live" { b[1] == 1.0 } else { b[1] > 0.001 && b[1] < 0.1 }, "guard: {what} at 2^{k}: {b:?}");
      assert!((0..3).all(|c| (a[c] - b[c]).abs() <= 0.02 * b[c]), "{what} at 2^{k} cells a pixel: {a:?}, then {b:?}");
    }
  }
}

const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// An app of `w × h` points as shipped but for its board, which has no panel on it: nothing for the crosses to keep out of
/// but the strip, the rulers, the window's edges, and what the closed panels leave there ([`clear`]).
fn bare(path: std::path::PathBuf, w: f32, h: f32, scale: f32) -> App {
  let mut s = apart(vec2(w, h));
  (s.dressing.dust, s.dressing.corners) = (false, false);
  s.board.panels.iter_mut().for_each(|p| p.shown = ghl_ui::board::Shown::Closed);
  App::new(AppConfig { open: Some(path), size: vec2(w, h), scale, engines: ghl::Config::cpu(), settings: s, ..Default::default() })
}

/// Whether a cross about a pixel is clear of what stands in the window though no panel does: the closed ones' lamps and the
/// drawer's tab.
fn clear(app: &App, (x, y): (i64, i64)) -> bool {
  let at = egui::pos2(x as f32 / app.scale, y as f32 / app.scale);
  !app.layout.lamps().into_iter().chain(app.layout.tab.map(|t| t.rect)).any(|r| r.expand(8.0).shrink(0.01).contains(at))
}

/// The window's universe with the crosses and without them: one picture each.
fn with_and_without(app: &mut App, off: &mut Offscreen) -> (Picture, Picture) {
  let mut on = off.render(app);
  // (a zoomed-out frame is shown once all of it is sent)
  while off.res.sending() {
    on = off.render(app);
  }
  app.settings.dressing.floor = false;
  let without = off.render(app);
  app.settings.dressing.floor = true;
  (on, without)
}

/// The pixels of the crosses about `mids`, each with arms of `arm` pixels, whole.
fn crosses_at(mids: &[(i64, i64)], arm: i64) -> std::collections::HashSet<(i64, i64)> {
  mids.iter().flat_map(|&(x, y)| (-arm..=arm).flat_map(move |d| [(x + d, y), (x, y + d)])).collect()
}

/// The device pixel a cell begins at along one axis, its place the centre's (`c`, `f`) in the middle of `size` pixels: the first
/// whose middle is in it, worked out in whole numbers but for the fraction of a cell.
fn begins(p: ghl_ui::app::view::Pos, cells_a_px: f64, size: f64, cell: i128) -> i64 {
  (size / 2.0 + ((cell - p.c as i128) as f64 - p.f) / cells_a_px - 0.5).ceil() as i64
}

/// `under` with the kit's cross on it: the chrome at 70 %, on sRGB values (`.k-cross`).
fn crossed(under: [f32; 4]) -> [f32; 3] {
  let c = ghl_ui::compose::theme::Ink::chrome();
  [c.r(), c.g(), c.b()].iter().zip(under).map(|(&c, u)| 0.7 * c as f32 + 0.3 * u).collect::<Vec<_>>().try_into().expect("three primaries")
}

/// spec: scale.crosses
#[test]
fn below_four_pixels_a_cell_a_cross_marks_every_corner_of_a_tile_under_the_cells() {
  // soup over the tiles about the origin; round them the universe is empty
  let mut app = bare(scratch("crosses.rle", GLIDER.as_bytes()), 1281.0, 723.0, 1.0);
  app.apply(Command::value("file.soup", "200 B3/S23 7"));
  settle(&mut app);
  let (pw, ph) = app.viewport_px();
  for (px, format) in [(1u32, SRGB), (2, SRGB), (3, SRGB), (3, F16)] {
    view(&mut app, Scale::Px(px), 37, -21);
    let mut off = Offscreen::new(&app, format);
    let (on, without) = with_and_without(&mut app, &mut off);
    // the corners there are, by the view alone; a cross is where the whole of it clears the edges and the rulers
    let mids: Vec<(i64, i64)> = (-20..20)
      .flat_map(|ty| (-20..20).map(move |tx| (64 * tx, 64 * ty)))
      .map(|(x, y)| (begins(app.view.x, 1.0 / px as f64, pw, x), begins(app.view.y, 1.0 / px as f64, ph, y)))
      .filter(|&(x, y)| x > 20 && y > 64 && (x as f64) < pw - 8.0 && (y as f64) < ph - 8.0 && clear(&app, (x, y)))
      .collect();
    assert!(mids.len() >= [150, 40, 15][px as usize - 1], "guard: {} corners in view at {px} pixels a cell", mids.len());
    let marks = crosses_at(&mids, 6);
    let p = app.view.placed(pw, ph);
    let (cells, _) = frame_and_universe(&app, &app.session.frame());
    let (mut on_ground, mut hidden) = (0, 0);
    for y in 0..on.h {
      for x in 0..on.w {
        let (i, j) = (((x as f64 + 0.5 - p.px0) / px as f64).floor() as usize, ((y as f64 + 0.5 - p.py0) / px as f64).floor() as usize);
        let live = cells[j * p.view.w as usize + i] != 0;
        let (a, b) = (on.at(x, y), without.at(x, y));
        if live || !marks.contains(&(x as i64, y as i64)) {
          assert_eq!(a, b, "{px} pixels a cell: pixel {x}, {y}, {}", if live { "a live cell's, is its own" } else { "on no cross, is as without them" });
          hidden += u32::from(live && marks.contains(&(x as i64, y as i64)));
          continue;
        }
        on_ground += 1;
        // (the window's target has linear light, paper white 1: the drawing's colour all the same)
        let srgb = |c: [f32; 4]| if format == F16 { c.map(|v| 255.0 * ghl_ui::compose::theme::from_linear(v)) } else { c };
        let (got, want) = (srgb(a), crossed(srgb(b)));
        assert!((0..3).all(|k| (got[k] - want[k]).abs() <= 1.0), "{px} pixels a cell: pixel {x}, {y} of a cross is {got:?}, not {want:?}");
      }
    }
    assert!(on_ground > 20 * mids.len() / 2 && hidden > 50, "guard: {on_ground} pixels of crosses on the ground, {hidden} under live cells");
  }
}

/// Those of `mids` that have a cross of arms of `arm` pixels in the first picture, where the second has none.
fn seen(on: &Picture, without: &Picture, mids: &[(i64, i64)], arm: i64) -> Vec<(i64, i64)> {
  let differs = |&(x, y): &(i64, i64)| x >= 0 && y >= 0 && x < on.w as i64 && y < on.h as i64 && on.at(x as u32, y as u32) != without.at(x as u32, y as u32);
  mids.iter().copied().filter(|&m| crosses_at(&[m], arm).iter().any(differs)).collect()
}

/// spec: scale.crosses
#[test]
fn the_crosses_of_the_main_windows_drawing_are_the_programs() {
  // the drawing's place in the universe and the board as shipped, the universe empty so that no cell hides a cross
  let glider = scratch("drawn-crosses.rle", GLIDER.as_bytes());
  let mut app = App::new(AppConfig { open: Some(glider), size: vec2(2560.0, 1440.0), engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
  app.view = ViewState { x: ghl_ui::app::view::Pos { c: 320, f: 0.0 }, y: ghl_ui::app::view::Pos { c: 206, f: 2.0 / 3.0 }, scale: Scale::Px(3) };
  app.send_view();
  settle(&mut app);
  let spec = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec.html")).expect("the specification");
  let number = |s: &str, after: &str| s.split_once(after).and_then(|(_, r)| r.split_once("px")).and_then(|(n, _)| n.parse::<i64>().ok());
  let drawn: Vec<(i64, i64)> = spec
    .lines()
    .filter(|l| l.starts_with(r#"<i class="k-cross" style=""#))
    .map(|l| (number(l, "left:").expect("across"), number(l, "top:").expect("down")))
    .collect();
  assert!(drawn.len() > 40, "guard: the drawing's crosses: {}", drawn.len());
  let mut off = Offscreen::new(&app, SRGB);
  let (on, without) = with_and_without(&mut app, &mut off);
  let corners: Vec<(i64, i64)> = (-1..9).flat_map(|j| (-2..13).map(move |i| (320 + 192 * i, 100 + 192 * j))).collect();
  let seen = seen(&on, &without, &corners, 6);
  let missing: Vec<_> = drawn.iter().filter(|m| !seen.contains(m)).collect();
  // two that the tip of the tool under the drawing's pointer lies over
  let more: Vec<_> = seen.iter().filter(|m| !drawn.contains(m) && ![(1088, 100), (1280, 100)].contains(m)).collect();
  assert!(missing.is_empty() && more.is_empty(), "drawn and not in the window: {missing:?}; in the window and not drawn: {more:?}");
}

/// spec: scale.crosses
#[test]
fn zoomed_out_a_cross_stands_where_two_numbers_of_the_rulers_meet_however_far_out_and_wherever() {
  let mut app = bare(scratch("far-crosses.rle", GLIDER.as_bytes()), 1280.0, 720.0, 1.0);
  let (pw, ph) = app.viewport_px();
  let mut off = Offscreen::new(&app, SRGB);
  let far = (1i64 << 60) + 12345;
  let mut most = 0;
  for scale in [Scale::Fine(64), Scale::Cells(1), Scale::Fine(400), Scale::Cells(5), Scale::Cells(13), Scale::Cells(40), Scale::Cells(54), Scale::Cells(57), Scale::Cells(58), Scale::Cells(62)] {
    for (cx, cy) in [(1, 1), (far, -far)] {
      view(&mut app, scale, cx, cy);
      let (on, without) = with_and_without(&mut app, &mut off);
      let (f, st) = app.frame();
      let rulers = app.dynamic(&f, &st).marks.rulers.expect("the rulers");
      let numbered = |t: &[ghl_ui::app::scene::Tick]| t.iter().filter(|t| t.label.is_some()).map(|t| t.px as i64).collect::<Vec<_>>();
      let (across, down) = (numbered(&rulers.top), numbered(&rulers.left));
      for v in [&across, &down] {
        assert!(v.windows(2).all(|w| w[1] - w[0] >= 128), "{scale:?}: closer than 128 pixels: {v:?}");
      }
      // whole, or not there: clear of the rulers and of the window's edges, and no arm past the universe's
      let cpp = scale.cells_per_px();
      let ends = |p, size| (begins(p, cpp, size, -(1 << 61)), begins(p, cpp, size, 1 << 61));
      let ((x0, x1), (y0, y1)) = (ends(app.view.x, pw), ends(app.view.y, ph));
      let mids: Vec<(i64, i64)> = down
        .iter()
        .flat_map(|&y| across.iter().map(move |&x| (x, y)))
        .filter(|&(x, y)| x > 20 && y > 64 && x < 1272 && y < 712 && x - 6 >= x0 && x + 6 < x1 && y - 6 >= y0 && y + 6 < y1 && clear(&app, (x, y)))
        .collect();
      most = most.max(mids.len());
      assert_eq!(mids.is_empty(), scale == Scale::Cells(62), "guard: {scale:?} at {cx}, {cy}: {} crosses", mids.len());
      let marks = crosses_at(&mids, 6);
      for y in 0..on.h {
        for x in 0..on.w {
          let crossed = marks.contains(&(x as i64, y as i64));
          // (a pixel lit by the glider shows no ground)
          let lit = without.at(x, y)[1] > 60.0;
          assert!((on.at(x, y) != without.at(x, y)) == crossed || lit, "{scale:?} at {cx}, {cy}: pixel {x}, {y}: {:?}, without the crosses {:?}", on.at(x, y), without.at(x, y));
        }
      }
    }
  }
  assert!((30..60).contains(&most), "guard: a calm picture: {most} crosses at the most");
}

/// spec: scale.crosses
#[test]
fn the_crosses_move_with_the_view_and_never_by_themselves() {
  let mut app = bare(scratch("moved-crosses.rle", GLIDER.as_bytes()), 900.0, 600.0, 1.0);
  app.settings.theme.ground = false;
  view(&mut app, Scale::Px(2), 5, 5);
  let mut off = Offscreen::new(&app, SRGB);
  let a = off.render(&mut app);
  let t = app.now;
  app.tick(t + 3600.0);
  assert!(off.render(&mut app).px == a.px, "an hour later the picture is what it was");
  // a pan by pixels, across and down: the cells and the crosses with it (off the edges, where a cross comes or goes whole)
  app.view.pan_px(1.0, 3.0);
  app.send_view();
  settle(&mut app);
  let b = off.render(&mut app);
  let mut lit = 0;
  // (and over the closed panels' lamps, which the crosses keep clear of)
  let foot = app.layout.lamps().expect("every panel closed").min.y as u32 - 24;
  for y in 80..foot {
    for x in 40..a.w - 40 {
      assert_eq!(b.at(x, y), a.at(x + 1, y + 3), "pixel {x}, {y}");
      lit += usize::from(b.at(x, y)[2] > 100.0);
    }
  }
  assert!(lit > 25 * 15, "guard: crosses were read: {lit} pixels");
}

/// spec: scale.crosses
#[test]
fn no_cross_is_under_a_panel_or_beside_the_universe_alone_and_each_is_whole_at_any_scale_of_the_display() {
  use ghl_ui::{
    app::PanelCmd,
    board::Edges,
    layout::{PanelId, STRIP},
  };
  let glider = scratch("panel-crosses.rle", GLIDER.as_bytes());
  // the corners in view whose cross is clear of the window's edges and of the rulers: those a panel is over, or nearer to than
  // eight points, or so the closed panels' lamps or the drawer's tab, and the others; and how long an arm is
  let corners = |app: &App| {
    let (pw, ph) = app.viewport_px();
    let (s, cpp) = (app.scale as f64, app.view.scale.cells_per_px());
    let every = if 64.0 / cpp >= 64.0 * s { 64 } else { app.view.step(128.0 * s) };
    let along = |p: ghl_ui::app::view::Pos, size: f64, from: f64| {
      let first = (p.c as i128 - (size * cpp) as i128).div_euclid(every) * every;
      (0..).map(move |k| begins(p, cpp, size, first + k * every)).skip_while(move |&x| x as f64 <= from).take_while(move |&x| (x as f64) < size - 8.0 * s).collect::<Vec<_>>()
    };
    let (xs, ys) = (along(app.view.x, pw, 20.0 * s), along(app.view.y, ph, (STRIP as f64 + 20.0) * s));
    let all: Vec<(i64, i64)> = ys.iter().flat_map(|&y| xs.iter().map(move |&x| (x, y))).collect();
    // (Selection has its head over its panel, and its key under it)
    let whole = |p: &ghl_ui::layout::PanelBox| {
      let over = p.vis_above();
      egui::Rect::from_min_max(p.rect.min - vec2(0.0, over), p.rect.max + vec2(0.0, if over > 0.0 { ghl_ui::vis::BELOW } else { 0.0 }))
    };
    let kept: Vec<egui::Rect> = app.layout.drawn().into_iter().map(whole).chain(app.layout.lamps()).chain(app.layout.tab.map(|t| t.rect)).collect();
    let near = |&(x, y): &(i64, i64)| kept.iter().any(|r| r.expand(8.0).shrink(0.01).contains(egui::pos2(x as f32 / app.scale, y as f32 / app.scale)));
    let (under, clear): (Vec<_>, Vec<_>) = all.into_iter().partition(near);
    (under, clear, (6.0 * s).round() as i64)
  };
  for (w, h, scale, px) in [(1920.0, 1080.0, 1.0, 2), (1920.0, 1080.0, 1.0, 1), (1280.0, 720.0, 1.5, 2), (1280.0, 720.0, 1.25, 1), (640.0, 360.0, 1.0, 1)] {
    let what = format!("{w} × {h} at {scale} pixels a point, {px} pixels a cell");
    let mut app = App::new(AppConfig { open: Some(glider.clone()), size: vec2(w, h), scale, engines: ghl::Config::cpu(), settings: settings(), ..Default::default() });
    view(&mut app, Scale::Px(px), 9, -4);
    let mut off = Offscreen::new(&app, SRGB);
    let (on, without) = with_and_without(&mut app, &mut off);
    let (under, clear, arm) = corners(&app);
    assert!(under.len() > 3 && clear.len() > 3, "guard: {what}: {} corners under panels, {} clear", under.len(), clear.len());
    assert_eq!(seen(&on, &without, &under, arm), [], "{what}: under a panel");
    let marks = crosses_at(&clear, arm);
    let off_marks = (0..on.h).flat_map(|y| (0..on.w).map(move |x| (x, y))).filter(|&(x, y)| (on.at(x, y) != without.at(x, y)) != marks.contains(&(x as i64, y as i64))).filter(|&(x, y)| without.at(x, y)[1] < 60.0).count();
    assert_eq!(off_marks, 0, "{what}: pixels of a cross that is not whole, or none that should have one");
    if px == 2 && scale == 1.0 {
      // a panel dragged: the crosses come out from under it, and those it comes over go
      let p = *app.layout.panel(PanelId::Drawer).expect("the drawer");
      let at = p.rect.min + vec2(60.0, 12.0);
      for c in [PanelCmd::Begin(PanelId::Drawer, Edges::MOVE, at), PanelCmd::To(at + vec2(500.0, 120.0), ghl_ui::gesture::Snapping::Off), PanelCmd::End] {
        app.apply(Command::Panel(c));
      }
      assert!(app.layout.panel(PanelId::Drawer).is_some_and(|q| q.rect.min.x > p.rect.min.x + 300.0), "guard: moved");
      let (now_under, now_clear, _) = corners(&app);
      assert!(now_clear.iter().any(|m| under.contains(m)) && now_under.iter().any(|m| clear.contains(m)), "guard: some of each");
      let (on, without) = with_and_without(&mut app, &mut off);
      assert_eq!((seen(&on, &without, &now_under, arm), seen(&on, &without, &now_clear, arm)), (vec![], now_clear), "the drawer dragged");
      // the universe alone, and the test card in its place: none
      for key in ["full.clean", "light.card"] {
        app.apply(Command::act(key));
        let (on, without) = with_and_without(&mut app, &mut off);
        assert!(on.px == without.px, "{key}: nothing of the crosses");
      }
    }
    if px == 1 && scale == 1.0 {
      // under a plate the universe is a haze without them, whatever is clear of the panels the board has
      let m = clear[clear.len() / 2];
      let plate = egui::Rect::from_center_size(egui::pos2(m.0 as f32, m.1 as f32), vec2(90.0, 70.0));
      let with = off.paint(&mut app, plate, true);
      app.settings.dressing.floor = false;
      let none = off.paint(&mut app, plate, true);
      let inside = |k: usize| plate.contains(egui::pos2((k as u32 % with.w) as f32 + 0.5, (k as u32 / with.w) as f32 + 0.5));
      let differ: Vec<bool> = with.px.iter().zip(&none.px).enumerate().filter(|(_, (a, b))| a != b).map(|(k, _)| inside(k)).collect();
      assert!(!differ.is_empty() && !differ.contains(&true), "{} pixels beside the plate differ, {} under it", differ.iter().filter(|i| !**i).count(), differ.iter().filter(|i| **i).count());
    }
  }
  // from four pixels a cell, where the lattice's lines are drawn, none
  let mut app = bare(glider, 800.0, 500.0, 1.0);
  view(&mut app, Scale::Px(4), 0, 0);
  let mut off = Offscreen::new(&app, SRGB);
  let (on, without) = with_and_without(&mut app, &mut off);
  let (_, clear, _) = corners(&app);
  assert!(clear.len() >= 3, "guard: corners in view: {}", clear.len());
  for (x, y) in clear {
    // (an arm would go across the lattice's cells, over pixels its lines leave alone)
    for (x, y) in [(x - 2, y - 2), (x + 2, y + 2), (x + 5, y + 1)] {
      assert_eq!(on.at(x as u32, y as u32), without.at(x as u32, y as u32), "guard: the ground between the lines");
    }
    let (got, ground) = (on.at(x as u32 + 5, y as u32), without.at(x as u32 + 5, y as u32));
    assert!(ground[1] > 60.0 || got[2] < crossed(ground)[2] - 30.0, "the lattice's line, or the glider, and no arm of a cross at {x}, {y}: {got:?}");
  }
}

/// The rule's colours in linear light.
fn linear(app: &App) -> Vec<[f32; 3]> {
  app.linear_palette()
}

/// spec: scale.colour
#[test]
fn zoomed_out_a_block_of_a_rule_of_many_states_is_the_mean_of_its_cells_colours() {
  let mut app = sized(research("presets/hutton32b_8bit_counter.rle"), 640.0, 360.0);
  assert!(app.doc.rule.states() > 2);
  view(&mut app, Scale::Cells(2), 95, 98);
  let f = app.session.frame();
  assert!(matches!(f.pixels, ghl::live::Pixels::Colours { .. }), "the engine gives each block's colour");
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  assert_eq!(app.gain, 0, "dense enough: no gain");
  let (pw, ph) = app.viewport_px();
  let p = app.view.placed(pw, ph);
  let pal = linear(&app);
  let v = p.view;
  // every cell of the view, once
  let all = ghl::Rect::new(v.x << 2, v.y << 2, (v.w as u64) << 2, (v.h as u64) << 2);
  let grid = app.session.with(move |u| {
    let mut out = vec![0u8; (all.w * all.h) as usize];
    u.read_region(all, &mut out);
    out
  });
  let mut seen = 0;
  for bj in 0..v.h as i64 {
    for bi in 0..v.w as i64 {
      let (x, y) = ((p.px0 + bi as f64 - 0.5).ceil(), (p.py0 + bj as f64 - 0.5).ceil());
      if x < 0.0 || y < 0.0 || x >= pw || y >= ph {
        continue;
      }
      let cells: Vec<u8> = (0..16).map(|c| grid[((bj * 4 + c / 4) as u64 * all.w + (bi * 4 + c % 4) as u64) as usize]).collect();
      if cells.iter().all(|&s| s == 0) {
        continue;
      }
      let mut want = [0f32; 3];
      for &s in &cells {
        for c in 0..3 {
          want[c] += pal[s as usize][c] / 16.0;
        }
      }
      let got = pic.at(x as u32, y as u32);
      for c in 0..3 {
        assert!((got[c] - want[c]).abs() <= want[c] * 0.02 + 0.004, "block {bi},{bj}: {got:?} is not the mean of its cells' colours {want:?}");
      }
      seen += 1;
    }
  }
  assert!(seen > 500, "blocks with live cells read: {seen}");
}

/// spec: scale.device
#[test]
fn a_zoomed_out_view_of_the_gpus_state_is_drawn_from_the_device_as_the_host_would_cut_it() {
  // the view's cells, the counter's, given to a universe on the GPU of the window's device
  let mut app = sized(research("presets/hutton32b_8bit_counter.rle"), 640.0, 360.0);
  view(&mut app, Scale::Cells(2), 95, 98);
  let mut off = Offscreen::new(&app, F16);
  if off.info.device_type == wgpu::DeviceType::Cpu {
    eprintln!("no GPU, skipping");
    return;
  }
  let (pw, ph) = app.viewport_px();
  let v = app.view.placed(pw, ph).view;
  let all = ghl::Rect::new(v.x << v.level, v.y << v.level, (v.w as u64) << v.level, (v.h as u64) << v.level);
  let cells = app.session.with(move |u| {
    let mut out = vec![0u8; (all.w * all.h) as usize];
    u.read_region(all, &mut out);
    out
  });
  let ctx = ghl::GpuContext::from_device(off.device.clone(), off.queue.clone(), off.info.clone());
  let config = ghl::Config { engines: ghl::Engines::Gpu, calibrate: false, regime: Some(ghl::Regime::PlainCells), detect_cycles: false, ..ghl::Config::default() };
  let mut u = ghl::Universe::with_gpu(app.doc.rule.clone(), config, ctx.clone()).expect("the GPU's kernels");
  u.load(&ghl::Pattern::Cells(ghl::Grid { w: all.w as usize, h: all.h as usize, cells }), (all.x, all.y)).expect("the cells load");
  u.step(64);
  assert!(u.holder().on_gpu(), "the GPU holds the state: {:?}", u.holder());
  // the view's blocks reduced on the device, and the same blocks cut on the host
  let pal = app.linear_palette();
  let mut store = ghl::FrameStore::new(ctx).expect("a store of frames");
  let blocks = ghl::Blocks { bx0: v.x, by0: v.y, level: v.level, nx: v.w, ny: v.h };
  let gf = u.device_blocks(blocks, &mut store, Some(&pal[..])).expect("a frame of blocks on the device");
  assert_eq!(gf.layout, ghl::FrameLayout::Blocks { colours: true });
  let frame = |pixels: ghl::live::Pixels, gpu: Option<ghl::GpuFrame>, u: &ghl::Universe| {
    std::sync::Arc::new(ghl::live::Frame {
      seq: 1,
      generation: u.generation(),
      view: v,
      pixels,
      layers: Vec::new(),
      holder: u.holder(),
      render: std::time::Duration::ZERO,
      at: std::time::Instant::now(),
      gpu,
      blend: None,
    })
  };
  let on_device = frame(ghl::live::Pixels::Colours { live: Vec::new(), mean: Vec::new() }, Some(gf), &u);
  let n = (v.w * v.h) as usize;
  let (mut live, mut mean) = (vec![0u32; n], vec![0u32; n]);
  u.colours(v.x, v.y, v.level, v.w as usize, v.h as usize, &pal, &mut live, &mut mean);
  assert!(live.iter().filter(|&&c| c > 0).count() > 500, "a view with live blocks");
  let cut = frame(ghl::live::Pixels::Colours { live, mean }, None, &u);
  // each drawn by a renderer of its own, as the first frame it draws
  let a = off.render_frame(&mut app, on_device);
  let b = Offscreen::new(&app, F16).render_frame(&mut app, cut);
  let mut lit = 0;
  for y in 0..a.h {
    for x in 0..a.w {
      let (p, q) = (a.at(x, y), b.at(x, y));
      for c in 0..3 {
        assert!((p[c] - q[c]).abs() <= q[c] * 0.02 + 0.004, "pixel {x},{y}: {p:?} from the device, {q:?} cut on the host");
      }
      lit += usize::from(q[0] + q[1] + q[2] > 0.01);
    }
  }
  assert!(lit > 500, "pixels lit: {lit}");
}

/// spec: scale.gain
/// spec: scale.device
#[test]
fn a_sparse_view_made_on_the_device_is_lifted_as_the_one_the_host_cuts() {
  // blocks of Life, four cells each, far apart: some hundredths of a pixel's cells live
  let mut app = sized(scratch("a-block.rle", b"x = 2, y = 2, rule = B3/S23\n2o$2o!\n"), 640.0, 360.0);
  view(&mut app, Scale::Cells(4), 1024, 512);
  let off = Offscreen::new(&app, F16);
  if off.info.device_type == wgpu::DeviceType::Cpu {
    eprintln!("no GPU, skipping");
    return;
  }
  let ctx = ghl::GpuContext::from_device(off.device.clone(), off.queue.clone(), off.info.clone());
  let config = ghl::Config { engines: ghl::Engines::Gpu, calibrate: false, regime: Some(ghl::Regime::PlainCells), detect_cycles: false, ..ghl::Config::default() };
  let mut u = ghl::Universe::with_gpu(app.doc.rule.clone(), config, ctx.clone()).expect("the GPU's kernels");
  let (w, h) = (2048usize, 1024usize);
  let cells = (0..w * h).map(|i| (i % w % 97 < 2 && i / w % 61 < 2) as u8).collect();
  u.load(&ghl::Pattern::Cells(ghl::Grid { w, h, cells }), (0, 0)).expect("the cells load");
  u.step(64);
  assert!(u.holder().on_gpu(), "the GPU holds the state: {:?}", u.holder());
  let v = app.placed().view;
  let mut store = ghl::FrameStore::new(ctx).expect("a store of frames");
  let gf = u.device_blocks(ghl::Blocks { bx0: v.x, by0: v.y, level: v.level, nx: v.w, ny: v.h }, &mut store, None).expect("a frame of blocks on the device");
  let frame = |counts: Vec<u32>, gpu: Option<ghl::GpuFrame>, u: &ghl::Universe| {
    let at = std::time::Instant::now();
    let (generation, holder) = (u.generation(), u.holder());
    std::sync::Arc::new(ghl::live::Frame { seq: 1, generation, view: v, pixels: ghl::live::Pixels::Counts(counts), layers: Vec::new(), holder, render: std::time::Duration::ZERO, at, gpu, blend: None })
  };
  let on_device = frame(Vec::new(), Some(gf), &u);
  let (mut live, mut mean) = (vec![0u32; (v.w * v.h) as usize], vec![0u32; (v.w * v.h) as usize]);
  let pal = app.linear_palette();
  u.colours(v.x, v.y, v.level, v.w as usize, v.h as usize, &pal, &mut live, &mut mean);
  let cut = frame(live, None, &u);
  // as the window draws: each frame at the gain found in those before, for as long as a draw is owed
  let settled = |app: &mut App, mut o: Offscreen, f: std::sync::Arc<ghl::live::Frame>| {
    o.gain_after = true;
    app.gain = 0;
    for _ in 0..12 {
      let g = app.gain;
      let p = o.render_frame(app, f.clone());
      if !o.res.counting(true) && g == app.gain && app.gain > 0 {
        return (p, app.gain);
      }
    }
    panic!("no gain after twelve draws: {:?}", o.res.densest);
  };
  let (b, host) = settled(&mut app, Offscreen::on(&off), cut);
  let (a, device) = settled(&mut app, off, on_device);
  assert_eq!((device, host), (6, 6), "four cells of 256 are lifted by 2^6");
  let mut lit = 0;
  for (p, q) in a.px.iter().zip(&b.px) {
    assert!((0..3).all(|c| (p[c] - q[c]).abs() <= q[c] * 0.02 + 0.004), "{p:?} from the device, {q:?} cut on the host");
    lit += (q[0] > 0.2) as usize;
  }
  assert!(lit > 100, "blocks lit: {lit}");
}

/// spec: scale.icons
#[test]
fn from_sixteen_pixels_a_cell_each_state_is_drawn_with_its_icon() {
  let mut app = sized(research("presets/hutton32b_8bit_counter.rle"), 640.0, 360.0);
  view(&mut app, Scale::Px(31), 95, 98);
  let mut off = Offscreen::new(&app, F16);
  let pic = off.render(&mut app);
  let (pw, ph) = app.viewport_px();
  let p = app.view.placed(pw, ph);
  let set = app.doc.rule.icons().expect("Hutton32b has icons").fitting(31).expect("a set").size();
  assert_eq!(set, 31);
  let pal = linear(&app);
  let v = p.view;
  let cells = {
    let rect = ghl::Rect::new(v.x, v.y, v.w as u64, v.h as u64);
    app.session.with(move |u| {
      let mut out = vec![0u8; (rect.w * rect.h) as usize];
      u.read_region(rect, &mut out);
      out
    })
  };
  let icons = app.doc.rule.icons().unwrap().set(31).unwrap().clone();
  let mut seen = 0;
  for (k, &s) in cells.iter().enumerate() {
    let (i, j) = ((k % v.w as usize) as f64, (k / v.w as usize) as f64);
    let (x0, y0) = ((p.px0 + i * 31.0 - 0.5).ceil(), (p.py0 + j * 31.0 - 0.5).ceil());
    if s == 0 || x0 < 0.0 || y0 < 0.0 || x0 + 31.0 > pw || y0 + 31.0 > ph {
      continue;
    }
    let icon = icons.icon(s as u32).expect("an icon a live state");
    for (t, texel) in icon.iter().enumerate().step_by(37) {
      let (tx, ty) = ((t % 31) as u32, (t / 31) as u32);
      let a = texel[3] as f32 / 255.0;
      let want: Vec<f32> = (0..3).map(|c| pal[0][c] * (1.0 - a) + pal[s as usize][c] * a).collect();
      let got = pic.at(x0 as u32 + tx, y0 as u32 + ty);
      for c in 0..3 {
        assert!((got[c] - want[c]).abs() <= want[c] * 0.01 + 0.004, "state {s}, icon pixel {tx},{ty}: {got:?}, not {want:?}");
      }
    }
    seen += 1;
  }
  assert!(seen > 3, "cells read: {seen}");
  // under sixteen pixels a cell, or switched off: squares
  app.settings.scale.icons = false;
  assert!(app.icons_for(31.0).is_none());
  app.settings.scale.icons = true;
  assert!(app.icons_for(15.0).is_none());
}

/// spec: scale.time
#[test]
fn a_frame_of_several_generations_shows_each_cell_by_the_root_of_its_shares() {
  let cfg = ghl::Config { regime: Some(ghl::Regime::PlainCells), detect_cycles: false, ..ghl::Config::cpu() };
  let mut app = App::new(AppConfig {
    open: Some(scratch(
      "blend-blinker.rle",
      b"x = 3, y = 1, rule = B3/S23
3o!
",
    )),
    size: vec2(320.0, 180.0),
    engines: cfg,
    settings: on_black(),
    ..Default::default()
  });
  app.settings.scale.grid = false;
  app.apply(Command::Setting(ghl_ui::app::SettingCmd::Set(ghl_ui::app::pages::Section::Scale, 2, ghl_ui::app::pages::Value::Bool(true))));
  assert!(app.settings.scale.blend);
  view(&mut app, Scale::Px(8), 1, 1);
  let mut off = Offscreen::new(&app, F16);
  off.render(&mut app);
  // a blinker at 1,024 generations a second, two a frame: each cell that changes is live one of two
  app.apply(Command::value("run.stride", "2"));
  app.apply(Command::act("run.play"));
  let f = wait(&mut app, std::time::Duration::from_secs(10), |_, f| matches!(&f.blend, Some(Ok(b)) if b.generations == 2)).expect("a frame of two generations, blended");
  app.apply(Command::act("run.play"));
  let Some(Ok(b)) = f.blend.clone() else { unreachable!() };
  let pic = off.render_frame(&mut app, f.clone());
  let ghl::blend::BlendCells::Live(live) = &b.counts else { panic!("two states") };
  let (pw, ph) = app.viewport_px();
  let p = app.view.placed(pw, ph);
  let w = f.view.w as u64;
  for (&k, &l) in b.changed.iter().zip(live) {
    let (i, j) = ((k as u64 % w) as f64, (k as u64 / w) as f64);
    let (x, y) = ((p.px0 + i * 8.0 + 3.5) as u32, (p.py0 + j * 8.0 + 3.5) as u32);
    let (lr, dr) = ((l as f32).sqrt(), ((b.generations - l as u32) as f32).sqrt());
    let want = lr / (lr + dr);
    let got = pic.at(x, y)[1];
    assert!((got - want).abs() <= 0.01, "a cell live {l} of {} generations is drawn at {got}, not {want}", b.generations);
    assert!((got - 0.5).abs() < 0.01, "a blinker's cell: half its light");
  }
  assert!(!b.changed.is_empty());
}

/// spec: view.rate
#[test]
fn a_zoomed_out_frame_too_large_for_one_draw_is_shown_once_all_of_it_is_sent_and_the_one_before_meanwhile() {
  let mut app = sized(checkerboard(), 1600.0, 900.0);
  let b = app.session.with(|u| u.bounding_box()).expect("a checkerboard");
  view(&mut app, Scale::Cells(1), b.x + 32768, b.y + 32768);
  let base = app.session.frame();
  assert!(matches!(base.pixels, ghl::live::Pixels::Counts(_)), "a frame of counts, a block a pixel");
  let blocks = base.view.pixels();
  let parts = (blocks as u64 * 4).div_ceil(ghl_ui::compose::gpu::PART);
  assert!(parts >= 2, "too large to send in one draw: {blocks} blocks");
  let of = |seq: u64, n: u32| {
    let mut f = (*base).clone();
    f.seq = seq;
    f.blend = None;
    f.pixels = ghl::live::Pixels::Counts(vec![n; blocks]);
    std::sync::Arc::new(f)
  };
  let mut off = Offscreen::new(&app, F16);
  let (cx, cy) = (off.size[0] / 2, off.size[1] / 2);
  let dark = of(base.seq + 1, 0);
  for _ in 0..parts {
    off.render_frame(&mut app, dark.clone());
  }
  assert!(off.render_frame(&mut app, dark.clone()).nits(cx, cy) < 1.0, "the empty frame, all sent");
  let lit = of(base.seq + 2, 4);
  for k in 1..parts {
    let n = off.render_frame(&mut app, lit.clone()).nits(cx, cy);
    assert!(n < 1.0, "draw {k} of {parts}: the frame before, while the new one is sent ({n} nits)");
  }
  let n = off.render_frame(&mut app, lit.clone()).nits(cx, cy);
  assert!(n > 40.0, "all of it sent: the new frame, every block full ({n} nits)");
  assert_eq!(off.res.densest, Some(1.0), "the densest block, found as the frame was sent");
}
