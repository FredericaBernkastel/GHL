//! Lanes (`viseng.lanes`): one workgroup of the GPU's active-tile kernel through the generations
//! of a dispatch, lane by lane, as its drawing has it (`ui/tools/vis/eng.js`): the tile's window
//! of cells with the rows outside the band darkened, the lanes that ran tinted and the tile
//! framed, and beside it a mark a lane; the lanes that ran, a bar a generation; maximized, the
//! numbers it is drawn from, the generations so far, its terms and where it is read from. The
//! panel plays the dispatch a generation at a time from when it came ([`LanesData::shown`]).

use std::hash::{Hash, Hasher};

use egui::Color32;

use super::{
  marks::{Lattice, Reading},
  rgba, FaceId, Got, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::app::{
  values::group,
  vis_lanes::{count_words, LanesData, LANES_READ, LANE_CELLS, OUT, RAN, SKIPPED},
};
use crate::compose::theme::Ink;
use crate::vis_set::{self, SPEED};

/// How lit the lanes that ran and the tile's frame are (`data-lit="lit"`).
const LIT: f32 = 0.5;

/// The GPU's colour: a lane that ran.
fn gpu() -> Color32 {
  Ink::eng("gpu")
}

/// A lane skipped (`rgba(108,141,224,.3)`), and one outside the band (`.08`).
fn skipped_c() -> Color32 {
  Color32::from_rgba_unmultiplied(108, 141, 224, 77)
}
fn outside_c() -> Color32 {
  Color32::from_rgba_unmultiplied(108, 141, 224, 20)
}

/// The width of a lane's mark at `z` pixels a cell (its drawing's: 8 at 2, 12 at 4, 24 at 10).
fn mark_w(z: f32) -> f32 {
  (4.0 + 2.0 * z).round().max(3.0)
}

/// The window's size the drawing has where no window is read (128 × 80 cells).
const DRAWN: (usize, usize, usize) = (128, 80, 4);

/// The pixels a cell that fit the window and its marks within `room` (whole pixels, the largest
/// that fits up to `most`; below one, a part of a pixel).
fn fit(ww: usize, wh: usize, nw: usize, room: (f32, f32), most: f32) -> f32 {
  let mut z = most.floor();
  while z >= 1.0 {
    if ww as f32 * z + 12.0 + nw as f32 * mark_w(z) <= room.0 && wh as f32 * z <= room.1 {
      return z;
    }
    z -= 1.0;
  }
  ((room.0 - 12.0 - nw as f32 * 3.0) / ww as f32).min(room.1 / wh as f32).max(0.1)
}

/// The generation shown: the dispatch plays from when it came.
fn shown(pen: &Pen, d: &LanesData, got: &Got) -> usize {
  d.shown(pen.now - got.at, pen.opt(&SPEED))
}

/// The window at generation `gi`, `z` pixels a cell, at `(x, y)`; its lanes' marks beside it.
/// Returns the width of both.
#[allow(clippy::too_many_arguments)]
fn picture(pen: &mut Pen, d: &LanesData, got: &Got, gi: usize, x: f32, y: f32, z: f32) -> f32 {
  let (ww, wh, nw) = (d.ww(), d.wh(), d.nw);
  let (w, h) = (ww as f32 * z, wh as f32 * z);
  let mw = mark_w(z);
  let lanes = &d.lanes[gi];
  // the cells, a pixel a cell scaled: what this generation changed flashes from its start
  pen.ground(x, y, w, h);
  let cells = &d.frames[gi];
  let before = gi.checked_sub(1).map(|b| &d.frames[b]);
  let since = pen.now - got.at - gi as f64 / pen.opt(&SPEED) as f64;
  let key = {
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    ("lanes", std::sync::Arc::as_ptr(&got.data) as *const u8 as usize, gi, ww, wh).hash(&mut hs);
    hs.finish()
  };
  let pal: Vec<[u8; 4]> = pen.palette.to_vec();
  let build = |out: &mut [u8]| {
    for (i, &s) in cells.iter().enumerate() {
      if s == 0 {
        continue;
      }
      let c = pal.get(s as usize).copied().unwrap_or([255; 4]);
      let changed = before.is_some_and(|b| b[i] != s);
      out[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(0, changed)]);
    }
  };
  // as marks: a cell its state, and what its lane did
  let did = |s: u8| match (gi, s) {
    (0, _) => "as loaded: no lane has run yet",
    (_, RAN) => "ran",
    (_, SKIPPED) => "skipped",
    _ => "outside the band",
  };
  let lane = |i: usize| Some(format!("its lane: {}", did(lanes[(i / ww) * nw + (i % ww) / LANE_CELLS])));
  pen.cell_marks(cells, (ww, wh), (d.window.x, d.window.y), x, y, z, &lane, |ink| ink.map_scaled(key, ww as u32, wh as u32, x, y, z, z, since, build));
  // over the cells: the rows a generation does not step darkened, the lanes that ran tinted, a
  // run of lanes of a row at a time
  let dark = [2.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, 0.72];
  let mut tint = rgba(gpu());
  tint[3] = if pen.on(&vis_set::TINT) { 0.14 } else { 0.0 };
  for r in 0..wh {
    let mut q = 0;
    while q < nw {
      let s = lanes[r * nw + q];
      let mut e = q + 1;
      while e < nw && lanes[r * nw + e] == s {
        e += 1;
      }
      let (lx, lw, ly) = (x + (q * LANE_CELLS) as f32 * z, ((e - q) * LANE_CELLS) as f32 * z, y + r as f32 * z);
      pen.plain(Plain::Over, |ink| match s {
        OUT => ink.fill(lx, ly, lw, z, dark, 1.0),
        RAN => ink.fill(lx, ly, lw, z, tint, 1.0),
        _ => {}
      });
      q = e;
    }
  }
  // the lines between the lanes, and the tile, framed and lit
  let mut line = rgba(Ink::chrome());
  line[3] *= 0.5;
  for q in 1..nw {
    pen.plain(Plain::Rule, |ink| ink.fill(x + (q * LANE_CELLS) as f32 * z, y, ink.hair(), h, line, 1.0));
  }
  let (tw, th) = (d.tile_cells.0 as f32, d.tile_cells.1 as f32);
  let lit = pen.light.at(LIT);
  pen.plain(Plain::Over, |ink| {
    ink.frame(x + LANE_CELLS as f32 * z, y + d.k as f32 * z, tw * z, th * z, rgba(Ink::accent()), lit);
    // the band's edges: a spark either side, in the gap beside the window
    let g = gi as f32;
    ink.spark(x + w + 6.0, y + (g * z).max(2.0));
    ink.spark(x + w + 6.0, y + ((wh as f32 - g) * z).min(h - 2.0));
  });
  // the lanes, a mark each: ran in the GPU's colour and lit, skipped, outside the band
  let mx = x + w + 12.0;
  let mh = (z - 1.0).max(1.0);
  let read = |q: usize, r: usize| {
    let (x0, cy) = (d.window.x + (q * LANE_CELLS) as i64, d.window.y + r as i64);
    let v = Reading::of(did(lanes[r * nw + q]), format!("lane {} of row {}: the word x {x0} to {}, y {cy}", q + 1, r + 1, x0 + LANE_CELLS as i64 - 1));
    Some(if gi > 0 { v.against(format!("in generation {gi} of the dispatch's {}", d.k)) } else { v })
  };
  let (ran_c, skip_c, out_c) = (rgba(gpu()), rgba(skipped_c()), rgba(outside_c()));
  pen.marks(Lattice::new(mx, y, mw, z, nw, wh).marked(mw - 1.0, mh), &|_, _| None, &read, |ink| {
    for r in 0..wh {
      for q in 0..nw {
        let (c, l) = match (gi, lanes[r * nw + q]) {
          (1.., RAN) => (ran_c, lit),
          (1.., SKIPPED) => (skip_c, 1.0),
          _ => (out_c, 1.0),
        };
        ink.fill(mx + q as f32 * mw, y + r as f32 * z, mw - 1.0, mh, c, l);
      }
    }
  });
  w + 12.0 + nw as f32 * mw
}

