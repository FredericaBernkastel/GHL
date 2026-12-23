//! `viseng.selection`: the rectangle selected, whole, as a miniature (ui/spec.html, Visuals: the
//! engines at work; `ui/tools/vis/eng.js`, `viseng.selection`; the main window's drawing, its
//! callout 9): its cells, the tiles it lies on and the strips of them the last generation stepped
//! and changed, where it lies in the universe, and what it holds by state.
//!
//! Nothing selects a rectangle yet (`edit.select`): it shows the tile under the cursor, or with no
//! cursor the tile it follows (`app::vis_eng::TileFollow`). Its data are read at a frame's cut: its
//! cells as whatever holds the state has them, its tiles' strips as plain cells report them
//! (`Universe::cell_tiles`), the cells one generation on by the rule's network.

use std::hash::{Hash, Hasher};

use egui::{pos2, vec2, Rect, Vec2};

use super::{
  eng::{CHANGED, GENERATION, HELD, STRIP, TILE},
  map_code,
  marks::{Lattice, Reading, Thing},
  of,
  plot::{self, Anchor, Axis, Plot},
  rgba,
  rule::{cell_name, state_no, state_words, word_state},
  Brush, KvRow, Pen, Plain, Td, CAP_LINE,
};
use crate::vis_set;
use crate::{
  app::{
    values::group,
    vis_eng::{sel_stats, CellsData, CellsKept, Locator, SelCells, SelHistory, SelStats},
    visuals::Got,
  },
  compose::{chrome::FaceId, theme::Ink},
  vis::{VisId, HEAD_ABOVE},
};

/// The margin at a picture's left for the marks of a tile its left side cuts (eng.js `G`); the main
/// window's drawing leaves ten.
const MARGIN: f32 = 9.0;
const MARGIN_DRAWN: f32 = 10.0;

/// A selection's term (eng.js, step 4).
const SELECTION: (&str, &str) = (
  "Selection",
  "A rectangle of cells a person has marked in the viewport, of any size and anywhere. It lies on no grid of the engine's: the tiles it touches are cut by its sides. With nothing selected it is the tile under the cursor.",
);

/// Where the main window's drawing has the miniature of a rectangle of `w` × `h` cells in a panel
/// of `rect` (callout 9): at its right edge and its top, ten from the panel's left for its strips'
/// marks, at the largest whole number of the display's pixels a cell that fits (four in the drawing's 288 × 256),
/// smaller than one where it does not fit at one; and how many points a cell. `ppp`: the pixels a point.
pub fn drawn_picture(rect: Rect, w: u64, h: u64, ppp: f32) -> (Rect, f32) {
  let (w, h) = (w.max(1), h.max(1));
  let z = whole(((rect.width() - MARGIN_DRAWN) / w as f32).min(rect.height() / h as f32), ppp);
  let size = match per_pixel(z, ppp) {
    1 => vec2(w as f32, h as f32) * z,
    n => vec2(w.div_ceil(n) as f32, h.div_ceil(n) as f32) / ppp,
  };
  // (ending with the last whole pixel of the panel)
  let right = (rect.max.x * ppp + 1e-3).floor() / ppp;
  (Rect::from_min_size(pos2(right - size.x, rect.min.y), size), z)
}

/// The points a cell has in a picture whose cells fit at `fit` points each: the largest whole number of the display's
/// pixels, or where a cell has none to itself, the share of one that the smallest whole number of cells makes.
fn whole(fit: f32, ppp: f32) -> f32 {
  let px = (fit * ppp).max(1e-6);
  (if px >= 1.0 { px.floor() } else { 1.0 / (1.0 / px).ceil() }) / ppp
}

/// How many cells a side share a pixel of the display at `z` points a cell.
fn per_pixel(z: f32, ppp: f32) -> u64 {
  (1.0 / (z * ppp)).round().max(1.0) as u64
}

/// The cells of `s` as a picture at `z` points a pixel of theirs draws them: as they are where
/// that is a pixel of the display or more, else pooled to the smallest whole number of theirs a pixel
/// (the highest state of each block); with what changed, pooled alike. The cells, what changed,
/// the pixels across and down, the points a pixel, and the cells a pixel.
fn drawn_cells(s: &SelCells, ch: &[bool], z: f32, ppp: f32) -> (Vec<u8>, Vec<bool>, usize, usize, f32, u64) {
  let (cols, rows) = s.size();
  let m = per_pixel(z, ppp) as usize;
  if m == 1 {
    return (s.cells.clone(), ch.to_vec(), cols, rows, z, s.k);
  }
  let cells = crate::app::vis_eng::pool(&s.cells, cols, rows, m);
  let ch = if ch.is_empty() {
    Vec::new()
  } else {
    let bits: Vec<u8> = ch.iter().map(|&b| b as u8).collect();
    crate::app::vis_eng::pool(&bits, cols, rows, m).into_iter().map(|b| b != 0).collect()
  };
  (cells, ch, cols.div_ceil(m), rows.div_ceil(m), 1.0 / ppp, s.k * m as u64)
}

/// The rectangle in words, as the drawing's head and captions name it: the tile with nothing
/// selected, else its size and its corner.
fn rect_words(s: &SelCells) -> String {
  let r = s.rect;
  if s.tile {
    format!("tile {}, {}", r.x.div_euclid(64), r.y.div_euclid(64))
  } else {
    format!("{} × {} at {}, {}", group(r.w), group(r.h), r.x, r.y)
  }
}

/// Its sides, as the drawing's captions give them (eng.js `place`).
fn place(s: &SelCells) -> String {
  let r = s.rect;
  format!("x {} to {}, y {} to {}", r.x, r.x + r.w as i64 - 1, r.y, r.y + r.h as i64 - 1)
}

/// How many of the display's pixels a cell, in words.
fn scale_words(z: f32, k: u64, ppp: f32) -> String {
  let zc = z * ppp / k as f32;
  if zc >= 1.0 {
    format!("{} pixel{} a cell", zc.round() as u32, if zc.round() as u32 == 1 { "" } else { "s" })
  } else {
    let per = (1.0 / zc).round().max(1.0) as u64;
    format!("{} cells a pixel", group(per))
  }
}

/// Which pixels of `s` changed since `before`, the same rectangle the generation fetched before.
fn changed_of(s: &SelCells, before: Option<&SelCells>) -> Vec<bool> {
  match before {
    Some(b) if b.rect == s.rect && b.k == s.k && b.cells.len() == s.cells.len() => s.cells.iter().zip(&b.cells).map(|(a, b)| a != b).collect(),
    _ => Vec::new(),
  }
}

/// Cells drawn a state a pixel, `per` a side to one, as marks: a cell its state, against the next
/// generation's where it was counted (`next`); a pixel of several the highest of them, as it is
/// drawn, by `draw`.
fn pooled_marks<'a>(pen: &mut Pen<'a>, l: Lattice, first: (i64, i64), per: u64, cell: &dyn Fn(usize) -> Option<u8>, next: &[u8], draw: impl FnOnce(&mut Brush<'_, 'a>)) {
  let read = |c: usize, r: usize| {
    let i = r * l.cols + c;
    let s = cell(i)?;
    let (x, y) = (first.0 + (c as u64 * per) as i64, first.1 + (r as u64 * per) as i64);
    Some(if per == 1 {
      word_state(cell_name(x, y), s, next.get(i).copied(), false)
    } else {
      let v = Reading::of(if s == 0 { "empty".to_string() } else { state_words(s) }, format!("{} × {} cells from x {x}, y {y}", group(per), group(per)));
      if s == 0 { v } else { v.against("the highest state among them, as they are drawn") }
    })
  };
  pen.cells(l, first, per, &read, draw);
}

/// Cells as pixels of a picture draws them, each the highest state of a block of them, and whether any
/// of the block changed (empty: none is known to have).
struct Pooled {
  cells: Vec<u8>,
  changed: Vec<bool>,
}

