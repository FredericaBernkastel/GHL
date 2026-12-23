//! What a visual draws only as the paper printed it (`vis.paper`, [`crate::app::vis_paper`]): the strips
//! of the two runs of its Fig. 4 on one chart, where the live visual has the run on screen; and beside the
//! engines' times of its Fig. 6 Golly's, and the race's on the CPU alone.

use std::sync::Arc;

use egui::{epaint::Shape, pos2, vec2, Color32, Pos2, Rect, Stroke};

use super::{
  eng::{nice, CHANGED, GENERATION, HELD, STRIP, TILE},
  marks::Reading,
  plot::{self, Anchor, Axis, Plot},
  race::time_words,
  rgba, KvRow, Pen, Plain, Swatch, Td, CAP_LINE,
};
use crate::{
  app::{values::group, vis_paper::StripsPrinted},
  compose::{chrome::FaceId, theme::Ink},
  results::{results, StripRun},
  vis_set,
};

// ---- the strips of two runs -----------------------------------------------------------------------------

/// What is counted of a generation, by its place in [`StripRun::of`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
  Stepped,
  Changed,
}

impl What {
  fn of(self, v: &[u16; 3]) -> u16 {
    v[self as usize]
  }
  fn name(self) -> &'static str {
    match self {
      What::Stepped => "strips stepped",
      What::Changed => "strips changed",
    }
  }
}

/// The generations of a run that one column of its chart holds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
  from: u64,
  to: u64,
  least: u16,
  most: u16,
  mean: f64,
}

/// A run's generations, from the first to the last, as `columns` equal parts of a logarithmic axis hold
/// them: a part that holds none is left out.
fn spans(run: &StripRun, what: What, columns: usize) -> Vec<Span> {
  let n = run.of.len() as u64;
  let edge = |c: usize| (n as f64).powf(c as f64 / columns.max(1) as f64).ceil() as u64;
  let (mut out, mut from) = (Vec::with_capacity(columns), 1u64);
  for c in 1..=columns {
    let to = if c == columns { n + 1 } else { edge(c).clamp(from, n + 1) };
    if to > from {
      let part = &run.of[from as usize - 1..to as usize - 1];
      let v = || part.iter().map(|g| what.of(g));
      out.push(Span { from, to: to - 1, least: v().min().unwrap_or(0), most: v().max().unwrap_or(0), mean: v().map(|g| g as u64).sum::<u64>() as f64 / part.len() as f64 });
      from = to;
    }
  }
  out
}

/// A run by its pattern and its rule.
fn run_name(r: &StripRun) -> String {
  let file = if r.name.contains(':') { r.name.clone() } else { format!("{}.rle", r.name) };
  format!("{file} under {}", if r.rule == "B3/S23" { "Life" } else { &r.rule })
}

fn short_name(r: &StripRun) -> String {
  run_name(r).split(" under ").next().unwrap_or_default().to_string()
}

/// The same for the legend, whose face sets numbers apart: the soup without its number.
fn key_name(r: &StripRun) -> String {
  if r.name.contains(':') {
    "the soup, under Life".to_string()
  } else {
    run_name(r)
  }
}

/// The runs' colours, those the paper gives their rules.
fn run_colour(k: usize) -> Color32 {
  [Ink::good(), Ink::holo2()][k % 2]
}

/// Every strip of the tiles a run holds.
fn every_strip(r: &StripRun) -> u64 {
  r.held as u64 * 16
}

/// What a column of the chart reads: of one generation its count, of many their mean and between what they
/// lie.
fn span_reading(r: &StripRun, what: What, s: &Span) -> Reading {
  if s.from == s.to {
    let tiles = r.of[s.from as usize - 1][2];
    return Reading::of(format!("{} {}", group(s.least as u64), what.name()), format!("{}, generation {}", run_name(r), group(s.from)))
      .against(format!("in {} tiles", group(tiles as u64)));
  }
  Reading::of(format!("{:.1} {} a generation", s.mean, what.name()), format!("{}, the mean of generations {} to {}", run_name(r), group(s.from), group(s.to))).against(format!(
    "the least of them {}, the most {}",
    group(s.least as u64),
    group(s.most as u64)
  ))
}