/// Where no window is read: a black picture of the drawing's size, and why, within it.
fn no_picture(pen: &mut Pen, d: &LanesData, x: f32, y: f32, z: f32) -> f32 {
  let (w, h) = (DRAWN.0 as f32 * z, DRAWN.1 as f32 * z);
  pen.ground(x, y, w, h);
  pen.note(d.why.as_deref().unwrap_or(""), x + 10.0, y + 10.0, (w - 20.0).max(40.0));
  w + 12.0 + DRAWN.2 as f32 * mark_w(z)
}

/// The words about a lane its cells read: the rule's (Moore's eight where none are known).
fn words(d: &LanesData) -> usize {
  if d.words == 0 {
    8
  } else {
    d.words
  }
}

/// The legend: a lane that ran, skipped, outside the band, the tile.
fn legend(d: &LanesData) -> Vec<(Color32, String, Swatch)> {
  let skipped = format!("skipped: its {} words are empty", count_words(words(d) + 1));
  vec![(gpu(), "a lane that ran".to_string(), Swatch::Square), (skipped_c(), skipped, Swatch::Square), (outside_c(), "outside the band".to_string(), Swatch::Square), (Ink::accent(), "the tile".to_string(), Swatch::Ring)]
}

/// The legend's keys within `w`, wrapping to a line below where the next does not fit: its height.
fn keys_wrapped(pen: &mut Pen, items: &[(Color32, String, Swatch)], x: f32, top: f32, w: f32) -> f32 {
  let (mut at, mut y) = (x, top);
  for (k, (c, t, s)) in items.iter().enumerate() {
    let item = [(*c, t.as_str(), *s)];
    let iw = pen.keys_width(&item);
    if k > 0 {
      if at + 14.0 + iw > x + w {
        at = x;
        y += CAP_LINE + 4.0;
      } else {
        at += 14.0;
      }
    }
    pen.keys(&item, at, y);
    at += iw;
  }
  y + CAP_LINE - top
}