/// Cells as a map (`V.raster`): `w` × `h` pixels, `z` points each, in their states' colours on
/// black; a pixel whose state changed since the generation before glows at the peak and falls
/// back. With `dim` (pixels: left, top, right, bottom), the pixels outside it at two fifths of
/// their colour (the locator's). `what`: which cells they are; they are had (`cells`: the cells, and
/// what changed) only where the renderer does not hold their picture.
#[allow(clippy::too_many_arguments)]
fn cells_map<'c>(ink: &mut Brush, what: impl FnOnce() -> u64, cells: impl FnOnce() -> &'c Pooled, w: usize, h: usize, x: f32, y: f32, z: f32, since: f64, dim: Option<[usize; 4]>) {
  if w == 0 || h == 0 || ink.muted() {
    return;
  }
  let key = {
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    (what(), w, h, dim, &*ink.palette).hash(&mut hs);
    hs.finish()
  };
  let palette: Vec<[u8; 4]> = ink.palette.to_vec();
  ink.ground(x, y, w as f32 * z, h as f32 * z);
  ink.map(key, w as u32, h as u32, x, y, z, since, |px| {
    let Pooled { cells, changed } = cells();
    for (i, &c) in cells.iter().take(w * h).enumerate() {
      if c == 0 {
        continue;
      }
      let p = palette.get(c as usize).copied().unwrap_or([255; 4]);
      let inside = dim.is_none_or(|[x0, y0, x1, y1]| {
        let (cx, cy) = (i % w, i / w);
        cx >= x0 && cx < x1 && cy >= y0 && cy < y1
      });
      let f = if inside { 1.0 } else { 0.4 };
      let ch = changed.get(i).copied().unwrap_or(false);
      px[i * 4..i * 4 + 4].copy_from_slice(&[(p[0] as f32 * f) as u8, (p[1] as f32 * f) as u8, (p[2] as f32 * f) as u8, map_code(0, ch)]);
    }
  });
}

/// Cells as Golly draws them enlarged (`V.iconCells`): on black, a line of the grid's colour round
/// every cell, its icon `size` points square in it; one that changed since the generation before
/// glows and falls back.
#[allow(clippy::too_many_arguments)]
fn icon_grid(ink: &mut Brush, Pooled { cells, changed }: &Pooled, cols: usize, rows: usize, x: f32, y: f32, size: u32, since: f64) {
  let p = size as f32 + 1.0;
  let (w, h) = (cols as f32 * p + 1.0, rows as f32 * p + 1.0);
  ink.ground(x, y, w, h);
  let grid = rgba(super::rule::GRID);
  for k in 0..=cols {
    ink.fill(x + k as f32 * p, y, ink.hair(), h, grid, 1.0);
  }
  for r in 0..=rows {
    ink.fill(x, y + r as f32 * p, w, ink.hair(), grid, 1.0);
  }
  for (i, &s) in cells.iter().enumerate().take(cols * rows) {
    if s != 0 {
      let f = ink.falling(0.0, changed.get(i).copied().unwrap_or(false), since);
      ink.icon(size, s, x + (i % cols) as f32 * p + 1.0, y + (i / cols) as f32 * p + 1.0, f, 1.0);
    }
  }
}

/// How a miniature is drawn: its points a pixel; Golly's icons on its grid; its sides' names; a
/// line between its strips; as the main window's drawing has it.
#[derive(Clone, Copy, Debug, Default)]
struct Pic {
  z: f32,
  icons: bool,
  names: bool,
  strips: bool,
  drawn: bool,
}

impl Pic {
  /// Its size with its margin and its names.
  fn size(&self, s: &SelCells, ppp: f32) -> Vec2 {
    let (cols, rows) = s.size();
    let (w, h, z) = match per_pixel(self.z, ppp) as usize {
      1 => (cols, rows, self.z),
      m => (cols.div_ceil(m), rows.div_ceil(m), 1.0 / ppp),
    };
    let more = if self.icons { 1.0 } else { 0.0 };
    let g = if self.drawn { MARGIN_DRAWN } else { MARGIN };
    let (lab, low) = if self.names { (44.0, 18.0) } else { (0.0, 0.0) };
    vec2(g + w as f32 * z + more + lab, h as f32 * z + more + low)
  }
}

/// The universe about the rectangle, where the settings show it.
fn locator_of<'d>(pen: &Pen, d: &'d CellsData) -> Option<&'d Locator> {
  d.locator.as_deref().filter(|_| pen.on(&vis_set::SEL_WHERE))
}

