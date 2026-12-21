//! Film (`viseng.film`): the universe at each run length, a raster kept as the run passes each
//! power of two from `2^10` on, as its drawing has it (`ui/tools/vis/eng.js`): the newest beside
//! its reading; a strip of them with what each took to reach; with the engine that finished the
//! stride there; maximized, the numbers it is drawn from and every raster as a row.

use egui::Rect;

use super::{plot::raised, race::time_words, rgba, FaceId, KvRow, Pen, Td, CAP_LINE};
use crate::app::{
  values::group,
  vis_film::{Film, FilmFrame, FILM_FROM},
  vis_race::{engine_colour, engine_name, SesData},
};
use crate::compose::theme::Ink;

/// The terms Film defines.
const RUN_LENGTH: (&str, &str) =
  ("Run length", "The generations run since the pattern was loaded. The strip keeps the universe at each power of two of it, from 1,024 generations on.");
const STRIDE: (&str, &str) = ("Stride", "The generations the holder runs before it looks up: long enough to be fast, short enough for a frame.");
const HOLDER: (&str, &str) = ("Holder", "The engine that has the universe's state and steps it. Every engine is exact, so which one holds the state changes the speed and nothing else.");
const KEPT: (&str, &str) =
  ("Kept, not computed again", "A raster is taken as the run passes the generation, with the time and the engine. A rewind starts the strip afresh.");

/// `2^k`, its exponent raised.
fn pow2(k: u32) -> String {
  format!("2{}", raised(k as i32))
}

/// What the foot says the strip costs: a raster a power of two, and how many of its places are
/// kept.
pub fn cost_words(s: &SesData, step: usize) -> String {
  let kept = format!("{} of {} kept", s.film.frames.len(), slots(&s.film).len());
  if step == 0 {
    kept
  } else {
    format!("a raster kept as the run passes each power of two · {kept}")
  }
}

/// The run lengths the strip has a place for: from `2^10` to `2^20` (those not passed yet at half
/// their light), and past it each one kept.
fn slots(film: &Film) -> Vec<u32> {
  let top = film.newest().map_or(20, |f| f.k.max(20)).min(63);
  (FILM_FROM..=top).collect()
}

/// A raster's place: `tw` wide, as tall as the newest raster's universe is for its width (the
/// drawing's frame), `most` high at the most.
fn tile_size(film: &Film, tw: f32, most: f32) -> (f32, f32) {
  let aspect = film.newest().filter(|f| f.raster.w > 0).map_or(0.5, |f| f.raster.rect.h as f32 / f.raster.rect.w as f32);
  let th = (tw * aspect).round().max(4.0);
  if th > most {
    ((most / aspect).round().max(4.0), most.round())
  } else {
    (tw, th)
  }
}

/// A raster in its place (`tw × th` at `(x, y)`): on black, outlined in the grid's colour, the
/// universe fitted into it and centred, flashing at the peak as it is kept and falling back; the
/// newest with a spark in its corner. A run length not passed yet: its place, at half its light.
fn raster(pen: &mut Pen, f: Option<&FilmFrame>, now: f64, newest: bool, x: f32, y: f32, tw: f32, th: f32) {
  let half = if f.is_some() { 1.0 } else { 0.5 };
  let mut grid = rgba(super::rule::GRID);
  grid[3] *= half;
  pen.frame(x - 1.0, y - 1.0, tw + 2.0, th + 2.0, grid, 1.0);
  pen.fill(x, y, tw, th, [0.0, 0.0, 0.0, half], 1.0);
  let Some(f) = f else { return };
  let r = &f.raster;
  if r.w > 0 && r.h > 0 {
    let s = (tw / r.w as f32).min(th / r.h as f32);
    let (dw, dh) = (r.w as f32 * s, r.h as f32 * s);
    let key = {
      use std::hash::{Hash, Hasher};
      let mut hs = std::collections::hash_map::DefaultHasher::new();
      ("film", std::sync::Arc::as_ptr(&f.raster) as usize, f.k).hash(&mut hs);
      hs.finish()
    };
    let px = r.srgb();
    pen.map_scaled(key, r.w as u32, r.h as u32, x + ((tw - dw) / 2.0).floor(), y + ((th - dh) / 2.0).floor(), s, s, now - f.at, |out| {
      for (i, c) in px.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(0, true)]);
      }
    });
  }
  if newest {
    pen.spark(x + tw - 4.0, y + 4.0);
  }
}