/// The lanes that ran, a bar a generation of the dispatch so far.
fn bars(d: &LanesData, gi: usize) -> Vec<f64> {
  d.ran.iter().take(gi).map(|&r| r as f64).collect()
}

/// A generation's lanes: how many ran, of those in the band.
fn lanes_reading(d: &LanesData, i: usize) -> Reading {
  let at = |v: &[u32]| group(v.get(i).copied().unwrap_or(0) as u64);
  Reading::of(format!("{} lanes ran", at(&d.ran)), format!("in generation {} of the dispatch's {}", i + 1, d.k)).against(format!("of {} in the band; {} skipped", at(&d.band), at(&d.skipped)))
}

/// What the number of lanes that ran is, and of how many.
fn ran_words(d: &LanesData, gi: usize) -> String {
  match (&d.why, gi) {
    (Some(why), _) => format!("lanes: {why}"),
    (None, 0) => "lanes: the window is loaded, and none has run".to_string(),
    (None, g) => format!("lanes ran in generation {g} of {}\nof {} in the band", d.k, group(d.band[g - 1] as u64)),
  }
}

/// The most lanes a generation can run: the window's.
fn lanes_most(d: &LanesData) -> f64 {
  (d.nw * d.wh()).max(1) as f64
}

/// Lanes (`viseng.lanes`).
pub fn lanes(pen: &mut Pen, b: egui::Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<LanesData>() else { return };
  let gi = if d.why.is_some() { 0 } else { shown(pen, d, got) };
  let (x, y, w, h) = (b.min.x, b.min.y, b.width(), b.height());
  let dash = || "–".to_string();
  let ran = |gi: usize| if gi > 0 && d.why.is_none() { group(d.ran[gi - 1] as u64) } else { dash() };
  match step {
    0 => {
      // the reading, and the bars at the right
      let bottom = y + 41.0;
      let number = ran(gi);
      let nw = pen.big(&number, &ran_words(d, gi), x, bottom - 34.0);
      let (wx, lh) = (x + nw + 10.0, 14.0);
      let lines: Vec<String> = match &d.why {
        Some(why) => pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &format!("lanes: {why}"), w - nw - 10.0),
        None if gi > 0 => vec!["lanes ran in".to_string(), format!("generation {gi} of {}", d.k)],
        None => vec!["lanes: the window".to_string(), "is loaded".to_string()],
      };
      let top = bottom - lines.len() as f32 * lh;
      for (k, l) in lines.iter().enumerate() {
        pen.line(FaceId::VisCap, FaceId::VisCapNum, l, wx, top + k as f32 * lh, lh, rgba(Ink::ink2()), 1.0);
      }
      if d.why.is_none() {
        pen.meter(&bars(d, gi), lanes_most(d), x + w - 96.0, y, 96.0, 41.0, 6.0, 1.0, true, &|i| lanes_reading(d, i));
      }
    }
    1 => {
      // the window and its lanes, a column beside them: the lanes that ran, the generation; the
      // legend under them
      let col = 72.0;
      let room = (w - 12.0 - col, h - 48.0);
      let pw = match &d.why {
        None => {
          let z = fit(d.ww(), d.wh(), d.nw, room, 16.0);
          picture(pen, d, got, gi, x, y, z)
        }
        Some(_) => no_picture(pen, d, x, y, fit(DRAWN.0, DRAWN.1, DRAWN.2, room, 2.0)),
      };
      let cx = x + pw + 12.0;
      let cw = (x + w - cx).max(col);
      let number = ran(gi);
      pen.big(&number, &ran_words(d, gi), cx, y);
      pen.cap("lanes ran", cx, y + 38.0, Ink::ink2());
      let cap = match &d.why {
        Some(_) => "no workgroup".to_string(),
        None if gi > 0 => format!("generation {gi} of {} · {} skipped", d.k, group(d.skipped[gi - 1] as u64)),
        None => "loaded from the grid".to_string(),
      };
      let lines = pen.wrap(FaceId::VisCap, FaceId::VisCapNum, &cap, cw);
      for (k, l) in lines.iter().enumerate() {
        pen.cap(l, cx, y + 59.0 + k as f32 * CAP_LINE, Ink::ink2());
      }
      let ph = if d.why.is_none() { d.wh() as f32 * fit(d.ww(), d.wh(), d.nw, room, 16.0) } else { DRAWN.1 as f32 * fit(DRAWN.0, DRAWN.1, DRAWN.2, room, 2.0) };
      keys_wrapped(pen, &legend(d), x, y + ph + 10.0, w);
    }
    2 => {
      // the window and its lanes; beside them the numbers of this generation, the bars of the
      // dispatch so far; the legend under them
      let col = 218.0;
      let room = (w - 14.0 - col, h - 32.0);
      let (pw, ph) = match &d.why {
        None => {
          let z = fit(d.ww(), d.wh(), d.nw, room, 16.0);
          (picture(pen, d, got, gi, x, y, z), d.wh() as f32 * z)
        }
        Some(_) => {
          let z = fit(DRAWN.0, DRAWN.1, DRAWN.2, room, 4.0);
          (no_picture(pen, d, x, y, z), DRAWN.1 as f32 * z)
        }
      };
      let cx = x + pw + 14.0;
      let cw = (x + w - cx).max(col);
      let on = gi > 0 && d.why.is_none();
      let rows = [
        KvRow::Row("generation", if on { format!("{gi} of {}", d.k) } else if d.why.is_none() { "loaded".to_string() } else { dash() }, None),
        KvRow::Row("rows in the band", if on { format!("{} of {}", d.wh() - 2 * gi, d.wh()) } else { dash() }, None),
        KvRow::Row("lanes that ran", if on { format!("{} of {}", group(d.ran[gi - 1] as u64), group(d.band[gi - 1] as u64)) } else { dash() }, None),
        KvRow::Row("lanes skipped", if on { group(d.skipped[gi - 1] as u64) } else { dash() }, None),
        KvRow::Row("ran, this dispatch", if d.why.is_none() { group(d.ran.iter().take(gi).map(|&r| r as u64).sum::<u64>()) } else { dash() }, None),
      ];
      let ky = y + pen.kv_list(&rows, cx, y, cw) + 14.0;
      if d.why.is_none() {
        pen.meter(&bars(d, gi), lanes_most(d), cx, ky, 144.0, 64.0, 9.0, 1.0, true, &|i| lanes_reading(d, i));
      }
      pen.note("lanes that ran, a bar a generation of this dispatch", cx, ky + 68.0, cw);
      keys_wrapped(pen, &legend(d), x, y + ph + 12.0, w);
    }
    _ => lanes_max(pen, b, d, got, gi),
  }
}

