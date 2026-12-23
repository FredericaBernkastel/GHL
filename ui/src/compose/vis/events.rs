//! Events (`viseng.events`): the cells the events evaluate, as its drawing has it
//! (`ui/tools/vis/eng.js`): the cells evaluated in this generation and the grid they are of; the
//! cells in view with the cells evaluated framed; the run so far, the cells evaluated a generation
//! and the cells of the grid against the generations run, on logarithmic axes; maximized, the
//! numbers it is drawn from, the first cells of the list, its terms and where it is read from.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use egui::{pos2, Color32, Pos2, Rect, Shape, Stroke};

use super::{
  eng::{axes_words, columns, count_axis},
  marks::{block_reading, Lattice, Reading, Thing},
  plot::Plot,
  race::brief,
  rgba,
  rule::{cell_name, state_words},
  FaceId, Got, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::vis_set;
use crate::app::{
  values::{beside, group, mean},
  vis_eng::{EventsData, RunLog, EVENTS_READ, EVENTS_ROOM},
};
use crate::compose::theme::Ink;

/// The terms Events defines.
const EVENT: (&str, &str) = crate::terms::EVENT.pair();
const EVALUATED: (&str, &str) = ("Evaluated", "A cell the rule was applied to in making the next generation. Framed in the picture.");
const GRID: (&str, &str) = ("Grid", "The rectangle of cells the engine keeps, grown when the pattern nears its edge.");

/// The frames drawn at the most: past them the cells evaluated are counted, not framed.
pub const FRAMES_MOST: usize = 4096;

/// The events' colour.
fn colour() -> Color32 {
  Ink::eng("events")
}

/// A share as the drawing writes it (`V.pct`): `places` after the point.
fn pct(a: u64, b: u64, places: usize) -> String {
  format!("{:.*} %", places, if b > 0 { 100.0 * a as f64 / b as f64 } else { 0.0 })
}

/// A time in milliseconds (the words' face has no µ): three places below ten.
fn ms(s: f64) -> String {
  let ms = s * 1e3;
  if ms < 10.0 {
    format!("{ms:.3} ms")
  } else {
    format!("{ms:.0} ms")
  }
}

/// The cells evaluated, as a number: a dash where the events keep no list.
fn n_words(d: &EventsData) -> String {
  d.n.map_or_else(|| "–".to_string(), group)
}

/// The grid in words: `of a grid of 47,089`, or why there is none; `short`, in the first figures of it.
fn grid_words(d: &EventsData, short: bool) -> String {
  match d.grid_cells() {
    Some(g) => format!("of a grid of {}", if short { brief(g) } else { group(g) }),
    None => "the events keep no grid".to_string(),
  }
}

/// What the run so far is drawn from: the events' cells a generation along it (their mean where a
/// frame passed many generations), and the grid's cells where it changed.
struct Run {
  /// (the generation a span runs from, its last, the cells a generation)
  events: Vec<(u64, u64, f64)>,
  /// (the generation, the grid's cells from there: none where the events did not hold the state)
  grid: Vec<(u64, Option<u64>)>,
  /// the generations the log spans, the cells evaluated in them, the generations the events ran
  span: Option<(u64, u64, u64)>,
}

impl Run {
  fn of(log: Option<&RunLog>, d: &EventsData) -> Run {
    let Some(log) = log else { return Run { events: Vec::new(), grid: Vec::new(), span: None } };
    // (spans of the generation shown and before: the log may have gone on since)
    let events = log.plain().into_iter().filter(|s| s.generation <= d.generation && s.ran > 0 && s.events > 0.0).map(|s| (s.from, s.generation, s.events)).collect();
    let mut grid: Vec<(u64, Option<u64>)> = Vec::new();
    for p in log.points.iter().filter(|p| p.generation <= d.generation) {
      if grid.last().is_none_or(|l| l.1 != p.grid) {
        grid.push((p.generation, p.grid));
      }
    }
    let pts: Vec<_> = log.points.iter().filter(|p| p.generation <= d.generation).collect();
    let span = match (pts.first(), pts.last()) {
      (Some(a), Some(b)) => {
        let w = b.work.since(&a.work);
        Some((b.generation - a.generation, w.events, w.generations))
      }
      _ => None,
    };
    Run { events, grid, span }
  }
  /// The newest cells a generation, and the newest grid.
  fn newest(&self) -> (Option<f64>, Option<u64>) {
    (self.events.last().map(|e| e.2), self.grid.last().and_then(|g| g.1))
  }
}

/// The run so far (`chart` in the drawing), `w × h` at `(x, y)`: generations run against cells,
/// both logarithmic, from 1 to the decade above the generation and the values shown (10^5 at the
/// least, as drawn); the cells evaluated a generation in the events' colour and the cells of the
/// grid in the ink, both lit; a ring at each one's newest sample, a spark in it. `full`: the lines
/// between the decades.
#[allow(clippy::too_many_arguments)]
fn chart(pen: &mut Pen, d: &EventsData, run: &Run, x: f32, y: f32, w: f32, h: f32, full: bool) {
  // (its settings: the grid's line, the axes; a linear one ends at what there is)
  let grid_on = pen.on(&vis_set::GRID_CELLS);
  let (xl, yl) = (pen.opt(&vis_set::X_RUN) == 1, pen.opt(&vis_set::Y_CELLS) == 1);
  let vmax = run.events.iter().map(|e| e.2).chain(run.grid.iter().filter(|_| grid_on).filter_map(|g| g.1.map(|c| c as f64))).fold(1.0, f64::max);
  let most = |v: f64, linear: bool| if linear { v } else { v.max(1e5) };
  let xa = count_axis(most(d.generation as f64, xl), xl, full).label("generations run");
  let ya = count_axis(most(vmax, yl), yl, full).label("cells");
  let p = Plot::new(x, y, w, h, 38.0, 10.0, 18.0, 30.0, xa, ya);
  p.axes(pen);
  let lit = pen.light.at(0.5);
  let gx = |g: u64| p.x(g.max(1) as f64);
  // (as marks: every span's cells a generation, and the grid at each size it had)
  let of_run: Vec<Pos2> = run.events.iter().map(|&(_, to, v)| pos2(gx(to), p.y(v.max(1.0)))).collect();
  let read = |i: usize| {
    let (from, to, v) = run.events[i];
    let (v, when) = if to == from + 1 { (group(v.round() as u64), format!("generation {}", group(to))) } else { (mean(v), format!("a generation, the mean of {} to {}", group(from + 1), group(to))) };
    let r = Reading::of(format!("{v} cells evaluated"), when);
    match d.grid_cells() {
      Some(g) => r.against(format!("of the {} of the grid now", group(g))),
      None => r,
    }
  };
  // the cells evaluated: a span of many generations is their mean, level across them; broken where
  // the events did not run
  pen.series(p.frame(), &of_run, &read, |ink| {
    let mut line: Vec<(f32, f32)> = Vec::new();
    let mut last: Option<u64> = None;
    let ev = rgba(colour());
    for &(from, to, v) in &run.events {
      if last.is_some_and(|l| l != from) {
        ink.polyline(columns(&line), 1.0, ev, lit);
        line.clear();
      }
      let vy = p.y(v.max(1.0));
      line.push((gx(from + 1), vy));
      if to > from + 1 {
        line.push((gx(to), vy));
      }
      last = Some(to);
    }
    ink.polyline(columns(&line), 1.0, ev, lit);
  });
  let sizes: Vec<(u64, u64)> = run.grid.iter().filter(|_| grid_on).filter_map(|&(g, c)| c.map(|c| (g, c))).collect();
  let of_grid: Vec<Pos2> = sizes.iter().map(|&(g, c)| pos2(gx(g), p.y(c as f64))).collect();
  let read = |i: usize| {
    let r = Reading::of(format!("{} cells", group(sizes[i].1)), format!("of the grid, from generation {}", group(sizes[i].0)));
    match i.checked_sub(1).map(|k| sizes[k].1) {
      Some(b) => r.against(format!("{} before it", group(b))),
      None => r,
    }
  };
  // the grid's cells: level until it grows, a step up where it does; broken where the events did
  // not hold the state
  let mut white = rgba(Ink::ink());
  white[3] *= 0.8;
  pen.series(p.frame(), &of_grid, &read, |ink| {
    let mut pts: Vec<Pos2> = Vec::new();
    for &(g, c) in run.grid.iter().filter(|_| grid_on) {
      let level = pts.last().map(|q| q.y);
      match (c, level) {
        (Some(c), Some(y0)) => {
          pts.push(pos2(gx(g), y0));
          pts.push(pos2(gx(g), p.y(c as f64)));
        }
        (Some(c), None) => pts.push(pos2(gx(g), p.y(c as f64))),
        (None, Some(y0)) => {
          pts.push(pos2(gx(g), y0));
          ink.polyline(std::mem::take(&mut pts), 1.0, white, lit);
        }
        (None, None) => {}
      }
    }
    if let Some(y0) = pts.last().map(|q| q.y) {
      pts.push(pos2(gx(d.generation), y0));
      ink.polyline(pts, 1.0, white, lit);
    }
  });
  // the newest samples ringed
  let (ne, ng) = run.newest();
  let mut rings: Vec<Pos2> = Vec::new();
  if let Some(v) = ne {
    rings.push(pos2(gx(d.generation), p.y(v.max(1.0))));
  }
  if let Some(c) = ng.filter(|_| grid_on) {
    rings.push(pos2(gx(d.generation), p.y(c as f64)));
  }
  pen.plain(Plain::Over, |ink| {
    for &r in &rings {
      ink.shape(Shape::circle_stroke(r, 3.5, Stroke::new(1.5, Color32::WHITE)), rgba(Ink::hot()), lit);
      ink.spark(r.x, r.y);
    }
  });
}

/// The legend of the run so far.
fn legend(pen: &Pen) -> Vec<(Color32, &'static str, Swatch)> {
  let mut v = vec![(colour(), "cells evaluated, a generation", Swatch::Line)];
  if pen.on(&vis_set::GRID_CELLS) {
    v.push((Ink::ink(), "cells of the grid", Swatch::Line));
  }
  v
}

/// The cells in view in `room` at `(x, y)` (`picture` in the drawing): fitted into it whole, each
/// block of cells a pixel or more, on black, centred across (and with `middle` down too); a cell
/// that changed since the data before glows and falls back; the cells evaluated framed in the
/// events' colour at the peak, a spark amid them. Where the cells in view were not read, the room
/// on black with why. Its rectangle.
#[allow(clippy::too_many_arguments)]
fn picture(pen: &mut Pen, d: &EventsData, got: &Got, x: f32, y: f32, room: (f32, f32), middle: bool) -> Rect {
  let Some(r) = d.view.as_ref().filter(|r| r.w > 0 && r.h > 0) else {
    pen.ground(x, y, room.0, room.1);
    let why = d.why_view.clone().unwrap_or_else(|| "nothing in view".to_string());
    pen.note(&why, x + 10.0, y + 10.0, room.0 - 20.0);
    return Rect::from_min_size(pos2(x, y), egui::vec2(room.0, room.1));
  };
  let s = (room.0 / r.w as f32).min(room.1 / r.h as f32);
  let (dw, dh) = ((r.w as f32 * s).floor(), (r.h as f32 * s).floor());
  let px = x + ((room.0 - dw) / 2.0).floor();
  let py = if middle { y + ((room.1 - dh) / 2.0).floor() } else { y };
  pen.ground(px, py, dw, dh);
  // what changed since the data before: the same blocks of the same cells
  let before = got.before.as_ref().and_then(|b| b.downcast_ref::<EventsData>()).and_then(|b| b.view.as_ref());
  let changed: Vec<bool> = match before {
    Some(b) if b.rect == r.rect && b.level == r.level && b.live.len() == r.live.len() => r.live.iter().zip(&b.live).zip(r.mean.iter().zip(&b.mean)).map(|((a, b), (m, n))| a != b || (*a > 0 && m != n)).collect(),
    _ => Vec::new(),
  };
  let key = {
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    ("events", std::sync::Arc::as_ptr(&got.data) as *const u8 as usize, got.before.as_ref().map(|b| std::sync::Arc::as_ptr(b) as *const u8 as usize), r.w, r.h).hash(&mut hs);
    hs.finish()
  };
  let colours = r.srgb();
  let build = |out: &mut [u8]| {
    for (i, c) in colours.iter().enumerate() {
      if r.live[i] == 0 {
        continue;
      }
      out[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(0, changed.get(i).copied().unwrap_or(false))]);
    }
  };
  // the cells evaluated, framed a pixel and a half out: a frame a block of the picture
  let side = 1i64 << r.level;
  // as marks: a cell its state and whether it is evaluated; a block how many of its cells live, and
  // how many are evaluated
  let palette = pen.palette.clone();
  let evaluated = |x: i64, y: i64| d.events.iter().filter(|&&(ex, ey)| ex >= x && ey >= y && ex < x + side && ey < y + side).count();
  let read = |c: usize, q: usize| {
    let i = q * r.w + c;
    let (cx, cy) = (r.rect.x + c as i64 * side, r.rect.y + q as i64 * side);
    let n = evaluated(cx, cy);
    Some(if side == 1 {
      // (its state by its colour, where one state alone has it)
      let is = |p: &&(usize, &[u8; 4])| (0..3).all(|k| p.1[k].abs_diff(colours[i][k]) <= 1);
      let like: Vec<(usize, &[u8; 4])> = palette.iter().enumerate().skip(1).filter(|p| is(&p)).collect();
      let state = match (r.live[i], like.as_slice()) {
        (0, _) => state_words(0),
        (_, [(s, _)]) => state_words(*s as u8),
        _ => "live".to_string(),
      };
      Reading::of(state, cell_name(cx, cy)).against(if n > 0 { "evaluated in this generation" } else { "not evaluated: nothing beside it changed" })
    } else {
      let b = block_reading(r.live[i] as u64, (cx, cy), (side as u64, side as u64));
      b.against(format!("{} of its {} cells evaluated in this generation", group(n as u64), group((side as u64).saturating_mul(side as u64))))
    })
  };
  let since = pen.now - got.at;
  let mut seen: HashSet<(i64, i64)> = HashSet::new();
  let (mut sx, mut sy, mut n) = (0.0f64, 0.0f64, 0usize);
  let peak = pen.light.at(1.0);
  let c = rgba(colour());
  pen.cells(Lattice::new(px, py, s, s, r.w, r.h), (r.rect.x, r.rect.y), side as u64, &read, |ink| {
    ink.map_scaled(key, r.w as u32, r.h as u32, px, py, s, s, since, build);
    for &(ex, ey) in &d.events {
      let (bx, by) = ((ex - r.rect.x).div_euclid(side), (ey - r.rect.y).div_euclid(side));
      if bx < 0 || by < 0 || bx >= r.w as i64 || by >= r.h as i64 {
        continue;
      }
      let (cx, cy) = (px + (bx as f32 + 0.5) * s, py + (by as f32 + 0.5) * s);
      sx += cx as f64;
      sy += cy as f64;
      n += 1;
      if seen.len() < FRAMES_MOST && seen.insert((bx, by)) {
        ink.frame(px + bx as f32 * s - 1.5, py + by as f32 * s - 1.5, s + 3.0, s + 3.0, c, peak);
      }
    }
    if n > 0 {
      ink.spark((sx / n as f64) as f32, (sy / n as f64) as f32);
    }
  });
  Rect::from_min_size(pos2(px, py), egui::vec2(dw, dh))
}