/// Both runs by one count: the generations along, logarithmic; the count up from nothing, linear, as the
/// paper has them. A run's line is the mean of the generations in a column of points, its band their least
/// and their most.
fn chart(pen: &mut Pen, runs: &[Arc<StripRun>], what: What, area: Rect, fine: bool) {
  let last = runs.iter().map(|r| r.of.len()).max().unwrap_or(2) as f64;
  let most = runs.iter().flat_map(|r| r.of.iter().map(|v| what.of(v))).max().unwrap_or(1) as f64;
  let (top, tick) = nice(most.max(6.0));
  let ticks = (0..=((top / tick).round() as usize)).map(|k| k as f64 * tick).collect();
  let p = Plot::new(
    area.min.x,
    area.min.y,
    area.width(),
    area.height(),
    38.0,
    10.0,
    16.0,
    30.0,
    Axis::decades(1.0, last, fine).label("generations run"),
    Axis::linear(0.0, top, ticks).label(&format!("{} a generation", what.name())),
  );
  p.axes(pen);
  for (k, r) in runs.iter().enumerate() {
    let of = spans(r, what, p.pw.floor().max(1.0) as usize);
    let at = |s: &Span| p.x((s.from as f64 * s.to as f64).sqrt());
    let pts: Vec<Pos2> = of.iter().map(|s| pos2(at(s), p.y(s.mean))).collect();
    let c = rgba(run_colour(k));
    let mut band = c;
    band[3] *= 0.3;
    let lit = pen.light.at(0.5);
    pen.series(p.frame(), &pts, &|i| span_reading(r, what, &of[i]), |ink| {
      for s in of.iter().filter(|s| s.most > s.least) {
        let (a, b) = (p.y(s.most as f64), p.y(s.least as f64));
        ink.fill(at(s).floor(), a, 1.0, (b - a).max(1.0), band, 1.0);
      }
      ink.polyline(pts.clone(), 1.2, c, lit);
    });
    // every strip of the tiles held, where they are the same through the run
    let all = every_strip(r) as f64;
    if what == What::Stepped && all <= top && pen.on(&vis_set::CEILING) {
      let y = p.y(all).round() + 0.5;
      let read = || {
        Reading::of(format!("{} strips", group(all as u64)), format!("every strip of the tiles {} holds: the most a generation can step", short_name(r)))
          .against(format!("sixteen in each of {} tiles", group(r.held as u64)))
      };
      pen.mark(Rect::from_min_max(pos2(p.left(), y - 1.0), pos2(p.right(), y + 1.0)), read, |ink| ink.hline(p.left(), p.right(), y, Some((3.0, 3.0)), rgba(Ink::hot()), false));
      if fine {
        plot::text(pen, &format!("every strip of the {} tiles of {}: {}", r.held, short_name(r), group(all as u64)), p.right() - 4.0, y + 11.0, Anchor::End, Ink::hot());
      }
    }
  }
}

/// The runs named by their colours, from `x`, or as far left of it as `right` asks.
fn run_keys(pen: &mut Pen, runs: &[Arc<StripRun>], x: f32, y: f32, right: f32) -> f32 {
  let names: Vec<String> = runs.iter().map(|r| key_name(r)).collect();
  let keys: Vec<(Color32, &str, Swatch)> = names.iter().enumerate().map(|(k, n)| (run_colour(k), n.as_str(), Swatch::Line)).collect();
  let x = x.min(right - pen.keys_width(&keys));
  pen.keys(&keys, x, y)
}

/// The numbers a run comes to.
struct Sum {
  first: u16,
  last: [u16; 3],
  least: u16,
  most: u16,
  mean: f64,
}

/// Of the generations after the second: in the first two every strip of every tile is stepped, a state just
/// loaded having no history.
fn sum(r: &StripRun) -> Sum {
  let of = r.of.get(2..).unwrap_or_default();
  let v = || of.iter().map(|g| g[0]);
  Sum {
    first: r.of.first().map_or(0, |g| g[0]),
    last: r.of.last().copied().unwrap_or_default(),
    least: v().min().unwrap_or(0),
    most: v().max().unwrap_or(0),
    mean: v().map(|g| g as u64).sum::<u64>() as f64 / of.len().max(1) as f64,
  }
}