/// Lanes maximized: at the left the workgroup, this generation and the dispatch so far, and its
/// generations in a table; in the middle the window and its lanes, as large as it holds them; at the
/// right its terms and where it is read from.
fn lanes_max(pen: &mut Pen, b: egui::Rect, d: &LanesData, got: &Got, gi: usize) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let dash = || "–".to_string();
  let ok = d.why.is_none();
  let on = ok && gi > 0;
  let k = d.k as usize;
  pen.part(super::Part::Left);
  let lw = parts.left.width();
  let sum = |v: &[u32]| group(v.iter().take(gi).map(|&n| n as u64).sum::<u64>());
  let back = match (ok, gi == k, d.differs) {
    (false, _, _) => dash(),
    (true, false, _) => format!("after generation {k}"),
    (true, true, Some(0)) => "is the host's".to_string(),
    (true, true, Some(n)) => format!("differs at {} cells", group(n)),
    (true, true, None) => "stepped by the host".to_string(),
  };
  let rows = vec![
    KvRow::Head("The workgroup"),
    KvRow::Row("its tile, in the GPU's grid", if ok { format!("{}, {}", d.tile.0, d.tile.1) } else { dash() }, None),
    KvRow::Row("its window", if ok { format!("{} × {} cells", d.ww(), d.wh()) } else { dash() }, None),
    KvRow::Row("lanes", if ok { format!("{} × {}", d.nw, d.wh()) } else { dash() }, None),
    KvRow::Row(if pen.printed { "a grid of so many" } else { "stepped in the last epoch" }, match d.stepped {
      _ if pen.printed => format!("{} × {}", d.tiles.0, d.tiles.1),
      Some((n, of)) if ok => format!("{n} of {of}"),
      _ => dash(),
    }, None),
    KvRow::Head("This generation"),
    KvRow::Row("generation", if on { format!("{}: {gi} of {k}", group(d.generation + gi as u64)) } else if ok { format!("{}: loaded", group(d.generation)) } else { group(d.generation) }, None),
    KvRow::Row("rows in the band", if on { format!("{} of {}", d.wh() - 2 * gi, d.wh()) } else { dash() }, None),
    KvRow::Row("lanes that ran", if on { format!("{} of {}", group(d.ran[gi - 1] as u64), group(d.band[gi - 1] as u64)) } else { dash() }, None),
    KvRow::Row("lanes skipped", if on { group(d.skipped[gi - 1] as u64) } else { dash() }, None),
    KvRow::Head("The dispatch so far"),
    KvRow::Row("lanes that ran", if ok { sum(&d.ran) } else { dash() }, None),
    KvRow::Row("lanes skipped", if ok { sum(&d.skipped) } else { dash() }, None),
    KvRow::Row("had none been skipped", if ok { group(d.band_so_far(gi)) } else { dash() }, None),
    KvRow::Row("the tile it writes back", back, None),
  ];
  let mut ly = y + pen.kv_list(&rows, x, y, lw) + 18.0;
  ly += pen.h("The generations of this dispatch", x, ly, lw) + 8.0;
  match &d.why {
    None => {
      // (as many as the column holds, up to the one shown where it is further down)
      let most = super::table_rows(ly, parts.left.max.y, 0.0);
      let from = gi.saturating_sub(most);
      let table: Vec<Vec<Td>> = (from..gi.min(from + most))
        .map(|i| vec![Td::place(group(d.generation + i as u64 + 1)), Td::num((d.wh() - 2 * (i + 1)).to_string()), Td::num(group(d.ran[i] as u64)), Td::num(group(d.skipped[i] as u64))])
        .collect();
      let on: Vec<usize> = table.len().checked_sub(1).into_iter().collect();
      pen.table(&["generation", "rows in the band", "ran", "skipped"], &table, &on, (x, ly, lw), &|_| None, &|r| lanes_reading(d, from + r));
    }
    Some(why) => {
      pen.note(&format!("none: {why}"), x, ly, lw);
    }
  }
  // the middle: the window and its lanes, at the most pixels a cell it has room for; the legend under
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  let room = (mw, (b.max.y - y - CAP_LINE - 14.0 - 30.0).max(60.0));
  // (centred across the middle: the window and its lanes, as wide as they are drawn)
  let (ww, wh, nw) = if ok { (d.ww(), d.wh(), d.nw) } else { DRAWN };
  let z = fit(ww, wh, nw, room, 32.0);
  let px = mx + ((mw - (ww as f32 * z + 12.0 + nw as f32 * mark_w(z))) / 2.0).floor().max(0.0);
  if ok {
    picture(pen, d, got, gi, px, y, z);
  } else {
    no_picture(pen, d, px, y, z);
  }
  keys_wrapped(pen, &legend(d), px, y + wh as f32 * z + 18.0, mx + mw - px);
  // the right: the terms, where it is read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let terms = terms(d);
  let list: Vec<(&str, &str)> = terms.iter().map(|(a, b)| (*a, b.as_str())).collect();
  let ry = y + pen.terms(&list, rx, y, rw) + 18.0;
  pen.read_from(LANES_READ, rx, ry, rw);
}