/// The reading at the first step (`V.read`): the cells evaluated, and the grid they are of; where
/// the events keep no list, why.
fn reading(pen: &mut Pen, d: &EventsData, x: f32, bottom: f32, w: f32) {
  let number = n_words(d);
  match &d.why {
    None => {
      // (in full where it fits, else in fewer words, then in fewer figures)
      let few = d.n.map_or(number.clone(), brief);
      let (long, short) = (["cells evaluated in this generation,".to_string(), grid_words(d, false)], ["cells evaluated,".to_string(), grid_words(d, true)]);
      let forms = [(&number, &long), (&number, &short), (&few, &short)];
      let (number, [a, of]) = forms.into_iter().find(|(n, t)| pen.fits_beside(n, &t.join("\n"), w)).unwrap_or(forms[2]);
      let nw = pen.big(number, &format!("{}\n{of}", a.trim_end_matches(',')), x, bottom - 34.0);
      let lh = 14.0;
      let (wx, top) = (x + nw + 10.0, bottom - 3.0 - 2.0 * lh);
      pen.line(FaceId::VisCap, FaceId::VisCapNum, &beside(number, a), wx, top, lh, rgba(Ink::ink2()), 1.0);
      pen.line(FaceId::VisCap, FaceId::VisCapNum, of, wx, top + lh, lh, rgba(Ink::ink2()), 1.0);
    }
    Some(why) => {
      let nw = pen.width(FaceId::VisRead, &number, 0.0) + 10.0;
      pen.read(&number, &format!("cells evaluated: {why}"), x, bottom, w - nw);
    }
  }
}