/// The rectangle's cells from `(x + margin, y)` (eng.js `picture`; the main window's drawing's
/// tile): over them the edges of the tiles it lies on, and at a tile's left edge (in the margin,
/// where the rectangle's left side cuts the tile) a mark a strip of it that reaches into the
/// rectangle and was stepped: dim, full where it changed; the cursor's word framed in the accent.
/// Lit: the strips stepped, those that changed at the peak, the word's frame with a spark at its
/// start (the cells that changed glow by themselves).
#[allow(clippy::too_many_arguments)]
fn picture(pen: &mut Pen, s: &SelCells, st: &SelStats, word: Option<(i64, i64)>, ch: &[bool], since: f64, x: f32, y: f32, o: Pic) {
  let r = s.rect;
  let (cells, changed, cols, rows, zpx, per) = drawn_cells(s, ch, if o.icons { o.z.max(1.0) } else { o.z }, pen.ppp);
  let all = Pooled { cells, changed };
  let zc = zpx / per as f32;
  let more = if o.icons { 1.0 } else { 0.0 };
  let g = if o.drawn { MARGIN_DRAWN } else { MARGIN };
  let (pw, ph) = (cols as f32 * zpx + more, rows as f32 * zpx + more);
  let x0 = x + g;
  let cx = |c: i64| x0 + (c - r.x) as f32 * zc;
  let cy = |c: i64| y + (c - r.y) as f32 * zc;
  let (rx1, ry1) = (r.x + r.w as i64, r.y + r.h as i64);
  // (as marks: its cells; the strips' marks are named where they are drawn)
  let l = if o.icons { Lattice::new(x0 + 1.0, y + 1.0, zpx, zpx, cols, rows).marked(zpx - 1.0, zpx - 1.0) } else { Lattice::new(x0, y, zpx, zpx, cols, rows) };
  pooled_marks(pen, l, (r.x, r.y), per, &|i| all.cells.get(i).copied(), if per == 1 { &s.next } else { &[] }, |ink| {
    if o.icons {
      return icon_grid(ink, &all, cols, rows, x0, y, (o.z - 1.0) as u32, since);
    }
    let what = || {
      let mut hs = std::collections::hash_map::DefaultHasher::new();
      (&all.cells, &all.changed).hash(&mut hs);
      hs.finish()
    };
    cells_map(ink, what, || &all, cols, rows, x0, y, zpx, since, None);
  });
  let tiles = Ink::eng("tiles");
  // the lines between strips (the drawing's: every strip's top, at a fifth), where they are four
  // points apart or more: closer, they would tint the cells
  let edges = pen.on(&vis_set::SEL_EDGES);
  if edges && (o.strips || o.drawn) && 4.0 * zc >= 4.0 {
    let mut c = (r.y + if o.drawn { 3 } else { 4 }).div_euclid(4) * 4;
    let mut line = rgba(tiles);
    line[3] *= if o.drawn { 0.2 } else { 0.18 };
    while c < ry1 {
      if o.drawn || c.rem_euclid(64) != 0 {
        pen.plain(Plain::Over, |ink| ink.hline(x0, x0 + pw, cy(c) + 0.5, None, line, false));
      }
      c += 4;
    }
  }
  // the edges of the tiles inside it: fainter where they are closer than a tile's cells at a point
  // each, none closer than twelve points
  let apart = 64.0 * zc;
  if edges && apart >= 12.0 {
    let mut edge = rgba(tiles);
    edge[3] *= 0.65 * (apart / 64.0).clamp(0.35, 1.0);
    let mut c = (r.x + 1 + 63).div_euclid(64) * 64;
    while c < rx1 {
      pen.plain(Plain::Over, |ink| ink.vline(on_pixel(cx(c), ink), y, y + ph, None, edge, false));
      c += 64;
    }
    let mut c = (r.y + 1 + 63).div_euclid(64) * 64;
    while c < ry1 {
      pen.plain(Plain::Over, |ink| ink.hline(x0, x0 + pw, on_pixel(cy(c), ink), None, edge, false));
      c += 64;
    }
  }
  // a line of the chrome round it
  let mut tick = rgba(Ink::chrome());
  tick[3] *= 0.8;
  pen.plain(Plain::Ground, |ink| ink.frame_round(x0, y, pw, ph, tick, 1.0));
  // the strips: dim where the last generation stepped them, full where they changed
  let (lit, peak) = (pen.light.at(0.5), pen.light.at(1.0));
  for t in st.tiles.iter().filter(|_| pen.on(&vis_set::SEL_STRIPS)).collect::<Vec<_>>() {
    let margin = t.at.0 <= r.x;
    for k in t.s0..t.s1 {
      if t.need >> k & 1 == 0 {
        continue;
      }
      let changed = t.chg >> k & 1 == 1;
      let strip = of(Thing::Tile(t.at.0, t.at.1), || strip_reading(t.at, k, changed));
      let ya = cy((t.at.1 + 4 * k as i64).max(r.y));
      let yb = cy((t.at.1 + 4 * (k as i64 + 1)).min(ry1));
      if o.drawn {
        // the drawing's: stepped four wide at the margin's left, changed three wide after it
        let (y0, y1) = (ya + 1.0, yb - 1.0);
        if y1 <= y0 {
          continue;
        }
        let mut c = rgba(tiles);
        c[3] *= 0.45;
        let at = if margin { x } else { cx(t.at.0) - 5.0 };
        pen.mark(Rect::from_min_max(pos2(at, y0), pos2(at + if changed { 8.0 } else { 4.0 }, y1)), strip, |ink| {
          ink.fill(at, y0, 4.0, y1 - y0, c, 1.0);
          if changed {
            ink.fill(at + 5.0, y0, 3.0, y1 - y0, rgba(tiles), 1.0);
          }
        });
      } else {
        let (y0, y1) = (ya + 1.0, yb - 1.0);
        if y1 <= y0 {
          continue;
        }
        let (mx, mw) = if margin { (x + 2.0, 5.0) } else { (cx(t.at.0) - 1.0, 3.0) };
        let mut dim = rgba(tiles);
        dim[3] *= 0.5;
        let (c, light) = if changed { (rgba(tiles), peak) } else { (dim, lit) };
        pen.mark(Rect::from_min_max(pos2(mx, y0), pos2(mx + mw, y1)), strip, |ink| ink.fill(mx, y0, mw, y1 - y0, c, light));
      }
    }
  }
  // the cursor's word, where it lies in the rectangle
  if let Some((wx, wy)) = word {
    let (w0, w1) = (wx.max(r.x), (wx + 32).min(rx1));
    if w1 > w0 && wy >= r.y && wy < ry1 {
      let (fx, fy) = (cx(w0), cy(wy));
      pen.plain(Plain::Over, |ink| {
        ink.frame(fx - 1.0, fy - 2.0, (w1 - w0) as f32 * zc + 2.0, zc.max(1.0) + 4.0, rgba(Ink::accent()), lit);
        if !o.drawn {
          ink.spark(fx - 0.5, fy + zc / 2.0);
        }
      });
    }
  }
  // its sides, and the tiles' edges inside it where a name has room after the last one named and
  // before the far side's name
  if o.names {
    let ink = Ink::ink3();
    let wide = |pen: &Pen, t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t);
    // (the last digits of numbers too long for the room beside the picture, or for half its width)
    let cut = |pen: &Pen, t: String, w: f32| pen.cut_to(FaceId::VisCapNum, &t, w);
    let (first, last) = (cut(pen, format!("x {}", r.x), (pw - 8.0) / 2.0), cut(pen, format!("x {}", rx1 - 1), (pw - 8.0) / 2.0));
    plot::text(pen, &first, cx(r.x), y + ph + 14.0, Anchor::Start, ink);
    if r.w > 1 {
      plot::text(pen, &last, x0 + pw, y + ph + 14.0, Anchor::End, ink);
    }
    let y0 = cut(pen, format!("y {}", r.y), 44.0);
    plot::text(pen, &y0, x0 + pw + 7.0, y + 9.0, Anchor::Start, ink);
    if ph >= 20.0 {
      let y1 = cut(pen, format!("y {}", ry1 - 1), 44.0);
      plot::text(pen, &y1, x0 + pw + 7.0, y + ph, Anchor::Start, ink);
    }
    let (mut right, stop) = (cx(r.x) + wide(pen, &first), x0 + pw - wide(pen, &last));
    let mut c = (r.x + 1 + 63).div_euclid(64) * 64;
    while c < rx1 {
      let t = cut(pen, format!("x {c}"), 60.0);
      let (a, w) = (cx(c), wide(pen, &t));
      if a >= right + 16.0 && a + w + 16.0 <= stop {
        plot::text(pen, &t, a, y + ph + 14.0, Anchor::Start, ink);
        right = a + w;
      }
      c += 64;
    }
    let mut base = y + 9.0;
    let mut c = (r.y + 1 + 63).div_euclid(64) * 64;
    while c < ry1 {
      let b = cy(c) + 3.5;
      if b - base >= 16.5 && y + ph - b >= 12.5 {
        let t = cut(pen, format!("y {c}"), 44.0);
        plot::text(pen, &t, x0 + pw + 7.0, b, Anchor::Start, ink);
        base = b;
      }
      c += 64;
    }
  }
}

/// A strip the last generation stepped: whether it changed.
fn strip_reading(at: (i64, i64), k: u32, changed: bool) -> Reading {
  let y = at.1 + 4 * k as i64;
  Reading::of(if changed { "stepped, and changed" } else { "stepped, not changed" }, format!("strip {} of tile {}, {}: rows y {y} to {}", k + 1, at.0.div_euclid(64), at.1.div_euclid(64), y + 3)).against("against two generations before; the strips with no mark were left out")
}

/// The middle of the pixel that `v` points lies on, for a line there.
fn on_pixel(v: f32, ink: &Brush) -> f32 {
  let t = ink.hair();
  ((v / t).floor() + 0.5) * t
}

/// How the locator is laid in `room`: pooled further by `kk` (as little as fits),
/// or `s` points a pixel of its own, whole pixels of the display's (up to four points), where the universe is smaller
/// than the room.
fn locator_fit(l: &Locator, room: Vec2, ppp: f32) -> (usize, f32) {
  // (the smallest whole number of its pixels a pixel of the display that fits)
  let (rx, ry) = ((room.x * ppp).floor().max(1.0) as usize, (room.y * ppp).floor().max(1.0) as usize);
  let kk = l.w.div_ceil(rx).max(l.h.div_ceil(ry)).clamp(1, 1 << 20);
  let one = 1.0 / ppp;
  let s = if kk == 1 { whole((room.x / l.w.max(1) as f32).min(room.y / l.h.max(1) as f32), ppp).clamp(one, 4.0f32.max(one)) } else { one };
  (kk, s)
}

/// The size the locator takes in `room`.
fn locator_size(l: &Locator, room: Vec2, ppp: f32) -> Vec2 {
  let (kk, s) = locator_fit(l, room, ppp);
  vec2(l.w.div_ceil(kk) as f32 * s, l.h.div_ceil(kk) as f32 * s)
}

