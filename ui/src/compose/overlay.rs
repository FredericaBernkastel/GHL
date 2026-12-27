//! The overlays' marks as the renderer draws them (ui/spec.html, Overlays): a frame's layers, in
//! cells, turned into rectangles of device pixels over the cells: lines first, fills at their
//! strength, corner marks. Where a mark is smaller than two pixels, or the view is zoomed out past
//! the overlay's scales, the marks are averaged into the pixels they fall in, like the cells.

use ghl::live::{Frame, Layer, Mark};

use crate::app::{
  overlays::{accent_hue, id_tint, Ov},
  view::Placed,
};

pub use crate::app::overlays::OverlayDraw;

/// A rectangle of the overlays, in device pixels, with its colour (sRGB, `a` its coverage).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect4 {
  pub x: f32,
  pub y: f32,
  pub w: f32,
  pub h: f32,
  pub rgba: [f32; 4],
}

/// The most rectangles the overlays draw in a frame; past it a layer is averaged.
pub const MOST: usize = 200_000;

/// The side, in device pixels, of the squares small marks are averaged into.
const BLOCK: f32 = 2.0;

fn rgba(c: [u8; 3], a: f32) -> [f32; 4] {
  [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a.clamp(0.0, 1.0)]
}

/// Where a mark of cells lies on the target: its left, top, width and height in device pixels.
fn place(p: &Placed, m: &Mark) -> (f64, f64, f64, f64) {
  let k = p.view.level.min(62);
  let s = (1u64 << k) as f64;
  let x0 = p.view.x as i128 * (1i128 << k);
  let y0 = p.view.y as i128 * (1i128 << k);
  let dx = (m.rect.x as i128 - x0) as f64 / s;
  let dy = (m.rect.y as i128 - y0) as f64 / s;
  (p.px0 + dx * p.cell_px, p.py0 + dy * p.cell_px, m.rect.w as f64 / s * p.cell_px, m.rect.h as f64 / s * p.cell_px)
}

/// The outline of a rectangle as four thin ones.
fn outline(out: &mut Vec<Rect4>, x: f32, y: f32, w: f32, h: f32, t: f32, c: [f32; 4]) {
  let t = t.min(w / 2.0).min(h / 2.0).max(1.0);
  out.push(Rect4 { x, y, w, h: t, rgba: c });
  out.push(Rect4 { x, y: y + h - t, w, h: t, rgba: c });
  out.push(Rect4 { x, y: y + t, w: t, h: (h - 2.0 * t).max(0.0), rgba: c });
  out.push(Rect4 { x: x + w - t, y: y + t, w: t, h: (h - 2.0 * t).max(0.0), rgba: c });
}

