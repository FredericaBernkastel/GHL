//! Universes (`visres.universes`): the patterns of the paper's suite side by side, each a small picture of
//! its cells as it is loaded, named by its file. A picture picked opens its pattern.

use egui::{vec2, Rect};

use super::{
  logs::ratio_words,
  marks::{Lattice, Reading, Thing},
  rgba, FaceId, Got, KvRow, Pen, Plain, CAP_LINE,
};
use crate::app::{values::group, vis_results::LogData};
use crate::compose::theme::Ink;
use crate::results::{case, results, universes as pictures, Case, Pictured, With};
use crate::vis_set;

const SUITE: (&str, &str) = ("The suite", "The paper's 56 chosen cases: 31 patterns and seven random soups, some of them for several run lengths or under several rules.");
const SOUP: (&str, &str) = ("Soup", "A square of cells at random, one half of them live: made again from its seed, the same everywhere.");
const LOADED: (&str, &str) = ("As it is loaded", "The cells of the pattern's file before a generation is run, each pixel the mean of the cells under it.");

/// A picture's name: its file's, without the ending, or the soup's.
fn name_of(p: &Pictured) -> String {
  case(p.case).map_or_else(|| p.name.clone(), |c| c.short().to_string())
}

/// The suite's cases of a pattern.
fn cases_of(p: &Pictured) -> Vec<&'static Case> {
  results().suite.iter().filter(|c| c.name == p.name && c.file == p.file).collect()
}

fn reading(p: &Pictured) -> Reading {
  let of = cases_of(p);
  let mut rules: Vec<&str> = of.iter().map(|c| c.rule.as_str()).collect();
  rules.dedup();
  let longest = of.iter().map(|c| c.gens).max().unwrap_or(0);
  let best = of.iter().filter_map(|c| c.ratio(With::Gpu).or(c.ratio(With::Cpu))).fold(0.0, f64::max);
  let part = p.part.map_or(String::new(), |(w, h)| format!("; pictured, {} × {} of them at its end", group(w), group(h)));
  Reading::of(name_of(p), format!("{} × {} cells, {} live, under {}{part}", group(p.boxed.0), group(p.boxed.1), group(p.boxed.2), rules.join(", "))).against(format!(
    "{} of the suite's cases, for {}{} generations; {}× as fast as Golly at the most",
    of.len(),
    if of.len() > 1 { "up to " } else { "" },
    group(longest),
    ratio_words(best)
  ))
}

/// The line round a picture `tw × th` from `(x, y)`: in the grid's colour; the pattern open framed in the
/// ink, the one picked in the warm colour.
fn round(pen: &mut Pen, p: &Pictured, x: f32, y: f32, tw: f32, th: f32, d: &LogData) {
  let of_case = |c: usize| case(c).is_some_and(|c| c.name == p.name && c.file == p.file);
  let mine = d.cases.iter().any(|&c| of_case(c));
  let picked = pen.picks.case.is_some_and(of_case);
  let c = if picked {
    Ink::hot()
  } else if mine {
    Ink::ink()
  } else {
    super::rule::GRID
  };
  let light = pen.light.at(if picked { 0.5 } else { 0.0 });
  pen.plain(Plain::Over, |ink| ink.frame_round(x, y, tw, th, rgba(c), light));
}