/// The cells a pixel of the locator laid in `room` stands for, in words.
fn locator_words(l: &Locator, room: Vec2, ppp: f32) -> String {
  let (kk, s) = locator_fit(l, room, ppp);
  let k = l.k * kk as u64;
  if k == 1 {
    let n = (s * ppp).round() as u32;
    format!("{n} pixel{} a cell", if n == 1 { "" } else { "s" })
  } else {
    format!("{} cells a pixel", group(k))
  }
}

/// The universe about the rectangle (eng.js `locator`), laid in `room` from `(x, y)`: a pixel in
/// the colour of a live cell of its block, at two fifths of it outside the rectangle; the
/// rectangle framed in the warm colour, lit, a spark at its corner; a line of the chrome round it
/// all. A pixel whose state changed since the locator read before glows, as cells do. Its size.
#[allow(clippy::too_many_arguments)]
fn locator(pen: &mut Pen, l: &Locator, sel: ghl::Rect, x: f32, y: f32, room: Vec2, since: f64) -> Vec2 {
  let (kk, s) = locator_fit(l, room, pen.ppp);
  let (w, h) = (l.w.div_ceil(kk), l.h.div_ceil(kk));
  let k = (l.k * kk as u64) as i64;
  // (pooled where they are drawn anew, or read: not at every frame)
  let pooled = std::cell::OnceCell::new();
  let all = || {
    pooled.get_or_init(|| {
      if kk == 1 {
        return Pooled { cells: l.cells.clone(), changed: l.changed.clone() };
      }
      let cells = crate::app::vis_eng::pool(&l.cells, l.w, l.h, kk);
      let changed = if l.changed.is_empty() {
        Vec::new()
      } else {
        let bits: Vec<u8> = l.changed.iter().map(|&b| b as u8).collect();
        crate::app::vis_eng::pool(&bits, l.w, l.h, kk).into_iter().map(|b| b != 0).collect()
      };
      Pooled { cells, changed }
    })
  };
  let f = l.frame;
  let px0 = (sel.x - f.x).div_euclid(k).max(0) as usize;
  let py0 = (sel.y - f.y).div_euclid(k).max(0) as usize;
  let px1 = ((sel.x + sel.w as i64 - f.x) + k - 1).div_euclid(k).clamp(0, w as i64) as usize;
  let py1 = ((sel.y + sel.h as i64 - f.y) + k - 1).div_euclid(k).clamp(0, h as i64) as usize;
  let block = |i: usize| {
    let (c, r) = (i % w * kk, i / w * kk);
    (r..(r + kk).min(l.h)).flat_map(|r| l.cells[r * l.w + c..r * l.w + (c + kk).min(l.w)].iter().copied()).max()
  };
  pooled_marks(pen, Lattice::new(x, y, s, s, w, h), (f.x, f.y), k as u64, &block, &[], |ink| cells_map(ink, || l.seq, all, w, h, x, y, s, since, Some([px0, py0, px1, py1])));
  let (lw, lh) = (w as f32 * s, h as f32 * s);
  let mut tick = rgba(Ink::chrome());
  tick[3] *= 0.8;
  pen.plain(Plain::Ground, |ink| ink.frame(x, y, lw, lh, tick, 1.0));
  // the rectangle, half a pixel out (a frame of a pixel round it)
  let lit = pen.light.at(0.5);
  let (fx0, fy0) = (x + px0 as f32 * s - 1.0, y + py0 as f32 * s - 1.0);
  let (fw, fh) = ((px1.max(px0 + 1) - px0) as f32 * s + 2.0, (py1.max(py0 + 1) - py0) as f32 * s + 2.0);
  pen.plain(Plain::Over, |ink| {
    ink.frame(fx0, fy0, fw, fh, rgba(Ink::hot()), lit);
    ink.spark(fx0 + 0.5, fy0 + 0.5);
  });
  vec2(lw, lh)
}

/// The live cells by state, one bar (eng.js `byState`): a part a state in its own colour, in the
/// order of the states' numbers, as long as its share; lit, as values of now; on the chrome at a
/// tenth and a fiftieth.
fn by_state(pen: &mut Pen, st: &SelStats, x: f32, y: f32, w: f32, h: f32) {
  let mut bg = rgba(Ink::chrome());
  bg[3] *= 0.12;
  pen.plain(Plain::Ground, |ink| ink.fill(x, y, w, h, bg, 1.0));
  if st.live == 0 {
    return;
  }
  let lit = pen.light.at(0.5);
  let mut at = 0.0f32;
  for (s, &n) in st.by.iter().enumerate().skip(1) {
    if n == 0 {
      continue;
    }
    let pw = n as f32 / st.live as f32 * w;
    let p = pen.palette.get(s).copied().unwrap_or([255; 4]);
    // (cut at whole pixels from the bar's start, so that the parts meet)
    let (a, b) = (at.round(), (at + pw).round());
    if b > a {
      let c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0];
      pen.mark(Rect::from_min_max(pos2(x + a, y), pos2(x + b, y + h)), || state_share(s as u8, n, st.live), |ink| ink.fill(x + a, y, b - a, h, c, lit));
    }
    at += pw;
  }
}

/// How many of the live cells are in a state.
fn state_share(s: u8, n: u64, live: u64) -> Reading {
  Reading::of(if n == 1 { "1 cell".to_string() } else { format!("{} cells", group(n)) }, format!("in {}", state_no(s))).against(format!("of the {} live: {:.1} %", group(live), 100.0 * n as f64 / live.max(1) as f64))
}

/// The picture's key (eng.js `legend`): a strip stepped, one changed, a tile's edge, the cursor's
/// word. Its width.
fn legend(pen: &mut Pen, x: f32, top: f32) -> f32 {
  let tiles = Ink::eng("tiles");
  let mid = top + CAP_LINE / 2.0;
  let mut at = x;
  for (k, (t, kind)) in legend_items(pen).into_iter().enumerate() {
    if k > 0 {
      at += 14.0;
    }
    let sw = if kind < 2 { 4.0 } else { 10.0 };
    pen.plain(Plain::Key, |ink| {
      let mut c = rgba(tiles);
      match kind {
        0 => {
          c[3] *= 0.5;
          ink.fill(at, mid - 5.0, 4.0, 10.0, c, 1.0);
        }
        1 => ink.fill(at, mid - 5.0, 4.0, 10.0, c, 1.0),
        2 => {
          c[3] *= 0.65;
          ink.fill(at, mid - 1.0, 10.0, 2.0, c, 1.0);
        }
        _ => ink.frame(at, mid - 5.0, 10.0, 10.0, rgba(Ink::accent()), 1.0),
      }
    });
    at += sw + 6.0;
    at += pen.key_text(t, at, top, Ink::ink2());
  }
  at - x
}

/// What [`legend`] keys, each with its kind: what the settings have drawn.
fn legend_items(pen: &Pen) -> Vec<(&'static str, u8)> {
  if !pen.on(&vis_set::KEYS) {
    return Vec::new();
  }
  let (strips, edges) = (pen.on(&vis_set::SEL_STRIPS), pen.on(&vis_set::SEL_EDGES));
  [("strip stepped", 0), ("changed", 1), ("a tile's edge", 2), ("the cursor's word", 3)].into_iter().filter(|i| match i.1 {
    0 | 1 => strips,
    2 => edges,
    // (the paper's has no cursor in it)
    _ => !pen.printed,
  }).collect()
}

/// The width of [`legend`].
fn legend_width(pen: &Pen) -> f32 {
  legend_items(pen)
    .iter()
    .enumerate()
    .map(|(k, (t, kind))| if k > 0 { 14.0 } else { 0.0 } + if *kind < 2 { 4.0 } else { 10.0 } + 6.0 + pen.key_text_width(t))
    .sum()
}