/// The strip (`strip` in Film's drawing): a raster `tw` wide each, `per` to a row, each with its
/// caption under it (`lines` of them): the run lengths kept and those to come, the newest last; as
/// many rows as `b` has room for, the newest kept.
fn strip(pen: &mut Pen, s: &SesData, b: Rect, tw: f32, per: usize, lines: usize, caption: &dyn Fn(&mut Pen, &FilmFrame, f32, f32)) -> f32 {
  let film = &*s.film;
  let (tw, th) = tile_size(film, tw, (b.height() - 4.0 - CAP_LINE.max(12.0 * lines as f32)).max(8.0));
  let (gy, gx) = if tw > 200.0 {
    (22.0, 16.0)
  } else if tw > 100.0 {
    (12.0, 10.0)
  } else {
    (8.0, 8.0)
  };
  let cap_h = 14f32.max(12.0 * lines as f32);
  let item_h = th + 4.0 + cap_h;
  let rows_fit = (((b.height() + gy) / (item_h + gy)).floor() as usize).max(1);
  let all = slots(film);
  let rows = all.len().div_ceil(per);
  let skip = rows.saturating_sub(rows_fit) * per;
  let newest = film.newest().map(|f| f.k);
  let mut bottom = b.min.y;
  for (i, &k) in all.iter().enumerate().skip(skip) {
    let n = i - skip;
    let (x, y) = (b.min.x + (n % per) as f32 * (tw + gx), b.min.y + (n / per) as f32 * (item_h + gy));
    let f = film.frames.iter().find(|f| f.k == k);
    raster(pen, f, s.now, newest == Some(k), x, y, tw, th);
    let cy = y + th + 4.0;
    match f {
      Some(f) => caption(pen, f, x, cy),
      None => {
        let mut c = rgba(Ink::ink3());
        c[3] *= 0.8;
        pen.line(FaceId::VisCap, FaceId::VisCapNum, &pow2(k), x, cy, CAP_LINE, c, 1.0);
      }
    }
    bottom = y + item_h;
  }
  bottom - b.min.y
}

/// A raster's caption of one line: its run length and the time it took to reach.
fn caption1(pen: &mut Pen, f: &FilmFrame, x: f32, y: f32) {
  pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &format!("{} · {}", pow2(f.k), time_words(f.seconds)), x, y, CAP_LINE, rgba(Ink::ink2()), 1.0);
}

/// A raster's caption of two lines: its run length (in the ink) and the time it took to reach; the
/// engine that finished the stride there.
fn caption2(pen: &mut Pen, f: &FilmFrame, x: f32, y: f32) {
  let w = pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &pow2(f.k), x, y, CAP_LINE, rgba(Ink::ink()), 1.0);
  pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &format!(" · {}", time_words(f.seconds)), x + w, y, CAP_LINE, rgba(Ink::ink2()), 1.0);
  engine_line(pen, f.engine, engine_name(f.engine).to_string(), x, y + CAP_LINE);
}

/// An engine's swatch and words after it, on a caption's line.
fn engine_line(pen: &mut Pen, e: ghl::EngineKind, words: String, x: f32, y: f32) {
  let base = pen.baseline(FaceId::VisKeyNum, y, CAP_LINE);
  pen.fill(x, base - 8.0, 8.0, 8.0, rgba(engine_colour(e)), 1.0);
  pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &words, x + 14.0, y, CAP_LINE, rgba(Ink::ink2()), 1.0);
}

/// Film (`viseng.film`).
pub fn film(pen: &mut Pen, b: Rect, step: usize, got: &super::Got) {
  let Some(s) = got.data.downcast_ref::<SesData>() else { return };
  let film = &*s.film;
  let (x, y) = (b.min.x, b.min.y);
  match step {
    0 => {
      // the reading: the newest run length and what it took to reach; its raster at the right,
      // standing on the reading's foot
      let bottom = y + 34.0;
      match film.newest() {
        Some(f) => {
          pen.read(&pow2(f.k), &format!("generations, reached\nin {}", time_words(f.seconds)), x, bottom, f32::INFINITY);
        }
        None => {
          pen.read("–", &format!("the run has not passed {} yet", pow2(FILM_FROM)), x, bottom, f32::INFINITY);
        }
      }
      let (tw, th) = tile_size(film, 56.0, (b.height() - 4.0).max(8.0));
      raster(pen, film.newest(), s.now, true, b.max.x - 1.0 - tw, (b.max.y - 3.0 - th).min(bottom - 2.0 - th + 2.0), tw, th);
    }
    1 => {
      strip(pen, s, b, 88.0, 4, 1, &caption1);
    }
    2 => {
      strip(pen, s, b, 136.0, 5, 2, &caption2);
    }
    _ => film_max(pen, b, s),
  }
}