/// A picture fitted into `w × h` pixels, centred, and handed over pixel by pixel: a pattern pictured cell
/// by cell enlarged by whole numbers alone, so that its cells stay square; one made smaller the mean of
/// what each pixel covers, in linear light.
fn fitted(p: &Pictured, w: usize, h: usize, mut put: impl FnMut(usize, usize, [u8; 3])) {
  let all = pictures();
  let at = |x: usize, y: usize| {
    let o = ((p.y as usize + y) * all.w as usize + x) * 4;
    [all.rgba[o], all.rgba[o + 1], all.rgba[o + 2]]
  };
  let (pw, ph) = (p.w as usize, p.h as usize);
  let s = (w as f32 / pw as f32).min(h as f32 / ph as f32);
  let s = if s >= 1.0 && p.per == 1 { s.floor() } else { s };
  let (dw, dh) = (((pw as f32 * s).round() as usize).clamp(1, w), ((ph as f32 * s).round() as usize).clamp(1, h));
  let (x0, y0) = ((w - dw) / 2, (h - dh) / 2);
  let lin: Vec<f32> = (0..256).map(|v| crate::compose::theme::to_linear(v as f32 / 255.0)).collect();
  for y in 0..dh {
    for x in 0..dw {
      if s >= 1.0 && p.per == 1 {
        put(x0 + x, y0 + y, at((x as f32 / s) as usize, (y as f32 / s) as usize));
        continue;
      }
      // the part of the picture this pixel covers, each of its pixels by how much of it that is
      let (a, b) = (x as f32 / s, ((x + 1) as f32 / s).min(pw as f32));
      let (c, e) = (y as f32 / s, ((y + 1) as f32 / s).min(ph as f32));
      let (mut sum, mut area) = ([0.0f32; 3], 0.0f32);
      for j in c as usize..(e.ceil() as usize).min(ph) {
        let v = (e.min(j as f32 + 1.0) - c.max(j as f32)).max(0.0);
        for i in a as usize..(b.ceil() as usize).min(pw) {
          let k = v * (b.min(i as f32 + 1.0) - a.max(i as f32)).max(0.0);
          let q = at(i, j);
          for (t, q) in sum.iter_mut().zip(q) {
            *t += k * lin[q as usize];
          }
          area += k;
        }
      }
      put(x0 + x, y0 + y, sum.map(|t| (crate::compose::theme::from_linear(t / area.max(1e-6)) * 255.0).round() as u8));
    }
  }
}