/// A reading stacked (`.v-read.is-stack`): its number at 34 over its words, four between. Its height.
fn read_stack(pen: &mut Pen, number: &str, words: &str, x: f32, top: f32, w: f32) -> f32 {
  pen.big(number, words, x, top);
  let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, words, w);
  let lh = 12.5;
  for (k, l) in lines.iter().enumerate() {
    pen.line(FaceId::VisCap, FaceId::VisCapNum, l, x, top + 38.0 + k as f32 * lh, lh, rgba(Ink::ink2()), 1.0);
  }
  38.0 + lines.len() as f32 * lh
}

/// The words of the strips the rectangle reaches into, where plain cells hold none of them: why.
fn strips_why(d: &CellsData, st: &SelStats) -> Option<String> {
  if d.tiles.is_empty() {
    Some(match d.holder {
      Some(ghl::EngineKind::HostCells) if d.by_events => "no strips: the events step a rule without a network".into(),
      Some(ghl::EngineKind::HostCells) | None => "plain cells hold no strips".into(),
      Some(_) => "no strips: plain cells do not hold the state".into(),
    })
  } else if st.held == 0 {
    Some("no tile of it is held: nothing lives beside it".into())
  } else {
    None
  }
}

/// Why the next generation is not counted, where it is not: a rectangle drawn pooled.
fn next_why(s: &SelCells) -> Option<String> {
  (s.k > 1).then(|| format!("over {} cells: its next generation is not counted", group(crate::app::vis_eng::SEL_CELLS)))
}

/// Why nothing is drawn, where nothing is.
fn nothing_words(d: &CellsData) -> String {
  if let Some(r) = d.sel_too_large {
    return format!("the selection is {} × {} cells: too large to read at every frame", group(r.w), group(r.h));
  }
  match &d.why {
    Some(w) => format!("{w}: no tile to follow; point at live cells to show their tile"),
    None => "point at live cells to show their tile".into(),
  }
}

/// `viseng.selection`: the rectangle selected (with nothing selected, the tile under the cursor),
/// whole, as a miniature.
/// `head`: where the marks in its head begin (a padlock shut, a snowflake).
pub fn selection(pen: &mut Pen, rect: Rect, b: Rect, step: usize, got: &Got, still: bool, head: f32) {
  let Some(d) = got.data.downcast_ref::<CellsData>() else { return };
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<CellsData>()).and_then(|b| b.sel.as_ref());
  let kept = got.derived.as_ref().and_then(|k| k.downcast_ref::<CellsKept>());
  let since = pen.now - got.at;
  let since_loc = kept.map_or(since, |k| pen.now - k.locator_at);
  if step == crate::vis::DRAWN {
    return drawn(pen, rect, d, before, since, still, head);
  }
  let (x, y) = (b.min.x, b.min.y);
  let Some(s) = &d.sel else {
    pen.note(&nothing_words(d), x, y, b.width());
    return;
  };
  let st = sel_stats(d);
  let ch = changed_of(s, before);
  let why = strips_why(d, &st);
  match step {
    0 => {
      let strips = why.clone().unwrap_or_else(|| format!("{} of {} strips stepped", group(st.stepped), group(st.strips)));
      let words = format!("live cells of {} selected\n{strips}", group(st.cells));
      let num = group(st.live);
      let rw = pen.read_width(&num, &words, 126.0);
      // (the drawing's row is wider than the body by the locator's last pixels: it reaches into
      // the panel's padding, two short of its edge)
      let room = vec2((b.width() - rw - 8.0 + 12.0).max(16.0), (b.height() - 2.0).max(8.0));
      let ls = locator_of(pen, d).map(|l| locator_size(l, room, pen.ppp));
      // the reading and the locator stand on one line, the locator two over it
      let h = ls.map_or(34.0, |v| v.y + 2.0).max(34.0 + 0.0);
      pen.read(&num, &words, x, y + h, 126.0);
      if let (Some(l), Some(v)) = (locator_of(pen, d), ls) {
        locator(pen, l, s.rect, (b.max.x - v.x).max(x + rw + 8.0), y + h - 2.0 - v.y, room, since_loc);
      }
    }
    1 => {
      // the picture at the left, the reading and where it lies beside it, the key and the caption
      // under them
      let col_w = 104.0f32.max(pen.width(FaceId::VisRead, &group(st.live), 0.0));
      let under = 8.0 + CAP_LINE + 8.0 + CAP_LINE;
      // (the drawing's row is wider than the body by its last two pixels: they reach into the
      // panel's padding)
      let room = vec2(b.width() - MARGIN - 12.0 - col_w + 2.0, b.height() - under);
      let z = fit_z(s, room, false, pen.ppp);
      let o = Pic { z, ..Default::default() };
      picture(pen, s, &st, d.word, &ch, since, x, y, o);
      let ps = o.size(s, pen.ppp);
      let cx = x + ps.x + 12.0;
      let strips = match &why {
        Some(w) => w.clone(),
        None => format!("{} of {} strips\nstepped · {} changed", group(st.stepped), group(st.strips), group(st.changed)),
      };
      let cw = (b.max.x + 2.0 - cx).max(40.0);
      let rh = read_stack(pen, &group(st.live), &format!("live cells of {}\n{strips}", group(st.cells)), cx, y, cw);
      let mut col_h = rh;
      if let Some(l) = locator_of(pen, d) {
        let lroom = vec2(cw, (b.height() - under - rh - 12.0 - 4.0 - CAP_LINE).max(16.0));
        let v = locator(pen, l, s.rect, cx, y + rh + 12.0, lroom, since_loc);
        pen.cap("where it lies", cx, y + rh + 12.0 + v.y + 4.0, Ink::ink3());
        col_h = rh + 12.0 + v.y + 4.0 + CAP_LINE;
      } else if d.locator_far && pen.on(&vis_set::SEL_WHERE) {
        col_h = rh + 12.0 + pen.note("the universe about it is too large to map at every frame", cx, y + rh + 12.0, cw);
      }
      let ly = y + ps.y.max(col_h) + 8.0;
      legend(pen, x, ly);
      pen.cap(&format!("{} · {} × {} cells · {}", place(s), group(s.rect.w), group(s.rect.h), scale_words(z, s.k, pen.ppp)), x, ly + CAP_LINE + 8.0, Ink::ink3());
    }
    2 => {
      // the picture with its names; at its right the counts and where it lies; under them the
      // key, and the live cells by state
      let side = 212.0;
      let under = 8.0 + CAP_LINE + 4.0 + 10.0;
      let room = vec2(b.width() - MARGIN - 44.0 - 16.0 - side, b.height() - under - 18.0);
      let z = fit_z(s, room, false, pen.ppp);
      let o = Pic { z, names: true, strips: true, ..Default::default() };
      picture(pen, s, &st, d.word, &ch, since, x, y, o);
      let ps = o.size(s, pen.ppp);
      let sx = x + ps.x + 16.0;
      let r = s.rect;
      let mut ky = y;
      let next = if s.next.is_empty() { "—".to_string() } else { group(st.next) };
      let rows = [
        KvRow::Row("from cell", format!("{}, {}", r.x, r.y), None),
        KvRow::Row("cells", format!("{} × {}", group(r.w), group(r.h)), None),
        KvRow::Row("live cells", group(st.live), None),
        KvRow::Row("the next generation changes", next, None),
        KvRow::Row("tiles it lies on", group(st.tiles.len() as u64), None),
        KvRow::Row("of them stepped", format!("{} of {}", group(st.awake), group(st.held)), None),
        KvRow::Row("their strips in it, stepped", format!("{} of {}", group(st.stepped), group(st.strips)), None),
        KvRow::Row("changed", group(st.changed), None),
      ];
      ky += pen.kv_list(&rows, sx, ky, side) + 5.0;
      for w in why.iter().chain(next_why(s).as_ref()) {
        ky += pen.note(w, sx, ky, side) + 5.0;
      }
      ky += 5.0;
      if let Some(l) = locator_of(pen, d) {
        let lroom = vec2(side, (b.max.y - under - ky - 4.0 - 2.0 * CAP_LINE).max(24.0));
        let v = locator(pen, l, s.rect, sx, ky, lroom, since_loc);
        let words = format!("the universe, {} · framed: the selection", locator_words(l, lroom, pen.ppp));
        ky += v.y + 4.0 + pen.note(&words, sx, ky + v.y + 4.0, side);
      } else if d.locator_far && pen.on(&vis_set::SEL_WHERE) {
        ky += pen.note("the universe about it is too large to map at every frame", sx, ky, side);
      }
      // the key, and at the right the live cells by state, standing on one line
      let row_h = CAP_LINE + 4.0 + 10.0;
      let ly = ((y + ps.y).max(ky) + 8.0).min(b.max.y - row_h);
      let bw = 260.0f32.min(b.width() - legend_width(pen) - 16.0).max(80.0);
      legend(pen, x, ly + row_h - CAP_LINE);
      let bx = b.max.x - bw;
      pen.cap("live cells by state, in the states' colours", bx, ly, Ink::ink3());
      by_state(pen, &st, bx, ly + CAP_LINE + 4.0, bw, 10.0);
    }
    _ => sel_max(pen, b, d, s, &st, &ch, since, since_loc, got, kept.map(|k| &*k.sel)),
  }
}