/// The terms Lanes defines, in the numbers of the GPU's tile (its drawing's: a tile of 64 × 48 and
/// 16 generations).
fn terms(d: &LanesData) -> Vec<(&'static str, String)> {
  let (k, (tw, th)) = if d.why.is_none() { (d.k, d.tile_cells) } else { (16, (64, 48)) };
  let (nw, wh) = if d.why.is_none() { (d.nw, d.wh()) } else { (DRAWN.2, DRAWN.1) };
  let skipped = format!("A lane whose own word and the {} words around it are empty: it stays empty, and the thread does nothing.", count_words(words(d)));
  vec![
    ("Workgroup", format!("The GPU's unit of work for one tile: it loads the tile with the cells around it, steps them {k} generations on its own, and writes the tile back.")),
    ("Window", format!("What a workgroup loads: the {tw} × {th} tile, 32 cells more at the left and right and {k} above and below. {k} generations of the tile depend on nothing outside it.")),
    ("Lane", format!("One word of 32 cells of one row of the window: {nw} across, {wh} down. A lane is one thread's work in a generation.")),
    ("Band", "The rows a generation still has to step: one fewer above and below with every generation, since the rows at the edge no longer reach the tile.".to_string()),
    ("Skipped", skipped),
    ("Dispatch", format!("One call to the GPU: every tile that is awake is stepped {k} generations by its own workgroup.")),
  ]
}

