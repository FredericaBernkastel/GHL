//! A line of words as the browser sets it that the drawings are drawn in (ui/spec.html, The main window, drawn): where its
//! baseline lies in its line box, and words put there, to a quarter of a pixel across.
//!
//! The browser's rule is one for every line there is, and it is not that of a toolkit that centres a row: a face's ascent and its
//! descent are whole pixels before anything is laid out with them, and what is left of the line's height over them is halved down
//! to a whole pixel. A line set by any other rule stands a pixel off wherever the two round differently, which is at about half
//! of the kit's sizes.

use std::sync::Arc;

use egui::{pos2, text::LayoutJob, Align, FontId, Galley, Painter, Rect};

/// A face at a size, as far as a line is laid out with it, in points: from its line's top down to its baseline, and its whole
/// height, ascent and descent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
  pub ascent: f32,
  pub height: f32,
}

/// How far a value may lie under a half or a whole and still be it: the sizes and places are decimal fractions, reckoned in binary.
const NEAR: f32 = 1e-3;

impl Metrics {
  /// How far under the top of a line box `line` high the baseline lies, `ppp` device pixels a point: the ascent and the descent
  /// each taken to whole pixels, half of what the line is higher than the two over them, taken down to a whole one (of a line lower
  /// than they are, so many hang out over it). A whole number of pixels, whatever the line's height.
  pub fn baseline(self, line: f32, ppp: f32) -> f32 {
    let (up, down) = ((self.ascent * ppp).round(), ((self.height - self.ascent) * ppp).round());
    (((line * ppp - up - down) / 2.0 + NEAR).floor() + up) / ppp
  }
}

/// `y` on the device pixel the browser paints a baseline there on: the nearest, and from half way the one below.
pub fn on_pixel(y: f32, ppp: f32) -> f32 {
  (y * ppp + 0.5 + NEAR).floor() / ppp
}

/// The baseline of a line box of `font`, `line` high from `top`, on its pixel.
pub fn base(font: &FontId, top: f32, line: f32, ppp: f32) -> f32 {
  on_pixel(top + super::theme::metrics(font).baseline(line, ppp), ppp)
}

/// The face a line of `job` is laid out with, as large as the largest of its words (a number among them is set smaller).
pub fn of(job: &LayoutJob) -> Metrics {
  let none = Metrics { ascent: 0.0, height: 0.0 };
  job.sections.iter().map(|s| super::theme::metrics(&s.format.font_id)).fold(none, |a, b| if b.height > a.height { b } else { a })
}

/// How wide `job` is on one line.
pub fn width(p: &Painter, job: &LayoutJob) -> f32 {
  p.layout_job(job.clone()).size().x
}

/// `job` laid out to be painted from `x` with its first letter's baseline at `base`, and where its galley goes. egui paints a galley
/// from a whole pixel and sets its glyphs to a quarter of one, as the browser does: what `x` is past a whole pixel is room before
/// the first word.
pub fn laid(p: &Painter, x: f32, base: f32, mut job: LayoutJob) -> (egui::Pos2, Arc<Galley>) {
  let ppp = p.ctx().pixels_per_point();
  let from = (x * ppp + NEAR).floor() / ppp;
  if let Some(s) = job.sections.first_mut() {
    s.leading_space += (x - from).max(0.0);
  }
  let g = p.layout_job(job);
  let under = g.rows.first().map_or(0.0, |r| r.pos.y + r.row.glyphs.first().map_or(0.0, |gl| gl.pos.y));
  (pos2(from, base - under), g)
}

/// `job` painted on the baseline `base`: from `x`, about it, or up to it (`align`). Where it lies, as high as its face.
pub fn put(p: &Painter, x: f32, align: Align, base: f32, job: LayoutJob) -> Rect {
  let (w, m) = (width(p, &job), of(&job));
  let x = match align {
    Align::Min => x,
    Align::Center => x - w / 2.0,
    Align::Max => x - w,
  };
  let (at, g) = laid(p, x, base, job);
  p.galley(at, g, egui::Color32::WHITE);
  Rect::from_min_size(pos2(x, base - m.ascent), egui::vec2(w, m.height))
}

/// `job` painted on a line box `line` high about `mid`, as the browser sets it: from `x`, about it or up to it. Where its words lie
/// across, over the line's height.
pub fn set(p: &Painter, x: f32, align: Align, (mid, line): (f32, f32), job: LayoutJob) -> Rect {
  let ppp = p.ctx().pixels_per_point();
  let base = on_pixel(mid - line / 2.0 + of(&job).baseline(line, ppp), ppp);
  let r = put(p, x, align, base, job);
  Rect::from_min_max(pos2(r.min.x, mid - line / 2.0), pos2(r.max.x, mid + line / 2.0))
}