/// Strips as the paper printed it.
pub fn strips(pen: &mut Pen, b: Rect, step: usize, d: &StripsPrinted) {
  let [soup, circuit] = d.runs.as_slice() else { return };
  let (x, y) = (b.min.x, b.min.y);
  let (s, c) = (sum(soup), sum(circuit));
  let most = soup.of.iter().map(|g| g[0]).max().unwrap_or(1);
  let number = group(s.last[0] as u64);
  match step {
    0 => {
      let h = (b.height() - 4.0).max(34.0);
      let words = format!("strips in the soup's\nlast generation, of {most}");
      let w = pen.read(&number, &words, x, y + h, 130.0);
      let n = ((b.width() - w - 20.0) / 3.0).floor().max(8.0) as usize;
      // (a part of the axis with no generation of its own has the one before it)
      let of = spans(soup, What::Stepped, n);
      let last = (soup.of.len() as f64).ln();
      let part = |k: usize| of.iter().rev().find(|s| ((s.from as f64).ln() / last * n as f64).floor() as usize <= k).unwrap_or(&of[0]);
      let vals: Vec<f64> = (0..n).map(|k| part(k).mean).collect();
      pen.meter(&vals, most as f64, b.max.x - n as f32 * 3.0, y + h - (b.height() - 4.0).max(34.0), n as f32 * 3.0, h, 3.0, 1.0, false, &|k| {
        span_reading(soup, What::Stepped, part(k))
      });
    }
    1 | 2 | crate::vis::DRAWN => {
      // (both runs in words where each has its line beside the number, else the soup alone, on two)
      let room = b.width() - pen.width(FaceId::VisRead, &number, 0.0) - 10.0;
      let both = [
        format!("strips stepped in the soup's last generation, of {most} at its start"),
        format!("{}: {} to {} of its {} in a generation, {:.0} on average", short_name(circuit), c.least, c.most, group(every_strip(circuit)), c.mean),
      ];
      let fit = both.iter().all(|t| pen.line_width(FaceId::VisCap, FaceId::VisCapNum, t) <= room);
      let y = y + pen.read_top(&number, &if fit { both.join("\n") } else { both[0].clone() }, b) - 34.0;
      let keys = pen.on(&vis_set::KEYS);
      let foot = if keys { CAP_LINE + 6.0 } else { 0.0 };
      let room = Rect::from_min_max(pos2(x, y + 44.0), pos2(b.max.x, b.max.y - foot));
      if step == 2 {
        let upper = (room.height() * 0.62).floor();
        chart(pen, &d.runs, What::Stepped, Rect::from_min_size(room.min, vec2(room.width(), upper)), true);
        chart(pen, &d.runs, What::Changed, Rect::from_min_max(pos2(x, room.min.y + upper + 8.0), room.max), true);
      } else {
        chart(pen, &d.runs, What::Stepped, room, false);
      }
      if keys {
        run_keys(pen, &d.runs, x + 38.0, b.max.y - CAP_LINE, b.max.x);
      }
    }
    _ => strips_max(pen, b, d, [&s, &c]),
  }
}