/// Film maximized: at the left the numbers it is drawn from; in the middle the strip, larger, and
/// the rasters kept as rows; at the right its terms and where the data are read from.
fn film_max(pen: &mut Pen, b: Rect, s: &SesData) {
  let film = &*s.film;
  let parts = pen.wide(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  pen.part(super::Part::Left);
  let f = film.newest();
  let dash = || "–".to_string();
  let all = slots(film);
  let mut rows = vec![
    KvRow::Head("The run"),
    KvRow::Row("rasters kept", format!("{} of {}", group(film.frames.len() as u64), group(all.len() as u64)), None),
    KvRow::Row("the newest, at generation", f.map_or_else(dash, |f| group(f.generation)), None),
    KvRow::Row("reached in", f.map_or_else(dash, |f| time_words(f.seconds)), None),
    KvRow::Row("generations a second, to there", f.filter(|f| f.seconds > 0.0).map_or_else(dash, |f| super::race::count_words(f.generation as f64 / f.seconds)), None),
  ];
  match f {
    Some(f) => rows.push(KvRow::Swatch("the engine that finished the stride", engine_name(f.engine).to_string(), engine_colour(f.engine))),
    None => rows.push(KvRow::Row("the engine that finished the stride", dash(), None)),
  }
  rows.push(KvRow::Row("live cells there", f.map_or_else(dash, |f| group(f.population)), None));
  rows.push(KvRow::Head("The strip"));
  rows.push(KvRow::Row("from", pow2(FILM_FROM), None));
  rows.push(KvRow::Row("to", pow2(*all.last().unwrap_or(&20)), None));
  rows.push(KvRow::Row("a raster", f.filter(|f| f.raster.w > 0).map_or_else(dash, |f| format!("{} × {} cells", group(f.raster.rect.w), group(f.raster.rect.h))), None));
  pen.kv_list(&rows, x, y, parts.left.width());
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  // the strip, larger: five to a row, 320 wide where the middle holds them, and the rows kept
  let tw = (320f32).min(((mw - 4.0 * 16.0) / 5.0).floor());
  let table_h = 17.0 + 8.0 + CAP_LINE + 5.0 + all.len() as f32 * (super::TD_LINE + 4.0);
  let room = Rect::from_min_max(egui::pos2(mx, y), egui::pos2(mx + mw, (b.max.y - table_h - 22.0).max(y + 100.0)));
  let sh = strip(pen, s, room, tw, 5, 2, &|pen, f, x, y| {
    let w = pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &pow2(f.k), x, y, CAP_LINE, rgba(Ink::ink()), 1.0);
    pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &format!(" · generation {} · reached in {}", group(f.generation), time_words(f.seconds)), x + w, y, CAP_LINE, rgba(Ink::ink2()), 1.0);
    engine_line(pen, f.engine, format!("{} · {} live cells", engine_name(f.engine), group(f.population)), x, y + CAP_LINE);
  });
  let ty = y + sh + 22.0;
  let hy = ty + pen.h("The rasters kept so far", mx, ty, mw) + 8.0;
  if film.frames.is_empty() {
    pen.note(&format!("none yet: the first is kept as the run passes {}", pow2(FILM_FROM)), mx, hy, mw);
  } else {
    let rows: Vec<Vec<Td>> = film
      .frames
      .iter()
      .map(|q| {
        vec![
          Td::num(pow2(q.k)),
          Td::num(group(q.generation)),
          Td::num(time_words(q.seconds)),
          Td::num(group(q.stride.0)),
          Td::num(time_words(q.stride.1)),
          Td::swatch(engine_name(q.engine), engine_colour(q.engine)),
          Td::num(group(q.population)),
        ]
      })
      .collect();
    pen.table_on(&["run length", "generation", "reached in", "its stride", "the stride took", "engine", "live cells"], &rows, Some(rows.len() - 1), mx, hy, mw);
  }
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let mut ry = y + pen.terms(&[RUN_LENGTH, STRIDE, HOLDER, KEPT], rx, y, rw) + 18.0;
  ry += pen.h("Read from", rx, ry, rw) + 8.0;
  pen.para(
    crate::app::vis_film::FILM_READ,
    rx,
    ry,
    rw,
  );
}