/// The foot's generation as the drawing writes it: the dispatch's, and how far it is.
pub fn gen_words(d: &LanesData, gi: usize) -> String {
  match (&d.why, gi) {
    (Some(_), _) => format!("generation {}", group(d.generation)),
    (None, 0) => format!("generation {} · as loaded", group(d.generation)),
    (None, g) => format!("generation {} · {g} of {}", group(d.generation + g as u64), d.k),
  }
}

/// The foot's cost: the pace it plays at (where a dispatch plays), and that it is worked out for
/// the visual.
pub fn cost_words(step: usize, plays: bool, speed: i32) -> String {
  if step == 0 || !plays {
    "computed for the visual".to_string()
  } else {
    format!("{} · computed for the visual", if speed == 1 { "a generation a second".to_string() } else { format!("{speed} generations a second") })
  }
}

/// The generation shown, for the foot.
pub fn shown_at(now: f64, d: &LanesData, got: &Got, speed: i32) -> usize {
  if d.why.is_some() {
    0
  } else {
    d.shown(now - got.at, speed)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_window_is_fitted_as_its_drawing_has_it_at_each_step() {
    // its drawing's: 2 pixels a cell at the second step, 4 at the third, 12 maximized
    // (their bodies: 384 × 208 and 804 × 352; maximized in 2560 × 1440, the middle of 2500 × 1290)
    assert_eq!(fit(128, 80, 4, (384.0 - 12.0 - 72.0, 208.0 - 48.0), 16.0), 2.0);
    assert_eq!(fit(128, 80, 4, (804.0 - 14.0 - 218.0, 352.0 - 32.0), 16.0), 4.0);
    assert_eq!(fit(128, 80, 4, (2500.0 - 300.0 - 340.0 - 72.0, 1290.0 - 56.0), 32.0), 12.0);
    assert_eq!(mark_w(2.0), 8.0);
    assert_eq!(mark_w(4.0), 12.0);
    assert_eq!(mark_w(10.0), 24.0);
    // a smaller room: a part of a pixel, never nothing
    assert!(fit(128, 80, 4, (60.0, 30.0), 16.0) > 0.0);
  }

  #[test]
  fn the_foot_says_how_far_the_dispatch_is() {
    let d = LanesData { generation: 20_480, k: 16, ..Default::default() };
    assert_eq!(gen_words(&d, 0), "generation 20,480 · as loaded");
    assert_eq!(gen_words(&d, 12), "generation 20,492 · 12 of 16");
    assert_eq!(cost_words(0, true, 6), "computed for the visual");
    assert_eq!(cost_words(1, true, 6), "6 generations a second · computed for the visual");
    assert_eq!(cost_words(2, false, 6), "computed for the visual", "nothing plays");
    assert_eq!(cost_words(1, true, 1), "a generation a second · computed for the visual");
  }
}