/// How one mark of an overlay is drawn: its fill's colour and coverage, whether it is outlined,
/// and whether it has a corner mark. `hue`: the accent's, which no tint for an ID has.
fn style(d: &OverlayDraw, m: &Mark, most: u64, hue: f32) -> (Option<[f32; 4]>, Option<[f32; 4]>, bool) {
  let c = d.colour;
  let f = d.fill;
  match d.ov {
    Ov::Bbox => (None, Some(rgba(c, 1.0)), false),
    // (the tiles are drawn by `tiles`, as the main window's drawing has them)
    Ov::Tiles => (None, None, false),
    Ov::Events => (Some(rgba(c, (f * 2.0).max(0.5))), None, false),
    // a node tinted by its ID where several in view share it, the lighter the more; one that is there once
    // in a dark blue; one whose ID changed framed white; an empty one outlined only (memo.js `colour`)
    Ov::Nodes => {
      use crate::app::vis_memo::{LIVES, MANY, MOVED, SHARED};
      let moved = (m.kind & MOVED != 0).then(|| rgba([255; 3], 0.9));
      if m.kind & LIVES == 0 {
        return (None, moved.or(d.marks.then(|| rgba(c, 0.16))), false);
      }
      let fill = if m.kind & SHARED == 0 { rgba([0x28, 0x36, 0x5A], (f * 2.2).min(0.85)) } else { rgba(id_tint(m.value, hue), f * (0.8 + 0.2 * (m.kind >> MANY & 3) as f32)) };
      (Some(fill), moved, false)
    }
    // the grid and the box of its live cells outlined; the dispatch filled faintly; a tile's flags
    Ov::Gpu => match m.kind {
      0 => (None, Some(rgba(c, 1.0)), false),
      1 => (None, Some(rgba(c, 0.6)), false),
      2 => (Some(rgba(c, f * 0.3)), None, false),
      _ if d.marks => {
        let changed = m.value & 1 != 0;
        (Some(rgba(c, if changed { f } else { f * 0.5 })), None, (m.value >> 2) & 0xf != 0)
      }
      _ => (None, None, false),
    },
    // what the step computed at the floor in the warm colour, each window's middle framed; what it found in
    // the memo in the holo blue, lighter the larger the window it was found in (memo.js, step 4)
    Ov::Outcomes => {
      use crate::app::vis_memo::{COMPUTED, WINDOW};
      const HOT: [u8; 3] = [0xDA, 0x8B, 0x64];
      const HOLO: [u8; 3] = [0x82, 0xBE, 0xE9];
      match m.kind {
        WINDOW => (None, d.marks.then(|| rgba(HOT, 1.0)), false),
        COMPUTED => (Some(rgba(HOT, (f * 2.2).min(0.9))), None, false),
        _ => (Some(rgba(HOLO, f * (0.2 + 0.14 * (m.value.saturating_sub(2)).min(8) as f32))), None, false),
      }
    }
    Ov::Changed => (Some(rgba(c, f)), None, false),
    // (drawn by `epoch`, the dispatch the replay shows)
    Ov::Epoch | Ov::Cone => (None, None, false),
    Ov::Own(_) | Ov::Built(_) => {
      let col = match d.ramp {
        Some((_, true)) => id_tint(m.value, hue),
        Some((r, false)) => r.at(if most == 0 { 0.0 } else { m.value as f32 / most as f32 }),
        None => c,
      };
      let a = match d.ramp {
        Some(_) => f,
        None if most > 0 => f * (0.25 + 0.75 * m.value as f32 / most as f32),
        None => f,
      };
      (Some(rgba(col, a)), None, false)
    }
  }
}

/// What writes an overlay's label: its text, where (device pixels), in which colour.
pub type Label<'a> = dyn FnMut(&str, f32, f32, [f32; 4]) + 'a;

/// The rectangles of every overlay shown, in the list's order, over a target of `size` pixels; and
/// how many of them each overlay made. `text` makes the box's label at a place.
pub fn rects(frame: &Frame, placed: &Placed, draws: &[OverlayDraw], size: [u32; 2], text: &mut Label<'_>) -> Vec<(Ov, Vec<Rect4>)> {
  let (vw, vh) = (size[0] as f32, size[1] as f32);
  let mut all: Vec<(Ov, Vec<Rect4>)> = Vec::new();
  let mut total = 0usize;
  for d in draws {
    let Some(layer) = frame.layers.iter().find(|l| l.name == d.layer) else { continue };
    let mut out = Vec::new();
    one(layer, d, placed, vw, vh, &mut out, MOST.saturating_sub(total));
    if d.alpha < 1.0 {
      out.iter_mut().for_each(|r| r.rgba[3] *= d.alpha);
    }
    if d.ov == Ov::Bbox && d.marks {
      if let (Some(m), Some(t)) = (layer.marks.first(), layer.text.first()) {
        let (x, y, _, _) = place(placed, m);
        // (the engine writes "191 x 197 cells"; the readout beside it has the sign)
        text(&t.replace(" x ", " × "), (x as f32).clamp(0.0, vw - 8.0), (y as f32 - 18.0).clamp(0.0, vh - 18.0), rgba(d.colour, d.alpha));
      }
    }
    total += out.len();
    all.push((d.ov, out));
  }
  all
}