fn strips_max(pen: &mut Pen, b: Rect, d: &StripsPrinted, of: [&Sum; 2]) {
  let parts = pen.wide_terms(b, 300.0, 340.0, 36.0);
  pen.part(super::Part::Left);
  let (x, w) = (parts.left.min.x, parts.left.width());
  let names: Vec<String> = d.runs.iter().map(|r| run_name(r)).collect();
  let mut rows = Vec::new();
  for ((r, s), name) in d.runs.iter().zip(of).zip(&names) {
    rows.push(KvRow::Head(name));
    rows.push(KvRow::Row("tiles held at the end", group(r.held as u64), None));
    rows.push(KvRow::Row("strips stepped in the first generation", group(s.first as u64), None));
    rows.push(KvRow::Row("in the last", group(s.last[0] as u64), None));
    rows.push(KvRow::Row("strips changed in the last", group(s.last[1] as u64), None));
    rows.push(KvRow::Row("tiles they are in", group(s.last[2] as u64), None));
    rows.push(KvRow::Row("after the second: the fewest", group(s.least as u64), None));
    rows.push(KvRow::Row("the most", group(s.most as u64), None));
    rows.push(KvRow::Row("on average", format!("{:.1}", s.mean), None));
  }
  let mut y = parts.left.min.y + pen.kv_list(&rows, x, parts.left.min.y, w) + 18.0;
  y += pen.h("Strips stepped, changed", x, y, w) + 8.0;
  let at: Vec<usize> = (0..usize::BITS).map(|k| 1usize << k).take_while(|&g| d.runs.iter().all(|r| g <= r.of.len())).collect();
  let at = &at[at.len().saturating_sub(super::table_rows(y, parts.left.max.y, 0.0))..];
  let cells = |r: &StripRun, g: usize| format!("{}, {}", r.of[g - 1][0], r.of[g - 1][1]);
  let list: Vec<Vec<Td>> = at.iter().map(|&g| vec![Td::num(group(g as u64)), Td::num(cells(&d.runs[0], g)), Td::num(cells(&d.runs[1], g))]).collect();
  let read = |k: usize| {
    let g = at[k];
    let say = |r: &StripRun| format!("{} strips stepped, {} changed", group(r.of[g - 1][0] as u64), group(r.of[g - 1][1] as u64));
    Reading::of(say(&d.runs[0]), format!("{}, generation {}", names[0], group(g as u64))).against(format!("{}: {}", names[1], say(&d.runs[1])))
  };
  let short: Vec<String> = d.runs.iter().map(|r| short_name(r)).collect();
  pen.table(&["generation", &short[0], &short[1]], &list, &[], (x, y, w), &|_| None, &read);
  pen.part(super::Part::Middle);
  let m = parts.mid;
  run_keys(pen, &d.runs, m.min.x + 38.0, m.min.y, m.max.x);
  let note = "along logarithmic, up linear: a line is the mean of a column's generations, its band the least and the most";
  if pen.keys_width(&[(Color32::WHITE, &names[0], Swatch::Line), (Color32::WHITE, &names[1], Swatch::Line)]) + 62.0 + pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note)
    <= m.width()
  {
    let nw = pen.line_width(FaceId::VisCap, FaceId::VisCapNum, note);
    pen.cap(note, m.max.x - nw, m.min.y, Ink::ink3());
  }
  let room = Rect::from_min_max(pos2(m.min.x, m.min.y + CAP_LINE + 18.0), m.max);
  let upper = (room.height() * 0.64).floor();
  chart(pen, &d.runs, What::Stepped, Rect::from_min_size(room.min, vec2(room.width(), upper)), true);
  chart(pen, &d.runs, What::Changed, Rect::from_min_max(pos2(m.min.x, room.min.y + upper + 18.0), room.max), true);
  pen.part(super::Part::Right);
  let (rx, rw) = (parts.right.min.x, parts.right.width());
  let ry = parts.right.min.y + pen.terms(&[STRIP, TILE, HELD, CHANGED, GENERATION], rx, parts.right.min.y, rw) + 18.0;
  pen.read_from("Counted by the CPU's tiles themselves, a generation at a time (`Tiles::last_generation`), as the paper's figure was, and shipped with the program: the same on any machine. In the first two generations every strip of every tile is stepped, a state just loaded having no history. The soup settles into still lifes and blinkers, which are never stepped again, and gliders that fly away; the circuit keeps computing.", rx, ry, rw);
}

// ---- the race against Golly by the length of the run -------------------------------------------------------

/// Run lengths at its first step: how many times as fast as Golly the race is on the longest run Golly
/// finished, and the two times, a bar each.
pub fn lengths_reading(pen: &mut Pen, b: Rect) {
  let r = &results().race;
  let Some((w, golly)) = r.rows.iter().rev().find_map(|w| Some((w, w.1?))) else { return };
  let (race, first) = w.3;
  let words = format!("times as fast as Golly,\non {} generations of {}", group(w.0), r.pattern);
  pen.read_in(&super::logs::ratio_words(golly / race), &words, b);
  let y = b.min.y + 38.0;
  for (i, (s, c, name)) in [(golly, golly_colour(), "Golly at its best"), (race, Ink::eng(first.colour()), "the race, with the GPU in it")].into_iter().enumerate() {
    let r = Rect::from_min_size(pos2(b.min.x, y + 5.0 * i as f32), vec2(((b.width() as f64 * s / golly) as f32).max(2.0), 4.0));
    let read = || {
      Reading::of(time_words(s), format!("{name}, {} generations", group(w.0))).against(format!(
        "{}: {}",
        if i == 0 { "the race" } else { "Golly" },
        time_words(if i == 0 { race } else { golly })
      ))
    };
    pen.mark(r, read, |ink| ink.fill(r.min.x, r.min.y, r.width(), 4.0, rgba(c), 1.0));
  }
}