/// The three items of a row as the drawing spreads them (`v-between`): the first at the left, the
/// last at the right, the middle one with equal room on either side.
fn between(pen: &mut Pen, x: f32, top: f32, w: f32, cap: &str, mid: &[(Color32, &str, Swatch)], last: &[(Color32, &str, Swatch)]) {
  let cw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, cap);
  let (mw, lw) = (pen.keys_width(mid), pen.keys_width(last));
  let gap = ((w - cw - mw - lw) / 2.0).max(12.0);
  pen.cap(cap, x, top, Ink::ink2());
  pen.keys(mid, x + cw + gap, top);
  pen.keys(last, (x + w - lw).max(x + cw + gap + mw + 12.0), top);
}

/// Events (`viseng.events`).
pub fn events(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<EventsData>() else { return };
  let log = got.derived.as_ref().and_then(|l| l.downcast_ref::<RunLog>());
  let (x, y, w) = (b.min.x, b.min.y, b.width());
  let evaluated = [(colour(), "evaluated", Swatch::Ring)];
  match step {
    0 => reading(pen, d, x, y + 34.0, w),
    1 => {
      // the picture, and beside it the reading, the grid, the key and the pattern
      let room = (EVENTS_ROOM[1].0 as f32, EVENTS_ROOM[1].1 as f32);
      picture(pen, d, got, x, y, room, false);
      let (cx, cw) = (x + room.0 + 14.0, w - room.0 - 14.0);
      let number = n_words(d);
      let number = if pen.fits_beside(&number, "cells\nevaluated", cw) { number } else { d.n.map_or(number, brief) };
      // (the words beside the number, or under it where it leaves them no room)
      let mut cy = y + 44.0;
      if pen.fits_beside(&number, "cells\nevaluated", cw) {
        let ww = (cw - 30.0).min(cw - pen.width(FaceId::VisRead, &number, 0.0) - 10.0);
        pen.read(&number, "cells evaluated", cx, y + 34.0, ww);
      } else {
        pen.big(&number, "cells evaluated", cx, y);
        pen.cap("cells evaluated", cx, y + 38.0, Ink::ink2());
        cy += 8.0;
      }
      match &d.why {
        None => {
          let words = [false, true].map(|short| format!("{} cells", grid_words(d, short)));
          let fits = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, &words[0]) <= cw;
          pen.cap(&words[!fits as usize], cx, cy, Ink::ink2());
          cy += 22.0;
        }
        Some(why) => cy += pen.note(why, cx, cy, cw) + 10.0,
      }
      pen.keys(&evaluated, cx, cy);
      cy += 22.0;
      pen.text_at(FaceId::VisMono, FaceId::VisMono, &d.name, cx, pen.baseline(FaceId::VisMono, cy, 14.0), false, Ink::holo2());
    }
    2 => {
      // the picture and the run so far beside it; under them what is counted, the key, the legend
      let room = (EVENTS_ROOM[2].0 as f32, EVENTS_ROOM[2].1 as f32);
      picture(pen, d, got, x, y, room, false);
      let run = Run::of(log, d);
      let chx = x + room.0 + 16.0;
      chart(pen, d, &run, chx, y, (x + w - chx).max(120.0), room.1, true);
      let cap = match &d.why {
        None => format!("{} cells evaluated {}", n_words(d), grid_words(d, false)),
        Some(why) => format!("no cell evaluated by events: {why}"),
      };
      let lg = legend(pen);
      between(pen, x, y + room.1 + 10.0, w, &cap, &evaluated, &lg);
    }
    _ => events_max(pen, b, d, got, log),
  }
}