/// The largest whole points a cell (or, where it fits at none, the share of one) at which the
/// rectangle's picture fits `room`; with `icons`, a size Golly draws its icons at (8, 16, 32 with
/// their grid) where one fits and the rule has icons.
fn fit_z(s: &SelCells, room: Vec2, icons: bool, ppp: f32) -> f32 {
  let (w, h) = s.size();
  let more = if icons { 1.0 } else { 0.0 };
  let fit = ((room.x - more) / w.max(1) as f32).min((room.y - more) / h.max(1) as f32);
  if icons {
    if let Some(z) = [32.0f32, 16.0, 8.0].into_iter().find(|&z| z <= fit) {
      return z;
    }
  }
  whole(fit, ppp)
}

/// The selection maximized (eng.js step 4): its counts and its tiles at the left; in the middle
/// its picture with Golly's icons, its strips along the run, and beside them where it lies and its
/// live cells by state; the terms at the right.
#[allow(clippy::too_many_arguments)]
fn sel_max(pen: &mut Pen, b: Rect, d: &CellsData, s: &SelCells, st: &SelStats, ch: &[bool], since: f64, since_loc: f64, got: &Got, hist: Option<&SelHistory>) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let lw = parts.left.width();
  let r = s.rect;
  // ---- the left: its counts, its tiles
  pen.part(super::Part::Left);
  let mut ly = y;
  let next = if s.next.is_empty() { "—".to_string() } else { group(st.next) };
  let rows = [
    KvRow::Head("The selection"),
    KvRow::Row("from cell", format!("{}, {}", r.x, r.y), None),
    KvRow::Row("to cell", format!("{}, {}", r.x + r.w as i64 - 1, r.y + r.h as i64 - 1), None),
    KvRow::Row("cells", format!("{} × {}", group(r.w), group(r.h)), None),
    KvRow::Row("cells in all", group(st.cells), None),
    KvRow::Row("generation", group(d.generation), None),
    KvRow::Row("live cells", group(st.live), None),
    KvRow::Row("cells the next generation changes", next, None),
    KvRow::Head("Its tiles"),
    KvRow::Row("tiles it lies on", group(st.tiles.len() as u64), None),
    KvRow::Row("stepped in the last generation", format!("{} of {}", group(st.awake), group(st.held)), None),
    KvRow::Row("their strips that reach into it", group(st.strips), None),
    KvRow::Row("of those, stepped", group(st.stepped), None),
    KvRow::Row("changed", group(st.changed), None),
    KvRow::Head("The engine"),
    KvRow::Row("this visual's data take", format!("{:.3}", got.took * 1e3), Some("ms")),
  ];
  // (what is measured here is none of the paper's)
  let rows = if pen.printed { &rows[..rows.len() - 2] } else { &rows[..] };
  ly += pen.kv_list(rows, x, ly, lw) + 5.0;
  for w in strips_why(d, st).iter().chain(next_why(s).as_ref()) {
    ly += pen.note(w, x, ly, lw) + 5.0;
  }
  ly += 18.0 - 5.0;
  ly += pen.h("The tiles it lies on", x, ly, lw) + 8.0;
  let most = super::table_rows(ly, parts.left.max.y, 0.0);
  let rows: Vec<Vec<Td>> = st
    .tiles
    .iter()
    .take(most)
    .map(|t| {
      vec![
        Td::place(format!("{}, {}", t.at.0.div_euclid(64), t.at.1.div_euclid(64))),
        Td::num(group(t.cells)),
        Td::num((t.s1 - t.s0).to_string()),
        if !t.held {
          Td::dim("not held")
        } else if t.on {
          Td::num(t.ns.to_string())
        } else {
          Td::dim("asleep")
        },
        Td::num(t.nc.to_string()),
      ]
    })
    .collect();
  let on: Vec<usize> = st.tiles.iter().take(most).position(|t| t.nc > 0).into_iter().collect();
  let read = |r: usize| {
    let t = &st.tiles[r];
    let what = if !t.held { "not held".to_string() } else if t.on { format!("{} strips stepped, {} changed", t.ns, t.nc) } else { "asleep".to_string() };
    Reading::of(what, format!("tile {}, {}: {} cells of it in the selection", t.at.0.div_euclid(64), t.at.1.div_euclid(64), group(t.cells))).against(format!("of its {} strips that reach into it", t.s1 - t.s0))
  };
  pen.table(&["tile", "cells of it", "strips in it", "stepped", "changed"], &rows, &on, (x, ly, lw), &|r| Some(Thing::Tile(st.tiles[r].at.0, st.tiles[r].at.1)), &read);
  // ---- the middle: the picture, its key, the strips along the run; where it lies, its states
  pen.part(super::Part::Middle);
  let mid = parts.mid;
  let side_w = 416.0f32;
  let below = 12.0 + CAP_LINE + 12.0;
  let plots_least = 200.0;
  // the largest picture with room beside it for the side and under it for the charts
  let room = vec2(mid.width() - side_w - 28.0 - MARGIN - 44.0, b.height() - below - plots_least - 8.0 - CAP_LINE - 18.0);
  let z = fit_z(s, room, pen.has_icons(), pen.ppp);
  let icons = pen.has_icons() && [8.0f32, 16.0, 32.0].contains(&z);
  let o = Pic { z, icons, names: true, strips: true, ..Default::default() };
  let ps = o.size(s, pen.ppp);
  let mw = ps.x.max(2.0 * 160.0 + 24.0).min(mid.width() - side_w - 28.0);
  let total = mw + 28.0 + side_w;
  let mx = parts.centre(total);
  picture(pen, s, st, d.word, ch, since, mx, y, o);
  // the key, and the caption at its right
  let ky = y + ps.y + 12.0;
  legend(pen, mx, ky);
  let cap = format!("{} · {}{}", place(s), scale_words(z, s.k, pen.ppp), if icons { ", a state its icon" } else { "" });
  let cw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &cap);
  if legend_width(pen) + 16.0 + cw <= mw {
    plot::text(pen, &cap, mx + mw, ky + pen.baseline(FaceId::VisCap, 0.0, CAP_LINE), Anchor::End, Ink::ink3());
  }
  // the strips in it and the cells the next generation changes, along the run
  let py = ky + CAP_LINE + 12.0;
  let ph = (b.max.y - py - 8.0 - CAP_LINE).clamp(120.0, 300.0);
  let qw = ((mw - 24.0) / 2.0).floor();
  charts(pen, hist, st, mx, py, qw, ph);
  // ---- beside them: where it lies, its live cells by state
  let sx = mx + mw + 28.0;
  let mut sy = y;
  if let Some(l) = locator_of(pen, d) {
    let lroom = vec2(side_w, (b.height() * 0.45).min(420.0));
    let v = locator(pen, l, r, sx, sy, lroom, since_loc);
    let words = format!("the universe, {} · framed: the selection", locator_words(l, lroom, pen.ppp));
    sy += v.y + 4.0 + pen.note(&words, sx, sy + v.y + 4.0, side_w) + 18.0;
  } else if d.locator_far && pen.on(&vis_set::SEL_WHERE) {
    sy += pen.note("the universe about it is too large to map at every frame", sx, sy, side_w) + 18.0;
  }
  sy += pen.h("Its live cells by state", sx, sy, side_w) + 8.0;
  let present: Vec<usize> = (1..st.by.len()).filter(|&k| st.by[k] > 0).collect();
  let most = ((b.max.y - sy - CAP_LINE - 5.0) / (super::TD_LINE + 4.0)).floor().max(1.0) as usize;
  let rows: Vec<Vec<Td>> = present
    .iter()
    .take(most)
    .map(|&k| {
      let n = st.by[k];
      let pct = if st.live > 0 { n as f64 / st.live as f64 * 100.0 } else { 0.0 };
      vec![Td::state(k as u8), Td::num(group(n)), Td::num(format!("{pct:.1} %"))]
    })
    .collect();
  if rows.is_empty() {
    pen.note("no live cell in it", sx, sy, side_w);
  } else {
    pen.table(&["state", "cells", "of the live"], &rows, &[], (sx, sy, side_w), &|_| None, &|r| state_share(present[r] as u8, st.by[present[r]], st.live));
  }
  // ---- the right: the terms, and where the data are read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let th = pen.terms(&[SELECTION, TILE, STRIP, HELD, CHANGED, GENERATION], rx, y, rw);
  let ry = y + th + 18.0;
  pen.read_from("The cells are read as whatever holds the state has them. Every held tile reports the strips its last generation stepped and those that changed (`Universe::cell_tiles`); the visual keeps the strips that reach into the rectangle. The next generation is the rule's network run on the cells read.", rx, ry, rw);
}