/// A row of pictures from `(x, y)`, each `tw × th` and `gap` from the next: one map, in the screen's own
/// pixels, made again where the row, the size or the display's scale changes.
fn row(pen: &mut Pen, list: &[(usize, &'static Pictured)], x: f32, y: f32, tw: f32, th: f32, gap: f32, d: &LogData) {
  if list.is_empty() || tw < 1.0 || th < 1.0 {
    return;
  }
  let ppp = pen.ppp;
  let px = |v: f32| (v * ppp).round() as usize;
  let (w, h, pitch) = (px(tw).max(1), px(th).max(1), px(tw + gap));
  let whole = pitch * (list.len() - 1) + w;
  let key = {
    use std::hash::{Hash, Hasher};
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    ("universes", list.iter().map(|l| l.0).collect::<Vec<_>>(), w, h, pitch).hash(&mut hs);
    hs.finish()
  };
  let build = |out: &mut [u8]| {
    for (i, (_, p)) in list.iter().enumerate() {
      let left = i * pitch;
      for r in out.chunks_exact_mut(whole * 4) {
        for q in r[left * 4..(left + w) * 4].as_chunks_mut::<4>().0 {
          q[3] = super::map_code(0, false);
        }
      }
      fitted(p, w, h, |cx, cy, c| out[(cy * whole + left + cx) * 4..][..3].copy_from_slice(&c));
    }
  };
  // a picture a place, read by its pattern, which it stands for
  let l = Lattice::new(x, y, pitch as f32 / ppp, th, list.len(), 1).marked(tw, th);
  pen.marks(l, &|c, _| Some(Thing::Case(list[c].1.case)), &|c, _| Some(reading(list[c].1)), |ink| ink.map(key, whole as u32, h as u32, x, y, 1.0 / ppp, 0.0, build));
  for (i, (_, p)) in list.iter().enumerate() {
    round(pen, p, x + (i * pitch) as f32 / ppp, y, tw, th, d);
  }
}

/// The pictures drawn: every pattern's, and the soups' where the settings show them.
fn shown(pen: &Pen) -> Vec<(usize, &'static Pictured)> {
  let soups = pen.on(&vis_set::U_SOUPS);
  pictures().of.iter().enumerate().filter(|(_, p)| soups || !p.file.is_empty()).collect()
}

/// How `n` pictures are laid in `room`, each with `under` points for its words: how many across, and the
/// size of one, wider than tall by a third.
fn laid(n: usize, room: egui::Vec2, gap: egui::Vec2, under: f32) -> (usize, f32, f32) {
  let of = |cols: usize| {
    let rows = n.div_ceil(cols).max(1);
    let w = (room.x - gap.x * (cols as f32 - 1.0)) / cols as f32;
    let h = (room.y - gap.y * (rows as f32 - 1.0)) / rows as f32 - under;
    let w = w.min(h * 4.0 / 3.0).floor();
    (cols, w, (w * 0.75).floor())
  };
  (1..=n.max(1)).map(of).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((1, 8.0, 6.0))
}

/// The pictures laid in `room`, centred; `lines` of words under each.
fn grid(pen: &mut Pen, room: Rect, gap: egui::Vec2, lines: usize, d: &LogData) {
  let list = shown(pen);
  let under = if lines > 0 { 4.0 + lines as f32 * CAP_LINE } else { 0.0 };
  let (cols, tw, th) = laid(list.len(), room.size(), gap, under);
  if tw < 4.0 {
    return;
  }
  let rows = list.len().div_ceil(cols);
  let (gw, gh) = (cols as f32 * (tw + gap.x) - gap.x, rows as f32 * (th + under + gap.y) - gap.y);
  let (x0, y0) = (room.min.x + ((room.width() - gw) / 2.0).floor(), room.min.y + ((room.height() - gh) / 2.0).floor().max(0.0));
  for (j, l) in list.chunks(cols).enumerate() {
    row(pen, l, x0, y0 + j as f32 * (th + under + gap.y), tw, th, gap.x, d);
  }
  if lines == 0 {
    return;
  }
  for (i, &(_, p)) in list.iter().enumerate() {
    let (x, y) = (x0 + (i % cols) as f32 * (tw + gap.x), y0 + (i / cols) as f32 * (th + under + gap.y));
    let words = [name_of(p), format!("{} × {}", group(p.boxed.0), group(p.boxed.1)), cases_of(p).first().map(|c| c.rule.clone()).unwrap_or_default()];
    for (j, t) in words.iter().take(lines).enumerate() {
      let t = cut(pen, t, tw + gap.x - 6.0);
      pen.cap(&t, x, y + th + 4.0 + j as f32 * CAP_LINE, if j == 0 { Ink::ink2() } else { Ink::ink3() });
    }
  }
}

/// A name cut to `w` points, an ellipsis in place of what was cut.
fn cut(pen: &Pen, t: &str, w: f32) -> String {
  let fits = |t: &str| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= w;
  if fits(t) {
    return t.to_string();
  }
  let chars: Vec<char> = t.chars().collect();
  (1..chars.len()).rev().map(|n| format!("{}…", chars[..n].iter().collect::<String>().trim_end())).find(|t| fits(t)).unwrap_or_default()
}

/// The evaluation's universes side by side (`visres.universes`).
pub fn universes(pen: &mut Pen, b: Rect, step: usize, got: &Got) {
  let Some(d) = got.data.downcast_ref::<LogData>() else { return };
  let all = &pictures().of;
  let soups = all.iter().filter(|p| p.file.is_empty()).count();
  match step {
    0 => {
      let words = format!("universes of the paper's suite:\n{} patterns and {soups} soups", all.len() - soups);
      let w = pen.read(&all.len().to_string(), &words, b.min.x, b.min.y + 34.0, 130.0);
      // as many of them as there is room for beside the reading: the one picked first, then the one open
      let (th, gap) = (44.0f32.min(b.height()), 5.0);
      let tw = (th / 0.75).floor();
      let n = ((b.width() - w - 14.0 + gap) / (tw + gap)).floor().max(0.0) as usize;
      let is = |p: &Pictured, c: usize| case(c).is_some_and(|c| c.name == p.name && c.file == p.file);
      let picked = pen.picks.case;
      let mut list = shown(pen);
      list.sort_by_key(|(k, p)| (!picked.is_some_and(|c| is(p, c)), !d.cases.iter().any(|&c| is(p, c)), *k));
      list.truncate(n);
      row(pen, &list, b.max.x - n as f32 * (tw + gap) + gap, b.min.y, tw, th, gap, d);
    }
    1 => grid(pen, b, vec2(5.0, 5.0), 0, d),
    2 => grid(pen, b, vec2(10.0, 8.0), 1, d),
    _ => {
      let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
      pen.part(super::Part::Left);
      let picked = pen.picks.case.and_then(case).and_then(|c| all.iter().find(|p| p.name == c.name && p.file == c.file));
      pen.kv_list(&numbers(picked), parts.left.min.x, parts.left.min.y, parts.left.width());
      pen.part(super::Part::Middle);
      grid(pen, parts.mid, vec2(14.0, 12.0), 2, d);
      pen.part(super::Part::Right);
      let (rx, rw) = (parts.right.min.x, parts.right.width());
      let ry = parts.right.min.y + pen.terms(&[SUITE, SOUP, LOADED], rx, parts.right.min.y, rw) + 18.0;
      pen.read_from("The patterns are the library's own files, those of the submodules under `research/`; their pictures were made by the engines (`Universe::colours`) and are shipped with the program, so that they are here where a file is not.", rx, ry, rw);
    }
  }
}

/// The left column: the universes counted, and the one picked.
fn numbers(p: Option<&Pictured>) -> Vec<KvRow<'static>> {
  let all = &pictures().of;
  let dash = || "–".to_string();
  let soups = all.iter().filter(|p| p.file.is_empty()).count();
  let most = |f: &dyn Fn(&Pictured) -> u64| all.iter().max_by_key(|p| f(p));
  let mut v = vec![
    KvRow::Head("The suite's universes"),
    KvRow::Row("patterns", (all.len() - soups).to_string(), None),
    KvRow::Row("random soups", soups.to_string(), None),
    KvRow::Row("cases of them", results().suite.len().to_string(), None),
  ];
  if let (Some(w), Some(l)) = (most(&|p| p.boxed.0.saturating_mul(p.boxed.1)), most(&|p| p.boxed.2)) {
    v.push(KvRow::Row("the largest box", format!("{} × {}", group(w.boxed.0), group(w.boxed.1)), None));
    v.push(KvRow::Row("is that of", name_of(w), None));
    v.push(KvRow::Row("the most live cells", group(l.boxed.2), None));
    v.push(KvRow::Row("are those of", name_of(l), None));
  }
  v.push(KvRow::Head("The one picked"));
  let Some(p) = p else {
    v.push(KvRow::Row("a click on a picture picks it", dash(), None));
    v.push(KvRow::Row("Enter on it opens its pattern", dash(), None));
    return v;
  };
  v.push(KvRow::Row("pattern", name_of(p), None));
  v.push(KvRow::Row("its box, cells", format!("{} × {}", group(p.boxed.0), group(p.boxed.1)), None));
  v.push(KvRow::Row("live cells", group(p.boxed.2), None));
  for c in cases_of(p).iter().take(6) {
    v.push(KvRow::Row("a case", format!("{}, {}", c.rule, group(c.gens)), None));
    v.push(KvRow::Row("times as fast as Golly", c.ratio(With::Gpu).or(c.ratio(With::Cpu)).map_or_else(dash, |x| format!("{}×", ratio_words(x))), None));
  }
  v
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pictures_are_laid_as_large_as_their_room_lets_them_be() {
    for (n, room) in [(38, vec2(384.0, 230.0)), (38, vec2(724.0, 460.0)), (38, vec2(1800.0, 1250.0)), (31, vec2(830.0, 690.0)), (1, vec2(300.0, 100.0))] {
      let (cols, w, h) = laid(n, room, vec2(8.0, 8.0), 16.0);
      let rows = n.div_ceil(cols) as f32;
      assert!(cols as f32 * (w + 8.0) - 8.0 <= room.x + 0.5 && rows * (h + 24.0) - 8.0 <= room.y + 0.5, "{n} in {room:?}: {cols} of {w} × {h}");
      assert!(w >= 28.0, "{n} in {room:?}: {w}");
    }
  }
}