/// The tiles of plain cells as the main window's drawing has them: a tile held and not stepped
/// outlined at 22 %, a stepped one at 55 %; each strip of four rows it stepped filled at 8.5 %,
/// and each that came out changed a bar of four pixels at its left at full strength (`value`: the
/// strips stepped in its low 16 bits, those changed above, a bit a strip from the top); a tile on
/// the next generation's list, where the overlay marks it, a dot at its upper right.
fn tiles(layer: &Layer, d: &OverlayDraw, p: &Placed, vw: f32, vh: f32, out: &mut Vec<Rect4>, room: usize) -> bool {
  let c = d.colour;
  // a tile is at least six pixels a side, or the tiles are averaged like any small marks
  let side = 64.0 * p.cell_px / (1u64 << p.view.level.min(62)) as f64;
  if side < 6.0 || p.view.level as i32 > d.least {
    return false;
  }
  for m in &layer.marks {
    if out.len() + 40 > room {
      break;
    }
    let (x, y, w, h) = place(p, m);
    if x + w < 0.0 || y + h < 0.0 || x > vw as f64 || y > vh as f64 {
      continue;
    }
    let (x, y, s) = (x as f32, y as f32, w as f32);
    let stepped = matches!(m.kind, 1 | 2);
    // the outline, on the tile's edge pixels
    outline(out, x, y, s, s, d.line, rgba(c, if stepped { 0.55 } else { 0.22 }));
    if stepped {
      let mask = (m.value & 0xffff) as u16;
      let changed = (m.value >> 16) as u16;
      let strip = s / 16.0;
      for i in 0..16 {
        let (sy, sh) = (y + i as f32 * strip, strip);
        if mask >> i & 1 == 1 {
          out.push(Rect4 { x: x + 1.0, y: sy + 1.0, w: s - 2.0, h: (sh - 2.0).max(1.0), rgba: rgba(c, 0.085) });
        }
        if changed >> i & 1 == 1 && sh >= 3.0 {
          out.push(Rect4 { x: x + 1.0, y: sy + 1.0, w: 4.0f32.min(s / 4.0), h: (sh - 2.0).max(1.0), rgba: rgba(c, 1.0) });
        }
      }
    }
    if d.marks && matches!(m.kind, 2 | 3) {
      out.push(Rect4 { x: x + s - 4.0, y: y + 2.0, w: 2.0, h: 2.0, rgba: rgba(c, 0.8) });
    }
  }
  true
}

fn one(layer: &Layer, d: &OverlayDraw, p: &Placed, vw: f32, vh: f32, out: &mut Vec<Rect4>, room: usize) {
  if d.ov == Ov::Tiles && tiles(layer, d, p, vw, vh, out, room) {
    return;
  }
  if matches!(d.ov, Ov::Epoch | Ov::Cone) {
    epoch(layer, d, p, vw, vh, out, room);
    return;
  }
  let most = layer.marks.iter().map(|m| m.value).max().unwrap_or(0);
  let hue = accent_hue();
  marks_with(layer, d, p, vw, vh, out, room, &|m| style(d, m, most, hue), &|_| true);
}

/// How a mark is drawn: its fill, its outline, and whether it has a corner mark.
type MarkStyle<'a> = dyn Fn(&Mark) -> (Option<[f32; 4]>, Option<[f32; 4]>, bool) + 'a;