/// The selection's strips stepped and changed a generation, and the cells the next generation
/// changes in it, over the generations it has been kept (eng.js step 4's two charts): lines lit,
/// the changed at the peak, each ending in a spark.
fn charts(pen: &mut Pen, hist: Option<&SelHistory>, st: &SelStats, x: f32, y: f32, qw: f32, ph: f32) {
  let rows: Vec<(u64, [u64; 4])> = hist.map(|h| h.rows.iter().copied().collect()).unwrap_or_default();
  let (g0, g1) = (rows.first().map_or(0, |r| r.0), rows.last().map_or(0, |r| r.0));
  let wide = pen.width(FaceId::VisCapNum, &group(g1), 0.0) + 10.0;
  let xa = plot::generations(g0, g1, wide, qw - 54.0).label("generation");
  let on = |g: u64| g.saturating_sub(g0) as f64;
  let strips_top = (st.strips.max(rows.iter().map(|r| r.1[2]).max().unwrap_or(0))).max(4) as f64;
  let qt: Vec<f64> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|v| (v * strips_top).round()).collect();
  let next_most = rows.iter().map(|r| r.1[1]).max().unwrap_or(0).max(st.next);
  let top2 = ((next_most as f64 / 20.0).ceil() * 20.0).max(20.0);
  let qt2: Vec<f64> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|v| v * top2).collect();
  // (as an axis has its name: in capitals, wider than the words)
  let fits = |pen: &Pen, t: &str, room: f32| pen.tag_width(t) <= room;
  let l1 = ["strips in the selection, a generation", "strips, a generation"].into_iter().find(|t| fits(pen, t, qw - 24.0)).unwrap_or("strips");
  let l2 = ["cells the next generation changes", "cells changed next"].into_iter().find(|t| fits(pen, t, qw - 24.0)).unwrap_or("changes");
  let q = Plot::new(x, y, qw, ph, 34.0, 10.0, 18.0, 30.0, xa.clone(), Axis::linear(0.0, strips_top, qt).label(l1));
  let q2 = Plot::new(x + qw + 24.0, y, qw, ph, 44.0, 10.0, 18.0, 30.0, xa, Axis::linear(0.0, top2, qt2).label(l2));
  q.axes(pen);
  q2.axes(pen);
  let (lit, peak) = (pen.light.at(0.5), pen.light.at(1.0));
  let lines = [
    (&q, 2, "strips stepped", 1.25, Ink::eng("tiles"), lit),
    (&q, 3, "strips changed", 1.0, Ink::glow(), peak),
    (&q2, 1, "cells the next generation changes", 1.25, Ink::holo(), lit),
  ];
  for (p, k, what, width, c, light) in lines {
    let pts: Vec<_> = rows.iter().map(|(g, v)| pos2(p.x(on(*g)), p.y(v[k] as f64))).collect();
    let read = |i: usize| {
      let (g, v) = rows[i];
      let r = Reading::of(format!("{} {what}", group(v[k])), format!("in the selection, generation {}", group(g)));
      if k == 1 { r.against(format!("of its {} cells", group(st.cells))) } else { r.against(format!("of the {} strips that reach into it now", group(st.strips))) }
    };
    pen.series(p.frame(), &pts, &read, |ink| {
      ink.polyline(pts.clone(), width, rgba(c), light);
      if let Some(at) = pts.last() {
        ink.spark(at.x, at.y);
      }
    });
  }
  let ks = [(Ink::eng("tiles"), "strips stepped", super::Swatch::Line), (Ink::glow(), "strips changed", super::Swatch::Line)];
  pen.keys(&ks, x, y + ph + 8.0);
}

/// Selection as the main window's drawing has it (callout 9): on no plate, its head a caption
/// over its top edge (the chrome draws its icon), the rectangle at the panel's right edge with its
/// strips' marks in the ten at its left, a line at every strip's top, the cursor's word framed; its
/// key under it, which held still says from when it is, in place of how large a cell is.
fn drawn(pen: &mut Pen, rect: Rect, d: &CellsData, before: Option<&SelCells>, since: f64, still: bool, head: f32) {
  let head_top = rect.min.y - HEAD_ABOVE + (18.0 - CAP_LINE) / 2.0;
  let Some(s) = &d.sel else {
    let (pic, _) = drawn_picture(rect, 64, 64, pen.ppp);
    pen.cap("Selection", pic.min.x + 24.0, head_top, Ink::ink2());
    pen.note(&nothing_words(d), pic.min.x, rect.min.y, pic.width());
    return;
  };
  let (pic, zc) = drawn_picture(rect, s.rect.w, s.rect.h, pen.ppp);
  let z = zc * s.k as f32;
  // (as much of it as stands clear of the marks in its head)
  let x = pic.min.x + 24.0;
  let place = rect_words(s);
  let sides = place.split(" at ").next().unwrap_or_default().to_string();
  let words = [format!("Selection · {place}"), place, sides].into_iter().find(|t| x + pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) + 6.0 <= head);
  if let Some(t) = words {
    pen.cap(&t, x, head_top, Ink::ink2());
  }
  let st = sel_stats(d);
  let ch = changed_of(s, before);
  let o = Pic { z, drawn: true, ..Default::default() };
  picture(pen, s, &st, d.word, &ch, since, pic.min.x - MARGIN_DRAWN, pic.min.y, o);
  // its key, six under it: stepped, changed, how many points a cell; where plain cells do not hold
  // the state there are no strips to key, and it says so
  let ky = pic.max.y + 6.0;
  let keyed = 4.0 + 6.0 + pen.tag_width("stepped") + 18.0 + 3.0 + 6.0 + pen.tag_width("changed") + 18.0;
  let held = format!("held at {}", group(d.generation));
  let held = if keyed + pen.tag_width(&held) <= rect.width() { held } else { "held still".to_string() };
  let (last, ink) = if still { (held, Ink::hot()) } else { (scale_words(z, s.k, pen.ppp), Ink::ink3()) };
  // (wider than a small picture: it ends at the panel's edge, and is over its left)
  let from = |w: f32| pic.min.x.min(rect.max.x - w).max(rect.min.x);
  if !pen.on(&vis_set::KEYS) {
    // (held still, it says so whatever its keys)
    if still {
      let x = from(pen.tag_width(&last));
      pen.tag(&last, x, ky, ink);
    }
    return;
  }
  if d.tiles.is_empty() {
    let lw = pen.tag_width(&last);
    let x = from(lw + 5.0 + pen.tag_width("· no strips"));
    pen.tag(&last, x, ky, ink);
    pen.tag("· no strips", x + lw + 5.0, ky, Ink::ink3());
    return;
  }
  let tiles = Ink::eng("tiles");
  let mid = ky + CAP_LINE / 2.0;
  let mut at = from(keyed + pen.tag_width(&last));
  let mut c = rgba(tiles);
  c[3] *= 0.45;
  pen.plain(Plain::Key, |ink| ink.fill(at, mid - 5.0, 4.0, 10.0, c, 1.0));
  at += 4.0 + 6.0;
  at += pen.tag("stepped", at, ky, Ink::ink3()) + 6.0 + 12.0;
  pen.plain(Plain::Key, |ink| ink.fill(at, mid - 5.0, 3.0, 10.0, rgba(tiles), 1.0));
  at += 3.0 + 6.0;
  at += pen.tag("changed", at, ky, Ink::ink3()) + 6.0 + 12.0;
  pen.tag(&last, at, ky, ink);
}