/// What stands beside the engines' lines in the paper's figure of the run lengths: Golly's time, up to the
/// length it did not finish within its limit; and the race on the CPU alone, a ring in the colour of the
/// engine that finished first. `y` puts a run of so many generations and seconds on the chart's own axis.
pub fn beside_engines(pen: &mut Pen, p: &Plot, speed: bool, y: &dyn Fn(u64, f64) -> f32) {
  let r = &results().race;
  let at = |g: u64, s: f64| pos2(p.x(g as f64), y(g, s));
  let race = |k: usize| r.rows[k].3 .0;
  let of: Vec<(u64, f64)> = r.rows.iter().filter_map(|w| Some((w.0, w.1?))).collect();
  let pts: Vec<Pos2> = of.iter().map(|&(g, s)| at(g, s)).collect();
  let c = rgba(golly_colour());
  let read = |i: usize| {
    let (g, s) = of[i];
    let k = r.rows.iter().position(|w| w.0 == g).unwrap_or(0);
    Reading::of(time_words(s), format!("Golly on {} generations", group(g))).against(format!(
      "the race with the GPU {}: {}× as fast",
      time_words(race(k)),
      super::logs::ratio_words(s / race(k))
    ))
  };
  pen.series(p.frame(), &pts, &read, |ink| {
    ink.polyline(pts.clone(), 1.1, c, 1.0);
    for q in &pts {
      ink.fill(q.x - 2.5, q.y - 2.5, 5.0, 5.0, c, 1.0);
    }
  });
  // (what it did not finish: an arrow from the time it was given)
  if let (Some(w), Some(&from)) = (r.rows.iter().find(|w| w.1.is_none()), pts.last()) {
    // (a little before its length, which the race's marks stand at)
    let to = at(w.0, r.golly_limit) - vec2(9.0, 0.0);
    pen.plain(Plain::Join, |ink| ink.dashed(&[from, to], 1.1, (3.0, 3.0), c, 1.0));
    // (it would have taken longer: up among the times, down among the speeds)
    let up = if speed { 1.0 } else { -1.0 };
    let read = || {
      Reading::of(format!("over {}", time_words(r.golly_limit)), format!("Golly on {} generations: it was stopped there", group(w.0)))
        .against(format!("the race with the GPU took {}", time_words(w.3 .0)))
    };
    pen.mark(Rect::from_center_size(to, vec2(9.0, 12.0)), read, |ink| {
      ink.shape(Shape::line_segment([to, to + vec2(0.0, 7.0 * up)], Stroke::new(1.2, Color32::WHITE)), c, 1.0);
      ink.shape(Shape::convex_polygon(vec![to + vec2(-3.0, 5.0 * up), to + vec2(3.0, 5.0 * up), to + vec2(0.0, 10.0 * up)], Color32::WHITE, Stroke::NONE), c, 1.0);
    });
  }
  for w in &r.rows {
    let (q, (s, first)) = (at(w.0, w.4 .0), w.4);
    let c = rgba(Ink::eng(first.colour()));
    pen.point(
      q,
      4.0,
      || {
        Reading::of(time_words(s), format!("the race on the CPU alone, {} generations", group(w.0))).against(format!(
          "{} finished first; with the GPU {}",
          first.name(),
          time_words(w.3 .0)
        ))
      },
      |ink| {
        ink.shape(Shape::circle_stroke(q, 4.0, Stroke::new(1.4, Color32::WHITE)), c, 1.0);
      },
    );
  }
}

/// Their keys, after the engines'.
pub fn beside_keys() -> [(Color32, &'static str, Swatch); 2] {
  [(golly_colour(), "Golly", Swatch::Line), (Ink::eng("recursion"), "the race, CPU alone", Swatch::Circle)]
}

/// Golly's line: none of the engines' colours, and not the race's.
fn golly_colour() -> Color32 {
  Ink::cool()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_columns_generations_are_each_in_one_span_and_their_mean_lies_between_the_least_and_the_most() {
    let run = StripRun { name: "soup:1:1".into(), rule: "B3/S23".into(), held: 1, of: (0..5000u32).map(|g| [(g * 7 % 300) as u16, (g % 40) as u16, 3]).collect() };
    for columns in [1, 8, 60, 700, 9000] {
      let of = spans(&run, What::Stepped, columns);
      assert_eq!((of[0].from, of[of.len() - 1].to), (1, 5000), "{columns}");
      assert!(of.windows(2).all(|w| w[0].to + 1 == w[1].from), "{columns}: one after another");
      assert!(of.iter().all(|s| s.least as f64 <= s.mean && s.mean <= s.most as f64), "{columns}");
      assert!(of.len() <= columns, "{columns}");
    }
    // (as many columns as a generation needs near the start: one each)
    assert_eq!(spans(&run, What::Changed, 9000)[5], Span { from: 6, to: 6, least: 5, most: 5, mean: 5.0 });
    assert_eq!(run_name(&run), "soup:1:1 under Life");
  }
}