/// The marks of a layer that `keep` keeps, each drawn as `style` has it: one by one, or averaged
/// into blocks of pixels where they are small, too many, or the view is zoomed out past the
/// overlay's scales.
#[allow(clippy::too_many_arguments)]
fn marks_with(layer: &Layer, d: &OverlayDraw, p: &Placed, vw: f32, vh: f32, out: &mut Vec<Rect4>, room: usize, style: &MarkStyle<'_>, keep: &dyn Fn(&Mark) -> bool) {
  // zoomed out past its scales, or too many marks: averaged into blocks of pixels
  let past = p.view.level as i32 > d.least;
  let mut grid: Vec<[f32; 4]> = Vec::new();
  let (gw, gh) = ((vw / BLOCK).ceil() as usize, (vh / BLOCK).ceil() as usize);
  let mut averaged = false;
  for m in layer.marks.iter().filter(|m| keep(m)) {
    let (x, y, w, h) = place(p, m);
    if x + w < 0.0 || y + h < 0.0 || x > vw as f64 || y > vh as f64 {
      continue;
    }
    let (fill, line, corner) = style(m);
    let small = w < 2.0 || h < 2.0;
    if past || small || out.len() + 6 > room {
      // into the blocks it covers, by the share of each it covers
      let Some(c) = fill.or(line) else { continue };
      if grid.is_empty() {
        grid = vec![[0.0; 4]; gw * gh];
      }
      averaged = true;
      let (bx0, by0) = (((x.max(0.0)) / BLOCK as f64) as usize, ((y.max(0.0)) / BLOCK as f64) as usize);
      let (bx1, by1) = ((((x + w).min(vw as f64)) / BLOCK as f64).ceil() as usize, (((y + h).min(vh as f64)) / BLOCK as f64).ceil() as usize);
      let area = (BLOCK * BLOCK) as f64;
      for by in by0..by1.min(gh) {
        for bx in bx0..bx1.min(gw) {
          let ox = ((x + w).min((bx + 1) as f64 * BLOCK as f64) - x.max(bx as f64 * BLOCK as f64)).max(0.0);
          let oy = ((y + h).min((by + 1) as f64 * BLOCK as f64) - y.max(by as f64 * BLOCK as f64)).max(0.0);
          let share = (ox * oy / area) as f32 * c[3];
          let g = &mut grid[by * gw + bx];
          g[0] += c[0] * share;
          g[1] += c[1] * share;
          g[2] += c[2] * share;
          g[3] += share;
        }
      }
      continue;
    }
    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
    if let Some(c) = fill {
      out.push(Rect4 { x, y, w, h, rgba: c });
    }
    if let Some(c) = line {
      outline(out, x, y, w, h, d.line, c);
    }
    if corner {
      let s = (w.min(h) / 4.0).clamp(2.0, 10.0);
      out.push(Rect4 { x: x + w - s - d.line, y: y + d.line, w: s, h: s, rgba: rgba(d.colour, 1.0) });
    }
  }
  if averaged {
    // a block's colour is the coverage-weighted mean of the marks in it, at their summed coverage
    // up to the overlay's strength
    let cap = d.fill.max(0.15);
    for by in 0..gh {
      for bx in 0..gw {
        let g = grid[by * gw + bx];
        if g[3] <= 1e-4 || out.len() >= room {
          continue;
        }
        let a = g[3].min(cap);
        out.push(Rect4 { x: bx as f32 * BLOCK, y: by as f32 * BLOCK, w: BLOCK, h: BLOCK, rgba: [g[0] / g[3], g[1] / g[3], g[2] / g[3], a] });
      }
    }
  }
}

