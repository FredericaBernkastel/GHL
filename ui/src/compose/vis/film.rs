//! Film (`viseng.film`): the universe at each run length, a raster kept as the run passes each
//! power of two from `2^10` on, as its drawing has it (`ui/tools/vis/eng.js`): the newest beside
//! its reading; a strip of them with what each took to reach; with the engine that finished the
//! stride there; maximized, the numbers it is drawn from and every raster as a row.

use egui::Rect;

use super::{marks::Reading, plot::raised, race::time_words, rgba, Datum, FaceId, KvRow, Pen, Plain, Td, CAP_LINE};
use crate::app::{
  values::group,
  vis_film::{Film, FilmFrame, FILM_FROM},
  vis_race::{engine_colour, engine_name, SesData},
};
use crate::compose::theme::Ink;
use crate::vis_set;

/// The terms Film defines.
const RUN_LENGTH: (&str, &str) =
  ("Run length", "The generations run since the pattern was loaded. The strip keeps the universe at each power of two of it, from 1,024 generations on.");
const STRIDE: (&str, &str) = crate::terms::STRIDE.pair();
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
fn raster(pen: &mut Pen, kept: Place, now: f64, newest: bool, x: f32, y: f32, tw: f32, th: f32) {
  let f = kept.frame;
  let half = if f.is_some() { 1.0 } else { 0.5 };
  let mut grid = rgba(super::rule::GRID);
  grid[3] *= half;
  pen.plain(Plain::Ground, |ink| ink.frame_round(x, y, tw, th, grid, 1.0));
  pen.mark(Rect::from_min_size(egui::pos2(x, y), egui::vec2(tw, th)), kept, |ink| {
    ink.fill(x, y, tw, th, [0.0, 0.0, 0.0, half], 1.0);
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
      ink.map_scaled(key, r.w as u32, r.h as u32, x + ((tw - dw) / 2.0).floor(), y + ((th - dh) / 2.0).floor(), s, s, now - f.at, |out| {
        for (i, c) in r.srgb().iter().enumerate() {
          out[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], super::map_code(0, true)]);
        }
      });
    }
    if newest {
      ink.spark(x + tw - 4.0, y + 4.0);
    }
  });
}

/// A run length's place in the strip: the raster kept there, or, where the run has not come to it, where
/// the run is.
#[derive(Clone, Copy)]
struct Place<'a> {
  k: u32,
  frame: Option<&'a FilmFrame>,
  /// the first raster is still to come: it is awaited as such
  first: bool,
  at: u64,
}

impl Datum for Place<'_> {
  fn reading(&self) -> Reading {
    match self.frame {
      Some(f) => frame_reading(f),
      None if self.first => Reading::of("no raster yet", format!("the first is kept as the run passes {} generations", pow2(self.k))).against(format!("the run is at generation {}", group(self.at))),
      None => Reading::of("not reached yet", format!("{} generations", pow2(self.k))).against(format!("the run is at generation {}", group(self.at))),
    }
  }
}

/// A raster kept: how long the run took to there, against its pace since its beginning.
fn frame_reading(f: &FilmFrame) -> Reading {
  let r = Reading::of(format!("reached in {}", time_words(f.seconds)), format!("{} generations: kept at generation {}, held by {}, {} live cells", pow2(f.k), group(f.generation), engine_name(f.engine), group(f.population)));
  if f.seconds > 0.0 { r.against(format!("{} generations a second from the start to there", super::race::count_words(f.generation as f64 / f.seconds))) } else { r }
}

/// What stands between two rasters `tw` wide: down, and across.
fn gaps(tw: f32) -> (f32, f32) {
  if tw > 200.0 {
    (22.0, 16.0)
  } else if tw > 100.0 {
    (12.0, 10.0)
  } else {
    (8.0, 8.0)
  }
}