/// Where a galley's top goes for its line to stand on a line box `line` high about `mid`. (The line is its largest face's: a number among
/// words does not move them.)
pub fn top(g: &Galley, mid: f32, line: f32) -> f32 {
  let Some(gl) = g.rows.first().and_then(|r| r.row.glyphs.iter().max_by(|a, b| a.font_height.total_cmp(&b.font_height))) else { return mid - g.size().y / 2.0 };
  let m = Metrics { ascent: gl.font_ascent, height: gl.font_height };
  on_pixel(mid - line / 2.0 + m.baseline(line, g.pixels_per_point), g.pixels_per_point) - gl.pos.y
}

/// Words wrapped at `w`, `line` a line, `most` lines of them, and how high they stand.
pub fn wrap(p: &Painter, line: f32, mut job: LayoutJob, w: f32, most: usize) -> (Arc<Galley>, f32) {
  for s in &mut job.sections {
    s.format.line_height = Some(line);
  }
  job.wrap = egui::text::TextWrapping { max_width: w.max(1.0), max_rows: most, break_anywhere: false, overflow_character: Some('\u{2026}') };
  let g = p.layout_job(job);
  let h = g.rows.len() as f32 * line;
  (g, h)
}

/// `job`, one line, cut short with an ellipsis where it is wider than `room`, as CSS cuts it (`text-overflow: ellipsis`): as many of
/// its letters as leave the ellipsis its whole width. Where it was cut, how many bytes of it are left before the ellipsis.
pub fn cut(p: &Painter, job: &mut LayoutJob, room: f32) -> Option<usize> {
  let g = p.layout_job(job.clone());
  if g.size().x <= room + 1.0 / 32.0 {
    return None;
  }
  let row = g.rows.first()?;
  let first = job.sections.first()?.format.clone();
  let last = job.sections.last()?;
  let dots = p.layout_no_wrap("…".into(), last.format.font_id.clone(), last.format.color).size().x;
  let mut wide = 0.0;
  let kept = row
    .row
    .glyphs
    .iter()
    .take_while(|gl| {
      wide += gl.advance_width;
      wide + dots <= room + 1.0 / 32.0
    })
    .count();
  let at = job.text.char_indices().nth(kept).map_or(job.text.len(), |(b, _)| b);
  job.text.truncate(at);
  job.sections.retain(|s| s.byte_range.start.0 < at);
  if let Some(s) = job.sections.last_mut() {
    s.byte_range.end.0 = at;
  }
  // (an ellipsis alone is in the face of what it stands for)
  let format = job.sections.last().map_or(first, |s| s.format.clone());
  job.append("…", 0.0, format);
  Some(at)
}

#[cfg(test)]
mod tests {
  use super::*;

  /// spec: frame.drawn-px
  #[test]
  fn a_baseline_lies_under_its_lines_top_where_the_browser_has_it() {
    // a face at a size on a line of a height, and how many pixels under the line's top the baseline lies on the page of the main
    // window's drawing, as the browser says where it set each line
    use crate::theme::{bold, numbers, semibold};
    use egui::FontFamily::{Monospace, Proportional};
    let of = |size: f32, family: egui::FontFamily, line: f32, ppp: f32| crate::theme::metrics(&FontId::new(size, family)).baseline(line, ppp) * ppp;
    for (size, family, line, want) in [
      (10.0, semibold(), 12.0, 9.0),
      (10.0, Proportional, 13.0, 9.0),
      (10.0, semibold(), 10.0, 8.0),
      (12.0, Proportional, 14.4, 10.0),
      (12.0, Proportional, 12.0, 9.0),
      (12.0, semibold(), 13.2, 10.0),
      (12.0, Proportional, 15.0, 11.0),
      (15.0, bold(), 18.0, 13.0),
      (15.0, Proportional, 15.0, 12.0),
      (15.0, semibold(), 16.5, 12.0),
      (30.0, Proportional, 30.0, 24.0),
      (9.2, numbers(), 13.0, 9.0),
      (15.0, numbers(), 15.0, 12.0),
      (24.0, numbers(), 24.0, 19.0),
      (50.0, numbers(), 50.0, 41.0),
      (100.0, numbers(), 90.0, 77.0),
      (11.5, Monospace, 13.8, 10.0),
      (11.5, Monospace, 11.5, 9.0),
    ] {
      assert_eq!(of(size, family.clone(), line, 1.0), want, "{family:?} at {size} on a line of {line}");
    }
    // at a pixel and a half a point the same rule in device pixels: 12 points are 18 pixels, 17 up and 6 down on a line of 21.6
    assert_eq!(of(12.0, Proportional, 14.4, 1.5), 16.0);
    // and a baseline half way between two pixels is painted on the lower
    assert_eq!([on_pixel(26.5, 1.0), on_pixel(26.49, 1.0), on_pixel(10.2, 1.25) * 1.25], [27.0, 26.0, 13.0]);
  }
}