/// The rectangle the main window's drawing of Selection shows at a panel of `rect` (callout 9),
/// for a rectangle of `w` × `h` cells, on a display of `ppp` pixels a point: where the leads from the universe end.
pub fn drawn_target(rect: Rect, w: u64, h: u64, ppp: f32) -> Rect {
  drawn_picture(rect, w, h, ppp).0
}

/// Whether `id` is drawn as the main window's drawing has Selection: its head over its top edge.
pub fn is_drawn(id: VisId, step: usize, size: Vec2) -> bool {
  id == VisId::Selection && crate::vis::shown_step(id, step, size) == crate::vis::DRAWN
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_drawn_tile_stands_at_the_panels_right_edge_four_points_a_cell() {
    let r = Rect::from_min_size(pos2(2272.0, 804.0), vec2(288.0, 256.0));
    let (p, z) = drawn_picture(r, 64, 64, 1.0);
    assert_eq!(z, 4.0);
    assert_eq!(p, Rect::from_min_size(pos2(2304.0, 804.0), vec2(256.0, 256.0)));
    // smaller: three points a cell; a rectangle too large for one, a share of one
    assert_eq!(drawn_picture(Rect::from_min_size(pos2(0.0, 0.0), vec2(288.0, 200.0)), 64, 64, 1.0).1, 3.0);
    let (p, z) = drawn_picture(r, 1024, 512, 1.0);
    assert_eq!(z, 0.25, "the smallest whole number of cells a pixel that fits: four");
    assert_eq!(p, Rect::from_min_size(pos2(2304.0, 804.0), vec2(256.0, 128.0)));
  }

  /// A cell has whole pixels of the display, whatever its scale and the room: as many as fit, one more would not; and
  /// where it has none to itself, as few cells share one as fit.
  #[test]
  fn a_cell_has_whole_pixels_on_a_display_of_any_scale() {
    for ppp in [1.0f32, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
      for (w, h) in [(288.0, 200.0), (288.0, 256.0), (330.0, 220.0), (538.0, 317.0), (1201.0, 700.0)] {
        for (cw, ch) in [(64u64, 64u64), (200, 90), (1024, 512), (5000, 77), (1, 1)] {
          let r = Rect::from_min_size(pos2(100.0, 100.0), vec2(w, h));
          let (p, z) = drawn_picture(r, cw, ch, ppp);
          let px = z * ppp;
          let room = vec2(w - MARGIN_DRAWN, h);
          let fits = |px: f32| cw as f32 * px / ppp <= room.x + 1e-3 && ch as f32 * px / ppp <= room.y + 1e-3;
          let at = format!("{cw} × {ch} in {w} × {h} at {ppp}: {px} pixels a cell");
          if px >= 0.999 {
            assert!((px - px.round()).abs() < 1e-3, "{at}");
            assert!(fits(px) && !fits(px + 1.0), "{at}");
          } else {
            let n = 1.0 / px;
            assert!((n - n.round()).abs() < 1e-2 * n, "{at}");
            assert!(fits(px) && (n.round() == 1.0 || !fits(1.0 / (n.round() - 1.0))), "{at}");
          }
          assert!(p.max.x <= r.max.x + 1e-3 && p.min.x >= r.min.x + MARGIN_DRAWN - 1.0, "{at}: {p:?}");
          assert_eq!(fit_z(&SelCells { rect: ghl::Rect::new(0, 0, cw, ch), k: 1, ..Default::default() }, room, false, ppp), z, "{at}: as in its own panel");
        }
      }
    }
  }

  #[test]
  fn scales_are_named_as_points_a_cell_or_cells_a_pixel() {
    assert_eq!(scale_words(4.0, 1, 1.0), "4 pixels a cell");
    assert_eq!(scale_words(1.0, 1, 1.0), "1 pixel a cell");
    assert_eq!(scale_words(1.0, 4, 1.0), "4 cells a pixel");
    assert_eq!(scale_words(0.25, 1, 1.0), "4 cells a pixel");
    assert_eq!(scale_words(3.2, 1, 1.25), "4 pixels a cell", "the display's, not points");
  }

  #[test]
  fn a_picture_fits_its_room_with_icons_where_they_fit() {
    let s = SelCells { rect: ghl::Rect::new(0, 0, 64, 64), tile: true, k: 1, cells: vec![0; 4096], ..Default::default() };
    assert_eq!(fit_z(&s, vec2(600.0, 600.0), true, 1.0), 8.0);
    assert_eq!(fit_z(&s, vec2(600.0, 600.0), false, 1.0), 9.0);
    assert_eq!(fit_z(&s, vec2(300.0, 200.0), true, 1.0), 3.0);
    assert_eq!(fit_z(&s, vec2(1100.0, 1100.0), true, 1.0), 16.0);
    assert!(fit_z(&s, vec2(32.0, 32.0), false, 1.0) < 1.0);
  }

  #[test]
  fn the_locator_pools_as_little_as_fits() {
    let l = Locator { seq: 0, generation: 0, frame: ghl::Rect::new(0, 0, 1024, 512), k: 2, w: 512, h: 256, cells: vec![0; 512 * 256], changed: Vec::new() };
    assert_eq!(locator_fit(&l, vec2(600.0, 300.0), 1.0), (1, 1.0));
    assert_eq!(locator_fit(&l, vec2(200.0, 200.0), 1.0), (3, 1.0));
    assert_eq!(locator_words(&l, vec2(200.0, 200.0), 1.0), "6 cells a pixel");
    assert_eq!(locator_size(&l, vec2(200.0, 200.0), 1.0), vec2(171.0, 86.0));
    assert_eq!(locator_fit(&l, vec2(171.0, 86.0), 1.0), (3, 1.0), "as large as it is, it fits");
    assert_eq!(locator_fit(&l, vec2(170.9, 86.0), 1.0), (4, 1.0));
    let small = Locator { seq: 0, generation: 0, frame: ghl::Rect::new(0, 0, 192, 128), k: 1, w: 192, h: 128, cells: vec![0; 192 * 128], changed: Vec::new() };
    assert_eq!(locator_fit(&small, vec2(416.0, 400.0), 1.0), (1, 2.0));
    assert_eq!(locator_words(&small, vec2(416.0, 400.0), 1.0), "2 pixels a cell");
  }
}