/// How many rasters a row, and how wide each, so that every one of them is as large in `room` as it can be
/// with `lines` of words under it.
fn filling(film: &Film, room: egui::Vec2, lines: usize) -> (f32, usize) {
  let n = film.frames.len().max(1);
  let words = 4.0 + 14f32.max(12.0 * lines as f32);
  let fits = |tw: f32, per: usize| {
    let ((gy, gx), rows) = (gaps(tw), n.div_ceil(per) as f32);
    let th = tile_size(film, tw, f32::INFINITY).1;
    per as f32 * (tw + gx) - gx <= room.x && rows * (th + words + gy) - gy <= room.y
  };
  let widest = |per: usize| (8..=room.x.max(8.0) as u32).rev().map(|w| w as f32).find(|&w| fits(w, per)).unwrap_or(8.0);
  (1..=n).map(|per| (widest(per), per)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((8.0, 1))
}

/// The strip (`strip` in Film's drawing): a raster `tw` wide each, `per` to a row, each with its
/// caption under it (`lines` of them): the run lengths kept and those to come, the newest last; as
/// many rows as `b` has room for, the newest kept.
fn strip(pen: &mut Pen, s: &SesData, b: Rect, tw: f32, per: usize, lines: usize, caption: &dyn Fn(&mut Pen, &FilmFrame, f32, f32)) -> f32 {
  let film = &*s.film;
  let (tw, th) = tile_size(film, tw, (b.height() - 4.0 - CAP_LINE.max(12.0 * lines as f32)).max(8.0));
  let (gy, gx) = gaps(tw);
  let cap_h = 14f32.max(12.0 * lines as f32);
  let item_h = th + 4.0 + cap_h;
  let rows_fit = (((b.height() + gy) / (item_h + gy)).floor() as usize).max(1);
  // (the run lengths to come have a place each, unless the settings put those away)
  let to_come = pen.on(&vis_set::TO_COME);
  let all: Vec<u32> = slots(film).into_iter().filter(|k| to_come || film.frames.iter().any(|f| f.k == *k)).collect();
  if all.is_empty() {
    return pen.note(&format!("none kept yet: the first is as the run passes {} generations", pow2(FILM_FROM)), b.min.x, b.min.y, b.width());
  }
  let rows = all.len().div_ceil(per);
  let skip = rows.saturating_sub(rows_fit) * per;
  let newest = film.newest().map(|f| f.k);
  let mut bottom = b.min.y;
  for (i, &k) in all.iter().enumerate().skip(skip) {
    let n = i - skip;
    let (x, y) = (b.min.x + (n % per) as f32 * (tw + gx), b.min.y + (n / per) as f32 * (item_h + gy));
    let f = film.frames.iter().find(|f| f.k == k);
    let at = s.now_point().map_or(0, |p| p.generation);
    raster(pen, Place { k, frame: f, first: false, at }, s.now, newest == Some(k), x, y, tw, th);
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
  pen.plain(Plain::Beside, |ink| ink.fill(x, base - 8.0, 8.0, 8.0, rgba(engine_colour(e)), 1.0));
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
      // (one taller than the reading, as a tall universe's is, begins under the head)
      let (rx, ry) = (b.max.x - 1.0 - tw, (b.max.y - 3.0 - th).min(bottom - th).max(y - 5.0));
      let newest = film.newest();
      let at = s.now_point().map_or(0, |p| p.generation);
      raster(pen, Place { k: newest.map_or(FILM_FROM, |f| f.k), frame: newest, first: true, at }, s.now, true, rx, ry, tw, th);
    }
    1 | 2 if pen.printed => {
      // (the paper's rasters alone, with none to come: as large as they can be)
      let (tw, per) = filling(film, b.size(), step);
      strip(pen, s, b, tw, per, step, if step == 1 { &caption1 } else { &caption2 });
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

/// The caption of a raster in the strip maximized: its run length and what it took to reach, the engine and
/// the live cells there; as much of it as its raster is wide.
fn caption_wide(pen: &mut Pen, f: &FilmFrame, x: f32, y: f32, tw: f32) {
  let w = pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, &pow2(f.k), x, y, CAP_LINE, rgba(Ink::ink()), 1.0);
  let fits = |pen: &Pen, t: &str, from: f32| from + pen.line_width(FaceId::VisKeyNum, FaceId::VisKeyNum, t) <= tw + 8.0;
  let (g, t) = (group(f.generation), time_words(f.seconds));
  let says = [format!(" · generation {g} · reached in {t}"), format!(" · generation {g} · {t}"), format!(" · {t}")];
  let t = says.iter().find(|t| fits(pen, t, w)).unwrap_or(&says[2]);
  pen.line(FaceId::VisKeyNum, FaceId::VisKeyNum, t, x + w, y, CAP_LINE, rgba(Ink::ink2()), 1.0);
  let (e, n) = (engine_name(f.engine), group(f.population));
  let says = [format!("{e} · {n} live cells"), format!("{e} · {n} live"), e.to_string()];
  let t = says.iter().find(|t| fits(pen, t, 14.0)).unwrap_or(&says[2]).clone();
  engine_line(pen, f.engine, t, x, y + CAP_LINE);
}

/// Film maximized as the paper printed it: its universe at every run length it was raced on, and what each
/// race took beside Golly.
fn film_printed(pen: &mut Pen, b: Rect, s: &SesData) {
  let (film, log) = (&*s.film, &crate::results::results().race);
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  let (x, y) = (b.min.x, b.min.y);
  pen.part(super::Part::Left);
  let dash = || "–".to_string();
  let best = log.rows.iter().filter_map(|r| Some((r.1? / r.3 .0, r.0))).max_by(|a, b| a.0.total_cmp(&b.0));
  let newest = film.newest();
  let rows = [
    KvRow::Head("The paper's runs"),
    KvRow::Row("pattern", log.pattern.clone(), None),
    KvRow::Row("rule", log.rule.clone(), None),
    KvRow::Row("run lengths", log.rows.len().to_string(), None),
    KvRow::Row("the longest, generations", log.rows.last().map_or_else(dash, |r| group(r.0)), None),
    KvRow::Row("live cells there", newest.map_or_else(dash, |f| group(f.population)), None),
    KvRow::Head("Against Golly at its best"),
    KvRow::Row("the race is as fast at the most", best.map_or_else(dash, |b| format!("{}×", super::logs::ratio_words(b.0))), None),
    KvRow::Row("on so many generations", best.map_or_else(dash, |b| group(b.1)), None),
    KvRow::Row("Golly was given, a configuration", time_words(log.golly_limit), None),
    KvRow::Head("The strip"),
    KvRow::Row("a raster", newest.filter(|f| f.raster.w > 0).map_or_else(dash, |f| format!("{} × {} cells", group(f.raster.rect.w), group(f.raster.rect.h))), None),
    KvRow::Row("a point of it, cells", newest.map_or_else(dash, |f| format!("{0} × {0}", 1u64 << f.raster.level)), None),
  ];
  pen.kv_list(&rows, x, y, parts.left.width());
  pen.part(super::Part::Middle);
  let (mx, mw) = (parts.mid.min.x, parts.mid.width().floor());
  let table_h = 17.0 + 8.0 + CAP_LINE + 5.0 + log.rows.len() as f32 * (super::TD_LINE + 4.0);
  let room = Rect::from_min_max(egui::pos2(mx, y), egui::pos2(mx + mw, (b.max.y - table_h - 22.0).max(y + (b.height() * 0.4).floor())));
  let (tw, per) = filling(film, room.size(), 2);
  let sh = strip(pen, s, room, tw, per, 2, &|pen, f, x, y| caption_wide(pen, f, x, y, tw));
  let ty = y + sh + 22.0;
  let hy = ty + pen.h("Every run of them, timed", mx, ty, mw) + 8.0;
  let golly = |r: &crate::results::RaceRow| r.1.map_or_else(|| format!("over {}", time_words(log.golly_limit)), time_words);
  let times = |r: &crate::results::RaceRow| r.1.map_or_else(dash, |g| format!("{}×", super::logs::ratio_words(g / r.3 .0)));
  let list: Vec<Vec<Td>> = log
    .rows
    .iter()
    .zip(&film.frames)
    .map(|(r, f)| {
      let first = |t: &(f64, crate::results::First)| Td::swatch(t.1.name().trim_start_matches("the "), Ink::eng(t.1.colour()));
      vec![Td::num(group(r.0)), Td::num(golly(r)), Td::num(time_words(r.4 .0)), first(&r.4), Td::num(time_words(r.3 .0)), first(&r.3), Td::num(times(r)), Td::num(group(f.population))]
    })
    .collect();
  let head = ["generations", "Golly", "race, CPU alone", "finished first", "race, with the GPU", "finished first", "as fast as Golly", "live cells"];
  let read = |k: usize| {
    let r = &log.rows[k];
    Reading::of(time_words(r.3 .0), format!("the race with the GPU on {} generations of {}", group(r.0), log.pattern)).against(format!("{} finished first; on the CPU alone {}, {}; Golly {}", r.3 .1.name(), time_words(r.4 .0), r.4 .1.name(), golly(r)))
  };
  pen.table(&head, &list, &[], (mx, hy, mw), &|_| None, &read);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = y + pen.terms(&[RUN_LENGTH, HOLDER], rx, y, rw) + 18.0;
  let l = &crate::results::results().logs["race"];
  pen.read_from(&format!("The times are the paper's, `{}`, measured {} on one machine ({}): each run length is a run of its own from the pattern as it is loaded, and every final state equals Golly's. The rasters are the engines' own of the same generations, made again and shipped with the program.", l.path, l.date, crate::results::results().machine), rx, ry, rw);
}

/// Film maximized: at the left the numbers it is drawn from; in the middle the strip, larger, and
/// the rasters kept as rows; at the right its terms and where the data are read from.
fn film_max(pen: &mut Pen, b: Rect, s: &SesData) {
  if pen.printed {
    return film_printed(pen, b, s);
  }
  let film = &*s.film;
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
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
  // (a run far past 2^20 has more run lengths than there is room for: the strip has four tenths of
  // the height at the least, the table what it leaves, and each of them the newest)
  let room = Rect::from_min_max(egui::pos2(mx, y), egui::pos2(mx + mw, (b.max.y - table_h - 22.0).max(y + (b.height() * 0.4).floor())));
  let (tw_shown, _) = tile_size(film, tw, (room.height() - 28.0).max(8.0));
  let sh = strip(pen, s, room, tw, 5, 2, &|pen, f, x, y| caption_wide(pen, f, x, y, tw_shown));
  let ty = y + sh + 22.0;
  let hy = ty + pen.h("The rasters kept so far", mx, ty, mw) + 8.0;
  if film.frames.is_empty() {
    pen.note(&format!("none yet: the first is kept as the run passes {}", pow2(FILM_FROM)), mx, hy, mw);
  } else {
    let kept = film.frames.len();
    let most = super::table_rows(hy, b.max.y, 0.0);
    let most = if kept > most { super::table_rows(hy, b.max.y, 6.0 + CAP_LINE) } else { kept };
    let rows: Vec<Vec<Td>> = film.frames[kept - most..]
      .iter()
      .map(|q| {
        vec![
          Td::num(pow2(q.k)),
          Td::place(group(q.generation)),
          Td::num(time_words(q.seconds)),
          Td::num(group(q.stride.0)),
          Td::num(time_words(q.stride.1)),
          Td::swatch(engine_name(q.engine), engine_colour(q.engine)),
          Td::num(group(q.population)),
        ]
      })
      .collect();
    let head = ["run length", "generation", "reached in", "its stride", "the stride took", "engine", "live cells"];
    let h = pen.table(&head, &rows, &[rows.len() - 1], (mx, hy, mw), &|_| None, &|r| frame_reading(&film.frames[kept - most + r]));
    if most < kept {
      pen.cap(&format!("the newest {most} of {kept}"), mx, hy + h + 6.0, Ink::ink3());
    }
  }
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = y + pen.terms(&[RUN_LENGTH, STRIDE, HOLDER, KEPT], rx, y, rw) + 18.0;
  pen.read_from(crate::app::vis_film::FILM_READ, rx, ry, rw);
}