/// Events maximized: at the left the numbers it is drawn from and the first cells of the list; in
/// the middle the picture and the run so far, as large as drawn where there is room; at the right
/// its terms and where it is read from.
fn events_max(pen: &mut Pen, b: Rect, d: &EventsData, got: &Got, log: Option<&RunLog>) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  let dash = || "–".to_string();
  let run = Run::of(log, d);
  pen.part(super::Part::Left);
  let lw = parts.left.width();
  let grid = d.grid_cells();
  let mut rows = vec![
    KvRow::Head("This generation"),
    KvRow::Row("generation", group(d.generation), None),
    KvRow::Row("cells evaluated", n_words(d), None),
    KvRow::Row("cells of the grid", grid.map_or_else(dash, group), None),
    KvRow::Row("of the grid", match (d.n, grid) {
      (Some(n), Some(g)) => pct(n, g, 3),
      _ => dash(),
    }, None),
  ];
  // (what is measured here is none of the paper's)
  if !pen.printed {
    rows.push(KvRow::Row("the events were fetched in", if d.holder == Some(ghl::EngineKind::HostCells) && d.why.is_none() { ms(d.took) } else { dash() }, None));
  }
  rows.push(KvRow::Head("The run"));
  match run.span {
    Some((gens, events, ran)) => {
      rows.push(KvRow::Row("generations run", group(gens), None));
      rows.push(KvRow::Row("cells evaluated in them", group(events), None));
      rows.push(KvRow::Row("a generation", if ran > 0 { format!("{:.2}", events as f64 / ran as f64) } else { dash() }, None));
    }
    None => rows.push(KvRow::Row("generations run", dash(), None)),
  }
  rows.push(KvRow::Row("live cells", d.population.map_or_else(dash, |p| group(p.min(u64::MAX as u128) as u64)), None));
  rows.push(KvRow::Head("The pattern"));
  rows.push(KvRow::Row("states of the rule", d.states.to_string(), None));
  let mut ly = y + pen.kv_list(&rows, x, y, lw) + 18.0;
  ly += pen.h("The cells evaluated", x, ly, lw) + 8.0;
  match &d.why {
    None if d.listed.is_empty() => {
      pen.note("none: no cell's neighbourhood changed", x, ly, lw);
    }
    None => {
      // (as many as the column holds)
      let most = super::table_rows(ly, parts.left.max.y, 6.0 + CAP_LINE);
      let table: Vec<Vec<Td>> =
        d.listed.iter().take(most).enumerate().map(|(i, &(cx, cy, s))| vec![Td::num((i + 1).to_string()), Td::place(group_i(cx)), Td::place(group_i(cy)), Td::num(s.to_string())]).collect();
      let read = |r: usize| {
        let (cx, cy, s) = d.listed[r];
        Reading::of(state_words(s), cell_name(cx, cy)).against(format!("evaluated in this generation, {} of {}", r + 1, n_words(d)))
      };
      ly += pen.table(&["cell", "x", "y", "state"], &table, &[], (x, ly, lw), &|r| Some(Thing::Cell(d.listed[r].0, d.listed[r].1)), &read);
      let n = d.n.unwrap_or(0);
      if n > table.len() as u64 {
        pen.note(&format!("the first {} of {}, in the engine's order", table.len(), group(n)), x, ly + 6.0, lw);
      }
    }
    Some(why) => {
      pen.note(&format!("none: {why}"), x, ly, lw);
    }
  }
  // the middle: the picture and the run so far, as drawn where the room holds them (the picture at
  // half the width at the most); the key, the legend, what the axes are
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  let room_h = (b.max.y - y - CAP_LINE - 14.0).max(60.0);
  let full = (EVENTS_ROOM[3].0 as f32, EVENTS_ROOM[3].1 as f32);
  let k = (((mw - 24.0) / 2.0) / full.0).min(room_h / full.1).min(1.0);
  let room = ((full.0 * k).floor(), (full.1 * k).floor());
  picture(pen, d, got, mx, y, room, true);
  let chx = mx + room.0 + 24.0;
  chart(pen, d, &run, chx, y, mx + mw - chx, room.1, true);
  let note = axes_words(pen.opt(&vis_set::X_RUN) == 1, pen.opt(&vis_set::Y_CELLS) == 1);
  let ky = y + room.1 + 10.0;
  let keys = [(colour(), "a cell the events evaluate", Swatch::Ring)];
  let lg = legend(pen);
  let kw = pen.keys_width(&keys);
  pen.keys(&keys, mx, ky);
  let lgw = pen.keys_width(&lg);
  let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note);
  let gap = ((mw - kw - lgw - nw) / 2.0).max(12.0);
  pen.keys(&lg, mx + kw + gap, ky);
  if kw + lgw + nw + 24.0 <= mw {
    pen.cap(note, mx + mw - nw, ky, Ink::ink3());
  }
  // the right: the terms, where it is read from
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = y + pen.terms(&[EVENT, EVALUATED, GRID], rx, y, rw) + 18.0;
  pen.read_from(EVENTS_READ, rx, ry, rw);
}

/// A coordinate grouped as the drawing groups numbers, its sign kept.
fn group_i(v: i64) -> String {
  if v < 0 {
    format!("-{}", group(v.unsigned_abs()))
  } else {
    group(v as u64)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_share_and_a_time_are_written_as_the_drawing_writes_them() {
    assert_eq!(pct(8, 47_089, 3), "0.017 %");
    assert_eq!(pct(1, 0, 3), "0.000 %");
    assert_eq!(ms(2.6e-6), "0.003 ms");
    assert_eq!(ms(0.0125), "12 ms");
    assert_eq!(group_i(-1234), "-1,234");
  }
}