/// The epochs' overlays (`viseng.epoch`, `viseng.cone`), at the dispatch the replay shows. Epoch:
/// each tile the epoch stepped shaded by the dispatches that have stepped it so far, from 0.4 of
/// its strength for one to twice it for every one replayed, those the dispatch shown steps
/// framed; once played, each by all the dispatches of the epoch that stepped it. The dispatch's
/// rectangle dashed in the warm colour, a spark at each corner. Light cone: the rectangles of the
/// dispatches before the one shown faint, its own in the warm colour with a spark at each corner,
/// the live cells' box at the epoch's start dashed in the accent; once played, every rectangle
/// faint.
fn epoch(layer: &Layer, d: &OverlayDraw, p: &Placed, vw: f32, vh: f32, out: &mut Vec<Rect4>, room: usize) {
  use crate::app::vis_epoch::{so_far, EpochRecord, RECT, START, TILE_ALL, TILE_BITS};
  let Some(rec) = layer.data::<EpochRecord>() else { return };
  // (the dispatch the interface's replay shows, where it is of this record; else its first)
  let shown = match d.replay {
    Some((seq, s)) if seq == rec.seq => s,
    _ => rec.shown(0.0),
  };
  let c = d.colour;
  if d.ov == Ov::Epoch {
    let (n, most) = (rec.recorded().max(1) as f32, rec.most.max(1) as f32);
    // (as the drawing ramps it, a tenth for one dispatch to a half for all, at the overlay's own
    // strength: twice it at the most, as every overlay's fills together keep half a cell's light)
    let shade = |k: f32, of: f32| rgba(c, d.fill * (0.4 + 1.6 * (k / of).min(1.0)));
    let style = |m: &Mark| match (m.kind, shown) {
      (TILE_BITS, Some(s)) => {
        let k = so_far(m.value, s);
        let framed = d.marks && (m.value >> s.min(63)) & 1 == 1;
        ((k > 0).then(|| shade(k as f32, n)), framed.then(|| rgba(c, 0.9)), false)
      }
      (TILE_ALL, None) => (Some(shade(m.value as f32, most)), None, false),
      _ => (None, None, false),
    };
    let keep = |m: &Mark| match shown {
      Some(_) => m.kind == TILE_BITS,
      None => m.kind == TILE_ALL,
    };
    marks_with(layer, d, p, vw, vh, out, room, &style, &keep);
  }
  let hot = crate::compose::theme::Ink::hot();
  let hot = [hot.r(), hot.g(), hot.b()];
  let spark = [0, 1, 2].map(|k| ((hot[k] as u16 + 255) / 2) as u8);
  let rect_of = |m: &Mark| {
    let (x, y, w, h) = place(p, m);
    (x as f32, y as f32, w as f32, h as f32)
  };
  let lead = |out: &mut Vec<Rect4>, (x, y, w, h): (f32, f32, f32, f32), dash: bool| {
    if dash {
      dashed(out, x, y, w, h, d.line, (4.0, 3.0), (vw, vh), rgba(hot, 1.0));
    } else {
      outline(out, x, y, w, h, d.line, rgba(hot, 1.0));
    }
    for (cx, cy) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
      out.push(Rect4 { x: cx - 1.5, y: cy - 1.5, w: 3.0, h: 3.0, rgba: rgba(spark, 1.0) });
    }
  };
  let shown_rect = |s: usize| layer.marks.iter().find(|m| m.kind == RECT && m.value == s as u64);
  match d.ov {
    Ov::Epoch => {
      if let Some(m) = shown.and_then(shown_rect) {
        lead(out, rect_of(m), true);
      }
    }
    _ => {
      // the rectangles before the one shown, each once (the grid's edge clamps many to one)
      let ch = crate::compose::theme::Ink::chrome2();
      let faint = rgba([ch.r(), ch.g(), ch.b()], 0.55);
      let mut drawn: Vec<ghl::Rect> = Vec::new();
      for m in layer.marks.iter().filter(|m| d.marks && m.kind == RECT && shown.is_none_or(|s| m.value < s as u64)) {
        if out.len() + 8 > room || drawn.contains(&m.rect) {
          continue;
        }
        drawn.push(m.rect);
        let (x, y, w, h) = rect_of(m);
        outline(out, x, y, w, h, 1.0, faint);
      }
      if let Some(m) = layer.marks.iter().find(|m| m.kind == START) {
        let (x, y, w, h) = rect_of(m);
        let a = crate::compose::theme::Ink::accent();
        dashed(out, x, y, w, h, 1.0, (2.0, 3.0), (vw, vh), rgba([a.r(), a.g(), a.b()], 1.0));
      }
      if let Some(m) = shown.and_then(shown_rect) {
        lead(out, rect_of(m), false);
      }
    }
  }
}

/// The outline of a rectangle as dashes of `pattern.0` pixels every `pattern.0 + pattern.1`, only
/// where it lies on the target (a rectangle zoomed in far is many times the screen).
#[allow(clippy::too_many_arguments)]
fn dashed(out: &mut Vec<Rect4>, x: f32, y: f32, w: f32, h: f32, t: f32, pattern: (f32, f32), (vw, vh): (f32, f32), c: [f32; 4]) {
  let (on, step) = (pattern.0, pattern.0 + pattern.1);
  // an edge from `a0` along `len`, at `at` across it; the part on the target, from a dash's start
  let mut edge = |a0: f32, len: f32, at: f32, across: f32, along_x: bool| {
    if at + t < 0.0 || at > across {
      return;
    }
    let lim = if along_x { vw } else { vh };
    let lo = ((0.0 - a0) / step).floor().max(0.0) * step;
    let hi = (lim - a0).min(len);
    let mut s = lo;
    while s < hi {
      let l = on.min(len - s);
      if l > 0.0 {
        out.push(if along_x { Rect4 { x: a0 + s, y: at, w: l, h: t, rgba: c } } else { Rect4 { x: at, y: a0 + s, w: t, h: l, rgba: c } });
      }
      s += step;
    }
  };
  edge(x, w, y, vh, true);
  edge(x, w, y + h - t, vh, true);
  edge(y, h, x, vw, false);
  edge(y, h, x + w - t, vw, false);
}

